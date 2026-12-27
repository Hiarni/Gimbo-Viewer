//! Small pictures for the film strip, the recent list and album covers, from the Explorer
//! thumbnail cache (IShellItemImageFactory): already there for most files, works for videos and
//! songs with embedded covers too.

use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex};

use windows::Win32::Foundation::{HWND, LPARAM, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDIBits, GetObjectW, HBITMAP, HGDIOBJ,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF, SIIGBF_BIGGERSIZEOK, SIIGBF_THUMBNAILONLY};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::util::WStr;

pub struct Thumb {
    pub path: PathBuf,
    pub size: u32,
    pub w: u32,
    pub h: u32,
    /// premultiplied BGRA, top-down
    pub pixels: Vec<u8>,
    pub opaque: bool,
}

pub enum ThumbResult {
    Done(Thumb),
    /// no picture; for an SVG its bytes (read here, drawn by the window)
    Failed(PathBuf, u32, Option<Vec<u8>>),
}

struct Q {
    /// newest request first: what is on screen now matters most
    jobs: Mutex<Vec<(PathBuf, u32)>>,
    cv: Condvar,
}

pub struct Thumbs {
    q: Arc<Q>,
}

impl Thumbs {
    pub fn new(hwnd: HWND, tx: Sender<ThumbResult>, msg: u32) -> Thumbs {
        let q = Arc::new(Q { jobs: Mutex::new(Vec::new()), cv: Condvar::new() });
        let qq = q.clone();
        let h = hwnd.0 as isize;
        std::thread::Builder::new().name("thumbs".into()).spawn(move || worker(qq, tx, h, msg)).ok();
        Thumbs { q }
    }

    /// Queues a thumbnail (the newest is made first). Returns the job the full queue gave up,
    /// so the window can ask for it again when it still shows it.
    pub fn request(&self, path: PathBuf, size: u32) -> Option<(PathBuf, u32)> {
        let dropped = push_job(&mut self.q.jobs.lock().unwrap(), path, size);
        self.q.cv.notify_one();
        dropped
    }

    /// A thumbnail still waiting is made next. Whether it was waiting (else it is being made just
    /// now, or was never asked for).
    pub fn raise(&self, path: &std::path::Path, size: u32) -> bool {
        raise_job(&mut self.q.jobs.lock().unwrap(), path, size)
    }

    pub fn clear(&self) {
        self.q.jobs.lock().unwrap().clear();
    }
}

/// Size of a song's cover (not a multiple of 64, so never one of the overview's thumbnails).
pub const COVER_PX: u32 = 600;

const QUEUE: usize = 96;
/// What the overview asks for at a time: the rest is for the film strip and a song's cover.
pub const AT_ONCE: usize = QUEUE - 16;

fn push_job(j: &mut Vec<(PathBuf, u32)>, path: PathBuf, size: u32) -> Option<(PathBuf, u32)> {
    j.retain(|(p, s)| !(p == &path && *s == size));
    j.push((path, size));
    // nobody scrolls through more than this before the strip settles
    (j.len() > QUEUE).then(|| j.remove(0))
}

fn raise_job(j: &mut Vec<(PathBuf, u32)>, path: &std::path::Path, size: u32) -> bool {
    let Some(i) = j.iter().position(|(p, s)| *s == size && p == path) else { return false };
    let job = j.remove(i);
    j.push(job);
    true
}

fn worker(q: Arc<Q>, tx: Sender<ThumbResult>, hwnd: isize, msg: u32) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    loop {
        let (path, size) = {
            let mut j = q.jobs.lock().unwrap();
            loop {
                if let Some(x) = j.pop() {
                    break x;
                }
                j = q.cv.wait(j).unwrap();
            }
        };
        // songs without an embedded cover: the folder's cover picture
        let t = load(&path, size, false)
            // (and a song's cover, also from a video file that holds only sound)
            .or_else(|| (size == COVER_PX || crate::media::kind_of(&path) == crate::media::Kind::Audio).then(|| folder_cover(&path).and_then(|c| load(&c, size, false))).flatten())
            // a RAW Windows has no codec for: the camera's own preview inside
            .or_else(|| raw_thumb(&path, size))
            // answered for the file asked about, also when the picture is its folder's cover
            .map(|mut t| {
                t.path = path.clone();
                t
            });
        let r = match t {
            Some(t) => ThumbResult::Done(t),
            None => {
                // drawn in the window's thread: a large one (a map of many MB) would hold it up
                // for seconds, it gets its symbol instead
                const SVG_MAX: u64 = 2 << 20;
                let svg = (crate::media::kind_of(&path) == crate::media::Kind::Svg && std::fs::metadata(&path).is_ok_and(|m| m.len() <= SVG_MAX))
                    .then(|| std::fs::read(&path).ok().map(|d| crate::docs::gunzip(&d).unwrap_or(d)))
                    .flatten()
                    .filter(|d| d.len() as u64 <= 4 * SVG_MAX);
                ThumbResult::Failed(path, size, svg)
            }
        };
        if tx.send(r).is_err() {
            return;
        }
        unsafe {
            let _ = PostMessageW(Some(HWND(hwnd as *mut _)), msg, WPARAM(0), LPARAM(0));
        }
    }
}

pub(crate) fn raw_thumb(path: &std::path::Path, size: u32) -> Option<Thumb> {
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    let bytes = crate::decode::raw_preview(path)?;
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let st = f.CreateStream().ok()?;
        st.InitializeFromMemory(&bytes).ok()?;
        let dec = f.CreateDecoderFromStream(&st, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
        let frame = dec.GetFrame(0).ok()?;
        let (mut w, mut h) = (0u32, 0u32);
        frame.GetSize(&mut w, &mut h).ok()?;
        let s = size as f32 / w.max(h).max(1) as f32;
        let (tw, th) = (((w as f32 * s) as u32).max(1), ((h as f32 * s) as u32).max(1));
        let sc = f.CreateBitmapScaler().ok()?;
        sc.Initialize(&frame, tw, th, WICBitmapInterpolationModeFant).ok()?;
        let conv = f.CreateFormatConverter().ok()?;
        // upright, as the picture itself is shown
        let up = crate::decode::upright(&f, windows::core::Interface::cast(&sc).ok()?, crate::decode::orientation(&frame)).ok()?;
        let (mut tw, mut th) = (0u32, 0u32);
        up.GetSize(&mut tw, &mut th).ok()?;
        conv.Initialize(&up, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let mut px = vec![0u8; (tw * th * 4) as usize];
        conv.CopyPixels(std::ptr::null(), tw * 4, &mut px).ok()?;
        Some(Thumb { path: path.to_path_buf(), size, w: tw, h: th, pixels: px, opaque: true })
    }
}

/// cover.jpg, folder.jpg … beside a song.
pub fn folder_cover(song: &std::path::Path) -> Option<PathBuf> {
    let dir = song.parent()?;
    ["cover.jpg", "folder.jpg", "front.jpg", "cover.png", "folder.png", "AlbumArtSmall.jpg"].iter().map(|n| dir.join(n)).find(|p| p.is_file())
}

/// Thumbnail (or, with `icon_ok`, the file icon) at about `size` pixels.
pub fn load(path: &std::path::Path, size: u32, icon_ok: bool) -> Option<Thumb> {
    unsafe {
        let w = WStr::plain(path);
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(w.p(), None).ok()?;
        let flags = if icon_ok { SIIGBF_BIGGERSIZEOK } else { SIIGBF(SIIGBF_BIGGERSIZEOK.0 | SIIGBF_THUMBNAILONLY.0) };
        let hbmp = f.GetImage(SIZE { cx: size as i32, cy: size as i32 }, flags).ok()?;
        let t = from_hbitmap(hbmp, path, size);
        let _ = DeleteObject(HGDIOBJ(hbmp.0));
        t
    }
}

unsafe fn from_hbitmap(h: HBITMAP, path: &std::path::Path, size: u32) -> Option<Thumb> {
    let mut bm = BITMAP::default();
    if unsafe { GetObjectW(HGDIOBJ(h.0), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _)) } == 0 {
        return None;
    }
    if bm.bmBitsPixel != 32 || bm.bmWidth <= 0 || bm.bmHeight == 0 {
        return None;
    }
    let (w, hgt) = (bm.bmWidth as u32, bm.bmHeight.unsigned_abs());
    let mut px = vec![0u8; w as usize * hgt as usize * 4];
    // through GDI, not from bmBits: the shell gives a new thumbnail top-down and the same one
    // from its cache bottom-up, with a positive height in the header both times
    let mut bi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(hgt as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let lines = unsafe {
        let dc = CreateCompatibleDC(None);
        let n = GetDIBits(dc, h, 0, hgt, Some(px.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
        let _ = DeleteDC(dc);
        n
    };
    if lines != hgt as i32 {
        return None;
    }
    // photo thumbnails often carry alpha 0 everywhere: that means "no alpha"
    let all_zero = px.chunks_exact(4).all(|p| p[3] == 0);
    let opaque = all_zero || px.chunks_exact(4).all(|p| p[3] == 255);
    if all_zero {
        for p in px.chunks_exact_mut(4) {
            p[3] = 255;
        }
    }
    Some(Thumb { path: path.to_path_buf(), size, w, h: hgt, pixels: px, opaque })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thumbnails_are_the_right_way_up_whatever_the_row_order() {
        use windows::Win32::Graphics::Gdi::CreateDIBSection;
        for height in [3i32, -3] {
            let mut bi = BITMAPINFO::default();
            bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            (bi.bmiHeader.biWidth, bi.bmiHeader.biHeight) = (2, height);
            (bi.bmiHeader.biPlanes, bi.bmiHeader.biBitCount) = (1, 32);
            let mut bits = std::ptr::null_mut();
            unsafe {
                let h = CreateDIBSection(None, &bi, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
                let mem = std::slice::from_raw_parts_mut(bits as *mut u8, 24);
                for (k, p) in mem.chunks_exact_mut(4).enumerate() {
                    // the picture's top row is 10, then 20, 30; half see-through
                    let row = if height > 0 { 2 - k / 2 } else { k / 2 };
                    p.copy_from_slice(&[10 * (row as u8 + 1), 1, 2, 128]);
                }
                let t = from_hbitmap(h, std::path::Path::new("x"), 96).unwrap();
                let _ = DeleteObject(HGDIOBJ(h.0));
                assert_eq!((t.w, t.h, t.opaque), (2, 3, false));
                let rows: Vec<&[u8]> = t.pixels.chunks_exact(8).map(|r| &r[..4]).collect();
                assert_eq!(rows, [[10, 1, 2, 128], [20, 1, 2, 128], [30, 1, 2, 128]], "height {height}");
            }
        }
    }

    #[test]
    fn the_overview_fills_from_the_top() {
        // as the overview asks, frame by frame: the first missing ones, from the last to the first
        let all: Vec<PathBuf> = (0..250).map(|n| PathBuf::from(format!("{n}.jpg"))).collect();
        let (mut j, mut asked, mut made) = (Vec::new(), std::collections::HashSet::new(), Vec::new());
        while made.len() < all.len() {
            let missing: Vec<_> = all.iter().filter(|p| !made.contains(*p)).take(AT_ONCE).collect();
            for p in missing.into_iter().rev() {
                if asked.insert(p.clone()) {
                    assert_eq!(push_job(&mut j, p.clone(), 256), None);
                } else {
                    raise_job(&mut j, p, 256);
                }
            }
            made.push(j.pop().unwrap().0);
        }
        assert_eq!(made, all);
    }

    #[test]
    fn a_full_queue_tells_what_it_gave_up() {
        let mut j = Vec::new();
        for n in 0..96 {
            assert_eq!(push_job(&mut j, PathBuf::from(format!("{n}.jpg")), 256), None);
        }
        // the same picture again only moves to the front
        assert_eq!(push_job(&mut j, PathBuf::from("5.jpg"), 256), None);
        assert_eq!(push_job(&mut j, PathBuf::from("new.jpg"), 256), Some((PathBuf::from("0.jpg"), 256)));
        assert_eq!(j.len(), 96);
        assert_eq!(j.last().unwrap().0, PathBuf::from("new.jpg"));
    }
}
