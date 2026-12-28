//! The windows inside the window: rename, put into a folder, finish sorting out, the equaliser.
//! One is open at a time and has the keyboard and the mouse; each control has a number.

use std::path::{Path, PathBuf};

use windows::Win32::UI::Input::KeyboardAndMouse::*;

use crate::app::*;
use crate::field::{Did, Field};
use crate::edit::{self, Shrink};
use crate::filing::{self, Job, What};
use crate::gfx::{self, Align, Color, Font, Gfx, Rect, hex, hexa, rect};
use crate::sound;
use crate::ui::*;
use crate::util::{self, tx};
use crate::win;

pub const GREEN: Color = hex(0x2FA36B);

pub enum Sheet {
    /// a new name; the extension stays and is shown behind the field
    Rename { path: PathBuf, field: Field, ext: String, wrong: Option<String> },
    /// into one of the last folders, or another one
    Folder { files: Vec<PathBuf>, copy: bool, sel: usize },
    /// what becomes of the files sorted out: their folder (none: recycle bin), and of those
    /// kept: 0 they stay, 1 moved, 2 copied, and where to
    /// `counts` as shown; `gone`: those sorted out have no recycle bin
    Finish { bad_to: Option<PathBuf>, good: u8, good_to: Option<PathBuf>, counts: (usize, usize, usize), gone: bool },
    Sound,
    Resize(Box<Resize>),
    /// the piece between A and B as a file
    Clip,
}

/// "Resize": of which pictures a smaller copy is made, and how large it will be.
pub struct Resize {
    path: PathBuf,
    /// width and height as shown, where known
    dims: Option<(u32, u32)>,
    bytes: u64,
    /// 0 this one, 1 those kept, 2 all of the list
    which: u8,
    kept: Vec<PathBuf>,
    all: Vec<PathBuf>,
    /// the own length of the longer side is typed in
    own: bool,
    edge: Field,
    /// how it is saved, and what came out trying it (none: does not work)
    tried: Option<(Shrink, Option<(u32, u32, u64)>)>,
    trying: bool,
}

const EDGES: [u32; 4] = [1280, 1920, 2560, 3840];
const CLIP_W: [u16; 3] = [320, 480, 720];
const LIMITS: [u32; 5] = [0, 500, 1000, 2000, 5000];

// numbers of the controls
const OK: u16 = 1;
const CANCEL: u16 = 2;
pub const FIELD: u16 = 3;
const OTHER: u16 = 4;
const DISCARD: u16 = 5;
const RESET: u16 = 6;
const SEG_A: u16 = 16;
const SEG_B: u16 = 32;
const SEG_C: u16 = 40;
const SEG_D: u16 = 48;
const SEG_E: u16 = 56;
const ROWS: u16 = 64;
const BANDS: u16 = 96;

type Reg = Vec<(Rect, Hit)>;

fn hit(n: u16) -> Hit {
    Hit::Sheet(n)
}

impl Ui {
    /// Something waits for an answer: the rest of the window is out of reach.
    pub fn asking(&self) -> bool {
        self.confirm.is_some() || self.sheet.is_some()
    }
}

enum Side {
    Left(f32),
    Right(f32),
}

/// How wide each choice is, given `room` for all: closer together where it is narrow, and only
/// where that does not do shorter than their words.
fn seg_widths(texts: &[f32], room: f32) -> Vec<f32> {
    let (n, all) = (texts.len().max(1) as f32, texts.iter().sum::<f32>());
    let pad = ((room - 6.0 - all) / n).clamp(6.0, 24.0);
    let f = ((room - 6.0) / (all + n * pad)).clamp(0.1, 1.0);
    texts.iter().map(|t| (t + pad) * f).collect()
}

/// Choices side by side, one of them chosen, from or up to `at` and `room` wide at most. Gives
/// the left end.
fn segments(g: &mut Gfx, reg: &mut Reg, hv: Hit, at: Side, room: f32, cy: f32, labels: &[String], sel: usize, first: u16, enabled: bool) -> f32 {
    let texts: Vec<f32> = labels.iter().enumerate().map(|(i, l)| g.measure(l, if i == sel { Font::UiSemi } else { Font::Ui })).collect();
    let ws = seg_widths(&texts, room);
    let w: f32 = ws.iter().sum::<f32>() + 6.0;
    let right = match at {
        Side::Right(x) => x,
        Side::Left(x) => x + w,
    };
    let r = rect(right - w, cy - 17.0, w, 34.0);
    let a = if enabled { 1.0 } else { 0.45 };
    g.fill_round(r, 8.0, hexa(0xFFFFFF, 0.05 * a));
    let mut x = r.left + 3.0;
    for (i, l) in labels.iter().enumerate() {
        let b = rect(x, r.top + 3.0, ws[i], 28.0);
        let n = first + i as u16;
        if i == sel {
            g.fill_round(b, 6.0, ACCENT.with_a(a));
        } else if enabled && hv == hit(n) {
            g.fill_round(b, 6.0, HOVER);
        }
        g.text(l, if i == sel { Font::UiSemi } else { Font::Ui }, b, if i == sel { DARK_TEXT.with_a(a) } else { T2.with_a(a) }, Align::Center);
        if enabled {
            reg.push((b, hit(n)));
        }
        x += ws[i];
    }
    r.left
}

/// A button with its right end at `right`; gives its left end.
fn button(g: &mut Gfx, reg: &mut Reg, hv: Hit, right: f32, top: f32, label: &str, n: u16, main: bool, enabled: bool) -> f32 {
    let font = if main { Font::UiSemi } else { Font::Ui };
    let w = g.measure(label, font) + 34.0;
    let r = rect(right - w, top, w, 36.0);
    let over = enabled && hv == hit(n);
    let a = if enabled { 1.0 } else { 0.4 };
    if main {
        g.fill_round(r, 8.0, (if over { hex(0xFFFFFF) } else { LIGHT }).with_a(a));
        g.text(label, font, r, DARK_TEXT.with_a(a), Align::Center);
    } else {
        g.fill_round(r, 8.0, hexa(0xFFFFFF, if over { 0.12 } else { 0.07 }));
        g.text(label, font, r, T1.with_a(a), Align::Center);
    }
    if enabled {
        reg.push((r, hit(n)));
    }
    r.left
}

/// Green tick or red cross.
pub fn badge(g: &Gfx, cx: f32, cy: f32, r: f32, keep: bool) {
    g.circle(cx, cy, r + 1.0, hexa(0, 0.35));
    g.circle(cx, cy, r, if keep { GREEN } else { RED });
    g.icon(if keep { '\u{E73E}' } else { '\u{E711}' }, Font::IconSmall, cx, cy, hex(0xFFFFFF));
}

fn count(n: usize, de: (&str, &str), en: (&str, &str)) -> String {
    let (one, many) = if util::german() { de } else { en };
    format!("{n} {}", if n == 1 { one } else { many })
}

impl App {
    /// The card in the middle; what lies behind is dimmed and closes the sheet when clicked.
    fn card(&mut self, g: &mut Gfx, reg: &mut Reg, w: f32, h: f32, cw: f32, ch: f32) -> Rect {
        g.fill(rect(0.0, 0.0, w, h), hexa(0, 0.55));
        reg.push((rect(0.0, 0.0, w, h), Hit::SheetOut));
        let cw = cw.min(w - 24.0);
        let r = rect((w - cw) / 2.0, ((h - ch) / 2.0).max(8.0), cw, ch);
        g.shadow(r, 14.0, 1.5);
        g.fill_round(r, 14.0, CARD);
        g.stroke_round(r, 14.0, STROKE, 1.0);
        reg.push((r, Hit::Swallow));
        r
    }

    /// The card above the player's bar, at the mouse; nothing is dimmed (what it does is seen
    /// and heard at once).
    fn bubble(&mut self, g: &mut Gfx, reg: &mut Reg, w: f32, h: f32, cw: f32, ch: f32) -> Rect {
        reg.push((rect(0.0, 0.0, w, h), Hit::SheetOut));
        let cw = cw.min(w - 16.0);
        let x = util::clamp(self.ui.sheet_x - cw / 2.0, 8.0, w - cw - 8.0);
        // (in a low window over the bar rather than over the title)
        let y = (h - 18.0 - ISLAND_H - 10.0 - ch).max(44.0f32.min(h - ch - 8.0)).max(8.0);
        let r = rect(x, y, cw, ch);
        g.shadow(r, 12.0, 1.3);
        g.fill_round(r, 12.0, hex(0x1E2129));
        g.stroke_round(r, 12.0, STROKE, 1.0);
        reg.push((r, Hit::Swallow));
        r
    }

    pub fn draw_sheet(&mut self, g: &mut Gfx, reg: &mut Reg, w: f32, h: f32) {
        let Some(mut s) = self.ui.sheet.take() else { return };
        let hv = self.ui.hover;
        match &mut s {
            Sheet::Rename { path, field, ext, wrong } => {
                let r = self.card(g, reg, w, h, 440.0, 206.0);
                let (x, cw) = (r.left + 26.0, gfx::rw(&r) - 52.0);
                g.text(tx("Umbenennen", "Rename"), Font::Title, rect(x, r.top + 22.0, cw, 28.0), T1, Align::Left);
                g.text(&util::file_name(path), Font::Ui, rect(x, r.top + 50.0, cw, 22.0), T2, Align::Left);
                let f = rect(x, r.top + 84.0, cw, 36.0);
                g.fill_round(f, 7.0, hexa(0, 0.45));
                g.stroke_round(f, 7.0, if wrong.is_some() { RED } else { T2 }, 1.0);
                reg.push((f, hit(FIELD)));
                field.draw(g, rect(f.left + 12.0, f.top, cw - 24.0, 36.0), true, ext, T1, T3);
                if let Some(e) = wrong {
                    g.text(e, Font::Small, rect(x, f.bottom + 4.0, cw, 18.0), hex(0xF07A7E), Align::Left);
                }
                let y = r.bottom - 56.0;
                let ok = filing::bad_name(&format!("{}{ext}", field.string())).is_none() && !field.string().trim().is_empty();
                let l = button(g, reg, hv, r.right - 26.0, y, tx("Umbenennen", "Rename"), OK, true, ok);
                button(g, reg, hv, l - 10.0, y, tx("Abbrechen", "Cancel"), CANCEL, false, true);
            }
            Sheet::Folder { files, copy, sel } => {
                let n = self.s.folders.len();
                let list_h = if n == 0 { 44.0 } else { n as f32 * 44.0 };
                let shown = ((h - 16.0 - 216.0) / 44.0).floor().max(1.0) * 44.0;
                let list_h = list_h.min(shown);
                let r = self.card(g, reg, w, h, 500.0, 214.0 + list_h);
                let (x, cw) = (r.left + 26.0, gfx::rw(&r) - 52.0);
                g.text(tx("In Ordner ablegen", "Put into a folder"), Font::Title, rect(x, r.top + 22.0, cw, 28.0), T1, Align::Left);
                let what = if files.len() == 1 { util::file_name(&files[0]) } else { count(files.len(), ("Datei", "Dateien"), ("file", "files")) };
                g.text(&what, Font::Ui, rect(x, r.top + 50.0, cw, 22.0), T2, Align::Left);
                let labels = [tx("Verschieben", "Move").to_string(), tx("Kopieren", "Copy").to_string()];
                segments(g, reg, hv, Side::Left(x), cw, r.top + 100.0, &labels, *copy as usize, SEG_A, true);
                let mut y = r.top + 128.0;
                if n == 0 {
                    g.text(tx("Hier stehen die zuletzt benutzten Ordner.", "The folders used last appear here."), Font::Ui, rect(x, y, cw, 40.0), T3, Align::Left);
                }
                // (a low window shows fewer: the chosen one is among them)
                let rows = (list_h / 44.0) as usize;
                for (i, f) in self.s.folders.iter().enumerate().skip((*sel + 1).saturating_sub(rows)).take(rows) {
                    let row = rect(x, y, cw, 42.0);
                    let code = hit(ROWS + i as u16);
                    if hv == code || (i == *sel && !matches!(hv, Hit::Sheet(k) if (ROWS..ROWS + 9).contains(&k))) {
                        g.fill_round(row, 6.0, hexa(0xFFFFFF, 0.1));
                    }
                    let cap = rect(x + 12.0, y + 11.0, 20.0, 20.0);
                    g.fill_round(cap, 5.0, hexa(0xFFFFFF, 0.07));
                    g.text(&(i + 1).to_string(), Font::Small, cap, T2, Align::Center);
                    g.icon('\u{E8B7}', Font::Icon, x + 52.0, y + 21.0, T2);
                    let p = Path::new(f);
                    // (a drive has no name of its own)
                    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| f.clone());
                    let up = p.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                    g.text(&name, Font::Ui, rect(x + 72.0, y + 3.0, cw - 84.0, 20.0), T1, Align::Left);
                    g.text(&up, Font::Small, rect(x + 72.0, y + 21.0, cw - 84.0, 17.0), T3, Align::Left);
                    reg.push((row, code));
                    y += 44.0;
                }
                let y = r.bottom - 56.0;
                button(g, reg, hv, r.right - 26.0, y, tx("Abbrechen", "Cancel"), CANCEL, false, true);
                let label = tx("Anderer Ordner …", "Another folder …");
                let bw = g.measure(label, Font::Ui) + 34.0;
                button(g, reg, hv, x + bw, y, label, OTHER, false, true);
            }
            Sheet::Finish { bad_to, good, good_to, counts, gone } => {
                let (keep, bad, open) = *counts;
                // (narrow: "Drop the marks" has no room beside the buttons and stands above them)
                let narrow = w < 620.0;
                let r = self.card(g, reg, w, h, 600.0, if narrow { 288.0 } else { 256.0 });
                let (x, cw) = (r.left + 26.0, gfx::rw(&r) - 52.0);
                g.text(tx("Aussortieren abschließen", "Finish sorting out"), Font::Title, rect(x, r.top + 22.0, cw, 28.0), T1, Align::Left);
                let line = format!("{keep} {} · {bad} {} · {open} {}", tx("behalten", "kept"), tx("aussortiert", "sorted out"), tx("nicht markiert (bleiben, wie sie sind)", "not marked (stay as they are)"));
                g.text(&line, Font::Small, rect(x, r.top + 50.0, cw, 20.0), T2, Align::Left);
                let name = |p: &Option<PathBuf>, else_: &'static str| p.as_ref().map(|p| short(&util::file_name(p), 18)).unwrap_or_else(|| else_.to_string());
                let y1 = r.top + 102.0;
                // (no bin on that drive, or switched off: said before it is too late)
                let gone = bad > 0 && *gone;
                badge(g, x + 10.0, y1, 10.0, false);
                let t = count(bad, ("Aussortiertes", "Aussortierte"), ("sorted out", "sorted out"));
                let room = |g: &mut Gfx, t: &str| cw - 32.0 - g.measure(t, Font::Ui) - 12.0;
                let bad_room = room(g, &t);
                g.text(&t, Font::Ui, rect(x + 32.0, y1 - 12.0, 180.0, 24.0), T1, Align::Left);
                let labels = [if gone { tx("Löschen", "Delete") } else { tx("Papierkorb", "Recycle bin") }.to_string(), name(bad_to, tx("In Ordner …", "To a folder …"))];
                segments(g, reg, hv, Side::Right(r.right - 26.0), bad_room, y1, &labels, bad_to.is_some() as usize, SEG_A, bad > 0);
                let gone = gone && bad_to.is_none();
                if gone {
                    g.text(tx("Papierkorb ist hier aus: endgültig weg", "No recycle bin here: gone for good"), Font::Small, rect(x + 32.0, y1 + 9.0, 260.0, 18.0), AMP, Align::Left);
                }
                let y2 = y1 + 50.0;
                badge(g, x + 10.0, y2, 10.0, true);
                let t = count(keep, ("Behaltenes", "Behaltene"), ("kept", "kept"));
                let keep_room = room(g, &t);
                g.text(&t, Font::Ui, rect(x + 32.0, y2 - 12.0, 180.0, 24.0), T1, Align::Left);
                let labels = [
                    tx("Bleiben hier", "Stay here").to_string(),
                    if *good == 1 { name(good_to, "") } else { tx("Verschieben …", "Move …").into() },
                    if *good == 2 { name(good_to, "") } else { tx("Kopieren …", "Copy …").into() },
                ];
                segments(g, reg, hv, Side::Right(r.right - 26.0), keep_room, y2, &labels, *good as usize, SEG_B, keep > 0);
                let y = r.bottom - 56.0;
                let ok = match (bad, bad_to, *good) {
                    (n @ 1.., None, 0) if gone => if util::german() { format!("{n} endgültig löschen") } else { format!("Delete {n} for good") },
                    (n @ 1.., None, 0) => if util::german() { format!("{n} in den Papierkorb") } else { format!("Move {n} to the recycle bin") },
                    _ => tx("Ausführen", "Do it").to_string(),
                };
                let l = button(g, reg, hv, r.right - 26.0, y, &ok, OK, true, bad > 0 || (keep > 0 && *good > 0));
                button(g, reg, hv, l - 10.0, y, tx("Weiter sortieren", "Go on sorting"), CANCEL, false, true);
                let d = tx("Markierungen verwerfen", "Drop the marks");
                let dr = rect(x, if narrow { y - 34.0 } else { y }, g.measure(d, Font::Ui) + 4.0, 36.0);
                g.text(d, Font::Ui, dr, if hv == hit(DISCARD) { T1 } else { T2 }, Align::Left);
                reg.push((dr, hit(DISCARD)));
            }
            Sheet::Resize(z) => {
                // a low window: the rows closer together
                let less = (372.0 + 16.0 - h).clamp(0.0, 58.0);
                let (step, up) = (44.0 - less * 0.16, less * 0.2);
                let r = self.card(g, reg, w, h, 620.0, 372.0 - less);
                let (x, cw) = (r.left + 26.0, gfx::rw(&r) - 52.0);
                g.text(tx("Größe ändern", "Resize"), Font::Title, rect(x, r.top + 22.0, cw, 28.0), T1, Align::Left);
                let mut line = util::file_name(&z.path);
                if let Some((w, h)) = z.dims {
                    line.push_str(&format!(" · {w} × {h}"));
                }
                line.push_str(&format!(" · {}", util::fmt_bytes(z.bytes)));
                g.text(&line, Font::Small, rect(x, r.top + 50.0, cw, 20.0), T2, Align::Left);
                let right = r.right - 26.0;
                let mut y = r.top + 100.0 - up;
                let own = z.own;
                let mut line = |g: &mut Gfx, reg: &mut Reg, label: &str, labels: &[String], sel: usize, first: u16| {
                    let room = cw - g.measure(label, Font::Ui) - 12.0 - if own && first == SEG_B { 88.0 } else { 0.0 };
                    g.text(label, Font::Ui, rect(x, y - 12.0, 200.0, 24.0), T1, Align::Left);
                    let l = segments(g, reg, hv, Side::Right(right), room, y, labels, sel, first, true);
                    y += step;
                    (l, y - step)
                };
                let mut labels = vec![tx("Dieses", "This one").to_string()];
                let mut sel = 0;
                if !z.kept.is_empty() {
                    labels.push(format!("{} {}", z.kept.len(), tx("behaltene", "kept")));
                    sel = (z.which == 1) as usize;
                }
                if z.all.len() > 1 {
                    if z.which == 2 {
                        sel = labels.len();
                    }
                    labels.push(format!("{} {}", tx("Alle", "All"), z.all.len()));
                }
                line(g, reg, tx("Bilder", "Pictures"), &labels, sel, SEG_A);
                let mut labels: Vec<String> = EDGES.iter().map(u32::to_string).collect();
                labels.push(tx("Eigene", "Own").into());
                let sel = if z.own { 4 } else { EDGES.iter().position(|e| *e == self.s.rs_edge).unwrap_or(4) };
                let (l, cy) = line(g, reg, tx("Längste Seite", "Longer side"), &labels, sel, SEG_B);
                if z.own {
                    let f = rect(l - 86.0, cy - 16.0, 76.0, 32.0);
                    g.fill_round(f, 7.0, hexa(0, 0.45));
                    g.stroke_round(f, 7.0, T2, 1.0);
                    reg.push((f, hit(FIELD)));
                    z.edge.draw(g, rect(f.left + 10.0, f.top, 56.0, 32.0), true, "", T1, T3);
                }
                let labels: Vec<String> = LIMITS.iter().map(|k| match *k { 0 => tx("Egal", "Any").to_string(), k if k < 1000 => format!("{k} KB"), k => format!("{} MB", k / 1000) }).collect();
                line(g, reg, tx("Höchstens", "At most"), &labels, LIMITS.iter().position(|k| *k == self.s.rs_kb).unwrap_or(0), SEG_C);
                let labels = [tx("Wie Original", "As original").to_string(), "JPEG".into(), "PNG".into()];
                line(g, reg, tx("Format", "Format"), &labels, self.s.rs_format as usize, SEG_D);
                let labels = [tx("Behalten", "Keep").to_string(), tx("Entfernen", "Remove").to_string()];
                line(g, reg, tx("Aufnahmedaten und Ort", "Photo data and place"), &labels, !self.s.rs_meta as usize, SEG_E);
                let y = r.bottom - 56.0;
                let l = button(g, reg, hv, right, y, tx("Speichern", "Save"), OK, true, self.s.rs_edge >= 16);
                let l = button(g, reg, hv, l - 10.0, y, tx("Abbrechen", "Cancel"), CANCEL, false, true);
                let want = self.shrink_wanted();
                let text = match (z.which, z.tried.as_ref().filter(|t| t.0 == want)) {
                    _ if want.edge < 16 => tx("Mindestens 16 Pixel", "At least 16 pixels").into(),
                    (0, Some((_, Some((w, h, b))))) if !z.trying => format!("{} {w} × {h}, {} {}", tx("wird", "becomes"), tx("etwa", "about"), util::fmt_bytes(*b)),
                    (0, Some((_, None))) if !z.trying => tx("Dieses Bild lässt sich so nicht speichern", "This picture cannot be saved that way").into(),
                    (0, _) => "…".into(),
                    _ => format!("{} „{}“", tx("Kopien im Ordner", "Copies in the folder"), tx("Verkleinert", "Resized")),
                };
                g.text(&text, Font::Small, rect(x, y, l - x - 10.0, 36.0), T2, Align::Left);
            }
            Sheet::Clip => {
                let r = self.bubble(g, reg, w, h, 470.0, 196.0);
                let (x, cw, right) = (r.left + 18.0, gfx::rw(&r) - 36.0, r.right - 18.0);
                g.text(tx("Ausschnitt speichern", "Save this piece"), Font::UiSemi, rect(x, r.top + 14.0, cw, 26.0), T1, Align::Left);
                let (a, b) = self.clip_range().unwrap_or_default();
                let line = format!("{} {} {} · {} s", fine_time(a), tx("bis", "to"), fine_time(b), util::dec(b - a, 1));
                g.text(&line, Font::Small, rect(x, r.top + 14.0, cw, 26.0), T2, Align::Right);
                let film = self.play.has_video;
                let gif = film && self.s.clip_gif;
                g.text(tx("Als", "As"), Font::Ui, rect(x, r.top + 54.0, 120.0, 24.0), T1, Align::Left);
                if film {
                    segments(g, reg, hv, Side::Right(right), cw - 90.0, r.top + 66.0, &[tx("Video, verlustfrei", "Film, lossless").to_string(), "GIF".into()], gif as usize, SEG_A, true);
                } else {
                    segments(g, reg, hv, Side::Right(right), cw - 90.0, r.top + 66.0, &[tx("Ton, verlustfrei", "Sound, lossless").to_string()], 0, SEG_A, true);
                }
                g.text(tx("GIF-Breite", "GIF width"), Font::Ui, rect(x, r.top + 98.0, 120.0, 24.0), T1.with_a(if gif { 1.0 } else { 0.4 }), Align::Left);
                let labels: Vec<String> = CLIP_W.iter().map(u16::to_string).collect();
                segments(g, reg, hv, Side::Right(right), cw - 90.0, r.top + 110.0, &labels, CLIP_W.iter().position(|v| *v == self.s.clip_w).unwrap_or(1), SEG_B, gif);
                let y = r.bottom - 50.0;
                let long = gif && b - a > crate::clip::GIF_MAX;
                let l = button(g, reg, hv, right, y, tx("Speichern …", "Save …"), OK, true, b > a && !long);
                let note = if long {
                    tx("Ein GIF geht bis 60 Sekunden", "A GIF can last up to 60 seconds")
                } else if film && !gif {
                    // (what Windows can write ends where it should, other formats at a key frame too)
                    if self.clip_ext() == "mp4" { tx("Beginnt am Schlüsselbild davor", "Begins at the key frame before") } else { tx("Beginnt und endet an Schlüsselbildern", "Begins and ends at key frames") }
                } else {
                    ""
                };
                g.text(note, Font::Small, rect(x, y, l - x - 8.0, 36.0), T3, Align::Left);
            }
            Sheet::Sound => {
                // a low window: shorter sliders
                let less = (290.0 + 52.0 - h).clamp(0.0, 60.0);
                let less = less.max((290.0 + 146.0 - h).clamp(0.0, 40.0));
                let r = self.bubble(g, reg, w, h, 520.0, 290.0 - less);
                let (x, cw) = (r.left + 18.0, gfx::rw(&r) - 36.0);
                g.text(tx("Klang", "Sound"), Font::UiSemi, rect(x, r.top + 14.0, 200.0, 26.0), T1, Align::Left);
                let t = tx("Zurücksetzen", "Reset");
                let tr = rect(r.right - 18.0 - g.measure(t, Font::Small) - 2.0, r.top + 14.0, g.measure(t, Font::Small) + 2.0, 26.0);
                g.text(t, Font::Small, tr, if hv == hit(RESET) { T1 } else { T3 }, Align::Left);
                reg.push((tr, hit(RESET)));
                let labels: Vec<String> = sound::PRESETS.iter().map(|p| tx(p.0, p.1).to_string()).collect();
                segments(g, reg, hv, Side::Left(x), cw, r.top + 66.0, &labels, self.s.eq as usize, SEG_A, true);
                let on = self.s.eq > 0;
                let gains = sound::gains(self.s.eq, &self.s.eq_bands).unwrap_or_default();
                let step = cw / sound::BANDS.len() as f32;
                let (top, bot) = (r.top + 122.0, r.top + 250.0 - less);
                self.ui.bands = rect(x, top, cw, bot - top);
                for (i, (f, v)) in sound::BANDS.iter().zip(gains).enumerate() {
                    let cx = x + (i as f32 + 0.5) * step;
                    let y = band_y(top, bot, v);
                    let mid = band_y(top, bot, 0);
                    let a = if on { 1.0 } else { 0.5 };
                    let label = if v > 0 { format!("+{v}") } else { format!("{v}").replace('-', "−") };
                    g.text(&label, Font::Small, rect(cx - step / 2.0, top - 26.0, step, 18.0), T2.with_a(a), Align::Center);
                    g.fill_round(rect(cx - 2.0, top, 4.0, bot - top), 2.0, hexa(0xFFFFFF, 0.14));
                    g.fill(rect(cx - 2.0, y.min(mid), 4.0, (y - mid).abs()), ACCENT.with_a(a));
                    let hot = hv == hit(BANDS + i as u16) || self.ui.drag == Drag::Band(i);
                    g.circle(cx, y, if hot { 8.5 } else { 7.5 }, hex(0xFFFFFF).with_a(a));
                    let name = if *f >= 1000 { format!("{}k", f / 1000) } else { f.to_string() };
                    g.text(&name, Font::Small, rect(cx - step / 2.0, bot + 8.0, step, 18.0), T3, Align::Center);
                    reg.push((rect(cx - step / 2.0, top - 10.0, step, bot - top + 20.0), hit(BANDS + i as u16)));
                }
            }
        }
        self.ui.sheet = Some(s);
        self.try_shrink();
    }

    pub fn open_sheet(&mut self, s: Sheet) {
        self.ui.menu = None;
        self.ui.confirm = None;
        // the panels over the player's bar stand at the button they belong to
        let at = match s {
            Sheet::Sound => Some(Hit::AudioTrack),
            Sheet::Clip => Some(Hit::Clip),
            _ => None,
        };
        let button = self.ui.regions.iter().find(|r| Some(r.1) == at).map(|r| (r.0.left + r.0.right) / 2.0);
        self.ui.sheet_x = button.unwrap_or(self.size().0 / 2.0);
        self.ui.sheet = Some(s);
        self.redraw();
    }

    pub fn close_sheet(&mut self) {
        if let Some(Sheet::Sound) = self.ui.sheet.take() {
            self.s.save();
        }
        self.redraw();
    }

    /// Whether the mouse went down on something of the sheet that is dragged or typed in.
    pub fn sheet_down(&mut self, n: u16, x: f32, y: f32) {
        if n == FIELD {
            if let Some(field) = self.sheet_field() {
                field.mouse(x, unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0);
                self.ui.drag = Drag::Field;
            }
        } else if (BANDS..BANDS + 10).contains(&n) {
            let i = (n - BANDS) as usize;
            self.ui.drag = Drag::Band(i);
            self.drag_band(i, y);
        }
    }

    pub fn drag_band(&mut self, i: usize, y: f32) {
        let r = self.ui.bands;
        let v = 12.0 - (y - r.top) / gfx::rh(&r).max(1.0) * 24.0;
        self.set_band(i, v.round().clamp(-12.0, 12.0) as i8);
    }

    fn sheet_field(&mut self) -> Option<&mut Field> {
        match &mut self.ui.sheet {
            Some(Sheet::Rename { field, .. }) => Some(field),
            Some(Sheet::Resize(z)) if z.own => Some(&mut z.edge),
            _ => None,
        }
    }

    pub fn drag_field(&mut self, x: f32) {
        if self.ui.sheet.is_none() {
            if let Some(gr) = &mut self.grid {
                gr.find.mouse(x, true);
            }
        }
        if let Some(field) = self.sheet_field() {
            field.mouse(x, true);
        }
        self.redraw();
    }

    pub fn sheet_click(&mut self, n: u16) {
        let Some(mut s) = self.ui.sheet.take() else { return };
        // (kept open unless the click ends it)
        let mut stay = true;
        match &mut s {
            Sheet::Rename { path, field, ext, wrong } => match n {
                OK => {
                    let name = format!("{}{ext}", field.string());
                    // (only an extension is no name)
                    let stem = field.string();
                    if let Some(e) = filing::bad_name(if stem.trim().is_empty() { "" } else { &name }) {
                        *wrong = Some(e.into());
                    } else {
                        stay = false;
                        self.rename_to(path, &name);
                    }
                }
                CANCEL => stay = false,
                _ => {}
            },
            Sheet::Folder { files, copy, .. } => match n {
                CANCEL => stay = false,
                SEG_A => *copy = false,
                17 => *copy = true,
                OTHER => {
                    // (gone while the dialog of Windows is open: it takes the keys)
                    if let Some(d) = win::open_dialog(self.hwnd, true) {
                        stay = false;
                        self.file_into(std::mem::take(files), *copy, d);
                    }
                }
                n if (ROWS..ROWS + 9).contains(&n) => {
                    if let Some(d) = self.s.folders.get((n - ROWS) as usize).map(PathBuf::from) {
                        stay = false;
                        self.file_into(std::mem::take(files), *copy, d);
                    }
                }
                _ => {}
            },
            Sheet::Finish { bad_to, good, good_to, counts, gone } => match n {
                CANCEL => stay = false,
                DISCARD => {
                    stay = false;
                    self.drop_marks();
                }
                SEG_A => *bad_to = None,
                17 => {
                    if let Some(d) = win::open_dialog(self.hwnd, true) {
                        *bad_to = Some(d);
                    }
                }
                SEG_B => *good = 0,
                33 | 34 => {
                    if let Some(d) = win::open_dialog(self.hwnd, true) {
                        *good_to = Some(d);
                        *good = (n - SEG_B) as u8;
                    }
                }
                // (another window sorts as well, or a file is another one now: nothing is done that
                // was not shown)
                OK if self.counts_now() != *counts => {
                    (*counts, *gone) = (self.cull_counts(), self.bad_without_bin());
                    self.osd(tx("Die Markierungen haben sich geändert, bitte noch einmal prüfen", "The marks have changed, please check again"), '\u{E783}');
                }
                OK => {
                    stay = false;
                    self.finish_cull(bad_to.clone(), *good, good_to.clone());
                }
                _ => {}
            },
            Sheet::Resize(z) => match n {
                CANCEL => stay = false,
                OK if self.s.rs_edge < 16 => {}
                OK => {
                    stay = false;
                    self.s.save();
                    let files = match z.which {
                        0 => vec![z.path.clone()],
                        1 => std::mem::take(&mut z.kept),
                        _ => std::mem::take(&mut z.all),
                    };
                    self.start_shrink(files);
                }
                n if (SEG_A..SEG_A + 3).contains(&n) => {
                    // (without files kept, the second one is "all")
                    z.which = (n - SEG_A) as u8 + (n > SEG_A && z.kept.is_empty()) as u8;
                }
                n if (SEG_B..SEG_B + 4).contains(&n) => {
                    z.own = false;
                    self.s.rs_edge = EDGES[(n - SEG_B) as usize];
                }
                36 => {
                    if !z.own {
                        z.own = true;
                        z.edge = Field::new(&self.s.rs_edge.to_string());
                    }
                }
                n if (SEG_C..SEG_C + 5).contains(&n) => self.s.rs_kb = LIMITS[(n - SEG_C) as usize],
                n if (SEG_D..SEG_D + 3).contains(&n) => self.s.rs_format = (n - SEG_D) as u8,
                SEG_E => self.s.rs_meta = true,
                57 => self.s.rs_meta = false,
                _ => {}
            },
            Sheet::Clip => match n {
                OK => {
                    stay = false;
                    self.s.save();
                    self.save_clip();
                }
                SEG_A => self.s.clip_gif = false,
                17 => self.s.clip_gif = true,
                n if (SEG_B..SEG_B + 3).contains(&n) => self.s.clip_w = CLIP_W[(n - SEG_B) as usize],
                _ => {}
            },
            Sheet::Sound => match n {
                RESET => self.reset_eq(),
                n if (SEG_A..SEG_A + sound::PRESETS.len() as u16).contains(&n) => self.set_eq((n - SEG_A) as u8),
                // (a slider: it was dragged; written once let go)
                _ => self.s.save(),
            },
        }
        if stay {
            self.ui.sheet = Some(s);
        }
        self.redraw();
    }

    /// Keys while a sheet is open: all of them are its own.
    pub fn sheet_key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) {
        if k == VK_ESCAPE {
            return self.close_sheet();
        }
        // a held key must not answer what it just opened
        if k == VK_RETURN && self.key_repeat {
            return;
        }
        let Some(s) = &mut self.ui.sheet else { return };
        match s {
            Sheet::Rename { field, wrong, .. } => {
                if k == VK_RETURN {
                    return self.sheet_click(OK);
                }
                let did = field.key(k, ctrl, shift);
                if !matches!(did, Did::Moved | Did::Nothing | Did::Copy(_)) {
                    *wrong = None;
                }
                match did {
                    Did::Copy(t) | Did::Cut(t) => _ = self.clip_text(&t),
                    Did::Paste => {
                        if let (Some(t), Some(Sheet::Rename { field, .. })) = (win::clipboard_text(self.hwnd), &mut self.ui.sheet) {
                            field.insert(&t, 250);
                        }
                    }
                    _ => {}
                }
            }
            Sheet::Folder { copy, sel, .. } => {
                let n = self.s.folders.len();
                match k {
                    VK_TAB | VK_LEFT | VK_RIGHT => *copy = !*copy,
                    VK_DOWN => *sel = (*sel + 1).min(n.saturating_sub(1)),
                    VK_UP => *sel = sel.saturating_sub(1),
                    VK_RETURN => {
                        let i = *sel as u16;
                        return self.sheet_click(if n == 0 { OTHER } else { ROWS + i });
                    }
                    _ => {
                        let d = match k.0 {
                            0x31..=0x39 => k.0 - 0x31,
                            0x61..=0x69 => k.0 - 0x61,
                            _ => return,
                        };
                        return self.sheet_click(ROWS + d);
                    }
                }
            }
            Sheet::Resize(z) if k != VK_RETURN => {
                if z.own {
                    match z.edge.key(k, ctrl, shift) {
                        Did::Copy(t) | Did::Cut(t) => _ = self.clip_text(&t),
                        Did::Paste => {
                            if let Some(t) = win::clipboard_text(self.hwnd) {
                                self.sheet_text(&t);
                            }
                        }
                        _ => {}
                    }
                    self.edge_typed();
                }
            }
            Sheet::Finish { .. } | Sheet::Resize(_) | Sheet::Clip => {
                if k == VK_RETURN {
                    return self.sheet_click(OK);
                }
            }
            Sheet::Sound => match k {
                VK_E | VK_RETURN => return self.close_sheet(),
                VK_LEFT => return self.set_eq(self.s.eq.saturating_sub(1)),
                VK_RIGHT => return self.set_eq(self.s.eq + 1),
                // the sound is heard meanwhile: play and pause stay at hand
                VK_SPACE => self.toggle_pause(),
                _ => {}
            },
        }
        self.redraw();
    }

    /// A character typed while a sheet is open.
    pub fn sheet_char(&mut self, c: char) {
        if let Some(Sheet::Rename { field, wrong, ext, .. }) = &mut self.ui.sheet {
            field.insert(c.encode_utf8(&mut [0; 4]), 250);
            *wrong = filing::bad_name(&format!("{}{ext}", field.string())).filter(|_| !field.text.is_empty()).map(String::from);
            self.redraw();
        } else {
            self.sheet_text(c.encode_utf8(&mut [0; 4]));
        }
    }

    /// Digits for the own length.
    fn sheet_text(&mut self, t: &str) {
        if let Some(Sheet::Resize(z)) = &mut self.ui.sheet
            && z.own
        {
            let digits: String = t.chars().filter(char::is_ascii_digit).collect();
            if !digits.is_empty() {
                z.edge.insert(&digits, 5);
                self.edge_typed();
                self.redraw();
            }
        }
    }

    fn edge_typed(&mut self) {
        if let Some(Sheet::Resize(z)) = &self.ui.sheet {
            // (0, or nothing: "Save" waits)
            self.s.rs_edge = z.edge.string().parse().unwrap_or(0);
        }
    }

    pub fn sheet_tip(&self, n: u16) -> Option<(String, String, String)> {
        let t = |s: &str, k: &str| Some((s.to_string(), String::new(), k.to_string()));
        match (&self.ui.sheet, n) {
            (Some(Sheet::Folder { copy, .. }), n) if (ROWS..ROWS + 9).contains(&n) => {
                let f = self.s.folders.get((n - ROWS) as usize)?;
                Some((if *copy { tx("Hierhin kopieren", "Copy here") } else { tx("Hierhin verschieben", "Move here") }.to_string(), f.clone(), (n - ROWS + 1).to_string()))
            }
            (Some(Sheet::Finish { bad_to: Some(d), .. }), 17) => t(&d.to_string_lossy(), ""),
            (Some(Sheet::Finish { good, good_to: Some(d), .. }), 33 | 34) if *good as u16 == n - SEG_B => t(&d.to_string_lossy(), ""),
            _ => None,
        }
    }

    // ------------------------------------------------------------ what they do

    /// The file the actions are about: the tile chosen, else the file shown.
    pub fn target(&self) -> Option<PathBuf> {
        if self.grid.is_some() {
            return self.grid_target();
        }
        self.cur.as_ref().filter(|c| c.url.is_none() && self.mode != Mode::Start).map(|c| c.path.clone())
    }

    pub fn ask_rename(&mut self) {
        let Some(p) = self.target() else { return };
        if !self.may_file(&p, tx("Dateien in einem Archiv lassen sich nicht umbenennen", "Files inside an archive cannot be renamed")) {
            return;
        }
        let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        let stem = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        self.open_sheet(Sheet::Rename { path: p, field: Field::new(&stem), ext, wrong: None });
    }

    pub fn ask_folder(&mut self) {
        let Some(p) = self.target() else { return };
        // (a copy of a file in an archive is what one wants of it)
        if self.in_archive(&p) || self.may_file(&p, "") {
            let copy = self.in_archive(&p);
            self.open_sheet(Sheet::Folder { files: vec![p], copy, sel: 0 });
        }
    }

    pub fn ask_resize(&mut self) {
        let Some(p) = self.target() else { return };
        let pic = |e: &crate::media::Entry| e.kind == crate::media::Kind::Image && !matches!(util::ext_lower(&e.path).as_str(), "svg" | "svgz");
        let known = self.list.iter().find(|e| e.path == p);
        if !known.map_or(self.mode == Mode::Picture, pic) {
            self.osd(tx("Das geht nur mit Bildern", "This works with pictures only"), '\u{E783}');
            return;
        }
        let bytes = known.map(|e| e.size).filter(|s| *s > 0).unwrap_or_else(|| self.cur.as_ref().map_or(0, |c| c.size));
        let turned = self.grid.is_none() && self.rot % 2 == 1;
        let dims = self.pics.iter().find(|x| x.path == p && x.full_w > 0).map(|x| if turned { (x.full_h, x.full_w) } else { (x.full_w, x.full_h) });
        let all: Vec<PathBuf> = self.list.iter().filter(|e| pic(e)).map(|e| e.path.clone()).collect();
        let kept = all.iter().filter(|p| self.mark_of(p) == Some(true)).cloned().collect();
        if self.s.rs_edge < 16 {
            self.s.rs_edge = 1920;
        }
        let own = !EDGES.contains(&self.s.rs_edge);
        let edge = Field::new(&self.s.rs_edge.to_string());
        self.open_sheet(Sheet::Resize(Box::new(Resize { path: p, dims, bytes, which: 0, kept, all, own, edge, tried: None, trying: false })));
    }

    fn shrink_wanted(&self) -> Shrink {
        Shrink { edge: self.s.rs_edge, kb: self.s.rs_kb, format: self.s.rs_format, meta: self.s.rs_meta, color: self.s.color_manage }
    }

    /// How the view shows this file: turned and mirrored.
    fn turn_of(&self, p: &Path) -> (u8, bool) {
        if self.grid.is_none() && self.cur.as_ref().is_some_and(|c| c.path == p) { (self.rot, self.flip) } else { (0, false) }
    }

    /// The size the copy will have is found by making it, on a worker, one at a time.
    fn try_shrink(&mut self) {
        let want = self.shrink_wanted();
        let Some(Sheet::Resize(z)) = &self.ui.sheet else { return };
        if z.trying || z.which != 0 || want.edge < 16 || z.tried.as_ref().is_some_and(|t| t.0 == want) {
            return;
        }
        let path = z.path.clone();
        let (rot, flip) = self.turn_of(&path);
        if let Some(Sheet::Resize(z)) = &mut self.ui.sheet {
            z.trying = true;
        }
        // (opened anew, the try before may still be at it)
        static NTH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let nth = NTH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let to = util::cache_dir().join(format!("probe-{}-{nth}.{}", std::process::id(), edit::shrink_ext(&path, want.format)));
        self.read_in_background(&path, move |p| {
            co_init();
            let r = edit::shrink(p, &to, rot, flip, want).ok();
            let _ = std::fs::remove_file(&to);
            Read::Tried(want, r)
        });
    }

    pub fn shrink_tried(&mut self, path: &Path, want: Shrink, r: Option<(u32, u32, u64)>) {
        if let Some(Sheet::Resize(z)) = &mut self.ui.sheet
            && z.path == path
        {
            z.trying = false;
            z.tried = Some((want, r));
            self.redraw();
        }
    }

    /// Copies into the folder "Resized" beside the pictures, several at a time.
    fn start_shrink(&mut self, files: Vec<PathBuf>) {
        let Some(first) = files.first() else { return };
        if self.working > 0 {
            self.osd(tx("Es wird noch gespeichert, gleich noch einmal versuchen", "Still saving, try again in a moment"), '\u{E783}');
            return;
        }
        if files.iter().any(|f| self.still_saving(f)) {
            return;
        }
        // (of files in an archive beside the archive)
        let home = match &self.archive {
            Some((arc, d)) if first.starts_with(d) => arc.clone(),
            _ => first.clone(),
        };
        let dir = home.with_file_name(tx("Verkleinert", "Resized"));
        let want = self.shrink_wanted();
        let turns: Vec<(u8, bool)> = files.iter().map(|f| self.turn_of(f)).collect();
        self.working += 1;
        if files.len() > 1 {
            self.osd_text(format!("{} {}", files.len(), tx("Bilder werden verkleinert …", "pictures are being resized …")), '\u{E740}');
        }
        self.read_in_background(&home, move |_| {
            use std::sync::Mutex;
            use std::sync::atomic::{AtomicUsize, Ordering};
            if let Err(e) = std::fs::create_dir_all(&dir) {
                return Read::Shrunk(dir, Vec::new(), vec![(files[0].clone(), e.to_string())]);
            }
            let names = edit::shrink_names(&files, &dir, want.format);
            let next = AtomicUsize::new(0);
            let (good, bad) = (Mutex::new(Vec::new()), Mutex::new(Vec::new()));
            // (each holds a whole picture in memory: not one for every core)
            let n = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 4).min(files.len());
            std::thread::scope(|s| {
                for _ in 0..n {
                    s.spawn(|| {
                        co_init();
                        while let Some(i) = Some(next.fetch_add(1, Ordering::Relaxed)).filter(|i| *i < files.len()) {
                            util::going();
                            if util::STOP.load(Ordering::Relaxed) {
                                break;
                            }
                            match edit::shrink_new(&files[i], &names[i], turns[i].0, turns[i].1, want) {
                                Ok(r) => good.lock().unwrap().push(r),
                                Err(e) => bad.lock().unwrap().push((files[i].clone(), e)),
                            }
                        }
                    });
                }
            });
            let (good, bad) = (good.into_inner().unwrap_or_default(), bad.into_inner().unwrap_or_default());
            if good.is_empty() {
                // (made for nothing; one with something in it stays)
                let _ = std::fs::remove_dir(&dir);
            }
            Read::Shrunk(dir, good, bad)
        });
    }

    pub fn shrunk(&mut self, dir: &Path, good: &[(PathBuf, (u32, u32, u64))], bad: &[(PathBuf, String)]) {
        self.working = self.working.saturating_sub(1);
        if let Some((p, e)) = bad.first() {
            let more = if bad.len() > 1 { format!(" ({} {})", tx("und weitere:", "and more:"), bad.len() - 1) } else { String::new() };
            return self.osd_text(format!("{}: {e}{more}", util::file_name(p)), '\u{E783}');
        }
        let place = util::file_name(dir);
        let text = match good {
            [(p, (w, h, b))] => format!("{place}\\{} · {w} × {h} · {}", util::file_name(p), util::fmt_bytes(*b)),
            _ => format!("{} {} „{place}“ · {}", good.len(), tx("Bilder in", "pictures in"), util::fmt_bytes(good.iter().map(|g| g.1.2).sum())),
        };
        self.osd_text(text, '\u{E74E}');
    }

    /// Ctrl+P on a picture or a PDF: the dialog of Windows, then a worker prints.
    pub fn print(&mut self) {
        if self.grid.is_some() {
            return;
        }
        let Some(c) = self.cur.clone().filter(|c| c.url.is_none()) else { return };
        let (what, pages) = match (self.mode, &self.doc) {
            (Mode::Picture, _) => (crate::print::What::Picture { path: c.path.clone(), rot: self.rot, flip: self.flip, color: self.s.color_manage }, 1),
            (Mode::Doc, Some(Doc::Pdf(v))) if v.pdf.pages > 0 => (crate::print::What::Pdf(c.path.clone()), v.pdf.pages),
            _ => {
                self.osd(tx("Drucken geht mit Bildern und PDFs", "Printing works with pictures and PDFs"), '\u{E783}');
                return;
            }
        };
        if self.still_saving(&c.path) || settings_test() {
            return;
        }
        let Some(to) = crate::print::ask(self.hwnd, pages) else { return };
        self.working += 1;
        self.osd(tx("Wird gedruckt …", "Printing …"), '\u{E749}');
        self.read_in_background(&c.path, move |_| Read::Printed(crate::print::run(what, to)));
    }

    pub fn ask_finish(&mut self) {
        let counts = self.counts_now();
        self.open_sheet(Sheet::Finish { bad_to: None, good: 0, good_to: None, counts, gone: self.bad_without_bin() });
    }

    /// With what other windows marked meanwhile.
    fn counts_now(&mut self) -> (usize, usize, usize) {
        self.save_marks();
        self.check_marks();
        self.cull_counts()
    }

    fn rename_to(&mut self, path: &Path, name: &str) {
        let to = path.with_file_name(name);
        if to == path {
            return;
        }
        self.start_filing(vec![Job { what: What::Rename(to), files: vec![path.to_path_buf()] }], false);
    }

    fn file_into(&mut self, files: Vec<PathBuf>, copy: bool, dir: PathBuf) {
        self.note_folder(&dir);
        if !copy && files.iter().any(|f| self.in_archive(f)) {
            self.osd(tx("Aus einem Archiv geht nur Kopieren", "From an archive only copying is possible"), '\u{E783}');
            return;
        }
        self.start_filing(vec![Job { what: if copy { What::Copy(dir) } else { What::Move(dir) }, files }], false);
    }

    /// The folder used last comes first.
    pub fn note_folder(&mut self, dir: &Path) {
        // (a name that is no proper text could not be written down)
        let Some(d) = dir.to_str().map(String::from) else { return };
        self.s.folders.retain(|f| !f.eq_ignore_ascii_case(&d));
        self.s.folders.insert(0, d);
        self.s.folders.truncate(9);
        self.s.save();
    }
}

/// "0:06,2"
fn fine_time(t: f64) -> String {
    let t = (t.max(0.0) * 10.0).round() / 10.0;
    let part = util::dec(t.fract(), 1);
    format!("{}{}", util::fmt_time(t), &part[1..])
}

fn co_init() {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
}

/// (a test run opens no dialog)
fn settings_test() -> bool {
    crate::settings::test_run()
}

fn band_y(top: f32, bot: f32, v: i8) -> f32 {
    top + (12.0 - v as f32) / 24.0 * (bot - top)
}

/// Long names keep their beginning.
fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n - 1).collect::<String>()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_stay_within_their_room() {
        let sum = |v: &[f32]| v.iter().sum::<f32>() + 6.0;
        let t = [40.0, 60.0, 50.0];
        assert_eq!(seg_widths(&t, 900.0), [64.0, 84.0, 74.0]);
        // closer together, then shorter than their words, never outside
        for room in [200.0, 180.0, 120.0, 60.0] {
            assert!(sum(&seg_widths(&t, room)) <= room + 0.01, "{room}");
        }
        assert!(seg_widths(&t, 186.0).iter().zip(t).all(|(w, t)| *w >= t + 6.0));
    }
}
