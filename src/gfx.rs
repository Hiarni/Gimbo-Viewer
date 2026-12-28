//! Drawing: Direct3D 11 device, a composition swap chain shown through DirectComposition *above*
//! the child windows (mpv's video), Direct2D and DirectWrite on top. Everything is in DIPs.

use windows::Win32::Foundation::{HMODULE, HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::Com::IStream;
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{BOOL, Interface, PCWSTR, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

use crate::util;

pub type Rect = D2D_RECT_F;

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { left: x, top: y, right: x + w, bottom: y + h }
}
pub fn contains(r: &Rect, x: f32, y: f32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}
pub fn inset(r: &Rect, d: f32) -> Rect {
    Rect { left: r.left + d, top: r.top + d, right: r.right - d, bottom: r.bottom - d }
}
pub fn rw(r: &Rect) -> f32 {
    r.right - r.left
}
pub fn rh(r: &Rect) -> f32 {
    r.bottom - r.top
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}
pub const fn hex(v: u32) -> Color {
    Color { r: ((v >> 16) & 255) as f32 / 255.0, g: ((v >> 8) & 255) as f32 / 255.0, b: (v & 255) as f32 / 255.0, a: 1.0 }
}
pub const fn hexa(v: u32, a: f32) -> Color {
    let c = hex(v);
    Color { r: c.r, g: c.g, b: c.b, a }
}
impl Color {
    pub fn with_a(self, a: f32) -> Color {
        Color { a, ..self }
    }
    pub fn mix(self, o: Color, t: f32) -> Color {
        Color {
            r: util::lerp(self.r, o.r, t),
            g: util::lerp(self.g, o.g, t),
            b: util::lerp(self.b, o.b, t),
            a: util::lerp(self.a, o.a, t),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Font {
    Ui,
    UiSemi,
    Small,
    SmallSemi,
    Caps,
    Title,
    Big,
    Icon,
    IconBig,
    IconSmall,
}
const FONT_COUNT: usize = 10;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

pub struct Gfx {
    pub d3d: ID3D11Device,
    swap: IDXGISwapChain1,
    dcomp: IDCompositionDevice,
    _target: IDCompositionTarget,
    visual: IDCompositionVisual,
    overlay_shown: bool,
    pub factory: ID2D1Factory1,
    pub ctx: ID2D1DeviceContext,
    pub dw: IDWriteFactory,
    target: Option<ID2D1Bitmap1>,
    brush: ID2D1SolidColorBrush,
    grad_v: Option<ID2D1LinearGradientBrush>,
    checker: Option<ID2D1BitmapBrush>,
    fonts: Vec<IDWriteTextFormat>,
    mono: Option<(f32, IDWriteTextFormat)>,
    /// size in pixels and the scale DIP → pixel
    pub px_w: u32,
    pub px_h: u32,
    pub scale: f32,
    /// multiplies every alpha (fading the controls)
    pub alpha: f32,
    pub lost: bool,
    /// drawing on the processor until the GPU is ready
    pub warp: bool,
    /// a photo in full brightness under the drawing; whether this frame has one, and whether
    /// it is on screen
    below: Option<crate::hdr::Layer>,
    below_on: bool,
    below_shown: bool,
    /// new swap chain whose first frame is not on screen yet
    switch_pending: bool,
}

fn d2c(c: Color, alpha: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c.r, g: c.g, b: c.b, a: c.a * alpha }
}

static ICON_FLUENT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Windows 11's icon font is there (otherwise the older Segoe MDL2 Assets of Windows 10).
pub fn icon_font_is_fluent() -> bool {
    ICON_FLUENT.load(std::sync::atomic::Ordering::Relaxed)
}

fn family_exists(dw: &IDWriteFactory, name: PCWSTR) -> bool {
    unsafe {
        let mut coll = None;
        if dw.GetSystemFontCollection(&mut coll, false).is_err() {
            return false;
        }
        let Some(coll) = coll else { return false };
        let mut idx = 0u32;
        let mut exists = BOOL(0);
        coll.FindFamilyName(name, &mut idx, &mut exists).is_ok() && exists.as_bool()
    }
}

/// Device, factories and fonts: everything that needs no window, made on a worker thread
/// while the window is created (the driver load is the slowest part of the start).
pub struct Prepared {
    d3d: ID3D11Device,
    dxgi: IDXGIDevice1,
    factory2: IDXGIFactory2,
    dcomp: IDCompositionDevice,
    factory: ID2D1Factory1,
    ctx: ID2D1DeviceContext,
    brush: ID2D1SolidColorBrush,
    dw: IDWriteFactory,
    fonts: Vec<IDWriteTextFormat>,
    warp: bool,
}

// handed over once, used by one thread at a time
unsafe impl Send for Prepared {}

impl Prepared {
    #[cfg(test)]
    pub fn context(&self) -> &ID2D1DeviceContext {
        &self.ctx
    }
    pub fn is_warp(&self) -> bool {
        self.warp
    }
}

/// `warp`: Direct3D on the processor. Ready in a few milliseconds where the graphics driver
/// needs 150–400 ms to load, so the first frames come from it while the GPU starts up.
pub fn prepare(warp: bool) -> Result<Prepared> {
    let t = util::now();
    unsafe {
        let mut d3d: Option<ID3D11Device> = None;
        let levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_10_0];
        let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
        let mut warp = warp;
        if warp
            || D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), flags, Some(&levels), D3D11_SDK_VERSION, Some(&mut d3d), None, None)
                .is_err()
        {
            warp = true;
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, HMODULE::default(), flags, Some(&levels), D3D11_SDK_VERSION, Some(&mut d3d), None, None)?;
        }
        let d3d = d3d.unwrap();
        let dxgi: IDXGIDevice1 = d3d.cast()?;
        let _ = dxgi.SetMaximumFrameLatency(1);
        let adapter = dxgi.GetAdapter()?;
        let factory2: IDXGIFactory2 = adapter.GetParent()?;
        util::trace(&format!("D3D11 {} in {:.1} ms", if warp { "WARP" } else { "GPU" }, (util::now() - t) * 1000.0));
        let dcomp: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;

        let opts = D2D1_FACTORY_OPTIONS { debugLevel: D2D1_DEBUG_LEVEL_NONE };
        let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, Some(&opts))?;
        let device = factory.CreateDevice(&dxgi)?;
        let ctx = device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        ctx.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        ctx.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        let brush = ctx.CreateSolidColorBrush(&D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, None)?;
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;

        let ui_family: Vec<u16> =
            if family_exists(&dw, w!("Segoe UI Variable Text")) { util::wide("Segoe UI Variable Text") } else { util::wide("Segoe UI") };
        let display: Vec<u16> =
            if family_exists(&dw, w!("Segoe UI Variable Display")) { util::wide("Segoe UI Variable Display") } else { util::wide("Segoe UI") };
        let fluent = family_exists(&dw, w!("Segoe Fluent Icons"));
        ICON_FLUENT.store(fluent, std::sync::atomic::Ordering::Relaxed);
        let icons: Vec<u16> = if fluent { util::wide("Segoe Fluent Icons") } else { util::wide("Segoe MDL2 Assets") };
        let mk = |fam: &Vec<u16>, size: f32, weight: DWRITE_FONT_WEIGHT| -> Result<IDWriteTextFormat> {
            let f = dw.CreateTextFormat(PCWSTR(fam.as_ptr()), None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!(""))?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            Ok(f)
        };
        let fonts = vec![
            mk(&ui_family, 12.5, DWRITE_FONT_WEIGHT_NORMAL)?,
            mk(&ui_family, 12.5, DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
            mk(&ui_family, 11.5, DWRITE_FONT_WEIGHT_NORMAL)?,
            mk(&ui_family, 11.5, DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
            mk(&ui_family, 10.5, DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
            mk(&display, 17.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
            mk(&display, 22.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
            mk(&icons, 16.0, DWRITE_FONT_WEIGHT_NORMAL)?,
            mk(&icons, 20.0, DWRITE_FONT_WEIGHT_NORMAL)?,
            mk(&icons, 12.0, DWRITE_FONT_WEIGHT_NORMAL)?,
        ];
        debug_assert_eq!(fonts.len(), FONT_COUNT);
        util::trace(&format!("Grafik vorbereitet in {:.1} ms", (util::now() - t) * 1000.0));
        Ok(Prepared { d3d, dxgi, factory2, dcomp, factory, ctx, brush, dw, fonts, warp })
    }
}

impl Gfx {
    pub fn new(hwnd: HWND, px_w: u32, px_h: u32, scale: f32) -> Result<Gfx> {
        Gfx::with(prepare(false)?, hwnd, px_w, px_h, scale)
    }

    /// Finishes what `prepare` began on another thread: the swap chain and the window target.
    pub fn with(p: Prepared, hwnd: HWND, px_w: u32, px_h: u32, scale: f32) -> Result<Gfx> {
        let t = util::now();
        let Prepared { d3d, dxgi, factory2, dcomp, factory, ctx, brush, dw, fonts, warp } = p;
        unsafe {
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: px_w.max(1),
                Height: px_h.max(1),
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
                ..Default::default()
            };
            let swap = factory2.CreateSwapChainForComposition(&dxgi, &desc, None)?;
            // topmost: the drawing lies above the child windows, i.e. over mpv's video
            let target = dcomp.CreateTargetForHwnd(hwnd, true)?;
            let visual = dcomp.CreateVisual()?;
            visual.SetContent(&swap)?;
            target.SetRoot(&visual)?;
            dcomp.Commit()?;

            let mut g = Gfx {
                d3d,
                swap,
                dcomp,
                _target: target,
                visual,
                overlay_shown: true,
                factory,
                ctx,
                dw,
                target: None,
                brush,
                grad_v: None,
                checker: None,
                fonts,
                mono: None,
                px_w: px_w.max(1),
                px_h: px_h.max(1),
                scale,
                alpha: 1.0,
                lost: false,
                warp,
                below: None,
                below_on: false,
                below_shown: false,
                switch_pending: false,
            };
            g.bind_target()?;
            util::trace(&format!("Swapchain in {:.1} ms", (util::now() - t) * 1000.0));
            Ok(g)
        }
    }

    fn bind_target(&mut self) -> Result<()> {
        unsafe {
            let surface: IDXGISurface = self.swap.GetBuffer(0)?;
            let dpi = 96.0 * self.scale;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: dpi,
                dpiY: dpi,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                colorContext: std::mem::ManuallyDrop::new(None),
            };
            let bmp = self.ctx.CreateBitmapFromDxgiSurface(&surface, Some(&props))?;
            self.ctx.SetTarget(&bmp);
            self.ctx.SetDpi(dpi, dpi);
            self.target = Some(bmp);
        }
        Ok(())
    }

    pub fn resize(&mut self, px_w: u32, px_h: u32, scale: f32) {
        let (px_w, px_h) = (px_w.max(1), px_h.max(1));
        if px_w == self.px_w && px_h == self.px_h && (scale - self.scale).abs() < 1e-4 {
            return;
        }
        self.px_w = px_w;
        self.px_h = px_h;
        self.scale = scale;
        unsafe {
            self.ctx.SetTarget(None);
            self.target = None;
            if self.swap.ResizeBuffers(0, px_w, px_h, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0)).is_err() {
                self.lost = true;
                return;
            }
        }
        if self.bind_target().is_err() {
            self.lost = true;
        }
    }

    /// Size in DIPs.
    pub fn size(&self) -> (f32, f32) {
        (self.px_w as f32 / self.scale, self.px_h as f32 / self.scale)
    }

    pub fn begin(&mut self, clear: Color) {
        unsafe {
            self.ctx.BeginDraw();
            self.ctx.SetTransform(&Matrix3x2::identity());
            self.ctx.Clear(Some(&d2c(clear, 1.0)));
        }
    }

    pub fn end(&mut self) {
        unsafe {
            if self.ctx.EndDraw(None, None).is_err() {
                self.lost = true;
                return;
            }
            let hr = self.swap.Present(1, DXGI_PRESENT(0));
            if hr.is_err() {
                self.lost = true;
            }
            // (only now that the drawing covers its place)
            if self.below_shown && !self.below_on {
                self.below_shown = false;
                if let Some(b) = &self.below {
                    let _ = b.visual.SetContent(None);
                    let _ = self.dcomp.Commit();
                }
            }
            if self.switch_pending {
                // the new chain has its first frame: show it instead of the old one
                self.switch_pending = false;
                if self.overlay_shown {
                    let _ = self.visual.SetContent(&self.swap);
                }
                let _ = self.dcomp.Commit();
            }
        }
    }

    /// Moves drawing to the device in `p` (the GPU). The composition visual stays, only its
    /// swap chain is replaced once the new one holds a frame, so nothing flickers. Bitmaps of
    /// the old device are invalid afterwards.
    pub fn adopt(&mut self, p: Prepared) -> Result<()> {
        let t = util::now();
        unsafe {
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: self.px_w,
                Height: self.px_h,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
                ..Default::default()
            };
            let swap = p.factory2.CreateSwapChainForComposition(&p.dxgi, &desc, None)?;
            self.ctx.SetTarget(None);
            self.target = None;
            self.d3d = p.d3d;
            self.below = None;
            (self.below_on, self.below_shown) = (false, false);
            self.swap = swap;
            self.factory = p.factory;
            self.ctx = p.ctx;
            self.brush = p.brush;
            self.grad_v = None;
            self.checker = None;
            self.warp = p.warp;
            self.bind_target()?;
            self.switch_pending = true;
        }
        util::trace(&format!("auf GPU umgestellt in {:.1} ms", (util::now() - t) * 1000.0));
        Ok(())
    }

    /// A photo in full brightness, in a layer of its own under the drawing (which must stay
    /// clear where it is to be seen).
    pub fn draw_below(&mut self, j: &crate::hdr::Joined, full: (f32, f32), view: &Matrix3x2, back: [f32; 3], how: D2D1_INTERPOLATION_MODE) -> Option<()> {
        if self.below.is_none() {
            self.below = Some(self.make_below().map_err(|e| util::trace(&format!("HDR-Ebene geht nicht: {}", e.message()))).ok()?);
        }
        let size = (self.px_w, self.px_h);
        let dpi = 96.0 * self.scale;
        let b = self.below.as_mut()?;
        unsafe {
            if b.size != size {
                b.target = None;
                b.swap.ResizeBuffers(0, size.0, size.1, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0)).ok()?;
                b.size = size;
            }
            if b.target.as_ref().is_none_or(|t| {
                let (mut x, mut y) = (0.0, 0.0);
                t.GetDpi(&mut x, &mut y);
                x != dpi
            }) {
                let surface: IDXGISurface = b.swap.GetBuffer(0).ok()?;
                let props = D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_R16G16B16A16_FLOAT, alphaMode: D2D1_ALPHA_MODE_IGNORE },
                    dpiX: dpi,
                    dpiY: dpi,
                    bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                    colorContext: std::mem::ManuallyDrop::new(None),
                };
                b.target = Some(self.ctx.CreateBitmapFromDxgiSurface(&surface, Some(&props)).ok()?);
            }
            crate::hdr::draw(&self.ctx, b.target.as_ref()?, j, full, view, back, how).map_err(|e| util::trace(&format!("HDR-Bild geht nicht: {}", e.message()))).ok()?;
            b.swap.Present(0, DXGI_PRESENT(0)).ok().ok()?;
            if !self.below_shown {
                b.visual.SetContent(&b.swap).ok()?;
                self.dcomp.Commit().ok()?;
                self.below_shown = true;
            }
        }
        self.below_on = true;
        Some(())
    }

    pub fn hide_below(&mut self) {
        self.below_on = false;
    }

    fn make_below(&self) -> Result<crate::hdr::Layer> {
        unsafe {
            let dxgi: IDXGIDevice1 = self.d3d.cast()?;
            let factory: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: self.px_w,
                Height: self.px_h,
                Format: DXGI_FORMAT_R16G16B16A16_FLOAT,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_IGNORE,
                Flags: 0,
                ..Default::default()
            };
            let swap = factory.CreateSwapChainForComposition(&dxgi, &desc, None)?;
            swap.cast::<IDXGISwapChain3>()?.SetColorSpace1(DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709)?;
            // one visual holds both: the photo behind, the drawing in front
            let (root, visual) = (self.dcomp.CreateVisual()?, self.dcomp.CreateVisual()?);
            self._target.SetRoot(&root)?;
            root.AddVisual(&self.visual, false, None)?;
            root.AddVisual(&visual, false, &self.visual)?;
            self.dcomp.Commit()?;
            Ok(crate::hdr::Layer { swap, visual, target: None, size: (self.px_w, self.px_h) })
        }
    }

    /// Removes the drawing from the composition while nothing of it is visible, so the video
    /// can go straight to the screen (independent flip).
    pub fn show_overlay(&mut self, on: bool) {
        if on == self.overlay_shown {
            return;
        }
        self.overlay_shown = on;
        unsafe {
            let _ = if on { self.visual.SetContent(&self.swap) } else { self.visual.SetContent(None) };
            let _ = self.dcomp.Commit();
        }
    }

    // ------------------------------------------------------------ primitives

    fn b(&self, c: Color) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&d2c(c, self.alpha)) };
        &self.brush
    }

    pub fn set_transform(&self, m: &Matrix3x2) {
        unsafe { self.ctx.SetTransform(m) }
    }
    pub fn reset_transform(&self) {
        unsafe { self.ctx.SetTransform(&Matrix3x2::identity()) }
    }

    pub fn fill(&self, r: Rect, c: Color) {
        unsafe { self.ctx.FillRectangle(&r, self.b(c)) }
    }
    pub fn fill_round(&self, r: Rect, radius: f32, c: Color) {
        let rr = D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius };
        unsafe { self.ctx.FillRoundedRectangle(&rr, self.b(c)) }
    }
    pub fn stroke_round(&self, r: Rect, radius: f32, c: Color, w: f32) {
        let r = inset(&r, w / 2.0);
        let rr = D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius };
        unsafe { self.ctx.DrawRoundedRectangle(&rr, self.b(c), w, None) }
    }
    pub fn circle(&self, cx: f32, cy: f32, r: f32, c: Color) {
        let e = D2D1_ELLIPSE { point: Vector2 { X: cx, Y: cy }, radiusX: r, radiusY: r };
        unsafe { self.ctx.FillEllipse(&e, self.b(c)) }
    }


    /// Filled polygon (closed).
    pub fn poly(&self, pts: &[(f32, f32)], c: Color) {
        let Some((&(x0, y0), rest)) = pts.split_first() else { return };
        unsafe {
            let Ok(geo) = self.factory.CreatePathGeometry() else { return };
            let Ok(sink) = geo.Open() else { return };
            sink.BeginFigure(Vector2 { X: x0, Y: y0 }, D2D1_FIGURE_BEGIN_FILLED);
            let v: Vec<Vector2> = rest.iter().map(|&(x, y)| Vector2 { X: x, Y: y }).collect();
            sink.AddLines(&v);
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            if sink.Close().is_ok() {
                self.ctx.FillGeometry(&geo, self.b(c), None);
            }
        }
    }

    /// Rounded box with a diagonal gradient (top left -> bottom right), like the app icon's tile.
    pub fn fill_round_dgrad(&self, r: Rect, radius: f32, c0: Color, c1: Color) {
        unsafe {
            let stops = [
                D2D1_GRADIENT_STOP { position: 0.0, color: d2c(c0, self.alpha) },
                D2D1_GRADIENT_STOP { position: 1.0, color: d2c(c1, self.alpha) },
            ];
            let Ok(coll) = ID2D1RenderTarget::CreateGradientStopCollection(&self.ctx, &stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
            let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: Vector2 { X: r.left, Y: r.top },
                endPoint: Vector2 { X: r.right, Y: r.bottom },
            };
            if let Ok(b) = self.ctx.CreateLinearGradientBrush(&props, None, &coll) {
                let rr = D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius };
                self.ctx.FillRoundedRectangle(&rr, &b);
            }
        }
    }

    /// Soft shadow under a rounded box, from a few widening translucent layers.
    pub fn shadow(&self, r: Rect, radius: f32, strength: f32) {
        for i in 1..=6 {
            let d = i as f32 * 2.2;
            let rr = Rect { left: r.left - d, top: r.top - d + 4.0, right: r.right + d, bottom: r.bottom + d + 4.0 };
            self.fill_round(rr, radius + d, hexa(0x000000, 0.055 * strength));
        }
    }

    /// Vertical gradient from `top` to `bottom` colour.
    pub fn fill_vgrad(&mut self, r: Rect, top: Color, bottom: Color) {
        unsafe {
            // a smooth ease (three stops) looks calmer than a straight ramp
            let mid = top.mix(bottom, 0.62);
            let stops = [
                D2D1_GRADIENT_STOP { position: 0.0, color: d2c(top, self.alpha) },
                D2D1_GRADIENT_STOP { position: 0.45, color: d2c(mid, self.alpha) },
                D2D1_GRADIENT_STOP { position: 1.0, color: d2c(bottom, self.alpha) },
            ];
            let Ok(coll) = ID2D1RenderTarget::CreateGradientStopCollection(&self.ctx, &stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
            let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: Vector2 { X: r.left, Y: r.top },
                endPoint: Vector2 { X: r.left, Y: r.bottom },
            };
            if let Ok(b) = self.ctx.CreateLinearGradientBrush(&props, None, &coll) {
                self.ctx.FillRectangle(&r, &b);
            }
            self.grad_v = None;
        }
    }

    pub fn fmt(&self, f: Font) -> &IDWriteTextFormat {
        &self.fonts[f as usize]
    }

    /// One line of text in `r`, vertically centred.
    pub fn text(&self, s: &str, f: Font, r: Rect, c: Color, align: Align) {
        let w = util::wstr(s);
        self.text_w(&w, f, r, c, align);
    }

    pub fn text_w(&self, w: &[u16], f: Font, r: Rect, c: Color, align: Align) {
        let fmt = self.fmt(f);
        unsafe {
            let _ = fmt.SetTextAlignment(match align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            });
            let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let trim = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
            let sign = self.dw.CreateEllipsisTrimmingSign(fmt).ok();
            let _ = fmt.SetTrimming(&trim, sign.as_ref());
            self.ctx.DrawText(w, fmt, &r, self.b(c), D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL);
        }
    }

    /// Wrapped text from the top of `r`; returns the height used.
    pub fn text_wrap(&self, s: &str, f: Font, r: Rect, c: Color) -> f32 {
        let w = util::wstr(s);
        unsafe {
            let Ok(layout) = self.dw.CreateTextLayout(&w, self.fmt(f), rw(&r), rh(&r).max(1.0)) else { return 0.0 };
            let _ = layout.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
            let _ = layout.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);
            let _ = layout.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
            self.ctx.DrawTextLayout(Vector2 { X: r.left, Y: r.top }, &layout, self.b(c), D2D1_DRAW_TEXT_OPTIONS_CLIP);
            let mut m = DWRITE_TEXT_METRICS::default();
            let _ = layout.GetMetrics(&mut m);
            m.height
        }
    }

    /// Height of `s` wrapped to `width`.
    pub fn measure_wrap(&self, s: &str, f: Font, width: f32) -> f32 {
        let w = util::wstr(s);
        unsafe {
            let Ok(layout) = self.dw.CreateTextLayout(&w, self.fmt(f), width.max(1.0), 10000.0) else { return 0.0 };
            let _ = layout.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
            let mut m = DWRITE_TEXT_METRICS::default();
            let _ = layout.GetMetrics(&mut m);
            m.height
        }
    }

    pub fn measure(&self, s: &str, f: Font) -> f32 {
        let w = util::wstr(s);
        unsafe {
            let Ok(layout) = self.dw.CreateTextLayout(&w, self.fmt(f), 10000.0, 100.0) else { return 0.0 };
            let mut m = DWRITE_TEXT_METRICS::default();
            let _ = layout.GetMetrics(&mut m);
            m.widthIncludingTrailingWhitespace
        }
    }

    /// A glyph of the icon font, centred on (cx, cy).
    pub fn icon(&self, glyph: char, f: Font, cx: f32, cy: f32, c: Color) {
        let mut buf = [0u16; 2];
        let s = glyph.encode_utf16(&mut buf);
        let r = Rect { left: cx - 20.0, top: cy - 20.0, right: cx + 20.0, bottom: cy + 20.0 };
        let fmt = self.fmt(f);
        unsafe {
            let _ = fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
            let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            self.ctx.DrawText(s, fmt, &r, self.b(c), D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
        }
    }

    pub fn push_clip(&self, r: Rect) {
        unsafe { self.ctx.PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) }
    }
    pub fn pop_clip(&self) {
        unsafe { self.ctx.PopAxisAlignedClip() }
    }

    /// Clips to a rounded rectangle until `pop_layer`.
    pub fn push_round(&self, r: Rect, radius: f32) {
        unsafe {
            let rr = D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius };
            let Ok(geo) = self.factory.CreateRoundedRectangleGeometry(&rr) else {
                self.ctx.PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                return;
            };
            let p = D2D1_LAYER_PARAMETERS1 {
                contentBounds: r,
                geometricMask: std::mem::ManuallyDrop::new(Some(geo.cast().unwrap())),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: 1.0,
                opacityBrush: std::mem::ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS1_NONE,
            };
            self.ctx.PushLayer(&p, None);
            let _ = std::mem::ManuallyDrop::into_inner(p.geometricMask);
        }
    }
    pub fn pop_layer(&self) {
        unsafe { self.ctx.PopLayer() }
    }

    // ------------------------------------------------------------ bitmaps

    /// GPU bitmap from premultiplied BGRA pixels.
    pub fn bitmap(&self, w: u32, h: u32, stride: u32, pixels: &[u8], opaque: bool) -> Option<ID2D1Bitmap1> {
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: if opaque { D2D1_ALPHA_MODE_IGNORE } else { D2D1_ALPHA_MODE_PREMULTIPLIED },
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
            colorContext: std::mem::ManuallyDrop::new(None),
        };
        unsafe { self.ctx.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(pixels.as_ptr() as *const _), stride, &props).ok() }
    }

    /// A monospaced format for text files, kept while the size stays.
    pub fn mono(&mut self, size: f32, line: f32) -> IDWriteTextFormat {
        if let Some((s, f)) = &self.mono {
            if *s == size {
                return f.clone();
            }
        }
        unsafe {
            let mut family = w!("Consolas");
            if let Ok(sys) = { let mut c = None; self.dw.GetSystemFontCollection(&mut c, false).map(|_| c) } {
                if let Some(sys) = sys {
                    let mut idx = 0u32;
                    let mut exists = windows::core::BOOL(0);
                    if sys.FindFamilyName(w!("Cascadia Mono"), &mut idx, &mut exists).is_ok() && exists.as_bool() {
                        family = w!("Cascadia Mono");
                    }
                }
            }
            let f = self
                .dw
                .CreateTextFormat(family, None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!(""))
                .unwrap_or_else(|_| self.fonts[Font::Ui as usize].clone());
            let _ = f.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, line, line * 0.78);
            // a tab every four characters, as wide as this font's are
            let ten: Vec<u16> = "0000000000".encode_utf16().collect();
            let advance = self
                .dw
                .CreateTextLayout(&ten, &f, 10000.0, 100.0)
                .ok()
                .and_then(|l| {
                    let mut m = DWRITE_TEXT_METRICS::default();
                    l.GetMetrics(&mut m).ok().map(|_| m.widthIncludingTrailingWhitespace / 10.0)
                })
                .filter(|a| *a > 0.0)
                .unwrap_or(size * 0.6);
            let _ = f.SetIncrementalTabStop(advance * 4.0);
            self.mono = Some((size, f.clone()));
            f
        }
    }

    /// A format in a font from a file (for the font view).
    pub fn custom_format(&self, family: &str, coll: &IDWriteFontCollection, weight: u32, italic: bool, size: f32) -> Option<IDWriteTextFormat> {
        let fam = util::wide(family);
        unsafe {
            self.dw
                .CreateTextFormat(
                    PCWSTR(fam.as_ptr()),
                    coll,
                    DWRITE_FONT_WEIGHT(weight as i32),
                    if italic { DWRITE_FONT_STYLE_ITALIC } else { DWRITE_FONT_STYLE_NORMAL },
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!(""),
                )
                .ok()
        }
    }

    /// Text in a given format; `wrap` breaks long lines. Returns the height used.
    pub fn text_fmt(&self, s: &str, fmt: &IDWriteTextFormat, r: Rect, c: Color, align: Align, wrap: bool) -> f32 {
        let w = util::wstr(s);
        unsafe {
            let Ok(layout) = self.dw.CreateTextLayout(&w, fmt, rw(&r).max(1.0), rh(&r).max(1.0)) else { return 0.0 };
            let _ = layout.SetWordWrapping(if wrap { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP });
            let _ = layout.SetTextAlignment(match align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            });
            let _ = layout.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
            self.ctx.DrawTextLayout(Vector2 { X: r.left, Y: r.top }, &layout, self.b(c), D2D1_DRAW_TEXT_OPTIONS_CLIP);
            let mut m = DWRITE_TEXT_METRICS::default();
            let _ = layout.GetMetrics(&mut m);
            m.height
        }
    }

    /// How tall `s` is laid out at `width`.
    pub fn text_height(&self, s: &str, fmt: &IDWriteTextFormat, width: f32, wrap: bool) -> f32 {
        let Some(l) = self.layout(s, fmt, width, wrap) else { return 0.0 };
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe {
            let _ = l.GetMetrics(&mut m);
        }
        m.height
    }

    fn layout(&self, s: &str, fmt: &IDWriteTextFormat, width: f32, wrap: bool) -> Option<IDWriteTextLayout> {
        let w = util::wstr(s);
        unsafe {
            let l = self.dw.CreateTextLayout(&w, fmt, width.max(1.0), 10_000.0).ok()?;
            let _ = l.SetWordWrapping(if wrap { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP });
            Some(l)
        }
    }

    /// The character (index in chars) before which the point (x, y) inside the laid-out text lies.
    pub fn hit_text(&self, s: &str, fmt: &IDWriteTextFormat, width: f32, wrap: bool, x: f32, y: f32) -> usize {
        let Some(l) = self.layout(s, fmt, width, wrap) else { return 0 };
        let (mut trailing, mut inside) = (BOOL(0), BOOL(0));
        let mut m = DWRITE_HIT_TEST_METRICS::default();
        unsafe {
            if l.HitTestPoint(x, y, &mut trailing, &mut inside, &mut m).is_err() {
                return 0;
            }
        }
        let u16pos = m.textPosition as usize + if trailing.as_bool() { m.length as usize } else { 0 };
        char_of_u16(s, u16pos)
    }

    /// Boxes (relative to the text's top left) that cover the chars `a..b` as laid out.
    pub fn text_boxes(&self, s: &str, fmt: &IDWriteTextFormat, width: f32, wrap: bool, a: usize, b: usize) -> Vec<Rect> {
        let Some(l) = self.layout(s, fmt, width, wrap) else { return Vec::new() };
        let (ua, ub) = (u16_of_char(s, a), u16_of_char(s, b));
        if ub <= ua {
            return Vec::new();
        }
        let mut buf = vec![DWRITE_HIT_TEST_METRICS::default(); 16];
        let mut n = 0u32;
        unsafe {
            if l.HitTestTextRange(ua as u32, (ub - ua) as u32, 0.0, 0.0, Some(&mut buf), &mut n).is_err() {
                if n as usize <= buf.len() {
                    return Vec::new();
                }
                buf = vec![DWRITE_HIT_TEST_METRICS::default(); n as usize];
                if l.HitTestTextRange(ua as u32, (ub - ua) as u32, 0.0, 0.0, Some(&mut buf), &mut n).is_err() {
                    return Vec::new();
                }
            }
        }
        buf.iter().take(n as usize).map(|m| rect(m.left, m.top, m.width, m.height)).collect()
    }

    /// One pixel of a bitmap (B, G, R, A), for the magnifier.
    pub fn read_pixel(&self, bmp: &ID2D1Bitmap1, x: u32, y: u32) -> Option<[u8; 4]> {
        unsafe {
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: bmp.GetPixelFormat(),
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                colorContext: std::mem::ManuallyDrop::new(None),
            };
            let tmp = self.ctx.CreateBitmap(D2D_SIZE_U { width: 1, height: 1 }, None, 0, &props).ok()?;
            tmp.CopyFromBitmap(Some(&D2D_POINT_2U { x: 0, y: 0 }), bmp, Some(&D2D_RECT_U { left: x, top: y, right: x + 1, bottom: y + 1 })).ok()?;
            let m = tmp.Map(D2D1_MAP_OPTIONS_READ).ok()?;
            let p = std::slice::from_raw_parts(m.bits, 4);
            let v = [p[0], p[1], p[2], p[3]];
            let _ = tmp.Unmap();
            Some(v)
        }
    }

    pub fn draw_bitmap(&self, bmp: &ID2D1Bitmap1, dest: Rect, opacity: f32, mode: D2D1_INTERPOLATION_MODE) {
        unsafe { self.ctx.DrawBitmap(bmp, Some(&dest), opacity * self.alpha, mode, None, None) }
    }

    pub fn draw_bitmap_src(&self, bmp: &ID2D1Bitmap1, dest: Rect, src: Rect, opacity: f32, mode: D2D1_INTERPOLATION_MODE) {
        unsafe { self.ctx.DrawBitmap(bmp, Some(&dest), opacity * self.alpha, mode, Some(&src), None) }
    }

    /// Fills `r` with a fine grey checkerboard (behind transparent pictures).
    pub fn checkerboard(&mut self, r: Rect) {
        unsafe {
            if self.checker.is_none() {
                let n = 8u32;
                let mut px = vec![0u8; (n * n * 4 * 4) as usize];
                for y in 0..2 * n {
                    for x in 0..2 * n {
                        let dark = ((x / n) + (y / n)) % 2 == 0;
                        let v = if dark { 0x2A } else { 0x36 };
                        let i = ((y * 2 * n + x) * 4) as usize;
                        px[i..i + 4].copy_from_slice(&[v, v, v, 255]);
                    }
                }
                if let Some(bmp) = self.bitmap(2 * n, 2 * n, 2 * n * 4, &px, true) {
                    let bp = D2D1_BITMAP_BRUSH_PROPERTIES1 {
                        extendModeX: D2D1_EXTEND_MODE_WRAP,
                        extendModeY: D2D1_EXTEND_MODE_WRAP,
                        interpolationMode: D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                    };
                    self.checker = self.ctx.CreateBitmapBrush(&bmp, Some(&bp), None).ok().and_then(|b| b.cast().ok());
                }
            }
            if let Some(b) = &self.checker {
                b.SetOpacity(self.alpha);
                self.ctx.FillRectangle(&r, b);
            }
        }
    }

    // ------------------------------------------------------------ svg

    pub fn svg(&self, data: &[u8], vw: f32, vh: f32) -> Option<ID2D1SvgDocument> {
        unsafe {
            let ctx5: ID2D1DeviceContext5 = self.ctx.cast().ok()?;
            let stream: IStream = SHCreateMemStream(Some(data))?;
            ctx5.CreateSvgDocument(&stream, D2D_SIZE_F { width: vw.max(1.0), height: vh.max(1.0) }).ok()
        }
    }

    pub fn draw_svg(&self, doc: &ID2D1SvgDocument) {
        unsafe {
            if let Ok(ctx5) = self.ctx.cast::<ID2D1DeviceContext5>() {
                ctx5.DrawSvgDocument(doc);
            }
        }
    }

    /// A small picture of an SVG (longest side `size` pixels), for the film strip.
    pub fn svg_thumb(&self, data: &[u8], size: u32) -> Option<(ID2D1Bitmap1, u32, u32)> {
        let (vw, vh) = svg_size(data);
        let k = size as f32 / vw.max(vh);
        let (w, h) = (((vw * k).round() as u32).max(1), ((vh * k).round() as u32).max(1));
        let doc = self.svg(data, vw, vh)?;
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
            colorContext: std::mem::ManuallyDrop::new(None),
        };
        unsafe {
            let bmp = self.ctx.CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &props).ok()?;
            let old = self.ctx.GetTarget().ok();
            let mut old_tf = Matrix3x2::identity();
            self.ctx.GetTransform(&mut old_tf);
            // the target's own 96 dpi does not count, the context keeps the window's: drawn with
            // that, only the top left of the picture would fit
            let (mut dx, mut dy) = (96.0, 96.0);
            self.ctx.GetDpi(&mut dx, &mut dy);
            self.ctx.SetTarget(&bmp);
            self.ctx.SetDpi(96.0, 96.0);
            self.ctx.BeginDraw();
            self.ctx.Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }));
            self.ctx.SetTransform(&Matrix3x2::scale(k, k));
            if let Ok(ctx5) = self.ctx.cast::<ID2D1DeviceContext5>() {
                ctx5.DrawSvgDocument(&doc);
            }
            let ok = self.ctx.EndDraw(None, None).is_ok();
            self.ctx.SetTransform(&old_tf);
            self.ctx.SetTarget(old.as_ref());
            self.ctx.SetDpi(dx, dy);
            ok.then_some((bmp, w, h))
        }
    }

    /// Window client area in pixels.
    pub fn client_px(hwnd: HWND) -> (u32, u32) {
        let mut r = RECT::default();
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut r);
        }
        ((r.right - r.left).max(1) as u32, (r.bottom - r.top).max(1) as u32)
    }
}

/// The intrinsic size of an SVG (width/height, else viewBox), for fitting.
pub fn svg_size(data: &[u8]) -> (f32, f32) {
    let s = String::from_utf8_lossy(&data[..data.len().min(4096)]);
    let Some(start) = s.find("<svg") else { return (512.0, 512.0) };
    let tag = &s[start..s[start..].find('>').map(|e| start + e).unwrap_or(s.len())];
    let attr = |name: &str| -> Option<String> {
        // (each may stand on a line of its own, with room around the =)
        let v = tag.match_indices(name).find_map(|(i, _)| {
            tag[..i].ends_with(char::is_whitespace).then(|| tag[i + name.len()..].trim_start().strip_prefix('='))?
        })?;
        let v = v.trim_start();
        let q = v.chars().next()?;
        // the quote may be more than one byte (” from a word processor)
        let rest = &v[q.len_utf8()..];
        Some(rest[..rest.find(q)?].to_string())
    };
    let num = |v: &str| -> Option<f32> {
        let v = v.trim().trim_end_matches("px");
        if v.ends_with('%') { None } else { v.parse().ok() }
    };
    if let (Some(w), Some(h)) = (attr("width").and_then(|v| num(&v)), attr("height").and_then(|v| num(&v))) {
        if w > 0.0 && h > 0.0 {
            return (w, h);
        }
    }
    if let Some(vb) = attr("viewBox") {
        let n: Vec<f32> = vb.split(|c: char| c.is_whitespace() || c == ',').filter_map(|x| x.parse().ok()).collect();
        if n.len() == 4 && n[2] > 0.0 && n[3] > 0.0 {
            return (n[2], n[3]);
        }
    }
    (512.0, 512.0)
}

/// Index in chars of a UTF-16 position (DirectWrite counts in UTF-16).
pub fn char_of_u16(s: &str, pos: usize) -> usize {
    let mut u = 0;
    for (i, c) in s.chars().enumerate() {
        if u >= pos {
            return i;
        }
        u += c.len_utf16();
    }
    s.chars().count()
}

pub fn u16_of_char(s: &str, ch: usize) -> usize {
    s.chars().take(ch).map(char::len_utf16).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn svg_size_with_odd_quotes() {
        assert_eq!(svg_size(b"<svg width=\"40\" height='30'>"), (40.0, 30.0));
        assert_eq!(svg_size("<svg width=\u{201d}40\u{201d} height=\u{201d}30\u{201d}>".as_bytes()), (40.0, 30.0));
        // as drawing programs write it
        assert_eq!(svg_size(b"<svg\n\twidth = \"40\"\r\n\theight=\"30\">"), (40.0, 30.0));
        assert_eq!(svg_size(b"<svg stroke-width=\"2\"\n  viewBox=\"0\n0,\t64 48\">"), (64.0, 48.0));
        // a broken byte after = becomes a three byte stand-in
        let _ = svg_size(b"<svg width=\xff100\xff height=\xff50\xff>");
    }
}
