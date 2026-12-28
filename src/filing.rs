//! Moving, copying, renaming and deleting files, and taking it back. The work is done on a
//! worker (a file on another drive or a NAS takes seconds); the window hears of it in `filed`.

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS, ERROR_SHARING_VIOLATION};
use windows::Win32::Storage::FileSystem::{COPY_FILE_FAIL_IF_EXISTS, CopyFileExW, MOVE_FILE_FLAGS, MOVEFILE_COPY_ALLOWED, MOVEFILE_WRITE_THROUGH, MoveFileExW};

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
    /// when it was begun
    pub since: u64,
    /// what of an undo did not work and may still: kept for the next Ctrl+Z
    pub again: Undo,
}

/// Now, as Windows notes the time of a deletion; a moment earlier, to be sure.
pub fn since_now() -> u64 {
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    116_444_736_000_000_000 + (unix.as_nanos() / 100) as u64 - 20_000_000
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
                    u.bin.extend(d.files.iter().map(|f| f.0.clone()));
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
            let mut d = Done { what: j.what, files: Vec::new(), failed: Vec::new(), since: since_now(), again: Undo::default() };
            if d.what == What::Bin {
                bin(&j.files);
                for f in j.files {
                    // (asked for each: Windows says only "all of it" or "not all of it")
                    if std::fs::symlink_metadata(&f).is_ok() {
                        d.failed.push((f, tx("nicht gelöscht", "not deleted").into()));
                    } else {
                        d.files.push((f.clone(), f));
                    }
                }
                return d;
            }
            for f in j.files {
                let r = match &d.what {
                    What::Rename(to) => move_file(&f, to).map(|_| to.clone()),
                    What::Move(dir) => into(&f, dir, true),
                    What::Copy(dir) => into(&f, dir, false),
                    What::Back(to) => back(&f, to),
                    What::Restore(since) => restore(&f, *since),
                    What::Bin => unreachable!(),
                };
                match r {
                    Ok(to) => d.files.push((f, to)),
                    Err(e) => {
                        match &d.what {
                            What::Back(before) if std::fs::symlink_metadata(&f).is_ok() => d.again.moved.push((f.clone(), before.clone())),
                            What::Restore(since) if deleted(&f, *since).is_some() => {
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

fn why(e: &windows::core::Error) -> String {
    let c = e.code();
    if c == ERROR_ALREADY_EXISTS.to_hresult() || c == ERROR_FILE_EXISTS.to_hresult() {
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

/// Moves a file, never over another one (`std::fs::rename` would replace it).
fn move_raw(from: &Path, to: &Path) -> windows::core::Result<()> {
    let (a, b) = (WStr::new(from), WStr::new(to));
    // (another letter case of the same name is no other file)
    let flags: MOVE_FILE_FLAGS = MOVEFILE_COPY_ALLOWED | MOVEFILE_WRITE_THROUGH;
    tries(|| unsafe { MoveFileExW(a.p(), b.p(), flags) })
}

fn move_file(from: &Path, to: &Path) -> Result<(), String> {
    move_raw(from, to).map_err(|e| why(&e))
}

fn copy_raw(from: &Path, to: &Path) -> windows::core::Result<()> {
    let (a, b) = (WStr::new(from), WStr::new(to));
    tries(|| unsafe { CopyFileExW(a.p(), b.p(), None, None, None, COPY_FILE_FAIL_IF_EXISTS) })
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
        free_name(dir, name, |to| copy_raw(f, to))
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

/// The newest deleted file that was at `path`: its contents (`$R…`) and its note (`$I…`).
fn in_bin(bins: &Path, path: &Path, since: u64) -> Option<(PathBuf, PathBuf)> {
    let mut notes: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    // a folder for each user; those of others cannot be read
    for user in std::fs::read_dir(bins).ok()?.flatten() {
        let Ok(files) = std::fs::read_dir(user.path()) else { continue };
        for f in files.flatten() {
            if f.file_name().to_string_lossy().starts_with("$I") {
                let t = f.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                notes.push((t, f.path()));
            }
        }
    }
    notes.sort_by(|a, b| b.0.cmp(&a.0));
    let want = path.to_string_lossy().to_lowercase();
    notes.into_iter().take(5000).find_map(|(_, note)| {
        let (from, at) = deleted_from(&std::fs::read(&note).ok()?)?;
        let name = note.file_name()?.to_string_lossy().replacen("$I", "$R", 1);
        let data = note.with_file_name(name);
        (at >= since && from.to_string_lossy().to_lowercase() == want && data.is_file()).then_some((data, note))
    })
}

fn deleted(path: &Path, since: u64) -> Option<(PathBuf, PathBuf)> {
    let root = path.ancestors().last().filter(|r| r.has_root())?;
    in_bin(&root.join("$Recycle.Bin"), path, since)
}

fn restore(path: &Path, since: u64) -> Result<PathBuf, String> {
    let (data, note) = deleted(path, since).ok_or_else(|| tx("nicht mehr im Papierkorb", "no longer in the recycle bin").to_string())?;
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
    fn note(from: &str) -> Vec<u8> {
        let w: Vec<u16> = from.encode_utf16().chain([0]).collect();
        let mut b = 2u64.to_le_bytes().to_vec();
        b.extend([0u8; 16]);
        b.extend((w.len() as u32).to_le_bytes());
        b.extend(w.iter().flat_map(|c| c.to_le_bytes()));
        b
    }

    #[test]
    fn finds_the_newest_of_a_name_in_the_bin() {
        let d = util::test_dir("filing-bin");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("S-1")).unwrap();
        for (id, from, what) in [("AAA", r"C:\Bilder\Käse.jpg", "alt"), ("BBB", r"C:\Bilder\käse.jpg", "neu"), ("CCC", r"C:\Bilder\b.jpg", "b")] {
            std::fs::write(d.join(format!("S-1/$I{id}.jpg")), note(from)).unwrap();
            std::fs::write(d.join(format!("S-1/$R{id}.jpg")), what).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        // a note whose file is gone, and rubbish, are passed over
        std::fs::write(d.join("S-1/$IDDD.jpg"), note(r"C:\Bilder\b.jpg")).unwrap();
        std::fs::write(d.join("S-1/$IEEE.jpg"), [2, 0, 0]).unwrap();
        let (data, n) = in_bin(&d, Path::new(r"C:\Bilder\Käse.jpg"), 0).unwrap();
        assert_eq!(read(&data), "neu");
        assert!(n.ends_with("$IBBB.jpg"));
        assert_eq!(read(&in_bin(&d, Path::new(r"C:\Bilder\b.jpg"), 0).unwrap().0), "b");
        assert!(in_bin(&d, Path::new(r"C:\Bilder\c.jpg"), 0).is_none());
        // deleted before: another file of that name
        assert!(in_bin(&d, Path::new(r"C:\Bilder\Käse.jpg"), 1).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_older_note_format_too() {
        let mut b = 1u64.to_le_bytes().to_vec();
        b.extend([0u8; 16]);
        b.extend(r"D:\x.png".encode_utf16().chain([0, 7, 7]).flat_map(|c| c.to_le_bytes()));
        assert_eq!(deleted_from(&b), Some((PathBuf::from(r"D:\x.png"), 0)));
        assert_eq!(deleted_from(&[]), None);
        // a length that lies
        let mut b = note("C:\\a");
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
