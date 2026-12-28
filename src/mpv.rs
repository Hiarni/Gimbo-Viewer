//! libmpv, loaded at run time (libmpv-2.dll next to the program). The DLL is large, so it is only
//! loaded when a video or song is opened, or in the background once the first picture is on screen.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::PCSTR;

use crate::util::{self, WStr};

pub const FMT_STRING: c_int = 1;
pub const FMT_FLAG: c_int = 3;
pub const FMT_INT64: c_int = 4;
pub const FMT_DOUBLE: c_int = 5;
pub const FMT_NODE: c_int = 6;
const FMT_NODE_ARRAY: c_int = 7;
const FMT_NODE_MAP: c_int = 8;

const EV_SHUTDOWN: c_int = 1;
const EV_COMMAND_REPLY: c_int = 5;
const EV_START_FILE: c_int = 6;
const EV_END_FILE: c_int = 7;
const EV_FILE_LOADED: c_int = 8;
const EV_VIDEO_RECONFIG: c_int = 17;
const EV_AUDIO_RECONFIG: c_int = 18;
const EV_SEEK: c_int = 20;
const EV_PLAYBACK_RESTART: c_int = 21;
const EV_PROPERTY_CHANGE: c_int = 22;

pub const END_STOP: c_int = 2;
pub const END_ERROR: c_int = 4;

type H = *mut c_void;

#[repr(C)]
struct RawEvent {
    event_id: c_int,
    error: c_int,
    reply_userdata: u64,
    data: *mut c_void,
}
#[repr(C)]
struct RawProp {
    name: *const c_char,
    format: c_int,
    data: *mut c_void,
}
#[repr(C)]
struct RawNode {
    u: u64,
    format: c_int,
}
#[repr(C)]
struct RawNodeList {
    num: c_int,
    values: *const RawNode,
    keys: *const *const c_char,
}

/// A structured value (track list, chapters, metadata) as mpv sends it with the change event.
#[derive(Debug, Clone, Default)]
pub enum Node {
    #[default]
    None,
    Str(String),
    Flag(bool),
    I64(i64),
    F64(f64),
    List(Vec<Node>),
    Map(Vec<(String, Node)>),
}

impl Node {
    pub fn get(&self, key: &str) -> &Node {
        static NONE: Node = Node::None;
        match self {
            Node::Map(v) => v.iter().find(|(k, _)| k == key).map(|(_, n)| n).unwrap_or(&NONE),
            _ => &NONE,
        }
    }
    pub fn list(&self) -> &[Node] {
        match self {
            Node::List(v) => v,
            _ => &[],
        }
    }
    pub fn str(&self) -> String {
        match self {
            Node::Str(s) => s.clone(),
            _ => String::new(),
        }
    }
    pub fn i64(&self) -> i64 {
        match *self {
            Node::I64(v) => v,
            Node::F64(v) => v as i64,
            _ => 0,
        }
    }
    pub fn f64(&self) -> f64 {
        match *self {
            Node::F64(v) => v,
            Node::I64(v) => v as f64,
            _ => 0.0,
        }
    }
    pub fn flag(&self) -> bool {
        matches!(self, Node::Flag(true))
    }
    /// Map entry looked up without regard to case (metadata keys differ by container).
    pub fn get_ci(&self, key: &str) -> String {
        match self {
            Node::Map(v) => v.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, n)| n.str()).unwrap_or_default(),
            _ => String::new(),
        }
    }
}

unsafe fn read_node(n: &RawNode, depth: u32) -> Node {
    unsafe {
        let p = &n.u as *const u64;
        match n.format {
            FMT_STRING => {
                let s = *(p as *const *const c_char);
                if s.is_null() { Node::None } else { Node::Str(CStr::from_ptr(s).to_string_lossy().into_owned()) }
            }
            FMT_FLAG => Node::Flag(*(p as *const c_int) != 0),
            FMT_INT64 => Node::I64(*(p as *const i64)),
            FMT_DOUBLE => Node::F64(*(p as *const f64)),
            FMT_NODE_ARRAY | FMT_NODE_MAP if depth < 8 => {
                let l = *(p as *const *const RawNodeList);
                if l.is_null() {
                    return Node::None;
                }
                let l = &*l;
                let count = l.num.max(0) as usize;
                if count == 0 || l.values.is_null() {
                    return if n.format == FMT_NODE_ARRAY { Node::List(Vec::new()) } else { Node::Map(Vec::new()) };
                }
                let vals = std::slice::from_raw_parts(l.values, count);
                if n.format == FMT_NODE_ARRAY {
                    Node::List(vals.iter().map(|v| read_node(v, depth + 1)).collect())
                } else {
                    let keys = std::slice::from_raw_parts(l.keys, count);
                    Node::Map(
                        keys.iter()
                            .zip(vals)
                            .map(|(k, v)| (if k.is_null() { String::new() } else { CStr::from_ptr(*k).to_string_lossy().into_owned() }, read_node(v, depth + 1)))
                            .collect(),
                    )
                }
            }
            _ => Node::None,
        }
    }
}

#[repr(C)]
struct RawEndFile {
    reason: c_int,
    error: c_int,
    playlist_entry_id: i64,
}


#[allow(clippy::type_complexity)]
struct Api {
    create: unsafe extern "C" fn() -> H,
    initialize: unsafe extern "C" fn(H) -> c_int,
    terminate_destroy: unsafe extern "C" fn(H),
    set_option_string: unsafe extern "C" fn(H, *const c_char, *const c_char) -> c_int,
    command: unsafe extern "C" fn(H, *const *const c_char) -> c_int,
    command_async: unsafe extern "C" fn(H, u64, *const *const c_char) -> c_int,
    set_property_async: unsafe extern "C" fn(H, u64, *const c_char, c_int, *mut c_void) -> c_int,
    observe_property: unsafe extern "C" fn(H, u64, *const c_char, c_int) -> c_int,
    wait_event: unsafe extern "C" fn(H, f64) -> *mut RawEvent,
    set_wakeup_callback: unsafe extern "C" fn(H, Option<unsafe extern "C" fn(*mut c_void)>, *mut c_void),
    render_create: unsafe extern "C" fn(*mut H, H, *mut RenderParam) -> c_int,
    render_render: unsafe extern "C" fn(H, *mut RenderParam) -> c_int,
    render_set_update: unsafe extern "C" fn(H, Option<unsafe extern "C" fn(*mut c_void)>, *mut c_void),
}

#[repr(C)]
struct RenderParam {
    kind: c_int,
    data: *mut c_void,
}

static API: OnceLock<Result<Api, String>> = OnceLock::new();

/// Where libmpv-2.dll is looked for: next to the program, in `mpv\` beside it, or GIMBO_VIEWER_MPV.
pub fn dll_path() -> Option<PathBuf> {
    let mut c = vec![util::exe_dir().join("libmpv-2.dll"), util::exe_dir().join("mpv").join("libmpv-2.dll")];
    if let Some(p) = std::env::var_os("GIMBO_VIEWER_MPV") {
        let p = PathBuf::from(p);
        c.insert(0, if p.is_dir() { p.join("libmpv-2.dll") } else { p });
    }
    c.into_iter().find(|p| p.is_file())
}

/// The libmpv shipped is built for x86-64-v3: on an older processor (or a small Celeron) its first
/// such instruction would end the whole program without a word.
pub fn cpu_ok() -> bool {
    use std::is_x86_feature_detected as has;
    has!("avx2") && has!("fma") && has!("bmi1") && has!("bmi2") && has!("f16c") && has!("lzcnt") && has!("movbe")
}

pub fn cpu_text() -> &'static str {
    util::tx(
        "Videos und Musik brauchen einen Prozessor mit AVX2 (Intel ab etwa 2013, AMD ab etwa 2015)",
        "Videos and music need a processor with AVX2 (Intel from about 2013, AMD from about 2015)",
    )
}

fn load() -> Result<Api, String> {
    if !cpu_ok() {
        return Err(cpu_text().into());
    }
    let path = dll_path().ok_or_else(|| "libmpv-2.dll".to_string())?;
    let t = util::now();
    // libmpv itself from its full path, the Windows libraries it needs only from System32
    // (never a DLL someone put next to the program)
    let path = std::path::absolute(&path).unwrap_or(path);
    let w = WStr::new(&path);
    let module = unsafe { LoadLibraryExW(w.p(), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.map_err(|e| format!("{}: {e}", path.display()))?;
    macro_rules! f {
        ($name:literal) => {{
            let p = unsafe { GetProcAddress(module, PCSTR(concat!($name, "\0").as_ptr())) };
            match p {
                Some(p) => unsafe { std::mem::transmute(p) },
                None => return Err(format!("{} fehlt in libmpv", $name)),
            }
        }};
    }
    let api = Api {
        create: f!("mpv_create"),
        initialize: f!("mpv_initialize"),
        terminate_destroy: f!("mpv_terminate_destroy"),
        set_option_string: f!("mpv_set_option_string"),
        command: f!("mpv_command"),
        command_async: f!("mpv_command_async"),
        set_property_async: f!("mpv_set_property_async"),
        observe_property: f!("mpv_observe_property"),
        wait_event: f!("mpv_wait_event"),
        set_wakeup_callback: f!("mpv_set_wakeup_callback"),
        render_create: f!("mpv_render_context_create"),
        render_render: f!("mpv_render_context_render"),
        render_set_update: f!("mpv_render_context_set_update_callback"),
    };
    util::trace(&format!("libmpv geladen in {:.1} ms", (util::now() - t) * 1000.0));
    Ok(api)
}

fn api() -> Result<&'static Api, String> {
    API.get_or_init(load).as_ref().map_err(Clone::clone)
}

/// Loads libmpv on a background thread (after `delay_ms`), so the first video or song does
/// not wait for the 100-MB library; whoever needs it first waits only for the rest.
pub fn preload(delay_ms: u64) {
    if !available() || !cpu_ok() {
        return;
    }
    let _ = std::thread::Builder::new().name("mpv-load".into()).spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        let _ = api();
    });
}

pub fn available() -> bool {
    dll_path().is_some()
}

#[derive(Debug, Clone)]
pub enum Val {
    None,
    F64(f64),
    I64(i64),
    Flag(bool),
    Str(String),
    Node(Node),
}

impl Val {
    pub fn f64(&self) -> Option<f64> {
        match *self {
            Val::F64(v) => Some(v),
            Val::I64(v) => Some(v as f64),
            _ => None,
        }
    }
    pub fn flag(&self) -> bool {
        matches!(self, Val::Flag(true))
    }
}

#[derive(Debug)]
pub enum Event {
    Prop(u64, Val),
    StartFile,
    FileLoaded,
    /// `entry`: mpv's playlist entry id (grows with every file loaded)
    EndFile { reason: i32, error: i32, entry: i64 },
    /// the answer to `command_reply`: the result (`loadfile`: its new entry id)
    CommandReply { id: u64, error: i32, result: Node },
    VideoReconfig,
    AudioReconfig,
    Seek,
    PlaybackRestart,
    Shutdown,
}

pub struct Mpv {
    api: &'static Api,
    h: H,
}
unsafe impl Send for Mpv {}
unsafe impl Sync for Mpv {}

fn cs(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

/// Set while a wake-up message is on its way, so mpv's threads post at most one at a time.
static WAKE_PENDING: AtomicBool = AtomicBool::new(false);

unsafe extern "C" fn wakeup(ctx: *mut c_void) {
    if !WAKE_PENDING.swap(true, Ordering::AcqRel) {
        unsafe {
            let _ = PostMessageW(Some(HWND(ctx)), crate::app::WM_MPV, WPARAM(0), LPARAM(0));
        }
    }
}

/// A player for one piece of work: it ends with it, files it writes are complete then.
pub struct Worker(Mpv);

impl Worker {
    pub fn new(options: &[(&str, String)]) -> Result<Worker, String> {
        Mpv::create_headless(options).map(Worker)
    }
}

impl std::ops::Deref for Worker {
    type Target = Mpv;
    fn deref(&self) -> &Mpv {
        &self.0
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        unsafe { (self.0.api.terminate_destroy)(self.0.h) }
    }
}

impl Mpv {
    /// Loads the DLL (once), creates and initialises a player drawing into `wid`.
    pub fn create(wid: isize, options: &[(&str, String)]) -> Result<Mpv, String> {
        Self::create_with(Some(wid), options)
    }

    /// A player without a window (for the seek-bar pictures: vo=libmpv with the software renderer).
    pub fn create_headless(options: &[(&str, String)]) -> Result<Mpv, String> {
        Self::create_with(None, options)
    }

    fn create_with(wid: Option<isize>, options: &[(&str, String)]) -> Result<Mpv, String> {
        let api = api()?;
        let t = util::now();
        let h = unsafe { (api.create)() };
        if h.is_null() {
            return Err("mpv_create".into());
        }
        let m = Mpv { api, h };
        if let Some(wid) = wid {
            m.set_option("wid", &wid.to_string());
        }
        for (k, v) in options {
            if !m.set_option(k, v) {
                util::trace(&format!("mpv-Option abgelehnt: {k}={v}"));
            }
        }
        let r = unsafe { (api.initialize)(h) };
        if r < 0 {
            return Err(format!("mpv_initialize: {r}"));
        }
        util::trace(&format!("mpv bereit in {:.1} ms", (util::now() - t) * 1000.0));
        Ok(m)
    }

    pub fn set_option(&self, k: &str, v: &str) -> bool {
        let (k, v) = (cs(k), cs(v));
        unsafe { (self.api.set_option_string)(self.h, k.as_ptr(), v.as_ptr()) >= 0 }
    }

    /// Wake-up messages go to `hwnd` as WM_MPV.
    pub fn set_wakeup(&self, hwnd: HWND) {
        unsafe { (self.api.set_wakeup_callback)(self.h, Some(wakeup), hwnd.0) }
    }

    pub fn wake_handled(&self) {
        WAKE_PENDING.store(false, Ordering::Release);
    }

    fn argv(args: &[&str]) -> (Vec<CString>, Vec<*const c_char>) {
        let owned: Vec<CString> = args.iter().map(|a| cs(a)).collect();
        let mut ptrs: Vec<*const c_char> = owned.iter().map(|c| c.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        (owned, ptrs)
    }

    /// Waits for mpv: only where nothing else can be running (closing, screenshots).
    pub fn command_wait(&self, args: &[&str]) -> bool {
        let (_o, p) = Self::argv(args);
        unsafe { (self.api.command)(self.h, p.as_ptr()) >= 0 }
    }

    // Everything the window thread sends to mpv goes without waiting: mpv's core may be busy
    // (setting up the video output takes hundreds of milliseconds) and the window must not
    // freeze meanwhile. Values come back through observed properties.

    pub fn command(&self, args: &[&str]) {
        self.command_async(args);
    }

    /// Like `command`; the answer comes as `Event::CommandReply` with `id`.
    pub fn command_reply(&self, id: u64, args: &[&str]) {
        let (_o, p) = Self::argv(args);
        unsafe {
            (self.api.command_async)(self.h, id, p.as_ptr());
        }
    }

    pub fn command_async(&self, args: &[&str]) {
        let (_o, p) = Self::argv(args);
        unsafe {
            (self.api.command_async)(self.h, 0, p.as_ptr());
        }
    }

    // (mpv copies the value before the call returns)
    pub fn set_str(&self, name: &str, v: &str) {
        let (n, v) = (cs(name), cs(v));
        let mut p = v.as_ptr();
        unsafe {
            (self.api.set_property_async)(self.h, 0, n.as_ptr(), FMT_STRING, &mut p as *mut *const c_char as *mut c_void);
        }
    }

    pub fn set_f64(&self, name: &str, mut v: f64) {
        let n = cs(name);
        unsafe {
            (self.api.set_property_async)(self.h, 0, n.as_ptr(), FMT_DOUBLE, &mut v as *mut f64 as *mut c_void);
        }
    }

    pub fn set_flag(&self, name: &str, v: bool) {
        let n = cs(name);
        let mut i: c_int = v as c_int;
        unsafe {
            (self.api.set_property_async)(self.h, 0, n.as_ptr(), FMT_FLAG, &mut i as *mut c_int as *mut c_void);
        }
    }

    pub fn observe(&self, id: u64, name: &str, format: c_int) {
        let n = cs(name);
        unsafe {
            (self.api.observe_property)(self.h, id, n.as_ptr(), format);
        }
    }

    /// The next waiting event, without blocking.
    pub fn next_event(&self) -> Option<Event> {
        self.wait_event(0.0)
    }

    /// The next event, waiting at most `timeout` seconds (only off the window thread).
    pub fn wait_event(&self, timeout: f64) -> Option<Event> {
        loop {
            let e = unsafe { &*(self.api.wait_event)(self.h, timeout) };
            let ev = match e.event_id {
                0 => return None,
                EV_SHUTDOWN => Event::Shutdown,
                EV_START_FILE => Event::StartFile,
                EV_COMMAND_REPLY => Event::CommandReply {
                    id: e.reply_userdata,
                    error: e.error,
                    result: if e.data.is_null() { Node::None } else { unsafe { read_node(&*(e.data as *const RawNode), 0) } },
                },
                EV_FILE_LOADED => Event::FileLoaded,
                EV_END_FILE => {
                    let d = unsafe { &*(e.data as *const RawEndFile) };
                    Event::EndFile { reason: d.reason, error: d.error, entry: d.playlist_entry_id }
                }
                EV_VIDEO_RECONFIG => Event::VideoReconfig,
                EV_AUDIO_RECONFIG => Event::AudioReconfig,
                EV_SEEK => Event::Seek,
                EV_PLAYBACK_RESTART => Event::PlaybackRestart,
                EV_PROPERTY_CHANGE => {
                    let p = unsafe { &*(e.data as *const RawProp) };
                    let v = unsafe {
                        if p.data.is_null() {
                            Val::None
                        } else {
                            match p.format {
                                FMT_DOUBLE => Val::F64(*(p.data as *const f64)),
                                FMT_INT64 => Val::I64(*(p.data as *const i64)),
                                FMT_FLAG => Val::Flag(*(p.data as *const c_int) != 0),
                                FMT_STRING => {
                                    let s = *(p.data as *const *const c_char);
                                    if s.is_null() { Val::None } else { Val::Str(CStr::from_ptr(s).to_string_lossy().into_owned()) }
                                }
                                FMT_NODE => Val::Node(read_node(&*(p.data as *const RawNode), 0)),
                                _ => Val::None,
                            }
                        }
                    };
                    Event::Prop(e.reply_userdata, v)
                }
                _ => continue,
            };
            return Some(ev);
        }
    }
}

/// mpv's software renderer: draws the current video frame into memory.
pub struct SwRender {
    api: &'static Api,
    ctx: H,
}
unsafe impl Send for SwRender {}

static FRAME_READY: AtomicBool = AtomicBool::new(false);

unsafe extern "C" fn frame_ready(_: *mut c_void) {
    FRAME_READY.store(true, Ordering::Release);
}

impl Mpv {
    /// Must come before the first file is loaded (vo=libmpv waits for it).
    pub fn sw_render(&self) -> Option<SwRender> {
        let ty = cs("sw");
        let mut params = [RenderParam { kind: 1, data: ty.as_ptr() as *mut c_void }, RenderParam { kind: 0, data: std::ptr::null_mut() }];
        let mut ctx: H = std::ptr::null_mut();
        let r = unsafe { (self.api.render_create)(&mut ctx, self.h, params.as_mut_ptr()) };
        if r < 0 || ctx.is_null() {
            return None;
        }
        unsafe { (self.api.render_set_update)(ctx, Some(frame_ready), std::ptr::null_mut()) };
        Some(SwRender { api: self.api, ctx })
    }
}

impl SwRender {
    pub fn reset_ready(&self) {
        FRAME_READY.store(false, Ordering::Release);
    }
    pub fn ready(&self) -> bool {
        FRAME_READY.load(Ordering::Acquire)
    }

    /// The current frame scaled into w × h BGRA (alpha set to opaque).
    pub fn render(&self, w: u32, h: u32) -> Option<Vec<u8>> {
        let mut size: [c_int; 2] = [w as c_int, h as c_int];
        let fmt = cs("bgr0");
        let mut stride: usize = w as usize * 4;
        let mut buf = vec![0u8; stride * h as usize];
        let mut params = [
            RenderParam { kind: 17, data: size.as_mut_ptr() as *mut c_void },
            RenderParam { kind: 18, data: fmt.as_ptr() as *mut c_void },
            RenderParam { kind: 19, data: &mut stride as *mut usize as *mut c_void },
            RenderParam { kind: 20, data: buf.as_mut_ptr() as *mut c_void },
            RenderParam { kind: 0, data: std::ptr::null_mut() },
        ];
        let r = unsafe { (self.api.render_render)(self.ctx, params.as_mut_ptr()) };
        if r < 0 {
            return None;
        }
        for px in buf.chunks_exact_mut(4) {
            px[3] = 255;
        }
        Some(buf)
    }
}
