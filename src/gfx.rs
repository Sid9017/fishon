//! Draw directly at the display's resolution. The fishing camera and UI share
//! a 640×480 coordinate system, with extra scenery on wider displays. One unit
//! spans 1 pixel on the R36S and 1.6 pixels on the R36MAX2. Pixel art uses
//! nearest-neighbour sampling, with ordered dithering between colour bands.

use raylib_sys::{self as ffi, Camera2D, Color, Font, GlyphInfo, Image, Rectangle, Texture2D, Vector2};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ffi::CString;

pub const W: f32 = 640.0;
pub const H: f32 = 480.0;
/// The widest canvas a wide window gets, so a cinema-shaped window doesn't show the world's edges.
const MAX_W: f32 = 856.0;

/// Fusion Pixel 12 px (Simplified Chinese), subset to the game's text (SIL Open Font License).
static FONT: &[u8] = include_bytes!("../assets/fonts/FusionPixel12-subset.ttf");
/// Noise-free pixelated scenic backdrops for the fullscreen spot-selection screen (856×480).
static SPOT_ART: [&[u8]; 3] = [
    include_bytes!("../assets/spots/sea.png"),
    include_bytes!("../assets/spots/wetland.png"),
    include_bytes!("../assets/spots/stream.png"),
];
/// Sky-keyed pixelated realistic landscapes for live fishing (856×480, horizon at y = 218).
static WORLD_ART: [&[u8]; 3] = [
    include_bytes!("../assets/world/sea.png"),
    include_bytes!("../assets/world/wetland.png"),
    include_bytes!("../assets/world/stream.png"),
];
/// Noise-free pixelated UI showcase textures: deep sea for fish + 4 bespoke tackle workshop materials.
static UI_BG_ART: [&[u8]; 5] = [
    include_bytes!("../assets/ui/deep_sea.png"),
    include_bytes!("../assets/ui/rod.png"),
    include_bytes!("../assets/ui/reel.png"),
    include_bytes!("../assets/ui/line.png"),
    include_bytes!("../assets/ui/lure.png"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiBg {
    DeepSea = 0,
    Rod = 1,
    Reel = 2,
    Line = 3,
    Lure = 4,
}
/// The size to rasterize the font at, in raylib's terms (its line height:
/// 1600 units with 100 units a pixel), which puts every glyph on the pixel grid
/// of its 12-pixel em.
pub const FONT_PX: i32 = 16;

thread_local! {
    static VERTS: Cell<usize> = const { Cell::new(0) };
    static FRAME: Cell<Frame> = Cell::new(Frame::fit(W as i32, H as i32));
    static PATTERNS: RefCell<Option<[Texture2D; 3]>> = const { RefCell::new(None) };
    static SPOTS_TEX: RefCell<Option<[Texture2D; 3]>> = const { RefCell::new(None) };
    static WORLD_TEX: RefCell<Option<[Texture2D; 3]>> = const { RefCell::new(None) };
    static UI_BG_TEX: RefCell<Option<[Texture2D; 5]>> = const { RefCell::new(None) };
    static GLOW_TEX: RefCell<Option<Texture2D>> = const { RefCell::new(None) };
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
    /// Framebuffer dimensions, scale and origin of the 640×480 playfield in physical pixels.
    width: i32,
    height: i32,
    scale: f32,
    ox: f32,
    oy: f32,
}

impl Frame {
    fn fit(width: i32, height: i32) -> Self {
        let (width, height) = (width.max(1), height.max(1));
        let (w, h) = (width as f32, height as f32);
        let scale = (w / W).min(h / H);
        // Give the left side the odd spare pixel, so mirroring it covers the right side too.
        let ox = ((w - W * scale).round() / 2.0).ceil();
        Self { width, height, scale, ox, oy: ((h - H * scale) / 2.0).round() }
    }

    fn edges(self) -> (f32, f32, f32, f32) {
        // Round outwards so pixel-snapped scenery covers even the last partial column.
        let extra = (self.ox / self.scale).ceil().min((MAX_W - W) / 2.0);
        (-extra, 0.0, W + extra, H)
    }

    /// Use the largest whole glyph pixels that fit the line, e.g. 3 px for
    /// body text on the R36MAX2. Below the design size, shrink with the UI.
    fn glyph_scale(self, k: f32) -> f32 {
        if self.scale < 1.0 {
            k
        } else {
            (k * self.scale).floor() / self.scale
        }
    }

    fn snap(self, v: f32) -> f32 {
        (v * self.scale).round() / self.scale
    }

    /// Round shared edges once in framebuffer space. OpenGL counts rows from the bottom.
    fn scissor(self, x: f32, y: f32, w: f32, h: f32) -> (i32, i32, i32, i32) {
        let (left, top, right, bottom) = self.edges();
        let sx = |v: f32| ((self.ox + v.clamp(left, right) * self.scale).round() as i32).clamp(0, self.width);
        let sy = |v: f32| ((self.oy + v.clamp(top, bottom) * self.scale).round() as i32).clamp(0, self.height);
        let (x0, y0, x1, y1) = (sx(x), sy(y), sx(x + w), sy(y + h));
        (x0, self.height - y1, (x1 - x0).max(0), (y1 - y0).max(0))
    }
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
/// The centre column is 0..640; a wider canvas reaches below 0 and past 640.
pub fn edges() -> (f32, f32, f32, f32) {
    FRAME.get().edges()
}

/// BeginMode2D replaces raylib's window DPI transform. Use the physical framebuffer
/// for both the camera and scissor, without an extra full-screen texture pass on DRM.
pub fn size_to_window() {
    FRAME.set(unsafe { Frame::fit(ffi::GetRenderWidth(), ffi::GetRenderHeight()) });
}

/// Sizes the canvas to the window and starts drawing into it.
pub fn begin_frame(shake: (f32, f32)) {
    VERTS.with(|v| v.set(0));
    RETIRED.with(|r| {
        for t in r.borrow_mut().drain(..) {
            unsafe { ffi::UnloadTexture(t) };
        }
    });
    size_to_window();
    let f = FRAME.get();
    unsafe {
        ffi::BeginDrawing();
        ffi::ClearBackground(rgb(0x05070C));
        ffi::BeginMode2D(Camera2D {
            offset: Vector2 { x: f.ox + (shake.0 * f.scale).round(), y: f.oy + (shake.1 * f.scale).round() },
            target: Vector2 { x: 0.0, y: 0.0 },
            rotation: 0.0,
            zoom: f.scale,
        });
        ffi::rlEnableScissorTest();
    }
    unclip();
}

/// Flush the camera before removing the viewport clip. The caller ends the drawing.
pub fn end_frame() {
    unsafe {
        ffi::EndMode2D();
        ffi::rlDisableScissorTest();
    }
}

/// Writes the displayed frame to a PNG, each physical pixel `k`×`k`.
pub fn capture(path: &str, k: i32) {
    let Ok(path) = CString::new(path) else { return };
    unsafe {
        let mut image = ffi::LoadImageFromScreen();
        if k > 1 {
            ffi::ImageResizeNN(&mut image, image.width * k, image.height * k);
        }
        ffi::ExportImage(image, path.as_ptr());
        ffi::UnloadImage(image);
    }
}

/// Releases textures before the window closes.
pub fn unload() {
    PATTERNS.with(|p| {
        if let Some(ts) = p.borrow_mut().take() {
            for t in ts {
                unsafe { ffi::UnloadTexture(t) };
            }
        }
    });
    SPOTS_TEX.with(|s| {
        if let Some(ts) = s.borrow_mut().take() {
            for t in ts {
                unsafe { ffi::UnloadTexture(t) };
            }
        }
    });
    WORLD_TEX.with(|w| {
        if let Some(ts) = w.borrow_mut().take() {
            for t in ts {
                unsafe { ffi::UnloadTexture(t) };
            }
        }
    });
    UI_BG_TEX.with(|u| {
        if let Some(ts) = u.borrow_mut().take() {
            for t in ts {
                unsafe { ffi::UnloadTexture(t) };
            }
        }
    });
    GLOW_TEX.with(|g| {
        if let Some(t) = g.borrow_mut().take() {
            unsafe { ffi::UnloadTexture(t) };
        }
    });
    crate::sprites::unload();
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
    let (x, y, w, h) = FRAME.get().scissor(x, y, w, h);
    unsafe {
        ffi::rlDrawRenderBatchActive();
        ffi::rlScissor(x, y, w, h);
    }
}

/// Restore the scenery bounds, keeping any letterbox bars clear.
pub fn unclip() {
    let (left, top, right, bottom) = edges();
    clip(left, top, right - left, bottom - top);
}

fn load_png_tex(bytes: &[u8]) -> Texture2D {
    unsafe {
        let img = ffi::LoadImageFromMemory(c".png".as_ptr(), bytes.as_ptr(), bytes.len() as i32);
        let tex = ffi::LoadTextureFromImage(img);
        ffi::UnloadImage(img);
        ffi::SetTextureFilter(tex, ffi::TextureFilter::TEXTURE_FILTER_POINT as i32);
        ffi::SetTextureWrap(tex, ffi::TextureWrap::TEXTURE_WRAP_CLAMP as i32);
        tex
    }
}

/// Loads the three pixelated spot backdrops on first use with nearest-neighbour filtering.
fn spot_textures() -> Option<[Texture2D; 3]> {
    SPOTS_TEX.with(|slot| {
        if let Some(ts) = *slot.borrow() {
            return Some(ts);
        }
        if !unsafe { ffi::IsWindowReady() } {
            return None;
        }
        let ts = [load_png_tex(SPOT_ART[0]), load_png_tex(SPOT_ART[1]), load_png_tex(SPOT_ART[2])];
        *slot.borrow_mut() = Some(ts);
        Some(ts)
    })
}

/// Loads the three sky-keyed live-fishing world backdrops on first use.
fn world_textures() -> Option<[Texture2D; 3]> {
    WORLD_TEX.with(|slot| {
        if let Some(ts) = *slot.borrow() {
            return Some(ts);
        }
        if !unsafe { ffi::IsWindowReady() } {
            return None;
        }
        let ts = [load_png_tex(WORLD_ART[0]), load_png_tex(WORLD_ART[1]), load_png_tex(WORLD_ART[2])];
        *slot.borrow_mut() = Some(ts);
        Some(ts)
    })
}

/// Draws a horizontal sub-rectangle of `tex` (in texture coordinates) onto `(dx + sx + wave, dy + sy)`.
#[inline]
fn blit_strip(tex: Texture2D, dx: f32, dy: f32, sx: f32, sy: f32, sw: f32, sh: f32, wave_x: f32, tint: Color) {
    if sw <= 0.0 || sh <= 0.0 {
        return;
    }
    // Repeat edge texels where water motion or snapping the horizon would
    // otherwise expose the clear colour at the sides or bottom of the screen.
    let pad = if sw == tex.width as f32 { wave_x.abs().ceil() } else { 0.0 };
    let bottom = if sy + sh == tex.height as f32 { (-dy).max(0.0) } else { 0.0 };
    let (sx, sw, sh) = (sx - pad, sw + 2.0 * pad, sh + bottom);
    count(4);
    unsafe {
        ffi::DrawTexturePro(
            tex,
            Rectangle { x: sx, y: sy, width: sw, height: sh },
            Rectangle { x: (dx + sx + wave_x).round(), y: (dy + sy).round(), width: sw, height: sh },
            Vector2 { x: 0.0, y: 0.0 },
            0.0,
            tint,
        );
    }
}

fn ui_bg_textures() -> Option<[Texture2D; 5]> {
    UI_BG_TEX.with(|slot| {
        if let Some(ts) = *slot.borrow() {
            return Some(ts);
        }
        if !unsafe { ffi::IsWindowReady() } {
            return None;
        }
        let ts = [
            load_png_tex(UI_BG_ART[0]),
            load_png_tex(UI_BG_ART[1]),
            load_png_tex(UI_BG_ART[2]),
            load_png_tex(UI_BG_ART[3]),
            load_png_tex(UI_BG_ART[4]),
        ];
        *slot.borrow_mut() = Some(ts);
        Some(ts)
    })
}

/// Draws a noise-free pixelated UI showcase texture fitted (cover-cropped, never stretched) into `(x, y, w, h)`.
pub fn ui_bg(kind: UiBg, x: f32, y: f32, w: f32, h: f32, tint: Color) {
    let Some(ts) = ui_bg_textures() else { return };
    let tex = ts[kind as usize];
    let (tw, th) = (tex.width as f32, tex.height as f32);
    let target_aspect = w / h.max(1.0);
    let tex_aspect = tw / th.max(1.0);
    let (sw, sh, sx, sy) = if tex_aspect > target_aspect {
        let sw = th * target_aspect;
        (sw, th, (tw - sw) * 0.5, 0.0)
    } else {
        let sh = tw / target_aspect;
        (tw, sh, 0.0, (th - sh) * 0.25)
    };
    count(4);
    unsafe {
        ffi::DrawTexturePro(
            tex,
            Rectangle { x: sx, y: sy, width: sw, height: sh },
            Rectangle { x: x.round(), y: y.round(), width: w.round(), height: h.round() },
            Vector2 { x: 0.0, y: 0.0 },
            0.0,
            tint,
        );
    }
}

/// Procedural 64×64 smooth radial Gaussian glow texture (pure white RGB, smooth radial alpha)
/// rendered with bilinear filtering for silky banding-free selection halos in 4 vertices.
fn glow_texture() -> Option<Texture2D> {
    GLOW_TEX.with(|slot| {
        if let Some(t) = *slot.borrow() {
            return Some(t);
        }
        if !unsafe { ffi::IsWindowReady() } {
            return None;
        }
        const N: i32 = 64;
        let mut pixels = vec![0u8; (N * N * 4) as usize];
        let half = (N as f32 - 1.0) * 0.5;
        for y in 0..N {
            for x in 0..N {
                let dx = (x as f32 - half) / half;
                let dy = (y as f32 - half) / half;
                let r2 = dx * dx + dy * dy;
                let a = if r2 >= 1.0 {
                    0.0
                } else {
                    (1.0 - r2).powf(2.4)
                };
                let idx = ((y * N + x) * 4) as usize;
                pixels[idx] = 255;
                pixels[idx + 1] = 255;
                pixels[idx + 2] = 255;
                pixels[idx + 3] = (a * 255.0).round() as u8;
            }
        }
        let tex = unsafe {
            let img = Image {
                data: pixels.as_mut_ptr() as *mut std::ffi::c_void,
                width: N,
                height: N,
                mipmaps: 1,
                format: ffi::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32,
            };
            let t = ffi::LoadTextureFromImage(img);
            ffi::SetTextureFilter(t, ffi::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
            t
        };
        *slot.borrow_mut() = Some(tex);
        Some(tex)
    })
}

fn blit_glow(cx: f32, cy: f32, rx: f32, ry: f32, c: Color) {
    let Some(tex) = glow_texture() else { return };
    if c.a == 0 || rx <= 0.0 || ry <= 0.0 {
        return;
    }
    count(4);
    unsafe {
        ffi::DrawTexturePro(
            tex,
            Rectangle { x: 0.0, y: 0.0, width: tex.width as f32, height: tex.height as f32 },
            Rectangle { x: cx - rx, y: cy - ry, width: rx * 2.0, height: ry * 2.0 },
            Vector2 { x: 0.0, y: 0.0 },
            0.0,
            c,
        );
    }
}

/// Silky smooth radial golden outer aura halo rendered behind a selected card (no rectangular borders).
pub fn glow_halo(x: f32, y: f32, w: f32, h: f32, color: Color, time: f32) {
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let pulse = 0.84 + 0.16 * (time * 3.2).sin();
    let warm = mix(color, rgb(0xff9224), 0.35);
    let core = mix(color, rgb(0xfff6d2), 0.55);
    // Wide diffused warm amber aura + tighter bright golden backlit halo.
    blit_glow(cx, cy, w * 0.88, h * 0.88, fade(warm, 0.72 * pulse));
    blit_glow(cx, cy, w * 0.72, h * 0.72, fade(core, 0.92 * pulse));
}

/// Delicate soft golden edge-light bloom around a selected card without obscuring the sprite inside.
pub fn glow_card_rim(x: f32, y: f32, w: f32, h: f32, color: Color, time: f32) {
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let pulse = 0.78 + 0.22 * (time * 3.2).sin();
    let bright = mix(color, rgb(0xfffbe0), 0.65);
    // Gentle soft top-edge light kiss and subtle corner luminescence — never washes out the fish/gear.
    blit_glow(cx, y + 2.0, w * 0.48, 12.0, fade(bright, 0.42 * pulse));
    blit_glow(cx, y + h - 2.0, w * 0.44, 10.0, fade(color, 0.30 * pulse));
    blit_glow(x + 2.0, cy, 10.0, h * 0.44, fade(color, 0.26 * pulse));
    blit_glow(x + w - 2.0, cy, 10.0, h * 0.44, fade(color, 0.26 * pulse));
}

/// Silky horizontal elliptical spotlight halo for selected menu rows and tabs (no rectangular bars).
pub fn glow_pill(cx: f32, cy: f32, rx: f32, ry: f32, color: Color, time: f32) {
    let pulse = 0.84 + 0.16 * (time * 3.0).sin();
    let outer = mix(color, rgb(0xff9426), 0.40);
    let inner = mix(color, rgb(0xfff8dc), 0.58);
    blit_glow(cx, cy, rx * 1.25, ry * 1.45, fade(outer, 0.52 * pulse));
    blit_glow(cx, cy, rx * 0.96, ry * 1.05, fade(inner, 0.72 * pulse));
    blit_glow(cx, cy, rx * 0.62, ry * 0.55, fade(rgb(0xfffce8), 0.45 * pulse));
}

/// Draws spot `index`'s 856×480 pixelated scenic backdrop with live animated water ripples
/// masked cleanly to each scene's water region so cliffs, piers and reeds stay solid.
pub fn spot_backdrop(index: usize, offset_x: f32, time: f32, tint: Color) {
    let Some(ts) = spot_textures() else { return };
    let idx = index.min(2);
    let tex = ts[idx];
    let dw = tex.width as f32;
    let dh = tex.height as f32;
    let dx = ((W - dw) / 2.0 + offset_x).round();
    let dy = ((H - dh) / 2.0).round();
    // Base crisp image so solid land, cliffs, dock and reeds never shimmer.
    blit_strip(tex, dx, dy, 0.0, 0.0, dw, dh, 0.0, tint);

    // Animated water strips over each scene's water basin.
    let strip = 4.0f32;
    match idx {
        0 => {
            // Sea: left ocean from y=196..328, then full lower cove y=328..480.
            let mut y = 196.0;
            while y < dh {
                let h = strip.min(dh - y);
                let depth = ((y - 196.0) / (dh - 196.0)).clamp(0.0, 1.0);
                let amp = 0.8 + depth * 2.2;
                let wave = ((y * 0.17 - time * 2.6).sin() + 0.45 * (y * 0.31 + time * 1.7).cos()) * amp;
                let right_x = if y < 328.0 {
                    // Follow the headland's shoreline gently from x=435 down to x=560.
                    let t = (y - 196.0) / 132.0;
                    430.0 + t * 130.0
                } else {
                    dw
                };
                blit_strip(tex, dx, dy, 0.0, y, right_x, h, wave, tint);
                y += strip;
            }
        }
        1 => {
            // Wetland: tranquil reflective pond between the left/right reeds and left of the dock.
            let mut y = 192.0;
            while y < dh {
                let h = strip.min(dh - y);
                let depth = ((y - 192.0) / (dh - 192.0)).clamp(0.0, 1.0);
                let amp = 0.5 + depth * 1.4;
                let wave = ((y * 0.22 - time * 1.5).sin() + 0.5 * (y * 0.38 + time * 1.1).cos()) * amp;
                let (x0, x1) = if y < 342.0 { (160.0, 680.0) } else { (160.0, 476.0) };
                blit_strip(tex, dx, dy, x0, y, x1 - x0, h, wave, tint);
                y += strip;
            }
        }
        _ => {
            // Stream: rushing mountain river widening down the valley floor.
            let mut y = 250.0;
            while y < dh {
                let h = strip.min(dh - y);
                let depth = ((y - 250.0) / (dh - 250.0)).clamp(0.0, 1.0);
                let amp = 0.9 + depth * 2.4;
                let wave = ((y * 0.24 - time * 4.2).sin() + 0.45 * (y * 0.42 - time * 2.8).cos()) * amp;
                let x0 = 408.0 - depth * 310.0;
                let x1 = 532.0 + depth * 150.0;
                blit_strip(tex, dx, dy, x0.max(0.0), y, (x1.min(dw) - x0.max(0.0)).max(0.0), h, wave, tint);
                y += strip;
            }
        }
    }
}

/// Draws the sky-keyed 856×480 realistic live-fishing world backdrop aligned to `horizon` (y = 218),
/// keeping distant terrain/trees/cliffs solid while animating organic water ripples below the waterline.
pub fn world_backdrop(index: usize, horizon: f32, time: f32, tint: Color) {
    let Some(ts) = world_textures() else { return };
    let idx = index.min(2);
    let tex = ts[idx];
    let dw = tex.width as f32;
    let dh = tex.height as f32;
    let dx = ((W - dw) / 2.0).round();
    let dy = (horizon - 218.0).round();

    // Above horizon: crisp terrain, lighthouse, forest, mountains & waterfall (sky is transparent).
    let split = 218.0f32.min(dh);
    blit_strip(tex, dx, dy, 0.0, 0.0, dw, split, 0.0, tint);

    let strip = 4.0f32;
    match idx {
        0 => {
            // Sea: full ocean shimmer increasing in amplitude toward the foreground.
            let mut y = split;
            while y < dh {
                let h = strip.min(dh - y);
                let depth = ((y - split) / (dh - split)).clamp(0.0, 1.0);
                let amp = 0.55 + depth * 2.3;
                let wave = ((y * 0.16 - time * 2.5).sin() + 0.45 * (y * 0.29 + time * 1.6).cos()) * amp;
                blit_strip(tex, dx, dy, 0.0, y, dw, h, wave, tint);
                y += strip;
            }
        }
        1 => {
            // Wetland: calm horizontal water shimmer below the far shoreline.
            let water_y = split + 6.0;
            blit_strip(tex, dx, dy, 0.0, split, dw, water_y - split, 0.0, tint);
            let mut y = water_y;
            while y < dh {
                let h = strip.min(dh - y);
                let depth = ((y - water_y) / (dh - water_y)).clamp(0.0, 1.0);
                let amp = 0.45 + depth * 1.5;
                let wave = ((y * 0.21 - time * 1.4).sin() + 0.5 * (y * 0.37 + time * 1.0).cos()) * amp;
                blit_strip(tex, dx, dy, 0.0, y, dw, h, wave, tint);
                y += strip;
            }
        }
        _ => {
            // Stream: draw banks/stones solid first, then animate the widening river channel.
            blit_strip(tex, dx, dy, 0.0, split, dw, dh - split, 0.0, tint);
            let water_y = split + 16.0;
            let mut y = water_y;
            while y < dh {
                let h = strip.min(dh - y);
                let depth = ((y - water_y) / (dh - water_y)).clamp(0.0, 1.0);
                let amp = 0.8 + depth * 2.2;
                let wave = ((y * 0.24 - time * 4.4).sin() + 0.45 * (y * 0.41 - time * 2.9).cos()) * amp;
                let x0 = (355.0 - depth * 315.0).max(0.0);
                let x1 = (500.0 + depth * 315.0).min(dw);
                blit_strip(tex, dx, dy, x0, y, (x1 - x0).max(0.0), h, wave, tint);
                y += strip;
            }
        }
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
    rect_bounds(x.round(), y.round(), (x + w).round(), (y + h).round(), c);
}

/// Endpoints already snapped to the desired grid (art pixels or native glyph pixels).
fn rect_bounds(x0: f32, y0: f32, x1: f32, y1: f32, c: Color) {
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

/// A panel with its corners cut by two pixels, the pixel-art rounded rectangle.
pub fn panel(x: f32, y: f32, w: f32, h: f32, c: Color) {
    if w >= 6.0 && h >= 6.0 {
        rect(x + 2.0, y, w - 4.0, h, c);
        rect(x + 1.0, y + 1.0, 1.0, h - 2.0, c);
        rect(x + w - 2.0, y + 1.0, 1.0, h - 2.0, c);
        rect(x, y + 2.0, 1.0, h - 4.0, c);
        rect(x + w - 1.0, y + 2.0, 1.0, h - 4.0, c);
    } else {
        rect(x + 1.0, y, w - 2.0, h, c);
        rect(x, y + 1.0, 1.0, h - 2.0, c);
        rect(x + w - 1.0, y + 1.0, 1.0, h - 2.0, c);
    }
}

/// A panel with a crisp border, light top bevel and dark bottom edge.
pub fn bevel(x: f32, y: f32, w: f32, h: f32, fill: Color, border: Color) {
    panel(x, y, w, h, border);
    panel(x + 2.0, y + 2.0, w - 4.0, h - 4.0, fill);
    rect(x + 4.0, y + 2.0, w - 8.0, 2.0, shade(fill, 1.18));
    rect(x + 4.0, y + h - 4.0, w - 8.0, 2.0, shade(fill, 0.78));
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
/// game filled every shape. Consecutive rows with the same single span merge
/// into one quad to keep vertex counts low at 640×480.
pub fn fill(points: &[(f32, f32)], c: Color) {
    if points.len() < 3 || c.a == 0 {
        return;
    }
    let lo = points.iter().map(|p| p.1).fold(f32::MAX, f32::min).ceil() as i32;
    let hi = points.iter().map(|p| p.1).fold(f32::MIN, f32::max).floor() as i32;
    let mut xs: Vec<f32> = Vec::with_capacity(8);
    let mut run: Option<(f32, f32, i32, i32)> = None;
    let flush = |run: &mut Option<(f32, f32, i32, i32)>| {
        if let Some((x0, x1, y0, y1)) = run.take() {
            rect(x0, y0 as f32, x1 - x0, (y1 - y0 + 1) as f32, c);
        }
    };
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
        if xs.len() == 2 {
            let (x0, x1) = (xs[0].round(), xs[1].round());
            if x1 > x0 {
                if let Some((rx0, rx1, _, ry1)) = &mut run {
                    if *rx0 == x0 && *rx1 == x1 && *ry1 + 1 == y {
                        *ry1 = y;
                        continue;
                    }
                }
                flush(&mut run);
                run = Some((x0, x1, y, y));
                continue;
            }
        }
        flush(&mut run);
        for pair in xs.as_chunks::<2>().0 {
            let (x0, x1) = (pair[0].round(), pair[1].round());
            if x1 > x0 {
                rect(x0, y as f32, x1 - x0, 1.0, c);
            }
        }
    }
    flush(&mut run);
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
    // Keep the ordered pattern on a 4×4 physical grid at fractional zoom.
    let tile = FRAME.get().scale / 4.0;
    count(4);
    unsafe {
        ffi::rlSetTexture(p[level - 1].id);
        ffi::rlBegin(ffi::RL_QUADS as i32);
        ffi::rlColor4ub(c.r, c.g, c.b, c.a);
        for (vx, vy) in [(x0, y0), (x0, y1), (x1, y1), (x1, y0)] {
            ffi::rlTexCoord2f(vx * tile, vy * tile);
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
        if above >= 8.0 && band >= 8.0 {
            dither(x, edges[i] - 4.0, w, 4.0, color(i), 1);
            dither(x, edges[i], w, 4.0, color(i - 1), 2);
            dither(x, edges[i] + 4.0, w, 2.0, color(i - 1), 1);
        } else if above >= 4.0 && band >= 4.0 {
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
    let scale = FRAME.get().glyph_scale(scale);
    with_atlas(s, false, |a| a.width_of(s) * scale)
}

/// Draws `s` with its top at `y`, at a whole-number `scale`. Returns its width.
pub fn text(s: &str, x: f32, y: f32, scale: f32, color: Color, align: Align) -> f32 {
    let Ok(c) = CString::new(s) else { return 0.0 };
    let f = FRAME.get();
    let k = f.glyph_scale(scale);
    let y = y + (scale - k) * FONT_PX as f32 / 2.0;
    with_atlas(s, true, |a| {
        let w = a.width_of(s) * k;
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
                Vector2 { x: f.snap(x), y: f.snap(y) },
                FONT_PX as f32 * k,
                0.0,
                color,
            )
        };
        w
    })
}

/// Text with a hard 1-pixel shadow (or outline) behind it.
pub fn text_shadow(s: &str, x: f32, y: f32, scale: f32, color: Color, shadow: Color, align: Align) -> f32 {
    let d = FRAME.get().glyph_scale(scale);
    text(s, x + d, y + d, scale, shadow, align);
    text(s, x, y, scale, color, align)
}

/// Text outlined on all sides, for labels over busy scenery.
pub fn text_outline(s: &str, x: f32, y: f32, scale: f32, color: Color, outline: Color, align: Align) -> f32 {
    let d = FRAME.get().glyph_scale(scale);
    for (dx, dy) in [(-d, 0.0), (d, 0.0), (0.0, -d), (0.0, d)] {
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

/// Wrapped text in a box `w` wide, `line_h` apart, at `scale`. Returns the height used.
pub fn paragraph(s: &str, x: f32, y: f32, w: f32, line_h: f32, scale: f32, color: Color) -> f32 {
    let lines = wrap(s, w, scale);
    for (i, l) in lines.iter().enumerate() {
        text(l, x, y + i as f32 * line_h, scale, color, Align::Left);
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
        (n * 6.0 - 1.0) * FRAME.get().glyph_scale(k)
    }
}

/// Draws `s` in the H106 game's 5×7 pixel glyphs, `k` pixels per glyph pixel.
pub fn tiny(s: &str, x: f32, y: f32, k: f32, c: Color, align: Align) -> f32 {
    let f = FRAME.get();
    let w = tiny_width(s, k);
    let mut x = f.snap(match align {
        Align::Left => x,
        Align::Center => x - w / 2.0,
        Align::Right => x - w,
    });
    let step = f.glyph_scale(k);
    let y = f.snap(y + (k - step) * 3.5);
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
                        let top = y + row as f32 * step;
                        rect_bounds(x + start as f32 * step, top, x + col as f32 * step, top + step, c);
                    } else {
                        col += 1;
                    }
                }
            }
        }
        x += 6.0 * step;
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handhelds_fill_the_panel_with_the_same_playfield() {
        for (w, h, scale, glyph) in [(640, 480, 1.0, 2.0), (1024, 768, 1.6, 3.0), (1280, 960, 2.0, 4.0)] {
            let f = Frame::fit(w, h);
            assert_eq!((f.ox, f.oy, f.scale), (0.0, 0.0, scale));
            assert_eq!(f.edges(), (0.0, 0.0, W, H));
            assert_eq!(f.scissor(0.0, 0.0, W, H), (0, 0, w, h));
            assert_eq!(f.glyph_scale(2.0) * scale, glyph);
            assert_eq!(f.glyph_scale(4.0) * scale, 2.0 * glyph);
        }
    }

    #[test]
    fn native_clips_match_the_book_shop_and_spot_transition() {
        let f = Frame::fit(1024, 768);
        assert_eq!(f.scissor(0.0, 80.0, W, 340.0), (0, 96, 1024, 544));
        assert_eq!(f.scissor(0.0, 82.0, 412.0, 372.0), (0, 42, 659, 595));
        for split in 0..=640 {
            let x = split as f32;
            let left = f.scissor(0.0, 0.0, x, H);
            let right = f.scissor(x, 0.0, W - x, H);
            assert_eq!(left.2, right.0);
            assert_eq!(left.2 + right.2, 1024);
        }
    }

    #[test]
    fn resized_windows_show_extra_scenery_only_within_the_backdrop() {
        let viewport = |w, h| {
            let f = Frame::fit(w, h);
            let (left, _, right, _) = f.edges();
            f.scissor(left, 0.0, right - left, H)
        };
        assert_eq!(viewport(320, 240), (0, 0, 320, 240));
        assert_eq!(viewport(800, 800), (0, 100, 800, 600));
        assert_eq!(viewport(1280, 720), (0, 0, 1280, 720));
        assert_eq!(viewport(1026, 769), (0, 0, 1026, 769));
        assert_eq!(viewport(1920, 720), (318, 0, 1284, 720));
    }

    #[test]
    fn every_tiny_glyph_decodes() {
        for c in "ABCZ09:/.-+%abcz".chars() {
            assert!(glyph(c).is_some(), "{c}");
        }
        assert_eq!(glyph('1').unwrap()[0], 0x04);
        assert_eq!(tiny_width("12", 1.0), 11.0);
    }
}
