//! Saving pictures: a turn without loss (JPEG: only the EXIF orientation changes), and
//! "Save as" with the view's turn, mirror and an optional cut-out, through the Windows codecs.

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::{GUID, Interface};

use crate::jpeg;
use crate::util::{self, WStr, tx};

/// Output formats Windows can write, by file extension.
pub fn container_for(ext: &str) -> Option<GUID> {
    Some(match ext {
        "png" => GUID_ContainerFormatPng,
        "jpg" | "jpeg" | "jpe" | "jfif" => GUID_ContainerFormatJpeg,
        "bmp" | "dib" => GUID_ContainerFormatBmp,
        "tif" | "tiff" => GUID_ContainerFormatTiff,
        "jxr" | "wdp" | "hdp" => GUID_ContainerFormatWmp,
        _ => return None,
    })
}

/// Writes next to the target first, then replaces it: a failure leaves the old file whole.
fn replace_with(target: &Path, data: &[u8]) -> Result<(), String> {
    let tmp = target.with_extension("gimbo-tmp");
    if let Err(e) = util::write_synced(&tmp, data) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    swap_in(&tmp, target)
}

/// The finished `tmp` takes the place of `target` (which may not exist yet).
fn swap_in(tmp: &Path, target: &Path) -> Result<(), String> {
    // write-protected means it stays as it is (the rename below would replace it all the same)
    if std::fs::metadata(target).is_ok_and(|m| m.permissions().readonly()) {
        let _ = std::fs::remove_file(tmp);
        return Err(tx("Die Datei ist schreibgeschützt", "The file is read-only").into());
    }
    // Windows' own replace keeps what belongs to the file and not to its data: the mark of a
    // download (Zone.Identifier), hidden or read-only, its rights and when it was made; where
    // that fails (some NAS) the new data still takes the old name
    let (t, n) = (util::WStr::new(target), util::WStr::new(tmp));
    use windows::Win32::Storage::FileSystem::{REPLACEFILE_IGNORE_MERGE_ERRORS, ReplaceFileW};
    if unsafe { ReplaceFileW(t.p(), n.p(), None, REPLACEFILE_IGNORE_MERGE_ERRORS, None, None) }.is_ok() {
        return Ok(());
    }
    std::fs::rename(tmp, target).map_err(|e| {
        let _ = std::fs::remove_file(tmp);
        e.to_string()
    })
}

/// Saves the view's turn (quarter turns clockwise, then mirror) into the file itself.
/// JPEG keeps every pixel (only the orientation tag changes); PNG and BMP are written again
/// without loss when they are plain (see `plain_picture`, `png_plain`). JPEG XR is not: Windows
/// writes it again with loss. Returns whether it was the JPEG way.
pub fn save_rotation(path: &Path, rot: u8, flip: bool, color: bool) -> Result<bool, String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    if jpeg::is_jpeg(&data) {
        // (named only in the XMP: what Windows reads there is what the view shows)
        let now = jpeg::orientation_tag(&data).or_else(|| crate::decode::file_orientation(path)).unwrap_or(1);
        let o = jpeg::turned(now, rot, flip);
        let out = jpeg::with_orientation(&data, o).ok_or_else(|| tx("JPEG-Aufbau nicht lesbar", "JPEG structure not readable").to_string())?;
        replace_with(path, &out)?;
        return Ok(true);
    }
    let ext = util::ext_lower(path);
    // TIFF often has pages, 16 bit, CMYK or EXIF: written again it would lose them
    if !matches!(ext.as_str(), "png" | "bmp" | "dib") || (ext == "png" && !png_plain(&data)) || (ext != "png" && !bmp_plain(&data)) || !plain_picture(path, ext == "png") {
        return Err(tx(
            "Dieses Format lässt sich nicht ohne Verlust drehen: „Speichern unter“ nutzen (Strg+Umschalt+S)",
            "This format cannot be turned without loss: use “Save as” (Ctrl+Shift+S)",
        )
        .into());
    }
    save_as(path, path, None, rot, flip, color)?;
    Ok(false)
}

/// Whether writing the picture again (one frame, 8 bit BGRA, no metadata) keeps all of it:
/// one page, at most 8 bit per channel, no CMYK, no colour profile.
/// `alpha`: whether the written format keeps transparency (PNG does, BMP is written in 24 bit).
fn plain_picture(path: &Path, alpha: bool) -> bool {
    unsafe {
        let Ok(f) = CoCreateInstance::<_, IWICImagingFactory>(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) else { return false };
        let w = WStr::new(path);
        let Ok(dec) = f.CreateDecoderFromFilename(w.p(), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand) else { return false };
        if dec.GetFrameCount().unwrap_or(0) != 1 {
            return false;
        }
        let Ok(frame) = dec.GetFrame(0) else { return false };
        let Ok(pf) = frame.GetPixelFormat() else { return false };
        let ok = [
            GUID_WICPixelFormat24bppBGR,
            GUID_WICPixelFormat24bppRGB,
            GUID_WICPixelFormat32bppBGR,
            GUID_WICPixelFormat32bppBGRA,
            GUID_WICPixelFormat32bppPBGRA,
            GUID_WICPixelFormat32bppRGBA,
            GUID_WICPixelFormat8bppGray,
            GUID_WICPixelFormat8bppIndexed,
            GUID_WICPixelFormat4bppIndexed,
            GUID_WICPixelFormat2bppIndexed,
            GUID_WICPixelFormat1bppIndexed,
            GUID_WICPixelFormatBlackWhite,
        ];
        if !ok.contains(&pf) {
            return false;
        }
        let transparent = [GUID_WICPixelFormat32bppBGRA, GUID_WICPixelFormat32bppPBGRA, GUID_WICPixelFormat32bppRGBA];
        if !alpha && transparent.contains(&pf) {
            return false;
        }
        // a colour profile would be dropped: the colours would change (a BMP answers "not
        // supported"; `bmp_plain` has looked for one in it)
        let mut n = 0u32;
        match frame.GetColorContexts(&mut [], &mut n) {
            Ok(()) => n == 0,
            Err(e) => e.code() == windows::Win32::Foundation::WINCODEC_ERR_UNSUPPORTEDOPERATION,
        }
    }
}

/// Whether a BMP carries no colour profile of its own (in the file or beside it): the newest
/// kind of header can.
fn bmp_plain(data: &[u8]) -> bool {
    if !data.starts_with(b"BM") {
        return false;
    }
    let at = |o: usize| data.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    // "MBED" and "LINK", as Windows writes them
    at(14).is_some_and(|size| size < 124 || !matches!(at(14 + 56), None | Some(0x4D42_4544 | 0x4C49_4E4B)))
}

/// Whether a PNG holds nothing that writing it again would drop: texts (also AI prompts and
/// XMP), EXIF, or a gamma or colour space of its own. Size, time and background may go; gamma
/// and primaries beside sRGB count for nothing (sRGB wins, and Windows writes both again).
fn png_plain(data: &[u8]) -> bool {
    if !data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return false;
    }
    let (mut srgb, mut own_colour) = (false, false);
    let mut i = 8usize;
    while i + 8 <= data.len() {
        let len = u32::from_be_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]) as usize;
        let kind = &data[i + 4..i + 8];
        match kind {
            b"IHDR" | b"PLTE" | b"tRNS" | b"IDAT" | b"pHYs" | b"tIME" | b"bKGD" => {}
            b"sRGB" => srgb = true,
            b"gAMA" | b"cHRM" => own_colour = true,
            b"IEND" => return srgb || !own_colour,
            _ => return false,
        }
        i = i.saturating_add(12).saturating_add(len);
    }
    false
}

/// The picture as it is on screen (EXIF orientation, turn, mirror), optionally cut to
/// `crop` (x, y, w, h in those on-screen picture pixels), written as the type of `dest`.
/// `color`: the view turns colour profiles into sRGB (see `encode`).
pub fn save_as(src: &Path, dest: &Path, crop: Option<(u32, u32, u32, u32)>, rot: u8, flip: bool, color: bool) -> Result<(), String> {
    let ext = util::ext_lower(dest);
    let container = container_for(&ext).ok_or_else(|| tx("Dieses Zielformat kann Windows nicht schreiben", "Windows cannot write this format").to_string())?;
    // written beside the target first: a failure half way leaves an existing file whole and no
    // half one; `dest` may also be `src` itself (its name is no picture's: the folder being
    // watched would show the half written one)
    let tmp = dest.with_extension(format!("{ext}.gimbo-tmp"));
    // EXIF that Windows cannot write back (a maker note it does not know) does not stop the save
    // (the colour profile stays)
    let how = |exif: bool| How { exif, ..Default::default() };
    let r = encode(src, &tmp, container, crop, rot, flip, color, how(true))
        .or_else(|_| encode(src, &tmp, container, crop, rot, flip, color, how(false)))
        .map(|_| ())
        .and_then(|()| util::sync_file(&tmp).map_err(|e| e.to_string()))
        .and_then(|()| swap_in(&tmp, dest));
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r?;
    util::trace(&format!("Gespeichert: {}", dest.display()));
    Ok(())
}

/// The picture as it is on screen (EXIF orientation, turn, mirror) as 32 bit BGRA rows, top
/// first: for the clipboard. `color`: from its own colour profile to sRGB, as the view does.
pub fn upright_bgra(src: &Path, rot: u8, flip: bool, color: bool) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let (_bytes, dec) = crate::decode::open(&f, src).ok()?;
        let frame = dec.GetFrame(0).ok()?;
        // a clipboard picture holds at most 2 GB (and a larger one could not be allocated):
        // refused before anything is decoded
        let (mut fw, mut fh) = (0, 0);
        frame.GetSize(&mut fw, &mut fh).ok()?;
        if (fw as u64) * (fh as u64) * 4 > i32::MAX as u64 {
            return None;
        }
        let o = jpeg::turned(crate::decode::orientation(&frame), rot, flip);
        let own = if color { crate::decode::to_srgb(&f, src, &frame, &frame.cast().ok()?, &mut String::new()) } else { None };
        let source = crate::decode::upright(&f, own.unwrap_or(frame.into()), o).ok()?;
        let conv = f.CreateFormatConverter().ok()?;
        conv.Initialize(&source, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut).ok()?;
        let (mut cw, mut ch) = (0, 0);
        conv.GetSize(&mut cw, &mut ch).ok()?;
        // a clipboard picture holds at most 2 GB (and a larger one could not be allocated)
        if (cw as u64) * (ch as u64) * 4 > i32::MAX as u64 {
            return None;
        }
        let mut buf = vec![0u8; (cw as usize) * (ch as usize) * 4];
        conv.CopyPixels(std::ptr::null(), cw * 4, &mut buf).ok()?;
        Some((cw, ch, buf))
    }
}

/// How `encode` writes.
#[derive(Clone, Copy, Default)]
struct How {
    /// with date, place and camera
    exif: bool,
    /// the longer side at most (0: as it is; never larger)
    edge: u32,
    /// of a JPEG, 0 to 1 (0: what Windows takes)
    quality: f32,
}

/// What "Resize" makes of a picture.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shrink {
    pub edge: u32,
    /// kilobytes at most (0: any)
    pub kb: u32,
    /// 0 as the original, 1 JPEG, 2 PNG
    pub format: u8,
    pub meta: bool,
    pub color: bool,
}

/// The size a picture gets with the longer side at most `edge`: never larger, never nothing.
pub fn fitted(w: u32, h: u32, edge: u32) -> (u32, u32) {
    let long = w.max(h);
    if edge == 0 || long <= edge {
        return (w, h);
    }
    let f = |v: u32| ((v as u64 * edge as u64 + long as u64 / 2) / long as u64).max(1) as u32;
    (f(w), f(h))
}

/// Extension of the copy.
pub fn shrink_ext(src: &Path, format: u8) -> String {
    let own = util::ext_lower(src);
    match format {
        1 => "jpg".into(),
        2 => "png".into(),
        // (a format Windows cannot write: as a photo)
        _ if container_for(&own).is_some() => own,
        _ => "jpg".into(),
    }
}

/// Free names in `dir` for the copies of these files, each only once (a.png and a.heic both
/// become a.jpg).
pub fn shrink_names(files: &[PathBuf], dir: &Path, format: u8) -> Vec<PathBuf> {
    let mut taken = std::collections::HashSet::new();
    files
        .iter()
        .map(|f| {
            let name = Path::new(f.file_name().unwrap_or_default()).with_extension(shrink_ext(f, format));
            (1..)
                .map(|n| dir.join(crate::filing::nth_name(&name, n)))
                .find(|p| !p.exists() && taken.insert(p.to_string_lossy().to_lowercase()))
                .unwrap_or_default()
        })
        .collect()
}

/// Writes the smaller copy to `dest`; gives width, height and bytes.
/// A limit in kilobytes is kept by the quality first, then by a smaller picture.
pub fn shrink(src: &Path, dest: &Path, rot: u8, flip: bool, s: Shrink) -> Result<(u32, u32, u64), String> {
    shrink_new(src, dest, rot, flip, s).map(|r| r.1)
}

/// The same, with the name it has: taken meanwhile (by another window), it gets the next free
/// one, nothing is written over.
pub fn shrink_new(src: &Path, dest: &Path, rot: u8, flip: bool, s: Shrink) -> Result<(PathBuf, (u32, u32, u64)), String> {
    let ext = util::ext_lower(dest);
    // (no picture's name until it is whole)
    let tmp = dest.with_extension(format!("{ext}.{}.gimbo-tmp", std::process::id()));
    let r = shrink_to(src, &tmp, &ext, rot, flip, s).and_then(|r| Ok((crate::filing::put_new(&tmp, dest)?, r)));
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

fn shrink_to(src: &Path, dest: &Path, ext: &str, rot: u8, flip: bool, s: Shrink) -> Result<(u32, u32, u64), String> {
    let container = container_for(ext).ok_or("format")?;
    let jpeg = container == GUID_ContainerFormatJpeg;
    let limit = s.kb as u64 * 1000;
    let put = |edge: u32, quality: f32| -> Result<(u32, u32, u64), String> {
        let how = |exif: bool| How { exif, edge, quality };
        let (w, h) = encode(src, dest, container, None, rot, flip, s.color, how(s.meta)).or_else(|e| if s.meta { encode(src, dest, container, None, rot, flip, s.color, how(false)) } else { Err(e) })?;
        Ok((w, h, std::fs::metadata(dest).map_err(|e| e.to_string())?.len()))
    };
    let mut edge = s.edge;
    let mut got = put(edge, if jpeg { 0.9 } else { 0.0 })?;
    let mut tries = 0;
    while limit > 0 && got.2 > limit {
        if jpeg {
            // the best quality that fits, found by halves
            let (mut low, mut high, mut best) = (0.45f32, 0.9f32, 0.0f32);
            for _ in 0..4 {
                let q = (low + high) / 2.0;
                got = put(edge, q)?;
                if got.2 > limit {
                    high = q;
                } else {
                    (low, best) = (q, q);
                }
            }
            if best > 0.0 {
                if got.2 > limit {
                    got = put(edge, best)?;
                }
                break;
            }
        }
        tries += 1;
        let long = got.0.max(got.1);
        if tries > 12 || long <= 16 {
            return Err(tx("So klein lässt es sich nicht speichern", "It cannot be saved that small").into());
        }
        // (bytes go about with the area)
        edge = ((long as f64 * (limit as f64 / got.2 as f64).sqrt() * 0.96) as u32).clamp(16, long - 1);
        got = put(edge, if jpeg { 0.6 } else { 0.0 })?;
    }
    Ok(got)
}

/// Date, place and camera under the names Windows knows them by, for a copy in another format
/// (the EXIF block itself only fits from JPEG to JPEG).
const PHOTO_FACTS: [windows::core::PCWSTR; 14] = [
    windows::core::w!("System.Photo.DateTaken"),
    windows::core::w!("System.Photo.CameraManufacturer"),
    windows::core::w!("System.Photo.CameraModel"),
    windows::core::w!("System.Photo.ExposureTime"),
    windows::core::w!("System.Photo.FNumber"),
    windows::core::w!("System.Photo.ISOSpeed"),
    windows::core::w!("System.Photo.FocalLength"),
    windows::core::w!("System.GPS.Latitude"),
    windows::core::w!("System.GPS.LatitudeRef"),
    windows::core::w!("System.GPS.Longitude"),
    windows::core::w!("System.GPS.LongitudeRef"),
    windows::core::w!("System.GPS.Altitude"),
    windows::core::w!("System.Author"),
    windows::core::w!("System.Copyright"),
];

unsafe fn copy_facts(fe: &IWICBitmapFrameEncode, frame: &IWICBitmapFrameDecode) {
    unsafe {
        let (Ok(r), Ok(w)) = (frame.GetMetadataQueryReader(), fe.GetMetadataQueryWriter()) else { return };
        for name in PHOTO_FACTS {
            let mut v = Default::default();
            if r.GetMetadataByName(name, &mut v).is_ok() {
                let _ = w.SetMetadataByName(name, &v);
            }
        }
    }
}

/// The WIC part of `save_as`; its objects (which hold `src` open) are gone when it returns.
#[allow(clippy::too_many_arguments)]
fn encode(src: &Path, dest: &Path, container: GUID, crop: Option<(u32, u32, u32, u32)>, rot: u8, flip: bool, color: bool, how: How) -> Result<(u32, u32), String> {
    let e = |e: windows::core::Error| e.message();
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).map_err(e)?;
        let (_bytes, dec) = crate::decode::open(&f, src).map_err(e)?;
        let frame = dec.GetFrame(0).map_err(e)?;
        let o = jpeg::turned(crate::decode::orientation(&frame), rot, flip);
        // the colour profile (Display P3 of every iPhone photo would look pale without it) and,
        // JPEG to JPEG, the EXIF data (date, place, camera) go with the picture
        // (a grey or CMYK profile does not fit the colour pixels written)
        let pf = frame.GetPixelFormat().unwrap_or_default();
        let colour = pf != GUID::zeroed() && !GREY_OR_CMYK.contains(&pf);
        let see_through = crate::decode::may_have_alpha(&pf);
        let colors = if colour { color_contexts(&f, &frame) } else { Vec::new() };
        let same_jpeg = container == GUID_ContainerFormatJpeg && dec.GetContainerFormat().is_ok_and(|c| c == GUID_ContainerFormatJpeg);
        let blocks: Option<IWICMetadataBlockReader> = if how.exif && same_jpeg { frame.cast().ok() } else { None };
        // no profile goes along (a BMP takes none, a grey or CMYK one does not fit, that of a WebP
        // or HEIC Windows does not hand out): the colours are turned into sRGB instead, as shown
        // (not with colour management off: then the view shows them as they are)
        let own = if color && (container == GUID_ContainerFormatBmp || colors.is_empty()) { crate::decode::to_srgb(&f, src, &frame, &frame.cast().map_err(e)?, &mut String::new()) } else { None };
        let mut source = crate::decode::upright(&f, own.unwrap_or(frame.clone().into()), o).map_err(e)?;
        if let Some((x, y, cw, ch)) = crop {
            let (mut sw, mut sh) = (0u32, 0u32);
            source.GetSize(&mut sw, &mut sh).map_err(e)?;
            let x = x.min(sw.saturating_sub(1));
            let y = y.min(sh.saturating_sub(1));
            let r = WICRect { X: x as i32, Y: y as i32, Width: cw.clamp(1, sw - x) as i32, Height: ch.clamp(1, sh - y) as i32 };
            let clip = f.CreateBitmapClipper().map_err(e)?;
            clip.Initialize(&source, &r).map_err(e)?;
            source = clip.into();
        }
        let (mut sw, mut sh) = (0u32, 0u32);
        source.GetSize(&mut sw, &mut sh).map_err(e)?;
        let small = fitted(sw, sh, how.edge);
        if small != (sw, sh) {
            // (pixels with their transparency counted in: no dark rims round a logo)
            let conv = f.CreateFormatConverter().map_err(e)?;
            conv.Initialize(&source, if see_through { &GUID_WICPixelFormat32bppPBGRA } else { &GUID_WICPixelFormat24bppBGR }, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).map_err(e)?;
            let sc = f.CreateBitmapScaler().map_err(e)?;
            sc.Initialize(&conv, small.0, small.1, WICBitmapInterpolationModeHighQualityCubic).map_err(e)?;
            source = sc.into();
        }
        // JPEG and BMP carry no transparency: 24 bit for them, 32 bit with alpha for the rest
        let want = if container == GUID_ContainerFormatJpeg || container == GUID_ContainerFormatBmp {
            GUID_WICPixelFormat24bppBGR
        } else {
            GUID_WICPixelFormat32bppBGRA
        };
        // what is see-through goes onto white: the converter only cuts the transparency off, and
        // a logo in black on nothing would be black on black
        let on_white = want == GUID_WICPixelFormat24bppBGR && see_through;
        let conv = f.CreateFormatConverter().map_err(e)?;
        let through = if on_white { GUID_WICPixelFormat32bppPBGRA } else { want };
        conv.Initialize(&source, &through, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).map_err(e)?;
        let source: IWICBitmapSource = conv.into();
        let (mut ow, mut oh) = (0u32, 0u32);
        source.GetSize(&mut ow, &mut oh).map_err(e)?;

        let stream = f.CreateStream().map_err(e)?;
        let dw = WStr::new(dest);
        stream.InitializeFromFilename(dw.p(), GENERIC_WRITE.0).map_err(e)?;
        let enc = f.CreateEncoder(&container, std::ptr::null()).map_err(e)?;
        enc.Initialize(&stream, WICBitmapEncoderNoCache).map_err(e)?;
        let mut fe = None;
        let mut props = None;
        enc.CreateNewFrame(&mut fe, &mut props).map_err(e)?;
        let fe = fe.ok_or("frame")?;
        if let (Some(bag), true) = (&props, how.quality > 0.0 && container == GUID_ContainerFormatJpeg) {
            let mut name = util::wide(Path::new("ImageQuality"));
            let opt = windows::Win32::System::Com::StructuredStorage::PROPBAG2 { pstrName: windows::core::PWSTR(name.as_mut_ptr()), ..Default::default() };
            let _ = bag.Write(1, &opt, &windows::Win32::System::Variant::VARIANT::from(how.quality));
        }
        fe.Initialize(props.as_ref()).map_err(e)?;
        fe.SetSize(ow, oh).map_err(e)?;
        let mut pf = want;
        fe.SetPixelFormat(&mut pf).map_err(e)?;
        if !colors.is_empty() {
            let _ = fe.SetColorContexts(&colors);
        }
        if let Some(r) = blocks {
            copy_exif(&fe, &r);
            // the EXIF data brings the old profile along: a grey or CMYK one is replaced
            if !colour {
                let srgb = f.CreateColorContext().map_err(e)?;
                srgb.InitializeFromExifColorSpace(1).map_err(e)?;
                let _ = fe.SetColorContexts(&[Some(srgb)]);
            }
        }
        if how.exif && how.edge > 0 && !same_jpeg {
            copy_facts(&fe, &frame);
        }
        if on_white {
            write_on_white(&fe, &source, ow, oh).map_err(e)?;
        } else {
            fe.WriteSource(&source, std::ptr::null()).map_err(e)?;
        }
        fe.Commit().map_err(e)?;
        enc.Commit().map_err(e)?;
        stream.Commit(windows::Win32::System::Com::STGC_DEFAULT).map_err(e)?;
        Ok((ow, oh))
    }
}

/// Writes a picture with transparency (32 bit, premultiplied) as 24 bit rows on white.
unsafe fn write_on_white(fe: &IWICBitmapFrameEncode, source: &IWICBitmapSource, w: u32, h: u32) -> windows::core::Result<()> {
    const ROWS: u32 = 64;
    let (from, to) = (w as usize * 4, (w as usize * 3 + 3) & !3);
    let mut px = vec![0u8; from * ROWS.min(h) as usize];
    let mut out = vec![0u8; to * ROWS.min(h) as usize];
    for y in (0..h).step_by(ROWS as usize) {
        let n = ROWS.min(h - y);
        let part = WICRect { X: 0, Y: y as i32, Width: w as i32, Height: n as i32 };
        unsafe { source.CopyPixels(&part, from as u32, &mut px[..from * n as usize])? };
        for (row, line) in px.chunks_exact(from).zip(out.chunks_exact_mut(to)).take(n as usize) {
            for (p, o) in row.chunks_exact(4).zip(line.chunks_exact_mut(3)) {
                let white = 255 - p[3];
                for i in 0..3 {
                    o[i] = p[i].saturating_add(white);
                }
            }
        }
        unsafe { fe.WritePixels(n, to as u32, &out[..to * n as usize])? };
    }
    Ok(())
}

const GREY_OR_CMYK: [GUID; 10] = [
    GUID_WICPixelFormatBlackWhite,
    GUID_WICPixelFormat2bppGray,
    GUID_WICPixelFormat4bppGray,
    GUID_WICPixelFormat8bppGray,
    GUID_WICPixelFormat16bppGray,
    GUID_WICPixelFormat32bppGrayFloat,
    GUID_WICPixelFormat32bppCMYK,
    GUID_WICPixelFormat64bppCMYK,
    GUID_WICPixelFormat40bppCMYKAlpha,
    GUID_WICPixelFormat80bppCMYKAlpha,
];

/// The colour profiles the picture carries (empty when none or unreadable).
unsafe fn color_contexts(f: &IWICImagingFactory, frame: &IWICBitmapFrameDecode) -> Vec<Option<IWICColorContext>> {
    unsafe {
        let mut n = 0u32;
        if frame.GetColorContexts(&mut [], &mut n).is_err() || n == 0 {
            return Vec::new();
        }
        let mut ctxs: Vec<Option<IWICColorContext>> = (0..n).map(|_| f.CreateColorContext().ok()).collect();
        if ctxs.iter().any(Option::is_none) || frame.GetColorContexts(&mut ctxs, &mut n).is_err() {
            return Vec::new();
        }
        // only colour profiles: a grey one (grey with transparency comes as colour pixels) does
        // not fit what is written
        ctxs.retain(|c| c.as_ref().is_some_and(|c| rgb_profile(c) != Some(false)));
        ctxs
    }
}

/// Whether a colour context describes RGB (None: not readable).
unsafe fn rgb_profile(c: &IWICColorContext) -> Option<bool> {
    unsafe {
        if c.GetType().ok()? == WICColorContextExifColorSpace {
            // sRGB or Adobe RGB
            return Some(true);
        }
        // asked with no room it says how much is needed, though it reports a failure (the
        // empty buffer given is not a null pointer)
        let mut len = 0u32;
        let _ = c.GetProfileBytes(&mut [], &mut len);
        if len == 0 {
            return None;
        }
        let mut icc = vec![0u8; len as usize];
        c.GetProfileBytes(&mut icc, &mut len).ok()?;
        Some(icc.get(16..20)? == b"RGB ")
    }
}

/// The EXIF data of a JPEG into the new one. The picture is saved upright (any turn is in the
/// pixels now), and the small preview inside would still show the old crop and turn: both go.
unsafe fn copy_exif(fe: &IWICBitmapFrameEncode, r: &IWICMetadataBlockReader) {
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use windows::Win32::System::Variant::VT_UI2;
    unsafe {
        let Ok(w) = fe.cast::<IWICMetadataBlockWriter>() else { return };
        if w.InitializeFromBlockReader(r).is_err() {
            return;
        }
        let Ok(q) = fe.GetMetadataQueryWriter() else { return };
        let mut v = PROPVARIANT::default();
        (*v.Anonymous.Anonymous).vt = VT_UI2;
        (*v.Anonymous.Anonymous).Anonymous.uiVal = 1;
        let _ = q.SetMetadataByName(windows::core::w!("/app1/ifd/{ushort=274}"), &v);
        let _ = q.RemoveMetadataByName(windows::core::w!("/app1/thumb"));
    }
}

/// Suggested name for "Save as": next to the original, never over an existing file.
pub fn suggest_name(src: &Path) -> PathBuf {
    let dir = src.parent().map(Path::to_path_buf).unwrap_or_default();
    let stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Bild".into());
    let ext = match util::ext_lower(src).as_str() {
        e @ ("png" | "jpg" | "jpeg" | "bmp" | "tif" | "tiff" | "jxr") => e.to_string(),
        _ => "png".into(),
    };
    let mut n = 2;
    let mut p = dir.join(format!("{stem} ({}).{ext}", tx("bearbeitet", "edited")));
    while p.exists() {
        p = dir.join(format!("{stem} ({} {n}).{ext}", tx("bearbeitet", "edited")));
        n += 1;
    }
    p
}

/// Sets a picture as the desktop background (all screens). `copy`: the file goes away one day
/// (unpacked from an archive); Windows reads it again later, so it gets one that stays.
pub fn set_wallpaper(path: &Path, copy: bool) -> bool {
    let kept = util::cache_dir().with_file_name(format!("Hintergrund.{}", util::ext_lower(path)));
    let path = if copy {
        // (its bytes only: the copy in the cache may be read-only, this one is written again)
        if std::fs::read(path).and_then(|b| std::fs::write(&kept, b)).is_err() {
            return false;
        }
        &kept
    } else {
        path
    };
    use windows::Win32::UI::WindowsAndMessaging::{SPI_SETDESKWALLPAPER, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SystemParametersInfoW};
    let w = util::wide(path);
    unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(w.as_ptr() as *mut _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE).is_ok() }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_picture_gets_smaller_and_keeps_to_the_limit() {
        use super::*;
        assert_eq!(fitted(3840, 2160, 1920), (1920, 1080));
        assert_eq!(fitted(800, 600, 1920), (800, 600));
        assert_eq!(fitted(10_000, 3, 1000), (1000, 1));
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let d = util::test_dir("gimbo-shrink");
        std::fs::create_dir_all(&d).unwrap();
        // 600 × 400 of noise: hard to compress
        let (w, h) = (600u32, 400u32);
        let mut bmp = b"BM".to_vec();
        for v in [54 + w * h * 3, 0, 54, 40, w, h, 1 | 24 << 16, 0, 0, 0, 0, 0, 0] {
            bmp.extend(v.to_le_bytes());
        }
        let mut n = 1u32;
        bmp.extend((0..w * h * 3).map(|_| {
            n = n.wrapping_mul(1664525).wrapping_add(1013904223);
            (n >> 24) as u8
        }));
        let src = d.join("rauschen.bmp");
        std::fs::write(&src, bmp).unwrap();
        let s = |edge, kb, format| Shrink { edge, kb, format, meta: true, color: true };
        let names = shrink_names(&[src.clone(), src.with_extension("png")], &d, 1);
        assert_eq!(names, [d.join("rauschen.jpg"), d.join("rauschen (2).jpg")]);
        let (nw, nh, b) = shrink(&src, &names[0], 0, false, s(300, 0, 1)).unwrap();
        assert_eq!((nw, nh, b), (300, 200, std::fs::metadata(&names[0]).unwrap().len()));
        // a turned view: the copy is upright as shown
        let r = shrink(&src, &names[1], 1, false, s(300, 0, 1)).unwrap();
        assert_eq!((r.0, r.1), (200, 300));
        // the limit holds, for a JPEG and for a PNG
        for (ext, f) in [("jpg", 1), ("png", 2)] {
            let _ = std::fs::remove_file(d.join(format!("klein.{ext}")));
            let r = shrink(&src, &d.join(format!("klein.{ext}")), 0, false, s(600, 30, f)).unwrap();
            assert!(r.2 <= 30_000 && r.2 > 10_000, "{r:?}");
        }
        // no half file is left, neither of a good nor of a failed one
        // the name is taken since it was chosen: that file stays, the copy gets the next one
        std::fs::write(d.join("frei.jpg"), "fremd").unwrap();
        let r = shrink_new(&src, &d.join("frei.jpg"), 0, false, s(100, 0, 1)).unwrap();
        assert_eq!(r.0, d.join("frei (2).jpg"));
        assert_eq!(std::fs::read(d.join("frei.jpg")).unwrap(), b"fremd");
        assert!(!std::fs::read_dir(&d).unwrap().flatten().any(|f| f.path().extension().is_some_and(|e| e == "gimbo-tmp")));
        assert!(shrink(&d.join("fehlt.png"), &d.join("x.png"), 0, false, s(100, 0, 0)).is_err());
        assert!(std::fs::read_dir(&d).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().contains("gimbo-tmp")));
        let _ = std::fs::remove_dir_all(&d);
    }

    fn png_of(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
        let mut v = b"\x89PNG\r\n\x1a\n".to_vec();
        for (kind, body) in chunks {
            v.extend_from_slice(&(body.len() as u32).to_be_bytes());
            v.extend_from_slice(*kind);
            v.extend_from_slice(body);
            v.extend_from_slice(&[0, 0, 0, 0]);
        }
        v
    }

    #[test]
    fn png_with_texts_or_colour_space_is_not_turned_in_place() {
        let plain = png_of(&[(b"IHDR", &[0; 13]), (b"pHYs", &[0; 9]), (b"IDAT", &[1, 2, 3]), (b"IEND", &[])]);
        assert!(super::png_plain(&plain));
        // what Windows itself writes: kept
        let windows = png_of(&[(b"IHDR", &[0; 13]), (b"sRGB", &[0]), (b"gAMA", &[0; 4]), (b"IDAT", &[1]), (b"IEND", &[])]);
        assert!(super::png_plain(&windows));
        for extra in [b"tEXt", b"iTXt", b"zTXt", b"eXIf", b"gAMA", b"cHRM", b"iCCP"] {
            let v = png_of(&[(b"IHDR", &[0; 13]), (extra, b"parameters\0x"), (b"IDAT", &[1]), (b"IEND", &[])]);
            assert!(!super::png_plain(&v), "{}", String::from_utf8_lossy(extra));
        }
        // cut off before its end, or with a length past the end: not plain
        assert!(!super::png_plain(&plain[..plain.len() - 12]));
        let mut long = plain.clone();
        long[8..12].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(!super::png_plain(&long));
    }

    #[test]
    fn read_only_file_stays_as_it_is() {
        let d = crate::util::test_dir("gimbo-read-only");
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("foto.jpg");
        std::fs::write(&f, b"alt").unwrap();
        let set = |on: bool| {
            let mut p = std::fs::metadata(&f).unwrap().permissions();
            p.set_readonly(on);
            std::fs::set_permissions(&f, p).unwrap();
        };
        set(true);
        assert!(super::replace_with(&f, b"neu").is_err());
        assert_eq!(std::fs::read(&f).unwrap(), b"alt");
        assert!(std::fs::metadata(&f).unwrap().permissions().readonly());
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        set(false);
        assert!(super::replace_with(&f, b"neu").is_ok());
        // what "Save as" writes meanwhile is no picture to the folder shown
        assert!(crate::media::kind_of(&f.with_extension("jpg.gimbo-tmp")) == crate::media::Kind::Other);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn saving_keeps_the_mark_of_a_download() {
        let d = crate::util::test_dir("gimbo-zone-test");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("foto.jpg");
        std::fs::write(&f, b"alt").unwrap();
        let zone = d.join("foto.jpg:Zone.Identifier");
        std::fs::write(&zone, b"[ZoneTransfer]\r\nZoneId=3\r\n").unwrap();
        super::replace_with(&f, b"neu").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"neu");
        assert_eq!(std::fs::read(&zone).unwrap(), b"[ZoneTransfer]\r\nZoneId=3\r\n");
        assert!(!d.join("foto.gimbo-tmp").exists());
        // the same for a PNG, which is written again
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let (bmp, png) = (d.join("bild.bmp"), d.join("bild.png"));
        std::fs::write(&bmp, bmp_v5(false)).unwrap();
        super::save_as(&bmp, &png, None, 0, false, true).unwrap();
        let zone = d.join("bild.png:Zone.Identifier");
        std::fs::write(&zone, b"[ZoneTransfer]\r\nZoneId=3\r\n").unwrap();
        assert_eq!(super::save_rotation(&png, 1, false, true), Ok(false));
        assert_eq!(std::fs::read(&zone).unwrap(), b"[ZoneTransfer]\r\nZoneId=3\r\n");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A 2 × 2 BMP with a V5 header: with an alpha mask (transparent) or without.
    fn bmp_v5(alpha: bool) -> Vec<u8> {
        let mut v = Vec::new();
        let px = 16u32;
        v.extend_from_slice(b"BM");
        v.extend_from_slice(&(14 + 124 + px).to_le_bytes());
        v.extend_from_slice(&[0; 4]);
        v.extend_from_slice(&(14u32 + 124).to_le_bytes());
        for x in [124u32, 2, 2] {
            v.extend_from_slice(&x.to_le_bytes());
        }
        v.extend_from_slice(&1u16.to_le_bytes());
        v.extend_from_slice(&32u16.to_le_bytes());
        for x in [3u32, px, 2835, 2835, 0, 0, 0x00FF_0000, 0x0000_FF00, 0x0000_00FF, if alpha { 0xFF00_0000 } else { 0 }, 0x7352_4742] {
            v.extend_from_slice(&x.to_le_bytes());
        }
        v.extend_from_slice(&[0; 48]);
        for x in [4u32, 0, 0, 0] {
            v.extend_from_slice(&x.to_le_bytes());
        }
        v.extend_from_slice(&[0, 0, 255, 128, 0, 255, 0, 255, 255, 0, 0, 0, 9, 9, 9, 255]);
        v
    }

    #[test]
    fn raw_preview_can_be_copied_and_saved() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let d = crate::util::test_dir("gimbo-raw-copy");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        // noise, so that the JPEG is larger than the smallest preview taken
        let (w, h) = (300u32, 200u32);
        let mut b = bmp_v5(false);
        b.truncate(14 + 124);
        b[2..6].copy_from_slice(&(14 + 124 + w * h * 4).to_le_bytes());
        b[18..22].copy_from_slice(&w.to_le_bytes());
        b[22..26].copy_from_slice(&h.to_le_bytes());
        b[34..38].copy_from_slice(&(w * h * 4).to_le_bytes());
        let mut n = 1u32;
        for _ in 0..w * h {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            b.extend_from_slice(&n.to_le_bytes());
        }
        let (bmp, jpg) = (d.join("n.bmp"), d.join("n.jpg"));
        std::fs::write(&bmp, b).unwrap();
        super::save_as(&bmp, &jpg, None, 0, false, true).unwrap();
        // held upright: the preview says so
        let j = crate::jpeg::with_orientation(&std::fs::read(&jpg).unwrap(), 6).unwrap();
        let mut raw = vec![1u8; 500];
        raw.extend_from_slice(&j);
        raw.extend_from_slice(&[0; 500]);
        let f = d.join("bild.raf");
        std::fs::write(&f, raw).unwrap();
        assert_eq!(super::upright_bgra(&f, 0, false, true).map(|(w, h, _)| (w, h)), Some((h, w)));
        super::save_as(&f, &d.join("bild.png"), None, 0, false, true).unwrap();
        let t = crate::thumbs::raw_thumb(&f, 96).unwrap();
        assert!(t.h > t.w && t.pixels.len() == (t.w * t.h * 4) as usize, "{} × {}", t.w, t.h);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn transparent_goes_onto_white_as_jpeg_or_bmp() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let d = crate::util::test_dir("gimbo-on-white");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        // black everywhere, see-through but for one pixel
        let (clear, out) = (d.join("logo.bmp"), d.join("fertig.bmp"));
        let mut b = bmp_v5(true);
        let at = b.len() - 16;
        b[at..].copy_from_slice(&[0, 0, 0, 0, 0, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0]);
        std::fs::write(&clear, b).unwrap();
        super::save_as(&clear, &out, None, 0, false, true).unwrap();
        let (w, h, px) = super::upright_bgra(&out, 0, false, false).unwrap();
        assert_eq!((w, h), (2, 2));
        let dark = px.chunks_exact(4).filter(|p| p[..3] == [0, 0, 0]).count();
        let white = px.chunks_exact(4).filter(|p| p[..3] == [255, 255, 255]).count();
        assert_eq!((dark, white), (1, 3), "{px:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn every_line_gets_its_own_white() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let d = crate::util::test_dir("gimbo-on-white-lines");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        // 3 x 130, more than one strip and lines that need padding: each line its own colour and
        // transparency (stored from the bottom up)
        let small = bmp_v5(true);
        let mut b = small[..small.len() - 16].to_vec();
        b[18..22].copy_from_slice(&3i32.to_le_bytes());
        b[22..26].copy_from_slice(&130i32.to_le_bytes());
        let line = |y: u32| [(y * 7 % 256) as u8, (y * 3 % 256) as u8, (y % 256) as u8, if y % 2 == 0 { 255 } else { 0 }];
        for y in (0..130).rev() {
            for _ in 0..3 {
                b.extend_from_slice(&line(y));
            }
        }
        let size = (b.len() as u32).to_le_bytes();
        b[2..6].copy_from_slice(&size);
        b[34..38].copy_from_slice(&(3u32 * 130 * 4).to_le_bytes());
        let (from, to) = (d.join("a.bmp"), d.join("b.bmp"));
        std::fs::write(&from, b).unwrap();
        super::save_as(&from, &to, None, 0, false, false).unwrap();
        let (w, h, px) = super::upright_bgra(&to, 0, false, false).unwrap();
        assert_eq!((w, h), (3, 130));
        for (i, p) in px.chunks_exact(4).enumerate() {
            let c = line(i as u32 / 3);
            let want = if c[3] == 255 { [c[0], c[1], c[2]] } else { [255; 3] };
            assert_eq!(p[..3], want, "{i}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_turn_named_only_in_the_xmp_is_gone_on_from() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let d = crate::util::test_dir("gimbo-xmp-turn");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let (bmp, f) = (d.join("a.bmp"), d.join("a.jpg"));
        std::fs::write(&bmp, bmp_v5(false)).unwrap();
        super::save_as(&bmp, &f, None, 0, false, false).unwrap();
        let plain = std::fs::read(&f).unwrap();
        let mut seg = b"http://ns.adobe.com/xap/1.0/\0".to_vec();
        seg.extend_from_slice(br#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="" xmlns:tiff="http://ns.adobe.com/tiff/1.0/" tiff:Orientation="6"/></rdf:RDF></x:xmpmeta>"#);
        let mut j = vec![0xFF, 0xD8, 0xFF, 0xE1];
        j.extend_from_slice(&(seg.len() as u16 + 2).to_be_bytes());
        j.extend_from_slice(&seg);
        j.extend_from_slice(&plain[2..]);
        assert_eq!(crate::jpeg::orientation_tag(&j), None);
        std::fs::write(&f, &j).unwrap();
        assert_eq!(crate::decode::file_orientation(&f), Some(6));
        assert_eq!(super::save_rotation(&f, 1, false, true), Ok(true));
        let want = crate::jpeg::turned(6, 1, false);
        assert_ne!(want, crate::jpeg::turned(1, 1, false));
        assert_eq!(crate::jpeg::orientation_tag(&std::fs::read(&f).unwrap()), Some(want));
        assert_eq!(crate::decode::file_orientation(&f), Some(want));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn transparent_bmp_is_not_turned_in_place() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let d = crate::util::test_dir("gimbo-bmp-alpha");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let clear = d.join("clear.bmp");
        std::fs::write(&clear, bmp_v5(true)).unwrap();
        // its transparency would be gone: refused, the file is as it was
        assert!(!super::plain_picture(&clear, false));
        assert!(super::save_rotation(&clear, 1, false, true).is_err());
        assert_eq!(std::fs::read(&clear).unwrap(), bmp_v5(true));
        // one without transparency is turned: 2 × 2 with red, green, blue, grey
        let solid = d.join("solid.bmp");
        std::fs::write(&solid, bmp_v5(false)).unwrap();
        let before = super::upright_bgra(&solid, 1, false, false).unwrap();
        assert_eq!(super::save_rotation(&solid, 1, false, true), Ok(false));
        assert_eq!(super::upright_bgra(&solid, 0, false, false).unwrap(), before);
        // but not one with a colour profile inside, nor something else named .bmp
        let mut own = bmp_v5(false);
        own[14 + 56..14 + 60].copy_from_slice(&0x4D42_4544u32.to_le_bytes());
        assert!(!super::bmp_plain(&own) && !super::bmp_plain(b"GIF89a"));
        // into a PNG it may go
        let png = d.join("clear.png");
        assert!(super::save_as(&clear, &png, None, 0, false, true).is_ok());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A small JPEG turned by EXIF (orientation 6) with an ISO value.
    unsafe fn exif_jpeg(path: &std::path::Path) {
        use super::*;
        use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
        use windows::Win32::System::Variant::VT_UI2;
        unsafe {
            let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
            let px = vec![128u8; 4 * 2 * 3];
            let bmp = f.CreateBitmapFromMemory(4, 2, &GUID_WICPixelFormat24bppBGR, 12, &px).unwrap();
            let stream = f.CreateStream().unwrap();
            let w = WStr::new(path);
            stream.InitializeFromFilename(w.p(), GENERIC_WRITE.0).unwrap();
            let enc = f.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null()).unwrap();
            enc.Initialize(&stream, WICBitmapEncoderNoCache).unwrap();
            let (mut fe, mut props) = (None, None);
            enc.CreateNewFrame(&mut fe, &mut props).unwrap();
            let fe = fe.unwrap();
            fe.Initialize(props.as_ref()).unwrap();
            fe.SetSize(4, 2).unwrap();
            let mut pf = GUID_WICPixelFormat24bppBGR;
            fe.SetPixelFormat(&mut pf).unwrap();
            // a colour profile of Windows' own
            let icc = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\spool\drivers\color\sRGB Color Space Profile.icm");
            let c = f.CreateColorContext().unwrap();
            c.InitializeFromFilename(WStr::new(&icc).p()).unwrap();
            fe.SetColorContexts(&[Some(c)]).unwrap();
            let q = fe.GetMetadataQueryWriter().unwrap();
            for (name, val) in [(windows::core::w!("/app1/ifd/{ushort=274}"), 6u16), (windows::core::w!("/app1/ifd/exif/{ushort=34855}"), 400)] {
                let mut v = PROPVARIANT::default();
                (*v.Anonymous.Anonymous).vt = VT_UI2;
                (*v.Anonymous.Anonymous).Anonymous.uiVal = val;
                q.SetMetadataByName(name, &v).unwrap();
            }
            fe.WriteSource(&bmp, std::ptr::null()).unwrap();
            fe.Commit().unwrap();
            enc.Commit().unwrap();
        }
    }

    #[test]
    fn save_as_keeps_exif_upright() {
        use super::*;
        let d = crate::util::test_dir("gimbo-save-exif");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let (src, dest) = (d.join("quer.jpg"), d.join("kopie.jpg"));
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            exif_jpeg(&src);
        }
        super::encode(&src, &dest, GUID_ContainerFormatJpeg, None, 0, false, true, super::How { exif: true, ..Default::default() }).unwrap();
        unsafe {
            let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
            let w = WStr::new(&dest);
            let dec = f.CreateDecoderFromFilename(w.p(), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).unwrap();
            let frame = dec.GetFrame(0).unwrap();
            let (mut fw, mut fh) = (0u32, 0u32);
            frame.GetSize(&mut fw, &mut fh).unwrap();
            // turned into the pixels, and said so: not turned a second time when shown
            assert_eq!((fw, fh), (2, 4));
            assert_eq!(crate::decode::orientation(&frame), 1);
            // the camera's data came along
            let q = frame.GetMetadataQueryReader().unwrap();
            let mut v = windows::Win32::System::Com::StructuredStorage::PROPVARIANT::default();
            q.GetMetadataByName(windows::core::w!("/app1/ifd/exif/{ushort=34855}"), &mut v).unwrap();
            assert_eq!((*v.Anonymous.Anonymous).Anonymous.uiVal, 400);
        }
        // a profile is read as colour or not
        unsafe {
            let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
            let c = f.CreateColorContext().unwrap();
            let icc = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\spool\drivers\color\sRGB Color Space Profile.icm");
            c.InitializeFromFilename(WStr::new(&icc).p()).unwrap();
            assert_eq!(super::rgb_profile(&c), Some(true));
            let mut grey = vec![0u8; 128];
            grey[16..20].copy_from_slice(b"GRAY");
            let g = f.CreateColorContext().unwrap();
            if g.InitializeFromMemory(&grey).is_ok() {
                assert_eq!(super::rgb_profile(&g), Some(false));
            }
        }
        // the colour profile once (twice, readers drop it)
        let count = |p: &std::path::Path| std::fs::read(p).unwrap().windows(11).filter(|w| w == b"ICC_PROFILE").count();
        assert_eq!(count(&src), 1);
        assert_eq!(count(&dest), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn replace_writes_through_and_leaves_no_temp() {
        let d = crate::util::test_dir("gimbo-replace-test");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("bild.jpg");
        std::fs::write(&p, b"alt").unwrap();
        super::replace_with(&p, b"neu").unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"neu");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn failed_turn_leaves_no_file() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        // a TIFF whose pixel data lies past the end of the file: Windows notices only while
        // writing the new file
        let d = crate::util::test_dir("gimbo-turn-test");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut t = b"II*\0\x08\0\0\0".to_vec();
        let tags: [(u16, u16, u32); 9] = [(256, 3, 64), (257, 3, 64), (258, 3, 8), (259, 3, 1), (262, 3, 1), (273, 4, 1_000_000), (277, 3, 1), (278, 3, 64), (279, 4, 4096)];
        t.extend_from_slice(&(tags.len() as u16).to_le_bytes());
        for (tag, ty, v) in tags {
            t.extend_from_slice(&tag.to_le_bytes());
            t.extend_from_slice(&ty.to_le_bytes());
            t.extend_from_slice(&1u32.to_le_bytes());
            t.extend_from_slice(&v.to_le_bytes());
        }
        t.extend_from_slice(&0u32.to_le_bytes());
        let p = d.join("kaputt.tif");
        std::fs::write(&p, &t).unwrap();
        assert!(super::save_rotation(&p, 1, false, true).is_err());
        // "Save as" over an existing file: it stays as it was
        let over = d.join("vorhanden.png");
        std::fs::write(&over, b"alt").unwrap();
        assert!(super::save_as(&p, &over, None, 0, false, true).is_err());
        assert_eq!(std::fs::read(&over).unwrap(), b"alt");
        let left: Vec<_> = std::fs::read_dir(&d).unwrap().flatten().map(|e| e.file_name()).collect();
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(left.len(), 2, "{left:?}");
    }

    #[test]
    fn deep_pictures_are_not_turned_in_place() {
        use windows::Win32::Graphics::Imaging::*;
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let d = crate::util::test_dir("gimbo-turn-deep");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        // a 16 bit grey PNG and an 8 bit one, written by Windows itself
        let write = |name: &str, pf: windows::core::GUID, bpp: u32| -> std::path::PathBuf {
            let p = d.join(name);
            unsafe {
                let f: IWICImagingFactory = windows::Win32::System::Com::CoCreateInstance(&CLSID_WICImagingFactory, None, windows::Win32::System::Com::CLSCTX_INPROC_SERVER).unwrap();
                let s = f.CreateStream().unwrap();
                let w = crate::util::WStr::new(&p);
                s.InitializeFromFilename(w.p(), windows::Win32::Foundation::GENERIC_WRITE.0).unwrap();
                let enc = f.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null()).unwrap();
                enc.Initialize(&s, WICBitmapEncoderNoCache).unwrap();
                let (mut fe, mut props) = (None, None);
                enc.CreateNewFrame(&mut fe, &mut props).unwrap();
                let fe = fe.unwrap();
                fe.Initialize(props.as_ref()).unwrap();
                fe.SetSize(4, 2).unwrap();
                let mut want = pf;
                fe.SetPixelFormat(&mut want).unwrap();
                assert_eq!(want, pf);
                let px = vec![0x55u8; (4 * bpp / 8 * 2) as usize];
                fe.WritePixels(2, 4 * bpp / 8, &px).unwrap();
                fe.Commit().unwrap();
                enc.Commit().unwrap();
            }
            p
        };
        // the clipboard gets the picture upright and turned like the view
        let flat0 = write("quer.png", GUID_WICPixelFormat8bppGray, 8);
        assert_eq!(super::upright_bgra(&flat0, 0, false, false).map(|p| (p.0, p.1)), Some((4, 2)));
        assert_eq!(super::upright_bgra(&flat0, 1, false, false).map(|p| (p.0, p.1)), Some((2, 4)));
        let deep = write("tief.png", GUID_WICPixelFormat16bppGray, 16);
        let before = std::fs::read(&deep).unwrap();
        assert!(super::save_rotation(&deep, 1, false, true).is_err());
        assert_eq!(std::fs::read(&deep).unwrap(), before, "the 16 bit picture stays as it was");
        let flat = write("flach.png", GUID_WICPixelFormat8bppGray, 8);
        assert_eq!(super::save_rotation(&flat, 1, false, true), Ok(false));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn orientation_from_file_bytes() {
        let plain = [0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00, 0xFF, 0xDA, 0x00, 0x02];
        assert_eq!(crate::jpeg::orientation_tag(&plain), None);
        let turned = crate::jpeg::with_orientation(&plain, 6).unwrap();
        assert_eq!(crate::jpeg::orientation_tag(&turned), Some(6));
        let again = crate::jpeg::with_orientation(&turned, 3).unwrap();
        assert_eq!(crate::jpeg::orientation_tag(&again), Some(3));
        assert_eq!(again.len(), turned.len());
    }
}
