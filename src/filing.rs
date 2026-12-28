//! Moving, copying, renaming and deleting files, and taking it back. The work is done on a
//! worker (a file on another drive or a NAS takes seconds); the window hears of it in `filed`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS, ERROR_NOT_SAME_DEVICE, ERROR_REQUEST_ABORTED, ERROR_SHARING_VIOLATION, HANDLE};
use windows::Win32::Storage::FileSystem::{COPY_FILE_FAIL_IF_EXISTS, COPYPROGRESSROUTINE_PROGRESS, CopyFileExW, LPPROGRESS_ROUTINE_CALLBACK_REASON, MOVEFILE_WRITE_THROUGH, MoveFileExW, PROGRESS_CANCEL, PROGRESS_CONTINUE};

use crate::util::{self, WStr, tx};

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// the file gets this name
    Rename(PathBuf),
    /// into this folder
    Move(PathBuf),
    Copy(PathBuf),
    Bin,
    /// back where it was: from a place now to one before, or out of the recycle bin
    Back(PathBuf),
    /// deleted at this time (FILETIME) or later: an older file of the name is another one
    Restore(u64),
}

pub struct Job {
    pub what: What,
    pub files: Vec<PathBuf>,
}

/// What came of a job: each file with where it is now, and those it did not work for.
pub struct Done {
    pub what: What,
    pub files: Vec<(PathBuf, PathBuf)>,
    pub failed: Vec<(PathBuf, String)>,
    /// deleted, but not in the recycle bin (too large for it, or there is none)
    pub lost: Vec<PathBuf>,
    /// when it was begun
    pub since: u64,
    /// what of an undo did not work and may still: kept for the next Ctrl+Z
    pub again: Undo,
}

impl Done {
    /// Files nothing was done with, and why.
    pub fn none(failed: Vec<(PathBuf, String)>) -> Option<Done> {
        (!failed.is_empty()).then(|| Done { what: What::Copy(PathBuf::new()), files: Vec::new(), failed, lost: Vec::new(), since: 0, again: Undo::default() })
    }
    pub fn is_none(&self) -> bool {
        self.what == What::Copy(PathBuf::new())
    }
}

/// Now, as Windows notes the time of a deletion; a moment earlier, to be sure.
pub fn since_now() -> u64 {
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    116_444_736_000_000_000 + (unix.as_nanos() / 100) as u64 - 2_000_000
}

/// What Ctrl+Z takes back: files that are elsewhere now (now, before), and deleted ones.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Undo {
    pub moved: Vec<(PathBuf, PathBuf)>,
    pub bin: Vec<PathBuf>,
    /// when they were deleted
    pub since: u64,
    /// it did not work once already: not kept again, or it would bar the way to those before
    pub tried: bool,
}

impl Undo {
    pub fn is_empty(&self) -> bool {
        self.moved.is_empty() && self.bin.is_empty()
    }
    pub fn of(done: &[Done]) -> Undo {
        let mut u = Undo::default();
        for d in done {
            u.moved.extend(d.again.moved.iter().cloned());
            if !d.again.bin.is_empty() {
                u.bin.extend(d.again.bin.iter().cloned());
                u.since = d.again.since;
            }
            match d.what {
                What::Rename(_) | What::Move(_) => u.moved.extend(d.files.iter().map(|(from, to)| (to.clone(), from.clone()))),
                What::Bin => {
                    let lost: std::collections::HashSet<&PathBuf> = d.lost.iter().collect();
                    u.bin.extend(d.files.iter().filter(|f| !lost.contains(&f.0)).map(|f| f.0.clone()));
                    u.since = d.since;
                }
                _ => {}
            }
        }
        u
    }
    pub fn jobs(self) -> Vec<Job> {
        let mut jobs: Vec<Job> = self.moved.into_iter().map(|(now, before)| Job { what: What::Back(before), files: vec![now] }).collect();
        if !self.bin.is_empty() {
            jobs.push(Job { what: What::Restore(self.since), files: self.bin });
        }
        jobs
    }
}

/// Does it all, one after the other. `bin` puts files into the recycle bin (Windows' own way).
pub fn work(jobs: Vec<Job>, bin: impl Fn(&[PathBuf])) -> Vec<Done> {
    jobs.into_iter()
        .map(|j| {
            let mut d = Done { what: j.what, files: Vec::new(), failed: Vec::new(), lost: Vec::new(), since: since_now(), again: Undo::default() };
            let mut bins = Bins::default();
            let stopped = || util::STOP.load(Ordering::Relaxed);
            if d.what == What::Bin {
                // (all at once: Windows asks once. It takes them in turn, so it goes on as long as
                // the next ones are gone)
                let mut left = j.files.iter().peekable();
                let on = || std::iter::from_fn(|| left.next_if(|f| gone(f))).take(1000).count() > 0;
                util::watched(on, || bin(&j.files));
                for f in j.files {
                    // (asked for each: Windows says only "all of it" or "not all of it")
                    if !gone(&f) {
                        d.failed.push((f, tx("nicht gelöscht", "not deleted").into()));
                        continue;
                    }
                    if matches!(bins.find(&f, d.since), Ok(None)) {
                        d.lost.push(f.clone());
                    }
                    d.files.push((f.clone(), f));
                }
                return d;
            }
            if let What::Move(dir) | What::Copy(dir) = &d.what {
                clean_left(dir);
            }
            for f in j.files {
                util::going();
                let r = match &d.what {
                    _ if stopped() => Err(tx("abgebrochen", "stopped").into()),
                    What::Rename(to) => move_file(&f, to).map(|_| to.clone()),
                    What::Move(dir) => into(&f, dir, true),
                    What::Copy(dir) => into(&f, dir, false),
                    What::Back(to) => back(&f, to),
                    What::Restore(since) => restore(&mut bins, &f, *since),
                    What::Bin => unreachable!(),
                };
                match r {
                    Ok(to) => d.files.push((f, to)),
                    Err(e) => {
                        match &d.what {
                            What::Back(before) if !gone(&f) => d.again.moved.push((f.clone(), before.clone())),
                            What::Restore(since) if !matches!(bins.find(&f, *since), Ok(None)) => {
                                d.again.bin.push(f.clone());
                                d.again.since = *since;
                            }
                            _ => {}
                        }
                        d.failed.push((f, e));
                    }
                }
            }
            d
        })
        .collect()
}

/// Certainly not there any more. (A drive pulled out or a NAS that does not answer says "not
/// found" as well: then its root is missing too.)
pub fn gone(p: &Path) -> bool {
    match std::fs::symlink_metadata(p) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => p.ancestors().last().is_none_or(|r| r.as_os_str().is_empty() || std::fs::metadata(r).is_ok()),
        _ => false,
    }
}

fn why(e: &windows::core::Error) -> String {
    let c = e.code();
    if c == ERROR_REQUEST_ABORTED.to_hresult() {
        tx("abgebrochen", "stopped").into()
    } else if c == ERROR_ALREADY_EXISTS.to_hresult() || c == ERROR_FILE_EXISTS.to_hresult() {
        tx("den Namen gibt es dort schon", "that name is taken there").into()
    } else if c == ERROR_SHARING_VIOLATION.to_hresult() {
        tx("ein anderes Programm benutzt die Datei", "another program is using the file").into()
    } else if c == ERROR_ACCESS_DENIED.to_hresult() {
        tx("keine Berechtigung", "access denied").into()
    } else {
        e.message().trim().to_string()
    }
}

/// A file just let go of by the player may stay open for a moment: a few tries.
fn tries(mut f: impl FnMut() -> windows::core::Result<()>) -> windows::core::Result<()> {
    let mut r = f();
    for _ in 0..15 {
        match &r {
            Err(e) if e.code() == ERROR_SHARING_VIOLATION.to_hresult() => std::thread::sleep(std::time::Duration::from_millis(100)),
            _ => break,
        }
        r = f();
    }
    r
}

fn read_only(p: &Path) -> bool {
    std::fs::metadata(p).is_ok_and(|m| m.permissions().readonly())
}

#[allow(clippy::permissions_set_readonly_false)]
fn set_read_only(p: &Path, on: bool) {
    if let Ok(m) = std::fs::metadata(p) {
        let mut r = m.permissions();
        r.set_readonly(on);
        let _ = std::fs::set_permissions(p, r);
    }
}

/// Moves a file, never over another one (`std::fs::rename` would replace it).
fn move_raw(from: &Path, to: &Path) -> windows::core::Result<()> {
    let (a, b) = (WStr::new(from), WStr::new(to));
    // (another letter case of the same name is no other file)
    match tries(|| unsafe { MoveFileExW(a.p(), b.p(), MOVEFILE_WRITE_THROUGH) }) {
        Err(e) if e.code() == ERROR_NOT_SAME_DEVICE.to_hresult() => move_over(from, to, &util::STOP),
        r => r,
    }
}

/// To another drive: a copy, and once that is whole and written the old file goes.
fn move_over(from: &Path, to: &Path, stop: &AtomicBool) -> windows::core::Result<()> {
    copy_raw(from, to, stop)?;
    let protected = read_only(from);
    if protected {
        set_read_only(from, false);
    }
    let r = tries(|| std::fs::remove_file(from).map_err(windows::core::Error::from));
    // (it stays where it was: then not in two places. Only when it is certainly there: a server that
    // deleted it and then does not answer leaves the copy as all there is)
    if r.is_err() && std::fs::symlink_metadata(from).is_ok() {
        if protected {
            set_read_only(from, true);
        }
        drop_file(to);
        return r;
    }
    Ok(())
}

fn move_file(from: &Path, to: &Path) -> Result<(), String> {
    move_raw(from, to).map_err(|e| why(&e))
}

fn drop_file(p: &Path) {
    if std::fs::remove_file(p).is_err() && read_only(p) {
        set_read_only(p, false);
        let _ = std::fs::remove_file(p);
    }
}

unsafe extern "system" fn copying(_: i64, _: i64, _: i64, _: i64, _: u32, _: LPPROGRESS_ROUTINE_CALLBACK_REASON, _: HANDLE, _: HANDLE, stop: *const core::ffi::c_void) -> COPYPROGRESSROUTINE_PROGRESS {
    util::going();
    if unsafe { &*(stop as *const AtomicBool) }.load(Ordering::Relaxed) { PROGRESS_CANCEL } else { PROGRESS_CONTINUE }
}

/// Copies a file, never over another one. It has a name of its own until it is whole: broken off
/// (the drive full, the program ended, the power gone), no half file stands under the right name.
fn copy_raw(from: &Path, to: &Path, stop: &AtomicBool) -> windows::core::Result<()> {
    if std::fs::symlink_metadata(to).is_ok() {
        return Err(windows::core::Error::from(ERROR_ALREADY_EXISTS.to_hresult()));
    }
    static NTH: AtomicU32 = AtomicU32::new(0);
    let tmp = to.with_file_name(format!("~{}-{}.gimbo-tmp", std::process::id(), NTH.fetch_add(1, Ordering::Relaxed)));
    let (a, t, b) = (WStr::new(from), WStr::new(&tmp), WStr::new(to));
    let r = tries(|| unsafe { CopyFileExW(a.p(), t.p(), Some(copying), Some(stop as *const AtomicBool as *const _), None, COPY_FILE_FAIL_IF_EXISTS) })
        .and_then(|()| written(&tmp))
        .and_then(|()| tries(|| unsafe { MoveFileExW(t.p(), b.p(), MOVEFILE_WRITE_THROUGH) }));
    if r.is_err() {
        drop_file(&tmp);
    }
    r
}

/// Half copies of a program that was ended (Windows shut down) go, a day later at the earliest: a
/// younger one may be another window's.
fn clean_left(dir: &Path) {
    let ours = |n: &str| n.strip_prefix('~').and_then(|n| n.strip_suffix(".gimbo-tmp")).and_then(|n| n.split_once('-')).is_some_and(|(a, b)| [a, b].iter().all(|x| !x.is_empty() && x.bytes().all(|c| c.is_ascii_digit())));
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|f| ours(&f.file_name().to_string_lossy())) {
        // (when it was made; the time of its data is that of the original)
        let old = f.metadata().and_then(|m| m.created()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t.as_secs() > 86_400);
        if old {
            drop_file(&f.path());
        }
    }
}

/// Waits until the drive has it all.
fn written(p: &Path) -> windows::core::Result<()> {
    let protected = read_only(p);
    if protected {
        set_read_only(p, false);
    }
    let mut r = std::fs::OpenOptions::new().write(true).open(p).map(|f| f.sync_all());
    // (a virus scanner looks at a new file for a moment)
    for _ in 0..15 {
        if !matches!(&r, Err(e) if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION.0 as i32)) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        r = std::fs::OpenOptions::new().write(true).open(p).map(|f| f.sync_all());
    }
    if protected {
        set_read_only(p, true);
    }
    match r {
        // (some network drives know no such thing: invalid function, not supported)
        Ok(Err(e)) if !matches!(e.raw_os_error(), Some(1 | 50 | 120)) => Err(e.into()),
        // (a share where one may put files but not change them)
        Err(e) if e.kind() != std::io::ErrorKind::PermissionDenied => Err(e.into()),
        _ => Ok(()),
    }
}

/// The n-th name to try: "Bild.jpg", "Bild (2).jpg", …
pub fn nth_name(name: &Path, n: u32) -> std::ffi::OsString {
    if n < 2 {
        return name.as_os_str().to_owned();
    }
    let mut s = name.file_stem().unwrap_or_default().to_owned();
    s.push(format!(" ({n})"));
    if let Some(e) = name.extension() {
        s.push(".");
        s.push(e);
    }
    s
}

/// Tries free names in a folder until `put` finds one nobody has.
fn free_name(dir: &Path, name: &Path, put: impl Fn(&Path) -> windows::core::Result<()>) -> Result<PathBuf, String> {
    for n in 1..10_000 {
        let to = dir.join(nth_name(name, n));
        match put(&to) {
            Ok(()) => return Ok(to),
            Err(e) if e.code() == ERROR_ALREADY_EXISTS.to_hresult() || e.code() == ERROR_FILE_EXISTS.to_hresult() => {}
            // a folder of that name answers "access denied"
            Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() && to.is_dir() => {}
            Err(e) => return Err(why(&e)),
        }
    }
    Err(tx("kein freier Name", "no free name").into())
}

/// A file just made gets its name, or the next free one.
pub fn put_new(tmp: &Path, to: &Path) -> Result<PathBuf, String> {
    free_name(to.parent().unwrap_or(to), Path::new(to.file_name().unwrap_or_default()), |to| move_raw(tmp, to))
}

fn into(f: &Path, dir: &Path, mv: bool) -> Result<PathBuf, String> {
    let name = Path::new(f.file_name().ok_or_else(|| tx("kein Dateiname", "no file name").to_string())?);
    if !dir.is_dir() {
        return Err(tx("den Ordner gibt es nicht mehr", "the folder is gone").into());
    }
    if mv {
        let here = f.parent().is_some_and(|p| p.to_string_lossy().trim_end_matches('\\').eq_ignore_ascii_case(dir.to_string_lossy().trim_end_matches('\\')));
        if here {
            return Err(tx("liegt schon in diesem Ordner", "is in that folder already").into());
        }
        free_name(dir, name, |to| move_raw(f, to))
    } else {
        free_name(dir, name, |to| copy_raw(f, to, &util::STOP))
    }
}

/// Back to where a file was; its name taken since, it gets the next free one.
fn back(now: &Path, before: &Path) -> Result<PathBuf, String> {
    let dir = before.parent().ok_or_else(|| tx("kein Ordner", "no folder").to_string())?;
    if !dir.is_dir() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    if move_raw(now, before).is_ok() {
        return Ok(before.to_path_buf());
    }
    free_name(dir, Path::new(before.file_name().unwrap_or_default()), |to| move_raw(now, to))
}

/// What a file `$I…` of the recycle bin says: where the deleted file was, and when it was deleted.
fn deleted_from(b: &[u8]) -> Option<(PathBuf, u64)> {
    let version = u64::from_le_bytes(b.get(..8)?.try_into().ok()?);
    let name = match version {
        1 => b.get(24..)?,
        2 => {
            let n = u32::from_le_bytes(b.get(24..28)?.try_into().ok()?) as usize;
            b.get(28..28 + n.checked_mul(2)?)?
        }
        _ => return None,
    };
    let w: Vec<u16> = name.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    let at = u64::from_le_bytes(b.get(16..24)?.try_into().ok()?);
    (!w.is_empty()).then(|| (util::path_from_wide(&w), at))
}

/// What lies in the recycle bins, each read once for a whole job.
#[derive(Default)]
struct Bins {
    /// the drive a folder is on
    roots: HashMap<PathBuf, PathBuf>,
    /// by drive (nothing: it cannot be read)
    known: HashMap<PathBuf, Option<Notes>>,
}

/// By the path a file had, in small letters: when it was deleted, its contents (`$R…`) and its
/// note (`$I…`).
type Notes = HashMap<String, Vec<(u64, PathBuf, PathBuf)>>;

fn read_bin(bins: &Path, since: u64) -> Option<Notes> {
    let mut all = Notes::new();
    // a folder for each user; those of others cannot be read
    let users = match std::fs::read_dir(bins) {
        Ok(u) => u,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(all),
        Err(_) => return None,
    };
    for user in users.flatten() {
        let Ok(files) = std::fs::read_dir(user.path()) else { continue };
        for f in files.flatten() {
            if !f.file_name().to_string_lossy().starts_with("$I") {
                continue;
            }
            // (written when the file was deleted: older ones need not be opened)
            let t = f.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
            if t.is_some_and(|t| 116_444_736_000_000_000 + (t.as_nanos() / 100) as u64 + 600_000_000 < since) {
                continue;
            }
            let note = f.path();
            let Some((from, at)) = std::fs::read(&note).ok().and_then(|b| deleted_from(&b)).filter(|n| n.1 >= since) else { continue };
            let data = note.with_file_name(f.file_name().to_string_lossy().replacen("$I", "$R", 1));
            if data.is_file() {
                all.entry(from.to_string_lossy().to_lowercase()).or_default().push((at, data, note));
            }
        }
    }
    Some(all)
}

impl Bins {
    /// The file that was at `path` and was deleted then: the first of that name since (one deleted
    /// later is another file). `Err`: the bin cannot be read.
    fn find(&mut self, path: &Path, since: u64) -> Result<Option<(PathBuf, PathBuf)>, ()> {
        let dir = path.parent().unwrap_or(path);
        let root = self.roots.entry(dir.to_path_buf()).or_insert_with(|| {
            // (a folder may be a link to another drive)
            let real = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
            real.ancestors().last().map(Path::to_path_buf).unwrap_or_default()
        });
        let notes = self.known.entry(root.clone()).or_insert_with(|| read_bin(&root.join("$Recycle.Bin"), since));
        let notes = notes.as_ref().ok_or(())?;
        Ok(first_since(notes, path, since))
    }
}

fn first_since(notes: &Notes, path: &Path, since: u64) -> Option<(PathBuf, PathBuf)> {
    let of = notes.get(&path.to_string_lossy().to_lowercase())?;
    of.iter().filter(|n| n.0 >= since && n.1.is_file()).min_by_key(|n| n.0).map(|n| (n.1.clone(), n.2.clone()))
}

/// Whether a file just deleted is in the recycle bin (nothing: the bin does not say).
pub fn in_a_bin(path: &Path, since: u64) -> Option<bool> {
    Bins::default().find(path, since).ok().map(|f| f.is_some())
}

fn restore(bins: &mut Bins, path: &Path, since: u64) -> Result<PathBuf, String> {
    let found = bins.find(path, since).map_err(|()| tx("der Papierkorb lässt sich nicht lesen", "the recycle bin cannot be read").to_string())?;
    let (data, note) = found.ok_or_else(|| tx("nicht mehr im Papierkorb", "no longer in the recycle bin").to_string())?;
    let to = back(&data, path)?;
    let _ = std::fs::remove_file(note);
    Ok(to)
}

/// Why a file cannot be called that (nothing: it can).
pub fn bad_name(name: &str) -> Option<&'static str> {
    if name.trim().is_empty() {
        return Some(tx("Ein Name fehlt", "A name is missing"));
    }
    if name.chars().any(|c| c.is_control() || "<>:\"/\\|?*".contains(c)) {
        return Some(tx("Diese Zeichen gehen nicht: < > : \" / \\ | ? *", "These characters are not possible: < > : \" / \\ | ? *"));
    }
    if name.ends_with(['.', ' ']) {
        return Some(tx("Punkt oder Leerzeichen am Ende geht nicht", "A dot or space at the end is not possible"));
    }
    let stem = name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let port = stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit();
    if port || matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return Some(tx("Diesen Namen braucht Windows selbst", "Windows keeps this name for itself"));
    }
    if name.encode_utf16().count() > 255 {
        return Some(tx("Der Name ist zu lang", "The name is too long"));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(p: &Path, s: &str) -> PathBuf {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, s).unwrap();
        p.to_path_buf()
    }
    fn read(p: &Path) -> String {
        std::fs::read_to_string(p).unwrap()
    }

    #[test]
    fn nothing_is_ever_overwritten() {
        let d = util::test_dir("filing-over");
        let _ = std::fs::remove_dir_all(&d);
        let (a, b) = (put(&d.join("a.txt"), "eins"), put(&d.join("b.txt"), "zwei"));
        let r = work(vec![Job { what: What::Rename(b.clone()), files: vec![a.clone()] }], |_| {});
        assert!(r[0].files.is_empty() && r[0].failed.len() == 1);
        assert_eq!((read(&a), read(&b)), ("eins".into(), "zwei".into()));
        // moved to a folder that has one of the name: the next free name
        let there = put(&d.join("ziel/a.txt"), "drei");
        let r = work(vec![Job { what: What::Move(d.join("ziel")), files: vec![a.clone()] }], |_| {});
        assert_eq!(r[0].files, [(a.clone(), d.join("ziel/a (2).txt"))]);
        assert_eq!(read(&there), "drei");
        // and back again
        let u = Undo::of(&r);
        let r = work(u.jobs(), |_| {});
        assert_eq!(r[0].files[0].1, a);
        assert_eq!(read(&a), "eins");
        // another letter case is the same file
        let r = work(vec![Job { what: What::Rename(d.join("A.txt")), files: vec![a.clone()] }], |_| {});
        assert!(r[0].failed.is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn copies_and_moves_within_a_folder() {
        let d = util::test_dir("filing-copy");
        let _ = std::fs::remove_dir_all(&d);
        let a = put(&d.join("a.tar.gz"), "eins");
        let r = work(vec![Job { what: What::Copy(d.clone()), files: vec![a.clone()] }], |_| {});
        assert_eq!(r[0].files[0].1, d.join("a.tar (2).gz"));
        assert!(Undo::of(&r).is_empty());
        let r = work(vec![Job { what: What::Move(d.clone()), files: vec![a.clone()] }], |_| {});
        assert_eq!(r[0].failed.len(), 1);
        let r = work(vec![Job { what: What::Move(d.join("weg")), files: vec![a.clone()] }], |_| {});
        assert_eq!(r[0].failed.len(), 1);
        assert!(a.exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A note as Windows 10 and 11 write it.
    fn note(from: &str, at: u64) -> Vec<u8> {
        let w: Vec<u16> = from.encode_utf16().chain([0]).collect();
        let mut b = 2u64.to_le_bytes().to_vec();
        b.extend([0u8; 8]);
        b.extend(at.to_le_bytes());
        b.extend((w.len() as u32).to_le_bytes());
        b.extend(w.iter().flat_map(|c| c.to_le_bytes()));
        b
    }

    #[test]
    fn finds_what_was_deleted_then_in_the_bin() {
        let d = util::test_dir("filing-bin");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("S-1")).unwrap();
        for (id, from, at, what) in [("AAA", r"C:\Bilder\Käse.jpg", 10, "alt"), ("BBB", r"C:\Bilder\käse.jpg", 30, "neu"), ("CCC", r"C:\Bilder\Käse.jpg", 20, "mitte"), ("DDD", r"C:\Bilder\b.jpg", 20, "b")] {
            std::fs::write(d.join(format!("S-1/$I{id}.jpg")), note(from, at)).unwrap();
            std::fs::write(d.join(format!("S-1/$R{id}.jpg")), what).unwrap();
        }
        // a note whose file is gone, and rubbish, are passed over
        std::fs::write(d.join("S-1/$IEEE.jpg"), note(r"C:\Bilder\b.jpg", 15)).unwrap();
        std::fs::write(d.join("S-1/$IFFF.jpg"), [2, 0, 0]).unwrap();
        let all = read_bin(&d, 5).unwrap();
        let find = |p: &str, since| first_since(&all, Path::new(p), since).map(|f| read(&f.0));
        // the one deleted in that job, not one before and not one after
        assert_eq!(find(r"C:\Bilder\Käse.jpg", 15).as_deref(), Some("mitte"));
        assert_eq!(find(r"C:\Bilder\Käse.jpg", 5).as_deref(), Some("alt"));
        assert_eq!(find(r"C:\Bilder\Käse.jpg", 25).as_deref(), Some("neu"));
        assert_eq!(find(r"C:\Bilder\Käse.jpg", 31), None);
        assert_eq!(find(r"C:\Bilder\b.jpg", 5).as_deref(), Some("b"));
        assert_eq!(find(r"C:\Bilder\c.jpg", 5), None);
        // no bin there at all: nothing is in it
        assert!(read_bin(&d.join("fehlt"), 0).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_copy_broken_off_leaves_nothing() {
        let d = util::test_dir("filing-stop");
        let _ = std::fs::remove_dir_all(&d);
        let a = d.join("a.bin");
        std::fs::create_dir_all(d.join("ziel")).unwrap();
        std::fs::write(&a, vec![7u8; 3 << 20]).unwrap();
        let to = d.join("ziel/a.bin");
        let stop = AtomicBool::new(true);
        assert!(move_over(&a, &to, &stop).is_err());
        assert!(a.exists() && std::fs::read_dir(d.join("ziel")).unwrap().next().is_none());
        // and the whole way, also with a write-protected file
        stop.store(false, Ordering::Relaxed);
        set_read_only(&a, true);
        move_over(&a, &to, &stop).unwrap();
        assert!(!a.exists() && read_only(&to) && std::fs::metadata(&to).unwrap().len() == 3 << 20);
        assert_eq!(std::fs::read_dir(d.join("ziel")).unwrap().count(), 1);
        // a name taken is not written over
        let b = put(&d.join("b.bin"), "eins");
        assert!(move_over(&b, &to, &stop).is_err());
        assert_eq!(read(&b), "eins");
        // the old file held open by another program: it stays, and no second one is made
        use std::os::windows::fs::OpenOptionsExt;
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&b).unwrap();
        assert!(move_over(&b, &d.join("ziel/b.bin"), &stop).is_err());
        assert!(b.exists() && !d.join("ziel/b.bin").exists());
        drop(held);
        set_read_only(&to, false);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn many_go_to_the_bin_at_once_and_it_goes_on() {
        let d = util::test_dir("filing-many");
        let _ = std::fs::remove_dir_all(&d);
        let files: Vec<PathBuf> = (0..450).map(|i| put(&d.join(format!("{i}.txt")), "x")).collect();
        let (calls, signs) = (std::cell::Cell::new(0), std::cell::Cell::new(0));
        let r = work(vec![Job { what: What::Bin, files }], |f| {
            calls.set(calls.get() + 1);
            let before = util::GOING.load(Ordering::Relaxed);
            f.iter().for_each(|f| std::fs::remove_file(f).unwrap());
            std::thread::sleep(std::time::Duration::from_millis(800));
            signs.set(util::GOING.load(Ordering::Relaxed) - before);
        });
        // (one call, so Windows asks once)
        assert_eq!(calls.get(), 1);
        assert!(signs.get() > 0);
        assert_eq!((r[0].files.len(), r[0].failed.len()), (450, 0));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn only_old_half_copies_of_ours_go() {
        use std::os::windows::fs::FileTimesExt;
        let d = util::test_dir("filing-left");
        let _ = std::fs::remove_dir_all(&d);
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(90_000);
        for n in ["~12-0.gimbo-tmp", "~a-0.gimbo-tmp", "~12-0.jpg", "x.gimbo-tmp"] {
            let f = std::fs::File::create(put(&d.join(n), "x")).unwrap();
            f.set_times(std::fs::FileTimes::new().set_created(old)).unwrap();
        }
        put(&d.join("~13-0.gimbo-tmp"), "x");
        clean_left(&d);
        let mut left: Vec<String> = std::fs::read_dir(&d).unwrap().flatten().map(|f| util::file_name(&f.path())).collect();
        left.sort();
        assert_eq!(left, ["x.gimbo-tmp", "~12-0.jpg", "~13-0.gimbo-tmp", "~a-0.gimbo-tmp"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn only_what_is_certainly_gone_counts() {
        let d = util::test_dir("filing-gone");
        assert!(!gone(&put(&d.join("a"), "x")) && gone(&d.join("b")) && gone(&d.join("weg/c")));
        // a drive that is not there
        let l = (b'D'..=b'Z').rev().map(|l| format!("{}:\\", l as char)).find(|r| std::fs::metadata(r).is_err()).unwrap();
        assert!(!gone(&Path::new(&l).join("a.jpg")));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn what_no_bin_took_is_not_offered_back() {
        let f = |n: &str| (PathBuf::from(n), PathBuf::from(n));
        let done = Done { what: What::Bin, files: vec![f("a"), f("b")], failed: vec![], lost: vec!["a".into()], since: 7, again: Undo::default() };
        assert_eq!(Undo::of(&[done]).bin, [PathBuf::from("b")]);
    }

    #[test]
    fn the_older_note_format_too() {
        let mut b = 1u64.to_le_bytes().to_vec();
        b.extend([0u8; 16]);
        b.extend(r"D:\x.png".encode_utf16().chain([0, 7, 7]).flat_map(|c| c.to_le_bytes()));
        assert_eq!(deleted_from(&b), Some((PathBuf::from(r"D:\x.png"), 0)));
        assert_eq!(deleted_from(&[]), None);
        // a length that lies
        let mut b = note("C:\\a", 0);
        b[24] = 255;
        b[27] = 255;
        assert_eq!(deleted_from(&b), None);
    }

    #[test]
    fn an_undo_that_failed_is_kept() {
        let d = util::test_dir("filing-again");
        let _ = std::fs::remove_dir_all(&d);
        let now = put(&d.join("ziel/a.txt"), "eins");
        // (where it was, a file has the folder's name now)
        let before = put(&d.join("weg"), "x").join("a.txt");
        let u = Undo { moved: vec![(now.clone(), before.clone()), (d.join("fort.txt"), d.join("b.txt"))], ..Default::default() };
        let r = work(u.jobs(), |_| {});
        // the one that is gone altogether is not asked for again
        assert_eq!(Undo::of(&r).moved, [(now, before)]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn names_windows_refuses() {
        for n in ["", "  ", "a/b", "a:b", "ende.", "ende ", "con", "Com1.jpg", "nul.txt"] {
            assert!(bad_name(n).is_some(), "{n:?}");
        }
        for n in ["a", "Abendrot am See.jpg", "conny", "com10", ".htaccess", "Ünïcode 😀"] {
            assert!(bad_name(n).is_none(), "{n:?}");
        }
        assert!(bad_name(&"x".repeat(256)).is_some());
    }
}
