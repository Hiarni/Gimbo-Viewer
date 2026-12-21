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

pub struct Page {
    pub doc: u64,
    pub index: u32,
    pub width: u32,
    pub h: u32,
    pub pixels: Vec<u8>,
    /// instead of pixels: the text recognised on the page (empty when Windows has no recogniser)
    pub ocr: Option<Vec<crate::ocr::Line>>,
}

enum Ask {
    Render { doc: u64, index: u32, width: u32 },
    Ocr { doc: u64, index: u32 },
}

pub struct Pdf {
    pub id: u64,
    pub pages: u32,
    /// page sizes in points (1/72 inch)
    pub sizes: Vec<(f32, f32)>,
    tx: Sender<Ask>,
}

/// Opens the PDF on a worker; `Err` holds a message for the person.
pub fn open(path: PathBuf, id: u64, out: Sender<Page>, hwnd: HWND, msg: u32) -> Result<Pdf, String> {
    let (tx, rx) = channel::<Ask>();
    let (ready_tx, ready_rx) = channel::<Result<(u32, Vec<(f32, f32)>), String>>();
    let h = hwnd.0 as isize;
    std::thread::Builder::new()
        .name("pdf".into())
        .spawn(move || worker(path, rx, ready_tx, out, h, msg))
        .map_err(|e| e.to_string())?;
    let (pages, sizes) = ready_rx.recv().map_err(|e| e.to_string())??;
    Ok(Pdf { id, pages, sizes, tx })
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

fn worker(path: PathBuf, rx: Receiver<Ask>, ready: Sender<Result<(u32, Vec<(f32, f32)>), String>>, out: Sender<Page>, hwnd: isize, msg: u32) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let doc = (|| -> windows::core::Result<PdfDocument> {
        let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.join()?;
        PdfDocument::LoadFromFileAsync(&file)?.join()
    })();
    let doc = match doc {
        Ok(d) => d,
        Err(e) => {
            let protected = e.code().0 as u32 == 0x8007_052B;
            let _ = ready.send(Err(if protected {
                crate::util::tx("Das PDF ist mit einem Kennwort geschützt", "The PDF is protected by a password").into()
            } else {
                format!("{} ({})", crate::util::tx("Windows kann dieses PDF nicht öffnen", "Windows cannot open this PDF"), e.message())
            }));
            return;
        }
    };
    let pages = doc.PageCount().unwrap_or(0);
    let sizes: Vec<(f32, f32)> = (0..pages)
        .map(|i| doc.GetPage(i).and_then(|p| p.Size()).map(|s| (s.Width, s.Height)).unwrap_or((612.0, 792.0)))
        .collect();
    if pages == 0 {
        let _ = ready.send(Err(crate::util::tx("Das PDF hat keine Seiten", "The PDF has no pages").into()));
        return;
    }
    let _ = ready.send(Ok((pages, sizes)));
    let wic: Option<IWICImagingFactory> = unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok() };
    let Some(wic) = wic else { return };
    // the recogniser is made with the first page that wants it
    let mut engine: Option<Option<windows::Media::Ocr::OcrEngine>> = None;
    let send = |p: Page| -> bool {
        if out.send(p).is_err() {
            return false;
        }
        unsafe {
            let _ = PostMessageW(Some(HWND(hwnd as *mut _)), msg, WPARAM(0), LPARAM(0));
        }
        true
    };
    while let Ok(first) = rx.recv() {
        // only the newest wishes count: scrolling fast asks for many pages
        let mut asks = vec![first];
        while let Ok(a) = rx.try_recv() {
            asks.push(a);
        }
        let mut renders = Vec::new();
        let mut reads = Vec::new();
        for a in asks.into_iter().rev() {
            match a {
                Ask::Render { doc, index, width } => renders.push((doc, index, width)),
                Ask::Ocr { doc, index } => reads.push((doc, index)),
            }
        }
        // pictures first: they are what one sees
        for (id, index, width) in renders.into_iter().take(6) {
            if let Some((h, pixels)) = render(&doc, &wic, index, width) {
                if !send(Page { doc: id, index, width, h, pixels, ocr: None }) {
                    return;
                }
            }
        }
        for (id, index) in reads.into_iter().take(4) {
            let e = engine.get_or_insert_with(crate::ocr::engine);
            let lines = match e {
                Some(e) => read_page(&doc, e, index),
                None => Vec::new(),
            };
            if !send(Page { doc: id, index, width: 0, h: 0, pixels: Vec::new(), ocr: Some(lines) }) {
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
        crate::ocr::bitmap(&s)
    })();
    bmp.map(|b| crate::ocr::recognize(engine, &b)).unwrap_or_default()
}

/// BMP needs no compressing and uncompressing on the way.
const BMP_ENCODER: GUID = GUID::from_u128(0x69be8bb4_d66d_47c8_865a_ed1589433782);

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
