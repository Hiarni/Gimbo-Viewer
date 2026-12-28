//! Picture decoding on worker threads with WIC (every codec Windows has, including the Store
//! extensions for HEIC, AVIF, JPEG XL, RAW …).
//!
//! Speed: a picture is first decoded at screen size (WIC's scaler uses the JPEG decoder's DCT
//! scaling, so a 50 MP photo costs about what a 4 MP one does); the full resolution follows only
//! when someone zooms in. The neighbours are decoded ahead, so turning the page shows a finished
//! picture.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};

use windows::Win32::Foundation::{GENERIC_READ, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::StructuredStorage::{
    PROPVARIANT, PropVariantClear, PropVariantToDouble, PropVariantToDoubleVector, PropVariantToStringAlloc, PropVariantToUInt16, PropVariantToUInt32,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};
use windows::Win32::System::Variant::VT_FILETIME;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{GUID, Interface, PCWSTR, Result};

use crate::util::{self, WStr};

#[derive(Clone, Debug)]
pub struct Job {
    pub id: u64,
    pub path: PathBuf,
    /// decode no larger than needed to cover this size (pixels); None = full resolution
    pub fit: Option<(u32, u32)>,
    /// largest bitmap side the GPU takes
    pub max_side: u32,
    pub meta: bool,
    pub color: bool,
    pub urgent: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Meta {
    pub format: String,
    pub bits: u32,
    pub profile: String,
    pub camera: String,
    pub lens: String,
    pub exposure: String,
    pub focal: String,
    pub iso: String,
    pub taken: String,
    /// where the photo was taken (latitude, longitude in degrees)
    pub gps: Option<(f64, f64)>,
    /// the short video of a live photo (beside it or inside it), read here off the window thread
    pub live: Option<String>,
}

pub struct Decoded {
    pub id: u64,
    pub path: PathBuf,
    pub w: u32,
    pub h: u32,
    /// size of the whole picture (after EXIF rotation)
    pub full_w: u32,
    pub full_h: u32,
    pub stride: u32,
    pub pixels: Vec<u8>,
    pub opaque: bool,
    /// the best there is: every pixel, or as many as the graphics card takes
    pub is_full: bool,
    /// asked for at full size (not to fit the window)
    pub full_job: bool,
    /// 64 bins each: luma, red, green, blue
    pub hist: Option<Box<[[u32; 64]; 4]>>,
    pub ms: f32,
}

/// whether live photos are looked for (the setting): a picture checked costs a few file
/// lookups, a motion photo one more read
pub static LIVE_PHOTOS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub enum Outcome {
    Done(Decoded),
    /// format and camera details, sent after the pixels (they are not needed for the first frame)
    Meta(PathBuf, Meta),
    /// more than one frame: plays through mpv
    Animated(PathBuf),
    Failed(PathBuf, String),
}

struct Queue {
    jobs: Mutex<VecDeque<Job>>,
    cv: Condvar,
}

pub struct Pool {
    q: Arc<Queue>,
}

impl Pool {
    pub fn new(threads: usize, hwnd: HWND, tx: Sender<Outcome>, msg: u32) -> Pool {
        let q = Arc::new(Queue { jobs: Mutex::new(VecDeque::new()), cv: Condvar::new() });
        let hwnd_v = hwnd.0 as isize;
        for i in 0..threads {
            let q = q.clone();
            let tx = tx.clone();
            std::thread::Builder::new()
                .name(format!("decode-{i}"))
                .spawn(move || worker(q, tx, hwnd_v, msg))
                .ok();
        }
        Pool { q }
    }

    pub fn push(&self, job: Job) {
        let mut j = self.q.jobs.lock().unwrap();
        if job.urgent {
            j.push_front(job);
        } else {
            j.push_back(job);
        }
        drop(j);
        self.q.cv.notify_one();
    }

    /// Drops waiting jobs whose picture is no longer wanted; gives back the ones dropped.
    pub fn retain(&self, keep: impl Fn(&Job) -> bool) -> Vec<Job> {
        let mut q = self.q.jobs.lock().unwrap();
        let mut gone = Vec::new();
        for j in std::mem::take(&mut *q) {
            if keep(&j) {
                q.push_back(j);
            } else {
                gone.push(j);
            }
        }
        gone
    }
}

fn worker(q: Arc<Queue>, tx: Sender<Outcome>, hwnd: isize, msg: u32) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let factory: IWICImagingFactory = match unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) } {
        Ok(f) => f,
        Err(_) => return,
    };
    loop {
        let job = {
            let mut j = q.jobs.lock().unwrap();
            loop {
                if let Some(job) = j.pop_front() {
                    break job;
                }
                j = q.cv.wait(j).unwrap();
            }
        };
        let mut gone = false;
        decode(&factory, &job, &mut |out| {
            gone |= tx.send(out).is_err();
            unsafe {
                let _ = PostMessageW(Some(HWND(hwnd as *mut _)), msg, WPARAM(0), LPARAM(0));
            }
        });
        if gone {
            return;
        }
    }
}

/// A picture named on the command line, decoded from the first millisecond on, while the
/// window and the graphics are still being made.
pub struct Early {
    pub path: PathBuf,
    size_rx: Receiver<Option<(u32, u32)>>,
    hand_tx: Sender<(Sender<Outcome>, isize, u32)>,
}

impl Early {
    /// The picture's size (EXIF-turned), as soon as the header is read.
    pub fn size(&self) -> Option<(u32, u32)> {
        self.size_rx.recv().ok().flatten()
    }

    /// Where the result goes: the app's channel and window. The early job has id 0.
    pub fn hand_over(&self, tx: Sender<Outcome>, hwnd: HWND, msg: u32) {
        let _ = self.hand_tx.send((tx, hwnd.0 as isize, msg));
    }
}

pub fn start_early(path: PathBuf, fit: (u32, u32), color: bool) -> Early {
    let (size_tx, size_rx) = channel();
    let (hand_tx, hand_rx) = channel::<(Sender<Outcome>, isize, u32)>();
    let p = path.clone();
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let Ok(f) = (unsafe { CoCreateInstance::<_, IWICImagingFactory>(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }) else {
            let _ = size_tx.send(None);
            return;
        };
        let _ = size_tx.send(probe_size(&f, &p));
        let job = Job { id: 0, path: p, fit: Some(fit), max_side: 16384, meta: true, color, urgent: true };
        let mut dest: Option<(Sender<Outcome>, isize, u32)> = None;
        decode(&f, &job, &mut |out| {
            if dest.is_none() {
                dest = hand_rx.recv().ok();
            }
            if let Some((tx, hwnd, msg)) = &dest {
                let _ = tx.send(out);
                unsafe {
                    let _ = PostMessageW(Some(HWND(*hwnd as *mut _)), *msg, WPARAM(0), LPARAM(0));
                }
            }
        });
    });
    Early { path, size_rx, hand_tx }
}

/// Picture size without decoding (header only), already turned by the EXIF orientation.
pub fn probe_size(factory: &IWICImagingFactory, path: &Path) -> Option<(u32, u32)> {
    unsafe {
        let w = WStr::new(path);
        let dec = factory.CreateDecoderFromFilename(w.p(), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).ok()?;
        let frame = dec.GetFrame(0).ok()?;
        let (mut fw, mut fh) = (0, 0);
        frame.GetSize(&mut fw, &mut fh).ok()?;
        let o = orientation(&frame);
        Some(if (5..=8).contains(&o) { (fh, fw) } else { (fw, fh) })
    }
}

/// WIC transform for an EXIF orientation (WIC mirrors first, then turns); the one mapping
/// for showing, copying and saving.
pub fn transform_for(o: u16) -> WICBitmapTransformOptions {
    match o {
        2 => WICBitmapTransformFlipHorizontal,
        3 => WICBitmapTransformRotate180,
        4 => WICBitmapTransformFlipVertical,
        5 => WICBitmapTransformOptions(WICBitmapTransformRotate270.0 | WICBitmapTransformFlipHorizontal.0),
        6 => WICBitmapTransformRotate90,
        7 => WICBitmapTransformOptions(WICBitmapTransformRotate90.0 | WICBitmapTransformFlipHorizontal.0),
        8 => WICBitmapTransformRotate270,
        _ => WICBitmapTransformRotate0,
    }
}

/// `src` turned to EXIF orientation `o` (unchanged for 1); for showing, copying and saving.
pub fn upright(f: &IWICImagingFactory, src: IWICBitmapSource, o: u16) -> windows::core::Result<IWICBitmapSource> {
    if o == 1 {
        return Ok(src);
    }
    unsafe {
        // the rotator asks for the source row by row across the whole picture: decoded (and
        // scaled) once into memory first (a turned 12 MP TIFF took 100 s, now under one)
        let cached: IWICBitmapSource = f.CreateBitmapFromSource(&src, WICBitmapCacheOnLoad)?.cast()?;
        let rot = f.CreateBitmapFlipRotator()?;
        rot.Initialize(&cached, transform_for(o))?;
        rot.cast()
    }
}

fn query(frame: &IWICBitmapFrameDecode, name: &str) -> Option<PROPVARIANT> {
    unsafe {
        let r = frame.GetMetadataQueryReader().ok()?;
        let n = util::wide(name);
        let mut v = PROPVARIANT::default();
        r.GetMetadataByName(PCWSTR(n.as_ptr()), &mut v).ok()?;
        Some(v)
    }
}

fn q_u32(frame: &IWICBitmapFrameDecode, name: &str) -> Option<u32> {
    let mut v = query(frame, name)?;
    let r = unsafe { PropVariantToUInt32(&v).ok().or_else(|| PropVariantToUInt16(&v).ok().map(u32::from)) };
    unsafe {
        let _ = PropVariantClear(&mut v);
    }
    r
}

fn q_f64(frame: &IWICBitmapFrameDecode, name: &str) -> Option<f64> {
    let mut v = query(frame, name)?;
    let r = unsafe { PropVariantToDouble(&v).ok() };
    unsafe {
        let _ = PropVariantClear(&mut v);
    }
    r
}

fn q_str(frame: &IWICBitmapFrameDecode, name: &str) -> Option<String> {
    let mut v = query(frame, name)?;
    let r = unsafe {
        PropVariantToStringAlloc(&v).ok().map(|p| {
            let s = util::from_wide_ptr(p.0);
            CoTaskMemFree(Some(p.0 as *const _));
            s
        })
    };
    unsafe {
        let _ = PropVariantClear(&mut v);
    }
    r.map(|s| s.trim().trim_matches('\0').to_string()).filter(|s| !s.is_empty())
}

fn q_date(frame: &IWICBitmapFrameDecode, name: &str) -> Option<String> {
    let mut v = query(frame, name)?;
    let out = unsafe {
        if v.Anonymous.Anonymous.vt == VT_FILETIME {
            let ft = v.Anonymous.Anonymous.Anonymous.filetime;
            let ticks = (ft.dwHighDateTime as u64) << 32 | ft.dwLowDateTime as u64;
            Some(fmt_filetime(ticks))
        } else {
            None
        }
    };
    unsafe {
        let _ = PropVariantClear(&mut v);
    }
    out
}

/// Local date and time of a FILETIME.
pub fn fmt_filetime(ticks: u64) -> String {
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    let ft = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let mut st = SYSTEMTIME::default();
    let mut lt = SYSTEMTIME::default();
    unsafe {
        if FileTimeToSystemTime(&ft, &mut st).is_err() {
            return String::new();
        }
        if SystemTimeToTzSpecificLocalTime(None, &st, &mut lt).is_err() {
            lt = st;
        }
    }
    if util::german() {
        format!("{:02}.{:02}.{} {:02}:{:02}", lt.wDay, lt.wMonth, lt.wYear, lt.wHour, lt.wMinute)
    } else {
        format!("{}-{:02}-{:02} {:02}:{:02}", lt.wYear, lt.wMonth, lt.wDay, lt.wHour, lt.wMinute)
    }
}

/// An exposure time as cameras show it: 1/250 s, 1/3 s, but 0.4 s (no whole part of a second).
fn exposure_time(e: f64) -> String {
    let n = 1.0 / e;
    if e < 0.25 || (e < 0.5 && (n - n.round()).abs() < 0.1) { format!("1/{n:.0} s") } else { format!("{} s", util::dec(e, 1)) }
}

pub(crate) fn orientation(frame: &IWICBitmapFrameDecode) -> u16 {
    q_u32(frame, "System.Photo.Orientation").map(|v| v as u16).filter(|v| (1..=8).contains(v)).unwrap_or(1)
}

/// The orientation the view shows a file in.
pub(crate) fn file_orientation(path: &Path) -> Option<u16> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let w = WStr::new(path);
        let dec = f.CreateDecoderFromFilename(w.p(), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).ok()?;
        Some(orientation(&dec.GetFrame(0).ok()?))
    }
}

fn container_name(g: &GUID) -> Option<&'static str> {
    let list: [(&GUID, &str); 11] = [
        (&GUID_ContainerFormatJpeg, "JPEG"),
        (&GUID_ContainerFormatPng, "PNG"),
        (&GUID_ContainerFormatGif, "GIF"),
        (&GUID_ContainerFormatBmp, "BMP"),
        (&GUID_ContainerFormatTiff, "TIFF"),
        (&GUID_ContainerFormatIco, "ICO"),
        (&GUID_ContainerFormatWebp, "WebP"),
        (&GUID_ContainerFormatHeif, "HEIF"),
        (&GUID_ContainerFormatDds, "DDS"),
        (&GUID_ContainerFormatWmp, "JPEG XR"),
        (&GUID_ContainerFormatRaw, "RAW"),
    ];
    list.iter().find(|(k, _)| *k == g).map(|(_, v)| *v)
}

/// Name of an ICC profile ('desc' tag, v2 text or v4 multi-language).
pub(crate) fn icc_name(icc: &[u8]) -> Option<String> {
    let be32 = |o: usize| icc.get(o..o + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    let count = be32(128)? as usize;
    for i in 0..count.min(64) {
        let e = 132 + i * 12;
        if icc.get(e..e + 4)? != b"desc" {
            continue;
        }
        let (off, len) = (be32(e + 4)? as usize, be32(e + 8)? as usize);
        let tag = icc.get(off..off + len)?;
        match tag.get(0..4)? {
            b"desc" => {
                let n = u32::from_be_bytes(tag.get(8..12)?.try_into().ok()?) as usize;
                let s = tag.get(12..12 + n.saturating_sub(1))?;
                return Some(String::from_utf8_lossy(s).trim_matches(|c: char| c == '\0' || c.is_whitespace()).to_string());
            }
            b"mluc" => {
                // (the length comes first, then where the text starts)
                let (sl, so) = (
                    u32::from_be_bytes(tag.get(20..24)?.try_into().ok()?) as usize,
                    u32::from_be_bytes(tag.get(24..28)?.try_into().ok()?) as usize,
                );
                let s = tag.get(so..so.checked_add(sl)?)?;
                let u: Vec<u16> = s.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
                return Some(String::from_utf16_lossy(&u).trim_matches(|c: char| c == '\0' || c.is_whitespace()).to_string());
            }
            _ => return None,
        }
    }
    None
}

/// Colour transform to sRGB when the picture carries an ICC profile that is not sRGB.
pub fn to_srgb(f: &IWICImagingFactory, path: &Path, frame: &IWICBitmapFrameDecode, src: &IWICBitmapSource, profile: &mut String) -> Option<IWICBitmapSource> {
    let ctx = srgb_source_ctx(f, path, frame, profile)?;
    srgb_transform(f, src, &ctx)
}

/// `src` (the frame, or a smaller copy of it) from the profile `ctx` to sRGB, as BGRA.
fn srgb_transform(f: &IWICImagingFactory, src: &IWICBitmapSource, ctx: &IWICColorContext) -> Option<IWICBitmapSource> {
    unsafe {
        let dst = f.CreateColorContext().ok()?;
        dst.InitializeFromExifColorSpace(1).ok()?;
        let t = f.CreateColorTransformer().ok()?;
        if t.Initialize(src, ctx, &dst, &GUID_WICPixelFormat32bppBGRA).is_ok() {
            return t.cast().ok();
        }
        // Windows refuses 16 bit per channel and palettes: made plain colours first (shown and
        // written with 8 bit anyway; not floating point, that has its own meaning of white)
        let info: IWICPixelFormatInfo2 = f.CreateComponentInfo(&src.GetPixelFormat().ok()?).ok()?.cast().ok()?;
        let kind = info.GetNumericRepresentation().ok()?;
        if kind != WICPixelFormatNumericRepresentationUnsignedInteger && kind != WICPixelFormatNumericRepresentationIndexed {
            return None;
        }
        let plain = f.CreateFormatConverter().ok()?;
        plain.Initialize(src, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let t = f.CreateColorTransformer().ok()?;
        t.Initialize(&plain, ctx, &dst, &GUID_WICPixelFormat32bppBGRA).ok()?;
        t.cast().ok()
    }
}

/// The ICC profile inside a WebP, HEIC or AVIF file: Windows' decoders do not hand it out.
fn icc_in_file(path: &Path) -> Option<Vec<u8>> {
    use std::io::{Read, Seek, SeekFrom};
    const MOST: u64 = 4 << 20;
    let mut f = std::fs::File::open(path).ok()?;
    let mut head = [0u8; 16];
    f.read_exact(&mut head).ok()?;
    if &head[..4] == b"RIFF" && &head[8..16] == b"WEBPVP8X" {
        let mut at = 12u64;
        // the profile stands before the picture
        for _ in 0..8 {
            f.seek(SeekFrom::Start(at)).ok()?;
            f.read_exact(&mut head[..8]).ok()?;
            let len = u32::from_le_bytes(head[4..8].try_into().ok()?) as u64;
            if &head[..4] == b"ICCP" {
                return (len <= MOST).then(|| read_up_to(&mut f, len)).flatten();
            }
            at += 8 + len + len % 2;
        }
        return None;
    }
    if &head[4..8] != b"ftyp" {
        return None;
    }
    let mut at = 0u64;
    for _ in 0..16 {
        f.seek(SeekFrom::Start(at)).ok()?;
        f.read_exact(&mut head[..8]).ok()?;
        let len = u32::from_be_bytes(head[..4].try_into().ok()?) as u64;
        if len < 8 {
            return None;
        }
        if &head[4..8] == b"meta" {
            let meta = (len <= MOST).then(|| read_up_to(&mut f, len - 8)).flatten()?;
            // (version and flags stand before its boxes)
            let ipco = box_in(box_in(meta.get(4..)?, b"iprp", |_| true)?, b"ipco", |_| true)?;
            return box_in(ipco, b"colr", |b| b.starts_with(b"prof") || b.starts_with(b"rICC")).map(|b| b[4..].to_vec());
        }
        at += len;
    }
    None
}

fn read_up_to(f: &mut std::fs::File, len: u64) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut v = Vec::new();
    (f.take(len).read_to_end(&mut v).ok()? as u64 == len).then_some(v)
}

/// The content of the first box `name` in `b` that `fits`.
fn box_in<'a>(mut b: &'a [u8], name: &[u8; 4], fits: impl Fn(&[u8]) -> bool) -> Option<&'a [u8]> {
    while b.len() >= 8 {
        let len = u32::from_be_bytes(b[..4].try_into().ok()?) as usize;
        let body = b.get(8..len)?;
        if &b[4..8] == name && fits(body) {
            return Some(body);
        }
        b = &b[len..];
    }
    None
}

/// The frame's own colour profile when it needs turning into sRGB (none for sRGB and for
/// files without one); its name goes to `profile` either way.
fn srgb_source_ctx(f: &IWICImagingFactory, path: &Path, frame: &IWICBitmapFrameDecode, profile: &mut String) -> Option<IWICColorContext> {
    unsafe {
        let mut n = 0u32;
        if frame.GetColorContexts(&mut [], &mut n).is_err() || n == 0 {
            let icc = icc_in_file(path)?;
            let ctx = f.CreateColorContext().ok()?;
            ctx.InitializeFromMemory(&icc).ok()?;
            return needs_srgb(&icc, profile).then_some(ctx);
        }
        let mut ctxs: Vec<Option<IWICColorContext>> = (0..n).map(|_| f.CreateColorContext().ok()).collect();
        if ctxs.iter().any(|c| c.is_none()) {
            return None;
        }
        frame.GetColorContexts(&mut ctxs, &mut n).ok()?;
        let src_ctx = ctxs.into_iter().flatten().next()?;
        let kind = src_ctx.GetType().ok()?;
        if kind == WICColorContextExifColorSpace {
            let cs = src_ctx.GetExifColorSpace().ok()?;
            *profile = if cs == 1 { "sRGB".into() } else if cs == 2 { "Adobe RGB".into() } else { String::new() };
            return (cs == 2).then_some(src_ctx);
        }
        // asked with no room it says how much is needed, though it reports a failure
        let mut len = 0u32;
        let _ = src_ctx.GetProfileBytes(&mut [], &mut len);
        if len == 0 {
            return None;
        }
        let mut icc = vec![0u8; len as usize];
        src_ctx.GetProfileBytes(&mut icc, &mut len).ok()?;
        needs_srgb(&icc, profile).then_some(src_ctx)
    }
}

/// Whether the colours of this profile are others than sRGB; its name goes to `profile`.
fn needs_srgb(icc: &[u8], profile: &mut String) -> bool {
    let name = icc_name(icc).unwrap_or_default();
    *profile = name.clone();
    !(name.to_ascii_lowercase().contains("srgb") || name.is_empty() && icc.len() < 600)
}

/// The size to decode at: the next power of two (1/2, 1/4, 1/8) that still covers the fit box.
/// JPEG decoders do these steps inside the DCT, nearly for free; anything else is only made
/// smaller when that saves at least half (memory), never above the GPU limit.
fn decode_scale(fit: Option<(u32, u32)>, full_w: u32, full_h: u32, jpeg: bool, max_side: u32) -> f64 {
    let mut s = 1.0f64;
    if let Some((bw, bh)) = fit {
        let need = (bw as f64 / full_w.max(1) as f64).min(bh as f64 / full_h.max(1) as f64);
        while s / 2.0 >= need && s > 1.0 / 8.0 {
            s /= 2.0;
        }
        if !jpeg && s > 0.5 {
            s = 1.0;
        }
    }
    s.min(max_side.max(1024) as f64 / full_w.max(full_h).max(1) as f64)
}

/// A JPEG with zune-jpeg as opaque BGRA, at scale 1, 1/2, 1/4 or 1/8.
fn fast_jpeg(path: &Path, s: f64) -> Option<(Vec<u8>, u32, u32)> {
    use zune_core::bytestream::ZCursor;
    use zune_core::colorspace::ColorSpace;
    use zune_core::options::{DecoderOptions, JpegScale};
    let data = std::fs::read(path).ok()?;
    let scale = if s >= 1.0 {
        None
    } else if s >= 0.499 {
        Some(JpegScale::Half)
    } else if s >= 0.249 {
        Some(JpegScale::Quarter)
    } else {
        Some(JpegScale::Eighth)
    };
    let opts = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::BGRA).jpeg_set_scale(scale).set_strict_mode(false);
    let mut d = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(&data[..]), opts);
    d.decode_headers().ok()?;
    if d.input_colorspace()? != ColorSpace::YCbCr {
        return None;
    }
    let (w, h) = d.output_dimensions()?;
    let mut px = vec![0u8; d.output_buffer_size()?];
    d.decode_into(&mut px).ok()?;
    if px.len() != w * h * 4 {
        return None;
    }
    Some((px, w as u32, h as u32))
}

/// A small JPEG inside another file, as BGRA.
pub(crate) fn jpeg_pixels(b: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    use zune_core::bytestream::ZCursor;
    use zune_core::colorspace::ColorSpace;
    use zune_core::options::DecoderOptions;
    let read = |to: ColorSpace| {
        let mut d = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(b), DecoderOptions::default().jpeg_set_out_colorspace(to).set_strict_mode(false));
        d.decode_headers().ok()?;
        let gray = d.input_colorspace()? == ColorSpace::Luma;
        if gray != (to == ColorSpace::Luma) {
            return None;
        }
        let (w, h) = d.output_dimensions()?;
        // (a head that lies would ask for a GB)
        if w * h > 24_000_000 {
            return None;
        }
        let mut px = vec![0u8; d.output_buffer_size()?];
        d.decode_into(&mut px).ok()?;
        Some((px, w as u32, h as u32))
    };
    if let Some((px, w, h)) = read(ColorSpace::Luma) {
        return (px.len() == w as usize * h as usize).then(|| (px.iter().flat_map(|v| [*v, *v, *v, 255]).collect(), w, h));
    }
    read(ColorSpace::BGRA).filter(|(px, w, h)| px.len() == *w as usize * *h as usize * 4)
}

/// Turned like the photo it belongs to.
pub(crate) fn turned(px: Vec<u8>, w: u32, h: u32, o: u16) -> (Vec<u8>, u32, u32) {
    if (2..=8).contains(&o) { rotate(&px, w, h, o) } else { (px, w, h) }
}

/// Turns BGRA pixels upright for an EXIF orientation (2–8), in tiles so the memory reads stay close.
fn rotate(px: &[u8], w: u32, h: u32, o: u16) -> (Vec<u8>, u32, u32) {
    // straight into one buffer of the final size: no copies of the picture as words (a 200 MP
    // photo would otherwise need four times its size at once)
    let (w, h) = (w as usize, h as usize);
    let swap = (5..=8).contains(&o);
    let (ow, oh) = if swap { (h, w) } else { (w, h) };
    let mut out = vec![0u8; ow * oh * 4];
    // the source position of output pixel (x, y)
    let at = |x: usize, y: usize| -> usize {
        let (sx, sy) = match o {
            2 => (w - 1 - x, y),
            3 => (w - 1 - x, h - 1 - y),
            4 => (x, h - 1 - y),
            5 => (y, x),
            6 => (y, h - 1 - x),
            7 => (w - 1 - y, h - 1 - x),
            8 => (w - 1 - y, x),
            _ => (x, y),
        };
        (sy * w + sx) * 4
    };
    const T: usize = 64;
    for by in (0..oh).step_by(T) {
        for bx in (0..ow).step_by(T) {
            for y in by..(by + T).min(oh) {
                let row = &mut out[y * ow * 4..(y + 1) * ow * 4];
                for x in bx..(bx + T).min(ow) {
                    let i = at(x, y);
                    row[x * 4..x * 4 + 4].copy_from_slice(&px[i..i + 4]);
                }
            }
        }
    }
    (out, ow as u32, oh as u32)
}

pub(crate) fn may_have_alpha(fmt: &GUID) -> bool {
    let opaque = [
        GUID_WICPixelFormat24bppBGR,
        GUID_WICPixelFormat24bppRGB,
        GUID_WICPixelFormat32bppBGR,
        GUID_WICPixelFormat32bppRGB,
        GUID_WICPixelFormat8bppGray,
        GUID_WICPixelFormat16bppGray,
        GUID_WICPixelFormat48bppRGB,
        GUID_WICPixelFormat48bppBGR,
        GUID_WICPixelFormatBlackWhite,
        GUID_WICPixelFormat32bppCMYK,
        GUID_WICPixelFormat16bppBGR555,
        GUID_WICPixelFormat16bppBGR565,
    ];
    !opaque.contains(fmt)
}

/// PNG with an animation chunk before the first picture data.
fn is_apng(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut f) = std::fs::File::open(path) else { return false };
    let mut buf = vec![0u8; 64 * 1024];
    let n = f.read(&mut buf).unwrap_or(0);
    let b = &buf[..n];
    let actl = b.windows(4).position(|w| w == b"acTL");
    let idat = b.windows(4).position(|w| w == b"IDAT");
    matches!((actl, idat), (Some(a), Some(i)) if a < i) || matches!((actl, idat), (Some(_), None))
}

/// The largest JPEG inside a camera RAW (they all carry one for the camera's own screen).
pub fn raw_preview(path: &Path) -> Option<Vec<u8>> {
    const RAW: &[&str] = &["arw", "cr2", "cr3", "crw", "nef", "nrw", "orf", "raf", "rw2", "dng", "pef", "srw", "3fr", "erf", "kdc", "mrw", "sr2", "srf", "x3f", "iiq", "rwl"];
    if !RAW.contains(&util::ext_lower(path).as_str()) {
        return None;
    }
    let b = std::fs::read(path).ok()?;
    let (start, len) = largest_jpeg(&b)?;
    let jpeg = &b[start..start + len];
    // taken upright, but only the RAW file says so (Nikon, Sony, Canon: its own list of entries,
    // a TIFF header at the start); not for a preview that already stands upright
    if crate::jpeg::orientation_tag(jpeg).is_none() {
        let o = crate::jpeg::exif_orientation(&b);
        if o != 1 && (o < 5 || crate::jpeg::size(jpeg).is_some_and(|(w, h)| w > h)) {
            // (no room for the entry: shown as it lies)
            return crate::jpeg::with_orientation(jpeg, o).or_else(|| Some(jpeg.to_vec()));
        }
    }
    Some(jpeg.to_vec())
}

/// Opens a picture; for a camera RAW without the codec the JPEG the camera put inside. The bytes
/// must live as long as the decoder reads them (bound first, so they go last).
pub(crate) fn open(f: &IWICImagingFactory, path: &Path) -> Result<(Vec<u8>, IWICBitmapDecoder)> {
    unsafe {
        let w = WStr::new(path);
        match f.CreateDecoderFromFilename(w.p(), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand) {
            Ok(d) => Ok((Vec::new(), d)),
            Err(e) => {
                let Some(bytes) = raw_preview(path) else { return Err(e) };
                let st = f.CreateStream()?;
                st.InitializeFromMemory(&bytes)?;
                util::trace("RAW ohne Codec: eingebettete Vorschau");
                let d = f.CreateDecoderFromStream(&st, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
                Ok((bytes, d))
            }
        }
    }
}

/// Start and length of the largest complete JPEG in `b` (markers walked, not guessed).
fn largest_jpeg(b: &[u8]) -> Option<(usize, usize)> {
    let mut best: Option<(usize, usize)> = None;
    // the walks together look at a few times the file at most: a crafted file full of JPEG
    // starts that each run to its end would otherwise take hours (quadratic)
    let mut budget = b.len() * 4 + (1 << 20);
    let mut i = 0;
    while i + 4 < b.len() && budget > 0 {
        if b[i] == 0xFF && b[i + 1] == 0xD8 && b[i + 2] == 0xFF {
            if let Some(end) = jpeg_end(b, i, &mut budget) {
                if best.is_none_or(|(_, l)| end - i > l) {
                    best = Some((i, end - i));
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }
    best.filter(|(_, l)| *l > 16 * 1024)
}

/// End of the JPEG starting at `start`, when it is one Windows can show: lossless and
/// arithmetic-coded ones (a CR2's raw sensor data is a lossless JPEG, larger than its preview)
/// do not count.
fn jpeg_end(b: &[u8], start: usize, budget: &mut usize) -> Option<usize> {
    let mut p = start + 2;
    let mut plain = false;
    loop {
        if p + 2 > b.len() || b[p] != 0xFF || *budget == 0 {
            return None;
        }
        *budget -= 1;
        let m = b[p + 1];
        if m == 0xD9 {
            return plain.then_some(p + 2);
        }
        if matches!(m, 0xC0..=0xC2) {
            plain = true;
        }
        if (0xD0..=0xD7).contains(&m) || m == 0x01 {
            p += 2;
            continue;
        }
        let len = u16::from_be_bytes([*b.get(p + 2)?, *b.get(p + 3)?]) as usize;
        p += 2 + len;
        if m == 0xDA {
            // picture data up to the next marker that is not stuffing or a restart
            while p + 1 < b.len() {
                if b[p] == 0xFF && b[p + 1] != 0 && !(0xD0..=0xD7).contains(&b[p + 1]) {
                    break;
                }
                p += 1;
                *budget = budget.saturating_sub(1);
            }
        }
    }
}

fn decode(f: &IWICImagingFactory, job: &Job, emit: &mut dyn FnMut(Outcome)) {
    if let Err(e) = decode_inner(f, job, emit) {
        emit(Outcome::Failed(job.path.clone(), e.message().to_string()));
    }
}

fn decode_inner(f: &IWICImagingFactory, job: &Job, emit: &mut dyn FnMut(Outcome)) -> Result<()> {
    let t = util::now();
    unsafe {
        let (_preview, dec) = open(f, &job.path)?;
        let container = dec.GetContainerFormat()?;
        let frames = dec.GetFrameCount().unwrap_or(1);
        if frames > 1 && (container == GUID_ContainerFormatGif || container == GUID_ContainerFormatWebp)
            || container == GUID_ContainerFormatPng && is_apng(&job.path)
        {
            emit(Outcome::Animated(job.path.clone()));
            return Ok(());
        }
        let frame = dec.GetFrame(0)?;
        let (mut w0, mut h0) = (0u32, 0u32);
        frame.GetSize(&mut w0, &mut h0)?;
        let orient = orientation(&frame);
        let swap = (5..=8).contains(&orient);
        let (full_w, full_h) = if swap { (h0, w0) } else { (w0, h0) };
        let pf = frame.GetPixelFormat().unwrap_or_default();
        let t_open = util::now();

        let mut src: IWICBitmapSource = frame.cast()?;
        let mut profile = String::new();
        let mut converted = false;
        // an ordinary JPEG with its own profile (every iPhone photo, Display P3) is made smaller
        // first and turned to sRGB after: the scaler on the frame lets the decoder shrink inside
        // the DCT, on the colour transform it would decode and convert every pixel of a 48 MP
        // photo for a 1920 px window. Anything else (CMYK, 16 bit) is converted first.
        let scale_first = container == GUID_ContainerFormatJpeg && pf == GUID_WICPixelFormat24bppBGR;
        let mut later_ctx = None;
        if job.color {
            if scale_first {
                later_ctx = srgb_source_ctx(f, &job.path, &frame, &mut profile);
                converted = later_ctx.is_some();
            } else if let Some(c) = to_srgb(f, &job.path, &frame, &src, &mut profile) {
                src = c;
                converted = true;
            }
        }

        // size to decode: the next power of two (1/2, 1/4, 1/8) that still covers the fit box.
        // JPEG decoders do these steps inside the DCT, nearly for free; anything else is only
        // made smaller when that saves at least half (memory), never above the GPU limit.
        let s = decode_scale(job.fit, full_w, full_h, container == GUID_ContainerFormatJpeg, job.max_side);
        // (a picture a little above the graphics card's limit is made smaller, not taken whole)
        let is_full = s >= 1.0;
        // ordinary colour JPEGs (no colour conversion needed): zune-jpeg decodes them about twice
        // as fast as Windows, also at 1/2, 1/4 and 1/8 inside the DCT; anything unusual stays with WIC
        // (as does a size between those steps: zune would give the next step down, blurred)
        let dct_step = [1.0, 0.5, 0.25, 0.125].contains(&s);
        if container == GUID_ContainerFormatJpeg && dct_step && !converted && pf == GUID_WICPixelFormat24bppBGR && _preview.is_empty() {
            if let Some((px, pw, ph)) = fast_jpeg(&job.path, s) {
                let (pixels, w, h) = if orient != 1 { rotate(&px, pw, ph, orient) } else { (px, pw, ph) };
                let t_px = util::now();
                let hist = job.meta.then(|| histogram(&pixels, true));
                let ms = ((util::now() - t) * 1000.0) as f32;
                util::trace(&format!(
                    "dekodiert {} ({w}×{h}{}, zune) in {ms:.1} ms (öffnen {:.1}, Pixel {:.1}, Rest {:.1})",
                    util::file_name(&job.path),
                    if is_full { ", voll" } else { "" },
                    (t_open - t) * 1000.0,
                    (t_px - t_open) * 1000.0,
                    (util::now() - t_px) * 1000.0
                ));
                emit(Outcome::Done(Decoded { id: job.id, path: job.path.clone(), w, h, full_w, full_h, stride: w * 4, pixels, opaque: true, is_full: is_full || job.fit.is_none(), full_job: job.fit.is_none(), hist, ms }));
                if job.meta {
                    emit(Outcome::Meta(job.path.clone(), Meta { live: LIVE_PHOTOS.load(std::sync::atomic::Ordering::Relaxed).then(|| crate::media::live_video(&job.path)).flatten(), ..read_meta(f, &dec, &frame, &container, &pf, profile) }));
                }
                return Ok(());
            }
        }
        if !is_full {
            let tw = ((w0 as f64 * s).round() as u32).max(1);
            let th = ((h0 as f64 * s).round() as u32).max(1);
            let scaler = f.CreateBitmapScaler()?;
            scaler.Initialize(&src, tw, th, WICBitmapInterpolationModeFant)?;
            src = scaler.cast()?;
        }
        if let Some(c) = later_ctx.and_then(|ctx| srgb_transform(f, &src, &ctx)) {
            src = c;
        }
        src = upright(f, src, orient)?;
        let conv = f.CreateFormatConverter()?;
        conv.Initialize(&src, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut)?;
        let (mut w, mut h) = (0u32, 0u32);
        conv.GetSize(&mut w, &mut h)?;
        let stride = w * 4;
        let mut pixels = vec![0u8; stride as usize * h as usize];
        conv.CopyPixels(std::ptr::null(), stride, &mut pixels)?;
        let t_px = util::now();

        let opaque = if container == GUID_ContainerFormatJpeg || !may_have_alpha(&pf) {
            true
        } else {
            pixels.chunks_exact(4).all(|p| p[3] == 255)
        };

        let hist = job.meta.then(|| histogram(&pixels, opaque));
        let ms = ((util::now() - t) * 1000.0) as f32;
        util::trace(&format!(
            "dekodiert {} ({w}×{h}{}{}) in {ms:.1} ms (öffnen {:.1}, Pixel {:.1}, Rest {:.1})",
            util::file_name(&job.path),
            if is_full { ", voll" } else { "" },
            if job.color && !profile.is_empty() { format!(", {profile}") } else { String::new() },
            (t_open - t) * 1000.0,
            (t_px - t_open) * 1000.0,
            (util::now() - t_px) * 1000.0
        ));
        emit(Outcome::Done(Decoded { id: job.id, path: job.path.clone(), w, h, full_w, full_h, stride, pixels, opaque, is_full: is_full || job.fit.is_none(), full_job: job.fit.is_none(), hist, ms }));

        if job.meta {
            emit(Outcome::Meta(job.path.clone(), Meta { live: LIVE_PHOTOS.load(std::sync::atomic::Ordering::Relaxed).then(|| crate::media::live_video(&job.path)).flatten(), ..read_meta(f, &dec, &frame, &container, &pf, profile) }));
        }
        Ok(())
    }
}

unsafe fn read_meta(f: &IWICImagingFactory, dec: &IWICBitmapDecoder, frame: &IWICBitmapFrameDecode, container: &GUID, pf: &GUID, profile: String) -> Meta {
    let mut m = Meta { profile, ..Default::default() };
    unsafe {
        m.format = container_name(container).map(str::to_string).unwrap_or_else(|| {
            dec.GetDecoderInfo()
                .ok()
                .and_then(|i| {
                    let mut n = 0u32;
                    i.GetFriendlyName(&mut [], &mut n).ok()?;
                    let mut b = vec![0u16; n as usize];
                    i.GetFriendlyName(&mut b, &mut n).ok()?;
                    Some(String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1)]).replace(" Decoder", "").replace("-Decoder", ""))
                })
                .unwrap_or_default()
        });
        m.bits = pixel_bits(f, pf);
        let make = q_str(&frame, "System.Photo.CameraManufacturer").unwrap_or_default();
        let model = q_str(&frame, "System.Photo.CameraModel").unwrap_or_default();
        m.camera = if model.to_ascii_lowercase().starts_with(&make.to_ascii_lowercase()) || make.is_empty() {
            model
        } else {
            format!("{make} {model}")
        };
        m.lens = q_str(&frame, "System.Photo.LensModel").unwrap_or_default();
        let fnum = q_f64(&frame, "System.Photo.FNumber");
        let exp = q_f64(&frame, "System.Photo.ExposureTime");
        let mut parts = Vec::new();
        if let Some(e) = exp.filter(|e| *e > 0.0) {
            parts.push(exposure_time(e));
        }
        if let Some(n) = fnum.filter(|n| *n > 0.0) {
            parts.push(format!("ƒ/{}", util::dec(n, 1)));
        }
        m.exposure = parts.join(" · ");
        m.focal = q_f64(&frame, "System.Photo.FocalLength").filter(|v| *v > 0.0).map(|v| format!("{:.0} mm", v)).unwrap_or_default();
        m.iso = q_u32(&frame, "System.Photo.ISOSpeed").filter(|v| *v > 0).map(|v| format!("ISO {v}")).unwrap_or_default();
        m.taken = q_date(&frame, "System.Photo.DateTaken").unwrap_or_default();
    }
    m.gps = gps(frame);
    m
}

/// GPS position from EXIF (degrees, minutes, seconds plus N/S, E/W).
fn gps(frame: &IWICBitmapFrameDecode) -> Option<(f64, f64)> {
    let dms = |name: &str| -> Option<f64> {
        let mut v = query(frame, name)?;
        let mut a = [0f64; 3];
        let mut n = 0u32;
        let r = unsafe { PropVariantToDoubleVector(&v, &mut a, &mut n) };
        unsafe {
            let _ = PropVariantClear(&mut v);
        }
        r.ok()?;
        (n >= 1).then(|| a[0] + a[1] / 60.0 + a[2] / 3600.0)
    };
    let lat = dms("System.GPS.Latitude")?;
    let lon = dms("System.GPS.Longitude")?;
    let lat_ref = q_str(frame, "System.GPS.LatitudeRef").unwrap_or_default();
    let lon_ref = q_str(frame, "System.GPS.LongitudeRef").unwrap_or_default();
    let lat = if lat_ref.starts_with('S') { -lat } else { lat };
    let lon = if lon_ref.starts_with('W') { -lon } else { lon };
    (lat.abs() <= 90.0 && lon.abs() <= 180.0 && (lat != 0.0 || lon != 0.0)).then_some((lat, lon))
}

fn pixel_bits(f: &IWICImagingFactory, pf: &GUID) -> u32 {
    unsafe {
        let Ok(info) = f.CreateComponentInfo(pf) else { return 0 };
        let Ok(pi) = info.cast::<IWICPixelFormatInfo>() else { return 0 };
        let bpp = pi.GetBitsPerPixel().unwrap_or(0);
        let ch = pi.GetChannelCount().unwrap_or(0).max(1);
        if bpp >= 8 { bpp / ch } else { bpp }
    }
}

fn histogram(px: &[u8], opaque: bool) -> Box<[[u32; 64]; 4]> {
    let mut h = Box::new([[0u32; 64]; 4]);
    // about 250 000 samples are plenty for the shape (odd step: no column pattern)
    let step = ((px.len() / 4) / 250_000).max(1) | 1;
    for p in px.chunks_exact(4).step_by(step) {
        if !opaque && p[3] == 0 {
            continue;
        }
        let (b, g, r) = (p[0] as u32, p[1] as u32, p[2] as u32);
        let l = (r * 54 + g * 183 + b * 19) >> 8;
        h[0][(l >> 2) as usize] += 1;
        h[1][(r >> 2) as usize] += 1;
        h[2][(g >> 2) as usize] += 1;
        h[3][(b >> 2) as usize] += 1;
    }
    h
}

#[cfg(test)]
mod tests {
    fn fake_jpeg(sof: u8, data: usize) -> Vec<u8> {
        let mut v = vec![0xFF, 0xD8, 0xFF, sof, 0x00, 0x11];
        v.extend([0u8; 15]);
        v.extend([0xFF, 0xDA, 0x00, 0x08, 0, 0, 0, 0, 0, 0]);
        v.extend(std::iter::repeat_n(0x11u8, data));
        v.extend([0xFF, 0xD9]);
        v
    }

    /// The first pixel (B, G, R) of a picture as the viewer decodes it, and its profile's name.
    fn first_pixel(path: &std::path::Path, color: bool) -> ([u8; 3], String) {
        unsafe {
            let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
            let job = Job { id: 1, path: path.to_path_buf(), fit: None, max_side: 16_384, meta: true, color, urgent: true };
            let (mut px, mut name) = ([0; 3], String::new());
            decode(&f, &job, &mut |o| match o {
                Outcome::Done(d) => px.copy_from_slice(&d.pixels[..3]),
                Outcome::Meta(_, m) => name = m.profile,
                Outcome::Failed(_, e) => panic!("{e}"),
                _ => {}
            });
            (px, name)
        }
    }

    /// A photo with a wider colour space (every iPhone photo: Display P3) is turned into sRGB; a
    /// damaged profile changes nothing.
    #[test]
    fn own_colour_profile_is_used() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let p3 = include_bytes!("../assets/test-p3.icc");
        assert_eq!(icc_name(p3).as_deref(), Some("Display P3"));
        let d = std::env::temp_dir().join(format!("gimbo-icc-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        // 8 × 8 pixels of R 200, G 60, B 40
        let mut b = b"BM".to_vec();
        for x in [54u32 + 192, 0, 54, 40, 8, 8] {
            b.extend_from_slice(&x.to_le_bytes());
        }
        b.extend_from_slice(&[1, 0, 24, 0]);
        b.extend_from_slice(&[0; 24]);
        b.extend([40u8, 60, 200].repeat(64));
        let (bmp, jpg) = (d.join("rot.bmp"), d.join("rot.jpg"));
        std::fs::write(&bmp, b).unwrap();
        crate::edit::save_as(&bmp, &jpg, None, 0, false, true).unwrap();
        let plain = std::fs::read(&jpg).unwrap();
        let with = |icc: &[u8]| {
            let mut v = plain[..2].to_vec();
            v.extend([0xFF, 0xE2]);
            v.extend((icc.len() as u16 + 16).to_be_bytes());
            v.extend(b"ICC_PROFILE\0\x01\x01");
            v.extend(icc);
            v.extend(&plain[2..]);
            std::fs::write(&jpg, v).unwrap();
        };
        with(p3);
        let (raw, _) = first_pixel(&jpg, false);
        let (seen, name) = first_pixel(&jpg, true);
        assert_eq!(name, "Display P3");
        assert!(seen[2] > raw[2] + 8 && seen[1] + 5 < raw[1], "{raw:?} {seen:?}");
        // copied, and saved as a BMP (which holds no profile), it looks the same
        let px = |p: &std::path::Path, color| crate::edit::upright_bgra(p, 0, false, color).unwrap().2[..3].to_vec();
        assert_eq!(px(&jpg, true), seen);
        assert_eq!(px(&jpg, false), raw);
        crate::edit::save_as(&jpg, &bmp, None, 0, false, true).unwrap();
        assert_eq!(px(&bmp, false), seen);
        // 16 bit per channel, which Windows' colour transform refuses
        let png = d.join("rot16.png");
        unsafe {
            let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
            let s = f.CreateStream().unwrap();
            let w = WStr::new(&png);
            s.InitializeFromFilename(w.p(), windows::Win32::Foundation::GENERIC_WRITE.0).unwrap();
            let enc = f.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null()).unwrap();
            enc.Initialize(&s, WICBitmapEncoderNoCache).unwrap();
            let (mut fe, mut props) = (None, None);
            enc.CreateNewFrame(&mut fe, &mut props).unwrap();
            let fe = fe.unwrap();
            fe.Initialize(props.as_ref()).unwrap();
            fe.SetSize(8, 8).unwrap();
            let mut pf = GUID_WICPixelFormat48bppBGR;
            fe.SetPixelFormat(&mut pf).unwrap();
            assert_eq!(pf, GUID_WICPixelFormat48bppBGR);
            let c = f.CreateColorContext().unwrap();
            c.InitializeFromMemory(p3).unwrap();
            fe.SetColorContexts(&[Some(c)]).unwrap();
            fe.WritePixels(8, 48, &[40u8, 40, 60, 60, 200, 200].repeat(64)).unwrap();
            fe.Commit().unwrap();
            enc.Commit().unwrap();
        }
        let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 3);
        assert!(near(first_pixel(&png, true).0, seen), "{:?} {seen:?}", first_pixel(&png, true));
        // WebP: Windows does not hand out its profile, neither for showing nor for a copy
        let data = b"\x2f\x07\xc0\x01\x00\x07\x50\x9e\x22\x17\xa5\xff\x81\x88\xe8\x7f\x00\x00";
        let mut v = b"WEBPVP8X\x0a\0\0\0\x20\0\0\0\x07\0\0\x07\0\0ICCP".to_vec();
        v.extend((p3.len() as u32).to_le_bytes());
        v.extend(p3);
        v.extend(b"VP8L\x11\0\0\0");
        v.extend(data);
        let mut webp = b"RIFF".to_vec();
        webp.extend((v.len() as u32).to_le_bytes());
        webp.extend(v);
        let (wp, copy) = (d.join("rot.webp"), d.join("kopie.png"));
        std::fs::write(&wp, webp).unwrap();
        assert_eq!(icc_in_file(&wp).as_deref(), Some(&p3[..]));
        // (the decoder is an extension that may be missing)
        if std::panic::catch_unwind(|| first_pixel(&wp, false)).is_ok() {
            assert!(near(first_pixel(&wp, true).0, seen));
            crate::edit::save_as(&wp, &copy, None, 0, false, true).unwrap();
            assert!(near(first_pixel(&copy, true).0, seen));
            // colour management off: the copy is as unchanged as the view
            crate::edit::save_as(&wp, &copy, None, 0, false, false).unwrap();
            assert_eq!(first_pixel(&copy, false).0, first_pixel(&wp, false).0);
        }
        // its tables point nowhere
        let mut bad = p3.to_vec();
        bad[132 + 3 * 12 + 4..132 + 9 * 12].fill(0xEE);
        with(&bad);
        assert_eq!(first_pixel(&jpg, true).0, raw);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A grey JPEG with a profile of its own is saved as bright as it is shown, and the grey
    /// profile does not go along with the colour pixels written.
    #[test]
    fn grey_with_profile_is_saved_as_shown() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        // a small grey profile: white and a gamma of 1.0
        let mut icc = vec![0u8; 128];
        icc[8..10].copy_from_slice(&[2, 0x10]);
        icc[12..24].copy_from_slice(b"mntrGRAYXYZ ");
        icc[36..40].copy_from_slice(b"acsp");
        let white: Vec<u8> = [63190i32, 65536, 54061].iter().flat_map(|v| v.to_be_bytes()).collect();
        icc[68..80].copy_from_slice(&[0, 0, 0xF6, 0xD6, 0, 1, 0, 0, 0, 0, 0xD3, 0x2D]);
        icc.extend(4u32.to_be_bytes());
        for (tag, at, len) in [(b"desc", 180u32, 100u32), (b"cprt", 280, 16), (b"wtpt", 296, 20), (b"kTRC", 316, 16)] {
            icc.extend(tag);
            icc.extend(at.to_be_bytes());
            icc.extend(len.to_be_bytes());
        }
        icc.extend(b"desc\0\0\0\0\0\0\0\x0aGray Test\0");
        icc.resize(280, 0);
        icc.extend(b"text\0\0\0\0none\0\0\0\0");
        icc.extend(b"XYZ \0\0\0\0");
        icc.extend(&white);
        icc.extend(b"curv\0\0\0\0\0\0\0\x01\x01\0\0\0");
        let len = icc.len() as u32;
        icc[..4].copy_from_slice(&len.to_be_bytes());

        let d = std::env::temp_dir().join(format!("gimbo-grau-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (src, jpg, png) = (d.join("grau.jpg"), d.join("neu.jpg"), d.join("neu.png"));
        unsafe {
            let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
            let s = f.CreateStream().unwrap();
            let w = WStr::new(&src);
            s.InitializeFromFilename(w.p(), windows::Win32::Foundation::GENERIC_WRITE.0).unwrap();
            let enc = f.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null()).unwrap();
            enc.Initialize(&s, WICBitmapEncoderNoCache).unwrap();
            let (mut fe, mut props) = (None, None);
            enc.CreateNewFrame(&mut fe, &mut props).unwrap();
            let fe = fe.unwrap();
            fe.Initialize(props.as_ref()).unwrap();
            fe.SetSize(8, 8).unwrap();
            let mut pf = GUID_WICPixelFormat8bppGray;
            fe.SetPixelFormat(&mut pf).unwrap();
            fe.WritePixels(8, 8, &[60u8; 64]).unwrap();
            fe.Commit().unwrap();
            enc.Commit().unwrap();
        }
        let plain = std::fs::read(&src).unwrap();
        let mut v = plain[..2].to_vec();
        v.extend([0xFF, 0xE2]);
        v.extend((icc.len() as u16 + 16).to_be_bytes());
        v.extend(b"ICC_PROFILE\0\x01\x01");
        v.extend(&icc);
        v.extend(&plain[2..]);
        std::fs::write(&src, v).unwrap();
        let shown = first_pixel(&src, true).0;
        assert!(shown[0] > 100, "{shown:?}");
        for to in [&jpg, &png] {
            crate::edit::save_as(&src, to, None, 0, false, true).unwrap();
            let seen = first_pixel(to, true).0;
            assert!(seen.iter().zip(shown).all(|(a, b)| a.abs_diff(b) <= 2), "{to:?} {seen:?} {shown:?}");
        }
        assert!(!std::fs::read(&jpg).unwrap().windows(4).any(|w| w == b"GRAY"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn just_above_the_limit_is_made_smaller() {
        // a panorama 16 400 px wide on a card that takes 16 384: never taken whole
        let s = decode_scale(None, 16_400, 2_000, true, 16_384);
        assert!(s < 1.0 && (16_400.0 * s).round() as u32 <= 16_384);
        assert!(![1.0, 0.5, 0.25, 0.125].contains(&s));
        assert_eq!(decode_scale(None, 16_384, 2_000, true, 16_384), 1.0);
        // steps inside the DCT for a smaller window
        assert_eq!(decode_scale(Some((1920, 1080)), 8_000, 4_000, true, 16_384), 0.25);
        assert_eq!(decode_scale(Some((1920, 1080)), 2_000, 1_000, false, 16_384), 1.0);
    }

    #[test]
    fn exposure_times_as_on_the_camera() {
        for (e, want) in [(0.004, "1/250 s"), (0.125, "1/8 s"), (0.25, "1/4 s"), (1.0 / 3.0, "1/3 s"), (0.3, "0.3 s"), (0.4, "0.4 s"), (0.5, "0.5 s"), (2.0, "2.0 s")] {
            assert_eq!(exposure_time(e).replace(',', "."), want);
        }
    }

    #[test]
    fn raw_preview_not_the_lossless_data() {
        // a CR2: its sensor data is a larger, lossless JPEG Windows cannot show
        let mut b = vec![0u8; 100];
        let at = b.len();
        b.extend(fake_jpeg(0xC0, 20_000));
        b.extend(fake_jpeg(0xC3, 60_000));
        assert_eq!(largest_jpeg(&b).map(|(s, _)| s), Some(at));
        // the preview is the last thing in the file
        let mut end = vec![0u8; 100];
        end.extend(fake_jpeg(0xC0, 20_000));
        assert_eq!(largest_jpeg(&end), Some((100, end.len() - 100)));
        assert!(largest_jpeg(&end[..end.len() - 1]).is_none());
    }

    #[test]
    fn raw_preview_stands_as_the_camera_was_held() {
        let d = util::test_dir("gimbo-raw-upright");
        std::fs::create_dir_all(&d).unwrap();
        // height 100, width 200 in the frame header
        let mut j = fake_jpeg(0xC0, 20_000);
        j[7..11].copy_from_slice(&[0, 100, 0, 200]);
        let raw = |o: u16, j: &[u8]| {
            let mut b = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
            b.extend_from_slice(&o.to_le_bytes());
            b.extend_from_slice(&[0; 40]);
            b.extend_from_slice(j);
            b
        };
        let f = d.join("hochkant.nef");
        let tag = |b: Vec<u8>| {
            std::fs::write(&f, b).unwrap();
            crate::jpeg::orientation_tag(&raw_preview(&f).unwrap())
        };
        assert_eq!(tag(raw(6, &j)), Some(6));
        assert_eq!(tag(raw(1, &j)), None);
        // what the preview says itself counts, and one that stands upright already is left alone
        assert_eq!(tag(raw(6, &crate::jpeg::with_orientation(&j, 8).unwrap())), Some(8));
        j[7..11].copy_from_slice(&[0, 200, 0, 100]);
        assert_eq!(tag(raw(6, &j)), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn crafted_jpeg_starts_end_soon() {
        // every start hops 12 bytes to the end of the file: quadratic without a limit
        let b: Vec<u8> = [0xFF, 0xD8, 0xFF, 0xE1, 0x00, 0x0A].iter().copied().cycle().take(3 << 20).collect();
        let t = std::time::Instant::now();
        assert!(largest_jpeg(&b).is_none());
        assert!(t.elapsed().as_secs_f64() < 2.0, "{:?}", t.elapsed());
    }

    use super::*;

    #[test]
    fn rotate_all_orientations() {
        // 3 × 2: pixel values are their index
        let px: Vec<u8> = (0u8..6).flat_map(|i| [i, 0, 0, 255]).collect();
        let get = |v: &[u8]| v.chunks(4).map(|c| c[0]).collect::<Vec<u8>>();
        let want: [(u16, u32, Vec<u8>); 7] = [
            (2, 3, vec![2, 1, 0, 5, 4, 3]),
            (3, 3, vec![5, 4, 3, 2, 1, 0]),
            (4, 3, vec![3, 4, 5, 0, 1, 2]),
            (5, 2, vec![0, 3, 1, 4, 2, 5]),
            (6, 2, vec![3, 0, 4, 1, 5, 2]),
            (7, 2, vec![5, 2, 4, 1, 3, 0]),
            (8, 2, vec![2, 5, 1, 4, 0, 3]),
        ];
        for (o, ow, v) in want {
            let (r, w, _) = rotate(&px, 3, 2, o);
            assert_eq!((w, get(&r)), (ow, v), "orientation {o}");
        }
    }

    #[test]
    fn wic_turns_like_rotate() {
        // showing, copying and saving all go through transform_for: it must match rotate
        let px: Vec<u8> = (0u8..6).flat_map(|i| [i, 0, 0, 255]).collect();
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
            for o in 2..=8u16 {
                let bmp = f.CreateBitmapFromMemory(3, 2, &GUID_WICPixelFormat32bppBGRA, 12, &px).unwrap();
                let fr = f.CreateBitmapFlipRotator().unwrap();
                fr.Initialize(&bmp, transform_for(o)).unwrap();
                let (mut w, mut h) = (0u32, 0u32);
                fr.GetSize(&mut w, &mut h).unwrap();
                let mut out = vec![0u8; (w * h * 4) as usize];
                fr.CopyPixels(std::ptr::null(), w * 4, &mut out).unwrap();
                let (want, ww, _) = rotate(&px, 3, 2, o);
                assert_eq!((w, out), (ww, want), "orientation {o}");
            }
        }
    }

    #[test]
    fn icc_v2_desc() {
        let mut icc = vec![0u8; 300];
        icc[128..132].copy_from_slice(&1u32.to_be_bytes());
        icc[132..136].copy_from_slice(b"desc");
        icc[136..140].copy_from_slice(&200u32.to_be_bytes());
        icc[140..144].copy_from_slice(&40u32.to_be_bytes());
        icc[200..204].copy_from_slice(b"desc");
        icc[208..212].copy_from_slice(&12u32.to_be_bytes());
        icc[212..223].copy_from_slice(b"Display P3\0");
        assert_eq!(icc_name(&icc).as_deref(), Some("Display P3"));
    }
}
