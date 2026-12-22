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

pub fn wstr(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// Keeps the buffer alive for the duration of the call.
pub struct WStr(pub Vec<u16>);
impl WStr {
    pub fn new(s: impl AsRef<OsStr>) -> Self {
        WStr(wide(s))
    }
    pub fn p(&self) -> PCWSTR {
        PCWSTR(self.0.as_ptr())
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
        dirs.extend(std::env::split_paths(&p).filter(|d| d.is_absolute()));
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
pub fn tar_list(archive: &Path, stop: impl Fn() -> bool) -> Option<(String, bool)> {
    let mut child = tar().arg("-tv").arg("--numeric-owner").arg("-f").arg(archive).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn().ok()?;
    end_with_us(&child);
    let mut out = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = std::io::Read::read_to_end(&mut out, &mut b);
        b
    });
    let ok = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s.success(),
            Ok(None) => {}
            Err(_) => break false,
        }
        if stop() {
            let _ = child.kill();
            let _ = child.wait();
            let _ = reader.join();
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    };
    let b = reader.join().ok()?;
    Some((String::from_utf8_lossy(&b).into_owned(), ok))
}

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

/// Explorer order (natural: 2 before 10).
pub fn cmp_logical(a: &[u16], b: &[u16]) -> std::cmp::Ordering {
    let r = unsafe { windows::Win32::UI::Shell::StrCmpLogicalW(PCWSTR(a.as_ptr()), PCWSTR(b.as_ptr())) };
    r.cmp(&0)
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
