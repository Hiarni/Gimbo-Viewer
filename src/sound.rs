//! Sound and subtitles while playing: the equaliser, both delays, size and place of the
//! subtitles, the second subtitle.

use crate::app::{Action, App};
use crate::util::{self, tx};

/// Middle frequencies of the ten bands.
pub const BANDS: [u32; 10] = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

/// The sounds to choose from; the first is off, the last the user's own.
pub const PRESETS: [(&str, &str, [i8; 10]); 6] = [
    ("Aus", "Off", [0; 10]),
    ("Stimmen", "Voices", [-4, -4, -2, 0, 1, 4, 5, 4, 1, 0]),
    ("Mehr Bass", "More bass", [6, 6, 5, 2, 0, 0, 0, 0, 0, 0]),
    ("Weniger Bass", "Less bass", [-9, -8, -6, -3, 0, 0, 0, 0, 0, 0]),
    ("Höhen", "Treble", [0, 0, 0, 0, 0, 1, 2, 4, 5, 6]),
    ("Eigener", "Own", [0; 10]),
];
pub const OWN: u8 = PRESETS.len() as u8 - 1;

/// What the ten bands do now, None while the equaliser is off.
pub fn gains(eq: u8, own: &[i8; 10]) -> Option<[i8; 10]> {
    match eq {
        0 => None,
        OWN => Some(*own),
        n => PRESETS.get(n as usize).map(|p| p.2),
    }
}

/// The equaliser as mpv filter: a peak filter one octave wide for each band, then a limiter, as
/// raised bands go over full scale. All bands are always there, so that a slider only sends a
/// new gain and the sound has no gap.
pub fn filter(g: &[i8; 10]) -> String {
    let bands: Vec<String> = BANDS.iter().zip(g).enumerate().map(|(i, (f, g))| format!("equalizer@b{i}=f={f}:t=o:w=1:g={g}")).collect();
    format!("@eq:lavfi=[{},alimiter=limit=0.95:attack=2:release=40:level=0:asc=1]", bands.join(","))
}

/// A delay as shown: "+0,3 s", "0 s".
pub fn delay_text(v: f64) -> String {
    if v.abs() < 0.05 {
        return "0 s".into();
    }
    format!("{}{} s", if v > 0.0 { '+' } else { '−' }, util::dec(v.abs(), 1))
}

/// Where the subtitles stand, as shown.
pub fn place_text(pos: u8) -> String {
    match pos {
        100 => tx("unten", "bottom").into(),
        0 => tx("oben", "top").into(),
        p => format!("{} %", 100 - p),
    }
}

/// One step on, on the grid of the steps (a value between two goes to the next one).
fn step(v: f64, by: f64, lo: f64, hi: f64) -> f64 {
    (((v / by.abs()).round() + by.signum()) * by.abs()).clamp(lo, hi)
}

impl App {
    /// Subtitles later (+) or earlier (−); 0 puts them back.
    pub fn sub_delay(&mut self, by: f64) {
        self.play.sub_delay = if by == 0.0 { 0.0 } else { step(self.play.sub_delay, by, -600.0, 600.0) };
        let v = self.play.sub_delay;
        if let Some(m) = &self.mpv {
            m.set_f64("sub-delay", v);
            // (the second one runs with the first)
            m.set_f64("secondary-sub-delay", v);
        }
        self.osd_text(format!("{} {}", tx("Untertitel", "Subtitles"), delay_text(v)), '\u{E7F0}');
    }

    pub fn audio_delay(&mut self, by: f64) {
        self.play.audio_delay = if by == 0.0 { 0.0 } else { step(self.play.audio_delay, by, -600.0, 600.0) };
        let v = self.play.audio_delay;
        if let Some(m) = &self.mpv {
            m.set_f64("audio-delay", v);
        }
        self.osd_text(format!("{} {}", tx("Ton", "Sound"), delay_text(v)), '\u{E8D6}');
    }

    /// Size of the subtitles in steps of 10 %, 0 for the normal size; for all videos.
    pub fn sub_size(&mut self, by: i32) {
        self.s.sub_scale = if by == 0 { 100 } else { step(self.s.sub_scale as f64, by as f64 * 10.0, 50.0, 250.0) as u16 };
        self.s.save();
        self.apply_sub_look();
    }

    /// Their place: up (+) or down in steps of 5 %, 0 at the bottom; for all videos.
    pub fn sub_place(&mut self, by: i32) {
        self.s.sub_pos = if by == 0 { 100 } else { step(self.s.sub_pos as f64, -by as f64 * 5.0, 0.0, 100.0) as u8 };
        self.s.save();
        self.apply_sub_look();
    }

    pub fn apply_sub_look(&mut self) {
        if let Some(m) = &self.mpv {
            m.set_f64("sub-scale", self.s.sub_scale as f64 / 100.0);
            m.set_f64("sub-pos", self.s.sub_pos as f64);
        }
        self.redraw();
    }

    /// The second subtitle, shown at the top (−1: none).
    pub fn set_second_sub(&mut self, id: i64) {
        let Some(m) = &self.mpv else { return };
        m.set_str("secondary-sid", &if id < 0 { "no".to_string() } else { id.to_string() });
        for t in self.play.tracks.iter_mut().filter(|t| t.kind == "sub") {
            t.second = t.id == id;
        }
        self.redraw();
    }

    /// A choice of the menu that leaves it open.
    pub fn stays_open(a: Action) -> bool {
        matches!(a, Action::SubDelay(_) | Action::AudioDelay(_) | Action::SubSize(_) | Action::SubPlace(_))
    }

    /// Chooses a sound; its own bands start from the one heard before.
    pub fn set_eq(&mut self, eq: u8) {
        if eq == OWN && self.s.eq != OWN && self.s.eq_bands == [0; 10] {
            self.s.eq_bands = gains(self.s.eq, &self.s.eq_bands).unwrap_or_default();
        }
        let was = self.s.eq > 0;
        self.s.eq = eq.min(OWN);
        self.s.save();
        self.apply_eq(was);
    }

    /// One slider moved: from now on it is the own sound.
    pub fn set_band(&mut self, i: usize, v: i8) {
        let mut g = gains(self.s.eq, &self.s.eq_bands).unwrap_or_default();
        let v = v.clamp(-12, 12);
        if g[i] == v {
            return;
        }
        g[i] = v;
        let was = self.s.eq > 0;
        self.s.eq = OWN;
        self.s.eq_bands = g;
        self.apply_eq(was);
    }

    /// All bands back to 0.
    pub fn reset_eq(&mut self) {
        let was = self.s.eq > 0;
        self.s.eq = 0;
        self.s.eq_bands = [0; 10];
        self.s.save();
        self.apply_eq(was);
    }

    /// `was_on`: the filter runs already, only its gains change.
    fn apply_eq(&mut self, was_on: bool) {
        if let Some(m) = &self.mpv {
            match gains(self.s.eq, &self.s.eq_bands) {
                Some(g) if was_on => {
                    self.af_moved.set(true);
                    for (i, g) in g.iter().enumerate() {
                        m.command(&["af-command", "eq", "gain", &g.to_string(), &format!("equalizer@b{i}")]);
                    }
                }
                _ => m.set_str("af", &self.af_now()),
            }
        }
        self.redraw();
    }

    /// Gains given to the running filter are lost whenever mpv builds it anew: at each seek and for
    /// the next file. Then, with the sound broken off anyway, it is told the whole filter.
    pub fn settle_af(&self) {
        if let Some(m) = self.mpv.as_ref().filter(|_| self.af_moved.take()) {
            m.set_str("af", &self.af_now());
        }
    }

    /// The audio filters as they should be now.
    pub fn af_now(&self) -> String {
        crate::app::af_chain(gains(self.s.eq, &self.s.eq_bands), self.s.normalize, self.boost, self.aout.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delays_stay_on_tenths() {
        let mut v = 0.0;
        for _ in 0..3 {
            v = step(v, 0.1, -600.0, 600.0);
        }
        assert_eq!(util::dec(v, 1), util::dec(0.3, 1));
        for _ in 0..3 {
            v = step(v, -0.1, -600.0, 600.0);
        }
        assert_eq!(v, 0.0);
        assert_eq!(delay_text(v), "0 s");
        assert!(delay_text(0.3).starts_with('+') && delay_text(-0.3).starts_with('−'));
    }

    #[test]
    fn size_and_place_end_at_their_limits() {
        assert_eq!(step(250.0, 10.0, 50.0, 250.0), 250.0);
        assert_eq!(step(50.0, -10.0, 50.0, 250.0), 50.0);
        // chosen in the settings, between two steps
        assert_eq!(step(125.0, 10.0, 50.0, 250.0), 140.0);
        assert_eq!(step(100.0, 5.0, 0.0, 100.0), 100.0);
    }

    #[test]
    fn the_filter_holds_every_band() {
        assert_eq!(gains(0, &[3; 10]), None);
        assert_eq!(gains(OWN, &[3; 10]), Some([3; 10]));
        assert_eq!(gains(1, &[3; 10]), Some(PRESETS[1].2));
        let f = filter(&PRESETS[1].2);
        for (i, b) in BANDS.iter().enumerate() {
            assert!(f.contains(&format!("equalizer@b{i}=f={b}:t=o:w=1:g={}", PRESETS[1].2[i])), "{f}");
        }
        assert!(f.starts_with("@eq:lavfi=[") && f.ends_with("asc=1]"));
    }
}
