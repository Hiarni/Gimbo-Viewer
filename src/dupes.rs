//! Finding files that are the same: by size first (free), then the first 64 KB, then the
//! whole content (SHA-256). Only what could still be equal is read.

use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Groups of equal files, the largest waste first.
pub type Found = Vec<Vec<PathBuf>>;

/// Searches on a worker; `stop` ends it early (nothing is sent then), `id` comes back with
/// the result so an answer to an earlier search is not taken for the newest.
pub fn find(files: Vec<(PathBuf, u64)>, stop: Arc<AtomicBool>, id: u64, out: Sender<(u64, Found)>, hwnd: HWND, msg: u32) {
    let h = hwnd.0 as isize;
    std::thread::Builder::new()
        .name("dupes".into())
        .spawn(move || {
            let t = crate::util::now();
            let Some(r) = groups(files, &stop) else { return };
            crate::util::trace(&format!("Doppelte: {} Gruppen in {:.0} ms", r.len(), (crate::util::now() - t) * 1000.0));
            let _ = out.send((id, r));
            unsafe {
                let _ = PostMessageW(Some(HWND(h as *mut _)), msg, WPARAM(0), LPARAM(0));
            }
        })
        .ok();
}

/// The groups, or None once `stop` was set (checked before each file and while a large one is read).
pub fn groups(files: Vec<(PathBuf, u64)>, stop: &AtomicBool) -> Option<Found> {
    let stopped = || stop.load(Ordering::Relaxed);
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    // (a file named twice is not its own double: deleting "one of them" would delete the only one)
    let mut seen = std::collections::HashSet::new();
    for (p, s) in files {
        if s > 0 && seen.insert(p.clone()) {
            by_size.entry(s).or_default().push(p);
        }
    }
    let mut out: Vec<(u64, Vec<PathBuf>)> = Vec::new();
    for (size, same) in by_size.into_iter().filter(|(_, v)| v.len() > 1) {
        // by the SHA-256 of the first 64 KB, not the bytes themselves: 20 000 render frames of one
        // size would otherwise hold 1.3 GB at once
        let mut by_head: HashMap<[u8; 32], Vec<PathBuf>> = HashMap::new();
        for p in same {
            if stopped() {
                return None;
            }
            if let Some(h) = head(&p).and_then(|h| crate::update::sha256(&h)) {
                by_head.entry(h).or_default().push(p);
            }
        }
        for (_, same) in by_head.into_iter().filter(|(_, v)| v.len() > 1) {
            // a file no larger than the part already compared is equal as it is
            if size <= 64 * 1024 {
                out.push((size, same));
                continue;
            }
            let mut by_sum: HashMap<String, Vec<PathBuf>> = HashMap::new();
            for p in same {
                if stopped() {
                    return None;
                }
                if let Some(s) = crate::update::sha256_file(&p, &stopped) {
                    by_sum.entry(s).or_default().push(p);
                }
                if stopped() {
                    return None;
                }
            }
            out.extend(by_sum.into_values().filter(|v| v.len() > 1).map(|v| (size, v)));
        }
    }
    out.sort_by_key(|(size, v)| std::cmp::Reverse(size * (v.len() as u64 - 1)));
    Some(
        out.into_iter()
            .map(|(_, mut v)| {
                v.sort();
                v
            })
            .collect(),
    )
}

fn head(p: &std::path::Path) -> Option<Vec<u8>> {
    let mut f = std::fs::File::open(p).ok()?;
    let mut b = vec![0u8; 64 * 1024];
    let mut n = 0;
    while n < b.len() {
        match f.read(&mut b[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(_) => return None,
        }
    }
    b.truncate(n);
    Some(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_large_file_is_left_half_way() {
        use std::sync::atomic::{AtomicU32, Ordering};
        let d = crate::util::test_dir("gimbo-sum-stop");
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("gross.bin");
        std::fs::write(&f, vec![7u8; 5 << 20]).unwrap();
        let asked = AtomicU32::new(0);
        // stopped at the third MB of five: no sum, and not read on
        assert_eq!(crate::update::sha256_file(&f, &|| asked.fetch_add(1, Ordering::Relaxed) >= 2), None);
        assert_eq!(asked.load(Ordering::Relaxed), 3);
        assert_eq!(crate::update::sha256_file(&f, &|| false).map(|s| s.len()), Some(64));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_file_is_not_its_own_double() {
        let d = crate::util::test_dir("gimbo-dupes-self");
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("a.bin");
        std::fs::write(&f, b"inhalt").unwrap();
        assert!(groups(vec![(f.clone(), 6), (f.clone(), 6)], &AtomicBool::new(false)).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn finds_equal_files() {
        let d = crate::util::test_dir("gimbo-dupes-test");
        let _ = std::fs::create_dir_all(&d);
        let big: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        let mut other = big.clone();
        *other.last_mut().unwrap() ^= 1;
        let files = [("a.bin", &big), ("b.bin", &big), ("c.bin", &other)];
        let mut list = Vec::new();
        for (n, data) in files {
            let p = d.join(n);
            std::fs::write(&p, data).unwrap();
            list.push((p, data.len() as u64));
        }
        // stopped before it began: nothing
        assert!(groups(list.clone(), &AtomicBool::new(true)).is_none());
        let g = groups(list, &AtomicBool::new(false)).unwrap();
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }
}
