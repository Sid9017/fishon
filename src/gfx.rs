//! Pixel drawing, in the H106 game's style: everything is drawn into a low
//! resolution canvas (240 pixels tall, 320 wide on the R36S's 4:3 screen and
//! wider on wide windows) with hard edges and flat colours, then scaled up by
//! a whole number with nearest-neighbour sampling. Gradients are colour bands
//! with ordered dithering between them; text is a 12 px pixel font, with the
//! H106 game's own 5×7 glyphs for small numbers.
//!
//! The canvas origin is the 320-wide centre column: `edges()` says how far a
//! wider canvas reaches left and right of it.

use raylib_sys::{
    self as ffi, Camera2D, Color, Font, GlyphInfo, Image, Rectangle, RenderTexture2D, Texture2D, Vector2,
};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ffi::CString;

pub const W: f32 = 320.0;
pub const H: f32 = 240.0;
/// The widest canvas a wide window gets, so a cinema-shaped window doesn't show the world's edges.
const MAX_W: i32 = 428;

/// Fusion Pixel 12 px (Simplified Chinese), subset to the game's text (SIL Open Font License).
static FONT: &[u8] = include_bytes!("../assets/fonts/FusionPixel12-subset.ttf");
/// The size to rasterize the font at, in raylib's terms (its line height:
/// 1600 units with 100 units a pixel), which puts every glyph on the pixel grid
/// of its 12-pixel em.
pub const FONT_PX: i32 = 16;

thread_local! {
    static VERTS: Cell<usize> = const { Cell::new(0) };
    static CANVAS: RefCell<Option<RenderTexture2D>> = const { RefCell::new(None) };
    static FRAME: Cell<Frame> = const { Cell::new(Frame { cw: 320, scale: 2.0, ox: 0.0, oy: 0.0 }) };
    static PATTERNS: RefCell<Option<[Texture2D; 3]>> = const { RefCell::new(None) };
    static ATLAS: RefCell<Option<Atlas>> = const { RefCell::new(None) };
    static RETIRED: RefCell<Vec<Texture2D>> = const { RefCell::new(Vec::new()) };
}

fn count(n: usize) {
    VERTS.with(|v| v.set(v.get() + n));
}

/// Vertices drawn since the frame began (keep a frame under a few thousand on the handheld).
pub fn vertices() -> usize {
    VERTS.with(|v| v.get())
}

#[derive(Clone, Copy)]
struct Frame {
    /// The canvas's width in pixels (its height is always 240).
    cw: i32,
    /// Window points per canvas pixel.
    scale: f32,
    ox: f32,
    oy: f32,
}

pub const fn rgb(hex: u32) -> Color {
    Color { r: (hex >> 16) as u8, g: (hex >> 8) as u8, b: hex as u8, a: 255 }
}

pub fn fade(c: Color, a: f32) -> Color {
    Color { a: (c.a as f32 * a.clamp(0.0, 1.0)) as u8, ..c }
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color { r: l(a.r, b.r), g: l(a.g, b.g), b: l(a.b, b.b), a: l(a.a, b.a) }
}

/// Darker (k < 1) or lighter (k > 1) in the same hue.
pub fn shade(c: Color, k: f32) -> Color {
    if k < 1.0 {
        mix(c, rgb(0x000000), 1.0 - k)
    } else {
        mix(c, rgb(0xFFFFFF), k - 1.0)
    }
}

pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Overshoots a little and settles: for things that pop in.
pub fn ease_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0) - 1.0;
    1.0 + t * t * (2.7 * t + 1.7)
}

// ---- The canvas ---------------------------------------------------------

/// The canvas's edges this frame in canvas pixels: (left, top, right, bottom).
/// The centre column is 0..320; a wider canvas reaches below 0 and past 320.
pub fn edges() -> (f32, f32, f32, f32) {
    let extra = (FRAME.with(|f| f.get()).cw as f32 - W) / 2.0;
    (-extra, 0.0, W + extra, H)
}

fn screen() -> (f32, f32) {
    unsafe { (ffi::GetScreenWidth() as f32, ffi::GetScreenHeight() as f32) }
}

/// Sizes the canvas to the window and starts drawing into it.
pub fn begin_frame(shake: (f32, f32)) {
    VERTS.with(|v| v.set(0));
    RETIRED.with(|r| {
        for t in r.borrow_mut().drain(..) {
            unsafe { ffi::UnloadTexture(t) };
        }
    });
    let (sw, sh) = screen();
    let fit = (sw / W).min(sh / H);
    // Whole-number scaling keeps every pixel the same size; below 1× the canvas just shrinks.
    let scale = if fit >= 1.0 { fit.floor() } else { fit.max(0.05) };
    let cw = ((sw / scale).floor() as i32).clamp(W as i32, MAX_W) & !1;
    let frame = Frame { cw, scale, ox: ((sw - cw as f32 * scale) / 2.0).floor(), oy: ((sh - H * scale) / 2.0).floor() };
    FRAME.with(|f| f.set(frame));
    CANVAS.with(|c| {
        let mut c = c.borrow_mut();
        if c.is_some_and(|t| t.texture.width != cw) {
            if let Some(t) = c.take() {
                unsafe { ffi::UnloadRenderTexture(t) };
            }
        }
        if c.is_none() {
            let t = unsafe { ffi::LoadRenderTexture(cw, H as i32) };
            unsafe { ffi::SetTextureFilter(t.texture, ffi::TextureFilter::TEXTURE_FILTER_POINT as i32) };
            *c = Some(t);
        }
        unsafe {
            ffi::BeginTextureMode(c.unwrap());
            ffi::ClearBackground(rgb(0x000000));
            ffi::BeginMode2D(Camera2D {
                offset: Vector2 { x: ((cw as f32 - W) / 2.0 + shake.0).round(), y: shake.1.round() },
                target: Vector2 { x: 0.0, y: 0.0 },
                rotation: 0.0,
                zoom: 1.0,
            });
        }
    });
}

/// Finishes the canvas and scales it onto the window. The caller ends the drawing.
pub fn end_frame() {
    let f = FRAME.with(|f| f.get());
    CANVAS.with(|c| {
        let Some(t) = *c.borrow() else { return };
        unsafe {
            ffi::EndMode2D();
            ffi::EndTextureMode();
            ffi::BeginDrawing();
            ffi::ClearBackground(rgb(0x05070C));
            ffi::DrawTexturePro(
                t.texture,
                Rectangle { x: 0.0, y: 0.0, width: f.cw as f32, height: -H },
                Rectangle { x: f.ox, y: f.oy, width: f.cw as f32 * f.scale, height: H * f.scale },
                Vector2 { x: 0.0, y: 0.0 },
                0.0,
                rgb(0xFFFFFF),
            );
        }
    });
}

/// Writes the canvas to a PNG, each pixel `k`×`k`, cropped to `crop` (x, y, w, h in canvas pixels) if given.
pub fn capture_crop(path: &str, k: i32, crop: Option<(i32, i32, i32, i32)>) {
    CANVAS.with(|c| {
        let Some(t) = *c.borrow() else { return };
        let Ok(path) = CString::new(path) else { return };
        let extra = (t.texture.width - W as i32) / 2;
        unsafe {
            let mut image = ffi::LoadImageFromTexture(t.texture);
            ffi::ImageFlipVertical(&mut image);
            if let Some((x, y, w, h)) = crop {
                ffi::ImageCrop(
                    &mut image,
                    Rectangle { x: (x + extra) as f32, y: y as f32, width: w as f32, height: h as f32 },
                );
            }
            ffi::ImageResizeNN(&mut image, image.width * k, image.height * k);
            ffi::ExportImage(image, path.as_ptr());
            ffi::UnloadImage(image);
        }
    });
}

/// Writes the canvas to a PNG, each pixel `k`×`k`.
pub fn capture(path: &str, k: i32) {
    CANVAS.with(|c| {
        let Some(t) = *c.borrow() else { return };
        let Ok(path) = CString::new(path) else { return };
        unsafe {
            let mut image = ffi::LoadImageFromTexture(t.texture);
            ffi::ImageFlipVertical(&mut image);
            ffi::ImageResizeNN(&mut image, image.width * k, image.height * k);
            ffi::ExportImage(image, path.as_ptr());
            ffi::UnloadImage(image);
        }
    });
}

/// Releases the canvas, the patterns and the font; call before the window closes.
pub fn unload() {
    CANVAS.with(|c| {
        if let Some(t) = c.borrow_mut().take() {
            unsafe { ffi::UnloadRenderTexture(t) };
        }
    });
    PATTERNS.with(|p| {
        if let Some(ts) = p.borrow_mut().take() {
            for t in ts {
                unsafe { ffi::UnloadTexture(t) };
            }
        }
    });
    ATLAS.with(|a| {
        if let Some(t) = a.borrow_mut().take().and_then(|a| a.texture) {
            unsafe { ffi::UnloadTexture(t) };
        }
    });
    RETIRED.with(|r| {
        for t in r.borrow_mut().drain(..) {
            unsafe { ffi::UnloadTexture(t) };
        }
    });
}

/// Draws only inside the rectangle (canvas pixels) until `unclip`: for lists
/// that scroll under bars, so nothing shows through the bars' translucency.
pub fn clip(x: f32, y: f32, w: f32, h: f32) {
    let f = FRAME.with(|f| f.get());
    let ox = (f.cw as f32 - W) / 2.0;
    let (x0, y0) = ((x + ox).round().max(0.0), y.round().max(0.0));
    let (x1, y1) = ((x + ox + w).round().min(f.cw as f32), (y + h).round().min(H));
    unsafe {
        ffi::rlDrawRenderBatchActive();
        ffi::rlEnableScissorTest();
        // The canvas is drawn top-down into a framebuffer whose rows count up from the bottom.
        ffi::rlScissor(x0 as i32, (H - y1) as i32, (x1 - x0).max(0.0) as i32, (y1 - y0).max(0.0) as i32);
    }
}

pub fn unclip() {
    unsafe {
        ffi::rlDrawRenderBatchActive();
        ffi::rlDisableScissorTest();
    }
}

// ---- Shapes -------------------------------------------------------------

unsafe fn solid(mode: i32, c: Color) {
    ffi::rlSetTexture(ffi::rlGetTextureIdDefault());
    ffi::rlBegin(mode);
    ffi::rlColor4ub(c.r, c.g, c.b, c.a);
}

#[inline]
unsafe fn vert(x: f32, y: f32) {
    ffi::rlTexCoord2f(0.5, 0.5);
    ffi::rlVertex2f(x, y);
}

/// A rectangle snapped to whole pixels.
pub fn rect(x: f32, y: f32, w: f32, h: f32, c: Color) {
    let (x0, y0, x1, y1) = (x.round(), y.round(), (x + w).round(), (y + h).round());
    if x1 <= x0 || y1 <= y0 || c.a == 0 {
        return;
    }
    count(4);
    unsafe {
        solid(ffi::RL_QUADS as i32, c);
        vert(x0, y0);
        vert(x0, y1);
        vert(x1, y1);
        vert(x1, y0);
        ffi::rlEnd();
    }
}

pub fn px(x: f32, y: f32, c: Color) {
    rect(x.floor(), y.floor(), 1.0, 1.0, c);
}

/// A rectangle's outline, `t` pixels thick.
pub fn frame(x: f32, y: f32, w: f32, h: f32, t: f32, c: Color) {
    rect(x, y, w, t, c);
    rect(x, y + h - t, w, t, c);
    rect(x, y + t, t, h - 2.0 * t, c);
    rect(x + w - t, y + t, t, h - 2.0 * t, c);
}

/// A panel with its corners cut by one pixel, the pixel-art rounded rectangle.
pub fn panel(x: f32, y: f32, w: f32, h: f32, c: Color) {
    rect(x + 1.0, y, w - 2.0, h, c);
    rect(x, y + 1.0, 1.0, h - 2.0, c);
    rect(x + w - 1.0, y + 1.0, 1.0, h - 2.0, c);
}

/// A panel with a border, light top edge and dark bottom edge.
pub fn bevel(x: f32, y: f32, w: f32, h: f32, fill: Color, border: Color) {
    panel(x, y, w, h, border);
    panel(x + 1.0, y + 1.0, w - 2.0, h - 2.0, fill);
    rect(x + 2.0, y + 1.0, w - 4.0, 1.0, shade(fill, 1.18));
    rect(x + 2.0, y + h - 2.0, w - 4.0, 1.0, shade(fill, 0.78));
}

/// A 1-pixel aliased line through pixel centres.
pub fn line(x1: f32, y1: f32, x2: f32, y2: f32, c: Color) {
    if c.a == 0 {
        return;
    }
    count(2);
    unsafe {
        solid(ffi::RL_LINES as i32, c);
        vert(x1.floor() + 0.5, y1.floor() + 0.5);
        vert(x2.floor() + 0.5, y2.floor() + 0.5);
        ffi::rlEnd();
    }
}

/// A polyline of 1-pixel segments, each its own colour.
pub fn polyline(points: &[(f32, f32)], colors: &[Color]) {
    if points.len() < 2 {
        return;
    }
    count(2 * (points.len() - 1));
    unsafe {
        ffi::rlSetTexture(ffi::rlGetTextureIdDefault());
        ffi::rlBegin(ffi::RL_LINES as i32);
        for (i, w) in points.windows(2).enumerate() {
            let c = colors[i.min(colors.len() - 1)];
            ffi::rlColor4ub(c.r, c.g, c.b, c.a);
            vert(w[0].0.floor() + 0.5, w[0].1.floor() + 0.5);
            vert(w[1].0.floor() + 0.5, w[1].1.floor() + 0.5);
        }
        ffi::rlEnd();
    }
}

/// A line `w` pixels thick (1 draws an aliased line).
pub fn stroke(x1: f32, y1: f32, x2: f32, y2: f32, w: f32, c: Color) {
    if w <= 1.2 {
        line(x1, y1, x2, y2, c);
        return;
    }
    let (dx, dy) = (x2 - x1, y2 - y1);
    let len = dx.hypot(dy);
    if len < 1e-3 {
        rect(x1 - w / 2.0, y1 - w / 2.0, w, w, c);
        return;
    }
    let (nx, ny) = (-dy / len * w / 2.0, dx / len * w / 2.0);
    quad([(x1 + nx, y1 + ny), (x2 + nx, y2 + ny), (x2 - nx, y2 - ny), (x1 - nx, y1 - ny)], c);
}

/// A filled quad in any winding.
pub fn quad(p: [(f32, f32); 4], c: Color) {
    if c.a == 0 {
        return;
    }
    let cross = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[1].1 - p[0].1) * (p[2].0 - p[0].0);
    let order: [usize; 4] = if cross > 0.0 { [0, 3, 2, 1] } else { [0, 1, 2, 3] };
    count(4);
    unsafe {
        solid(ffi::RL_QUADS as i32, c);
        for i in order {
            vert(p[i].0, p[i].1);
        }
        ffi::rlEnd();
    }
}

pub fn tri(a: (f32, f32), b: (f32, f32), c: (f32, f32), col: Color) {
    quad([a, b, c, c], col);
}

/// A filled simple polygon, concave allowed, by scanlines: how the H106
/// game filled every shape. Use for small art; big convex shapes go through `poly`.
pub fn fill(points: &[(f32, f32)], c: Color) {
    if points.len() < 3 || c.a == 0 {
        return;
    }
    let lo = points.iter().map(|p| p.1).fold(f32::MAX, f32::min).ceil() as i32;
    let hi = points.iter().map(|p| p.1).fold(f32::MIN, f32::max).floor() as i32;
    let mut xs: Vec<f32> = Vec::with_capacity(8);
    for y in lo..=hi {
        let yc = y as f32 + 0.5;
        xs.clear();
        for (i, a) in points.iter().enumerate() {
            let b = points[(i + 1) % points.len()];
            if (a.1 <= yc && b.1 > yc) || (b.1 <= yc && a.1 > yc) {
                xs.push(a.0 + (yc - a.1) * (b.0 - a.0) / (b.1 - a.1));
            }
        }
        xs.sort_by(|a, b| a.total_cmp(b));
        for pair in xs.as_chunks::<2>().0 {
            let (x0, x1) = (pair[0].round(), pair[1].round());
            if x1 > x0 {
                rect(x0, y as f32, x1 - x0, 1.0, c);
            }
        }
    }
}

/// An upright ellipse in whole pixels, row by row.
pub fn ellipse(x: f32, y: f32, rx: f32, ry: f32, c: Color) {
    if rx <= 0.0 || ry <= 0.0 || c.a == 0 {
        return;
    }
    if ry < 0.75 {
        rect(x - rx, y, 2.0 * rx, 1.0, c);
        return;
    }
    let (cx, cy) = (x.floor(), y.floor());
    let rows = ry.round() as i32;
    // Merge rows of equal width into one rect each.
    let mut start = -rows;
    let width = |dy: i32| {
        let k = dy as f32 / (ry + 0.5);
        ((1.0 - k * k).max(0.0).sqrt() * (rx + 0.3)).round()
    };
    let mut w0 = width(-rows);
    for dy in -rows + 1..=rows + 1 {
        let w = if dy > rows { -1.0 } else { width(dy) };
        if w != w0 {
            if w0 > 0.0 {
                rect(cx - w0, cy + start as f32, 2.0 * w0 + 1.0, (dy - start) as f32, c);
            }
            start = dy;
            w0 = w;
        }
    }
}

pub fn circle(x: f32, y: f32, r: f32, c: Color) {
    ellipse(x, y, r, r, c);
}

/// A ring outline, one pixel wide.
pub fn ring(x: f32, y: f32, rx: f32, ry: f32, c: Color) {
    let segs = ((rx.max(ry) * 1.5) as usize).clamp(8, 40);
    let pts: Vec<(f32, f32)> = (0..=segs)
        .map(|i| {
            let a = i as f32 / segs as f32 * std::f32::consts::TAU;
            (x + a.cos() * rx, y + a.sin() * ry)
        })
        .collect();
    polyline(&pts, &[c]);
}

/// A band along a polyline, `w0` wide at the start and `w1` at the end.
pub fn ribbon(points: &[(f32, f32)], w0: f32, w1: f32, c: Color) {
    let n = points.len();
    if n < 2 {
        return;
    }
    let mut prev: Option<((f32, f32), (f32, f32))> = None;
    for i in 0..n {
        let (a, b) = (points[i.saturating_sub(1)], points[(i + 1).min(n - 1)]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx.hypot(dy).max(1e-5);
        let t = i as f32 / (n - 1) as f32;
        let w = (w0 + (w1 - w0) * t) * 0.5;
        let (nx, ny) = (-dy / len * w, dx / len * w);
        let p = points[i];
        let (l, r) = ((p.0 + nx, p.1 + ny), (p.0 - nx, p.1 - ny));
        if let Some((pl, pr)) = prev {
            quad([pl, pr, r, l], c);
        }
        prev = Some((l, r));
    }
}

// ---- Dithering ----------------------------------------------------------

/// 4×4 ordered-dither tiles covering 25, 50 and 75 % of their pixels.
fn patterns() -> Option<[Texture2D; 3]> {
    PATTERNS.with(|slot| {
        if let Some(p) = *slot.borrow() {
            return Some(p);
        }
        if !unsafe { ffi::IsWindowReady() } {
            return None;
        }
        const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
        let make = |level: u8| unsafe {
            let mut px = vec![0u8; 16 * 4];
            for (i, &b) in BAYER.iter().enumerate() {
                let on = b < level;
                px[i * 4..i * 4 + 4].copy_from_slice(&[255, 255, 255, if on { 255 } else { 0 }]);
            }
            let img = Image {
                data: px.as_mut_ptr().cast(),
                width: 4,
                height: 4,
                mipmaps: 1,
                format: ffi::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32,
            };
            let t = ffi::LoadTextureFromImage(img);
            ffi::SetTextureFilter(t, ffi::TextureFilter::TEXTURE_FILTER_POINT as i32);
            ffi::SetTextureWrap(t, ffi::TextureWrap::TEXTURE_WRAP_REPEAT as i32);
            t
        };
        let p = [make(4), make(8), make(12)];
        *slot.borrow_mut() = Some(p);
        Some(p)
    })
}

/// Covers 1/4, 2/4 or 3/4 of a rectangle's pixels with `c` in an ordered pattern
/// fixed to the canvas, so neighbouring dithers line up.
pub fn dither(x: f32, y: f32, w: f32, h: f32, c: Color, level: u8) {
    let level = level.clamp(1, 3) as usize;
    let (x0, y0, x1, y1) = (x.round(), y.round(), (x + w).round(), (y + h).round());
    if x1 <= x0 || y1 <= y0 || c.a == 0 {
        return;
    }
    let Some(p) = patterns() else { return };
    count(4);
    unsafe {
        ffi::rlSetTexture(p[level - 1].id);
        ffi::rlBegin(ffi::RL_QUADS as i32);
        ffi::rlColor4ub(c.r, c.g, c.b, c.a);
        for (vx, vy) in [(x0, y0), (x0, y1), (x1, y1), (x1, y0)] {
            ffi::rlTexCoord2f(vx / 4.0, vy / 4.0);
            ffi::rlVertex2f(vx, vy);
        }
        ffi::rlEnd();
    }
}

/// A vertical gradient as `steps` flat bands with dithered seams.
pub fn bands(x: f32, y: f32, w: f32, h: f32, top: Color, bottom: Color, steps: usize) {
    let steps = steps.max(1);
    let edges: Vec<f32> = (0..=steps).map(|i| (y + h * i as f32 / steps as f32).round()).collect();
    let color = |i: usize| mix(top, bottom, if steps == 1 { 0.0 } else { i as f32 / (steps - 1) as f32 });
    for i in 0..steps {
        rect(x, edges[i], w, edges[i + 1] - edges[i], color(i));
    }
    for i in 1..steps {
        let band = edges[i + 1] - edges[i];
        let above = edges[i] - edges[i - 1];
        if above >= 4.0 && band >= 4.0 {
            dither(x, edges[i] - 2.0, w, 2.0, color(i), 1);
            dither(x, edges[i], w, 2.0, color(i - 1), 2);
            dither(x, edges[i] + 2.0, w, 1.0, color(i - 1), 1);
        }
    }
}

// ---- Text ---------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

const PAD: i32 = 1;

/// The glyphs drawn so far, packed in rows on one texture at the font's design size.
struct Atlas {
    width: i32,
    height: i32,
    pixels: Vec<u8>,
    recs: Vec<Rectangle>,
    glyphs: Vec<GlyphInfo>,
    asked: HashSet<char>,
    index: HashMap<char, usize>,
    row: (i32, i32, i32),
    texture: Option<Texture2D>,
    stale: bool,
}

impl Atlas {
    fn new() -> Atlas {
        Atlas {
            width: 512,
            height: 0,
            pixels: Vec::new(),
            recs: Vec::new(),
            glyphs: Vec::new(),
            asked: HashSet::new(),
            index: HashMap::new(),
            row: (0, 0, 0),
            texture: None,
            stale: false,
        }
    }

    fn add(&mut self, s: &str) {
        let new: Vec<i32> = s.chars().filter(|&c| self.asked.insert(c)).map(|c| c as i32).collect();
        if new.is_empty() {
            return;
        }
        let mut found = 0;
        unsafe {
            let glyphs = ffi::LoadFontData(
                FONT.as_ptr(),
                FONT.len() as i32,
                FONT_PX,
                new.as_ptr(),
                new.len() as i32,
                ffi::FontType::FONT_DEFAULT as i32,
                &mut found,
            );
            if !glyphs.is_null() {
                for g in std::slice::from_raw_parts(glyphs, found.max(0) as usize) {
                    self.place(g);
                }
                ffi::UnloadFontData(glyphs, found);
            }
        }
        if (found.max(0) as usize) < new.len() {
            self.add("?");
        }
    }

    fn place(&mut self, g: &GlyphInfo) {
        let (w, h) = (g.image.width.max(0), g.image.height.max(0));
        if self.row.0 > 0 && self.row.0 + w + 2 * PAD > self.width {
            self.row = (0, self.row.1 + self.row.2, 0);
        }
        let bottom = self.row.1 + h + 2 * PAD;
        if bottom > self.height {
            let mut height = self.height.max(16);
            while height < bottom {
                height *= 2;
            }
            self.pixels.extend([255u8, 0].repeat(((height - self.height) * self.width) as usize));
            self.height = height;
        }
        let (x0, y0) = (self.row.0 + PAD, self.row.1 + PAD);
        if !g.image.data.is_null() && w > 0 {
            let src = unsafe { std::slice::from_raw_parts(g.image.data as *const u8, (w * h) as usize) };
            for (y, line) in src.chunks_exact(w as usize).enumerate() {
                let at = ((y0 as usize + y) * self.width as usize + x0 as usize) * 2;
                for (x, &alpha) in line.iter().enumerate() {
                    // A pixel font at its design size: every pixel is on or off.
                    self.pixels[at + x * 2 + 1] = if alpha >= 110 { 255 } else { 0 };
                }
            }
        }
        if let Ok(c) = char::try_from(g.value as u32) {
            self.index.insert(c, self.glyphs.len());
        }
        self.recs.push(Rectangle { x: x0 as f32, y: y0 as f32, width: w as f32, height: h as f32 });
        let image = Image { data: std::ptr::null_mut(), width: 0, height: 0, mipmaps: 0, format: 0 };
        self.glyphs.push(GlyphInfo { image, ..*g });
        self.row.0 += w + 2 * PAD;
        self.row.2 = self.row.2.max(h + 2 * PAD);
        self.stale = true;
    }

    fn upload(&mut self) {
        if self.glyphs.is_empty() || (!self.stale && self.texture.is_some()) {
            return;
        }
        let image = Image {
            data: self.pixels.as_mut_ptr().cast(),
            width: self.width,
            height: self.height,
            mipmaps: 1,
            format: ffi::PixelFormat::PIXELFORMAT_UNCOMPRESSED_GRAY_ALPHA as i32,
        };
        let texture = unsafe { ffi::LoadTextureFromImage(image) };
        unsafe { ffi::SetTextureFilter(texture, ffi::TextureFilter::TEXTURE_FILTER_POINT as i32) };
        self.stale = false;
        if let Some(old) = self.texture.replace(texture) {
            RETIRED.with(|r| r.borrow_mut().push(old));
        }
    }

    fn font(&self) -> Font {
        Font {
            baseSize: FONT_PX,
            glyphCount: self.glyphs.len() as i32,
            glyphPadding: PAD,
            texture: self.texture.unwrap_or_default(),
            recs: self.recs.as_ptr().cast_mut(),
            glyphs: self.glyphs.as_ptr().cast_mut(),
        }
    }

    /// Advance of `s` at the design size, pixels.
    fn width_of(&self, s: &str) -> f32 {
        let mut w = 0.0f32;
        let mut best = 0.0f32;
        for c in s.chars() {
            if c == '\n' {
                best = best.max(w);
                w = 0.0;
                continue;
            }
            let i = self.index.get(&c).or_else(|| self.index.get(&'?'));
            if let Some(&i) = i {
                let g = &self.glyphs[i];
                w += if g.advanceX > 0 { g.advanceX as f32 } else { self.recs[i].width };
            }
        }
        best.max(w)
    }
}

fn with_atlas<R>(s: &str, draw: bool, f: impl FnOnce(&Atlas) -> R) -> R {
    ATLAS.with(|a| {
        let mut a = a.borrow_mut();
        let atlas = a.get_or_insert_with(Atlas::new);
        atlas.add(s);
        if draw {
            atlas.upload();
        }
        f(atlas)
    })
}

/// Width of `s` in pixels at `scale` (1 is the font's 12 px, 2 is chunky 24 px).
pub fn measure(s: &str, scale: f32) -> f32 {
    with_atlas(s, false, |a| a.width_of(s) * scale)
}

/// Draws `s` with its top at `y`, at a whole-number `scale`. Returns its width.
pub fn text(s: &str, x: f32, y: f32, scale: f32, color: Color, align: Align) -> f32 {
    let Ok(c) = CString::new(s) else { return 0.0 };
    with_atlas(s, true, |a| {
        let w = a.width_of(s) * scale;
        let x = match align {
            Align::Left => x,
            Align::Center => x - w / 2.0,
            Align::Right => x - w,
        };
        count(4 * s.chars().filter(|c| !c.is_whitespace()).count());
        unsafe {
            ffi::DrawTextEx(
                a.font(),
                c.as_ptr(),
                Vector2 { x: x.round(), y: y.round() },
                FONT_PX as f32 * scale,
                0.0,
                color,
            )
        };
        w
    })
}

/// Text with a hard 1-pixel shadow (or outline) behind it.
pub fn text_shadow(s: &str, x: f32, y: f32, scale: f32, color: Color, shadow: Color, align: Align) -> f32 {
    text(s, x + scale, y + scale, scale, shadow, align);
    text(s, x, y, scale, color, align)
}

/// Text outlined on all sides, for labels over busy scenery.
pub fn text_outline(s: &str, x: f32, y: f32, scale: f32, color: Color, outline: Color, align: Align) -> f32 {
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        text(s, x + dx, y + dy, scale, outline, align);
    }
    text(s, x, y, scale, color, align)
}

/// Lines of `s` at most `w` wide, broken at spaces (English) or between characters (Chinese).
pub fn wrap(s: &str, w: f32, scale: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for para in s.split('\n') {
        let mut cur = String::new();
        let cjk = para.chars().any(|c| c as u32 >= 0x2E80);
        let pieces: Vec<String> = if cjk {
            para.chars().map(String::from).collect()
        } else {
            para.split(' ').map(|p| format!("{p} ")).collect()
        };
        for p in pieces {
            let trial = format!("{cur}{p}");
            let closing = p.starts_with(|c: char| "，。、：；！？）」』”".contains(c));
            if !cur.is_empty() && !closing && measure(trial.trim_end(), scale) > w {
                lines.push(cur.trim_end().to_string());
                cur = p.trim_start().to_string();
            } else {
                cur = trial;
            }
        }
        lines.push(cur.trim_end().to_string());
    }
    lines
}

/// Wrapped text in a box `w` wide, `line_h` apart. Returns the height used.
pub fn paragraph(s: &str, x: f32, y: f32, w: f32, line_h: f32, color: Color) -> f32 {
    let lines = wrap(s, w, 1.0);
    for (i, l) in lines.iter().enumerate() {
        text(l, x, y + i as f32 * line_h, 1.0, color, Align::Left);
    }
    lines.len() as f32 * line_h
}

/// Rasterizes every character of `texts` before the first frame.
pub fn seed<'a>(texts: impl IntoIterator<Item = &'a str>) {
    let all: String = texts.into_iter().collect();
    with_atlas(&all, true, |_| ());
}

// ---- The H106 game's 5×7 glyphs -------------------------------------------

/// Each glyph is seven rows; the low five bits of each row are its pixels, bit 4 leftmost.
fn glyph(c: char) -> Option<[u8; 7]> {
    let hex = match c {
        'A' => "0e11111f111111",
        'B' => "1e11111e11111e",
        'C' => "0e11101010110e",
        'D' => "1e11111111111e",
        'E' => "1f10101e10101f",
        'F' => "1f10101e101010",
        'G' => "0e11101711110f",
        'H' => "1111111f111111",
        'I' => "0e04040404040e",
        'J' => "0702020212120c",
        'K' => "11121418141211",
        'L' => "1010101010101f",
        'M' => "111b1515111111",
        'N' => "11191513111111",
        'O' => "0e11111111110e",
        'P' => "1e11111e101010",
        'Q' => "0e11111115120d",
        'R' => "1e11111e141211",
        'S' => "0f10100e01011e",
        'T' => "1f040404040404",
        'U' => "1111111111110e",
        'V' => "11111111110a04",
        'W' => "11111115151b11",
        'X' => "11110a040a1111",
        'Y' => "11110a04040404",
        'Z' => "1f01020408101f",
        '0' => "0e11131519110e",
        '1' => "040c040404040e",
        '2' => "0e11010204081f",
        '3' => "1e01010601011e",
        '4' => "02060a121f0202",
        '5' => "1f10101e01011e",
        '6' => "0e10101e11110e",
        '7' => "1f010204080808",
        '8' => "0e11110e11110e",
        '9' => "0e11110f01010e",
        '\'' => "04040800000000",
        '"' => "0a0a0000000000",
        '.' => "00000000000c0c",
        ',' => "00000000040408",
        '/' => "01020204080810",
        '-' => "0000001f000000",
        ':' => "000c0c000c0c00",
        '+' => "0004041f040400",
        '<' => "02040810080402",
        '>' => "08040201020408",
        '%' => "19190204081313",
        '×' => "00110a040a1100",
        'a' => "00000e010f110f",
        'b' => "1010161911111e",
        'c' => "00000e1110110e",
        'd' => "01010d1311110f",
        'e' => "00000e111f100e",
        'f' => "0609091c080808",
        'g' => "00000f11110f01",
        'h' => "10101619111111",
        'i' => "04000c0404040e",
        'j' => "0200060202120c",
        'k' => "101011121c1211",
        'l' => "0c04040404040e",
        'm' => "00001a15151515",
        'n' => "00001619111111",
        'o' => "00000e1111110e",
        'p' => "00001e11111e10",
        'q' => "00000f11110f01",
        'r' => "00001619101010",
        's' => "00000f100e011e",
        't' => "08081c08080906",
        'u' => "0000111111130d",
        'v' => "00001111110a04",
        'w' => "0000111115150a",
        'x' => "0000110a040a11",
        'y' => "00001111110f01",
        'z' => "00001f0204081f",
        _ => return None,
    };
    let mut rows = [0u8; 7];
    for (i, r) in rows.iter_mut().enumerate() {
        *r = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(rows)
}

/// Width of `s` in the 5×7 glyphs at `k` pixels per glyph pixel.
pub fn tiny_width(s: &str, k: f32) -> f32 {
    let n = s.chars().count() as f32;
    if n == 0.0 {
        0.0
    } else {
        (n * 6.0 - 1.0) * k
    }
}

/// Draws `s` in the H106 game's 5×7 pixel glyphs, `k` pixels per glyph pixel.
pub fn tiny(s: &str, x: f32, y: f32, k: f32, c: Color, align: Align) -> f32 {
    let w = tiny_width(s, k);
    let mut x = match align {
        Align::Left => x,
        Align::Center => x - w / 2.0,
        Align::Right => x - w,
    }
    .round();
    for ch in s.chars() {
        if let Some(rows) = glyph(ch) {
            for (row, bits) in rows.iter().enumerate() {
                // Merge horizontal runs into single rects.
                let mut col = 0;
                while col < 5 {
                    if bits & (0x10 >> col) != 0 {
                        let start = col;
                        while col < 5 && bits & (0x10 >> col) != 0 {
                            col += 1;
                        }
                        rect(x + start as f32 * k, y + row as f32 * k, (col - start) as f32 * k, k, c);
                    } else {
                        col += 1;
                    }
                }
            }
        }
        x += 6.0 * k;
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tiny_glyph_decodes() {
        for c in "ABCZ09:/.-+%abcz".chars() {
            assert!(glyph(c).is_some(), "{c}");
        }
        assert_eq!(glyph('1').unwrap()[0], 0x04);
        assert_eq!(tiny_width("12", 1.0), 11.0);
    }
}
