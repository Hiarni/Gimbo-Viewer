//! Photos with an HDR part. Phones put a second, small picture into the JPEG (a gain map) that
//! says how much brighter each place really was; on a screen with HDR on, the photo is shown with
//! it in a layer of its own under the controls. So are AVIF and HEIC that are HDR themselves and
//! Windows' HDR screenshots (JPEG XR). On any other screen nothing of this is read.

use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::{ERROR_SUCCESS, HWND};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectComposition::IDCompositionVisual;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFOEXW, MonitorFromWindow};
use windows::core::{Interface, Result};
use windows_numerics::Matrix3x2;

use crate::app::*;
use crate::util;

/// A screen with HDR on: its brightest, and what ordinary white has there (nits).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Screen {
    pub peak: f32,
    pub white: f32,
}

/// The second picture of a photo and how it is to be used (powers of two, one value a colour).
#[derive(Clone, PartialEq, Debug)]
pub struct Gain {
    pub w: u32,
    pub h: u32,
    /// BGRA, turned like the photo
    pub px: Vec<u8>,
    pub how: How,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct How {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub gamma: [f32; 3],
    pub off_sdr: f32,
    pub off_hdr: f32,
    /// headroom of the screen from which it begins to count, and with which it counts fully
    pub cap: (f32, f32),
}

/// What makes a picture brighter than an ordinary one.
pub enum More {
    Gain(Gain),
    /// it is HDR itself: its light (16 bit floats, RGBA, 1 = 80 nits), width and height
    Light(Vec<u8>, u32, u32),
}

// ---------------------------------------------------------------- the screen

type Known = Option<(isize, Option<Screen>)>;
static KNOWN: Mutex<Known> = Mutex::new(None);

/// Asked again next time (HDR was switched, another screen plugged in).
pub fn forget_screen() {
    *KNOWN.lock().unwrap() = None;
}

/// The screen the window is on, if HDR is on there. Asks the graphics driver: on a worker.
fn screen(hwnd: HWND) -> Option<Screen> {
    // test runs: "peak,white" plays such a screen
    if let Some(v) = std::env::var("GIMBO_VIEWER_TEST_HDR").ok().filter(|_| crate::settings::test_run()) {
        let (p, w) = v.split_once(',')?;
        return Some(Screen { peak: p.parse().ok()?, white: w.parse().ok()? });
    }
    let mon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    if let Some((m, s)) = *KNOWN.lock().unwrap() {
        if m == mon.0 as isize {
            return s;
        }
    }
    let s = unsafe { ask(mon) };
    util::trace(&format!("Bildschirm: {}", s.map_or("ohne HDR".into(), |s| format!("HDR bis {:.0} nits, Weiß {:.0} nits", s.peak, s.white))));
    *KNOWN.lock().unwrap() = Some((mon.0 as isize, s));
    s
}

/// Whether the screen is known to have no HDR (then no worker is started at all).
fn plain_screen(hwnd: HWND) -> bool {
    let mon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    matches!(*KNOWN.lock().unwrap(), Some((m, None)) if m == mon.0 as isize)
}

unsafe fn ask(mon: HMONITOR) -> Option<Screen> {
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let mut found = None;
        'all: for a in 0..16 {
            let Ok(adapter) = factory.EnumAdapters1(a) else { break };
            for o in 0..16 {
                let Ok(out) = adapter.EnumOutputs(o) else { break };
                let Ok(d) = out.cast::<IDXGIOutput6>().and_then(|o| o.GetDesc1()) else { continue };
                if d.Monitor == mon {
                    found = Some(d);
                    break 'all;
                }
            }
        }
        let d = found.filter(|d| d.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020)?;
        let white = white_level(mon).unwrap_or(200.0);
        // (some screens say nothing of their brightness)
        let peak = if d.MaxLuminance >= 100.0 { d.MaxLuminance } else { 600.0 };
        Some(Screen { peak, white })
    }
}

/// Brightness of ordinary white, from the slider in the Windows settings.
unsafe fn white_level(mon: HMONITOR) -> Option<f32> {
    unsafe {
        let mut mi = MONITORINFOEXW::default();
        mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if !GetMonitorInfoW(mon, &mut mi as *mut _ as *mut _).as_bool() {
            return None;
        }
        let (mut np, mut nm) = (0, 0);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm) != ERROR_SUCCESS {
            return None;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), None) != ERROR_SUCCESS {
            return None;
        }
        for p in &paths[..np as usize] {
            let mut name = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            name.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            name.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
            name.header.adapterId = p.sourceInfo.adapterId;
            name.header.id = p.sourceInfo.id;
            if DisplayConfigGetDeviceInfo(&mut name.header) != 0 || name.viewGdiDeviceName != mi.szDevice {
                continue;
            }
            let mut level = DISPLAYCONFIG_SDR_WHITE_LEVEL::default();
            level.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL;
            level.header.size = size_of::<DISPLAYCONFIG_SDR_WHITE_LEVEL>() as u32;
            level.header.adapterId = p.targetInfo.adapterId;
            level.header.id = p.targetInfo.id;
            if DisplayConfigGetDeviceInfo(&mut level.header) == 0 && level.SDRWhiteLevel > 0 {
                // (1000 stands for 80 nits)
                return Some(level.SDRWhiteLevel as f32 * 80.0 / 1000.0);
            }
        }
        None
    }
}

// ---------------------------------------------------------------- the file

static WANTED: AtomicU64 = AtomicU64::new(0);

/// What a file has for a screen with HDR.
/// `nth`: asked for by `load_hdr`; once another picture is shown this one is not wanted any more.
pub fn look(path: &Path, hwnd: HWND, nth: u64) -> Option<(More, Screen)> {
    let wanted = || WANTED.load(Ordering::Relaxed) == nth;
    // (leafing through: only the picture one stays at reads its file a second time)
    std::thread::sleep(std::time::Duration::from_millis(80));
    if !wanted() {
        return None;
    }
    let s = screen(hwnd)?;
    let t = util::now();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let more = match util::ext_lower(path).as_str() {
        "jpg" | "jpeg" | "jpe" | "jfif" => {
            let b = std::fs::read(path).ok()?;
            let (at, how) = find_gain(&b).filter(|_| wanted())?;
            let (px, w, h) = crate::decode::jpeg_pixels(&b[at..])?;
            let (px, w, h) = crate::decode::turned(px, w, h, crate::decode::file_orientation(path).unwrap_or(1));
            More::Gain(Gain { w, h, px, how })
        }
        "avif" | "heic" | "heif" | "hif" if is_hdr_file(path) => light(path)?,
        "jxr" | "wdp" | "hdp" => light(path)?,
        _ => return None,
    };
    let (kind, w, h) = match &more {
        More::Gain(g) => ("Karte", g.w, g.h),
        More::Light(_, w, h) => ("Bild", *w, *h),
    };
    util::trace(&format!("HDR-{kind} {w}×{h} gelesen in {:.1} ms", (util::now() - t) * 1000.0));
    Some((more, s))
}

/// A picture Windows reads as light instead of colour values.
fn light(path: &Path) -> Option<More> {
    // (eight bytes a pixel: a larger one is made smaller)
    const MOST: f64 = 24e6;
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let name = util::WStr::new(path);
        let dec = f.CreateDecoderFromFilename(name.p(), None, windows::Win32::Foundation::GENERIC_READ, WICDecodeMetadataCacheOnDemand).ok()?;
        let frame = dec.GetFrame(0).ok()?;
        let floats = [
            GUID_WICPixelFormat64bppRGBAHalf,
            GUID_WICPixelFormat64bppPRGBAHalf,
            GUID_WICPixelFormat64bppRGBHalf,
            GUID_WICPixelFormat48bppRGBHalf,
            GUID_WICPixelFormat128bppRGBAFloat,
            GUID_WICPixelFormat128bppPRGBAFloat,
            GUID_WICPixelFormat128bppRGBFloat,
            GUID_WICPixelFormat96bppRGBFloat,
        ];
        if !floats.contains(&frame.GetPixelFormat().ok()?) {
            return None;
        }
        let to_half = |s: &IWICBitmapSource| -> Option<IWICBitmapSource> {
            let c = f.CreateFormatConverter().ok()?;
            c.Initialize(s, &GUID_WICPixelFormat64bppPRGBAHalf, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
            c.cast().ok()
        };
        let mut src = to_half(&frame.cast().ok()?)?;
        let (mut w, mut h) = (0, 0);
        src.GetSize(&mut w, &mut h).ok()?;
        let k = (MOST / (w as f64 * h as f64)).sqrt();
        if k < 1.0 {
            let s = f.CreateBitmapScaler().ok()?;
            s.Initialize(&src, (w as f64 * k) as u32, (h as f64 * k) as u32, WICBitmapInterpolationModeFant).ok()?;
            src = to_half(&s.cast().ok()?)?;
        }
        src = crate::decode::upright(&f, src, crate::decode::orientation(&frame)).ok()?;
        src.GetSize(&mut w, &mut h).ok()?;
        let mut px = vec![0u8; w as usize * h as usize * 8];
        src.CopyPixels(std::ptr::null(), w * 8, &mut px).ok()?;
        Some(More::Light(px, w, h))
    }
}

/// The marker segments in front of a JPEG's picture data: (marker, content).
fn segments(b: &[u8]) -> impl Iterator<Item = (u8, &[u8])> {
    let mut at = 2;
    std::iter::from_fn(move || {
        let h = b.get(at..at + 4)?;
        let len = u16::from_be_bytes([h[2], h[3]]) as usize;
        if h[0] != 0xFF || h[1] == 0xDA || h[1] == 0xD9 || len < 2 {
            return None;
        }
        let s = (h[1], b.get(at + 4..at + 2 + len)?);
        at += 2 + len;
        Some(s)
    })
}

/// Where the gain map stands in the file, and how to use it.
fn find_gain(b: &[u8]) -> Option<(usize, How)> {
    // (it stands behind the photo; the thumbnail in front has no such data)
    let mut at = 1000;
    let mut tries = 0;
    while let Some(i) = b.get(at..)?.windows(3).position(|w| w == [0xFF, 0xD8, 0xFF]) {
        at += i;
        for (m, s) in segments(&b[at..]) {
            let how = match m {
                0xE1 if s.starts_with(b"http://ns.adobe.com/xap/1.0/\0") => from_xmp(&String::from_utf8_lossy(&s[29..])),
                0xE2 => s.strip_prefix(b"urn:iso:std:iso:ts:21496:-1\0").and_then(from_iso),
                _ => None,
            };
            if let Some(h) = how.filter(How::sane) {
                return Some((at, h));
            }
        }
        at += 3;
        tries += 1;
        if tries > 50 {
            break;
        }
    }
    None
}

impl How {
    /// Values no real photo has would make the picture white or black.
    fn sane(&self) -> bool {
        let all = self.min.iter().chain(&self.max).chain(&self.gamma).chain([&self.off_sdr, &self.off_hdr, &self.cap.0, &self.cap.1]);
        all.clone().all(|v| v.is_finite() && v.abs() <= 20.0) && self.gamma.iter().all(|g| *g > 0.01) && self.cap.1 > self.cap.0 && (0..3).all(|i| self.max[i] >= self.min[i])
    }

    /// How far the gain counts on this screen (0–1).
    pub fn weight(&self, s: Screen) -> f32 {
        let head = (s.peak / s.white).max(1.0).log2();
        ((head - self.cap.0) / (self.cap.1 - self.cap.0)).clamp(0.0, 1.0)
    }

    /// What the light at a place is multiplied with, for the map's value there.
    fn factor(&self, c: usize, v: f32, weight: f32) -> f32 {
        let g = v.powf(1.0 / self.gamma[c]);
        ((self.min[c] + (self.max[c] - self.min[c]) * g) * weight).exp2()
    }
}

/// Google's and Adobe's way ("hdrgm" in the XMP).
fn from_xmp(x: &str) -> Option<How> {
    let vals = |name: &str| -> Option<Vec<f32>> {
        let i = x.find(&format!("hdrgm:{name}"))? + 6 + name.len();
        let rest = &x[i..];
        let nums = |s: &str| s.split_whitespace().filter_map(|v| v.parse::<f32>().ok()).collect::<Vec<_>>();
        let v = if let Some(r) = rest.trim_start().strip_prefix('=') {
            let r = r.trim_start();
            let q = r.chars().next().filter(|c| *c == '"' || *c == '\'')?;
            nums(r[1..].split(q).next()?)
        } else {
            // <hdrgm:GainMapMax><rdf:Seq><rdf:li>1.2</rdf:li>…
            let inner = rest.strip_prefix('>')?.split("</hdrgm:").next()?;
            inner.split('<').flat_map(|t| nums(t.rsplit('>').next().unwrap_or(""))).collect()
        };
        (!v.is_empty()).then_some(v)
    };
    let three = |name: &str, or: f32| {
        let v = vals(name).unwrap_or_else(|| vec![or]);
        [v[0], *v.get(1).unwrap_or(&v[0]), *v.get(2).unwrap_or(&v[0])]
    };
    // the photo itself must be the ordinary one
    if x.contains("BaseRenditionIsHDR=\"True\"") || x.contains("BaseRenditionIsHDR>True") {
        return None;
    }
    let max = vals("GainMapMax")?;
    let cap1 = vals("HDRCapacityMax").map_or(max.iter().copied().fold(0.0, f32::max), |v| v[0]);
    Some(How {
        min: three("GainMapMin", 0.0),
        max: three("GainMapMax", 1.0),
        gamma: three("Gamma", 1.0),
        off_sdr: three("OffsetSDR", 1.0 / 64.0)[0],
        off_hdr: three("OffsetHDR", 1.0 / 64.0)[0],
        cap: (vals("HDRCapacityMin").map_or(0.0, |v| v[0]), cap1),
    })
}

/// The standard's way (ISO 21496-1).
fn from_iso(b: &[u8]) -> Option<How> {
    let mut at = 5;
    let mut u = || {
        let v = b.get(at..at + 4).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]));
        at += 4;
        v
    };
    let flags = *b.get(4)?;
    if u16::from_be_bytes([b[0], b[1]]) != 0 {
        return None;
    }
    // one divisor for all numbers, or one behind each
    let all = if flags & 8 != 0 { Some(u()? as f32) } else { None };
    let mut num = |signed: bool| -> Option<f32> {
        let n = u()?;
        let n = if signed { n as i32 as f32 } else { n as f32 };
        let d = match all {
            Some(d) => d,
            None => u()? as f32,
        };
        (d != 0.0).then(|| n / d)
    };
    let cap = (num(false)?, num(false)?);
    let mut c = [[0f32; 5]; 3];
    for i in 0..if flags & 0x80 != 0 { 3 } else { 1 } {
        c[i] = [num(true)?, num(true)?, num(false)?, num(true)?, num(true)?];
        if i == 0 {
            c = [c[0]; 3];
        }
    }
    let of = |k: usize| [c[0][k], c[1][k], c[2][k]];
    Some(How { min: of(0), max: of(1), gamma: of(2), off_sdr: c[0][3], off_hdr: c[0][4], cap })
}

/// AVIF and HEIC say in front how bright their values are meant.
fn is_hdr_file(path: &Path) -> bool {
    use std::io::Read;
    let mut b = Vec::new();
    let Ok(f) = std::fs::File::open(path) else { return false };
    // the colr box with numbers: primaries, then the transfer (16: PQ, 18: HLG)
    f.take(256 * 1024).read_to_end(&mut b).is_ok()
        && b.get(4..8) == Some(b"ftyp")
        && b.windows(12).any(|w| &w[..8] == b"colrnclx" && matches!(u16::from_be_bytes([w[10], w[11]]), 16 | 18))
}

// ---------------------------------------------------------------- the layer

/// The photo as it is shown: both pictures joined by the graphics card.
pub struct Joined {
    out: ID2D1Image,
    /// size of the picture that comes out
    pub w: f32,
    pub h: f32,
}

fn set<T: Copy>(e: &ID2D1Effect, index: i32, v: &[T]) -> Result<()> {
    let b = unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, size_of_val(v)) };
    unsafe { e.SetValue(index as u32, D2D1_PROPERTY_TYPE_UNKNOWN, b) }
}

/// The light as it is.
fn plain(ctx: &ID2D1DeviceContext, px: &[u8], w: u32, h: u32) -> Result<Joined> {
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_R16G16B16A16_FLOAT, alphaMode: D2D1_ALPHA_MODE_IGNORE },
        dpiX: 96.0,
        dpiY: 96.0,
        ..Default::default()
    };
    let b = unsafe { ctx.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(px.as_ptr() as *const _), w * 8, &props)? };
    // (through an effect, as the joined ones: sizes count the same way)
    unsafe {
        let e = ctx.CreateEffect(&CLSID_D2D12DAffineTransform)?;
        e.SetInput(0, &b, true);
        set(&e, D2D1_2DAFFINETRANSFORM_PROP_BORDER_MODE.0, &[D2D1_BORDER_MODE_HARD.0])?;
        Ok(Joined { out: e.GetOutput()?, w: w as f32, h: h as f32 })
    }
}

/// Light = (photo + a) × gain − b, in the screen's units (1 = 80 nits).
pub fn join(ctx: &ID2D1DeviceContext, photo: &ID2D1Bitmap1, g: &Gain, s: Screen) -> Result<Joined> {
    unsafe {
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let map = ctx.CreateBitmap(D2D_SIZE_U { width: g.w, height: g.h }, Some(g.px.as_ptr() as *const _), g.w * 4, &props)?;
        let size = photo.GetPixelSize();
        let unit = s.white / 80.0;
        let weight = g.how.weight(s);

        let light = ctx.CreateEffect(&CLSID_D2D1TableTransfer)?;
        light.SetInput(0, photo, true);
        // (an entry for each of the 256 values: exact)
        let t: Vec<f32> = (0..256).map(|i| linear(i as f32 / 255.0) * unit).collect();
        for c in [D2D1_TABLETRANSFER_PROP_RED_TABLE, D2D1_TABLETRANSFER_PROP_GREEN_TABLE, D2D1_TABLETRANSFER_PROP_BLUE_TABLE] {
            set(&light, c.0, &t)?;
        }

        let wide = ctx.CreateEffect(&CLSID_D2D12DAffineTransform)?;
        wide.SetInput(0, &map, true);
        set(&wide, D2D1_2DAFFINETRANSFORM_PROP_BORDER_MODE.0, &[D2D1_BORDER_MODE_HARD.0])?;
        let m = Matrix3x2 { M11: size.width as f32 / g.w as f32, M12: 0.0, M21: 0.0, M22: size.height as f32 / g.h as f32, M31: 0.0, M32: 0.0 };
        set(&wide, D2D1_2DAFFINETRANSFORM_PROP_TRANSFORM_MATRIX.0, &[m])?;

        let gain = ctx.CreateEffect(&CLSID_D2D1TableTransfer)?;
        gain.SetInput(0, &wide.GetOutput()?, true);
        for (c, p) in [D2D1_TABLETRANSFER_PROP_RED_TABLE, D2D1_TABLETRANSFER_PROP_GREEN_TABLE, D2D1_TABLETRANSFER_PROP_BLUE_TABLE].iter().enumerate() {
            let t: Vec<f32> = (0..1024).map(|i| g.how.factor(c, i as f32 / 1023.0, weight)).collect();
            set(&gain, p.0, &t)?;
        }

        let both = ctx.CreateEffect(&CLSID_D2D1ArithmeticComposite)?;
        both.SetInput(0, &light.GetOutput()?, true);
        both.SetInput(1, &gain.GetOutput()?, true);
        // both multiplied, plus the gain alone times a, less b
        set(&both, D2D1_ARITHMETICCOMPOSITE_PROP_COEFFICIENTS.0, &[1.0f32, 0.0, g.how.off_sdr * unit, -g.how.off_hdr * unit])?;
        Ok(Joined { out: both.GetOutput()?, w: size.width as f32, h: size.height as f32 })
    }
}

fn linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

/// Draws it into `target` (16 bit, linear) with the view's transform.
pub fn draw(ctx: &ID2D1DeviceContext, target: &ID2D1Bitmap1, j: &Joined, full: (f32, f32), view: &Matrix3x2, back: [f32; 3], how: D2D1_INTERPOLATION_MODE) -> Result<()> {
    unsafe {
        let before = ctx.GetTarget().ok();
        let rules = ctx.GetRenderingControls();
        // (else the light in between would be cut to eight bits)
        ctx.SetRenderingControls(&D2D1_RENDERING_CONTROLS { bufferPrecision: D2D1_BUFFER_PRECISION_16BPC_FLOAT, ..rules });
        ctx.SetTarget(target);
        ctx.BeginDraw();
        ctx.SetTransform(&Matrix3x2::identity());
        ctx.Clear(Some(&D2D1_COLOR_F { r: back[0], g: back[1], b: back[2], a: 1.0 }));
        // (what comes out of an effect is measured in pixels, whatever the bitmaps say)
        let (mut dx, mut dy) = (96.0, 96.0);
        ctx.GetDpi(&mut dx, &mut dy);
        let s = Matrix3x2 { M11: full.0 / j.w * dx / 96.0, M12: 0.0, M21: 0.0, M22: full.1 / j.h * dy / 96.0, M31: 0.0, M32: 0.0 };
        ctx.SetTransform(&(s * *view));
        ctx.DrawImage(&j.out, None, None, how, D2D1_COMPOSITE_MODE_BOUNDED_SOURCE_COPY);
        ctx.SetTransform(&Matrix3x2::identity());
        let r = ctx.EndDraw(None, None);
        ctx.SetRenderingControls(&rules);
        ctx.SetTarget(before.as_ref());
        r
    }
}

/// The swap chain under the controls.
pub struct Layer {
    pub swap: IDXGISwapChain1,
    pub visual: IDCompositionVisual,
    pub target: Option<ID2D1Bitmap1>,
    pub size: (u32, u32),
}

/// What the app keeps for the picture shown.
pub struct Shown {
    pub more: More,
    pub screen: Screen,
    /// made for this bitmap of the photo
    pub joined: Option<(ID2D1Bitmap1, Joined)>,
}

impl App {
    /// The picture shown now: whether it has more light to give. Read by a worker, and only on
    /// a screen with HDR on.
    pub fn load_hdr(&mut self) {
        self.hdr = None;
        let nth = WANTED.fetch_add(1, Ordering::Relaxed) + 1;
        let Some(cur) = self.cur.clone().filter(|c| c.kind == crate::media::Kind::Image && c.url.is_none()) else { return };
        if !self.s.hdr_photos || self.mode != Mode::Picture || plain_screen(self.hwnd) {
            return;
        }
        let hwnd = self.hwnd.0 as isize;
        self.read_in_background(&cur.path, move |p| Read::Hdr(look(p, HWND(hwnd as *mut _), nth)));
    }

    pub fn take_hdr(&mut self, f: Option<(More, Screen)>) {
        if self.mode != Mode::Picture || !self.s.hdr_photos {
            return;
        }
        let Some((more, screen)) = f else { return };
        if !matches!(&more, More::Gain(g) if g.how.weight(screen) <= 0.0) {
            self.hdr = Some(Shown { more, screen, joined: None });
            self.redraw();
        }
    }

    /// Another screen, or HDR switched on or off.
    pub fn hdr_changed(&mut self) {
        forget_screen();
        if self.mode == Mode::Picture {
            self.load_hdr();
            self.redraw();
        }
    }

    /// The window comes to the front: on a screen with HDR its brightness is asked for anew, and
    /// only if it is another one the photo is made again.
    pub fn hdr_again(&mut self) {
        let Some((m, old @ Some(_))) = *KNOWN.lock().unwrap() else { return };
        self.read_in_background(Path::new(""), move |_| Read::Screen(unsafe { ask(HMONITOR(m as *mut _)) } != old));
    }

    /// Whether the photo is in the layer below in this frame (then the controls' layer stays
    /// clear there).
    pub fn draw_hdr(&mut self, g: &mut crate::gfx::Gfx) -> bool {
        let on = self.mode == Mode::Picture && self.grid.is_none() && self.compare.is_none() && !g.warp;
        let bmp = self.cur_pic().and_then(|p| p.bmp.clone().filter(|_| p.opaque).map(|b| (b, p.full_w as f32, p.full_h as f32)));
        // (large, its pixels are as clear as without HDR)
        let how = crate::ui::interp(self.cur_pic().map_or(1.0, |p| self.scale * g.scale * p.full_w as f32 / p.w.max(1) as f32));
        let (view, back) = (self.view_matrix(), self.bg());
        let done = (|| {
            let (bmp, fw, fh) = bmp.filter(|_| on)?;
            let h = self.hdr.as_mut()?;
            // a map of another shape belongs to an older state of the file
            let (w, h2) = match &h.more {
                More::Gain(g) => (g.w, g.h),
                More::Light(_, w, h) => (*w, *h),
            };
            let (a, b) = (fw / fh, w as f32 / h2 as f32);
            if (a / b - 1.0).abs() > 0.03 {
                return None;
            }
            if h.joined.as_ref().is_none_or(|j| j.0 != bmp) {
                let j = match &h.more {
                    More::Gain(m) => join(&g.ctx, &bmp, m, h.screen),
                    More::Light(px, w, h) => plain(&g.ctx, px, *w, *h),
                };
                h.joined = Some((bmp.clone(), j.map_err(|e| util::trace(&format!("HDR-Bild geht nicht: {}", e.message()))).ok()?));
            }
            let unit = h.screen.white / 80.0;
            let back = [back.r, back.g, back.b].map(|v| linear(v) * unit);
            g.draw_below(&h.joined.as_ref()?.1, (fw, fh), &view, back, how)
        })()
        .is_some();
        if !done {
            g.hide_below();
        }
        self.hdr_shown = done;
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XMP: &str = r#"<x:xmpmeta><rdf:Description hdrgm:Version="1.0" hdrgm:GainMapMin="-0.5" hdrgm:GainMapMax="2" hdrgm:Gamma="1.5" hdrgm:OffsetSDR="0.1" hdrgm:OffsetHDR="0.05" hdrgm:HDRCapacityMin="0" hdrgm:HDRCapacityMax="2"/></x:xmpmeta>"#;

    #[test]
    fn the_map_is_found_behind_the_photo() {
        let seg = |m: u8, c: &[u8]| [&[0xFF, m][..], &((c.len() + 2) as u16).to_be_bytes(), c].concat();
        let xmp = |x: &str| [b"http://ns.adobe.com/xap/1.0/\0", x.as_bytes()].concat();
        let photo = [&[0xFF, 0xD8][..], &seg(0xE1, &xmp("nur ein Foto")), &vec![7; 2000], &[0xFF, 0xD9]].concat();
        let map = [&[0xFF, 0xD8][..], &seg(0xE1, &xmp(XMP)), &[0xFF, 0xDA, 0, 4, 1, 1]].concat();
        let (at, how) = find_gain(&[&photo[..], &map].concat()).unwrap();
        assert_eq!(at, photo.len());
        assert_eq!((how.min[2], how.max[0], how.gamma[1], how.off_sdr, how.off_hdr, how.cap), (-0.5, 2.0, 1.5, 0.1, 0.05, (0.0, 2.0)));
        assert_eq!(find_gain(&photo), None);
        assert_eq!(find_gain(b"kurz"), None);
        // one value a colour, written as a list
        let l = from_xmp("<hdrgm:GainMapMax><rdf:Seq><rdf:li>1</rdf:li><rdf:li>2.5</rdf:li><rdf:li>3</rdf:li></rdf:Seq></hdrgm:GainMapMax>").unwrap();
        assert_eq!((l.max, l.cap.1), ([1.0, 2.5, 3.0], 3.0));
        assert_eq!(from_xmp(&XMP.replace("hdrgm:Version", "hdrgm:BaseRenditionIsHDR=\"True\" hdrgm:Version")), None);
    }

    #[test]
    fn the_standards_numbers_are_read() {
        let n = |v: &[i32]| v.iter().flat_map(|v| v.to_be_bytes()).collect::<Vec<u8>>();
        let one = [vec![0, 0, 0, 0, 0], n(&[0, 1, 3, 2, -1, 2, 5, 2, 1, 1, 1, 64, 1, 32])].concat();
        let h = from_iso(&one).unwrap();
        assert_eq!((h.cap, h.min, h.max[1], h.gamma[2], h.off_sdr, h.off_hdr), ((0.0, 1.5), [-0.5; 3], 2.5, 1.0, 1.0 / 64.0, 1.0 / 32.0));
        let three = [vec![0, 0, 0, 0, 0x88], n(&[100, 0, 200, 0, 100, 100, 1, 1, 0, 200, 100, 1, 1, 0, 300, 100, 1, 1])].concat();
        assert_eq!(from_iso(&three).unwrap().max, [1.0, 2.0, 3.0]);
        assert_eq!(from_iso(&one[..20]), None);
    }

    /// The graphics card's sum against the same by hand, with Direct3D on the processor.
    #[test]
    fn both_pictures_are_joined_as_the_standard_says() {
        let p = crate::gfx::prepare(true).unwrap();
        let ctx = p.context();
        let how = from_xmp(XMP).unwrap();
        let (w, h) = (64u32, 32u32);
        let photo: Vec<u8> = (0..w * h).flat_map(|i| [(i % 64 * 4) as u8, 128, 200, 255]).collect();
        // the map has half the size and one value a half
        let px: Vec<u8> = (0..32 * 16).flat_map(|i| if i % 32 < 16 { [40, 40, 40, 255] } else { [255, 200, 100, 255] }).collect();
        let bits = |o| D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT { format: if o == D2D1_BITMAP_OPTIONS_NONE { DXGI_FORMAT_B8G8R8A8_UNORM } else { DXGI_FORMAT_R16G16B16A16_FLOAT }, alphaMode: if o == D2D1_BITMAP_OPTIONS_NONE { D2D1_ALPHA_MODE_IGNORE } else { D2D1_ALPHA_MODE_PREMULTIPLIED } },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: o,
            ..Default::default()
        };
        let size = D2D_SIZE_U { width: w, height: h };
        unsafe {
            let bmp = ctx.CreateBitmap(size, Some(photo.as_ptr() as *const _), w * 4, &bits(D2D1_BITMAP_OPTIONS_NONE)).unwrap();
            let target = ctx.CreateBitmap(size, None, 0, &bits(D2D1_BITMAP_OPTIONS_TARGET)).unwrap();
            // (a window at 125 % counts in units of its own: the photo still fills its place)
            ctx.SetDpi(120.0, 120.0);
            let read = ctx.CreateBitmap(size, None, 0, &bits(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW)).unwrap();
            for s in [Screen { peak: 1000.0, white: 200.0 }, Screen { peak: 400.0, white: 200.0 }, Screen { peak: 200.0, white: 200.0 }] {
                let j = join(ctx, &bmp, &Gain { w: 32, h: 16, px: px.clone(), how }, s).unwrap();
                draw(ctx, &target, &j, (w as f32 * 0.8, h as f32 * 0.8), &Matrix3x2::identity(), [0.0; 3], D2D1_INTERPOLATION_MODE_LINEAR).unwrap();
                read.CopyFromBitmap(None, &target, None).unwrap();
                let m = read.Map(D2D1_MAP_OPTIONS_READ).unwrap();
                for (x, y) in [(3usize, 4usize), (20, 9), (44, 20), (60, 30)] {
                    let at = m.bits.add(y * m.pitch as usize + x * 8) as *const u16;
                    let map: [u8; 3] = if x < 32 { [40; 3] } else { [100, 200, 255] };
                    let i = (y * 64 + x) * 4;
                    for c in 0..3 {
                        let got = half(*at.add(c));
                        let v = linear(photo[i + 2 - c] as f32 / 255.0);
                        let k = how.factor(c, map[c] as f32 / 255.0, how.weight(s));
                        let want = ((v + how.off_sdr) * k - how.off_hdr) * s.white / 80.0;
                        assert!((got - want).abs() < 0.01 + want.abs() * 0.01, "{s:?} {x},{y} Farbe {c}: {got} statt {want}");
                    }
                }
                read.Unmap().unwrap();
            }
        }
    }

    fn half(h: u16) -> f32 {
        let (s, e, m) = (h >> 15, (h >> 10 & 31) as i32, (h & 1023) as f32);
        let v = if e == 0 { m / 1024.0 * (-14f32).exp2() } else { (1.0 + m / 1024.0) * ((e - 15) as f32).exp2() };
        if s == 1 { -v } else { v }
    }

    /// Real files: GIMBO_VIEWER_TEST_HDRFILES names a folder; those with "hdr" in the name are.
    #[test]
    #[ignore]
    fn files_say_whether_they_are_hdr() {
        let Some(d) = std::env::var_os("GIMBO_VIEWER_TEST_HDRFILES") else { return };
        for p in std::fs::read_dir(d).unwrap().flatten().map(|e| e.path()).filter(|p| util::ext_lower(p) == "avif") {
            let is = util::file_name(&p).contains("hdr");
            assert_eq!(is_hdr_file(&p), is, "{}", p.display());
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            assert_eq!(light(&p).is_some(), is, "{}", p.display());
        }
    }
}
