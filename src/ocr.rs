//! Text in PDF pages and pictures through the text recognition Windows has (Windows.Media.Ocr):
//! offline, no download, in the languages of the user profile.

use std::path::Path;

use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapFlip, BitmapPixelFormat, BitmapRotation, BitmapTransform, ColorManagementMode, ExifOrientationMode, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::IRandomAccessStream;
use windows::Storage::{FileAccessMode, StorageFile};
use windows::core::HSTRING;

/// A recognised word: its text and box as parts of the page or picture (left, top, width, height in 0..1).
#[derive(Clone, Debug, Default)]
pub struct Word {
    pub text: String,
    pub r: [f32; 4],
}

#[derive(Clone, Debug, Default)]
pub struct Line {
    pub words: Vec<Word>,
}

impl Line {
    /// The words with one space between.
    pub fn text(&self) -> String {
        self.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")
    }

    /// Where each word starts and ends in `text()` (chars).
    pub fn spans(&self) -> Vec<(usize, usize)> {
        let mut at = 0;
        self.words
            .iter()
            .map(|w| {
                let n = w.text.chars().count();
                let s = (at, at + n);
                at += n + 1;
                s
            })
            .collect()
    }
}

/// The recogniser for the user's languages (else the first one Windows has); None when Windows has none.
pub fn engine() -> Option<OcrEngine> {
    OcrEngine::TryCreateFromUserProfileLanguages().ok().or_else(|| {
        let langs = OcrEngine::AvailableRecognizerLanguages().ok()?;
        let first: Language = langs.GetAt(0).ok()?;
        OcrEngine::TryCreateFromLanguage(&first).ok()
    })
}

pub fn recognize(engine: &OcrEngine, bmp: &SoftwareBitmap) -> Vec<Line> {
    let w = bmp.PixelWidth().unwrap_or(1).max(1) as f32;
    let h = bmp.PixelHeight().unwrap_or(1).max(1) as f32;
    let Ok(res) = engine.RecognizeAsync(bmp).and_then(|op| op.join()) else { return Vec::new() };
    let Ok(lines) = res.Lines() else { return Vec::new() };
    let mut out = Vec::new();
    for line in lines {
        let Ok(words) = line.Words() else { continue };
        let mut l = Line::default();
        for word in words {
            let (Ok(t), Ok(r)) = (word.Text(), word.BoundingRect()) else { continue };
            l.words.push(Word { text: t.to_string_lossy(), r: [r.X / w, r.Y / h, r.Width / w, r.Height / h] });
        }
        if !l.words.is_empty() {
            out.push(l);
        }
    }
    out
}

/// A picture in a stream as the recogniser takes it: BGRA, at most as large as it reads, turned
/// as the view shows it (`rot` quarter turns clockwise, then mirrored).
pub fn bitmap(stream: &IRandomAccessStream, rot: u8, flip: bool) -> Option<SoftwareBitmap> {
    let dec = BitmapDecoder::CreateAsync(stream).ok()?.join().ok()?;
    let max = OcrEngine::MaxImageDimension().unwrap_or(10_000).max(1);
    let (w, h) = (dec.OrientedPixelWidth().ok()?, dec.OrientedPixelHeight().ok()?);
    let t = BitmapTransform::new().ok()?;
    if w.max(h) > max {
        let f = max as f64 / w.max(h) as f64;
        t.SetScaledWidth(((dec.PixelWidth().ok()? as f64) * f).floor().max(1.0) as u32).ok()?;
        t.SetScaledHeight(((dec.PixelHeight().ok()? as f64) * f).floor().max(1.0) as u32).ok()?;
    }
    // Windows mirrors first and turns after: the other way round, the turn goes backwards
    let r = if flip { (4 - rot % 4) % 4 } else { rot % 4 };
    t.SetRotation([BitmapRotation::None, BitmapRotation::Clockwise90Degrees, BitmapRotation::Clockwise180Degrees, BitmapRotation::Clockwise270Degrees][r as usize]).ok()?;
    t.SetFlip(if flip { BitmapFlip::Horizontal } else { BitmapFlip::None }).ok()?;
    dec.GetSoftwareBitmapTransformedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied, &t, ExifOrientationMode::RespectExifOrientation, ColorManagementMode::DoNotColorManage)
        .ok()?
        .join()
        .ok()
}

/// All text in a picture file as the view shows it, line by line; Err holds a message for the
/// person.
pub fn file_text(path: &Path, rot: u8, flip: bool) -> Result<String, String> {
    let engine = engine().ok_or_else(|| crate::util::tx("Windows hat keine Texterkennung für diese Sprache", "Windows has no text recognition for this language").to_string())?;
    let bmp = (|| -> Option<SoftwareBitmap> {
        let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str())).ok()?.join().ok()?;
        let stream: IRandomAccessStream = file.OpenAsync(FileAccessMode::Read).ok()?.join().ok()?;
        bitmap(&stream, rot, flip)
    })()
    .ok_or_else(|| crate::util::tx("Das Bild kann nicht gelesen werden", "The picture cannot be read").to_string())?;
    Ok(recognize(&engine, &bmp).iter().map(Line::text).collect::<Vec<_>>().join("\r\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The recogniser gets the picture exactly as it is on screen, whatever its EXIF turn, the
    /// view's turn and mirror.
    #[test]
    fn turned_as_on_screen() {
        use windows::Storage::Streams::{Buffer, DataReader};
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let d = std::env::temp_dir().join(format!("gimbo-ocr-turn-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        // 3 × 2 pixels, each another colour (BMP, bottom row first)
        let px: [[u8; 3]; 6] = [[0, 0, 0], [40, 0, 0], [80, 0, 0], [0, 90, 0], [0, 130, 0], [0, 170, 0]];
        let mut b = b"BM".to_vec();
        for x in [54u32 + 24, 0, 54, 40, 3, 2] {
            b.extend_from_slice(&x.to_le_bytes());
        }
        b.extend_from_slice(&[1, 0, 24, 0]);
        b.extend_from_slice(&[0; 24]);
        for row in px.chunks(3) {
            row.iter().for_each(|p| b.extend_from_slice(p));
            b.extend_from_slice(&[0; 3]);
        }
        let f = d.join("sechs.bmp");
        std::fs::write(&f, &b).unwrap();
        // the same as a JPEG lying on its side by EXIF
        let j = d.join("sechs.jpg");
        crate::edit::save_as(&f, &j, None, 0, false, true).unwrap();
        let side = crate::jpeg::with_orientation(&std::fs::read(&j).unwrap(), 6).unwrap();
        std::fs::write(&j, side).unwrap();
        for (f, rot, flip) in [&f, &j].into_iter().flat_map(|f| (0..4u8).flat_map(move |r| [(f, r, false), (f, r, true)])) {
            let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(f.as_os_str())).unwrap().join().unwrap();
            let s: IRandomAccessStream = file.OpenAsync(FileAccessMode::Read).unwrap().join().unwrap();
            let got = bitmap(&s, rot, flip).unwrap();
            let (w, h) = (got.PixelWidth().unwrap() as u32, got.PixelHeight().unwrap() as u32);
            let buf = Buffer::Create(w * h * 4).unwrap();
            got.CopyToBuffer(&buf).unwrap();
            let mut bytes = vec![0u8; (w * h * 4) as usize];
            DataReader::FromBuffer(&buf).unwrap().ReadBytes(&mut bytes).unwrap();
            let want = crate::edit::upright_bgra(f, rot, flip, false).unwrap();
            assert_eq!((w, h, bytes), want, "{} {rot} {flip}", f.display());
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn spans_follow_the_words() {
        let w = |t: &str| Word { text: t.into(), r: [0.0; 4] };
        let l = Line { words: vec![w("Miete"), w("820"), w("Euro")] };
        assert_eq!(l.text(), "Miete 820 Euro");
        assert_eq!(l.spans(), vec![(0, 5), (6, 9), (10, 14)]);
    }
}
