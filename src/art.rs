//! Pixel art at 640×480 native resolution: realistic pixelated sprite atlases
//! for all 52 fish species, 4 reel archetypes, line spools, rods, 14 lures &
//! baits, and 4 junk items, plus the hand-crafted title logo and brand emblems.

use crate::fish::{Shape, Species};
use crate::gear::{Art, Brand, LineSpec, LureSpec, ReelKind, ReelSpec, RodSpec};
use crate::gfx::{self, mix, rgb, shade};
use crate::sky::{self, Light};
use crate::sprites;
use raylib_sys::Color;

thread_local! {
    /// While measuring, the art's extent instead of drawing it: (left, top, right, bottom).
    static MEASURE: std::cell::Cell<Option<(f32, f32, f32, f32)>> = const { std::cell::Cell::new(None) };
}

fn measuring() -> bool {
    MEASURE.with(|m| m.get().is_some())
}

/// Grows the measured extent by a point and a half-width `pad`.
fn grow(x: f32, y: f32, pad: f32) {
    MEASURE.with(|m| {
        if let Some((l, t, r, b)) = m.get() {
            m.set(Some((l.min(x - pad), t.min(y - pad), r.max(x + pad), b.max(y + pad))));
        }
    });
}

const INK: Color = rgb(0x102532);
const WHITE: Color = rgb(0xf7ffff);

/// Maps art-space points (x right, y down, around the art's centre) onto the canvas.
#[cfg(test)]
#[derive(Clone, Copy)]
pub struct Xf {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub ca: f32,
    pub sa: f32,
    pub flex: f32,
    pub flip: bool,
}

#[cfg(test)]
impl Xf {
    pub fn new(x: f32, y: f32, scale: f32, angle: f32) -> Xf {
        let (sa, ca) = angle.sin_cos();
        Xf { x, y, scale, ca, sa, flex: 0.0, flip: false }
    }

    pub fn p(&self, a: f32, b: f32) -> (f32, f32) {
        let a = if self.flip { -a } else { a };
        let b = b + self.flex * (a / 30.0).powi(2);
        (self.x + (a * self.ca - b * self.sa) * self.scale, self.y + (a * self.sa + b * self.ca) * self.scale)
    }
}

/// Art-space width and height for a species' sprite, preserving its exact aspect ratio.
fn fish_art_dims(s: &Species) -> (f32, f32) {
    let w_art = match s.shape {
        Shape::Long | Shape::Ribbon => 68.0,
        Shape::Puffer => 52.0,
        _ => 60.0,
    };
    let aspect = sprites::fish_rect(s.id).map_or(0.45, |r| r.h / r.w.max(1.0));
    (w_art, w_art * aspect)
}

/// Distance from a fish's centre to its mouth in art units.
pub fn fish_nose(s: &Species) -> f32 {
    fish_art_dims(s).0 * 0.46
}

/// Draws a fish facing left with its middle at (x, y). `phase` sways the tail;
/// `tint` draws it as a solid silhouette (under water or uncaught in the book).
#[allow(clippy::too_many_arguments)]
pub fn fish(s: &Species, x: f32, y: f32, scale: f32, angle: f32, phase: f32, flex: f32, tint: Option<Color>) {
    draw_fish(s, x, y, scale, angle, false, phase, flex, tint);
}

/// Draws a fish pointing along `heading` (screen radians: 0 right, -π/2 up,
/// +π/2 down, ±π left), flipping horizontally when facing right so its dorsal
/// side stays upright instead of turning belly-up.
#[allow(clippy::too_many_arguments)]
pub fn fish_heading(s: &Species, x: f32, y: f32, scale: f32, heading: f32, phase: f32, flex: f32, tint: Option<Color>) {
    let right = heading.cos() > 0.0;
    let rot = if right {
        heading
    } else {
        let mut a = heading - std::f32::consts::PI;
        while a > std::f32::consts::PI {
            a -= std::f32::consts::TAU;
        }
        while a < -std::f32::consts::PI {
            a += std::f32::consts::TAU;
        }
        a
    };
    draw_fish(s, x, y, scale, rot, right, phase, flex, tint);
}

#[allow(clippy::too_many_arguments)]
fn draw_fish(
    s: &Species,
    x: f32,
    y: f32,
    scale: f32,
    angle: f32,
    flip: bool,
    phase: f32,
    flex: f32,
    tint: Option<Color>,
) {
    let (w_art, h_art) = fish_art_dims(s);
    if measuring() {
        let (sa, ca) = angle.sin_cos();
        let sway = phase.sin() * 1.4;
        let strips = 10usize;
        let step = w_art / strips as f32;
        let hh = h_art * 0.5;
        for i in 0..strips {
            let u = (i as f32 + 0.5) / strips as f32;
            let a_local = (u - 0.5) * w_art;
            let a = if flip { -a_local } else { a_local };
            let tail_k = ((u - 0.35) / 0.65).clamp(0.0, 1.0);
            let b = flex * (a_local / 30.0).powi(2) + sway * tail_k * tail_k;
            for dx in [-step * 0.5 - 0.5, step * 0.5 + 0.5] {
                for dy in [-hh, hh] {
                    let px = x + ((a + dx) * ca - (b + dy) * sa) * scale;
                    let py = y + ((a + dx) * sa + (b + dy) * ca) * scale;
                    grow(px, py, 0.0);
                }
            }
        }
        return;
    }
    sprites::draw_fish(
        s.id,
        x,
        y,
        w_art,
        h_art,
        scale,
        angle,
        flip,
        phase,
        flex,
        tint.unwrap_or(rgb(0xFFFFFF)),
        tint.is_some(),
    );
}

/// How far a fish drawing reaches, in art units around its drawing point:
/// (left, top, right, bottom), with the tail's sway and a flop of `flex` either way.
pub fn fish_bounds(s: &Species, flex: f32) -> (f32, f32, f32, f32) {
    MEASURE.with(|m| m.set(Some((f32::MAX, f32::MAX, f32::MIN, f32::MIN))));
    for phase in [std::f32::consts::FRAC_PI_2, -std::f32::consts::FRAC_PI_2] {
        for f in [-flex, 0.0, flex] {
            fish(s, 0.0, 0.0, 1.0, 0.0, phase, f, None);
        }
    }
    MEASURE.with(|m| m.take()).unwrap()
}

/// Where and how large to draw a fish so all of it, swaying and flopping by
/// `flex`, stays inside the box (x, y, w, h) with `margin` pixels to spare,
/// never larger than `max_scale`. Returns (x, y, scale) for `fish`.
pub fn fit_fish(s: &Species, bx: (f32, f32, f32, f32), margin: f32, flex: f32, max_scale: f32) -> (f32, f32, f32) {
    let (l, t, r, b) = fish_bounds(s, flex);
    let (w, h) = (bx.2 - 2.0 * margin, bx.3 - 2.0 * margin);
    let scale = ((w - 2.0) / (r - l)).min((h - 2.0) / (b - t)).min(max_scale).max(0.05);
    let x = bx.0 + bx.2 / 2.0 - (l + r) / 2.0 * scale;
    let y = bx.1 + bx.3 / 2.0 - (t + b) / 2.0 * scale;
    (x, y, scale)
}

/// A fish's silhouette under water: one colour, no detail.
pub fn shadow(s: &Species, x: f32, y: f32, scale: f32, angle: f32, phase: f32, c: Color) {
    fish(s, x, y, scale, angle, phase, 0.0, Some(c));
}

pub fn junk_key(id: &str) -> &'static str {
    match id {
        "junk.can" => "junk_can",
        "junk.book" => "junk_book",
        "junk.bottle" => "junk_bottle",
        _ => "junk_boot",
    }
}

/// Junk fitted strictly inside `(bx, by, bw, bh)` with `margin` pixels spare at all angles `<= max_angle`.
pub fn junk_in_box(id: &str, bx: (f32, f32, f32, f32), margin: f32, angle: f32, max_angle: f32) {
    let cx = bx.0 + bx.2 * 0.5;
    let cy = bx.1 + bx.3 * 0.5;
    let mw = (bx.2 - 2.0 * margin).max(1.0);
    let mh = (bx.3 - 2.0 * margin).max(1.0);
    sprites::draw_gear_fitted(junk_key(id), cx, cy, mw, mh, angle, max_angle, false, rgb(0xFFFFFF), false);
}

pub fn lure_key_and_blend(art: Art) -> (&'static str, f32) {
    match art {
        Art::Minnow => ("lure_minnow", 0.24),
        Art::Balsa => ("lure_balsa", 0.22),
        Art::PaddleTail => ("lure_paddletail", 0.26),
        Art::Crank => ("lure_crank", 0.24),
        Art::Popper => ("lure_popper", 0.14),
        Art::Pencil => ("lure_pencil", 0.22),
        Art::Bobber => ("lure_bobber", 0.10),
        Art::Fly => ("lure_fly", 0.16),
        Art::Spinner => ("lure_spinner", 0.20),
        Art::Spoon => ("lure_spoon", 0.24),
        Art::Vib => ("lure_vib", 0.26),
        Art::Frog => ("lure_frog", 0.18),
        Art::Worm => ("lure_worm", 0.26),
        Art::Corn => ("lure_corn", 0.08),
    }
}

/// A lure, bait or fly, nose to the left, its middle at (x, y).
pub fn lure(l: &LureSpec, x: f32, y: f32, scale: f32, angle: f32, tint: Option<Color>) {
    let (key, blend) = lure_key_and_blend(l.art);
    let (max_w, max_h) = match l.art {
        Art::Bobber => (18.0, 36.0),
        Art::Crank | Art::Fly | Art::Vib | Art::Frog => (34.0, 24.0),
        Art::Corn => (30.0, 24.0),
        Art::Worm => (38.0, 18.0),
        Art::Spoon => (34.0, 20.0),
        _ => (36.0, 22.0),
    };
    let (col, sil) = match tint {
        Some(c) => (c, true),
        None => (mix(rgb(0xFFFFFF), rgb(l.colors.0), blend), false),
    };
    sprites::draw_gear(key, x, y, max_w * scale, max_h * scale, angle, false, col, sil);
}

/// A lure fitted strictly inside `(bx, by, bw, bh)` with `margin` pixels spare at all angles `<= max_angle`.
pub fn lure_in_box(l: &LureSpec, bx: (f32, f32, f32, f32), margin: f32, angle: f32, max_angle: f32) {
    let (key, blend) = lure_key_and_blend(l.art);
    let cx = bx.0 + bx.2 * 0.5;
    let cy = bx.1 + bx.3 * 0.5;
    let mw = (bx.2 - 2.0 * margin).max(1.0);
    let mh = (bx.3 - 2.0 * margin).max(1.0);
    let col = mix(rgb(0xFFFFFF), rgb(l.colors.0), blend);
    sprites::draw_gear_fitted(key, cx, cy, mw, mh, angle, max_angle, false, col, false);
}

// ---- Tackle models ----------------------------------------------------------------

/// A realistic pixelated rod fitted strictly inside `(bx, by, bw, bh)` at a pleasant diagonal tilt,
/// scaling modestly by rod length while never exceeding the box's inner margin.
pub fn rod_in_box(r: &RodSpec, bx: (f32, f32, f32, f32), margin: f32) {
    let cx = bx.0 + bx.2 * 0.5;
    let cy = bx.1 + bx.3 * 0.5;
    let len_factor = 0.80 + 0.20 * ((r.feet - 5.5) / 10.0).clamp(0.0, 1.0);
    let mw = ((bx.2 - 2.0 * margin) * len_factor).max(1.0);
    let mh = (bx.3 - 2.0 * margin).max(1.0);
    let ang = -0.34f32;
    let tint = mix(rgb(0xFFFFFF), rgb(r.blank), 0.20);
    sprites::draw_gear_fitted("rod_icon", cx, cy, mw, mh, ang, ang.abs(), false, tint, false);
}

pub fn reel_key(kind: ReelKind) -> &'static str {
    match kind {
        ReelKind::Spin => "reel_spin",
        ReelKind::Bait => "reel_bait",
        ReelKind::Round => "reel_round",
        ReelKind::Fly => "reel_fly",
    }
}

/// A realistic pixelated reel fitted strictly inside `(bx, by, bw, bh)`.
pub fn reel_in_box(r: &ReelSpec, bx: (f32, f32, f32, f32), margin: f32) {
    let cx = bx.0 + bx.2 * 0.5;
    let cy = bx.1 + bx.3 * 0.5;
    let mw = (bx.2 - 2.0 * margin).max(1.0);
    let mh = (bx.3 - 2.0 * margin).max(1.0);
    let col = mix(rgb(0xFFFFFF), rgb(r.accent), 0.20);
    sprites::draw_gear_fitted(reel_key(r.kind), cx, cy, mw, mh, 0.0, 0.0, false, col, false);
}

/// A realistic pixelated reel shaded under optional scene light (used on the live fishing rod).
pub fn reel_lit(r: &ReelSpec, x: f32, y: f32, k: f32, light: Option<&Light>) {
    let base = mix(rgb(0xFFFFFF), rgb(r.accent), 0.20);
    let col = light.map_or(base, |l| sky::lit(base, l));
    sprites::draw_gear(reel_key(r.kind), x, y, 38.0 * k, 36.0 * k, 0.0, false, col, false);
}

/// A realistic pixelated spool of braided line fitted strictly inside `(bx, by, bw, bh)`.
pub fn spool_in_box(l: &LineSpec, bx: (f32, f32, f32, f32), margin: f32) {
    let cx = bx.0 + bx.2 * 0.5;
    let cy = bx.1 + bx.3 * 0.5;
    let mw = (bx.2 - 2.0 * margin).max(1.0);
    let mh = (bx.3 - 2.0 * margin).max(1.0);
    let col = mix(rgb(0xFFFFFF), rgb(l.color), 0.38);
    sprites::draw_gear_fitted("line_spool", cx, cy, mw, mh, 0.0, 0.0, false, col, false);
}

/// Hand-crafted pixel-art title logo "Fishon" for the title screen at 640×480,
/// with crisp 4 px ink outlines, stepped sunlit-gold bands, Bayer-style hard
/// pixel dithering, bevelled top/bottom rims and twinkling pixel sparkles.
pub fn title_logo(cx: f32, y: f32, time: f32) {
    const F: [&str; 24] = [
        "                         ",
        "     ####################",
        "   ######################",
        "  #######################",
        " #####    ###############",
        " ####     ######         ",
        "         ######          ",
        "         ######          ",
        "        ######           ",
        "        ##############   ",
        "        ###############  ",
        "       ###############   ",
        "       ######            ",
        "       ######            ",
        "      ######             ",
        "      ######             ",
        "     ######              ",
        "     ######              ",
        "    ######               ",
        "   #######               ",
        "  ########               ",
        "  #######                ",
        "   #####                 ",
        "                         ",
    ];
    const I: [&str; 24] = [
        "           ",
        "           ",
        "      @@@  ",
        "     @@@@@ ",
        "     @@@@@ ",
        "      @@@  ",
        "           ",
        "     ##### ",
        "    ###### ",
        "    ###### ",
        "    #####  ",
        "   ######  ",
        "   ######  ",
        "   #####   ",
        "  ######   ",
        "  ######   ",
        "  #####    ",
        " ######    ",
        " ######  # ",
        " ######### ",
        " ######### ",
        "  #######  ",
        "   #####   ",
        "           ",
    ];
    const S: [&str; 24] = [
        "                 ",
        "                 ",
        "                 ",
        "                 ",
        "                 ",
        "                 ",
        "                 ",
        "      ########## ",
        "    #############",
        "   ##############",
        "  #######  ######",
        "  ######    #####",
        "  #######        ",
        "   ###########   ",
        "    ############ ",
        "       ##########",
        "           ######",
        "  ###      ######",
        " #####    #######",
        " ################",
        " ############### ",
        "  #############  ",
        "    #########    ",
        "                 ",
    ];
    const H: [&str; 24] = [
        "                   ",
        "       ######      ",
        "      #######      ",
        "     ########      ",
        "     #######       ",
        "     ######        ",
        "    ######         ",
        "    ######  ###### ",
        "    ##### #########",
        "   ################",
        "   #######  #######",
        "   ######    ######",
        "  ######     ######",
        "  ######     ##### ",
        "  #####     ###### ",
        " ######     ###### ",
        " ######     #####  ",
        " #####     ######  ",
        " #####     ###### #",
        " #####     ########",
        "######     ########",
        "#####       ###### ",
        "             ####  ",
        "                   ",
    ];
    const O: [&str; 24] = [
        "                  ",
        "                  ",
        "                  ",
        "                  ",
        "                  ",
        "                  ",
        "                  ",
        "       #########  ",
        "     ############ ",
        "    ##############",
        "   #######  ######",
        "  #######    #####",
        "  ######    ######",
        " ######     ######",
        " ######     ######",
        " ######     ##### ",
        " ######    ###### ",
        " ######   ####### ",
        "  ############### ",
        "  ##############  ",
        "   ############   ",
        "    ##########    ",
        "      ######      ",
        "                  ",
    ];
    const N: [&str; 24] = [
        "                   ",
        "                   ",
        "                   ",
        "                   ",
        "                   ",
        "                   ",
        "                   ",
        "    ######  ###### ",
        "   ############### ",
        "   ################",
        "   #######  #######",
        "   ######    ######",
        "  ######     ######",
        "  ######     ##### ",
        "  #####     ###### ",
        " ######     ###### ",
        " ######     #####  ",
        " #####     ######  ",
        " #####     ###### #",
        " #####     ########",
        "######     ########",
        "#####       ###### ",
        "             ####  ",
        "                   ",
    ];

    const GLYPHS: [(&[&str; 24], f32); 6] = [(&F, 0.0), (&I, 22.0), (&S, 34.0), (&H, 52.0), (&O, 71.0), (&N, 90.0)];
    const TOTAL_COLS: f32 = 109.0;
    const PX: f32 = 4.0;

    let origin_x = (cx - TOTAL_COLS * PX / 2.0).round();
    let origin_y = y.round();
    let deep = rgb(0x091620);
    let cream = rgb(0xfff6d8);
    let gold = rgb(0xfcd55c);
    let amber = rgb(0xf59f24);
    let burnt = rgb(0xd1611a);
    let rim_dark = rgb(0x8a3810);
    let drop_hi = rgb(0xa6f2ff);
    let drop_lo = rgb(0x36b5e0);

    let spans = |row: &[u8]| -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let mut x = 0;
        while x < row.len() {
            if row[x] != b' ' {
                let start = x;
                while x < row.len() && row[x] != b' ' {
                    x += 1;
                }
                out.push((start, x));
            } else {
                x += 1;
            }
        }
        out
    };

    let letter_y = |idx: usize| -> f32 { origin_y + ((time * 2.2 - idx as f32 * 0.55).sin() * 3.0).round() };

    // Pass 1: 3D drop shadow and crisp 4 px ink outline.
    for (idx, &(glyph, col_off)) in GLYPHS.iter().enumerate() {
        let gx = origin_x + col_off * PX;
        let gy = letter_y(idx);
        for (r, line) in glyph.iter().enumerate() {
            let py = gy + r as f32 * PX;
            for (a, b) in spans(line.as_bytes()) {
                let px = gx + a as f32 * PX;
                let pw = (b - a) as f32 * PX;
                gfx::rect(px + 6.0, py + 10.0, pw + 2.0, PX + 2.0, deep);
                gfx::rect(px + 4.0, py + 6.0, pw + 2.0, PX + 2.0, INK);
                gfx::rect(px - 4.0, py, pw + 8.0, PX, INK);
                gfx::rect(px, py - 4.0, pw, PX + 8.0, INK);
                gfx::rect(px - 2.0, py - 2.0, pw + 4.0, PX + 4.0, INK);
            }
        }
    }

    // Pass 2: stepped sunlit-gold fill with crisp 2 px dithering + bevelled rims.
    for (idx, &(glyph, col_off)) in GLYPHS.iter().enumerate() {
        let gx = origin_x + col_off * PX;
        let gy = letter_y(idx);
        for (r, line) in glyph.iter().enumerate() {
            let bytes = line.as_bytes();
            let py = gy + r as f32 * PX;
            let above = if r > 0 { Some(glyph[r - 1].as_bytes()) } else { None };
            let below = if r + 1 < glyph.len() { Some(glyph[r + 1].as_bytes()) } else { None };
            for (a, b) in spans(bytes) {
                let px = gx + a as f32 * PX;
                let pw = (b - a) as f32 * PX;
                if bytes[a] == b'@' {
                    let c = if r <= 3 { drop_hi } else { drop_lo };
                    gfx::rect(px, py, pw, PX, c);
                    if r == 3 && a + 1 < b {
                        gfx::rect(px + PX, py, PX, PX, WHITE);
                    }
                    continue;
                }
                let band = match r {
                    0..=6 => cream,
                    7..=13 => gold,
                    14..=18 => amber,
                    _ => burnt,
                };
                gfx::rect(px, py, pw, PX, band);
                let dither_col = match r {
                    7 => Some(cream),
                    14 => Some(gold),
                    19 => Some(amber),
                    _ => None,
                };
                if let Some(dc) = dither_col {
                    gfx::dither(px, py, pw, PX, dc, 2);
                }
                for x in a..b {
                    let cx_px = gx + x as f32 * PX;
                    if above.is_none_or(|row| row[x] == b' ') {
                        gfx::rect(cx_px, py, PX, 2.0, WHITE);
                    }
                    if below.is_none_or(|row| row[x] == b' ') {
                        gfx::rect(cx_px, py + PX - 2.0, PX, 2.0, rim_dark);
                    }
                }
            }
        }
    }

    // Pass 3: crisp twinkling pixel sparkles around the logo.
    let sparkles = [
        (origin_x + 24.0, origin_y + 4.0, 0.0f32),
        (origin_x + 114.0, origin_y + 12.0, 3.4),
        (origin_x + 286.0, origin_y + 8.0, 4.9),
        (origin_x + 428.0, origin_y + 36.0, 1.9),
    ];
    for (sx, sy, phase) in sparkles {
        let pulse = (time * 2.4 + phase).sin().max(0.0);
        if pulse > 0.65 {
            let arm = if pulse > 0.88 { 6.0 } else { 4.0 };
            gfx::rect(sx - arm, sy - 1.0, arm * 2.0 + 2.0, 2.0, WHITE);
            gfx::rect(sx - 1.0, sy - arm, 2.0, arm * 2.0 + 2.0, WHITE);
            gfx::rect(sx - 2.0, sy - 2.0, 4.0, 4.0, cream);
        }
    }
}

/// Draws a crisp 56×24 pixel-art brand emblem (pure graphics, no text) at `(x, y)`.
pub fn brand_logo(brand: Brand, x: f32, y: f32) {
    let (x, y) = (x.round(), y.round());
    let (w, h) = (56.0, 24.0);
    let badge = |bg: Color, trim: Color| {
        gfx::rect(x, y, w, h, INK);
        gfx::rect(x + 2.0, y + 2.0, w - 4.0, h - 4.0, trim);
        gfx::rect(x + 4.0, y + 4.0, w - 8.0, h - 8.0, bg);
        gfx::rect(x + 4.0, y + 4.0, w - 8.0, 1.0, shade(bg, 1.2));
    };
    match brand {
        Brand::Shimano => {
            badge(rgb(0x005bac), rgb(0x7cc4f8));
            gfx::quad([(x + 10.0, y + 14.0), (x + 34.0, y + 6.0), (x + 46.0, y + 6.0), (x + 22.0, y + 14.0)], WHITE);
            gfx::quad(
                [(x + 18.0, y + 18.0), (x + 36.0, y + 12.0), (x + 46.0, y + 12.0), (x + 28.0, y + 18.0)],
                rgb(0xa8e0ff),
            );
        }
        Brand::Daiwa => {
            badge(rgb(0x161a20), rgb(0xd8242c));
            let red = rgb(0xe4242c);
            gfx::quad([(x + 10.0, y + 6.0), (x + 34.0, y + 6.0), (x + 46.0, y + 12.0), (x + 32.0, y + 12.0)], red);
            gfx::quad([(x + 32.0, y + 12.0), (x + 46.0, y + 12.0), (x + 30.0, y + 18.0), (x + 10.0, y + 18.0)], red);
            gfx::rect(x + 12.0, y + 10.0, 18.0, 4.0, rgb(0x161a20));
            gfx::rect(x + 10.0, y + 6.0, 6.0, 12.0, WHITE);
        }
        Brand::AbuGarcia => {
            badge(rgb(0xa81822), rgb(0xf5c842));
            let gold = rgb(0xf8cc40);
            gfx::rect(x + 14.0, y + 14.0, 28.0, 4.0, gold);
            gfx::tri((x + 14.0, y + 14.0), (x + 18.0, y + 6.0), (x + 22.0, y + 14.0), gold);
            gfx::tri((x + 22.0, y + 14.0), (x + 28.0, y + 4.0), (x + 34.0, y + 14.0), gold);
            gfx::tri((x + 34.0, y + 14.0), (x + 38.0, y + 6.0), (x + 42.0, y + 14.0), gold);
            gfx::rect(x + 27.0, y + 15.0, 3.0, 2.0, rgb(0xe83030));
        }
        Brand::Megabass => {
            badge(rgb(0x14161a), rgb(0xc82028));
            gfx::tri((x + 8.0, y + 6.0), (x + 26.0, y + 12.0), (x + 14.0, y + 18.0), WHITE);
            gfx::tri((x + 48.0, y + 6.0), (x + 30.0, y + 12.0), (x + 42.0, y + 18.0), WHITE);
            gfx::quad(
                [(x + 28.0, y + 6.0), (x + 34.0, y + 12.0), (x + 28.0, y + 18.0), (x + 22.0, y + 12.0)],
                rgb(0xe82830),
            );
        }
        Brand::Rapala => {
            badge(WHITE, rgb(0xd42228));
            let blue = rgb(0x1a4c94);
            gfx::quad([(x + 8.0, y + 16.0), (x + 22.0, y + 6.0), (x + 32.0, y + 12.0), (x + 22.0, y + 18.0)], blue);
            gfx::quad([(x + 26.0, y + 16.0), (x + 38.0, y + 6.0), (x + 48.0, y + 12.0), (x + 38.0, y + 18.0)], blue);
        }
        Brand::Jackall => {
            badge(rgb(0x181818), rgb(0xf8cf20));
            let yel = rgb(0xf8d024);
            gfx::tri((x + 10.0, y + 16.0), (x + 20.0, y + 6.0), (x + 26.0, y + 16.0), yel);
            gfx::tri((x + 24.0, y + 8.0), (x + 46.0, y + 12.0), (x + 24.0, y + 18.0), yel);
            gfx::rect(x + 37.0, y + 11.0, 2.0, 2.0, rgb(0x181818));
        }
        Brand::Gamakatsu => {
            badge(rgb(0xf8f4ec), rgb(0xd42222));
            gfx::circle(x + 28.0, y + 12.0, 7.5, rgb(0xd42222));
            gfx::circle(x + 28.0, y + 12.0, 4.8, rgb(0xf8f4ec));
            gfx::stroke(x + 30.0, y + 6.0, x + 30.0, y + 16.0, 2.0, INK);
            gfx::stroke(x + 30.0, y + 16.0, x + 24.0, y + 16.0, 2.0, INK);
            gfx::rect(x + 23.0, y + 12.0, 2.0, 3.0, INK);
        }
        Brand::Sage => {
            badge(rgb(0x1e4e34), rgb(0xd8b254));
            let gold = rgb(0xf0cc6c);
            gfx::quad([(x + 10.0, y + 16.0), (x + 28.0, y + 6.0), (x + 46.0, y + 10.0), (x + 28.0, y + 18.0)], gold);
            gfx::stroke(x + 12.0, y + 16.0, x + 42.0, y + 10.0, 1.5, rgb(0x1e4e34));
        }
        Brand::Orvis => {
            badge(rgb(0x2d4a28), rgb(0xe6c878));
            let gold = rgb(0xf2d478);
            gfx::ellipse(x + 28.0, y + 12.0, 12.0, 5.0, gold);
            gfx::tri((x + 38.0, y + 12.0), (x + 46.0, y + 6.0), (x + 46.0, y + 18.0), gold);
            gfx::rect(x + 20.0, y + 10.0, 2.0, 2.0, rgb(0x2d4a28));
        }
        Brand::Abel => {
            badge(rgb(0x18181c), rgb(0xd8a83c));
            gfx::circle(x + 28.0, y + 12.0, 7.5, rgb(0xf0c450));
            gfx::circle(x + 28.0, y + 12.0, 2.8, rgb(0x18181c));
            for (dx, dy) in [(-4.0, -2.0), (4.0, -2.0), (0.0, 4.0)] {
                gfx::circle(x + 28.0 + dx, y + 12.0 + dy, 1.2, rgb(0x18181c));
            }
        }
        Brand::Yamaga => {
            badge(rgb(0x16365c), rgb(0x9ac4e8));
            gfx::tri((x + 8.0, y + 18.0), (x + 22.0, y + 6.0), (x + 36.0, y + 18.0), WHITE);
            gfx::tri((x + 24.0, y + 18.0), (x + 38.0, y + 8.0), (x + 48.0, y + 18.0), rgb(0x7ac4f0));
            gfx::rect(x + 8.0, y + 16.0, 40.0, 2.0, rgb(0x16365c));
        }
        Brand::Varivas => {
            badge(rgb(0x0c62bc), rgb(0x88d0ff));
            gfx::quad([(x + 10.0, y + 6.0), (x + 18.0, y + 6.0), (x + 28.0, y + 18.0), (x + 22.0, y + 18.0)], WHITE);
            gfx::quad([(x + 38.0, y + 6.0), (x + 46.0, y + 6.0), (x + 32.0, y + 18.0), (x + 26.0, y + 18.0)], WHITE);
        }
        Brand::Seaguar => {
            badge(rgb(0xf2f6fa), rgb(0x1e4484));
            let red = rgb(0xdc222e);
            gfx::quad([(x + 12.0, y + 12.0), (x + 22.0, y + 6.0), (x + 30.0, y + 12.0), (x + 22.0, y + 18.0)], red);
            gfx::quad([(x + 28.0, y + 12.0), (x + 38.0, y + 6.0), (x + 46.0, y + 12.0), (x + 38.0, y + 18.0)], red);
        }
        Brand::Ygk => {
            badge(rgb(0x1a1a1e), rgb(0xe02828));
            for i in 0..3 {
                let bx = x + 10.0 + i as f32 * 12.0;
                gfx::quad(
                    [(bx, y + 18.0), (bx + 6.0, y + 6.0), (bx + 10.0, y + 6.0), (bx + 4.0, y + 18.0)],
                    rgb(0xe82c2c),
                );
                gfx::quad([(bx + 4.0, y + 6.0), (bx + 8.0, y + 6.0), (bx + 14.0, y + 18.0), (bx + 10.0, y + 18.0)], WHITE);
            }
        }
        Brand::Sunline => {
            badge(rgb(0xfff6ea), rgb(0xe8541e));
            let sun = rgb(0xf05820);
            gfx::circle(x + 28.0, y + 16.0, 6.5, sun);
            gfx::rect(x + 8.0, y + 16.0, 40.0, 2.0, rgb(0x1c4a8a));
            for (dx, dy) in [(-12.0, -4.0), (-8.0, -8.0), (0.0, -10.0), (8.0, -8.0), (12.0, -4.0)] {
                gfx::rect(x + 27.0 + dx, y + 15.0 + dy, 2.0, 2.0, sun);
            }
        }
        Brand::Keitech => {
            badge(rgb(0x182018), rgb(0x46b848));
            let grn = rgb(0x58d850);
            gfx::ellipse(x + 24.0, y + 12.0, 12.0, 4.0, grn);
            gfx::rect(x + 36.0, y + 10.0, 6.0, 4.0, grn);
            gfx::rect(x + 42.0, y + 8.0, 4.0, 8.0, rgb(0xb8f890));
        }
        Brand::Heddon => {
            badge(rgb(0xf6ecd2), rgb(0xb82424));
            gfx::ellipse(x + 28.0, y + 10.0, 14.0, 4.0, rgb(0xd02828));
            gfx::rect(x + 16.0, y + 8.0, 8.0, 4.0, WHITE);
            gfx::rect(x + 12.0, y + 16.0, 32.0, 2.0, rgb(0x3a6aa0));
        }
        Brand::Umpqua => {
            badge(rgb(0xd46822), rgb(0x1e4c58));
            gfx::tri((x + 10.0, y + 16.0), (x + 26.0, y + 6.0), (x + 30.0, y + 16.0), rgb(0x183c48));
            gfx::tri((x + 26.0, y + 16.0), (x + 40.0, y + 6.0), (x + 46.0, y + 16.0), rgb(0xf8e8c8));
        }
        Brand::Osp => {
            badge(rgb(0x18181c), rgb(0xf57c1c));
            let org = rgb(0xf88020);
            for i in 0..3 {
                let bx = x + 10.0 + i as f32 * 12.0;
                gfx::tri((bx, y + 18.0), (bx + 8.0, y + 6.0), (bx + 10.0, y + 18.0), org);
            }
        }
        Brand::Berkley => {
            badge(rgb(0xb41a22), rgb(0xf6c838));
            let gold = rgb(0xf8cc38);
            gfx::quad([(x + 12.0, y + 16.0), (x + 24.0, y + 6.0), (x + 32.0, y + 6.0), (x + 20.0, y + 16.0)], gold);
            gfx::quad([(x + 26.0, y + 16.0), (x + 38.0, y + 6.0), (x + 44.0, y + 8.0), (x + 34.0, y + 16.0)], WHITE);
        }
        Brand::Smith => {
            badge(rgb(0x1c4a9c), rgb(0xd8e4f4));
            gfx::quad([(x + 28.0, y + 4.0), (x + 44.0, y + 12.0), (x + 28.0, y + 20.0), (x + 12.0, y + 12.0)], WHITE);
            gfx::quad(
                [(x + 28.0, y + 8.0), (x + 36.0, y + 12.0), (x + 28.0, y + 16.0), (x + 20.0, y + 12.0)],
                rgb(0xdc2828),
            );
        }
        Brand::Marukyu => {
            badge(WHITE, rgb(0xd82020));
            gfx::circle(x + 28.0, y + 12.0, 7.5, rgb(0xd82020));
            gfx::circle(x + 28.0, y + 12.0, 4.8, WHITE);
            gfx::circle(x + 28.0, y + 12.0, 2.5, rgb(0xd82020));
        }
        Brand::Duo => {
            badge(rgb(0x143458), rgb(0x7ac0e8));
            gfx::ring(x + 22.0, y + 12.0, 6.0, 6.0, WHITE);
            gfx::ring(x + 22.0, y + 12.0, 5.0, 5.0, WHITE);
            gfx::ring(x + 34.0, y + 12.0, 6.0, 6.0, rgb(0x62d0f8));
            gfx::ring(x + 34.0, y + 12.0, 5.0, 5.0, rgb(0x62d0f8));
        }
        Brand::Yamamoto => {
            badge(rgb(0x181612), rgb(0xe8b824));
            let gold = rgb(0xf0c430);
            gfx::stroke(x + 10.0, y + 14.0, x + 20.0, y + 8.0, 2.0, gold);
            gfx::stroke(x + 20.0, y + 8.0, x + 32.0, y + 16.0, 2.0, gold);
            gfx::stroke(x + 32.0, y + 16.0, x + 44.0, y + 8.0, 2.0, gold);
        }
        Brand::Mepps => {
            gfx::rect(x, y, w, h, INK);
            gfx::rect(x + 2.0, y + 2.0, 16.0, h - 4.0, rgb(0x1a4898));
            gfx::rect(x + 18.0, y + 2.0, 20.0, h - 4.0, WHITE);
            gfx::rect(x + 38.0, y + 2.0, 16.0, h - 4.0, rgb(0xd8242c));
            gfx::ellipse(x + 28.0, y + 12.0, 10.0, 5.0, rgb(0xf8c830));
            gfx::rect(x + 25.0, y + 9.0, 3.0, 2.0, WHITE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_fish_fits_every_frame_it_is_drawn_in() {
        // The book's card, the book page's illustration and the catch card, as app.rs lays them out at 640×480.
        let boxes = [
            (0.0, 0.0, 112.0, 80.0, 4.0, 0.0),
            (0.0, 0.0, 352.0, 180.0, 12.0, 1.5),
            (0.0, 0.0, 432.0, 140.0, 12.0, 4.0),
        ];
        for s in crate::fish::SPECIES {
            for &(x, y, w, h, margin, flex) in &boxes {
                let (fx, fy, k) = fit_fish(s, (x, y, w, h), margin, flex, 8.0);
                let (l, t, r, b) = fish_bounds(s, flex);
                let (l, t, r, b) = (fx + l * k, fy + t * k, fx + r * k, fy + b * k);
                assert!(
                    l >= x + margin - 0.01 && r <= x + w - margin + 0.01,
                    "{} spills sideways in {w}x{h}: {l}..{r}",
                    s.id
                );
                assert!(
                    t >= y + margin - 0.01 && b <= y + h - margin + 0.01,
                    "{} spills up or down in {w}x{h}: {t}..{b}",
                    s.id
                );
                assert!(k > 0.8, "{} is drawn tiny in {w}x{h}: {k}", s.id);
            }
        }
    }

    #[test]
    fn every_gear_and_junk_sprite_fits_every_ui_frame() {
        // Shop/Tackle-box grid card art zone (above price bar), detail preview box, and catch card water box.
        let frames = [(104.0f32, 72.0f32, 6.0f32), (196.0, 100.0, 10.0)];
        let check = |name: &str, max_w: f32, max_h: f32, ang: f32| {
            let (dw, dh) = sprites::fit_rotated_dims(name, max_w, max_h, ang).expect(name);
            let (sa, ca) = ang.abs().sin_cos();
            let rw = dw * ca + dh * sa;
            let rh = dw * sa + dh * ca;
            assert!(rw <= max_w + 0.01 && rh <= max_h + 0.01, "{name} overflows {max_w}x{max_h}: {rw}x{rh}");
            assert!(dw.max(dh) >= 24.0, "{name} shrunk too small: {dw}x{dh}");
        };
        for &(bw, bh, margin) in &frames {
            let (mw, mh) = (bw - 2.0 * margin, bh - 2.0 * margin);
            check("rod_icon", mw, mh, 0.34);
            for kind in [ReelKind::Spin, ReelKind::Bait, ReelKind::Round, ReelKind::Fly] {
                check(reel_key(kind), mw, mh, 0.0);
            }
            check("line_spool", mw, mh, 0.0);
            for l in crate::gear::LURES {
                check(lure_key_and_blend(l.art).0, mw, mh, 0.08);
            }
        }
        for j in crate::fish::JUNK {
            check(junk_key(j.id), 432.0 - 28.0, 140.0 - 28.0, 0.22);
        }
    }

    #[test]
    fn transforms_flip_and_rotate() {
        let t = Xf::new(10.0, 10.0, 2.0, 0.0);
        assert_eq!(t.p(1.0, 0.0), (12.0, 10.0));
        let r = Xf::new(0.0, 0.0, 1.0, std::f32::consts::FRAC_PI_2);
        let (x, y) = r.p(1.0, 0.0);
        assert!(x.abs() < 1e-5 && (y - 1.0).abs() < 1e-5);
    }
}
