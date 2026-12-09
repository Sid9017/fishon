//! Pixel art drawn in code: fish (the H106 game's `fish_icon`, with four new
//! freshwater shapes and three new markings), junk, lures, and the tackle
//! models for the tackle shop: rods, reels and line spools. Shapes are filled
//! by scanlines like the H106 renderer, so they keep hard pixel edges at any size.

use crate::fish::{Mark, Shape, Species};
use crate::gear::{Art, Bill, Brand, LineSpec, LureSpec, ReelKind, ReelSpec, RodSpec};
use crate::gfx::{self, mix, rgb, shade};
use crate::rod::Style;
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
const CREAM: Color = rgb(0xf3dfad);

/// Maps art-space points (x right, y down, around the art's centre) onto the canvas.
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
    fn fill(&self, pts: &[(f32, f32)], c: Color, tint: Option<Color>) {
        let v: Vec<(f32, f32)> = pts.iter().map(|&(a, b)| self.p(a, b)).collect();
        if measuring() {
            v.iter().for_each(|&(x, y)| grow(x, y, 0.0));
            return;
        }
        gfx::fill(&v, tint.unwrap_or(c));
    }
    fn line(&self, a: f32, b: f32, c: f32, d: f32, col: Color, tint: Option<Color>) {
        let (p, q) = (self.p(a, b), self.p(c, d));
        if measuring() {
            grow(p.0, p.1, 0.5);
            grow(q.0, q.1, 0.5);
            return;
        }
        let w = (self.scale * 0.9).max(1.0).round();
        gfx::stroke(p.0, p.1, q.0, q.1, w, tint.unwrap_or(col));
    }
    fn dot(&self, a: f32, b: f32, size: f32, c: Color, tint: Option<Color>) {
        let (px, py) = self.p(a + size / 2.0, b + size / 2.0);
        if measuring() {
            grow(px, py, size / 2.0);
            return;
        }
        let s = (size * self.scale).max(1.0).round();
        gfx::rect((px - s / 2.0).round(), (py - s / 2.0).round(), s, s, tint.unwrap_or(c));
    }
}

/// Body half-height for a shape, in art units.
fn half_height(shape: Shape) -> f32 {
    use Shape::*;
    match shape {
        Bream | Oval | Rabbit | Trevally | Scat | Giant => 12.0,
        Puffer => 10.0,
        Carp => 10.0,
        Long | Slender | Ribbon => 4.0,
        Tuna => 9.0,
        Catfish | Snakehead => 6.0,
        Trout => 7.5,
        _ => 7.0,
    }
}

/// Distance from a fish's centre to its mouth in art units.
pub fn fish_nose(s: &Species) -> f32 {
    if s.shape == Shape::Long {
        29.0
    } else {
        23.0
    }
}

/// Draws a fish facing left with its middle at (x, y). `phase` sways the tail;
/// `tint` draws it as one colour (a silhouette under water).
#[allow(clippy::too_many_arguments)]
pub fn fish(s: &Species, x: f32, y: f32, scale: f32, angle: f32, phase: f32, flex: f32, tint: Option<Color>) {
    let mut t = Xf::new(x, y, scale, angle);
    t.flex = flex;
    draw_fish(s, t, phase, tint);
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
    let mut t = Xf::new(x, y, scale, rot);
    t.flip = right;
    t.flex = flex;
    draw_fish(s, t, phase, tint);
}

fn draw_fish(s: &Species, t: Xf, phase: f32, tint: Option<Color>) {
    use Shape::*;
    let scale = t.scale;
    let (body, back, belly, fin) = (rgb(s.body), rgb(s.back), rgb(s.belly), rgb(s.fin));
    let dark = mix(back, INK, 0.45);
    let shape = s.shape;
    let h = half_height(shape);
    let nose = if shape == Long { -29.0 } else { -23.0 };
    let tail = if shape == Puffer { 14.0 } else { 22.0 };
    let fork = !matches!(shape, Rock | Grouper | Bass | Puffer | Giant | Catfish | Snakehead | Carp);
    let sway = phase.sin() * 1.4;
    // Tail.
    if shape == Ribbon {
        t.line(17.0, 0.0, 27.0, 3.0, body, tint);
        t.line(27.0, 3.0, 34.0, 0.0, body, tint);
        t.line(34.0, 0.0, 39.0, -3.0, belly, tint);
    } else if fork {
        t.fill(
            &[
                (tail - 2.0, 0.0),
                (tail + 12.0, -h - 2.0 + sway),
                (tail + 7.0, -1.0 + sway),
                (tail + 12.0, h + 2.0 + sway),
                (tail - 2.0, 2.0),
            ],
            fin,
            tint,
        );
    } else {
        t.fill(
            &[
                (tail - 3.0, -2.0),
                (tail + 8.0, -h * 0.75 + sway),
                (tail + 10.0, -h * 0.35 + sway),
                (tail + 10.0, h * 0.55 + sway),
                (tail + 6.0, h * 0.8 + sway),
                (tail - 3.0, 3.0),
            ],
            fin,
            tint,
        );
    }
    // Dorsal and ventral fins.
    if shape != Puffer {
        let top: Vec<(f32, f32)> = match shape {
            Mahi => vec![(-21.0, -5.0), (-20.0, -14.0), (-12.0, -15.0), (1.0, -12.0), (17.0, -6.0), (22.0, -2.0)],
            Mullet | Slender | Long => vec![
                (-9.0, -h),
                (-8.0, -h - 5.0),
                (-3.0, -h - 2.0),
                (0.0, -h),
                (8.0, -h),
                (11.0, -h - 4.0),
                (17.0, -2.0),
            ],
            Tuna => vec![
                (-12.0, -h * 0.8),
                (-7.0, -h - 6.0),
                (-3.0, -h),
                (4.0, -h * 0.7),
                (10.0, -h - 10.0),
                (9.0, -h * 0.2),
                (18.0, -2.0),
            ],
            Snakehead => vec![(-14.0, -h), (-13.0, -h - 3.0), (20.0, -h - 3.0), (22.0, -2.0)],
            Catfish => vec![(-10.0, -h), (-7.0, -h - 5.0), (-4.0, -h), (6.0, -h * 0.6), (21.0, -3.0), (21.0, -1.0)],
            Trout => vec![(-6.0, -h), (-4.0, -h - 6.0), (2.0, -h - 4.0), (4.0, -h), (-6.0, -h)],
            Carp => vec![(-8.0, -h), (-6.0, -h - 5.0), (12.0, -h - 3.0), (14.0, -h * 0.6), (-8.0, -h * 0.6)],
            _ => {
                let mut v = vec![(-16.0, -h * 0.55)];
                for i in 0..7 {
                    let spike = if i % 2 == 0 {
                        if shape == Rock {
                            4.0
                        } else {
                            1.7
                        }
                    } else {
                        0.0
                    };
                    v.push((-13.0 + i as f32 * 4.0, -h - spike));
                }
                v.push((18.0, -2.0));
                v
            }
        };
        t.fill(&top, fin, tint);
        t.fill(&[(0.0, h * 0.65), (8.0, h + 5.0), (13.0, h + 2.0), (17.0, 2.0)], fin, tint);
        if shape == Trout {
            // The little adipose fin near the tail.
            t.fill(&[(13.0, -h * 0.55), (15.0, -h * 0.9), (17.0, -h * 0.4)], fin, tint);
        }
        if shape == Snakehead {
            t.fill(&[(0.0, h * 0.8), (2.0, h + 3.0), (20.0, h + 2.0), (21.0, 2.0)], fin, tint);
        }
    }
    // Body outline, body, belly, back.
    let q: Vec<(f32, f32)> = match shape {
        Rock => vec![
            (-24.0, 0.0),
            (-23.0, -6.0),
            (-17.0, -11.0),
            (-9.0, -9.0),
            (2.0, -7.0),
            (13.0, -4.0),
            (22.0, -2.0),
            (22.0, 3.0),
            (11.0, 5.0),
            (0.0, 9.0),
            (-13.0, 10.0),
            (-23.0, 5.0),
        ],
        Giant => vec![
            (-26.0, 1.0),
            (-25.0, -7.0),
            (-17.0, -13.0),
            (-5.0, -12.0),
            (9.0, -7.0),
            (22.0, -2.0),
            (22.0, 3.0),
            (8.0, 8.0),
            (-6.0, 12.0),
            (-20.0, 9.0),
            (-26.0, 5.0),
        ],
        Scat => vec![
            (-21.0, 0.0),
            (-16.0, -7.0),
            (-7.0, -15.0),
            (4.0, -14.0),
            (13.0, -5.0),
            (20.0, -1.0),
            (20.0, 2.0),
            (12.0, 8.0),
            (0.0, 14.0),
            (-12.0, 10.0),
            (-19.0, 4.0),
        ],
        Ribbon => vec![
            (-29.0, 0.0),
            (-25.0, -5.0),
            (-17.0, -5.0),
            (0.0, -3.0),
            (19.0, -1.0),
            (21.0, 1.0),
            (3.0, 3.0),
            (-18.0, 5.0),
            (-28.0, 4.0),
        ],
        Mullet => vec![
            (-24.0, -1.0),
            (-23.0, -5.0),
            (-10.0, -7.0),
            (4.0, -6.0),
            (22.0, -2.0),
            (22.0, 2.0),
            (5.0, 6.0),
            (-12.0, 7.0),
            (-23.0, 3.0),
        ],
        Long => vec![
            (-30.0, 1.0),
            (-27.0, -2.0),
            (-19.0, -4.0),
            (-7.0, -5.0),
            (10.0, -3.0),
            (23.0, -1.0),
            (23.0, 2.0),
            (6.0, 4.0),
            (-15.0, 4.0),
            (-26.0, 5.0),
            (-30.0, 3.0),
        ],
        Mahi => vec![
            (-24.0, 4.0),
            (-24.0, -3.0),
            (-21.0, -11.0),
            (-16.0, -12.0),
            (-7.0, -10.0),
            (8.0, -5.0),
            (22.0, -1.0),
            (22.0, 2.0),
            (8.0, 5.0),
            (-9.0, 7.0),
            (-20.0, 7.0),
        ],
        Puffer => vec![
            (-23.0, 0.0),
            (-20.0, -6.0),
            (-12.0, -10.0),
            (-3.0, -11.0),
            (7.0, -7.0),
            (14.0, -2.0),
            (16.0, 1.0),
            (12.0, 5.0),
            (3.0, 10.0),
            (-11.0, 10.0),
            (-20.0, 6.0),
        ],
        Catfish => vec![
            (-25.0, 2.0),
            (-24.0, -3.0),
            (-18.0, -6.0),
            (-6.0, -6.0),
            (10.0, -4.0),
            (22.0, -1.0),
            (22.0, 2.0),
            (8.0, 5.0),
            (-8.0, 6.0),
            (-20.0, 6.0),
            (-25.0, 4.0),
        ],
        Snakehead => vec![
            (-25.0, 0.0),
            (-23.0, -4.0),
            (-16.0, -6.0),
            (0.0, -6.0),
            (14.0, -4.0),
            (22.0, -2.0),
            (22.0, 2.0),
            (12.0, 5.0),
            (-4.0, 6.0),
            (-18.0, 5.0),
            (-24.0, 3.0),
        ],
        _ => vec![
            (nose, 0.0),
            (-19.0, -h * 0.55),
            (-11.0, -h),
            (-2.0, -h),
            (9.0, -h * 0.65),
            (tail, -2.0),
            (tail, 2.0),
            (9.0, h * 0.65),
            (-5.0, h),
            (-17.0, h * 0.65),
            (nose, 3.0),
        ],
    };
    t.fill(&q, dark, tint);
    let inner: Vec<(f32, f32)> = q.iter().map(|&(a, b)| (a * 0.97, b * 0.86)).collect();
    t.fill(&inner, body, tint);
    t.fill(
        &[
            (nose + 3.0, 2.0),
            (-8.0, 3.0),
            (8.0, 2.0),
            (tail - 2.0, 1.0),
            (8.0, h * 0.55),
            (-5.0, h * 0.8),
            (-17.0, h * 0.48),
        ],
        belly,
        tint,
    );
    t.fill(
        &[
            (nose + 4.0, -1.0),
            (-11.0, -h * 0.85),
            (-2.0, -h * 0.86),
            (9.0, -h * 0.52),
            (tail - 1.0, -1.0),
            (-3.0, -h * 0.4),
        ],
        back,
        tint,
    );
    if tint.is_some() {
        return;
    }
    // Markings.
    match s.mark {
        Mark::RedBands => {
            t.fill(&[(-19.0, -6.0), (-15.0, -8.0), (-12.0, 7.0), (-16.0, 6.0)], rgb(0xa35151), None);
            t.fill(&[(-5.0, -10.0), (0.0, -10.0), (7.0, 8.0), (2.0, 10.0)], rgb(0xb25b56), None);
            t.fill(&[(13.0, -5.0), (17.0, -3.0), (21.0, 1.0), (17.0, 4.0)], rgb(0xb25b56), None);
        }
        Mark::GoldStripe => {
            t.line(-21.0, 0.0, 22.0, 0.0, rgb(0xc9b85d), None);
            t.line(-20.0, -5.0, -13.0, 4.0, back, None);
        }
        Mark::BellyLines => {
            for i in 0..3 {
                t.line(-11.0, 3.0 + i as f32 * 1.8, 12.0, 2.0 + i as f32, back, None);
            }
        }
        Mark::Bars => {
            for i in 0..6 {
                let a = -9.0 + i as f32 * 4.0;
                t.line(a, -h * 0.55, a - 1.0, h * 0.3, mix(back, body, 0.3), None);
            }
        }
        Mark::Lines => {
            for i in 0..3 {
                t.line(-13.0, -3.0 + i as f32 * 3.0, 10.0, -2.0 + i as f32 * 2.0, rgb(0xb2a568), None);
            }
        }
        Mark::Rainbow => {
            t.fill(
                &[(-17.0, -1.0), (0.0, -2.0), (20.0, -1.0), (20.0, 1.0), (0.0, 1.5), (-17.0, 1.0)],
                rgb(0xd87a8a),
                None,
            );
            for i in 0..9 {
                let a = -12.0 + i as f32 * 4.0;
                t.dot(a, -h * 0.55 + (i % 2) as f32 * 2.0, 1.2, rgb(0x2a2a2a), None);
            }
        }
        Mark::Parr => {
            for i in 0..6 {
                let a = -12.0 + i as f32 * 5.0;
                t.fill(&[(a, -2.5), (a + 2.5, -3.0), (a + 2.5, 2.5), (a, 2.0)], mix(back, rgb(0x6a4a8a), 0.4), None);
            }
        }
        Mark::Char => {
            for row in 0..2 {
                for i in 0..6 {
                    let a = -12.0 + i as f32 * 5.0 + row as f32 * 2.5;
                    let c = if (i + row) % 3 == 0 { rgb(0xe05a4a) } else { mix(belly, WHITE, 0.4) };
                    t.dot(a, -h * 0.45 + row as f32 * h * 0.45, 1.6, c, None);
                }
            }
        }
        Mark::Plain => {}
        m => {
            for row in 0..3 {
                for i in 0..7 {
                    let a = -13.0 + i as f32 * 4.0 + (row % 2) as f32 * 2.0;
                    let b = -h * 0.5 + row as f32 * h * 0.4;
                    if a < 14.0 {
                        let c = match m {
                            Mark::Orange => rgb(0xad6545),
                            Mark::Blue => rgb(0x66bfcc),
                            Mark::Dots if shape == Puffer => belly,
                            _ => back,
                        };
                        let size = if matches!(m, Mark::Mottle | Mark::Cloud | Mark::BigDots) { 2.5 } else { 0.85 };
                        t.dot(a, b, size, c, None);
                    }
                }
            }
        }
    }
    // Pectoral fin, gill, eye, mouth.
    t.fill(&[(-9.0, 1.0), (-2.0, 2.0), (3.0, 7.0), (-5.0, 5.0)], fin, None);
    t.line(-12.0, -h * 0.45, -10.0, 0.0, dark, None);
    t.line(-10.0, 0.0, -12.0, h * 0.55, dark, None);
    let eye = if shape == Long { -23.0 } else { -18.0 };
    t.dot(eye - 1.0, -3.5, 3.0, belly, None);
    t.dot(eye, -3.0, 1.8, INK, None);
    if scale >= 1.5 {
        t.dot(eye, -3.0, 0.7, WHITE, None);
    }
    t.line(nose, 1.0, nose + 6.0, 2.0, dark, None);
    match shape {
        Long => {
            t.line(-28.0, 3.0, -20.0, 3.0, back, None);
            t.dot(-25.0, 2.0, 1.0, CREAM, None);
        }
        Tuna | Shape::Torpedo => {
            for i in 0..4 {
                let a = 15.0 + i as f32 * 2.0;
                t.fill(&[(a, -2.0), (a + 1.0, -4.0), (a + 2.0, -2.0)], fin, None);
            }
        }
        Carp => {
            t.line(nose + 1.0, 2.0, nose - 2.0, 6.0, dark, None);
        }
        Catfish => {
            t.line(nose + 1.0, 1.0, nose - 6.0, 8.0, dark, None);
            t.line(nose + 1.0, 0.0, nose - 7.0, -5.0, dark, None);
            t.line(nose + 3.0, 3.0, nose - 1.0, 8.0, dark, None);
        }
        _ => {}
    }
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
    // Strokes are at least one pixel wide whatever the scale: keep a pixel spare.
    let scale = ((w - 2.0) / (r - l)).min((h - 2.0) / (b - t)).min(max_scale).max(0.05);
    let x = bx.0 + bx.2 / 2.0 - (l + r) / 2.0 * scale;
    let y = bx.1 + bx.3 / 2.0 - (t + b) / 2.0 * scale;
    (x, y, scale)
}

/// A fish's silhouette under water: one colour, no detail.
pub fn shadow(s: &Species, x: f32, y: f32, scale: f32, angle: f32, phase: f32, c: Color) {
    fish(s, x, y, scale, angle, phase, 0.0, Some(c));
}

/// Junk on the line or on the deck.
pub fn junk(id: &str, x: f32, y: f32, scale: f32, angle: f32) {
    let t = Xf::new(x, y, scale, angle);
    match id {
        "junk.can" => {
            t.fill(
                &[
                    (-6.0, -10.0),
                    (6.0, -10.0),
                    (7.0, -2.0),
                    (4.0, 1.0),
                    (7.0, 4.0),
                    (6.0, 10.0),
                    (-6.0, 10.0),
                    (-7.0, 3.0),
                    (-4.0, 0.0),
                    (-7.0, -3.0),
                ],
                rgb(0xc8483a),
                None,
            );
            t.fill(&[(-6.0, -10.0), (6.0, -10.0), (6.0, -8.0), (-6.0, -8.0)], rgb(0xd8d8d0), None);
            t.fill(&[(-3.0, -5.0), (3.0, -5.0), (3.0, 5.0), (-3.0, 5.0)], rgb(0xf0e0c0), None);
        }
        "junk.book" => {
            t.fill(&[(-9.0, -11.0), (9.0, -12.0), (10.0, 11.0), (-8.0, 12.0)], rgb(0x3a5a8a), None);
            t.fill(&[(-7.0, -9.0), (8.0, -10.0), (8.0, 9.0), (-6.0, 10.0)], rgb(0xe8e0c8), None);
            for i in 0..5 {
                t.line(-4.0, -6.0 + i as f32 * 3.0, 5.0, -6.5 + i as f32 * 3.0, rgb(0x8a9ab8), None);
            }
        }
        "junk.bottle" => {
            t.fill(
                &[
                    (-5.0, -2.0),
                    (-2.0, -6.0),
                    (-2.0, -12.0),
                    (2.0, -12.0),
                    (2.0, -6.0),
                    (5.0, -2.0),
                    (5.0, 12.0),
                    (-5.0, 12.0),
                ],
                rgb(0x6ab89a),
                None,
            );
            t.fill(&[(-3.0, 0.0), (3.0, 0.0), (3.0, 8.0), (-3.0, 8.0)], rgb(0xf0e8c8), None);
            t.fill(&[(-2.0, -14.0), (2.0, -14.0), (2.0, -12.0), (-2.0, -12.0)], rgb(0x8a5a3a), None);
            t.line(-3.0, -1.0, -3.0, 10.0, rgb(0xc8f0e0), None);
        }
        _ => {
            t.fill(
                &[(-8.0, -10.0), (0.0, -10.0), (1.0, 2.0), (12.0, 4.0), (12.0, 10.0), (-8.0, 10.0)],
                rgb(0x4a4a3e),
                None,
            );
            t.fill(&[(-8.0, 8.0), (12.0, 8.0), (12.0, 10.0), (-8.0, 10.0)], rgb(0x2a2a22), None);
            t.line(-6.0, -6.0, -1.0, -6.0, rgb(0x6a6a5a), None);
        }
    }
}

fn hook(t: &Xf, a: f32, b: f32) {
    let c = rgb(0x8a929a);
    t.line(a, b, a, b + 4.0, c, None);
    t.line(a - 2.0, b + 4.0, a + 2.0, b + 4.0, c, None);
}

/// A lure, bait or fly, nose to the left, its middle at (x, y).
pub fn lure(l: &LureSpec, x: f32, y: f32, scale: f32, angle: f32, tint: Option<Color>) {
    let t = Xf::new(x, y, scale, angle);
    let (body, back, belly) = (rgb(l.colors.0), rgb(l.colors.1), rgb(l.colors.2));
    let eye = |a: f32, b: f32| {
        if tint.is_none() {
            t.dot(a, b, 2.0, rgb(0xf0d040), None);
            t.dot(a + 0.5, b + 0.5, 1.0, INK, None);
        }
    };
    let bill = |len: f32| {
        if len > 0.0 {
            t.fill(
                &[(-14.0, 1.0), (-14.0 - len, 2.0 + len * 0.5), (-14.0 - len * 0.6, 4.0 + len * 0.4), (-13.0, 3.0)],
                gfx::fade(rgb(0xd8f0f8), 0.85),
                tint,
            );
        }
    };
    let bill_len = match l.bill {
        Bill::None => 0.0,
        Bill::Short => 3.0,
        Bill::Medium => 5.0,
        Bill::Long => 8.0,
    };
    match l.art {
        Art::Minnow | Art::Balsa => {
            let h = if l.art == Art::Balsa { 3.0 } else { 4.0 };
            bill(bill_len);
            t.fill(
                &[
                    (-14.0, 0.0),
                    (-10.0, -h),
                    (6.0, -h),
                    (13.0, -1.0),
                    (16.0, -2.0),
                    (16.0, 2.0),
                    (13.0, 1.0),
                    (6.0, h),
                    (-10.0, h),
                ],
                body,
                tint,
            );
            t.fill(&[(-12.0, -1.0), (-9.0, -h), (6.0, -h), (13.0, -1.0)], back, tint);
            t.fill(&[(-10.0, 2.0), (6.0, 2.0), (6.0, h), (-10.0, h)], belly, tint);
            eye(-10.0, -2.0);
            if tint.is_none() {
                hook(&t, -3.0, h);
                hook(&t, 8.0, h);
            }
        }
        Art::PaddleTail | Art::Worm => {
            if l.art == Art::Worm {
                let mut pts = Vec::new();
                for i in 0..=10 {
                    let a = -14.0 + i as f32 * 3.0;
                    pts.push(t.p(a, (i as f32 * 1.2).sin() * 3.0));
                }
                gfx::ribbon(&pts, 3.0 * scale, 2.0 * scale, tint.unwrap_or(body));
                if tint.is_none() {
                    let (p, q) = (t.p(-6.0, -1.0), t.p(-3.0, -1.0));
                    gfx::stroke(p.0, p.1, q.0, q.1, scale.max(1.0), back);
                    hook(&t, -12.0, 0.0);
                }
            } else {
                t.fill(
                    &[(-14.0, 0.0), (-11.0, -3.0), (8.0, -2.0), (10.0, -1.0), (10.0, 1.0), (8.0, 2.0), (-11.0, 3.0)],
                    body,
                    tint,
                );
                t.fill(&[(10.0, 0.0), (14.0, -5.0), (16.0, -4.0), (16.0, 4.0), (14.0, 5.0)], back, tint);
                t.fill(&[(-12.0, -1.0), (-11.0, -3.0), (8.0, -2.0), (8.0, -1.0)], back, tint);
                eye(-11.0, -2.0);
                if tint.is_none() {
                    t.line(-12.0, -3.0, -12.0, -6.0, rgb(0x8a929a), None);
                }
            }
        }
        Art::Crank => {
            bill(bill_len);
            t.fill(
                &[
                    (-13.0, 0.0),
                    (-11.0, -5.0),
                    (-4.0, -7.0),
                    (5.0, -5.0),
                    (10.0, -1.0),
                    (12.0, 0.0),
                    (10.0, 2.0),
                    (4.0, 6.0),
                    (-4.0, 7.0),
                    (-11.0, 5.0),
                ],
                body,
                tint,
            );
            t.fill(&[(-11.0, -3.0), (-4.0, -7.0), (5.0, -5.0), (10.0, -1.0), (0.0, -3.0)], back, tint);
            t.fill(&[(-8.0, 4.0), (4.0, 4.0), (4.0, 6.0), (-4.0, 7.0)], belly, tint);
            eye(-9.0, -3.0);
            if tint.is_none() {
                hook(&t, -2.0, 7.0);
                hook(&t, 10.0, 2.0);
            }
        }
        Art::Popper | Art::Pencil => {
            let cup = l.art == Art::Popper;
            t.fill(
                &[(-14.0, -3.0), (-10.0, -4.0), (8.0, -3.0), (15.0, 0.0), (8.0, 3.0), (-10.0, 4.0), (-14.0, 3.0)],
                body,
                tint,
            );
            t.fill(&[(-12.0, -2.0), (-10.0, -4.0), (8.0, -3.0), (13.0, -1.0)], back, tint);
            if cup {
                t.fill(&[(-14.0, -3.0), (-12.0, -1.0), (-12.0, 1.0), (-14.0, 3.0)], shade(body, 0.6), tint);
            }
            eye(-9.0, -2.0);
            if tint.is_none() {
                hook(&t, -2.0, 3.0);
                hook(&t, 10.0, 2.0);
            }
        }
        Art::Bobber => {
            t.fill(
                &[(0.0, -12.0), (3.0, -4.0), (4.0, 2.0), (2.0, 7.0), (-2.0, 7.0), (-4.0, 2.0), (-3.0, -4.0)],
                body,
                tint,
            );
            t.fill(&[(-4.0, 2.0), (4.0, 2.0), (2.0, 7.0), (-2.0, 7.0)], back, tint);
            t.line(0.0, -16.0, 0.0, -12.0, belly, tint);
            t.line(0.0, 7.0, 0.0, 11.0, rgb(0x6a6a6a), tint);
        }
        Art::Fly => {
            t.fill(&[(-10.0, -2.0), (-6.0, -3.0), (14.0, -4.0), (16.0, 0.0), (14.0, 3.0), (-6.0, 2.0)], body, tint);
            t.fill(&[(-6.0, -3.0), (14.0, -4.0), (12.0, -1.0), (-4.0, -1.0)], back, tint);
            t.dot(-10.0, -2.0, 3.0, rgb(0xc0c4c8), tint);
            if tint.is_none() {
                t.dot(-9.0, -1.5, 1.2, INK, None);
                hook(&t, -8.0, 2.0);
            }
        }
        Art::Spinner => {
            t.line(-16.0, 0.0, 14.0, 0.0, rgb(0x9aa2aa), tint);
            t.fill(&[(-12.0, -1.0), (-6.0, -7.0), (-2.0, -6.0), (-4.0, 0.0)], rgb(0xe8e4d0), tint);
            t.fill(&[(-1.0, -2.0), (6.0, -2.0), (7.0, 2.0), (-1.0, 2.0)], back, tint);
            t.fill(&[(7.0, -1.0), (12.0, -3.0), (13.0, 3.0), (7.0, 1.0)], body, tint);
            if tint.is_none() {
                hook(&t, 13.0, 1.0);
            }
        }
        Art::Spoon => {
            t.fill(
                &[(-12.0, 0.0), (-8.0, -4.0), (4.0, -5.0), (12.0, -2.0), (12.0, 2.0), (4.0, 5.0), (-8.0, 4.0)],
                body,
                tint,
            );
            t.fill(&[(-8.0, -1.0), (4.0, -3.0), (10.0, -1.0), (4.0, 0.0)], mix(body, WHITE, 0.45), tint);
            t.fill(&[(-4.0, 2.0), (6.0, 1.0), (6.0, 4.0), (-4.0, 4.0)], back, tint);
            if tint.is_none() {
                hook(&t, 12.0, 1.0);
            }
        }
        Art::Vib => {
            t.fill(
                &[
                    (-12.0, -2.0),
                    (-8.0, -7.0),
                    (2.0, -8.0),
                    (10.0, -3.0),
                    (12.0, 0.0),
                    (8.0, 5.0),
                    (-4.0, 6.0),
                    (-10.0, 3.0),
                ],
                body,
                tint,
            );
            t.fill(&[(-8.0, -7.0), (2.0, -8.0), (10.0, -3.0), (0.0, -4.0)], back, tint);
            eye(-8.0, -3.0);
            if tint.is_none() {
                hook(&t, -2.0, 6.0);
                hook(&t, 8.0, 4.0);
            }
        }
        Art::Frog => {
            t.fill(
                &[
                    (-10.0, 0.0),
                    (-8.0, -5.0),
                    (0.0, -6.0),
                    (8.0, -4.0),
                    (10.0, 0.0),
                    (8.0, 4.0),
                    (0.0, 5.0),
                    (-8.0, 4.0),
                ],
                body,
                tint,
            );
            t.fill(&[(-8.0, -5.0), (0.0, -6.0), (8.0, -4.0), (2.0, -2.0)], back, tint);
            t.fill(&[(8.0, -2.0), (16.0, -6.0), (17.0, -4.0), (10.0, 0.0)], body, tint);
            t.fill(&[(8.0, 2.0), (16.0, 6.0), (17.0, 4.0), (10.0, 0.0)], body, tint);
            t.fill(&[(-6.0, 2.0), (6.0, 2.0), (6.0, 4.0), (-6.0, 4.0)], belly, tint);
            eye(-6.0, -5.0);
        }
        Art::Corn => {
            for (i, &(a, b)) in [(-4.0, -3.0), (2.0, -3.0), (-1.0, 2.0)].iter().enumerate() {
                t.fill(
                    &[(a - 3.0, b), (a, b - 3.0), (a + 3.0, b), (a, b + 3.0)],
                    if i == 1 { back } else { body },
                    tint,
                );
                t.dot(a - 1.0, b - 1.0, 1.0, belly, tint);
            }
            if tint.is_none() {
                hook(&t, -1.0, 4.0);
            }
        }
    }
}

// ---- Tackle models ----------------------------------------------------------------

/// A rod lying across the card, butt at (x, y), `w` pixels long.
pub fn rod(r: &RodSpec, x: f32, y: f32, w: f32, slope: f32) {
    let blank = rgb(r.blank);
    let len = w;
    let at = |u: f32| (x + u * len, y - u * len * slope);
    // Grip and reel seat.
    let grip_end = match r.style {
        Style::Fly => 0.2,
        Style::Float => 0.14,
        Style::Lure => 0.24,
    };
    let grip_c = if r.cork { rgb(0xd8ac70) } else { rgb(0x343c42) };
    let seg = |u0: f32, u1: f32, th: f32, c: Color| {
        let (a, b) = (at(u0), at(u1));
        gfx::stroke(a.0, a.1, b.0, b.1, th, c);
    };
    seg(0.0, grip_end, 6.0, INK);
    seg(0.005, grip_end - 0.005, 4.0, grip_c);
    if r.cork {
        for k in 1..6 {
            let p = at(grip_end * k as f32 / 6.0);
            gfx::px(p.0, p.1 - 1.0, rgb(0xb08850));
            gfx::px(p.0 + 1.0, p.1 + 1.0, rgb(0xb08850));
        }
    } else {
        let p = at(grip_end * 0.4);
        gfx::rect(p.0 - 1.0, p.1 - 2.0, 3.0, 4.0, rgb(0x4a525a));
    }
    // Butt cap and the reel seat.
    let b0 = at(0.0);
    gfx::rect(b0.0 - 2.0, b0.1 - 3.0, 3.0, 6.0, rgb(0x2a2e34));
    let seat = match r.style {
        Style::Fly => (0.06, 0.12),
        _ => (grip_end * 0.55, grip_end * 0.8),
    };
    seg(seat.0, seat.1, 5.0, rgb(0x7a8288));
    seg(seat.0 + 0.01, seat.1 - 0.01, 3.0, rgb(0xb8c0c8));
    // The blank, tapering, with a lit edge.
    let n = 12;
    for k in 0..n {
        let u0 = grip_end + (1.0 - grip_end) * k as f32 / n as f32;
        let u1 = grip_end + (1.0 - grip_end) * (k + 1) as f32 / n as f32;
        let th = (3.2 - 2.4 * k as f32 / n as f32).max(1.0);
        seg(u0, u1, th, blank);
    }
    let (a, b) = (at(grip_end), at(0.75));
    gfx::line(a.0, a.1 - 1.0, b.0, b.1 - 1.0, shade(blank, 1.5));
    // Winding check, ferrules on telescopic float rods, guides.
    let p = at(grip_end);
    gfx::rect(p.0 - 1.0, p.1 - 2.0, 2.0, 4.0, rgb(0xc8a050));
    if r.style == Style::Float {
        for k in 1..5 {
            let p = at(grip_end + (1.0 - grip_end) * k as f32 / 5.0);
            gfx::rect(p.0, p.1 - 1.0, 1.0, 3.0, rgb(0xc8a050));
        }
    }
    let guides = if r.style == Style::Float { 4 } else { 6 };
    for k in 0..guides {
        let u = grip_end + 0.08 + (1.0 - grip_end - 0.1) * (k as f32 / (guides - 1) as f32).powf(0.85);
        let p = at(u);
        let s = (3.0 - k as f32 * 0.4).max(1.0).round();
        let down = r.mount != crate::gear::Mount::Bait;
        let gy = if down { p.1 + 1.0 } else { p.1 - s - 1.0 };
        gfx::rect(p.0, gy, 1.0, s, rgb(0x9aa2aa));
        gfx::px(p.0, if down { gy + s - 1.0 } else { gy }, rgb(0xd8e0e8));
    }
    let tip = at(1.0);
    gfx::px(tip.0, tip.1, rgb(0xf0f0f0));
    if r.style == Style::Fly {
        // The fighting butt.
        gfx::rect(b0.0 - 6.0, b0.1 - 2.0, 5.0, 4.0, rgb(0xd8ac70));
    }
}

/// A reel seen from the side, its middle at (x, y), `k` pixels per unit.
pub fn reel(r: &ReelSpec, x: f32, y: f32, k: f32) {
    let accent = rgb(r.accent);
    let metal = rgb(0xb8c0c8);
    let dark = rgb(0x2a2e34);
    let (x, y) = (x.round(), y.round());
    match r.kind {
        ReelKind::Spin => {
            // Foot, stem, body, rotor, spool, bail and handle.
            gfx::rect(x - 6.0 * k, y - 15.0 * k, 12.0 * k, 2.0 * k, dark);
            gfx::rect(x - 1.5 * k, y - 13.0 * k, 3.0 * k, 7.0 * k, dark);
            gfx::ellipse(x, y + 2.0 * k, 9.0 * k, 8.0 * k, dark);
            gfx::ellipse(x - k, y + k, 8.0 * k, 7.0 * k, accent);
            gfx::ellipse(x - 3.0 * k, y - k, 3.0 * k, 3.0 * k, shade(accent, 1.35));
            gfx::rect(x - 18.0 * k, y - 3.0 * k, 10.0 * k, 10.0 * k, metal);
            gfx::rect(x - 17.0 * k, y - 2.0 * k, 7.0 * k, 8.0 * k, rgb(0xf3dfad));
            for i in 0..4 {
                gfx::rect(x - 17.0 * k, y - 2.0 * k + i as f32 * 2.0 * k, 7.0 * k, k.max(1.0), rgb(0xd8c08a));
            }
            gfx::rect(x - 22.0 * k, y - 4.0 * k, 4.0 * k, 12.0 * k, shade(metal, 0.8));
            gfx::stroke(x - 21.0 * k, y - 5.0 * k, x - 8.0 * k, y - 9.0 * k, k.max(1.0), rgb(0xe8eef4));
            gfx::stroke(x + 6.0 * k, y + 2.0 * k, x + 13.0 * k, y + 9.0 * k, 2.0 * k, dark);
            gfx::ellipse(x + 14.0 * k, y + 10.0 * k, 2.5 * k, 2.0 * k, accent);
        }
        ReelKind::Bait => {
            gfx::rect(x - 8.0 * k, y - 11.0 * k, 16.0 * k, 2.0 * k, dark);
            gfx::ellipse(x, y, 13.0 * k, 8.0 * k, dark);
            gfx::ellipse(x, y - k, 12.0 * k, 7.0 * k, accent);
            gfx::ellipse(x + 3.0 * k, y - k, 6.0 * k, 5.0 * k, shade(accent, 0.75));
            gfx::ellipse(x + 3.0 * k, y - k, 2.0 * k, 2.0 * k, metal);
            gfx::rect(x - 9.0 * k, y - 4.0 * k, 9.0 * k, k.max(1.0), shade(accent, 1.4));
            // The star drag and paddles.
            for i in 0..5 {
                let a = i as f32 / 5.0 * std::f32::consts::TAU;
                gfx::rect(x + 3.0 * k + a.cos() * 3.5 * k, y - k + a.sin() * 3.5 * k, k.max(1.0), k.max(1.0), metal);
            }
            gfx::stroke(x - 5.0 * k, y + 6.0 * k, x + 13.0 * k, y + 6.0 * k, 2.0 * k, dark);
            gfx::ellipse(x - 6.0 * k, y + 6.0 * k, 3.0 * k, 2.0 * k, rgb(0x343c42));
            gfx::ellipse(x + 14.0 * k, y + 6.0 * k, 3.0 * k, 2.0 * k, rgb(0x343c42));
        }
        ReelKind::Round => {
            gfx::rect(x - 8.0 * k, y - 13.0 * k, 16.0 * k, 2.0 * k, dark);
            gfx::circle(x, y, 10.0 * k, dark);
            gfx::circle(x, y, 9.0 * k, accent);
            gfx::circle(x, y, 6.0 * k, shade(accent, 0.8));
            gfx::circle(x, y, 2.0 * k, metal);
            for i in 0..6 {
                let a = i as f32 / 6.0 * std::f32::consts::TAU + 0.3;
                gfx::rect(x + a.cos() * 7.5 * k, y + a.sin() * 7.5 * k, k.max(1.0), k.max(1.0), shade(accent, 1.4));
            }
            gfx::ellipse(x - 3.0 * k, y - 5.0 * k, 3.0 * k, 1.5 * k, shade(accent, 1.35));
            gfx::stroke(x, y, x + 14.0 * k, y + 4.0 * k, 2.0 * k, dark);
            gfx::ellipse(x + 15.0 * k, y + 4.0 * k, 3.0 * k, 2.0 * k, rgb(0xd8ac70));
        }
        ReelKind::Fly => {
            gfx::rect(x - 6.0 * k, y - 14.0 * k, 12.0 * k, 2.0 * k, dark);
            gfx::circle(x, y, 11.0 * k, dark);
            gfx::circle(x, y, 10.0 * k, accent);
            gfx::circle(x, y, 7.0 * k, rgb(0xf3dfad));
            gfx::circle(x, y, 5.0 * k, shade(accent, 0.85));
            for i in 0..5 {
                let a = i as f32 / 5.0 * std::f32::consts::TAU;
                gfx::circle(x + a.cos() * 3.0 * k, y + a.sin() * 3.0 * k, 1.2 * k, dark);
            }
            gfx::circle(x, y, 1.0 * k, metal);
            gfx::ellipse(x + 6.0 * k, y + 6.0 * k, 1.5 * k, 2.5 * k, rgb(0x343c42));
        }
    }
}

/// A spool of line with its label, middle at (x, y).
pub fn spool(l: &LineSpec, x: f32, y: f32, k: f32) {
    let c = rgb(l.color);
    let (x, y) = (x.round(), y.round());
    gfx::rect(x - 12.0 * k, y - 12.0 * k, 3.0 * k, 24.0 * k, rgb(0x3a3e44));
    gfx::rect(x + 9.0 * k, y - 12.0 * k, 3.0 * k, 24.0 * k, rgb(0x3a3e44));
    gfx::rect(x - 9.0 * k, y - 9.0 * k, 18.0 * k, 18.0 * k, c);
    for i in 0..9 {
        gfx::rect(x - 9.0 * k, y - 9.0 * k + i as f32 * 2.0 * k, 18.0 * k, k.max(1.0), shade(c, 0.82));
    }
    gfx::rect(x - 9.0 * k, y - 9.0 * k, 4.0 * k, 18.0 * k, shade(c, 1.2));
    gfx::rect(x - 6.0 * k, y - 3.0 * k, 12.0 * k, 6.0 * k, rgb(0xf4f0e8));
    gfx::rect(x - 5.0 * k, y - 2.0 * k, 10.0 * k, 4.0 * k, shade(c, 0.7));
    // A loose end of line.
    gfx::line(x + 9.0 * k, y + 6.0 * k, x + 16.0 * k, y + 11.0 * k, c);
}

/// Hand-crafted pixel-art title logo "Fishon" for the title screen, drawn at
/// 2×2 canvas pixels per art pixel with stepped sunlit-gold bands, hard pixel
/// dithering, a crisp 2 px ink outline and a deep drop shadow.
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
    const PX: f32 = 2.0;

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

    // Collect horizontal filled spans of a glyph row to keep vertex counts low.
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

    let letter_y = |idx: usize| -> f32 { origin_y + ((time * 2.2 - idx as f32 * 0.55).sin() * 1.5).round() };

    // Pass 1: 3D drop shadow and crisp 2 px ink outline.
    for (idx, &(glyph, col_off)) in GLYPHS.iter().enumerate() {
        let gx = origin_x + col_off * PX;
        let gy = letter_y(idx);
        for (r, line) in glyph.iter().enumerate() {
            let py = gy + r as f32 * PX;
            for (a, b) in spans(line.as_bytes()) {
                let px = gx + a as f32 * PX;
                let pw = (b - a) as f32 * PX;
                gfx::rect(px + 3.0, py + 5.0, pw + 1.0, PX + 1.0, deep);
                gfx::rect(px + 2.0, py + 3.0, pw + 1.0, PX + 1.0, INK);
                gfx::rect(px - 2.0, py, pw + 4.0, PX, INK);
                gfx::rect(px, py - 2.0, pw, PX + 4.0, INK);
                gfx::rect(px - 1.0, py - 1.0, pw + 2.0, PX + 2.0, INK);
            }
        }
    }

    // Pass 2: stepped sunlit-gold fill with hard ordered dithering + bevel edges.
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
                // Hard pixel dithering on band transitions.
                let dither = match r {
                    7 => Some(cream),
                    14 => Some(gold),
                    19 => Some(amber),
                    _ => None,
                };
                if let Some(dc) = dither {
                    for x in a..b {
                        if (x + r) % 2 == 0 {
                            gfx::rect(gx + x as f32 * PX, py, PX, PX, dc);
                        }
                    }
                }
                // 1 px bright top rim and dark bottom rim along exposed horizontal edges.
                for x in a..b {
                    let cx_px = gx + x as f32 * PX;
                    if above.is_none_or(|row| row[x] == b' ') {
                        gfx::rect(cx_px, py, PX, 1.0, WHITE);
                    }
                    if below.is_none_or(|row| row[x] == b' ') {
                        gfx::rect(cx_px, py + PX - 1.0, PX, 1.0, rim_dark);
                    }
                }
            }
        }
    }

    // Pass 3: subtle pixel sparkles on the corners of the sign.
    let sparkles = [(origin_x + 12.0, origin_y + 2.0, 0.0f32), (origin_x + 214.0, origin_y + 18.0, 1.9)];
    for (sx, sy, phase) in sparkles {
        let pulse = ((time * 2.4 + phase).sin()).max(0.0);
        if pulse > 0.7 {
            let arm = if pulse > 0.9 { 3.0 } else { 2.0 };
            gfx::rect(sx - arm, sy, arm * 2.0 + 1.0, 1.0, WHITE);
            gfx::rect(sx, sy - arm, 1.0, arm * 2.0 + 1.0, WHITE);
        }
    }
}

/// Draws a compact 28×12 pixel-art brand emblem (pure graphics, no text) at `(x, y)`.
pub fn brand_logo(brand: Brand, x: f32, y: f32) {
    let (x, y) = (x.round(), y.round());
    let (w, h) = (28.0, 12.0);
    // Crisp 1 px ink frame around every emblem so it reads cleanly on parchment.
    let badge = |bg: Color, trim: Color| {
        gfx::rect(x, y, w, h, INK);
        gfx::rect(x + 1.0, y + 1.0, w - 2.0, h - 2.0, trim);
        gfx::rect(x + 2.0, y + 2.0, w - 4.0, h - 4.0, bg);
    };
    match brand {
        Brand::Shimano => {
            // Signature Shimano deep ocean blue badge with swept silver speed-wings.
            badge(rgb(0x005bac), rgb(0x7cc4f8));
            gfx::quad([(x + 5.0, y + 7.0), (x + 17.0, y + 3.0), (x + 23.0, y + 3.0), (x + 11.0, y + 7.0)], WHITE);
            gfx::quad(
                [(x + 9.0, y + 9.0), (x + 18.0, y + 6.0), (x + 23.0, y + 6.0), (x + 14.0, y + 9.0)],
                rgb(0xa8e0ff),
            );
        }
        Brand::Daiwa => {
            // Signature Daiwa carbon-black badge with bold crimson D-Vec vector chevron.
            badge(rgb(0x161a20), rgb(0xd8242c));
            let red = rgb(0xe4242c);
            gfx::quad([(x + 5.0, y + 3.0), (x + 17.0, y + 3.0), (x + 23.0, y + 6.0), (x + 16.0, y + 6.0)], red);
            gfx::quad([(x + 16.0, y + 6.0), (x + 23.0, y + 6.0), (x + 15.0, y + 9.0), (x + 5.0, y + 9.0)], red);
            gfx::rect(x + 6.0, y + 5.0, 9.0, 2.0, rgb(0x161a20));
            gfx::rect(x + 5.0, y + 3.0, 3.0, 6.0, WHITE);
        }
        Brand::AbuGarcia => {
            // Swedish royal gold crown on deep crimson shield.
            badge(rgb(0xa81822), rgb(0xf5c842));
            let gold = rgb(0xf8cc40);
            gfx::rect(x + 7.0, y + 7.0, 14.0, 2.0, gold);
            gfx::tri((x + 7.0, y + 7.0), (x + 9.0, y + 3.0), (x + 11.0, y + 7.0), gold);
            gfx::tri((x + 11.0, y + 7.0), (x + 14.0, y + 2.0), (x + 17.0, y + 7.0), gold);
            gfx::tri((x + 17.0, y + 7.0), (x + 19.0, y + 3.0), (x + 21.0, y + 7.0), gold);
            gfx::px(x + 14.0, y + 8.0, rgb(0xe83030));
        }
        Brand::Megabass => {
            // Sharp dark-stealth twin silver blades with crimson core diamond.
            badge(rgb(0x14161a), rgb(0xc82028));
            gfx::tri((x + 4.0, y + 3.0), (x + 13.0, y + 6.0), (x + 7.0, y + 9.0), WHITE);
            gfx::tri((x + 24.0, y + 3.0), (x + 15.0, y + 6.0), (x + 21.0, y + 9.0), WHITE);
            gfx::quad(
                [(x + 14.0, y + 3.0), (x + 17.0, y + 6.0), (x + 14.0, y + 9.0), (x + 11.0, y + 6.0)],
                rgb(0xe82830),
            );
        }
        Brand::Rapala => {
            // Classic Finnish white-and-red emblem with leaping cobalt water wave.
            badge(WHITE, rgb(0xd42228));
            let blue = rgb(0x1a4c94);
            gfx::quad([(x + 4.0, y + 8.0), (x + 11.0, y + 3.0), (x + 16.0, y + 6.0), (x + 11.0, y + 9.0)], blue);
            gfx::quad([(x + 13.0, y + 8.0), (x + 19.0, y + 3.0), (x + 24.0, y + 6.0), (x + 19.0, y + 9.0)], blue);
        }
        Brand::Jackall => {
            // High-contrast carbon-black and vivid yellow leaping silhouette.
            badge(rgb(0x181818), rgb(0xf8cf20));
            let yel = rgb(0xf8d024);
            gfx::tri((x + 5.0, y + 8.0), (x + 10.0, y + 3.0), (x + 13.0, y + 8.0), yel);
            gfx::tri((x + 12.0, y + 4.0), (x + 23.0, y + 6.0), (x + 12.0, y + 9.0), yel);
            gfx::px(x + 19.0, y + 6.0, rgb(0x181818));
        }
        Brand::Gamakatsu => {
            // Japanese vermilion ring with a gleaming barbed hook inside.
            badge(rgb(0xf8f4ec), rgb(0xd42222));
            gfx::circle(x + 14.0, y + 6.0, 4.0, rgb(0xd42222));
            gfx::circle(x + 14.0, y + 6.0, 2.5, rgb(0xf8f4ec));
            gfx::line(x + 15.0, y + 3.0, x + 15.0, y + 8.0, INK);
            gfx::line(x + 15.0, y + 8.0, x + 12.0, y + 8.0, INK);
            gfx::px(x + 12.0, y + 6.0, INK);
        }
        Brand::Sage => {
            // Forest green & gold fly-feather emblem.
            badge(rgb(0x1e4e34), rgb(0xd8b254));
            let gold = rgb(0xf0cc6c);
            gfx::quad([(x + 5.0, y + 8.0), (x + 14.0, y + 3.0), (x + 23.0, y + 5.0), (x + 14.0, y + 9.0)], gold);
            gfx::line(x + 6.0, y + 8.0, x + 21.0, y + 5.0, rgb(0x1e4e34));
        }
        Brand::Orvis => {
            // Heritage olive-green crest with golden leaping trout silhouette.
            badge(rgb(0x2d4a28), rgb(0xe6c878));
            let gold = rgb(0xf2d478);
            gfx::ellipse(x + 14.0, y + 6.0, 6.0, 2.5, gold);
            gfx::tri((x + 19.0, y + 6.0), (x + 23.0, y + 3.0), (x + 23.0, y + 9.0), gold);
            gfx::px(x + 10.0, y + 5.0, rgb(0x2d4a28));
        }
        Brand::Abel => {
            // Anodised black & gold ported fly-reel spool emblem.
            badge(rgb(0x18181c), rgb(0xd8a83c));
            gfx::circle(x + 14.0, y + 6.0, 4.0, rgb(0xf0c450));
            gfx::circle(x + 14.0, y + 6.0, 1.5, rgb(0x18181c));
            for (dx, dy) in [(-2.0, -1.0), (2.0, -1.0), (0.0, 2.0)] {
                gfx::px(x + 14.0 + dx, y + 6.0 + dy, rgb(0x18181c));
            }
        }
        Brand::Yamaga => {
            // Deep indigo sea-and-peak twin chevron.
            badge(rgb(0x16365c), rgb(0x9ac4e8));
            gfx::tri((x + 4.0, y + 9.0), (x + 11.0, y + 3.0), (x + 18.0, y + 9.0), WHITE);
            gfx::tri((x + 12.0, y + 9.0), (x + 19.0, y + 4.0), (x + 24.0, y + 9.0), rgb(0x7ac4f0));
            gfx::rect(x + 4.0, y + 8.0, 20.0, 1.0, rgb(0x16365c));
        }
        Brand::Varivas => {
            // Electric blue badge with sharp white sweeping V-wing.
            badge(rgb(0x0c62bc), rgb(0x88d0ff));
            gfx::quad([(x + 5.0, y + 3.0), (x + 9.0, y + 3.0), (x + 14.0, y + 9.0), (x + 11.0, y + 9.0)], WHITE);
            gfx::quad([(x + 19.0, y + 3.0), (x + 23.0, y + 3.0), (x + 16.0, y + 9.0), (x + 13.0, y + 9.0)], WHITE);
        }
        Brand::Seaguar => {
            // Pearl-white & navy badge with twin crimson fluorocarbon prisms.
            badge(rgb(0xf2f6fa), rgb(0x1e4484));
            let red = rgb(0xdc222e);
            gfx::quad([(x + 6.0, y + 6.0), (x + 11.0, y + 3.0), (x + 15.0, y + 6.0), (x + 11.0, y + 9.0)], red);
            gfx::quad([(x + 14.0, y + 6.0), (x + 19.0, y + 3.0), (x + 23.0, y + 6.0), (x + 19.0, y + 9.0)], red);
        }
        Brand::Ygk => {
            // Braided crimson-and-silver diagonal weave on black.
            badge(rgb(0x1a1a1e), rgb(0xe02828));
            for i in 0..3 {
                let bx = x + 5.0 + i as f32 * 6.0;
                gfx::quad(
                    [(bx, y + 9.0), (bx + 3.0, y + 3.0), (bx + 5.0, y + 3.0), (bx + 2.0, y + 9.0)],
                    rgb(0xe82c2c),
                );
                gfx::quad([(bx + 2.0, y + 3.0), (bx + 4.0, y + 3.0), (bx + 7.0, y + 9.0), (bx + 5.0, y + 9.0)], WHITE);
            }
        }
        Brand::Sunline => {
            // Rising vermilion sun with radiating beams on warm white.
            badge(rgb(0xfff6ea), rgb(0xe8541e));
            let sun = rgb(0xf05820);
            gfx::circle(x + 14.0, y + 8.0, 3.5, sun);
            gfx::rect(x + 4.0, y + 8.0, 20.0, 1.0, rgb(0x1c4a8a));
            for (dx, dy) in [(-6.0, -2.0), (-4.0, -4.0), (0.0, -5.0), (4.0, -4.0), (6.0, -2.0)] {
                gfx::px(x + 14.0 + dx, y + 8.0 + dy, sun);
            }
        }
        Brand::Keitech => {
            // Vivid green swimbait silhouette on deep charcoal.
            badge(rgb(0x182018), rgb(0x46b848));
            let grn = rgb(0x58d850);
            gfx::ellipse(x + 12.0, y + 6.0, 6.0, 2.0, grn);
            gfx::rect(x + 18.0, y + 5.0, 3.0, 2.0, grn);
            gfx::rect(x + 21.0, y + 4.0, 2.0, 4.0, rgb(0xb8f890));
        }
        Brand::Heddon => {
            // Vintage cream & crimson topwater torpedo with ripples.
            badge(rgb(0xf6ecd2), rgb(0xb82424));
            gfx::ellipse(x + 14.0, y + 5.0, 7.0, 2.0, rgb(0xd02828));
            gfx::rect(x + 8.0, y + 4.0, 4.0, 2.0, WHITE);
            gfx::rect(x + 6.0, y + 8.0, 16.0, 1.0, rgb(0x3a6aa0));
        }
        Brand::Umpqua => {
            // Warm amber & deep teal fly-wing chevron.
            badge(rgb(0xd46822), rgb(0x1e4c58));
            gfx::tri((x + 5.0, y + 8.0), (x + 13.0, y + 3.0), (x + 15.0, y + 8.0), rgb(0x183c48));
            gfx::tri((x + 13.0, y + 8.0), (x + 20.0, y + 3.0), (x + 23.0, y + 8.0), rgb(0xf8e8c8));
        }
        Brand::Osp => {
            // Stealth black with three forward-leaning vivid orange wedges.
            badge(rgb(0x18181c), rgb(0xf57c1c));
            let org = rgb(0xf88020);
            for i in 0..3 {
                let bx = x + 5.0 + i as f32 * 6.0;
                gfx::tri((bx, y + 9.0), (bx + 4.0, y + 3.0), (bx + 5.0, y + 9.0), org);
            }
        }
        Brand::Berkley => {
            // Deep crimson badge with golden twin flame arcs.
            badge(rgb(0xb41a22), rgb(0xf6c838));
            let gold = rgb(0xf8cc38);
            gfx::quad([(x + 6.0, y + 8.0), (x + 12.0, y + 3.0), (x + 16.0, y + 3.0), (x + 10.0, y + 8.0)], gold);
            gfx::quad([(x + 13.0, y + 8.0), (x + 19.0, y + 3.0), (x + 22.0, y + 4.0), (x + 17.0, y + 8.0)], WHITE);
        }
        Brand::Smith => {
            // Royal blue Japanese crest with silver diamond & ruby core.
            badge(rgb(0x1c4a9c), rgb(0xd8e4f4));
            gfx::quad([(x + 14.0, y + 2.0), (x + 22.0, y + 6.0), (x + 14.0, y + 10.0), (x + 6.0, y + 6.0)], WHITE);
            gfx::quad(
                [(x + 14.0, y + 4.0), (x + 18.0, y + 6.0), (x + 14.0, y + 8.0), (x + 10.0, y + 6.0)],
                rgb(0xdc2828),
            );
        }
        Brand::Marukyu => {
            // Iconic red circle with crisp white inner ring.
            badge(WHITE, rgb(0xd82020));
            gfx::circle(x + 14.0, y + 6.0, 4.0, rgb(0xd82020));
            gfx::circle(x + 14.0, y + 6.0, 2.5, WHITE);
            gfx::circle(x + 14.0, y + 6.0, 1.3, rgb(0xd82020));
        }
        Brand::Duo => {
            // Deep marine blue badge with interlocking silver and cyan rings.
            badge(rgb(0x143458), rgb(0x7ac0e8));
            gfx::ring(x + 11.0, y + 6.0, 3.0, 3.0, WHITE);
            gfx::ring(x + 17.0, y + 6.0, 3.0, 3.0, rgb(0x62d0f8));
        }
        Brand::Yamamoto => {
            // Black & gold badge with a waving stick-bait silhouette.
            badge(rgb(0x181612), rgb(0xe8b824));
            let gold = rgb(0xf0c430);
            gfx::line(x + 5.0, y + 7.0, x + 10.0, y + 4.0, gold);
            gfx::line(x + 10.0, y + 4.0, x + 16.0, y + 8.0, gold);
            gfx::line(x + 16.0, y + 8.0, x + 22.0, y + 4.0, gold);
            gfx::line(x + 5.0, y + 8.0, x + 10.0, y + 5.0, gold);
            gfx::line(x + 10.0, y + 5.0, x + 16.0, y + 9.0, gold);
            gfx::line(x + 16.0, y + 9.0, x + 22.0, y + 5.0, gold);
        }
        Brand::Mepps => {
            // French tricolour vertical stripes with a gleaming gold spinner blade.
            gfx::rect(x, y, w, h, INK);
            gfx::rect(x + 1.0, y + 1.0, 8.0, h - 2.0, rgb(0x1a4898));
            gfx::rect(x + 9.0, y + 1.0, 10.0, h - 2.0, WHITE);
            gfx::rect(x + 19.0, y + 1.0, 8.0, h - 2.0, rgb(0xd8242c));
            gfx::ellipse(x + 14.0, y + 6.0, 5.0, 2.5, rgb(0xf8c830));
            gfx::px(x + 13.0, y + 5.0, WHITE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_fish_fits_every_frame_it_is_drawn_in() {
        // The book's card, the book page's illustration and the catch card, as app.rs lays them out.
        let boxes =
            [(0.0, 0.0, 56.0, 40.0, 2.0, 0.0), (0.0, 0.0, 176.0, 90.0, 6.0, 1.5), (0.0, 0.0, 216.0, 70.0, 6.0, 4.0)];
        for s in crate::fish::SPECIES {
            for &(x, y, w, h, margin, flex) in &boxes {
                let (fx, fy, k) = fit_fish(s, (x, y, w, h), margin, flex, 4.0);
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
                assert!(k > 0.4, "{} is drawn tiny in {w}x{h}: {k}", s.id);
            }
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
