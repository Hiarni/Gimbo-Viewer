//! What a file is (by extension) and the media files of a folder in Explorer order.

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_FILES, FILETIME, HANDLE};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_SYSTEM, FIND_FIRST_EX_LARGE_FETCH, FindClose, FindExInfoBasic,
    FindExSearchNameMatch, FindFirstFileExW, FindNextFileW, WIN32_FIND_DATAW,
};

use crate::util::{self, WStr};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// still image through WIC (with the codecs Windows has)
    Image,
    /// vector image through Direct2D
    Svg,
    /// image formats only ffmpeg reads; shown by mpv
    MpvImage,
    Video,
    Audio,
    /// text and source code, shown by the viewer itself
    Text,
    /// font files (TrueType, OpenType)
    Font,
    /// PDF, Office, XPS …: through the previews Windows has
    Doc,
    /// ZIP, 7z, RAR, comics: unpacked and browsed like a folder
    Archive,
    /// disc image: a DVD or Blu-ray plays, anything else opens like an archive
    Disc,
    /// STL, OBJ, PLY, glTF
    Model,
    Other,
}

impl Kind {
    pub fn is_image(self) -> bool {
        matches!(self, Kind::Image | Kind::Svg | Kind::MpvImage)
    }
    pub fn is_av(self) -> bool {
        matches!(self, Kind::Video | Kind::Audio)
    }
    /// pictures, videos and music (the rest is browsed only on request)
    pub fn is_media(self) -> bool {
        self.is_image() || self.is_av()
    }
}

const IMAGE: &[&str] = &[
    "jpg", "jpeg", "jpe", "jfif", "png", "bmp", "dib", "gif", "tif", "tiff", "ico", "cur", "dds", "webp", "heic", "heif", "hif", "avif",
    "jxl", "jxr", "wdp", "hdp", "arw", "cr2", "cr3", "crw", "nef", "nrw", "orf", "raf", "rw2", "dng", "pef", "srw", "3fr", "erf", "kdc", "mrw",
    "sr2", "srf", "x3f", "iiq", "rwl",
];
const MPV_IMAGE: &[&str] = &[
    "tga", "psd", "exr", "hdr", "pic", "qoi", "pcx", "pbm", "pgm", "ppm", "pnm", "pam", "pfm", "sgi", "rgb", "ras", "sun", "xbm", "xwd",
    "jp2", "j2k", "jpf", "jpx", "apng", "vbn", "fits", "ptx", "pix",
];
const VIDEO: &[&str] = &[
    "mkv", "mp4", "m4v", "mov", "avi", "wmv", "webm", "flv", "ts", "m2ts", "mts", "m2t", "mpg", "mpeg", "mpe", "m1v", "m2v", "vob", "ogv",
    "3gp", "3g2", "asf", "rm", "rmvb", "divx", "f4v", "mxf", "y4m", "hevc", "h264", "264", "265", "h265", "av1", "ivf", "dav", "trp", "tp",
    "evo", "nut", "qt", "amv", "mj2", "dv", "wtv", "dvr-ms", "bik", "ogm",
];
const AUDIO: &[&str] = &[
    "mp3", "flac", "m4a", "m4b", "aac", "ogg", "oga", "opus", "wav", "wma", "ape", "wv", "alac", "aiff", "aif", "aifc", "dsf", "dff", "mka",
    "ac3", "eac3", "dts", "dtshd", "thd", "tta", "mpc", "mp2", "mp1", "caf", "amr", "au", "snd", "spx", "w64", "rf64", "tak", "ofr", "shn",
    "mod", "xm", "it", "s3m", "mtm", "umx", "voc", "weba",
];
/// Playlists play through mpv like a video.
const LIST: &[&str] = &["m3u", "m3u8", "pls", "cue", "xspf"];

/// Every picture, video, song and playlist extension the program knows (for the file dialog).
pub fn media_exts() -> impl Iterator<Item = &'static str> {
    [IMAGE, MPV_IMAGE, &["svg", "svgz"], VIDEO, AUDIO, LIST].into_iter().flatten().copied()
}

pub fn kind_of_ext(ext: &str) -> Kind {
    if IMAGE.contains(&ext) {
        Kind::Image
    } else if ext == "svg" || ext == "svgz" {
        Kind::Svg
    } else if MPV_IMAGE.contains(&ext) {
        Kind::MpvImage
    } else if VIDEO.contains(&ext) || LIST.contains(&ext) {
        Kind::Video
    } else if AUDIO.contains(&ext) {
        Kind::Audio
    } else if crate::docs::TEXT.contains(&ext) {
        Kind::Text
    } else if crate::docs::FONT.contains(&ext) {
        Kind::Font
    } else if crate::docs::PREVIEW.contains(&ext) {
        Kind::Doc
    } else if crate::model::MODEL.contains(&ext) {
        Kind::Model
    } else if ext == "iso" {
        Kind::Disc
    } else if crate::archive::ARCHIVE.contains(&ext) {
        Kind::Archive
    } else {
        Kind::Other
    }
}

pub fn kind_of(p: &Path) -> Kind {
    kind_of_ext(&util::ext_lower(p))
}

pub fn is_url(s: &str) -> bool {
    let l = s.to_ascii_lowercase();
    ["http://", "https://", "rtmp://", "rtsp://", "rtp://", "udp://", "srt://", "mms://", "ftp://", "ytdl://"].iter().any(|p| l.starts_with(p))
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub path: PathBuf,
    pub kind: Kind,
    pub size: u64,
    /// 100 ns since 1601
    pub mtime: u64,
    name_w: Vec<u16>,
}

impl Entry {
    pub fn new(path: PathBuf, kind: Kind, size: u64, mtime: u64) -> Self {
        let name_w = util::wide(path.file_name().unwrap_or_default());
        Entry { path, kind, size, mtime, name_w }
    }
}

fn ft(f: FILETIME) -> u64 {
    (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort {
    Name,
    Date,
    Size,
}

/// All media files of a folder, sorted. Hidden and system files stay out.
pub fn list_folder(dir: &Path, sort: Sort) -> Vec<Entry> {
    list_folder_whole(dir, sort).unwrap_or_else(|part| part)
}

/// Counts up when a folder with its subfolders is not wanted any more: reading it stops.
pub static TREE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The files of a folder and of all folders in it (no hidden ones, no links to other places).
/// The error: what was read of the folder itself broke off. None: not wanted any more.
pub fn list_tree(dir: &Path, sort: Sort) -> Option<Result<Vec<Entry>, Vec<Entry>>> {
    use std::os::windows::fs::MetadataExt;
    use std::sync::atomic::Ordering;
    let run = TREE.load(Ordering::Relaxed);
    let mut out = match list_folder_whole(dir, sort) {
        Ok(l) => l,
        Err(l) => return Some(Err(l)),
    };
    let mut todo = vec![(dir.to_path_buf(), 0)];
    let mut broken = false;
    while let Some((d, depth)) = todo.pop() {
        let files = match std::fs::read_dir(&d) {
            Ok(f) => Some(f),
            Err(e) => {
                broken |= trouble(&e);
                None
            }
        };
        for e in files.into_iter().flatten() {
            let Ok(e) = e else {
                broken = true;
                break;
            };
            if TREE.load(Ordering::Relaxed) != run {
                return None;
            }
            // (on Windows this asks nothing of the disk: it came with the listing)
            let Ok(m) = e.metadata() else { continue };
            let skip = FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0 | FILE_ATTRIBUTE_REPARSE_POINT.0;
            if m.file_attributes() & FILE_ATTRIBUTE_DIRECTORY.0 == 0 || m.file_attributes() & skip != 0 {
                continue;
            }
            let sub = e.path();
            match list_folder_whole(&sub, sort) {
                Ok(l) => out.extend(l),
                Err(l) => {
                    out.extend(l);
                    broken |= std::fs::read_dir(&sub).err().is_none_or(|e| trouble(&e));
                }
            }
            if depth < 20 {
                todo.push((sub, depth + 1));
            }
        }
        // a whole drive: enough is enough
        if out.len() > 100_000 {
            break;
        }
    }
    sort_entries(&mut out, sort);
    // (the drive gone altogether: everything in it is "not found")
    broken |= !dir.is_dir();
    Some(if broken { Err(out) } else { Ok(out) })
}

/// A folder one may not read, gone since, damaged or of a cloud that is not running is left out;
/// any other trouble is the drive's, and a part of the list must not stand for all of it.
fn trouble(e: &std::io::Error) -> bool {
    use std::io::ErrorKind::*;
    !matches!(e.kind(), PermissionDenied | NotFound) && !matches!(e.raw_os_error(), Some(362 | 1392 | 1920))
}

/// One folder, or with all folders in it.
pub fn list_wanted(dir: &Path, sort: Sort, tree: bool) -> Option<Result<Vec<Entry>, Vec<Entry>>> {
    if tree { list_tree(dir, sort) } else { Some(list_folder_whole(dir, sort)) }
}

/// The folder's list, or (as the error) what came before reading broke off: a network drive that
/// hiccups mid-way, a folder that is gone. A part must not stand for the whole folder.
pub fn list_folder_whole(dir: &Path, sort: Sort) -> Result<Vec<Entry>, Vec<Entry>> {
    let whole;
    let mut out = Vec::new();
    let pattern = WStr::new(dir.join("*"));
    let mut data = WIN32_FIND_DATAW::default();
    let h: HANDLE = match unsafe {
        FindFirstFileExW(
            pattern.p(),
            FindExInfoBasic,
            &mut data as *mut _ as *mut _,
            FindExSearchNameMatch,
            None,
            FIND_FIRST_EX_LARGE_FETCH,
        )
    } {
        Ok(h) => h,
        // an empty drive root has no "." or "..": nothing found there is a whole, empty list
        Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => return Ok(out),
        Err(_) => return Err(out),
    };
    // a small .ts is opened to tell TypeScript from a recording: only on a local disk (on a NAS
    // a folder of 2000 stream pieces would take seconds) and not for a file only in the cloud
    // (opening it downloads it); at most 200 per folder
    let mut peeks = if util::on_network(&dir.to_string_lossy()) { 0 } else { 200 };
    loop {
        let attr = data.dwFileAttributes;
        let skip = attr & (FILE_ATTRIBUTE_DIRECTORY.0 | FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0) != 0;
        if !skip {
            let name = util::path_from_wide(&data.cFileName);
            let kind = kind_of(&name);
            if kind != Kind::Other {
                let size = (data.nFileSizeHigh as u64) << 32 | data.nFileSizeLow as u64;
                let path = dir.join(name);
                let peek = peeks > 0 && attr & CLOUD == 0;
                let before = kind;
                let kind = looked_at(&path, kind, size, peek);
                if peek && before == Kind::Video && util::ext_lower(&path) == "ts" && size < 4 << 20 {
                    peeks -= 1;
                }
                out.push(Entry::new(path, kind, size, ft(data.ftLastWriteTime)));
            }
        }
        if unsafe { FindNextFileW(h, &mut data) }.is_err() {
            whole = windows::core::Error::from_thread().code() == ERROR_NO_MORE_FILES.to_hresult();
            break;
        }
    }
    unsafe {
        let _ = FindClose(h);
    }
    sort_entries(&mut out, sort);
    if whole { Ok(out) } else { Err(out) }
}

pub fn sort_entries(v: &mut [Entry], sort: Sort) {
    match sort {
        Sort::Name => {
            v.sort_by(|a, b| util::cmp_logical(&a.name_w, &b.name_w));
            // files of several folders: one folder after the other
            let first = v.first().and_then(|e| e.path.parent());
            if v.iter().any(|e| e.path.parent() != first) {
                let mut dirs: Vec<PathBuf> = v.iter().filter_map(|e| e.path.parent()).collect::<std::collections::HashSet<_>>().into_iter().map(Path::to_path_buf).collect();
                // (a folder's own files stand before those of the folders in it)
                dirs.sort_by(|a, b| {
                    let (mut a, mut b) = (a.components(), b.components());
                    loop {
                        match (a.next(), b.next()) {
                            (None, None) => return std::cmp::Ordering::Equal,
                            (None, _) => return std::cmp::Ordering::Less,
                            (_, None) => return std::cmp::Ordering::Greater,
                            (Some(x), Some(y)) if x == y => {}
                            (Some(x), Some(y)) => return util::cmp_logical(&util::wide(Path::new(x.as_os_str())), &util::wide(Path::new(y.as_os_str()))),
                        }
                    }
                });
                let rank: std::collections::HashMap<&Path, usize> = dirs.iter().enumerate().map(|(i, d)| (d.as_path(), i)).collect();
                v.sort_by_key(|e| e.path.parent().and_then(|p| rank.get(p).copied()));
            }
        }
        Sort::Date => v.sort_by(|a, b| a.mtime.cmp(&b.mtime).then_with(|| util::cmp_logical(&a.name_w, &b.name_w))),
        Sort::Size => v.sort_by(|a, b| a.size.cmp(&b.size).then_with(|| util::cmp_logical(&a.name_w, &b.name_w))),
    }
}

impl Entry {
    /// a real file (not a stream from the web)
    pub fn url_free(&self) -> bool {
        !is_url(&self.path.to_string_lossy())
    }
}

/// The entry for one file, outside a folder listing.
pub fn entry_for(path: &Path) -> Entry {
    let md = std::fs::metadata(path).ok();
    let size = md.as_ref().map(|m| m.len()).unwrap_or(0);
    let mtime = md
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos() as u64 / 100 + 116_444_736_000_000_000)
        .unwrap_or(0);
    Entry::new(path.to_path_buf(), looked_at(path, kind_of(path), size, true), size, mtime)
}

/// The kind of one file, looked at only where the extension says two things (.ts, go.mod).
/// (Asked before the window shows: nothing on a network drive or only in the cloud is opened,
/// a sleeping NAS would keep the window from showing.)
pub fn kind_looked(path: &Path) -> Kind {
    use std::os::windows::fs::MetadataExt;
    let kind = looked_at(path, kind_of(path), 0, false);
    if kind != Kind::Video || util::ext_lower(path) != "ts" || util::on_network(&path.to_string_lossy()) {
        return kind;
    }
    match std::fs::metadata(path) {
        Ok(m) if m.file_attributes() & CLOUD == 0 => looked_at(path, kind, m.len(), true),
        _ => kind,
    }
}

/// offline, recall on open, recall on data access: a file only in the cloud
const CLOUD: u32 = 0x1000 | 0x40000 | 0x400000;

/// Two extensions mean two things: `.ts` is a TV recording or TypeScript, `go.mod` a Go module
/// list and not a tracker song. A small `.ts` without the recording's sync byte every 188
/// bytes is text (a recording of a few MB is still looked at quickly; larger ones are video).
fn looked_at(path: &Path, kind: Kind, size: u64, peek: bool) -> Kind {
    if kind == Kind::Audio && path.file_name().is_some_and(|n| n.eq_ignore_ascii_case("go.mod")) {
        return Kind::Text;
    }
    if !peek || kind != Kind::Video || size >= 4 << 20 || util::ext_lower(path) != "ts" {
        return kind;
    }
    let mut head = [0u8; 377];
    let n = std::fs::File::open(path).and_then(|mut f| std::io::Read::read(&mut f, &mut head)).unwrap_or(0);
    if n == 0 {
        return kind;
    }
    let sync = head[0] == 0x47 && (n <= 188 || head[188] == 0x47) && (n <= 376 || head[376] == 0x47);
    if sync { kind } else { Kind::Text }
}

/// A DVD or Blu-ray: a disc image, its folder, or the VIDEO_TS / BDMV folder itself.
/// Gives mpv's protocol and the device to set.
pub fn disc(path: &Path) -> Option<(&'static str, PathBuf)> {
    // a video or song is no folder: asked on every load, and on a sleeping network drive the
    // question alone takes seconds
    let ext = util::ext_lower(path);
    if kind_of_ext(&ext).is_av() || kind_of_ext(&ext).is_image() || path.to_string_lossy().contains("://") {
        return None;
    }
    if path.is_dir() {
        let name = path.file_name().map(|n| n.to_string_lossy().to_ascii_uppercase()).unwrap_or_default();
        let parent = || path.parent().map(Path::to_path_buf).unwrap_or_else(|| path.to_path_buf());
        return if name == "VIDEO_TS" {
            Some(("dvd", parent()))
        } else if name == "BDMV" {
            Some(("bd", parent()))
        } else if path.join("VIDEO_TS").is_dir() {
            Some(("dvd", path.to_path_buf()))
        } else if path.join("BDMV").is_dir() {
            Some(("bd", path.to_path_buf()))
        } else {
            None
        };
    }
    if util::ext_lower(path) != "iso" {
        return None;
    }
    iso_read(path).flatten().map(|k| (k, path.to_path_buf()))
}

/// What an .iso holds: a DVD ("dvd"), a Blu-ray ("bd"), or neither (Some(None)); None when it
/// could not be read. It reads up to 8 MB: asked first on a worker (a NAS), then known.
pub fn iso_read(path: &Path) -> Option<Option<&'static str>> {
    // opening an image asks twice (which way to open it, on a worker, then how to play it, in
    // the window): read once; a few kept, so another image opened meanwhile does not push it out
    static LAST: std::sync::Mutex<Vec<(PathBuf, Option<&'static str>)>> = std::sync::Mutex::new(Vec::new());
    if let Some((_, kind)) = LAST.lock().unwrap().iter().find(|(p, _)| p == path) {
        return Some(*kind);
    }
    // the folder names stand in the directory records near the start (ISO 9660 and UDF alike)
    let read = (|| {
        use std::io::Read;
        let mut f = std::fs::File::open(path).ok()?;
        let mut buf = vec![0u8; 8 << 20];
        let n = f.read(&mut buf).ok()?;
        let b = &buf[..n];
        let has = |w: &[u8]| b.windows(w.len()).any(|x| x == w);
        Some(if has(b"BDMV") && has(b"STREAM") {
            Some("bd")
        } else if has(b"VIDEO_TS") {
            Some("dvd")
        } else {
            None
        })
    })();
    // only an answer is remembered: a drive that did not wake in time is asked again next time
    let kind = read.flatten();
    if read.is_some() {
        let mut last = LAST.lock().unwrap();
        last.retain(|(p, _)| p != path);
        if last.len() >= 16 {
            last.remove(0);
        }
        last.push((path.to_path_buf(), kind));
    }
    read
}

/// The short video of a live or motion photo: a .mov or .mp4 of the same name next to it
/// (iPhone), or one put at the end of the JPEG (Google, Samsung). A string mpv can open.
pub fn live_video(path: &Path) -> Option<String> {
    let stem = path.file_stem()?.to_string_lossy().into_owned();
    let dir = path.parent()?;
    for ext in ["mov", "MOV", "mp4", "MP4"] {
        let v = dir.join(format!("{stem}.{ext}"));
        if v.is_file() {
            return Some(v.to_string_lossy().into_owned());
        }
    }
    if !matches!(util::ext_lower(path).as_str(), "jpg" | "jpeg" | "heic" | "heif") {
        return None;
    }
    use std::io::Read;
    let mut f = std::fs::File::open(path).ok()?;
    let mut head = vec![0u8; 128 * 1024];
    let n = f.read(&mut head).ok()?;
    let head = &head[..n];
    let tagged = [&b"MotionPhoto"[..], b"MicroVideo", b"motionphoto"].iter().any(|w| head.windows(w.len()).any(|x| x == *w));
    if !tagged {
        return None;
    }
    let all = std::fs::read(path).ok()?;
    let off = embedded_mp4(&all)?;
    Some(format!("slice://{off}@{}", path.display()))
}

/// Where an MP4 starts that was appended to a picture: the last `ftyp` box with a video brand.
fn embedded_mp4(b: &[u8]) -> Option<usize> {
    let brands: [&[u8]; 6] = [b"isom", b"mp42", b"mp41", b"avc1", b"iso5", b"qt  "];
    let mut i = b.len().saturating_sub(12);
    while i > 4096 {
        if &b[i..i + 4] == b"ftyp" && brands.contains(&&b[i + 4..i + 8]) {
            let size = u32::from_be_bytes([b[i - 4], b[i - 3], b[i - 2], b[i - 1]]) as usize;
            if (8..=256).contains(&size) {
                return Some(i - 4);
            }
        }
        i -= 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The setup offers exactly the types the app opens (installer\GimboViewer.iss is generated
    /// from these lists: after a change, run make_iss.py again).
    #[test]
    fn a_folder_lists_whole_or_says_so() {
        let d = crate::util::test_dir("gimbo-list-whole");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        for n in ["a.jpg", "b.mp4", "c.txt"] {
            std::fs::write(d.join(n), b"x").unwrap();
        }
        assert_eq!(list_folder_whole(&d, Sort::Name).map(|l| l.len()).ok(), Some(3));
        // gone: not taken as an empty folder
        let _ = std::fs::remove_dir_all(&d);
        assert!(list_folder_whole(&d, Sort::Name).is_err());
    }

    #[test]
    fn the_file_dialog_offers_every_media_type() {
        // the "All media" filter is built from this: each one must land in one of its kinds
        let n = media_exts().filter(|e| matches!(kind_of_ext(e), Kind::Image | Kind::Svg | Kind::MpvImage | Kind::Video | Kind::Audio)).count();
        assert_eq!(n, media_exts().count());
        for e in ["wtv", "qt", "m2t", "weba", "xspf", "aifc", "svgz", "iiq", "pfm", "jpx"] {
            assert!(media_exts().any(|x| x == e), "{e}");
        }
    }

    #[test]
    fn songs_and_videos_are_no_discs() {
        // decided by the name alone, without asking the drive (a sleeping NAS answers in seconds)
        assert!(super::disc(std::path::Path::new(r"\\nirgends-1234\filme\a.mkv")).is_none());
        assert!(super::disc(std::path::Path::new("https://example.com/a.mp4")).is_none());
    }

    #[test]
    fn setup_knows_every_type() {
        let iss = include_str!("../installer/GimboViewer.iss").to_ascii_lowercase();
        let comics: &[&str] = &["cbz", "cb7", "cbr", "cbt", "epub", "svg", "svgz", "pdf"];
        let want: std::collections::BTreeSet<&str> =
            [IMAGE, MPV_IMAGE, VIDEO, AUDIO, LIST, crate::model::MODEL, comics].iter().flat_map(|l| l.iter()).copied().collect();
        let got: std::collections::BTreeSet<String> = iss
            .lines()
            .filter_map(|l| l.split("software\\classes\\.").nth(1)?.split_once("\\openwithprogids\"").map(|(e, _)| e.to_string()))
            .collect();
        let want: std::collections::BTreeSet<String> = want.into_iter().map(str::to_string).collect();
        assert_eq!(want.difference(&got).collect::<Vec<_>>(), Vec::<&String>::new(), "missing in the setup");
        assert_eq!(got.difference(&want).collect::<Vec<_>>(), Vec::<&String>::new(), "only in the setup");
    }
    #[test]
    fn kinds() {
        assert_eq!(kind_of(Path::new("a.JPG")), Kind::Image);
        assert_eq!(kind_of(Path::new("a.mkv")), Kind::Video);
        assert_eq!(kind_of(Path::new("a.flac")), Kind::Audio);
        assert_eq!(kind_of(Path::new("a.svg")), Kind::Svg);
        assert_eq!(kind_of(Path::new("a.tga")), Kind::MpvImage);
        assert_eq!(kind_of(Path::new("a.txt")), Kind::Text);
        assert_eq!(kind_of(Path::new("a.svgz")), Kind::Svg);
        assert_eq!(kind_of(Path::new("a.otf")), Kind::Font);
        assert_eq!(kind_of(Path::new("a.docx")), Kind::Doc);
        assert_eq!(kind_of(Path::new("a.xyz")), Kind::Other);
        assert_eq!(kind_of(Path::new("a.iso")), Kind::Disc);
        // an image that cannot be read is not taken for files (it would be unpacked on a guess)
        let d = crate::util::test_dir("gimbo-iso-test");
        let _ = std::fs::create_dir_all(&d);
        assert_eq!(iso_read(&d.join("fehlt.iso")), None);
        std::fs::write(d.join("film.iso"), b"....VIDEO_TS....").unwrap();
        assert_eq!(iso_read(&d.join("film.iso")), Some(Some("dvd")));
        std::fs::write(d.join("daten.iso"), b"....DATEN....").unwrap();
        assert_eq!(iso_read(&d.join("daten.iso")), Some(None));
        // the film is still known after another image was read (playing it asks again, in the window)
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(iso_read(&d.join("film.iso")), Some(Some("dvd")));
        assert_eq!(kind_of(Path::new("a.STL")), Kind::Model);
    }

    #[test]
    fn typescript_is_text_and_recordings_stay_video() {
        let d = crate::util::test_dir("gimbo-ts-kind");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("index.ts"), "export const a = 1;\n").unwrap();
        let mut rec = vec![0u8; 188 * 4];
        for i in 0..4 {
            rec[i * 188] = 0x47;
        }
        std::fs::write(d.join("film.ts"), &rec).unwrap();
        std::fs::write(d.join("go.mod"), "module x\n").unwrap();
        assert_eq!(super::entry_for(&d.join("index.ts")).kind, Kind::Text);
        assert_eq!(super::entry_for(&d.join("film.ts")).kind, Kind::Video);
        assert_eq!(super::entry_for(&d.join("go.mod")).kind, Kind::Text);
        let _ = std::fs::remove_dir_all(&d);
        assert!(is_url("https://example.com/v.mp4"));
    }
    #[test]
    fn motion_photo_offset() {
        let mut b = vec![0xFFu8, 0xD8];
        b.resize(10_000, 7);
        let at = b.len();
        b.extend_from_slice(&[0, 0, 0, 24]);
        b.extend_from_slice(b"ftypmp42");
        b.resize(at + 4000, 1);
        assert_eq!(embedded_mp4(&b), Some(at));
        assert_eq!(embedded_mp4(&b[..at]), None);
    }

    #[test]
    fn folders_in_the_folder_are_listed_one_after_the_other() {
        let d = crate::util::test_dir("gimbo-tree");
        for f in ["b.jpg", "a10.jpg", "a2.jpg", "Urlaub 10/z.jpg", "Urlaub 2/x.jpg", "Urlaub 2/tief/c.jpg", "Urlaub 2/note.xyz"] {
            let p = d.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"x").unwrap();
        }
        let l = list_tree(&d, Sort::Name).unwrap().unwrap();
        let names: Vec<String> = l.iter().map(|e| e.path.strip_prefix(&d).unwrap().to_string_lossy().replace('\\', "/")).collect();
        assert_eq!(names, ["a2.jpg", "a10.jpg", "b.jpg", "Urlaub 2/x.jpg", "Urlaub 2/tief/c.jpg", "Urlaub 10/z.jpg"]);
        assert!(list_tree(&d.join("fehlt"), Sort::Name).unwrap().is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
