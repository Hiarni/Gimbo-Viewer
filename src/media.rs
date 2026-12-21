//! What a file is (by extension) and the media files of a folder in Explorer order.

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{ERROR_NO_MORE_FILES, FILETIME, HANDLE};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM, FIND_FIRST_EX_LARGE_FETCH, FindClose, FindExInfoBasic,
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
        Err(_) => return out,
    };
    loop {
        let attr = data.dwFileAttributes;
        let skip = attr & (FILE_ATTRIBUTE_DIRECTORY.0 | FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0) != 0;
        if !skip {
            let name = util::path_from_wide(&data.cFileName);
            let kind = kind_of(&name);
            if kind != Kind::Other {
                let size = (data.nFileSizeHigh as u64) << 32 | data.nFileSizeLow as u64;
                out.push(Entry::new(dir.join(name), kind, size, ft(data.ftLastWriteTime)));
            }
        }
        if unsafe { FindNextFileW(h, &mut data) }.is_err() {
            let e = windows::core::Error::from_thread();
            let _ = e.code() == ERROR_NO_MORE_FILES.to_hresult();
            break;
        }
    }
    unsafe {
        let _ = FindClose(h);
    }
    sort_entries(&mut out, sort);
    out
}

pub fn sort_entries(v: &mut [Entry], sort: Sort) {
    match sort {
        Sort::Name => v.sort_by(|a, b| util::cmp_logical(&a.name_w, &b.name_w)),
        Sort::Date => v.sort_by(|a, b| a.mtime.cmp(&b.mtime).then_with(|| util::cmp_logical(&a.name_w, &b.name_w))),
        Sort::Size => v.sort_by(|a, b| a.size.cmp(&b.size).then_with(|| util::cmp_logical(&a.name_w, &b.name_w))),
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
    Entry::new(path.to_path_buf(), kind_of(path), size, mtime)
}

#[cfg(test)]
mod tests {
    use super::*;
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
        assert!(is_url("https://example.com/v.mp4"));
    }
}
