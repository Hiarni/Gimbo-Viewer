//! Sorting out: files are marked to keep or to go, and only at the end something is done with
//! them. Also what the window does once files were moved, renamed or deleted, and Ctrl+Z.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use crate::app::*;
use crate::filing::{self, Done, Job, Undo, What};
use crate::gfx::{self, Align, Font, Gfx, Rect, hex, hexa, rect};
use crate::sheet::badge;
use crate::ui::*;
use crate::util::{self, tx};
use crate::{media, settings, win};

type Reg = Vec<(Rect, Hit)>;

/// The marks outlive the window: sorting 500 photos takes more than one evening.
fn marks_path() -> PathBuf {
    util::config_dir().join("sorting.txt")
}

/// Keep or not, and which file was meant: a camera calls its pictures IMG_0001 again on the next
/// card, and those have nobody's mark.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mark {
    pub keep: bool,
    size: u64,
    mtime: u64,
}

impl Mark {
    fn of(keep: bool, e: &media::Entry) -> Mark {
        Mark { keep, size: e.size, mtime: e.mtime }
    }

    /// (a FAT drive counts in steps of two seconds, and by the clock on the wall)
    fn fits(&self, e: &media::Entry) -> bool {
        const S: u64 = 10_000_000;
        let d = self.mtime.abs_diff(e.mtime);
        self.size == e.size && (d <= 2 * S || d.abs_diff(3600 * S) <= 2 * S)
    }
}

pub type Marks = BTreeMap<PathBuf, Mark>;

/// "+size time path", or with a minus.
fn parse_marks(text: &str) -> Marks {
    text.lines()
        .filter_map(|l| {
            let (k, rest) = l.split_at_checked(1)?;
            let keep = match k {
                "+" => true,
                "-" => false,
                _ => return None,
            };
            let mut p = rest.splitn(3, ' ');
            let (size, mtime) = (p.next()?.parse().ok()?, p.next()?.parse().ok()?);
            Some((PathBuf::from(p.next().filter(|p| !p.is_empty())?), Mark { keep, size, mtime }))
        })
        .collect()
}

fn write_marks(m: &Marks) -> String {
    m.iter().filter_map(|(p, k)| Some(format!("{}{} {} {}\n", if k.keep { '+' } else { '-' }, k.size, k.mtime, p.to_str()?))).collect()
}

/// Of what is to be done, only the files that were marked: asked right before it is done, for a
/// list nobody watches (files dropped together) does not tell when another file took the name.
fn still_meant(jobs: &mut Vec<Job>, marks: &Marks) -> Vec<(PathBuf, String)> {
    let mut odd: Vec<(PathBuf, String)> = Vec::new();
    for j in jobs.iter_mut() {
        j.files.retain(|f| {
            // (one that is gone is for the work itself to tell)
            let ok = std::fs::metadata(f).is_err() || marks.get(f).is_none_or(|m| m.fits(&media::entry_for(f)));
            if !ok {
                odd.push((f.clone(), tx("ist jetzt eine andere Datei", "is another file now").into()));
            }
            ok
        });
    }
    jobs.retain(|j| !j.files.is_empty());
    odd
}

/// The counts of the frame before, and what they were made of: the list and the marks.
#[derive(Clone, Copy, Default)]
pub struct Counted {
    key: (usize, usize, u32, u32),
    keep: usize,
    bad: usize,
}

pub fn load_marks() -> Marks {
    read_marks().unwrap_or_default()
}

/// Nothing: they are there, but cannot be read now.
fn read_marks() -> Option<Marks> {
    if settings::test_run() {
        return Some(Marks::new());
    }
    match std::fs::read_to_string(marks_path()) {
        Ok(t) => Some(parse_marks(&t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(Marks::new()),
        Err(_) => None,
    }
}

/// What this window changed since it last knew the file, on top of what the file says now
/// (another window sorts too). `stale`: dropped here as the file is another one now.
fn merge_marks(file: Marks, known: &Marks, now: &Marks, stale: &HashSet<PathBuf>) -> Marks {
    let mut all = file;
    // (taken back here goes; only dropped as stale and marked anew by the other since, it stays)
    all.retain(|p, k| now.contains_key(p) || known.get(p).is_none_or(|o| o != k && stale.contains(p)));
    all.extend(now.iter().filter(|(p, k)| known.get(*p) != Some(*k)).map(|(p, k)| (p.clone(), *k)));
    all
}

impl App {
    pub fn save_marks(&mut self) {
        self.marks_rev += 1;
        if settings::test_run() {
            return;
        }
        // (the marks of a window that writes at the same moment would be lost)
        let _lock = settings::lock_files();
        let Some(file) = read_marks() else { return };
        let mut all = merge_marks(file, &self.marks_known, &self.marks, &self.marks_stale);
        let ok = if all.is_empty() {
            std::fs::remove_file(marks_path()).is_ok() || !marks_path().exists()
        } else {
            settings::write_atomic(&marks_path(), write_marks(&all).as_bytes(), false)
        };
        if ok {
            // (a name that cannot be written down stays marked here)
            all.extend(self.marks.iter().filter(|(p, _)| p.to_str().is_none()).map(|(p, k)| (p.clone(), *k)));
            self.marks_known = all.clone();
            self.marks = all;
            self.marks_stale.clear();
        }
    }

    /// The files listed now. A mark whose file is another one since (a new one of that name) goes.
    pub fn set_list(&mut self, list: Vec<media::Entry>) {
        self.list = list;
        self.list_rev += 1;
        self.check_marks();
    }

    pub fn check_marks(&mut self) {
        if self.marks.is_empty() {
            return;
        }
        let odd: Vec<PathBuf> = self.list.iter().filter(|e| self.marks.get(&e.path).is_some_and(|m| !m.fits(e))).map(|e| e.path.clone()).collect();
        if odd.is_empty() {
            return;
        }
        // (a list read before this window saved the file itself says the old: asked once more, by
        // a worker, on a network drive each takes its time)
        self.read_in_background(Path::new(""), move |_| Read::Marked(odd.iter().filter(|p| std::fs::metadata(p).is_ok()).map(|p| media::entry_for(p)).collect()));
    }

    /// What those files are now.
    pub fn marks_checked(&mut self, files: &[media::Entry]) {
        let before = self.marks.len();
        for e in files {
            let own = self.turning.as_ref() == Some(&e.path) || self.saving_as.as_ref() == Some(&e.path);
            if !own && self.marks.get(&e.path).is_some_and(|m| !m.fits(e)) {
                self.marks.remove(&e.path);
                self.marks_stale.insert(e.path.clone());
            }
        }
        if self.marks.len() != before {
            self.save_marks();
            self.redraw();
        }
    }

    /// Its size and time in the list as they are now.
    fn entry_again(&mut self, p: &Path) {
        if let Some(e) = self.list.iter_mut().find(|e| e.path == p) {
            *e = media::entry_for(p);
        }
    }

    /// This window wrote the file anew (turned, saved over): its mark stays.
    pub fn mark_again(&mut self, p: &Path) {
        self.entry_again(p);
        if let Some(m) = self.marks.get_mut(p) {
            *m = Mark::of(m.keep, &media::entry_for(p));
            self.save_marks();
        }
    }

    pub fn mark_of(&self, p: &Path) -> Option<bool> {
        self.marks.get(p).map(|m| m.keep)
    }

    /// Kept, sorted out and not marked, of the files listed now. (Asked in every frame: counted
    /// again only when the list or a mark changed.)
    pub fn cull_counts(&self) -> (usize, usize, usize) {
        let key = (self.list.as_ptr() as usize, self.list.len(), self.list_rev, self.marks_rev);
        let mut c = self.counted.get();
        if c.key != key {
            c = Counted { key, ..Default::default() };
            if !self.marks.is_empty() {
                for e in &self.list {
                    match self.mark_of(&e.path) {
                        Some(true) => c.keep += 1,
                        Some(false) => c.bad += 1,
                        None => {}
                    }
                }
            }
            self.counted.set(c);
        }
        (c.keep, c.bad, self.list.len() - c.keep - c.bad)
    }

    pub fn culling(&self) -> bool {
        let (keep, bad, _) = self.cull_counts();
        keep + bad > 0 || (self.cull_on && self.list.len() > 1)
    }

    /// The menu's "Sort out": shows its buttons, takes them away again, or comes to the end.
    pub fn toggle_cull(&mut self) {
        let (keep, bad, _) = self.cull_counts();
        if keep + bad > 0 {
            self.ask_finish();
        } else {
            self.cull_on = !self.cull_on;
        }
        self.redraw();
    }

    /// V and X: the mark, taken back by the same key; then on to the next file.
    pub fn mark(&mut self, keep: bool) {
        let Some(p) = self.target() else { return };
        if self.key_repeat || self.in_archive(&p) {
            return;
        }
        let Some(new) = self.list.iter().find(|e| e.path == p).map(|e| Mark::of(keep, e)) else { return };
        // (a list nobody watches may be old: what is marked has to be what was seen)
        if std::fs::metadata(&p).is_ok() && !new.fits(&media::entry_for(&p)) {
            self.entry_again(&p);
            self.pics.retain(|x| x.path != p);
            self.thumb_cache.retain(|(x, _), _| *x != p);
            if matches!(self.mode, Mode::Picture | Mode::Svg) && self.cur.as_ref().is_some_and(|c| c.path == p) {
                self.reload_current();
            }
            self.osd(tx("Die Datei wurde inzwischen geändert: bitte noch einmal ansehen", "The file has changed meanwhile: please look again"), '\u{E783}');
            self.redraw();
            return;
        }
        self.cull_on = true;
        // the controls with the count come up, also without the mouse
        self.ui.last_move = util::now();
        self.arm_timer();
        if self.mark_of(&p) == Some(keep) {
            self.marks.remove(&p);
            self.marks_stale.remove(&p);
            self.osd(tx("Markierung weg", "Mark removed"), '\u{E7A7}');
        } else {
            self.marks.insert(p, new);
            self.osd(if keep { tx("Behalten", "Kept") } else { tx("Aussortiert", "Sorted out") }, if keep { '\u{E73E}' } else { '\u{E711}' });
            if self.s.cull_next {
                self.after_mark();
            }
        }
        self.save_marks();
        self.redraw();
    }

    /// On to the next file, but not round to the first: at the end one is done.
    fn after_mark(&mut self) {
        if self.grid.is_some() {
            self.grid_key(windows::Win32::UI::Input::KeyboardAndMouse::VK_RIGHT, false);
        } else if self.idx + 1 < self.list.len() {
            self.go_to(self.idx + 1);
        } else {
            self.osd(tx("Letzte Datei: „Fertig …“ schließt ab", "Last file: “Done …” finishes"), '\u{E73E}');
        }
    }

    pub fn drop_marks(&mut self) {
        let here: HashSet<&PathBuf> = self.list.iter().map(|e| &e.path).collect();
        self.marks.retain(|p, _| !here.contains(p));
        self.cull_on = false;
        self.save_marks();
        self.osd(tx("Markierungen verworfen", "Marks dropped"), '\u{E7A7}');
    }

    pub fn finish_cull(&mut self, bad_to: Option<PathBuf>, good: u8, good_to: Option<PathBuf>) {
        let of = |keep: bool| self.list.iter().filter(|e| self.mark_of(&e.path) == Some(keep)).map(|e| e.path.clone()).collect::<Vec<_>>();
        let (kept, bad) = (of(true), of(false));
        let all: Vec<PathBuf> = kept.iter().chain(&bad).cloned().collect();
        for d in [&bad_to, &good_to].into_iter().flatten() {
            self.note_folder(d);
        }
        let mut jobs = Vec::new();
        if !kept.is_empty() {
            match (good, good_to) {
                (1, Some(d)) => jobs.push(Job { what: What::Move(d), files: kept.clone() }),
                (2, Some(d)) => jobs.push(Job { what: What::Copy(d), files: kept.clone() }),
                _ => {}
            }
        }
        if !bad.is_empty() {
            jobs.push(Job { what: bad_to.map(What::Move).unwrap_or(What::Bin), files: bad });
        }
        if self.start_filing(jobs, true) {
            // (another folder may be open when it is done)
            self.culled = all;
            self.cull_on = false;
        }
    }

    /// Whether a file sorted out would be gone for good, not in the recycle bin.
    pub fn bad_without_bin(&self) -> bool {
        // (one file of each folder tells)
        let mut dirs = HashSet::new();
        self.list.iter().any(|e| self.mark_of(&e.path) == Some(false) && dirs.insert(e.path.parent()) && win::no_bin(&e.path))
    }

    /// Count and "Done" at the top, "Keep" and "Reject" above the lower bar.
    pub fn draw_cull(&mut self, g: &mut Gfx, reg: &mut Reg, area: Rect, bottom: f32) {
        let (keep, bad, open) = self.cull_counts();
        let hv = self.ui.hover;
        let parts = [format!("{keep} {}", tx("behalten", "kept")), format!("{bad} {}", tx("aussortiert", "sorted out")), format!("{open} {}", tx("offen", "left"))];
        let ws: Vec<f32> = parts.iter().map(|p| g.measure(p, Font::Ui)).collect();
        let done = tx("Fertig …", "Done …");
        let dw = g.measure(done, Font::UiSemi) + 26.0;
        let wide = gfx::rw(&area) > 460.0;
        let w = 14.0 + 28.0 + ws[0] + 16.0 + 28.0 + ws[1] + 14.0 + if wide { ws[2] + 14.0 } else { 0.0 } + dw + 8.0;
        let x0 = area.left + (gfx::rw(&area) - w) / 2.0;
        // (the message for a moment stands above it)
        let y0 = TOP_H + if self.grid.is_some() { 42.0 } else { 0.0 } + if self.ui.osd_fade > 0.0 { 56.0 } else { 14.0 };
        let r = rect(x0, y0, w, 44.0);
        g.shadow(r, 10.0, 0.8);
        g.fill_round(r, 10.0, GLASS2);
        g.stroke_round(r, 10.0, STROKE, 1.0);
        reg.push((r, Hit::Swallow));
        let cy = y0 + 22.0;
        let mut x = x0 + 14.0;
        badge(g, x + 10.0, cy, 10.0, true);
        x += 28.0;
        g.text(&parts[0], Font::Ui, rect(x, y0, ws[0] + 4.0, 44.0), T1, Align::Left);
        x += ws[0] + 16.0;
        badge(g, x + 10.0, cy, 10.0, false);
        x += 28.0;
        g.text(&parts[1], Font::Ui, rect(x, y0, ws[1] + 4.0, 44.0), T1, Align::Left);
        x += ws[1] + 14.0;
        if wide {
            g.text(&parts[2], Font::Ui, rect(x, y0, ws[2] + 4.0, 44.0), T3, Align::Left);
        }
        let b = rect(r.right - 8.0 - dw, y0 + 8.0, dw, 28.0);
        let can = keep + bad > 0;
        g.fill_round(b, 7.0, if !can { hexa(0xFFFFFF, 0.1) } else if hv == Hit::CullDone { hex(0xFFFFFF) } else { LIGHT });
        g.text(done, Font::UiSemi, b, if can { DARK_TEXT } else { T3 }, Align::Center);
        if can {
            reg.push((b, Hit::CullDone));
        }
        // the two buttons
        let mark = self.target().and_then(|p| self.mark_of(&p));
        let labels = [(tx("Behalten", "Keep"), "V", '\u{E73E}', Hit::Keep, mark == Some(true)), (tx("Weg", "Reject"), "X", '\u{E711}', Hit::Reject, mark == Some(false))];
        let bw: Vec<f32> = labels.iter().map(|l| 40.0 + g.measure(l.0, Font::Ui) + 8.0 + g.measure(&crate::keys::shown(&self.s, l.1), Font::Ui) + 14.0).collect();
        let w = bw[0] + bw[1] + 10.0 + 24.0;
        let r = rect(area.left + (gfx::rw(&area) - w) / 2.0, bottom - 54.0, w, 54.0);
        g.shadow(r, 11.0, 0.8);
        g.fill_round(r, 11.0, GLASS2);
        g.stroke_round(r, 11.0, STROKE, 1.0);
        reg.push((r, Hit::Swallow));
        let mut x = r.left + 12.0;
        for (i, (label, key, icon, hit, on)) in labels.into_iter().enumerate() {
            let b = rect(x, r.top + 9.0, bw[i], 36.0);
            let tint = if i == 0 { crate::sheet::GREEN } else { RED };
            g.fill_round(b, 8.0, if on { tint.with_a(0.42) } else { hexa(0xFFFFFF, if hv == hit { 0.14 } else { 0.07 }) });
            g.icon(icon, Font::Icon, b.left + 22.0, b.top + 18.0, T1);
            let lw = g.measure(label, Font::Ui);
            g.text(label, Font::Ui, rect(b.left + 40.0, b.top, lw + 4.0, 36.0), T1, Align::Left);
            g.text(&crate::keys::shown(&self.s, key), Font::Ui, rect(b.left + 48.0 + lw, b.top, 60.0, 36.0), T3, Align::Left);
            reg.push((b, hit));
            x += bw[i] + 10.0;
        }
    }

    // ------------------------------------------------------------ files moved, renamed, deleted

    /// Whether a file may be moved or renamed now (else says why not).
    pub fn may_file(&mut self, p: &Path, archive: &str) -> bool {
        if self.in_archive(p) {
            self.osd(archive, '\u{E783}');
            return false;
        }
        !self.still_saving(p)
    }

    fn busy_filing(&mut self) -> bool {
        if self.filing > 0 {
            self.osd(tx("Die Dateien davor sind noch unterwegs", "The files before are still on their way"), '\u{E783}');
        }
        self.filing > 0
    }

    /// Hands the work to a worker. `cull`: it finishes the sorting out.
    pub fn start_filing(&mut self, jobs: Vec<Job>, cull: bool) -> bool {
        if jobs.is_empty() || self.busy_filing() {
            return false;
        }
        // (a turn still being written would put the file back where it was)
        if jobs.iter().flat_map(|j| &j.files).any(|f| self.still_saving(f)) {
            return false;
        }
        // what plays or shows one of them lets go of it; its place is kept
        let cur = self.cur.as_ref().filter(|c| c.url.is_none()).map(|c| c.path.clone());
        let taken = |j: &Job| !matches!(j.what, What::Copy(_) | What::Restore(_)) && cur.as_ref().is_some_and(|c| j.files.contains(c));
        self.let_go = None;
        if jobs.iter().any(taken) {
            self.drop_checksum();
            if let Some(c) = &cur {
                if self.mode == Mode::Player {
                    let at = if self.play.eof || self.play.still { 0.0 } else { self.play.time };
                    self.let_go = Some((c.clone(), at, self.play.paused && !self.play.eof));
                } else if self.mode == Mode::Doc {
                    self.let_go = Some((c.clone(), 0.0, false));
                }
            }
            self.free_current();
        }
        self.filing += 1;
        let hwnd = self.hwnd.0 as isize;
        let n: usize = jobs.iter().map(|j| j.files.len()).sum();
        if n > 20 {
            self.osd_text(format!("{n} {}", tx("Dateien …", "files …")), '\u{E8DE}');
        }
        let marks = if cull { self.marks.clone() } else { Marks::new() };
        self.read_in_background(Path::new(""), move |_| {
            let mut jobs = jobs;
            let odd = still_meant(&mut jobs, &marks);
            let bin = |files: &[PathBuf]| win::recycle_all(windows::Win32::Foundation::HWND(hwnd as *mut _), files);
            let mut done = filing::work(jobs, bin);
            done.extend(Done::none(odd));
            // (asked here: on a network drive each takes its time)
            let came = done.iter().filter(|d| matches!(d.what, What::Back(_) | What::Restore(_))).flat_map(|d| &d.files).map(|f| media::entry_for(&f.1)).collect();
            Read::Filed(done, cull, came)
        });
        true
    }

    /// The worker is done.
    pub fn filed(&mut self, done: Vec<Done>, cull: bool, back: Vec<media::Entry>) {
        self.filing = self.filing.saturating_sub(1);
        let undone = done.iter().any(|d| matches!(d.what, What::Back(_) | What::Restore(_)));
        let mut u = Undo::of(&done);
        u.tried = undone;
        if undone && std::mem::take(&mut self.undo_tried) {
            u = Undo::default();
        }
        if !u.is_empty() {
            self.undo.push(u);
            if self.undo.len() > 50 {
                self.undo.remove(0);
            }
        }
        let let_go = self.let_go.take();
        // what is gone from where it was, and what has another name now
        let mut gone: Vec<PathBuf> = Vec::new();
        let mut came: Vec<PathBuf> = Vec::new();
        let mut renamed = false;
        let listed: HashSet<PathBuf> = if undone { self.list.iter().map(|e| e.path.clone()).collect() } else { HashSet::new() };
        for d in &done {
            for (from, to) in &d.files {
                match &d.what {
                    What::Rename(_) => {
                        self.renamed(from, to);
                        renamed = true;
                    }
                    What::Back(_) if listed.contains(from) && from.parent() == to.parent() => {
                        self.renamed(from, to);
                        renamed = true;
                    }
                    What::Move(_) => {
                        self.recent_moved(from, to);
                        gone.push(from.clone());
                    }
                    What::Bin => gone.push(from.clone()),
                    What::Back(_) => {
                        self.recent_moved(from, to);
                        // (shown where it was moved to: it is gone from there)
                        if listed.contains(from) {
                            gone.push(from.clone());
                        }
                        came.push(to.clone());
                    }
                    What::Restore(_) => came.push(to.clone()),
                    What::Copy(_) => {}
                }
            }
        }
        if cull {
            // (those it did not work for stay marked, but for one that is another file now)
            for (p, _) in done.iter().filter(|d| d.is_none()).flat_map(|d| &d.failed) {
                self.marks.remove(p);
                self.marks_stale.insert(p.clone());
            }
            for (from, _) in done.iter().flat_map(|d| &d.files) {
                self.marks.remove(from);
            }
            let all = std::mem::take(&mut self.culled);
            if done.iter().all(|d| d.failed.is_empty()) {
                // kept and staying: done with as well
                for p in &all {
                    self.marks.remove(p);
                }
            }
        }
        if !gone.is_empty() {
            self.taken_away(&gone, false);
        }
        // let go of, but still here (it did not work, or it has another name): shown again
        if let Some((p, at, paused)) = let_go {
            let now = done.iter().filter(|d| matches!(d.what, What::Rename(_) | What::Back(_))).flat_map(|d| &d.files).find(|f| f.0 == p).map(|f| f.1.clone()).unwrap_or(p);
            if let Some(i) = self.list.iter().position(|e| e.path == now).filter(|_| self.cur.as_ref().is_some_and(|c| c.path == now)) {
                // (a song that ended meanwhile: on to the one that waited for the name)
                let next = Some(i).filter(|_| std::mem::take(&mut self.eof_waits)).and_then(|i| self.next_alike(i, self.list[i].kind));
                if next.is_none() {
                    self.back_at = Some((now, at, paused));
                }
                let i = next.unwrap_or(i);
                self.hold_next(i);
                self.go_to(i);
            }
        }
        if !came.is_empty() {
            let came: HashSet<PathBuf> = came.into_iter().collect();
            self.came_back(back.into_iter().filter(|e| came.contains(&e.path)).collect());
        }
        if cull || renamed || !gone.is_empty() {
            self.save_marks();
        }
        self.say_filed(&done, undone, cull);
        self.redraw();
    }

    fn say_filed(&mut self, done: &[Done], undone: bool, cull: bool) {
        let ok: usize = done.iter().map(|d| d.files.len()).sum();
        let failed: Vec<&(PathBuf, String)> = done.iter().flat_map(|d| &d.failed).collect();
        if let Some((p, e)) = failed.first() {
            let more = if failed.len() > 1 { format!(" ({} {})", tx("und weitere:", "and more:"), failed.len() - 1) } else { String::new() };
            return self.osd_text(format!("{}: {e}{more}", util::file_name(p)), '\u{E783}');
        }
        let Some((d, (from, to))) = done.iter().find_map(|d| Some((d, d.files.first()?))) else { return };
        let folder = |p: &Path| p.parent().map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.to_string_lossy().into_owned())).unwrap_or_default();
        let files = |n: usize| format!("{n} {}", tx("Dateien", "files"));
        let (text, icon) = match &d.what {
            _ if undone && ok == 1 && from.parent() == to.parent() && !matches!(d.what, What::Restore(_)) => (format!("{} {}", tx("Rückgängig: heißt wieder", "Undone: called again"), util::file_name(to)), '\u{E7A7}'),
            _ if undone && ok == 1 => (format!("{} {} {}", tx("Rückgängig:", "Undone:"), util::file_name(to), tx("ist wieder da", "is back")), '\u{E7A7}'),
            _ if undone => (format!("{} {} {}", tx("Rückgängig:", "Undone:"), files(ok), tx("sind wieder da", "are back")), '\u{E7A7}'),
            _ if cull => (tx("Aussortieren abgeschlossen", "Sorting out finished").to_string(), '\u{E73E}'),
            What::Rename(_) => (format!("{} {}", tx("Heißt jetzt", "Now called"), util::file_name(to)), '\u{E8AC}'),
            What::Move(_) => (format!("{} {}", tx("Verschoben nach", "Moved to"), folder(to)), '\u{E8DE}'),
            What::Copy(_) => (format!("{} {}", tx("Kopiert nach", "Copied to"), folder(to)), '\u{E8C8}'),
            What::Bin if d.lost.contains(from) && win::no_bin(from) => (tx("Endgültig gelöscht", "Deleted for good").to_string(), '\u{E74D}'),
            What::Bin if d.lost.contains(from) => (tx("Gelöscht, nicht im Papierkorb", "Deleted, not in the recycle bin").to_string(), '\u{E74D}'),
            _ => (tx("In den Papierkorb verschoben", "Moved to the recycle bin").to_string(), '\u{E74D}'),
        };
        self.osd_text(text, icon);
    }

    /// Ctrl+Z: the last rename, move or deletion.
    pub fn undo_last(&mut self) {
        if self.busy_filing() {
            return;
        }
        match self.undo.pop() {
            Some(u) => {
                if self.start_filing(u.clone().jobs(), false) {
                    self.undo_tried = u.tried;
                } else {
                    self.undo.push(u);
                }
            }
            None => self.osd(tx("Nichts zum Rückgängigmachen", "Nothing to undo"), '\u{E7A7}'),
        }
    }

    fn recent_moved(&mut self, from: &Path, to: &Path) {
        let (Some(a), Some(b)) = (from.to_str(), to.to_str()) else { return };
        if let Some(i) = self.recent.iter().position(|r| r.path.eq_ignore_ascii_case(a)) {
            let mut r = self.recent[i].clone();
            settings::forget_recent(&mut self.recent, i);
            r.path = b.to_string();
            self.recent.insert(i, r);
            settings::save_recent_quick(&self.recent);
        }
    }

    /// A file has another name: everything known of it goes on under that one.
    fn renamed(&mut self, from: &Path, to: &Path) {
        for p in self.pics.iter_mut().filter(|p| p.path == from) {
            p.renamed(to);
        }
        let keys: Vec<_> = self.thumb_cache.keys().filter(|(p, _)| p == from).cloned().collect();
        for k in keys {
            if let Some(v) = self.thumb_cache.remove(&k) {
                self.thumb_cache.insert((to.to_path_buf(), k.1), v);
            }
        }
        if let Some(k) = self.marks.remove(from) {
            self.marks.insert(to.to_path_buf(), k);
        }
        if self.svg_data.as_ref().is_some_and(|s| s.0 == from) {
            self.svg_data = None;
        }
        self.recent_moved(from, to);
        let is_cur = self.cur.as_ref().is_some_and(|c| c.path == from);
        if let Some(c) = self.cur.as_mut().filter(|_| is_cur) {
            c.path = to.to_path_buf();
            c.name = util::file_name(to);
        }
        // (of equal files it still equals the others)
        if let Some(gr) = &mut self.grid {
            if let Some(s) = gr.searched.remove(from) {
                gr.searched.insert(to.to_path_buf(), s);
            }
            for p in gr.dupes.iter_mut().flatten().flatten().filter(|p| *p == from) {
                *p = to.to_path_buf();
            }
        }
        let chosen = self.grid_chosen().map(|p| if p == from { to.to_path_buf() } else { p });
        if let Some(e) = self.list.iter_mut().find(|e| e.path == from) {
            *e = media::Entry::new(to.to_path_buf(), e.kind, e.size, e.mtime);
        }
        let shown = self.list.get(self.idx).map(|e| e.path.clone());
        if !self.own_list() {
            media::sort_entries(&mut self.list, self.s.sort);
        }
        if let Some(i) = shown.and_then(|p| self.list.iter().position(|e| e.path == p)) {
            self.idx = i;
        }
        self.grid_choose(chosen);
        // still being read under the old name: read again
        let waiting = (self.mode == Mode::Picture && self.cur_pic().is_none_or(|p| p.bmp.is_none())) || (self.mode == Mode::Svg && self.svg.is_none());
        if is_cur && waiting {
            self.go_to(self.idx);
        }
    }

    /// Files are back in their folder: listed again, and the first of them is shown.
    fn came_back(&mut self, files: Vec<media::Entry>) {
        let Some(first) = files.first().map(|e| e.path.clone()) else { return };
        // (files dropped together, of which one was left; a disc's folder is no such list)
        let dropped = self.list_dir.is_none() && self.archive.is_none() && self.list.first().is_some_and(|e| !e.path.is_dir());
        if self.own_list() || dropped {
            let at = self.list.len();
            self.list.extend(files);
            if self.grid.is_none() {
                self.go_to(at);
            }
            return;
        }
        let here = self.list_dir.clone().filter(|d| files.iter().any(|f| f.path.parent() == Some(d) || (self.s.subfolders && f.path.starts_with(d))));
        match here {
            // shown at once, and the folder is read again for the rest
            Some(d) => {
                let listed: HashSet<PathBuf> = self.list.iter().map(|e| e.path.clone()).collect();
                self.list.extend(files.into_iter().filter(|f| f.path.starts_with(&d) && !listed.contains(&f.path)));
                let (chosen, shown) = (self.grid_chosen(), self.list.get(self.idx).map(|e| e.path.clone()));
                media::sort_entries(&mut self.list, self.s.sort);
                if let Some(i) = shown.and_then(|p| self.list.iter().position(|e| e.path == p)) {
                    self.idx = i;
                }
                self.grid_choose(if self.grid.is_some() { Some(first.clone()) } else { chosen });
                if let Some(gr) = &mut self.grid {
                    gr.reveal = true;
                }
                if self.grid.is_none()
                    && let Some(i) = self.list.iter().position(|e| e.path == first)
                {
                    self.go_to(i);
                }
                self.list_in_background(d, true);
            }
            // the last file of its folder (the start page since): opened again
            None if self.mode == Mode::Start => self.open_path(first),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(l: &[(&str, bool)]) -> Marks {
        l.iter().map(|(p, k)| (PathBuf::from(p), Mark { keep: *k, size: 5, mtime: 7 })).collect()
    }

    #[test]
    fn marks_of_another_window_stay() {
        let none = HashSet::new();
        // known: a, b. Here b was taken back and c marked; the other window marked x and a anew
        let all = merge_marks(m(&[("a", false), ("b", true), ("x", true)]), &m(&[("a", true), ("b", true)]), &m(&[("a", true), ("c", false)]), &none);
        assert_eq!(all, m(&[("a", false), ("c", false), ("x", true)]));
        // read at the start, taken back as the first thing
        assert!(merge_marks(m(&[("a", false)]), &m(&[("a", false)]), &m(&[]), &none).is_empty());
    }

    #[test]
    fn a_mark_renewed_by_the_other_window_stays() {
        // the other window turned the picture and wrote its mark anew; here the old one was dropped
        let mut file = m(&[("a", true)]);
        file.get_mut(Path::new("a")).unwrap().size = 6;
        let stale = HashSet::from([PathBuf::from("a")]);
        assert_eq!(merge_marks(file.clone(), &m(&[("a", true)]), &m(&[]), &stale), file);
        // taken back by hand here, it is gone, also when the other renewed it
        assert!(merge_marks(file, &m(&[("a", true)]), &m(&[]), &HashSet::new()).is_empty());
    }

    #[test]
    fn another_file_of_the_name_is_not_done_away_with() {
        let d = util::test_dir("cull-meant");
        std::fs::create_dir_all(&d).unwrap();
        let (a, b, c) = (d.join("a.jpg"), d.join("b.jpg"), d.join("fort.jpg"));
        std::fs::write(&a, "eins").unwrap();
        std::fs::write(&b, "zwei").unwrap();
        let marks: Marks = [&a, &b, &c].map(|p| (p.clone(), Mark::of(false, &media::entry_for(p)))).into();
        std::fs::write(&b, "eine andere").unwrap();
        let mut jobs = vec![Job { what: What::Copy(d.clone()), files: vec![b.clone()] }, Job { what: What::Bin, files: vec![a.clone(), b.clone(), c.clone()] }];
        let odd = still_meant(&mut jobs, &marks);
        assert_eq!((jobs.len(), &jobs[0].files), (1, &vec![a.clone(), c]));
        assert!(odd.len() == 2 && odd.iter().all(|o| o.0 == b));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn marks_survive_the_file() {
        let m = m(&[(r"C:\a\+x.jpg", true), (r"C:\a\ä 1.jpg", false)]);
        assert_eq!(parse_marks(&write_marks(&m)), m);
        assert!(parse_marks("\n+\n-\nC:\\ohne.jpg\nä\n+C:\\a.jpg\n-5 7 \n-5 x C:\\a").is_empty());
    }

    #[test]
    fn a_mark_is_for_one_file_not_for_its_name() {
        let e = |size, mtime| media::Entry::new(PathBuf::from("a"), media::Kind::Image, size, mtime);
        let s = 10_000_000u64;
        let m = Mark::of(false, &e(100, 50_000 * s));
        assert!(m.fits(&e(100, 50_000 * s)) && m.fits(&e(100, 50_001 * s)) && m.fits(&e(100, 53_600 * s)));
        assert!(!m.fits(&e(101, 50_000 * s)) && !m.fits(&e(100, 50_100 * s)) && !m.fits(&e(100, 90_000 * s)));
    }
}
