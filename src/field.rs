//! A line of text to type in: caret, marking, clipboard, and where the mouse lands in it.

use windows::Win32::UI::Input::KeyboardAndMouse::*;

use crate::gfx::{self, Align, Color, Font, Gfx, Rect, hexa, rect};

#[derive(Default, Clone)]
pub struct Field {
    pub text: Vec<char>,
    pub caret: usize,
    /// the other end of the marked stretch (the caret itself: nothing is marked)
    pub anchor: usize,
    /// how far the text is moved to the left (longer than the field)
    scroll: f32,
    pub rect: Rect,
    /// where each character begins, as last drawn (one more for the end)
    xs: Vec<f32>,
}

/// What a key did to the field.
#[derive(PartialEq, Debug)]
pub enum Did {
    /// not a key of the field
    Nothing,
    /// the caret or the marking
    Moved,
    Changed,
    /// this goes to the clipboard
    Copy(String),
    /// cut: to the clipboard, and gone from the text
    Cut(String),
    /// the clipboard's text is wanted (then `insert`)
    Paste,
}

impl Field {
    /// The text with everything marked.
    pub fn new(s: &str) -> Field {
        let text: Vec<char> = s.chars().collect();
        Field { caret: text.len(), text, ..Default::default() }
    }

    pub fn string(&self) -> String {
        self.text.iter().collect()
    }

    pub fn marked(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    fn cut_marked(&mut self) -> bool {
        let (a, b) = self.marked();
        self.text.drain(a..b);
        self.caret = a;
        self.anchor = a;
        a != b
    }

    /// Text typed or pasted, one line of it, at the place of what is marked.
    pub fn insert(&mut self, s: &str, max: usize) {
        self.cut_marked();
        for c in s.chars().filter(|c| !c.is_control()) {
            if self.text.len() >= max {
                break;
            }
            self.text.insert(self.caret, c);
            self.caret += 1;
        }
        self.anchor = self.caret;
    }

    /// The next word's beginning in a direction.
    fn word(&self, back: bool) -> usize {
        let letter = |c: char| c.is_alphanumeric();
        let mut i = self.caret;
        if back {
            while i > 0 && !letter(self.text[i - 1]) {
                i -= 1;
            }
            while i > 0 && letter(self.text[i - 1]) {
                i -= 1;
            }
        } else {
            while i < self.text.len() && letter(self.text[i]) {
                i += 1;
            }
            while i < self.text.len() && !letter(self.text[i]) {
                i += 1;
            }
        }
        i
    }

    pub fn key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> Did {
        let (a, b) = self.marked();
        let to = match k {
            VK_LEFT if ctrl => self.word(true),
            VK_RIGHT if ctrl => self.word(false),
            // from a marking to its end, without a step on
            VK_LEFT if a != b && !shift => a,
            VK_RIGHT if a != b && !shift => b,
            VK_LEFT => self.caret.saturating_sub(1),
            VK_RIGHT => (self.caret + 1).min(self.text.len()),
            VK_HOME => 0,
            VK_END => self.text.len(),
            VK_BACK | VK_DELETE => {
                if a == b {
                    self.anchor = match (k == VK_BACK, ctrl) {
                        (true, true) => self.word(true),
                        (false, true) => self.word(false),
                        (true, false) => self.caret.saturating_sub(1),
                        (false, false) => (self.caret + 1).min(self.text.len()),
                    };
                }
                return if self.cut_marked() { Did::Changed } else { Did::Moved };
            }
            VK_A if ctrl => {
                self.anchor = 0;
                self.caret = self.text.len();
                return Did::Moved;
            }
            VK_C if ctrl => return if a == b { Did::Moved } else { Did::Copy(self.text[a..b].iter().collect()) },
            VK_X if ctrl => {
                let s: String = self.text[a..b].iter().collect();
                return if self.cut_marked() { Did::Cut(s) } else { Did::Moved };
            }
            VK_V if ctrl => return Did::Paste,
            _ => return Did::Nothing,
        };
        self.caret = to;
        if !shift {
            self.anchor = to;
        }
        Did::Moved
    }

    /// The caret goes to the mouse; `more`: the marking is drawn there.
    pub fn mouse(&mut self, x: f32, more: bool) {
        let at = self.xs.windows(2).position(|w| x < (w[0] + w[1]) / 2.0).unwrap_or(self.xs.len().saturating_sub(1));
        self.caret = at.min(self.text.len());
        if !more {
            self.anchor = self.caret;
        }
    }

    /// The text in `r` with its caret and marking; `after` stands dimmed behind it (an extension).
    pub fn draw(&mut self, g: &mut Gfx, r: Rect, focus: bool, after: &str, fg: Color, dim: Color) {
        self.rect = r;
        let font = Font::Ui;
        let mut xs = Vec::with_capacity(self.text.len() + 1);
        let s = self.string();
        // (measured from the start each time: what stands before a letter may move it)
        let mut end = 0;
        xs.push(0.0);
        for c in &self.text {
            end += c.len_utf8();
            // a space at the end has no width of its own there: a mark behind it brings it out
            xs.push(if *c == ' ' { g.measure(&format!("{}.", &s[..end]), font) - g.measure(".", font) } else { g.measure(&s[..end], font) });
        }
        let aw = if after.is_empty() { 0.0 } else { g.measure(after, font) };
        let room = gfx::rw(&r) - aw - 2.0;
        let cx = xs[self.caret.min(self.text.len())];
        let full = *xs.last().unwrap_or(&0.0);
        self.scroll = self.scroll.min((full - room).max(0.0)).min(cx).max(cx - room).max(0.0);
        let x0 = r.left - self.scroll;
        g.push_clip(rect(r.left - 1.0, r.top, room.min(full - self.scroll).max(0.0) + 3.0, gfx::rh(&r)));
        let (a, b) = self.marked();
        let mid = (r.top + r.bottom) / 2.0;
        if focus && a != b {
            g.fill(rect(x0 + xs[a], mid - 10.0, xs[b] - xs[a], 20.0), hexa(0x3A63B8, 0.75));
        }
        g.text(&s, font, rect(x0, r.top, full + 8.0, gfx::rh(&r)), fg, Align::Left);
        if focus && a == b {
            g.fill(rect(x0 + cx, mid - 9.0, 1.2, 18.0), fg);
        }
        g.pop_clip();
        if !after.is_empty() {
            g.text(after, font, rect(r.left + (full - self.scroll).min(room) + 1.0, r.top, aw + 4.0, gfx::rh(&r)), dim, Align::Left);
        }
        self.xs = xs.iter().map(|x| x0 + x).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_takes_the_place_of_what_is_marked() {
        let mut f = Field::new("Abend");
        assert_eq!(f.marked(), (0, 5));
        f.insert("Sée\n", 100);
        assert_eq!(f.string(), "Sée");
        assert_eq!((f.caret, f.anchor), (3, 3));
        assert_eq!(f.key(VK_BACK, false, false), Did::Changed);
        assert_eq!(f.string(), "Sé");
        f.insert("xyz", 4);
        assert_eq!(f.string(), "Séxy");
        assert_eq!(f.key(VK_DELETE, false, false), Did::Moved);
    }

    #[test]
    fn words_and_marking() {
        let mut f = Field::new("ein roter Ball");
        f.key(VK_END, false, false);
        f.key(VK_LEFT, true, false);
        assert_eq!(f.caret, 10);
        f.key(VK_LEFT, true, true);
        assert_eq!(f.marked(), (4, 10));
        assert_eq!(f.key(VK_C, true, false), Did::Copy("roter ".into()));
        assert_eq!(f.key(VK_X, true, false), Did::Cut("roter ".into()));
        assert_eq!(f.string(), "ein Ball");
        f.key(VK_A, true, false);
        // from a marking to its start, no step on
        f.key(VK_LEFT, false, false);
        assert_eq!((f.caret, f.anchor), (0, 0));
        assert_eq!(f.key(VK_F2, false, false), Did::Nothing);
    }

    #[test]
    fn the_mouse_finds_the_nearest_gap() {
        let mut f = Field::new("abc");
        f.xs = vec![0.0, 10.0, 20.0, 30.0];
        f.mouse(4.0, false);
        assert_eq!(f.caret, 0);
        f.mouse(16.0, true);
        assert_eq!(f.marked(), (0, 2));
        f.mouse(500.0, false);
        assert_eq!(f.caret, 3);
    }
}
