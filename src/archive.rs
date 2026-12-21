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

/// Unpacks in the background; the window hears of it through `msg`.
pub fn unpack(archive: PathBuf, out: Sender<Done>, hwnd: HWND, msg: u32) {
    let h = hwnd.0 as isize;
    std::thread::Builder::new()
        .name("archive".into())
        .spawn(move || {
            let dir = cache_for(&archive);
            let mark = dir.join(".gimbo-done");
            let r = if mark.exists() {
                Ok(dir)
            } else {
                let _ = std::fs::remove_dir_all(&dir);
                let _ = std::fs::create_dir_all(&dir);
                let t = util::now();
                if util::untar(&archive, &dir) || walk(&dir, &archive).first().is_some() {
                    // (a damaged archive may still give its first pictures)
                    let _ = std::fs::write(&mark, b"");
                    util::trace(&format!("Archiv entpackt in {:.0} ms", (util::now() - t) * 1000.0));
                    Ok(dir)
                } else {
                    let _ = std::fs::remove_dir_all(&dir);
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
                let mark = e.path().join(".gimbo-done");
                let used = std::fs::metadata(&mark).and_then(|m| m.modified()).ok();
                if used.is_none_or(|t| t < old) {
                    let _ = std::fs::remove_dir_all(e.path());
                }
            }
        })
        .ok();
}

/// Opening counts as use (for the cleanup).
pub fn touch(dir: &Path) {
    let _ = std::fs::write(dir.join(".gimbo-done"), b"");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_archive_same_place() {
        let p = std::env::temp_dir().join("gimbo-test-archive.zip");
        std::fs::write(&p, b"x").unwrap();
        assert_eq!(cache_for(&p), cache_for(&p));
        let _ = std::fs::remove_file(&p);
    }
}
