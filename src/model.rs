//! 3D models (STL, OBJ, PLY, glTF/GLB): read on a worker, drawn with Direct3D 11 into a
//! texture the 2D layer shows. Faces are lit by their own slope (no normals needed).

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::util;

pub const MODEL: &[&str] = &["stl", "obj", "ply", "gltf", "glb"];
/// more than this and the GPU memory of small graphics chips runs out
const MAX_TRIS: usize = 12_000_000;

pub struct Mesh {
    /// centred, the farthest point at distance 1
    pub pos: Vec<[f32; 3]>,
    /// smoothed over the faces that share a point (hard edges come from the shader)
    pub nrm: Vec<[f32; 3]>,
    pub idx: Vec<u32>,
    /// points in the file (after joining the repeats of STL)
    pub points: usize,
    /// size before centring (in the file's own units)
    pub dims: [f32; 3],
    pub format: &'static str,
}

impl Mesh {
    pub fn tris(&self) -> usize {
        self.idx.len() / 3
    }
}

pub type Loaded = (PathBuf, Result<Mesh, String>);

pub fn load(path: PathBuf, out: Sender<Loaded>, hwnd: HWND, msg: u32) {
    let h = hwnd.0 as isize;
    // wanted until something else is shown (or it is loaded again)
    let wanted = crate::docs::TEXT_WANTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    std::thread::Builder::new()
        .name("model".into())
        .spawn(move || {
            let t = util::now();
            let still = || crate::docs::TEXT_WANTED.load(std::sync::atomic::Ordering::Relaxed) == wanted;
            let Some(r) = read(&path, &still) else { return };
            if let Ok(m) = &r {
                util::trace(&format!("3D-Modell: {} Dreiecke in {:.0} ms", m.tris(), (util::now() - t) * 1000.0));
            }
            let _ = out.send((path, r));
            unsafe {
                let _ = PostMessageW(Some(HWND(h as *mut _)), msg, WPARAM(0), LPARAM(0));
            }
        })
        .ok();
}

/// The model, or None as soon as nobody waits for it any more: paging through a folder of large
/// ones would otherwise read and hold every one of them at once.
fn read(path: &Path, still: &dyn Fn() -> bool) -> Option<Result<Mesh, String>> {
    let bytes = match read_while(path, still)? {
        Ok(b) => b,
        Err(e) => return Some(Err(e.to_string())),
    };
    let parts = parse(&bytes, path);
    drop(bytes);
    if !still() {
        return None;
    }
    match parts {
        Ok((format, pos, idx, z_up)) => build(format, pos, idx, z_up, still),
        Err(e) => Some(Err(e)),
    }
}

/// A file read in pieces of 4 MB, asked between them whether it is still wanted.
fn read_while(path: &Path, still: &dyn Fn() -> bool) -> Option<std::io::Result<Vec<u8>>> {
    use std::io::Read;
    let mut f = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) => return Some(Err(e)),
    };
    // (asked for, not taken for granted: a file larger than the memory is an error, no crash)
    let mut data = Vec::new();
    if data.try_reserve_exact(f.metadata().map(|m| m.len()).unwrap_or(0) as usize).is_err() {
        return Some(Err(std::io::ErrorKind::OutOfMemory.into()));
    }
    loop {
        if !still() {
            return None;
        }
        match f.by_ref().take(4 << 20).read_to_end(&mut data) {
            Ok(0) => return Some(Ok(data)),
            Ok(_) => {}
            Err(e) => return Some(Err(e)),
        }
    }
}

/// Format, points, triangles, and whether the model stands on Z.
type Parts = (&'static str, Vec<[f32; 3]>, Vec<u32>, bool);

fn parse(bytes: &[u8], path: &Path) -> Result<Parts, String> {
    let ext = util::ext_lower(path);
    Ok(match ext.as_str() {
        "stl" => {
            let (p, i) = stl(bytes).ok_or_else(bad)?;
            ("STL", p, i, true)
        }
        "obj" => {
            let (p, i) = obj(&String::from_utf8_lossy(bytes)).ok_or_else(bad)?;
            ("OBJ", p, i, false)
        }
        "ply" => {
            let (p, i) = ply(bytes).ok_or_else(bad)?;
            ("PLY", p, i, false)
        }
        "glb" | "gltf" => {
            let (p, i) = gltf(bytes, path)?;
            (if ext == "glb" { "GLB" } else { "glTF" }, p, i, false)
        }
        _ => return Err(bad()),
    })
}

/// None once nobody waits for it any more.
fn build(format: &'static str, mut pos: Vec<[f32; 3]>, mut idx: Vec<u32>, z_up: bool, still: &dyn Fn() -> bool) -> Option<Result<Mesh, String>> {
    idx.truncate(idx.len() / 3 * 3);
    if idx.len() < 3 || pos.is_empty() {
        return Some(Err(util::tx("Das Modell enthält keine Flächen", "The model has no faces").into()));
    }
    if idx.len() / 3 > MAX_TRIS {
        return Some(Err(too_big()));
    }
    if idx.iter().any(|&i| i as usize >= pos.len()) {
        return Some(Err(bad()));
    }
    // STL repeats each point for every face: shared points first, so faces can be smoothed
    if format == "STL" {
        (pos, idx) = weld(&pos);
    }
    // 3D printing and CAD stand on Z; the screen's up is Y
    if z_up {
        for p in &mut pos {
            *p = [p[0], p[2], -p[1]];
        }
    }
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in &pos {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
    let mut r = 0f32;
    for p in &mut pos {
        *p = [p[0] - c[0], p[1] - c[1], p[2] - c[2]];
        r = r.max(p[0] * p[0] + p[1] * p[1] + p[2] * p[2]);
    }
    let r = r.sqrt().max(1e-12);
    for p in &mut pos {
        *p = [p[0] / r, p[1] / r, p[2] / r];
    }
    let mut dims = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    // told as the file has them: X × Y × Z, the height last
    if z_up {
        dims.swap(1, 2);
    }
    // edges sharper than about 45° stay hard (CAD parts), the rest is smooth; very large
    // models are smoothed only (splitting costs time and memory there)
    let points = pos.len();
    let (pos, nrm, idx) = if idx.len() / 3 <= 3_000_000 {
        creased(&pos, &idx, still)?
    } else {
        let n = normals(&pos, &idx);
        (pos, n, idx)
    };
    Some(Ok(Mesh { pos, nrm, idx, points, dims, format }))
}

/// Normals per corner: only faces that meet at less than 45° share them; points on a
/// hard edge are doubled. None once nobody waits for it any more.
fn creased(pos: &[[f32; 3]], idx: &[u32], still: &dyn Fn() -> bool) -> Option<(Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u32>)> {
    const COS: f32 = 0.707;
    // more faces than this around one point are no surface to smooth (the zeros of a download
    // broken off, a fan of thousands): each corner asks all of them, that would take hours
    const MOST: usize = 1024;
    let nf = idx.len() / 3;
    let mut fw = Vec::with_capacity(nf);
    let mut fu = Vec::with_capacity(nf);
    for t in idx.chunks_exact(3) {
        let (a, b, c) = (pos[t[0] as usize], pos[t[1] as usize], pos[t[2] as usize]);
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let f = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let l = (f[0] * f[0] + f[1] * f[1] + f[2] * f[2]).sqrt().max(1e-30);
        fw.push(f);
        fu.push([f[0] / l, f[1] / l, f[2] / l]);
    }
    // faces around each point (compact lists)
    let mut start = vec![0u32; pos.len() + 1];
    for &i in idx {
        start[i as usize + 1] += 1;
    }
    for i in 0..pos.len() {
        start[i + 1] += start[i];
    }
    let mut fill = start.clone();
    let mut around = vec![0u32; idx.len()];
    for (k, &i) in idx.iter().enumerate() {
        around[fill[i as usize] as usize] = (k / 3) as u32;
        fill[i as usize] += 1;
    }
    let mut out_p = Vec::with_capacity(pos.len());
    let mut out_n = Vec::with_capacity(pos.len());
    let mut out_i = Vec::with_capacity(idx.len());
    let mut seen: std::collections::HashMap<(u32, [i16; 3]), u32> = std::collections::HashMap::with_capacity(pos.len());
    for (k, &v) in idx.iter().enumerate() {
        if k % 65_536 == 0 && !still() {
            return None;
        }
        let f = k / 3;
        let me = fu[f];
        let mut s = [0f32; 3];
        let faces = &around[start[v as usize] as usize..start[v as usize + 1] as usize];
        for &g in if faces.len() > MOST { &[][..] } else { faces } {
            let o = fu[g as usize];
            // faces turned the other way round (bad winding) still count as neighbours
            let d = me[0] * o[0] + me[1] * o[1] + me[2] * o[2];
            if d.abs() >= COS {
                let w = fw[g as usize];
                let sg = d.signum();
                s = [s[0] + w[0] * sg, s[1] + w[1] * sg, s[2] + w[2] * sg];
            }
        }
        let l = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt();
        let n = if l > 0.0 { [s[0] / l, s[1] / l, s[2] / l] } else { me };
        let q = [(n[0] * 2000.0) as i16, (n[1] * 2000.0) as i16, (n[2] * 2000.0) as i16];
        let id = *seen.entry((v, q)).or_insert_with(|| {
            out_p.push(pos[v as usize]);
            out_n.push(n);
            out_p.len() as u32 - 1
        });
        out_i.push(id);
    }
    Some((out_p, out_n, out_i))
}

fn weld(pos: &[[f32; 3]]) -> (Vec<[f32; 3]>, Vec<u32>) {
    let mut map: std::collections::HashMap<[u32; 3], u32> = std::collections::HashMap::with_capacity(pos.len() / 4);
    let mut out = Vec::with_capacity(pos.len() / 4);
    let idx = pos
        .iter()
        .map(|p| {
            let key = [p[0].to_bits(), p[1].to_bits(), p[2].to_bits()];
            *map.entry(key).or_insert_with(|| {
                out.push(*p);
                out.len() as u32 - 1
            })
        })
        .collect();
    (out, idx)
}

/// Normals per point, weighted by the size of the faces around it.
fn normals(pos: &[[f32; 3]], idx: &[u32]) -> Vec<[f32; 3]> {
    let mut n = vec![[0f32; 3]; pos.len()];
    for t in idx.chunks_exact(3) {
        let (a, b, c) = (pos[t[0] as usize], pos[t[1] as usize], pos[t[2] as usize]);
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let f = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        for &i in t {
            let x = &mut n[i as usize];
            x[0] += f[0];
            x[1] += f[1];
            x[2] += f[2];
        }
    }
    for x in &mut n {
        let l = (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt();
        if l > 0.0 {
            *x = [x[0] / l, x[1] / l, x[2] / l];
        }
    }
    n
}

fn too_big() -> String {
    util::tx("Das Modell ist zu groß (mehr als 12 Millionen Dreiecke)", "The model is too large (more than 12 million triangles)").into()
}

fn bad() -> String {
    util::tx("Das Modell lässt sich nicht lesen", "The model cannot be read").into()
}

fn f32le(b: &[u8], o: usize) -> f32 {
    f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn u32le(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn stl(b: &[u8]) -> Option<(Vec<[f32; 3]>, Vec<u32>)> {
    // binary: a count and 50 bytes per triangle
    let count = if b.len() >= 84 { u32le(b, 80) as usize } else { 0 };
    let size = 84 + count.checked_mul(50)?;
    let binary = || {
        let mut pos = Vec::with_capacity(count * 3);
        for t in 0..count {
            let o = 84 + t * 50 + 12;
            for v in 0..3 {
                let q = o + v * 12;
                pos.push([f32le(b, q), f32le(b, q + 4), f32le(b, q + 8)]);
            }
        }
        let idx = (0..pos.len() as u32).collect();
        Some((pos, idx))
    };
    if count > 0 && size == b.len() {
        return binary();
    }
    // text STL: "vertex x y z" three times per facet (its name may be in any encoding)
    let text = String::from_utf8_lossy(b);
    let mut pos = Vec::new();
    for line in text.lines() {
        let mut it = line.split_whitespace();
        if it.next().is_some_and(|w| w.eq_ignore_ascii_case("vertex")) {
            let v: Vec<f32> = it.take(3).filter_map(|s| s.parse().ok()).collect();
            if v.len() == 3 {
                pos.push([v[0], v[1], v[2]]);
            }
        }
    }
    // binary with something after the triangles
    if pos.is_empty() && count > 0 && size < b.len() {
        return binary();
    }
    pos.truncate(pos.len() / 3 * 3);
    let idx = (0..pos.len() as u32).collect();
    Some((pos, idx))
}

/// Cuts a face with any number of corners into triangles. A fan from its first corner is right
/// only for a bulging one; one with a notch (a U, a frame cut open) is cut ear by ear. `work`
/// limits that over the whole file: a crafted one would otherwise take hours.
fn cut_face(face: &[u32], pos: &[[f32; 3]], idx: &mut Vec<u32>, work: &mut u64) {
    let fan = |rest: &[u32], idx: &mut Vec<u32>| {
        for k in 1..rest.len().saturating_sub(1) {
            idx.extend_from_slice(&[rest[0], rest[k], rest[k + 1]]);
        }
    };
    let n = face.len();
    if n < 4 || *work < n as u64 || face.iter().any(|&i| i as usize >= pos.len()) {
        return fan(face, idx);
    }
    *work -= n as u64;
    let p = |i: usize| pos[face[i] as usize].map(f64::from);
    // the face's normal (Newell); seen along its largest part the face is flat
    let mut m = [0f64; 3];
    for i in 0..n {
        let (a, b) = (p(i), p((i + 1) % n));
        for k in 0..3 {
            let (u, v) = ((k + 1) % 3, (k + 2) % 3);
            m[k] += (a[u] - b[u]) * (a[v] + b[v]);
        }
    }
    let k = (0..3).max_by(|&a, &b| m[a].abs().total_cmp(&m[b].abs())).unwrap_or(2);
    if !m[k].is_finite() || m[k] == 0.0 {
        return fan(face, idx);
    }
    let (u, v) = if m[k] > 0.0 { ((k + 1) % 3, (k + 2) % 3) } else { ((k + 2) % 3, (k + 1) % 3) };
    let q: Vec<[f64; 2]> = (0..n).map(|i| [p(i)[u], p(i)[v]]).collect();
    let turn = |a: usize, b: usize, c: usize| (q[b][0] - q[a][0]) * (q[c][1] - q[a][1]) - (q[b][1] - q[a][1]) * (q[c][0] - q[a][0]);
    // (rounding: a corner that is nearly straight does not count as a notch)
    let tiny = m[k].abs() * 1e-9;
    if (0..n).all(|i| turn(i, (i + 1) % n, (i + 2) % n) >= -tiny) {
        return fan(face, idx);
    }
    // (where a frame is cut open, two corners lie on the same spot: neither is in the other's way)
    let same = |i: usize, k: usize| i == k || q[i] == q[k];
    let mut left: Vec<usize> = (0..n).collect();
    let mut at = 0;
    let mut tried = 0;
    while left.len() > 3 && tried < left.len() && *work > left.len() as u64 {
        let l = left.len();
        let (a, b, c) = (left[(at + l - 1) % l], left[at % l], left[(at + 1) % l]);
        *work -= l as u64;
        let ear = turn(a, b, c) > 0.0 && !left.iter().any(|&i| !same(i, a) && !same(i, b) && !same(i, c) && turn(a, b, i) >= 0.0 && turn(b, c, i) >= 0.0 && turn(c, a, i) >= 0.0);
        if ear {
            idx.extend_from_slice(&[face[a], face[b], face[c]]);
            left.remove(at % l);
            tried = 0;
        } else {
            tried += 1;
            at += 1;
        }
        at %= left.len();
    }
    let rest: Vec<u32> = left.iter().map(|&i| face[i]).collect();
    fan(&rest, idx);
}

/// Corners looked at while cutting faces, over a whole file.
const CUT_WORK: u64 = 500_000_000;

fn obj(text: &str) -> Option<(Vec<[f32; 3]>, Vec<u32>)> {
    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut idx = Vec::new();
    let mut face: Vec<u32> = Vec::new();
    let mut work = CUT_WORK;
    // a line ending in a backslash goes on in the next one
    let joined;
    let text = if text.contains('\\') {
        // (not a comment that happens to end in one, a folder's name for example)
        let mut t = String::with_capacity(text.len() + 1);
        for line in text.lines() {
            match line.strip_suffix('\\').filter(|l| !l.contains('#')) {
                Some(l) => t.extend([l, " "]),
                None => t.extend([line, "\n"]),
            }
        }
        joined = t;
        &joined
    } else {
        text
    };
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("");
        let mut it = line.split_whitespace();
        match it.next() {
            Some("v") => {
                let v: Vec<f32> = it.take(3).filter_map(|s| s.parse().ok()).collect();
                if v.len() == 3 {
                    pos.push([v[0], v[1], v[2]]);
                }
            }
            Some("f") => {
                face.clear();
                for tok in it {
                    let i: i64 = tok.split('/').next()?.parse().ok()?;
                    // 1-based, negative counts back from the last point so far
                    let i = if i < 0 { pos.len() as i64 + i } else { i - 1 };
                    if i < 0 {
                        return None;
                    }
                    face.push(i as u32);
                }
                cut_face(&face, &pos, &mut idx, &mut work);
            }
            _ => {}
        }
    }
    Some((pos, idx))
}

fn ply(b: &[u8]) -> Option<(Vec<[f32; 3]>, Vec<u32>)> {
    let end = b.windows(10).position(|w| w == b"end_header")?;
    let head = String::from_utf8_lossy(&b[..end]);
    let mut body = end + 10;
    while body < b.len() && (b[body] == b'\r' || b[body] == b'\n') {
        body += 1;
        if b[body - 1] == b'\n' {
            break;
        }
    }
    let mut format = "";
    // elements: name, count, properties (name, type, list count type)
    let mut elems: Vec<(String, usize, Vec<(String, String, Option<String>)>)> = Vec::new();
    for line in head.lines() {
        let t: Vec<&str> = line.split_whitespace().collect();
        match t.as_slice() {
            ["format", f, ..] => format = if *f == "ascii" { "a" } else if *f == "binary_big_endian" { "be" } else { "le" },
            ["element", name, n] => elems.push((name.to_string(), n.parse().ok()?, Vec::new())),
            ["property", "list", ct, it, name] => elems.last_mut()?.2.push((name.to_string(), it.to_string(), Some(ct.to_string()))),
            ["property", ty, name] => elems.last_mut()?.2.push((name.to_string(), ty.to_string(), None)),
            _ => {}
        }
    }
    let size = |t: &str| match t {
        "char" | "uchar" | "int8" | "uint8" => 1,
        "short" | "ushort" | "int16" | "uint16" => 2,
        "double" | "float64" => 8,
        _ => 4,
    };
    let be = format == "be";
    let num = |d: &[u8], t: &str| -> f64 {
        let mut a = [0u8; 8];
        let n = d.len();
        a[..n].copy_from_slice(d);
        if be {
            a[..n].reverse();
        }
        match t {
            "char" | "int8" => a[0] as i8 as f64,
            "uchar" | "uint8" => a[0] as f64,
            "short" | "int16" => i16::from_le_bytes([a[0], a[1]]) as f64,
            "ushort" | "uint16" => u16::from_le_bytes([a[0], a[1]]) as f64,
            "int" | "int32" => i32::from_le_bytes([a[0], a[1], a[2], a[3]]) as f64,
            "uint" | "uint32" => u32::from_le_bytes([a[0], a[1], a[2], a[3]]) as f64,
            "double" | "float64" => f64::from_le_bytes(a),
            _ => f32::from_le_bytes([a[0], a[1], a[2], a[3]]) as f64,
        }
    };
    // every item needs at least a byte per property: a count the file cannot hold is broken
    // (an element without properties would loop and fill memory for nothing)
    for (_, count, props) in &elems {
        if *count > 0 && (props.is_empty() || count.saturating_mul(props.len()) > b.len() - body.min(b.len())) {
            return None;
        }
    }
    let mut pos = Vec::new();
    let mut idx = Vec::new();
    let mut work = CUT_WORK;
    let mut words = if format == "a" { Some(std::str::from_utf8(&b[body..]).ok()?.split_ascii_whitespace()) } else { None };
    let mut o = body;
    for (name, count, props) in &elems {
        for _ in 0..*count {
            let mut xyz = [0f32; 3];
            for (pname, ty, list) in props {
                let mut val = |t: &str| -> Option<f64> {
                    match &mut words {
                        Some(w) => w.next()?.parse().ok(),
                        None => {
                            let s = size(t);
                            let v = num(b.get(o..o + s)?, t);
                            o += s;
                            Some(v)
                        }
                    }
                };
                match list {
                    Some(ct) => {
                        let n = val(ct)? as usize;
                        // the count comes from the file: never reserve more than it can hold
                        let mut f = Vec::with_capacity(n.min(b.len()));
                        for _ in 0..n {
                            f.push(val(ty)? as u32);
                        }
                        if name == "face" && (pname == "vertex_indices" || pname == "vertex_index") {
                            cut_face(&f, &pos, &mut idx, &mut work);
                        }
                    }
                    None => {
                        let v = val(ty)?;
                        if name == "vertex" {
                            match pname.as_str() {
                                "x" => xyz[0] = v as f32,
                                "y" => xyz[1] = v as f32,
                                "z" => xyz[2] = v as f32,
                                _ => {}
                            }
                        }
                    }
                }
            }
            if name == "vertex" {
                pos.push(xyz);
            }
        }
    }
    Some((pos, idx))
}

// ---------- glTF ----------

fn gltf(b: &[u8], path: &Path) -> Result<(Vec<[f32; 3]>, Vec<u32>), String> {
    use crate::json::{self, Json};
    let (json_text, mut bin): (String, Option<Vec<u8>>) = if b.starts_with(b"glTF") {
        let mut o = 12;
        let (mut j, mut bn) = (None, None);
        while o + 8 <= b.len() {
            let len = u32le(b, o) as usize;
            let kind = &b[o + 4..o + 8];
            let data = b.get(o + 8..o + 8 + len).ok_or_else(bad)?;
            if kind == b"JSON" {
                j = Some(String::from_utf8_lossy(data).into_owned());
            } else if kind == b"BIN\0" {
                bn = Some(data.to_vec());
            }
            o += 8 + len;
        }
        (j.ok_or_else(bad)?, bn)
    } else {
        (String::from_utf8_lossy(b).into_owned(), None)
    };
    let doc = json::parse(&json_text).ok_or_else(bad)?;
    let used = doc.get("extensionsRequired").arr();
    if used.iter().any(|e| matches!(e.str(), "KHR_draco_mesh_compression" | "EXT_meshopt_compression")) {
        return Err(util::tx("Das Modell ist gepackt (Draco oder meshopt), das kann der Viewer nicht lesen", "The model is compressed (Draco or meshopt), which the viewer cannot read").into());
    }
    // buffers: the GLB's own, a data: URI, or a file beside the model; each file read once, only
    // the buffers a view uses, and at most 2 GB in all (a model naming one file hundreds of
    // times would want many times the memory)
    const MAX_BUFFERS: u64 = 2 << 30;
    let views = doc.get("bufferViews").arr();
    let wanted: std::collections::HashSet<usize> = views.iter().map(|v| v.get("buffer").num() as usize).collect();
    let too_big = || util::tx("Das Modell ist zu groß", "The model is too large").to_string();
    let mut files: std::collections::HashMap<String, std::rc::Rc<Vec<u8>>> = std::collections::HashMap::new();
    let mut total = 0u64;
    let mut buffers: Vec<std::rc::Rc<Vec<u8>>> = Vec::new();
    for (i, buf) in doc.get("buffers").arr().iter().enumerate() {
        let uri = buf.get("uri").str();
        if !wanted.contains(&i) {
            buffers.push(Default::default());
            continue;
        }
        let data = if uri.is_empty() {
            let d = if i == 0 { bin.take().unwrap_or_default() } else { Vec::new() };
            total += d.len() as u64;
            std::rc::Rc::new(d)
        } else if let Some(p) = uri.find(";base64,") {
            let d = base64(&uri[p + 8..]);
            total += d.len() as u64;
            std::rc::Rc::new(d)
        } else {
            let rel = percent_decode(uri);
            // only a file in the model's folder or below: an absolute or network path from the
            // file would make Windows open any file or log on to a stranger's server
            if !beside(&rel) {
                return Err(util::tx("Das Modell verweist auf eine Datei außerhalb seines Ordners", "The model points to a file outside its folder").into());
            }
            let file = path.parent().unwrap_or(Path::new(".")).join(&rel);
            let key = file.to_string_lossy().to_lowercase();
            match files.get(&key) {
                Some(d) => d.clone(),
                None => {
                    let missing = || util::tx("Eine Datei des Modells fehlt", "A file of the model is missing").to_string();
                    total += std::fs::metadata(&file).map_err(|_| missing())?.len();
                    if total > MAX_BUFFERS {
                        return Err(too_big());
                    }
                    let d = std::rc::Rc::new(std::fs::read(&file).map_err(|_| missing())?);
                    files.insert(key, d.clone());
                    d
                }
            }
        };
        if total > MAX_BUFFERS {
            return Err(too_big());
        }
        buffers.push(data);
    }
    let accs = doc.get("accessors").arr();
    // `count` elements of `comps` numbers of type `ct`, from `at` (a view and an offset in it)
    let read_view = |at: &Json, ct: u32, comps: usize, count: usize| -> Option<Vec<f64>> {
        let v = views.get(at.get("bufferView").num() as usize)?;
        let buf = buffers.get(v.get("buffer").num() as usize)?;
        let cs = match ct {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            _ => 4,
        };
        let stride = match v.get("byteStride").num() as usize {
            0 => cs * comps,
            s => s,
        };
        let base = v.get("byteOffset").num() as usize + at.get("byteOffset").num() as usize;
        // overlapping elements (a stride shorter than one element) or more than the limit: every
        // byte a vertex would take ~50 times the file's size before the limit is checked
        if stride < cs * comps || count > 3 * MAX_TRIS {
            return None;
        }
        // the count comes from the file: never reserve more than the buffer can hold
        let mut out = Vec::with_capacity(count.saturating_mul(comps).min(buf.len()));
        for e in 0..count {
            for c in 0..comps {
                let o = base.checked_add(e.checked_mul(stride)?)?.checked_add(c * cs)?;
                let d = buf.get(o..o.checked_add(cs)?)?;
                out.push(match ct {
                    5120 => d[0] as i8 as f64,
                    5121 => d[0] as f64,
                    5122 => i16::from_le_bytes([d[0], d[1]]) as f64,
                    5123 => u16::from_le_bytes([d[0], d[1]]) as f64,
                    5125 => u32::from_le_bytes([d[0], d[1], d[2], d[3]]) as f64,
                    _ => f32::from_le_bytes([d[0], d[1], d[2], d[3]]) as f64,
                });
            }
        }
        Some(out)
    };
    // an accessor's values as numbers (`comps` per element)
    let read_acc = |ai: usize, comps: usize| -> Option<Vec<f64>> {
        let a = accs.get(ai)?;
        let ct = a.get("componentType").num() as u32;
        let count = a.get("count").num() as usize;
        let sparse = a.get("sparse");
        let mut out = if *a.get("bufferView") != Json::Null {
            read_view(a, ct, comps, count)?
        } else if count <= 1_000_000 {
            // no data of its own: zeros, but for what `sparse` puts there
            vec![0.0; count * comps]
        } else {
            return None;
        };
        if *sparse != Json::Null {
            let n = sparse.get("count").num() as usize;
            if n > count {
                return None;
            }
            let (places, values) = (sparse.get("indices"), sparse.get("values"));
            let to = read_view(places, places.get("componentType").num() as u32, 1, n)?;
            let new = read_view(values, ct, comps, n)?;
            for (t, v) in to.iter().zip(new.chunks_exact(comps)) {
                let o = (*t as usize).checked_mul(comps)?;
                out.get_mut(o..o.checked_add(comps)?)?.copy_from_slice(v);
            }
        }
        // whole numbers that stand for 0 to 1 (or -1 to 1)
        if matches!(a.get("normalized"), Json::Bool(true)) {
            let max = match ct {
                5120 => 127.0,
                5121 => 255.0,
                5122 => 32767.0,
                5123 => 65535.0,
                _ => 1.0,
            };
            for v in &mut out {
                *v = (*v / max).max(-1.0);
            }
        }
        Some(out)
    };
    let meshes = doc.get("meshes").arr();
    let nodes = doc.get("nodes").arr();
    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    // what is read over the whole file: strips that never make a triangle, or parts asked for
    // again and again, let neither list grow and would go on for days
    let mut read = 0usize;
    // Err(true): too large, Err(false): broken
    let mut add_mesh = |mi: usize, m: &[f64; 16]| -> Result<(), bool> {
        // the parts of a mesh often share their points and differ in the faces only
        let mut have: std::collections::HashMap<usize, (u32, u32)> = std::collections::HashMap::new();
        for prim in meshes.get(mi).ok_or(false)?.get("primitives").arr() {
            let mode = match prim.get("mode") {
                Json::Null => 4,
                x => x.num() as u32,
            };
            // triangles, strips and fans of them (no points or lines)
            if !(4..=6).contains(&mode) {
                continue;
            }
            let pa = prim.get("attributes").get("POSITION");
            if *pa == Json::Null {
                continue;
            }
            let pa = pa.num() as usize;
            let (first, n) = match have.get(&pa) {
                Some(&h) => h,
                None => {
                    let p = read_acc(pa, 3).ok_or(false)?;
                    read += p.len() / 3;
                    let first = pos.len() as u32;
                    for v in p.chunks_exact(3) {
                        let (x, y, z) = (v[0], v[1], v[2]);
                        pos.push([
                            (x * m[0] + y * m[4] + z * m[8] + m[12]) as f32,
                            (x * m[1] + y * m[5] + z * m[9] + m[13]) as f32,
                            (x * m[2] + y * m[6] + z * m[10] + m[14]) as f32,
                        ]);
                    }
                    let h = (first, pos.len() as u32 - first);
                    have.insert(pa, h);
                    h
                }
            };
            let ii: Vec<u32> = match prim.get("indices") {
                Json::Null => (first..first + n).collect(),
                ia => read_acc(ia.num() as usize, 1).ok_or(false)?.iter().map(|i| first.saturating_add(*i as u32)).collect(),
            };
            read += ii.len();
            if read > 9 * MAX_TRIS {
                return Err(true);
            }
            match mode {
                // (whole triangles only: a count of 4 would shift every later one, and the
                // normals would reach past the end of the faces)
                4 => idx.extend_from_slice(&ii[..ii.len() / 3 * 3]),
                // (every other triangle of a strip runs the other way round; one with a point
                // twice only leads on to the next)
                5 => {
                    for (k, t) in ii.windows(3).enumerate().filter(|(_, t)| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]) {
                        idx.extend_from_slice(&if k % 2 == 0 { [t[0], t[1], t[2]] } else { [t[1], t[0], t[2]] });
                    }
                }
                _ => {
                    for t in ii.get(1..).unwrap_or(&[]).windows(2) {
                        idx.extend_from_slice(&[ii[0], t[0], t[1]]);
                    }
                }
            }
            // stop while collecting: a mesh used by many nodes could fill memory first
            if idx.len() / 3 > MAX_TRIS || pos.len() > 3 * MAX_TRIS {
                return Err(true);
            }
        }
        Ok(())
    };
    let why = |big: bool| if big { too_big() } else { bad() };
    let scene = &doc.get("scenes").arr().get(doc.get("scene").num() as usize).cloned().unwrap_or(Json::Null);
    let roots: Vec<usize> = scene.get("nodes").arr().iter().map(|n| n.num() as usize).collect();
    if roots.is_empty() || nodes.is_empty() {
        for mi in 0..meshes.len() {
            add_mesh(mi, &IDENT).map_err(why)?;
        }
    } else {
        let mut stack: Vec<(usize, [f64; 16], u32)> = roots.into_iter().map(|n| (n, IDENT, 0)).collect();
        // a node has one parent: each is visited once (a node that is its own child would loop)
        let mut seen = std::collections::HashSet::new();
        while let Some((ni, parent, depth)) = stack.pop() {
            let Some(n) = nodes.get(ni) else { continue };
            if depth > 64 || !seen.insert(ni) {
                continue;
            }
            let m = mul(&local(n), &parent);
            if *n.get("mesh") != Json::Null {
                add_mesh(n.get("mesh").num() as usize, &m).map_err(why)?;
            }
            for c in n.get("children").arr() {
                stack.push((c.num() as usize, m, depth + 1));
            }
        }
    }
    Ok((pos, idx))
}

const IDENT: [f64; 16] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];

/// A node's own transform (column-major, as glTF writes it).
fn local(n: &crate::json::Json) -> [f64; 16] {
    let m = n.get("matrix").arr();
    if m.len() == 16 {
        let mut o = [0.0; 16];
        for (i, v) in m.iter().enumerate() {
            o[i] = v.num();
        }
        return o;
    }
    let v3 = |k: &str, d: f64| {
        let a = n.get(k).arr();
        if a.len() == 3 { [a[0].num(), a[1].num(), a[2].num()] } else { [d; 3] }
    };
    let t = v3("translation", 0.0);
    let s = v3("scale", 1.0);
    let r = n.get("rotation").arr();
    let (x, y, z, w) = if r.len() == 4 { (r[0].num(), r[1].num(), r[2].num(), r[3].num()) } else { (0.0, 0.0, 0.0, 1.0) };
    [
        (1.0 - 2.0 * (y * y + z * z)) * s[0],
        (2.0 * (x * y + z * w)) * s[0],
        (2.0 * (x * z - y * w)) * s[0],
        0.0,
        (2.0 * (x * y - z * w)) * s[1],
        (1.0 - 2.0 * (x * x + z * z)) * s[1],
        (2.0 * (y * z + x * w)) * s[1],
        0.0,
        (2.0 * (x * z + y * w)) * s[2],
        (2.0 * (y * z - x * w)) * s[2],
        (1.0 - 2.0 * (x * x + y * y)) * s[2],
        0.0,
        t[0],
        t[1],
        t[2],
        1.0,
    ]
}

/// a then b (column-major matrices applied to column vectors: b · a)
fn mul(a: &[f64; 16], b: &[f64; 16]) -> [f64; 16] {
    let mut o = [0.0; 16];
    for c in 0..4 {
        for r in 0..4 {
            o[c * 4 + r] = (0..4).map(|k| b[k * 4 + r] * a[c * 4 + k]).sum();
        }
    }
    o
}

/// "%20" and the like in a file name of a glTF.
/// Whether a path from a model file stays in the model's folder: plain names only, no drive,
/// no root, no network path, no "..".
fn beside(rel: &str) -> bool {
    use std::path::Component;
    let p = Path::new(rel);
    !rel.is_empty() && p.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() && s.is_char_boundary(i + 3) {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn base64(s: &str) -> Vec<u8> {
    let val = |c: u8| match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' | b'-' => Some(62),
        b'/' | b'_' => Some(63),
        _ => None,
    };
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes().filter_map(val) {
        acc = acc << 6 | c as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

// ---------- drawing ----------

use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::{D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_PROPERTIES1, ID2D1Bitmap1, ID2D1DeviceContext};
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::IDXGISurface;
use windows::core::{Interface, PCSTR, s};

const HLSL: &str = r#"
cbuffer C : register(b0) { row_major float4x4 mvp; row_major float4x4 world; float4 base; float4 light; };
// centroid: at the edge of a face the values are taken inside it, not at the pixel centre
// (which may lie outside, where thin faces give wild normals: sparkling dots)
struct V { float4 p : SV_Position; centroid float3 w : TEXCOORD0; centroid float3 n : NORMAL; };
V vs(float3 p : POSITION, float3 n : NORMAL) {
    V o; o.p = mul(float4(p, 1), mvp); o.w = mul(float4(p, 1), world).xyz; o.n = mul(float4(n, 0), world).xyz; return o;
}
float4 ps(V i, bool front : SV_IsFrontFace) : SV_Target {
    // the side the camera sees: inside walls and bad winding are lit like the outside
    float3 n = normalize(i.n);
    if (!front) n = -n;
    float d = saturate(dot(n, light.xyz));
    float back = saturate(dot(n, normalize(float3(0.6, -0.3, -0.4)))) * 0.18;
    // where the normal changes from pixel to pixel (tiny faces far away), the shine widens
    // and fades instead of sparkling
    float3 dn = abs(ddx(n)) + abs(ddy(n));
    float rough = saturate(dot(dn, dn) * 6);
    float3 h = normalize(light.xyz + float3(0, 0, -1));
    float s = pow(saturate(dot(n, h)), lerp(48, 6, rough)) * lerp(0.22, 0.03, rough);
    float rim = pow(1 - saturate(-n.z), 3) * 0.12 * (1 - rough);
    return float4(base.rgb * (0.26 + 0.70 * d + back) + s + rim, 1);
}
"#;

#[repr(C)]
struct Consts {
    mvp: [f32; 16],
    world: [f32; 16],
    base: [f32; 4],
    light: [f32; 4],
}

pub struct Gpu {
    device: usize,
    vb: ID3D11Buffer,
    ib: ID3D11Buffer,
    count: u32,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    layout: ID3D11InputLayout,
    cb: ID3D11Buffer,
    rs: ID3D11RasterizerState,
    ds: ID3D11DepthStencilState,
    target: Option<Target>,
    /// what the texture shows now: no new frame for the same view
    shown: Option<[f32; 7]>,
}

struct Target {
    w: u32,
    h: u32,
    rtv: ID3D11RenderTargetView,
    dsv: ID3D11DepthStencilView,
    pub bmp: ID2D1Bitmap1,
}

fn compile(entry: PCSTR, target: PCSTR) -> windows::core::Result<ID3DBlob> {
    let mut code: Option<ID3DBlob> = None;
    let mut err: Option<ID3DBlob> = None;
    unsafe {
        let r = D3DCompile(HLSL.as_ptr() as _, HLSL.len(), PCSTR::null(), None, None, entry, target, 1 << 15, 0, &mut code, Some(&mut err));
        if let (Err(e), Some(m)) = (&r, &err) {
            let msg = String::from_utf8_lossy(std::slice::from_raw_parts(m.GetBufferPointer() as *const u8, m.GetBufferSize()));
            util::trace(&format!("Shader: {msg}"));
            return Err(e.clone());
        }
        r?;
    }
    code.ok_or_else(|| windows::core::Error::from_hresult(windows::core::HRESULT(-1)))
}

fn blob(b: &ID3DBlob) -> &[u8] {
    unsafe { std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()) }
}

impl Gpu {
    pub fn new(d3d: &ID3D11Device, mesh: &Mesh) -> windows::core::Result<Gpu> {
        unsafe {
            let buffer = |bytes: &[u8], bind: D3D11_BIND_FLAG| -> windows::core::Result<ID3D11Buffer> {
                let desc = D3D11_BUFFER_DESC { ByteWidth: bytes.len() as u32, Usage: D3D11_USAGE_IMMUTABLE, BindFlags: bind.0 as u32, ..Default::default() };
                let data = D3D11_SUBRESOURCE_DATA { pSysMem: bytes.as_ptr() as _, ..Default::default() };
                let mut b = None;
                d3d.CreateBuffer(&desc, Some(&data), Some(&mut b))?;
                b.ok_or_else(|| windows::core::Error::from_hresult(windows::core::HRESULT(-1)))
            };
            let mut verts: Vec<f32> = Vec::with_capacity(mesh.pos.len() * 6);
            for (p, n) in mesh.pos.iter().zip(&mesh.nrm) {
                verts.extend_from_slice(&[p[0], p[1], p[2], n[0], n[1], n[2]]);
            }
            let vb = buffer(std::slice::from_raw_parts(verts.as_ptr() as *const u8, verts.len() * 4), D3D11_BIND_VERTEX_BUFFER)?;
            drop(verts);
            let ib = buffer(std::slice::from_raw_parts(mesh.idx.as_ptr() as *const u8, mesh.idx.len() * 4), D3D11_BIND_INDEX_BUFFER)?;
            let vsb = compile(s!("vs"), s!("vs_4_0"))?;
            let psb = compile(s!("ps"), s!("ps_4_0"))?;
            let mut vs = None;
            d3d.CreateVertexShader(blob(&vsb), None, Some(&mut vs))?;
            let mut ps = None;
            d3d.CreatePixelShader(blob(&psb), None, Some(&mut ps))?;
            let el = [D3D11_INPUT_ELEMENT_DESC {
                SemanticName: s!("POSITION"),
                SemanticIndex: 0,
                Format: DXGI_FORMAT_R32G32B32_FLOAT,
                InputSlot: 0,
                AlignedByteOffset: 0,
                InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            },
            D3D11_INPUT_ELEMENT_DESC {
                SemanticName: s!("NORMAL"),
                SemanticIndex: 0,
                Format: DXGI_FORMAT_R32G32B32_FLOAT,
                InputSlot: 0,
                AlignedByteOffset: 12,
                InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            }];
            let mut layout = None;
            d3d.CreateInputLayout(&el, blob(&vsb), Some(&mut layout))?;
            let cbd = D3D11_BUFFER_DESC { ByteWidth: std::mem::size_of::<Consts>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
            let mut cb = None;
            d3d.CreateBuffer(&cbd, None, Some(&mut cb))?;
            let rsd = D3D11_RASTERIZER_DESC {
                FillMode: D3D11_FILL_SOLID,
                CullMode: D3D11_CULL_NONE,
                DepthClipEnable: true.into(),
                ..Default::default()
            };
            let mut rs = None;
            d3d.CreateRasterizerState(&rsd, Some(&mut rs))?;
            let dsd = D3D11_DEPTH_STENCIL_DESC { DepthEnable: true.into(), DepthWriteMask: D3D11_DEPTH_WRITE_MASK_ALL, DepthFunc: D3D11_COMPARISON_LESS, ..Default::default() };
            let mut ds = None;
            d3d.CreateDepthStencilState(&dsd, Some(&mut ds))?;
            let none = || windows::core::Error::from_hresult(windows::core::HRESULT(-1));
            Ok(Gpu {
                device: d3d.as_raw() as usize,
                vb,
                ib,
                count: mesh.idx.len() as u32,
                vs: vs.ok_or_else(none)?,
                ps: ps.ok_or_else(none)?,
                layout: layout.ok_or_else(none)?,
                cb: cb.ok_or_else(none)?,
                rs: rs.ok_or_else(none)?,
                ds: ds.ok_or_else(none)?,
                target: None,
                shown: None,
            })
        }
    }

    pub fn same_device(&self, d3d: &ID3D11Device) -> bool {
        self.device == d3d.as_raw() as usize
    }

    pub fn bitmap(&self) -> Option<&ID2D1Bitmap1> {
        self.target.as_ref().map(|t| &t.bmp)
    }

    fn ensure_target(&mut self, d3d: &ID3D11Device, d2d: &ID2D1DeviceContext, w: u32, h: u32) -> windows::core::Result<()> {
        if self.target.as_ref().is_some_and(|t| t.w == w && t.h == h) {
            return Ok(());
        }
        self.target = None;
        self.shown = None;
        unsafe {
            // no MSAA: some drivers leave single samples open between faces (dark dots);
            // the frame is drawn at twice the size instead and made smaller when shown
            let tex = |format: DXGI_FORMAT, bind: u32| -> windows::core::Result<ID3D11Texture2D> {
                let d = D3D11_TEXTURE2D_DESC {
                    Width: w,
                    Height: h,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: format,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: bind,
                    CPUAccessFlags: 0,
                    MiscFlags: 0,
                };
                let mut t = None;
                d3d.CreateTexture2D(&d, None, Some(&mut t))?;
                t.ok_or_else(|| windows::core::Error::from_hresult(windows::core::HRESULT(-1)))
            };
            let color = tex(DXGI_FORMAT_B8G8R8A8_UNORM, (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32)?;
            let depth = tex(DXGI_FORMAT_D24_UNORM_S8_UINT, D3D11_BIND_DEPTH_STENCIL.0 as u32)?;
            let mut rtv = None;
            d3d.CreateRenderTargetView(&color, None, Some(&mut rtv))?;
            let mut dsv = None;
            d3d.CreateDepthStencilView(&depth, None, Some(&mut dsv))?;
            let surf: IDXGISurface = color.cast()?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
                colorContext: std::mem::ManuallyDrop::new(None),
            };
            let bmp = d2d.CreateBitmapFromDxgiSurface(&surf, Some(&props))?;
            let none = || windows::core::Error::from_hresult(windows::core::HRESULT(-1));
            self.target = Some(Target { w, h, rtv: rtv.ok_or_else(none)?, dsv: dsv.ok_or_else(none)?, bmp });
        }
        Ok(())
    }

    /// Draws the model in `w`×`h` pixels from this view (turn, tilt, zoom, shift).
    #[allow(clippy::too_many_arguments)]
    pub fn render(&mut self, d3d: &ID3D11Device, d2d: &ID2D1DeviceContext, w: u32, h: u32, yaw: f32, pitch: f32, zoom: f32, pan: (f32, f32)) -> windows::core::Result<()> {
        // supersampling: twice the size each way, within what textures may be
        let ss = if w.max(h) * 2 <= 8192 { 2 } else { 1 };
        let (w, h) = (w.max(1) * ss, h.max(1) * ss);
        self.ensure_target(d3d, d2d, w, h)?;
        let key = [w as f32, h as f32, yaw, pitch, zoom, pan.0, pan.1];
        if self.shown == Some(key) {
            return Ok(());
        }
        let Some(t) = &self.target else { return Ok(()) };
        let aspect = w as f32 / h.max(1) as f32;
        let world = mat_mul(&rot_y(yaw), &rot_x(pitch));
        let dist = 3.4 * aspect.recip().max(1.0) / zoom;
        let view = translate(pan.0 * dist * 0.4, pan.1 * dist * 0.4, dist);
        let proj = perspective(35f32.to_radians(), aspect, 0.02 * dist.min(1.0), dist + 4.0);
        let mvp = mat_mul(&mat_mul(&world, &view), &proj);
        let l = [-0.45f32, 0.6, -0.66];
        let ln = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
        let c = Consts { mvp, world, base: [0.74, 0.77, 0.83, 1.0], light: [l[0] / ln, l[1] / ln, l[2] / ln, 0.0] };
        unsafe {
            let ctx = d3d.GetImmediateContext()?;
            ctx.UpdateSubresource(&self.cb, 0, None, &c as *const Consts as _, 0, 0);
            ctx.OMSetRenderTargets(Some(&[Some(t.rtv.clone())]), &t.dsv);
            ctx.ClearRenderTargetView(&t.rtv, &[0.0, 0.0, 0.0, 0.0]);
            ctx.ClearDepthStencilView(&t.dsv, D3D11_CLEAR_DEPTH.0 as u32, 1.0, 0);
            ctx.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: w as f32, Height: h as f32, MinDepth: 0.0, MaxDepth: 1.0 }]));
            ctx.RSSetState(&self.rs);
            ctx.OMSetDepthStencilState(&self.ds, 0);
            ctx.OMSetBlendState(None, None, 0xFFFF_FFFF);
            ctx.IASetInputLayout(&self.layout);
            ctx.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            let stride = 24u32;
            let offset = 0u32;
            ctx.IASetVertexBuffers(0, 1, Some(&Some(self.vb.clone())), Some(&stride), Some(&offset));
            ctx.IASetIndexBuffer(&self.ib, DXGI_FORMAT_R32_UINT, 0);
            ctx.VSSetShader(&self.vs, None);
            ctx.VSSetConstantBuffers(0, Some(&[Some(self.cb.clone())]));
            ctx.PSSetShader(&self.ps, None);
            ctx.PSSetConstantBuffers(0, Some(&[Some(self.cb.clone())]));
            ctx.DrawIndexed(self.count, 0, 0);
            // Direct2D sets up what it needs; nothing of ours may stay bound
            ctx.ClearState();
        }
        self.shown = Some(key);
        Ok(())
    }
}

type M4 = [f32; 16];

fn mat_mul(a: &M4, b: &M4) -> M4 {
    let mut o = [0.0; 16];
    for r in 0..4 {
        for c in 0..4 {
            o[r * 4 + c] = (0..4).map(|k| a[r * 4 + k] * b[k * 4 + c]).sum();
        }
    }
    o
}

fn rot_y(a: f32) -> M4 {
    let (s, c) = a.sin_cos();
    [c, 0., -s, 0., 0., 1., 0., 0., s, 0., c, 0., 0., 0., 0., 1.]
}

fn rot_x(a: f32) -> M4 {
    let (s, c) = a.sin_cos();
    [1., 0., 0., 0., 0., c, s, 0., 0., -s, c, 0., 0., 0., 0., 1.]
}

fn translate(x: f32, y: f32, z: f32) -> M4 {
    [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., x, y, z, 1.]
}

fn perspective(fov: f32, aspect: f32, near: f32, far: f32) -> M4 {
    let h = 1.0 / (fov / 2.0).tan();
    let w = h / aspect;
    let q = far / (far - near);
    [w, 0., 0., 0., 0., h, 0., 0., 0., 0., q, 1., 0., 0., -near * q, 0.]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_model_nobody_waits_for_is_not_read_on() {
        let d = crate::util::test_dir("gimbo-model-stop");
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("gross.stl");
        std::fs::write(&f, vec![0u8; 20 << 20]).unwrap();
        let asked = std::cell::Cell::new(0);
        let still = || {
            asked.set(asked.get() + 1);
            asked.get() < 3
        };
        assert!(super::read(&f, &still).is_none());
        assert_eq!(asked.get(), 3);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn obj_quads_and_negative() {
        let (p, i) = obj("v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf -4 -3 -2 -1\n").unwrap();
        assert_eq!(p.len(), 4);
        assert_eq!(i, vec![0, 1, 2, 0, 2, 3]);
    }
    #[test]
    fn stl_binary() {
        let mut b = vec![0u8; 80];
        b.extend_from_slice(&1u32.to_le_bytes());
        b.extend_from_slice(&[0u8; 12]);
        for v in [[0f32, 0., 0.], [1., 0., 0.], [0., 1., 0.]] {
            for x in v {
                b.extend_from_slice(&x.to_le_bytes());
            }
        }
        b.extend_from_slice(&[0, 0]);
        let (p, i) = stl(&b).unwrap();
        assert_eq!(p[1], [1.0, 0.0, 0.0]);
        assert_eq!(i, vec![0, 1, 2]);
    }
    #[test]
    fn stl_as_other_programs_write_it() {
        let text = b"solid Geh\xe4use\nFACET NORMAL 0 0 1\nOUTER LOOP\nVERTEX 0 0 0\nvertex 1 0 0\nVertex 0 1 0\nendloop\nendfacet\nendsolid\n";
        assert_eq!(stl(text).unwrap().1, vec![0, 1, 2]);
        let mut b = vec![0u8; 80];
        b.extend_from_slice(&1u32.to_le_bytes());
        b.extend_from_slice(&[0u8; 12]);
        for x in [0f32, 0., 0., 100., 0., 0., 0., 50., 10.] {
            b.extend_from_slice(&x.to_le_bytes());
        }
        // (attribute bytes of the triangle, then two that belong to nothing)
        b.extend_from_slice(&[0; 4]);
        let (p, i) = stl(&b).unwrap();
        assert_eq!((p.len(), i.len()), (3, 3));
        // the size as in the file: X × Y × Z
        assert_eq!(build("STL", p, i, true, &|| true).unwrap().unwrap().dims, [100.0, 50.0, 10.0]);
    }
    #[test]
    fn a_notched_face_keeps_its_notch() {
        let u = [[0, 0], [3, 0], [3, 3], [2, 3], [2, 1], [1, 1], [1, 3], [0, 3]];
        // lying in each plane, and wound both ways
        for turned in 0..3 {
            for back in [false, true] {
                let mut t = String::new();
                for [x, y] in u {
                    let mut p = [x, y, 0];
                    p.rotate_right(turned);
                    t += &format!("v {} {} {}\n", p[0], p[1], p[2]);
                }
                t += if back { "f 8 7 6 5 4 3 2 1\n" } else { "f 1 2 3 4 5 6 7 8\n" };
                let (_, idx) = obj(&t).unwrap();
                assert_eq!(idx.len(), 18);
                let mut area = 0.0;
                for f in idx.chunks_exact(3) {
                    let [a, b, c] = [f[0], f[1], f[2]].map(|i| u[i as usize].map(|v| v as f64));
                    let s = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                    area += s(a, b, c).abs() / 2.0;
                    let q = [1.9, 2.5];
                    let side = [s(a, b, q), s(b, c, q), s(c, a, q)];
                    assert!(side.iter().any(|v| *v > 0.0) && side.iter().any(|v| *v < 0.0), "{f:?}");
                }
                assert_eq!(area, 7.0);
            }
        }
        // a frame, cut open from corner 1 to 5: the hole stays open
        let (p, idx) = obj("v 0 0 0\nv 3 0 0\nv 3 3 0\nv 0 3 0\nv 1 1 0\nv 2 1 0\nv 2 2 0\nv 1 2 0\nf 1 2 3 4 1 5 8 7 6 5\n").unwrap();
        let mut area = 0.0;
        for f in idx.chunks_exact(3) {
            let [a, b, c] = [f[0], f[1], f[2]].map(|i| p[i as usize]);
            let s = |a: [f32; 3], b: [f32; 3], c: [f32; 3]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            area += s(a, b, c) / 2.0;
            let q = [1.4, 1.6, 0.0];
            assert!([s(a, b, q), s(b, c, q), s(c, a, q)].iter().any(|v| *v < 0.0), "{f:?}");
        }
        assert_eq!(area, 8.0);
        // no end of corners: a fan once the work is used up
        let many: Vec<u32> = (0..8).collect();
        let (mut idx, mut work) = (Vec::new(), 0);
        cut_face(&many, &[[0.0; 3]; 8], &mut idx, &mut work);
        assert_eq!(idx.len(), 18);
    }
    #[test]
    fn obj_comments_and_long_lines() {
        let v = "v 0 0 0\nv 1 0 0 # rechts\nv 1 1 0\nv 0 1 0\nv -1 0.5 0\n";
        assert_eq!(obj(&format!("{v}f 1 2 3 # Deckel\n")).unwrap().1, vec![0, 1, 2]);
        assert_eq!(obj(&format!("{v}f 1 2 3 \\\n4 5\n")).unwrap().1.len(), 9);
        assert_eq!(obj(&format!("{v}f 1 2 3 \\\r\n4 5\r\n")).unwrap().1.len(), 9);
    }
    #[test]
    fn ply_ascii() {
        let t = b"ply\nformat ascii 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n0 0 0\n1 0 0\n0 1 0\n3 0 1 2\n";
        let (p, i) = ply(t).unwrap();
        assert_eq!(p.len(), 3);
        assert_eq!(i, vec![0, 1, 2]);
    }
    #[test]
    fn huge_counts_fail_quietly() {
        // a broken file must give "cannot be read", not end the program
        let t = b"ply\nformat ascii 1.0\nelement face 1\nproperty list double int vertex_indices\nend_header\n1e18 0 1 2\n";
        assert!(ply(t).is_none());
        let g = br#"{"buffers":[{"uri":"data:application/octet-stream;base64,AAAA"}],"bufferViews":[{"buffer":0}],"accessors":[{"bufferView":0,"componentType":5126,"count":1e18}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
        assert!(gltf(g, Path::new("x.gltf")).is_err());
        // an element without properties asking for 4 billion items
        assert!(ply(b"ply\nformat ascii 1.0\nelement vertex 4000000000\nend_header\n").is_none());
        assert!(ply(b"ply\nformat binary_little_endian 1.0\nelement vertex 4000000000\nproperty float x\nend_header\n\0\0\0\0").is_none());
        // a node that is its own child twice: once, not 2^64 times
        let tri = "AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA";
        let g = format!(r#"{{"buffers":[{{"uri":"data:application/octet-stream;base64,{tri}"}}],"bufferViews":[{{"buffer":0,"byteLength":36}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}}}}]}}],"nodes":[{{"mesh":0,"children":[0,0]}}],"scenes":[{{"nodes":[0]}}]}}"#);
        let (p, i) = gltf(g.as_bytes(), Path::new("x.gltf")).unwrap();
        assert_eq!((p.len(), i.len()), (3, 3));
        // the same triangle read with a stride of one byte: each byte a vertex, refused
        let g = g.replace(r#""byteLength":36}"#, r#""byteLength":36,"byteStride":1}"#);
        assert!(gltf(g.as_bytes(), Path::new("x.gltf")).is_err());
    }
    #[test]
    fn model_files_stay_beside_the_model() {
        assert!(beside("scene.bin"));
        assert!(beside("./tex/scene.bin"));
        for bad in ["\\\\host\\share\\a.bin", "//host/share/a.bin", "C:/Users/x/secret.bin", "C:secret.bin", "/etc/a.bin", "../a.bin", "tex/../../a.bin", ""] {
            assert!(!beside(bad), "{bad}");
        }
        let g = br#"{"buffers":[{"uri":"%5C%5Chost%5Cshare%5Ca.bin"}],"bufferViews":[{"buffer":0}],"meshes":[]}"#;
        let e = gltf(g, Path::new("C:/m/x.gltf")).unwrap_err();
        assert!(e.contains("außerhalb") || e.contains("outside"), "{e}");
    }
    fn to_base64(bin: &[u8]) -> String {
        const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut o = String::new();
        for c in bin.chunks(3) {
            let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
            for k in 0..4 {
                o.push(if k <= c.len() { T[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
            }
        }
        o
    }

    #[test]
    fn gltf_whole_numbers_strips_and_sparse_points() {
        // four points as 16 bit numbers for 0 to 1, padded to 8 bytes; then a sparse list: point 1
        // of three is (5, 6, 7)
        let mut bin: Vec<u8> = [[0i16, 0, 0, 0], [32767, 0, 0, 0], [0, 32767, 0, 0], [32767, 32767, 0, 0]].iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
        bin.extend([1u8, 0, 0, 0]);
        bin.extend([5f32, 6., 7.].iter().flat_map(|v| v.to_le_bytes()));
        let b64 = to_base64(&bin);
        let head = format!(
            r#"{{"buffers":[{{"uri":"data:application/octet-stream;base64,{b64}"}}],"bufferViews":[{{"buffer":0,"byteLength":32,"byteStride":8}},{{"buffer":0,"byteOffset":32}},{{"buffer":0,"byteOffset":36}}],
            "accessors":[{{"bufferView":0,"componentType":5122,"normalized":true,"count":4,"type":"VEC3"}},{{"componentType":5126,"count":3,"type":"VEC3","sparse":{{"count":1,"indices":{{"bufferView":1,"componentType":5121}},"values":{{"bufferView":2}}}}}}],"#
        );
        let read = |rest: &str| gltf(format!("{head}{rest}").as_bytes(), Path::new("C:/m/x.gltf"));
        // two nodes with the same strip, ten apart: they stay where they are
        let (p, i) = read(r#""meshes":[{"primitives":[{"attributes":{"POSITION":0},"mode":5}]}],"nodes":[{"mesh":0},{"mesh":0,"translation":[10,0,0]}],"scenes":[{"nodes":[0,1]}]}"#).unwrap();
        assert_eq!((p.len(), i.len()), (8, 12));
        let mut xs: Vec<f32> = p.iter().map(|p| p[0]).collect();
        xs.sort_by(f32::total_cmp);
        assert_eq!(xs, [0.0, 0.0, 1.0, 1.0, 10.0, 10.0, 11.0, 11.0]);
        assert_eq!(i[..6], [0, 1, 2, 2, 1, 3]);
        let (_, i) = read(r#""meshes":[{"primitives":[{"attributes":{"POSITION":0},"mode":6}]}]}"#).unwrap();
        assert_eq!(i, [0, 1, 2, 0, 2, 3]);
        let (p, _) = read(r#""meshes":[{"primitives":[{"attributes":{"POSITION":1}}]}]}"#).unwrap();
        assert_eq!(p, [[0.0; 3], [5.0, 6.0, 7.0], [0.0; 3]]);
    }

    #[test]
    fn gltf_that_never_makes_a_triangle_ends_in_time() {
        let part = r#"{"attributes":{"POSITION":0},"indices":1,"mode":5}"#;
        let g = format!(
            r#"{{"accessors":[{{"componentType":5126,"count":1,"type":"VEC3"}},{{"componentType":5125,"count":1000000,"type":"SCALAR"}}],"meshes":[{{"primitives":[{}]}}]}}"#,
            vec![part; 2000].join(",")
        );
        let t = std::time::Instant::now();
        assert!(gltf(g.as_bytes(), Path::new("C:/m/x.gltf")).is_err());
        assert!(t.elapsed().as_secs() < 20);
        // many parts that share a million points are no reason to stop
        let part = r#"{"attributes":{"POSITION":0},"indices":1}"#;
        let g = format!(
            r#"{{"accessors":[{{"componentType":5126,"count":1000000,"type":"VEC3"}},{{"componentType":5125,"count":3,"type":"SCALAR"}}],"meshes":[{{"primitives":[{}]}}]}}"#,
            vec![part; 120].join(",")
        );
        let (p, i) = gltf(g.as_bytes(), Path::new("C:/m/x.gltf")).unwrap();
        assert_eq!((p.len(), i.len()), (1_000_000, 360));
    }

    #[test]
    fn obj_comment_ending_in_a_backslash() {
        let (p, i) = obj("# C:\\x\\\nv 0 0 0\nv 1 0 \\\r\n0\nv 0 1 0\nf 1 2 3\n").unwrap();
        assert_eq!((p.len(), i), (3, vec![0, 1, 2]));
    }

    #[test]
    fn gltf_with_a_broken_index_count_keeps_whole_triangles() {
        // two triangles, indices 4 then 3: the 4th is dropped, the second triangle stays whole
        let pts: Vec<u8> = [0f32, 0., 0., 1., 0., 0., 0., 1., 0.].iter().flat_map(|f| f.to_le_bytes()).collect();
        let mut bin = pts.clone();
        for i in [0u32, 1, 2, 0, 0, 1, 2] {
            bin.extend(i.to_le_bytes());
        }
        let b64 = to_base64(&bin);
        let g = format!(
            r#"{{"buffers":[{{"uri":"data:application/octet-stream;base64,{b64}"}}],"bufferViews":[{{"buffer":0,"byteLength":36}},{{"buffer":0,"byteOffset":36,"byteLength":16}},{{"buffer":0,"byteOffset":52,"byteLength":12}}],
            "accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"}},{{"bufferView":1,"componentType":5125,"count":4,"type":"SCALAR"}},{{"bufferView":2,"componentType":5125,"count":3,"type":"SCALAR"}}],
            "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1}},{{"attributes":{{"POSITION":0}},"indices":2}}]}}],"nodes":[{{"mesh":0}}],"scenes":[{{"nodes":[0]}}]}}"#
        );
        let (pts, idx) = gltf(g.as_bytes(), Path::new("C:/m/x.gltf")).unwrap();
        // (both parts share their points: held once)
        assert_eq!(pts.len(), 3);
        assert_eq!(idx, vec![0, 1, 2, 0, 1, 2]);
        // and the normals of a cut list never reach past the faces
        let _ = creased(&pts, &[0, 1, 2], &|| true);
    }

    #[test]
    fn many_faces_around_one_point_end_in_time() {
        // 300 000 faces around point 0: each corner asking all of them would take hours
        let n = 300_000u32;
        let pos: Vec<[f32; 3]> = (0..n + 2).map(|i| if i == 0 { [0.0; 3] } else { [(i as f32 * 0.01).cos(), (i as f32 * 0.01).sin(), 0.0] }).collect();
        let idx: Vec<u32> = (1..=n).flat_map(|i| [0, i, i + 1]).collect();
        let t = std::time::Instant::now();
        let (_, nrm, out) = creased(&pos, &idx, &|| true).unwrap();
        assert_eq!(out.len(), idx.len());
        assert!(nrm.iter().all(|n| n.iter().all(|v| v.is_finite())));
        assert!(t.elapsed().as_secs() < 20);
        assert!(creased(&pos, &idx, &|| false).is_none());
    }

    #[test]
    fn one_file_named_many_times_is_read_once() {
        let d = crate::util::test_dir("gimbo-gltf-many");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        // one triangle, then 16 MB of nothing
        let mut bin: Vec<u8> = [0f32, 0., 0., 1., 0., 0., 0., 1., 0.].iter().flat_map(|f| f.to_le_bytes()).collect();
        bin.resize(16 << 20, 0);
        std::fs::write(d.join("a.bin"), &bin).unwrap();
        // 300 buffers on it: read each time, 4.8 GB
        let n = 300;
        let buffers = vec![r#"{"uri":"a.bin"}"#; n].join(",");
        let views = (0..n).map(|i| format!(r#"{{"buffer":{i},"byteLength":36}}"#)).collect::<Vec<_>>().join(",");
        let g = format!(
            r#"{{"buffers":[{buffers}],"bufferViews":[{views}],"accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}}}}]}}],"nodes":[{{"mesh":0}}],"scenes":[{{"nodes":[0]}}]}}"#
        );
        let (pts, idx) = gltf(g.as_bytes(), &d.join("m.gltf")).unwrap();
        assert_eq!((pts.len(), idx.len()), (3, 3));
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn base64_plain() {
        assert_eq!(base64("R2ltYm8="), b"Gimbo");
    }
}
