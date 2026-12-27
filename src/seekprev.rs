//! Pictures for the seek-bar bubble. A second, silent mpv without a window decodes single frames
//! on its own thread and draws them into memory with mpv's software renderer. Only the newest
//! wish counts: while the mouse moves, older ones are dropped unseen.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::mpv::{Event, Mpv, SwRender};
use crate::util;

pub struct Req {
    pub path: PathBuf,
    pub t: f64,
    pub w: u32,
    pub h: u32,
}

pub struct Frame {
    pub path: PathBuf,
    pub t: f64,
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

pub struct Preview {
    tx: Sender<Req>,
    pub done: Arc<Mutex<Option<Frame>>>,
    /// the last wish, so the same spot is not asked for twice
    pub asked: Option<(PathBuf, i64)>,
    /// a file was asked for since the last letting go (also when `asked` was cleared since)
    holding: bool,
}

impl Preview {
    pub fn start(hwnd: HWND, msg: u32) -> Preview {
        let (tx, rx) = channel::<Req>();
        let done = Arc::new(Mutex::new(None));
        let out = done.clone();
        let h = hwnd.0 as isize;
        std::thread::Builder::new()
            .name("seek-preview".into())
            .spawn(move || worker(rx, out, h, msg))
            .ok();
        Preview { tx, done, asked: None, holding: false }
    }

    /// Asks for the frame at `t`; `bucket` keeps nearby positions from asking again.
    pub fn want(&mut self, path: &std::path::Path, t: f64, bucket: i64, w: u32, h: u32) {
        let key = (path.to_path_buf(), bucket);
        if self.asked.as_ref() == Some(&key) {
            return;
        }
        self.asked = Some(key);
        self.holding = true;
        let _ = self.tx.send(Req { path: path.to_path_buf(), t, w, h });
    }

    /// Lets go of the video: it can be deleted, a USB stick ejected.
    pub fn release(&mut self) {
        self.asked = None;
        if std::mem::take(&mut self.holding) {
            let _ = self.tx.send(Req { path: PathBuf::new(), t: 0.0, w: 0, h: 0 });
        }
    }
}

fn options() -> Vec<(&'static str, String)> {
    [
        ("vo", "libmpv"),
        ("ao", "null"),
        ("aid", "no"),
        ("sid", "no"),
        ("pause", "yes"),
        ("keep-open", "always"),
        // a key frame is enough for a small picture and many times faster
        ("hr-seek", "no"),
        ("hwdec", "no"),
        ("vd-lavc-threads", "2"),
        ("vd-lavc-skiploopfilter", "all"),
        ("sws-fast", "yes"),
        ("cache", "no"),
        ("demuxer-max-bytes", "4MiB"),
        ("demuxer-readahead-secs", "0"),
        ("osd-level", "0"),
        ("config", "no"),
        ("load-scripts", "no"),
        ("ytdl", "no"),
        ("input-default-bindings", "no"),
        ("terminal", "no"),
        ("resume-playback", "no"),
        ("idle", "yes"),
    ]
    .into_iter()
    .map(|(k, v)| (k, v.to_string()))
    .collect()
}

/// Closes the file open in the player.
fn close(m: &Mpv) {
    m.command_wait(&["stop"]);
    // take the end of the file off the queue, or the next load would read it as its own
    let until = util::now() + 0.5;
    while util::now() < until {
        if matches!(m.wait_event(0.05), Some(Event::EndFile { .. })) {
            break;
        }
    }
}

fn worker(rx: Receiver<Req>, out: Arc<Mutex<Option<Frame>>>, h: isize, msg: u32) {
    let mut player: Option<(Mpv, SwRender)> = None;
    let mut loaded: Option<PathBuf> = None;
    // a file was asked for and not closed since (also one whose load took too long: mpv
    // still opens it, and it must be let go of like any other)
    let mut open = false;
    while let Ok(mut req) = rx.recv() {
        // the newest wish wins; letting go in between still closes the file first, or its end
        // would be read as the next file's
        let mut let_go = req.path.as_os_str().is_empty();
        while let Ok(r) = rx.try_recv() {
            let_go |= r.path.as_os_str().is_empty();
            req = r;
        }
        if player.is_none() {
            let Ok(m) = Mpv::create_headless(&options()) else { return };
            let Some(sw) = m.sw_render() else { return };
            player = Some((m, sw));
        }
        let Some((m, sw)) = player.as_ref() else { return };
        if let_go {
            loaded = None;
            if std::mem::take(&mut open) {
                close(m);
            }
            if req.path.as_os_str().is_empty() {
                continue;
            }
        }
        let t0 = util::now();
        if loaded.as_ref() != Some(&req.path) {
            // (the file before: its end, or a load that took too long, is not this one's)
            if std::mem::take(&mut open) {
                close(m);
            }
            sw.reset_ready();
            let p = req.path.to_string_lossy().into_owned();
            let start = format!("start={:.2}", req.t);
            if !m.command_wait(&["loadfile", &p, "replace", "0", &start]) {
                continue;
            }
            open = true;
            let got = wait_for(m, 4.0, |e| matches!(e, Event::FileLoaded));
            if got != Some(true) {
                // (ended already: nothing left to close)
                open = got != Some(false);
                loaded = None;
                continue;
            }
            loaded = Some(req.path.clone());
        } else {
            sw.reset_ready();
            m.command_wait(&["seek", &format!("{:.2}", req.t), "absolute+keyframes"]);
        }
        // the frame is there once the renderer was told about it
        let until = util::now() + 1.5;
        while !sw.ready() && util::now() < until {
            m.wait_event(0.01);
        }
        if !sw.ready() {
            continue;
        }
        if let Some(px) = sw.render(req.w, req.h) {
            util::trace(&format!("Suchleisten-Bild {:.1} s in {:.0} ms", req.t, (util::now() - t0) * 1000.0));
            *out.lock().unwrap() = Some(Frame { path: req.path, t: req.t, w: req.w, h: req.h, px });
            unsafe {
                let _ = PostMessageW(Some(HWND(h as *mut _)), msg, WPARAM(0), LPARAM(0));
            }
        }
    }
}

/// Whether it came; Some(false): the file cannot be opened, None: neither in time (or
/// a playlist, whose entry comes next).
fn wait_for(m: &Mpv, secs: f64, ok: impl Fn(&Event) -> bool) -> Option<bool> {
    let until = util::now() + secs;
    while util::now() < until {
        match m.wait_event(0.05) {
            Some(Event::EndFile { reason, .. }) => return if reason == crate::mpv::END_ERROR { Some(false) } else { None },
            Some(e) if ok(&e) => return Some(true),
            _ => {}
        }
    }
    None
}
