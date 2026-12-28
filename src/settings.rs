//! Settings and the list of recently opened files, as plain `key=value` text in %APPDATA%\Gimbo Viewer.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::media::Sort;
use crate::util;

/// smallest own window size (DIPs)
pub const MIN_W: u32 = 480;
pub const MIN_H: u32 = 320;

/// Sizes of the interface to choose from, in percent (0 = by the screen).
pub const UI_SIZES: [u32; 6] = [0, 100, 115, 130, 150, 175];

#[derive(Clone, Debug)]
pub struct Settings {
    /// 0 system, 1 German, 2 English
    pub lang: u8,
    /// size of the interface in percent (one of UI_SIZES), 0 = by the screen
    pub ui_size: u32,
    /// 0 dark, 1 black, 2 grey
    pub background: u8,
    pub filmstrip: bool,
    pub info_panel: bool,
    /// the info panel slides in while the mouse is at the right edge
    pub info_edge: bool,
    pub upscale_small: bool,
    pub checkerboard: bool,
    pub color_manage: bool,
    pub smooth: bool,
    /// mouse wheel on images: false zoom, true previous/next
    pub wheel_navigates: bool,
    /// mouse wheel on videos: 0 volume, 1 seek
    pub wheel_video: u8,
    /// a click on a video: 0 pause, 1 nothing
    pub click_video: u8,
    /// a double click: 0 full screen, 1 fit or 1:1, 2 nothing
    pub dbl_click: u8,
    /// the middle button: 0 full screen, 1 close, 2 nothing
    pub middle_click: u8,
    /// the side buttons of the mouse: 0 previous/next file, 1 nothing
    pub side_buttons: u8,
    /// keys the user set for an action (only the changed ones; empty = no key)
    pub keys: BTreeMap<String, Vec<crate::keys::Combo>>,
    /// actions switched off
    pub keys_off: BTreeSet<String>,
    pub wrap_around: bool,
    pub confirm_delete: bool,
    pub sort: Sort,
    pub hwdec: bool,
    pub resume: bool,
    /// remember recently opened files (start page, resuming); off: nothing new is written
    pub history: bool,
    pub next_audio: bool,
    pub next_video: bool,
    /// even out loud and quiet passages (dynaudnorm)
    pub normalize: bool,
    /// holding ← / → seeks faster and faster
    pub seek_accel: bool,
    /// overview: tile size 0..3
    pub grid_size: u8,
    /// overview grouped by month
    pub grid_group: bool,
    /// 3D models turn slowly by themselves
    pub model_spin: bool,
    /// 3D models are shown
    pub models: bool,
    /// live and motion photos get a play button
    pub live_photos: bool,
    /// archives and comics open like a folder
    pub archives: bool,
    /// PDF with Windows' PDF engine (else its preview)
    pub pdf_own: bool,
    /// read the text of PDF pages with Windows' recogniser, to mark and copy it
    pub pdf_ocr: bool,
    /// arrows also go to texts, PDFs and fonts of the folder
    pub browse_docs: bool,
    /// text files: long lines wrap
    pub text_wrap: bool,
    /// text files: 12, 14, 16 or 18 pt
    pub text_size: u8,
    /// PDF, Office, XPS through the previews Windows has
    pub preview_handlers: bool,
    /// info panel: everything Windows and mpv know, not only the essentials
    pub info_all: bool,
    /// comparing: the pinned picture zooms and moves along
    pub compare_sync: bool,
    /// slideshow: seconds per picture
    pub slide_secs: f32,
    /// slideshow in full screen
    pub slide_full: bool,
    /// magnifier with pixel colour while Alt is held
    pub loupe: bool,
    /// where the photo place opens: 0 OpenStreetMap, 1 Google Maps, 2 Bing Maps
    pub map_service: u8,
    /// new, changed and removed files of the folder show up at once
    pub watch_folder: bool,
    /// picture in the seek-bar bubble
    pub seek_preview: bool,
    /// progress and Back / Play / Next on the taskbar button
    pub taskbar: bool,
    /// audio and subtitle track per video
    pub remember_tracks: bool,
    /// saved video frames: 0 Pictures\\Gimbo Viewer, 1 desktop, 2 next to the video
    pub frame_dir: u8,
    /// picture in picture: 0 bottom right, 1 bottom left, 2 top right, 3 top left
    pub pip_corner: u8,
    /// picture in picture: 0 small, 1 medium, 2 large
    pub pip_size: u8,
    /// sleep timer steps: 0 15/30/60/90, 1 10/20/30/45, 2 30/60/120 min
    pub sleep_steps: u8,
    /// sleep timer: close the program instead of pausing
    pub sleep_quit: bool,
    pub volume: f64,
    /// how loud the player may get, in percent (over 100 amplifies, like VLC)
    pub vol_max: u16,
    /// what the sound card got last time ("stereo@48000"): the boost mixes down to it from the start
    pub audio_out: String,
    pub muted: bool,
    pub single_instance: bool,
    /// window size at start: 0 as last time, 1 fitted to the media, 2 own size
    pub start_size: u8,
    /// own start size in DIPs
    pub own_w: u32,
    pub own_h: u32,
    pub on_top: bool,
    /// seconds without mouse movement before the controls hide
    pub hide_after: f32,
    /// subtitles: size in percent (mpv's sub-scale) and place (100 bottom, 0 top)
    pub sub_scale: u16,
    pub sub_pos: u8,
    /// Windows' media display, media keys and headset buttons
    pub media_keys: bool,
    /// song texts beside the cover
    pub lyrics: bool,
    /// photos with an HDR part in full brightness on an HDR screen
    pub hdr_photos: bool,
    /// the files of the subfolders too
    pub subfolders: bool,
    /// sorting out: on to the next file after each choice
    pub cull_next: bool,
    /// sound: 0 off, else one of the presets, the last one with the own bands
    pub eq: u8,
    pub eq_bands: [i8; 10],
    /// folders files were moved or copied to, newest first
    pub folders: Vec<String>,
    /// resizing: longest side, most kilobytes (0 any), 0 as the original 1 JPEG 2 PNG, keep the photo data
    pub rs_edge: u32,
    pub rs_kb: u32,
    pub rs_format: u8,
    pub rs_meta: bool,
    /// saving a stretch: as GIF, and how wide
    pub clip_gif: bool,
    pub clip_w: u16,
    pub win: Option<(i32, i32, i32, i32)>,
    pub maximized: bool,
    /// 0 install automatically (when closing), 1 only a hint, 2 off
    pub update_mode: u8,
    /// unix seconds of the last update check
    pub update_checked: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            lang: 0,
            ui_size: 0,
            background: 0,
            filmstrip: true,
            info_panel: false,
            info_edge: false,
            upscale_small: false,
            checkerboard: true,
            color_manage: true,
            smooth: true,
            wheel_navigates: false,
            wheel_video: 0,
            click_video: 0,
            dbl_click: 0,
            middle_click: 0,
            side_buttons: 0,
            keys: BTreeMap::new(),
            keys_off: BTreeSet::new(),
            wrap_around: true,
            confirm_delete: true,
            sort: Sort::Name,
            hwdec: true,
            resume: true,
            history: true,
            next_audio: true,
            next_video: false,
            normalize: false,
            seek_accel: true,
            grid_size: 1,
            grid_group: true,
            model_spin: false,
            models: true,
            live_photos: true,
            archives: true,
            pdf_own: true,
            pdf_ocr: true,
            browse_docs: false,
            text_wrap: true,
            text_size: 1,
            preview_handlers: true,
            info_all: false,
            compare_sync: true,
            slide_secs: 3.0,
            slide_full: true,
            loupe: true,
            map_service: 0,
            watch_folder: true,
            seek_preview: true,
            taskbar: true,
            remember_tracks: true,
            frame_dir: 0,
            pip_corner: 0,
            pip_size: 1,
            sleep_steps: 0,
            sleep_quit: false,
            volume: 100.0,
            vol_max: 200,
            audio_out: String::new(),
            muted: false,
            single_instance: true,
            start_size: 1,
            own_w: 1280,
            own_h: 760,
            on_top: false,
            hide_after: 1.5,
            sub_scale: 100,
            sub_pos: 100,
            media_keys: true,
            lyrics: true,
            hdr_photos: true,
            subfolders: false,
            cull_next: true,
            eq: 0,
            eq_bands: [0; 10],
            folders: Vec::new(),
            rs_edge: 1920,
            rs_kb: 0,
            rs_format: 0,
            rs_meta: true,
            clip_gif: false,
            clip_w: 480,
            win: None,
            maximized: false,
            update_mode: 1,
            update_checked: 0,
        }
    }
}

fn path() -> PathBuf {
    util::config_dir().join("settings.ini")
}

fn b(v: &str) -> bool {
    matches!(v, "1" | "true" | "yes")
}

/// Test runs (`--shot`) start from the defaults and write nothing.
static TEST_RUN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_test_run() {
    TEST_RUN.store(true, std::sync::atomic::Ordering::Relaxed);
}

pub fn test_run() -> bool {
    TEST_RUN.load(std::sync::atomic::Ordering::Relaxed)
}

impl Settings {
    pub fn load() -> Settings {
        if test_run() {
            // (settings a test wants otherwise: "lang=2;tree=1")
            return std::env::var("GIMBO_VIEWER_TEST_SET").map(|t| Settings::parse(&t.replace(';', "\n"))).unwrap_or_default();
        }
        let mut s = match std::fs::read_to_string(path()) {
            Ok(text) => Settings::parse(&text),
            Err(_) => Settings::default(),
        };
        *SEEN.lock().unwrap() = Some(s.to_text());
        // (after that: it counts as this window's change and is written with the next save, or it
        // would be decided anew, perhaps otherwise, at every start)
        crate::keys::one_action_each(&mut s);
        s
    }

    fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        // before 1.1.0 there was only "fit_window"
        let mut old_fit: Option<bool> = None;
        let mut start_seen = false;
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "lang" => s.lang = v.parse().unwrap_or(0).min(2),
                "ui_size" => s.ui_size = v.parse().ok().filter(|p| UI_SIZES.contains(p)).unwrap_or(0),
                "background" => s.background = v.parse().unwrap_or(0).min(2),
                "filmstrip" => s.filmstrip = b(v),
                "info_panel" => s.info_panel = b(v),
                "info_edge" => s.info_edge = b(v),
                "upscale_small" => s.upscale_small = b(v),
                "checkerboard" => s.checkerboard = b(v),
                "color_manage" => s.color_manage = b(v),
                "smooth" => s.smooth = b(v),
                "wheel_navigates" => s.wheel_navigates = b(v),
                "wrap_around" => s.wrap_around = b(v),
                "confirm_delete" => s.confirm_delete = b(v),
                "sort" => {
                    s.sort = match v {
                        "date" => Sort::Date,
                        "size" => Sort::Size,
                        _ => Sort::Name,
                    }
                }
                "hwdec" => s.hwdec = b(v),
                "resume" => s.resume = b(v),
                "history" => s.history = b(v),
                "next_audio" => s.next_audio = b(v),
                "next_video" => s.next_video = b(v),
                "normalize" => s.normalize = b(v),
                "seek_accel" => s.seek_accel = b(v),
                "grid_size" => s.grid_size = v.parse::<u8>().unwrap_or(1).min(3),
                "grid_group" => s.grid_group = b(v),
                "model_spin" => s.model_spin = b(v),
                "models" => s.models = b(v),
                "live_photos" => s.live_photos = b(v),
                "archives" => s.archives = b(v),
                "pdf_own" => s.pdf_own = b(v),
                "pdf_ocr" => s.pdf_ocr = b(v),
                "browse_docs" => s.browse_docs = b(v),
                "text_wrap" => s.text_wrap = b(v),
                "text_size" => s.text_size = v.parse().unwrap_or(1).min(3),
                "preview_handlers" => s.preview_handlers = b(v),
                "info_all" => s.info_all = b(v),
                "compare_sync" => s.compare_sync = b(v),
                "slide_secs" => s.slide_secs = v.parse::<f32>().unwrap_or(3.0).clamp(1.0, 60.0),
                "slide_full" => s.slide_full = b(v),
                "loupe" => s.loupe = b(v),
                "map_service" => s.map_service = v.parse().unwrap_or(0).min(2),
                "watch_folder" => s.watch_folder = b(v),
                "seek_preview" => s.seek_preview = b(v),
                "taskbar" => s.taskbar = b(v),
                "remember_tracks" => s.remember_tracks = b(v),
                "frame_dir" => s.frame_dir = v.parse().unwrap_or(0).min(2),
                "pip_corner" => s.pip_corner = v.parse().unwrap_or(0).min(3),
                "pip_size" => s.pip_size = v.parse().unwrap_or(1).min(2),
                "sleep_steps" => s.sleep_steps = v.parse().unwrap_or(0).min(2),
                "sleep_quit" => s.sleep_quit = b(v),
                "volume" => s.volume = v.parse().unwrap_or(100.0f64).clamp(0.0, 200.0),
                // 1.3.0 wrote "vol_max" with the old default 150: that one is left behind
                "audio_out" => s.audio_out = v.trim().to_string(),
                "volume_max" => s.vol_max = [100, 125, 150, 200].into_iter().find(|m| v.trim() == m.to_string()).unwrap_or(200),
                "muted" => s.muted = b(v),
                "single_instance" => s.single_instance = b(v),
                "fit_window" => old_fit = Some(b(v)),
                "start_size" => {
                    s.start_size = v.parse().unwrap_or(1).min(2);
                    start_seen = true;
                }
                "own_size" => {
                    if let Some((w, h)) = v.split_once('x') {
                        s.own_w = w.trim().parse().unwrap_or(1280).clamp(MIN_W, 7680);
                        s.own_h = h.trim().parse().unwrap_or(760).clamp(MIN_H, 4320);
                    }
                }
                "on_top" => s.on_top = b(v),
                "hide_after" => s.hide_after = v.parse().unwrap_or(1.5f32).clamp(0.5, 10.0),
                "wheel_video" => s.wheel_video = v.parse().unwrap_or(0).min(1),
                "click_video" => s.click_video = v.parse().unwrap_or(0).min(1),
                "dbl_click" => s.dbl_click = v.parse().unwrap_or(0).min(2),
                "middle_click" => s.middle_click = v.parse().unwrap_or(0).min(2),
                "side_buttons" => s.side_buttons = v.parse().unwrap_or(0).min(1),
                "keys_off" => s.keys_off = v.split(',').map(str::trim).filter(|x| crate::keys::index(x).is_some()).map(String::from).collect(),
                k if k.starts_with("key.") && crate::keys::index(&k[4..]).is_some() => {
                    let list: Vec<_> = v.split(',').filter_map(crate::keys::decode).take(2).collect();
                    s.keys.insert(k[4..].to_string(), list);
                }
                "sub_scale" => s.sub_scale = v.parse().unwrap_or(100u16).clamp(50, 250),
                "sub_pos" => s.sub_pos = v.parse().unwrap_or(100u8).min(100),
                "media_keys" => s.media_keys = b(v),
                "lyrics" => s.lyrics = b(v),
                "hdr_photos" => s.hdr_photos = b(v),
                "subfolders" => s.subfolders = b(v),
                "cull_next" => s.cull_next = b(v),
                "eq" => s.eq = v.parse().unwrap_or(0).min(crate::sound::OWN),
                "eq_bands" => {
                    for (at, x) in s.eq_bands.iter_mut().zip(v.split(',')) {
                        *at = x.trim().parse().unwrap_or(0i8).clamp(-12, 12);
                    }
                }
                "folders" => s.folders = v.split('|').filter(|p| !p.is_empty()).take(9).map(String::from).collect(),
                "rs_edge" => s.rs_edge = v.parse().unwrap_or(1920u32).clamp(16, 16384),
                "rs_kb" => s.rs_kb = v.parse().unwrap_or(0u32).min(100_000),
                "rs_format" => s.rs_format = v.parse().unwrap_or(0).min(2),
                "rs_meta" => s.rs_meta = b(v),
                "clip_gif" => s.clip_gif = b(v),
                "clip_w" => s.clip_w = [320, 480, 720].into_iter().find(|w| v == w.to_string()).unwrap_or(480),
                "maximized" => s.maximized = b(v),
                "update_mode" => s.update_mode = v.parse().unwrap_or(1).min(2),
                "update_checked" => s.update_checked = v.parse().unwrap_or(0),
                "window" => {
                    let n: Vec<i32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    if n.len() == 4 && n[2] > 200 && n[3] > 150 {
                        s.win = Some((n[0], n[1], n[2], n[3]));
                    }
                }
                _ => {}
            }
        }
        if !start_seen {
            if let Some(f) = old_fit {
                s.start_size = if f { 1 } else { 0 };
            }
        }
        s
    }

    /// Writes what this window changed since it last read or wrote the file; what another
    /// window wrote meanwhile stays.
    pub fn save(&self) {
        if test_run() {
            return;
        }
        let mine = self.to_text();
        let mut seen = SEEN.lock().unwrap();
        let _other_windows_wait = lock_files();
        let out = match (seen.as_deref(), std::fs::read_to_string(path())) {
            (Some(base), Ok(disk)) => merge_text(base, &mine, &disk),
            _ => mine.clone(),
        };
        // (not written, a full drive: still this window's change, the next save tries again)
        if write_atomic(&path(), out.as_bytes(), true) {
            *seen = Some(mine);
        }
    }

    fn to_text(&self) -> String {
        let o = |v: bool| if v { "1" } else { "0" };
        let mut t = String::from("# Gimbo Viewer\n");
        let mut kv = |k: &str, v: String| {
            t.push_str(k);
            t.push('=');
            t.push_str(&v);
            t.push('\n');
        };
        kv("lang", self.lang.to_string());
        kv("ui_size", self.ui_size.to_string());
        kv("background", self.background.to_string());
        kv("filmstrip", o(self.filmstrip).into());
        kv("info_panel", o(self.info_panel).into());
        kv("info_edge", o(self.info_edge).into());
        kv("upscale_small", o(self.upscale_small).into());
        kv("checkerboard", o(self.checkerboard).into());
        kv("color_manage", o(self.color_manage).into());
        kv("smooth", o(self.smooth).into());
        kv("wheel_navigates", o(self.wheel_navigates).into());
        kv("wrap_around", o(self.wrap_around).into());
        kv("confirm_delete", o(self.confirm_delete).into());
        kv(
            "sort",
            match self.sort {
                Sort::Name => "name",
                Sort::Date => "date",
                Sort::Size => "size",
            }
            .into(),
        );
        kv("hwdec", o(self.hwdec).into());
        kv("resume", o(self.resume).into());
        kv("history", o(self.history).into());
        kv("next_audio", o(self.next_audio).into());
        kv("next_video", o(self.next_video).into());
        kv("normalize", o(self.normalize).into());
        kv("seek_accel", o(self.seek_accel).into());
        kv("grid_size", self.grid_size.to_string());
        kv("grid_group", o(self.grid_group).into());
        kv("model_spin", o(self.model_spin).into());
        kv("models", o(self.models).into());
        kv("live_photos", o(self.live_photos).into());
        kv("archives", o(self.archives).into());
        kv("pdf_own", o(self.pdf_own).into());
        kv("pdf_ocr", o(self.pdf_ocr).into());
        kv("browse_docs", o(self.browse_docs).into());
        kv("text_wrap", o(self.text_wrap).into());
        kv("text_size", self.text_size.to_string());
        kv("preview_handlers", o(self.preview_handlers).into());
        kv("info_all", o(self.info_all).into());
        kv("compare_sync", o(self.compare_sync).into());
        kv("slide_secs", self.slide_secs.to_string());
        kv("slide_full", o(self.slide_full).into());
        kv("loupe", o(self.loupe).into());
        kv("map_service", self.map_service.to_string());
        kv("watch_folder", o(self.watch_folder).into());
        kv("seek_preview", o(self.seek_preview).into());
        kv("taskbar", o(self.taskbar).into());
        kv("remember_tracks", o(self.remember_tracks).into());
        kv("frame_dir", self.frame_dir.to_string());
        kv("pip_corner", self.pip_corner.to_string());
        kv("pip_size", self.pip_size.to_string());
        kv("sleep_steps", self.sleep_steps.to_string());
        kv("sleep_quit", o(self.sleep_quit).into());
        kv("volume", format!("{:.0}", self.volume));
        kv("volume_max", self.vol_max.to_string());
        kv("audio_out", self.audio_out.clone());
        kv("muted", o(self.muted).into());
        kv("single_instance", o(self.single_instance).into());
        kv("start_size", self.start_size.to_string());
        kv("own_size", format!("{}x{}", self.own_w, self.own_h));
        kv("on_top", o(self.on_top).into());
        kv("hide_after", format!("{:.1}", self.hide_after));
        kv("wheel_video", self.wheel_video.to_string());
        kv("click_video", self.click_video.to_string());
        kv("dbl_click", self.dbl_click.to_string());
        kv("middle_click", self.middle_click.to_string());
        kv("side_buttons", self.side_buttons.to_string());
        kv("keys_off", self.keys_off.iter().cloned().collect::<Vec<_>>().join(","));
        for (id, list) in &self.keys {
            kv(&format!("key.{id}"), list.iter().map(|k| crate::keys::encode(*k)).collect::<Vec<_>>().join(","));
        }
        kv("sub_scale", self.sub_scale.to_string());
        kv("sub_pos", self.sub_pos.to_string());
        kv("media_keys", o(self.media_keys).into());
        kv("lyrics", o(self.lyrics).into());
        kv("hdr_photos", o(self.hdr_photos).into());
        kv("subfolders", o(self.subfolders).into());
        kv("cull_next", o(self.cull_next).into());
        kv("eq", self.eq.to_string());
        kv("eq_bands", self.eq_bands.map(|v| v.to_string()).join(","));
        // ('|' cannot be in a Windows path)
        kv("folders", self.folders.join("|"));
        kv("rs_edge", self.rs_edge.to_string());
        kv("rs_kb", self.rs_kb.to_string());
        kv("rs_format", self.rs_format.to_string());
        kv("rs_meta", o(self.rs_meta).into());
        kv("clip_gif", o(self.clip_gif).into());
        kv("clip_w", self.clip_w.to_string());
        kv("maximized", o(self.maximized).into());
        kv("update_mode", self.update_mode.to_string());
        kv("update_checked", self.update_checked.to_string());
        if let Some((x, y, w, h)) = self.win {
            kv("window", format!("{x},{y},{w},{h}"));
        }
        t
    }
}

/// The settings as this window last read or wrote them.
static SEEN: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// `disk` with the keys that changed from `base` to `mine` (a key `mine` dropped is dropped).
fn merge_text(base: &str, mine: &str, disk: &str) -> String {
    let pairs = |t: &str| -> Vec<(String, String)> { t.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect() };
    let (base, mine, disk) = (pairs(base), pairs(mine), pairs(disk));
    let get = |l: &[(String, String)], k: &str| l.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.clone());
    let mut keys: Vec<String> = Vec::new();
    for (k, _) in mine.iter().chain(&disk).chain(&base) {
        if !keys.contains(k) {
            keys.push(k.clone());
        }
    }
    let mut t = String::from("# Gimbo Viewer\n");
    for k in keys {
        let mv = get(&mine, &k);
        // the switched-off keys are a list in one line: each of them counts by itself
        let v = if k == "keys_off" {
            let set = |l: &[(String, String)]| -> BTreeSet<String> { get(l, &k).unwrap_or_default().split(',').map(str::trim).filter(|x| !x.is_empty()).map(String::from).collect() };
            let (b, m, mut d) = (set(&base), set(&mine), set(&disk));
            d.retain(|x| m.contains(x) || !b.contains(x));
            d.extend(m.difference(&b).cloned());
            Some(d.into_iter().collect::<Vec<_>>().join(","))
        } else if get(&base, &k) != mv {
            mv
        } else {
            get(&disk, &k)
        };
        if let Some(v) = v {
            t.push_str(&format!("{k}={v}\n"));
        }
    }
    t
}

/// Writes next to the target and renames, so a crash never leaves half a file; the temporary
/// name is the process's own, so two windows never write into each other's. `synced` waits
/// until it is on the disk (when the program ends; in between that can take a slow disk
/// seconds). Whether it was written.
pub fn write_atomic(p: &Path, data: &[u8], synced: bool) -> bool {
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let tmp = p.with_extension(format!("{}.tmp", std::process::id()));
    let written = if synced { crate::util::write_synced(&tmp, data) } else { std::fs::write(&tmp, data) };
    if written.is_ok() && std::fs::rename(&tmp, p).is_ok() {
        return true;
    }
    let _ = std::fs::remove_file(&tmp);
    false
}

/// Held while a window reads, merges and writes the shared files: two windows closing at once
/// (all windows closed, signing out) would each merge with what was there before the other
/// wrote, and one window's changes would be lost. Not had within two seconds (a window hanging
/// while it saves), it is written all the same.
pub struct FilesLock(windows::Win32::Foundation::HANDLE);

pub fn lock_files() -> Option<FilesLock> {
    lock_files_within(2000)
}

fn lock_files_within(ms: u32) -> Option<FilesLock> {
    lock_named("Local\\GimboViewer-files", ms)
}

/// One window at a time (one thread, to be exact): None when another holds it longer than `ms`.
pub fn lock_named(name: &str, ms: u32) -> Option<FilesLock> {
    use windows::Win32::System::Threading::*;
    let name = crate::util::wide(name);
    unsafe {
        let h = CreateMutexW(None, false, windows::core::PCWSTR(name.as_ptr())).ok()?;
        let r = WaitForSingleObject(h, ms);
        if r == windows::Win32::Foundation::WAIT_OBJECT_0 || r == windows::Win32::Foundation::WAIT_ABANDONED {
            Some(FilesLock(h))
        } else {
            let _ = windows::Win32::Foundation::CloseHandle(h);
            None
        }
    }
}

impl Drop for FilesLock {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::System::Threading::ReleaseMutex(self.0);
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

// ---------------------------------------------------------------- recent files

#[derive(Clone, Debug)]
pub struct Recent {
    pub path: String,
    /// playback position in seconds (0 for images)
    pub pos: f64,
    pub duration: f64,
    /// chosen audio and subtitle track (0 = mpv decides, -1 = off)
    pub aid: i64,
    pub sid: i64,
    /// unix seconds
    pub when: u64,
}

const RECENT_MAX: usize = 30;
/// Films to go on with stay on the list beyond that: thirty pictures looked at would otherwise
/// push every one of them off.
const RESUME_MAX: usize = 60;

fn recent_path() -> PathBuf {
    util::config_dir().join("recent.txt")
}

pub fn load_recent() -> Vec<Recent> {
    if test_run() {
        // pictures of the start page: files from GIMBO_VIEWER_TEST_RECENT (separated by ;)
        let list = std::env::var("GIMBO_VIEWER_TEST_RECENT").unwrap_or_default();
        return list.split(';').filter(|p| !p.is_empty()).map(|p| Recent { path: p.to_string(), pos: 0.0, duration: 0.0, aid: 0, sid: 0, when: 0 }).collect();
    }
    let (list, _) = read_recent().unwrap_or_default();
    *RECENT_SEEN.lock().unwrap() = seen_of(&list);
    list
}

/// The list on the disk and when a window last cleared it (unix seconds, 0: never). None: it is
/// there but cannot be read just now (held by a backup or a virus scanner).
fn read_recent() -> Option<(Vec<Recent>, u64)> {
    recent_from(|| std::fs::read(recent_path()))
}

fn recent_from(read: impl Fn() -> std::io::Result<Vec<u8>>) -> Option<(Vec<Recent>, u64)> {
    for again in 0..4 {
        match read() {
            Ok(b) => return Some(parse_recent(&String::from_utf8_lossy(&b))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some((Vec::new(), 0)),
            Err(_) if again < 3 => std::thread::sleep(std::time::Duration::from_millis(15)),
            Err(_) => {}
        }
    }
    None
}

fn parse_recent(text: &str) -> (Vec<Recent>, u64) {
    let cleared = text.lines().find_map(|l| l.strip_prefix("#cleared\t")).and_then(|t| t.trim().parse().ok()).unwrap_or(0);
    let list = text
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            // when, pos, duration[, aid, sid], path (the path is last: it may hold anything but a tab)
            let f: Vec<&str> = l.split('\t').collect();
            let (aid, sid, path) = match f.len() {
                4 => (0, 0, f[3]),
                6 => (f[3].parse().unwrap_or(0), f[4].parse().unwrap_or(0), f[5]),
                _ => return None,
            };
            Some(Recent { path: path.to_string(), pos: f[1].parse().ok()?, duration: f[2].parse().ok()?, aid, sid, when: f[0].parse().ok()? })
        })
        .take(RESUME_MAX)
        .collect();
    (list, cleared)
}

/// The entries (path, when) this window last read from or wrote to the disk: whatever else is
/// there, another window put there since.
static RECENT_SEEN: std::sync::Mutex<Vec<(String, u64)>> = std::sync::Mutex::new(Vec::new());

fn seen_of(list: &[Recent]) -> Vec<(String, u64)> {
    list.iter().map(|r| (r.path.clone(), r.when)).collect()
}

/// Paths this window took off the list, and when: another window's entry from before stays off
/// too, one played there later comes back.
static FORGOTTEN: std::sync::Mutex<Vec<(String, u64)>> = std::sync::Mutex::new(Vec::new());

/// When this window cleared the list, until that is written (a failed write must not bring the
/// old entries back with the next save).
static CLEARED_HERE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Takes an entry off the list for good (for this window's next save).
pub fn forget_recent(list: &mut Vec<Recent>, i: usize) {
    if i < list.len() {
        FORGOTTEN.lock().unwrap().push((list.remove(i).path, unix_now()));
    }
}

/// This window's list, with what another window added or played since it last looked: the
/// entries on the disk this window has not seen. Entries opened before another window cleared
/// the list (`cleared`) go.
fn merge_recent(mine: &[Recent], disk: &[Recent], cleared: u64, seen: &[(String, u64)], forgotten: &[(String, u64)]) -> Vec<Recent> {
    // (what was on the disk at the last look and is not now, another window took off the list)
    let taken = |r: &Recent| seen.iter().any(|(p, w)| *w == r.when && p.eq_ignore_ascii_case(&r.path)) && !disk.iter().any(|d| d.path.eq_ignore_ascii_case(&r.path));
    let mut out: Vec<Recent> = mine.iter().filter(|r| r.when > cleared && !taken(r)).cloned().collect();
    let new = |d: &&Recent| !seen.iter().any(|(p, w)| *w == d.when && p.eq_ignore_ascii_case(&d.path));
    let gone = |d: &&Recent| forgotten.iter().any(|(f, at)| d.when <= *at && f.eq_ignore_ascii_case(&d.path));
    // (an entry on disk from before a clearing here stays out too: the clearing may not have been
    // written, a file held by a backup)
    for d in disk.iter().filter(new).filter(|d| !gone(d) && d.when > cleared) {
        match out.iter_mut().find(|r| r.path.eq_ignore_ascii_case(&d.path)) {
            Some(r) if r.when >= d.when => {}
            Some(r) => *r = d.clone(),
            None => out.push(d.clone()),
        }
    }
    out.sort_by_key(|r| std::cmp::Reverse(r.when));
    trim_recent(&mut out);
    out
}

/// Saves the list; `all` (clearing it) writes it as it is. Otherwise it is merged with what
/// other windows wrote and becomes that: what they added is now seen here, and a second save
/// must not drop it as "already seen, not in this list".
pub fn save_recent(mine: &mut Vec<Recent>, all: bool) {
    save_recent_with(mine, all);
}

/// Counts the saves begun: one in the background that a newer one has overtaken writes nothing.
static SAVES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The same while the program goes on (every minute during a film), in the background: waiting
/// for a slow disk (or another window saving) would hold up the picture. This window's list stays
/// as it is until it asks for what other windows added (`take_saved`).
pub fn save_recent_quick(mine: &[Recent]) {
    use std::sync::atomic::Ordering::SeqCst;
    if test_run() {
        return;
    }
    let mine = mine.to_vec();
    let turn = SAVES.fetch_add(1, SeqCst) + 1;
    std::thread::spawn(move || {
        let Some(_other_windows_wait) = lock_files() else { return };
        let mut seen = RECENT_SEEN.lock().unwrap();
        // (this list is older than what was saved meanwhile)
        if SAVES.load(SeqCst) != turn {
            return;
        }
        if let Some((list, cleared, true)) = write_recent(&mine, false, &mut seen) {
            *seen = seen_behind(&list, &mine, &seen);
            *SAVED.lock().unwrap() = Some((turn, list, cleared));
        }
    });
}

/// What the last save in the background wrote: its number, the merged list, when it was cleared.
static SAVED: std::sync::Mutex<Option<(u64, Vec<Recent>, u64)>> = std::sync::Mutex::new(None);

/// The window's list gets what that save found of other windows: places in films they went on
/// with, entries they removed. Never waits.
pub fn take_saved(mine: &mut Vec<Recent>) {
    let Some((turn, list, cleared)) = SAVED.lock().unwrap().take() else { return };
    // (one begun since brings its own; it may hold the lock while it writes)
    if SAVES.load(std::sync::atomic::Ordering::SeqCst) != turn {
        return;
    }
    let Ok(mut seen) = RECENT_SEEN.try_lock() else { return };
    *mine = merge_recent(mine, &list, cleared, &seen, &FORGOTTEN.lock().unwrap());
    *seen = seen_of(&list);
}

/// What counts as seen after a save the window's own list (`mine`) knows nothing of: the entries
/// of others in `list` stay new to it, and those it has that others removed stay known, or they
/// would come back with its next save.
fn seen_behind(list: &[Recent], mine: &[Recent], seen: &[(String, u64)]) -> Vec<(String, u64)> {
    let was = |r: &Recent| seen.iter().any(|(p, w)| *w == r.when && p.eq_ignore_ascii_case(&r.path));
    let written = |r: &Recent| list.iter().any(|d| d.when == r.when && d.path.eq_ignore_ascii_case(&r.path));
    mine.iter().filter(|r| written(r) || was(r)).map(|r| (r.path.clone(), r.when)).collect()
}

fn save_recent_with(mine: &mut Vec<Recent>, all: bool) {
    if test_run() {
        return;
    }
    SAVES.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let _other_windows_wait = lock_files();
    let mut seen = RECENT_SEEN.lock().unwrap();
    // what this window has seen is what is on the disk: not written (a full drive, the file held
    // by a backup), the old entries there stay unseen-for-new and the next save tries again
    if let Some((list, _, written)) = write_recent(mine, all, &mut seen) {
        if written {
            *seen = seen_of(&list);
        }
        *mine = list;
    }
}

/// Merges `mine` with the list on the disk and writes it: the merged list, when it was last
/// cleared and whether it was written. None: the one on the disk could not be read.
fn write_recent(mine: &[Recent], all: bool, seen: &mut Vec<(String, u64)>) -> Option<(Vec<Recent>, u64, bool)> {
    use std::sync::atomic::Ordering::Relaxed;
    let (mut list, cleared) = if all {
        // the other windows drop what they had from before
        let now = unix_now();
        CLEARED_HERE.store(now, Relaxed);
        (mine.to_vec(), now)
    } else {
        // never written over a list that could not be read: the other windows would take what is
        // missing in it for removed. The next save tries again
        let (disk, cleared) = read_recent()?;
        // (no file at all, deleted by hand: nobody removed the entries one by one)
        if disk.is_empty() && !recent_path().exists() {
            seen.clear();
        }
        let now = unix_now();
        let cleared = past(cleared, now).max(past(CLEARED_HERE.load(Relaxed), now));
        (merge_recent(mine, &disk, cleared, seen, &FORGOTTEN.lock().unwrap()), cleared)
    };
    trim_recent(&mut list);
    let mut t = String::new();
    if cleared > 0 {
        t.push_str(&format!("#cleared\t{cleared}\n"));
    }
    for r in &list {
        t.push_str(&format!("{}\t{:.1}\t{:.1}\t{}\t{}\t{}\n", r.when, r.pos, r.duration, r.aid, r.sid, r.path));
    }
    // always on the disk before it replaces the old one: a power cut right after must not leave
    // the history empty
    let written = write_atomic(&recent_path(), t.as_bytes(), true);
    Some((list, cleared, written))
}

/// A time noted while the clock was wrong (well in the future) counts as none: until it comes, no
/// new entry would stay in the history and no update would be looked for.
pub fn past(at: u64, now: u64) -> u64 {
    if at > now + 300 { 0 } else { at }
}

pub fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// The newest entries, and of the older ones those with a place to go on from.
fn trim_recent(list: &mut Vec<Recent>) {
    let mut i = 0;
    list.retain(|r| {
        i += 1;
        i <= RECENT_MAX || place_of(r).is_some()
    });
    list.truncate(RESUME_MAX);
}

/// Moves `path` to the front, with its position.
pub fn touch_recent(list: &mut Vec<Recent>, path: &str, pos: f64, duration: f64) {
    touch_recent_tracks(list, path, pos, duration, (0, 0));
}

/// Like `touch_recent`, with the audio and subtitle track that were chosen.
pub fn touch_recent_tracks(list: &mut Vec<Recent>, path: &str, pos: f64, duration: f64, tracks: (i64, i64)) {
    list.retain(|r| !r.path.eq_ignore_ascii_case(path));
    list.insert(0, Recent { path: path.to_string(), pos, duration, aid: tracks.0, sid: tracks.1, when: unix_now() });
    trim_recent(list);
}

/// The audio and subtitle track chosen last time (0 = let mpv decide).
pub fn tracks_for(list: &[Recent], path: &str) -> (i64, i64) {
    list.iter().find(|r| r.path.eq_ignore_ascii_case(path)).map(|r| (r.aid, r.sid)).unwrap_or((0, 0))
}

pub fn resume_pos(list: &[Recent], path: &str) -> Option<f64> {
    place_of(list.iter().find(|r| r.path.eq_ignore_ascii_case(path))?)
}

fn place_of(r: &Recent) -> Option<f64> {
    // not at the very start, not in the last 3 % / 10 s (then it was finished)
    let end_gap = (r.duration * 0.03).max(10.0);
    (r.pos > 5.0 && (r.duration <= 0.0 || r.pos < r.duration - end_gap)).then_some(r.pos)
}

#[cfg(test)]
mod tests {
    use super::Settings;

    #[test]
    fn pictures_do_not_push_a_film_off_the_list() {
        let mut l = Vec::new();
        super::touch_recent(&mut l, "film.mkv", 2400.0, 7200.0);
        super::touch_recent(&mut l, "zu-ende.mkv", 7190.0, 7200.0);
        for i in 0..80 {
            super::touch_recent(&mut l, &format!("{i}.jpg"), 0.0, 0.0);
        }
        assert_eq!(super::resume_pos(&l, "film.mkv"), Some(2400.0));
        // pictures and films watched to the end go as before
        assert_eq!(l.len(), super::RECENT_MAX + 1);
        for i in 0..80 {
            super::touch_recent(&mut l, &format!("{i}.mkv"), 100.0, 7200.0);
        }
        assert_eq!(l.len(), super::RESUME_MAX);
        assert_eq!(l[0].path, "79.mkv");
    }

    #[test]
    fn failed_write_says_so() {
        let d = crate::util::test_dir("gimbo-write-atomic");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("settings.ini");
        assert!(super::write_atomic(&p, b"a=1", true));
        assert!(super::write_atomic(&p, b"a=2", false));
        assert_eq!(std::fs::read(&p).unwrap(), b"a=2");
        // a folder where the file should be: not written, and no temporary file stays behind
        let blocked = d.join("blocked.ini");
        std::fs::create_dir_all(blocked.join("x")).unwrap();
        assert!(!super::write_atomic(&blocked, b"a=3", true));
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2);
        // the lock is had (and given back) by one window after the other
        drop(super::lock_files().unwrap());
        assert!(super::lock_files().is_some());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn two_windows_keep_each_others_changes() {
        // this window turned the filmstrip off; another one meanwhile changed the language
        let base = "# Gimbo Viewer\nlang=0\nfilmstrip=1\nkey.rotate=51\n";
        let mine = "# Gimbo Viewer\nlang=0\nfilmstrip=0\n";
        let disk = "# Gimbo Viewer\nlang=2\nfilmstrip=1\nkey.rotate=51\nkey.flip=46\n";
        let out = super::merge_text(base, mine, disk);
        assert_eq!(out, "# Gimbo Viewer\nlang=2\nfilmstrip=0\nkey.flip=46\n");
    }

    #[test]
    fn a_save_in_the_background_hides_nothing_from_the_next_one() {
        let r = |p: &str, when: u64| super::Recent { path: p.into(), pos: 0.0, duration: 0.0, aid: 0, sid: 0, when };
        let names = |l: &[super::Recent]| l.iter().map(|r| r.path.clone()).collect::<Vec<_>>();
        // this window knows a and b; another one added c and took b off the list
        let mine = [r("a", 300), r("b", 100)];
        let seen = super::seen_of(&[r("a", 200), r("b", 100)]);
        let disk = [r("c", 250), r("a", 200)];
        let list = super::merge_recent(&mine, &disk, 0, &seen, &[]);
        assert_eq!(names(&list), ["a", "c"]);
        // the window's own list is still the old one when it saves in full
        let seen = super::seen_behind(&list, &mine, &seen);
        let next = super::merge_recent(&mine, &list, 0, &seen, &[]);
        assert_eq!(names(&next), ["a", "c"]);
        // or it takes over what the save found: a film another window went on with, further on
        let mut far = r("a", 400);
        far.pos = 3000.0;
        let list = [far, r("c", 250)];
        let taken = super::merge_recent(&[r("neu", 500), r("a", 300)], &list, 0, &super::seen_of(&[r("a", 300)]), &[]);
        assert_eq!(names(&taken), ["neu", "a", "c"]);
        assert_eq!(super::resume_pos(&taken, "a"), Some(3000.0));
        // and with that as seen the entry that is new here is not taken for a removed one
        let next = super::merge_recent(&taken, &list, 0, &super::seen_of(&list), &[]);
        assert_eq!(names(&next), ["neu", "a", "c"]);
    }

    #[test]
    fn a_key_given_twice_belongs_to_one_action() {
        use crate::keys::{decode, index, keys_of, owner};
        let q = decode("51").unwrap();
        let load = |t: &str| {
            let mut s = Settings::parse(t);
            crate::keys::one_action_each(&mut s);
            s
        };
        // two windows gave Q away, each to another action: the second has its own key back
        let twice = "key.rotate=51\nkey.flip=51\n";
        let s = load(twice);
        let (rotate, flip) = (index("rotate").unwrap(), index("flip").unwrap());
        assert_eq!(owner(&s, q), Some(rotate));
        assert_eq!(keys_of(&s, flip), [decode("48").unwrap()]);
        // an own key counts more than another action's default
        let s = load("key.flip=52\n");
        assert_eq!(owner(&s, decode("52").unwrap()), Some(flip));
        // a switched-off action does not hold the key of one that is on
        let s = load("key.rotate=51\nkey.flip=51\nkeys_off=rotate\n");
        assert_eq!(owner(&s, q), Some(flip));
        // no key on purpose stays so, and nothing given stays nothing
        let s = load("key.flip=\n");
        assert!(keys_of(&s, flip).is_empty());
        assert!(load("").keys.is_empty());
        // the next save writes it down
        let out = super::merge_text(&Settings::parse(twice).to_text(), &load(twice).to_text(), twice);
        assert!(out.contains("key.rotate=51\n") && out.contains("key.flip=48\n"), "{out}");
    }

    #[test]
    fn recent_lists_of_two_windows_meet() {
        let r = |p: &str, when: u64, pos: f64| super::Recent { path: p.into(), pos, duration: 100.0, aid: 0, sid: 0, when };
        // this window read b (90) and old (50); another window played b to 40 s at 150 and added c
        let mine = vec![r("a", 120, 10.0), r("b", 90, 5.0)];
        let seen = super::seen_of(&[r("b", 90, 5.0), r("old", 50, 0.0)]);
        let disk = vec![r("c", 160, 0.0), r("b", 150, 40.0), r("old", 50, 0.0)];
        let out = super::merge_recent(&mine, &disk, 0, &seen, &[]);
        let got: Vec<(&str, f64)> = out.iter().map(|x| (x.path.as_str(), x.pos)).collect();
        assert_eq!(got, vec![("c", 0.0), ("b", 40.0), ("a", 10.0)]);
        // b taken off the list here (at 200) stays off: the other window's entry is older
        let out = super::merge_recent(&mine[..1], &disk, 0, &seen, &[("B".into(), 200)]);
        assert_eq!(out.iter().map(|x| x.path.as_str()).collect::<Vec<_>>(), vec!["c", "a"]);
        // taken off at 100, then played to 40 s in the other window at 150: it is back
        let out = super::merge_recent(&mine[..1], &disk, 0, &seen, &[("B".into(), 100)]);
        assert_eq!(out.iter().map(|x| (x.path.as_str(), x.pos)).collect::<Vec<_>>(), vec![("c", 0.0), ("b", 40.0), ("a", 10.0)]);
    }

    #[test]
    fn a_second_save_keeps_the_other_windows_entries() {
        let r = |p: &str, when: u64| super::Recent { path: p.into(), pos: 30.0, duration: 100.0, aid: 0, sid: 0, when };
        // another window wrote b; this window saves twice (an entry removed, then closing)
        let disk = vec![r("b", 200), r("a", 100)];
        let first = super::merge_recent(&[r("a", 100)], &disk, 0, &super::seen_of(&[r("a", 100)]), &[]);
        let seen = super::seen_of(&first);
        // the merged list is this window's list now: b stays
        let second = super::merge_recent(&first, &first, 0, &seen, &[]);
        assert!(second.iter().any(|e| e.path == "b"));
        // (kept as it was, b would be seen but missing: gone on the second save)
        let lost = super::merge_recent(&[r("a", 100)], &first, 0, &seen, &[]);
        assert!(!lost.iter().any(|e| e.path == "b"));
    }

    #[test]
    fn an_older_entry_of_another_window_is_kept() {
        let r = |p: &str, when: u64| super::Recent { path: p.into(), pos: 30.0, duration: 100.0, aid: 0, sid: 0, when };
        // another window opened x at 100 and wrote it at 300; this window last saved at 200
        // (without x): x is new to it, though older than its last look
        let seen = super::seen_of(&[r("a", 150)]);
        let out = super::merge_recent(&[r("a", 150)], &[r("x", 100), r("a", 150)], 0, &seen, &[]);
        assert!(out.iter().any(|e| e.path == "x" && e.pos == 30.0));
    }

    #[test]
    fn what_another_window_removed_stays_removed() {
        let r = |p: &str, when: u64| super::Recent { path: p.into(), pos: 0.0, duration: 0.0, aid: 0, sid: 0, when };
        let mine = [r("neu", 300), r("weg", 100), r("da", 90)];
        let seen = super::seen_of(&[r("weg", 100), r("da", 90)]);
        let names = |v: Vec<super::Recent>| v.into_iter().map(|e| e.path).collect::<Vec<_>>();
        assert_eq!(names(super::merge_recent(&mine, &[r("da", 90)], 0, &seen, &[])), ["neu", "da"]);
        // opened here again since: it is back
        let again = [r("weg", 400), r("da", 90)];
        assert_eq!(names(super::merge_recent(&again, &[r("da", 90)], 0, &seen, &[])), ["weg", "da"]);
        // the last one removed there: an empty list is one as well
        assert_eq!(names(super::merge_recent(&mine[1..2], &[], 0, &seen, &[])), Vec::<String>::new());
        // no file at all (the save forgets what it had seen): nothing is lost
        assert_eq!(super::merge_recent(&mine, &[], 0, &[], &[]).len(), 3);
    }
    #[test]
    fn a_list_that_cannot_be_read_is_not_an_empty_one() {
        use std::io::{Error, ErrorKind};
        assert!(super::recent_from(|| Err(Error::from(ErrorKind::PermissionDenied))).is_none());
        assert_eq!(super::recent_from(|| Err(Error::from(ErrorKind::NotFound))).unwrap().0.len(), 0);
        // held for a moment only, and a damaged letter in it
        let n = std::cell::Cell::new(0);
        let read = || {
            n.set(n.get() + 1);
            if n.get() < 3 { Err(Error::from(ErrorKind::PermissionDenied)) } else { Ok(b"600\t1.0\t2.0\t0\t0\tC:\\\xff.mp4\n".to_vec()) }
        };
        assert_eq!(super::recent_from(read).unwrap().0.len(), 1);
    }
    #[test]
    fn a_time_in_the_future_counts_as_none() {
        assert_eq!(super::past(5_000, 1_000), 0);
        assert_eq!(super::past(1_100, 1_000), 1_100);
        assert_eq!(super::past(900, 1_000), 900);
    }
    #[test]
    fn cleared_list_stays_clear() {
        let r = |p: &str, when: u64| super::Recent { path: p.into(), pos: 0.0, duration: 0.0, aid: 0, sid: 0, when };
        // another window cleared at 500: what this one opened before goes, what after stays
        let out = super::merge_recent(&[r("vorher", 400), r("danach", 600)], &[], 500, &[], &[]);
        assert_eq!(out.iter().map(|x| x.path.as_str()).collect::<Vec<_>>(), vec!["danach"]);
        // cleared here at 500, but not written: a film another window played at 100 stays out
        let out = super::merge_recent(&[r("neu", 600)], &[r("film", 100)], 500, &[], &[]);
        assert_eq!(out.iter().map(|x| x.path.as_str()).collect::<Vec<_>>(), vec!["neu"]);
        let (list, cleared) = super::parse_recent("#cleared\t500\n600\t1.0\t2.0\t0\t0\tC:\\a.mp4\n");
        assert_eq!((list.len(), cleared), (1, 500));
    }

    #[test]
    fn old_fit_window_becomes_start_size() {
        assert_eq!(Settings::parse("fit_window=0\n").start_size, 0);
        assert_eq!(Settings::parse("fit_window=1\n").start_size, 1);
        // the new key wins, wherever it stands
        assert_eq!(Settings::parse("start_size=2\nfit_window=1\n").start_size, 2);
    }

    #[test]
    fn keys_switched_off_in_two_windows_stay_off() {
        let off = |t: &str| super::merge_text("keys_off=alt\n", t, "keys_off=alt,delete\n").lines().find_map(|l| l.strip_prefix("keys_off=").map(String::from));
        // the other window switched off delete, this one full screen
        assert_eq!(off("keys_off=alt,fullscreen\n").as_deref(), Some("alt,delete,fullscreen"));
        // switched on again here: off the list, the other window's stays
        assert_eq!(off("keys_off=\n").as_deref(), Some("delete"));
    }

    #[test]
    fn interface_size_is_kept() {
        assert_eq!(Settings::parse("lang=1\n").ui_size, 0);
        for p in super::UI_SIZES {
            let s = Settings { ui_size: p, ..Settings::default() };
            assert_eq!(Settings::parse(&s.to_text()).ui_size, p);
        }
        // a size the settings do not offer (typed into the file) could make it unusable
        assert_eq!(Settings::parse("ui_size=900\n").ui_size, 0);
    }

    #[test]
    fn keys_are_kept() {
        let mut s = Settings::default();
        s.keys.insert("rotate".into(), vec![crate::keys::decode("51").unwrap()]);
        s.keys.insert("flip".into(), vec![]);
        s.keys_off.insert("mute".into());
        let back = Settings::parse(&s.to_text());
        assert_eq!(back.keys, s.keys);
        assert_eq!(back.keys_off, s.keys_off);
        // unknown actions are dropped
        assert!(Settings::parse("key.gibtsnicht=51\nkeys_off=gibtsnicht\n").keys.is_empty());
    }

    #[test]
    fn own_size_is_kept_sane() {
        let s = Settings::parse("own_size=1600x900\n");
        assert_eq!((s.own_w, s.own_h), (1600, 900));
        let s = Settings::parse("own_size=10x99999\n");
        assert_eq!((s.own_w, s.own_h), (super::MIN_W, 4320));
        let s = Settings::parse("own_size=kaputt\n");
        assert_eq!((s.own_w, s.own_h), (1280, 760));
    }
}
