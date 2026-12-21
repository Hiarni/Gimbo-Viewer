//! Taskbar button: playback progress on the button, and Back / Play / Next in its preview, with
//! symbols from the same icon font as the program.

use std::sync::OnceLock;

use windows::Win32::Foundation::{COLORREF, HWND, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

use crate::util::{self, tx};

pub const BTN_PREV: usize = 0x6001;
pub const BTN_PLAY: usize = 0x6002;
pub const BTN_NEXT: usize = 0x6003;
/// HIWORD of WM_COMMAND when a preview button is clicked
pub const THBN_CLICKED: usize = 0x1800;

/// Sent once the taskbar button exists (and again after Explorer restarts).
pub fn created_msg() -> u32 {
    static M: OnceLock<u32> = OnceLock::new();
    *M.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarButtonCreated")) })
}

#[derive(PartialEq, Clone, Copy, Default)]
struct Shown {
    player: bool,
    paused: bool,
    permille: u32,
    skip: bool,
}

pub struct Taskbar {
    list: ITaskbarList3,
    hwnd: HWND,
    prev: HICON,
    play: HICON,
    pause: HICON,
    next: HICON,
    added: bool,
    last: Option<Shown>,
}

impl Taskbar {
    pub fn new(hwnd: HWND) -> Option<Taskbar> {
        unsafe {
            let list: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER).ok()?;
            list.HrInit().ok()?;
            let size = GetSystemMetrics(SM_CXSMICON).max(16);
            Some(Taskbar {
                list,
                hwnd,
                prev: glyph_icon('\u{E892}', size),
                play: glyph_icon('\u{E768}', size),
                pause: glyph_icon('\u{E769}', size),
                next: glyph_icon('\u{E893}', size),
                added: false,
                last: None,
            })
        }
    }

    /// `progress` is None for pictures; buttons show only while something plays.
    pub fn sync(&mut self, player: bool, paused: bool, progress: Option<f64>, skip: bool) {
        let now = Shown { player, paused, permille: progress.map(|p| (p.clamp(0.0, 1.0) * 1000.0) as u32).unwrap_or(0), skip };
        if self.last == Some(now) {
            return;
        }
        let before = self.last.replace(now);
        unsafe {
            match progress {
                Some(_) if player => {
                    let _ = self.list.SetProgressState(self.hwnd, if paused { TBPF_PAUSED } else { TBPF_NORMAL });
                    let _ = self.list.SetProgressValue(self.hwnd, now.permille as u64, 1000);
                }
                _ => {
                    let _ = self.list.SetProgressState(self.hwnd, TBPF_NOPROGRESS);
                }
            }
            if before.map(|b| (b.player, b.paused, b.skip)) == Some((player, paused, skip)) && self.added {
                return;
            }
            let hidden = if player { THBF_ENABLED } else { THBF_HIDDEN };
            let skip_flag = if !player { THBF_HIDDEN } else if skip { THBF_ENABLED } else { THBF_DISABLED };
            let buttons = [
                button(BTN_PREV, self.prev, tx("Zurück", "Previous"), skip_flag),
                button(BTN_PLAY, if paused { self.play } else { self.pause }, if paused { tx("Abspielen", "Play") } else { tx("Pause", "Pause") }, hidden),
                button(BTN_NEXT, self.next, tx("Weiter", "Next"), skip_flag),
            ];
            let r = if self.added { self.list.ThumbBarUpdateButtons(self.hwnd, &buttons) } else { self.list.ThumbBarAddButtons(self.hwnd, &buttons) };
            if r.is_ok() {
                self.added = true;
            } else {
                util::trace(&format!("Taskleisten-Knöpfe: {r:?}"));
            }
        }
    }
}

fn button(id: usize, icon: HICON, tip: &str, flags: THUMBBUTTONFLAGS) -> THUMBBUTTON {
    let mut b = THUMBBUTTON { dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS, iId: id as u32, hIcon: icon, dwFlags: flags, ..Default::default() };
    for (d, s) in b.szTip.iter_mut().zip(tip.encode_utf16().take(259)) {
        *d = s;
    }
    b
}

/// A white symbol from the icon font as a small icon (grey levels become transparency).
unsafe fn glyph_icon(ch: char, size: i32) -> HICON {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size,
                biHeight: -size,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let Ok(bmp) = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(dc);
            return HICON::default();
        };
        let old = SelectObject(dc, bmp.into());
        let face = if crate::gfx::icon_font_is_fluent() { w!("Segoe Fluent Icons") } else { w!("Segoe MDL2 Assets") };
        let font = CreateFontW(
            -(size * 13 / 16),
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            0,
            PCWSTR(face.as_ptr()),
        );
        let old_font = SelectObject(dc, font.into());
        SetTextColor(dc, COLORREF(0x00FF_FFFF));
        SetBkMode(dc, TRANSPARENT);
        let mut text: Vec<u16> = ch.to_string().encode_utf16().collect();
        let mut r = RECT { left: 0, top: 0, right: size, bottom: size };
        DrawTextW(dc, &mut text, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        let _ = GdiFlush();
        let px = std::slice::from_raw_parts_mut(bits as *mut u8, (size * size * 4) as usize);
        for p in px.chunks_exact_mut(4) {
            let a = p[0].max(p[1]).max(p[2]);
            p[0] = a;
            p[1] = a;
            p[2] = a;
            p[3] = a;
        }
        SelectObject(dc, old_font);
        let _ = DeleteObject(font.into());
        SelectObject(dc, old);
        let mask = CreateBitmap(size, size, 1, 1, None);
        let ii = ICONINFO { fIcon: true.into(), xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: bmp };
        let icon = CreateIconIndirect(&ii).unwrap_or_default();
        let _ = DeleteObject(mask.into());
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        icon
    }
}
