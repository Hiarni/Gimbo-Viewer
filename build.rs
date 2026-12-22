//! Embeds icon, VERSIONINFO and manifest without a resource compiler: writes the COFF `.rsrc`
//! object `windres` / `cvtres` would produce. Works with the GNU and the MSVC toolchain.

use std::path::Path;

const ICON: &str = "assets/GimboViewer.ico";
const MANIFEST: &str = "assets/GimboViewer.manifest";

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const RT_VERSION: u16 = 16;
const RT_MANIFEST: u16 = 24;
/// LANG_NEUTRAL, SUBLANG_NEUTRAL
const LANG: u16 = 0;
/// Unicode (UTF-16) code page in the version info's translation table
const CODEPAGE: u16 = 0x04B0;

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed={ICON}");
    println!("cargo:rerun-if-changed={MANIFEST}");
    println!("cargo:rerun-if-changed=build.rs");

    // the DLLs the program links to come from System32 only, never from the folder it lies in
    // (a planted version.dll next to a portable copy in Downloads would run otherwise)
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }

    let Some((machine, reloc)) = machine() else {
        println!("cargo:warning=windows resources not embedded: unsupported architecture");
        return;
    };
    let mut res: Vec<(u16, u16, Vec<u8>)> = Vec::new();
    match icon(Path::new(ICON)) {
        Ok((images, group)) => {
            res.extend(images.into_iter().enumerate().map(|(i, d)| (RT_ICON, i as u16 + 1, d)));
            res.push((RT_GROUP_ICON, 1, group));
        }
        Err(e) => println!("cargo:warning=icon not embedded: {e}"),
    }
    res.push((RT_VERSION, 1, version_info()));
    match std::fs::read(MANIFEST) {
        Ok(m) => res.push((RT_MANIFEST, 1, m)),
        Err(e) => println!("cargo:warning=manifest not embedded: {e}"),
    }

    let out = Path::new(&std::env::var("OUT_DIR").unwrap()).join("resources.o");
    if let Err(e) = std::fs::write(&out, coff(machine, reloc, &res)) {
        println!("cargo:warning=windows resources not embedded: {e}");
        return;
    }
    // only the executable carries the resources, test binaries have no use for them
    println!("cargo:rustc-link-arg-bins={}", out.display());
}

/// COFF machine and the "address relative to the image base, 32 bit" relocation type.
fn machine() -> Option<(u16, u16)> {
    match std::env::var("CARGO_CFG_TARGET_ARCH").ok()?.as_str() {
        "x86_64" => Some((0x8664, 3)),  // IMAGE_REL_AMD64_ADDR32NB
        "x86" => Some((0x014C, 7)),     // IMAGE_REL_I386_DIR32NB
        "aarch64" => Some((0xAA64, 2)), // IMAGE_REL_ARM64_ADDR32NB
        _ => None,
    }
}

/// The images of an .ico file (each one RT_ICON) and the RT_GROUP_ICON directory that lists them.
fn icon(path: &Path) -> Result<(Vec<Vec<u8>>, Vec<u8>), String> {
    let ico = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let u16_at = |o: usize| ico.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |o: usize| ico.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    if u16_at(0) != Some(0) || u16_at(2) != Some(1) {
        return Err(format!("{} is not an icon file", path.display()));
    }
    let n = u16_at(4).unwrap_or(0) as usize;
    let mut images = Vec::with_capacity(n);
    let mut group = Vec::with_capacity(6 + 14 * n);
    group.extend_from_slice(&[0, 0, 1, 0]);
    group.extend_from_slice(&(n as u16).to_le_bytes());
    for i in 0..n {
        let e = 6 + 16 * i;
        let (size, offset) = (u32_at(e + 8).ok_or("truncated icon")? as usize, u32_at(e + 12).ok_or("truncated icon")? as usize);
        let data = ico.get(offset..offset + size).ok_or("truncated icon image")?;
        images.push(data.to_vec());
        // width, height, colours, reserved, planes, bit count, size: as in the file; then the id
        group.extend_from_slice(&ico[e..e + 12]);
        group.extend_from_slice(&(i as u16 + 1).to_le_bytes());
    }
    Ok((images, group))
}

fn utf16z(s: &str) -> Vec<u8> {
    s.encode_utf16().chain(std::iter::once(0)).flat_map(|c| c.to_le_bytes()).collect()
}

fn pad4(b: &mut Vec<u8>) {
    while b.len() % 4 != 0 {
        b.push(0);
    }
}

/// One node of VS_VERSIONINFO: length, value length, type, key, value, children; each part
/// aligned to 4 bytes. `value_len` counts characters for text values and bytes otherwise.
fn node(key: &str, value: &[u8], value_len: u16, text: bool, children: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0, 0];
    b.extend_from_slice(&value_len.to_le_bytes());
    b.extend_from_slice(&(text as u16).to_le_bytes());
    b.extend_from_slice(&utf16z(key));
    pad4(&mut b);
    b.extend_from_slice(value);
    for c in children {
        pad4(&mut b);
        b.extend_from_slice(c);
    }
    let len = b.len() as u16;
    b[0..2].copy_from_slice(&len.to_le_bytes());
    b
}

fn string(key: &str, value: &str) -> Vec<u8> {
    let v = utf16z(value);
    node(key, &v, (v.len() / 2) as u16, true, &[])
}

fn version_info() -> Vec<u8> {
    let version = env!("CARGO_PKG_VERSION");
    let num = |s: &str| s.parse::<u16>().unwrap_or(0);
    let (major, minor, patch) = (num(env!("CARGO_PKG_VERSION_MAJOR")), num(env!("CARGO_PKG_VERSION_MINOR")), num(env!("CARGO_PKG_VERSION_PATCH")));
    // "1.0.0-beta": Windows marks the file as a pre-release (VS_FF_PRERELEASE)
    let flags: u32 = if env!("CARGO_PKG_VERSION_PRE").is_empty() { 0 } else { 0x2 };
    let ms = (major as u32) << 16 | minor as u32;
    let ls = (patch as u32) << 16;
    // build year for the copyright line, without pulling in a date crate
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let year = 1970 + (secs as f64 / 86400.0 / 365.2425) as u64;

    // VS_FIXEDFILEINFO
    let mut fixed = Vec::with_capacity(52);
    for v in [
        0xFEEF_04BDu32, // signature
        0x0001_0000,    // structure version
        ms,             // file version
        ls,
        ms, // product version
        ls,
        0x3F,        // flags mask
        flags,       // flags
        0x0004_0004, // VOS_NT_WINDOWS32
        1,           // VFT_APP
        0,           // subtype
        0,           // date
        0,
    ] {
        fixed.extend_from_slice(&v.to_le_bytes());
    }

    let copyright = format!("Copyright \u{00A9} {year} Hiarni. GPL-3.0-or-later");
    let strings = [
        ("CompanyName", "Gimbo Viewer"),
        ("FileDescription", "Gimbo Viewer"),
        ("FileVersion", version),
        ("InternalName", "GimboViewer"),
        ("LegalCopyright", copyright.as_str()),
        ("OriginalFilename", "GimboViewer.exe"),
        ("ProductName", "Gimbo Viewer"),
        ("ProductVersion", version),
    ];
    let table: Vec<Vec<u8>> = strings.iter().map(|(k, v)| string(k, v)).collect();
    let string_table = node(&format!("{LANG:04x}{CODEPAGE:04x}"), &[], 0, true, &table);
    let string_info = node("StringFileInfo", &[], 0, true, &[string_table]);
    let mut translation = LANG.to_le_bytes().to_vec();
    translation.extend_from_slice(&CODEPAGE.to_le_bytes());
    let var = node("Translation", &translation, 4, false, &[]);
    let var_info = node("VarFileInfo", &[], 0, true, &[var]);
    node("VS_VERSION_INFO", &fixed, fixed.len() as u16, false, &[string_info, var_info])
}

/// A COFF object with one `.rsrc` section: the resource directory (type → id → language →
/// data entry) followed by the data. The data entries hold image-relative addresses, so each
/// gets a relocation against the section symbol.
fn coff(machine: u16, reloc_type: u16, res: &[(u16, u16, Vec<u8>)]) -> Vec<u8> {
    let mut res: Vec<&(u16, u16, Vec<u8>)> = res.iter().collect();
    res.sort_by_key(|r| (r.0, r.1));
    let mut types: Vec<u16> = res.iter().map(|r| r.0).collect();
    types.dedup();

    let dir = |n: usize| 16 + 8 * n;
    // offsets: root, one directory per type, one language directory per resource, data entries, data
    let root_len = dir(types.len());
    let mut type_off = Vec::new();
    let mut at = root_len;
    for t in &types {
        type_off.push(at);
        at += dir(res.iter().filter(|r| r.0 == *t).count());
    }
    let lang_off: Vec<usize> = (0..res.len()).map(|i| at + i * dir(1)).collect();
    at += res.len() * dir(1);
    let entry_off: Vec<usize> = (0..res.len()).map(|i| at + i * 16).collect();
    at += res.len() * 16;
    let mut data_off = Vec::new();
    for r in &res {
        at = (at + 7) & !7;
        data_off.push(at);
        at += r.2.len();
    }
    let size = (at + 3) & !3;

    let mut s = vec![0u8; size];
    let put16 = |s: &mut Vec<u8>, o: usize, v: u16| s[o..o + 2].copy_from_slice(&v.to_le_bytes());
    let put32 = |s: &mut Vec<u8>, o: usize, v: u32| s[o..o + 4].copy_from_slice(&v.to_le_bytes());
    // IMAGE_RESOURCE_DIRECTORY with id entries only: counts at +12 (named) and +14 (ids)
    let header = |s: &mut Vec<u8>, o: usize, n: usize| put16(s, o + 14, n as u16);
    const SUBDIR: u32 = 0x8000_0000;

    header(&mut s, 0, types.len());
    for (i, t) in types.iter().enumerate() {
        put32(&mut s, 16 + 8 * i, *t as u32);
        put32(&mut s, 16 + 8 * i + 4, type_off[i] as u32 | SUBDIR);
        let ids: Vec<usize> = (0..res.len()).filter(|&k| res[k].0 == *t).collect();
        header(&mut s, type_off[i], ids.len());
        for (j, &k) in ids.iter().enumerate() {
            put32(&mut s, type_off[i] + 16 + 8 * j, res[k].1 as u32);
            put32(&mut s, type_off[i] + 16 + 8 * j + 4, lang_off[k] as u32 | SUBDIR);
        }
    }
    let mut relocs = Vec::new();
    for (k, r) in res.iter().enumerate() {
        header(&mut s, lang_off[k], 1);
        put32(&mut s, lang_off[k] + 16, LANG as u32);
        put32(&mut s, lang_off[k] + 20, entry_off[k] as u32);
        // IMAGE_RESOURCE_DATA_ENTRY: address (relocated), size, code page, reserved
        put32(&mut s, entry_off[k], data_off[k] as u32);
        put32(&mut s, entry_off[k] + 4, r.2.len() as u32);
        relocs.push(entry_off[k] as u32);
        s[data_off[k]..data_off[k] + r.2.len()].copy_from_slice(&r.2);
    }

    let raw_at = 20 + 40;
    let reloc_at = raw_at + size;
    let sym_at = reloc_at + 10 * relocs.len();
    let mut o = Vec::with_capacity(sym_at + 18 + 4);
    // IMAGE_FILE_HEADER
    o.extend_from_slice(&machine.to_le_bytes());
    o.extend_from_slice(&1u16.to_le_bytes()); // sections
    o.extend_from_slice(&0u32.to_le_bytes()); // time stamp: reproducible
    o.extend_from_slice(&(sym_at as u32).to_le_bytes());
    o.extend_from_slice(&1u32.to_le_bytes()); // symbols
    o.extend_from_slice(&0u16.to_le_bytes()); // optional header
    o.extend_from_slice(&0u16.to_le_bytes()); // characteristics
    // IMAGE_SECTION_HEADER
    o.extend_from_slice(b".rsrc\0\0\0");
    o.extend_from_slice(&0u32.to_le_bytes()); // virtual size
    o.extend_from_slice(&0u32.to_le_bytes()); // virtual address
    o.extend_from_slice(&(size as u32).to_le_bytes());
    o.extend_from_slice(&(raw_at as u32).to_le_bytes());
    o.extend_from_slice(&(reloc_at as u32).to_le_bytes());
    o.extend_from_slice(&0u32.to_le_bytes()); // line numbers
    o.extend_from_slice(&(relocs.len() as u16).to_le_bytes());
    o.extend_from_slice(&0u16.to_le_bytes());
    // initialized data, 4-byte aligned, readable
    o.extend_from_slice(&0x4030_0040u32.to_le_bytes());
    o.extend_from_slice(&s);
    for r in relocs {
        o.extend_from_slice(&r.to_le_bytes());
        o.extend_from_slice(&0u32.to_le_bytes()); // symbol 0: the section
        o.extend_from_slice(&reloc_type.to_le_bytes());
    }
    // the section symbol
    o.extend_from_slice(b".rsrc\0\0\0");
    o.extend_from_slice(&0u32.to_le_bytes()); // value
    o.extend_from_slice(&1i16.to_le_bytes()); // section number
    o.extend_from_slice(&0u16.to_le_bytes()); // type
    o.push(3); // IMAGE_SYM_CLASS_STATIC
    o.push(0); // aux symbols
    o.extend_from_slice(&4u32.to_le_bytes()); // empty string table
    o
}
