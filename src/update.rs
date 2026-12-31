//! Program update from the GitHub releases, as in the other Gimbo apps: look for a newer
//! version, show what is new, load the portable ZIP, check SHA-256 and the Gimbo signature,
//! swap the files beside the running program and start again.
//!
//! Also the built-in changelog (CHANGELOG.md / CHANGELOG.en.md), so the list works offline.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Security::Cryptography::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::json::{self, Json};
use crate::util::{self, tx};

pub const REPO: &str = "Hiarni/Gimbo-Viewer";
/// ECDSA P-256, the same for all Gimbo apps.
const RELEASE_KEY: &str = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEY17IkfehibhVpfmGC4h0kt1b6QXaCzVynZzdr0Ibz7iSvvnkT+8VSGMuR5zUBccxXTsyIMCxtP+lw90BXVDVWg==";

pub type Ver = (u32, u32, u32);

#[derive(Clone, Debug)]
pub struct Release {
    pub version: Ver,
    pub zip_name: String,
    pub zip_url: String,
    pub size: u64,
    pub sha256: Option<String>,
    pub signed: bool,
    pub news: Vec<String>,
}

#[derive(Clone, Debug)]
pub enum Status {
    Idle,
    Checking,
    Current,
    Available(Release),
    Failed(String),
    Loading { done: u64, total: u64 },
    Installing,
    /// loaded and checked, goes in place when the program closes
    Staged(Release, PathBuf),
}

pub struct State {
    pub status: Status,
    /// unix seconds of the last finished check
    pub checked: u64,
    pub stop: Arc<AtomicBool>,
    /// the package was loaded to its end (whatever came of it)
    pub loaded: bool,
}

pub type Shared = Arc<Mutex<State>>;

pub fn shared() -> Shared {
    Arc::new(Mutex::new(State { status: Status::Idle, checked: 0, stop: Arc::new(AtomicBool::new(false)), loaded: false }))
}

pub fn parse_version(s: &str) -> Option<Ver> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let core: String = s.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    let mut it = core.split('.').map(|p| p.parse::<u32>());
    let a = it.next()?.ok()?;
    let b = it.next().unwrap_or(Ok(0)).ok()?;
    let c = it.next().unwrap_or(Ok(0)).ok()?;
    Some((a, b, c))
}

pub fn current() -> Ver {
    parse_version(env!("CARGO_PKG_VERSION")).unwrap_or((0, 0, 0))
}

pub fn ver_text(v: Ver) -> String {
    format!("{}.{}.{}", v.0, v.1, v.2)
}

pub fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

// ---------------------------------------------------------------- checking

/// Asks GitHub in the background; the window gets `msg` when the state changed.
pub fn check(state: &Shared, hwnd: HWND, msg: u32, quiet: bool, delay_secs: u64) {
    {
        let mut s = state.lock().unwrap();
        if matches!(s.status, Status::Checking | Status::Loading { .. } | Status::Installing | Status::Staged(..)) {
            return;
        }
        if !quiet {
            s.status = Status::Checking;
        }
    }
    let st = state.clone();
    let h = hwnd.0 as isize;
    std::thread::Builder::new()
        .name("update-check".into())
        .spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(delay_secs));
            let r = fetch_latest();
            util::trace(&format!("Update-Prüfung: {:?}", r.as_ref().map(|o| o.as_ref().map(|r| ver_text(r.version)))));
            let mut s = st.lock().unwrap();
            // (one that failed does not count: the next start asks again)
            if r.is_ok() {
                s.checked = unix_now();
            }
            // an update started meanwhile (a click during the wait at the start) goes on
            if matches!(s.status, Status::Loading { .. } | Status::Installing | Status::Staged(..)) {
                return;
            }
            s.status = match r {
                Ok(Some(rel)) if rel.version > current() => Status::Available(rel),
                Ok(_) => Status::Current,
                Err(e) if quiet && !matches!(s.status, Status::Checking) => {
                    util::trace(&format!("Update-Prüfung: {e}"));
                    s.status.clone()
                }
                Err(e) => Status::Failed(e),
            };
            drop(s);
            post(h, msg);
        })
        .ok();
}

/// Whether the check is done for the day. Loading on its own (`auto`), only once the update is
/// ready: a window closed before that (also while it unpacks) would put it off for a day, every
/// day. One that was `loaded` but is no good does count: it would be loaded at every start.
pub fn settled(status: &Status, auto: bool, loaded: bool) -> bool {
    match status {
        Status::Available(r) => !auto || !r.signed,
        Status::Loading { .. } | Status::Installing => !auto,
        Status::Failed(_) => !auto || loaded,
        _ => true,
    }
}

fn post(h: isize, msg: u32) {
    unsafe {
        let _ = PostMessageW(Some(HWND(h as *mut _)), msg, WPARAM(0), LPARAM(0));
    }
}

fn fetch_latest() -> Result<Option<Release>, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let r = crate::net::open(&url, "application/vnd.github+json")?;
    match r.status {
        200 => {}
        404 => {
            return Err(tx(
                "Auf GitHub ist keine Version abrufbar (Seite nicht öffentlich oder noch kein Release)",
                "No version can be fetched from GitHub (page not public or no release yet)",
            )
            .into());
        }
        403 | 429 => return Err(tx("GitHub-Limit erreicht, später noch einmal", "GitHub limit reached, try again later").into()),
        s => return Err(format!("GitHub: HTTP {s}")),
    }
    let body = r.body(4 << 20)?;
    let text = String::from_utf8_lossy(&body);
    let j = json::parse(&text).ok_or_else(|| tx("Antwort von GitHub unlesbar", "Unreadable answer from GitHub").to_string())?;
    Ok(parse_release(&j, RELEASE_KEY))
}

pub fn parse_release(j: &Json, key: &str) -> Option<Release> {
    if j.get("draft").bool() || j.get("prerelease").bool() {
        return None;
    }
    let tag = j.get("tag_name").str().to_string();
    let version = parse_version(&tag)?;
    let notes = j.get("body").str();
    for a in j.get("assets").arr() {
        let name = a.get("name").str();
        let low = name.to_ascii_lowercase();
        if !low.ends_with(".zip") || !low.contains("portable") {
            continue;
        }
        let url = a.get("browser_download_url").str();
        if !url.starts_with("https://") {
            continue;
        }
        let sha = a.get("digest").str().strip_prefix("sha256:").map(|s| s.to_ascii_lowercase());
        // the signature counts only for a package of exactly this version
        let signed = sha.as_deref().is_some_and(|sha| name.contains(&format!("-{tag}")) && is_signed(notes, name, sha, key));
        return Some(Release {
            version,
            zip_name: name.to_string(),
            zip_url: url.to_string(),
            size: a.get("size").num() as u64,
            sha256: sha,
            signed,
            news: news(notes, util::german()),
        });
    }
    None
}

/// The invisible block at the end of the release notes: "<name> <signature base64>" per
/// package, signed over "<name>\n<sha256 lowercase>".
pub fn is_signed(notes: &str, name: &str, sha256: &str, key: &str) -> bool {
    let Some(sig) = notes.lines().find_map(|l| l.trim().strip_prefix(name).and_then(|r| r.strip_prefix(' ')).map(str::trim)) else {
        return false;
    };
    let (Some(sig), Some(spki)) = (b64(sig), b64(key)) else { return false };
    verify_p256(&spki, format!("{name}\n{}", sha256.to_ascii_lowercase()).as_bytes(), &sig)
}

fn b64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut acc = 0u32;
    let mut bits = 0;
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return None,
        } as u32;
        acc = acc << 6 | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// None when Windows could not do it (never a wrong one).
pub fn sha256(data: &[u8]) -> Option<[u8; 32]> {
    let mut out = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut out).is_ok().then_some(out) }
}

/// Files being read for their sum just now.
static OPEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

struct Open;

impl Open {
    fn new() -> Self {
        OPEN.fetch_add(1, Ordering::SeqCst);
        Self
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        OPEN.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Whether a file is still held open for its sum (a stick about to be removed waits for that).
pub fn reading() -> bool {
    OPEN.load(Ordering::SeqCst) > 0
}

/// SHA-256 of a whole file; None when it cannot be read, or as soon as `stop` says so (asked
/// every MB: a film of 30 GB takes minutes and is held open meanwhile).
pub fn sha256_file(path: &Path, stop: &dyn Fn() -> bool) -> Option<String> {
    use std::io::Read;
    let _open = Open::new();
    let mut f = std::fs::File::open(path).ok()?;
    unsafe {
        let mut h = BCRYPT_HASH_HANDLE::default();
        if BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut h, None, None, 0).is_err() {
            return None;
        }
        let mut buf = vec![0u8; 1 << 20];
        let mut ok = true;
        loop {
            if stop() {
                ok = false;
                break;
            }
            let n = match f.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(_) => {
                    ok = false;
                    break;
                }
            };
            ok &= BCryptHashData(h, &buf[..n], 0).is_ok();
        }
        let mut out = [0u8; 32];
        ok &= BCryptFinishHash(h, &mut out, 0).is_ok();
        let _ = BCryptDestroyHash(h);
        ok.then(|| out.iter().map(|b| format!("{b:02x}")).collect())
    }
}

/// ECDSA P-256 over SHA-256, signature as r‖s (what .NET's VerifyData uses).
fn verify_p256(spki: &[u8], msg: &[u8], sig: &[u8]) -> bool {
    if spki.len() < 65 || sig.len() != 64 {
        return false;
    }
    let point = &spki[spki.len() - 65..];
    if point[0] != 4 {
        return false;
    }
    let mut blob = Vec::with_capacity(8 + 64);
    blob.extend_from_slice(&BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes());
    blob.extend_from_slice(&32u32.to_le_bytes());
    blob.extend_from_slice(&point[1..]);
    let Some(hash) = sha256(msg) else { return false };
    unsafe {
        let mut alg = BCRYPT_ALG_HANDLE::default();
        if BCryptOpenAlgorithmProvider(&mut alg, BCRYPT_ECDSA_P256_ALGORITHM, None, BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS(0)).is_err() {
            return false;
        }
        let mut key = BCRYPT_KEY_HANDLE::default();
        let ok = BCryptImportKeyPair(alg, None, BCRYPT_ECCPUBLIC_BLOB, &mut key, &blob, 0).is_ok()
            && BCryptVerifySignature(key, None, &hash, sig, BCRYPT_FLAGS(0)).is_ok();
        if !key.is_invalid() {
            let _ = BCryptDestroyKey(key);
        }
        let _ = BCryptCloseAlgorithmProvider(alg, 0);
        ok
    }
}

/// Main points of the release notes ("* " lines) in the language shown.
pub fn news(notes: &str, german: bool) -> Vec<String> {
    let mut de = Vec::new();
    let mut en = Vec::new();
    let mut english = false;
    // the fold-out list of fixes sits inside each language: skipped, not the end
    let mut folded = false;
    for l in notes.lines() {
        let t = l.trim();
        if t.starts_with("<!--") {
            break;
        }
        if t.starts_with("<details") {
            folded = true;
        }
        if folded {
            folded = !t.contains("</details>");
            continue;
        }
        if t.starts_with('#') || t.starts_with("**") {
            let low = t.to_ascii_lowercase();
            if low.contains("english") || t.contains("🇬🇧") {
                english = true;
            } else if low.contains("deutsch") || t.contains("🇩🇪") {
                english = false;
            }
            continue;
        }
        if let Some(p) = t.strip_prefix("* ").or_else(|| t.strip_prefix("- ")) {
            (if english { &mut en } else { &mut de }).push(plain(p));
        }
    }
    let pick = if german || en.is_empty() { de } else { en };
    pick.into_iter().take(8).collect()
}

// ---------------------------------------------------------------- installing

/// Downloads, checks and puts the new version in place; then starts it and closes this one.
pub fn install(state: &Shared, rel: Release, hwnd: HWND, msg: u32, reopen: Option<std::ffi::OsString>) {
    let st = state.clone();
    let stop = {
        let mut s = st.lock().unwrap();
        s.stop.store(false, Ordering::Relaxed);
        s.status = Status::Loading { done: 0, total: rel.size };
        s.stop.clone()
    };
    let h = hwnd.0 as isize;
    std::thread::Builder::new()
        .name("update-install".into())
        .spawn(move || {
            let exe = util::exe_dir().join("GimboViewer.exe");
            // another window may have put this or a newer one in place meanwhile: it stays,
            // and this window only starts again on it
            let r = match util::file_version(&exe).filter(|have| *have >= rel.version) {
                Some(have) => {
                    util::trace(&format!("Update {} nicht eingesetzt, {} ist schon da", ver_text(rel.version), ver_text(have)));
                    Ok(exe)
                }
                None => stage(&st, &rel, h, msg, &stop).and_then(|root| put_in_place(&root, &util::exe_dir(), rel.version)).map(|_| exe),
            };
            match r {
                Ok(exe) => {
                    // the new program waits until this one is gone
                    let mut cmd = std::process::Command::new(&exe);
                    cmd.arg("--updated").arg(std::process::id().to_string());
                    if let Some(f) = &reopen {
                        cmd.arg(f);
                    }
                    if cmd.spawn().is_ok() {
                        post(h, windows::Win32::UI::WindowsAndMessaging::WM_CLOSE);
                    } else {
                        st.lock().unwrap().status = Status::Failed(tx("Neustart fehlgeschlagen, bitte von Hand starten", "Restart failed, please start it by hand").into());
                    }
                }
                Err(e) => st.lock().unwrap().status = Status::Failed(e),
            }
            post(h, msg);
        })
        .ok();
}

/// Automatic mode: load and check in the background; the files change only when the program
/// closes (`apply_staged`), so nothing interrupts a video.
pub fn stage_auto(state: &Shared, rel: Release, hwnd: HWND, msg: u32) {
    let st = state.clone();
    let stop = {
        let mut s = st.lock().unwrap();
        if !matches!(s.status, Status::Available(_)) {
            return;
        }
        s.stop.store(false, Ordering::Relaxed);
        s.status = Status::Loading { done: 0, total: rel.size };
        s.stop.clone()
    };
    let h = hwnd.0 as isize;
    std::thread::Builder::new()
        .name("update-stage".into())
        .spawn(move || {
            let r = stage(&st, &rel, h, msg, &stop);
            st.lock().unwrap().status = match r {
                Ok(root) => Status::Staged(rel, root),
                Err(e) => {
                    util::trace(&format!("Update im Hintergrund: {e}"));
                    Status::Failed(e)
                }
            };
            post(h, msg);
        })
        .ok();
}

/// On closing: puts a staged update in place. The next start is the new version.
pub fn apply_staged(state: &Shared) {
    let staged = match &state.lock().unwrap().status {
        Status::Staged(rel, root) => Some((rel.version, root.clone())),
        _ => None,
    };
    if let Some((v, root)) = staged {
        if let Err(e) = put_in_place(&root, &util::exe_dir(), v) {
            util::trace(&format!("Update beim Schließen: {e}"));
        }
    }
}

/// Held while the program's files are changed: two windows closing at once would copy over each
/// other's ".new" files and both give up.
const SWAP_LOCK: &str = "Local\\GimboViewer-update";

/// Swaps the new files in, one window at a time. One that finds the same or a newer version
/// there by now leaves it.
fn put_in_place(from: &Path, to: &Path, v: Ver) -> Result<(), String> {
    let Some(_one_window) = crate::settings::lock_named(SWAP_LOCK, 30_000) else {
        return Err(tx("Ein anderes Fenster setzt gerade ein Update ein", "Another window is putting an update in place").into());
    };
    if let Some(have) = util::file_version(&to.join(OURS[0])).filter(|have| *have >= v) {
        util::trace(&format!("Update {} nicht eingesetzt, {} ist schon da", ver_text(v), ver_text(have)));
        return Ok(());
    }
    swap_files(from, to)?;
    set_display_version(&ver_text(v));
    Ok(())
}

/// Download, SHA-256, signature, unpack, version: the checked new files, nothing changed yet.
fn stage(st: &Shared, rel: &Release, h: isize, msg: u32, stop: &AtomicBool) -> Result<PathBuf, String> {
    st.lock().unwrap().loaded = false;
    // without the Gimbo signature nothing is loaded: a taken-over GitHub account alone must not
    // be able to spread an update
    if !rel.signed {
        return Err(tx(
            "Dieses Update hat keine gültige Gimbo-Signatur und wird darum nicht installiert. Es wurde nichts geändert.",
            "This update has no valid Gimbo signature and is therefore not installed. Nothing was changed.",
        )
        .into());
    }
    let Some(want) = rel.sha256.clone() else { return Err("SHA-256".into()) };
    let dir = util::exe_dir();
    let probe = dir.join(".gimbo-write-test");
    if std::fs::write(&probe, b"x").is_err() {
        return Err(tx(
            "Kein Schreibrecht im Programmordner: bitte das Setup von GitHub laden",
            "No write access to the program folder: please get the setup from GitHub",
        )
        .into());
    }
    let _ = std::fs::remove_file(&probe);
    // each window its own folder: two loading at once do not delete each other's files
    let work = util::cache_dir().join("update").join(std::process::id().to_string());
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let zip = work.join(&rel.zip_name);
    let mut last = 0.0;
    crate::net::download(
        &rel.zip_url,
        &zip,
        &mut |done, total| {
            let now = util::now();
            if now - last > 0.1 {
                last = now;
                st.lock().unwrap().status = Status::Loading { done, total };
                post(h, msg);
            }
        },
        &|| stop.load(Ordering::Relaxed),
    )?;
    {
        let mut s = st.lock().unwrap();
        s.loaded = true;
        s.status = Status::Installing;
    }
    post(h, msg);
    if sha256_file(&zip, &|| false).as_deref() != Some(want.as_str()) {
        return Err(tx("Prüfsumme stimmt nicht, nichts geändert", "Checksum mismatch, nothing changed").into());
    }
    let unpacked = work.join("neu");
    std::fs::create_dir_all(&unpacked).map_err(|e| e.to_string())?;
    if !util::untar(&zip, &unpacked) {
        return Err(tx("Paket lässt sich nicht entpacken", "The package cannot be unpacked").into());
    }
    let root = find_exe_dir(&unpacked).ok_or_else(|| tx("GimboViewer.exe fehlt im Paket", "GimboViewer.exe is missing in the package").to_string())?;
    let new_exe = root.join("GimboViewer.exe");
    if util::file_version(&new_exe) != Some(rel.version) {
        return Err(tx("Version im Paket passt nicht, nichts geändert", "Version in the package does not match, nothing changed").into());
    }
    drop_unchanged(&root, &dir);
    Ok(root)
}

/// Leaves out the new files that are already in place unchanged (libmpv: large and rarely new),
/// here in the background, so swapping later (when the program closes) only copies.
fn drop_unchanged(from: &Path, to: &Path) {
    let Ok(rd) = std::fs::read_dir(from) else { return };
    // (the program itself always stays: without it the package counts as broken. Another window may
    // have put this very version in place meanwhile)
    for src in rd.flatten().map(|e| e.path()).filter(|p| p.is_file() && p.file_name().is_none_or(|n| n != OURS[0])) {
        let dst = to.join(src.file_name().unwrap_or_default());
        let len = |p: &Path| std::fs::metadata(p).map(|m| m.len()).ok();
        if dst.is_file() && len(&dst) == len(&src) {
            if let (Some(a), Some(b)) = (sha256_file(&dst, &|| false), sha256_file(&src, &|| false)) {
                if a == b {
                    let _ = std::fs::remove_file(&src);
                }
            }
        }
    }
}

fn find_exe_dir(base: &Path) -> Option<PathBuf> {
    if base.join("GimboViewer.exe").is_file() {
        return Some(base.to_path_buf());
    }
    std::fs::read_dir(base).ok()?.flatten().map(|e| e.path()).find(|p| p.join("GimboViewer.exe").is_file())
}

/// The files an update puts in place. Nothing else in the folder is touched: a portable copy
/// may lie among other files (README.md, LICENSE.txt of other programs).
const OURS: [&str; 2] = ["GimboViewer.exe", "libmpv-2.dll"];

/// What an update left behind: "<file>.new", "<file>.old", "<file>.<n>.old" of our files only.
fn leftover(name: &str) -> bool {
    OURS.iter().any(|n| {
        name.len() > n.len()
            && name.is_char_boundary(n.len())
            && name[..n.len()].eq_ignore_ascii_case(n)
            && match &name[n.len()..] {
                ".new" => true,
                rest => rest.strip_suffix(".old").is_some_and(|k| k.is_empty() || k.strip_prefix('.').is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))),
            }
    })
}

/// Copies the new files in beside the running ones (".new"), then only renames: the running
/// ones aside (".old", Windows allows renaming a running program), the new ones in place. Ended
/// halfway, at worst a ".new" is left over, never a half copied program. On any error the old
/// ones come back.
fn swap_files(from: &Path, to: &Path) -> Result<(), String> {
    // taken away since it was loaded (a virus scanner, an emptied cache): the old program stays
    // whole instead of getting only the other half of the new one
    if !from.join(OURS[0]).is_file() {
        return Err(format!("{}: {}", OURS[0], tx("fehlt in den geladenen Dateien", "is missing from the loaded files")));
    }
    let names: Vec<&str> = OURS.iter().copied().filter(|n| from.join(n).is_file()).collect();
    let new = |n: &str| to.join(format!("{n}.new"));
    let drop_new = || {
        for n in &names {
            let _ = std::fs::remove_file(new(n));
        }
    };
    // on the disk before anything is renamed: a power cut right after must not leave a
    // program of the right size full of zeros (and the good one only as ".old")
    for n in &names {
        if let Err(e) = std::fs::copy(from.join(n), new(n)).and_then(|_| util::sync_file(&new(n))) {
            drop_new();
            return Err(format!("{n}: {e}"));
        }
    }
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut placed: Vec<PathBuf> = Vec::new();
    let undo = |moved: &[(PathBuf, PathBuf)], placed: &[PathBuf]| {
        for p in placed {
            let _ = std::fs::remove_file(p);
        }
        for (orig, old) in moved {
            let _ = std::fs::rename(old, orig);
        }
        drop_new();
    };
    for n in &names {
        let dst = to.join(n);
        if dst.exists() {
            let mut old = to.join(format!("{n}.old"));
            let mut k = 1;
            while old.exists() && std::fs::remove_file(&old).is_err() {
                old = to.join(format!("{n}.{k}.old"));
                k += 1;
            }
            if let Err(e) = std::fs::rename(&dst, &old) {
                undo(&moved, &placed);
                return Err(format!("{n}: {e}"));
            }
            moved.push((dst.clone(), old));
        }
        if let Err(e) = std::fs::rename(new(n), &dst) {
            undo(&moved, &placed);
            return Err(format!("{n}: {e}"));
        }
        placed.push(dst);
    }
    Ok(())
}

/// A text value below HKEY_CURRENT_USER ("" is the key's own one).
fn reg_text(key: &str, name: &str) -> Option<String> {
    use windows::Win32::System::Registry::*;
    let (key, name) = (util::wide(key), util::wide(name));
    let mut buf = [0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, windows::core::PCWSTR(key.as_ptr()), windows::core::PCWSTR(name.as_ptr()), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut len)) }
        .is_ok()
        .then(|| String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1).min(buf.len())]))
}

/// Changes a text value of a key that is there already.
fn set_reg_text(key: &str, name: &str, v: &str) -> bool {
    use windows::Win32::System::Registry::*;
    let (key, name) = (util::wide(key), util::wide(name));
    let val: Vec<u8> = util::wide(v).iter().flat_map(|c| c.to_le_bytes()).collect();
    unsafe {
        let mut hk = HKEY::default();
        if !RegOpenKeyExW(HKEY_CURRENT_USER, windows::core::PCWSTR(key.as_ptr()), Some(0), KEY_SET_VALUE, &mut hk).is_ok() {
            return false;
        }
        let ok = RegSetValueExW(hk, windows::core::PCWSTR(name.as_ptr()), Some(0), REG_SZ, Some(&val)).is_ok();
        let _ = RegCloseKey(hk);
        ok
    }
}

/// The setup's entry in "Apps" shows the new version too.
fn set_display_version(v: &str) {
    let key = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{6F1C2B7E-3D4A-4E8B-9C2F-6A7B8C9D0E1F}_is1";
    // only the copy the setup put there: a portable one elsewhere leaves the entry alone
    if reg_text(key, "InstallLocation").is_some_and(|at| same_dir(&at, &util::exe_dir().to_string_lossy())) {
        set_reg_text(key, "DisplayVersion", v);
    }
}

/// Up to 1.7.0 the setup called every picture "Bild (Gimbo Viewer)" in Explorer. Without a text of
/// its own Windows names the format ("JPG-Datei"). The setup leaves it empty now; an update in the
/// app runs no setup, so it is done here. True: something was changed.
fn types_by_format(classes: &str, dir: &Path) -> bool {
    const OLD: &[(&str, &str, &str)] = &[
        ("Image", "Bild", "Picture"),
        ("Video", "Video", "Video"),
        ("Audio", "Musik", "Music"),
        ("Comic", "Comic", "Comic"),
        ("Model", "3D-Modell", "3D model"),
        ("Pdf", "PDF", "PDF"),
    ];
    let mut changed = false;
    for (id, de, en) in OLD {
        let key = format!(r"{classes}\GimboViewer.{id}");
        // only the setup's own text, and only by the copy it belongs to
        let ours = reg_text(&key, "").is_some_and(|t| t.strip_suffix(" (Gimbo Viewer)").is_some_and(|t| t == *de || t == *en));
        let here = || {
            let cmd = reg_text(&format!(r"{key}\shell\open\command"), "")?;
            let exe = cmd.strip_prefix('"')?.split('"').next()?.to_string();
            Some(same_dir(&Path::new(&exe).parent()?.to_string_lossy(), &dir.to_string_lossy()))
        };
        if ours && here() == Some(true) {
            changed |= set_reg_text(&key, "", "");
        }
    }
    changed
}

fn same_dir(a: &str, b: &str) -> bool {
    a.trim_end_matches('\\').eq_ignore_ascii_case(b.trim_end_matches('\\'))
}

/// Removes what an update left behind (runs once after start).
pub fn cleanup(me: HWND) {
    let me = me.0 as isize;
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(3));
        // (not while another window is just putting an update in place: its ".new" files)
        let free = crate::settings::lock_named(SWAP_LOCK, 0);
        if let (Some(_), Ok(rd)) = (&free, std::fs::read_dir(util::exe_dir())) {
            for e in rd.flatten() {
                if leftover(&e.file_name().to_string_lossy()) {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        drop(free);
        if types_by_format(r"Software\Classes", &util::exe_dir()) {
            use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
            unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
        }
        // another window may have an update loaded or be loading one: it is its to keep
        if !crate::win::other_running(HWND(me as *mut _)) {
            // (this window's own folder stays: it may have begun loading already)
            let own = std::process::id().to_string();
            if let Ok(rd) = std::fs::read_dir(util::cache_dir().join("update")) {
                for e in rd.flatten().filter(|e| e.file_name().to_string_lossy() != own) {
                    let p = e.path();
                    let _ = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
                }
            }
        }
    });
}

// ---------------------------------------------------------------- changelog

#[derive(Clone, Debug)]
pub struct Entry {
    pub version: String,
    pub points: Vec<String>,
    /// (area, what is better now)
    pub fixes: Vec<(String, String)>,
}

/// Markdown to plain text: links keep their text, ** and ` go.
pub fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('[') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match (after.find("]("), after.find(')')) {
            (Some(j), Some(k)) if j < k => {
                out.push_str(&after[..j]);
                rest = &after[k + 1..];
            }
            _ => {
                out.push('[');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out.replace("**", "").replace('`', "").trim().to_string()
}

pub fn parse_changelog(md: &str) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    for l in md.lines() {
        let t = l.trim();
        if let Some(v) = t.strip_prefix("## ") {
            out.push(Entry { version: v.trim().to_string(), points: Vec::new(), fixes: Vec::new() });
            continue;
        }
        let Some(e) = out.last_mut() else { continue };
        if let Some(p) = t.strip_prefix("- ") {
            e.points.push(plain(p));
        } else if t.starts_with('|') && !t.starts_with("|:") && !t.starts_with("| Bereich") && !t.starts_with("| Area") {
            let cells: Vec<&str> = t.trim_matches('|').split('|').map(str::trim).collect();
            if cells.len() >= 2 {
                let area = cells[0].split("alt=\"").nth(1).and_then(|a| a.split('"').next()).unwrap_or(cells[0]).to_string();
                e.fixes.push((plain(&area), plain(cells[1])));
            }
        }
    }
    out
}

pub fn changelog() -> Vec<Entry> {
    parse_changelog(if util::german() { include_str!("../CHANGELOG.md") } else { include_str!("../CHANGELOG.en.md") })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folders(name: &str) -> (PathBuf, PathBuf) {
        let base = crate::util::test_dir(name);
        let _ = std::fs::remove_dir_all(&base);
        let (from, to) = (base.join("neu"), base.join("programm"));
        std::fs::create_dir_all(&from).unwrap();
        std::fs::create_dir_all(&to).unwrap();
        (from, to)
    }

    fn read(p: &Path) -> String {
        std::fs::read_to_string(p).unwrap_or_default()
    }

    #[test]
    fn an_update_not_loaded_yet_is_asked_for_again() {
        let rel = |signed| Release { version: (9, 0, 0), zip_name: String::new(), zip_url: String::new(), size: 0, sha256: None, signed, news: Vec::new() };
        // loading on its own: only the loaded one counts, or one that is never loaded
        assert!(!settled(&Status::Available(rel(true)), true, false));
        assert!(!settled(&Status::Loading { done: 1, total: 2 }, true, false));
        // (closed while it unpacks)
        assert!(!settled(&Status::Installing, true, true));
        assert!(!settled(&Status::Failed("x".into()), true, false));
        // a package that is no good is not loaded again at every start
        assert!(settled(&Status::Failed("x".into()), true, true));
        assert!(settled(&Status::Staged(rel(true), PathBuf::new()), true, true));
        assert!(settled(&Status::Available(rel(false)), true, false) && settled(&Status::Current, true, false));
        // only told about: told is done
        assert!(settled(&Status::Available(rel(true)), false, false) && settled(&Status::Installing, false, true));
    }

    #[test]
    fn two_windows_swapping_at_once_do_not_disturb_each_other() {
        let (from, to) = folders("swap-two");
        std::fs::write(to.join(OURS[0]), "alt").unwrap();
        let windows: Vec<_> = (0..4)
            .map(|w| {
                let (from, to) = (from.join(w.to_string()), to.clone());
                std::fs::create_dir_all(&from).unwrap();
                for n in OURS {
                    std::fs::write(from.join(n), format!("neu{w}").repeat(50_000)).unwrap();
                }
                std::thread::spawn(move || (0..5).map(|_| put_in_place(&from, &to, (0, 0, 1))).collect::<Vec<_>>())
            })
            .collect();
        for w in windows {
            for r in w.join().unwrap() {
                assert_eq!(r, Ok(()));
            }
        }
        // both files from one window, nothing half done left over
        assert_eq!(read(&to.join(OURS[0])), read(&to.join(OURS[1])));
        assert!(!to.join(format!("{}.new", OURS[0])).exists());
        let _ = std::fs::remove_dir_all(from.parent().unwrap());
    }

    #[test]
    fn swap_puts_new_files_in() {
        let (from, to) = folders("gimbo-swap-ok");
        std::fs::write(from.join("GimboViewer.exe"), "neu").unwrap();
        std::fs::write(from.join("libmpv-2.dll"), "neu b").unwrap();
        std::fs::write(to.join("GimboViewer.exe"), "alt").unwrap();
        swap_files(&from, &to).unwrap();
        assert_eq!(read(&to.join("GimboViewer.exe")), "neu");
        assert_eq!(read(&to.join("GimboViewer.exe.old")), "alt");
        assert_eq!(read(&to.join("libmpv-2.dll")), "neu b");
        assert!(!to.join("GimboViewer.exe.new").exists() && !to.join("libmpv-2.dll.new").exists());
        let _ = std::fs::remove_dir_all(to.parent().unwrap());
    }

    #[test]
    fn swap_needs_the_program_itself() {
        let (from, to) = folders("gimbo-swap-half");
        std::fs::write(from.join("libmpv-2.dll"), "neu b").unwrap();
        std::fs::write(to.join("libmpv-2.dll"), "alt b").unwrap();
        assert!(swap_files(&from, &to).is_err());
        assert_eq!(read(&to.join("libmpv-2.dll")), "alt b");
        let _ = std::fs::remove_dir_all(to.parent().unwrap());
    }

    #[test]
    fn swap_leaves_other_files_alone() {
        let (from, to) = folders("gimbo-swap-others");
        std::fs::write(from.join("GimboViewer.exe"), "neu").unwrap();
        std::fs::write(from.join("README.md"), "Gimbo").unwrap();
        std::fs::write(to.join("README.md"), "fremd").unwrap();
        swap_files(&from, &to).unwrap();
        assert_eq!(read(&to.join("README.md")), "fremd");
        assert!(!to.join("README.md.old").exists());
        let _ = std::fs::remove_dir_all(to.parent().unwrap());
    }

    #[test]
    fn install_folder_compares_loosely() {
        assert!(same_dir("C:\\Users\\a\\AppData\\Local\\Programs\\Gimbo Viewer\\", "c:\\users\\A\\AppData\\Local\\Programs\\Gimbo Viewer"));
        assert!(!same_dir("C:\\Users\\a\\AppData\\Local\\Programs\\Gimbo Viewer\\", "E:\\Tools"));
    }

    #[test]
    fn explorer_names_the_format_after_an_update() {
        use windows::Win32::System::Registry::*;
        let root = format!(r"Software\GimboViewer-Test-{}", std::process::id());
        let make = |id: &str, text: &str, exe: &str| {
            for (k, v) in [(format!(r"{root}\{id}"), text.to_string()), (format!(r"{root}\{id}\shell\open\command"), format!("\"{exe}\" \"%1\""))] {
                let mut hk = HKEY::default();
                let w = util::wide(&k);
                unsafe {
                    assert!(RegCreateKeyW(HKEY_CURRENT_USER, windows::core::PCWSTR(w.as_ptr()), &mut hk).is_ok());
                    let _ = RegCloseKey(hk);
                }
                assert!(set_reg_text(&k, "", &v));
            }
        };
        make("GimboViewer.Image", "Bild (Gimbo Viewer)", r"C:\Gimbo\GimboViewer.exe");
        make("GimboViewer.Audio", "Music (Gimbo Viewer)", r"C:\Gimbo\GimboViewer.exe");
        make("GimboViewer.Video", "Meine Filme", r"C:\Gimbo\GimboViewer.exe"); // named by hand
        make("GimboViewer.Pdf", "PDF (Gimbo Viewer)", r"D:\Andere\GimboViewer.exe"); // another copy's
        let first = types_by_format(&root, Path::new(r"c:\gimbo"));
        let again = types_by_format(&root, Path::new(r"c:\gimbo"));
        let text = |id: &str| reg_text(&format!(r"{root}\GimboViewer.{id}"), "");
        let got = [text("Image"), text("Audio"), text("Video"), text("Pdf"), text("Model")];
        let w = util::wide(&root);
        unsafe {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, windows::core::PCWSTR(w.as_ptr()));
        }
        assert!(first && !again);
        assert_eq!(got, [Some("".into()), Some("".into()), Some("Meine Filme".into()), Some("PDF (Gimbo Viewer)".into()), None]);
    }

    #[test]
    fn setup_gives_no_type_a_text_of_its_own() {
        let iss = include_str!("../installer/GimboViewer.iss");
        for id in ["Image", "Video", "Audio", "Comic", "Model", "Pdf"] {
            let l = iss.lines().find(|l| l.contains(&format!("Classes\\GimboViewer.{id}\";"))).expect(id);
            assert!(l.contains("ValueName: \"\"; ValueData: \"\";"), "{l}");
        }
    }

    #[test]
    fn only_our_leftovers_are_cleaned() {
        for n in ["GimboViewer.exe.old", "GimboViewer.exe.2.old", "libmpv-2.dll.old", "libmpv-2.dll.new", "gimboviewer.EXE.old"] {
            assert!(leftover(n), "{n}");
        }
        for n in ["Bericht.docx.old", "config.old", "GimboViewer.exe", "GimboViewer.exe.x.old", "GimboViewer.exe..old", "README.md.old", "libmpv-2.dll.newer"] {
            assert!(!leftover(n), "{n}");
        }
    }

    #[test]
    fn swap_undoes_everything_on_error() {
        use std::os::windows::fs::OpenOptionsExt;
        let (from, to) = folders("gimbo-swap-undo");
        std::fs::write(from.join("GimboViewer.exe"), "neu").unwrap();
        std::fs::write(from.join("libmpv-2.dll"), "neu b").unwrap();
        std::fs::write(to.join("GimboViewer.exe"), "alt").unwrap();
        std::fs::write(to.join("libmpv-2.dll"), "alt b").unwrap();
        // the second new file cannot be read: nothing may stay half swapped
        let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(from.join("libmpv-2.dll")).unwrap();
        assert!(swap_files(&from, &to).is_err());
        drop(lock);
        assert_eq!(read(&to.join("GimboViewer.exe")), "alt");
        assert_eq!(read(&to.join("libmpv-2.dll")), "alt b");
        assert!(!to.join("GimboViewer.exe.old").exists() && !to.join("libmpv-2.dll.old").exists());
        assert!(!to.join("GimboViewer.exe.new").exists());
        // the old file cannot be moved aside: the copies made so far go again
        let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(to.join("libmpv-2.dll")).unwrap();
        assert!(swap_files(&from, &to).is_err());
        drop(lock);
        assert_eq!(read(&to.join("GimboViewer.exe")), "alt");
        assert!(!to.join("GimboViewer.exe.new").exists() && !to.join("libmpv-2.dll.new").exists());
        let _ = std::fs::remove_dir_all(to.parent().unwrap());
    }

    #[test]
    fn unchanged_files_are_left_out() {
        let (from, to) = folders("gimbo-swap-same");
        std::fs::write(from.join("libmpv-2.dll"), "gleich").unwrap();
        std::fs::write(to.join("libmpv-2.dll"), "gleich").unwrap();
        std::fs::write(from.join("a.exe"), "neu").unwrap();
        std::fs::write(to.join("a.exe"), "alt").unwrap();
        drop_unchanged(&from, &to);
        assert!(!from.join("libmpv-2.dll").exists());
        assert!(from.join("a.exe").exists());
        // the same version put in place by another window meanwhile: nothing is missing
        std::fs::write(from.join(OURS[0]), "neu").unwrap();
        std::fs::write(to.join(OURS[0]), "neu").unwrap();
        drop_unchanged(&from, &to);
        swap_files(&from, &to).unwrap();
        let _ = std::fs::remove_dir_all(to.parent().unwrap());
    }

    #[test]
    fn versions() {
        assert_eq!(parse_version("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_version("0.2"), Some((0, 2, 0)));
        assert!(parse_version("v1.10.0") > parse_version("v1.9.9"));
        assert_eq!(parse_version("x"), None);
    }

    #[test]
    fn markdown() {
        assert_eq!(plain("**Neu:** [Link](https://x) und `code`"), "Neu: Link und code");
    }

    #[test]
    fn changelog_parses() {
        let md = "# x\n\n## 0.2.0\n\n- Eins\n- Zwei\n\n<details>\n\n| Bereich | Was |\n|:--|:--|\n| <picture><img src=\"x\" alt=\"Video\"></picture> | Besser |\n\n</details>\n\n## 0.1.0\n\n- Erste\n";
        let c = parse_changelog(md);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].points, vec!["Eins", "Zwei"]);
        assert_eq!(c[0].fixes, vec![("Video".to_string(), "Besser".to_string())]);
        assert_eq!(c[1].version, "0.1.0");
        assert!(!changelog().is_empty());
    }

    #[test]
    fn release_notes() {
        let n = "## Deutsch\n* Neu A\n* Neu B\n## English\n* New A\n<details>\n* nicht\n";
        assert_eq!(news(n, true), vec!["Neu A", "Neu B"]);
        assert_eq!(news(n, false), vec!["New A"]);
        // as scripts/release-notes.py writes them: the fixes fold out inside each language
        let n = "### <img alt='DE'> Deutsch\n\n* Neu A\n\n<details>\n<summary>x</summary>\n\n| a | b |\n- nicht\n</details>\n\n**Installation:** x\n\n### <img alt='GB'> English\n\n* New A\n\n<details>\n- not\n</details>\n\n<!-- gimbo-signature\n- x\n-->\n";
        assert_eq!(news(n, true), vec!["Neu A"]);
        assert_eq!(news(n, false), vec!["New A"]);
    }

    #[test]
    fn real_signature_passes() {
        // made with the Gimbo key for an invented package (gimbo-sign.exe sign …)
        let name = "Gimbo-Viewer-v9.9.9-Portable-win-x64.zip";
        let sha = "ab".repeat(32);
        let notes = format!("* Neu\n\n<!-- gimbo-signature\n{name} jMS7BtW5sK72IUKmCu74txnfRlxHpLPp29eJsmdvP2voSCKxPqR3SeRna1KAQjA2OUBPz7NzBeiYQEjWOhbPSQ==\n-->\n");
        assert!(is_signed(&notes, name, &sha, RELEASE_KEY));
        assert!(!is_signed(&notes, name, &"ac".repeat(32), RELEASE_KEY));
        let j = json::parse(&format!(
            r#"{{"tag_name":"v9.9.9","body":{},"assets":[{{"name":"{name}","browser_download_url":"https://x/{name}","size":5,"digest":"sha256:{sha}"}}]}}"#,
            json_str(&notes)
        ))
        .unwrap();
        let r = parse_release(&j, RELEASE_KEY).unwrap();
        assert!(r.signed);
        assert_eq!(r.version, (9, 9, 9));
    }

    fn json_str(s: &str) -> String {
        format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
    }

    #[test]
    fn signature_must_match() {
        // a wrong signature or a different name never passes
        let notes = "Gimbo-Viewer-v1.0.0-Portable-win-x64.zip AAAA\n";
        assert!(!is_signed(notes, "Gimbo-Viewer-v1.0.0-Portable-win-x64.zip", "00", RELEASE_KEY));
        assert!(!is_signed(notes, "other.zip", "00", RELEASE_KEY));
        assert_eq!(b64("TWFu").unwrap(), b"Man");
        assert_eq!(b64("TWE=").unwrap(), b"Ma");
    }
}
