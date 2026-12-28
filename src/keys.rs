//! Keys the user can set: every action has its default keys; the settings keep only what was
//! changed. A pressed key is turned into the default key of its action, so the rest of the
//! program keeps reading the keys it always knew.

use windows::Win32::UI::Input::KeyboardAndMouse::{MAPVK_VK_TO_CHAR, MapVirtualKeyW};

use crate::settings::Settings;
use crate::util::tx;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub struct Combo {
    pub vk: u16,
    pub ctrl: bool,
    pub shift: bool,
}

const fn k(vk: u16) -> Combo {
    Combo { vk, ctrl: false, shift: false }
}
const fn c(vk: u16) -> Combo {
    Combo { vk, ctrl: true, shift: false }
}
const fn s(vk: u16) -> Combo {
    Combo { vk, ctrl: false, shift: true }
}
const fn cs(vk: u16) -> Combo {
    Combo { vk, ctrl: true, shift: true }
}

pub struct Cmd {
    pub id: &'static str,
    pub group: usize,
    pub name: (&'static str, &'static str),
    pub defaults: &'static [Combo],
    /// how the program wrote this key before keys could be set (hints, menu, settings)
    pub lit: &'static [&'static str],
}

pub const GROUPS: [(&str, &str); 6] = [
    ("Blättern und Spulen", "Browse and seek"),
    ("Ansicht", "View"),
    ("Bilder", "Pictures"),
    ("Video und Musik", "Video and music"),
    ("Datei und Fenster", "File and window"),
    ("Text und Übersicht", "Text and overview"),
];

const LEFT: u16 = 0x25;
const UP: u16 = 0x26;
const RIGHT: u16 = 0x27;
const DOWN: u16 = 0x28;
const PGUP: u16 = 0x21;
const PGDN: u16 = 0x22;
const END: u16 = 0x23;
const HOME: u16 = 0x24;
const BACK: u16 = 0x08;
const SPACE: u16 = 0x20;
const ENTER: u16 = 0x0D;
const DEL: u16 = 0x2E;
const F5: u16 = 0x74;
const F11: u16 = 0x7A;
const NUM_ADD: u16 = 0x6B;
const NUM_SUB: u16 = 0x6D;
const PLUS: u16 = 0xBB;
const MINUS: u16 = 0xBD;
const COMMA: u16 = 0xBC;
const PERIOD: u16 = 0xBE;
const OEM4: u16 = 0xDB;
const OEM6: u16 = 0xDD;
const NUM0: u16 = 0x60;
const NUM1: u16 = 0x61;
const fn ch(c: u8) -> u16 {
    c as u16
}

pub const CMDS: &[Cmd] = &[
    // browse and seek
    Cmd { id: "next", group: 0, name: ("Nächste Datei · Video 5 s vor", "Next file · video 5 s on"), defaults: &[k(RIGHT)], lit: &["→"] },
    Cmd { id: "prev", group: 0, name: ("Vorige Datei · Video 5 s zurück", "Previous file · video 5 s back"), defaults: &[k(LEFT)], lit: &["←"] },
    Cmd { id: "fine_fw", group: 0, name: ("Video 1 s vor", "Video 1 s on"), defaults: &[s(RIGHT)], lit: &[] },
    Cmd { id: "fine_bw", group: 0, name: ("Video 1 s zurück", "Video 1 s back"), defaults: &[s(LEFT)], lit: &[] },
    Cmd { id: "far_fw", group: 0, name: ("Video 1 min vor", "Video 1 min on"), defaults: &[c(RIGHT)], lit: &[] },
    Cmd { id: "far_bw", group: 0, name: ("Video 1 min zurück", "Video 1 min back"), defaults: &[c(LEFT)], lit: &[] },
    Cmd { id: "page_next", group: 0, name: ("Nächste Datei · Seite weiter", "Next file · next page"), defaults: &[k(PGDN)], lit: &["Bild ↓", "Page ↓"] },
    Cmd { id: "page_prev", group: 0, name: ("Vorige Datei · Seite zurück", "Previous file · previous page"), defaults: &[k(PGUP), k(BACK)], lit: &["Bild ↑", "Page ↑"] },
    Cmd { id: "up", group: 0, name: ("Vorige Datei · lauter · nach oben", "Previous file · louder · up"), defaults: &[k(UP)], lit: &["↑"] },
    Cmd { id: "down", group: 0, name: ("Nächste Datei · leiser · nach unten", "Next file · quieter · down"), defaults: &[k(DOWN)], lit: &["↓"] },
    Cmd { id: "first", group: 0, name: ("Erste Datei · Videoanfang", "First file · start of the video"), defaults: &[k(HOME)], lit: &["Pos1", "Home"] },
    Cmd { id: "last", group: 0, name: ("Letzte Datei", "Last file"), defaults: &[k(END)], lit: &["Ende", "End"] },
    Cmd { id: "space", group: 0, name: ("Pause · nächste Datei · Seite weiter", "Pause · next file · next page"), defaults: &[k(SPACE)], lit: &["Leertaste", "Space"] },
    // view
    Cmd { id: "fit", group: 1, name: ("Einpassen", "Fit"), defaults: &[k(ch(b'0')), k(NUM0)], lit: &["0"] },
    Cmd { id: "actual", group: 1, name: ("Originalgröße 1:1", "Actual size 1:1"), defaults: &[k(ch(b'1')), k(NUM1)], lit: &["1"] },
    Cmd { id: "zoom_in", group: 1, name: ("Vergrößern · lauter", "Zoom in · louder"), defaults: &[k(PLUS), k(NUM_ADD)], lit: &["+"] },
    Cmd { id: "zoom_out", group: 1, name: ("Verkleinern · leiser", "Zoom out · quieter"), defaults: &[k(MINUS), k(NUM_SUB)], lit: &["−", "-"] },
    Cmd { id: "fill", group: 1, name: ("Füllen · bei Video Vollbild", "Fill · full screen for videos"), defaults: &[k(ch(b'F'))], lit: &["F"] },
    Cmd { id: "fullscreen", group: 1, name: ("Vollbild", "Full screen"), defaults: &[k(F11), k(ENTER)], lit: &["F11"] },
    Cmd { id: "info", group: 1, name: ("Info-Leiste", "Info panel"), defaults: &[k(ch(b'I'))], lit: &["I"] },
    Cmd { id: "info_all", group: 1, name: ("Alle Details", "All details"), defaults: &[s(ch(b'I'))], lit: &["Umschalt+I", "Shift+I"] },
    Cmd { id: "strip", group: 1, name: ("Filmstreifen", "Film strip"), defaults: &[k(ch(b'T'))], lit: &["T"] },
    Cmd { id: "grid", group: 1, name: ("Übersicht", "Overview"), defaults: &[k(ch(b'G'))], lit: &["G"] },
    Cmd { id: "slideshow", group: 1, name: ("Diashow", "Slide show"), defaults: &[k(F5)], lit: &["F5"] },
    // pictures
    Cmd { id: "rotate", group: 2, name: ("Nach rechts drehen", "Rotate right"), defaults: &[k(ch(b'R'))], lit: &["R"] },
    Cmd { id: "rotate_left", group: 2, name: ("Nach links drehen", "Rotate left"), defaults: &[s(ch(b'R'))], lit: &["Umschalt+R", "Shift+R"] },
    Cmd { id: "flip", group: 2, name: ("Spiegeln", "Mirror"), defaults: &[k(ch(b'H'))], lit: &["H"] },
    Cmd { id: "crop", group: 2, name: ("Zuschneiden", "Crop"), defaults: &[k(ch(b'C'))], lit: &["C"] },
    Cmd { id: "compare", group: 2, name: ("Vergleichen", "Compare"), defaults: &[k(ch(b'K'))], lit: &["K"] },
    Cmd { id: "live", group: 2, name: ("Live-Foto · Video wiederholen", "Live photo · repeat the video"), defaults: &[k(ch(b'L'))], lit: &["L"] },
    Cmd { id: "save", group: 2, name: ("Drehung speichern · Videobild speichern", "Save the turn · save the frame"), defaults: &[c(ch(b'S'))], lit: &["Strg+S", "Ctrl+S"] },
    Cmd { id: "save_as", group: 2, name: ("Speichern unter", "Save as"), defaults: &[cs(ch(b'S'))], lit: &["Strg+Umschalt+S", "Ctrl+Shift+S"] },
    Cmd { id: "copy", group: 2, name: ("Kopieren: Bild, Videobild oder Text", "Copy: picture, frame or text"), defaults: &[c(ch(b'C'))], lit: &["Strg+C", "Ctrl+C"] },
    Cmd { id: "resize", group: 2, name: ("Größe ändern", "Resize"), defaults: &[c(ch(b'R'))], lit: &["Strg+R", "Ctrl+R"] },
    Cmd { id: "keep", group: 2, name: ("Aussortieren: behalten", "Sort out: keep"), defaults: &[k(ch(b'V'))], lit: &["V"] },
    Cmd { id: "reject", group: 2, name: ("Aussortieren: weg", "Sort out: reject"), defaults: &[k(ch(b'X'))], lit: &["X"] },
    Cmd { id: "delete", group: 2, name: ("In den Papierkorb", "Move to the recycle bin"), defaults: &[k(DEL)], lit: &["Entf", "Del"] },
    // video and music
    Cmd { id: "pause", group: 3, name: ("Pause", "Pause"), defaults: &[k(ch(b'P'))], lit: &["P"] },
    Cmd { id: "mute", group: 3, name: ("Stumm", "Mute"), defaults: &[k(ch(b'M'))], lit: &["M"] },
    Cmd { id: "ab", group: 3, name: ("A–B-Schleife", "A–B loop"), defaults: &[k(ch(b'B'))], lit: &["B"] },
    Cmd { id: "sleep", group: 3, name: ("Schlaf-Timer", "Sleep timer"), defaults: &[k(ch(b'Z'))], lit: &["Z"] },
    Cmd { id: "subs", group: 3, name: ("Untertitelspur wechseln", "Next subtitle track"), defaults: &[k(ch(b'S'))], lit: &["S"] },
    Cmd { id: "audio", group: 3, name: ("Tonspur wechseln", "Next audio track"), defaults: &[k(ch(b'A'))], lit: &["A"] },
    Cmd { id: "sub_later", group: 3, name: ("Untertitel 0,1 s später", "Subtitles 0.1 s later"), defaults: &[k(ch(b'J'))], lit: &["J"] },
    Cmd { id: "sub_earlier", group: 3, name: ("Untertitel 0,1 s früher", "Subtitles 0.1 s earlier"), defaults: &[s(ch(b'J'))], lit: &["Umschalt+J", "Shift+J"] },
    Cmd { id: "snd_later", group: 3, name: ("Ton 0,1 s später", "Sound 0.1 s later"), defaults: &[k(ch(b'N'))], lit: &["N"] },
    Cmd { id: "snd_earlier", group: 3, name: ("Ton 0,1 s früher", "Sound 0.1 s earlier"), defaults: &[s(ch(b'N'))], lit: &["Umschalt+N", "Shift+N"] },
    Cmd { id: "sound", group: 3, name: ("Klang (Equalizer)", "Sound (equaliser)"), defaults: &[k(ch(b'E'))], lit: &["E"] },
    Cmd { id: "lyrics", group: 3, name: ("Liedtext", "Song text"), defaults: &[k(ch(b'Y'))], lit: &["Y"] },
    Cmd { id: "frame_back", group: 3, name: ("Einzelbild zurück", "Frame back"), defaults: &[k(COMMA)], lit: &[","] },
    Cmd { id: "frame_fw", group: 3, name: ("Einzelbild vor", "Frame on"), defaults: &[k(PERIOD)], lit: &["."] },
    Cmd { id: "slower", group: 3, name: ("Langsamer", "Slower"), defaults: &[k(OEM4)], lit: &[] },
    Cmd { id: "faster", group: 3, name: ("Schneller", "Faster"), defaults: &[k(OEM6)], lit: &[] },
    Cmd { id: "pip", group: 3, name: ("Bild in Bild · Bild oder PDF drucken", "Picture in picture · print a picture or PDF"), defaults: &[c(ch(b'P'))], lit: &["Strg+P", "Ctrl+P"] },
    // file and window
    Cmd { id: "open", group: 4, name: ("Datei öffnen", "Open a file"), defaults: &[c(ch(b'O'))], lit: &["Strg+O", "Ctrl+O"] },
    Cmd { id: "open_folder", group: 4, name: ("Ordner öffnen", "Open a folder"), defaults: &[cs(ch(b'O'))], lit: &["Strg+Umschalt+O", "Ctrl+Shift+O"] },
    Cmd { id: "paste", group: 4, name: ("Datei oder Link einfügen", "Paste a file or link"), defaults: &[c(ch(b'V'))], lit: &["Strg+V", "Ctrl+V"] },
    Cmd { id: "rename", group: 4, name: ("Umbenennen", "Rename"), defaults: &[k(0x71)], lit: &["F2"] },
    Cmd { id: "file_to", group: 4, name: ("In Ordner verschieben oder kopieren", "Move or copy to a folder"), defaults: &[c(ch(b'M'))], lit: &["Strg+M", "Ctrl+M"] },
    Cmd { id: "undo", group: 4, name: ("Rückgängig: Datei", "Undo: file"), defaults: &[c(ch(b'Z'))], lit: &["Strg+Z", "Ctrl+Z"] },
    Cmd { id: "show_folder", group: 4, name: ("Im Ordner zeigen", "Show in folder"), defaults: &[c(ch(b'E'))], lit: &["Strg+E", "Ctrl+E"] },
    Cmd { id: "copy_path", group: 4, name: ("Pfad kopieren", "Copy the path"), defaults: &[cs(ch(b'C'))], lit: &["Strg+Umschalt+C", "Ctrl+Shift+C"] },
    Cmd { id: "settings", group: 4, name: ("Einstellungen", "Settings"), defaults: &[c(COMMA)], lit: &["Strg+,", "Ctrl+,"] },
    // text and overview
    Cmd { id: "wrap", group: 5, name: ("Zeilen umbrechen (Text)", "Wrap lines (text)"), defaults: &[k(ch(b'W'))], lit: &["W"] },
    Cmd { id: "select_all", group: 5, name: ("Alles markieren (Text)", "Select all (text)"), defaults: &[c(ch(b'A'))], lit: &["Strg+A", "Ctrl+A"] },
    Cmd { id: "find", group: 5, name: ("Nach Namen filtern (Übersicht)", "Filter by name (overview)"), defaults: &[c(ch(b'F'))], lit: &["Strg+F", "Ctrl+F"] },
    Cmd { id: "dupes", group: 5, name: ("Gleiche Dateien suchen (Übersicht)", "Find equal files (overview)"), defaults: &[k(ch(b'D'))], lit: &["D"] },
];

pub fn index(id: &str) -> Option<usize> {
    CMDS.iter().position(|c| c.id == id)
}

/// The keys an action has now (its own, else the defaults).
pub fn keys_of(s: &Settings, i: usize) -> Vec<Combo> {
    let c = &CMDS[i];
    s.keys.get(c.id).cloned().unwrap_or_else(|| c.defaults.to_vec())
}

pub fn is_off(s: &Settings, i: usize) -> bool {
    s.keys_off.contains(CMDS[i].id)
}

/// The action a key belongs to now (switched off ones too).
pub fn owner(s: &Settings, k: Combo) -> Option<usize> {
    (0..CMDS.len()).find(|&i| keys_of(s, i).contains(&k))
}

/// Each key to one action only. Two windows may each have given the same one away (and a new
/// version may bring a default the user uses already): the second action would never hear it.
/// Keys the user set count first, those of switched-off actions last; an action left without
/// any gets its defaults back, as far as they are free.
pub fn one_action_each(s: &mut Settings) {
    if s.keys.is_empty() {
        return;
    }
    let mut order: Vec<usize> = (0..CMDS.len()).collect();
    order.sort_by_key(|&i| (!s.keys.contains_key(CMDS[i].id), is_off(s, i)));
    let mut taken: Vec<Combo> = Vec::new();
    let mut without = Vec::new();
    for i in order {
        let have = keys_of(s, i);
        let left: Vec<Combo> = have.iter().copied().filter(|k| !taken.contains(k)).collect();
        taken.extend(&left);
        if left.len() != have.len() {
            if left.is_empty() {
                without.push(i);
            }
            s.keys.insert(CMDS[i].id.into(), left);
        }
    }
    for i in without {
        let free: Vec<Combo> = CMDS[i].defaults.iter().copied().filter(|k| !taken.contains(k)).collect();
        taken.extend(&free);
        s.keys.insert(CMDS[i].id.into(), free);
    }
}

pub enum Turn {
    /// go on with this key (the pressed one, or the default key of its action)
    Key(Combo),
    /// only for the view's own keys (open, move, scroll): its action is gone or off
    View(Combo),
    /// the key belongs to nothing any more, or its action is switched off
    Nothing,
}

/// Keys the overview, cropping, texts, PDFs and 3D use themselves (Enter opens, arrows move,
/// Home goes to the top), not for one of the actions.
const VIEW_KEYS: [u16; 10] = [ENTER, SPACE, LEFT, RIGHT, UP, DOWN, PGUP, PGDN, HOME, END];

/// What a pressed key means: its action's default key; a default key the user gave away (or whose
/// action is off) does nothing, but keeps what it does in a view with keys of its own.
pub fn translate(s: &Settings, k: Combo) -> Turn {
    if s.keys.is_empty() && s.keys_off.is_empty() {
        return Turn::Key(k);
    }
    let silent = if !k.ctrl && !k.shift && VIEW_KEYS.contains(&k.vk) { Turn::View(k) } else { Turn::Nothing };
    match owner(s, k) {
        Some(i) if is_off(s, i) => silent,
        Some(i) => {
            let d = CMDS[i].defaults;
            if d.contains(&k) { Turn::Key(k) } else { Turn::Key(d[0]) }
        }
        None if CMDS.iter().any(|c| c.defaults.contains(&k)) => silent,
        // Umschalt or Strg with a key of no action of its own goes as that key does (most
        // actions take it as a variant: Umschalt+Entf deletes, Strg+H mirrors): switched off or
        // given away, it is so with them too
        None if k.ctrl || k.shift => match translate(s, Combo { ctrl: false, shift: false, ..k }) {
            // (the plain key itself: given to another action it turns into that one's key)
            Turn::Key(p) if p == Combo { ctrl: false, shift: false, ..k } => Turn::Key(k),
            Turn::View(_) => Turn::View(k),
            _ => Turn::Nothing,
        },
        None => Turn::Key(k),
    }
}

/// The key's name as on the keyboard: "Strg+Umschalt+O", "Bild ↑", "Leertaste".
pub fn label(k: Combo) -> String {
    let de = crate::util::german();
    let mut out = String::new();
    if k.ctrl {
        out.push_str(tx("Strg+", "Ctrl+"));
    }
    if k.shift {
        out.push_str(tx("Umschalt+", "Shift+"));
    }
    let name: String = match k.vk {
        LEFT => "←".into(),
        RIGHT => "→".into(),
        UP => "↑".into(),
        DOWN => "↓".into(),
        PGUP => tx("Bild ↑", "Page ↑").into(),
        PGDN => tx("Bild ↓", "Page ↓").into(),
        HOME => tx("Pos1", "Home").into(),
        END => tx("Ende", "End").into(),
        BACK => tx("Rücktaste", "Backspace").into(),
        SPACE => tx("Leertaste", "Space").into(),
        ENTER => tx("Eingabe", "Enter").into(),
        DEL => tx("Entf", "Del").into(),
        0x2D => tx("Einfg", "Ins").into(),
        0x09 => "Tab".into(),
        0x70..=0x87 => format!("F{}", k.vk - 0x6F),
        0x60..=0x69 => format!("Num {}", k.vk - 0x60),
        NUM_ADD => "Num +".into(),
        NUM_SUB => "Num −".into(),
        0x6A => "Num *".into(),
        0x6F => "Num /".into(),
        0x6E => if de { "Num ,".into() } else { "Num .".into() },
        MINUS => "−".into(),
        v => {
            let c = unsafe { MapVirtualKeyW(v as u32, MAPVK_VK_TO_CHAR) } & 0x7FFF_FFFF;
            match char::from_u32(c) {
                Some(ch) if c > 32 => ch.to_uppercase().to_string(),
                _ => format!("#{v:02X}"),
            }
        }
    };
    out.push_str(&name);
    out
}

/// The keys of an action as one line: "→ · Bild ↓"; empty when it has none or is off.
pub fn line(s: &Settings, i: usize) -> String {
    if is_off(s, i) {
        return String::new();
    }
    keys_of(s, i).iter().map(|k| label(*k)).collect::<Vec<_>>().join(" · ")
}

/// The first key of an action, nothing while it is switched off.
pub fn first(s: &Settings, i: usize) -> String {
    keys_of(s, i).first().filter(|_| !is_off(s, i)).map(|k| label(*k)).unwrap_or_default()
}

/// A key as the program wrote it before ("Strg+S", "← →"): the user's key for it now.
pub fn shown(s: &Settings, lit: &str) -> String {
    if lit.is_empty() || (s.keys.is_empty() && s.keys_off.is_empty()) {
        return lit.to_string();
    }
    let one = |part: &str| -> String {
        match CMDS.iter().position(|c| c.lit.contains(&part)) {
            Some(i) => first(s, i),
            None => part.to_string(),
        }
    };
    if CMDS.iter().any(|c| c.lit.contains(&lit)) {
        return one(lit);
    }
    // several keys in one ("← →", "A S")
    lit.split(' ').map(one).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
}

/// A key's name in its parts, each for a cap of its own: "Strg", "V" (the key itself may be a +).
pub fn parts(name: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = name;
    while let Some(m) = ["Strg+", "Ctrl+", "Umschalt+", "Shift+"].into_iter().find(|m| rest.starts_with(m)) {
        out.push(&rest[..m.len() - 1]);
        rest = &rest[m.len()..];
    }
    if !rest.is_empty() {
        out.push(rest);
    }
    out
}

/// For the settings file: "Ctrl+Shift+4F".
pub fn encode(k: Combo) -> String {
    format!("{}{}{:X}", if k.ctrl { "Ctrl+" } else { "" }, if k.shift { "Shift+" } else { "" }, k.vk)
}

pub fn decode(t: &str) -> Option<Combo> {
    let mut k = Combo { vk: 0, ctrl: false, shift: false };
    let mut rest = t.trim();
    loop {
        if let Some(r) = rest.strip_prefix("Ctrl+") {
            k.ctrl = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("Shift+") {
            k.shift = true;
            rest = r;
        } else {
            break;
        }
    }
    k.vk = u16::from_str_radix(rest, 16).ok().filter(|v| (1..0xFF).contains(v))?;
    Some(k)
}

/// Keys that cannot be given to an action: modifiers alone, Esc (always leaves), Alt, Windows key.
pub fn assignable(vk: u16) -> bool {
    // (0xFF: a key without its own code, some Fn and media keys; saved it would not load again)
    !matches!(vk, 0 | 0x10 | 0x11 | 0x12 | 0x1B | 0x5B | 0x5C | 0xA0..=0xA5 | 0x14 | 0x90 | 0x91 | 0xFF..)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(f: impl FnOnce(&mut Settings)) -> Settings {
        let mut s = Settings::default();
        f(&mut s);
        s
    }

    #[test]
    fn caps_of_a_key() {
        assert_eq!(super::parts("Strg+V"), ["Strg", "V"]);
        assert_eq!(super::parts("Ctrl+Shift++"), ["Ctrl", "Shift", "+"]);
        assert_eq!(super::parts("Num +"), ["Num +"]);
        assert!(super::parts("").is_empty());
    }

    #[test]
    fn every_default_belongs_to_one_action() {
        let mut seen = std::collections::HashSet::new();
        for c in CMDS {
            for d in c.defaults {
                assert!(seen.insert(*d), "{} doubles a default key", c.id);
            }
        }
    }

    #[test]
    fn a_new_key_acts_like_the_old_one() {
        let s = with(|s| {
            s.keys.insert("rotate".into(), vec![k(ch(b'Q'))]);
        });
        // Q now rotates: the program gets the R it knows
        assert!(matches!(translate(&s, k(ch(b'Q'))), Turn::Key(x) if x == k(ch(b'R'))));
        // R was given away and does nothing
        assert!(matches!(translate(&s, k(ch(b'R'))), Turn::Nothing));
        // other keys are untouched
        assert!(matches!(translate(&s, k(ch(b'H'))), Turn::Key(x) if x == k(ch(b'H'))));
        assert!(matches!(translate(&s, k(0x1B)), Turn::Key(_)));
    }

    #[test]
    fn a_switched_off_action_does_nothing() {
        let s = with(|s| {
            s.keys_off.insert("flip".into());
        });
        assert!(matches!(translate(&s, k(ch(b'H'))), Turn::Nothing));
    }

    #[test]
    fn a_switched_off_action_stays_off_with_umschalt_and_strg() {
        let s = with(|s| {
            s.keys_off.insert("delete".into());
        });
        let shift = Combo { vk: DEL, ctrl: false, shift: true };
        let ctrl = Combo { vk: DEL, ctrl: true, shift: false };
        assert!(matches!(translate(&s, shift), Turn::Nothing | Turn::View(_)));
        assert!(matches!(translate(&s, ctrl), Turn::Nothing | Turn::View(_)));
        // H given to another action: Strg+H no longer mirrors
        let s = with(|s| {
            s.keys.insert("flip".into(), vec![k(ch(b'Q'))]);
        });
        assert!(matches!(translate(&s, Combo { vk: ch(b'H'), ctrl: true, shift: false }), Turn::Nothing));
        // (Strg+R is an action of its own: it stays when R is given away)
        let s = with(|s| {
            s.keys.insert("rotate".into(), vec![k(ch(b'Q'))]);
        });
        let resize = Combo { vk: ch(b'R'), ctrl: true, shift: false };
        assert!(matches!(translate(&s, resize), Turn::Key(c) if c == resize));
        // C given to "copy", crop on Strg+C: Umschalt+C crops no more
        let s = with(|s| {
            s.keys.insert("copy".into(), vec![k(ch(b'C'))]);
            s.keys.insert("crop".into(), vec![c(ch(b'C'))]);
        });
        assert!(matches!(translate(&s, Combo { vk: ch(b'C'), ctrl: false, shift: true }), Turn::Nothing));
        // untouched: the variant goes on
        let s = with(|s| {
            s.keys_off.insert("flip".into());
        });
        assert!(matches!(translate(&s, shift), Turn::Key(c) if c == shift));
    }

    #[test]
    fn every_key_that_can_be_given_loads_again() {
        for vk in 0..=0x1FFu16 {
            if assignable(vk) {
                for (ctrl, shift) in [(false, false), (true, true)] {
                    let c = Combo { vk, ctrl, shift };
                    assert_eq!(decode(&encode(c)), Some(c), "{vk:#x}");
                }
            }
        }
    }

    #[test]
    fn a_freed_key_keeps_its_own_meaning_in_its_view() {
        // Enter taken from "full screen", Space switched off, Del taken from "delete"
        let s = with(|s| {
            s.keys.insert("fullscreen".into(), vec![k(F11)]);
            s.keys_off.insert("space".into());
            s.keys.insert("delete".into(), vec![]);
        });
        // no action any more, but the overview still opens with them and cropping saves with Enter
        assert!(matches!(translate(&s, k(ENTER)), Turn::View(x) if x == k(ENTER)));
        assert!(matches!(translate(&s, k(SPACE)), Turn::View(x) if x == k(SPACE)));
        // Del deletes everywhere: given away, it stays silent in the overview too
        assert!(matches!(translate(&s, k(DEL)), Turn::Nothing));
        // a switched-off letter does not come back through a view
        let s = with(|s| _ = s.keys_off.insert("flip".into()));
        assert!(matches!(translate(&s, k(ch(b'H'))), Turn::Nothing));
    }

    #[test]
    fn hints_show_the_own_keys() {
        let s = with(|s| {
            s.keys.insert("open".into(), vec![c(ch(b'N'))]);
            s.keys_off.insert("flip".into());
        });
        crate::util::set_german(true);
        assert_eq!(shown(&s, "Strg+O"), "Strg+N");
        assert_eq!(shown(&s, "H"), "");
        assert_eq!(shown(&s, "Esc"), "Esc");
        assert_eq!(shown(&s, "Strg+Mausrad"), "Strg+Mausrad");
    }

    #[test]
    fn keys_survive_the_settings_file() {
        for kk in [k(ch(b'Q')), c(COMMA), cs(ch(b'O')), s(RIGHT)] {
            assert_eq!(decode(&encode(kk)), Some(kk));
        }
        assert_eq!(decode("Ctrl+zz"), None);
        assert_eq!(decode(""), None);
    }
}
