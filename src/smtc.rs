//! Windows' own media controls: the title with its cover over the volume flyout and on the lock
//! screen, media keys and the buttons of headphones.

use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Media::*;
use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::WinRT::{ISystemMediaTransportControlsInterop, RoGetActivationFactory};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
use windows::core::{HSTRING, Interface, h};

use crate::app::*;
use crate::util;

/// A button there was pressed (wparam: which), or a place chosen (`SEEK`, lparam: milliseconds).
pub const WM_MEDIA: u32 = WM_APP + 40;
pub const PLAY: usize = 0;
pub const PAUSE: usize = 1;
pub const STOP: usize = 2;
pub const NEXT: usize = 3;
pub const PREV: usize = 4;
pub const SEEK: usize = 5;

/// What Windows shows.
#[derive(PartialEq, Clone, Default)]
struct Shown {
    title: String,
    artist: String,
    album: String,
    video: bool,
    paused: bool,
    more: bool,
}

pub struct Smtc {
    ctl: SystemMediaTransportControls,
    shown: Option<Shown>,
    /// length, place and when it was told (Windows counts on by itself)
    line: (f64, f64, f64),
}

impl Smtc {
    fn new(hwnd: HWND) -> windows::core::Result<Smtc> {
        let ctl: SystemMediaTransportControls = unsafe {
            let f: ISystemMediaTransportControlsInterop = RoGetActivationFactory(h!("Windows.Media.SystemMediaTransportControls"))?;
            f.GetForWindow(hwnd)?
        };
        let to = hwnd.0 as isize;
        // (Windows calls these on threads of its own)
        let post = move |what: usize, ms: isize| unsafe {
            let _ = PostMessageW(Some(HWND(to as *mut _)), WM_MEDIA, WPARAM(what), LPARAM(ms));
        };
        ctl.ButtonPressed(&TypedEventHandler::<SystemMediaTransportControls, SystemMediaTransportControlsButtonPressedEventArgs>::new(move |_, a| {
            use SystemMediaTransportControlsButton as B;
            let Some(a) = a.as_ref() else { return Ok(()) };
            match a.Button()? {
                B::Play => post(PLAY, 0),
                B::Pause => post(PAUSE, 0),
                B::Stop => post(STOP, 0),
                B::Next => post(NEXT, 0),
                B::Previous => post(PREV, 0),
                _ => {}
            }
            Ok(())
        }))?;
        ctl.PlaybackPositionChangeRequested(&TypedEventHandler::<SystemMediaTransportControls, PlaybackPositionChangeRequestedEventArgs>::new(move |_, a| {
            if let Some(a) = a.as_ref() {
                post(SEEK, (a.RequestedPlaybackPosition()?.Duration / 10_000) as isize);
            }
            Ok(())
        }))?;
        ctl.SetIsPlayEnabled(true)?;
        ctl.SetIsPauseEnabled(true)?;
        ctl.SetIsStopEnabled(true)?;
        Ok(Smtc { ctl, shown: None, line: (0.0, 0.0, 0.0) })
    }

    fn off(&mut self) {
        if self.shown.take().is_some() {
            let _ = self.ctl.DisplayUpdater().and_then(|d| {
                d.ClearAll()?;
                d.Update()
            });
            let _ = self.ctl.SetIsEnabled(false);
        }
    }

    fn show(&mut self, now: Shown) -> windows::core::Result<()> {
        let c = &self.ctl;
        let before = self.shown.replace(now.clone());
        if before.is_none() {
            c.SetIsEnabled(true)?;
        }
        if before.as_ref().is_none_or(|b| b.more != now.more) {
            c.SetIsNextEnabled(now.more)?;
            c.SetIsPreviousEnabled(now.more)?;
        }
        if before.as_ref().is_none_or(|b| b.paused != now.paused) {
            c.SetPlaybackStatus(if now.paused { MediaPlaybackStatus::Paused } else { MediaPlaybackStatus::Playing })?;
        }
        let same = |b: &Shown| b.title == now.title && b.artist == now.artist && b.album == now.album && b.video == now.video;
        if !before.as_ref().is_some_and(same) {
            let d = c.DisplayUpdater()?;
            // (its cover comes later, the one before is gone)
            d.ClearAll()?;
            if now.video {
                d.SetType(MediaPlaybackType::Video)?;
                d.VideoProperties()?.SetTitle(&HSTRING::from(&now.title))?;
            } else {
                d.SetType(MediaPlaybackType::Music)?;
                let m = d.MusicProperties()?;
                m.SetTitle(&HSTRING::from(&now.title))?;
                m.SetArtist(&HSTRING::from(&now.artist))?;
                m.SetAlbumTitle(&HSTRING::from(&now.album))?;
            }
            d.Update()?;
        }
        Ok(())
    }

    fn timeline(&mut self, len: f64, at: f64) -> windows::core::Result<()> {
        let t = |s: f64| TimeSpan { Duration: (s.max(0.0) * 1e7) as i64 };
        let p = SystemMediaTransportControlsTimelineProperties::new()?;
        p.SetStartTime(t(0.0))?;
        p.SetMinSeekTime(t(0.0))?;
        p.SetEndTime(t(len))?;
        p.SetMaxSeekTime(t(len))?;
        p.SetPosition(t(at.min(len)))?;
        self.ctl.UpdateTimelineProperties(&p)?;
        self.line = (len, at, util::now());
        Ok(())
    }

    /// The cover: 32 bit pixels, top first.
    pub fn cover(&self, w: u32, h: u32, px: &[u8]) -> windows::core::Result<()> {
        let s = InMemoryRandomAccessStream::new()?;
        let out = DataWriter::CreateDataWriter(&s)?;
        out.WriteBytes(&bmp(w, h, px))?;
        out.StoreAsync()?.join()?;
        out.DetachStream()?;
        s.Seek(0)?;
        let d = self.ctl.DisplayUpdater()?;
        d.SetThumbnail(&RandomAccessStreamReference::CreateFromStream(&s.cast::<windows::Storage::Streams::IRandomAccessStream>()?)?)?;
        d.Update()
    }
}

/// A 24 bit BMP file.
fn bmp(w: u32, h: u32, px: &[u8]) -> Vec<u8> {
    let row = (w as usize * 3 + 3) & !3;
    let size = 54 + row * h as usize;
    let mut v = Vec::with_capacity(size);
    v.extend_from_slice(b"BM");
    for n in [size as u32, 0, 54, 40, w, h, 1 | 24 << 16, 0, 0, 0, 0, 0, 0] {
        v.extend_from_slice(&n.to_le_bytes());
    }
    // (a BMP begins with its last row)
    for line in px.chunks_exact(w.max(1) as usize * 4).take(h as usize).rev() {
        for p in line.chunks_exact(4) {
            v.extend_from_slice(&p[..3]);
        }
        // (54 bytes of head: the rows are counted from there)
        while (v.len() - 54) % 4 != 0 {
            v.push(0);
        }
    }
    v
}

impl App {
    /// Title, place and Play/Pause for Windows (only does something when that changed).
    pub fn sync_media(&mut self) {
        let on = self.s.media_keys && self.mode == Mode::Player && !self.play.still && (self.play.loaded || self.play.stopped);
        if !on {
            // (between two songs nothing is loaded for a moment: the display stays)
            if self.mode != Mode::Player || self.play.still || !self.s.media_keys {
                if let Some(m) = &mut self.smtc {
                    m.off();
                }
            }
            return;
        }
        if self.smtc.is_none() && !self.smtc_failed {
            let t = util::now();
            match Smtc::new(self.hwnd) {
                Ok(m) => self.smtc = Some(m),
                Err(e) => {
                    self.smtc_failed = true;
                    util::trace(&format!("Mediensteuerung: {}", e.message()));
                }
            }
            util::trace(&format!("Mediensteuerung in {:.1} ms", (util::now() - t) * 1000.0));
        }
        let name = self.cur.as_ref().map(|c| c.name.clone()).unwrap_or_default();
        let now = Shown {
            title: if self.play.title.is_empty() { name } else { self.play.title.clone() },
            artist: self.play.artist.clone(),
            album: self.play.album.clone(),
            video: self.play.has_video,
            paused: self.play.paused || self.play.eof || self.play.stopped,
            more: self.list.len() > 1,
        };
        let (len, at) = (self.play.duration, self.play.time);
        let speed = if now.paused { 0.0 } else { self.play.speed };
        let Some(m) = &mut self.smtc else { return };
        let mut changed = false;
        if m.shown.as_ref() != Some(&now) {
            let same = m.shown.as_ref().is_some_and(|b| b.title == now.title && b.artist == now.artist && b.album == now.album && b.video == now.video);
            if let Err(e) = m.show(now) {
                util::trace(&format!("Mediensteuerung: {}", e.message()));
            }
            changed = true;
            // (told anew, the display has no picture)
            if !same && let Some((w, h, px)) = &self.smtc_cover {
                let _ = m.cover(*w, *h, px);
            }
        }
        // the place: when it jumped, else every few seconds
        let (l, p, t) = m.line;
        let gone = util::now() - t;
        if changed || (l - len).abs() > 0.5 || (p + gone * speed - at).abs() > 2.0 || (gone > 5.0 && speed > 0.0) {
            let _ = m.timeline(len, at);
        }
    }

    /// The song's cover for Windows (none: it has none).
    pub fn media_cover(&mut self, t: Option<&crate::thumbs::Thumb>) {
        // (kept also while Windows is not told: it may be switched on within the song)
        self.smtc_cover = t.map(|t| (t.w, t.h, t.pixels.clone()));
        if let (Some(m), Some((w, h, px))) = (&self.smtc, &self.smtc_cover)
            && m.shown.is_some()
        {
            let _ = m.cover(*w, *h, px);
        }
    }

    pub fn on_media(&mut self, what: usize, ms: isize) {
        if self.mode != Mode::Player || self.play.still {
            return;
        }
        util::trace(&format!("Mediensteuerung: {what} {ms}"));
        match what {
            PLAY if self.play.paused || self.play.stopped || self.play.eof => self.toggle_pause(),
            PAUSE if !self.play.paused => self.toggle_pause(),
            STOP => {
                if let Some(m) = &self.mpv {
                    m.command_async(&["stop"]);
                }
            }
            NEXT => self.go_av(1),
            PREV => self.go_av(-1),
            SEEK => self.seek_abs(ms as f64 / 1000.0, true),
            _ => {}
        }
        self.sync_media();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn bmp_rows_are_padded_and_turned_over() {
        // 3 × 2: rows of 9 bytes, padded to 12
        let px: Vec<u8> = (0..24).collect();
        let b = super::bmp(3, 2, &px);
        assert_eq!(b.len(), 54 + 24);
        assert_eq!(u32::from_le_bytes(b[2..6].try_into().unwrap()) as usize, b.len());
        assert_eq!(b[54..66], [12, 13, 14, 16, 17, 18, 20, 21, 22, 0, 0, 0]);
        assert_eq!(b[66..69], [0, 1, 2]);
    }
}
