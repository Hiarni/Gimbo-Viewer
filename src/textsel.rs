//! Marking and copying text: in text files by the laid-out lines, in PDFs by the words that
//! the text recognition of Windows found on the pages.

use crate::app::{App, Doc, PdfView};
use crate::gfx::{Rect, rect};
use crate::util::tx;

/// A place in the text: line (in a PDF: recognised line over all pages) and char in it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct TPos {
    pub line: usize,
    pub ch: usize,
}

/// One line of a text file as drawn this frame: its index, top and height in the window.
#[derive(Clone, Copy)]
pub struct TRow {
    pub line: usize,
    pub top: f32,
    pub h: f32,
}

pub fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The word around `ch` in `s` (chars), or just that char when it is no word char.
pub fn word_at(s: &str, ch: usize) -> (usize, usize) {
    let v: Vec<char> = s.chars().collect();
    if v.is_empty() {
        return (0, 0);
    }
    let i = ch.min(v.len() - 1);
    if !is_word(v[i]) {
        return (i, i + 1);
    }
    let mut a = i;
    while a > 0 && is_word(v[a - 1]) {
        a -= 1;
    }
    let mut b = i;
    while b < v.len() && is_word(v[b]) {
        b += 1;
    }
    (a, b)
}

/// The chars `a..b` of the lines from `from` to `to` (inclusive), lines joined by CR LF.
/// The marked text; `goes_on(l)` says row `l` continues the row before (no line break between).
pub fn cut_lines<S: AsRef<str>>(lines: &[S], from: TPos, to: TPos, goes_on: impl Fn(usize) -> bool) -> String {
    let mut out = String::new();
    for l in from.line..=to.line.min(lines.len().saturating_sub(1)) {
        let s = lines[l].as_ref();
        let a = if l == from.line { from.ch } else { 0 };
        let b = if l == to.line { to.ch } else { usize::MAX };
        out.extend(s.chars().skip(a).take(b.saturating_sub(a)));
        if l != to.line && !goes_on(l + 1) {
            out.push_str("\r\n");
        }
    }
    out
}

impl App {
    /// The marked part, start before end; None when nothing is marked.
    pub fn sel_range(&self) -> Option<(TPos, TPos)> {
        let (a, b) = self.ui.tsel?;
        if a == b {
            return None;
        }
        Some(if a < b { (a, b) } else { (b, a) })
    }

    /// One line's text by its number (in a PDF: page × PAGE_LINES + line).
    fn line_str(&self, id: usize) -> Option<String> {
        match &self.doc {
            Some(Doc::Text(t)) => t.lines.get(id).cloned(),
            Some(Doc::Pdf(v)) => v.ocr.get(&((id / PAGE_LINES) as u32))?.get(id % PAGE_LINES).map(|l| l.text()),
            _ => None,
        }
    }

    pub fn selected_text(&self) -> Option<String> {
        let (a, b) = self.sel_range()?;
        match &self.doc {
            Some(Doc::Text(t)) => Some(cut_lines(&t.lines, a, b, |l| t.num.get(l) == Some(&0))),
            Some(Doc::Pdf(v)) => {
                let lines: Vec<(usize, String)> = v.ocr_lines().into_iter().filter(|(id, _)| (a.line..=b.line).contains(id)).collect();
                let (first, last) = (lines.first()?, lines.last()?);
                let from = TPos { line: 0, ch: if first.0 == a.line { a.ch } else { 0 } };
                let to = TPos { line: lines.len() - 1, ch: if last.0 == b.line { b.ch } else { usize::MAX } };
                let texts: Vec<&str> = lines.iter().map(|l| l.1.as_str()).collect();
                Some(cut_lines(&texts, from, to, |_| false))
            }
            _ => None,
        }
    }

    /// Copies the marked text; false when nothing is marked.
    pub fn copy_selection(&mut self) -> bool {
        let Some(t) = self.selected_text() else { return false };
        if !self.clip_text(&t) {
            return true;
        }
        let n = t.chars().count();
        self.osd(&format!("{} {}", crate::details::group_digits(n as u64), tx("Zeichen kopiert", "characters copied")), '\u{E8C8}');
        true
    }

    pub fn select_all(&mut self) -> bool {
        let (first, last) = match &self.doc {
            Some(Doc::Text(t)) if !t.lines.is_empty() => (0, t.lines.len() - 1),
            Some(Doc::Pdf(v)) => {
                let ids = v.ocr_lines();
                match (ids.first(), ids.last()) {
                    (Some(a), Some(b)) => (a.0, b.0),
                    _ => return false,
                }
            }
            _ => return false,
        };
        let n = self.line_str(last).map(|s| s.chars().count()).unwrap_or(0);
        self.ui.tsel = Some((TPos { line: first, ch: 0 }, TPos { line: last, ch: n }));
        self.redraw();
        true
    }

    pub fn select_word(&mut self, p: TPos) {
        let Some(s) = self.line_str(p.line) else { return };
        let (a, b) = word_at(&s, p.ch);
        self.ui.tsel = Some((TPos { line: p.line, ch: a }, TPos { line: p.line, ch: b }));
        self.redraw();
    }

    pub fn select_line(&mut self, line: usize) {
        let Some(s) = self.line_str(line) else { return };
        self.ui.tsel = Some((TPos { line, ch: 0 }, TPos { line, ch: s.chars().count() }));
        self.redraw();
    }

    /// The text place under a window point (outside the text: the nearest one).
    pub fn text_pos_at(&self, x: f32, y: f32) -> Option<TPos> {
        match &self.doc {
            Some(Doc::Text(t)) => {
                let rows = &self.ui.trows;
                let first = rows.first()?;
                if y < first.top {
                    return Some(TPos { line: first.line, ch: 0 });
                }
                let r = rows.iter().find(|r| y < r.top + r.h).unwrap_or(rows.last()?);
                let s = t.lines.get(r.line)?;
                let (x0, w, wrap) = self.ui.tlay;
                let g = self.gfx.as_ref()?;
                let fmt = self.ui.tfmt.as_ref()?;
                let sx = if wrap { 0.0 } else { self.doc_hscroll };
                Some(TPos { line: r.line, ch: g.hit_text(s, fmt, w + sx, wrap, x - x0 + sx, (y - r.top).max(0.0)) })
            }
            Some(Doc::Pdf(_)) => self.pdf_pos_at(x, y),
            _ => None,
        }
    }

    /// Whether a press at this point starts marking text instead of moving the page.
    pub fn sel_starts_at(&self, x: f32, y: f32) -> bool {
        match &self.doc {
            Some(Doc::Text(_)) => !self.ui.trows.is_empty() && x >= self.ui.tlay.0 - 8.0,
            Some(Doc::Pdf(_)) => self.pdf_word_at(x, y).is_some(),
            _ => false,
        }
    }
}

/// Lines of a PDF are numbered page × this + line on the page.
pub const PAGE_LINES: usize = 4096;

impl PdfView {
    /// All text found so far, page by page: (line number, text).
    pub fn ocr_lines(&self) -> Vec<(usize, String)> {
        let mut pages: Vec<&u32> = self.ocr.keys().collect();
        pages.sort();
        let mut out = Vec::new();
        for p in pages {
            for (j, l) in self.ocr[p].iter().enumerate().take(PAGE_LINES) {
                out.push((*p as usize * PAGE_LINES + j, l.text()));
            }
        }
        out
    }
}

/// Left, top, right and bottom of a line (parts of the page).
fn line_box(l: &crate::ocr::Line) -> [f32; 4] {
    l.words.iter().fold([f32::MAX, f32::MAX, 0.0, 0.0], |b, w| [b[0].min(w.r[0]), b[1].min(w.r[1]), b[2].max(w.r[0] + w.r[2]), b[3].max(w.r[1] + w.r[3])])
}

/// The line of a page a point means: the one it lies on, the short one it lies right of, else the
/// nearest above or below in the same column (between two lines, in the gap of a paragraph). A
/// page read in columns lists the whole left one first: the order of the lines says nothing about
/// what is near.
fn line_at(lines: &[crate::ocr::Line], fx: f32, fy: f32) -> Option<usize> {
    let b: Vec<[f32; 4]> = lines.iter().map(line_box).collect();
    let across = |b: &[f32; 4]| fx >= b[0] - 0.05 && fx <= b[2] + 0.05;
    let level = |b: &[f32; 4]| fy >= b[1] && fy <= b[3];
    let far = |b: &[f32; 4]| (b[1] - fy).max(fy - b[3]).max(0.0);
    let at = |i: &usize| &b[*i];
    if let Some(i) = (0..b.len()).find(|i| level(at(i)) && across(at(i))) {
        return Some(i);
    }
    let near = (0..b.len()).filter(|i| across(at(i))).min_by(|x, y| far(at(x)).total_cmp(&far(at(y))));
    let column = near.map_or(0.0, |i| b[i][0] - 0.05);
    let beside = (0..b.len()).filter(|i| level(at(i)) && at(i)[2] < fx && at(i)[0] >= column).max_by(|x, y| at(x)[2].total_cmp(&at(y)[2]));
    beside
        .or(near)
        .or_else(|| (0..b.len()).filter(|i| level(at(i))).min_by(|x, y| at(x)[0].total_cmp(&at(y)[0])))
        .or_else(|| (0..b.len()).min_by(|x, y| far(at(x)).total_cmp(&far(at(y)))))
}

/// The boxes (in the window) that mark chars `a..b` of a recognised line on a page drawn at `page`.
pub fn line_boxes(line: &crate::ocr::Line, page: Rect, a: usize, b: usize) -> Vec<Rect> {
    let (pw, ph) = (page.right - page.left, page.bottom - page.top);
    let mut out = Vec::new();
    for (w, (s, e)) in line.words.iter().zip(line.spans()) {
        // the space after a word belongs to it when the mark goes on
        let e2 = if b > e { e + 1 } else { e };
        let (from, to) = (a.max(s), b.min(e2));
        if from >= to || s == e {
            continue;
        }
        let n = (e - s) as f32;
        let x0 = page.left + w.r[0] * pw;
        let ww = w.r[2] * pw;
        let gap = if to > e { ww / n } else { 0.0 };
        let l = x0 + ww * (from - s) as f32 / n;
        let r = x0 + ww * ((to.min(e) - s) as f32 / n) + gap;
        let pad = w.r[3] * ph * 0.15;
        out.push(rect(l, page.top + w.r[1] * ph - pad, (r - l).max(1.0), w.r[3] * ph + 2.0 * pad));
    }
    out
}

impl App {
    /// The page on screen under or nearest to a window point.
    fn pdf_page_at(&self, x: f32, y: f32) -> Option<(u32, Rect)> {
        let _ = x;
        let rs = &self.ui.pdf_rects;
        rs.iter().find(|(_, r)| y >= r.top && y < r.bottom).or_else(|| rs.iter().min_by(|a, b| dist(a.1, y).total_cmp(&dist(b.1, y)))).copied()
    }

    /// The recognised word under a window point: (line number, word).
    pub fn pdf_word_at(&self, x: f32, y: f32) -> Option<(usize, usize)> {
        let Some(Doc::Pdf(v)) = &self.doc else { return None };
        let (p, r) = self.pdf_page_at(x, y)?;
        if x < r.left || x > r.right || y < r.top || y > r.bottom {
            return None;
        }
        let (fx, fy) = ((x - r.left) / (r.right - r.left), (y - r.top) / (r.bottom - r.top));
        for (j, l) in v.ocr.get(&p)?.iter().enumerate() {
            for (k, w) in l.words.iter().enumerate() {
                let pad = w.r[3] * 0.3;
                if fx >= w.r[0] - pad && fx <= w.r[0] + w.r[2] + pad && fy >= w.r[1] - pad && fy <= w.r[1] + w.r[3] + pad {
                    return Some((p as usize * PAGE_LINES + j, k));
                }
            }
        }
        None
    }

    /// The text place nearest a window point in a PDF.
    pub fn pdf_pos_at(&self, x: f32, y: f32) -> Option<TPos> {
        let Some(Doc::Pdf(v)) = &self.doc else { return None };
        let (p, r) = self.pdf_page_at(x, y)?;
        let lines = v.ocr.get(&p)?;
        let (fx, fy) = ((x - r.left) / (r.right - r.left), (y - r.top) / (r.bottom - r.top));
        let j = line_at(lines, fx, fy)?;
        let l = &lines[j];
        let spans = l.spans();
        let mut ch = 0;
        for (w, (s, e)) in l.words.iter().zip(&spans) {
            if fx < w.r[0] {
                break;
            }
            ch = if fx > w.r[0] + w.r[2] { *e } else { s + (((fx - w.r[0]) / w.r[2].max(1e-6)) * (e - s) as f32).round() as usize };
        }
        // a line well further down on the page than the point: its start; past a line: its end
        let [_, t, _, b] = line_box(l);
        if t - fy > b - t {
            ch = 0;
        }
        Some(TPos { line: p as usize * PAGE_LINES + j, ch })
    }
}

fn dist(r: Rect, y: f32) -> f32 {
    if y < r.top {
        r.top - y
    } else if y > r.bottom {
        y - r.bottom
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_and_lines() {
        assert_eq!(word_at("Hallo Welt!", 7), (6, 10));
        assert_eq!(word_at("Hallo Welt!", 10), (10, 11));
        assert_eq!(word_at("äöü_x y", 1), (0, 5));
        assert_eq!(word_at("", 3), (0, 0));
        let lines = ["erste Zeile", "zweite", "dritte Zeile"];
        let p = |line, ch| TPos { line, ch };
        assert_eq!(cut_lines(&lines, p(0, 6), p(2, 6), |_| false), "Zeile\r\nzweite\r\ndritte");
        assert_eq!(cut_lines(&lines, p(1, 1), p(1, 4), |_| false), "wei");
        assert_eq!(cut_lines(&lines, p(2, 7), p(2, 99), |_| false), "Zeile");
    }

    #[test]
    fn a_point_means_the_line_near_it() {
        use crate::ocr::{Line, Word};
        let l = |x: f32, y: f32, w: f32| Line { words: vec![Word { text: "x".into(), r: [x, y, w, 0.02] }] };
        // two columns, read one after the other; the second line of the left one is short
        let page = [l(0.1, 0.1, 0.35), l(0.1, 0.14, 0.1), l(0.1, 0.18, 0.35), l(0.55, 0.1, 0.35), l(0.55, 0.14, 0.35), l(0.55, 0.18, 0.35)];
        assert_eq!(line_at(&page, 0.3, 0.11), Some(0));
        // between two lines: the nearer one of this column, not the last one read above it
        assert_eq!(line_at(&page, 0.3, 0.123), Some(0));
        assert_eq!(line_at(&page, 0.15, 0.137), Some(1));
        assert_eq!(line_at(&page, 0.7, 0.137), Some(4));
        // right of the short line: that line
        assert_eq!(line_at(&page, 0.4, 0.15), Some(1));
        // the margins, above and below
        assert_eq!(line_at(&page, 0.02, 0.15), Some(1));
        assert_eq!(line_at(&page, 0.99, 0.15), Some(4));
        assert_eq!(line_at(&page, 0.7, 0.9), Some(5));
        assert_eq!(line_at(&page, 0.7, 0.01), Some(3));
        assert_eq!(line_at(&[], 0.5, 0.5), None);
    }

    #[test]
    fn marks_cover_the_words() {
        use crate::ocr::{Line, Word};
        let w = |t: &str, x: f32| Word { text: t.into(), r: [x, 0.1, 0.2, 0.05] };
        let l = Line { words: vec![w("Miete", 0.1), w("820", 0.4)] };
        let page = rect(0.0, 0.0, 1000.0, 1000.0);
        // "ete" of the first word only
        let b = line_boxes(&l, page, 2, 5);
        assert_eq!(b.len(), 1);
        assert!((b[0].left - 180.0).abs() < 0.5 && (b[0].right - 300.0).abs() < 0.5, "{:?}", b[0]);
        // over the space into the second word
        assert_eq!(line_boxes(&l, page, 0, 8).len(), 2);
        assert!(line_boxes(&l, page, 5, 5).is_empty());
    }
}
