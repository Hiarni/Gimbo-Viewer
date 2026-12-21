//! Gimbo Viewer: pictures, videos and music in one quick window.
#![windows_subsystem = "windows"]

mod app;
mod decode;
mod gfx;
mod jpeg;
mod media;
mod mpv;
mod settings;
mod thumbs;
mod ui;
mod util;
mod win;

use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::WindowsAndMessaging::*;

struct Args {
    open: Option<String>,
    shot: Option<std::path::PathBuf>,
    keys: String,
    new_window: bool,
}

fn args() -> Args {
    let mut a = Args { open: None, shot: None, keys: String::new(), new_window: false };
    let mut it = std::env::args_os().skip(1);
    while let Some(x) = it.next() {
        let s = x.to_string_lossy().to_string();
        match s.as_str() {
            "--trace" => util::set_trace(true),
            "--new" => a.new_window = true,
            "--shot" => a.shot = it.next().map(Into::into),
            "--keys" => a.keys = it.next().map(|k| k.to_string_lossy().to_string()).unwrap_or_default(),
            _ if a.open.is_none() => a.open = Some(s),
            _ => {}
        }
    }
    a
}

fn main() {
    util::mark_start();
    // (the manifest says the same; set here too so every size below is in real pixels)
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    if std::env::var_os("GIMBO_VIEWER_TRACE").is_some() {
        util::set_trace(true);
    }
    let a = args();
    if a.shot.is_some() {
        settings::set_test_run();
    }
    util::trace("Start");
    let s = settings::Settings::load();
    util::set_german(match s.lang {
        1 => true,
        2 => false,
        _ => util::system_is_german(),
    });

    // a second start hands its file to the open window
    if s.single_instance && !a.new_window && a.shot.is_none() {
        if let (Some(arg), Some(h)) = (&a.open, win::find_running()) {
            if win::send_open(h, &absolute(arg)) {
                return;
            }
        }
    }

    // a picture decodes from the start on, while window and graphics are made; its size is
    // known first, so the window opens at the right size
    let open = a.open.as_deref().map(absolute);
    let early = open.as_ref().filter(|p| !media::is_url(p)).map(|p| app::canonical(p)).filter(|p| media::kind_of(p) == media::Kind::Image).map(|p| {
        let fit = win::work_area_px(s.win);
        decode::start_early(p, fit, s.color_manage)
    });

    // graphics device and fonts load in parallel with the window
    // (on the processor first: ready in milliseconds, the GPU follows)
    let prepared = std::thread::spawn(|| gfx::prepare(true));

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
    }
    win::register();
    let (x, y, w, h) = win::initial_rect(s.win);
    let on_top = s.on_top && a.shot.is_none();
    let maximized = s.maximized;
    let (hwnd, video) = win::create(x, y, w, h, on_top);
    util::trace("Fenster angelegt");

    let mut app = Box::new(app::App::new(hwnd, video, s));
    win::set_app(&mut *app);
    if let Some(e) = &early {
        e.hand_over(app.dec_tx.clone(), hwnd, app::WM_DECODED);
        app.early = Some(e.path.clone());
    }
    let (pw, ph) = gfx::Gfx::client_px(hwnd);
    let made = match prepared.join() {
        Ok(Ok(p)) => gfx::Gfx::with(p, hwnd, pw, ph, win::dpi_scale(hwnd)),
        _ => gfx::Gfx::new(hwnd, pw, ph, win::dpi_scale(hwnd)),
    };
    match made {
        Ok(g) => {
            app.gfx = Some(g);
            app.sync_size();
        }
        Err(e) => {
            util::trace(&format!("Grafik fehlgeschlagen: {e}"));
            unsafe {
                MessageBoxW(Some(hwnd), windows::core::w!("Direct2D/Direct3D 11 is not available."), windows::core::w!("Gimbo Viewer"), MB_ICONERROR);
            }
            return;
        }
    }
    util::trace("Grafik bereit");
    // the GPU follows in the background; with a video it waits until mpv has started its own
    // device (two at once only queue up in the driver)
    let av_first = open.as_deref().is_some_and(|p| media::is_url(p) || media::kind_of(std::path::Path::new(p)).is_av());
    if !av_first {
        app.start_gpu();
    }
    app.shot = a.shot.map(|p| (p, util::now() + 2.5));
    app.keys = a.keys.chars().collect();

    if let Some(arg) = &open {
        if let Some((iw, ih)) = early.as_ref().and_then(|e| e.size()) {
            if !maximized && app.s.fit_window {
                win::fit_window(hwnd, iw, ih);
                app.first_media = false;
            }
        }
        app.open_arg(arg);
    }
    unsafe {
        if app.shot.is_some() {
            // test runs stay behind everything and take no focus
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        } else {
            let _ = ShowWindow(hwnd, if maximized { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL });
        }
    }
    win::layout_children(&mut app);
    app.redraw();
    app.arm_timer();

    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    win::set_app(std::ptr::null_mut());
    // mpv and the worker threads end with the process; nothing waits for them
    std::process::exit(0);
}

/// Relative paths as given on the command line, made absolute (URLs stay as they are).
fn absolute(arg: &str) -> String {
    if media::is_url(arg) {
        return arg.to_string();
    }
    std::path::absolute(arg).map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|_| arg.to_string())
}
