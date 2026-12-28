//! The viewer: what is open, the folder around it, the decoded pictures, the player, the view
//! (zoom, pan, turn) and everything the keyboard and mouse do.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap1, ID2D1SvgDocument};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::Matrix3x2;

use crate::decode::{self, Job, Meta, Outcome, Pool};
use crate::gfx::{self, Gfx, Rect};
use crate::media::{self, Entry, Kind};
use crate::mpv::{self, Event, Mpv, Val};
use crate::settings::{self, Recent, Settings};
use crate::thumbs::{ThumbResult, Thumbs};
use crate::util::{self, tx};
use crate::win;

pub const WM_DECODED: u32 = WM_APP + 1;
pub const WM_MPV: u32 = WM_APP + 2;
pub const WM_THUMB: u32 = WM_APP + 3;
pub const WM_LISTED: u32 = WM_APP + 4;
pub const WM_MPV_READY: u32 = WM_APP + 5;
pub const WM_FRAME: u32 = WM_APP + 6;
pub const WM_GPU: u32 = WM_APP + 7;
pub const WM_UPDATE: u32 = WM_APP + 8;
pub const WM_SEEKPREV: u32 = WM_APP + 9;
/// details or a checksum for the info panel are ready
pub const WM_DETAILS: u32 = WM_APP + 10;
/// a PDF page is rendered
pub const WM_PDF: u32 = WM_APP + 11;
/// an archive is unpacked
pub const WM_ARCHIVE: u32 = WM_APP + 12;
/// a 3D model is read
pub const WM_MODEL: u32 = WM_APP + 13;
/// the search for equal files is done
pub const WM_DUPES: u32 = WM_APP + 14;
/// the text of a picture was read (Windows' text recognition)
pub const WM_OCR: u32 = WM_APP + 15;
/// a file read in the background is there (text, SVG, the info panel's file rows)
pub const WM_READ: u32 = WM_APP + 16;
/// the mouse was taken away mid-drag (Alt+Tab, Windows key, a dialog)
pub const WM_LOST: u32 = WM_APP + 17;

/// What a background read brought.
pub enum Read {
    Text(Option<crate::docs::TextDoc>),
    Svg(Option<Vec<u8>>),
    Rows(Vec<(String, String)>),
    /// the turn was written into the file (true: the JPEG way, without loss)
    Turned(Result<bool, String>),
    /// a picture (or, `true`, a video's still) ready for the clipboard, with its request number
    Copied(Option<Vec<u8>>, bool, u64),
    /// "Save as" wrote to this file (or why not)
    SavedAs(PathBuf, Result<(), String>),
    /// a font file was read once (from then on Windows has it at hand)
    FontRead(bool),
    /// a file or folder on the network was reached (the NAS is awake): its full path, or none
    /// when it did not answer
    Reached(Option<PathBuf>),
    /// what a disc image holds: a film (true), files (false), or unreadable (none)
    Disc(Option<bool>, u64),
    /// whether Windows took the picture as desktop background
    Wallpaper(bool),
    /// files were moved, renamed or deleted (true: the end of sorting out)
    /// what was done, whether it ends the sorting out, and the files that are back
    Filed(Vec<crate::filing::Done>, bool, Vec<media::Entry>),
    /// marked files that seem to be others, as they are now
    Marked(Vec<media::Entry>),
    /// deleted at that time, but not in the recycle bin
    NoBin(u64),
    /// how large the smaller copy would be (none: it cannot be made)
    Tried(crate::edit::Shrink, Option<(u32, u32, u64)>),
    /// smaller copies: their folder, those made, those that failed and why
    Shrunk(PathBuf, Vec<(PathBuf, (u32, u32, u64))>, Vec<(PathBuf, String)>),
    /// whether everything went to the printer
    /// nothing: cancelled in the printer's own dialog
    Printed(Option<bool>),
    /// the song's text from the file beside it
    Lyrics(Option<crate::lyrics::Lyrics>),
    /// what the picture has for a screen with HDR
    Hdr(Option<(crate::hdr::More, crate::hdr::Screen)>),
    /// whether the screen's brightness is another one now
    Screen(bool),
    /// a piece of a film or song was saved (its file, or why not)
    Clipped(Result<PathBuf, String>),
    /// a free name for "Save as", next to the picture
    SaveName(PathBuf),
    /// a read given up because another file was shown meanwhile (nothing to say)
    Stale,
}

pub const TIMER_TICK: usize = 1;
pub const TIMER_CLICK: usize = 2;
pub const TIMER_SLEEP: usize = 3;
pub const TIMER_SLIDE: usize = 4;
pub const TIMER_TIP: usize = 5;
pub const TIMER_LISTING: usize = 6;
/// the graphics device could not be made again: another try
pub const TIMER_GFX: usize = 7;
/// an archive is shown: marked as used every minute
pub const TIMER_ARCHIVE: usize = 8;
/// started with a video: the graphics card at the latest now
pub const TIMER_GPU: usize = 9;
/// the next picture of an animation, where the main loop does not see to it (a window being
/// moved, a dialog)
pub const TIMER_NEXT: usize = 10;

/// mpv audio filter for "Lautstärke angleichen": evens out quiet and loud passages as it plays
pub const NORMALIZE: &str = "lavfi=[dynaudnorm=f=250:g=15:p=0.9]";

/// Gain above 100 % in dB, on mpv's own curve (cubic), so 150 % is as loud as mpv would make it.
pub fn boost_db(v: f64) -> f64 {
    if v > 100.0 { 60.0 * (v / 100.0).log10() } else { 0.0 }
}

use crate::thumbs::COVER_PX;

/// The first four characters of a date tag ("2019-05-01" → "2019"); by characters, as a byte
/// cut through "Été 2019" or "１９９８" would end the program.
pub fn year4(s: &str) -> String {
    s.chars().take(4).collect()
}

/// Speaker layouts FFmpeg knows by the same name as mpv.
const LAYOUTS: &[&str] = &[
    "mono", "stereo", "2.1", "3.0", "3.0(back)", "4.0", "quad", "quad(side)", "3.1", "5.0", "5.0(side)", "4.1", "5.1",
    "5.1(side)", "6.0", "6.0(front)", "hexagonal", "6.1", "6.1(back)", "6.1(front)", "7.0", "7.0(front)", "7.1",
    "7.1(wide)", "7.1(wide-side)",
];

/// The speakers of the default sound device, as FFmpeg names them. mpv cannot tell: in shared mode
/// Windows takes any layout (5.1 into a stereo device) and mixes it down itself. Asks Windows for
/// the mix format on a short thread of its own, so the window thread's COM stays as it is.
pub fn speaker_layout() -> Option<&'static str> {
    use windows::Win32::Media::Audio::{IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator, WAVEFORMATEXTENSIBLE, eConsole, eRender};
    use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize};
    let (channels, mask) = std::thread::spawn(|| unsafe {
        let init = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let r = (|| -> windows::core::Result<(u16, u32)> {
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let client: IAudioClient = en.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
            let f = client.GetMixFormat()?;
            let ch = (*f).nChannels;
            // WAVE_FORMAT_EXTENSIBLE carries the speaker positions
            let mask = if (*f).wFormatTag == 0xFFFE && (*f).cbSize >= 22 { (*(f as *const WAVEFORMATEXTENSIBLE)).dwChannelMask } else { 0 };
            CoTaskMemFree(Some(f as *const _));
            Ok((ch, mask))
        })();
        if init {
            CoUninitialize();
        }
        r.ok()
    })
    .join()
    .ok()
    .flatten()?;
    Some(match (mask, channels) {
        (0x4, _) | (_, 1) => "mono",
        (0x3, _) => "stereo",
        (0x33, _) => "quad",
        (0x3F, _) => "5.1",
        (0x60F, _) => "5.1(side)",
        (0x63F, _) => "7.1",
        (0xFF, _) => "7.1(wide)",
        (_, 2) => "stereo",
        (_, 4) => "quad",
        (_, 6) => "5.1",
        (_, 8) => "7.1",
        _ => return None,
    })
}

/// What the sound card gets (from mpv's audio-out-params): layout and sample rate, if FFmpeg knows the layout.
pub fn out_format(channels: &str, rate: i64) -> Option<(String, i64)> {
    (rate > 0 && LAYOUTS.contains(&channels)).then(|| (channels.to_string(), rate))
}

/// The audio filters. Above 100 % we amplify ourselves instead of mpv: mpv hands samples over
/// full scale to Windows, whose limiter pulls them back down, so it hardly got louder.
/// mpv runs its own filters before it mixes down to the speakers, so the boost mixes down first
/// (5.1 summed into stereo after the limit went over full scale again). Then a look-ahead
/// limiter keeps every peak at 0.95: clean (a soft clipper distorted a loud tone by 30 %).
pub fn af_chain(eq: Option<[i8; 10]>, normalize: bool, volume: f64, out: Option<&(String, i64)>) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(g) = eq {
        parts.push(crate::sound::filter(&g));
    }
    if normalize {
        parts.push(NORMALIZE.into());
    }
    if volume > 100.0 {
        let fmt = out.map(|(l, r)| format!("aformat=sample_rates={r}:channel_layouts={l},")).unwrap_or_default();
        parts.push(format!("@boost:lavfi=[{fmt}volume={:.2}dB,alimiter=limit=0.95:attack=2:release=40:level=0:asc=1]", boost_db(volume)));
    }
    parts.join(",")
}

/// Held back while a folder is being read (see `App::later`).
enum Later {
    Archive(crate::archive::Done),
    Next(PathBuf),
    Reload(PathBuf),
    Relist(PathBuf),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Start,
    Picture,
    Svg,
    Player,
    /// text, font or a Windows preview
    Doc,
    Failed,
}

/// What the document mode shows.
pub enum Doc {
    Text(crate::docs::TextDoc),
    Font(crate::docs::FontDoc),
    Preview(crate::docs::Preview),
    Pdf(PdfView),
    /// waiting for something (an archive being unpacked)
    Busy(String),
    Model(ModelView),
}

/// A 3D model on screen and how it is looked at.
pub struct ModelView {
    pub mesh: crate::model::Mesh,
    pub gpu: Option<crate::model::Gpu>,
    pub failed: bool,
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub pan: (f32, f32),
    pub spun: f64,
}

/// The overview: all files of the list as tiles.
pub struct Grid {
    pub scroll: f32,
    pub max: f32,
    /// list index of the chosen tile
    pub sel: usize,
    /// scroll the chosen tile into view at the next frame
    pub reveal: bool,
    /// equal files, when searched for
    pub dupes: Option<crate::dupes::Found>,
    /// size and time of each file when that search began: one that is another now (saved again, or
    /// deleted and a new one of its name) equals none, also when it happened during the search
    pub searched: HashMap<PathBuf, (u64, u64)>,
    pub scanning: bool,
    /// the order and columns of the last frame (for the arrow keys)
    pub order: Vec<usize>,
    /// column and row of each place in `order` (groups start new rows)
    pub cells: Vec<(usize, usize)>,
    pub cols: usize,
    pub rows_visible: usize,
    /// the month groups of the last frame, with the list's fingerprint they were made from
    pub months: Option<(u64, Vec<(String, String, Vec<usize>)>)>,
    /// what stands at the top, to stay there when the window or the tiles get another size
    pub place: Place,
    /// the chosen tile was in view in the last frame
    pub sel_shown: bool,
    /// only files with these words in their name have a tile, and whether they are typed now
    pub find: crate::field::Field,
    pub finding: bool,
}

impl Grid {
    /// The words searched for, in small letters.
    pub fn find_words(&self) -> Vec<String> {
        self.find.string().to_lowercase().split_whitespace().map(String::from).collect()
    }

    /// Whether the file is the one the search for equal files saw.
    pub fn as_searched(&self, e: &Entry) -> bool {
        self.searched.get(&e.path) == Some(&(e.size, e.mtime))
    }
}

/// The tile at the top of the overview, and the layout it was seen in.
#[derive(Default, Clone, Copy)]
pub struct Place {
    file: usize,
    /// how far that tile is scrolled out (in tiles; below zero: free room above it)
    out: f32,
    scroll: f32,
    total: f32,
    layout: (usize, f32),
}

impl Place {
    /// Where to scroll to in this layout (`tiles`: list index, x, y; `step`: from row to row):
    /// another number of columns or tile size keeps the same file at the top.
    pub fn follow(&self, tiles: &[(usize, f32, f32)], cols: usize, step: f32, scroll: f32) -> f32 {
        if self.layout == (cols, step) || self.layout.0 == 0 || scroll != self.scroll || scroll <= 0.0 {
            return scroll;
        }
        tiles.iter().find(|t| t.0 == self.file).map_or(scroll, |t| t.2 + self.out * step)
    }

    /// Remembers what this frame shows at its top. While only the layout changes the file stays
    /// the same one: taken anew each time, a window dragged wider would move up row by row.
    pub fn note(&mut self, tiles: &[(usize, f32, f32)], cols: usize, step: f32, scroll: f32, followed: bool, total: f32) {
        if !followed && (scroll != self.scroll || total != self.total)
            && let Some(t) = tiles.iter().find(|t| t.2 + step > scroll)
        {
            (self.file, self.out) = (t.0, (scroll - t.2) / step);
        }
        (self.scroll, self.total, self.layout) = (scroll, total, (cols, step));
    }
}

/// Whether a file stands among equal ones, of which it and another are still as they were
/// (`listed`).
fn dupe_shown(groups: &[Vec<PathBuf>], path: &Path, listed: impl Fn(&PathBuf) -> bool) -> bool {
    groups.iter().any(|g| g.iter().any(|p| p == path && listed(p)) && g.iter().filter(|p| listed(p)).count() > 1)
}

/// A file is gone: it equals no other, and one left alone neither.
fn drop_dupe(groups: &mut Vec<Vec<PathBuf>>, path: &Path) {
    for g in groups.iter_mut() {
        g.retain(|p| p != path);
    }
    groups.retain(|g| g.len() > 1);
}

#[derive(PartialEq, Debug)]
enum Wait {
    On,
    /// what is being written is told to stop and clean up
    Stop,
    End,
}

/// The program ends, and for `idle` seconds nothing got any further. `long`: it can be broken off;
/// `rush`: Windows shuts down.
fn patience(idle: f64, long: bool, rush: bool, stopped: bool) -> Wait {
    let most = match (rush && long, stopped) {
        (true, _) => 2.0,
        (_, true) => 5.0,
        _ => 120.0,
    };
    if idle <= most {
        Wait::On
    } else if long && !stopped {
        Wait::Stop
    } else {
        Wait::End
    }
}

/// The tile to choose once the one of `sel` is gone: the next that is still shown, else the one
/// before it. `order`: list indices in the order of the tiles.
fn next_tile(order: &[usize], sel: usize, shown: impl Fn(usize) -> bool) -> Option<usize> {
    let at = order.iter().position(|&i| i == sel)?;
    order[at + 1..].iter().chain(order[..at].iter().rev()).copied().find(|&i| shown(i))
}

pub const MODEL_YAW: f32 = 0.6;
pub const MODEL_PITCH: f32 = 0.35;

/// A PDF on screen: pages as bitmaps in the width they were asked for.
pub struct PdfView {
    pub pdf: crate::pdf::Pdf,
    pub bmps: HashMap<u32, (u32, ID2D1Bitmap1)>,
    pub asked: std::collections::HashSet<(u32, u32)>,
    pub zoom: f32,
    /// page in the middle of the window (for the title)
    pub current: u32,
    /// pages kept rendered around it (more when many small pages are on screen at once)
    pub keep: usize,
    /// text recognised per page, and the pages asked for
    pub ocr: HashMap<u32, Vec<crate::ocr::Line>>,
    pub ocr_asked: std::collections::HashSet<u32>,
    /// the hint that text can be marked was shown
    pub ocr_told: bool,
    /// pages the graphics card had no room for, and when they may be asked for again; how
    /// often each failed (the wait doubles, so a card that stays full is not asked every moment)
    pub failed: Vec<((u32, u32), f64)>,
    pub tries: HashMap<(u32, u32), i32>,
    /// where each page began in the last frame, and the end
    pub laid: Vec<f32>,
}

/// The place in a document whose pages have other heights now (the window or the zoom changed, or
/// the pages' sizes are known only now): the same page, the same part of it.
pub fn same_page(old: &[f32], new: &[f32], scroll: f32) -> f32 {
    if old.len() != new.len() || old.len() < 2 || old == new {
        return scroll;
    }
    let i = old.partition_point(|&t| t <= scroll).saturating_sub(1).min(old.len() - 2);
    new[i] + (scroll - old[i]) / (old[i + 1] - old[i]).max(1.0) * (new[i + 1] - new[i])
}

#[derive(Clone, Debug)]
pub struct Cur {
    pub path: PathBuf,
    pub url: Option<String>,
    pub kind: Kind,
    pub name: String,
    pub size: u64,
    pub mtime: u64,
    pub opened: f64,
}

pub struct Pic {
    pub path: PathBuf,
    pub bmp: Option<ID2D1Bitmap1>,
    pub w: u32,
    pub h: u32,
    pub full_w: u32,
    pub full_h: u32,
    pub opaque: bool,
    pub is_full: bool,
    pub meta: Option<Meta>,
    pub hist: Option<Box<[[u32; 64]; 4]>>,
    pub ms: f32,
    pub pending: Option<u64>,
    /// the full-size job on its way (only its answer counts: an older one may show an old turn)
    pub full_pending: Option<u64>,
    pub used: f64,
    /// pixels kept while drawing on the processor, for the move to the GPU
    pub cpu: Option<(u32, Vec<u8>)>,
}

impl Pic {
    /// Its file has another name (what is being read comes under the old one: not taken).
    pub fn renamed(&mut self, to: &Path) {
        self.path = to.to_path_buf();
        self.pending = None;
        self.full_pending = None;
    }
}

/// The picture pinned for comparing, shown on the right half.
pub struct Compare {
    pub name: String,
    pub path: PathBuf,
    /// gone after a graphics device change until the picture is read again
    pub bmp: Option<ID2D1Bitmap1>,
    /// asked for again once; a second time it is not there, comparing ends
    pub asked_again: bool,
    pub w: u32,
    pub h: u32,
    /// turned and mirrored as it was when pinned
    pub rot: u8,
    pub flip: bool,
}

/// Turn and mirror of a view, without position and size.
pub fn turn_matrix(rot: u8, flip: bool) -> Matrix3x2 {
    let rot = match rot % 4 {
        1 => Matrix3x2 { M11: 0.0, M12: 1.0, M21: -1.0, M22: 0.0, M31: 0.0, M32: 0.0 },
        2 => Matrix3x2 { M11: -1.0, M12: 0.0, M21: 0.0, M22: -1.0, M31: 0.0, M32: 0.0 },
        3 => Matrix3x2 { M11: 0.0, M12: -1.0, M21: 1.0, M22: 0.0, M31: 0.0, M32: 0.0 },
        _ => Matrix3x2::identity(),
    };
    if flip { rot * Matrix3x2::scale(-1.0, 1.0) } else { rot }
}

/// A place in one picture (0–1 of its width and height, as it lies in the file) seen at the same
/// place of the window in another one that is turned otherwise.
pub fn same_place(at: (f32, f32), from: &Matrix3x2, to: &Matrix3x2) -> (f32, f32) {
    let (x, y) = (at.0 - 0.5, at.1 - 0.5);
    let (vx, vy) = (x * from.M11 + y * from.M21, x * from.M12 + y * from.M22);
    // (a turn is undone by its transpose)
    (vx * to.M11 + vy * to.M12 + 0.5, vx * to.M21 + vy * to.M22 + 0.5)
}

pub struct SvgPic {
    pub doc: ID2D1SvgDocument,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Track {
    pub id: i64,
    pub kind: String,
    pub title: String,
    pub lang: String,
    pub codec: String,
    /// its short name ("h264")
    pub codec_id: String,
    pub selected: bool,
    /// shown as the second subtitle, at the top
    pub second: bool,
    pub albumart: bool,
    pub external: bool,
    pub channels: i64,
    pub samplerate: i64,
}

impl Play {
    /// A damaged picture mpv takes for one: at its end (a good one repeats and never gets there)
    /// without ever having shown anything.
    fn shows_nothing(&self) -> bool {
        self.still && self.loaded && self.eof && self.dw == 0
    }
}

#[derive(Default)]
pub struct Play {
    /// the last subtitle track's number before the first one was added by hand
    pub subs_before: Option<i64>,
    /// subtitles dropped while the film was still loading
    pub subs_waiting: Vec<PathBuf>,
    pub loaded: bool,
    /// put out by the media key Stop: "Play" loads the file again
    pub stopped: bool,
    /// where it was then
    pub stopped_at: f64,
    /// a playlist entry failed and no next one started yet: mpv going idle now means the list
    /// ran out without anything that plays
    pub entry_failed: bool,
    pub time: f64,
    pub duration: f64,
    pub paused: bool,
    pub volume: f64,
    pub muted: bool,
    pub speed: f64,
    pub cache_time: f64,
    pub eof: bool,
    pub buffering: bool,
    pub seekable: bool,
    pub has_video: bool,
    pub dw: i64,
    pub dh: i64,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub year: String,
    pub chapters: Vec<(f64, String)>,
    /// everything mpv says about the tracks and the tags, for "all details"
    pub track_raw: mpv::Node,
    pub meta_raw: mpv::Node,
    pub chapter: i64,
    pub tracks: Vec<Track>,
    pub loop_file: bool,
    pub hwdec: String,
    pub fps: f64,
    pub still: bool,
    pub error: Option<String>,
    pub gamma: String,
    pub fmt: String,
    pub vbitrate: f64,
    pub abitrate: f64,
    /// turn of the video (mpv's video-rotate), kept here: nothing is asked of mpv
    pub vrot: i64,
    /// window was already fitted to this video
    pub fitted: bool,
    /// the size it was fitted to (mpv first reports a provisional size, then the real one)
    pub fitted_to: Option<(u32, u32)>,
    /// seconds the subtitles and the sound are put off
    pub sub_delay: f64,
    pub audio_delay: f64,
    /// A–B loop: start and end, as set with B
    pub ab: (Option<f64>, Option<f64>),
    /// files in mpv's list: more than one is a playlist (no place or tracks kept for it,
    /// they would apply to every entry)
    pub entries: i64,
}

#[derive(PartialEq)]
pub enum MpvState {
    Off,
    Loading,
    Ready,
    Failed(String),
}

/// Something the mouse can hit; `regions` maps rectangles of the last frame to these.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    None,
    Caption,
    Min,
    Max,
    Close,
    Info,
    Settings,
    Prev,
    Next,
    PlayPause,
    Seek,
    Volume,
    Mute,
    Fullscreen,
    Subs,
    AudioTrack,
    Speed,
    Loop,
    ZoomIn,
    ZoomOut,
    ZoomLabel,
    Fit,
    Actual,
    Rotate,
    Flip,
    Delete,
    Strip(usize),
    StripToggle,
    Recent(usize),
    /// the × on a recent file: take it out of the list
    RecentRemove(usize),
    Open,
    Paste,
    MenuItem(usize),
    /// a part of a menu line: 0 less, 1 more, 2 the value, or which icon of a row
    MenuPart(usize, u8),
    Setting(usize),
    /// a settings row outside its switch or choices (for its hint)
    SettingRow(usize),
    SettingsTab(usize),
    SettingsSearch,
    /// own window size: 0 width, 1 height
    SizeField(u8),
    SizeTake,
    SettingsClose,
    SettingsPanel,
    /// scroll bars: 0 settings, 1 info panel, 2 overview, 3 right-click menu
    ScrollThumb(u8),
    ScrollTrack(u8),
    ConfirmYes,
    ConfirmNo,
    /// a control of the open sheet, and what lies around it (closes it)
    Sheet(u16),
    SheetOut,
    /// sorting out: keep, reject, done
    Keep,
    Reject,
    CullDone,
    /// a line of the song's text
    Lyric(usize),
    /// "Save piece" of the A–B loop
    Clip,
    GridFind,
    GridFindClear,
    GridTree,
    UpdateButton,
    UpdateMode(usize),
    MapLink,
    /// a value in the info panel (click copies it)
    InfoRow(usize),
    InfoAll,
    Checksum,
    OpenExternal,
    Live,
    Grid(usize),
    GridOpen,
    GridSmaller,
    GridLarger,
    GridGroup,
    GridDupes,
    GridClose,
    ModelSmaller,
    ModelLarger,
    ModelReset,
    ModelSpin,
    PdfSmaller,
    PdfLarger,
    PdfFit,
    TextSmaller,
    TextLarger,
    TextWrap,
    TextCopy,
    ChangelogEntry(usize),
    ChangelogEarlier,
    ChangelogMore,
    Swallow,
}

impl Hit {
    pub fn is_button(self) -> bool {
        !matches!(self, Hit::None | Hit::Caption | Hit::Swallow | Hit::SheetOut | Hit::SettingsPanel | Hit::SettingRow(_) | Hit::ScrollThumb(_) | Hit::ScrollTrack(_) | Hit::SizeField(_) | Hit::SettingsSearch)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Drag {
    None,
    Pan { x: f32, y: f32, moved: bool },
    Seek,
    Volume,
    Scroll { y: f32, start: f32 },
    /// marking text in a text file or PDF
    Select,
    /// dragging a scroll bar's thumb: which bar, mouse y and scroll at the start
    Thumb { which: u8, y: f32, start: f32 },
    /// drawing a cut-out, from this window point
    Crop { x: f32, y: f32 },
    /// a slider of the equaliser
    Band(usize),
    /// marking text in a field
    Field,
}

/// One button of the row of icons at the top of the right-click menu.
pub struct IconItem {
    pub icon: char,
    pub label: &'static str,
    pub key: &'static str,
    pub action: Action,
    pub enabled: bool,
}

/// What a line of a menu is.
#[derive(Default)]
pub enum Row {
    /// something to choose
    #[default]
    Item,
    /// a heading over the lines after it
    Head,
    /// a value with − and +; a click on the value puts it back (the line's own action)
    Step { value: String, less: Action, more: Action },
    /// icons side by side
    Icons(Vec<IconItem>),
}

pub struct MenuItem {
    pub icon: char,
    pub label: String,
    pub key: &'static str,
    pub action: Action,
    pub enabled: bool,
    pub checked: Option<bool>,
    pub row: Row,
}

impl MenuItem {
    pub fn new(icon: char, label: impl Into<String>, key: &'static str, action: Action) -> Self {
        MenuItem { icon, label: label.into(), key, action, enabled: true, checked: None, row: Row::Item }
    }
    pub fn checked(mut self, on: bool) -> Self {
        self.checked = Some(on);
        self
    }
    pub fn head(label: &str) -> Self {
        MenuItem { row: Row::Head, enabled: false, ..MenuItem::new(' ', label, "", Action::Nothing) }
    }
    pub fn step(label: &str, value: String, less: Action, more: Action, reset: Action) -> Self {
        MenuItem { row: Row::Step { value, less, more }, ..MenuItem::new(' ', label, "", reset) }
    }
    pub fn height(&self) -> f32 {
        match self.row {
            Row::Item => 32.0,
            Row::Head => 26.0,
            Row::Step { .. } => 33.0,
            Row::Icons(_) => 44.0,
        }
    }
}

/// Which menu is open (one with values is made anew when one of them changes).
#[derive(Clone, Copy, PartialEq)]
pub enum MenuKind {
    Context,
    Subs,
    Audio,
    Speed,
}

pub struct Menu {
    pub kind: MenuKind,
    pub x: f32,
    pub y: f32,
    pub items: Vec<MenuItem>,
    /// a separator before these indices
    pub seps: Vec<usize>,
    pub title: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Open,
    OpenFolder,
    Paste,
    ShowInFolder,
    CopyPath,
    CopyImage,
    /// the marked text, everything in a text, the text in a picture
    CopyText,
    SelectAll,
    PictureText,
    RotateCw,
    RotateCcw,
    Flip,
    Delete,
    Info,
    Filmstrip,
    Grid,
    OnTop,
    Fullscreen,
    Settings,
    Quit,
    /// a line that is not there to be clicked
    Nothing,
    SubTrack(i64),
    /// the second subtitle, at the top
    SecondSub(i64),
    AudioTrack(i64),
    /// later or earlier by so many seconds, 0 puts it back
    SubDelay(f64),
    AudioDelay(f64),
    /// one step larger or smaller, higher or lower, 0 puts it back
    SubSize(i32),
    SubPlace(i32),
    Speed(f64),
    LoopFile,
    SaveFrame,
    AbLoop,
    Sleep,
    Pip,
    Slideshow,
    SaveRotation,
    SaveAs,
    Crop,
    Wallpaper,
    Compare,
    OpenExternal,
    Rename,
    FileTo,
    Undo,
    Cull,
    Sound,
    Resize,
    Print,
    Lyrics,
}

pub struct Ui {
    pub mx: f32,
    pub my: f32,
    pub inside: bool,
    pub last_move: f64,
    pub fade: f32,
    pub hover: Hit,
    pub pressed: Hit,
    /// the left button went down in the window (after a double click Windows sends one more
    /// button-up without a down: that one is no click)
    pub down: bool,
    pub drag: Drag,
    pub regions: Vec<(Rect, Hit)>,
    pub osd: Option<(String, char, f64)>,
    pub osd_fade: f32,
    pub menu: Option<Menu>,
    pub settings: bool,
    pub settings_scroll: f32,
    pub settings_max_scroll: f32,
    /// open tab of the settings (not saved: after a start always the first)
    pub settings_tab: usize,
    /// search text of the settings
    pub search: String,
    /// text field with the keyboard: 0 none, 1 search, 2 width, 3 height
    pub edit: u8,
    pub edit_buf: String,
    /// a key being recorded in the settings: action and which of its keys
    pub key_rec: Option<(usize, usize)>,
    /// the character Windows sends after a key that was recorded or opened the settings is not
    /// typed into the search
    pub eat_char: bool,
    /// the recorded key belongs to another action: (action, slot, key, owner) until Enter or Esc
    pub key_conflict: Option<(usize, usize, crate::keys::Combo, usize)>,
    /// marked text: where the press began and where the mouse is now
    pub tsel: Option<(crate::textsel::TPos, crate::textsel::TPos)>,
    /// lines of a text file as drawn, their left edge, width and wrapping, and the font
    pub trows: Vec<crate::textsel::TRow>,
    pub tlay: (f32, f32, bool),
    /// the text's view from top to bottom, as drawn last
    pub tview: (f32, f32),
    pub tfmt: Option<windows::Win32::Graphics::DirectWrite::IDWriteTextFormat>,
    /// when the last double click came (a third click marks the line)
    pub last_dbl: f64,
    /// when a recent entry was last removed: its double lands on what moved under the mouse
    pub recent_removed: f64,
    /// wheel turned but not yet a whole notch (touchpads and fine wheels send small steps)
    pub wheel_acc: f32,
    /// when a click opened a file or closed a layer: the second half of a double click there
    /// must not act on the view that came
    pub view_click: f64,
    /// PDF pages on screen and where
    pub pdf_rects: Vec<(u32, Rect)>,
    /// scroll bars: free track length and the most it scrolls, per bar
    pub sb: [(f32, f32); 4],
    /// the right-click menu scrolls when the window is too low for it
    pub menu_scroll: f32,
    /// when the pointer came to the button it is on (hints show after a moment)
    pub hover_at: f64,
    /// the info panel shows because the mouse is at the right edge, and how far it slid in
    pub info_peek: bool,
    pub peek_f: f32,
    /// buttons and rows whose text did not fit (their hint shows it whole)
    pub cut: Vec<Hit>,
    pub confirm: Option<PathBuf>,
    pub sheet: Option<crate::sheet::Sheet>,
    /// where the mouse was as it opened, and the equaliser's sliders
    pub sheet_x: f32,
    pub bands: Rect,
    /// how far the song's text is scrolled (below zero: not placed yet), heights of its lines
    pub lyr_at: f32,
    pub lyr_h: ((u32, usize), Vec<f32>),
    pub seek_rect: Rect,
    pub vol_rect: Rect,
    pub click_pending: bool,
    pub last_frame: f64,
    pub tracking: bool,
    /// last painted time text and progress pixel, to repaint only when they change
    pub painted_time: (u64, i32),
    pub info_scroll: f32,
    pub info_max_scroll: f32,
    /// values of the info panel rows, for copying
    pub info_vals: Vec<String>,
}

pub struct App {
    pub hwnd: HWND,
    pub video_hwnd: HWND,
    pub gfx: Option<Gfx>,
    pub s: Settings,
    pub recent: Vec<Recent>,
    /// when the history last went to disk (it also goes every so often, not only on closing:
    /// a crash would lose the places in films otherwise)
    recent_saved: f64,
    /// a path on the network being reached by a worker, to be opened then
    reaching: Option<PathBuf>,
    /// when the archive being read was last marked as used
    archive_touched: f64,
    pub mode: Mode,
    pub cur: Option<Cur>,
    pub list: Vec<Entry>,
    pub idx: usize,
    /// sorting out: files marked to keep (true) or to go, those whose mark went with them, and
    /// whether its buttons show
    pub marks: crate::cull::Marks,
    /// as the file had them when this window last read or wrote it
    pub marks_known: crate::cull::Marks,
    /// dropped since then because the file is another one (not taken back by hand)
    pub marks_stale: std::collections::HashSet<PathBuf>,
    /// the files the sorting out under way is about
    pub culled: Vec<PathBuf>,
    pub cull_on: bool,
    /// files being moved, renamed or deleted by a worker, and what Ctrl+Z takes back
    pub filing: u32,
    /// the window is gone, only what is being written is waited for: nothing is opened any more
    pub closing: bool,
    /// the running audio filter has other gains than the ones it was made with
    pub af_moved: std::cell::Cell<bool>,
    /// a song ended while a dialog asks something: the next one waits for the answer
    pub eof_waits: bool,
    /// the film that begins next was paused before it was let go of
    pub start_paused: bool,
    /// raised when the list or the marks change (see `cull_counts`)
    pub list_rev: u32,
    pub marks_rev: u32,
    pub counted: std::cell::Cell<crate::cull::Counted>,
    /// smaller copies being written, pages being printed
    pub working: u32,
    pub undo: Vec<crate::filing::Undo>,
    /// the one under way is the second try
    pub undo_tried: bool,
    /// the file the player let go of for that, and where it was
    pub let_go: Option<(PathBuf, f64, bool)>,
    /// the place this file goes on from when shown next
    pub back_at: Option<(PathBuf, f64, bool)>,
    pub list_dir: Option<PathBuf>,
    /// a folder that was opened and is still being read (or "|drop|<n>": dropped files)
    opening_dir: Option<PathBuf>,
    /// the file that waits behind the overview, the one playing before was deleted there
    held: Option<PathBuf>,
    /// what came in while a folder was being read; done after all if that folder brings nothing
    /// to show (it is dropped once the folder takes the window)
    later: Vec<Later>,
    drops: u64,
    list_tx: Sender<(PathBuf, Vec<Entry>)>,
    list_rx: Receiver<(PathBuf, Vec<Entry>)>,
    pool: Pool,
    dec_rx: Receiver<Outcome>,
    pub dec_tx: Sender<Outcome>,
    /// picture from the command line that is already being decoded (job id 0)
    pub early: Option<PathBuf>,
    next_job: u64,
    pub pics: Vec<Pic>,
    pub svg: Option<SvgPic>,
    pub fail_msg: String,
    /// the failure is a picture the graphics card could not take (asked again with a new device)
    pub fail_gpu: bool,
    // view
    pub scale: f32,
    pub cx: f32,
    pub cy: f32,
    pub t_scale: f32,
    pub t_cx: f32,
    pub t_cy: f32,
    pub fit: bool,
    pub rot: u8,
    pub flip: bool,
    // player
    pub mpv: Option<Mpv>,
    pub mpv_state: MpvState,
    /// the volume the boost filter is set to (0: no boost filter in the chain)
    pub boost: f64,
    /// what the sound card gets: speaker layout and sample rate (the boost mixes down to it)
    pub aout: Option<(String, i64)>,
    mpv_rx: Receiver<Result<Mpv, String>>,
    mpv_tx: Sender<Result<Mpv, String>>,
    pending_av: Option<(String, bool, f64)>,
    pub play: Play,
    pub video_shown: bool,
    // thumbnails
    thumbs: Thumbs,
    thumb_rx: Receiver<ThumbResult>,
    pub thumb_cache: HashMap<(PathBuf, u32), Option<(ID2D1Bitmap1, u32, u32)>>,
    thumb_wanted: std::cell::RefCell<std::collections::HashSet<(PathBuf, u32)>>,
    /// thumbnails the last frame showed: they stay when the cache is trimmed
    pub thumb_used: std::cell::RefCell<std::collections::HashSet<(PathBuf, u32)>>,
    pub cover: Option<Cover>,
    /// the song whose cover the thumbnail thread is making
    cover_want: Option<PathBuf>,
    /// files handed to mpv that have not started yet: an error until then is an older file's
    /// loads sent to mpv and not yet answered
    mpv_loads: u32,
    /// mpv's entry id of the file last asked for: errors of older entries are not shown
    mpv_entry: i64,
    // window
    pub ui: Ui,
    pub fullscreen: bool,
    pub saved_place: Option<WINDOWPLACEMENT>,
    /// the window's place on the screen from before full screen and picture in picture
    pub saved_rect: Option<windows::Win32::Foundation::RECT>,
    pub pip_rect: Option<windows::Win32::Foundation::RECT>,
    /// the window is down in the taskbar
    pub minimized: bool,
    /// names of the subtitle files mpv is reading
    pub sub_adding: std::collections::VecDeque<String>,
    pub saved_style: isize,
    pub first_media: bool,
    pub user_sized: bool,
    pub shown: bool,
    frame_posted: bool,
    /// the next picture of an animation waits until keys, mouse and timers had their turn
    frame_due: bool,
    pub shot: Option<(PathBuf, f64)>,
    pub first_paint_logged: bool,
    pub shown_at: f64,
    /// keys pressed by a test run (`--keys`), once the window is seen
    pub keys: Vec<char>,
    /// what a test run does, one step every 0.4 s, the first at the end: "click Subs", "over Rotate",
    /// "key Ctrl+52", "type abc", "wait", "rclick" (GIMBO_VIEWER_TEST_DO, separated by |)
    script: Vec<String>,
    mpv_preload: bool,
    pub gpu_started: bool,
    dims: (f32, f32),
    /// the display scale, also while painting holds `gfx`
    pub last_scale: f32,
    // program update and the built-in changelog
    pub upd: crate::update::Shared,
    pub changelog: Vec<crate::update::Entry>,
    pub cl_open: std::collections::HashSet<usize>,
    pub cl_earlier: bool,
    pub cl_all: bool,
    /// heights of the changelog's texts: the width they were measured for, then by entry (points,
    /// then fixes). Measuring some 200 of them took 10 ms in every frame.
    pub cl_heights: (f32, std::collections::HashMap<usize, std::rc::Rc<Vec<f32>>>),
    pub upd_told: bool,
    /// pictures for the seek-bar bubble (started on the first hover)
    pub seek_prev: Option<crate::seekprev::Preview>,
    pub seek_bmp: Option<(PathBuf, f64, ID2D1Bitmap1)>,
    /// sleep timer: playback pauses at this time (minutes chosen, deadline)
    pub sleep: Option<(u32, f64)>,
    pub taskbar: Option<crate::taskbar::Taskbar>,
    /// Windows' media controls (made with the first song or film), and the cover shown there
    pub smtc: Option<crate::smtc::Smtc>,
    pub smtc_failed: bool,
    pub smtc_cover: Option<(u32, u32, Vec<u8>)>,
    /// the song's text, and whether it is from a file (else from its tags)
    pub lyrics: Option<crate::lyrics::Lyrics>,
    pub lyrics_file: bool,
    /// the photo's HDR part, and whether it is on screen
    pub hdr: Option<crate::hdr::Shown>,
    pub hdr_shown: bool,
    /// picture-in-picture: where the window was before
    pub pip: Option<WINDOWPLACEMENT>,
    /// slideshow running (true: it switched to full screen itself)
    pub slideshow: Option<bool>,
    /// cut-out mode, and the cut-out in on-screen picture pixels (x0, y0, x1, y1)
    pub crop_mode: bool,
    pub crop: Option<(f32, f32, f32, f32)>,
    /// folder watching: a new number ends the older watcher
    pub watch_gen: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// the generation whose folder went away (stick pulled): watched again when opened again
    watch_gone: std::sync::Arc<std::sync::atomic::AtomicU64>,
    pub watched: Option<PathBuf>,
    /// tells the watching worker to let go at once (a stick about to be removed), whether it
    /// has, and its registration for hearing of the drive's removal (given up by the window)
    watch_stop: Option<WatchStop>,
    /// the folder let go of for a drive about to be removed (watched again if it stays), with
    /// the registration that hears whether it does
    watch_paused: Option<(PathBuf, std::sync::Arc<std::sync::atomic::AtomicIsize>)>,
    /// comparing: the pinned picture on the right (path, bitmap, full size)
    pub compare: Option<Compare>,
    /// "all details" of the info panel, read in the background
    pub details: crate::details::Shared,
    pub details_asked: Option<PathBuf>,
    /// the file rows of the info panel, read again at most every 2 s (not every frame: a file on
    /// a network drive would hold each frame up)
    pub file_rows: Option<(PathBuf, f64, Vec<(String, String)>)>,
    /// which recent files still exist, checked in the background (a sleeping network drive
    /// takes seconds): the paths asked for, and the answer
    pub recent_alive: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, bool>>>,
    /// a check is running (one at a time), and when the last one started
    pub recent_busy: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// network paths that answered in the check now running or just done (an older answer may
    /// be from before sleep or another network)
    pub recent_reached: std::sync::Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
    pub recent_checked: f64,
    pub checksum: crate::details::SharedSum,
    /// text, font or Windows preview on screen
    pub doc: Option<Doc>,
    pub doc_scroll: f32,
    /// Sideways in a document wider than the window (a PDF zoomed in, text without wrapping).
    pub doc_hscroll: f32,
    pub doc_hmax: f32,
    pub doc_max: f32,
    pub preview_host: HWND,
    pub preview_shown: bool,
    pub preview_last: windows::Win32::Foundation::RECT,
    pdf_tx: Sender<crate::pdf::Page>,
    pdf_rx: Receiver<crate::pdf::Page>,
    pdf_next: u64,
    /// inside an archive: (the archive, where it is unpacked)
    pub archive: Option<(PathBuf, PathBuf)>,
    /// the video of the live photo on screen
    pub live: Option<String>,
    /// playing a live photo: back to the picture at the end
    live_playing: bool,
    arc_tx: Sender<crate::archive::Done>,
    model_tx: Sender<crate::model::Loaded>,
    model_rx: Receiver<crate::model::Loaded>,
    pub grid: Option<Grid>,
    /// the key that came in is an auto-repeat (held down)
    pub key_repeat: bool,
    /// since when ← / → is held
    hold_since: f64,
    dup_tx: Sender<(u64, crate::dupes::Found)>,
    dup_rx: Receiver<(u64, crate::dupes::Found)>,
    /// the search running now: its number (older answers are dropped) and its stop sign
    dup_run: (u64, std::sync::Arc<std::sync::atomic::AtomicBool>),
    ocr_tx: Sender<(PathBuf, Result<String, String>)>,
    ocr_rx: Receiver<(PathBuf, Result<String, String>)>,
    read_tx: Sender<(PathBuf, Read)>,
    read_rx: Receiver<(PathBuf, Read)>,
    /// the SVG shown, kept to draw it again after a graphics device change without reading it
    pub svg_data: Option<(PathBuf, std::sync::Arc<Vec<u8>>)>,
    /// when the info panel's file rows were last asked for
    pub rows_asked: Option<(PathBuf, f64)>,
    /// a turn being written into this file (one at a time)
    pub turning: Option<PathBuf>,
    /// "Save as" still writing (the target)
    pub saving_as: Option<PathBuf>,
    /// a name for "Save as" is looked for, or its dialog is open
    save_asking: bool,
    /// the newest Ctrl+C: an older copy that finishes later must not replace it
    copy_seq: u64,
    /// the disc image read that is still wanted (an older one coming late opens nothing twice)
    disc_seq: u64,
    /// the number of the video still being written
    frame_seq: u64,
    /// where the stills being written by mpv go: for the clipboard, to keep
    frame_copy: Option<PathBuf>,
    frame_save: Option<PathBuf>,
    arc_rx: Receiver<crate::archive::Done>,
}

/// Album cover of the song that plays, with a tiny copy for the blurred backdrop.
pub struct Cover {
    pub bmp: Option<ID2D1Bitmap1>,
    pub w: u32,
    pub h: u32,
    pub blur: Option<ID2D1Bitmap1>,
}

/// the answer to a `loadfile` (property ids are small, this one cannot meet them)
const LOAD_REPLY: u64 = 0x4C4F_4144;
/// a still of the video written for the clipboard, or to keep
const FRAME_COPY_REPLY: u64 = 0x4652_4331;
const FRAME_SAVE_REPLY: u64 = 0x4652_5331;
const SUB_REPLY: u64 = 0x5355_4231;

/// The subtitle track to remember for a film: one added by hand (`before`: the last number until
/// then) is not there the next time, asking for its number would show none at all.
fn own_track(sid: i64, before: Option<i64>) -> i64 {
    if before.is_some_and(|b| sid > b) { 0 } else { sid }
}

/// The name a still is saved under, without the ending: a web address or a title may hold signs
/// no file name can have.
fn still_name(name: &str, url: bool, title: &str) -> String {
    let s = if url { title.to_string() } else { Path::new(name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default() };
    let s: String = s.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { ' ' } else { c }).take(120).collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let s = s.trim_end_matches(['.', ' ']);
    if s.is_empty() { "Video".into() } else { s.into() }
}
pub const PROP_TIME: u64 = 1;
const PROP_DURATION: u64 = 2;
const PROP_PAUSE: u64 = 3;
const PROP_VOLUME: u64 = 4;
const PROP_MUTE: u64 = 5;
const PROP_SPEED: u64 = 6;
const PROP_CACHE: u64 = 7;
const PROP_EOF: u64 = 8;
const PROP_TRACKS: u64 = 9;
const PROP_CHAPTERS: u64 = 10;
const PROP_DW: u64 = 11;
const PROP_DH: u64 = 12;
const PROP_TITLE: u64 = 13;
const PROP_META: u64 = 14;
const PROP_BUFFERING: u64 = 15;
const PROP_SEEKABLE: u64 = 16;
const PROP_HWDEC: u64 = 17;
const PROP_FPS: u64 = 18;
const PROP_CHAPTER: u64 = 19;
const PROP_LOOP: u64 = 20;
const PROP_GAMMA: u64 = 21;
const PROP_FORMAT: u64 = 22;
const PROP_VBITRATE: u64 = 23;
const PROP_ABITRATE: u64 = 24;
const PROP_AOUT: u64 = 25;
const PROP_ENTRIES: u64 = 26;
const PROP_IDLE: u64 = 27;

pub const INFO_W: f32 = 300.0;

impl App {
    pub fn new(hwnd: HWND, video_hwnd: HWND, s: Settings) -> App {
        let aout = s.audio_out.split_once('@').and_then(|(l, r)| out_format(l, r.parse().unwrap_or(0)));
        let (dec_tx, dec_rx) = channel();
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(2, 4);
        let pool = Pool::new(threads, hwnd, dec_tx.clone(), WM_DECODED);
        let (th_tx, thumb_rx) = channel();
        let thumbs = Thumbs::new(hwnd, th_tx, WM_THUMB);
        let (list_tx, list_rx) = channel();
        let (pdf_tx, pdf_rx) = std::sync::mpsc::channel();
        let (arc_tx, arc_rx) = std::sync::mpsc::channel();
        let (model_tx, model_rx) = std::sync::mpsc::channel();
        let (dup_tx, dup_rx) = std::sync::mpsc::channel();
        let (ocr_tx, ocr_rx) = std::sync::mpsc::channel();
        let (read_tx, read_rx) = std::sync::mpsc::channel();
        let (mpv_tx, mpv_rx) = channel();
        let marks = crate::cull::load_marks();
        App {
            hwnd,
            video_hwnd,
            gfx: None,
            recent: settings::load_recent(),
            recent_saved: util::now(),
            reaching: None,
            archive_touched: 0.0,
            s,
            mode: Mode::Start,
            cur: None,
            list: Vec::new(),
            idx: 0,
            list_dir: None,
            opening_dir: None,
            held: None,
            later: Vec::new(),
            drops: 0,
            list_tx,
            list_rx,
            pool,
            dec_rx,
            dec_tx,
            early: None,
            next_job: 1,
            pics: Vec::new(),
            svg: None,
            fail_msg: String::new(),
            fail_gpu: false,
            scale: 1.0,
            cx: 0.0,
            cy: 0.0,
            t_scale: 1.0,
            t_cx: 0.0,
            t_cy: 0.0,
            fit: true,
            rot: 0,
            flip: false,
            mpv: None,
            mpv_state: MpvState::Off,
            boost: 0.0,
            aout,
            mpv_rx,
            mpv_tx,
            pending_av: None,
            play: Play { volume: 100.0, speed: 1.0, ..Default::default() },
            video_shown: false,
            thumbs,
            thumb_rx,
            thumb_cache: HashMap::new(),
            thumb_wanted: Default::default(),
            thumb_used: Default::default(),
            cover: None,
            cover_want: None,
            mpv_loads: 0,
            mpv_entry: 0,
            ui: Ui {
                mx: -1.0,
                my: -1.0,
                inside: false,
                last_move: util::now(),
                fade: 1.0,
                hover: Hit::None,
                pressed: Hit::None,
                drag: Drag::None,
                regions: Vec::new(),
                osd: None,
                osd_fade: 0.0,
                menu: None,
                settings: false,
                settings_scroll: 0.0,
                settings_max_scroll: 0.0,
                settings_tab: 0,
                search: String::new(),
                edit: 0,
                edit_buf: String::new(),
                key_rec: None,
                eat_char: false,
                key_conflict: None,
                down: false,
                tsel: None,
                trows: Vec::new(),
                tlay: (0.0, 1.0, false),
                tview: (0.0, 0.0),
                tfmt: None,
                last_dbl: 0.0,
                recent_removed: 0.0,
                wheel_acc: 0.0,
                view_click: 0.0,
                pdf_rects: Vec::new(),
                sb: [(0.0, 0.0); 4],
                menu_scroll: 0.0,
                hover_at: 0.0,
                info_peek: false,
                peek_f: 0.0,
                cut: Vec::new(),
                confirm: None,
                sheet: None,
                sheet_x: 0.0,
                bands: gfx::rect(0.0, 0.0, 0.0, 0.0),
                lyr_at: -1.0,
                lyr_h: Default::default(),
                seek_rect: gfx::rect(0.0, 0.0, 0.0, 0.0),
                vol_rect: gfx::rect(0.0, 0.0, 0.0, 0.0),
                click_pending: false,
                last_frame: util::now(),
                tracking: false,
                painted_time: (u64::MAX, -1),
                info_scroll: 0.0,
                info_max_scroll: 0.0,
                info_vals: Vec::new(),
            },
            fullscreen: false,
            saved_place: None,
            saved_rect: None,
            pip_rect: None,
            minimized: false,
            sub_adding: Default::default(),
            saved_style: 0,
            first_media: true,
            user_sized: false,
            shown: false,
            frame_posted: false,
            frame_due: false,
            shot: None,
            first_paint_logged: false,
            shown_at: 0.0,
            keys: Vec::new(),
            mpv_preload: false,
            gpu_started: false,
            dims: (1280.0, 760.0),
            last_scale: 1.0,
            upd: crate::update::shared(),
            changelog: Vec::new(),
            cl_open: Default::default(),
            cl_earlier: false,
            cl_all: false,
            cl_heights: Default::default(),
            upd_told: false,
            seek_prev: None,
            seek_bmp: None,
            sleep: None,
            taskbar: None,
            smtc: None,
            smtc_failed: false,
            smtc_cover: None,
            lyrics: None,
            lyrics_file: false,
            hdr: None,
            hdr_shown: false,
            pip: None,
            slideshow: None,
            crop_mode: false,
            crop: None,
            closing: false,
            af_moved: Default::default(),
            eof_waits: false,
            start_paused: false,
            list_rev: 1,
            marks_rev: 0,
            counted: Default::default(),
            watch_gen: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
            watch_gone: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(u64::MAX)),
            watched: None,
            watch_stop: None,
            watch_paused: None,
            compare: None,
            details: Default::default(),
            details_asked: None,
            file_rows: None,
            recent_alive: Default::default(),
            recent_busy: Default::default(),
            recent_reached: Default::default(),
            recent_checked: 0.0,
            checksum: Default::default(),
            doc: None,
            doc_scroll: 0.0,
            doc_hscroll: 0.0,
            doc_hmax: 0.0,
            doc_max: 0.0,
            preview_host: HWND::default(),
            preview_shown: false,
            preview_last: windows::Win32::Foundation::RECT::default(),
            pdf_tx,
            pdf_rx,
            pdf_next: 0,
            archive: None,
            live: None,
            live_playing: false,
            arc_tx,
            model_tx,
            model_rx,
            grid: None,
            key_repeat: false,
            hold_since: 0.0,
            dup_tx,
            dup_rx,
            dup_run: (0, Default::default()),
            ocr_tx,
            read_tx,
            read_rx,
            svg_data: None,
            marks_known: marks.clone(),
            marks_stale: Default::default(),
            marks,
            undo_tried: false,
            culled: Vec::new(),
            cull_on: false,
            filing: 0,
            working: 0,
            undo: Vec::new(),
            let_go: None,
            back_at: None,
            script: std::env::var("GIMBO_VIEWER_TEST_DO").ok().filter(|_| settings::test_run()).map(|s| s.split('|').rev().map(String::from).collect()).unwrap_or_default(),
            rows_asked: None,
            turning: None,
            saving_as: None,
            save_asking: false,
            copy_seq: 0,
            disc_seq: 0,
            frame_seq: 0,
            frame_copy: None,
            frame_save: None,
            ocr_rx,
            arc_rx,
        }
    }

    // ============================================================ painting requests

    /// Asks for one more frame (coalesced).
    pub fn redraw(&mut self) {
        if !self.frame_posted {
            self.frame_posted = true;
            unsafe {
                let _ = PostMessageW(Some(self.hwnd), WM_FRAME, WPARAM(0), LPARAM(0));
            }
        }
    }

    pub fn frame_done(&mut self) {
        self.frame_posted = false;
        self.frame_due = false;
    }

    /// The next picture of an animation. Windows hands out posted messages before keys, mouse and
    /// timers: one posted by every picture for the next would keep all of those waiting for as
    /// long as it goes on (a spinner while a NAS wakes up). So what waits comes first.
    pub fn next_frame(&mut self) {
        if self.frame_posted {
            return;
        }
        if win::others_waiting() {
            self.frame_due = true;
            unsafe {
                let _ = SetTimer(Some(self.hwnd), TIMER_NEXT, 10, None);
            }
        } else {
            self.redraw();
        }
    }

    /// Something else was handled: the picture put off comes now.
    pub fn frame_now(&mut self) {
        if std::mem::take(&mut self.frame_due) {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_NEXT);
            }
            self.redraw();
        }
    }

    pub fn dpi_scale(&self) -> f32 {
        self.gfx.as_ref().map(|g| g.scale).unwrap_or(self.last_scale)
    }

    /// Client size in DIPs. Kept here, not read from `gfx`: painting takes `gfx` out of self.
    pub fn size(&self) -> (f32, f32) {
        self.dims
    }

    /// Takes the size over from the graphics after it changed.
    pub fn sync_size(&mut self) {
        if let Some(g) = &self.gfx {
            self.dims = g.size();
        }
    }

    pub fn info_open(&self) -> bool {
        (self.s.info_panel || self.ui.peek_f > 0.0) && self.mode != Mode::Start && self.pip.is_none()
    }

    /// The info panel takes its own room (pinned); at the edge it slides over the picture instead.
    /// The small window of picture in picture shows the picture only.
    pub fn info_pinned(&self) -> bool {
        self.s.info_panel && self.mode != Mode::Start && self.pip.is_none()
    }

    /// Left edge of the info panel as it shows now (sliding in at the edge).
    pub fn info_left(&self) -> f32 {
        let (w, _) = self.size();
        let pw = self.info_w().min(w * 0.5);
        if self.info_pinned() {
            w - pw
        } else {
            let f = self.ui.peek_f;
            w - pw * (1.0 - (1.0 - f) * (1.0 - f))
        }
    }

    /// The mouse at the right edge shows the info panel, leaving it hides it again.
    pub fn edge_peek(&mut self, x: f32, y: f32) {
        // while something is dragged the panel stays as it is: it neither comes in (marking
        // text up to the edge) nor goes away (dragging its own scroll bar)
        if matches!(self.ui.drag, Drag::Seek | Drag::Volume | Drag::Crop { .. } | Drag::Thumb { .. } | Drag::Pan { .. } | Drag::Select | Drag::Scroll { .. }) {
            return;
        }
        let able = self.s.info_edge && !self.s.info_panel && self.mode != Mode::Start && !self.ui.settings && self.ui.menu.is_none() && self.ui.confirm.is_none() && self.grid.is_none();
        let (w, _) = self.size();
        let pw = self.info_w().min(w * 0.5);
        let want = able && if self.ui.info_peek { x >= w - pw - 24.0 } else { x >= w - 18.0 && y > crate::ui::TOP_H };
        if want != self.ui.info_peek {
            self.ui.info_peek = want;
            self.arm_timer();
            self.redraw();
        }
    }

    /// The part of the window the picture or video uses (left of the info panel).
    pub fn view_area(&self) -> Rect {
        let full = self.full_view_area();
        // comparing: the browsed picture gets the left half
        if self.compare.is_some() && self.mode == Mode::Picture {
            return gfx::rect(full.left, full.top, (gfx::rw(&full) / 2.0 - 1.0).max(1.0), gfx::rh(&full));
        }
        full
    }

    /// The whole area for pictures and videos (without the info panel).
    pub fn full_view_area(&self) -> Rect {
        let (w, h) = self.size();
        let iw = if self.info_pinned() { self.info_w().min(w * 0.5) } else { 0.0 };
        gfx::rect(0.0, 0.0, (w - iw).max(1.0), h)
    }

    // ============================================================ documents

    fn close_doc(&mut self) {
        if self.doc.take().is_some() {
            self.doc_scroll = 0.0;
            self.doc_hscroll = 0.0;
        }
        // (the end of the last document is not the end of the next)
        self.doc_max = 0.0;
        self.show_preview_host(false);
    }

    fn show_text(&mut self, path: &Path) {
        self.stop_player();
        self.svg = None;
        self.mode = Mode::Doc;
        // up to 16 MB, maybe from a drive that first has to wake up: not in the window
        self.doc = Some(Doc::Busy(tx("Text wird gelesen …", "Reading the text …").into()));
        let wanted = crate::docs::TEXT_WANTED.load(std::sync::atomic::Ordering::Relaxed);
        self.read_in_background(path, move |p| match crate::docs::load_text(p, wanted) {
            // (the same file shown again has its own read on the way: this one says nothing)
            None if crate::docs::TEXT_WANTED.load(std::sync::atomic::Ordering::Relaxed) != wanted => Read::Stale,
            t => Read::Text(t),
        });
        self.redraw();
    }

    /// Reads a file on a worker; `on_read` takes the result if it is still wanted.
    pub fn read_in_background(&self, path: &Path, read: impl FnOnce(&Path) -> Read + Send + 'static) {
        let (path, tx_, hwnd) = (path.to_path_buf(), self.read_tx.clone(), self.hwnd.0 as isize);
        let _ = std::thread::Builder::new().name("read".into()).spawn(move || {
            let r = read(&path);
            if tx_.send((path, r)).is_ok() {
                unsafe {
                    let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_READ, WPARAM(0), LPARAM(0));
                }
            }
        });
    }

    /// Before the program ends: a turn still being written is waited for (the process ending
    /// would cut it off and leave half a temporary file beside the picture); a big PNG on a
    /// network drive can take a minute, the window is already gone from the screen.
    /// Moving, copying and printing take as long as they get any further. `rush`: Windows shuts
    /// down and ends the program in seconds, what can be broken off cleanly is.
    fn finish_writing(&mut self, rush: bool) {
        use std::sync::atomic::Ordering;
        self.closing = true;
        let (mut from, mut seen) = (util::now(), util::GOING.load(Ordering::Relaxed));
        while self.busy_writing() {
            let on = util::GOING.load(Ordering::Relaxed);
            if on != seen && !rush {
                (from, seen) = (util::now(), on);
            }
            // (a turn or "Save as" cannot be broken off)
            let long = self.turning.is_none() && self.saving_as.is_none();
            match patience(util::now() - from, long, rush, util::STOP.load(Ordering::Relaxed)) {
                Wait::On => {}
                Wait::Stop => {
                    util::STOP.store(true, Ordering::Relaxed);
                    from = util::now();
                }
                Wait::End => break,
            }
            match self.read_rx.recv_timeout(std::time::Duration::from_millis(500)) {
                // the rest as usual: a text or a copy that arrives meanwhile is not lost
                Ok((path, r)) => self.take_read(path, r),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
        }
    }

    /// Something is still being written, moved or printed.
    pub fn busy_writing(&self) -> bool {
        self.turning.is_some() || self.saving_as.is_some() || self.filing > 0 || self.working > 0
    }

    pub fn on_read(&mut self) {
        while let Ok((path, r)) = self.read_rx.try_recv() {
            self.take_read(path, r);
        }
    }

    fn take_read(&mut self, path: PathBuf, r: Read) {
        {
            let is_cur = self.cur.as_ref().is_some_and(|c| c.path == path);
            match r {
                Read::Text(t) if is_cur && self.mode == Mode::Doc && matches!(self.doc, Some(Doc::Busy(_))) => match t {
                    Some(t) => {
                        self.ui.tsel = None;
                        self.doc = Some(Doc::Text(t));
                        self.redraw();
                    }
                    None => self.fail(tx("Datei kann nicht gelesen werden", "The file cannot be read").into()),
                },
                Read::Svg(d) if is_cur && self.mode == Mode::Svg && self.svg.is_none() => match d {
                    Some(d) => {
                        let d = std::sync::Arc::new(d);
                        self.svg_data = Some((path, d.clone()));
                        self.make_svg(&d, true);
                    }
                    None => self.fail(tx("Datei kann nicht gelesen werden", "The file cannot be read").into()),
                },
                Read::Turned(r) => self.turned(path, r),
                Read::Marked(files) => self.marks_checked(&files),
                Read::NoBin(since) => {
                    self.undo.retain(|u| u.since != since || u.bin.len() != 1 || u.bin[0] != path);
                    self.osd(tx("Gelöscht, nicht im Papierkorb", "Deleted, not in the recycle bin"), '\u{E74D}');
                }
                Read::Filed(done, cull, came) => self.filed(done, cull, came),
                Read::Lyrics(l) => {
                    if is_cur && l.is_some() {
                        (self.lyrics, self.lyrics_file) = (l, true);
                        self.ui.lyr_at = -1.0;
                        self.redraw();
                    }
                }
                Read::Clipped(r) => self.clipped(r),
                Read::Hdr(f) if is_cur => self.take_hdr(f),
                Read::Hdr(_) | Read::Screen(false) => {}
                Read::Screen(true) => self.hdr_changed(),
                Read::Tried(want, r) => self.shrink_tried(&path, want, r),
                Read::Shrunk(dir, good, bad) => self.shrunk(&dir, &good, &bad),
                Read::Printed(ok) => {
                    self.working = self.working.saturating_sub(1);
                    let Some(ok) = ok else {
                        self.ui.osd = None;
                        self.redraw();
                        return;
                    };
                    if ok {
                        self.osd(tx("An den Drucker geschickt", "Sent to the printer"), '\u{E749}');
                    } else {
                        self.osd(tx("Drucken hat nicht geklappt", "Printing did not work"), '\u{E783}');
                    }
                }
                Read::SavedAs(dest, r) => self.saved_as(&path, dest, r, is_cur),
                // (something else was opened meanwhile: that stays)
                Read::Reached(c) if self.reaching.as_ref() == Some(&path) => {
                    self.reaching = None;
                    self.ui.osd = None;
                    match c {
                        // (what waited stays while a folder from there is read: it comes back if
                        // that brings nothing)
                        Some(c) => {
                            let waiting = std::mem::take(&mut self.later);
                            self.open_path(c);
                            if self.opening_dir.is_some() {
                                self.later = waiting;
                            } else {
                                // the file was in the folder shown: a change there that waited
                                // for it is listed now
                                for l in waiting {
                                    if let Later::Relist(d) = l {
                                        // (not when open_path lists that folder itself)
                                        if self.list_dir.as_deref() == Some(d.as_path()) && self.opening_dir.is_none() {
                                            self.list_in_background(d, true);
                                        }
                                    }
                                }
                            }
                        }
                        // asked again here, the window would wait as long once more; what
                        // waited for it (the next song) goes on
                        None => {
                            self.osd_text(format!("{} {}", tx("Nicht erreichbar:", "Not reachable:"), util::file_name(&path)), '\u{E783}');
                            self.do_later();
                        }
                    }
                }
                Read::Copied(dib, frame, seq) => {
                    if frame {
                        self.frame_copy = None;
                    }
                    if seq != self.copy_seq {
                        return;
                    }
                    if dib.is_some_and(|d| win::put_dib(self.hwnd, &d)) {
                        self.osd(if frame { tx("Standbild kopiert", "Frame copied") } else { tx("Bild kopiert", "Picture copied") }, '\u{E8C8}');
                    } else {
                        self.osd(tx("Nicht kopiert", "Not copied"), '\u{E783}');
                    }
                }
                Read::FontRead(ok) if is_cur && self.mode == Mode::Doc && matches!(self.doc, Some(Doc::Busy(_))) => {
                    let f = if ok { self.gfx.as_ref().and_then(|g| crate::docs::load_font(&g.dw, &path)) } else { None };
                    match f {
                        Some(f) => {
                            self.doc = Some(Doc::Font(f));
                            self.redraw();
                        }
                        None => self.fail(tx("Diese Schriftdatei kann Windows nicht lesen", "Windows cannot read this font file").into()),
                    }
                }
                Read::Disc(film, seq) if is_cur && seq == self.disc_seq && self.mode == Mode::Doc && matches!(self.doc, Some(Doc::Busy(_))) => {
                    // taken: an older read of the same image coming later starts nothing again
                    self.disc_seq += 1;
                    if let Some(p) = path.to_str().filter(|_| film == Some(false) && self.s.history && !self.in_archive(&path)) {
                        settings::touch_recent(&mut self.recent, p, 0.0, 0.0);
                    }
                    match film {
                        Some(true) => {
                            self.doc = None;
                            self.play_av(util::mpv_name(&path), false);
                        }
                        Some(false) if self.s.archives => self.open_archive(&path),
                        Some(false) => self.fail(tx("Archive zu öffnen ist in den Einstellungen ausgeschaltet", "Opening archives is turned off in the settings").into()),
                        // not read (a NAS that did not answer): never unpacked as files on a guess
                        None => self.fail(tx("Das Abbild ließ sich nicht lesen", "The disc image could not be read").into()),
                    }
                }
                Read::Wallpaper(true) => self.osd(tx("Als Hintergrundbild festgelegt", "Set as desktop background"), '\u{E7F9}'),
                Read::Wallpaper(false) => self.osd(tx("Windows nimmt dieses Bild nicht als Hintergrund", "Windows does not take this picture as background"), '\u{E783}'),
                Read::SaveName(name) => {
                    // (not when something else is shown by now, or the window is closing)
                    if is_cur && unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(self.hwnd).as_bool() } {
                        self.save_as_named(&name);
                    }
                    self.save_asking = false;
                }
                Read::Rows(rows) if is_cur => {
                    self.file_rows = Some((path, util::now(), rows));
                    self.redraw();
                }
                _ => {}
            }
        }
    }

    fn show_font(&mut self, path: &Path) {
        self.stop_player();
        self.svg = None;
        self.mode = Mode::Doc;
        // read once on a worker (a font on a sleeping drive): Windows then reads it from memory
        self.doc = Some(Doc::Busy(tx("Schrift wird gelesen …", "Reading the font …").into()));
        self.read_in_background(path, |p| Read::FontRead(std::fs::read(p).is_ok()));
        self.redraw();
    }

    /// An .iso: a DVD or Blu-ray plays, other files open as an archive.
    fn open_disc(&mut self, path: &Path) {
        self.stop_player();
        self.svg = None;
        self.mode = Mode::Doc;
        self.doc = Some(Doc::Busy(tx("Wird geöffnet …", "Opening …").into()));
        self.disc_seq += 1;
        let seq = self.disc_seq;
        self.read_in_background(path, move |p| Read::Disc(media::iso_read(p).map(|k| k.is_some()), seq));
        self.redraw();
    }

    fn open_model(&mut self, path: &Path) {
        self.stop_player();
        self.svg = None;
        self.mode = Mode::Doc;
        self.doc = Some(Doc::Busy(tx("Modell wird gelesen …", "Reading the model …").into()));
        crate::model::load(path.to_path_buf(), self.model_tx.clone(), self.hwnd, WM_MODEL);
        self.redraw();
    }

    pub fn on_model(&mut self) {
        while let Ok((path, r)) = self.model_rx.try_recv() {
            if self.cur.as_ref().map(|c| &c.path) != Some(&path) || self.mode != Mode::Doc {
                continue;
            }
            match r {
                Ok(mesh) => {
                    self.doc = Some(Doc::Model(ModelView { mesh, gpu: None, failed: false, yaw: MODEL_YAW, pitch: MODEL_PITCH, zoom: 1.0, pan: (0.0, 0.0), spun: util::now() }));
                    self.redraw();
                }
                Err(e) => self.fail(e),
            }
        }
    }

    /// Draws the model into its texture (before the 2D frame starts).
    pub fn render_model(&mut self, g: &crate::gfx::Gfx, now: f64) -> bool {
        if self.mode != Mode::Doc || self.grid.is_some() {
            return false;
        }
        let a = self.view_area();
        let strip = if self.strip_visible() { crate::ui::STRIP_H } else { 0.0 };
        let (w, h) = (((gfx::rw(&a)) * g.scale) as u32, ((a.bottom - strip - crate::ui::TOP_H) * g.scale).max(1.0) as u32);
        let spin = self.s.model_spin && !matches!(self.ui.drag, Drag::Pan { moved: true, .. });
        let Some(Doc::Model(m)) = &mut self.doc else { return false };
        if spin {
            m.yaw += ((now - m.spun).min(0.1) * 0.45) as f32;
        }
        m.spun = now;
        if m.failed {
            return false;
        }
        if m.gpu.as_ref().is_some_and(|x| !x.same_device(&g.d3d)) {
            m.gpu = None;
        }
        if m.gpu.is_none() {
            match crate::model::Gpu::new(&g.d3d, &m.mesh) {
                Ok(x) => m.gpu = Some(x),
                Err(e) => {
                    util::trace(&format!("3D: {}", e.message()));
                    m.failed = true;
                    return false;
                }
            }
        }
        let (yaw, pitch, zoom, pan) = (m.yaw, m.pitch, m.zoom, m.pan);
        if let Some(x) = &mut m.gpu {
            if let Err(e) = x.render(&g.d3d, &g.ctx, w, h, yaw, pitch, zoom, pan) {
                util::trace(&format!("3D: {}", e.message()));
            }
        }
        spin
    }

    // ============================================================ overview

    /// G: all files of the folder as tiles (and back).
    pub fn toggle_grid(&mut self) {
        if self.grid.take().is_some() {
            // a search for equal files ends with it
            self.dup_run.1.store(true, std::sync::atomic::Ordering::Relaxed);
            self.redraw();
            return;
        }
        if self.list.is_empty() || self.mode == Mode::Start {
            return;
        }
        if self.mode == Mode::Player && !self.play.paused && !self.play.still {
            self.toggle_pause();
        }
        self.held = None;
        self.grid = Some(Grid { scroll: 0.0, max: 0.0, sel: self.idx, reveal: true, dupes: None, searched: HashMap::new(), scanning: false, order: Vec::new(), cells: Vec::new(), cols: 1, rows_visible: 1, months: None, place: Place::default(), sel_shown: true, find: Default::default(), finding: false });
        self.redraw();
    }

    /// The overview closes; a search for equal files ends with it.
    pub fn close_grid(&mut self) {
        self.grid = None;
        self.stop_dupes();
    }

    pub fn stop_dupes(&mut self) {
        self.dup_run.1.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn grid_open(&mut self, i: usize) {
        self.close_grid();
        if i < self.list.len() {
            if i != self.idx || self.cur.as_ref().map(|c| &c.path) != Some(&self.list[i].path) {
                self.go_to(i);
            } else if self.held.take().is_some() && self.mode == Mode::Player && self.play.paused {
                // chosen while it waited (see `delete_now`): now it is wanted
                self.toggle_pause();
            }
        }
        self.redraw();
    }

    pub fn grid_size(&mut self, d: i32) {
        let v = (self.s.grid_size as i32 + d).clamp(0, 3) as u8;
        if v != self.s.grid_size {
            self.s.grid_size = v;
            self.s.save();
            // (scrolled away from it, the view stays where it is)
            if let Some(gr) = &mut self.grid {
                gr.reveal = gr.sel_shown;
            }
            self.redraw();
        }
    }

    pub fn grid_dupes(&mut self) {
        let Some(gr) = &mut self.grid else { return };
        if gr.dupes.is_some() || gr.scanning {
            // a search still reading stops (it would read GBs for nothing)
            self.dup_run.1.store(true, std::sync::atomic::Ordering::Relaxed);
            gr.dupes = None;
            gr.scanning = false;
            gr.scroll = 0.0;
            gr.reveal = true;
            self.redraw();
            return;
        }
        gr.scanning = true;
        gr.searched = self.list.iter().map(|e| (e.path.clone(), (e.size, e.mtime))).collect();
        let files: Vec<(PathBuf, u64)> = self.list.iter().filter(|e| e.url_free()).map(|e| (e.path.clone(), e.size)).collect();
        self.dup_run.1.store(true, std::sync::atomic::Ordering::Relaxed);
        self.dup_run = (self.dup_run.0 + 1, Default::default());
        crate::dupes::find(files, self.dup_run.1.clone(), self.dup_run.0, self.dup_tx.clone(), self.hwnd, WM_DUPES);
        self.redraw();
    }

    pub fn on_dupes(&mut self) {
        while let Ok((id, found)) = self.dup_rx.try_recv() {
            let Some(gr) = &mut self.grid else { continue };
            if !gr.scanning || id != self.dup_run.0 {
                continue;
            }
            gr.scanning = false;
            gr.scroll = 0.0;
            let n = found.len();
            // what was chosen may have no tile now: the first one shown is
            let chosen = self.list.get(gr.sel).map(|e| &e.path);
            if !found.iter().flatten().any(|p| Some(p) == chosen)
                && let Some(i) = found.first().and_then(|g| self.list.iter().position(|e| g.contains(&e.path)))
            {
                gr.sel = i;
                // (a menu open for the one before would act on this one)
                self.ui.menu = None;
            }
            gr.reveal = true;
            gr.dupes = Some(found);
            if n == 0 {
                self.osd(tx("Keine doppelten Dateien gefunden", "No equal files found"), '\u{E73E}');
            }
        }
        self.redraw();
    }

    /// Keys in the overview.
    pub fn grid_key(&mut self, k: VIRTUAL_KEY, ctrl: bool) -> bool {
        let Some(gr) = &mut self.grid else { return false };
        let pos = gr.order.iter().position(|&i| i == gr.sel).unwrap_or(0) as i64;
        let n = gr.order.len() as i64;
        let cols = gr.cols.max(1) as i64;
        // up and down go by the rows on screen: a month that ends mid-row would shift the column
        let by_row = |rows: i64| -> i64 {
            let Some(&(c, r)) = gr.cells.get(pos as usize) else { return pos + rows * cols };
            let last = gr.cells.last().map(|x| x.1).unwrap_or(0) as i64;
            let want = (r as i64 + rows).clamp(0, last) as usize;
            if want == r {
                return if rows < 0 { 0 } else { n - 1 };
            }
            // the tile of that row nearest the column (a short row: its last one)
            gr.cells.iter().enumerate().filter(|(_, x)| x.1 == want).min_by_key(|(_, x)| x.0.abs_diff(c)).map(|(i, _)| i as i64).unwrap_or(pos)
        };
        let rows_page = gr.rows_visible.max(1) as i64;
        let to = match k {
            VK_LEFT => pos - 1,
            VK_RIGHT => pos + 1,
            VK_UP => by_row(-1),
            VK_DOWN => by_row(1),
            VK_PRIOR => by_row(-rows_page),
            VK_NEXT => by_row(rows_page),
            VK_HOME => 0,
            VK_END => n - 1,
            VK_RETURN | VK_SPACE => {
                let i = gr.sel;
                if self.list.get(i).is_some_and(|e| self.on_tile(&e.path)) {
                    self.grid_open(i);
                }
                return true;
            }
            VK_ESCAPE | VK_G => {
                self.close_grid();
                self.redraw();
                return true;
            }
            VK_DELETE => {
                self.ask_delete();
                return true;
            }
            VK_OEM_PLUS | VK_ADD => {
                self.grid_size(1);
                return true;
            }
            VK_OEM_MINUS | VK_SUBTRACT => {
                self.grid_size(-1);
                return true;
            }
            VK_F2 => {
                self.ask_rename();
                return true;
            }
            VK_M if ctrl => {
                self.ask_folder();
                return true;
            }
            VK_R if ctrl => {
                self.ask_resize();
                return true;
            }
            VK_Z if ctrl => {
                self.undo_last();
                return true;
            }
            VK_V | VK_X if !ctrl => {
                self.mark(k == VK_V);
                return true;
            }
            VK_F if ctrl => {
                self.grid_search();
                return true;
            }
            VK_D if !ctrl => {
                self.grid_dupes();
                return true;
            }
            // the rest (settings, full screen, info …) works as everywhere
            _ => return false,
        };
        if n > 0 {
            gr.sel = gr.order[to.clamp(0, n - 1) as usize];
            gr.reveal = true;
        }
        self.redraw();
        true
    }

    pub fn model_orbit(&mut self, dx: f32, dy: f32, shift: bool) {
        let k = 2.0 / gfx::rh(&self.full_view_area()).max(100.0);
        if let Some(Doc::Model(m)) = &mut self.doc {
            if shift {
                m.pan.0 += dx * k;
                m.pan.1 -= dy * k;
            } else {
                m.yaw -= dx * 0.008;
                m.pitch = (m.pitch - dy * 0.008).clamp(-1.55, 1.55);
            }
            self.redraw();
        }
    }

    pub fn model_zoom(&mut self, f: f32) {
        if let Some(Doc::Model(m)) = &mut self.doc {
            if f == 0.0 {
                m.zoom = 1.0;
                m.yaw = MODEL_YAW;
                m.pitch = MODEL_PITCH;
                m.pan = (0.0, 0.0);
            } else {
                m.zoom = (m.zoom * f).clamp(0.2, 40.0);
            }
            self.redraw();
        }
    }

    fn open_archive(&mut self, path: &Path) {
        self.stop_player();
        self.svg = None;
        self.mode = Mode::Doc;
        self.doc = Some(Doc::Busy(tx("Archiv wird geöffnet …", "Opening the archive …").into()));
        crate::archive::unpack(path.to_path_buf(), self.arc_tx.clone(), self.hwnd, WM_ARCHIVE);
        self.redraw();
    }

    /// The archive is unpacked: its pictures (and the rest) become the list.
    pub fn on_archive(&mut self) {
        while let Ok((arc, r)) = self.arc_rx.try_recv() {
            // a folder or network file opened meanwhile is on its way: it takes the window,
            // unless it brings nothing
            if self.opening_dir.is_some() || self.reaching.is_some() {
                self.later.push(Later::Archive((arc, r)));
                continue;
            }
            self.archive_done(arc, r);
        }
    }

    fn archive_done(&mut self, arc: PathBuf, r: Result<(PathBuf, Vec<Entry>), String>) {
        if self.cur.as_ref().map(|c| &c.path) != Some(&arc) {
            return;
        }
        match r {
            Ok((dir, list)) => {
                let whole = dir.join(".gimbo-done").exists();
                let Some(first) = list.first().cloned() else {
                    self.fail(tx("In diesem Archiv ist nichts, das sich anzeigen lässt", "There is nothing to show in this archive").into());
                    return;
                };
                // an archive opens at its first page, not at another archive lying in it: that one
                // would open at once, and what lies beside it could not be reached
                let first_at = list.iter().position(|e| !matches!(e.kind, Kind::Archive | Kind::Disc));
                let nested = self.archive.as_ref().is_some_and(|(_, d)| arc.starts_with(d));
                if first_at.is_none() && nested {
                    self.fail(tx("In diesem Archiv sind nur weitere Archive", "There are only more archives in this archive").into());
                    return;
                }
                let idx = first_at.unwrap_or(0);
                let first = list.get(idx).cloned().unwrap_or(first);
                self.close_grid();
                // an archive inside an archive is a copy in the cache itself: the one the user
                // has on the disk stays the place to save next to and to open again
                let arc = match self.archive.take() {
                    Some((outer, d)) if arc.starts_with(&d) => outer,
                    _ => arc,
                };
                self.archive = Some((arc, dir));
                unsafe {
                    let _ = SetTimer(Some(self.hwnd), TIMER_ARCHIVE, 61_000, None);
                }
                self.stop_watching();
                self.set_list(list);
                self.idx = idx;
                self.list_dir = None;
                self.show_entry(first);
                self.prefetch();
                if !whole {
                    self.osd(tx("Archiv unvollständig: nur die lesbaren Seiten", "Archive incomplete: only the readable pages"), '\u{E783}');
                }
            }
            Err(e) => self.fail(e),
        }
    }

    /// The folder being read brought nothing to show: what was held back meanwhile is done now.
    fn do_later(&mut self) {
        for l in std::mem::take(&mut self.later) {
            match l {
                Later::Archive((arc, r)) => self.archive_done(arc, r),
                Later::Next(p) if self.cur.as_ref().is_some_and(|c| c.path == p) && self.play.eof => self.on_eof(),
                Later::Reload(p) if self.cur.as_ref().is_some_and(|c| c.path == p) => self.reload_current(),
                Later::Relist(dir) => self.list_in_background(dir, true),
                _ => {}
            }
        }
    }

    fn show_pdf(&mut self, path: &Path) {
        self.stop_player();
        self.svg = None;
        self.mode = Mode::Doc;
        self.pdf_next += 1;
        // the worker opens it: the window goes on, the pages come with `opened`
        match crate::pdf::open(path.to_path_buf(), self.pdf_next, self.pdf_tx.clone(), self.hwnd, WM_PDF) {
            Ok(pdf) => {
                self.ui.tsel = None;
                self.doc = Some(Doc::Pdf(PdfView { pdf, bmps: HashMap::new(), asked: Default::default(), zoom: 1.0, current: 0, keep: 24, ocr: HashMap::new(), ocr_asked: Default::default(), ocr_told: false, failed: Vec::new(), tries: HashMap::new(), laid: Vec::new() }));
                self.redraw();
            }
            Err(e) => self.pdf_failed(path, e),
        }
    }

    fn pdf_failed(&mut self, path: &Path, e: String) {
        // Windows' preview may still manage (a protected PDF it cannot)
        if self.s.preview_handlers && crate::docs::preview_handler("pdf").is_some() && !e.contains("Kennwort") && !e.contains("password") {
            util::trace(&format!("PDF: {e}, weiter mit der Windows-Vorschau"));
            self.doc = None;
            self.show_preview(path)
        } else {
            self.fail(e);
        }
    }

    /// Pages from the PDF worker become bitmaps.
    pub fn on_pdf_page(&mut self) {
        let mut any = false;
        let mut told = false;
        let mut failed = None;
        let mut retry = false;
        while let Ok(mut p) = self.pdf_rx.try_recv() {
            let Some(Doc::Pdf(v)) = &mut self.doc else { continue };
            if v.pdf.id != p.doc {
                continue;
            }
            match p.opened.take() {
                Some(Ok((pages, sizes))) => {
                    if v.pdf.pages == 0 {
                        util::trace(&format!("PDF geöffnet: {pages} Seiten"));
                    }
                    v.pdf.pages = pages;
                    v.pdf.sizes = sizes;
                    any = true;
                    continue;
                }
                Some(Err(e)) => {
                    failed = Some(e);
                    continue;
                }
                None => {}
            }
            if p.skipped {
                // the worker had newer wishes: the next frame asks again if the page is still in view
                if p.ocr.is_some() {
                    v.ocr_asked.remove(&p.index);
                } else {
                    v.asked.remove(&(p.index, p.width));
                }
                any = true;
                continue;
            }
            if let Some(lines) = p.ocr {
                let words = lines.iter().map(|l| l.words.len()).sum::<usize>();
                v.ocr.insert(p.index, lines);
                if words > 0 && !v.ocr_told {
                    v.ocr_told = true;
                    told = true;
                }
                any = true;
                continue;
            }
            // a page the graphics card has no room for stays asked for at this width a moment:
            // asked again at once it would be rendered again every frame, round and round
            // (so does one Windows could not draw just now, its file away for a moment: no height)
            if let Some(b) = self.gfx.as_ref().filter(|_| p.h > 0).and_then(|g| g.bitmap(p.width, p.h, p.width * 4, &p.pixels, true)) {
                v.asked.remove(&(p.index, p.width));
                // back after a failure: its text may have been read as empty for the same reason
                if v.tries.remove(&(p.index, p.width)).is_some() && v.ocr.get(&p.index).is_some_and(|l| l.is_empty()) {
                    v.ocr.remove(&p.index);
                    v.ocr_asked.remove(&p.index);
                }
                v.bmps.insert(p.index, (p.width, b));
                any = true;
            } else {
                let n = v.tries.entry((p.index, p.width)).or_insert(0);
                *n += 1;
                v.failed.push(((p.index, p.width), util::now() + (2.0 * 2f64.powi(*n - 1)).min(30.0)));
                retry = true;
            }
            // far pages make room (about 24 pages at a time)
            if v.bmps.len() > v.keep {
                let cur = v.current as i64;
                let mut keys: Vec<u32> = v.bmps.keys().copied().collect();
                keys.sort_by_key(|k| -(*k as i64 - cur).abs());
                for k in keys.into_iter().take(v.bmps.len() - v.keep) {
                    v.bmps.remove(&k);
                }
            }
        }
        if let Some(e) = failed {
            if let Some(c) = self.cur.clone() {
                self.pdf_failed(&c.path, e);
            }
            return;
        }
        if retry {
            self.arm_timer();
        }
        if told {
            self.osd(tx("Text erkannt: ziehen markiert, Strg+C kopiert", "Text found: drag to mark, Ctrl+C copies"), '\u{E8E9}');
        }
        if any {
            self.redraw();
        }
    }

    /// Ctrl+C without a mark: the whole text file, or all text found in the PDF so far.
    pub fn copy_all_text(&mut self) {
        let (all, msg) = match &self.doc {
            Some(Doc::Text(t)) => {
                let end = crate::textsel::TPos { line: t.lines.len().saturating_sub(1), ch: usize::MAX };
                (crate::textsel::cut_lines(&t.lines, crate::textsel::TPos { line: 0, ch: 0 }, end, |l| t.num.get(l) == Some(&0)), tx("Ganzer Text kopiert", "Whole text copied").to_string())
            }
            // text is only recognised on pages that were on screen: how many that are is said
            Some(Doc::Pdf(v)) => {
                let (done, all) = (v.ocr.len() as u32, v.pdf.pages);
                let msg = if done < all {
                    format!("{} ({} {done} {} {all})", tx("Erkannter Text kopiert", "Recognised text copied"), tx("Seiten:", "pages:"), tx("von", "of"))
                } else {
                    tx("Erkannter Text kopiert", "Recognised text copied").to_string()
                };
                (v.ocr_lines().into_iter().map(|l| l.1).collect::<Vec<_>>().join("\r\n"), msg)
            }
            _ => return,
        };
        if all.is_empty() {
            self.osd(tx("Noch kein Text erkannt", "No text found yet"), '\u{E8E9}');
            return;
        }
        if self.clip_text(&all) {
            self.osd_text(msg, '\u{E8C8}');
        }
    }

    /// Text to the clipboard; says so when it did not get there.
    pub fn clip_text(&mut self, s: &str) -> bool {
        let ok = win::set_clipboard_text(self.hwnd, s);
        if !ok {
            self.osd(tx("Nicht kopiert, die Zwischenablage ist gerade belegt", "Not copied, the clipboard is busy"), '\u{E783}');
        }
        ok
    }

    /// Reads the text in the picture shown (in the background) and copies it.
    pub fn read_picture_text(&mut self) {
        let Some(c) = &self.cur else { return };
        if c.url.is_some() {
            return;
        }
        let path = c.path.clone();
        let (rot, flip) = (self.rot, self.flip);
        let tx_ = self.ocr_tx.clone();
        let hwnd = self.hwnd.0 as isize;
        self.osd(tx("Text wird erkannt …", "Reading the text …"), '\u{E8E9}');
        let _ = std::thread::Builder::new().name("ocr".into()).spawn(move || {
            unsafe {
                let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            }
            let r = crate::ocr::file_text(&path, rot, flip);
            let _ = tx_.send((path, r));
            unsafe {
                let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_OCR, WPARAM(0), LPARAM(0));
            }
        });
    }

    pub fn on_ocr_text(&mut self) {
        while let Ok((path, r)) = self.ocr_rx.try_recv() {
            // the text of a picture left since does not go to the clipboard
            if self.cur.as_ref().is_none_or(|c| c.path != path) {
                continue;
            }
            match r {
                Ok(t) if t.trim().is_empty() => self.osd(tx("Kein Text im Bild gefunden", "No text found in the picture"), '\u{E8E9}'),
                Ok(t) => {
                    if settings::test_run() {
                        util::trace(&format!("Bildtext: {}", t.replace("\r\n", " | ")));
                    } else if !self.clip_text(&t) {
                        continue;
                    }
                    let n = t.lines().count();
                    self.osd(&format!("{} {}", n, if n == 1 { tx("Zeile Text kopiert", "line of text copied") } else { tx("Zeilen Text kopiert", "lines of text copied") }), '\u{E8C8}');
                }
                Err(m) => self.osd(&m, '\u{E783}'),
            }
        }
    }

    pub fn pdf_zoom(&mut self, f: f32) {
        if let Some(Doc::Pdf(v)) = &mut self.doc {
            // (drawing it keeps the same spot in view)
            v.zoom = if f == 0.0 { 1.0 } else { (v.zoom * f).clamp(0.25, 6.0) };
            let z = v.zoom;
            self.osd_text(format!("{:.0} %", z * 100.0), '\u{E8A3}');
            self.redraw();
        }
    }

    fn show_preview(&mut self, path: &Path) {
        self.stop_player();
        self.svg = None;
        self.mode = Mode::Doc;
        if self.preview_host.is_invalid() {
            self.preview_host = win::preview_host(self.hwnd);
        }
        self.show_preview_host(true);
        let r = self.preview_rect();
        self.preview_last = r;
        unsafe {
            let _ = MoveWindow(self.preview_host, r.left, r.top, r.right - r.left, r.bottom - r.top, true);
        }
        let inner = windows::Win32::Foundation::RECT { left: 0, top: 0, right: r.right - r.left, bottom: r.bottom - r.top };
        let bg = self.bg();
        let colorref = ((bg.b * 255.0) as u32) << 16 | ((bg.g * 255.0) as u32) << 8 | (bg.r * 255.0) as u32;
        let t = util::now();
        let r = crate::docs::Preview::open(path, self.preview_host, inner, colorref);
        // the preview process is waited for in COM's own message loop: a file opened meanwhile
        // (from Explorer, the keys) may already show; this one is then no longer wanted
        if self.cur.as_ref().is_none_or(|c| c.path != path) || self.mode != Mode::Doc || self.doc.is_some() {
            util::trace("Vorschau kam, als schon eine andere Datei gezeigt wurde: verworfen");
            return;
        }
        match r {
            Ok(p) => {
                util::trace(&format!("Windows-Vorschau in {:.0} ms", (util::now() - t) * 1000.0));
                self.doc = Some(Doc::Preview(p));
                // the keys stay with the viewer (a click into the document gives them to it)
                unsafe {
                    let _ = SetFocus(Some(self.hwnd));
                }
                self.redraw();
            }
            Err(e) => {
                self.show_preview_host(false);
                self.fail(e);
            }
        }
    }

    pub fn show_preview_host(&mut self, on: bool) {
        if self.preview_host.is_invalid() || on == self.preview_shown {
            return;
        }
        self.preview_shown = on;
        unsafe {
            let _ = ShowWindow(self.preview_host, if on { SW_SHOWNA } else { SW_HIDE });
        }
    }

    /// Where Windows' preview sits: under the title bar, above the film strip (pixels).
    pub fn preview_rect(&self) -> windows::Win32::Foundation::RECT {
        let a = self.view_area();
        let s = self.dpi_scale();
        let bottom = a.bottom - if self.s.filmstrip && self.list.len() > 1 { crate::ui::STRIP_H } else { 0.0 };
        windows::Win32::Foundation::RECT { left: (a.left * s) as i32, top: (crate::ui::TOP_H * s) as i32, right: (a.right * s) as i32, bottom: (bottom * s).max(crate::ui::TOP_H * s + 1.0) as i32 }
    }

    /// Keeps the preview window in place and out of the way of menus and settings.
    pub fn sync_preview(&mut self) {
        let want = matches!(self.doc, Some(Doc::Preview(_))) && self.mode == Mode::Doc && self.ui.menu.is_none() && !self.ui.settings && self.ui.confirm.is_none() && self.grid.is_none();
        self.show_preview_host(want);
        if want {
            let r = self.preview_rect();
            if r != self.preview_last {
                self.preview_last = r;
                unsafe {
                    let _ = MoveWindow(self.preview_host, r.left, r.top, r.right - r.left, r.bottom - r.top, true);
                }
                if let Some(Doc::Preview(p)) = &self.doc {
                    p.set_rect(windows::Win32::Foundation::RECT { left: 0, top: 0, right: r.right - r.left, bottom: r.bottom - r.top });
                }
            }
        }
    }

    pub fn text_size(&self) -> f32 {
        [12.0, 14.0, 16.0, 18.0][self.s.text_size.min(3) as usize]
    }

    fn doc_lines(&self) -> f32 {
        match &self.doc {
            Some(Doc::Text(t)) => t.lines.len() as f32,
            _ => 0.0,
        }
    }

    /// Sideways, by pixels (limited to what sticks out when drawn).
    pub fn doc_hscroll_by(&mut self, d: f32) {
        self.doc_hscroll = (self.doc_hscroll + d).clamp(0.0, self.doc_hmax);
        self.redraw();
    }

    /// Scrolls text by lines and a font sheet by pixels.
    pub fn doc_scroll_by(&mut self, d: f32) {
        // a long text or PDF read from an archive keeps it in use
        if self.archive.is_some() {
            self.keep_archive();
        }
        let max = match &self.doc {
            // paged into the last line (taller than the window when wrapped): nearly through it
            // (and a step from there stays there instead of jumping back to the line's start)
            Some(Doc::Text(_)) => ((self.doc_lines() - 1.0).max(0.0) + self.last_line_overhang()).max(self.doc_scroll),
            _ => self.doc_max,
        };
        self.doc_scroll = (self.doc_scroll + d).clamp(0.0, max);
        self.redraw();
    }

    /// How far Page Down (or, `up`, Page Up) moves: a window's height.
    /// How far into the last line the text may scroll: a wrapped line taller than the window up
    /// to its end, a short one not at all (else the window would end up empty).
    fn last_line_overhang(&self) -> f32 {
        let Some(Doc::Text(t)) = &self.doc else { return 0.0 };
        let (Some(g), Some(fmt), Some(l)) = (self.gfx.as_ref(), self.ui.tfmt.as_ref(), t.lines.last()) else { return 0.0 };
        if !self.s.text_wrap || l.is_empty() {
            return 0.0;
        }
        let (vt, vb) = self.ui.tview;
        let view = vb - vt - 8.0;
        // (not drawn yet: nothing known about the window)
        if view <= 0.0 {
            return 0.0;
        }
        let full = g.text_height(l, fmt, self.ui.tlay.1, true).max(1.0);
        ((full - view) / full).clamp(0.0, 0.95)
    }

    fn doc_page(&self, up: bool) -> f32 {
        let h = self.size().1 - crate::ui::TOP_H - 40.0;
        match &self.doc {
            Some(Doc::Text(t)) => {
                // as many lines as wholly fit on screen below (or above) the first one (wrapped,
                // one line takes several rows), measured here: keys come faster than frames
                let (vt, vb) = self.ui.tview;
                let view = vb - vt - 8.0;
                let lh = (self.text_size() * 1.5).round();
                let (Some(g), Some(fmt)) = (self.gfx.as_ref(), self.ui.tfmt.as_ref()) else { return (h / lh).floor().max(1.0) };
                if view <= lh {
                    return 1.0;
                }
                let (wrap, tw) = (self.s.text_wrap, self.ui.tlay.1);
                let height = |k: usize| match t.lines.get(k) {
                    Some(l) if wrap && !l.is_empty() => g.text_height(l, fmt, tw, true).max(lh),
                    _ => lh,
                };
                let first = self.doc_scroll as usize;
                let frac = self.doc_scroll.fract();
                let (mut used, mut n) = (0.0, 0.0);
                if up {
                    // first the part of this line above the window
                    if frac > 0.0 {
                        let full = height(first);
                        if full * frac > view {
                            return ((view * 0.9) / full).min(frac);
                        }
                        used = full * frac;
                        n = frac;
                    }
                    for k in (0..first).rev() {
                        let full = height(k);
                        if used + full > view {
                            if n == 0.0 {
                                // one line taller than the window: its last window's worth
                                return ((view * 0.9) / full).min(1.0);
                            }
                            break;
                        }
                        used += full;
                        n += 1.0;
                    }
                    return if n > 0.0 { n } else { 1.0 };
                }
                for k in first..t.lines.len() {
                    let full = height(k);
                    let (part, count) = if k == first { (full * (1.0 - frac), 1.0 - frac) } else { (full, 1.0) };
                    if used + part > view {
                        if k == first {
                            // one line taller than the window: a window at a time through it
                            return ((view * 0.9) / full).min(1.0 - frac).max(0.05);
                        }
                        break;
                    }
                    used += part;
                    n += count;
                }
                if n > 0.0 { n } else { 1.0 }
            }
            _ => h * 0.9,
        }
    }

    /// Page up or down: to the top of the previous or next page.
    fn pdf_page_step(&mut self, d: i32) {
        let tops = self.pdf_tops();
        let s = self.doc_scroll + 1.0;
        let target = if d > 0 { tops.iter().copied().find(|&t| t > s) } else { tops.iter().rev().copied().find(|&t| t < s - 2.0) };
        if let Some(t) = target {
            self.doc_scroll = t.clamp(0.0, self.doc_max);
        } else if d > 0 {
            self.doc_scroll = self.doc_max;
        } else {
            self.doc_scroll = 0.0;
        }
        self.redraw();
    }

    /// Where each PDF page starts (scroll position) at the current width and zoom.
    pub fn pdf_tops(&self) -> Vec<f32> {
        let Some(Doc::Pdf(v)) = &self.doc else { return Vec::new() };
        let pw = self.pdf_page_w(v.zoom);
        let mut y = 0.0;
        v.pdf.sizes.iter().map(|(w, h)| {
            let t = y;
            y += pw * h / w.max(1.0) + crate::ui::PDF_GAP;
            t
        }).collect()
    }

    pub fn pdf_page_w(&self, zoom: f32) -> f32 {
        let a = self.view_area();
        ((gfx::rw(&a) - 48.0).min(1000.0) * zoom).max(80.0)
    }

    pub fn change_text_size(&mut self, d: i32) {
        let v = (self.s.text_size as i32 + d).clamp(0, 3) as u8;
        if v != self.s.text_size {
            self.s.text_size = v;
            self.s.save();
            self.osd_text(format!("{} {:.0} pt", tx("Schriftgröße", "Text size"), self.text_size()), '\u{E8E9}');
        }
    }

    /// Keys of text and font views; false: not handled here.
    fn doc_key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        // still being read: paging goes on to the next file; keys that mean something else in
        // the text (start, end, up, down, copy, mark all) do nothing yet instead of leaving it
        // (a text only: a model, font or archive on its way takes these keys as it will once open)
        let text = self.cur.as_ref().is_some_and(|c| c.kind == Kind::Text);
        if self.mode == Mode::Doc && text && matches!(self.doc, Some(Doc::Busy(_))) {
            return match k {
                VK_HOME | VK_END | VK_UP | VK_DOWN => true,
                VK_C | VK_A => ctrl && !shift,
                _ => false,
            };
        }
        if self.mode != Mode::Doc || matches!(self.doc, Some(Doc::Preview(_)) | None) {
            return false;
        }
        if matches!(self.doc, Some(Doc::Model(_))) {
            match k {
                VK_UP => self.model_orbit(0.0, -40.0, false),
                VK_DOWN => self.model_orbit(0.0, 40.0, false),
                VK_OEM_PLUS | VK_ADD => self.model_zoom(1.25),
                VK_OEM_MINUS | VK_SUBTRACT => self.model_zoom(0.8),
                VK_0 | VK_NUMPAD0 => self.model_zoom(0.0),
                VK_SPACE => {
                    self.s.model_spin = !self.s.model_spin;
                    self.s.save();
                }
                _ => return false,
            }
            self.redraw();
            return true;
        }
        if matches!(self.doc, Some(Doc::Pdf(_))) {
            match k {
                VK_UP => self.doc_scroll_by(-60.0),
                VK_DOWN => self.doc_scroll_by(60.0),
                VK_PRIOR => self.pdf_page_step(-1),
                VK_NEXT | VK_SPACE => self.pdf_page_step(1),
                VK_HOME if !ctrl => self.doc_scroll_by(-1e9),
                VK_END if !ctrl => self.doc_scroll_by(1e9),
                VK_OEM_PLUS | VK_ADD => self.pdf_zoom(1.25),
                VK_OEM_MINUS | VK_SUBTRACT => self.pdf_zoom(0.8),
                VK_0 | VK_NUMPAD0 if ctrl => self.pdf_zoom(0.0),
                // (Strg+Umschalt+C copies the path, as everywhere)
                VK_C if ctrl && !shift && !self.copy_selection() => self.copy_all_text(),
                VK_C if ctrl && !shift => {}
                VK_A if ctrl && !shift => _ = self.select_all(),
                VK_ESCAPE if self.ui.tsel.is_some() => self.ui.tsel = None,
                _ => return false,
            }
            self.redraw();
            return true;
        }
        let line = if matches!(self.doc, Some(Doc::Text(_))) { 1.0 } else { 40.0 };
        match k {
            VK_UP => self.doc_scroll_by(-line),
            VK_DOWN => self.doc_scroll_by(line),
            VK_PRIOR => self.doc_scroll_by(-self.doc_page(true)),
            VK_NEXT | VK_SPACE => self.doc_scroll_by(self.doc_page(false)),
            VK_HOME if !ctrl => self.doc_scroll_by(-1e9),
            VK_END if !ctrl => self.doc_scroll_by(1e9),
            VK_OEM_PLUS | VK_ADD if matches!(self.doc, Some(Doc::Text(_))) => self.change_text_size(1),
            VK_OEM_MINUS | VK_SUBTRACT if matches!(self.doc, Some(Doc::Text(_))) => self.change_text_size(-1),
            VK_W if !ctrl && matches!(self.doc, Some(Doc::Text(_))) => {
                self.s.text_wrap = !self.s.text_wrap;
                self.s.save();
                self.osd(if self.s.text_wrap { tx("Zeilen umbrechen", "Wrap lines") } else { tx("Zeilen nicht umbrechen", "Don't wrap lines") }, '\u{E751}');
            }
            VK_C if ctrl && !shift => {
                if !self.copy_selection() {
                    self.copy_all_text();
                }
            }
            VK_A if ctrl && !shift => _ = self.select_all(),
            VK_ESCAPE if self.ui.tsel.is_some() => self.ui.tsel = None,
            _ => return false,
        }
        self.redraw();
        true
    }

    /// The file in the program Windows opens it with.
    /// The chosen tile while the overview is open: the menu's file actions are about it.
    pub fn grid_target(&self) -> Option<PathBuf> {
        let gr = self.grid.as_ref()?;
        self.list.get(gr.sel).filter(|e| e.url_free() && self.on_tile(&e.path)).map(|e| e.path.clone())
    }

    /// Whether the overview has a tile for this file (of equal files it shows nothing else).
    fn on_tile(&self, path: &Path) -> bool {
        let Some(gr) = &self.grid else { return false };
        if !self.found(&gr.find_words(), path) {
            return false;
        }
        gr.dupes.as_ref().is_none_or(|d| dupe_shown(d, path, |p| self.list.iter().any(|e| e.path == *p && gr.as_searched(e))))
    }

    /// Whether a file has all these words in its name (with subfolders: or in its folder's).
    pub fn found(&self, words: &[String], path: &Path) -> bool {
        if words.is_empty() {
            return true;
        }
        let name = self.short_name(path).to_lowercase();
        words.iter().all(|w| name.contains(w.as_str()))
    }

    /// The name, for a file in a subfolder of the list with that before it.
    pub fn short_name(&self, path: &Path) -> String {
        match (&self.list_dir, path.parent()) {
            (Some(d), Some(p)) if self.s.subfolders && p != d => path.strip_prefix(d).map(|r| r.to_string_lossy().replace('\\', " \\ ")).unwrap_or_else(|_| util::file_name(path)),
            _ => util::file_name(path),
        }
    }

    /// Ctrl+F: the search field of the overview (which opens for that).
    pub fn grid_search(&mut self) {
        if self.grid.is_none() {
            self.toggle_grid();
        }
        if let Some(gr) = &mut self.grid {
            gr.finding = true;
            (gr.find.anchor, gr.find.caret) = (0, gr.find.text.len());
            self.redraw();
        }
    }

    /// Other words: the best tile left is chosen, from the top.
    pub fn find_changed(&mut self) {
        let Some(gr) = &self.grid else { return };
        let words = gr.find_words();
        let sel = if self.list.get(gr.sel).is_some_and(|e| self.found(&words, &e.path)) { None } else { self.list.iter().position(|e| self.found(&words, &e.path)) };
        if let Some(gr) = &mut self.grid {
            gr.sel = sel.unwrap_or(gr.sel);
            gr.scroll = 0.0;
            gr.reveal = true;
            gr.place = Place::default();
        }
        self.redraw();
    }

    /// A key while words are typed; false: it is the overview's.
    fn find_key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        if self.ui.menu.is_some() || self.ui.settings || self.ui.asking() {
            return false;
        }
        let Some(gr) = self.grid.as_mut().filter(|g| g.finding) else { return false };
        if alt_gr(ctrl) {
            return true;
        }
        match k {
            VK_ESCAPE if !gr.find.text.is_empty() => {
                gr.find = Default::default();
                self.find_changed();
            }
            VK_ESCAPE => {
                gr.finding = false;
                self.redraw();
            }
            // on to the tiles, or open the one chosen
            VK_DOWN | VK_TAB => {
                gr.finding = false;
                self.redraw();
            }
            VK_RETURN if !self.key_repeat => {
                gr.finding = false;
                return self.grid_key(k, false);
            }
            // (Strg+, and the like go on as everywhere)
            _ if ctrl && !matches!(k, VK_A | VK_C | VK_X | VK_V | VK_LEFT | VK_RIGHT | VK_BACK | VK_DELETE | VK_HOME | VK_END | VK_INSERT) => return false,
            _ => match gr.find.key(k, ctrl, shift) {
                crate::field::Did::Copy(t) => _ = self.clip_text(&t),
                crate::field::Did::Cut(t) => {
                    self.clip_text(&t);
                    self.find_changed();
                }
                crate::field::Did::Paste => {
                    if let (Some(t), Some(gr)) = (win::clipboard_text(self.hwnd), &mut self.grid) {
                        gr.find.insert(&t, 100);
                        self.find_changed();
                    }
                }
                crate::field::Did::Changed => self.find_changed(),
                crate::field::Did::Moved => self.redraw(),
                // F keys work as everywhere; a letter comes as a character
                crate::field::Did::Nothing => return !(VK_F1.0..=VK_F24.0).contains(&k.0),
            },
        }
        true
    }

    pub fn open_external(&mut self) {
        let target = if self.grid.is_some() { self.grid_target() } else { self.cur.as_ref().filter(|c| c.url.is_none()).map(|c| c.path.clone()) };
        if let Some(p) = target {
            // a file from an archive is a copy in the cache: changed there, the work would be gone
            // with it in a few days, so the other program cannot save over it
            let copy = self.in_archive(&p);
            if copy {
                if let Ok(m) = std::fs::metadata(&p) {
                    let mut r = m.permissions();
                    r.set_readonly(true);
                    let _ = std::fs::set_permissions(&p, r);
                }
            }
            match util::open_file_safely(&p) {
                Err(true) => self.osd(tx("Diese Datei würde ein Programm starten: nicht geöffnet", "This file would run a program: not opened"), '\u{E7BA}'),
                Ok(()) if copy => self.osd(tx("Kopie aus dem Archiv, schreibgeschützt: Änderungen unter neuem Namen speichern", "A copy from the archive, read-only: save changes under a new name"), '\u{E72E}'),
                _ => {}
            }
        }
    }

    /// The info panel is wider when it shows all details.
    pub fn info_w(&self) -> f32 {
        if self.s.info_all { INFO_W + 60.0 } else { INFO_W }
    }

    /// Shift+I or the panel's heading: all details on or off.
    pub fn toggle_info_all(&mut self) {
        self.s.info_all = !self.s.info_all;
        if self.s.info_all && !self.s.info_panel {
            self.s.info_panel = true;
        }
        self.s.save();
        self.after_layout_change();
    }

    /// Starts reading the details of the current file once.
    pub fn want_details(&mut self) {
        let Some(c) = &self.cur else { return };
        if c.url.is_some() || self.details_asked.as_ref() == Some(&c.path) {
            return;
        }
        let path = c.path.clone();
        self.details_asked = Some(path.clone());
        if let Ok(mut g) = self.details.lock() {
            *g = Some((path.clone(), None));
        }
        crate::details::fetch(path, self.details.clone(), self.hwnd, WM_DETAILS);
    }

    /// A checksum still being worked out is given up: it would read a large file to its end and
    /// hold it open (a stick could not be removed). A finished one stays, one that could not be
    /// read may be asked for again. (Not in
    /// `leave_current`, which also runs every minute while a film plays, to keep its place.)
    pub fn drop_checksum(&mut self) {
        if let Ok(mut g) = self.checksum.lock() {
            if g.as_ref().is_some_and(|(_, sum)| sum.as_ref().is_none_or(|s| s == crate::details::unreadable())) {
                *g = None;
            }
        }
    }

    /// The current file has other content now: its checksum and details are read anew.
    fn forget_content(&mut self) {
        if let Ok(mut g) = self.checksum.lock() {
            *g = None;
        }
        self.details_asked = None;
        self.file_rows = None;
    }

    /// SHA-256 of the current file, on request (it reads the whole file).
    pub fn start_checksum(&mut self) {
        let Some(c) = &self.cur else { return };
        if c.url.is_some() {
            return;
        }
        let path = c.path.clone();
        if let Ok(mut g) = self.checksum.lock() {
            if g.as_ref().is_some_and(|(p, _)| *p == path) {
                return;
            }
            *g = Some((path.clone(), None));
        }
        crate::details::checksum(path, self.checksum.clone(), self.hwnd, WM_DETAILS);
        self.redraw();
    }

    /// K: pins this picture on the right; the arrows browse the others on the left.
    pub fn toggle_compare(&mut self) {
        if self.compare.take().is_some() {
            self.osd(tx("Vergleich beendet", "Comparison ended"), '\u{E89F}');
            self.reset_view(true);
            return;
        }
        if self.mode != Mode::Picture {
            return;
        }
        let Some(c) = self.cur.clone() else { return };
        let Some(p) = self.cur_pic() else { return };
        let Some(bmp) = p.bmp.clone() else { return };
        self.compare = Some(Compare { name: c.name.clone(), path: c.path.clone(), bmp: Some(bmp), asked_again: false, w: p.full_w, h: p.full_h, rot: self.rot, flip: self.flip });
        self.reset_view(true);
        self.osd(&match crate::keys::shown(&self.s, "K") {
            k if k.is_empty() => tx("Vergleich: Pfeiltasten wählen das andere Bild", "Compare: arrows pick the other picture").to_string(),
            k => format!("{} · {k} {}", tx("Vergleich: Pfeiltasten wählen das andere Bild", "Compare: arrows pick the other picture"), tx("beendet", "ends")),
        }, '\u{E89F}');
        // straight to the next picture, so there are two to see
        if let Some(i) = (1..self.list.len()).map(|d| (self.idx + d) % self.list.len()).find(|&i| self.list[i].kind == Kind::Image) {
            self.go_to(i);
        }
    }

    // ============================================================ opening

    pub fn open_arg(&mut self, arg: impl AsRef<OsStr>) {
        self.reaching = None;
        let arg = arg.as_ref();
        let text = arg.to_string_lossy();
        if media::is_url(&text) {
            self.open_url(text.into_owned());
        } else if util::on_network(&text) {
            // a sleeping NAS takes seconds to answer: woken by a worker, the window goes on;
            // what is opened now wins over a folder still being read
            // (what waits for it stays: a song that ended, an archive unpacked; it goes on if the
            // network file does not come)
            self.reaching = Some(PathBuf::from(arg));
            self.opening_dir = None;
            self.osd(tx("Wird geöffnet …", "Opening …"), '\u{E8B7}');
            // said again while it takes (a NAS may need a quarter of a minute to wake)
            unsafe {
                let _ = SetTimer(Some(self.hwnd), TIMER_LISTING, 1000, None);
            }
            self.read_in_background(Path::new(arg), |p| {
                // asked once: not there or not allowed is said by opening it as usual; only a
                // network that does not answer is said here (asked again, the window would wait
                // as long once more)
                let r = match std::fs::canonicalize(p) {
                    Ok(c) => Some(keep_drive(p, strip_verbatim(&c))),
                    Err(e) if e.raw_os_error().is_some_and(|e| matches!(e, 51 | 53 | 55 | 59 | 64 | 67 | 121 | 1201 | 1222 | 1231 | 1232 | 2250)) => None,
                    Err(_) => Some(p.to_path_buf()),
                };
                Read::Reached(r)
            });
        } else {
            self.open_path(canonical(arg));
        }
    }

    /// At the start: a picture being decoded already (`early`) is opened at once, also from the
    /// network, so the window shows it instead of the start page first; anything else on the
    /// network is reached by a worker, the window comes up meanwhile.
    pub fn open_arg_now(&mut self, arg: &OsStr, early: bool) {
        let text = arg.to_string_lossy();
        if util::on_network(&text) && !early {
            self.open_arg(arg);
        } else if media::is_url(&text) {
            self.open_url(text.into_owned());
        } else {
            self.open_path(canonical(arg));
        }
    }

    pub fn open_url(&mut self, url: String) {
        self.close_grid();
        // a document shown (its preview holds the file) and a live photo's film end here
        self.close_doc();
        self.live = None;
        self.live_playing = false;
        self.reaching = None;
        crate::archive::stop();
        self.archive = None;
        self.opening_dir = None;
        self.later.clear();
        self.leave_current();
        self.drop_checksum();
        self.end_clicks();
        // a text or 3D model still being read is not wanted any more
        crate::docs::TEXT_WANTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.set_list(Vec::new());
        self.list_dir = None;
        self.cur = Some(Cur {
            path: PathBuf::from(&url),
            url: Some(url.clone()),
            kind: Kind::Video,
            name: url.clone(),
            size: 0,
            mtime: 0,
            opened: util::now(),
        });
        self.play_av(url, false);
    }

    /// Opens a file (its folder becomes the list) or the first media file of a folder.
    pub fn open_path(&mut self, path: PathBuf) {
        if self.closing {
            return;
        }
        // whatever is opened now wins over a network path still being reached
        self.reaching = None;
        // (the archive shown stays marked as such until something else is shown: a folder opened
        // from it may bring nothing, and its pages must stay protected meanwhile)
        // whatever is opened now wins over a folder still being read
        self.opening_dir = None;
        self.later.clear();
        // a shortcut opens what it points to
        if util::ext_lower(&path) == "lnk" {
            if let Some(t) = crate::docs::resolve_link(&path) {
                // one step only: two shortcuts pointing at each other must not go round forever
                // (a target on the network is reached by a worker: asked here, a sleeping NAS
                // would hold up the window)
                if t != path && util::ext_lower(&t) != "lnk" && util::on_network(&t.to_string_lossy()) {
                    return self.open_arg(&t);
                }
                if t != path && t.exists() && util::ext_lower(&t) != "lnk" {
                    return self.open_path(t);
                }
            }
        }
        if path.is_dir() && media::disc(&path).is_some() {
            let e = media::Entry::new(path.clone(), Kind::Video, 0, 0);
            self.close_grid();
            self.archive = None;
            self.set_list(vec![e.clone()]);
            self.idx = 0;
            self.list_dir = None;
            self.show_entry(e);
            return;
        }
        if path.is_dir() {
            // read by a worker (a large folder or a network drive takes long): the window goes on,
            // and says so after a moment
            self.opening_dir = Some(path.clone());
            self.list_in_background(path, false);
            unsafe {
                let _ = SetTimer(Some(self.hwnd), TIMER_LISTING, 300, None);
            }
            return;
        }
        // the overview goes with the list it shows: its choice and its groups of equal files
        // would belong to other files (Del would take one that is not on screen)
        self.close_grid();
        self.archive = None;
        let dir = path.parent().map(Path::to_path_buf);
        let same_dir = dir.is_some() && dir == self.list_dir;
        if same_dir {
            if let Some(i) = self.list.iter().position(|e| e.path == path) {
                self.idx = i;
                let e = self.list[i].clone();
                self.show_entry(e);
                return;
            }
        }
        let entry = media::entry_for(&path);
        self.set_list(vec![entry.clone()]);
        self.idx = 0;
        self.list_dir = None;
        self.show_entry(entry);
        // the folder comes from a worker: a picture is on screen before a large folder is read
        if let Some(dir) = dir {
            self.list_in_background(dir, false);
        }
    }

    /// `again`: the folder is listed anew, and a list that broke off would lose the rest of it
    /// (none is sent then; a first listing shows what it got).
    pub fn list_in_background(&mut self, dir: PathBuf, again: bool) {
        let tx = self.list_tx.clone();
        let sort = self.s.sort;
        let hwnd = self.hwnd.0 as isize;
        let tree = self.s.subfolders && !from_cache(&dir);
        if tree {
            // one still reading another place stops
            media::TREE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        std::thread::spawn(move || {
            let t = util::now();
            let list = match media::list_wanted(&dir, sort, tree) {
                Some(Ok(l)) => l,
                Some(Err(l)) if !again => l,
                _ => return,
            };
            util::trace(&format!("Ordner gelesen: {} Dateien in {:.1} ms", list.len(), (util::now() - t) * 1000.0));
            let _ = tx.send((dir, list));
            unsafe {
                let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_LISTED, WPARAM(0), LPARAM(0));
            }
        });
    }

    /// What the list holds was set otherwise: its folder is read again, or the one being opened.
    pub fn list_anew(&mut self) {
        match self.opening_dir.clone() {
            Some(d) if d.to_string_lossy().starts_with("|drop|") => {}
            Some(d) => self.list_in_background(d, false),
            None => {
                if let Some(d) = self.list_dir.clone() {
                    self.list_in_background(d, true);
                }
            }
        }
    }

    /// The subfolders were switched on or off: the list is made anew, around the file shown.
    pub fn subfolders_switched(&mut self) {
        media::TREE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // a folder being opened just now is read anew (what reads it has stopped)
        if let Some(d) = self.opening_dir.clone() {
            if !d.to_string_lossy().starts_with("|drop|") {
                self.list_in_background(d, false);
            }
            return;
        }
        // (a file just opened: its folder is still on its way)
        let first = self.cur.as_ref().filter(|c| c.url.is_none() && self.list.len() == 1).and_then(|c| c.path.parent()).map(Path::to_path_buf);
        let Some(dir) = self.list_dir.clone().or(first).filter(|_| self.archive.is_none()) else { return };
        let own = self.cur.as_ref().and_then(|c| c.path.parent()).map(Path::to_path_buf);
        let dir = if self.s.subfolders { dir } else { own.unwrap_or(dir) };
        // (watched again, the other way, once the list is there)
        self.watched = None;
        self.release_watch();
        self.watch_gen.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.list_in_background(dir, false);
        self.redraw();
    }

    /// A folder that is read for long: the message stays until it is there.
    pub fn on_listing_timer(&mut self) {
        let what = if self.reaching.is_some() {
            Some(tx("Wird geöffnet …", "Opening …"))
        } else if self.opening_dir.is_some() {
            Some(tx("Ordner wird gelesen …", "Reading the folder …"))
        } else {
            None
        };
        if let Some(what) = what {
            self.osd(what, '\u{E8B7}');
            unsafe {
                let _ = SetTimer(Some(self.hwnd), TIMER_LISTING, 1000, None);
            }
        } else {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_LISTING);
            }
        }
    }

    /// The file of the chosen overview tile (its list index changes with the list).
    pub fn grid_chosen(&self) -> Option<PathBuf> {
        self.grid.as_ref().and_then(|g| self.list.get(g.sel)).map(|e| e.path.clone())
    }

    /// After the list changed: the same file stays chosen (gone: the tile now at its place).
    pub fn grid_choose(&mut self, path: Option<PathBuf>) {
        let n = self.list.len();
        let i = path.as_ref().and_then(|p| self.list.iter().position(|e| e.path == *p));
        if let Some(g) = self.grid.as_mut() {
            // a menu open for a file that is gone would act on the one after it
            if path.is_some() && i.is_none() {
                self.ui.menu = None;
            }
            g.sel = i.unwrap_or(g.sel).min(n.saturating_sub(1));
        }
    }

    /// Reading is over: the waiting note goes.
    fn end_listing(&mut self) {
        self.opening_dir = None;
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_LISTING);
        }
        if self.ui.osd.as_ref().is_some_and(|o| o.1 == '\u{E8B7}') {
            self.ui.osd = None;
        }
    }

    /// The folder opened as such is read: its first file is shown.
    fn opened_folder(&mut self, dir: PathBuf, mut list: Vec<media::Entry>) {
        self.end_listing();
        crate::media::sort_entries(&mut list, self.s.sort);
        if !self.s.browse_docs && list.iter().any(|e| e.kind.is_media()) {
            list.retain(|e| e.kind.is_media());
        }
        if let Some(first) = list.first().cloned() {
            self.close_grid();
            self.archive = None;
            self.set_list(list);
            self.watch(&dir);
            self.list_dir = Some(dir);
            self.idx = 0;
            self.show_entry(first);
        } else {
            self.osd(tx("Keine Bilder, Videos oder Musik in diesem Ordner", "No pictures, videos or music in this folder"), '\u{E783}');
            self.do_later();
        }
        self.redraw();
    }

    pub fn on_listed(&mut self) {
        while let Ok((dir, list)) = self.list_rx.try_recv() {
            if self.opening_dir.as_ref() == Some(&dir) {
                if dir.to_string_lossy().starts_with("|drop|") {
                    self.opened_many(list);
                } else {
                    self.opened_folder(dir, list);
                }
                continue;
            }
            let Some(cur) = &self.cur else { continue };
            if !(cur.path.parent() == Some(dir.as_path()) || (self.s.subfolders && cur.path.starts_with(&dir))) {
                continue;
            }
            // files dropped together are a list of their own: a folder read before does not
            // replace it
            if self.own_list() {
                continue;
            }
            // a folder opened meanwhile is being read (or a network file is on its way): the old
            // one is listed again only if that one brings nothing
            if self.opening_dir.is_some() || self.reaching.is_some() {
                if !self.later.iter().any(|l| matches!(l, Later::Relist(d) if *d == dir)) {
                    self.later.push(Later::Relist(dir));
                }
                continue;
            }
            let (cur_path, ck) = (cur.path.clone(), cur.kind);
            let mut list = list;
            // (read before the subfolders were switched off)
            if !self.s.subfolders {
                list.retain(|e| e.path.parent() == Some(dir.as_path()));
            }
            // the watcher lists in the order of its start: the order chosen since counts
            crate::media::sort_entries(&mut list, self.s.sort);
            if !self.s.browse_docs {
                // texts, PDFs and fonts only among their own kind; a folder of documents opened as
                // such shows all of them, and goes on to
                let all_docs = !ck.is_media() && !self.list.iter().any(|e| e.kind.is_media()) && self.list.iter().any(|e| e.kind != ck);
                list.retain(|e| e.kind.is_media() || e.path == cur_path || (!ck.is_media() && (all_docs || e.kind == ck)));
            }
            let mut found = list.iter().position(|e| e.path == cur_path);
            let mut gone = false;
            // the only file of the folder was deleted outside: nothing is left to show
            if list.is_empty() && self.list.iter().any(|o| o.path == cur_path) && !cur_path.exists() && dir.is_dir() {
                self.leave_current();
                self.stop_player();
                self.close_doc();
                self.close_grid();
                self.pics.clear();
                self.list.clear();
                self.idx = 0;
                self.cur = None;
                self.mode = Mode::Start;
                self.redraw();
                continue;
            }
            // only a file that was in the list and is gone now (a hidden file, one of an unknown
            // kind or one written in other letters is simply not listed)
            let left = found.is_none() && !list.is_empty() && self.list.iter().any(|o| o.path == cur_path) && !cur_path.exists();
            if left {
                // renamed outside: the one new file of the same kind takes its place
                let old: std::collections::HashSet<&PathBuf> = self.list.iter().map(|o| &o.path).collect();
                let new: Vec<usize> = (0..list.len()).filter(|&i| !old.contains(&list[i].path)).collect();
                if let &[i] = &new[..] {
                    // a rename keeps size and time; a new file arriving as the old one goes does not
                    // (compared with the last listing too: a file saved meanwhile has new ones)
                    let (size, mtime) = (list[i].size, list[i].mtime);
                    let same = self.cur.as_ref().is_some_and(|c| c.size == size && c.mtime == mtime)
                        || self.list.iter().any(|o| o.path == cur_path && o.size == size && o.mtime == mtime);
                    if list[i].kind == ck && same {
                        let to = list[i].path.clone();
                        // (what is being read of it comes under the old name and is not taken)
                        for p in self.pics.iter_mut().filter(|p| p.path == cur_path) {
                            p.renamed(&to);
                        }
                        if let Some(c) = &mut self.cur {
                            c.name = to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                            c.path = to;
                        }
                        found = Some(i);
                        // still being read under the old name: read again under the new one
                        // (a Windows preview still starting is dropped under the old name: shown again)
                        gone = matches!(self.doc, Some(Doc::Busy(_)))
                            || (self.mode == Mode::Svg && self.svg.is_none())
                            || (self.mode == Mode::Doc && self.doc.is_none())
                            || (self.mode == Mode::Picture && self.cur_pic().is_none_or(|p| p.bmp.is_none()))
                            || self.turning.as_ref() == Some(&cur_path);
                    }
                }
                if found.is_none() {
                    // deleted outside: the file after it is shown
                    found = Some(self.idx.min(list.len() - 1));
                    gone = true;
                }
            }
            // changed outside (saved in another program, turned in another window): what was read
            // of it is old; the shown picture is read again (not a playing video or a document)
            let old: HashMap<&PathBuf, (u64, u64)> = self.list.iter().map(|o| (&o.path, (o.size, o.mtime))).collect();
            let changed: Vec<PathBuf> = list.iter().filter(|e| old.get(&e.path).is_some_and(|&v| v != (e.size, e.mtime))).map(|e| e.path.clone()).collect();
            // a file new in a folder already read: a thumbnail of its name is of one deleted since
            if self.list_dir.as_ref() == Some(&dir) {
                let new: std::collections::HashSet<&PathBuf> = list.iter().map(|e| &e.path).filter(|p| !old.contains_key(p)).collect();
                if !new.is_empty() {
                    self.thumb_cache.retain(|(p, _), _| !new.contains(p));
                }
            }
            drop(old);
            for p in &changed {
                self.thumb_cache.retain(|(x, _), _| x != p);
                if *p == cur_path {
                    self.forget_content();
                }
                let busy = self.turning.as_ref() == Some(p) || self.saving_as.as_ref() == Some(p);
                // a picture shown as an error (it was read while still being copied) or through mpv
                // counts as well: complete now, it is read again
                let picture = matches!(self.mode, Mode::Picture | Mode::Svg)
                    || (self.cur.as_ref().is_some_and(|c| c.kind.is_image()) && (self.mode == Mode::Failed || (self.mode == Mode::Player && self.play.still)));
                if *p == cur_path && (busy || !picture) {
                    continue;
                }
                self.pics.retain(|x| x.path != *p);
                if *p == cur_path && !gone && found.is_some() {
                    util::trace(&format!("außen geändert, neu gelesen: {}", p.display()));
                    gone = true;
                }
            }
            if let Some(i) = found {
                self.idx = i;
                let chosen = self.grid_chosen();
                self.set_list(list);
                self.grid_choose(chosen);
                self.watch(&dir);
                self.list_dir = Some(dir);
                // neighbours only once the current picture is there: it gets every core first
                if self.mode != Mode::Picture || self.cur_pic().is_some_and(|p| p.bmp.is_some()) {
                    self.prefetch();
                }
                // a folder with videos or music: get the player ready while the picture is shown
                // (only once the window is seen: loading the library holds the loader lock)
                if self.list.iter().any(|e| e.kind.is_av()) {
                    self.mpv_preload = true;
                    self.arm_timer();
                }
                if gone {
                    let e = self.list[i].clone();
                    self.hold_next(i);
                    self.show_entry(e);
                }
                self.redraw();
            }
        }
    }

    /// Whether the list was put together by the user (files dropped together), not by a folder.
    pub fn own_list(&self) -> bool {
        self.list_dir.is_none() && self.archive.is_none() && self.list.len() > 1
    }

    pub fn go(&mut self, delta: i64) {
        let n = self.list.len() as i64;
        if n <= 1 {
            if n == 1 {
                self.osd(tx("Nur diese Datei im Ordner", "Only this file in the folder"), '\u{E946}');
            }
            return;
        }
        let mut i = self.idx as i64 + delta;
        if i < 0 || i >= n {
            if !self.s.wrap_around {
                self.osd(
                    if i < 0 { tx("Erste Datei im Ordner", "First file in the folder") } else { tx("Letzte Datei im Ordner", "Last file in the folder") },
                    '\u{E946}',
                );
                return;
            }
            i = i.rem_euclid(n);
        }
        self.go_to(i as usize);
    }

    pub fn go_to(&mut self, i: usize) {
        if i >= self.list.len() || self.closing {
            return;
        }
        self.idx = i;
        let e = self.list[i].clone();
        self.show_entry(e);
    }

    /// Stores where a video was left and stops what plays.
    fn leave_current(&mut self) {
        if let Some(cur) = &self.cur {
            // (not one from an archive: its unpacked copy goes away with the cache)
            // (nor a stopped one: its place was kept as it stopped)
            if self.mode == Mode::Player && !self.play.still && self.play.loaded && !self.play.stopped && !from_cache(&cur.path) {
                let key = recent_key(cur);
                let list = self.play.entries > 1;
                let pos = if self.play.eof || list { 0.0 } else { self.play.time };
                if let Some(key) = key.filter(|_| self.s.history && (self.play.duration >= 60.0 || cur.url.is_some() || list)) {
                    let tracks = if self.s.remember_tracks && !list { self.chosen_tracks() } else { (0, 0) };
                    settings::touch_recent_tracks(&mut self.recent, &key, pos, self.play.duration, tracks);
                }
            }
        }
    }

    pub fn show_entry(&mut self, e: Entry) {
        self.leave_current();
        self.drop_checksum();
        self.end_clicks();
        self.reaching = None;
        // a text still being read for the file before is not wanted any more
        crate::docs::TEXT_WANTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // an archive still being unpacked is not wanted any more (an archive shown now starts anew)
        crate::archive::stop();
        let name = util::file_name(&e.path);
        self.cur = Some(Cur { path: e.path.clone(), url: None, kind: e.kind, name, size: e.size, mtime: e.mtime, opened: util::now() });
        // something else is shown: a folder still being read no longer takes over, and what waited
        // for it is over
        self.opening_dir = None;
        self.later.clear();
        self.rot = 0;
        self.flip = false;
        self.fit = true;
        self.ui.confirm = None;
        // (the equaliser stays for the next song)
        if !matches!(self.ui.sheet, Some(crate::sheet::Sheet::Sound)) {
            self.ui.sheet = None;
        }
        // (a menu opened for the file before would act on this one)
        self.ui.menu = None;
        self.crop_mode = false;
        self.crop = None;
        self.ui.info_scroll = 0.0;
        self.close_doc();
        self.live = None;
        self.live_playing = false;
        self.hdr = None;
        let ext = util::ext_lower(&e.path);
        match e.kind {
            Kind::Image => self.show_picture(&e.path),
            Kind::Svg => self.show_svg(&e.path),
            Kind::MpvImage => self.play_av(util::mpv_name(&e.path), true),
            Kind::Text => self.show_text(&e.path),
            Kind::Font => self.show_font(&e.path),
            Kind::Model if self.s.models => self.open_model(&e.path),
            Kind::Model => self.fail(tx("3D-Modelle sind in den Einstellungen ausgeschaltet", "3D models are turned off in the settings").into()),
            // (read on a worker: up to 8 MB, perhaps from a NAS)
            Kind::Disc => self.open_disc(&e.path),
            Kind::Archive if self.s.archives => self.open_archive(&e.path),
            Kind::Archive => self.fail(tx("Archive zu öffnen ist in den Einstellungen ausgeschaltet", "Opening archives is turned off in the settings").into()),
            Kind::Doc if ext == "pdf" && self.s.pdf_own => self.show_pdf(&e.path),
            Kind::Doc if self.s.preview_handlers => self.show_preview(&e.path),
            Kind::Doc => self.fail(tx("Die Windows-Vorschau ist in den Einstellungen ausgeschaltet", "Windows previews are turned off in the settings").into()),
            // anything else: Windows' preview if it has one, else mpv tries
            Kind::Other if self.s.preview_handlers && crate::docs::preview_handler(&ext).is_some() => self.show_preview(&e.path),
            Kind::Video | Kind::Audio | Kind::Other => self.play_av(util::mpv_name(&e.path), false),
        }
        // files inside an unpacked archive are not worth remembering (the archive is)
        let in_archive = self.archive.as_ref().is_some_and(|(_, d)| e.path.starts_with(d));
        if in_archive {
            self.keep_archive();
        }
        // (a disc image may be a film with a place to go on from: noted once that is known)
        // (nor one mpv plays though its ending says nothing, film.mkv.part: noted when it is left,
        // with its place; noted here, the tracks chosen last time would be gone before they are read)
        let plays = e.kind.is_av() || (e.kind == Kind::Other && self.mode == Mode::Player);
        if self.s.history && !in_archive && e.kind != Kind::Disc && (e.kind.is_image() || !plays) {
            if let Some(p) = e.path.to_str() {
                settings::touch_recent(&mut self.recent, p, 0.0, 0.0);
            }
        }
        self.keep_recent(30.0);
        self.prefetch();
        self.redraw();
    }

    /// What was begun with the mouse on the file before does not go on in this one: a seek bar
    /// dragged to the end would skip it as well, a first click would pause it.
    fn end_clicks(&mut self) {
        if self.ui.drag == Drag::Seek {
            self.ui.drag = Drag::None;
        }
        self.ui.click_pending = false;
    }

    // ============================================================ pictures

    fn stop_player(&mut self) {
        // a file waiting for the player to load is not wanted any more either
        self.pending_av = None;
        if let Some(m) = &self.mpv {
            if self.mode == Mode::Player {
                m.command(&["stop"]);
            }
        }
        // the seek-bar pictures' player holds the file open too
        if let Some(p) = &mut self.seek_prev {
            p.release();
        }
        self.play = Play { volume: self.play.volume, muted: self.play.muted, speed: 1.0, ..Default::default() };
        self.show_video(false);
    }

    pub fn show_video(&mut self, on: bool) {
        if on != self.video_shown {
            self.video_shown = on;
            if on {
                // sized while two pictures were compared, it would fill only the left half
                win::layout_children(self);
            }
            unsafe {
                let _ = ShowWindow(self.video_hwnd, if on { SW_SHOWNA } else { SW_HIDE });
            }
        }
    }

    fn show_picture(&mut self, path: &Path) {
        self.stop_player();
        self.svg = None;
        self.mode = Mode::Picture;
        // known once the picture's details are read (in the background: a motion photo is read whole)
        if !self.live_playing {
            self.live = self.pics.iter().find(|p| p.path == path).and_then(|p| p.meta.as_ref()).and_then(|m| m.live.clone()).filter(|_| self.s.live_photos);
        }
        let now = util::now();
        if let Some(p) = self.pics.iter_mut().find(|p| p.path == path) {
            p.used = now;
            if p.bmp.is_some() {
                self.reset_view(true);
                self.load_hdr();
                return;
            }
            if p.pending.is_some() {
                return;
            }
        }
        self.request(path, true, true);
    }

    /// Size (pixels) the picture fills in the fitted view. Decoding aims just above it; a larger
    /// window or zooming in fetches more (`check_full`).
    fn fit_box(&self) -> (u32, u32) {
        let a = self.view_area();
        let s = self.dpi_scale();
        (((gfx::rw(&a) * s) as u32).max(480), ((gfx::rh(&a) * s) as u32).max(360))
    }

    fn max_side(&self) -> u32 {
        self.gfx.as_ref().map(|g| unsafe { g.ctx.GetMaximumBitmapSize() }).unwrap_or(16384)
    }

    pub fn request(&mut self, path: &Path, urgent: bool, meta: bool) {
        let mut id = self.next_job;
        if self.early.as_deref() == Some(path) {
            // decoding since the program started
            self.early = None;
            id = 0;
        } else {
            self.next_job += 1;
            let job = Job {
                id,
                path: path.to_path_buf(),
                fit: Some(self.fit_box()),
                max_side: self.max_side(),
                meta,
                color: self.s.color_manage,
                urgent,
            };
            self.pool.push(job);
        }
        let now = util::now();
        match self.pics.iter_mut().find(|p| p.path == path) {
            Some(p) => p.pending = Some(id),
            None => self.pics.push(Pic {
                path: path.to_path_buf(),
                bmp: None,
                w: 0,
                h: 0,
                full_w: 0,
                full_h: 0,
                opaque: true,
                is_full: false,
                meta: None,
                hist: None,
                ms: 0.0,
                pending: Some(id),
                full_pending: None,
                used: now,
                cpu: None,
            }),
        }
    }

    fn request_full(&mut self) {
        let Some(cur) = &self.cur else { return };
        let path = cur.path.clone();
        let max_side = self.max_side();
        let Some(p) = self.pics.iter_mut().find(|p| p.path == path) else { return };
        if p.is_full || p.full_pending.is_some() || p.bmp.is_none() {
            return;
        }
        let id = self.next_job;
        self.next_job += 1;
        p.full_pending = Some(id);
        self.pool.push(Job { id, path, fit: None, max_side, meta: false, color: self.s.color_manage, urgent: true });
    }

    /// Decodes the neighbours ahead and forgets pictures far away.
    pub fn prefetch(&mut self) {
        // (a folder with a single file has no neighbours, but pictures seen before still go)
        let n = self.list.len();
        let order: &[i64] = if n > 1 { &[1, -1, 2, 3] } else { &[] };
        let mut keep: Vec<PathBuf> = vec![];
        if let Some(c) = &self.cur {
            keep.push(c.path.clone());
        }
        for &d in order {
            let i = (self.idx as i64 + d).rem_euclid(n as i64) as usize;
            let e = &self.list[i];
            if e.kind == Kind::Image {
                keep.push(e.path.clone());
            }
        }
        // (the pinned picture's job too, while it is on its way)
        if let Some(c) = self.compare.as_ref().filter(|c| c.bmp.is_none()) {
            keep.push(c.path.clone());
        }
        // a dropped job no longer counts as loading: coming back asks again
        for j in self.pool.retain(|j| keep.contains(&j.path)) {
            if let Some(p) = self.pics.iter_mut().find(|p| p.path == j.path) {
                if j.fit.is_none() {
                    p.full_pending = None;
                } else if p.pending == Some(j.id) {
                    p.pending = None;
                }
            }
        }
        for p in keep.iter().skip(1) {
            let have = self.pics.iter().any(|x| &x.path == p && (x.bmp.is_some() || x.pending.is_some()));
            if !have {
                let p = p.clone();
                self.request(&p, false, true);
            }
        }
        // keep the window around the current picture plus a few recently seen
        let now = util::now();
        self.pics.retain(|p| keep.contains(&p.path) || now - p.used < 20.0);
        while self.pics.len() > 10 {
            let (i, _) = self
                .pics
                .iter()
                .enumerate()
                .filter(|(_, p)| !keep.contains(&p.path))
                .min_by(|a, b| a.1.used.total_cmp(&b.1.used))
                .unwrap_or((0, &self.pics[0]));
            if keep.contains(&self.pics[i].path) {
                break;
            }
            self.pics.remove(i);
        }
    }

    pub fn on_decoded(&mut self) {
        while let Ok(out) = self.dec_rx.try_recv() {
            match out {
                Outcome::Done(d) => self.take_decoded(d),
                Outcome::Meta(path, m) => {
                    if self.s.live_photos && !self.live_playing && self.mode == Mode::Picture && self.cur.as_ref().is_some_and(|c| c.path == path) {
                        self.live = m.live.clone();
                    }
                    if let Some(p) = self.pics.iter_mut().find(|p| p.path == path) {
                        p.meta = Some(m);
                    }
                }
                Outcome::Animated(path) => {
                    self.pics.retain(|p| p.path != path);
                    if self.cur.as_ref().is_some_and(|c| c.path == path) && self.mode == Mode::Picture {
                        self.play_av(util::mpv_name(&path), true);
                    }
                }
                Outcome::Failed(path, msg) => {
                    // the sharp version of a picture already shown failed (the stick pulled, the
                    // file moved): what is shown stays, it is not asked for again
                    if let Some(p) = self.pics.iter_mut().find(|p| p.path == path && p.bmp.is_some()) {
                        util::trace(&format!("Volle Größe von {} nicht lesbar ({msg}), Vorschau bleibt", path.display()));
                        p.full_pending = None;
                        p.is_full = true;
                        continue;
                    }
                    self.pics.retain(|p| p.path != path);
                    if self.cur.as_ref().is_some_and(|c| c.path == path) && self.mode == Mode::Picture {
                        // Windows has no codec for it: ffmpeg (inside mpv) might
                        if mpv::available() && mpv::cpu_ok() {
                            util::trace(&format!("WIC kann {} nicht lesen ({msg}), versuche mpv", path.display()));
                            self.play_av(util::mpv_name(&path), true);
                        } else {
                            self.fail(msg);
                        }
                    }
                }
            }
        }
        self.redraw();
    }

    fn take_decoded(&mut self, d: decode::Decoded) {
        let Some(g) = &self.gfx else { return };
        let bmp = g.bitmap(d.w, d.h, d.stride, &d.pixels, d.opaque);
        let warp = g.warp;
        let is_cur = self.cur.as_ref().is_some_and(|c| c.path == d.path);
        let Some(p) = self.pics.iter_mut().find(|p| p.path == d.path) else { return };
        let first = p.bmp.is_none();
        // by what was asked, not by the size that came: a picture over the graphics card's
        // limit comes back smaller from a full job, a PNG at full size from a fitting one
        if d.full_job {
            // one asked for an earlier state of the file (before a saved turn): not shown
            if p.full_pending != Some(d.id) {
                return;
            }
            p.full_pending = None;
        } else if p.pending != Some(d.id) {
            return;
        } else {
            p.pending = None;
            // a fitting picture coming after the full one would only make it blurry again
            if p.is_full && p.bmp.is_some() {
                return;
            }
        }
        // not on the graphics card (its memory full): a full picture is not asked for again at
        // every zoom step, and a picture with nothing to show says so instead of waiting
        if bmp.is_none() {
            if d.full_job {
                p.is_full = true;
            } else if first && is_cur {
                // (also a graphics card that went away: `device_lost` asks again)
                self.fail(tx("Zu wenig Grafikspeicher für dieses Bild", "Not enough graphics memory for this picture").into());
                self.fail_gpu = true;
            }
            return;
        }
        p.bmp = bmp;
        p.cpu = warp.then(|| (d.stride, d.pixels));
        p.w = d.w;
        p.h = d.h;
        p.full_w = d.full_w;
        p.full_h = d.full_h;
        p.opaque = d.opaque;
        p.is_full = d.is_full;
        if d.hist.is_some() {
            p.hist = d.hist;
            p.ms = d.ms;
        }
        if is_cur && self.mode == Mode::Picture && first {
            let (fw, fh) = (p.full_w, p.full_h);
            self.fit_window_to(fw, fh);
            // (read again for other colours: enlarged, it stays at its place)
            if self.fit {
                self.reset_view(true);
            } else {
                self.set_view(self.t_scale, self.t_cx, self.t_cy, true);
            }
            util::trace(&format!("Bild bereit nach {:.1} ms seit Öffnen", (util::now() - self.cur.as_ref().unwrap().opened) * 1000.0));
            self.prefetch();
            self.load_hdr();
        }
    }

    fn show_svg(&mut self, path: &Path) {
        self.stop_player();
        self.mode = Mode::Svg;
        self.svg = None;
        // read (and unpacked) on a worker; drawn here, where the graphics device is
        self.read_in_background(path, |p| Read::Svg(std::fs::read(p).ok().map(|d| crate::docs::gunzip(&d).unwrap_or(d))));
        self.redraw();
    }

    /// Makes the SVG drawable on the current graphics device; `first`: fit the window to it.
    fn make_svg(&mut self, data: &[u8], first: bool) {
        let (w, h) = gfx::svg_size(data);
        let doc = self.gfx.as_ref().and_then(|g| g.svg(data, w, h));
        match doc {
            Some(doc) => {
                self.svg = Some(SvgPic { doc, w, h });
                if first {
                    self.fit_window_to(w as u32, h as u32);
                    self.reset_view(true);
                }
                self.redraw();
            }
            None => self.fail(tx("Diese SVG-Datei kann nicht dargestellt werden", "This SVG file cannot be shown").into()),
        }
    }

    /// After a graphics device change: the SVG shown again from what was read.
    fn redo_svg(&mut self) {
        let Some(c) = self.cur.clone() else { return };
        match self.svg_data.clone().filter(|(p, _)| *p == c.path) {
            Some((_, d)) => {
                self.svg = None;
                self.mode = Mode::Svg;
                self.make_svg(&d, false);
            }
            None => self.show_svg(&c.path),
        }
    }

    fn fail(&mut self, msg: String) {
        self.stop_player();
        self.mode = Mode::Failed;
        self.fail_msg = msg;
        self.fail_gpu = false;
        self.redraw();
    }

    /// Picture size (oriented, user rotation applied) in image pixels.
    pub fn content_size(&self) -> Option<(f32, f32)> {
        let (w, h) = match self.mode {
            Mode::Picture => {
                let c = self.cur.as_ref()?;
                let p = self.pics.iter().find(|p| p.path == c.path && p.bmp.is_some())?;
                (p.full_w as f32, p.full_h as f32)
            }
            Mode::Svg => {
                let s = self.svg.as_ref()?;
                (s.w, s.h)
            }
            _ => return None,
        };
        Some(if self.rot % 2 == 1 { (h, w) } else { (w, h) })
    }

    pub fn cur_pic(&self) -> Option<&Pic> {
        let c = self.cur.as_ref()?;
        self.pics.iter().find(|p| p.path == c.path)
    }

    // ============================================================ view

    pub fn fit_scale(&self) -> f32 {
        let Some((w, h)) = self.content_size() else { return 1.0 };
        let a = self.view_area();
        let mut s = (gfx::rw(&a) / w).min(gfx::rh(&a) / h);
        if !self.s.upscale_small {
            s = s.min(1.0 / self.dpi_scale());
        }
        s.max(1e-4)
    }

    fn fill_scale(&self) -> f32 {
        let Some((w, h)) = self.content_size() else { return 1.0 };
        let a = self.view_area();
        (gfx::rw(&a) / w).max(gfx::rh(&a) / h)
    }

    /// Centre of the unrotated image in image pixels.
    fn img_center(&self) -> (f32, f32) {
        let (w, h) = self.content_size().unwrap_or((1.0, 1.0));
        let (w, h) = if self.rot % 2 == 1 { (h, w) } else { (w, h) };
        (w / 2.0, h / 2.0)
    }

    pub fn reset_view(&mut self, instant: bool) {
        self.fit = true;
        let s = self.fit_scale();
        let (cx, cy) = self.img_center();
        self.set_view(s, cx, cy, instant);
    }

    fn set_view(&mut self, s: f32, cx: f32, cy: f32, instant: bool) {
        self.t_scale = s;
        self.t_cx = cx;
        self.t_cy = cy;
        self.clamp_target();
        if instant || !self.s.smooth {
            self.scale = self.t_scale;
            self.cx = self.t_cx;
            self.cy = self.t_cy;
        }
        self.check_full();
        self.redraw();
    }

    /// Screen direction → image direction (undoes flip and quarter turns).
    fn inv_dir(&self, dx: f32, dy: f32) -> (f32, f32) {
        let (dx, dy) = if self.flip { (-dx, dy) } else { (dx, dy) };
        match self.rot % 4 {
            1 => (dy, -dx),
            2 => (-dx, -dy),
            3 => (-dy, dx),
            _ => (dx, dy),
        }
    }

    fn fwd_dir(&self, dx: f32, dy: f32) -> (f32, f32) {
        let (dx, dy) = match self.rot % 4 {
            1 => (-dy, dx),
            2 => (-dx, -dy),
            3 => (dy, -dx),
            _ => (dx, dy),
        };
        if self.flip { (-dx, dy) } else { (dx, dy) }
    }

    /// Keeps the picture on screen: centred while smaller than the view, edges never inside.
    fn clamp_target(&mut self) {
        let Some((w, h)) = self.content_size() else { return };
        let a = self.view_area();
        let (dw, dh) = (w * self.t_scale, h * self.t_scale);
        let (icx, icy) = self.img_center();
        let (ox, oy) = self.fwd_dir((icx - self.t_cx) * self.t_scale, (icy - self.t_cy) * self.t_scale);
        let mx = ((dw - gfx::rw(&a)) / 2.0).max(0.0);
        let my = ((dh - gfx::rh(&a)) / 2.0).max(0.0);
        let (ox, oy) = (util::clamp(ox, -mx, mx), util::clamp(oy, -my, my));
        let (ix, iy) = self.inv_dir(ox / self.t_scale, oy / self.t_scale);
        self.t_cx = icx - ix;
        self.t_cy = icy - iy;
    }

    pub fn view_matrix(&self) -> Matrix3x2 {
        let a = self.view_area();
        let (vcx, vcy) = ((a.left + a.right) / 2.0, (a.top + a.bottom) / 2.0);
        let rot = match self.rot % 4 {
            1 => Matrix3x2 { M11: 0.0, M12: 1.0, M21: -1.0, M22: 0.0, M31: 0.0, M32: 0.0 },
            2 => Matrix3x2 { M11: -1.0, M12: 0.0, M21: 0.0, M22: -1.0, M31: 0.0, M32: 0.0 },
            3 => Matrix3x2 { M11: 0.0, M12: -1.0, M21: 1.0, M22: 0.0, M31: 0.0, M32: 0.0 },
            _ => Matrix3x2::identity(),
        };
        let flip = if self.flip { Matrix3x2::scale(-1.0, 1.0) } else { Matrix3x2::identity() };
        // pixel-exact placement at whole zoom steps: snap the translation to device pixels
        let px = self.dpi_scale();
        let snap = |v: f32| (v * px).round() / px;
        Matrix3x2::translation(-self.cx, -self.cy) * rot * flip * Matrix3x2::scale(self.scale, self.scale) * Matrix3x2::translation(snap(vcx), snap(vcy))
    }

    /// Zoom by `factor` around a window point (keeps that point of the picture under it).
    pub fn zoom_at(&mut self, factor: f32, x: f32, y: f32) {
        if self.content_size().is_none() {
            return;
        }
        let fit = self.fit_scale();
        let min = (fit * 0.5).min(0.05);
        let max = 64.0 / self.dpi_scale();
        let old = self.t_scale;
        let mut new = util::clamp(old * factor, min, max);
        // snap through the fit and 100 % steps so one notch lands on them exactly
        let one = 1.0 / self.dpi_scale();
        for stop in [fit, one] {
            if (old < stop && new > stop) || (old > stop && new < stop) {
                new = stop;
            }
        }
        let a = self.view_area();
        let (vcx, vcy) = ((a.left + a.right) / 2.0, (a.top + a.bottom) / 2.0);
        let (dx, dy) = self.inv_dir(x - vcx, y - vcy);
        self.t_cx += dx / old - dx / new;
        self.t_cy += dy / old - dy / new;
        self.fit = (new - fit).abs() < 1e-5;
        self.set_view(new, self.t_cx, self.t_cy, false);
        self.osd_zoom();
    }

    pub fn zoom_center(&mut self, factor: f32) {
        let a = self.view_area();
        self.zoom_at(factor, (a.left + a.right) / 2.0, (a.top + a.bottom) / 2.0);
    }

    pub fn zoom_to(&mut self, s: f32) {
        let (cx, cy) = (self.t_cx, self.t_cy);
        self.fit = false;
        self.set_view(s, cx, cy, false);
        self.osd_zoom();
    }

    pub fn zoom_percent(&self) -> f32 {
        self.t_scale * self.dpi_scale() * 100.0
    }

    fn osd_zoom(&mut self) {
        let p = self.zoom_percent();
        let t = if p < 10.0 { format!("{} %", util::dec(p as f64, 1)) } else { format!("{:.0} %", p) };
        self.osd_text(t, '\u{E8A3}');
    }

    /// The interface changed its size by 1 ÷ `k`: a picture zoomed by hand stays as large as it is.
    pub fn keep_zoom(&mut self, k: f32) {
        if !self.fit {
            self.scale *= k;
            self.t_scale *= k;
        }
    }

    pub fn actual_size(&mut self) {
        // (still loading: there is nothing to go by yet)
        if self.content_size().is_none() {
            return;
        }
        let s = 1.0 / self.dpi_scale();
        if (self.t_scale - s).abs() < 1e-5 {
            self.reset_view(false);
        } else {
            self.zoom_to(s);
        }
    }

    pub fn toggle_fill(&mut self) {
        if self.content_size().is_none() {
            return;
        }
        let s = self.fill_scale();
        if (self.t_scale - s).abs() < 1e-4 {
            self.reset_view(false);
        } else {
            self.zoom_to(s);
        }
    }

    pub fn pan_by(&mut self, dx: f32, dy: f32) {
        let (ix, iy) = self.inv_dir(dx / self.t_scale, dy / self.t_scale);
        self.t_cx -= ix;
        self.t_cy -= iy;
        self.clamp_target();
        self.scale = self.t_scale;
        self.cx = self.t_cx;
        self.cy = self.t_cy;
        self.fit = false;
        self.redraw();
    }

    pub fn rotate(&mut self, cw: bool) {
        if self.content_size().is_none() {
            if self.mode == Mode::Player {
                let n = (self.play.vrot + if cw { 90 } else { 270 }) % 360;
                self.play.vrot = n;
                if let Some(m) = &self.mpv {
                    m.set_str("video-rotate", &n.to_string());
                }
            }
            return;
        }
        self.rot = (self.rot + if cw { 1 } else { 3 }) % 4;
        // a cut-out drawn before counts in the picture as it lay then
        self.crop = None;
        self.reset_view(true);
    }

    pub fn flip_h(&mut self) {
        if self.content_size().is_some() {
            self.flip = !self.flip;
            self.crop = None;
            self.redraw();
        }
    }

    /// The full resolution is needed once the bitmap would be magnified.
    fn check_full(&mut self) {
        if self.mode != Mode::Picture {
            return;
        }
        let px = self.dpi_scale();
        let Some(p) = self.cur_pic() else { return };
        if p.is_full || p.bmp.is_none() || p.full_w == 0 {
            return;
        }
        let shown = self.t_scale * px * p.full_w as f32;
        if shown > p.w as f32 * 1.02 {
            self.request_full();
        }
    }

    /// Advances animations; true while more frames are needed.
    pub fn tick(&mut self, now: f64) -> bool {
        let dt = (now - self.ui.last_frame).clamp(0.0, 0.1) as f32;
        self.ui.last_frame = now;
        let mut more = false;
        // view
        if self.scale != self.t_scale || self.cx != self.t_cx || self.cy != self.t_cy {
            let k = 1.0 - (-dt / 0.055).exp();
            let ls = self.scale.ln() + (self.t_scale.ln() - self.scale.ln()) * k;
            self.scale = ls.exp();
            self.cx += (self.t_cx - self.cx) * k;
            self.cy += (self.t_cy - self.cy) * k;
            if (self.scale / self.t_scale - 1.0).abs() < 0.002 && (self.cx - self.t_cx).abs() < 0.3 && (self.cy - self.t_cy).abs() < 0.3 {
                self.scale = self.t_scale;
                self.cx = self.t_cx;
                self.cy = self.t_cy;
            } else {
                more = true;
            }
        }
        // controls fade
        let want = if self.ui_wanted(now) { 1.0 } else { 0.0 };
        if self.ui.fade != want {
            let speed = if want > self.ui.fade { 1.0 / 0.12 } else { 1.0 / 0.28 };
            let step = dt * speed;
            self.ui.fade = if want > self.ui.fade { (self.ui.fade + step).min(1.0) } else { (self.ui.fade - step).max(0.0) };
            more |= self.ui.fade != want;
        }
        // the info panel sliding in at the edge
        let peek_want = if self.ui.info_peek { 1.0 } else { 0.0 };
        if self.ui.peek_f != peek_want {
            let step = dt / 0.16;
            self.ui.peek_f = if peek_want > self.ui.peek_f { (self.ui.peek_f + step).min(1.0) } else { (self.ui.peek_f - step).max(0.0) };
            more |= self.ui.peek_f != peek_want;
        }
        // on-screen message
        let osd_want = if self.ui.osd.as_ref().is_some_and(|o| now < o.2) { 1.0 } else { 0.0 };
        if self.ui.osd_fade != osd_want {
            let step = dt / if osd_want > 0.5 { 0.08 } else { 0.25 };
            self.ui.osd_fade = if osd_want > self.ui.osd_fade { (self.ui.osd_fade + step).min(1.0) } else { (self.ui.osd_fade - step).max(0.0) };
            more |= self.ui.osd_fade != osd_want;
            if self.ui.osd_fade == 0.0 {
                self.ui.osd = None;
            }
        }
        more
    }

    /// Controls stay while the mouse moves or rests on them, while paused, and without media.
    pub fn ui_wanted(&self, now: f64) -> bool {
        // screenshot runs show the controls
        if self.shot.is_some() {
            return true;
        }
        if self.mode == Mode::Start || self.mode == Mode::Failed || self.grid.is_some() || self.ui.menu.is_some() || self.ui.settings || self.ui.asking() {
            return true;
        }
        if self.ui.drag != Drag::None && !matches!(self.ui.drag, Drag::Pan { .. }) {
            return true;
        }
        if self.ui.inside && self.ui.hover != Hit::None && self.ui.hover != Hit::Swallow {
            return true;
        }
        if self.mode == Mode::Player && !self.play.still && (self.play.paused || self.play.eof || !self.play.loaded) {
            return true;
        }
        now - self.ui.last_move < self.s.hide_after as f64
    }

    // ============================================================ messages

    pub fn osd(&mut self, text: &str, icon: char) {
        self.osd_text(text.to_string(), icon);
    }

    pub fn osd_text(&mut self, text: String, icon: char) {
        self.ui.osd = Some((text, icon, util::now() + 1.3));
        self.arm_timer();
        self.redraw();
    }

    fn test_step(&mut self, step: &str) {
        let (what, arg) = step.split_once(' ').unwrap_or((step, ""));
        util::trace(&format!("Testschritt: {step}"));
        match what {
            "click" | "over" => {
                let Some(r) = self.ui.regions.iter().rev().find(|(_, h)| format!("{h:?}") == arg).map(|x| x.0) else {
                    let have: Vec<String> = self.ui.regions.iter().map(|(_, h)| format!("{h:?}")).collect();
                    return util::trace(&format!("nicht da: {arg}; da sind {}", have.join(" ")));
                };
                let (x, y) = ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0);
                self.on_mouse_move(x, y);
                self.ui.hover_at = 0.0;
                if what == "click" {
                    self.on_lbutton_down(x, y);
                    self.on_lbutton_up(x, y);
                }
            }
            "rclick" => {
                let (w, h) = self.size();
                self.on_mouse_move(w * 0.5, h * 0.15);
                self.on_rbutton_up(w * 0.5, h * 0.15);
            }
            "key" => {
                if let Some(k) = crate::keys::decode(arg) {
                    self.on_key_pressed(k.vk, k.ctrl, k.shift);
                }
            }
            "size" => {
                if let Some((w, h)) = arg.split_once(' ').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))) {
                    win::set_size_dip(self.hwnd, w, h);
                }
            }
            "type" => {
                self.ui.eat_char = false;
                arg.chars().for_each(|c| self.on_char(c));
            }
            _ => {}
        }
    }

    /// One timer for everything that happens later (hiding controls, messages).
    pub fn arm_timer(&mut self) {
        unsafe {
            let _ = SetTimer(Some(self.hwnd), TIMER_TICK, 100, None);
        }
    }

    pub fn on_timer(&mut self) {
        let now = util::now();
        let want = self.ui_wanted(now);
        let changing = (want && self.ui.fade < 1.0) || (!want && self.ui.fade > 0.0);
        let osd_live = self.ui.osd.is_some();
        if changing || osd_live || !self.shown {
            self.redraw();
        }
        // stop ticking once nothing waits for time to pass
        if self.mpv_preload && self.shown && now - self.shown_at > 0.6 {
            self.mpv_preload = false;
            self.ensure_mpv();
        }
        // PDF pages that found no room in graphics memory are tried again after a moment
        // (only while the PDF is drawn: hidden behind the overview or minimised, it waits)
        let drawn = self.mode == Mode::Doc && self.grid.is_none() && !unsafe { IsIconic(self.hwnd) }.as_bool();
        let pdf_retry = match &self.doc {
            Some(Doc::Pdf(v)) if drawn && !v.failed.is_empty() => {
                if v.failed.iter().any(|(_, t)| *t <= now) {
                    self.redraw();
                }
                true
            }
            _ => false,
        };
        let waiting = pdf_retry || osd_live || !self.shown || self.shot.is_some() || !self.keys.is_empty() || !self.script.is_empty() || self.mpv_preload || (want && self.mode != Mode::Start && !self.ui_pinned());
        if !waiting && !changing {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_TICK);
            }
        }
        // only inside: on the resize border Windows shows its arrows, setting ours there flickers
        if self.ui.inside || self.ui.drag != Drag::None {
            self.update_cursor();
        }
        if self.keys.is_empty() && self.shown && now - self.shown_at > 0.4 {
            if let Some(step) = self.script.pop() {
                self.shown_at = now;
                self.test_step(&step);
            }
        }
        if !self.keys.is_empty() && self.shown && now - self.shown_at > 0.4 {
            // letters and digits are their keys; < > left/right, ! settings, _ space, ~ info hover
            let mut keys = std::mem::take(&mut self.keys).into_iter();
            while let Some(c) = keys.next() {
                match c {
                    // a pause: the rest after the next frames (a view opened needs its layout)
                    ',' => {
                        self.keys = keys.collect();
                        self.shown_at = now;
                        break;
                    }
                    '!' => self.do_action(Action::Settings),
                    '<' => _ = self.on_key(VK_LEFT.0, false, false),
                    '>' => _ = self.on_key(VK_RIGHT.0, false, false),
                    '[' => _ = self.on_key(VK_DOWN.0, false, false),
                    '`' => _ = self.on_key(VK_UP.0, false, false),
                    '_' => _ = self.on_key(VK_SPACE.0, false, false),
                    '+' => _ = self.on_key(VK_ADD.0, false, false),
                    '-' => _ = self.on_key(VK_SUBTRACT.0, false, false),
                    '$' => _ = self.on_key(VK_END.0, false, false),
                    '^' => _ = self.on_key(VK_PRIOR.0, false, false),
                    '#' => _ = self.on_key(VK_NEXT.0, false, false),
                    // a long message in the update group
                    '¥' => {
                        self.upd.lock().unwrap().status = crate::update::Status::Failed("Der Server antwortet nicht: Zeitüberschreitung beim Verbinden mit api.github.com (12002)".into());
                        self.redraw();
                    }
                    '&' => self.save_rotation(),
                    '~' => self.toggle_info_all(),
                    '?' => self.update_click(),
                    '1'..='8' if self.ui.settings && self.ui.key_rec.is_none() => self.settings_tab(c as usize - '1' as usize),
                    // record a new key for the info panel (the next letter is the key)
                    '@' if self.ui.settings => self.ui.key_rec = crate::keys::index("info").map(|i| (i, 0)),
                    '/' if self.ui.settings => self.begin_edit(1),
                    c if self.ui.settings && self.ui.edit != 0 && c.is_alphanumeric() => self.on_char(c),
                    // the hint of a button: the first one found of these
                    '=' => {
                        let want = [Hit::Recent(0), Hit::Rotate, Hit::PlayPause, Hit::SizeTake, Hit::Settings];
                        if let Some(&(r, h)) = want.iter().find_map(|w| self.ui.regions.iter().rev().find(|(_, h)| h == w)) {
                            self.ui.mx = (r.left + r.right) / 2.0;
                            self.ui.my = (r.top + r.bottom) / 2.0;
                            self.ui.inside = true;
                            self.ui.hover = h;
                            self.ui.hover_at = 0.0;
                            self.redraw();
                        }
                    }
                    // a small window, the right-click menu in it, and one turn of the wheel there
                    '{' => win::set_size_dip(self.hwnd, 760, 420),
                    '°' => win::set_size_dip(self.hwnd, 420, 330),
                    '}' => self.open_context_menu(300.0, 120.0),
                    '|' => self.on_wheel(-120.0, 400.0, 200.0, false),
                    '¬' => self.on_wheel(120.0, 400.0, 200.0, true),
                    // the wheel tilted right (a document wider than the window moves)
                    // (waits until a frame has measured how far it sticks out)
                    // the media key Stop (once the file plays), and Play after it
                    'Ω' if !self.play.loaded || self.play.time < 1.0 => self.keys.push('Ω'),
                    'Ω' => {
                        if let Some(m) = &self.mpv {
                            m.command(&["stop"]);
                        }
                    }
                    '¦' if !self.play.stopped => self.keys.push('¦'),
                    '¦' => {
                        util::trace(&format!("gestoppt, gemerkt {:?}", self.recent.first().map(|r| r.pos)));
                        self.toggle_pause();
                    }
                    // picture in picture (waits for the video)
                    'µ' if self.play.dw == 0 => self.keys.push('µ'),
                    'µ' => win::toggle_pip(self),
                    '@' if self.doc_hmax <= 0.0 => self.keys.push('@'),
                    '@' => self.on_hwheel(600.0),
                    // the info panel at the edge: the mouse at the right edge
                    ']' => {
                        let (w, h) = self.size();
                        self.s.info_edge = true;
                        self.ui.inside = true;
                        self.edge_peek(w - 4.0, h / 2.0);
                    }
                    // mouse over the seek bar at 40 % (waits until the video is there)
                    '%' => {
                        let r = self.ui.seek_rect;
                        if r.right > r.left && self.play.dw > 0 {
                            self.ui.mx = r.left + (r.right - r.left) * 0.4;
                            self.ui.my = (r.top + r.bottom) / 2.0;
                            self.ui.inside = true;
                            self.ui.hover = Hit::Seek;
                            self.redraw();
                        } else {
                            self.keys.push('%');
                        }
                    }
                    // mark all text, or a double click on a word (waits for the text of a PDF)
                    ':' => {
                        if !self.select_all() {
                            self.keys.push(':');
                        } else if let Some(t) = self.selected_text() {
                            util::trace(&format!("Markiert: {}", t.replace("\r\n", " | ")));
                        }
                    }
                    '(' => {
                        let pt = match &self.doc {
                            Some(Doc::Text(_)) => self.ui.trows.get(3).map(|r| (self.ui.tlay.0 + 60.0, r.top + 4.0)),
                            Some(Doc::Pdf(v)) => self.ui.pdf_rects.first().and_then(|(p, r)| {
                                let w = v.ocr.get(p)?.get(1)?.words.first()?;
                                Some((r.left + (w.r[0] + w.r[2] / 2.0) * (r.right - r.left), r.top + (w.r[1] + w.r[3] / 2.0) * (r.bottom - r.top)))
                            }),
                            _ => None,
                        };
                        match pt {
                            Some((x, y)) => {
                                self.on_lbutton_dbl(x, y);
                                util::trace(&format!("Markiert: {}", self.selected_text().unwrap_or_default()));
                            }
                            None => self.keys.push('('),
                        }
                    }
                    // the text of the picture shown
                    '\'' => self.read_picture_text(),
                    // one click on the middle of the window
                    '§' => {
                        let (w, h) = self.size();
                        self.on_lbutton_down(w / 2.0, h / 3.0);
                        self.on_lbutton_up(w / 2.0, h / 3.0);
                    }
                    // a double click on the middle of the window as Windows sends it: down, up, double, up
                    '"' => {
                        let (w, h) = self.size();
                        let (x, y) = (w / 2.0, h / 3.0);
                        self.on_lbutton_down(x, y);
                        self.on_lbutton_up(x, y);
                        self.on_lbutton_dbl(x, y);
                        self.on_lbutton_up(x, y);
                        util::trace(&format!("Doppelklick: Pause wartet {}", self.ui.click_pending));
                    }
                    '*' => {
                        for i in 0..self.changelog.len() {
                            self.cl_open.insert(i);
                        }
                        self.cl_earlier = true;
                    }
                    c => _ = self.on_key_pressed(c.to_ascii_uppercase() as u16, false, false),
                }
            }
        }
        if let Some((path, at)) = self.shot.clone() {
            if now >= at && self.shown {
                self.shot = None;
                win::save_window_shot(self.hwnd, &path);
                unsafe {
                    let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
        }
    }

    /// Controls that never hide on their own right now.
    fn ui_pinned(&self) -> bool {
        self.ui.menu.is_some() || self.ui.settings || self.ui.asking() || self.mode == Mode::Failed
    }

    pub fn update_cursor(&self) {
        let hide = self.ui.fade == 0.0
            && self.ui.inside
            && ((self.mode == Mode::Player && !self.play.paused && !self.play.still) || self.fullscreen)
            && self.ui.drag == Drag::None;
        unsafe {
            if hide {
                SetCursor(None);
            } else {
                let id = match self.ui.drag {
                    Drag::Pan { moved: true, .. } => IDC_SIZEALL,
                    Drag::Select | Drag::Field => IDC_IBEAM,
                    Drag::None if matches!(self.ui.hover, Hit::Sheet(crate::sheet::FIELD) | Hit::GridFind) => IDC_IBEAM,
                    Drag::None if self.mode == Mode::Doc && self.ui.hover == Hit::None && self.sel_starts_at(self.ui.mx, self.ui.my) => IDC_IBEAM,
                    _ => IDC_ARROW,
                };
                if let Ok(c) = LoadCursorW(None, id) {
                    SetCursor(Some(c));
                }
            }
        }
    }

    // ============================================================ player

    /// the volume the player starts with
    fn start_volume(&self) -> f64 {
        // test runs measure the boost from the first sample on (GIMBO_VIEWER_TEST_VOLUME)
        if let Some(v) = std::env::var("GIMBO_VIEWER_TEST_VOLUME").ok().filter(|_| crate::settings::test_run()).and_then(|v| v.parse::<f64>().ok()) {
            return v.clamp(0.0, self.s.vol_max as f64);
        }
        // (0 too: turned down to nothing, it starts so)
        self.s.volume.min(self.s.vol_max as f64)
    }

    pub fn mpv_options(&self) -> Vec<(&'static str, String)> {
        let vol = self.start_volume();
        // compiled shaders are kept: gpu-next builds them only once instead of on every start
        let cache = util::cache_dir().join("mpv");
        let mut v = vec![
            ("config", "no".into()),
            ("load-scripts", "no".into()),
            // mpv's own Lua helpers: not needed here, and each file waits for their start-up
            ("load-stats-overlay", "no".into()),
            ("load-console", "no".into()),
            ("load-select", "no".into()),
            ("load-positioning", "no".into()),
            ("load-commands", "no".into()),
            ("load-auto-profiles", "no".into()),
            ("load-context-menu", "no".into()),
            ("terminal", "no".into()),
            ("msg-level", "all=no".into()),
            ("vo", "gpu-next".into()),
            ("gpu-api", "d3d11".into()),
            ("hwdec", if self.s.hwdec { "auto-safe".into() } else { "no".into() }),
            ("keep-open", "yes".into()),
            ("idle", "yes".into()),
            ("force-window", "yes".into()),
            ("input-default-bindings", "no".into()),
            ("input-vo-keyboard", "no".into()),
            ("input-cursor", "no".into()),
            ("cursor-autohide", "no".into()),
            ("osc", "no".into()),
            ("osd-level", "0".into()),
            ("osd-bar", "no".into()),
            ("audio-display", "no".into()),
            ("image-display-duration", "inf".into()),
            ("volume", format!("{:.0}", vol.min(100.0))),
            ("mute", if self.s.muted { "yes".into() } else { "no".into() }),
            ("volume-max", "100".into()),
            ("sub-auto", "fuzzy".into()),
            ("audio-file-auto", "fuzzy".into()),
            ("sub-font", "Segoe UI Semibold".into()),
            ("sub-font-size", "46".into()),
            ("sub-scale", format!("{:.2}", self.s.sub_scale as f64 / 100.0)),
            ("sub-pos", self.s.sub_pos.to_string()),
            ("sub-border-size", "2.6".into()),
            ("sub-shadow-offset", "1".into()),
            ("background-color", "#0B0C10".into()),
            ("screenshot-directory", "~~desktop/".into()),
            ("hr-seek", "yes".into()),
            // HDR videos in full brightness on an HDR screen, tone-mapped on all others
            ("target-colorspace-hint", "auto".into()),
            ("af", af_chain(crate::sound::gains(self.s.eq, &self.s.eq_bands), self.s.normalize, vol, self.aout.as_ref())),
            ("demuxer-max-back-bytes", "64MiB".into()),
            ("alang", if util::german() { "de,deu,ger,en,eng".into() } else { "en,eng".into() }),
            ("slang", if util::german() { "de,deu,ger".into() } else { "en,eng".into() }),
            ("title", "Gimbo Viewer".into()),
            // (the window has its own, with previous and next)
            ("media-controls", "no".into()),
            ("gpu-shader-cache-dir", cache.to_string_lossy().into_owned()),
            ("icc-cache-dir", cache.to_string_lossy().into_owned()),
        ];
        // test runs: the sound goes into a file, as a stereo device at 48 kHz would get it
        if let Some(f) = std::env::var_os("GIMBO_VIEWER_TEST_PCM").filter(|_| crate::settings::test_run()) {
            v.push(("ao", "pcm".into()));
            v.push(("ao-pcm-file", f.to_string_lossy().into_owned()));
            v.push(("ao-pcm-waveheader", "yes".into()));
            v.push(("audio-format", "float".into()));
            v.push(("audio-channels", "stereo".into()));
            v.push(("audio-samplerate", "48000".into()));
        }
        if std::env::var_os("GIMBO_VIEWER_MPVLOG").is_some() {
            v.push(("log-file", std::env::temp_dir().join("GimboViewer-mpv.log").to_string_lossy().into_owned()));
        }
        v
    }

    /// Starts loading libmpv in the background (once).
    pub fn ensure_mpv(&mut self) {
        if self.mpv_state != MpvState::Off {
            return;
        }
        if !mpv::available() {
            self.mpv_state = MpvState::Failed(tx(
                "libmpv-2.dll fehlt neben GimboViewer.exe: Videos und Musik können nicht abgespielt werden",
                "libmpv-2.dll is missing next to GimboViewer.exe: videos and music cannot play",
            )
            .into());
            return;
        }
        if !mpv::cpu_ok() {
            self.mpv_state = MpvState::Failed(mpv::cpu_text().into());
            return;
        }
        self.mpv_state = MpvState::Loading;
        let wid = self.video_hwnd.0 as isize;
        let mut opts = self.mpv_options();
        let v = self.start_volume();
        self.boost = if v > 100.0 { v } else { 0.0 };
        let tx = self.mpv_tx.clone();
        let hwnd = self.hwnd.0 as isize;
        std::thread::Builder::new()
            .name("mpv-init".into())
            .spawn(move || {
                opts.extend(ytdl_options());
                let r = Mpv::create(wid, &opts);
                let _ = tx.send(r);
                unsafe {
                    let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_MPV_READY, WPARAM(0), LPARAM(0));
                }
            })
            .ok();
    }

    pub fn on_mpv_ready(&mut self) {
        let Ok(r) = self.mpv_rx.try_recv() else { return };
        match r {
            Ok(m) => {
                m.set_wakeup(self.hwnd);
                use mpv::{FMT_DOUBLE as D, FMT_FLAG as F, FMT_INT64 as I, FMT_NODE as ND, FMT_STRING as S};
                for (id, name, f) in [
                    (PROP_TIME, "time-pos", D),
                    (PROP_DURATION, "duration", D),
                    (PROP_PAUSE, "pause", F),
                    (PROP_VOLUME, "volume", D),
                    (PROP_MUTE, "mute", F),
                    (PROP_SPEED, "speed", D),
                    (PROP_CACHE, "demuxer-cache-time", D),
                    (PROP_EOF, "eof-reached", F),
                    (PROP_TRACKS, "track-list", ND),
                    (PROP_AOUT, "audio-out-params", ND),
                    (PROP_CHAPTERS, "chapter-list", ND),
                    (PROP_DW, "dwidth", I),
                    (PROP_DH, "dheight", I),
                    (PROP_TITLE, "media-title", S),
                    (PROP_META, "metadata", ND),
                    (PROP_FORMAT, "file-format", S),
                    (PROP_VBITRATE, "video-bitrate", D),
                    (PROP_ABITRATE, "audio-bitrate", D),
                    (PROP_BUFFERING, "paused-for-cache", F),
                    (PROP_SEEKABLE, "seekable", F),
                    (PROP_HWDEC, "hwdec-current", S),
                    (PROP_FPS, "container-fps", D),
                    (PROP_CHAPTER, "chapter", I),
                    (PROP_LOOP, "loop-file", S),
                    (PROP_GAMMA, "video-params/gamma", S),
                    (PROP_ENTRIES, "playlist-count", I),
                    (PROP_IDLE, "idle-active", F),
                ] {
                    m.observe(id, name, f);
                }
                self.mpv = Some(m);
                self.mpv_state = MpvState::Ready;
                // only if the file asked for is still the one shown
                if let Some((url, still, start)) = self.pending_av.take().filter(|_| self.mode == Mode::Player) {
                    self.load_av(&url, still, start);
                }
            }
            Err(e) => {
                util::trace(&format!("mpv: {e}"));
                self.start_gpu();
                self.mpv_state = MpvState::Failed(format!("{}: {e}", tx("Wiedergabe nicht verfügbar", "Playback unavailable")));
                if self.mode == Mode::Player {
                    let m = match &self.mpv_state {
                        MpvState::Failed(m) => m.clone(),
                        _ => String::new(),
                    };
                    self.fail(m);
                }
            }
        }
        self.redraw();
    }

    pub fn play_av(&mut self, url: String, still: bool) {
        // (let go of for a new name: it goes on where it was)
        let back = self.back_at.take().filter(|b| util::mpv_name(&b.0) == url);
        self.start_paused = back.as_ref().is_some_and(|b| b.2);
        self.play_from(url, still, back.map(|b| b.1).filter(|at| *at > 0.0));
    }

    /// `at`: the place to start from, else the one remembered.
    fn play_from(&mut self, url: String, still: bool, at: Option<f64>) {
        self.svg = None;
        // a cut-out begun on a picture (that turned out to be animated, or a link pasted) ends:
        // Esc and Enter belong to the player again
        self.crop_mode = false;
        self.crop = None;
        if let Some(p) = &mut self.seek_prev {
            p.release();
        }
        self.mode = Mode::Player;
        let keep_vol = (self.play.volume, self.play.muted);
        self.play = Play { volume: keep_vol.0, muted: keep_vol.1, speed: 1.0, still, ..Default::default() };
        self.cover = None;
        self.smtc_cover = None;
        self.load_lyrics();
        // the song before may still have its cover on the way: not for this one
        self.cover_want = None;
        // (what other windows noted of it by the last save in the background)
        settings::take_saved(&mut self.recent);
        let known = if !still && self.s.resume && self.s.history { settings::resume_pos(&self.recent, &url) } else { None };
        let start = at.or(known).unwrap_or(0.0);
        self.ensure_mpv();
        match &self.mpv_state {
            MpvState::Ready => self.load_av(&url, still, start),
            MpvState::Loading => self.pending_av = Some((url, still, start)),
            MpvState::Failed(m) => {
                let m = m.clone();
                self.fail(m);
            }
            MpvState::Off => {}
        }
        self.redraw();
    }

    fn load_av(&mut self, url: &str, still: bool, start: f64) {
        let Some(m) = &self.mpv else { return };
        m.set_str("start", &if start > 0.0 { format!("{start:.2}") } else { "none".into() });
        m.set_str("loop-file", if still { "inf" } else { "no" });
        // animated pictures follow the picture rule: small ones stay at their size
        m.set_str("video-unscaled", if still && !self.s.upscale_small { "downscale-big" } else { "no" });
        // the tracks chosen for this file last time, otherwise mpv's choice by language
        let (aid, sid) = if still || !self.s.remember_tracks || !self.s.history { (0, 0) } else { settings::tracks_for(&self.recent, url) };
        let pick = |id: i64| match id {
            0 => "auto".to_string(),
            i if i < 0 => "no".to_string(),
            i => i.to_string(),
        };
        // a song's text beside it is no subtitle: the window shows it itself
        let song = self.cur.as_ref().is_some_and(|c| c.kind == Kind::Audio && c.url.is_none());
        m.set_str("sub-auto", if song { "no" } else { "fuzzy" });
        // (gains moved since are known to the running filter only)
        self.settle_af();
        m.set_str("aid", &pick(aid));
        m.set_str("sid", &pick(sid));
        // each file starts in time and with one subtitle (`play` is new too)
        m.set_str("secondary-sid", "no");
        m.set_f64("sub-delay", 0.0);
        m.set_f64("secondary-sub-delay", 0.0);
        m.set_f64("audio-delay", 0.0);
        m.set_str("ab-loop-a", "no");
        m.set_str("ab-loop-b", "no");
        // turn and speed are mpv's for all files: each file starts as `play` says (0°, 1×)
        m.set_str("video-rotate", "0");
        m.set_f64("speed", 1.0);
        // the playing file deleted in the overview: the next one waits behind it
        let hold = self.grid.is_some() && !still && self.held.as_deref().is_some_and(|p| util::mpv_name(p) == url);
        if !hold {
            self.held = None;
        }
        let paused = std::mem::take(&mut self.start_paused) || hold;
        m.set_flag("pause", paused);
        self.play.paused = paused;
        // errors count from the entry this load makes on (its id comes with the answer)
        self.mpv_loads += 1;
        // a DVD or Blu-ray (image or folder) plays through its own protocol
        if let Some((proto, dev)) = media::disc(Path::new(url)) {
            m.set_str(if proto == "dvd" { "dvd-device" } else { "bluray-device" }, &dev.to_string_lossy());
            m.command_reply(LOAD_REPLY, &["loadfile", &format!("{proto}://"), "replace"]);
        } else {
            m.command_reply(LOAD_REPLY, &["loadfile", url, "replace"]);
        }
        if start > 0.0 {
            self.osd_text(format!("{} {}", tx("Fortgesetzt bei", "Resumed at"), util::fmt_time(start)), '\u{E768}');
        }
    }

    pub fn on_mpv(&mut self) {
        let Some(m) = &self.mpv else { return };
        m.wake_handled();
        let mut events = Vec::new();
        while let Some(e) = m.next_event() {
            events.push(e);
        }
        for e in events {
            self.on_mpv_event(e);
        }
        // (after all that had come in: the size of a good one may be the last of it)
        if self.mode == Mode::Player && self.mpv_loads == 0 && self.play.shows_nothing() {
            util::trace("mpv zeigt kein Bild");
            self.fail(tx("Dieses Bildformat kann nicht gelesen werden", "This picture format cannot be read").into());
        }
        self.sync_taskbar();
        self.sync_media();
    }

    fn on_mpv_event(&mut self, e: Event) {
        let p = &mut self.play;
        let mut repaint = true;
        match e {
            Event::Prop(id, v) => match id {
                PROP_TIME => {
                    let before = p.time;
                    p.time = v.f64().unwrap_or(0.0);
                    // repaint only when the clock or the bar visibly moves
                    let secs = p.time as u64;
                    let px = if p.duration > 0.0 { (gfx::rw(&self.ui.seek_rect) * (p.time / p.duration) as f32 * 2.0) as i32 } else { 0 };
                    repaint = self.ui.fade > 0.0 && (secs, px) != self.ui.painted_time;
                    // the song's text goes on to its next line
                    if let Some(l) = self.lyrics.as_ref().filter(|_| !p.has_video) {
                        repaint |= if l.timed { l.at(before) != l.at(p.time) } else { before as u64 != secs };
                    }
                }
                PROP_DURATION => p.duration = v.f64().unwrap_or(0.0),
                PROP_PAUSE => p.paused = v.flag(),
                PROP_VOLUME => {
                    // mpv stays at 100 % while our filter amplifies
                    let mv = v.f64().unwrap_or(100.0);
                    p.volume = if self.boost > 100.0 && mv >= 99.5 { self.boost } else { mv };
                    self.s.volume = p.volume;
                }
                PROP_MUTE => {
                    p.muted = v.flag();
                    self.s.muted = p.muted;
                }
                PROP_SPEED => p.speed = v.f64().unwrap_or(1.0),
                PROP_CACHE => {
                    p.cache_time = v.f64().unwrap_or(0.0);
                    repaint = self.ui.fade > 0.0;
                }
                PROP_EOF => {
                    let was = p.eof;
                    p.eof = v.flag();
                    if p.eof && !was {
                        self.on_eof();
                        return;
                    }
                }
                PROP_AOUT => {
                    if let Val::Node(n) = v {
                        // the speakers as Windows has them, asked only while amplifying (it costs a
                        // COM round on every file); else only the sample rate is kept, as mpv's
                        // channels are the file's (5.1), not the speakers'
                        let layout = if self.boost > 100.0 {
                            Some(speaker_layout().map(str::to_string).unwrap_or_else(|| n.get("channels").str()))
                        } else {
                            self.aout.as_ref().map(|a| a.0.clone())
                        };
                        let out = layout.and_then(|l| out_format(&l, n.get("samplerate").i64()));
                        if self.store_aout(out) && self.boost > 100.0 {
                            if let Some(m) = &self.mpv {
                                m.set_str("af", &self.af_now());
                            }
                        }
                    }
                }
                PROP_TRACKS => {
                    if let Val::Node(n) = v {
                        self.read_tracks(&n);
                        self.play.track_raw = n;
                        // a video file that turns out to hold only sound: its cover now
                        if self.play.loaded && self.cover.is_none() && self.cover_want.is_none() {
                            self.load_cover();
                        }
                    }
                }
                PROP_CHAPTERS => {
                    if let Val::Node(n) = v {
                        p.chapters = n.list().iter().take(500).map(|c| (c.get("time").f64(), c.get("title").str())).collect();
                    }
                }
                PROP_FORMAT => p.fmt = if let Val::Str(s) = v { s } else { String::new() },
                PROP_VBITRATE => p.vbitrate = v.f64().unwrap_or(0.0),
                PROP_ABITRATE => p.abitrate = v.f64().unwrap_or(0.0),
                // before the file is loaded these belong to mpv's empty start window (960×540)
                PROP_DW if p.loaded => p.dw = if let Val::I64(v) = v { v } else { 0 },
                PROP_DH if p.loaded => {
                    p.dh = if let Val::I64(v) = v { v } else { 0 };
                    self.update_video_visibility();
                }
                PROP_TITLE => {
                    if let Val::Str(s) = v {
                        p.title = s;
                    }
                }
                PROP_META => {
                    if let Val::Node(n) = v {
                        p.meta_raw = n.clone();
                        p.artist = n.get_ci("artist");
                        if p.artist.is_empty() {
                            p.artist = n.get_ci("album_artist");
                        }
                        p.album = n.get_ci("album");
                        p.year = n.get_ci("date");
                        if p.year.is_empty() {
                            p.year = n.get_ci("year");
                        }
                        p.year = year4(&p.year);
                    }
                    self.lyrics_from_tags();
                }
                PROP_BUFFERING => p.buffering = v.flag(),
                PROP_SEEKABLE => p.seekable = v.flag(),
                // a playlist ran out without one entry that plays (the last failed too)
                PROP_IDLE if v.flag() && p.entry_failed && self.mode == Mode::Player && !p.loaded && self.mpv_loads == 0 => {
                    util::trace("mpv Liste ohne abspielbaren Eintrag zu Ende");
                    self.fail(tx("Diese Datei kann nicht abgespielt werden", "This file cannot be played").into());
                    return;
                }
                // the media key Stop put the file (or the list) out
                PROP_IDLE if v.flag() && self.mode == Mode::Player && p.loaded && !p.still && self.mpv_loads == 0 => {
                    p.stopped = true;
                    p.paused = true;
                }
                PROP_HWDEC => p.hwdec = if let Val::Str(s) = v { s } else { String::new() },
                PROP_FPS => p.fps = v.f64().unwrap_or(0.0),
                PROP_CHAPTER => p.chapter = if let Val::I64(v) = v { v } else { -1 },
                PROP_ENTRIES => p.entries = if let Val::I64(v) = v { v } else { 0 },
                PROP_LOOP => p.loop_file = matches!(&v, Val::Str(s) if s != "no"),
                PROP_GAMMA => p.gamma = if let Val::Str(s) = v { s } else { String::new() },
                _ => repaint = false,
            },
            Event::StartFile => {
                p.loaded = false;
                p.error = None;
                p.entry_failed = false;
            }
            Event::CommandReply { id, error, result } => {
                if id == FRAME_COPY_REPLY || id == FRAME_SAVE_REPLY {
                    self.frame_written(id, error >= 0);
                } else if id == SUB_REPLY {
                    if let Some(name) = self.sub_adding.pop_front() {
                        let (text, icon) = if error >= 0 { (tx("Untertitel:", "Subtitles:"), '\u{E7F0}') } else { (tx("Untertitel nicht lesbar:", "Subtitles cannot be read:"), '\u{E783}') };
                        self.osd_text(format!("{text} {name}"), icon);
                    }
                } else if id == LOAD_REPLY {
                    // every load gets exactly one answer, in the order sent: the last one names
                    // the file now wanted (a playlist file's entries come after it)
                    self.mpv_loads = self.mpv_loads.saturating_sub(1);
                    if self.mpv_loads == 0 {
                        self.mpv_entry = if error < 0 { 0 } else { result.get("playlist_entry_id").i64() };
                    }
                }
                repaint = false;
            }
            Event::FileLoaded => {
                p.loaded = true;
                p.eof = false;
                self.update_video_visibility();
                self.load_cover();
                if let Some(c) = &self.cur {
                    util::trace(&format!("Wiedergabe bereit nach {:.1} ms seit Öffnen", (util::now() - c.opened) * 1000.0));
                }
                self.add_waiting_subtitles();
            }
            Event::EndFile { reason, error, entry } => {
                if reason == mpv::END_ERROR && (self.mpv_loads > 0 || entry < self.mpv_entry) {
                    // a file before failed just as the next one was asked for
                    util::trace(&format!("mpv Fehler {error} der vorigen Datei"));
                } else if reason == mpv::END_ERROR && self.mpv_entry > 0 && entry > self.mpv_entry && self.mode == Mode::Player {
                    // an entry of a playlist (they come after the list file): mpv goes on with the next;
                    // after the last one it goes idle (PROP_IDLE)
                    util::trace(&format!("mpv Fehler {error} in Eintrag {entry}"));
                    p.entry_failed = true;
                    self.osd(tx("Eintrag nicht abspielbar, weiter mit dem nächsten", "Entry cannot be played, on to the next"), '\u{E783}');
                } else if reason == mpv::END_ERROR && self.mode == Mode::Player {
                    util::trace(&format!("mpv Fehler {error}"));
                    let still = p.still;
                    let msg = if still {
                        tx("Dieses Bildformat kann nicht gelesen werden", "This picture format cannot be read")
                    } else {
                        tx("Diese Datei kann nicht abgespielt werden", "This file cannot be played")
                    };
                    self.fail(msg.into());
                } else if reason == mpv::END_STOP && self.mode == Mode::Player && p.loaded && !p.still && p.entries <= 1 && self.mpv_loads == 0 && entry >= self.mpv_entry {
                    // stopped by the media key, not by a file loaded after it: its place is kept
                    // now, mpv forgets it
                    self.leave_current();
                    self.play.stopped_at = self.play.time;
                    self.play.stopped = true;
                    self.play.paused = true;
                }
            }
            Event::VideoReconfig => self.update_video_visibility(),
            // (another device: its filter is made anew)
            Event::AudioReconfig => self.settle_af(),
            Event::PlaybackRestart => {
                // (a loop jumps back on its own)
                self.settle_af();
                // the video runs: now our own GPU device may start
                self.start_gpu();
            }
            Event::Seek => {}
            Event::Shutdown => {
                self.mpv = None;
                // its answers for stills still on the way do not come any more
                self.frame_copy = None;
                self.frame_save = None;
                self.mpv_loads = 0;
                self.mpv_entry = 0;
                self.boost = 0.0;
                self.mpv_state = MpvState::Off;
            }
        }
        // a film from an archive keeps it in use while it plays
        if self.archive.is_some() && self.play.loaded {
            self.keep_archive();
        }
        // the place in a film is kept every minute while it plays
        if self.play.loaded && !self.play.paused && util::now() - self.recent_saved >= 60.0 {
            self.leave_current();
            self.keep_recent(60.0);
        }
        if repaint {
            self.redraw();
        }
    }

    /// The archive being read is marked as used (once a minute at most): another window making
    /// room in the cache leaves it alone.
    pub fn keep_archive(&mut self) {
        if util::now() - self.archive_touched > 60.0 {
            self.archive_touched = util::now();
            if let Some((_, d)) = &self.archive {
                crate::archive::touch(d);
            }
        }
    }

    /// The history to disk, when it was saved longer than `every` seconds ago.
    fn keep_recent(&mut self, every: f64) {
        let now = util::now();
        if now - self.recent_saved >= every {
            self.recent_saved = now;
            settings::save_recent_quick(&self.recent);
        }
    }

    fn read_tracks(&mut self, n: &mpv::Node) {
        self.play.tracks = n
            .list()
            .iter()
            .take(64)
            .map(|t| Track {
                id: t.get("id").i64(),
                kind: t.get("type").str(),
                title: t.get("title").str(),
                lang: t.get("lang").str(),
                codec_id: t.get("codec").str(),
                codec: Some(t.get("codec-desc").str()).filter(|s| !s.is_empty()).unwrap_or_else(|| t.get("codec").str()),
                // (the second subtitle counts as selected too)
                selected: t.get("selected").flag() && t.get("main-selection").i64() == 0,
                second: t.get("selected").flag() && t.get("main-selection").i64() == 1,
                albumart: t.get("albumart").flag(),
                external: t.get("external").flag(),
                channels: t.get("demux-channel-count").i64(),
                samplerate: t.get("demux-samplerate").i64(),
            })
            .collect();
        self.update_video_visibility();
        self.add_waiting_subtitles();
    }

    /// The film is loaded and its own tracks are known: what was dropped before comes after them.
    fn add_waiting_subtitles(&mut self) {
        if self.play.loaded && !self.play.tracks.is_empty() {
            for p in std::mem::take(&mut self.play.subs_waiting) {
                self.add_subtitle(&p);
            }
        }
    }

    /// Video track (not an album cover) → show mpv's window; songs get the own cover view.
    fn update_video_visibility(&mut self) {
        let has_video = self.play.tracks.iter().any(|t| t.kind == "video" && t.selected && !t.albumart) || self.play.still;
        self.play.has_video = has_video && self.play.dw > 0;
        let show = self.mode == Mode::Player && self.play.has_video;
        self.show_video(show);
        if show && self.play.dw > 0 {
            let size = (self.play.dw as u32, self.play.dh as u32);
            if !self.play.fitted {
                self.play.fitted = true;
                if self.fit_window_to(size.0, size.1) {
                    self.play.fitted_to = Some(size);
                }
            } else if self.play.fitted_to.is_some_and(|f| f != size) && self.fit_allowed() {
                // the real size came after the provisional one: follow it
                self.play.fitted_to = Some(size);
                win::fit_window(self.hwnd, size.0, size.1);
            }
        }
        self.redraw();
    }

    fn load_cover(&mut self) {
        // a video (its size may come only after loading, so has_video is still false then) has
        // its picture: no 600 px cover from Explorer, which would read the whole file on a NAS
        let video_track = self.play.tracks.iter().any(|t| t.kind == "video" && t.selected && !t.albumart);
        if self.play.has_video || self.play.still || video_track {
            return;
        }
        let Some(cur) = &self.cur else { return };
        // a video file: its tracks come after loading (not yet marked chosen then); asked again
        // once they say it holds only sound
        if cur.kind == Kind::Video && (self.play.tracks.is_empty() || self.play.tracks.iter().any(|t| t.kind == "video" && !t.albumart)) {
            return;
        }
        if cur.url.is_some() {
            return;
        }
        let path = cur.path.clone();
        // embedded cover through the shell, folder.jpg/cover.jpg beside it otherwise: made by the
        // thumbnail thread (a slow disk or a big picture would hold up the window at every song)
        self.cover_want = Some(path.clone());
        let _ = self.thumbs.request(path, COVER_PX);
    }

    /// The cover from the thumbnail thread (None: the song has none).
    fn set_cover(&mut self, t: Option<&crate::thumbs::Thumb>, bmp: Option<ID2D1Bitmap1>) {
        self.cover_want = None;
        self.media_cover(t);
        let g = self.gfx.as_ref();
        // 12 × 12 average: drawn stretched with linear filtering it is a soft, free blur
        let blur = t.and_then(|t| {
            let px = tiny(&t.pixels, t.w, t.h, 12);
            g?.bitmap(12, 12, 48, &px, true)
        });
        let (w, h) = t.map(|t| (t.w, t.h)).unwrap_or((0, 0));
        self.cover = Some(Cover { bmp, w, h, blur });
        self.redraw();
    }

    fn on_eof(&mut self) {
        if self.live_playing {
            self.end_live();
            return;
        }
        if self.play.still {
            return;
        }
        let audio = !self.play.has_video;
        let next = if audio { self.s.next_audio } else { self.s.next_video };
        // (not one from an archive: its unpacked copy goes away with the cache)
        // (the same rule as when leaving it: short clips played through stay out, they would push
        // the films with their places off the list)
        let worth = self.play.duration >= 60.0 || self.play.entries > 1;
        if let Some(c) = self.cur.as_ref().filter(|c| self.s.history && !from_cache(&c.path) && (worth || c.url.is_some())) {
            if let Some(key) = recent_key(c) {
                settings::touch_recent(&mut self.recent, &key, 0.0, self.play.duration);
            }
        }
        // (not while a folder or a network file opened meanwhile is on its way: that one comes
        // next, unless it brings nothing)
        if next && !self.play.loop_file && (self.opening_dir.is_some() || self.reaching.is_some()) {
            if let Some(c) = &self.cur {
                self.later.push(Later::Next(c.path.clone()));
            }
        } else if next && !self.play.loop_file && self.dialog_open() {
            self.eof_waits = true;
        } else if next && !self.play.loop_file {
            if let Some(i) = self.next_alike(self.idx, if audio { Kind::Audio } else { Kind::Video }) {
                self.play.eof = false;
                self.go_to(i);
                return;
            }
        }
        self.redraw();
    }

    /// The next file of that kind (song or film) in the list.
    pub fn next_alike(&self, at: usize, kind: Kind) -> Option<usize> {
        let n = self.list.len();
        (1..n).map(|d| at + d).take_while(|i| *i < n || self.s.wrap_around).map(|i| i % n).find(|i| self.list[*i].kind == kind)
    }

    /// A dialog about this file: going on to the next one would close it, and what is typed would
    /// be meant for that one. (The sound's stays open.)
    fn dialog_open(&self) -> bool {
        self.ui.confirm.is_some() || self.ui.sheet.as_ref().is_some_and(|s| !matches!(s, crate::sheet::Sheet::Sound))
    }

    /// Before a frame: the dialog is gone, what waited for it goes on.
    pub fn after_dialog(&mut self) {
        if self.eof_waits && !self.dialog_open() && self.filing == 0 {
            self.eof_waits = false;
            if self.mode == Mode::Player && self.play.eof {
                self.on_eof();
            }
        }
    }

    /// Plays the short video of a live photo; at its end the picture comes back.
    pub fn play_live(&mut self) {
        let Some(v) = self.live.clone() else { return };
        self.live_playing = true;
        self.play_av(v, false);
    }

    pub fn end_live(&mut self) {
        self.live_playing = false;
        if let Some(c) = self.cur.clone() {
            let live = self.live.take();
            self.show_picture(&c.path);
            self.live = live;
        }
        self.redraw();
    }

    pub fn live_playing(&self) -> bool {
        self.live_playing
    }

    pub fn toggle_pause(&mut self) {
        if self.play.stopped {
            let url = match (&self.live, self.live_playing, &self.cur) {
                (Some(v), true, _) => v.clone(),
                (_, _, Some(c)) => c.url.clone().unwrap_or_else(|| util::mpv_name(&c.path)),
                _ => return,
            };
            // (also without history, for a short clip and for one from an archive)
            let at = self.play.stopped_at;
            self.play_from(url, false, (at > 0.0).then_some(at));
            return;
        }
        let Some(m) = &self.mpv else { return };
        if self.play.eof {
            self.settle_af();
            m.command(&["seek", "0", "absolute"]);
            m.set_flag("pause", false);
            return;
        }
        m.set_flag("pause", !self.play.paused);
        self.osd(if self.play.paused { tx("Wiedergabe", "Play") } else { tx("Pause", "Pause") }, if self.play.paused { '\u{E768}' } else { '\u{E769}' });
    }

    /// Seek step for ← / →: 5 s, held longer 15 s, then 60 s.
    pub fn held_step(&mut self) -> f64 {
        let now = util::now();
        if !self.key_repeat {
            self.hold_since = now;
        }
        if !self.s.seek_accel || !self.key_repeat {
            return 5.0;
        }
        match now - self.hold_since {
            d if d > 3.0 => 60.0,
            d if d > 1.0 => 15.0,
            _ => 5.0,
        }
    }

    pub fn seek_rel(&mut self, secs: f64) {
        let Some(m) = &self.mpv else { return };
        // held down: jump to key frames, so every step shows a picture at once
        self.settle_af();
        m.command_async(&["seek", &format!("{secs}"), "relative", if self.key_repeat { "keyframes" } else { "exact" }]);
        let t = (self.play.time + secs).clamp(0.0, self.play.duration.max(0.0));
        self.osd_text(format!("{} / {}", util::fmt_time(t), util::fmt_time(self.play.duration)), if secs < 0.0 { '\u{EB9E}' } else { '\u{EB9D}' });
    }

    pub fn seek_abs(&mut self, t: f64, exact: bool) {
        let Some(m) = &self.mpv else { return };
        self.play.time = t;
        self.settle_af();
        m.command_async(&["seek", &format!("{t:.3}"), "absolute", if exact { "exact" } else { "keyframes" }]);
        self.redraw();
    }

    pub fn change_volume(&mut self, d: f64) {
        let v = (self.play.volume + d).clamp(0.0, self.s.vol_max as f64);
        self.set_volume(v);
    }

    /// Keeps the output format the boost mixes down to; true when it changed.
    fn store_aout(&mut self, out: Option<(String, i64)>) -> bool {
        if out.is_none() || out == self.aout {
            return false;
        }
        self.aout = out;
        if let Some((l, r)) = &self.aout {
            self.s.audio_out = format!("{l}@{r}");
        }
        util::trace(&format!("Ausgabe: {:?}", self.aout));
        true
    }

    pub fn set_volume(&mut self, v: f64) {
        if self.mpv.is_none() {
            return;
        }
        let v = v.round().clamp(0.0, self.s.vol_max as f64);
        // going over 100 %: the speakers may have changed since they were last asked
        if v > 100.0 && self.boost <= 100.0 {
            if let Some(l) = speaker_layout() {
                let rate = self.aout.as_ref().map_or(48_000, |a| a.1);
                self.store_aout(out_format(l, rate));
            }
        }
        let Some(m) = &self.mpv else { return };
        // set the boost before mpv reports the new volume back
        let was = self.boost;
        self.boost = if v > 100.0 { v } else { 0.0 };
        if v > 100.0 && was > 100.0 {
            // only the gain changes: the filter stays, no gap in the sound (mpv keeps the order)
            self.af_moved.set(true);
            m.command(&["af-command", "boost", "volume", &format!("{:.2}dB", boost_db(v)), "volume"]);
        } else if (v > 100.0) != (was > 100.0) {
            m.set_str("af", &self.af_now());
        }
        m.set_f64("volume", v.min(100.0));
        util::trace(&format!("Lautstärke {v:.0} %: mpv {:.0} %, Verstärkung {:+.2} dB, Filter {}", v.min(100.0), boost_db(v), self.af_now()));
        if self.play.muted {
            m.set_flag("mute", false);
        }
        self.play.volume = v;
        self.osd_text(format!("{} {:.0} %", tx("Lautstärke", "Volume"), v), vol_icon(v, false));
    }

    pub fn toggle_mute(&mut self) {
        let Some(m) = &self.mpv else { return };
        m.set_flag("mute", !self.play.muted);
        self.osd(if self.play.muted { tx("Ton an", "Sound on") } else { tx("Stumm", "Muted") }, if self.play.muted { vol_icon(self.play.volume, false) } else { '\u{E74F}' });
    }

    pub fn set_speed(&mut self, s: f64) {
        let Some(m) = &self.mpv else { return };
        let s = (s * 100.0).round() / 100.0;
        let s = s.clamp(0.1, 8.0);
        m.set_f64("speed", s);
        self.osd_text(format!("{} {}×", tx("Tempo", "Speed"), util::dec(s, if s.fract() == 0.0 { 0 } else { 2 }).trim_end_matches('0').trim_end_matches(',').trim_end_matches('.')), '\u{EC4A}');
    }

    pub fn step_speed(&mut self, up: bool) {
        const STEPS: [f64; 11] = [0.25, 0.5, 0.75, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 3.0];
        let cur = self.play.speed;
        let next = if up { STEPS.iter().find(|&&s| s > cur + 1e-3).copied().unwrap_or(4.0) } else { STEPS.iter().rev().find(|&&s| s < cur - 1e-3).copied().unwrap_or(0.25) };
        self.set_speed(next);
    }

    pub fn cycle_track(&mut self, kind: &str) {
        // next track of the kind; subtitles go through "off" after the last one
        let ids: Vec<i64> = self.play.tracks.iter().filter(|t| t.kind == kind).map(|t| t.id).collect();
        if ids.is_empty() {
            return;
        }
        let cur = self.play.tracks.iter().find(|t| t.kind == kind && t.selected).map(|t| t.id);
        let next = match cur.and_then(|c| ids.iter().position(|&i| i == c)) {
            Some(i) if i + 1 < ids.len() => ids[i + 1],
            Some(_) if kind == "sub" => -1,
            _ => ids[0],
        };
        self.set_track(kind, next);
        let t = self.play.tracks.iter().find(|t| t.kind == kind && t.id == next);
        let label = match t {
            Some(t) => track_label(t),
            None => tx("aus", "off").to_string(),
        };
        let head = if kind == "sub" { tx("Untertitel", "Subtitles") } else { tx("Tonspur", "Audio") };
        self.osd_text(format!("{head}: {label}"), if kind == "sub" { '\u{E7F0}' } else { '\u{E8D6}' });
    }

    pub fn set_track(&mut self, kind: &str, id: i64) {
        let Some(m) = &self.mpv else { return };
        let prop = if kind == "sub" { "sid" } else { "aid" };
        if kind == "audio" {
            self.settle_af();
        }
        // (mpv does not take a track that is shown as the second)
        if kind == "sub" && self.play.tracks.iter().any(|t| t.kind == "sub" && t.id == id && t.second) {
            m.set_str("secondary-sid", "no");
        }
        if id < 0 {
            m.set_str(prop, "no");
        } else {
            m.set_str(prop, &id.to_string());
        }
        // shown at once; mpv's own track list confirms it a moment later
        if kind == "sub" && id < 0 {
            // (the menu offers the second only beside a first)
            m.set_str("secondary-sid", "no");
        }
        for t in self.play.tracks.iter_mut().filter(|t| t.kind == kind) {
            t.selected = t.id == id;
            // (mpv shows a track once: chosen as the first, it is no longer the second)
            t.second &= t.id != id && id >= 0;
        }
        self.redraw();
    }

    pub fn frame_step(&mut self, back: bool) {
        if let Some(m) = &self.mpv {
            m.command(&[if back { "frame-back-step" } else { "frame-step" }]);
        }
    }

    /// Audio and subtitle track as chosen now, for the next time (0 = nothing special).
    fn chosen_tracks(&self) -> (i64, i64) {
        let t = &self.play.tracks;
        let audio: Vec<&Track> = t.iter().filter(|t| t.kind == "audio").collect();
        let subs: Vec<&Track> = t.iter().filter(|t| t.kind == "sub").collect();
        let aid = if audio.len() > 1 { audio.iter().find(|t| t.selected).map(|t| t.id).unwrap_or(0) } else { 0 };
        let sid = if subs.is_empty() { 0 } else { subs.iter().find(|t| t.selected).map(|t| t.id).unwrap_or(-1) };
        (aid, own_track(sid, self.play.subs_before))
    }

    /// B: start of the loop, then its end, then off.
    pub fn ab_loop(&mut self) {
        let Some(m) = &self.mpv else { return };
        let t = self.play.time;
        let msg = match self.play.ab {
            (None, _) => {
                self.play.ab = (Some(t), None);
                m.set_str("ab-loop-a", &format!("{t:.3}"));
                format!("{} {} · {}", tx("Schleife ab", "Loop from"), util::fmt_time(t), tx("B setzt das Ende", "B sets the end"))
            }
            (Some(a), None) if t > a + 0.3 => {
                self.play.ab.1 = Some(t);
                m.set_str("ab-loop-b", &format!("{t:.3}"));
                self.settle_af();
                m.command(&["seek", &format!("{a:.3}"), "absolute+exact"]);
                format!("{} {} – {}", tx("Schleife", "Loop"), util::fmt_time(a), util::fmt_time(t))
            }
            (Some(_), None) => tx("Das Ende muss nach dem Anfang liegen", "The end must come after the start").to_string(),
            _ => {
                self.play.ab = (None, None);
                m.set_str("ab-loop-a", "no");
                m.set_str("ab-loop-b", "no");
                tx("Schleife aus", "Loop off").to_string()
            }
        };
        self.osd_text(msg, '\u{E8ED}');
    }

    /// Ctrl+S in a video: the frame as PNG at full size, in the folder chosen in the settings.
    pub fn save_frame(&mut self) {
        if self.mode != Mode::Player || !self.play.has_video || self.play.still {
            return;
        }
        // one at a time: the next one's name is found before the first is written
        if self.frame_save.is_some() {
            return;
        }
        let Some(c) = &self.cur else { return };
        let Some(m) = &self.mpv else { return };
        let dir = match self.s.frame_dir {
            1 => util::desktop_dir(),
            2 if c.url.is_none() => self.home_of(c).parent().map(Path::to_path_buf).unwrap_or_else(util::desktop_dir),
            _ => util::pictures_dir().join("Gimbo Viewer"),
        };
        if std::fs::create_dir_all(&dir).is_err() {
            self.osd(tx("Zielordner nicht beschreibbar", "Target folder is not writable"), '\u{E783}');
            return;
        }
        let stem = still_name(&c.name, c.url.is_some(), if self.play.title.starts_with("http") { "" } else { &self.play.title });
        let at = util::fmt_time(self.play.time).replace(':', "-");
        let mut path = dir.join(format!("{stem} {at}.png"));
        let mut n = 2;
        while path.exists() {
            path = dir.join(format!("{stem} {at} ({n}).png"));
            n += 1;
        }
        // written by mpv on its own thread; said once it is there (or not)
        m.command_reply(FRAME_SAVE_REPLY, &["screenshot-to-file", &path.to_string_lossy(), "video"]);
        self.frame_save = Some(path);
    }

    /// mpv's answer to writing a still: saved (or copied), or why not.
    fn frame_written(&mut self, id: u64, ok: bool) {
        let slot = if id == FRAME_COPY_REPLY { &mut self.frame_copy } else { &mut self.frame_save };
        let Some(path) = slot.take() else { return };
        if !ok || !path.is_file() {
            self.osd(tx("Standbild konnte nicht geschrieben werden", "The still could not be written"), '\u{E783}');
        } else if id == FRAME_COPY_REPLY {
            // read on a worker; the next Ctrl+C waits until it is on the clipboard
            self.frame_copy = Some(path.clone());
            let seq = self.frame_seq;
            self.read_in_background(&path, move |p| {
                unsafe {
                    let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
                }
                let d = win::dib_of(p, 0, false, false);
                // (only on its way to the clipboard)
                let _ = std::fs::remove_file(p);
                Read::Copied(d, true, seq)
            });
        } else {
            self.osd_text(format!("{} {}", tx("Gespeichert:", "Saved:"), path.to_string_lossy()), '\u{E74E}');
        }
    }

    /// Z: pause after 15, 30, 60 or 90 minutes, then off again.
    pub fn sleep_cycle(&mut self) {
        let steps: &[u32] = match self.s.sleep_steps {
            1 => &[10, 20, 30, 45],
            2 => &[30, 60, 120],
            _ => &[15, 30, 60, 90],
        };
        let next = match self.sleep.map(|s| s.0) {
            None => Some(steps[0]),
            Some(m) => steps.iter().position(|&x| x == m).and_then(|i| steps.get(i + 1)).copied(),
        };
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_SLEEP);
        }
        match next {
            Some(min) => {
                self.sleep = Some((min, util::now() + min as f64 * 60.0));
                unsafe {
                    let _ = SetTimer(Some(self.hwnd), TIMER_SLEEP, 5000, None);
                }
                let what = if self.s.sleep_quit { tx("Schlaf-Timer: Ende in", "Sleep timer: closes in") } else { tx("Schlaf-Timer: Pause in", "Sleep timer: pause in") };
                self.osd_text(format!("{what} {min} min"), '\u{E708}');
            }
            None => {
                self.sleep = None;
                self.osd(tx("Schlaf-Timer aus", "Sleep timer off"), '\u{E708}');
            }
        }
    }

    pub fn on_sleep_timer(&mut self) {
        let Some((_, at)) = self.sleep else {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_SLEEP);
            }
            return;
        };
        if util::now() < at {
            return;
        }
        self.sleep = None;
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_SLEEP);
        }
        if self.s.sleep_quit {
            unsafe {
                let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            return;
        }
        if self.mode == Mode::Player && !self.play.paused {
            self.toggle_pause();
        }
        self.osd(tx("Schlaf-Timer: angehalten", "Sleep timer: paused"), '\u{E708}');
    }

    pub fn toggle_loop(&mut self) {
        if let Some(m) = &self.mpv {
            let on = !self.play.loop_file;
            m.set_str("loop-file", if on { "inf" } else { "no" });
            self.osd(if on { tx("Wiederholen an", "Repeat on") } else { tx("Wiederholen aus", "Repeat off") }, '\u{E8ED}');
        }
    }

    pub fn chapter_at(&self, t: f64) -> Option<&str> {
        self.play.chapters.iter().rev().find(|c| c.0 <= t + 0.01).map(|c| c.1.as_str()).filter(|s| !s.is_empty())
    }

    // ============================================================ window size

    /// After opening the first media file: window to the picture size, at most 90 % of the screen.
    /// Fits the window to the first media of the session; true if it did.
    pub fn fit_window_to(&mut self, w: u32, h: u32) -> bool {
        // (minimised, it has no size to fit: the first one seen counts)
        if !self.first_media || unsafe { IsIconic(self.hwnd) }.as_bool() {
            return false;
        }
        self.first_media = false;
        if !self.fit_allowed() || w == 0 || h == 0 {
            return false;
        }
        win::fit_window(self.hwnd, w, h);
        true
    }

    fn fit_allowed(&self) -> bool {
        self.s.start_size == 1 && !self.user_sized && !self.fullscreen && self.pip.is_none() && !unsafe { IsZoomed(self.hwnd).as_bool() }
    }

    // ============================================================ thumbnails

    /// Whether the thumbnail is made (or there is none to be had): nothing to ask for. Kept as
    /// one that is on screen.
    pub fn thumb_known(&self, path: &Path, size: u32) -> bool {
        let key = (path.to_path_buf(), size);
        let known = self.thumb_cache.contains_key(&key);
        self.thumb_used.borrow_mut().insert(key);
        known
    }

    /// Asks for a thumbnail that is missing, before all those already waiting.
    pub fn thumb_next(&self, path: &Path, size: u32) {
        if !self.thumbs.raise(path, size) {
            // (asks only if it is not being made just now)
            let _ = self.thumb(path, size);
        }
    }

    /// A picture already made, without asking for one.
    pub fn thumb_made(&self, path: &Path, size: u32) -> Option<(ID2D1Bitmap1, u32, u32)> {
        let key = (path.to_path_buf(), size);
        let t = self.thumb_cache.get(&key).cloned().flatten();
        self.thumb_used.borrow_mut().insert(key);
        t
    }

    /// Cached thumbnail, or None while the shell makes it (asked for once).
    pub fn thumb(&self, path: &Path, size: u32) -> Option<(ID2D1Bitmap1, u32, u32)> {
        let key = (path.to_path_buf(), size);
        self.thumb_used.borrow_mut().insert(key.clone());
        if let Some(t) = self.thumb_cache.get(&key) {
            return t.clone();
        }
        if self.thumb_wanted.borrow_mut().insert(key.clone()) {
            // a job the full queue gave up is forgotten, so the next frame asks for it again; the
            // song's cover is asked for again at once (nothing else would)
            let mut gone = self.thumbs.request(key.0, size);
            while let Some(g) = gone.take() {
                if g.1 == COVER_PX && self.cover_want.as_ref() == Some(&g.0) {
                    gone = self.thumbs.request(g.0, COVER_PX);
                } else {
                    self.thumb_wanted.borrow_mut().remove(&g);
                }
            }
        }
        None
    }

    // ============================================================ picture tools

    /// F5: one picture after the other, in the chosen rhythm.
    pub fn toggle_slideshow(&mut self) {
        if self.slideshow.is_some() {
            self.stop_slideshow();
            return;
        }
        if self.list.iter().filter(|e| e.kind.is_image()).count() < 2 {
            self.osd(tx("Für eine Diashow braucht es mehrere Bilder", "A slideshow needs several pictures"), '\u{E786}');
            return;
        }
        let made_full = self.s.slide_full && !self.fullscreen;
        if made_full {
            win::toggle_fullscreen(self);
        }
        self.slideshow = Some(made_full);
        unsafe {
            let _ = SetTimer(Some(self.hwnd), TIMER_SLIDE, (self.s.slide_secs * 1000.0) as u32, None);
        }
        self.keep_awake();
        self.osd_text(format!("{} · {} s · {}", tx("Diashow", "Slideshow"), trim_secs(self.s.slide_secs), tx("Esc beendet", "Esc ends")), '\u{E786}');
    }

    pub fn stop_slideshow(&mut self) {
        let Some(made_full) = self.slideshow.take() else { return };
        unsafe {
            use windows::Win32::System::Power::*;
            SetThreadExecutionState(ES_CONTINUOUS);
            let _ = KillTimer(Some(self.hwnd), TIMER_SLIDE);
        }
        if made_full && self.fullscreen {
            win::toggle_fullscreen(self);
        }
        self.osd(tx("Diashow beendet", "Slideshow ended"), '\u{E786}');
    }

    /// The screen stays on while a slideshow is seen, as with a film.
    fn keep_awake(&self) {
        use windows::Win32::System::Power::*;
        unsafe {
            let seen = !IsIconic(self.hwnd).as_bool();
            SetThreadExecutionState(if seen { ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS });
        }
    }

    pub fn on_slide_timer(&mut self) {
        if self.slideshow.is_none() {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_SLIDE);
            }
            return;
        }
        self.keep_awake();
        // Windows asks something about the picture shown (see `win::recycle`)
        if !unsafe { IsWindowEnabled(self.hwnd) }.as_bool() {
            return;
        }
        // a folder or network file opened meanwhile is on its way: it takes the window, the
        // slideshow waits
        if self.opening_dir.is_some() || self.reaching.is_some() {
            return;
        }
        // so it does while something is asked or drawn for the picture shown
        if self.ui.menu.is_some() || self.ui.asking() || self.crop_mode || self.save_asking || self.grid.is_some() {
            return;
        }
        let n = self.list.len();
        for step in 1..n {
            let i = self.idx + step;
            if i >= n && !self.s.wrap_around {
                break;
            }
            let i = i % n;
            if self.list[i].kind.is_image() {
                self.go_to(i);
                return;
            }
        }
        self.stop_slideshow();
    }

    /// Ctrl+S on a picture: the turn of the view goes into the file.
    pub fn save_rotation(&mut self) {
        let Some(c) = self.cur.clone() else { return };
        if c.url.is_some() {
            return;
        }
        if self.rot == 0 && !self.flip {
            self.osd(tx("Das Bild ist nicht gedreht (R, H)", "The picture is not turned (R, H)"), '\u{E7AD}');
            return;
        }
        if self.turning.is_some() {
            self.osd(tx("Eine Drehung wird noch gespeichert, gleich noch einmal versuchen", "A turn is still being saved, try again in a moment"), '\u{E783}');
            return;
        }
        // "Save as" is writing this very file: one of the two would be lost
        if self.still_saving(&c.path) {
            return;
        }
        if self.in_archive(&c.path) {
            self.osd(tx("Im Archiv lässt sich die Drehung nicht speichern, „Speichern unter“ geht", "A turn cannot be saved inside an archive, “Save as” can"), '\u{E783}');
            return;
        }
        // read, turned and written on a worker: a big PNG on a network drive takes seconds
        self.turning = Some(c.path.clone());
        let (rot, flip, color) = (self.rot, self.flip, self.s.color_manage);
        self.read_in_background(&c.path, move |p| {
            unsafe {
                let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            }
            Read::Turned(crate::edit::save_rotation(p, rot, flip, color))
        });
    }

    fn turned(&mut self, path: PathBuf, r: Result<bool, String>) {
        self.turning = None;
        match r {
            Ok(lossless) => {
                self.mark_again(&path);
                // pinned for comparing: the turn is in the file now, it is read again
                if let Some(c) = self.compare.as_mut().filter(|c| c.path == path) {
                    (c.rot, c.flip, c.bmp, c.asked_again) = (0, false, None, false);
                }
                if self.cur.as_ref().is_some_and(|c| c.path == path) && self.mode == Mode::Picture {
                    self.reload_current();
                } else {
                    // (its live photo plays: the picture comes back turned by the file itself)
                    if self.cur.as_ref().is_some_and(|c| c.path == path) {
                        self.rot = 0;
                        self.flip = false;
                    }
                    // left meanwhile: the unturned picture and its thumbnail are not shown again
                    self.pics.retain(|p| p.path != path);
                    self.thumb_cache.retain(|(p, _), _| *p != path);
                }
                self.osd(
                    if lossless { tx("Drehung gespeichert, ohne Qualitätsverlust", "Turn saved, without loss") } else { tx("Drehung gespeichert", "Turn saved") },
                    '\u{E74E}',
                );
            }
            Err(e) => {
                util::trace(&format!("Drehung nicht gespeichert: {e}"));
                self.osd_text(e, '\u{E783}')
            }
        }
    }

    /// Reads the current file again (after it was changed here or outside).
    pub fn reload_current(&mut self) {
        let Some(c) = self.cur.clone() else { return };
        // the picture held in memory is old now, whatever comes next (also when the folder
        // being read shows this very file)
        self.pics.retain(|p| p.path != c.path);
        self.thumb_cache.retain(|(p, _), _| p != &c.path);
        self.forget_content();
        // a folder opened meanwhile is being read (or a network file is on its way): it takes the
        // window, unless it brings nothing; a turn just saved no longer waits to be saved (a
        // second Ctrl+S would turn it again)
        if self.opening_dir.is_some() || self.reaching.is_some() {
            self.rot = 0;
            self.flip = false;
            self.later.push(Later::Reload(c.path));
            return;
        }
        let e = media::entry_for(&c.path);
        if let Some(old) = self.list.get_mut(self.idx).filter(|x| x.path == c.path) {
            *old = e.clone();
        }
        self.show_entry(e);
    }

    /// C: draw a cut-out with the mouse; Enter saves it as a new file.
    pub fn toggle_crop(&mut self) {
        if self.mode != Mode::Picture {
            self.crop_mode = false;
            self.crop = None;
            return;
        }
        self.crop_mode = !self.crop_mode;
        self.crop = None;
        if self.crop_mode && !self.fit {
            self.reset_view(true);
        }
        self.redraw();
    }

    /// The cut-out in whole picture pixels (x, y, w, h), when there is a usable one.
    pub fn crop_px(&self) -> Option<(u32, u32, u32, u32)> {
        let (x0, y0, x1, y1) = self.crop?;
        let (w, h) = (x1 - x0, y1 - y0);
        (w >= 2.0 && h >= 2.0).then(|| (x0.round() as u32, y0.round() as u32, w.round() as u32, h.round() as u32))
    }

    /// Where the picture is on screen (its bounding box, with turn and mirror).
    pub fn pic_screen_rect(&self) -> Option<Rect> {
        let p = self.cur_pic().filter(|p| p.bmp.is_some())?;
        let m = self.view_matrix();
        let pts = [(0.0, 0.0), (p.full_w as f32, 0.0), (0.0, p.full_h as f32), (p.full_w as f32, p.full_h as f32)];
        let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (x, y) in pts {
            let sx = x * m.M11 + y * m.M21 + m.M31;
            let sy = x * m.M12 + y * m.M22 + m.M32;
            l = l.min(sx);
            t = t.min(sy);
            r = r.max(sx);
            b = b.max(sy);
        }
        Some(Rect { left: l, top: t, right: r, bottom: b })
    }

    /// A window point in on-screen picture pixels (clamped to the picture).
    pub fn screen_to_pic(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let r = self.pic_screen_rect()?;
        let (w, h) = self.content_size()?;
        Some((((x - r.left) / self.scale).clamp(0.0, w), ((y - r.top) / self.scale).clamp(0.0, h)))
    }

    /// Turn and mirror of the view, without position and size.
    pub fn rot_flip_matrix(&self) -> Matrix3x2 {
        turn_matrix(self.rot, self.flip)
    }

    /// Ctrl+Shift+S (or Enter with a cut-out): the picture as seen, as a new file.
    pub fn save_as_dialog(&mut self) {
        if self.save_asking || !self.may_save_as() {
            return;
        }
        let Some(c) = &self.cur else { return };
        let src = self.home_of(c);
        // a free name is looked for by a worker: a NAS that fell asleep would hold up the window
        self.save_asking = true;
        self.read_in_background(&c.path, move |_| Read::SaveName(crate::edit::suggest_name(&src)));
    }

    /// Where a file made from this one belongs: beside it; from an archive beside the archive, not
    /// in the cache (that goes after a few days).
    fn home_of(&self, c: &Cur) -> PathBuf {
        match &self.archive {
            Some((arc, d)) if c.path.starts_with(d) => arc.with_file_name(&c.name),
            _ => c.path.clone(),
        }
    }

    /// Whether the picture shown can be saved as a file now (else says why not).
    fn may_save_as(&mut self) -> bool {
        if self.mode != Mode::Picture {
            return false;
        }
        let Some(c) = self.cur.clone() else { return false };
        if c.url.is_some() {
            return false;
        }
        if self.saving_as.is_some() {
            self.osd(tx("Es wird noch gespeichert, gleich noch einmal versuchen", "Still saving, try again in a moment"), '\u{E783}');
            return false;
        }
        // its turn being written: read later, the picture would be turned twice
        !self.still_saving(&c.path)
    }

    /// The dialog, starting from the free name found.
    fn save_as_named(&mut self, name: &Path) {
        if !self.may_save_as() {
            return;
        }
        let Some(c) = self.cur.clone() else { return };
        // what the user sees now: the dialog's own message loop may show the next picture meanwhile
        // (slideshow, a file handed over from Explorer)
        let crop = self.crop_px();
        let (rot, flip, color) = (self.rot, self.flip, self.s.color_manage);
        let Some(dest) = win::save_dialog(self.hwnd, name) else { return };
        // a turn of another picture is still being written to the file chosen
        if self.still_saving(&dest) {
            return;
        }
        // written on a worker: a big PNG or TIFF on a network drive takes seconds
        self.saving_as = Some(dest.clone());
        self.read_in_background(&c.path, move |p| {
            unsafe {
                let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            }
            let r = crate::edit::save_as(p, &dest, crop, rot, flip, color);
            Read::SavedAs(dest, r)
        });
    }

    /// `shown`: the saved picture is still the one on screen (else its crop is a new one).
    fn saved_as(&mut self, from: &Path, dest: PathBuf, r: Result<(), String>, shown: bool) {
        self.saving_as = None;
        match r {
            Ok(()) => {
                if shown {
                    self.crop_mode = false;
                    self.crop = None;
                }
                // written over a file of the folder: what is held of it is old now; the one on
                // screen is read again (without folder watching nobody else would)
                if from.to_string_lossy().eq_ignore_ascii_case(&dest.to_string_lossy()) {
                    self.mark_again(&dest);
                } else if self.marks.remove(&dest).is_some() {
                    // (another picture has that name now: the mark was not for it)
                    self.save_marks();
                }
                self.pics.retain(|p| p.path != dest);
                self.thumb_cache.retain(|(p, _), _| *p != dest);
                if self.cur.as_ref().is_some_and(|c| c.url.is_none() && c.path.to_string_lossy().eq_ignore_ascii_case(&dest.to_string_lossy())) {
                    self.reload_current();
                }
                self.osd_text(format!("{} {}", tx("Gespeichert:", "Saved:"), util::file_name(&dest)), '\u{E74E}');
                self.redraw();
            }
            Err(e) => self.osd_text(format!("{} {e}", tx("Nicht gespeichert:", "Not saved:")), '\u{E783}'),
        }
    }

    /// The map page for the place a photo was taken.
    pub fn open_map(&mut self) {
        let Some((lat, lon)) = self.cur_pic().and_then(|p| p.meta.as_ref()).and_then(|m| m.gps) else { return };
        let url = match self.s.map_service {
            1 => format!("https://www.google.com/maps/search/?api=1&query={lat:.6},{lon:.6}"),
            2 => format!("https://www.bing.com/maps?cp={lat:.6}~{lon:.6}&lvl=16&sp=point.{lat:.6}_{lon:.6}"),
            _ => format!("https://www.openstreetmap.org/?mlat={lat:.6}&mlon={lon:.6}#map=16/{lat:.6}/{lon:.6}"),
        };
        util::shell_open(&url);
    }

    /// Keeps the list in step with the folder: new, renamed and removed files appear at once.
    pub fn watch(&mut self, dir: &Path) {
        use std::sync::atomic::Ordering;
        // the same folder still watched (not gone and back since, like a stick pulled and put in again)
        let alive = self.watch_gone.load(Ordering::Relaxed) != self.watch_gen.load(Ordering::Relaxed);
        if !self.s.watch_folder || self.shot.is_some() || (self.watched.as_deref() == Some(dir) && alive) {
            return;
        }
        // let go of for a drive about to be removed: watched again only once it stays (a list
        // that was on its way meanwhile would hold the drive again)
        if self.watch_paused.as_ref().is_some_and(|(d, _)| d == dir) {
            return;
        }
        // the folder before lets go at once
        self.release_watch();
        self.watched = Some(dir.to_path_buf());
        let generation = self.watch_gen.fetch_add(1, Ordering::Relaxed) + 1;
        let Some(stop) = util::Event::new() else { return };
        let stop = std::sync::Arc::new(stop);
        let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let note_of = std::sync::Arc::new(std::sync::atomic::AtomicIsize::new(0));
        self.watch_stop = Some(WatchStop { stop: stop.clone(), done: done.clone(), note: note_of.clone() });
        let g = self.watch_gen.clone();
        let gone_at = self.watch_gone.clone();
        let tx_ = self.list_tx.clone();
        let sort = self.s.sort;
        let tree = self.s.subfolders;
        let hwnd = self.hwnd.0 as isize;
        let dir = dir.to_path_buf();
        std::thread::Builder::new()
            .name("folder-watch".into())
            .spawn(move || unsafe {
                use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
                use windows::Win32::Storage::FileSystem::*;
                use windows::Win32::System::Threading::WaitForMultipleObjects;
                use windows::Win32::UI::WindowsAndMessaging::*;
                let w = util::WStr::new(&dir);
                let Ok(h) = FindFirstChangeNotificationW(w.p(), tree, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE | if tree { FILE_NOTIFY_CHANGE_DIR_NAME } else { Default::default() }) else {
                    gone_at.store(generation, Ordering::Relaxed);
                    done.store(true, Ordering::Release);
                    return;
                };
                // the window hears when this drive is to be removed (a stick, an SD card): then
                // the folder is let go of at once, as Windows refuses to remove it while open
                let note = if util::on_network(&dir.to_string_lossy()) {
                    None
                } else {
                    CreateFileW(w.p(), FILE_READ_ATTRIBUTES.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, None).ok().and_then(|d| {
                        let f = DEV_BROADCAST_HANDLE { dbch_size: std::mem::size_of::<DEV_BROADCAST_HANDLE>() as u32, dbch_devicetype: DBT_DEVTYP_HANDLE.0, dbch_handle: d, ..Default::default() };
                        match RegisterDeviceNotificationW(HANDLE(hwnd as *mut _), &f as *const _ as *const _, DEVICE_NOTIFY_WINDOW_HANDLE) {
                            Ok(n) => {
                                // the window gives it up (after the removal, or when it watches
                                // another folder); told to stop already, this does
                                note_of.store(n.0 as isize, Ordering::Release);
                                if windows::Win32::System::Threading::WaitForSingleObject(stop.0, 0) == WAIT_OBJECT_0 {
                                    unregister_note(&note_of);
                                }
                                Some(d)
                            }
                            Err(_) => {
                                let _ = CloseHandle(d);
                                None
                            }
                        }
                    })
                };
                // a change, or (1) told to stop
                let wait = |ms: u32| WaitForMultipleObjects(&[h, stop.0], false, ms);
                let stopped = |r: windows::Win32::Foundation::WAIT_EVENT| r.0 == WAIT_OBJECT_0.0 + 1;
                while g.load(Ordering::Relaxed) == generation {
                    let r = wait(1000);
                    if stopped(r) {
                        break;
                    }
                    if r != WAIT_OBJECT_0 {
                        continue;
                    }
                    // a copy brings a change for every piece written: listed once it has been quiet
                    // for half a second, and while a big file keeps growing at most every 5 s
                    // fails once the folder is gone (stick pulled, share dropped): the handle stays
                    // signalled, and waiting on it would go round at full speed
                    if FindNextChangeNotification(h).is_err() {
                        gone_at.store(generation, Ordering::Relaxed);
                        break;
                    }
                    let until = util::now() + 5.0;
                    let mut gone = false;
                    while util::now() < until && g.load(Ordering::Relaxed) == generation {
                        let r = wait(500);
                        if r != WAIT_OBJECT_0 {
                            gone = stopped(r);
                            break;
                        }
                        if FindNextChangeNotification(h).is_err() {
                            gone = true;
                            gone_at.store(generation, Ordering::Relaxed);
                            break;
                        }
                    }
                    if gone {
                        break;
                    }
                    if g.load(Ordering::Relaxed) != generation {
                        break;
                    }
                    // a list broken off mid-way would make the rest of the folder vanish: the
                    // next change lists again
                    let Some(Ok(list)) = media::list_wanted(&dir, sort, tree) else { continue };
                    let _ = tx_.send((dir.clone(), list));
                    let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_LISTED, WPARAM(0), LPARAM(0));
                }
                let _ = FindCloseChangeNotification(h);
                if let Some(d) = note {
                    let _ = CloseHandle(d);
                }
                done.store(true, Ordering::Release);
            })
            .ok();
    }

    pub fn stop_watching(&mut self) {
        self.watched = None;
        self.watch_gen.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.release_watch();
    }

    /// The watching worker lets go of its folder now.
    fn release_watch(&mut self) {
        if let Some(w) = self.watch_stop.take() {
            w.stop.set();
            unregister_note(&w.note);
        }
        if let Some((_, note)) = self.watch_paused.take() {
            unregister_note(&note);
        }
    }

    /// A drive is about to be removed ("safely remove" of a stick or an SD card): the folder
    /// watched on it is let go of before Windows asks whether anything still uses it. Its
    /// registration stays, to hear whether the drive goes or stays.
    pub fn drive_leaving(&mut self) {
        // whatever still reads whole files lets go of them
        self.drop_checksum();
        self.stop_dupes();
        if let Some(gr) = &mut self.grid {
            gr.scanning = false;
        }
        if self.opening_dir.is_none() {
            media::TREE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        // (they look after every MB)
        let until = util::now() + 2.0;
        while crate::update::reading() && util::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let Some(w) = self.watch_stop.take() else { return };
        if let Some(d) = self.watched.take() {
            self.watch_paused = Some((d, w.note.clone()));
        }
        self.watch_gen.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        w.stop.set();
        // (a big folder on a slow card being listed just now may take this long)
        while !w.done.load(std::sync::atomic::Ordering::Acquire) && util::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// The drive went (`gone`), or stayed after all (removing it failed): then watched again.
    pub fn drive_decided(&mut self, gone: bool) {
        let Some((d, note)) = self.watch_paused.take() else { return };
        unregister_note(&note);
        if !gone {
            self.watch(&d);
        }
    }

    /// Several files at once (dropped together): they are the list, in the order given.
    pub fn open_many(&mut self, paths: Vec<PathBuf>) {
        self.reaching = None;
        // read by a worker like a folder (network drives): the answer comes to `on_listed` under
        // a name no folder has
        self.drops += 1;
        let key = PathBuf::from(format!("|drop|{}", self.drops));
        self.opening_dir = Some(key.clone());
        let tx = self.list_tx.clone();
        let sort = self.s.sort;
        let hwnd = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            let mut list: Vec<Entry> = Vec::new();
            for p in paths {
                if p.is_dir() {
                    list.extend(media::list_folder(&p, sort));
                } else if p.is_file() {
                    list.push(media::entry_for(&p));
                }
            }
            // a folder and a file out of it: that file once
            let mut seen = std::collections::HashSet::new();
            list.retain(|e| seen.insert(e.path.clone()));
            let _ = tx.send((key, list));
            unsafe {
                let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_LISTED, WPARAM(0), LPARAM(0));
            }
        });
        unsafe {
            let _ = SetTimer(Some(self.hwnd), TIMER_LISTING, 300, None);
        }
    }

    /// The dropped files and folders are read: they are the list, in the order given.
    fn opened_many(&mut self, mut list: Vec<Entry>) {
        self.end_listing();
        if list.is_empty() {
            self.osd(tx("Keine Bilder, Videos oder Musik gefunden", "No pictures, videos or music found"), '\u{E783}');
            self.do_later();
            return;
        }
        if list.len() == 1 {
            let p = list.remove(0).path;
            self.open_path(p);
            return;
        }
        self.close_grid();
        self.archive = None;
        let n = list.len();
        let first = list[0].clone();
        self.set_list(list);
        self.list_dir = None;
        // the folder open before must not take the list back when something changes there
        self.stop_watching();
        self.idx = 0;
        self.show_entry(first);
        self.osd_text(format!("{} {n} {}", tx("Wiedergabeliste:", "Playlist:"), tx("Dateien", "files")), '\u{E90B}');
    }

    /// A subtitle file dropped on a playing video becomes its subtitle track.
    pub fn add_subtitle(&mut self, p: &Path) -> bool {
        let ext = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        if !matches!(ext.as_str(), "srt" | "ass" | "ssa" | "vtt" | "sub" | "sup" | "idx" | "smi" | "lrc") {
            return false;
        }
        if self.mode != Mode::Player || self.play.still {
            return false;
        }
        let Some(m) = &self.mpv else { return false };
        if !self.play.loaded || self.play.tracks.is_empty() {
            self.play.subs_waiting.push(p.to_path_buf());
            return true;
        }
        if self.play.subs_before.is_none() {
            self.play.subs_before = Some(self.play.tracks.iter().filter(|t| t.kind == "sub").map(|t| t.id).max().unwrap_or(0));
        }
        // said once mpv has read it (or not)
        m.command_reply(SUB_REPLY, &["sub-add", &util::mpv_name(p), "select"]);
        self.sub_adding.push_back(util::file_name(p));
        true
    }

    pub fn on_taskbar_created(&mut self) {
        self.taskbar = crate::taskbar::Taskbar::new(self.hwnd);
        self.sync_taskbar();
    }

    /// Progress and Play/Pause on the taskbar button (only does something when that changed).
    pub fn sync_taskbar(&mut self) {
        let player = self.s.taskbar && self.mode == Mode::Player && !self.play.still && self.play.loaded;
        let progress = (player && self.play.duration > 0.0).then(|| self.play.time / self.play.duration);
        let skip = self.list.iter().filter(|e| e.kind.is_av()).count() > 1;
        let paused = self.play.paused || self.play.eof;
        if let Some(t) = self.taskbar.as_mut() {
            t.sync(player, paused, progress, skip);
        }
    }

    pub fn on_taskbar_button(&mut self, id: usize) {
        match id {
            crate::taskbar::BTN_PREV => self.go_av(-1),
            crate::taskbar::BTN_NEXT => self.go_av(1),
            crate::taskbar::BTN_PLAY => self.toggle_pause(),
            _ => return,
        }
        self.sync_taskbar();
        self.redraw();
    }

    pub fn on_seekprev(&mut self) {
        let f = self.seek_prev.as_ref().and_then(|p| p.done.lock().unwrap().take());
        if let Some(f) = f {
            if let Some(b) = self.gfx.as_ref().and_then(|g| g.bitmap(f.w, f.h, f.w * 4, &f.px, true)) {
                self.seek_bmp = Some((f.path, f.t, b));
                self.redraw();
            }
        }
    }

    /// The file the seek bar previews: a live photo plays its video, not the picture in the list.
    pub fn seek_path(&self) -> Option<PathBuf> {
        match (&self.live, self.live_playing) {
            (Some(v), true) => Some(PathBuf::from(v)),
            _ => self.cur.as_ref().map(|c| c.path.clone()),
        }
    }

    /// Asks for the picture at `t` of the playing file (local files with a video only).
    pub fn want_seek_picture(&mut self, t: f64) -> bool {
        let Some(c) = &self.cur else { return false };
        if !self.s.seek_preview || c.url.is_some() || !self.play.has_video || self.play.dw <= 0 || self.play.dh <= 0 || self.play.still {
            return false;
        }
        // a playlist: the file is the list, whose first entry would answer for every one
        if self.play.entries > 1 {
            return false;
        }
        let Some(path) = self.seek_path() else { return false };
        let w = 192u32;
        let h = ((w as f64 * self.play.dh as f64 / self.play.dw as f64).round() as u32).clamp(48, 192) & !1;
        // about 300 pictures over the whole length, never closer than a second
        let bucket = (t / (self.play.duration / 300.0).max(1.0)) as i64;
        let hwnd = self.hwnd;
        self.seek_prev.get_or_insert_with(|| crate::seekprev::Preview::start(hwnd, WM_SEEKPREV)).want(&path, t, bucket, w, h);
        true
    }

    pub fn on_thumb(&mut self) {
        while let Ok(r) = self.thumb_rx.try_recv() {
            match r {
                ThumbResult::Done(t) => {
                    let bmp = self.gfx.as_ref().and_then(|g| g.bitmap(t.w, t.h, t.w * 4, &t.pixels, t.opaque));
                    if t.size == COVER_PX && self.cover_want.as_ref() == Some(&t.path) {
                        self.set_cover(Some(&t), bmp.clone());
                    }
                    let key = (t.path, t.size);
                    self.thumb_wanted.borrow_mut().remove(&key);
                    // the player keeps its cover itself: kept here too, a day of music would fill
                    // the graphics memory (unless a tile of just that size shows it)
                    if key.1 != COVER_PX || self.thumb_used.borrow().contains(&key) {
                        self.thumb_cache.insert(key, bmp.map(|b| (b, t.w, t.h)));
                    }
                }
                ThumbResult::Failed(p, s, svg_data) => {
                    if s == COVER_PX && self.cover_want.as_ref() == Some(&p) {
                        self.set_cover(None, None);
                    }
                    self.thumb_wanted.borrow_mut().remove(&(p.clone(), s));
                    // SVG has no Explorer thumbnail: Direct2D draws a small one
                    let svg = svg_data.and_then(|d| self.gfx.as_ref()?.svg_thumb(&d, s));
                    self.thumb_cache.insert((p, s), svg);
                }
            }
        }
        // trimmed to what is on screen (a large grid may show more than the limit by itself)
        let shown = self.thumb_used.borrow().len();
        if self.thumb_cache.len() > 600.max(shown * 2) {
            let used = self.thumb_used.borrow();
            self.thumb_cache.retain(|k, _| used.contains(k));
            drop(used);
            self.thumbs.clear();
            self.thumb_wanted.borrow_mut().clear();
            // a cover on its way is still wanted
            if let Some(p) = self.cover_want.clone() {
                let _ = self.thumbs.request(p, COVER_PX);
            }
        }
        self.redraw();
    }

    /// Makes the GPU device on a worker (once); `on_gpu` takes it over.
    pub fn start_gpu(&mut self) {
        self.start_gpu_tries(1);
    }

    /// `tries`: after a driver reset the card may need a few seconds before it is there again.
    pub fn start_gpu_tries(&mut self, tries: u32) {
        if self.gpu_started || !self.gfx.as_ref().is_some_and(|g| g.warp) {
            return;
        }
        self.gpu_started = true;
        let target = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            for n in 0..tries {
                if n > 0 {
                    std::thread::sleep(std::time::Duration::from_secs(2));
                }
                if let Ok(p) = gfx::prepare(false) {
                    if !p.is_warp() {
                        let ptr = Box::into_raw(Box::new(p));
                        unsafe {
                            if PostMessageW(Some(HWND(target as *mut _)), WM_GPU, WPARAM(0), LPARAM(ptr as isize)).is_err() {
                                drop(Box::from_raw(ptr));
                            }
                        }
                        return;
                    }
                }
            }
        });
    }

    /// The GPU is ready: draw there from now on. Pictures move with their kept pixels.
    pub fn on_gpu(&mut self, p: gfx::Prepared) {
        // only from the CPU: a window rebuilt on the GPU meanwhile keeps its own device (its
        // pictures have no CPU copy to move over)
        let Some(g) = self.gfx.as_mut().filter(|g| g.warp) else { return };
        if g.adopt(p).is_err() {
            return;
        }
        let g = self.gfx.as_ref().unwrap();
        for pic in self.pics.iter_mut() {
            pic.bmp = match pic.cpu.take() {
                Some((stride, px)) => g.bitmap(pic.w, pic.h, stride, &px, pic.opaque),
                None => None,
            };
        }
        let cur = self.cur.as_ref().map(|c| c.path.clone());
        let lost: Vec<PathBuf> = self.pics.iter().filter(|p| p.bmp.is_none() && p.pending.is_none()).map(|p| p.path.clone()).collect();
        self.pics.retain(|p| p.bmp.is_some() || p.pending.is_some());
        for path in lost {
            if Some(&path) == cur.as_ref() && self.mode == Mode::Picture {
                self.request(&path, true, true);
            }
        }
        self.thumb_cache.clear();
        self.thumb_wanted.borrow_mut().clear();
        self.drop_other_bitmaps();
        if self.cover.take().is_some() {
            self.load_cover();
        }
        if self.mode == Mode::Svg {
            self.redo_svg();
        }
        // the first frame of the new chain right away
        self.paint();
    }

    /// GPU bitmaps are gone with the device: decode what is on screen again.
    /// Pictures of the old graphics device the new one cannot draw (drawing one fails the whole
    /// frame): PDF pages are asked for again, the seek-bar picture comes with the next hover.
    fn drop_other_bitmaps(&mut self) {
        if let Some(Doc::Pdf(v)) = &mut self.doc {
            v.bmps.clear();
            v.asked.clear();
        }
        self.seek_bmp = None;
        if let Some(p) = &mut self.seek_prev {
            p.asked = None;
        }
        // the pinned picture stays: it is read again (prefetch keeps it) and drawn once there
        if let Some(c) = &mut self.compare {
            c.bmp = None;
            c.asked_again = false;
        }
    }

    pub fn device_lost(&mut self) {
        self.pics.clear();
        self.thumb_cache.clear();
        self.thumb_wanted.borrow_mut().clear();
        self.drop_other_bitmaps();
        if self.cover.take().is_some() {
            self.load_cover();
        }
        self.svg = None;
        if let Some(c) = self.cur.clone() {
            if self.mode == Mode::Failed && self.fail_gpu && c.kind == Kind::Image {
                self.mode = Mode::Picture;
                self.fail_gpu = false;
            }
            match c.kind {
                Kind::Image if self.mode == Mode::Picture => self.request(&c.path, true, true),
                Kind::Svg => self.redo_svg(),
                _ => {}
            }
        }
    }

    // ============================================================ update

    pub fn update_available(&self) -> Option<crate::update::Release> {
        match &self.upd.lock().unwrap().status {
            crate::update::Status::Available(r) => Some(r.clone()),
            _ => None,
        }
    }

    pub fn on_update(&mut self) {
        let (checked, settled) = {
            let u = self.upd.lock().unwrap();
            (u.checked, crate::update::settled(&u.status, self.s.update_mode == 0, u.loaded))
        };
        if settled && checked > settings::past(self.s.update_checked, checked) {
            self.s.update_checked = checked;
        }
        if let Some(r) = self.update_available() {
            if self.s.update_mode == 0 && r.signed {
                // automatic: load quietly now, swap when the program closes
                crate::update::stage_auto(&self.upd, r, self.hwnd, WM_UPDATE);
            } else if !self.upd_told && self.s.update_mode == 1 {
                self.upd_told = true;
                self.osd_text(format!("{} {}", tx("Update verfügbar:", "Update available:"), crate::update::ver_text(r.version)), '\u{E895}');
            }
        }
        let staged = matches!(&self.upd.lock().unwrap().status, crate::update::Status::Staged(..));
        if staged && !self.upd_told {
            self.upd_told = true;
            self.osd(tx("Update geladen: wird beim Schließen installiert", "Update loaded: installs when you close"), '\u{E895}');
        }
        self.redraw();
    }

    /// Once a day, a while after the start (never in test runs).
    pub fn auto_update_check(&mut self) {
        if self.s.update_mode == 2 || self.shot.is_some() {
            return;
        }
        let now = crate::update::unix_now();
        if now.saturating_sub(settings::past(self.s.update_checked, now)) < 20 * 3600 {
            return;
        }
        crate::update::check(&self.upd, self.hwnd, WM_UPDATE, true, 4);
    }

    pub fn update_click(&mut self) {
        use crate::update::Status;
        let st = self.upd.lock().unwrap().status.clone();
        match st {
            // a turn or "Save as" still writing: the window would wait for it, frozen
            Status::Available(_) if self.busy_writing() => {
                self.osd(tx("Es wird noch gespeichert, gleich noch einmal versuchen", "Still saving, try again in a moment"), '\u{E783}');
            }
            Status::Available(r) if r.signed => {
                // a page of an archive is a copy in the cache: the archive itself opens again
                let reopen = match (&self.cur, &self.archive) {
                    (Some(c), Some((arc, _))) if self.in_archive(&c.path) => Some(arc.clone().into_os_string()),
                    (Some(c), _) => Some(c.url.clone().map(Into::into).unwrap_or_else(|| c.path.clone().into_os_string())),
                    _ => None,
                };
                self.save_all(false);
                crate::update::install(&self.upd, r, self.hwnd, WM_UPDATE, reopen);
            }
            Status::Loading { .. } => {
                self.upd.lock().unwrap().stop.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            Status::Checking | Status::Installing | Status::Staged(..) => {}
            _ => crate::update::check(&self.upd, self.hwnd, WM_UPDATE, false, 0),
        }
        self.redraw();
    }

    // ============================================================ saving

    /// `swap`: a loaded update goes in place (not while Windows shuts down: copying may be cut off).
    pub fn save_all(&mut self, swap: bool) {
        // the place in the video first, then silence: waiting for a save must not play on unseen
        // (nor start what a network path still being reached would open)
        self.reaching = None;
        self.leave_current();
        self.drop_checksum();
        if self.busy_writing() {
            // (Windows does not wait that long when it shuts down: the rest is safe before)
            self.save_state();
            if let Some(m) = &self.mpv {
                m.set_flag("pause", true);
            }
            self.finish_writing(!swap);
        }
        if swap {
            crate::update::apply_staged(&self.upd);
        }
        self.save_state();
    }

    /// The history, the settings and the window's place.
    fn save_state(&mut self) {
        settings::save_recent(&mut self.recent, false);
        // in full screen or picture in picture: the place from before counts, not the corner
        let before = if self.pip.is_some() { self.pip.as_ref() } else { self.saved_place.as_ref() };
        if let Some((x, y, w, h, max)) = win::placement(self.hwnd, self.fullscreen || self.pip.is_some(), before) {
            self.s.win = Some((x, y, w, h));
            self.s.maximized = max;
        }
        self.s.save();
    }

    // ============================================================ actions

    pub fn do_action(&mut self, a: Action) {
        self.ui.menu = None;
        match a {
            Action::Open => {
                if let Some(p) = win::open_dialog(self.hwnd, false) {
                    self.open_path(p);
                }
            }
            Action::OpenFolder => {
                if let Some(p) = win::open_dialog(self.hwnd, true) {
                    self.open_path(p);
                }
            }
            Action::Paste => self.paste(),
            Action::ShowInFolder if self.grid.is_some() => {
                if let Some(p) = self.grid_target() {
                    win::show_in_folder(&p);
                }
            }
            Action::CopyPath if self.grid.is_some() => {
                if let Some(p) = self.grid_target() {
                    if self.clip_text(&p.to_string_lossy()) {
                        self.osd(tx("Pfad kopiert", "Path copied"), '\u{E8C8}');
                    }
                }
            }
            Action::ShowInFolder => {
                if let Some(c) = &self.cur {
                    if c.url.is_none() {
                        win::show_in_folder(&c.path);
                    }
                }
            }
            Action::CopyPath => {
                if let Some(c) = &self.cur {
                    let s = c.url.clone().unwrap_or_else(|| c.path.to_string_lossy().into_owned());
                    if self.clip_text(&s) {
                        self.osd(tx("Pfad kopiert", "Path copied"), '\u{E8C8}');
                    }
                }
            }
            Action::CopyImage => self.copy_image(),
            Action::CopyText => {
                if !self.copy_selection() {
                    self.copy_all_text();
                }
            }
            Action::SelectAll => _ = self.select_all(),
            Action::PictureText => self.read_picture_text(),
            Action::RotateCw => self.rotate(true),
            Action::RotateCcw => self.rotate(false),
            Action::Flip => self.flip_h(),
            Action::Delete => self.ask_delete(),
            Action::Info => {
                self.s.info_panel = !self.s.info_panel;
                self.after_layout_change();
            }
            Action::Grid => self.toggle_grid(),
            Action::Filmstrip => {
                self.s.filmstrip = !self.s.filmstrip;
                self.osd(if self.s.filmstrip { tx("Filmstreifen an", "Film strip on") } else { tx("Filmstreifen aus", "Film strip off") }, '\u{E786}');
            }
            Action::OnTop => {
                self.s.on_top = !self.s.on_top;
                win::set_on_top(self.hwnd, self.s.on_top);
                self.osd(if self.s.on_top { tx("Immer im Vordergrund", "Always on top") } else { tx("Nicht mehr im Vordergrund", "No longer on top") }, '\u{E718}');
            }
            Action::Fullscreen => win::toggle_fullscreen(self),
            Action::Settings => {
                if self.ui.settings {
                    self.close_settings();
                } else {
                    self.ui.settings = true;
                    self.ui.info_peek = false;
                }
                self.ui.settings_scroll = 0.0;
                if self.changelog.is_empty() {
                    self.changelog = crate::update::changelog();
                }
            }
            Action::Quit => unsafe {
                let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            },
            Action::SubTrack(id) => self.set_track("sub", id),
            Action::AudioTrack(id) => self.set_track("audio", id),
            Action::Nothing => {}
            Action::SecondSub(id) => self.set_second_sub(id),
            Action::SubDelay(v) => self.sub_delay(v),
            Action::AudioDelay(v) => self.audio_delay(v),
            Action::SubSize(n) => self.sub_size(n),
            Action::SubPlace(n) => self.sub_place(n),
            Action::Speed(s) => self.set_speed(s),
            Action::LoopFile => self.toggle_loop(),
            Action::SaveFrame => self.save_frame(),
            Action::AbLoop => self.ab_loop(),
            Action::Sleep => self.sleep_cycle(),
            Action::Pip => win::toggle_pip(self),
            Action::Slideshow => self.toggle_slideshow(),
            Action::SaveRotation => self.save_rotation(),
            Action::SaveAs => self.save_as_dialog(),
            Action::Crop => self.toggle_crop(),
            Action::Compare => self.toggle_compare(),
            Action::OpenExternal => self.open_external(),
            Action::Rename => self.ask_rename(),
            Action::FileTo => self.ask_folder(),
            Action::Undo => self.undo_last(),
            Action::Cull => self.toggle_cull(),
            Action::Resize => self.ask_resize(),
            Action::Print => self.print(),
            Action::Lyrics => self.toggle_lyrics(),
            Action::Sound => self.open_sheet(crate::sheet::Sheet::Sound),
            Action::Wallpaper => {
                if let Some(c) = self.cur.clone() {
                    // Windows reads the whole picture while it is asked: on a worker, as a NAS or a
                    // large photo takes seconds
                    let copy = self.in_archive(&c.path);
                    self.read_in_background(&c.path, move |p| Read::Wallpaper(crate::edit::set_wallpaper(p, copy)));
                }
            }
        }
        self.redraw();
    }

    pub fn after_layout_change(&mut self) {
        win::layout_children(self);
        if self.fit {
            self.reset_view(false);
        } else {
            self.clamp_target();
        }
        self.redraw();
    }

    fn paste(&mut self) {
        if let Some(files) = win::clipboard_files(self.hwnd) {
            if let Some(f) = files.into_iter().next() {
                // (a file on a sleeping NAS is reached by a worker)
                self.open_arg(&f);
                return;
            }
        }
        if let Some(t) = win::clipboard_text(self.hwnd) {
            let t = t.trim().trim_matches('"').to_string();
            if media::is_url(&t) {
                self.open_url(t);
            } else if Path::new(&t).is_absolute() && (util::on_network(&t) || Path::new(&t).exists()) {
                self.open_arg(&t);
            } else {
                self.osd(tx("In der Zwischenablage ist kein Link und keine Datei", "The clipboard holds no link or file"), '\u{E783}');
            }
        }
    }

    fn copy_image(&mut self) {
        let Some(c) = self.cur.clone() else { return };
        if self.mode == Mode::Picture {
            // a big picture on a network drive takes seconds: read and turned on a worker; a held
            // key starts no more (each would hold the whole picture twice)
            if self.key_repeat || self.still_saving(&c.path) {
                return;
            }
            self.copy_seq += 1;
            let seq = self.copy_seq;
            let (rot, flip, color) = (self.rot, self.flip, self.s.color_manage);
            self.read_in_background(&c.path, move |p| {
                unsafe {
                    let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
                }
                Read::Copied(win::dib_of(p, rot, flip, color), false, seq)
            });
        } else if self.mode == Mode::Player && self.play.has_video {
            // a still of the current frame
            // written by mpv on its own thread (a 4K PNG takes a moment), copied once there
            // one at a time: a second Ctrl+C would delete the file the first is writing
            if let Some(m) = self.mpv.as_ref().filter(|_| self.frame_copy.is_none()) {
                let tmp = std::env::temp_dir().join(format!("GimboViewer-frame-{}.png", std::process::id()));
                let _ = std::fs::remove_file(&tmp);
                m.command_reply(FRAME_COPY_REPLY, &["screenshot-to-file", &tmp.to_string_lossy(), "video"]);
                self.frame_copy = Some(tmp);
                // numbered now: a picture copied while mpv writes is the newer one
                self.copy_seq += 1;
                self.frame_seq = self.copy_seq;
            }
        } else {
            self.do_action(Action::CopyPath);
        }
    }

    /// A file unpacked from an archive into the cache: turning or deleting it would only change
    /// the copy (and claim success), the archive stays as it is.
    pub fn in_archive(&self, p: &Path) -> bool {
        self.archive.as_ref().is_some_and(|(_, d)| p.starts_with(d))
    }

    /// Whether `p` may go to the recycle bin now (else says why not).
    fn may_delete(&mut self, p: &Path) -> bool {
        if self.in_archive(p) {
            self.osd(tx("Dateien in einem Archiv lassen sich hier nicht löschen", "Files inside an archive cannot be deleted here"), '\u{E783}');
            return false;
        }
        // its turn still being written: the finished file would come back after the delete
        !self.still_saving(p)
    }

    /// The file is still being written (its turn, Save as onto it): read now, it would be turned
    /// twice or come back after a delete. Says so.
    pub fn still_saving(&mut self, p: &Path) -> bool {
        // (Windows names are the same in any case: the save dialog may give another one)
        let same = |q: &Option<PathBuf>| q.as_ref().is_some_and(|q| q.to_string_lossy().to_lowercase() == p.to_string_lossy().to_lowercase());
        let busy = same(&self.turning) || same(&self.saving_as);
        if busy {
            self.osd(tx("Die Datei wird noch gespeichert, gleich noch einmal versuchen", "The file is still being saved, try again in a moment"), '\u{E783}');
        }
        busy
    }

    fn ask_delete(&mut self) {
        if self.grid.is_some() {
            if let Some(p) = self.grid_target().filter(|_| !self.key_repeat) {
                // scrolled out of sight: it is shown first, nothing goes unseen
                if let Some(gr) = self.grid.as_mut().filter(|gr| !gr.sel_shown) {
                    gr.reveal = true;
                } else if self.s.confirm_delete || win::no_bin(&p) {
                    if self.may_delete(&p) {
                        self.ui.confirm = Some(p);
                    }
                } else {
                    self.delete_now(&p);
                }
                self.redraw();
            }
            return;
        }
        let Some(c) = &self.cur else { return };
        // a held Del deletes one file, not one after the other
        if c.url.is_some() || self.mode == Mode::Start || self.key_repeat {
            return;
        }
        let p = c.path.clone();
        if !self.may_delete(&p) {
            return;
        }
        // (what cannot be brought back is asked for in any case)
        if self.s.confirm_delete || win::no_bin(&p) {
            self.ui.confirm = Some(p);
        } else {
            self.delete_now(&p);
        }
        self.redraw();
    }

    pub fn delete_now(&mut self, path: &Path) {
        self.ui.confirm = None;
        if !self.may_delete(path) {
            return;
        }
        // of equal files one has to stay: a list nobody watches (files dropped together) does not
        // tell when the other one went away
        if let Some(gr) = &mut self.grid
            && let Some(d) = &mut gr.dupes
        {
            let there = |p: &PathBuf| std::fs::metadata(p).is_ok_and(|m| gr.searched.get(p).is_some_and(|s| s.0 == m.len()));
            if !d.iter().any(|g| g.iter().any(|p| p == path) && g.iter().any(|p| p != path && there(p))) {
                drop_dupe(d, path);
                self.osd(tx("Nicht gelöscht: keine gleiche Datei mehr da", "Not deleted: no equal file left"), '\u{E783}');
                return;
            }
        }
        // another tile of the overview: what plays or shows now stays as it is
        let is_cur = self.cur.as_ref().is_none_or(|c| c.path == path);
        if is_cur {
            self.drop_checksum();
        }
        let freed = is_cur && self.free_current();
        let since = crate::filing::since_now();
        let done = win::recycle(self.hwnd, path);
        // (Windows may have asked meanwhile, and another file may have come up)
        let is_cur = is_cur && self.cur.as_ref().is_none_or(|c| c.path == path);
        if !done {
            self.osd(tx("Nicht gelöscht", "Not deleted"), '\u{E783}');
            // declined (no recycle bin there) or failed: the file plays on (is shown) where it was
            if is_cur && freed {
                self.hold_next(self.idx);
                self.go_to(self.idx);
            }
            return;
        }
        if win::no_bin(path) {
            self.osd(tx("Endgültig gelöscht", "Deleted for good"), '\u{E74D}');
        } else {
            self.undo.push(crate::filing::Undo { bin: vec![path.to_path_buf()], since, ..Default::default() });
            self.osd(tx("In den Papierkorb verschoben", "Moved to the recycle bin"), '\u{E74D}');
            // (too large for the bin, Windows has asked: looked up by a worker, a full bin takes a while)
            let (tx_, hwnd, path) = (self.read_tx.clone(), self.hwnd.0 as isize, path.to_path_buf());
            std::thread::spawn(move || {
                if crate::filing::in_a_bin(&path, since) == Some(false) && tx_.send((path, Read::NoBin(since))).is_ok() {
                    unsafe {
                        let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_READ, WPARAM(0), LPARAM(0));
                    }
                }
            });
        }
        self.taken_away(&[path.to_path_buf()], self.cur.is_none());
        self.redraw();
    }

    /// The player or a document lets go of the file shown (its place is kept, should Windows
    /// refuse); whether there was something to let go of.
    pub fn free_current(&mut self) -> bool {
        match self.mode {
            Mode::Player => {
                self.leave_current();
                self.stop_player();
            }
            // a Windows preview (Word, PDF …) keeps its file open as long as it shows it
            Mode::Doc => {
                self.close_doc();
                // an archive still being unpacked is held open by tar
                crate::archive::stop_and_let_go();
            }
            _ => return false,
        }
        true
    }

    /// These files are gone from where they were (deleted, moved): the list goes on without them,
    /// and if one was shown, with the file after it. `none`: nothing is shown at all.
    pub fn taken_away(&mut self, gone: &[PathBuf], none: bool) {
        let gone: std::collections::HashSet<&PathBuf> = gone.iter().collect();
        self.pics.retain(|p| !gone.contains(&p.path));
        // (a new file of that name is another picture)
        self.thumb_cache.retain(|(p, _), _| !gone.contains(p));
        // its place was noted in case Windows refused: a deleted file has none
        let names: std::collections::HashSet<String> = gone.iter().map(|p| p.to_string_lossy().to_ascii_lowercase()).collect();
        while let Some(i) = self.recent.iter().position(|r| names.contains(&r.path.to_ascii_lowercase())) {
            settings::forget_recent(&mut self.recent, i);
        }
        let marks = self.marks.len();
        self.marks.retain(|p, _| !gone.contains(p));
        if self.marks.len() != marks {
            self.save_marks();
        }
        let is_cur = none || self.cur.as_ref().is_some_and(|c| gone.contains(&c.path));
        if let Some(gr) = &mut self.grid {
            if let Some(d) = &mut gr.dupes {
                for p in &gone {
                    drop_dupe(d, p);
                }
            }
        }
        // the overview goes on with the tile after it, which need not be the next file of the list
        let next = self.grid.as_ref().and_then(|gr| {
            let chosen = &self.list.get(gr.sel)?.path;
            if !gone.contains(chosen) {
                return Some(chosen.clone());
            }
            let shown = |i: usize| self.list.get(i).is_some_and(|e| !gone.contains(&e.path) && self.on_tile(&e.path));
            next_tile(&gr.order, gr.sel, shown).map(|i| self.list[i].path.clone())
        });
        // the list moves up under the current file
        let before = self.list.iter().take(self.idx).filter(|e| gone.contains(&e.path)).count();
        self.list.retain(|e| !gone.contains(&e.path));
        self.idx -= before;
        if let Some(gr) = &mut self.grid {
            gr.sel = gr.sel.min(self.list.len().saturating_sub(1));
            gr.reveal = true;
        }
        self.grid_choose(next);
        if !is_cur {
            // (it stays as it is)
        } else if self.list.is_empty() {
            self.close_grid();
            self.cur = None;
            self.mode = Mode::Start;
        } else {
            let i = self.idx.min(self.list.len() - 1);
            self.hold_next(i);
            self.go_to(i);
        }
        self.redraw();
    }

    /// Behind the overview the file loaded next waits, it would play with nobody seeing it.
    pub fn hold_next(&mut self, i: usize) {
        self.held = self.list.get(i).filter(|_| self.grid.is_some()).map(|e| e.path.clone());
    }

    // ============================================================ keyboard

    /// A key from Windows: taken while one is recorded, else turned into the key the program knows.
    pub fn on_key_pressed(&mut self, vk: u16, ctrl: bool, shift: bool) -> bool {
        let k = crate::keys::Combo { vk, ctrl, shift };
        if let Some((ci, slot)) = self.ui.key_rec {
            self.ui.eat_char = true;
            self.record_key(ci, slot, k);
            return true;
        }
        if self.ui.sheet.is_some() {
            self.ui.eat_char = false;
            return alt_gr(ctrl) || self.on_key(vk, ctrl, shift);
        }
        if self.find_key(VIRTUAL_KEY(vk), ctrl, shift) {
            self.ui.eat_char = false;
            return true;
        }
        // typing in the settings goes on; a key that opens them is not the first letter of a search
        self.ui.eat_char = !self.ui.settings;
        if self.ui.settings || self.ui.asking() {
            return self.on_key(vk, ctrl, shift);
        }
        match crate::keys::translate(&self.s, k) {
            crate::keys::Turn::Key(t) => self.on_key(t.vk, t.ctrl, t.shift),
            crate::keys::Turn::View(t) => {
                self.view_key(VIRTUAL_KEY(t.vk));
                true
            }
            crate::keys::Turn::Nothing => true,
        }
    }

    /// A key of the overview, cropping or a text/PDF/3D view whose action is gone or off: only
    /// what the view itself does with it (open, move, scroll), nothing of the action.
    fn view_key(&mut self, k: VIRTUAL_KEY) {
        if self.ui.menu.is_some() {
            return;
        }
        if self.grid.is_some() {
            self.grid_key(k, false);
        } else if self.crop_mode {
            if k == VK_RETURN {
                self.save_as_dialog();
            }
        } else {
            self.doc_key(k, false, false);
        }
    }

    fn record_key(&mut self, ci: usize, slot: usize, k: crate::keys::Combo) {
        use crate::keys;
        // a modifier alone: wait for the key that comes with it
        if matches!(k.vk, 0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0..=0xA5) {
            return;
        }
        if let Some((cc, cs, ck, owner)) = self.ui.key_conflict.take() {
            if k.vk == VK_RETURN.0 {
                self.set_key(cc, cs, Some(ck), Some(owner));
            }
            self.ui.key_rec = None;
            self.redraw();
            return;
        }
        if k.vk == VK_ESCAPE.0 {
            self.ui.key_rec = None;
            self.redraw();
            return;
        }
        if !keys::assignable(k.vk) {
            return;
        }
        match keys::owner(&self.s, k) {
            Some(o) if o != ci => {
                self.ui.key_conflict = Some((ci, slot, k, o));
                self.redraw();
                return;
            }
            _ => self.set_key(ci, slot, Some(k), None),
        }
        self.ui.key_rec = None;
        self.redraw();
    }

    /// Puts a key in an action's place `slot` (None takes it away); `take_from` gives the
    /// other action the key that was there before, or drops the key there.
    pub fn set_key(&mut self, ci: usize, slot: usize, new: Option<crate::keys::Combo>, take_from: Option<usize>) {
        use crate::keys;
        let before = self.s.clone();
        let mut list = keys::keys_of(&self.s, ci);
        let old = list.get(slot).copied();
        match new {
            Some(k) if slot < list.len() => list[slot] = k,
            Some(k) => list.push(k),
            None if slot < list.len() => _ = list.remove(slot),
            None => {}
        }
        let mut seen = Vec::new();
        list.retain(|k| if seen.contains(k) { false } else { seen.push(*k); true });
        list.truncate(2);
        if let (Some(o), Some(k)) = (take_from, new) {
            let mut other = keys::keys_of(&self.s, o);
            if let Some(p) = other.iter().position(|x| *x == k) {
                match old {
                    Some(x) if !other.contains(&x) => other[p] = x,
                    _ => _ = other.remove(p),
                }
            }
            self.store_keys(o, other);
        }
        self.store_keys(ci, list);
        self.apply_settings(&before);
    }

    fn store_keys(&mut self, ci: usize, list: Vec<crate::keys::Combo>) {
        let c = &crate::keys::CMDS[ci];
        if list == c.defaults {
            self.s.keys.remove(c.id);
        } else {
            self.s.keys.insert(c.id.to_string(), list);
        }
    }

    pub fn on_key(&mut self, vk: u16, ctrl: bool, shift: bool) -> bool {
        let k = VIRTUAL_KEY(vk);
        if self.ui.sheet.is_some() {
            self.sheet_key(k, ctrl, shift);
            return true;
        }
        if self.ui.confirm.is_some() {
            match k {
                // a held key must not answer the question it just asked
                VK_RETURN | VK_DELETE if self.key_repeat => return true,
                VK_RETURN | VK_DELETE => {
                    if let Some(p) = self.ui.confirm.clone() {
                        self.delete_now(&p);
                    }
                }
                VK_ESCAPE => self.ui.confirm = None,
                _ => return true,
            }
            self.redraw();
            return true;
        }
        if self.grid.is_some() && !self.ui.settings && self.ui.menu.is_none() {
            if self.grid_key(k, ctrl) {
                return true;
            }
            // what acts on the shown file (turn, crop, copy, save, show in Explorer, copy path,
            // slideshow, playback) has no file to act on: the overview hides it. Settings, full
            // screen (F for a video), panels, opening pass.
            let passes = matches!(k, VK_F11 | VK_I | VK_T) || (k == VK_F && self.mode == Mode::Player && !self.play.still) || (ctrl && matches!(k, VK_OEM_COMMA | VK_O | VK_V));
            if !passes {
                return true;
            }
        }
        // an open menu takes the keys: Esc closes it, the rest would act behind it (a video
        // behind the overview, the next file under items made for the previous one). The keys a
        // player popup names in its title (S, A, [ ]) close it and do their part.
        if let Some(m) = &self.ui.menu {
            let named = m.title.is_some() && !ctrl && matches!(k, VK_S | VK_A | VK_OEM_4 | VK_OEM_6);
            if k == VK_ESCAPE || named {
                self.ui.menu = None;
                self.redraw();
            }
            if !named {
                return true;
            }
        }
        if self.ui.settings {
            if ctrl && k == VK_F {
                self.begin_edit(1);
                return true;
            }
            if ctrl && k == VK_TAB {
                let n = crate::ui::TABS.len();
                self.settings_tab(if shift { (self.ui.settings_tab + n - 1) % n } else { (self.ui.settings_tab + 1) % n });
                return true;
            }
            if self.ui.edit != 0 {
                let size = self.ui.edit >= 2;
                match k {
                    VK_BACK => {
                        if size {
                            self.ui.edit_buf.pop();
                        } else {
                            self.ui.search.pop();
                            self.ui.settings_scroll = 0.0;
                        }
                    }
                    VK_RETURN | VK_TAB => self.commit_edit(),
                    VK_ESCAPE => {
                        if !size && !self.ui.search.is_empty() {
                            self.ui.search.clear();
                        } else {
                            self.ui.edit = 0;
                            self.ui.edit_buf.clear();
                        }
                    }
                    VK_UP | VK_DOWN if size => {
                        let cur = if self.ui.edit == 2 { self.s.own_w } else { self.s.own_h };
                        let v: u32 = self.ui.edit_buf.parse().unwrap_or(cur);
                        let v = if k == VK_UP { v + 10 } else { v.saturating_sub(10) };
                        self.ui.edit_buf = v.to_string();
                    }
                    // letters and digits come as characters (WM_CHAR)
                    _ => {}
                }
                self.redraw();
                return true;
            }
            match k {
                VK_ESCAPE if !self.ui.search.is_empty() => {
                    self.ui.search.clear();
                    self.ui.settings_scroll = 0.0;
                }
                VK_ESCAPE => self.close_settings(),
                VK_END => self.ui.settings_scroll = 1e6,
                VK_HOME => self.ui.settings_scroll = 0.0,
                VK_NEXT | VK_DOWN => self.ui.settings_scroll += if k == VK_NEXT { 400.0 } else { 60.0 },
                VK_PRIOR | VK_UP => {
                    // from where the page really stands (End sets a large value that the next frame limits)
                    let at = self.ui.settings_scroll.min(self.ui.settings_max_scroll);
                    self.ui.settings_scroll = (at - if k == VK_PRIOR { 400.0 } else { 60.0 }).max(0.0)
                }
                _ => return false,
            }
            self.redraw();
            return true;
        }
        self.ui.last_move = util::now();
        let player = self.mode == Mode::Player && !self.play.still;
        let picture = matches!(self.mode, Mode::Picture | Mode::Svg);
        if self.doc_key(k, ctrl, shift) {
            return true;
        }
        if self.crop_mode {
            match k {
                VK_ESCAPE => {
                    self.toggle_crop();
                    return true;
                }
                VK_RETURN => {
                    self.save_as_dialog();
                    return true;
                }
                _ => {}
            }
        }
        if self.slideshow.is_some() && matches!(k, VK_ESCAPE | VK_F5) {
            self.stop_slideshow();
            self.redraw();
            return true;
        }
        match k {
            VK_F2 => self.ask_rename(),
            VK_M if ctrl => self.ask_folder(),
            VK_R if ctrl => self.ask_resize(),
            VK_Z if ctrl => self.undo_last(),
            VK_E if player && !ctrl => self.do_action(Action::Sound),
            VK_V if !ctrl && !shift => self.mark(true),
            VK_X if !ctrl && !shift => self.mark(false),
            VK_F5 => self.toggle_slideshow(),
            VK_K if picture || self.compare.is_some() => self.toggle_compare(),
            VK_L if self.live_playing => self.end_live(),
            VK_L if picture && self.live.is_some() => self.play_live(),
            VK_ESCAPE if self.live_playing => self.end_live(),
            VK_ESCAPE => {
                if self.fullscreen {
                    win::toggle_fullscreen(self);
                } else {
                    unsafe {
                        let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                    }
                }
            }
            VK_F11 | VK_RETURN => win::toggle_fullscreen(self),
            VK_SPACE if player => self.toggle_pause(),
            VK_SPACE => self.go(1),
            VK_LEFT if player && ctrl => self.seek_rel(-60.0),
            VK_RIGHT if player && ctrl => self.seek_rel(60.0),
            VK_LEFT if player => {
                let s = if shift { 1.0 } else { self.held_step() };
                self.seek_rel(-s)
            }
            VK_RIGHT if player => {
                let s = if shift { 1.0 } else { self.held_step() };
                self.seek_rel(s)
            }
            VK_UP if player => self.change_volume(5.0),
            VK_DOWN if player => self.change_volume(-5.0),
            // Umschalt/Strg+← → are the video's own steps: outside a video they do not stand in
            // for "next file" (switched off or moved, it would still run this way)
            VK_LEFT | VK_RIGHT if ctrl || shift => {}
            VK_LEFT | VK_PRIOR | VK_BACK => self.go(-1),
            VK_RIGHT | VK_NEXT => self.go(1),
            VK_UP if picture && !self.fit => self.pan_by(0.0, 80.0),
            VK_DOWN if picture && !self.fit => self.pan_by(0.0, -80.0),
            VK_UP => self.go(-1),
            VK_DOWN => self.go(1),
            VK_HOME if player => self.seek_abs(0.0, true),
            VK_HOME => self.go_to(0),
            VK_END => {
                if !self.list.is_empty() {
                    self.go_to(self.list.len() - 1)
                }
            }
            VK_DELETE => self.ask_delete(),
            VK_ADD | VK_OEM_PLUS if picture => self.zoom_center(1.25),
            VK_SUBTRACT | VK_OEM_MINUS if picture => self.zoom_center(0.8),
            VK_OEM_PLUS | VK_ADD if player => self.change_volume(5.0),
            VK_OEM_MINUS | VK_SUBTRACT if player => self.change_volume(-5.0),
            VK_0 | VK_NUMPAD0 => self.reset_view(false),
            VK_1 | VK_NUMPAD1 => self.actual_size(),
            VK_F if ctrl => self.grid_search(),
            VK_Y if player && !ctrl => self.toggle_lyrics(),
            VK_F => {
                if picture {
                    self.toggle_fill()
                } else {
                    win::toggle_fullscreen(self)
                }
            }
            VK_R => self.rotate(!shift),
            VK_H => self.flip_h(),
            VK_I if shift => self.toggle_info_all(),
            VK_I => self.do_action(Action::Info),
            VK_T => self.do_action(Action::Filmstrip),
            VK_G => self.toggle_grid(),
            VK_M if player => self.toggle_mute(),
            VK_L if player => self.toggle_loop(),
            VK_S if ctrl && player => self.save_frame(),
            VK_P if ctrl && (player || self.pip.is_some()) => win::toggle_pip(self),
            VK_P if ctrl => self.print(),
            VK_S if ctrl && shift && self.mode == Mode::Picture => self.save_as_dialog(),
            VK_S if ctrl && self.mode == Mode::Svg => self.osd(tx("Eine SVG-Grafik lässt sich nur gedreht ansehen, nicht gedreht speichern", "An SVG can be viewed turned, but not saved turned"), '\u{E7AD}'),
            VK_S if ctrl && picture => self.save_rotation(),
            VK_S if ctrl => {}
            VK_B if player => self.ab_loop(),
            VK_Z if player => self.sleep_cycle(),
            VK_S if player => self.cycle_track("sub"),
            VK_A if player && !ctrl => self.cycle_track("audio"),
            VK_J if player && !ctrl => self.sub_delay(if shift { -0.1 } else { 0.1 }),
            VK_N if player && !ctrl => self.audio_delay(if shift { -0.1 } else { 0.1 }),
            // Ctrl+, before the plain comma, which steps a frame back in a video
            VK_OEM_COMMA if ctrl => self.do_action(Action::Settings),
            VK_OEM_COMMA if player => self.frame_step(true),
            VK_OEM_PERIOD if player => self.frame_step(false),
            VK_OEM_4 if player => self.step_speed(false),
            VK_OEM_6 if player => self.step_speed(true),
            VK_O if ctrl => self.do_action(if shift { Action::OpenFolder } else { Action::Open }),
            VK_V if ctrl => self.paste(),
            VK_C if ctrl && shift => self.do_action(Action::CopyPath),
            VK_C if ctrl => self.copy_image(),
            VK_C if self.mode == Mode::Picture => self.toggle_crop(),
            VK_E if ctrl => self.do_action(Action::ShowInFolder),
            VK_P if player => self.toggle_pause(),
            _ => return false,
        }
        self.redraw();
        true
    }
}

/// Box-filtered n × n copy of a BGRA picture (opaque).
fn tiny(px: &[u8], w: u32, h: u32, n: u32) -> Vec<u8> {
    let mut out = vec![255u8; (n * n * 4) as usize];
    for ty in 0..n {
        let (y0, y1) = (ty * h / n, ((ty + 1) * h / n).max(ty * h / n + 1).min(h));
        for tx_ in 0..n {
            let (x0, x1) = (tx_ * w / n, ((tx_ + 1) * w / n).max(tx_ * w / n + 1).min(w));
            let mut acc = [0u64; 3];
            let mut cnt = 0u64;
            for y in y0..y1 {
                let row = (y * w * 4) as usize;
                for x in x0..x1 {
                    let i = row + (x * 4) as usize;
                    acc[0] += px[i] as u64;
                    acc[1] += px[i + 1] as u64;
                    acc[2] += px[i + 2] as u64;
                    cnt += 1;
                }
            }
            let o = ((ty * n + tx_) * 4) as usize;
            for c in 0..3 {
                out[o + c] = (acc[c] / cnt.max(1)) as u8;
            }
        }
    }
    out
}

pub fn vol_icon(v: f64, muted: bool) -> char {
    if muted || v <= 0.0 {
        '\u{E74F}'
    } else if v < 34.0 {
        '\u{E993}'
    } else if v < 67.0 {
        '\u{E994}'
    } else {
        '\u{E995}'
    }
}

pub fn track_label(t: &Track) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !t.title.is_empty() {
        parts.push(t.title.clone());
    }
    if !t.lang.is_empty() {
        parts.push(lang_name(&t.lang));
    }
    if parts.is_empty() {
        parts.push(format!("#{}", t.id));
    }
    let mut s = parts.join(" · ");
    if t.kind == "audio" && t.channels > 0 {
        s.push_str(&format!(" · {}", channels(t.channels)));
    }
    s
}

pub fn channels(n: i64) -> String {
    match n {
        1 => "Mono".into(),
        2 => "Stereo".into(),
        6 => "5.1".into(),
        8 => "7.1".into(),
        n => format!("{n} {}", tx("Kanäle", "channels")),
    }
}

pub fn lang_name(code: &str) -> String {
    let de = util::german();
    let n = match code.to_ascii_lowercase().as_str() {
        "de" | "deu" | "ger" => ["Deutsch", "German"],
        "en" | "eng" => ["Englisch", "English"],
        "fr" | "fra" | "fre" => ["Französisch", "French"],
        "es" | "spa" => ["Spanisch", "Spanish"],
        "it" | "ita" => ["Italienisch", "Italian"],
        "ja" | "jpn" => ["Japanisch", "Japanese"],
        "ru" | "rus" => ["Russisch", "Russian"],
        "pt" | "por" => ["Portugiesisch", "Portuguese"],
        "nl" | "nld" | "dut" => ["Niederländisch", "Dutch"],
        "pl" | "pol" => ["Polnisch", "Polish"],
        "tr" | "tur" => ["Türkisch", "Turkish"],
        "zh" | "chi" | "zho" => ["Chinesisch", "Chinese"],
        "ko" | "kor" => ["Koreanisch", "Korean"],
        _ => return code.to_string(),
    };
    n[if de { 0 } else { 1 }].to_string()
}

/// mpv's options for web pages (YouTube …): they need yt-dlp, without it the hook only costs
/// time. Not on the window thread: the PATH may hold many folders, or one on a sleeping disk.
fn ytdl_options() -> Vec<(&'static str, String)> {
    let Some(p) = util::ytdlp_path() else { return vec![("ytdl", "no".into())] };
    let p = p.to_string_lossy();
    // started by its full path, never looked up by name
    // (with its length in front, mpv's way to keep a comma in the path from splitting it)
    vec![("ytdl", "yes".into()), ("script-opts", format!("ytdl_hook-ytdl_path=%{}%{p}", p.len()))]
}

/// `\\?\C:\…` → `C:\…` (canonicalize adds the prefix).
/// The path as the file system spells it, without the \\?\ prefix.
/// The folder watcher's handles, seen from the window.
struct WatchStop {
    stop: std::sync::Arc<util::Event>,
    done: std::sync::Arc<std::sync::atomic::AtomicBool>,
    note: std::sync::Arc<std::sync::atomic::AtomicIsize>,
}

/// Gives up a registration for hearing of a drive's removal (once, whoever comes first).
fn unregister_note(note: &std::sync::atomic::AtomicIsize) {
    let n = note.swap(0, std::sync::atomic::Ordering::AcqRel);
    if n != 0 {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::UnregisterDeviceNotification(windows::Win32::UI::WindowsAndMessaging::HDEVNOTIFY(n as *mut _));
        }
    }
}

/// What a file or address goes by in the history. None for a name that is no proper text (half an
/// emoji): it could not be written down and found again.
fn recent_key(c: &Cur) -> Option<String> {
    c.url.clone().or_else(|| c.path.to_str().map(String::from))
}

/// AltGr reports itself as Ctrl with Alt: what comes of it is a character ("[", "€").
fn alt_gr(ctrl: bool) -> bool {
    ctrl && unsafe { GetKeyState(VK_MENU.0 as i32) } < 0
}

/// A file unpacked from an archive (into the cache), whether or not the archive is still open:
/// it goes away with the cache, so it is never remembered.
fn from_cache(p: &Path) -> bool {
    p.starts_with(util::cache_dir().join("archive"))
}

pub fn canonical(arg: impl AsRef<OsStr>) -> PathBuf {
    let p = PathBuf::from(arg.as_ref());
    std::fs::canonicalize(&p).map(|c| keep_drive(&p, strip_verbatim(&c))).unwrap_or(p)
}

/// A file on a connected network drive keeps its letter: Windows names it \\server\share\… when
/// asked for the full path, but the Open dialog and a file dropped here say Z:\…, and one file
/// under two names has two places to go on from and two cards on the start page.
fn keep_drive(asked: &Path, full: PathBuf) -> PathBuf {
    let letter = asked.to_string_lossy().as_bytes().get(1) == Some(&b':');
    if !letter || !full.to_string_lossy().starts_with(r"\\") {
        return full;
    }
    let Ok(own) = std::path::absolute(asked) else { return full };
    // below the letter each name is written as it is on the disk (typed z:\fotos, the folder is
    // Fotos): the list of the folder is compared with it
    let real: Vec<_> = full.components().rev().map(|c| c.as_os_str()).collect();
    let mut names: Vec<_> = own.components().rev().map(|c| c.as_os_str()).collect();
    for (n, r) in names.iter_mut().zip(&real) {
        if n.to_string_lossy().to_lowercase() == r.to_string_lossy().to_lowercase() {
            *n = r;
        }
    }
    names.iter().rev().collect()
}

pub fn strip_verbatim(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(r) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{r}"))
    } else if let Some(r) = s.strip_prefix(r"\\?\") {
        PathBuf::from(r)
    } else {
        p.to_path_buf()
    }
}

fn trim_secs(v: f32) -> String {
    if v.fract().abs() < 0.01 { format!("{v:.0}") } else { format!("{v:.1}").replace('.', if util::german() { "," } else { "." }) }
}

#[cfg(test)]
mod boost_tests {
    use super::*;

    #[test]
    fn year_from_any_date_tag() {
        assert_eq!(year4("2019-05-01"), "2019");
        assert_eq!(year4("Été 2019"), "Été ");
        assert_eq!(year4("１９９８年"), "１９９８");
        assert_eq!(year4("99"), "99");
    }

    #[test]
    fn boost_only_above_100() {
        assert_eq!(af_chain(None, false, 100.0, None), "");
        assert_eq!(af_chain(None, true, 80.0, None), NORMALIZE);
        assert_eq!(boost_db(100.0), 0.0);
        // 200 % is as loud as mpv's cubic curve: 2^3 = +18 dB
        assert!((boost_db(200.0) - 18.06).abs() < 0.01);
        let chain = af_chain(None, true, 150.0, None);
        assert!(chain.starts_with(NORMALIZE));
        assert!(chain.ends_with("@boost:lavfi=[volume=10.57dB,alimiter=limit=0.95:attack=2:release=40:level=0:asc=1]"));
        // mixed down to the speakers before the limit, so 5.1 summed into stereo cannot go over again
        let out = out_format("stereo", 48000);
        assert_eq!(af_chain(None, false, 200.0, out.as_ref()), "@boost:lavfi=[aformat=sample_rates=48000:channel_layouts=stereo,volume=18.06dB,alimiter=limit=0.95:attack=2:release=40:level=0:asc=1]");
        assert_eq!(out_format("fl-fr-weird", 48000), None);
        assert_eq!(out_format("5.1(side)", 0), None);
        // louder for every step
        let mut last = 0.0;
        for v in (101..=200).step_by(5) {
            let d = boost_db(v as f64);
            assert!(d > last);
            last = d;
        }
    }
}

#[cfg(test)]
mod turn_tests {
    use super::{same_place, turn_matrix};

    #[test]
    fn only_a_picture_that_never_shows_counts_as_damaged() {
        let play = |still, eof, dw| super::Play { still, loaded: true, eof, dw, ..Default::default() };
        assert!(play(true, true, 0).shows_nothing());
        // still being decoded; one that shows; a song at its end
        assert!(!play(true, false, 0).shows_nothing());
        assert!(!play(true, true, 100).shows_nothing());
        assert!(!play(false, true, 0).shows_nothing());
    }

    #[test]
    fn linked_zoom_shows_the_same_place_of_the_window() {
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 1e-5 && (a.1 - b.1).abs() < 1e-5;
        let up = turn_matrix(0, false);
        // both as they are, or both turned alike: the same place of the file
        for m in [up, turn_matrix(1, false), turn_matrix(3, true)] {
            assert!(near(same_place((0.2, 0.7), &m, &m), (0.2, 0.7)));
        }
        // a quarter to the right brings the top left of the file to the top right of the window
        assert!(near(same_place((0.0, 0.0), &turn_matrix(1, false), &up), (1.0, 0.0)));
        assert!(near(same_place((1.0, 0.0), &up, &turn_matrix(1, false)), (0.0, 0.0)));
        assert!(near(same_place((0.1, 0.3), &turn_matrix(0, true), &up), (0.9, 0.3)));
    }
}

#[cfg(test)]
mod pdf_tests {
    use super::same_page;

    #[test]
    fn a_pdf_stays_on_its_page() {
        let pages = |h: f32| (0..=100).map(|i| i as f32 * h).collect::<Vec<f32>>();
        // the info panel makes the pages smaller: page 50 stays, and comes back the same
        let there = same_page(&pages(1219.0), &pages(795.0), 49.25 * 1219.0);
        assert!((there / 795.0 - 49.25).abs() < 0.001, "{there}");
        assert!((same_page(&pages(795.0), &pages(1219.0), there) - 49.25 * 1219.0).abs() < 0.5);
        // the sizes of the pages before it come in
        let (old, new) = ([0.0, 100.0, 200.0, 300.0], [0.0, 50.0, 100.0, 200.0]);
        assert_eq!(same_page(&old, &new, 210.0), 110.0);
        assert_eq!(same_page(&old, &new, 0.0), 0.0);
        assert_eq!(same_page(&[], &new, 70.0), 70.0);
    }
}

#[cfg(test)]
mod name_tests {
    use super::{own_track, still_name};

    #[test]
    fn stills_get_a_name_windows_takes() {
        assert_eq!(still_name("Urlaub 2026.mkv", false, "x"), "Urlaub 2026");
        assert_eq!(still_name("https://www.youtube.com/watch?v=abc", true, "Wien: Teil 1/2?"), "Wien Teil 1 2");
        assert_eq!(still_name("https://www.youtube.com/watch?v=abc", true, ""), "Video");
        assert_eq!(still_name("https://x", true, "Und dann ..."), "Und dann");
        assert_eq!(still_name("https://x", true, &"ä".repeat(500)).chars().count(), 120);
    }

    #[test]
    fn subtitles_added_by_hand_are_not_remembered() {
        assert_eq!(own_track(2, None), 2);
        assert_eq!(own_track(2, Some(1)), 0);
        assert_eq!(own_track(1, Some(1)), 1);
        assert_eq!(own_track(-1, Some(1)), -1);
    }
}

#[cfg(test)]
mod grid_tests {
    use super::{Place, drop_dupe, dupe_shown, next_tile};
    use std::path::{Path, PathBuf};

    #[test]
    fn only_equal_files_still_there_have_a_tile() {
        let g = |v: &[&[&str]]| v.iter().map(|g| g.iter().map(PathBuf::from).collect()).collect::<Vec<Vec<PathBuf>>>();
        let mut d = g(&[&["a", "kopie_a"], &["c", "c2", "c3"]]);
        let all = |_: &PathBuf| true;
        assert!(dupe_shown(&d, Path::new("a"), all) && !dupe_shown(&d, Path::new("b"), all));
        // its copy went away outside: a has no tile any more
        assert!(!dupe_shown(&d, Path::new("a"), |p| p != Path::new("kopie_a")));
        assert!(dupe_shown(&d, Path::new("c"), |p| p != Path::new("c2")));
        // changed itself: it equals none, the two others still do
        assert!(!dupe_shown(&d, Path::new("c2"), |p| p != Path::new("c2")));
        // a and c2 deleted: the copy of a is no copy now, c and c3 still are
        drop_dupe(&mut d, Path::new("a"));
        drop_dupe(&mut d, Path::new("c2"));
        assert_eq!(d, g(&[&["c", "c3"]]));
        assert!(!dupe_shown(&d, Path::new("kopie_a"), all));
    }

    fn tiles(n: usize, cols: usize, step: f32) -> Vec<(usize, f32, f32)> {
        (0..n).map(|i| (i, (i % cols) as f32 * step, 8.0 + (i / cols) as f32 * step)).collect()
    }

    #[test]
    fn the_overview_stays_at_its_place() {
        let mut p = Place::default();
        let (t5, total) = (tiles(5000, 5, 160.0), 160_100.0);
        let mut scroll = p.follow(&t5, 5, 160.0, 0.0);
        p.note(&t5, 5, 160.0, scroll, false, total);
        // scrolled to file 2500 with the wheel
        scroll = 8.0 + 500.0 * 160.0;
        p.note(&t5, 5, 160.0, scroll, false, total);
        // wider step by step, with frames in between: always the row of that file
        for cols in [6usize, 7, 9, 12, 7, 5] {
            let step = 150.0 + cols as f32;
            let t = tiles(5000, cols, step);
            let to = p.follow(&t, cols, step, scroll);
            p.note(&t, cols, step, to, to != scroll, step * 1000.0);
            p.note(&t, cols, step, to, false, step * 1000.0);
            scroll = to;
            let top = t.iter().find(|t| t.2 + step > scroll + 1.0).unwrap().0;
            assert_eq!(top, 2500 / cols * cols, "{cols}");
        }
        // at the very top it stays at the top
        p.note(&t5, 5, 160.0, 0.0, false, total);
        assert_eq!(p.follow(&tiles(5000, 9, 90.0), 9, 90.0, 0.0), 0.0);
    }

    #[test]
    fn after_deleting_the_next_tile_is_chosen() {
        // of four files the overview shows 0 and 3, then 1 and 2 (equal files)
        let order = [0, 3, 1, 2];
        assert_eq!(next_tile(&order, 0, |i| i != 0), Some(3));
        // the pair of 0 is gone from view with it
        assert_eq!(next_tile(&order, 0, |i| i == 1 || i == 2), Some(1));
        assert_eq!(next_tile(&order, 2, |i| i != 2), Some(1));
        assert_eq!(next_tile(&order, 1, |i| i == 0 || i == 3), Some(3));
        assert_eq!(next_tile(&order, 0, |_| false), None);
        assert_eq!(next_tile(&[], 0, |_| true), None);
    }
}

#[cfg(test)]
mod path_tests {
    use super::keep_drive;
    use std::path::{Path, PathBuf};

    #[test]
    fn the_end_waits_for_work_that_goes_on() {
        use super::{Wait, patience};
        // on its way: waited for, however long it takes in all
        assert_eq!(patience(0.0, true, false, false), Wait::On);
        assert_eq!(patience(119.0, true, false, false), Wait::On);
        // stuck: told to stop, then a moment to clean up
        assert_eq!(patience(121.0, true, false, false), Wait::Stop);
        assert_eq!((patience(4.0, true, false, true), patience(6.0, true, false, true)), (Wait::On, Wait::End));
        // Windows shuts down
        assert_eq!((patience(3.0, true, true, false), patience(3.0, true, true, true)), (Wait::Stop, Wait::End));
        // a turn cannot be stopped
        assert_eq!((patience(60.0, false, true, false), patience(121.0, false, false, false)), (Wait::On, Wait::End));
    }

    #[test]
    fn a_network_drive_keeps_its_letter() {
        let unc = PathBuf::from(r"\\nas\fotos\2026\bild.jpg");
        assert_eq!(keep_drive(Path::new(r"Z:\2026\bild.jpg"), unc.clone()), PathBuf::from(r"Z:\2026\bild.jpg"));
        assert_eq!(keep_drive(Path::new(r"z:\2026\BILD.JPG"), unc.clone()), PathBuf::from(r"z:\2026\bild.jpg"));
        // (the letter may stand for a folder of the share)
        let deep = PathBuf::from(r"\\nas\daten\Fotos\2026\bild.jpg");
        assert_eq!(keep_drive(Path::new(r"Z:\FOTOS\2026\bild.jpg"), deep), PathBuf::from(r"Z:\Fotos\2026\bild.jpg"));
        // opened by its server name, it stays so; a local file gets the spelling Windows gives
        assert_eq!(keep_drive(&unc, unc.clone()), unc);
        let full = PathBuf::from(r"C:\Bilder 2026\a.jpg");
        assert_eq!(keep_drive(Path::new(r"C:\BILDER~1\a.jpg"), full.clone()), full);
    }
}
