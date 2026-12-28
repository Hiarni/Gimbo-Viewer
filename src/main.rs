//! Gimbo Viewer: pictures, videos and music in one quick window.
#![windows_subsystem = "windows"]

mod app;
mod archive;
mod clip;
mod cull;
mod decode;
mod docs;
mod dupes;
mod details;
mod edit;
mod field;
mod filing;
mod gfx;
mod hdr;
mod jpeg;
mod json;
mod keys;
mod lyrics;
mod media;
mod model;
mod ocr;
mod mpv;
mod net;
mod pdf;
mod print;
mod seekprev;
mod settings;
mod sheet;
mod smtc;
mod sound;
mod taskbar;
mod textsel;
mod thumbs;
mod ui;
mod update;
mod util;
mod win;

use std::ffi::{OsStr, OsString};

use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::WindowsAndMessaging::*;

struct Args {
    /// as given: a file name need not be proper text (half an emoji)
    open: Vec<OsString>,
    shot: Option<std::path::PathBuf>,
    keys: String,
    new_window: bool,
    /// started by an update: the process id of the old program, which closes first
    updated: Option<u32>,
}

fn args() -> Args {
    let mut a = Args { open: Vec::new(), shot: None, keys: String::new(), new_window: false, updated: None };
    let mut it = std::env::args_os().skip(1);
    while let Some(x) = it.next() {
        let s = x.to_string_lossy().to_string();
        match s.as_str() {
            "--trace" => util::set_trace(true),
            "--new" => a.new_window = true,
            "--updated" => {
                a.updated = it.next().and_then(|p| p.to_string_lossy().parse().ok());
                a.new_window = true;
            }
            "--shot" => a.shot = it.next().map(|p| std::path::absolute(&p).unwrap_or_else(|_| p.into())),
            "--keys" => a.keys = it.next().map(|k| k.to_string_lossy().to_string()).unwrap_or_default(),
            _ => a.open.push(x),
        }
    }
    a
}

fn main() {
    // every DLL loaded by name later (also by libmpv and its decoders) comes from System32,
    // never from the program's folder, where anyone might have put one
    unsafe {
        let _ = windows::Win32::System::LibraryLoader::SetDefaultDllDirectories(windows::Win32::System::LibraryLoader::LOAD_LIBRARY_SEARCH_SYSTEM32);
    }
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
    if let Some(pid) = a.updated {
        wait_for_exit(pid);
    }
    let s = settings::Settings::load();
    decode::LIVE_PHOTOS.store(s.live_photos, std::sync::atomic::Ordering::Relaxed);
    util::set_german(match s.lang {
        1 => true,
        2 => false,
        _ => util::system_is_german(),
    });

    // a second start hands its file to the open window
    let given: Vec<OsString> = playable(a.open).iter().map(|p| absolute(p)).collect();
    let alone = s.single_instance && !a.new_window && a.shot.is_none();
    let starting = if alone { win::starting() } else { None };
    if alone && !given.is_empty() {
        if let Some(h) = win::find_running() {
            if win::send_open(h, &given) {
                return;
            }
        }
    }

    // a picture decodes from the start on, while window and graphics are made; its size is
    // known first, so the window opens at the right size
    // (several files are read as a list once the window is there)
    let open = if given.len() == 1 { given.first().cloned() } else { None };
    // from here on nothing is looked up in the folder the program was started from (a double
    // click in Downloads makes that the working folder; mpv's helpers start programs by name)
    if let Some(sys) = std::env::var_os("SystemRoot") {
        let _ = std::env::set_current_dir(std::path::PathBuf::from(sys).join("System32"));
    }
    // (only a picture is asked for here, and not one on the network: a file or a folder on a
    // sleeping NAS would keep the window from showing until it answers; that one is reached in
    // the background)
    let early = open.as_ref().filter(|p| !is_url(p) && !util::on_network(&p.to_string_lossy()) && media::kind_of(std::path::Path::new(p)) == media::Kind::Image).map(|p| app::canonical(p)).filter(|p| media::kind_of(p) == media::Kind::Image).map(|p| {
        let fit = win::work_area_px(s.win);
        decode::start_early(p, fit, s.color_manage)
    });

    // graphics device and fonts load in parallel with the window
    // (on the processor first: ready in milliseconds, the GPU follows)
    let prepared = std::thread::spawn(|| gfx::prepare(true));
    // libmpv: right away for a video or song, otherwise just after the first picture (before the
    // idle player is made on the window thread, which then finds it loaded)
    // (a TypeScript .ts or go.mod is text: looked at as the folder list does)
    let first_kind = open.as_deref().filter(|p| !is_url(p)).map(|p| media::kind_looked(std::path::Path::new(p)));
    let av = open.as_ref().is_some_and(|p| is_url(p) || matches!(first_kind, Some(media::Kind::Video | media::Kind::Audio | media::Kind::Disc)));
    mpv::preload(if av { 0 } else { 250 });

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
    }
    win::register();
    let own = (s.start_size == 2).then_some((s.own_w, s.own_h));
    let (x, y, w, h) = win::initial_rect(s.win, own);
    let on_top = s.on_top && a.shot.is_none();
    // an own size is meant as it is, not maximised
    let maximized = s.maximized && own.is_none();
    let (hwnd, video) = win::create(x, y, w, h, on_top);
    win::set_ui_size(hwnd, s.ui_size);
    if !maximized {
        win::at_least_min(hwnd);
    }
    util::trace("Fenster angelegt");

    let mut app = Box::new(app::App::new(hwnd, video, s));
    win::set_app(&mut *app);
    // from here on this window takes the files of the next programs started
    drop(starting);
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
    let av_first = open.as_deref().is_some_and(|p| is_url(p) || first_kind.is_some_and(|k| k.is_av()));
    if !av_first {
        app.start_gpu();
    } else {
        // the video may never come (its NAS is off): not on the processor for good then
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::SetTimer(Some(hwnd), app::TIMER_GPU, 10_000, None);
        }
    }
    let test_run = a.shot.is_some();
    // (a test that needs the player running for longer says how long)
    let secs = std::env::var("GIMBO_VIEWER_TEST_SECS").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(2.5);
    app.shot = a.shot.map(|p| (p, util::now() + secs));
    if !test_run {
        update::cleanup(hwnd);
        archive::cleanup();
    }
    if a.updated.is_some() {
        app.osd_text(format!("{} {}", util::tx("Aktualisiert auf", "Updated to"), env!("CARGO_PKG_VERSION")), '\u{E895}');
    }
    app.keys = a.keys.chars().collect();

    if let Some(arg) = &open {
        if let Some((iw, ih)) = early.as_ref().and_then(|e| e.size()) {
            if !maximized && app.s.start_size == 1 {
                win::fit_window(hwnd, iw, ih);
                app.first_media = false;
            }
        }
        app.open_arg_now(arg, early.is_some());
    } else if given.len() > 1 {
        app.open_many(given.iter().map(std::path::PathBuf::from).collect());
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
            win::after_message(msg.message);
        }
    }
    win::set_app(std::ptr::null_mut());
    // mpv and the worker threads end with the process; nothing waits for them
    std::process::exit(0);
}

/// After an update: wait (at most 15 s) until the old program has closed.
fn wait_for_exit(pid: u32) {
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            let _ = WaitForSingleObject(h, 15_000);
            let _ = windows::Win32::Foundation::CloseHandle(h);
        }
    }
}

fn is_url(arg: &OsStr) -> bool {
    media::is_url(&arg.to_string_lossy())
}

/// Several files are a list; a web address plays on its own: the first one given counts alone,
/// one among files is left out (a list holds files).
fn playable(mut open: Vec<OsString>) -> Vec<OsString> {
    if open.first().is_some_and(|a| is_url(a)) {
        open.truncate(1);
    }
    if open.len() > 1 {
        open.retain(|a| !is_url(a));
    }
    open
}

#[cfg(test)]
mod tests {
    #[test]
    fn web_addresses_and_files_on_the_command_line() {
        let p = |v: &[&str]| super::playable(v.iter().map(|s| s.into()).collect());
        assert_eq!(p(&["https://a/1.mp4", "https://b/2.mp4"]), ["https://a/1.mp4"]);
        assert_eq!(p(&["C:\\a.mp4", "https://b/2.mp4"]), ["C:\\a.mp4"]);
        assert_eq!(p(&["a.jpg", "b.jpg"]), ["a.jpg", "b.jpg"]);
        assert!(p(&[]).is_empty());
    }
}

/// Relative paths as given on the command line, made absolute (URLs stay as they are).
fn absolute(arg: &OsStr) -> OsString {
    if is_url(arg) {
        return arg.to_os_string();
    }
    std::path::absolute(arg).map(|p| p.into_os_string()).unwrap_or_else(|_| arg.to_os_string())
}
