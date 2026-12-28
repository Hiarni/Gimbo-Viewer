//! The window: own frame (no caption, but resizing, snapping and the Windows 11 snap layouts on
//! the maximise button), the video child window, full screen, dialogs, clipboard and recycle bin.

use std::cell::Cell;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::Ole::{CF_DIB, CF_HDROP, CF_UNICODETEXT};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PCWSTR, w};

use crate::app::{self, App, Hit};
use crate::gfx::{self, Gfx};
use crate::media;
use crate::util::{self, WStr, tx};

pub const MAIN_CLASS: PCWSTR = w!("GimboViewerMain");
const VIDEO_CLASS: PCWSTR = w!("GimboViewerVideo");
const PREVIEW_CLASS: PCWSTR = w!("GimboViewerPreview");
const COPYDATA_OPEN: usize = 0x4756;
const WM_MOUSELEAVE: u32 = 0x02A3;

thread_local! {
    static APP: Cell<*mut App> = const { Cell::new(std::ptr::null_mut()) };
}

pub fn set_app(a: *mut App) {
    APP.with(|c| c.set(a));
}

fn app<'a>() -> Option<&'a mut App> {
    let p = APP.with(|c| c.get());
    if p.is_null() { None } else { Some(unsafe { &mut *p }) }
}

/// The interface's own size in percent, on top of Windows' scaling.
static UI_PERCENT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(100);

/// Pixels per DIP of everything drawn: Windows' scaling times the interface's own size.
pub fn dpi_scale(hwnd: HWND) -> f32 {
    window_scale(hwnd) * UI_PERCENT.load(std::sync::atomic::Ordering::Relaxed) as f32 / 100.0
}

/// Windows' scaling alone: what a window size the person typed is measured in.
fn window_scale(hwnd: HWND) -> f32 {
    let d = unsafe { GetDpiForWindow(hwnd) };
    if d == 0 { 1.0 } else { d as f32 / 96.0 }
}

/// "Auto": the more room a screen has at Windows' scaling, the larger the interface (a
/// 2560 × 1440 screen at 100 % shows everything tiny, a laptop at 150 % does not).
fn auto_percent(work_h: f32) -> u32 {
    if work_h >= 1300.0 {
        130
    } else if work_h >= 1000.0 {
        115
    } else {
        100
    }
}

/// Takes over the interface's size (`choice` in percent, 0 = Auto) for the screen the window is
/// on. Returns old ÷ new when it changed.
pub fn set_ui_size(hwnd: HWND, choice: u32) -> Option<f32> {
    let p = if choice > 0 {
        choice
    } else {
        let wa = monitor_info(hwnd).rcWork;
        auto_percent((wa.bottom - wa.top) as f32 / window_scale(hwnd))
    };
    let old = UI_PERCENT.swap(p, std::sync::atomic::Ordering::Relaxed);
    (old != p).then_some(old as f32 / p as f32)
}

/// The size in use now, in percent.
pub fn ui_percent() -> u32 {
    UI_PERCENT.load(std::sync::atomic::Ordering::Relaxed)
}

fn lo(l: LPARAM) -> i32 {
    (l.0 & 0xFFFF) as i16 as i32
}
fn hi(l: LPARAM) -> i32 {
    ((l.0 >> 16) & 0xFFFF) as i16 as i32
}

// ---------------------------------------------------------------- creation

pub fn register() {
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let icon = LoadIconW(Some(hinst.into()), PCWSTR(1 as *const u16)).ok();
        // the small one from its own (pixel-sharp) frame, not scaled down from 32 px
        let (sx, sy) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
        let small = LoadImageW(Some(hinst.into()), PCWSTR(1 as *const u16), IMAGE_ICON, sx, sy, LR_DEFAULTCOLOR).ok().map(|h| HICON(h.0));
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(wndproc),
            hInstance: hinst.into(),
            hIcon: icon.unwrap_or_default(),
            hIconSm: small.or(icon).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: MAIN_CLASS,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let vc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(video_proc),
            hInstance: hinst.into(),
            hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
            lpszClassName: VIDEO_CLASS,
            ..Default::default()
        };
        RegisterClassExW(&vc);
        let pc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(video_proc),
            hInstance: hinst.into(),
            hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
            lpszClassName: PREVIEW_CLASS,
            ..Default::default()
        };
        RegisterClassExW(&pc);
    }
}

/// Child window that Windows' preview handlers draw into (it takes mouse and wheel).
pub fn preview_host(parent: HWND) -> HWND {
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PREVIEW_CLASS,
            w!(""),
            WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            0,
            0,
            10,
            10,
            Some(parent),
            None,
            Some(hinst.into()),
            None,
        )
        .unwrap_or_default()
    }
}

/// Creates the (cloaked, not yet visible) main window and the video child.
pub fn create(x: i32, y: i32, w: i32, h: i32, on_top: bool) -> (HWND, HWND) {
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let mut ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_ACCEPTFILES;
        if on_top {
            ex |= WS_EX_TOPMOST;
        }
        let hwnd = CreateWindowExW(
            ex,
            MAIN_CLASS,
            w!("Gimbo Viewer"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            x,
            y,
            w,
            h,
            None,
            None,
            Some(hinst.into()),
            None,
        )
        .expect("window");
        let on = BOOL(1);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, &on as *const _ as *const _, 4);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &on as *const _ as *const _, 4);
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as *const _, 4);
        let border: u32 = 0x0030_2B2A;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &border as *const _ as *const _, 4);
        let m = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &m);

        let video = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            VIDEO_CLASS,
            w!(""),
            // disabled: mouse input passes to the main window
            WS_CHILD | WS_CLIPSIBLINGS | WS_DISABLED,
            0,
            0,
            w,
            h,
            Some(hwnd),
            None,
            Some(hinst.into()),
            None,
        )
        .expect("video window");
        // the frame change makes WM_NCCALCSIZE apply right away
        let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        (hwnd, video)
    }
}

pub fn uncloak(hwnd: HWND) {
    let off = BOOL(0);
    unsafe {
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, &off as *const _ as *const _, 4);
    }
}

// ---------------------------------------------------------------- geometry

fn monitor_info(hwnd: HWND) -> MONITORINFO {
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe {
        let m = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let _ = GetMonitorInfoW(m, &mut mi);
    }
    mi
}

/// Window to the media size (pixels, 100 %), at most 90 % of the work area, centred there.
pub fn fit_window(hwnd: HWND, w: u32, h: u32) {
    let wa = monitor_info(hwnd).rcWork;
    let (aw, ah) = ((wa.right - wa.left) as f32, (wa.bottom - wa.top) as f32);
    let s = dpi_scale(hwnd);
    let (mut cw, mut ch) = (w as f32, h as f32);
    let k = (aw * 0.9 / cw).min(ah * 0.9 / ch).min(1.0);
    cw *= k;
    ch *= k;
    let (minw, minh) = (720.0 * s, 460.0 * s);
    cw = cw.max(minw.min(aw));
    ch = ch.max(minh.min(ah));
    let x = wa.left + ((aw - cw) / 2.0) as i32;
    let y = wa.top + ((ah - ch) / 2.0) as i32;
    util::trace(&format!("Fenster an Medium {w}×{h}: {cw:.0}×{ch:.0} (Arbeitsfläche {aw}×{ah}, Skala {s})"));
    unsafe {
        let _ = SetWindowPos(hwnd, None, x, y, cw as i32, ch as i32, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

/// Default size, centred on the monitor the window is on.
pub fn reset_window(a: &mut App) {
    if a.fullscreen {
        toggle_fullscreen(a);
    }
    if a.pip.is_some() {
        toggle_pip(a);
    }
    let hwnd = a.hwnd;
    unsafe {
        if IsZoomed(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
    }
    let wa = monitor_info(hwnd).rcWork;
    let s = window_scale(hwnd);
    let (aw, ah) = (wa.right - wa.left, wa.bottom - wa.top);
    // the own start size, if one is set
    let (dw, dh) = if a.s.start_size == 2 { (a.s.own_w as f32, a.s.own_h as f32) } else { (1280.0, 760.0) };
    let w = ((dw * s) as i32).min(aw);
    let h = ((dh * s) as i32).min(ah);
    unsafe {
        let _ = SetWindowPos(hwnd, None, wa.left + (aw - w) / 2, wa.top + (ah - h) / 2, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

/// Test runs: the window to this size in DIPs (a small window shows how menus fit).
pub fn set_size_dip(hwnd: HWND, w: u32, h: u32) {
    let s = dpi_scale(hwnd);
    unsafe {
        let _ = SetWindowPos(hwnd, None, 0, 0, (w as f32 * s) as i32, (h as f32 * s) as i32, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

/// Whether the mouse pointer is over the window (client or border).
pub fn cursor_in_window(hwnd: HWND) -> bool {
    let mut pt = POINT::default();
    let mut r = RECT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
        let _ = GetWindowRect(hwnd, &mut r);
    }
    pt.x >= r.left && pt.x < r.right && pt.y >= r.top && pt.y < r.bottom
}

/// The window's size in DIPs (for "use the current size").
pub fn window_dip_size(hwnd: HWND) -> (u32, u32) {
    let mut r = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut r);
    }
    let s = window_scale(hwnd);
    (((r.right - r.left) as f32 / s).round() as u32, ((r.bottom - r.top) as f32 / s).round() as u32)
}

/// Initial placement in screen pixels: an own size (DIPs) centred on the screen with the mouse,
/// else the saved place, else 1280 × 760 DIPs centred on the primary screen.
pub fn initial_rect(saved: Option<(i32, i32, i32, i32)>, own: Option<(u32, u32)>) -> (i32, i32, i32, i32) {
    unsafe {
        if let (Some((x, y, w, h)), None) = (saved, own) {
            let r = RECT { left: x, top: y, right: x + w, bottom: y + h };
            let m = MonitorFromRect(&r, MONITOR_DEFAULTTONULL);
            if !m.is_invalid() {
                // kept inside that screen (saved on a larger one, or before its resolution
                // changed: the controls at the bottom would be out of reach)
                let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
                if !GetMonitorInfoW(m, &mut mi).as_bool() {
                    return (x, y, w, h);
                }
                return fit_into(mi.rcWork, (x, y, w, h));
            }
        }
        let m = if own.is_some() {
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY)
        } else {
            MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY)
        };
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut mi);
        let wa = mi.rcWork;
        let mut dpi = 96u32;
        let mut dy = 96u32;
        let _ = windows::Win32::UI::HiDpi::GetDpiForMonitor(m, windows::Win32::UI::HiDpi::MDT_EFFECTIVE_DPI, &mut dpi, &mut dy);
        let s = dpi as f32 / 96.0;
        let (aw, ah) = (wa.right - wa.left, wa.bottom - wa.top);
        let (dw, dh) = own.map(|(w, h)| (w as f32, h as f32)).unwrap_or((1280.0, 760.0));
        let w = ((dw * s) as i32).min(aw);
        let h = ((dh * s) as i32).min(ah);
        (wa.left + (aw - w) / 2, wa.top + (ah - h) / 2, w, h)
    }
}

/// Work area (pixels) of the monitor the window will open on: the decode size of a picture
/// that is opened before the window exists.
pub fn work_area_px(saved: Option<(i32, i32, i32, i32)>) -> (u32, u32) {
    unsafe {
        let m = match saved {
            Some((x, y, w, h)) => MonitorFromRect(&RECT { left: x, top: y, right: x + w, bottom: y + h }, MONITOR_DEFAULTTOPRIMARY),
            None => MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY),
        };
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut mi);
        let r = mi.rcWork;
        ((r.right - r.left).max(800) as u32, (r.bottom - r.top).max(600) as u32)
    }
}

/// Normal (restored) rectangle and the maximised flag, for saving.
pub fn placement(hwnd: HWND, fullscreen: bool, saved: Option<&WINDOWPLACEMENT>) -> Option<(i32, i32, i32, i32, bool)> {
    let mut wp = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    if fullscreen {
        wp = *saved?;
    } else if unsafe { GetWindowPlacement(hwnd, &mut wp) }.is_err() {
        return None;
    }
    let r = wp.rcNormalPosition;
    // workspace → screen coordinates (they differ when the taskbar is at the top or left)
    let wa = monitor_info(hwnd);
    let (ox, oy) = (wa.rcWork.left - wa.rcMonitor.left, wa.rcWork.top - wa.rcMonitor.top);
    // (closed while minimised: maximised, if that is what it comes back to)
    let max = wp.showCmd == SW_SHOWMAXIMIZED.0 as u32 || (wp.showCmd == SW_SHOWMINIMIZED.0 as u32 && wp.flags.contains(WPF_RESTORETOMAXIMIZED));
    Some((r.left + ox, r.top + oy, r.right - r.left, r.bottom - r.top, max))
}

pub fn layout_children(a: &mut App) {
    let area = a.view_area();
    let s = a.dpi_scale();
    unsafe {
        let _ = MoveWindow(a.video_hwnd, 0, 0, (gfx::rw(&area) * s).round() as i32, (gfx::rh(&area) * s).round() as i32, true);
    }
}

/// The window has a new size, or the interface has: canvas, video window and view follow.
fn resized(a: &mut App) {
    let (pw, ph) = Gfx::client_px(a.hwnd);
    let s = dpi_scale(a.hwnd);
    if let Some(g) = a.gfx.as_mut() {
        g.resize(pw, ph, s);
    }
    a.sync_size();
    layout_children(a);
    if a.content_size().is_some() {
        if a.fit {
            a.reset_view(true);
        } else {
            a.after_layout_change();
        }
    }
}

/// The interface in the size set, for the screen the window is on now. A zoomed picture keeps
/// its size on the screen; a window too small for the larger interface grows to its minimum.
pub fn update_ui_size(a: &mut App) {
    let Some(k) = set_ui_size(a.hwnd, a.s.ui_size) else { return };
    a.keep_zoom(k);
    resized(a);
    // (minimised it has no size of its own: made up for when it comes back)
    if !a.fullscreen && a.pip.is_none() && !unsafe { IsZoomed(a.hwnd).as_bool() || IsIconic(a.hwnd).as_bool() } {
        at_least_min(a.hwnd);
    }
    a.redraw();
}

/// Makes a window too small for the interface as large as it has to be.
pub fn at_least_min(hwnd: HWND) {
    let s = dpi_scale(hwnd);
    let mut r = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut r);
    }
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let (nw, nh) = (w.max((MIN_DIP.0 * s) as i32), h.max((MIN_DIP.1 * s) as i32));
    if (nw, nh) != (w, h) {
        let (x, y, nw, nh) = fit_into(monitor_info(hwnd).rcWork, (r.left, r.top, nw, nh));
        unsafe {
            let _ = SetWindowPos(hwnd, None, x, y, nw, nh, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

/// The window is being moved or sized with the mouse.
static MOVING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The screen the window was on last.
static SCREEN: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// The smallest window the interface fits in.
const MIN_DIP: (f32, f32) = (480.0, 300.0);

pub fn toggle_maximize(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, if IsZoomed(hwnd).as_bool() { SW_RESTORE } else { SW_MAXIMIZE });
    }
}

/// A window rectangle moved and, if need be, made smaller to lie inside `wa`.
fn fit_into(wa: RECT, (x, y, w, h): (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    let w = w.min(wa.right - wa.left);
    let h = h.min(wa.bottom - wa.top);
    let x = x.clamp(wa.left, wa.right - w);
    let y = y.clamp(wa.top, wa.bottom - h);
    (x, y, w, h)
}

/// Where the window is now, unless it is maximised or minimised: Windows' own note of its place
/// (`WINDOWPLACEMENT`) does not know a window snapped to half the screen.
fn rect_now(hwnd: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    unsafe { (!IsZoomed(hwnd).as_bool() && !IsIconic(hwnd).as_bool() && GetWindowRect(hwnd, &mut r).is_ok()).then_some(r) }
}

/// Back to that place, if its screen is still there.
fn put_back(hwnd: HWND, r: Option<RECT>) {
    if let Some(r) = r {
        unsafe {
            if !MonitorFromRect(&r, MONITOR_DEFAULTTONULL).is_invalid() {
                let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
    }
}

/// In full screen: over the whole screen the window is on.
fn cover_screen(hwnd: HWND) {
    let r = monitor_info(hwnd).rcMonitor;
    unsafe {
        let mut now = RECT::default();
        if !IsIconic(hwnd).as_bool() && GetWindowRect(hwnd, &mut now).is_ok() && now != r {
            let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

/// The edges of a screen (left, top, right, bottom) where a taskbar that hides itself waits.
fn hidden_bars(screen: RECT) -> [bool; 4] {
    unsafe {
        let mut d = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, ..Default::default() };
        if SHAppBarMessage(ABM_GETSTATE, &mut d) as u32 & ABS_AUTOHIDE == 0 {
            return [false; 4];
        }
        [ABE_LEFT, ABE_TOP, ABE_RIGHT, ABE_BOTTOM].map(|edge| {
            let mut d = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, uEdge: edge, rc: screen, ..Default::default() };
            SHAppBarMessage(ABM_GETAUTOHIDEBAREX, &mut d) != 0
        })
    }
}

pub fn toggle_fullscreen(a: &mut App) {
    let hwnd = a.hwnd;
    unsafe {
        if !a.fullscreen {
            let mut wp = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let _ = GetWindowPlacement(hwnd, &mut wp);
            a.saved_place = Some(wp);
            a.saved_rect = rect_now(hwnd);
            a.saved_style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            a.fullscreen = true;
            let style = (a.saved_style as u32 & !WS_OVERLAPPEDWINDOW.0) | WS_POPUP.0;
            SetWindowLongPtrW(hwnd, GWL_STYLE, style as isize);
            let r = monitor_info(hwnd).rcMonitor;
            let _ = SetWindowPos(hwnd, Some(HWND_TOP), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_FRAMECHANGED | SWP_NOOWNERZORDER);
        } else {
            a.fullscreen = false;
            SetWindowLongPtrW(hwnd, GWL_STYLE, a.saved_style);
            if let Some(wp) = a.saved_place.take() {
                let _ = SetWindowPlacement(hwnd, &wp);
            }
            put_back(hwnd, a.saved_rect.take());
            let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER);
        }
    }
    a.ui.last_move = util::now();
    a.redraw();
}

/// Picture in picture: a small window in the corner, above everything; again to go back.
pub fn toggle_pip(a: &mut App) {
    if a.fullscreen {
        toggle_fullscreen(a);
    }
    let hwnd = a.hwnd;
    unsafe {
        if let Some(wp) = a.pip.take() {
            let _ = SetWindowPlacement(hwnd, &wp);
            put_back(hwnd, a.pip_rect.take());
            set_on_top(hwnd, a.s.on_top);
            a.osd(tx("Bild in Bild aus", "Picture in picture off"), '\u{E944}');
        } else {
            let mut wp = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let _ = GetWindowPlacement(hwnd, &mut wp);
            a.pip_rect = rect_now(hwnd);
            if IsZoomed(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            a.pip = Some(wp);
            let wa = monitor_info(hwnd).rcWork;
            let s = dpi_scale(hwnd);
            let w = ([320.0, 480.0, 640.0][a.s.pip_size.min(2) as usize] * s) as i32;
            let ratio = if a.play.dw > 0 && a.play.dh > 0 { a.play.dh as f32 / a.play.dw as f32 } else { 9.0 / 16.0 };
            let h = ((w as f32 * ratio) as i32).clamp((200.0 * s) as i32, (480.0 * s) as i32);
            let m = (16.0 * s) as i32;
            let x = if a.s.pip_corner % 2 == 0 { wa.right - w - m } else { wa.left + m };
            let y = if a.s.pip_corner < 2 { wa.bottom - h - m } else { wa.top + m };
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE);
            let name = tx("Bild in Bild", "Picture in picture");
            let text = match crate::keys::shown(&a.s, tx("Strg+P", "Ctrl+P")) {
                k if k.is_empty() => name.to_string(),
                k => format!("{name} · {k} {}", tx("zurück", "back")),
            };
            a.osd(&text, '\u{E944}');
        }
    }
    a.after_layout_change();
    a.redraw();
}

pub fn set_on_top(hwnd: HWND, on: bool) {
    unsafe {
        let _ = SetWindowPos(hwnd, Some(if on { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

pub fn start_window_drag(hwnd: HWND) {
    unsafe {
        let _ = ReleaseCapture();
        let _ = PostMessageW(Some(hwnd), WM_NCLBUTTONDOWN, WPARAM(HTCAPTION as usize), LPARAM(0));
    }
}

// ---------------------------------------------------------------- window procedure

unsafe extern "system" fn video_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

fn client_dip(hwnd: HWND, lp: LPARAM) -> (f32, f32) {
    let s = dpi_scale(hwnd);
    (lo(lp) as f32 / s, hi(lp) as f32 / s)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_NCCALCSIZE if wp.0 != 0 => {
                // no caption and no visible frame; maximised windows keep inside the screen
                if IsZoomed(hwnd).as_bool() && app().is_none_or(|a| !a.fullscreen) {
                    let p = &mut *(lp.0 as *mut NCCALCSIZE_PARAMS);
                    let dpi = GetDpiForWindow(hwnd);
                    let f = GetSystemMetricsForDpi(SM_CXFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                    let fy = GetSystemMetricsForDpi(SM_CYFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                    p.rgrc[0].left += f;
                    p.rgrc[0].right -= f;
                    p.rgrc[0].top += fy;
                    p.rgrc[0].bottom -= fy;
                    // a taskbar that hides itself comes back only where the screen's edge is free
                    let screen = monitor_info(hwnd).rcMonitor;
                    let r = &mut p.rgrc[0];
                    let [left, top, right, bottom] = hidden_bars(screen);
                    if left {
                        r.left = r.left.max(screen.left + 2);
                    }
                    if top {
                        r.top = r.top.max(screen.top + 2);
                    }
                    if right {
                        r.right = r.right.min(screen.right - 2);
                    }
                    if bottom {
                        r.bottom = r.bottom.min(screen.bottom - 2);
                    }
                }
                return LRESULT(0);
            }
            WM_NCHITTEST => return LRESULT(nc_hit(hwnd, lp) as isize),
            WM_NCMOUSEMOVE => {
                if let Some(a) = app() {
                    let h = if wp.0 as u32 == HTMAXBUTTON { Hit::Max } else { Hit::None };
                    if a.ui.hover != h {
                        a.ui.hover = h;
                        a.redraw();
                    }
                    a.ui.last_move = util::now();
                    let mut t = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE | TME_NONCLIENT,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut t);
                }
            }
            WM_NCMOUSELEAVE => {
                if let Some(a) = app() {
                    if a.ui.hover == Hit::Max {
                        a.ui.hover = Hit::None;
                        a.redraw();
                    }
                    // out over the resize border: no mouse-leave of the inside follows
                    a.peek_off_window();
                }
            }
            WM_NCLBUTTONDOWN if wp.0 as u32 == HTMAXBUTTON => {
                if let Some(a) = app() {
                    a.ui.pressed = Hit::Max;
                }
                return LRESULT(0);
            }
            WM_NCLBUTTONUP if wp.0 as u32 == HTMAXBUTTON => {
                if let Some(a) = app() {
                    if a.ui.pressed == Hit::Max {
                        a.ui.pressed = Hit::None;
                        toggle_maximize(hwnd);
                    }
                }
                return LRESULT(0);
            }
            WM_NCLBUTTONDBLCLK if wp.0 as u32 == HTMAXBUTTON => return LRESULT(0),
            WM_NCRBUTTONUP if wp.0 as u32 == HTCAPTION => {
                if let Some(a) = app() {
                    let mut pt = POINT { x: lo(lp), y: hi(lp) };
                    let _ = ScreenToClient(hwnd, &mut pt);
                    let s = dpi_scale(hwnd);
                    a.on_rbutton_up(pt.x as f32 / s, pt.y as f32 / s);
                }
                return LRESULT(0);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut ps);
                let _ = EndPaint(hwnd, &ps);
                if let Some(a) = app() {
                    a.after_dialog();
                    a.paint();
                }
                return LRESULT(0);
            }
            WM_SIZE => {
                if let Some(a) = app() {
                    // back from the taskbar: the screen may have another resolution by now, or the
                    // interface another size
                    if wp.0 as u32 == SIZE_RESTORED && std::mem::take(&mut a.minimized) {
                        if a.fullscreen {
                            cover_screen(hwnd);
                        } else if a.pip.is_none() {
                            at_least_min(hwnd);
                        }
                    }
                    a.minimized |= wp.0 as u32 == SIZE_MINIMIZED;
                    resized(a);
                    // draw right away: resizing stays smooth
                    if a.shown && wp.0 as u32 != SIZE_MINIMIZED {
                        a.paint();
                    }
                }
                return LRESULT(0);
            }
            WM_GETMINMAXINFO => {
                let mmi = &mut *(lp.0 as *mut MINMAXINFO);
                let s = dpi_scale(hwnd);
                // picture in picture goes down to its small size (320 × 200): the usual minimum
                // would make it larger than set and push it past the screen edge
                let pip = app().is_some_and(|a| a.pip.is_some());
                let (mw, mh) = if pip { (200.0, 112.0) } else { MIN_DIP };
                mmi.ptMinTrackSize = POINT { x: (mw * s) as i32, y: (mh * s) as i32 };
                return LRESULT(0);
            }
            WM_DPICHANGED => {
                let mut r = *(lp.0 as *const RECT);
                // in full screen the window covers the whole new screen, not Windows' scaled guess
                if app().is_some_and(|a| a.fullscreen) {
                    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
                    if GetMonitorInfoW(MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() {
                        r = mi.rcMonitor;
                    }
                }
                let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                if let Some(a) = app() {
                    // (a window that keeps its size gets no WM_SIZE: drawn in the old scale, its
                    // buttons would lie beside where the mouse finds them)
                    resized(a);
                    a.redraw();
                    update_ui_size(a);
                }
                return LRESULT(0);
            }
            // the screen's resolution changed (or a screen went): full screen covers it again
            WM_DISPLAYCHANGE => {
                if app().is_some_and(|a| a.fullscreen) {
                    cover_screen(hwnd);
                }
                if let Some(a) = app() {
                    update_ui_size(a);
                    a.hdr_changed();
                }
            }
            WM_ENTERSIZEMOVE => MOVING.store(true, std::sync::atomic::Ordering::Relaxed),
            WM_MOVE => {
                // put on another screen by key (Win+Shift+arrow): "Auto" follows there too; with
                // the mouse it waits until the window is let go
                let m = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST).0 as isize;
                if !MOVING.load(std::sync::atomic::Ordering::Relaxed) && !IsIconic(hwnd).as_bool() {
                    let before = SCREEN.swap(m, std::sync::atomic::Ordering::Relaxed);
                    if before != 0 && before != m {
                        if let Some(a) = app() {
                            if a.fullscreen {
                                cover_screen(hwnd);
                            }
                            update_ui_size(a);
                            a.hdr_changed();
                        }
                    }
                }
            }
            WM_EXITSIZEMOVE => {
                MOVING.store(false, std::sync::atomic::Ordering::Relaxed);
                // (put back by key later, that is a change of screen again)
                let m = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST).0 as isize;
                let before = SCREEN.swap(m, std::sync::atomic::Ordering::Relaxed);
                if let Some(a) = app() {
                    if before != m {
                        a.hdr_changed();
                    }
                    a.user_sized = true;
                    a.first_media = false;
                    // moved to a screen with more or less room ("Auto")
                    update_ui_size(a);
                }
            }
            WM_SETCURSOR if (lp.0 & 0xFFFF) as u32 == HTCLIENT => {
                if let Some(a) = app() {
                    a.update_cursor();
                    return LRESULT(1);
                }
            }
            WM_MOUSEMOVE => {
                if let Some(a) = app() {
                    let (x, y) = client_dip(hwnd, lp);
                    a.on_mouse_move(x, y);
                }
                return LRESULT(0);
            }
            WM_MOUSELEAVE => {
                if let Some(a) = app() {
                    a.on_mouse_leave();
                }
                return LRESULT(0);
            }
            WM_LBUTTONDOWN => {
                if let Some(a) = app() {
                    let (x, y) = client_dip(hwnd, lp);
                    a.on_lbutton_down(x, y);
                }
                return LRESULT(0);
            }
            WM_LBUTTONUP => {
                if let Some(a) = app() {
                    let (x, y) = client_dip(hwnd, lp);
                    a.on_lbutton_up(x, y);
                }
                return LRESULT(0);
            }
            WM_LBUTTONDBLCLK => {
                if let Some(a) = app() {
                    let (x, y) = client_dip(hwnd, lp);
                    a.on_lbutton_dbl(x, y);
                }
                return LRESULT(0);
            }
            WM_RBUTTONUP => {
                if let Some(a) = app() {
                    let (x, y) = client_dip(hwnd, lp);
                    a.on_rbutton_up(x, y);
                }
                return LRESULT(0);
            }
            WM_MBUTTONUP => {
                if let Some(a) = app() {
                    match a.s.middle_click {
                        0 => toggle_fullscreen(a),
                        1 => _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)),
                        _ => {}
                    }
                }
                return LRESULT(0);
            }
            WM_XBUTTONUP => {
                if let Some(a) = app() {
                    a.on_xbutton(((wp.0 >> 16) & 0xFFFF) as u16 == XBUTTON1);
                }
                return LRESULT(1);
            }
            WM_MOUSEHWHEEL => {
                if let Some(a) = app() {
                    a.on_hwheel(((wp.0 >> 16) & 0xFFFF) as i16 as f32);
                }
                return LRESULT(0);
            }
            WM_MOUSEWHEEL => {
                if let Some(a) = app() {
                    let delta = ((wp.0 >> 16) & 0xFFFF) as i16 as f32;
                    let mut pt = POINT { x: lo(lp), y: hi(lp) };
                    let _ = ScreenToClient(hwnd, &mut pt);
                    let s = dpi_scale(hwnd);
                    let ctrl = (wp.0 & 0x0008) != 0;
                    a.on_wheel(delta, pt.x as f32 / s, pt.y as f32 / s, ctrl);
                }
                return LRESULT(0);
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                if let Some(a) = app() {
                    let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
                    let shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
                    // bit 29: Alt is held (F10 alone also comes as a system key)
                    let alt = msg == WM_SYSKEYDOWN && lp.0 & (1 << 29) != 0;
                    // Alt alone: the magnifier (and no window menu)
                    if wp.0 as u16 == VK_MENU.0 {
                        a.redraw();
                        return LRESULT(0);
                    }
                    if alt && wp.0 as u16 == VK_RETURN.0 {
                        toggle_fullscreen(a);
                        return LRESULT(0);
                    }
                    if alt && wp.0 as u16 == VK_F4.0 {
                        return DefWindowProcW(hwnd, msg, wp, lp);
                    }
                    // bit 30: the key was already down (auto-repeat while held)
                    a.key_repeat = lp.0 & (1 << 30) != 0;
                    let done = !alt && a.on_key_pressed(wp.0 as u16, ctrl, shift);
                    a.key_repeat = false;
                    if done {
                        return LRESULT(0);
                    }
                }
            }
            WM_CHAR => {
                if let Some(a) = app() {
                    // (an emoji comes in two halves)
                    static HALF: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                    let c = wp.0 as u32;
                    let half = HALF.swap(if (0xD800..0xDC00).contains(&c) { c } else { 0 }, std::sync::atomic::Ordering::Relaxed);
                    let c = if half != 0 && (0xDC00..0xE000).contains(&c) { 0x10000 + ((half - 0xD800) << 10) + (c - 0xDC00) } else { c };
                    if let Some(c) = char::from_u32(c) {
                        a.on_char(c);
                    }
                }
                return LRESULT(0);
            }
            // F10 is a key like any other here, not the way into the window menu (Alt+Space still is)
            WM_SYSKEYUP if wp.0 as u16 == VK_F10.0 => return LRESULT(0),
            WM_SYSKEYUP | WM_KEYUP if wp.0 as u16 == VK_MENU.0 => {
                if let Some(a) = app() {
                    a.redraw();
                }
                return LRESULT(0);
            }
            // the magnifier goes with the Alt key, also when that is let go in another window
            // (the brightness of white may have been set meanwhile)
            WM_SETFOCUS => {
                if let Some(a) = app() {
                    a.hdr_again();
                }
            }
            WM_KILLFOCUS => {
                if let Some(a) = app() {
                    a.redraw();
                }
            }
            WM_TIMER => {
                if let Some(a) = app() {
                    match wp.0 {
                        app::TIMER_TICK => a.on_timer(),
                        app::TIMER_CLICK => a.on_click_timer(),
                        app::TIMER_SLEEP => a.on_sleep_timer(),
                        app::TIMER_SLIDE => a.on_slide_timer(),
                        app::TIMER_TIP => a.on_tip_timer(),
                        app::TIMER_NEXT => {
                            let _ = KillTimer(Some(hwnd), app::TIMER_NEXT);
                            a.frame_now();
                        }
                        app::TIMER_LISTING => a.on_listing_timer(),
                        app::TIMER_GFX => a.on_gfx_timer(),
                        app::TIMER_ARCHIVE => a.on_archive_timer(),
                        app::TIMER_GPU => a.on_gpu_timer(),
                        _ => {}
                    }
                }
                return LRESULT(0);
            }
            WM_DROPFILES => {
                let hdrop = HDROP(wp.0 as *mut _);
                let files = drop_files(hdrop);
                DragFinish(hdrop);
                if let Some(a) = app() {
                    let _ = SetForegroundWindow(hwnd);
                    if files.len() == 1 && a.add_subtitle(&files[0]) {
                        // a subtitle on the playing video
                    } else if files.len() > 1 {
                        a.open_many(files);
                    } else if let Some(f) = files.into_iter().next() {
                        // (one from a sleeping NAS is reached by a worker)
                        if util::on_network(&f.to_string_lossy()) {
                            a.open_arg(&f);
                        } else {
                            a.open_path(f);
                        }
                    }
                }
                return LRESULT(0);
            }
            WM_COPYDATA => {
                let cds = &*(lp.0 as *const COPYDATASTRUCT);
                // (still starting, or going already: the other program opens a window of its own)
                if app().is_none() {
                    return LRESULT(0);
                }
                if cds.dwData == COPYDATA_OPEN && !cds.lpData.is_null() {
                    let data = std::slice::from_raw_parts(cds.lpData as *const u16, cds.cbData as usize / 2);
                    let mut given = unpack_args(data);
                    if let Some(a) = app() {
                        if IsIconic(hwnd).as_bool() {
                            let _ = ShowWindow(hwnd, SW_RESTORE);
                        }
                        // several files at once are a list of their own, as when dropped
                        if given.len() > 1 {
                            a.open_many(given);
                        } else if let Some(f) = given.pop() {
                            a.open_arg(&f);
                        }
                    }
                }
                return LRESULT(1);
            }
            app::WM_FRAME => {
                if let Some(a) = app() {
                    a.paint();
                }
                return LRESULT(0);
            }
            app::WM_GPU => {
                let p = Box::from_raw(lp.0 as *mut gfx::Prepared);
                if let Some(a) = app() {
                    a.on_gpu(*p);
                }
                return LRESULT(0);
            }
            app::WM_OCR => {
                if let Some(a) = app() {
                    a.on_ocr_text();
                }
                return LRESULT(0);
            }
            app::WM_READ => {
                if let Some(a) = app() {
                    a.on_read();
                }
                return LRESULT(0);
            }
            // answered later: it also comes while a click is being handled (ReleaseCapture)
            WM_CAPTURECHANGED => {
                let _ = PostMessageW(Some(hwnd), app::WM_LOST, WPARAM(0), LPARAM(0));
            }
            app::WM_LOST => {
                if let Some(a) = app() {
                    a.on_capture_lost();
                }
                return LRESULT(0);
            }
            app::WM_DUPES => {
                if let Some(a) = app() {
                    a.on_dupes();
                }
                return LRESULT(0);
            }
            app::WM_MODEL => {
                if let Some(a) = app() {
                    a.on_model();
                }
                return LRESULT(0);
            }
            app::WM_ARCHIVE => {
                if let Some(a) = app() {
                    a.on_archive();
                }
                return LRESULT(0);
            }
            app::WM_PDF => {
                if let Some(a) = app() {
                    a.on_pdf_page();
                }
                return LRESULT(0);
            }
            app::WM_DETAILS => {
                if let Some(a) = app() {
                    a.redraw();
                }
                return LRESULT(0);
            }
            app::WM_SEEKPREV => {
                if let Some(a) = app() {
                    a.on_seekprev();
                }
                return LRESULT(0);
            }
            app::WM_UPDATE => {
                if let Some(a) = app() {
                    a.on_update();
                }
                return LRESULT(0);
            }
            app::WM_DECODED => {
                if let Some(a) = app() {
                    a.on_decoded();
                }
                return LRESULT(0);
            }
            app::WM_MPV => {
                if let Some(a) = app() {
                    a.on_mpv();
                }
                return LRESULT(0);
            }
            app::WM_MPV_READY => {
                if let Some(a) = app() {
                    a.on_mpv_ready();
                }
                return LRESULT(0);
            }
            app::WM_THUMB => {
                if let Some(a) = app() {
                    a.on_thumb();
                }
                return LRESULT(0);
            }
            app::WM_LISTED => {
                if let Some(a) = app() {
                    a.on_listed();
                }
                return LRESULT(0);
            }
            // a stick or an SD card with the folder watched is to be removed: let go of it
            WM_DEVICECHANGE if matches!(wp.0 as u32, DBT_DEVICEQUERYREMOVE | DBT_DEVICEQUERYREMOVEFAILED | DBT_DEVICEREMOVECOMPLETE) => {
                let hdr = lp.0 as *const DEV_BROADCAST_HDR;
                if !hdr.is_null() && (*hdr).dbch_devicetype == DBT_DEVTYP_HANDLE {
                    if let Some(a) = app() {
                        match wp.0 as u32 {
                            DBT_DEVICEQUERYREMOVE => a.drive_leaving(),
                            e => a.drive_decided(e == DBT_DEVICEREMOVECOMPLETE),
                        }
                    }
                }
                return LRESULT(1);
            }
            // logging off or shutting down sends no WM_CLOSE: save here, the process ends after
            WM_ENDSESSION if wp.0 != 0 => {
                if let Some(a) = app() {
                    // the update waits for the next time the program closes
                    a.save_all(false);
                }
                return LRESULT(0);
            }
            WM_CLOSE => {
                // a file opened from now on needs a new window (see `find_running`)
                let _ = SetPropW(hwnd, CLOSING, Some(HANDLE(1 as *mut _)));
                // gone from the screen at once, the cleanup happens unseen
                let _ = ShowWindow(hwnd, SW_HIDE);
                if let Some(a) = app() {
                    a.save_all(true);
                    if let Some(m) = a.mpv.take() {
                        m.command(&["stop"]);
                    }
                }
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                return LRESULT(0);
            }
            crate::smtc::WM_MEDIA => {
                if let Some(a) = app() {
                    a.on_media(wp.0, lp.0);
                }
                return LRESULT(0);
            }
            WM_COMMAND if (wp.0 >> 16) & 0xFFFF == crate::taskbar::THBN_CLICKED => {
                if let Some(a) = app() {
                    a.on_taskbar_button(wp.0 & 0xFFFF);
                }
                return LRESULT(0);
            }
            m if m == crate::taskbar::created_msg() => {
                if let Some(a) = app() {
                    a.on_taskbar_created();
                }
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, wp, lp)
    }
}

fn nc_hit(hwnd: HWND, lp: LPARAM) -> u32 {
    let mut pt = POINT { x: lo(lp), y: hi(lp) };
    unsafe {
        let _ = ScreenToClient(hwnd, &mut pt);
    }
    let (pw, ph) = Gfx::client_px(hwnd);
    let s = dpi_scale(hwnd);
    let Some(a) = app() else { return HTCLIENT };
    let zoomed = unsafe { IsZoomed(hwnd).as_bool() };
    if !zoomed && !a.fullscreen {
        let b = (8.0 * s) as i32;
        // the corners reach further along the border strips, so they are easy to catch
        let c = (20.0 * s) as i32;
        let (x, y, w, h) = (pt.x, pt.y, pw as i32, ph as i32);
        let (l, r, t, bo) = (x < b, x >= w - b, y < b, y >= h - b);
        let (cl, cr, ct, cb) = (x < c, x >= w - c, y < c, y >= h - c);
        if (l && ct) || (t && cl) {
            return HTTOPLEFT;
        }
        if (r && ct) || (t && cr) {
            return HTTOPRIGHT;
        }
        if (l && cb) || (bo && cl) {
            return HTBOTTOMLEFT;
        }
        if (r && cb) || (bo && cr) {
            return HTBOTTOMRIGHT;
        }
        match (l, r, t, bo) {
            (true, ..) => return HTLEFT,
            (_, true, ..) => return HTRIGHT,
            (_, _, true, _) => return HTTOP,
            (.., true) => return HTBOTTOM,
            _ => {}
        }
    }
    let (x, y) = (pt.x as f32 / s, pt.y as f32 / s);
    // modal layers own the whole window
    if a.ui.menu.is_some() || a.ui.settings || a.ui.asking() {
        return HTCLIENT;
    }
    match a.hit_at(x, y) {
        Hit::Caption if !a.fullscreen => HTCAPTION,
        Hit::Max if a.ui.fade > 0.3 => HTMAXBUTTON,
        _ => HTCLIENT,
    }
}

fn drop_files(h: HDROP) -> Vec<PathBuf> {
    unsafe {
        let n = DragQueryFileW(h, 0xFFFF_FFFF, None);
        (0..n)
            .filter_map(|i| {
                let len = DragQueryFileW(h, i, None) as usize;
                let mut buf = vec![0u16; len + 1];
                DragQueryFileW(h, i, Some(&mut buf));
                (len > 0).then(|| util::path_from_wide(&buf))
            })
            .collect()
    }
}

// ---------------------------------------------------------------- single instance

/// Whether keys, mouse or a timer wait to be handled.
pub fn others_waiting() -> bool {
    unsafe { GetQueueStatus(QS_INPUT | QS_TIMER) >> 16 != 0 }
}

/// After each message of the main loop: the picture of an animation that was put off for the
/// others comes once none of them waits any more.
pub fn after_message(message: u32) {
    if message != app::WM_FRAME && !others_waiting() {
        if let Some(a) = app() {
            a.frame_now();
        }
    }
}

pub fn find_running() -> Option<HWND> {
    let mut last = None;
    // (one that is closing still saves, unseen: a file given to it would be lost)
    while let Some(h) = unsafe { FindWindowExW(None, last, MAIN_CLASS, None) }.ok().filter(|h| !h.is_invalid()) {
        if unsafe { GetPropW(h, CLOSING) }.is_invalid() {
            return Some(h);
        }
        last = Some(h);
    }
    None
}

/// Set on a window that is closing.
const CLOSING: PCWSTR = w!("GimboViewerClosing");

/// Held while a program looks for an open window until its own can be found: several files
/// opened at once start as many programs, and all but the first are to find that one's window.
pub struct Starting(HANDLE);

pub fn starting() -> Option<Starting> {
    use windows::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
    unsafe {
        let m = CreateMutexW(None, false, w!("Local\\GimboViewer-start")).ok()?;
        // (never for long: a program that hangs there must not keep the next from starting)
        let got = WaitForSingleObject(m, 3000);
        if got == WAIT_OBJECT_0 || got == WAIT_ABANDONED {
            return Some(Starting(m));
        }
        let _ = CloseHandle(m);
        None
    }
}

impl Drop for Starting {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::System::Threading::ReleaseMutex(self.0);
            let _ = CloseHandle(self.0);
        }
    }
}

/// Whether another Gimbo Viewer window than `me` is open.
pub fn other_running(me: HWND) -> bool {
    unsafe { FindWindowExW(None, None, MAIN_CLASS, None).is_ok_and(|h| h != me) || FindWindowExW(None, Some(me), MAIN_CLASS, None).is_ok_and(|h| !h.is_invalid()) }
}

/// Files (or one address) for the open window, each ended by a 0: exactly as given, a name need
/// not be proper text.
fn pack_args(args: &[OsString]) -> Vec<u16> {
    args.iter().flat_map(util::wide).collect()
}

fn unpack_args(data: &[u16]) -> Vec<PathBuf> {
    data.split(|c| *c == 0).filter(|a| !a.is_empty()).map(|a| PathBuf::from(OsString::from_wide(a))).collect()
}

pub fn send_open(hwnd: HWND, args: &[OsString]) -> bool {
    let data = pack_args(args);
    let cds = COPYDATASTRUCT { dwData: COPYDATA_OPEN, cbData: (data.len() * 2) as u32, lpData: data.as_ptr() as *mut _ };
    unsafe {
        let mut res = 0usize;
        let ok = SendMessageTimeoutW(hwnd, WM_COPYDATA, WPARAM(0), LPARAM(&cds as *const _ as isize), SMTO_ABORTIFHUNG, 3000, Some(&mut res));
        if ok.0 == 0 || res == 0 {
            return false;
        }
        let _ = SetForegroundWindow(hwnd);
        true
    }
}

// ---------------------------------------------------------------- dialogs and shell

fn patterns(kinds: &[media::Kind]) -> String {
    let mut v: Vec<String> = Vec::new();
    for e in media::media_exts() {
        if kinds.contains(&media::kind_of_ext(e)) {
            v.push(format!("*.{e}"));
        }
    }
    v.join(";")
}


/// File (or folder) picker.
pub fn open_dialog(hwnd: HWND, folder: bool) -> Option<PathBuf> {
    if let Some(p) = test_folder().filter(|_| folder) {
        return Some(p);
    }
    use media::Kind::*;
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        // (only what has a path: a phone's pictures cannot be opened from there)
        let o = d.GetOptions().ok()? | FOS_FORCEFILESYSTEM;
        d.SetOptions(if folder { o | FOS_PICKFOLDERS } else { o }).ok()?;
        if !folder {
            let names = [
                util::wide(tx("Alle Medien", "All media")),
                util::wide(tx("Bilder", "Pictures")),
                util::wide(tx("Videos", "Videos")),
                util::wide(tx("Musik", "Music")),
                util::wide(tx("Alle Dateien", "All files")),
            ];
            let specs = [
                util::wide(patterns(&[Image, Svg, MpvImage, Video, Audio])),
                util::wide(patterns(&[Image, Svg, MpvImage])),
                util::wide(patterns(&[Video])),
                util::wide(patterns(&[Audio])),
                util::wide("*.*"),
            ];
            let f: Vec<COMDLG_FILTERSPEC> =
                names.iter().zip(specs.iter()).map(|(n, s)| COMDLG_FILTERSPEC { pszName: PCWSTR(n.as_ptr()), pszSpec: PCWSTR(s.as_ptr()) }).collect();
            d.SetFileTypes(&f).ok()?;
        }
        d.Show(Some(hwnd)).ok()?;
        let item = d.GetResult().ok()?;
        let p = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = util::from_wide_ptr(p.0);
        CoTaskMemFree(Some(p.0 as *const _));
        Some(PathBuf::from(s))
    }
}

/// "Save as" for pictures: the formats Windows can write; the suggestion is never an existing file.
pub fn save_dialog(hwnd: HWND, suggest: &Path) -> Option<PathBuf> {
    unsafe {
        let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let names = [w!("PNG"), w!("JPEG"), w!("TIFF"), w!("BMP"), w!("JPEG XR")];
        let specs = [w!("*.png"), w!("*.jpg;*.jpeg"), w!("*.tif;*.tiff"), w!("*.bmp"), w!("*.jxr")];
        let f: Vec<COMDLG_FILTERSPEC> = names.iter().zip(specs.iter()).map(|(n, s)| COMDLG_FILTERSPEC { pszName: *n, pszSpec: *s }).collect();
        d.SetFileTypes(&f).ok()?;
        let ext = suggest.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        let idx = match ext.as_str() {
            "jpg" | "jpeg" => 2,
            "tif" | "tiff" => 3,
            "bmp" => 4,
            "jxr" => 5,
            _ => 1,
        };
        d.SetFileTypeIndex(idx).ok()?;
        // (for a name typed without one)
        d.SetDefaultExtension([w!("png"), w!("jpg"), w!("tif"), w!("bmp"), w!("jxr")][idx as usize - 1]).ok()?;
        ask_name(&d, hwnd, suggest)
    }
}

/// The same for one kind of file only: that of the name suggested.
pub fn save_dialog_ext(hwnd: HWND, suggest: &Path) -> Option<PathBuf> {
    if let Some(p) = test_folder() {
        return Some(p.join(suggest.file_name()?));
    }
    unsafe {
        let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let ext = util::ext_lower(suggest);
        let (name, spec, ext) = (WStr::new(ext.to_ascii_uppercase()), WStr::new(format!("*.{ext}")), WStr::new(&ext));
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: name.p(), pszSpec: spec.p() }]).ok()?;
        d.SetDefaultExtension(ext.p()).ok()?;
        ask_name(&d, hwnd, suggest)
    }
}

/// A test run asks nobody: the folder named by GIMBO_VIEWER_TEST_FOLDER.
fn test_folder() -> Option<PathBuf> {
    std::env::var_os("GIMBO_VIEWER_TEST_FOLDER").filter(|_| crate::settings::test_run()).map(PathBuf::from)
}

unsafe fn ask_name(d: &IFileSaveDialog, hwnd: HWND, suggest: &Path) -> Option<PathBuf> {
    unsafe {
        if let Some(name) = suggest.file_name() {
            let n = WStr::new(name);
            d.SetFileName(n.p()).ok()?;
        }
        if let Some(dir) = suggest.parent() {
            let dw = WStr::plain(dir);
            if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(dw.p(), None) {
                let _ = d.SetFolder(&item);
            }
        }
        d.Show(Some(hwnd)).ok()?;
        let item = d.GetResult().ok()?;
        let p = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = util::from_wide_ptr(p.0);
        CoTaskMemFree(Some(p.0 as *const _));
        Some(PathBuf::from(s))
    }
}

pub fn show_in_folder(path: &Path) {
    let path = path.to_path_buf();
    // on a thread of its own: a sleeping NAS answers late, the window goes on meanwhile
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
    std::thread::spawn(move || unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let w = WStr::plain(&path);
        let pidl = ILCreateFromPathW(w.p());
        if !pidl.is_null() {
            let _ = SHOpenFolderAndSelectItems(pidl, None, 0);
            ILFree(Some(pidl));
        }
        if com.is_ok() {
            CoUninitialize();
        }
    });
}

/// Into the recycle bin (undo possible), no dialogs; where there is no bin (USB stick, memory
/// card, network drive) Windows asks before deleting for good.
pub fn recycle(hwnd: HWND, path: &Path) -> bool {
    recycle_list(hwnd, &[path.to_path_buf()]) == Binned::Yes
}

/// Whether a file deleted there is gone for good: a network or USB drive has no recycle bin, and
/// the one of a disk can be switched off in Windows (which then deletes without a word).
pub fn no_bin(path: &Path) -> bool {
    use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetVolumeNameForVolumeMountPointW, GetVolumePathNameW};
    static KNOWN: std::sync::Mutex<std::collections::BTreeMap<PathBuf, (bool, f64)>> = std::sync::Mutex::new(std::collections::BTreeMap::new());
    let letter = |p: &Path| {
        let s = p.to_string_lossy();
        match s.strip_prefix(r"\\?\").unwrap_or(&s).as_bytes() {
            [l, b':', ..] => Some(WStr::new(format!("{}:\\", *l as char))),
            _ => None,
        }
    };
    // (3: a disk built in; the bin of others is not there or not certain)
    let disk = |p: &Path| letter(p).is_some_and(|r| unsafe { GetDriveTypeW(r.p()) } == 3);
    if !disk(path) {
        return true;
    }
    let dir = path.parent().unwrap_or(path);
    let now = util::now();
    if let Some(k) = KNOWN.lock().unwrap().get(dir).filter(|k| now - k.1 < 5.0) {
        return k.0;
    }
    // (asked without the lock: a disk asleep takes seconds to answer)
    // (a folder may be a link to another drive)
    let real = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let off = !disk(&real) || unsafe {
        let (mut root, mut name) = ([0u16; 1024], [0u16; 64]);
        let guid = GetVolumePathNameW(WStr::new(&real).p(), &mut root)
            .and_then(|()| GetVolumeNameForVolumeMountPointW(PCWSTR(root.as_ptr()), &mut name))
            .ok()
            .map(|()| String::from_utf16_lossy(&name));
        let guid = guid.as_deref().and_then(|g| Some(&g[g.find('{')?..=g.find('}')?])).unwrap_or("").to_string();
        const EXPLORER: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\";
        const RULES: &str = r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer";
        let on = |k, path: &str, name: &str| reg_u32(k, path, name).is_some_and(|v| v != 0);
        on(HKEY_CURRENT_USER, &format!("{EXPLORER}{guid}"), "NukeOnDelete") || on(HKEY_CURRENT_USER, RULES, "NoRecycleFiles") || on(HKEY_LOCAL_MACHINE, RULES, "NoRecycleFiles")
    };
    let mut known = KNOWN.lock().unwrap();
    known.retain(|_, k| now - k.1 < 5.0);
    known.insert(dir.to_path_buf(), (off, now));
    off
}

fn reg_u32(key: HKEY, path: &str, name: &str) -> Option<u32> {
    let (p, n) = (WStr::new(path), WStr::new(name));
    let (mut v, mut len) = (0u32, 4u32);
    unsafe { RegGetValueW(key, p.p(), n.p(), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as *mut _), Some(&mut len)) }.is_ok().then_some(v)
}

/// The same for many files at once; one the player just let go of may take a moment longer.
pub fn recycle_all(hwnd: HWND, files: &[PathBuf]) {
    for wait in [0, 400] {
        std::thread::sleep(std::time::Duration::from_millis(wait));
        let left: Vec<PathBuf> = files.iter().filter(|f| !crate::filing::gone(f)).cloned().collect();
        // (a "no" to Windows' question is an answer, not a failure)
        if left.is_empty() || recycle_list(hwnd, &left) != Binned::Failed {
            break;
        }
    }
}

#[derive(PartialEq)]
enum Binned {
    Yes,
    Declined,
    Failed,
}

fn recycle_list(hwnd: HWND, files: &[PathBuf]) -> Binned {
    // where there is no bin the window has asked already
    let ask = if files.iter().all(|f| no_bin(f)) { FILEOPERATION_FLAGS(0) } else { FOF_WANTNUKEWARNING };
    // each name ends with a zero, the list with another
    let mut from: Vec<u16> = files.iter().flat_map(util::wide).collect();
    from.push(0);
    let mut op = SHFILEOPSTRUCTW {
        // the question lies in front of the window and holds it
        hwnd,
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | ask | FOF_SILENT | FOF_NOERRORUI).0 as u16,
        ..Default::default()
    };
    // (0x75: DE_OPCANCELLED)
    match unsafe { SHFileOperationW(&mut op) } {
        0 if !op.fAnyOperationsAborted.as_bool() => Binned::Yes,
        0 | 0x75 => Binned::Declined,
        e if e == ERROR_CANCELLED.0 as i32 => Binned::Declined,
        _ => Binned::Failed,
    }
}

// ---------------------------------------------------------------- clipboard

fn with_clipboard<T>(hwnd: HWND, f: impl FnOnce() -> T) -> Option<T> {
    unsafe {
        for _ in 0..5 {
            if OpenClipboard(Some(hwnd)).is_ok() {
                let r = f();
                let _ = CloseClipboard();
                return Some(r);
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
    }
    None
}

fn global_from(bytes: &[u8]) -> Option<HGLOBAL> {
    unsafe {
        let h = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).ok()?;
        let p = GlobalLock(h);
        if p.is_null() {
            let _ = GlobalFree(Some(h));
            return None;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p as *mut u8, bytes.len());
        let _ = GlobalUnlock(h);
        Some(h)
    }
}

/// Puts `bytes` on the clipboard as `format`; false when it did not get there (another program
/// holds the clipboard, or not enough memory). The memory is asked for first: failing, what
/// was on the clipboard stays.
fn put_clipboard(hwnd: HWND, format: u32, bytes: &[u8]) -> bool {
    let Some(h) = global_from(bytes) else { return false };
    let ok = with_clipboard(hwnd, || unsafe {
        let _ = EmptyClipboard();
        SetClipboardData(format, Some(HANDLE(h.0))).is_ok()
    })
    .unwrap_or(false);
    if !ok {
        // taken over by the clipboard only when it was set
        unsafe {
            let _ = GlobalFree(Some(h));
        }
    }
    ok
}

/// Text on the clipboard; false when it did not get there.
#[must_use]
pub fn set_clipboard_text(hwnd: HWND, s: &str) -> bool {
    let w: Vec<u8> = s.encode_utf16().chain(std::iter::once(0)).flat_map(|c| c.to_le_bytes()).collect();
    put_clipboard(hwnd, CF_UNICODETEXT.0 as u32, &w)
}

pub fn clipboard_text(hwnd: HWND) -> Option<String> {
    with_clipboard(hwnd, || unsafe {
        let h = GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?;
        let g = HGLOBAL(h.0);
        let p = GlobalLock(g) as *const u16;
        if p.is_null() {
            return None;
        }
        let s = util::from_wide_ptr(p);
        let _ = GlobalUnlock(g);
        Some(s)
    })
    .flatten()
}

pub fn clipboard_files(hwnd: HWND) -> Option<Vec<PathBuf>> {
    unsafe {
        if IsClipboardFormatAvailable(CF_HDROP.0 as u32).is_err() {
            return None;
        }
    }
    with_clipboard(hwnd, || unsafe {
        let h = GetClipboardData(CF_HDROP.0 as u32).ok()?;
        Some(drop_files(HDROP(h.0)))
    })
    .flatten()
    .filter(|v| !v.is_empty())
}

/// The picture at full resolution as a device-independent bitmap, as it is on screen (EXIF orientation, `rot` quarter turns, mirror).
/// The picture as the clipboard takes it (a DIB, upright as on screen); read and turned on a
/// worker, a big picture takes a moment.
pub fn dib_of(path: &Path, rot: u8, flip: bool, color: bool) -> Option<Vec<u8>> {
    let (w, h, px) = crate::edit::upright_bgra(path, rot, flip, color)?;
    let header = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: w as i32,
        biHeight: h as i32,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        biSizeImage: w * h * 4,
        ..Default::default()
    };
    let mut bytes = Vec::with_capacity(std::mem::size_of::<BITMAPINFOHEADER>() + px.len());
    bytes.extend_from_slice(unsafe {
        std::slice::from_raw_parts(&header as *const _ as *const u8, std::mem::size_of::<BITMAPINFOHEADER>())
    });
    // bottom-up rows
    let stride = (w * 4) as usize;
    for y in (0..h as usize).rev() {
        bytes.extend_from_slice(&px[y * stride..(y + 1) * stride]);
    }
    Some(bytes)
}

/// Puts a DIB from `dib_of` on the clipboard.
pub fn put_dib(hwnd: HWND, bytes: &[u8]) -> bool {
    put_clipboard(hwnd, CF_DIB.0 as u32, bytes)
}

// ---------------------------------------------------------------- screenshot of the window

/// The window as it looks (video included) as PNG.
pub fn save_window_shot(hwnd: HWND, path: &Path) {
    unsafe {
        // PrintWindow with full content asks DWM for the composed window, covered or not
        let mut r = RECT::default();
        let _ = GetWindowRect(hwnd, &mut r);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(mem, bmp.into());
        let _ = windows::Win32::Storage::Xps::PrintWindow(hwnd, mem, windows::Win32::Storage::Xps::PRINT_WINDOW_FLAGS(2));
        // windows of other processes (Windows' document previews) are not part of that picture
        unsafe extern "system" fn collect(h: HWND, l: LPARAM) -> windows::core::BOOL {
            unsafe {
                let v = &mut *(l.0 as *mut Vec<HWND>);
                let mut pid = 0u32;
                GetWindowThreadProcessId(h, Some(&mut pid));
                if pid != std::process::id() && IsWindowVisible(h).as_bool() {
                    let parent = GetParent(h).unwrap_or_default();
                    let mut ppid = 0u32;
                    GetWindowThreadProcessId(parent, Some(&mut ppid));
                    if ppid == std::process::id() {
                        v.push(h);
                    }
                }
            }
            windows::core::BOOL(1)
        }
        let mut kids: Vec<HWND> = Vec::new();
        let _ = EnumChildWindows(Some(hwnd), Some(collect), LPARAM(&mut kids as *mut _ as isize));
        for k in kids {
            let mut kr = RECT::default();
            let _ = GetWindowRect(k, &mut kr);
            let (kw, kh) = (kr.right - kr.left, kr.bottom - kr.top);
            let kdc = CreateCompatibleDC(Some(screen));
            let kb = CreateCompatibleBitmap(screen, kw, kh);
            let ko = SelectObject(kdc, kb.into());
            let _ = windows::Win32::Storage::Xps::PrintWindow(k, kdc, windows::Win32::Storage::Xps::PRINT_WINDOW_FLAGS(2));
            let _ = BitBlt(mem, kr.left - r.left, kr.top - r.top, kw, kh, Some(kdc), 0, 0, SRCCOPY);
            SelectObject(kdc, ko);
            let _ = DeleteObject(kb.into());
            let _ = DeleteDC(kdc);
        }
        SelectObject(mem, old);
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        let ok = (|| -> windows::core::Result<()> {
            let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let src = f.CreateBitmapFromHBITMAP(bmp, HPALETTE::default(), WICBitmapIgnoreAlpha)?;
            let stream = f.CreateStream()?;
            let wp = WStr::new(path);
            stream.InitializeFromFilename(wp.p(), GENERIC_WRITE.0)?;
            let enc = f.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
            enc.Initialize(&stream, WICBitmapEncoderNoCache)?;
            let mut frame = None;
            enc.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
            let frame = frame.unwrap();
            frame.Initialize(None)?;
            frame.WriteSource(&src, std::ptr::null())?;
            frame.Commit()?;
            enc.Commit()?;
            Ok(())
        })();
        let _ = DeleteObject(bmp.into());
        if let Err(e) = ok {
            util::trace(&format!("Bildschirmfoto fehlgeschlagen: {e}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::Foundation::RECT;

    #[test]
    fn files_reach_the_open_window_exactly_as_named() {
        use std::os::windows::ffi::OsStringExt;
        // half an emoji in the name
        let odd = std::ffi::OsString::from_wide(&[b'a' as u16, 0xD83D, b'.' as u16, b'j' as u16]);
        let args = ["C:\\ä b.jpg".into(), odd];
        assert_eq!(super::unpack_args(&super::pack_args(&args)), args.map(std::path::PathBuf::from));
        assert!(super::unpack_args(&[0]).is_empty());
    }

    #[test]
    fn interface_follows_the_screen() {
        // work area in DIPs: 2560 × 1440 at 100 %, 1080p at 100 %, a laptop (1080p at 150 %)
        assert_eq!(super::auto_percent(1392.0), 130);
        assert_eq!(super::auto_percent(1032.0), 115);
        assert_eq!(super::auto_percent(672.0), 100);
    }

    #[test]
    fn saved_window_is_kept_on_its_screen() {
        let wa = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
        // saved on a 4K screen: smaller, inside
        assert_eq!(super::fit_into(wa, (100, 50, 2400, 1400)), (0, 0, 1920, 1040));
        // hanging over the right edge: moved in
        assert_eq!(super::fit_into(wa, (1500, 100, 800, 600)), (1120, 100, 800, 600));
        // inside: unchanged
        assert_eq!(super::fit_into(wa, (10, 20, 800, 600)), (10, 20, 800, 600));
    }
}

#[cfg(test)]
mod start_tests {
    #[test]
    fn a_second_start_waits_for_the_first() {
        let first = super::starting();
        assert!(first.is_some());
        let t = std::time::Instant::now();
        let second = std::thread::spawn(move || (super::starting().is_some(), t.elapsed()));
        std::thread::sleep(std::time::Duration::from_millis(300));
        drop(first);
        let (got, after) = second.join().unwrap();
        assert!(got && after.as_millis() >= 290, "{after:?}");
    }
}
