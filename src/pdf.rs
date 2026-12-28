//! PDF through the PDF engine Windows has (Windows.Data.Pdf): the document lives on
//! its own thread, pages come back as pixels in the size they are shown.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Storage::StorageFile;
use windows::Storage::Streams::InMemoryRandomAccessStream;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, IStream};
use windows::Win32::System::WinRT::CreateStreamOverRandomAccessStream;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{GUID, HSTRING};

#[derive(Default)]
pub struct Page {
    pub doc: u64,
    pub index: u32,
    pub width: u32,
    pub h: u32,
    pub pixels: Vec<u8>,
    /// instead of pixels: the text recognised on the page (empty when Windows has no recogniser)
    pub ocr: Option<Vec<crate::ocr::Line>>,
    /// the wish was dropped for newer ones (no pixels, no text): ask again if still wanted
    pub skipped: bool,
    /// instead of a page: the document is open (pages and their sizes in points) or cannot be.
    /// Sent once with every page the size of the first, again once all sizes are read.
    pub opened: Option<Result<(u32, Vec<(f32, f32)>), String>>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Ask {
    Render { doc: u64, index: u32, width: u32 },
    Ocr { doc: u64, index: u32 },
}

/// The wishes to do now, newest first (at most 6 pictures, then 4 texts), and the dropped ones.
fn sort_asks(asks: Vec<Ask>) -> (Vec<Ask>, Vec<Ask>) {
    let (mut now, mut dropped) = (Vec::new(), Vec::new());
    let (mut renders, mut reads) = (0, 0);
    for a in asks.into_iter().rev() {
        let n = match a {
            Ask::Render { .. } => &mut renders,
            Ask::Ocr { .. } => &mut reads,
        };
        *n += 1;
        let keep = match a {
            Ask::Render { .. } => *n <= 6,
            Ask::Ocr { .. } => *n <= 4,
        };
        if keep { now.push(a) } else { dropped.push(a) }
    }
    // pictures first: they are what one sees
    now.sort_by_key(|a| matches!(a, Ask::Ocr { .. }));
    (now, dropped)
}

pub struct Pdf {
    pub id: u64,
    pub pages: u32,
    /// page sizes in points (1/72 inch)
    pub sizes: Vec<(f32, f32)>,
    tx: Sender<Ask>,
}

/// Opens the PDF on a worker without waiting for it: the pages come as a Page with `opened`
/// (no pages until then). `Err` only when no worker could start.
pub fn open(path: PathBuf, id: u64, out: Sender<Page>, hwnd: HWND, msg: u32) -> Result<Pdf, String> {
    let (tx, rx) = channel::<Ask>();
    let h = hwnd.0 as isize;
    std::thread::Builder::new()
        .name("pdf".into())
        .spawn(move || worker(path, id, rx, out, h, msg))
        .map_err(|e| e.to_string())?;
    Ok(Pdf { id, pages: 0, sizes: Vec::new(), tx })
}

impl Pdf {
    pub fn render(&self, index: u32, width: u32) {
        let _ = self.tx.send(Ask::Render { doc: self.id, index, width });
    }

    /// Reads the text of a page (it comes back as a Page with `ocr`).
    pub fn recognize(&self, index: u32) {
        let _ = self.tx.send(Ask::Ocr { doc: self.id, index });
    }
}

fn worker(path: PathBuf, id: u64, rx: Receiver<Ask>, out: Sender<Page>, hwnd: isize, msg: u32) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let send = |p: Page| -> bool {
        if out.send(p).is_err() {
            return false;
        }
        unsafe {
            let _ = PostMessageW(Some(HWND(hwnd as *mut _)), msg, WPARAM(0), LPARAM(0));
        }
        true
    };
    let ready = |r: Result<(u32, Vec<(f32, f32)>), String>| send(Page { doc: id, opened: Some(r), ..Default::default() });
    let doc = (|| -> windows::core::Result<PdfDocument> {
        let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.join()?;
        PdfDocument::LoadFromFileAsync(&file)?.join()
    })();
    let doc = match doc {
        Ok(d) => d,
        Err(e) => {
            let protected = e.code().0 as u32 == 0x8007_052B;
            ready(Err(if protected {
                crate::util::tx("Das PDF ist mit einem Kennwort geschützt", "The PDF is protected by a password").into()
            } else {
                format!("{} ({})", crate::util::tx("Windows kann dieses PDF nicht öffnen", "Windows cannot open this PDF"), e.message())
            }));
            return;
        }
    };
    let pages = doc.PageCount().unwrap_or(0);
    if pages == 0 {
        ready(Err(crate::util::tx("Das PDF hat keine Seiten", "The PDF has no pages").into()));
        return;
    }
    let size = |i: u32| doc.GetPage(i).and_then(|p| p.Size()).map(|s| (s.Width, s.Height)).unwrap_or((612.0, 792.0));
    // the first page at once; the others are read between the pages asked for (a thousand pages
    // take seconds), and sent when there is one of another size
    let mut sizes = vec![size(0); pages as usize];
    let mut sized = 1u32;
    if !ready(Ok((pages, sizes.clone()))) {
        return;
    }
    let wic: Option<IWICImagingFactory> = unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok() };
    let Some(wic) = wic else { return };
    // the recogniser is made with the first page that wants it
    let mut engine: Option<Option<windows::Media::Ocr::OcrEngine>> = None;
    loop {
        let first = if sized < pages {
            match rx.try_recv() {
                Ok(a) => a,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    let end = (sized + 32).min(pages);
                    for i in sized..end {
                        sizes[i as usize] = size(i);
                    }
                    sized = end;
                    if sized == pages && sizes.iter().any(|s| *s != sizes[0]) && !ready(Ok((pages, sizes.clone()))) {
                        return;
                    }
                    continue;
                }
                Err(_) => return,
            }
        } else {
            match rx.recv() {
                Ok(a) => a,
                Err(_) => return,
            }
        };
        // only the newest wishes count: scrolling fast asks for many pages
        let mut asks = vec![first];
        while let Ok(a) = rx.try_recv() {
            asks.push(a);
        }
        let (now, dropped) = sort_asks(asks);
        // the window forgets the dropped wishes, so it asks again for the pages still on screen
        if !dropped.is_empty() {
            unsafe {
                let _ = PostMessageW(Some(HWND(hwnd as *mut _)), msg, WPARAM(0), LPARAM(0));
            }
        }
        for a in dropped {
            let p = match a {
                Ask::Render { doc, index, width } => Page { doc, index, width, skipped: true, ..Default::default() },
                Ask::Ocr { doc, index } => Page { doc, index, ocr: Some(Vec::new()), skipped: true, ..Default::default() },
            };
            if out.send(p).is_err() {
                return;
            }
        }
        for a in now {
            let page = match a {
                Ask::Render { doc: id, index, width } => match render(&doc, &wic, index, width) {
                    Some((h, pixels)) => Page { doc: id, index, width, h, pixels, ..Default::default() },
                    // (told as well, without a height: the window asks again in a while)
                    None => Page { doc: id, index, width, ..Default::default() },
                },
                Ask::Ocr { doc: id, index } => {
                    let e = engine.get_or_insert_with(crate::ocr::engine);
                    let lines = match e {
                        Some(e) => read_page(&doc, e, index),
                        None => Vec::new(),
                    };
                    Page { doc: id, index, ocr: Some(lines), ..Default::default() }
                }
            };
            if !send(page) {
                return;
            }
        }
    }
}

/// The page large enough for the recogniser (about 200 dpi), read for text.
fn read_page(doc: &PdfDocument, engine: &windows::Media::Ocr::OcrEngine, index: u32) -> Vec<crate::ocr::Line> {
    let bmp = (|| -> Option<windows::Graphics::Imaging::SoftwareBitmap> {
        let page = doc.GetPage(index).ok()?;
        let size = page.Size().ok()?;
        let max = windows::Media::Ocr::OcrEngine::MaxImageDimension().unwrap_or(10_000) as f32;
        let f = (2.8f32).min(max / size.Width.max(size.Height).max(1.0));
        let stream = InMemoryRandomAccessStream::new().ok()?;
        let opt = PdfPageRenderOptions::new().ok()?;
        opt.SetDestinationWidth((size.Width * f).max(1.0) as u32).ok()?;
        opt.SetBitmapEncoderId(BMP_ENCODER).ok()?;
        page.RenderWithOptionsToStreamAsync(&stream, &opt).ok()?.join().ok()?;
        stream.Seek(0).ok()?;
        let s: windows::Storage::Streams::IRandomAccessStream = windows::core::Interface::cast(&stream).ok()?;
        crate::ocr::bitmap(&s, 0, false)
    })();
    bmp.map(|b| crate::ocr::recognize(engine, &b)).unwrap_or_default()
}

/// BMP needs no compressing and uncompressing on the way.
const BMP_ENCODER: GUID = GUID::from_u128(0x69be8bb4_d66d_47c8_865a_ed1589433782);

/// A PDF opened for the printer, on a thread of its own.
pub struct Printing {
    doc: PdfDocument,
    wic: IWICImagingFactory,
    pub pages: u32,
}

impl Printing {
    pub fn open(path: &std::path::Path) -> Option<Printing> {
        let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str())).ok()?.join().ok()?;
        let doc = PdfDocument::LoadFromFileAsync(&file).ok()?.join().ok()?;
        let wic = unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }.ok()?;
        let pages = doc.PageCount().ok()?;
        Some(Printing { doc, wic, pages })
    }

    pub fn size(&self, index: u32) -> Option<(f32, f32)> {
        self.doc.GetPage(index).and_then(|p| p.Size()).ok().map(|s| (s.Width, s.Height))
    }

    pub fn render(&self, index: u32, width: u32) -> Option<(u32, u32, Vec<u8>)> {
        let (h, px) = render(&self.doc, &self.wic, index, width)?;
        Some(((px.len() / 4 / h.max(1) as usize) as u32, h, px))
    }
}

fn render(doc: &PdfDocument, wic: &IWICImagingFactory, index: u32, width: u32) -> Option<(u32, Vec<u8>)> {
    let page = doc.GetPage(index).ok()?;
    let stream = InMemoryRandomAccessStream::new().ok()?;
    let opt = PdfPageRenderOptions::new().ok()?;
    opt.SetDestinationWidth(width).ok()?;
    opt.SetBitmapEncoderId(BMP_ENCODER).ok()?;
    page.RenderWithOptionsToStreamAsync(&stream, &opt).ok()?.join().ok()?;
    stream.Seek(0).ok()?;
    unsafe {
        let s: IStream = CreateStreamOverRandomAccessStream(&stream).ok()?;
        let dec = wic.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
        let frame = dec.GetFrame(0).ok()?;
        let conv = wic.CreateFormatConverter().ok()?;
        conv.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let (mut w, mut h) = (0, 0);
        conv.GetSize(&mut w, &mut h).ok()?;
        let mut px = vec![0u8; (w * h * 4) as usize];
        conv.CopyPixels(std::ptr::null(), w * 4, &mut px).ok()?;
        // the page is white; a missing alpha would make it see-through
        for p in px.chunks_exact_mut(4) {
            p[3] = 255;
        }
        Some((h, px))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropped_wishes_are_told() {
        let r = |index| Ask::Render { doc: 1, index, width: 1024 };
        let o = |index| Ask::Ocr { doc: 1, index };
        // scrolled fast: 10 pictures and 6 texts were asked for, the newest last
        let mut asks: Vec<Ask> = (0..10).map(r).collect();
        asks.extend((0..6).map(o));
        let (now, dropped) = sort_asks(asks);
        // the newest 6 pictures first, then the newest 4 texts
        assert_eq!(now, vec![r(9), r(8), r(7), r(6), r(5), r(4), o(5), o(4), o(3), o(2)]);
        // nothing gets lost: what is not done now comes back to the window
        assert_eq!(dropped.len(), 6);
        assert!(dropped.contains(&r(0)) && dropped.contains(&r(3)) && dropped.contains(&o(0)) && dropped.contains(&o(1)));
        assert_eq!(sort_asks(vec![r(2)]), (vec![r(2)], vec![]));
    }
}
