//! Song texts: from an .lrc file beside the song or from its tags, following the music.

use std::path::Path;

use crate::app::*;
use crate::gfx::{self, Font, Gfx, Rect, hexa, rect};
use crate::util;

/// Lines with their time in seconds; without times they only scroll along.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Lyrics {
    pub lines: Vec<(f64, String)>,
    pub timed: bool,
    /// The same with hundredths in place of seconds, where the text leaves it open ([00:12:30]):
    /// the length of the song tells, see `settle`.
    other: Option<Vec<(f64, String)>>,
}

impl Lyrics {
    /// The song is `length` seconds long: lines far behind its end were read wrong.
    fn settle(&mut self, length: f64) {
        let ends = |l: &[(f64, String)]| l.last().is_none_or(|l| l.0 <= length + 5.0);
        if let Some(o) = self.other.take_if(|_| length > 0.0)
            && !ends(&self.lines)
            && ends(&o)
        {
            self.lines = o;
        }
    }

    /// The line sung at `t` (none: before the first).
    pub fn at(&self, t: f64) -> Option<usize> {
        if !self.timed {
            return None;
        }
        self.lines.partition_point(|l| l.0 <= t + 0.05).checked_sub(1)
    }
}

/// "03:12.45" (also "3:12", "1:02:03.4").
/// `small`: the third part are hundredths (see `parse`).
fn time(s: &str, small: bool) -> Option<f64> {
    let mut t = 0.0;
    let mut n = 0;
    let mut parts: Vec<&str> = s.trim().split(':').take(4).collect();
    let mut rest = 0.0;
    if let [_, _, x] = parts[..]
        && small
        && !x.contains(['.', ','])
    {
        rest = x.trim().parse::<u8>().ok()? as f64 / 100.0;
        parts.pop();
    }
    for p in parts {
        // (written with a comma by some)
        let v: f64 = p.trim().replace(',', ".").parse().ok().filter(|v: &f64| *v >= 0.0 && v.is_finite())?;
        t = t * 60.0 + v;
        n += 1;
    }
    (n >= 2 && n <= 3).then_some(t + rest)
}

/// What the head of an .lrc says ("[Chorus: Name]" belongs to the text).
const HEADS: [&str; 14] = ["ar", "ti", "al", "au", "by", "re", "ve", "la", "lr", "length", "offset", "id", "tool", "encoding"];

/// The longest text read.
const MOST: usize = 1 << 20;

/// An .lrc text, or a plain one.
pub fn parse(text: &str) -> Option<Lyrics> {
    // Some programs put a colon before the hundredths ([03:12:45]), an audiobook has hours there
    // ([01:02:03]): no minute has 60 seconds, so one time beyond that tells for the whole text.
    let third = || text.split(['[', '<']).filter_map(|t| t.split([']', '>']).next()?.rsplit_once(':')).filter(|(a, x)| a.contains(':') && x.len() == 2).filter_map(|(_, x)| x.parse::<u8>().ok());
    let small = third().any(|x| x > 59);
    let mut l = read(text, small)?;
    if l.timed && !small && third().next().is_some() {
        l.other = read(text, true).map(|o| o.lines).filter(|o| o.len() == l.lines.len());
    }
    Some(l)
}

/// `small`: see `time`.
fn read(text: &str, small: bool) -> Option<Lyrics> {
    let mut timed: Vec<(f64, String)> = Vec::new();
    let mut plain: Vec<String> = Vec::new();
    let mut offset = 0.0;
    for line in text.trim_start_matches('\u{FEFF}').lines() {
        // (a file made to hold up the window: one line of a million brackets)
        let mut rest = line.char_indices().nth(4000).map_or(line, |(i, _)| &line[..i]).trim();
        let mut times = Vec::new();
        let mut tag = false;
        while let Some((t, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            if let Some(t) = time(t, small) {
                // (a file made to burst the memory: thousands of times before one text)
                if times.len() < 100 {
                    times.push(t);
                }
            } else if let Some((k, v)) = t.split_once(':').filter(|(k, _)| HEADS.contains(&k.trim().to_ascii_lowercase().as_str())) {
                // (a plus shows the text sooner)
                if k.trim().eq_ignore_ascii_case("offset") {
                    offset = v.trim().parse::<f64>().unwrap_or(0.0) / 1000.0;
                }
                tag = true;
            } else {
                break;
            }
            rest = after.trim_start();
        }
        // times of single words: <00:12.30>
        let mut words = String::new();
        let mut r = rest;
        while let Some((a, b)) = r.split_once('<') {
            words.push_str(a);
            match b.split_once('>') {
                Some((t, after)) if time(t, small).is_some() => r = after,
                _ => {
                    words.push('<');
                    r = b;
                }
            }
        }
        words.push_str(r);
        let words = words.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(500).collect::<String>();
        if times.is_empty() {
            if !tag {
                plain.push(words);
            }
        } else {
            timed.extend(times.into_iter().map(|t| (t, words.clone())));
        }
        if timed.len() + plain.len() > 5000 {
            break;
        }
    }
    if timed.iter().any(|l| !l.1.is_empty()) {
        for l in &mut timed {
            l.0 = (l.0 - offset).max(0.0);
        }
        timed.sort_by(|a, b| a.0.total_cmp(&b.0));
        return Some(Lyrics { lines: timed, timed: true, other: None });
    }
    while plain.last().is_some_and(String::is_empty) {
        plain.pop();
    }
    let from = plain.iter().position(|l| !l.is_empty())?;
    Some(Lyrics { lines: plain.drain(from..).map(|l| (0.0, l)).collect(), timed: false, other: None })
}

/// The .lrc file of a song: same name beside it.
pub fn beside(song: &Path) -> Option<Lyrics> {
    let p = song.with_extension("lrc");
    let len = std::fs::metadata(&p).ok()?.len();
    if len > MOST as u64 {
        return None;
    }
    parse(&crate::docs::decode_text(&std::fs::read(p).ok()?, false).0)
}

impl App {
    /// A song begins: its .lrc is looked for by a worker.
    pub fn load_lyrics(&mut self) {
        (self.lyrics, self.lyrics_file) = (None, false);
        self.ui.lyr_at = -1.0;
        if !self.s.lyrics {
            return;
        }
        if let Some(c) = self.cur.clone().filter(|c| c.url.is_none() && c.kind == crate::media::Kind::Audio) {
            self.read_in_background(&c.path, |p| Read::Lyrics(beside(p)));
        }
    }

    /// Those in the tags count where no file is.
    pub fn lyrics_from_tags(&mut self) {
        if self.lyrics_file || !self.s.lyrics || self.play.has_video {
            return;
        }
        let crate::mpv::Node::Map(m) = &self.play.meta_raw else { return };
        let text = m.iter().filter(|(k, _)| k.to_ascii_lowercase().contains("lyrics")).map(|(_, v)| v.str()).find(|t| !t.trim().is_empty());
        let l = text.filter(|t| t.len() <= MOST).and_then(|t| parse(&t));
        if l != self.lyrics {
            self.lyrics = l;
            self.ui.lyr_at = -1.0;
            self.redraw();
        }
    }

    pub fn lyrics_shown(&self) -> bool {
        self.s.lyrics && self.lyrics.is_some() && self.mode == Mode::Player && !self.play.has_video && !self.play.still
    }

    pub fn toggle_lyrics(&mut self) {
        self.s.lyrics = !self.s.lyrics;
        self.s.save();
        self.lyrics_switched();
        let text = if !self.s.lyrics {
            util::tx("Liedtexte aus", "Lyrics off")
        } else {
            util::tx("Liedtexte an", "Lyrics on")
        };
        self.osd(text, '\u{E8D6}');
    }

    /// Switched on or off, here or in the settings.
    pub fn lyrics_switched(&mut self) {
        if self.mode == Mode::Player {
            self.load_lyrics();
            self.lyrics_from_tags();
        }
        self.redraw();
    }

    /// The text beside the cover; whether it still glides.
    pub fn draw_lyrics(&mut self, g: &mut Gfx, reg: &mut Reg, area: Rect) -> bool {
        let Some(l) = &mut self.lyrics else { return false };
        l.settle(self.play.duration);
        // (in steps: pulling at the window's edge would lay out thousands of lines for each pixel)
        let w = (gfx::rw(&area) / 16.0).floor() * 16.0;
        let now = l.at(self.play.time);
        // heights of all lines (long ones wrap): kept while width and text are the same
        let key = (w as u32, l.lines.len());
        if self.ui.lyr_h.0 != key || self.ui.lyr_at < 0.0 {
            let hs = l.lines.iter().map(|(_, t)| if t.is_empty() { 18.0 } else { g.measure_wrap(t, Font::Title, w - 8.0).ceil() + 12.0 }).collect();
            self.ui.lyr_h = (key, hs);
        }
        let hs = &self.ui.lyr_h.1;
        let mid = gfx::rh(&area) * 0.42;
        let to = match now {
            Some(i) => hs[..i].iter().sum::<f32>() + hs[i] / 2.0,
            None if l.timed => 0.0,
            // without times: as far as the song is
            None => {
                let all: f32 = hs.iter().sum();
                let f = if self.play.duration > 0.0 { (self.play.time / self.play.duration) as f32 } else { 0.0 };
                if all <= gfx::rh(&area) { all / 2.0 } else { mid + (all - gfx::rh(&area)) * f }
            }
        };
        let at = self.ui.lyr_at;
        let far = (to - at).abs();
        self.ui.lyr_at = if at < 0.0 || !self.s.smooth || far > 1200.0 || far < 0.5 { to } else { at + (to - at) * 0.16 };
        let moving = self.ui.lyr_at != to;
        let mut y = area.top + mid - self.ui.lyr_at;
        g.push_clip(area);
        for (i, (_, t)) in l.lines.iter().enumerate() {
            let h = hs[i];
            if y + h > area.top && y < area.bottom && !t.is_empty() {
                let r = rect(area.left, y, w, h);
                let hov = l.timed && self.ui.hover == Hit::Lyric(i);
                // towards the edges it fades
                let edge = ((y + h / 2.0 - area.top).min(area.bottom - y - h / 2.0) / 70.0).clamp(0.0, 1.0);
                let a = if now == Some(i) { 1.0 } else if hov { 0.8 } else if l.timed { 0.42 } else { 0.8 };
                g.text_wrap(t, Font::Title, rect(area.left, y + 6.0, w - 8.0, h), hexa(0xFFFFFF, a * edge));
                if l.timed {
                    reg.push((rect(r.left, r.top.max(area.top), w, r.bottom.min(area.bottom) - r.top.max(area.top)), Hit::Lyric(i)));
                }
            }
            y += h;
        }
        g.pop_clip();
        moving
    }
}

type Reg = Vec<(Rect, Hit)>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lrc_lines_come_in_order_with_their_times() {
        let l = parse("\u{FEFF}[ar:Gimbo]\r\n[offset:+500]\r\n[00:12.00][01:02,5]Refrain\r\n[00:05]Erste <00:06.10>Zeile\n[00:20.00]\nohne Zeit").unwrap();
        assert!(l.timed);
        let want = [(4.5, "Erste Zeile"), (11.5, "Refrain"), (19.5, ""), (62.0, "Refrain")];
        assert_eq!(l.lines, want.map(|(t, s)| (t, s.to_string())));
        assert_eq!((l.at(0.0), l.at(4.5), l.at(15.0), l.at(999.0)), (None, Some(0), Some(1), Some(3)));
    }

    #[test]
    fn a_plain_text_is_kept_as_it_is() {
        let l = parse("\n\n[Refrain]\nLa la\n\nEnde <3\n\n").unwrap();
        assert!(!l.timed && l.at(10.0).is_none());
        assert_eq!(l.lines.iter().map(|l| l.1.as_str()).collect::<Vec<_>>(), ["[Refrain]", "La la", "", "Ende <3"]);
        assert_eq!(parse("  \n[ti:nur Kopf]\n"), None);
        assert_eq!(time("nan:3", false), None);
    }

    #[test]
    fn times_as_different_programs_write_them() {
        let near = |s, small, t: f64| assert!((time(s, small).unwrap() - t).abs() < 1e-9, "{s}");
        near("03:12.45", false, 192.45);
        near("03:12,45", true, 192.45);
        near("3:12", true, 192.0);
        near("1:02:03.4", false, 3723.4);
        assert_eq!(time("1:2:3:4", false), None);
        // hundredths or hours: the whole text tells
        let at = |t: &str| parse(t).unwrap().lines.iter().map(|l| (l.0 * 100.0).round()).collect::<Vec<_>>();
        assert_eq!(at("[00:12:45]a\n[00:15:80]b"), [1245.0, 1580.0]);
        assert_eq!(at("[00:59:58]a\n[01:02:03]b"), [359_800.0, 372_300.0]);
    }

    #[test]
    fn the_length_of_the_song_tells_hundredths_from_hours() {
        let at = |t: &str, length: f64| {
            let mut l = parse(t).unwrap();
            l.settle(length);
            l.lines.iter().map(|l| (l.0 * 100.0).round()).collect::<Vec<_>>()
        };
        // no third part beyond 59: a song of three minutes has no line at twelve
        assert_eq!(at("[00:12:00]a\n[02:50:30]b", 180.0), [1200.0, 17_030.0]);
        assert_eq!(at("[00:12:00]a\n[01:02:03]b", 4000.0), [72_000.0, 372_300.0]);
        // the length is not known yet: later
        let mut l = parse("[00:12:00]a").unwrap();
        l.settle(0.0);
        assert_eq!(l.lines[0].0, 720.0);
        l.settle(180.0);
        assert_eq!(l.lines[0].0, 12.0);
        // plain times are never touched
        assert_eq!(at("[05:00.00]a", 180.0), [30_000.0]);
    }

    #[test]
    fn only_a_head_of_an_lrc_is_left_out() {
        let l = parse("[Chorus: Rihanna]\nLa\n[Verse 1: Eminem]\nLo\n[by:x]").unwrap();
        assert_eq!(l.lines.iter().map(|l| l.1.as_str()).collect::<Vec<_>>(), ["[Chorus: Rihanna]", "La", "[Verse 1: Eminem]", "Lo"]);
    }

    #[test]
    fn a_line_of_brackets_holds_nothing_up() {
        let t = std::time::Instant::now();
        assert!(parse(&"<".repeat(1 << 20)).is_some());
        assert!(t.elapsed().as_millis() < 1000, "{:?}", t.elapsed());
    }
}
