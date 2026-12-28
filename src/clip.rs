//! A piece of a film or song as a file of its own: cut without loss (through Windows, else from
//! the player's buffer) or as a GIF (the player's encoder). All of it runs on a worker.

use std::path::{Path, PathBuf};

use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::core::{GUID, HSTRING};

use crate::app::*;
use crate::mpv::{Event, Val, Worker};
use crate::sheet::Sheet;
use crate::util::{self, tx};
use crate::win;

/// A GIF longer than this would be hundreds of MB (and its colours are worked out from all of
/// it at once, in memory).
pub const GIF_MAX: f64 = 60.0;

/// Asked in every loop here: as long as one goes round, the program ending waits (each has an end of
/// its own when the player hangs).
fn stopped() -> Result<(), String> {
    util::going();
    if util::STOP.load(std::sync::atomic::Ordering::Relaxed) { Err(tx("Abgebrochen", "Stopped").to_string()) } else { Ok(()) }
}

/// The same file, whatever the case of the letters.
fn same(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

/// A name nobody asked for (another extension than chosen) must not replace a file.
fn free(p: PathBuf) -> PathBuf {
    let name = PathBuf::from(p.file_name().unwrap_or_default());
    (1..10_000).map(|n| p.with_file_name(crate::filing::nth_name(&name, n))).find(|p| std::fs::symlink_metadata(p).is_err()).unwrap_or(p)
}

pub struct Cut {
    pub from: f64,
    pub to: f64,
    pub video: bool,
    /// which of the file's sound tracks (from 0); none: without sound
    pub audio: Option<usize>,
}

/// Extension of a lossless piece: what the sound and picture are in goes along unchanged.
pub fn ext_for(src: &Path, video: Option<&str>, audio: Option<&str>) -> String {
    let is = |c: Option<&str>, known: &[&str]| c.is_none_or(|c| known.contains(&c));
    match video {
        Some(_) if is(video, &["h264", "hevc"]) && is(audio, &["aac", "ac3", "eac3", "mp3"]) => "mp4".into(),
        Some(_) => "mkv".into(),
        None => match util::ext_lower(src).as_str() {
            e @ ("mp3" | "flac" | "ogg" | "opus" | "wav") => e.into(),
            "m4a" | "m4b" | "mp4" => "m4a".into(),
            _ => "mka".into(),
        },
    }
}

/// Writes the piece; gives the file (its extension may be another one than asked for).
pub fn cut(src: &Path, dest: &Path, c: &Cut) -> Result<PathBuf, String> {
    if same(src, dest) {
        return Err(tx("Das Original bleibt", "The original stays").to_string());
    }
    let tmp = |d: &Path| d.with_extension(format!("gimbo-tmp.{}", util::ext_lower(d)));
    let done = |t: &Path, d: &Path| -> Result<PathBuf, String> {
        std::fs::rename(t, d).map_err(|e| {
            let _ = std::fs::remove_file(t);
            e.to_string()
        })?;
        Ok(d.to_path_buf())
    };
    if c.video && util::ext_lower(dest) == "mp4" {
        let t = tmp(dest);
        match remux(src, &t, c) {
            Ok(()) => return done(&t, dest),
            Err(e) => {
                util::trace(&format!("Ausschnitt mit Windows geht nicht: {}", e.message()));
                let _ = std::fs::remove_file(&t);
                stopped()?;
            }
        }
    }
    let dest = if c.video && util::ext_lower(dest) != "mkv" { free(dest.with_extension("mkv")) } else { dest.to_path_buf() };
    let t = tmp(&dest);
    // FLAC packed again loses nothing (its header would else give the whole song's length)
    let r = if util::ext_lower(&dest) == "flac" { encode(src, &t, c, &[("of", "flac".into()), ("oac", "flac".into()), ("vid", "no".into()), ("aid", track(c))]) } else { dump(src, &t, c) };
    match r {
        Ok(()) => done(&t, &dest),
        Err(e) => {
            let _ = std::fs::remove_file(&t);
            Err(e)
        }
    }
}

/// The sound track as the player counts them.
fn track(c: &Cut) -> String {
    c.audio.map_or("no".into(), |a| (a + 1).to_string())
}

/// Packets from one file into an MP4, nothing is decoded: from the key frame before the start to
/// the very end asked for.
fn remux(src: &Path, dest: &Path, c: &Cut) -> windows::core::Result<()> {
    struct Mf;
    impl Drop for Mf {
        fn drop(&mut self) {
            let _ = unsafe { MFShutdown() };
        }
    }
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_LITE)?;
        let _mf = Mf;
        let reader = MFCreateSourceReaderFromURL(&HSTRING::from(src.as_os_str()), None)?;
        let mut attrs = None;
        MFCreateAttributes(&mut attrs, 2)?;
        let attrs = attrs.ok_or(windows::core::Error::from(MF_E_UNEXPECTED))?;
        attrs.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?;
        attrs.SetUINT32(&MF_READWRITE_DISABLE_CONVERTERS, 1)?;
        let writer = MFCreateSinkWriterFromURL(&HSTRING::from(dest.as_os_str()), None, &attrs)?;
        reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
        // the picture and the sound track heard
        let (mut video, mut audio, mut sounds) = (None, None, 0);
        for i in 0..64u32 {
            let Ok(t) = reader.GetNativeMediaType(i, 0) else { break };
            let major = t.GetMajorType()?;
            let take = if major == MFMediaType_Video && video.is_none() {
                &mut video
            } else if major == MFMediaType_Audio {
                sounds += 1;
                if Some(sounds - 1) != c.audio {
                    continue;
                }
                &mut audio
            } else {
                continue;
            };
            let to = writer.AddStream(&t)?;
            writer.SetInputMediaType(to, &t, None)?;
            reader.SetStreamSelection(i, true)?;
            *take = Some((i, to));
        }
        let Some(video) = video else { return Err(MF_E_INVALIDMEDIATYPE.into()) };
        // (Windows does not know that sound: the player does)
        if c.audio.is_some() && audio.is_none() {
            return Err(MF_E_INVALIDMEDIATYPE.into());
        }
        let ticks = |s: f64| (s * 1e7) as i64;
        // (to the key frame at or before it)
        reader.SetCurrentPosition(&GUID::zeroed(), &PROPVARIANT::from(ticks(c.from)))?;
        writer.BeginWriting()?;
        let end = ticks(c.to);
        // when the piece begins (its key frame), and what counts as zero: the time that frame is
        // decoded, a little earlier (Windows drops, without a word, what would lie before zero)
        let mut base = None;
        let mut zero = 0;
        // sound that comes before the first picture is read
        let mut early: Vec<IMFSample> = Vec::new();
        let (mut v_done, mut a_done) = (false, audio.is_none());
        let put = |to: u32, s: &IMFSample, base: i64| -> windows::core::Result<()> {
            s.SetSampleTime(s.GetSampleTime()? - base)?;
            if let Ok(d) = s.GetUINT64(&MFSampleExtension_DecodeTimestamp) {
                s.SetUINT64(&MFSampleExtension_DecodeTimestamp, (d as i64 - base) as u64)?;
            }
            writer.WriteSample(to, s)
        };
        let mut pictures = 0;
        while !(v_done && a_done) {
            if stopped().is_err() {
                return Err(MF_E_SHUTDOWN.into());
            }
            let (mut i, mut flags, mut time, mut sample) = (0u32, 0u32, 0i64, None);
            let want = if v_done { audio.map_or(video.0, |a| a.0) } else if a_done { video.0 } else { MF_SOURCE_READER_ANY_STREAM.0 as u32 };
            reader.ReadSample(want, 0, Some(&mut i), Some(&mut flags), Some(&mut time), Some(&mut sample))?;
            let over = flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0;
            if flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
                return Err(MF_E_INVALID_STREAM_DATA.into());
            }
            if i == video.0 {
                let Some(s) = sample.filter(|_| !v_done) else {
                    v_done |= over;
                    continue;
                };
                // pictures come in the order they are decoded: one after the end may still be
                // needed by one before it
                let decoded = s.GetUINT64(&MFSampleExtension_DecodeTimestamp).map_or(time, |d| d as i64);
                if decoded >= end || (pictures > 0 && time >= end && s.GetUINT32(&MFSampleExtension_CleanPoint).unwrap_or(0) != 0) {
                    v_done = true;
                    continue;
                }
                if base.is_none() {
                    (base, zero) = (Some(time), decoded.min(time));
                    for s in early.drain(..) {
                        if s.GetSampleTime()? >= time {
                            put(audio.map_or(0, |a| a.1), &s, zero)?;
                        }
                    }
                }
                // pictures shown before the key frame need ones that are not in the piece
                if time < base.unwrap_or(0) {
                    continue;
                }
                put(video.1, &s, zero)?;
                pictures += 1;
                v_done |= over;
            } else {
                let Some(s) = sample.filter(|_| !a_done) else {
                    a_done |= over;
                    continue;
                };
                if time >= end {
                    a_done = true;
                } else if let Some(b) = base {
                    if time >= b {
                        put(audio.map_or(0, |a| a.1), &s, zero)?;
                    }
                } else {
                    early.push(s);
                }
                a_done |= over;
            }
        }
        if pictures == 0 {
            return Err(MF_E_INVALID_STREAM_DATA.into());
        }
        writer.Finalize()
    }
}

/// A folder of its own for what the player writes aside.
fn aside() -> PathBuf {
    let d = util::cache_dir().join(format!("clip-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&d);
    d
}

/// The piece out of a second player's buffer: any format, a film ends at a key frame.
fn dump(src: &Path, dest: &Path, c: &Cut) -> Result<(), String> {
    let dir = aside();
    let opt: Vec<(&str, String)> = vec![
        ("vo", "null".into()),
        ("ao", "null".into()),
        ("pause", "yes".into()),
        ("cache", "yes".into()),
        // (a long piece of a large film would not fit into memory)
        ("cache-on-disk", "yes".into()),
        ("demuxer-cache-dir", dir.to_string_lossy().into_owned()),
        ("cache-secs", "360000".into()),
        ("demuxer-readahead-secs", "360000".into()),
        ("demuxer-max-bytes", "1GiB".into()),
        ("demuxer-max-back-bytes", "1GiB".into()),
        ("hr-seek", "no".into()),
        ("sid", "no".into()),
        ("vid", if c.video { "auto" } else { "no" }.into()),
        ("aid", track(c)),
        ("start", format!("{:.3}", c.from)),
        ("config", "no".into()),
        ("load-scripts", "no".into()),
        ("ytdl", "no".into()),
    ];
    let r = (|| {
        let m = Worker::new(&opt)?;
        m.observe(1, "demuxer-cache-time", crate::mpv::FMT_DOUBLE);
        m.observe(2, "demuxer-cache-idle", crate::mpv::FMT_FLAG);
        m.command(&["loadfile", &util::mpv_name(src)]);
        // (a key frame after the end is needed too: up to half a minute more is read)
        m.observe(3, "duration", crate::mpv::FMT_DOUBLE);
        let (mut at, mut last, mut length) = (0.0, util::now(), 0.0);
        loop {
            stopped()?;
            match m.wait_event(0.25) {
                Some(Event::Prop(1, v)) => {
                    if let Some(t) = v.f64() {
                        (at, last) = (t, util::now());
                    }
                }
                Some(Event::Prop(3, v)) => length = v.f64().unwrap_or(0.0),
                Some(Event::Prop(2, Val::Flag(true))) if at > 0.0 => break,
                Some(Event::EndFile { .. }) => return Err(tx("Die Datei lässt sich nicht lesen", "The file cannot be read").to_string()),
                _ => {}
            }
            if at > c.to + if c.video { 30.0 } else { 1.0 } {
                break;
            }
            if util::now() - last > 20.0 {
                return Err(tx("Die Datei lässt sich nicht lesen", "The file cannot be read").to_string());
            }
        }
        // (a drive gone or a file that breaks off: half a piece is none)
        let end = if length > c.from { length.min(c.to) } else { c.to };
        if at < end - 3.0 {
            return Err(tx("Die Datei lässt sich nicht ganz lesen", "The file cannot be read to the end").to_string());
        }
        let (a, b) = (format!("{:.3}", c.from), format!("{:.3}", c.to));
        // (written in one go, on a slow drive for minutes: it goes on as long as the file grows)
        let mut size = 0;
        let grows = || {
            let now = std::fs::metadata(dest).map_or(0, |m| m.len());
            std::mem::replace(&mut size, now) != now
        };
        let ok = util::watched(grows, || m.command_wait(&["dump-cache", &a, &b, &dest.to_string_lossy()]));
        if ok && std::fs::metadata(dest).is_ok_and(|m| m.len() > 1000) { Ok(()) } else { Err(tx("Dieses Format lässt sich nicht schneiden", "This format cannot be cut").to_string()) }
    })();
    let _ = std::fs::remove_dir_all(&dir);
    r
}

/// The piece as a GIF, 12 pictures a second, with the colours it needs.
pub fn gif(src: &Path, dest: &Path, c: &Cut, width: u16) -> Result<PathBuf, String> {
    // (never larger than the film)
    let look = format!("lavfi=[fps=12,scale='min({width},iw)':-2:flags=lanczos,split[x][y];[x]palettegen=stats_mode=diff[p];[y][p]paletteuse=dither=bayer:bayer_scale=4]");
    let tmp = dest.with_extension("gimbo-tmp.gif");
    let r = encode(src, &tmp, c, &[("of", "gif".into()), ("ovc", "gif".into()), ("aid", "no".into()), ("vf", look)])
        .and_then(|()| std::fs::rename(&tmp, dest).map_err(|e| e.to_string()));
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r.map(|()| dest.to_path_buf())
}

/// The player's own encoder, from the start to the end asked for, to the picture and sample.
fn encode(src: &Path, dest: &Path, c: &Cut, how: &[(&str, String)]) -> Result<(), String> {
    let mut opt: Vec<(&str, String)> = vec![
        ("o", dest.to_string_lossy().into_owned()),
        ("start", format!("{:.3}", c.from)),
        ("end", format!("{:.3}", c.to)),
        ("sid", "no".into()),
        ("config", "no".into()),
        ("load-scripts", "no".into()),
        ("ytdl", "no".into()),
    ];
    opt.extend(how.iter().cloned());
    let m = Worker::new(&opt)?;
    m.command(&["loadfile", &util::mpv_name(src)]);
    let until = util::now() + 600.0;
    loop {
        stopped()?;
        match m.wait_event(0.5) {
            Some(Event::EndFile { reason: crate::mpv::END_ERROR, .. }) => return Err(tx("Die Datei lässt sich nicht lesen", "The file cannot be read").to_string()),
            Some(Event::EndFile { .. }) => break,
            _ if util::now() > until => return Err(tx("Das dauert zu lange", "This takes too long").to_string()),
            _ => {}
        }
    }
    // (its end writes the rest of the file)
    drop(m);
    // (the player does not tell when the drive was full)
    if dest.parent().and_then(util::free_bytes).is_some_and(|b| b < 256 << 10) {
        return Err(tx("Auf dem Laufwerk ist kein Platz mehr", "The drive is full").to_string());
    }
    if std::fs::metadata(dest).is_ok_and(|m| m.len() > 100) { Ok(()) } else { Err(tx("Der Ausschnitt ließ sich nicht schreiben", "The piece could not be written").to_string()) }
}

impl App {
    /// The loop's two ends, when a piece can be saved.
    pub fn clip_range(&self) -> Option<(f64, f64)> {
        let (Some(a), Some(b)) = self.play.ab else { return None };
        let file = self.cur.as_ref().is_some_and(|c| c.url.is_none() && !c.path.is_dir());
        (self.mode == Mode::Player && !self.play.still && self.play.entries <= 1 && file && b > a).then_some((a, b))
    }

    /// The lossless piece's extension.
    pub fn clip_ext(&self) -> String {
        let Some(cur) = &self.cur else { return String::new() };
        let codec = |kind: &str| self.play.tracks.iter().find(|t| t.kind == kind && t.selected && !t.albumart).map(|t| t.codec_id.clone());
        ext_for(&cur.path, codec("video").filter(|_| self.play.has_video).as_deref(), codec("audio").as_deref())
    }

    /// "Save …" of the panel.
    pub fn save_clip(&mut self) {
        let (Some((from, to)), Some(cur)) = (self.clip_range(), self.cur.clone()) else { return };
        if self.working > 0 {
            self.osd(tx("Es wird noch gespeichert, gleich noch einmal versuchen", "Still saving, try again in a moment"), '\u{E783}');
            return;
        }
        let as_gif = self.s.clip_gif && self.play.has_video;
        let ext = if as_gif { "gif".to_string() } else { self.clip_ext() };
        if as_gif && to - from > GIF_MAX {
            return self.osd(tx("Ein GIF geht bis 60 Sekunden", "A GIF can last up to 60 seconds"), '\u{E783}');
        }
        if !as_gif && self.play.tracks.iter().any(|t| t.kind == "audio" && t.selected && t.external) {
            return self.osd(tx("Dieser Ton liegt in einer eigenen Datei: für den Ausschnitt eine Tonspur des Films wählen", "This sound is a file of its own: choose one of the film's tracks for the piece"), '\u{E783}');
        }
        let audio = self.play.tracks.iter().filter(|t| t.kind == "audio" && !t.external).position(|t| t.selected);
        // (a song with its sound off is still meant with it)
        let audio = if self.play.has_video { audio } else { audio.or(Some(0)) };
        let c = Cut { from, to, video: self.play.has_video, audio };
        let home = match &self.archive {
            Some((arc, d)) if cur.path.starts_with(d) => arc.with_file_name(&cur.name),
            _ => cur.path.clone(),
        };
        let at = util::fmt_time(from).replace(':', "-");
        let name = home.with_file_name(format!("{} ({at}).{ext}", home.file_stem().unwrap_or_default().to_string_lossy()));
        let Some(dest) = win::save_dialog_ext(self.hwnd, &name) else { return };
        if same(&dest, &cur.path) {
            self.osd(tx("Das Original bleibt, bitte einen anderen Namen wählen", "The original stays, please choose another name"), '\u{E783}');
            return;
        }
        let width = self.s.clip_w;
        self.working += 1;
        self.osd(tx("Ausschnitt wird gespeichert …", "Saving the piece …"), '\u{E74E}');
        self.read_in_background(&cur.path, move |p| Read::Clipped(if as_gif { gif(p, &dest, &c, width) } else { cut(p, &dest, &c) }));
    }

    pub fn clipped(&mut self, r: Result<PathBuf, String>) {
        self.working = self.working.saturating_sub(1);
        match r {
            Ok(p) => {
                let size = std::fs::metadata(&p).map_or(0, |m| m.len());
                self.osd_text(format!("{} · {}", util::file_name(&p), util::fmt_bytes(size)), '\u{E74E}');
            }
            Err(e) => self.osd_text(e, '\u{E783}'),
        }
    }

    pub fn ask_clip(&mut self) {
        if self.clip_range().is_some() {
            self.open_sheet(Sheet::Clip);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_keeps_the_format_it_can() {
        let p = Path::new("a.mkv");
        assert_eq!(ext_for(p, Some("h264"), Some("aac")), "mp4");
        assert_eq!(ext_for(p, Some("hevc"), None), "mp4");
        assert_eq!(ext_for(p, Some("vp9"), Some("opus")), "mkv");
        assert_eq!(ext_for(p, Some("h264"), Some("dts")), "mkv");
        assert_eq!(ext_for(Path::new("a.mp3"), None, Some("mp3")), "mp3");
        assert_eq!(ext_for(Path::new("a.wma"), None, Some("wmav2")), "mka");
    }

    #[test]
    fn a_name_nobody_chose_replaces_nothing() {
        let d = util::test_dir("clip-free");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(free(d.join("a.mkv")), d.join("a.mkv"));
        std::fs::write(d.join("a.mkv"), "x").unwrap();
        assert_eq!(free(d.join("a.mkv")), d.join("a (2).mkv"));
        assert!(same(Path::new("C:/A/Ü.mp3"), Path::new("c:/a/ü.MP3")));
    }

    /// With real files and the player's library: GIMBO_VIEWER_TEST_CLIP names a folder of films
    /// and songs; the pieces are written into its folder "out".
    #[test]
    #[ignore]
    fn pieces_of_real_files() {
        let Some(d) = std::env::var_os("GIMBO_VIEWER_TEST_CLIP").map(PathBuf::from) else { return };
        let out = d.join("out");
        std::fs::create_dir_all(&out).unwrap();
        for f in std::fs::read_dir(&d).unwrap().flatten().map(|e| e.path()).filter(|p| p.is_file()) {
            let video = !matches!(util::ext_lower(&f).as_str(), "mp3" | "flac" | "ogg" | "opus" | "m4a" | "wav" | "wma");
            let ext = if video { "mp4".into() } else { ext_for(&f, None, None) };
            let c = Cut { from: 9.0, to: 11.0, video, audio: Some(0) };
            let to = out.join(format!("{}.{ext}", util::file_name(&f)));
            println!("{:?}", cut(&f, &to, &c));
            if video {
                println!("{:?}", gif(&f, &to.with_extension("gif"), &c, 320));
            }
        }
    }
}
