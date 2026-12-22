//! Saving pictures: a turn without loss (JPEG: only the EXIF orientation changes), and
//! "Save as" with the view's turn, mirror and an optional cut-out, through the Windows codecs.

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::GUID;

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

fn ext_of(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

/// EXIF orientation of a JPEG file's bytes (1 when there is none).
fn jpeg_orientation(data: &[u8]) -> u16 {
    let mut pos = 2;
    while pos + 4 <= data.len() && data[pos] == 0xFF {
        let marker = data[pos + 1];
        if marker == 0xDA || marker == 0xD9 {
            break;
        }
        let len = u16::from_be_bytes([data[pos + 2], data[pos + 3]]) as usize;
        if let Some(seg) = data.get(pos + 4..pos + 2 + len) {
            if marker == 0xE1 && seg.starts_with(b"Exif\0\0") {
                return jpeg::exif_orientation(seg);
            }
        }
        pos += 2 + len;
    }
    1
}

/// Writes next to the target first, then replaces it: a failure leaves the old file whole.
fn replace_with(target: &Path, data: &[u8]) -> Result<(), String> {
    let tmp = target.with_extension("gimbo-tmp");
    if let Err(e) = util::write_synced(&tmp, data) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    std::fs::rename(&tmp, target).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

/// Saves the view's turn (quarter turns clockwise, then mirror) into the file itself.
/// JPEG keeps every pixel (only the orientation tag changes); PNG and BMP are written again
/// without loss when they are plain (see `plain_picture`, `png_plain`). JPEG XR is not: Windows
/// writes it again with loss. Returns whether it was the JPEG way.
pub fn save_rotation(path: &Path, rot: u8, flip: bool) -> Result<bool, String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    if jpeg::is_jpeg(&data) {
        let o = jpeg::turned(jpeg_orientation(&data), rot, flip);
        let out = jpeg::with_orientation(&data, o).ok_or_else(|| tx("JPEG-Aufbau nicht lesbar", "JPEG structure not readable").to_string())?;
        replace_with(path, &out)?;
        return Ok(true);
    }
    let ext = ext_of(path);
    // TIFF often has pages, 16 bit, CMYK or EXIF: written again it would lose them
    if !matches!(ext.as_str(), "png" | "bmp" | "dib") || (ext == "png" && !png_plain(&data)) || !plain_picture(path) {
        return Err(tx(
            "Dieses Format lässt sich nicht ohne Verlust drehen: „Speichern unter“ nutzen (Strg+Umschalt+S)",
            "This format cannot be turned without loss: use “Save as” (Ctrl+Shift+S)",
        )
        .into());
    }
    save_as(path, path, None, rot, flip)?;
    Ok(false)
}

/// Whether writing the picture again (one frame, 8 bit BGRA, no metadata) keeps all of it:
/// one page, at most 8 bit per channel, no CMYK, no colour profile.
fn plain_picture(path: &Path) -> bool {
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
        // a colour profile would be dropped: the colours would change
        let mut n = 0u32;
        frame.GetColorContexts(&mut [], &mut n).is_ok() && n == 0
    }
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
pub fn save_as(src: &Path, dest: &Path, crop: Option<(u32, u32, u32, u32)>, rot: u8, flip: bool) -> Result<(), String> {
    let ext = ext_of(dest);
    let container = container_for(&ext).ok_or_else(|| tx("Dieses Zielformat kann Windows nicht schreiben", "Windows cannot write this format").to_string())?;
    // written beside the target first (the extension decides the format): a failure half way
    // leaves an existing file whole and no half one; `dest` may also be `src` itself
    let tmp = dest.with_extension(format!("gimbo-tmp.{ext}"));
    let r = encode(src, &tmp, container, crop, rot, flip)
        .and_then(|()| util::sync_file(&tmp).map_err(|e| e.to_string()))
        .and_then(|()| std::fs::rename(&tmp, dest).map_err(|e| e.to_string()));
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r?;
    util::trace(&format!("Gespeichert: {}", dest.display()));
    Ok(())
}

/// The picture as it is on screen (EXIF orientation, turn, mirror) as 32 bit BGRA rows, top
/// first: for the clipboard.
pub fn upright_bgra(src: &Path, rot: u8, flip: bool) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let w = WStr::new(src);
        let dec = f.CreateDecoderFromFilename(w.p(), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).ok()?;
        let frame = dec.GetFrame(0).ok()?;
        // a clipboard picture holds at most 2 GB (and a larger one could not be allocated):
        // refused before anything is decoded
        let (mut fw, mut fh) = (0, 0);
        frame.GetSize(&mut fw, &mut fh).ok()?;
        if (fw as u64) * (fh as u64) * 4 > i32::MAX as u64 {
            return None;
        }
        let o = jpeg::turned(crate::decode::orientation(&frame), rot, flip);
        let mut source: IWICBitmapSource = frame.into();
        if o != 1 {
            // the rotator asks the decoder row by row across the whole picture: once in memory
            // (a 12 MP PNG took minutes, now well under a second)
            source = f.CreateBitmapFromSource(&source, WICBitmapCacheOnLoad).ok()?.into();
            let fr = f.CreateBitmapFlipRotator().ok()?;
            fr.Initialize(&source, crate::decode::transform_for(o)).ok()?;
            source = fr.into();
        }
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

/// The WIC part of `save_as`; its objects (which hold `src` open) are gone when it returns.
fn encode(src: &Path, dest: &Path, container: GUID, crop: Option<(u32, u32, u32, u32)>, rot: u8, flip: bool) -> Result<(), String> {
    let e = |e: windows::core::Error| e.message();
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).map_err(e)?;
        let w = WStr::new(src);
        let dec = f.CreateDecoderFromFilename(w.p(), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).map_err(e)?;
        let frame = dec.GetFrame(0).map_err(e)?;
        let o = jpeg::turned(crate::decode::orientation(&frame), rot, flip);
        let mut source: IWICBitmapSource = frame.into();
        if o != 1 {
            // the rotator asks the decoder row by row across the whole picture: once in memory
            // (a 12 MP PNG took minutes, now well under a second)
            source = f.CreateBitmapFromSource(&source, WICBitmapCacheOnLoad).map_err(e)?.into();
            let fr = f.CreateBitmapFlipRotator().map_err(e)?;
            fr.Initialize(&source, crate::decode::transform_for(o)).map_err(e)?;
            source = fr.into();
        }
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
        // JPEG and BMP carry no transparency: 24 bit for them, 32 bit with alpha for the rest
        let want = if container == GUID_ContainerFormatJpeg || container == GUID_ContainerFormatBmp {
            GUID_WICPixelFormat24bppBGR
        } else {
            GUID_WICPixelFormat32bppBGRA
        };
        let conv = f.CreateFormatConverter().map_err(e)?;
        conv.Initialize(&source, &want, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).map_err(e)?;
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
        fe.Initialize(props.as_ref()).map_err(e)?;
        fe.SetSize(ow, oh).map_err(e)?;
        let mut pf = want;
        fe.SetPixelFormat(&mut pf).map_err(e)?;
        fe.WriteSource(&source, std::ptr::null()).map_err(e)?;
        fe.Commit().map_err(e)?;
        enc.Commit().map_err(e)?;
        stream.Commit(windows::Win32::System::Com::STGC_DEFAULT).map_err(e)?;
    }
    Ok(())
}

/// Suggested name for "Save as": next to the original, never over an existing file.
pub fn suggest_name(src: &Path) -> PathBuf {
    let dir = src.parent().map(Path::to_path_buf).unwrap_or_default();
    let stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Bild".into());
    let ext = match ext_of(src).as_str() {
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

/// Sets a picture as the desktop background (all screens).
pub fn set_wallpaper(path: &Path) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{SPI_SETDESKWALLPAPER, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SystemParametersInfoW};
    let w = util::wide(path);
    unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(w.as_ptr() as *mut _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE).is_ok() }
}

#[cfg(test)]
mod tests {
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
    fn replace_writes_through_and_leaves_no_temp() {
        let d = std::env::temp_dir().join("gimbo-replace-test");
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
        let d = std::env::temp_dir().join("gimbo-turn-test");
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
        assert!(super::save_rotation(&p, 1, false).is_err());
        // "Save as" over an existing file: it stays as it was
        let over = d.join("vorhanden.png");
        std::fs::write(&over, b"alt").unwrap();
        assert!(super::save_as(&p, &over, None, 0, false).is_err());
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
        let d = std::env::temp_dir().join("gimbo-turn-deep");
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
        assert_eq!(super::upright_bgra(&flat0, 0, false).map(|p| (p.0, p.1)), Some((4, 2)));
        assert_eq!(super::upright_bgra(&flat0, 1, false).map(|p| (p.0, p.1)), Some((2, 4)));
        let deep = write("tief.png", GUID_WICPixelFormat16bppGray, 16);
        let before = std::fs::read(&deep).unwrap();
        assert!(super::save_rotation(&deep, 1, false).is_err());
        assert_eq!(std::fs::read(&deep).unwrap(), before, "the 16 bit picture stays as it was");
        let flat = write("flach.png", GUID_WICPixelFormat8bppGray, 8);
        assert_eq!(super::save_rotation(&flat, 1, false), Ok(false));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn orientation_from_file_bytes() {
        let plain = [0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00, 0xFF, 0xDA, 0x00, 0x02];
        assert_eq!(super::jpeg_orientation(&plain), 1);
        let turned = crate::jpeg::with_orientation(&plain, 6).unwrap();
        assert_eq!(super::jpeg_orientation(&turned), 6);
        let again = crate::jpeg::with_orientation(&turned, 3).unwrap();
        assert_eq!(super::jpeg_orientation(&again), 3);
        assert_eq!(again.len(), turned.len());
    }
}
