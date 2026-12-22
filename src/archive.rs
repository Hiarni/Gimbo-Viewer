//! Archives and comics: unpacked once by Windows' own tar into the cache, then
//! browsed like a folder. A second opening of the same archive is instant.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::media::{self, Entry, Kind};
use crate::util;

pub const ARCHIVE: &[&str] = &["zip", "cbz", "7z", "cb7", "rar", "cbr", "tar", "cbt", "tgz", "tbz", "tbz2", "txz", "epub", "cab", "lzh", "lha", "xar"];

/// Comics and e-books: only their pictures are of interest.
fn pictures_only(archive: &Path) -> bool {
    matches!(util::ext_lower(archive).as_str(), "cbz" | "cb7" | "cbr" | "cbt" | "epub")
}

/// Where this archive (in this version of it) is unpacked.
pub fn cache_for(archive: &Path) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let md = std::fs::metadata(archive).ok();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    archive.to_string_lossy().to_lowercase().hash(&mut h);
    md.as_ref().map(|m| m.len()).hash(&mut h);
    md.and_then(|m| m.modified().ok()).hash(&mut h);
    util::cache_dir().join("archive").join(format!("{:016x}", h.finish()))
}

pub type Done = (PathBuf, Result<PathBuf, String>);

/// More than this unpacked is not a comic or a photo set to look through, and it would fill the
/// cache; the drive keeps at least `KEEP_FREE` besides.
const MAX_UNPACKED: u64 = 4 << 30;
const KEEP_FREE: u64 = 2 << 30;

/// Bytes an archive unpacks to, from a `tar -tv` list (the fifth column is the size).
fn listed_size(list: &str) -> u64 {
    list.lines().filter_map(|l| l.split_whitespace().nth(4)?.parse::<u64>().ok()).fold(0, u64::saturating_add)
}

/// The name of a list entry (after mode, links, owner, group, size and the three date fields).
fn listed_name(line: &str) -> Option<&str> {
    let mut rest = line;
    for _ in 0..8 {
        rest = rest.trim_start();
        rest = &rest[rest.find(char::is_whitespace)?..];
    }
    rest.strip_prefix(' ').filter(|n| !n.is_empty())
}

/// Whether every ordinary file in the list (not folders or links) came out into `dir` whole: a
/// file cut off while it was written (the network dropped out) is shorter; one tar could not
/// write at all (a password) stays empty.
fn came_out_whole(list: &str, dir: &Path) -> bool {
    list.lines().filter(|l| l.starts_with('-')).all(|l| {
        let size = l.split_whitespace().nth(4).and_then(|n| n.parse::<u64>().ok());
        match (size, listed_name(l)) {
            (Some(size), Some(name)) => std::fs::metadata(dir.join(name)).is_ok_and(|m| m.len() == size || m.len() == 0),
            _ => false,
        }
    })
}

fn unreadable() -> String {
    util::tx("Das Archiv lässt sich nicht lesen", "The archive cannot be read").to_string()
}

/// What an archive unpacks to, from its own list. Every archive is listed, whatever its first
/// bytes look like: a few KB can unpack to many GB (a zip can carry "ustar" where a tar has it,
/// a tar can hold sparse entries); a plain tar lists quickly, header to header.
/// The size unpacked, and when the whole archive could be listed (else it is cut off or
/// damaged after what was listed) the list.
fn unpacked_size(archive: &Path) -> Result<(u64, Option<String>), String> {
    // a broken archive unpacks what comes before the damage: count that; one that lists
    // nothing at all is not unpacked blind (it could be any size)
    let Some((list, whole)) = util::tar_list(archive) else { return Err(unreadable()) };
    if !whole && list.trim().is_empty() {
        return Err(unreadable());
    }
    Ok((listed_size(&list), whole.then_some(list)))
}

/// All archives in the cache together: the oldest give way past this.
const MAX_CACHE: u64 = 8 << 30;

/// Whether the archive may be unpacked (and, listed whole, its list), or why not:
/// too large for the cache or the drive. Older archives in the cache make room first (`keep`
/// is this one's own folder).
fn may_unpack(archive: &Path, keep: &Path) -> Result<Option<String>, String> {
    let (size, whole) = unpacked_size(archive)?;
    if size <= MAX_UNPACKED {
        make_room(&util::cache_dir().join("archive"), size, keep, MAX_CACHE);
    }
    let free = util::free_bytes(&util::cache_dir()).unwrap_or(u64::MAX);
    if size <= MAX_UNPACKED && size.saturating_add(KEEP_FREE) <= free {
        return Ok(whole);
    }
    Err(format!(
        "{} ({} {}, {} {})",
        util::tx("Das Archiv ist zu groß zum Durchblättern", "The archive is too large to browse"),
        util::fmt_bytes(size),
        util::tx("entpackt", "unpacked"),
        util::fmt_bytes(free),
        util::tx("frei", "free"),
    ))
}

/// Removes the archives used longest ago until `need` more fits under `cap`. One used in the
/// last ten minutes stays (another window may be showing it).
fn make_room(root: &Path, need: u64, keep: &Path, cap: u64) {
    let Ok(rd) = std::fs::read_dir(root) else { return };
    let recent = std::time::SystemTime::now() - std::time::Duration::from_secs(600);
    let mut done: Vec<(std::time::SystemTime, u64, PathBuf)> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p != keep)
        .filter_map(|p| {
            let mark = [DONE, PARTIAL].iter().map(|m| p.join(m)).find(|m| m.exists())?;
            let used = std::fs::metadata(&mark).and_then(|m| m.modified()).ok()?;
            // the size noted when it was unpacked (walking every archive would take seconds)
            let size = std::fs::read_to_string(&mark).ok().and_then(|t| t.trim().parse().ok()).unwrap_or_else(|| dir_size(&p));
            Some((used, size, p))
        })
        .collect();
    let mut total: u64 = done.iter().map(|d| d.1).sum();
    done.sort_by_key(|d| d.0);
    for (used, n, p) in done {
        if total.saturating_add(need) <= cap {
            break;
        }
        if used > recent {
            continue;
        }
        if std::fs::remove_dir_all(&p).is_ok() {
            total -= n;
        }
    }
}

fn dir_size(dir: &Path) -> u64 {
    let mut n = 0u64;
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            match e.metadata() {
                Ok(m) if m.is_dir() => todo.push(e.path()),
                Ok(m) => n = n.saturating_add(m.len()),
                Err(_) => {}
            }
        }
    }
    n
}

/// The newest unpacking asked for in this window: an older one still running stops (paging
/// through a folder of comics would otherwise unpack every one passed in full).
static LATEST: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Something else is shown: an unpacking still running is not wanted any more.
pub fn stop() {
    LATEST.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// tar into `dest` while this unpacking is the newest; None once a newer one stopped it.
fn untar_while_wanted(archive: &Path, dest: &Path, run: u32) -> Option<bool> {
    let Ok(mut child) = util::tar().arg("-xf").arg(archive).arg("-C").arg(dest).stderr(std::process::Stdio::null()).spawn() else { return Some(false) };
    util::end_with_us(&child);
    loop {
        match child.try_wait() {
            Ok(Some(s)) => return Some(s.success()),
            Ok(None) => {}
            Err(_) => return Some(false),
        }
        if LATEST.load(std::sync::atomic::Ordering::Relaxed) != run {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Unpacks in the background; the window hears of it through `msg`.
pub fn unpack(archive: PathBuf, out: Sender<Done>, hwnd: HWND, msg: u32) {
    let h = hwnd.0 as isize;
    // the newest from now on: one still running stops (also the same archive, → and back)
    let run = LATEST.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
    std::thread::Builder::new()
        .name("archive".into())
        .spawn(move || {
            let dir = cache_for(&archive);
            let mark = dir.join(DONE);
            let listed = if mark.exists() { Ok(None) } else { may_unpack(&archive, &dir) };
            let r = if mark.exists() {
                // used now: the cleanup at the start (running at the same moment) leaves it
                touch(&dir);
                Ok(dir)
            } else if let Err(why) = listed {
                Err(why)
            } else {
                let listed = listed.unwrap_or(None);
                // into a folder of this unpacking's own, which takes the shared name only when
                // complete: another window, or this one opening the archive again meanwhile
                // (→ and back), never sees or removes a half
                let work = dir.with_extension(format!("part{}-{run}", std::process::id()));
                let _ = std::fs::remove_dir_all(&work);
                let _ = std::fs::create_dir_all(&work);
                let t = util::now();
                // stopped for a newer one: nobody waits for this result any more
                let Some(untarred) = untar_while_wanted(&archive, &work, run) else {
                    let _ = std::fs::remove_dir_all(&work);
                    util::trace("Archiv: Entpacken abgebrochen, ein anderes wird gezeigt");
                    return;
                };
                // tar also fails for entries it cannot write (a link to nothing): complete when
                // every file listed came out all the same (not so when the network dropped out
                // while unpacking, after the list was read whole)
                let got = walk(&work, &archive).first().is_some();
                let complete = untarred || (got && listed.as_deref().is_some_and(|l| came_out_whole(l, &work)));
                // this window's own: another one may be showing its own part of the archive
                let partial = dir.with_extension(format!("partial{}", std::process::id()));
                if !complete && got {
                    // cut off (a network drive dropped out): its first pictures are shown this
                    // once, in a folder without the mark, so the next opening unpacks it again
                    // instead of taking the part for the whole
                    let _ = std::fs::remove_dir_all(&partial);
                    let _ = std::fs::write(work.join(PARTIAL), dir_size(&work).to_string());
                    let shown = if std::fs::rename(&work, &partial).is_ok() { partial } else { work };
                    util::trace("Archiv nur teilweise entpackt");
                    Ok(shown)
                } else if complete {
                    let _ = std::fs::remove_dir_all(&partial);
                    let _ = std::fs::write(work.join(DONE), dir_size(&work).to_string());
                    if !mark.exists() {
                        let _ = std::fs::remove_dir_all(&dir);
                        let _ = std::fs::rename(&work, &dir);
                    }
                    // still here when another window was done first
                    let _ = std::fs::remove_dir_all(&work);
                    util::trace(&format!("Archiv entpackt in {:.0} ms", (util::now() - t) * 1000.0));
                    if mark.exists() { Ok(dir) } else { Err(util::tx("Das Archiv lässt sich nicht im Zwischenspeicher ablegen", "The archive cannot be put in the cache").to_string()) }
                } else {
                    let _ = std::fs::remove_dir_all(&work);
                    Err(util::tx(
                        "Das Archiv lässt sich nicht entpacken (beschädigt, mit Kennwort oder in einem Format, das Windows nicht kennt)",
                        "The archive cannot be unpacked (damaged, protected by a password, or in a format Windows does not know)",
                    )
                    .to_string())
                }
            };
            let _ = out.send((archive, r));
            unsafe {
                let _ = PostMessageW(Some(HWND(h as *mut _)), msg, WPARAM(0), LPARAM(0));
            }
        })
        .ok();
}

/// Everything viewable inside, in the order of the archive's folders and names.
pub fn walk(dir: &Path, archive: &Path) -> Vec<Entry> {
    let only_pics = pictures_only(archive);
    let mut found: Vec<(Vec<u16>, Entry)> = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name == "__MACOSX" || name.eq_ignore_ascii_case("thumbs.db") {
                continue;
            }
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let entry = media::entry_for(&p);
            // (an entry tar could not read, one with a password, is left empty)
            if entry.size == 0 {
                continue;
            }
            let keep = if only_pics { entry.kind.is_image() } else { entry.kind != Kind::Other };
            if keep && found.len() < 20_000 {
                let rel = p.strip_prefix(dir).unwrap_or(&p).to_string_lossy().to_lowercase();
                found.push((util::wide(rel), entry));
            }
        }
    }
    found.sort_by(|a, b| util::cmp_logical(&a.0, &b.0));
    found.into_iter().map(|(_, e)| e).collect()
}

/// Unpacked archives not opened for three days go away.
pub fn cleanup() {
    std::thread::Builder::new()
        .name("archive-cleanup".into())
        .spawn(|| {
            let Ok(rd) = std::fs::read_dir(util::cache_dir().join("archive")) else { return };
            let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3 * 24 * 3600);
            for e in rd.flatten() {
                if stale(&e.path(), old) {
                    let _ = std::fs::remove_dir_all(e.path());
                }
            }
        })
        .ok();
}

/// Not used since `old`: by the mark of the last opening, or (while another window still
/// unpacks, or after a crash in the middle) by the folder's own last change.
fn stale(dir: &Path, old: std::time::SystemTime) -> bool {
    let changed = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    changed(&dir.join(DONE)).or_else(|| changed(&dir.join(PARTIAL))).or_else(|| changed(dir)).is_none_or(|t| t < old)
}

/// The mark of a whole unpacked archive (it holds the size unpacked), and of a part of one.
const DONE: &str = ".gimbo-done";
const PARTIAL: &str = ".gimbo-partial";

/// Opening or reading counts as use (for the cleanup and for making room).
pub fn touch(dir: &Path) {
    for m in [DONE, PARTIAL] {
        if let Ok(f) = std::fs::File::options().write(true).open(dir.join(m)) {
            let _ = f.set_modified(std::time::SystemTime::now());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unpacking_now_is_not_stale() {
        let d = std::env::temp_dir().join("gimbo-stale-test");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3 * 24 * 3600);
        // just begun (no mark yet): stays
        assert!(!stale(&d, old));
        // done and used: stays; and everything counts as old against a later day
        std::fs::write(d.join(DONE), b"1").unwrap();
        touch(&d);
        assert!(!stale(&d, old));
        assert!(stale(&d, std::time::SystemTime::now() + std::time::Duration::from_secs(60)));
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn files_from_the_list() {
        let list = "-rw-r--r--  0 0      0        3000 Jan 01  1970 01.jpg\nhrw-r--r--  0 0      0           0 Jan 01  1970 link.jpg link to fehlt.jpg\ndrwxr-xr-x  0 0      0           0 Dez 24 12:00 sub/\n-rw-r--r--  0 0      0           4 Dez 24 12:00 sub/zwei  Seiten.jpg\n";
        assert_eq!(listed_name(list.lines().next().unwrap()), Some("01.jpg"));
        assert_eq!(listed_name(list.lines().nth(3).unwrap()), Some("sub/zwei  Seiten.jpg"));
        let d = std::env::temp_dir().join("gimbo-files-in");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("sub")).unwrap();
        // a page missing (the network dropped out before it): not whole
        std::fs::write(d.join("01.jpg"), vec![1u8; 3000]).unwrap();
        assert!(!came_out_whole(list, &d));
        // cut off while written: not whole
        std::fs::write(d.join("sub").join("zwei  Seiten.jpg"), b"ab").unwrap();
        assert!(!came_out_whole(list, &d));
        // all there (the link tar could not make does not count)
        std::fs::write(d.join("sub").join("zwei  Seiten.jpg"), b"abcd").unwrap();
        assert!(came_out_whole(list, &d));
        // one tar could not write at all stays empty: whole
        std::fs::write(d.join("01.jpg"), b"").unwrap();
        assert!(came_out_whole(list, &d));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn sizes_from_the_list() {
        let list = "-rw-rw-r--  0 0      0           6 Dez 21 11:03 sub dir/a.txt\ndrwxr-xr-x  0 0      0           0 Dez 21 11:03 sub dir/\n-rw-rw-r--  0 0      0      123456 Dez 21 11:03 a b.bin\n";
        assert_eq!(listed_size(list), 123_462);
        assert_eq!(listed_size(""), 0);
    }
    #[test]
    fn broken_archive_keeps_its_limit() {
        // a big file first, then garbage: tar fails, but the list still names the big file
        let d = std::env::temp_dir().join("gimbo-broken-archive");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut t = Vec::new();
        let mut head = [0u8; 512];
        head[..7].copy_from_slice(b"big.bin");
        head[100..108].copy_from_slice(b"0000644\0");
        // size 8 GB in octal (base-256 is not needed below 8^11)
        head[124..136].copy_from_slice(b"77777777777\0");
        head[156] = b'0';
        head[257..263].copy_from_slice(b"ustar\0");
        head[263..265].copy_from_slice(b"00");
        head[148..156].copy_from_slice(b"        ");
        let sum: u32 = head.iter().map(|&b| b as u32).sum();
        head[148..155].copy_from_slice(format!("{sum:06o}\0").as_bytes());
        t.extend_from_slice(&head);
        t.extend_from_slice(&[0x55; 4096]);
        let p = d.join("kaputt.zip.tar");
        std::fs::write(&p, &t).unwrap();
        let (list, whole) = util::tar_list(&p).unwrap();
        assert!(!whole, "{list}");
        assert!(listed_size(&list) > MAX_UNPACKED, "{list}");
        // nothing readable at all: not unpacked
        let junk = d.join("muell.zip");
        std::fs::write(&junk, [0x13u8; 2048]).unwrap();
        assert!(may_unpack(&junk, &d).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn packed_tar_is_listed_not_guessed() {
        // no archive stands in with its own size: a packed one (whatever its name) or a zip that
        // carries "ustar" where a tar has it is listed; a few KB can unpack to many GB
        let d = std::env::temp_dir().join("gimbo-packed-tar");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let text: String = (0..400).map(|i| format!("{i} ")).collect();
        std::fs::write(d.join("a.txt"), text).unwrap();
        std::fs::write(d.join("big.bin"), vec![0u8; 3_000_000]).unwrap();
        let ok = |args: &[&str]| util::tar().current_dir(&d).args(args).status().is_ok_and(|s| s.success());
        assert!(ok(&["-cf", "plain.tar", "a.txt"]));
        assert!(ok(&["-czf", "packed.tar", "a.txt", "big.bin"]));
        assert!(ok(&["--format", "zip", "-cf", "t.cbz", "a.txt", "big.bin"]));
        // the tar's mark, where a plain tar has it (the list still comes from the central directory)
        let mut z = std::fs::read(d.join("t.cbz")).unwrap();
        z[257..262].copy_from_slice(b"ustar");
        std::fs::write(d.join("t.cbz"), &z).unwrap();
        for name in ["packed.tar", "t.cbz"] {
            let p = d.join(name);
            let own = std::fs::metadata(&p).unwrap().len();
            let (n, whole) = unpacked_size(&p).unwrap();
            assert!(whole.is_some());
            assert!(own < 100_000 && n >= 3_000_000, "{name}: {own} -> {n}");
        }
        let (n, files) = unpacked_size(&d.join("plain.tar")).unwrap();
        assert_eq!(n, 1490);
        assert!(files.is_some());
        // a packed one that lists fine and is small enough is unpacked
        assert!(may_unpack(&d.join("packed.tar"), &d).is_ok());
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn opened_twice_at_once_unpacks_whole() {
        // → and back while it unpacks: two unpackings of the same archive in one window
        let _one = UNPACKING.lock().unwrap_or_else(|e| e.into_inner());
        let d = std::env::temp_dir().join("gimbo-twice");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        for i in 0..40 {
            std::fs::write(d.join(format!("{i:02}.txt")), vec![b'a' + (i % 26) as u8; 200_000]).unwrap();
        }
        let ok = util::tar().current_dir(&d).args(["--format", "zip", "-cf", "t.cbz", "*.txt"]).status().is_ok_and(|s| s.success())
            || util::tar().current_dir(&d).arg("--format").arg("zip").arg("-cf").arg("t.cbz").args((0..40).map(|i| format!("{i:02}.txt"))).status().is_ok_and(|s| s.success());
        assert!(ok);
        let arc = d.join("t.cbz");
        let _ = std::fs::remove_dir_all(cache_for(&arc));
        let (tx, rx) = std::sync::mpsc::channel();
        unpack(arc.clone(), tx.clone(), HWND(std::ptr::null_mut()), 0);
        unpack(arc.clone(), tx, HWND(std::ptr::null_mut()), 0);
        // the first may be stopped for the second (then it says nothing); whatever comes is whole
        let mut got = 0;
        while let Ok((_, r)) = rx.recv_timeout(std::time::Duration::from_secs(if got == 0 { 60 } else { 5 })) {
            let dir = r.unwrap();
            let n = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "txt")).count();
            assert_eq!(n, 40);
            got += 1;
        }
        assert!(got >= 1);
        let _ = std::fs::remove_dir_all(cache_for(&arc));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The tests that unpack share which unpacking is the newest: one at a time.
    static UNPACKING: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn moving_on_stops_the_unpacking() {
        let _one = UNPACKING.lock().unwrap_or_else(|e| e.into_inner());
        let d = std::env::temp_dir().join("gimbo-stop-unpack");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("in")).unwrap();
        // many small files: tar takes seconds for them
        for i in 0..4000 {
            std::fs::write(d.join("in").join(format!("{i:05}.jpg")), b"x").unwrap();
        }
        assert!(util::tar().current_dir(d.join("in")).args(["--format", "zip", "-cf", "../viele.cbz", "."]).status().is_ok_and(|s| s.success()));
        let arc = d.join("viele.cbz");
        let dir = cache_for(&arc);
        let _ = std::fs::remove_dir_all(&dir);
        let (tx, rx) = std::sync::mpsc::channel();
        unpack(arc.clone(), tx, HWND(std::ptr::null_mut()), 0);
        std::thread::sleep(std::time::Duration::from_millis(400));
        // something else is shown: nothing comes back, nothing is left behind
        stop();
        assert!(rx.recv_timeout(std::time::Duration::from_secs(15)).is_err());
        let parent = dir.parent().unwrap();
        let name = dir.file_name().unwrap().to_string_lossy().into_owned();
        let left = std::fs::read_dir(parent).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with(&name)).count();
        assert_eq!(left, 0);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn cut_off_archive_is_not_kept_as_whole() {
        let _one = UNPACKING.lock().unwrap_or_else(|e| e.into_inner());
        let d = std::env::temp_dir().join("gimbo-cut-off");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("in")).unwrap();
        for i in 0..10 {
            std::fs::write(d.join("in").join(format!("{i:02}.jpg")), vec![b'j'; 50_000]).unwrap();
        }
        assert!(util::tar().current_dir(d.join("in")).args(["-cf", "../ganz.cbt", "."]).status().is_ok_and(|s| s.success()));
        // the network drive dropped out after half of it
        let all = std::fs::read(d.join("ganz.cbt")).unwrap();
        let arc = d.join("halb.cbt");
        std::fs::write(&arc, &all[..all.len() / 2]).unwrap();
        let dir = cache_for(&arc);
        let _ = std::fs::remove_dir_all(&dir);
        for _ in 0..2 {
            let (tx, rx) = std::sync::mpsc::channel();
            unpack(arc.clone(), tx, HWND(std::ptr::null_mut()), 0);
            let (_, r) = rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap();
            let shown = r.unwrap();
            // shown, but not as the archive: the next opening tries again
            assert_ne!(shown, dir);
            assert!(!shown.join(".gimbo-done").exists());
            let n = walk(&shown, &arc).len();
            assert!((1..10).contains(&n), "{n}");
            assert!(!dir.exists());
        }
        let _ = std::fs::remove_dir_all(dir.with_extension(format!("partial{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A tar entry (ustar) named `name` holding `data`, or (`link`) a hard link to that name.
    fn tar_entry(name: &str, data: &[u8], link: Option<&str>) -> Vec<u8> {
        let mut head = [0u8; 512];
        head[..name.len()].copy_from_slice(name.as_bytes());
        head[100..108].copy_from_slice(b"0000644\0");
        head[124..136].copy_from_slice(format!("{:011o}\0", data.len()).as_bytes());
        head[136..148].copy_from_slice(b"00000000000\0");
        head[156] = if link.is_some() { b'1' } else { b'0' };
        if let Some(l) = link {
            head[157..157 + l.len()].copy_from_slice(l.as_bytes());
        }
        head[257..263].copy_from_slice(b"ustar\0");
        head[263..265].copy_from_slice(b"00");
        head[148..156].copy_from_slice(b"        ");
        let sum: u32 = head.iter().map(|&b| b as u32).sum();
        head[148..155].copy_from_slice(format!("{sum:06o}\0").as_bytes());
        let mut v = head.to_vec();
        v.extend_from_slice(data);
        v.resize(v.len().div_ceil(512) * 512, 0);
        v
    }

    #[test]
    fn one_entry_tar_cannot_write_keeps_the_archive_whole() {
        let _one = UNPACKING.lock().unwrap_or_else(|e| e.into_inner());
        let d = std::env::temp_dir().join("gimbo-bad-name");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        // a link to a file that is not there: tar fails for it, the pages are all there
        let mut t = Vec::new();
        t.extend(tar_entry("01.jpg", &[b'j'; 3000], None));
        t.extend(tar_entry("link.jpg", &[], Some("fehlt.jpg")));
        t.extend(tar_entry("02.jpg", &[b'j'; 3000], None));
        t.extend([0u8; 1024]);
        let arc = d.join("comic.cbt");
        std::fs::write(&arc, &t).unwrap();
        let dir = cache_for(&arc);
        let _ = std::fs::remove_dir_all(&dir);
        let (tx, rx) = std::sync::mpsc::channel();
        unpack(arc.clone(), tx, HWND(std::ptr::null_mut()), 0);
        let (_, r) = rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap();
        // kept as the archive (not unpacked again at every opening), with its size noted
        assert_eq!(r.unwrap(), dir);
        assert!(walk(&dir, &arc).len() >= 2);
        let noted: u64 = std::fs::read_to_string(dir.join(DONE)).unwrap().trim().parse().unwrap();
        assert!(noted >= 6000, "{noted}");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn oldest_archives_make_room() {
        let root = std::env::temp_dir().join("gimbo-make-room");
        let _ = std::fs::remove_dir_all(&root);
        let day = std::time::Duration::from_secs(24 * 3600);
        let now = std::time::SystemTime::now();
        for (name, age, size) in [("alt", 3, 600usize), ("mittel", 2, 600), ("neu", 0, 600), ("dieses", 5, 600)] {
            let d = root.join(name);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("seite.jpg"), vec![0u8; size]).unwrap();
            let f = std::fs::File::create(d.join(".gimbo-done")).unwrap();
            f.set_modified(now - day * age).unwrap();
        }
        // half done (no mark): another window is unpacking it
        std::fs::create_dir_all(root.join("halb.part1-1")).unwrap();
        // 1800 bytes in the others, 900 more wanted under 1900: the oldest go first, the one
        // being opened and the one used just now stay
        make_room(&root, 900, &root.join("dieses"), 1900);
        let left: Vec<bool> = ["alt", "mittel", "neu", "dieses", "halb.part1-1"].iter().map(|n| root.join(n).exists()).collect();
        assert_eq!(left, [false, false, true, true, true]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn same_archive_same_place() {
        let p = std::env::temp_dir().join("gimbo-test-archive.zip");
        std::fs::write(&p, b"x").unwrap();
        assert_eq!(cache_for(&p), cache_for(&p));
        let _ = std::fs::remove_file(&p);
    }
}
