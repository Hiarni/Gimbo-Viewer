//! Printing pictures and PDFs through the dialog of Windows: each page as large as the paper
//! allows, turned when that fits better.

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{GlobalFree, HGLOBAL, HWND};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{DOCINFOW, EndDoc, EndPage, StartDocW, StartPage};
use windows::Win32::UI::Controls::Dialogs::*;
use windows::core::PCWSTR;

use crate::util;

/// What is printed.
pub enum What {
    /// the picture as it is on screen: turned, mirrored, with its colours managed or not
    Picture { path: PathBuf, rot: u8, flip: bool, color: bool },
    Pdf(PathBuf),
}

/// The printer chosen, and which pages (from 1, both included).
pub struct Printer {
    dc: isize,
    pub pages: Option<(u32, u32)>,
}

/// Asks with the dialog of Windows. None: cancelled, or there is no printer.
pub fn ask(owner: HWND, pages: u32) -> Option<Printer> {
    let mut d = PRINTDLGW {
        lStructSize: size_of::<PRINTDLGW>() as u32,
        hwndOwner: owner,
        Flags: PD_RETURNDC | PD_NOSELECTION | PD_USEDEVMODECOPIESANDCOLLATE | if pages < 2 { PD_NOPAGENUMS } else { PD_ALLPAGES },
        nFromPage: 1,
        nToPage: pages.clamp(1, 65535) as u16,
        nMinPage: 1,
        nMaxPage: pages.clamp(1, 65535) as u16,
        nCopies: 1,
        ..Default::default()
    };
    let ok = unsafe { PrintDlgW(&mut d) }.as_bool();
    for h in [d.hDevMode, d.hDevNames] {
        if h != HGLOBAL::default() {
            unsafe {
                let _ = GlobalFree(Some(h));
            }
        }
    }
    if !ok || d.hDC.is_invalid() {
        return None;
    }
    let some = d.Flags.contains(PD_PAGENUMS);
    Some(Printer { dc: d.hDC.0 as isize, pages: some.then(|| (d.nFromPage.min(d.nToPage) as u32, d.nFromPage.max(d.nToPage) as u32)) })
}

/// Where a picture of `w` × `h` goes on paper of `pw` × `ph`, and whether it is turned for that.
fn place(w: u32, h: u32, pw: i32, ph: i32) -> (bool, i32, i32, i32, i32) {
    let turn = (w > h) != (pw > ph) && w != h;
    let (w, h) = if turn { (h, w) } else { (w, h) };
    let f = (pw as f64 / w.max(1) as f64).min(ph as f64 / h.max(1) as f64);
    let (dw, dh) = (((w as f64 * f).round() as i32).clamp(1, pw.max(1)), ((h as f64 * f).round() as i32).clamp(1, ph.max(1)));
    (turn, (pw - dw) / 2, (ph - dh) / 2, dw, dh)
}

/// A quarter turn clockwise.
fn turned(px: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; px.len()];
    for y in 0..h {
        for x in 0..w {
            let (from, to) = ((y * w + x) * 4, (x * h + (h - 1 - y)) * 4);
            out[to..to + 4].copy_from_slice(&px[from..from + 4]);
        }
    }
    out
}

/// Draws one page (32 bit rows, top first; what is see-through becomes white paper).
fn draw(dc: HDC, w: u32, h: u32, mut px: Vec<u8>, pw: i32, ph: i32) -> bool {
    for p in px.chunks_exact_mut(4) {
        let a = p[3] as u32;
        if a < 255 {
            for c in &mut p[..3] {
                *c = ((*c as u32 * a + 255 * (255 - a) + 127) / 255) as u8;
            }
        }
    }
    let (turn, x, y, dw, dh) = place(w, h, pw, ph);
    let (w, h) = if turn {
        px = turned(&px, w as usize, h as usize);
        (h, w)
    } else {
        (w, h)
    };
    let head = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() };
    let info = BITMAPINFO { bmiHeader: head, ..Default::default() };
    unsafe {
        SetStretchBltMode(dc, HALFTONE);
        let _ = SetBrushOrgEx(dc, 0, 0, None);
        StretchDIBits(dc, x, y, dw, dh, 0, 0, w as i32, h as i32, Some(px.as_ptr().cast()), &info, DIB_RGB_COLORS, SRCCOPY) > 0
    }
}

/// Prints on the caller's thread (a worker's); whether it all went to the printer (nothing: the
/// printer's own dialog, where a PDF goes for instance, was cancelled).
pub fn run(what: What, to: Printer) -> Option<bool> {
    run_to(what, to, None)
}

/// As `run`; with a file, what the printer would get goes there instead.
fn run_to(what: What, to: Printer, file: Option<&Path>) -> Option<bool> {
    let mut cancelled = false;
    let dc = HDC(to.dc as *mut _);
    let ok = unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        let (pw, ph) = (GetDeviceCaps(Some(dc), HORZRES), GetDeviceCaps(Some(dc), VERTRES));
        let path: &Path = match &what {
            What::Picture { path, .. } | What::Pdf(path) => path,
        };
        let name = util::wide(Path::new(&util::file_name(path)));
        let file = file.map(util::wide);
        let doc = DOCINFOW {
            cbSize: size_of::<DOCINFOW>() as i32,
            lpszDocName: PCWSTR(name.as_ptr()),
            lpszOutput: file.as_ref().map_or(PCWSTR::null(), |f| PCWSTR(f.as_ptr())),
            ..Default::default()
        };
        // (the program ending waits as long as pages go out, see `finish_writing`)
        let page = |w: u32, h: u32, px: Vec<u8>| {
            util::going();
            !util::STOP.load(std::sync::atomic::Ordering::Relaxed) && StartPage(dc) > 0 && draw(dc, w, h, px, pw, ph) && EndPage(dc) > 0
        };
        let mut start = || {
            let ok = StartDocW(dc, &doc) > 0;
            cancelled = !ok && windows::Win32::Foundation::GetLastError() == windows::Win32::Foundation::ERROR_CANCELLED;
            ok
        };
        match &what {
            What::Picture { path, rot, flip, color } => match crate::edit::upright_bgra(path, *rot, *flip, *color) {
                Some((w, h, px)) => start() && page(w, h, px) && EndDoc(dc) > 0,
                None => false,
            },
            What::Pdf(path) => match crate::pdf::Printing::open(path) {
                Some(p) if start() => {
                    let (from, end) = to.pages.unwrap_or((1, u32::MAX));
                    // (300 dots an inch are plenty, and a page of 600 would take 130 MB)
                    let fine = GetDeviceCaps(Some(dc), LOGPIXELSX).max(1);
                    let f = (300.0 / fine as f64).min(1.0);
                    let all = (from.max(1)..=end.min(p.pages)).all(|i| {
                        let Some((w, h)) = p.size(i - 1) else { return false };
                        let (_, _, _, dw, dh) = place(w.ceil() as u32, h.ceil() as u32, pw, ph);
                        // the page's own width: where it is turned, the height on the paper
                        let wide = if (w > h) != (pw > ph) && w != h { dh } else { dw };
                        p.render(i - 1, ((wide as f64 * f) as u32).max(1)).is_some_and(|(w, h, px)| page(w, h, px))
                    });
                    all && EndDoc(dc) > 0
                }
                _ => false,
            },
        }
    };
    unsafe {
        if !ok {
            windows::Win32::Storage::Xps::AbortDoc(dc);
        }
        let _ = DeleteDC(dc);
    }
    if cancelled { None } else { Some(ok) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_fills_the_paper_and_turns_with_it() {
        // a wide photo on upright paper is turned and as large as it goes
        assert_eq!(place(4000, 3000, 2480, 3508), (true, 0, 100, 2480, 3307));
        // an upright one is not
        assert_eq!(place(3000, 4000, 2480, 3508), (false, 0, 100, 2480, 3307));
        // a square and a tiny one: in the middle, never outside
        assert_eq!(place(100, 100, 2480, 3508), (false, 0, 514, 2480, 2480));
        assert_eq!(place(1, 10_000, 2480, 3508).3, 1);
    }

    /// Through a real printer driver into files, no paper:
    /// GIMBO_VIEWER_TEST_PRINT = printer;folder for the output;picture or PDF;…
    #[test]
    #[ignore]
    fn files_go_through_a_printer_driver() {
        let all = std::env::var("GIMBO_VIEWER_TEST_PRINT").unwrap();
        let mut it = all.split(';');
        let (printer, dir) = (it.next().unwrap(), Path::new(it.next().unwrap()));
        for f in it.map(Path::new) {
            let name = util::wide(Path::new(printer));
            let dc = unsafe { CreateDCW(PCWSTR::null(), PCWSTR(name.as_ptr()), PCWSTR::null(), None) };
            assert!(!dc.is_invalid(), "{printer}");
            let pdf = f.extension().is_some_and(|e| e == "pdf");
            let what = if pdf { What::Pdf(f.into()) } else { What::Picture { path: f.into(), rot: 0, flip: false, color: true } };
            let out = dir.join(format!("{}.prn", util::file_name(f)));
            assert!(run_to(what, Printer { dc: dc.0 as isize, pages: pdf.then_some((1, 2)) }, Some(&out)) == Some(true), "{}", f.display());
            assert!(std::fs::metadata(&out).unwrap().len() > 10_000, "{}", out.display());
        }
    }

    #[test]
    fn a_turn_is_clockwise() {
        // 2 × 1: left A, right B → 1 × 2: above A, below B
        let px = [1, 1, 1, 255, 2, 2, 2, 255];
        assert_eq!(turned(&px, 2, 1), [1, 1, 1, 255, 2, 2, 2, 255]);
        // 1 × 2: above A, below B → 2 × 1: left B, right A
        assert_eq!(turned(&px, 1, 2), [2, 2, 2, 255, 1, 1, 1, 255]);
    }

    #[test]
    fn a_page_is_drawn_on_white() {
        // into memory in place of a printer
        unsafe {
            let dc = CreateCompatibleDC(None);
            let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: 40, biHeight: -40, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
            let old = SelectObject(dc, bmp.into());
            // see-through black is white paper, red stays red
            assert!(draw(dc, 2, 2, [[0u8, 0, 0, 0], [0, 0, 255, 255], [0, 0, 0, 0], [0, 0, 255, 255]].concat(), 40, 40));
            let _ = GdiFlush();
            let px = std::slice::from_raw_parts(bits as *const u8, 40 * 40 * 4);
            let at = |x: usize, y: usize| &px[(y * 40 + x) * 4..][..3];
            assert_eq!(at(3, 20), [255, 255, 255]);
            assert_eq!(at(36, 20), [0, 0, 255]);
            SelectObject(dc, old);
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(dc);
        }
    }
}
