//! Small helpers: wide strings, timing, language, formatting, config folder.

use std::ffi::OsStr;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::core::PCWSTR;

/// Null-terminated UTF-16 of a string or path.
pub fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
}

/// A file as mpv is told of it, in UTF-8: a name that is no proper text (half an emoji) goes by
/// its short name (BILD~1.MP4), where the drive keeps those.
pub fn mpv_name(p: &Path) -> String {
    if let Some(s) = p.to_str() {
        return s.to_string();
    }
    let mut buf = [0u16; 1024];
    let n = unsafe { windows::Win32::Storage::FileSystem::GetShortPathNameW(WStr::new(p).p(), Some(&mut buf)) } as usize;
    let short = buf.get(..n).filter(|b| !b.is_empty()).and_then(|b| String::from_utf16(b).ok());
    short.unwrap_or_else(|| p.to_string_lossy().into_owned())
}

pub fn wstr(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// Keeps the buffer alive for the duration of the call.
pub struct WStr(pub Vec<u16>);
impl WStr {
    /// A full path of 248 characters or more gets the `\\?\` form: without the long path
    /// setting of Windows (off unless someone turned it on) the file calls would fail for it.
    /// (Not for the shell's own calls: they refuse such a path, see `plain`.)
    pub fn new(s: impl AsRef<OsStr>) -> Self {
        WStr(long_path(wide(s)))
    }
    /// For the shell (thumbnails, file dialogs, Explorer): it takes the path as it is, never
    /// the `\\?\` form.
    pub fn plain(s: impl AsRef<OsStr>) -> Self {
        WStr(wide(s))
    }
    pub fn p(&self) -> PCWSTR {
        PCWSTR(self.0.as_ptr())
    }
}

fn long_path(w: Vec<u16>) -> Vec<u16> {
    let len = w.len().saturating_sub(1);
    let b = |i: usize| w.get(i).copied().unwrap_or(0);
    let slash = |c: u16| c == b'\\' as u16 || c == b'/' as u16;
    let drive = len >= 3 && (b(0) as u8 as char).is_ascii_alphabetic() && b(0) < 128 && b(1) == b':' as u16 && slash(b(2));
    let unc = slash(b(0)) && slash(b(1)) && !(b(2) == b'?' as u16 || b(2) == b'.' as u16) && len > 2;
    if len < 248 || !(drive || unc) {
        return w;
    }
    let fixed = w.iter().map(|&c| if c == b'/' as u16 { b'\\' as u16 } else { c });
    if drive {
        r"\\?\".encode_utf16().chain(fixed).collect()
    } else {
        r"\\?\UNC".encode_utf16().chain(fixed.skip(1)).collect()
    }
}

pub fn from_wide_ptr(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe {
        let mut n = 0;
        while *p.add(n) != 0 {
            n += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
    }
}

pub fn path_from_wide(w: &[u16]) -> PathBuf {
    let end = w.iter().position(|&c| c == 0).unwrap_or(w.len());
    PathBuf::from(std::ffi::OsString::from_wide(&w[..end]))
}

// ---------------------------------------------------------------- time

fn freq() -> f64 {
    static F: OnceLock<f64> = OnceLock::new();
    *F.get_or_init(|| {
        let mut f = 0i64;
        unsafe {
            let _ = QueryPerformanceFrequency(&mut f);
        }
        f.max(1) as f64
    })
}

/// Seconds on a monotonic clock.
pub fn now() -> f64 {
    let mut c = 0i64;
    unsafe {
        let _ = QueryPerformanceCounter(&mut c);
    }
    c as f64 / freq()
}

/// Raised by long work (a copy, a print) whenever it got further: the program ending waits as
/// long as it does.
pub static GOING: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn going() {
    GOING.fetch_add(1, Ordering::Relaxed);
}

/// Work in one call that says nothing of how far it is: `on` is asked every half second whether it
/// got any further.
pub fn watched<T>(mut on: impl FnMut() -> bool + Send, work: impl FnOnce() -> T) -> T {
    std::thread::scope(|s| {
        // (dropped when the work is done, also when it fails: that ends the watching at once)
        let (_done, end) = std::sync::mpsc::channel::<()>();
        s.spawn(move || {
            while end.recv_timeout(std::time::Duration::from_millis(500)) == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
                if on() {
                    going();
                }
            }
        });
        let r = work();
        drop(_done);
        r
    })
}

/// The program ends and does not wait any longer: long work stops and cleans up.
pub static STOP: AtomicBool = AtomicBool::new(false);

static START: OnceLock<f64> = OnceLock::new();
pub fn mark_start() {
    let _ = START.set(now());
}
/// Milliseconds since the process entered main.
pub fn since_start_ms() -> f64 {
    (now() - START.get().copied().unwrap_or_else(now)) * 1000.0
}

static TRACE: AtomicBool = AtomicBool::new(false);
pub fn set_trace(on: bool) {
    TRACE.store(on, Ordering::Relaxed);
}
pub fn tracing() -> bool {
    TRACE.load(Ordering::Relaxed)
}
/// With GIMBO_VIEWER_TRACE set: timings go to %TEMP%\GimboViewer-trace.log.
pub fn trace(msg: &str) {
    if !tracing() {
        return;
    }
    use std::io::Write;
    let p = std::env::temp_dir().join("GimboViewer-trace.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "{:8.1} ms  {msg}", since_start_ms());
    }
}

// ---------------------------------------------------------------- language

static GERMAN: AtomicBool = AtomicBool::new(true);
pub fn set_german(on: bool) {
    GERMAN.store(on, Ordering::Relaxed);
}
pub fn german() -> bool {
    GERMAN.load(Ordering::Relaxed)
}
/// Picks the German or English text.
#[inline]
pub fn tx(de: &'static str, en: &'static str) -> &'static str {
    if german() { de } else { en }
}
pub fn system_is_german() -> bool {
    let lang = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    (lang & 0x3ff) == 0x07
}

// ---------------------------------------------------------------- formatting

/// 1:02:03 or 2:03
pub fn fmt_time(t: f64) -> String {
    let t = if t.is_finite() && t > 0.0 { t as u64 } else { 0 };
    let (h, m, s) = (t / 3600, t / 60 % 60, t % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// Decimal comma in German.
pub fn dec(v: f64, places: usize) -> String {
    let s = format!("{v:.places$}");
    if german() { s.replace('.', ",") } else { s }
}

pub fn fmt_bytes(b: u64) -> String {
    let b = b as f64;
    if b >= 1e9 {
        format!("{} GB", dec(b / 1e9, 2))
    } else if b >= 1e6 {
        format!("{} MB", dec(b / 1e6, 1))
    } else if b >= 1e3 {
        format!("{} KB", dec(b / 1e3, 0))
    } else {
        format!("{} B", b as u64)
    }
}

// ---------------------------------------------------------------- paths

/// %APPDATA%\Gimbo Viewer
pub fn config_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("Gimbo Viewer")
}

/// The user's Pictures folder (where it really is, also when moved to another drive).
pub fn pictures_dir() -> PathBuf {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Pictures, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    unsafe {
        if let Ok(p) = SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None) {
            let path = PathBuf::from(String::from_utf16_lossy(p.as_wide()));
            CoTaskMemFree(Some(p.0 as *const _));
            return path;
        }
    }
    std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("Pictures")).unwrap_or_else(std::env::temp_dir)
}

/// Opens a web address or file with what Windows has for it.
pub fn shell_open(target: &str) {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let t = wide(target);
    unsafe {
        ShellExecuteW(None, windows::core::w!("open"), PCWSTR(t.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}

/// Whether opening a file of this kind runs it: Windows' own list, and the scripts of programs
/// that are often installed (Python, Git, AutoHotkey …), which that list does not know.
fn would_run(ext: &str) -> bool {
    const SCRIPTS: &[&str] = &["py", "pyw", "pyz", "sh", "bash", "zsh", "rb", "rbw", "lua", "ahk", "au3", "php", "pl", "tcl", "groovy", "kts", "jar", "ps1", "psm1", "nu", "fish"];
    let e = wide(format!(".{ext}"));
    SCRIPTS.contains(&ext) || unsafe { windows::Win32::UI::Shell::AssocIsDangerous(PCWSTR(e.as_ptr())).as_bool() }
}

/// Opens a file with its app, but never runs it: a script or program the viewer showed as text
/// (.bat, .js, .vbs, .reg …, from an archive without the download warning) opens for editing.
/// Not opened: `Err(true)` when it would have run (no app to edit it with).
pub fn open_file_safely(p: &Path) -> Result<(), bool> {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let t = wide(p);
    unsafe {
        let runs = would_run(&ext_lower(p));
        let verb = if runs { windows::core::w!("edit") } else { windows::core::w!("open") };
        if ShellExecuteW(None, verb, PCWSTR(t.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL).0 as isize > 32 { Ok(()) } else { Err(runs) }
    }
}

pub fn desktop_dir() -> PathBuf {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    unsafe {
        if let Ok(p) = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None) {
            let path = PathBuf::from(String::from_utf16_lossy(p.as_wide()));
            CoTaskMemFree(Some(p.0 as *const _));
            return path;
        }
    }
    std::env::temp_dir()
}

/// %LOCALAPPDATA%\Gimbo Viewer\cache (made on first use by whoever writes there).
pub fn cache_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let p = base.join("Gimbo Viewer").join("cache");
    let _ = std::fs::create_dir_all(&p);
    p
}

/// yt-dlp (or youtube-dl) next to the program or on the PATH, with its full path: started by
/// name, Windows would look in the working folder first (Downloads, after a double click there).
pub fn ytdlp_path() -> Option<PathBuf> {
    let names = ["yt-dlp.exe", "youtube-dl.exe"];
    // installed on the PATH first: the program's own folder may be Downloads (the portable
    // EXE started from there)
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(p) = std::env::var_os("PATH") {
        // (not a folder on the network: asleep or out of reach it would hold up the first video)
        dirs.extend(std::env::split_paths(&p).filter(|d| d.is_absolute() && !on_network(&d.to_string_lossy())));
    }
    dirs.push(exe_dir());
    dirs.iter().find_map(|d| names.iter().map(|n| d.join(n)).find(|p| p.is_file()))
}

/// Unpacks an archive with Windows' own tar (bsdtar: ZIP, and on Windows 11 also 7z and RAR).
pub(crate) fn tar() -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let exe = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join(r"System32\tar.exe");
    let mut c = std::process::Command::new(exe);
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    c
}

/// Ends `child` together with this program (closed, crashed or ended by the task manager): a
/// tar left behind would go on writing gigabytes nobody looks at.
pub fn end_with_us(child: &std::process::Child) {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::System::JobObjects::*;
    static JOB: std::sync::OnceLock<isize> = std::sync::OnceLock::new();
    let job = *JOB.get_or_init(|| unsafe {
        let Ok(j) = CreateJobObjectW(None, PCWSTR::null()) else { return 0 };
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let _ = SetInformationJobObject(j, JobObjectExtendedLimitInformation, &info as *const _ as *const _, std::mem::size_of_val(&info) as u32);
        // the handle stays open for the program's whole life: closing it with the program ends the job
        j.0 as isize
    });
    if job != 0 {
        unsafe {
            let _ = AssignProcessToJobObject(windows::Win32::Foundation::HANDLE(job as *mut _), windows::Win32::Foundation::HANDLE(child.as_raw_handle()));
        }
    }
}

pub fn untar(archive: &Path, dest: &Path) -> bool {
    tar().arg("-xf").arg(archive).arg("-C").arg(dest).status().is_ok_and(|s| s.success())
}

/// The archive's own list of entries (`tar -tv`), without unpacking anything, and whether tar
/// read it to the end. A broken archive still lists what comes before the damage.
/// (`stop` says when nobody waits for it any more: a large packed archive on the network lists for
/// minutes; it also ends with this program.) Owners show as numbers: a name with spaces would
/// shift the size column.
/// More than `lines` entries (or 64 MB of names): `Err`, and tar is ended there. A small packed
/// archive of nothing but empty entries would otherwise fill the memory.
pub fn tar_list(archive: &Path, lines: usize, stop: impl Fn() -> bool) -> Result<Option<(String, bool)>, TooMany> {
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    let child = tar().arg("-tv").arg("--numeric-owner").arg("-f").arg(archive).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn();
    let Ok(mut child) = child else { return Ok(None) };
    end_with_us(&child);
    let Some(mut out) = child.stdout.take() else { return Ok(None) };
    let over = std::sync::Arc::new(AtomicBool::new(false));
    let too_many = over.clone();
    let reader = std::thread::spawn(move || {
        let (mut b, mut n, mut part) = (Vec::new(), 0usize, vec![0u8; 64 * 1024]);
        loop {
            match std::io::Read::read(&mut out, &mut part) {
                Ok(0) => break,
                Ok(k) => {
                    n += part[..k].iter().filter(|&&c| c == b'\n').count();
                    b.extend_from_slice(&part[..k]);
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
            if n > lines || b.len() > 64 << 20 {
                too_many.store(true, Relaxed);
                break;
            }
        }
        b
    });
    let ok = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s.success(),
            Ok(None) => {}
            Err(_) => break false,
        }
        let full = over.load(Relaxed);
        if full || stop() {
            let _ = child.kill();
            let _ = child.wait();
            let _ = reader.join();
            return if full { Err(TooMany) } else { Ok(None) };
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    };
    let Ok(b) = reader.join() else { return Ok(None) };
    if over.load(Relaxed) {
        return Err(TooMany);
    }
    Ok(Some((String::from_utf8(b).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()), ok)))
}

/// An archive lists more entries than asked for.
#[derive(Debug)]
pub struct TooMany;

/// Free bytes on the drive of `dir` (for the user, quotas included).
/// A Windows event (to wake a waiting worker), closed with its last owner.
pub struct Event(pub windows::Win32::Foundation::HANDLE);
// a kernel handle: usable from any thread
unsafe impl Send for Event {}
unsafe impl Sync for Event {}
impl Event {
    pub fn new() -> Option<Event> {
        unsafe { windows::Win32::System::Threading::CreateEventW(None, true, false, PCWSTR::null()).ok().map(Event) }
    }
    pub fn set(&self) {
        unsafe {
            let _ = windows::Win32::System::Threading::SetEvent(self.0);
        }
    }
}
impl Drop for Event {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

/// On another computer (a NAS, a share, a mapped network drive): reaching it may take seconds
/// while it wakes up. Asks nothing of the network itself.
pub fn on_network(p: &str) -> bool {
    if p.starts_with(r"\\") || p.starts_with("//") {
        return true;
    }
    let b = p.as_bytes();
    if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        let root = wide(Path::new(&format!("{}:\\", b[0] as char)));
        return unsafe { windows::Win32::Storage::FileSystem::GetDriveTypeW(PCWSTR(root.as_ptr())) } == 4; // DRIVE_REMOTE
    }
    false
}

/// A place for a test's files, this run's own: two runs at the same time (or one that was cut
/// off) would otherwise get in each other's way.
#[cfg(test)]
pub fn test_dir(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("{}-{name}", std::process::id()))
}

pub fn free_bytes(dir: &Path) -> Option<u64> {
    let w = wide(dir);
    let mut free = 0u64;
    unsafe { windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(PCWSTR(w.as_ptr()), Some(&mut free), None, None).ok()? };
    Some(free)
}

/// Version from a program's VERSIONINFO.
pub fn file_version(exe: &Path) -> Option<(u32, u32, u32)> {
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW};
    let w = WStr::new(exe);
    unsafe {
        let n = GetFileVersionInfoSizeW(w.p(), None);
        if n == 0 {
            return None;
        }
        let mut buf = vec![0u8; n as usize];
        GetFileVersionInfoW(w.p(), None, n, buf.as_mut_ptr() as *mut _).ok()?;
        let mut p: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let root = wide("\\");
        if !VerQueryValueW(buf.as_ptr() as *const _, PCWSTR(root.as_ptr()), &mut p, &mut len).as_bool() || p.is_null() {
            return None;
        }
        let f = &*(p as *const VS_FIXEDFILEINFO);
        Some((f.dwProductVersionMS >> 16, f.dwProductVersionMS & 0xFFFF, f.dwProductVersionLS >> 16))
    }
}

pub fn exe_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default()
}

pub fn file_name(p: &Path) -> String {
    p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| p.to_string_lossy().into_owned())
}

pub fn ext_lower(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

/// Natural order as in Explorer (2 before 10, case ignored). Not StrCmpLogicalW: with ½, ² or
/// ³ in names it is no order (a < b < c < a), and sorting by it ends the program. Here a run of
/// digits is one number, every other character counts by `sort_key`, and what is still equal
/// (01 and 1, a and A, a and ä) goes by the characters themselves: always an order.
pub fn cmp_logical(a: &[u16], b: &[u16]) -> std::cmp::Ordering {
    use std::cmp::Ordering::Equal;
    let digit = |c: u16| (0x30..=0x39).contains(&c);
    fn number(s: &[u16], mut i: usize) -> (&[u16], usize) {
        let start = i;
        while i < s.len() && (0x30..=0x39).contains(&s[i]) {
            i += 1;
        }
        let lead = s[start..i].iter().take_while(|&&c| c == 0x30).count();
        (&s[start + lead..i], i)
    }
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        let (x, y) = (a[i], b[j]);
        if digit(x) && digit(y) {
            let (na, ni) = number(a, i);
            let (nb, nj) = number(b, j);
            let o = na.len().cmp(&nb.len()).then_with(|| na.cmp(nb));
            if o != Equal {
                return o;
            }
            (i, j) = (ni, nj);
            continue;
        }
        let (kx, ky) = (sort_key(x), sort_key(y));
        if kx != ky {
            return kx.cmp(&ky);
        }
        i += 1;
        j += 1;
    }
    (a.len() - i).cmp(&(b.len() - j)).then_with(|| a.cmp(b))
}

/// Where a character sorts, like Explorer: signs first, then numbers, then letters, an
/// umlaut or accent with its letter (ä with a, é with e, ß with s).
fn sort_key(c: u16) -> (u8, u32) {
    // U+00C0..U+017F: the letter without its marks, '0' for × and ÷
    const BASE: &[u8; 0xC0] = b"aaaaaaaceeeeiiiidnooooo0ouuuuytsaaaaaaaceeeeiiiidnooooo0ouuuuytyaaaaaaccccccccddddeeeeeeeeeegggggggghhhhiiiiiiiiiiiijjkkkllllllllllnnnnnnnnnoooooooorrrrrrssssssssttttttuuuuuuuuuuuuwwyyyzzzzzzs";
    if (0x30..=0x39).contains(&c) {
        return (1, 0);
    }
    if (0xC0..0x180).contains(&c) && BASE[(c - 0xC0) as usize] != b'0' {
        return (2, BASE[(c - 0xC0) as usize] as u32);
    }
    match char::from_u32(c as u32) {
        Some(ch) if ch.is_alphanumeric() => (2, ch.to_lowercase().next().unwrap_or(ch) as u32),
        Some(_) => (0, c as u32),
        // half of a pair (emoji, rare scripts): after the letters
        None => (3, c as u32),
    }
}

pub fn clamp(v: f32, lo: f32, hi: f32) -> f32 {
    if v < lo { lo } else if v > hi { hi } else { v }
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Writes `data` and waits until it is on the disk: a rename over an original right after
/// must never keep the new name with data the disk has not got yet (power cut, crash).
pub fn write_synced(p: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::File::create(p)?;
    f.write_all(data)?;
    f.sync_all()
}

/// Waits until a file written by someone else (a codec) is on the disk.
pub fn sync_file(p: &Path) -> std::io::Result<()> {
    std::fs::OpenOptions::new().write(true).open(p)?.sync_all()
}

#[cfg(test)]
mod tests {
    use super::{cmp_logical, wide};
    use std::cmp::Ordering::*;

    fn c(a: &str, b: &str) -> std::cmp::Ordering {
        cmp_logical(&wide(a), &wide(b))
    }

    #[test]
    fn scripts_count_as_dangerous() {
        for e in ["bat", "cmd", "js", "vbs", "reg", "url", "py", "pyw", "sh", "ahk", "ps1"] {
            assert!(super::would_run(e), "{e}");
        }
        for e in ["txt", "jpg", "pdf", "md", "rs", "json"] {
            assert!(!super::would_run(e), "{e}");
        }
    }

    #[test]
    fn long_paths_get_their_long_form() {
        use super::WStr;
        let s = |w: WStr| String::from_utf16_lossy(&w.0[..w.0.len() - 1]);
        let deep = format!("C:\\{}\\bild.jpg", "ordner\\".repeat(40));
        assert_eq!(s(WStr::new(&deep)), format!("\\\\?\\{deep}"));
        let unc = format!("\\\\nas\\fotos\\{}a.jpg", "x/".repeat(130));
        assert_eq!(s(WStr::new(&unc)), format!("\\\\?\\UNC\\nas\\fotos\\{}a.jpg", "x\\".repeat(130)));
        // short, already long, a name alone: as they are
        for same in ["C:\\a.jpg".to_string(), format!("\\\\?\\{deep}"), "x".repeat(300)] {
            assert_eq!(s(WStr::new(&same)), same);
        }
    }

    #[test]
    fn natural_order_like_explorer() {
        assert_eq!(c("2.jpg", "10.jpg"), Less);
        assert_eq!(c("Bild 9", "bild 10"), Less);
        assert_eq!(c("a.jpg", "A.jpg"), Greater);
        assert_eq!(c("a.jpg", "a.jpg"), Equal);
        assert_eq!(c("01.jpg", "1.jpg"), Less);
        assert_eq!(c("a", "ab"), Less);
        assert_eq!(c("99999999999999999999999.jpg", "100000000000000000000000.jpg"), Less);
        // umlauts and accents with their letter, signs before numbers before letters
        assert_eq!(c("Übersee.jpg", "Zoo.jpg"), Less);
        assert_eq!(c("Ausflug.jpg", "Übersee.jpg"), Less);
        assert_eq!(c("Müller.jpg", "Mz.jpg"), Less);
        assert_eq!(c("Straße", "Strasze"), Less);
        assert_eq!(c("Café 2", "Cafe 10"), Less);
        assert_eq!(c("_DSC0001.JPG", "1.jpg"), Less);
        assert_eq!(c("[alt].jpg", "a.jpg"), Less);
        assert_eq!(c("1.jpg", "a.jpg"), Less);
    }

    /// Names that made StrCmpLogicalW go round in a circle (2 < 090 < ½ < 2): sorting them
    /// ended the program.
    #[test]
    fn names_with_fractions_sort_without_end() {
        let base = ["2.jpg", "090.jpg", "½.jpg", "1.jpg", "029.jpg", "½a..jpg", "9.jpg", "100².jpg", "²²a10.jpg", "3½.jpg", "¼.jpg", "10.jpg", "A", "a", "_x", "ä"];
        let mut seed = 7u64;
        for _ in 0..300 {
            let mut v: Vec<Vec<u16>> = (0..60)
                .map(|i| {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    let b = base[(seed >> 33) as usize % base.len()];
                    wide(if i % 3 == 0 { b.to_string() } else { format!("{b}{}", base[(seed >> 13) as usize % base.len()]) })
                })
                .collect();
            v.sort_by(|a, b| cmp_logical(a, b));
            assert!(v.windows(2).all(|w| cmp_logical(&w[0], &w[1]) != Greater));
        }
        // and every three are in order with each other
        for a in base {
            for b in base {
                for d in base {
                    if c(a, b) != Greater && c(b, d) != Greater {
                        assert_ne!(c(a, d), Greater, "{a} {b} {d}");
                    }
                }
            }
        }
    }
}
