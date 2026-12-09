//! The three fishing spots, drawn in code in the H106 game's pixel style:
//! the bay seen over a boat's bow, a reed wetland from a wooden jetty, and a
//! mountain stream from a boulder under a waterfall. Each is the H106 sky
//! bands, far land, banded water with perspective wave marks, props on the
//! water, and a foreground, all under the hour's light (`sky`).

use crate::gfx::{self, mix, rgb, shade, Align};
use crate::proj::Camera;
use crate::rope::V3;
use crate::sky::{self, Light};
use raylib_sys::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Spot {
    Sea,
    Wetland,
    Stream,
}

pub const SPOTS: [Spot; 3] = [Spot::Sea, Spot::Wetland, Spot::Stream];

/// Rock, weed and lily cover a fish can dive into: (x, z, radius).
const SEA_REEFS: [(f32, f32, f32); 3] = [(-3.0, 9.0, 1.7), (3.5, 14.0, 2.2), (-6.0, 19.0, 2.5)];
const WEED_BEDS: [(f32, f32, f32); 4] = [(-4.5, 6.0, 2.2), (3.5, 9.0, 2.0), (-1.5, 14.0, 2.6), (5.0, 18.0, 3.0)];
const STREAM_ROCKS: [(f32, f32, f32); 7] = [
    (-3.5, 6.0, 0.7),
    (3.0, 9.0, 0.9),
    (-5.0, 13.0, 0.8),
    (1.2, 16.0, 1.1),
    (4.5, 21.0, 0.9),
    (-2.0, 25.0, 1.2),
    (2.5, 30.0, 1.0),
];

impl Spot {
    pub fn index(self) -> u8 {
        self as u8
    }

    pub fn from_index(i: u8) -> Spot {
        SPOTS[(i as usize).min(2)]
    }

    pub fn name(self) -> &'static str {
        match self {
            Spot::Sea => crate::text::tr("海湾", "The Bay"),
            Spot::Wetland => crate::text::tr("芦苇湿地", "Reed Wetland"),
            Spot::Stream => crate::text::tr("山间溪流", "Mountain Stream"),
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Spot::Sea => crate::text::tr(
                "船头外是礁石和深蓝的海。石斑守礁，鲹鱼在远处巡游。",
                "Reefs and deep blue water off the bow. Groupers guard the rocks; trevally cruise further out.",
            ),
            Spot::Wetland => crate::text::tr(
                "荷叶下面的静水里藏着鲫鱼、鲤鱼，还有伏击的黑鱼。",
                "Still water under the lilies hides crucians, carp and ambushing snakeheads.",
            ),
            Spot::Stream => crate::text::tr(
                "瀑布下冷而急的溪水，鳟鱼守在石头后的缓流里。",
                "Cold, quick water under the falls. Trout hold in the slack behind the stones.",
            ),
        }
    }

    /// Cover a fish can dive into: (x, z, radius).
    pub fn cover(self) -> &'static [(f32, f32, f32)] {
        match self {
            Spot::Sea => &SEA_REEFS,
            Spot::Wetland => &WEED_BEDS,
            Spot::Stream => &STREAM_ROCKS,
        }
    }

    /// The cover nearest `p` and how far it is, horizontally.
    pub fn nearest_cover(self, p: V3) -> ((f32, f32, f32), f32) {
        let mut best = (self.cover()[0], f32::MAX);
        for &c in self.cover() {
            let d = (p.x - c.0).hypot(p.z - c.1);
            if d < best.1 {
                best = (c, d);
            }
        }
        best
    }

    /// Whether `p` is over water: false on a bank or the far shore.
    pub fn is_water(self, p: V3) -> bool {
        match self {
            Spot::Sea => true,
            Spot::Wetland => p.z < 46.0,
            Spot::Stream => {
                let (l, r) = stream_banks(p.z);
                p.x > l && p.x < r && p.z < 52.0
            }
        }
    }

    /// The water's drift at the surface, m/s: the stream carries a lure back towards the angler.
    pub fn current(self, p: V3, time: f32) -> V3 {
        match self {
            Spot::Sea => V3::new(0.05 * (time * 0.2).sin(), 0.0, -0.03),
            Spot::Wetland => V3::new(0.015, 0.0, 0.0),
            Spot::Stream => {
                let (l, r) = stream_banks(p.z);
                let mid = ((p.x - l) / (r - l)).clamp(0.0, 1.0);
                let fast = (mid * std::f32::consts::PI).sin();
                V3::new(-0.06, 0.0, -0.2 - 0.4 * fast)
            }
        }
    }

    /// How deep the water is at (x, z), metres.
    pub fn depth(self, x: f32, z: f32) -> f32 {
        match self {
            // The H106 game's sea bed.
            Spot::Sea => 1.5 + (z - 2.0).max(0.0) * 0.16 + 0.3 * (x * 0.8).sin(),
            Spot::Wetland => (0.5 + z * 0.09).min(3.5),
            Spot::Stream => {
                let (l, r) = stream_banks(z);
                let mid = ((x - l) / (r - l)).clamp(0.0, 1.0);
                0.3 + 2.0 * (mid * std::f32::consts::PI).sin() + if (z - 30.0).abs() < 6.0 { 1.2 } else { 0.0 }
            }
        }
    }
}

/// The stream's left and right banks at distance `z`.
pub fn stream_banks(z: f32) -> (f32, f32) {
    let wobble = (z * 0.11).sin() * 1.6;
    (-9.5 + wobble + z * 0.05, 8.5 + wobble - z * 0.02)
}

fn hash(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

fn lit(hex: u32, l: &Light) -> Color {
    sky::lit(rgb(hex), l)
}

/// A far colour lost in the horizon's haze by `k`.
fn hazed(c: Color, l: &Light, k: f32) -> Color {
    mix(c, l.horizon, k)
}

/// The sun's (or moon's) place in the sky.
fn sun_at(cam: &Camera, l: &Light) -> (f32, f32) {
    let (left, _, right, _) = gfx::edges();
    (
        left + 34.0 + l.sun_across * (right - left - 68.0),
        cam.horizon - 6.0 - l.sun_height.max(-0.3) * (cam.horizon - 28.0),
    )
}

// ---- Sky ------------------------------------------------------------------

fn draw_sky(cam: &Camera, l: &Light, time: f32) {
    let (left, _, right, _) = gfx::edges();
    let hz = cam.horizon.floor();
    gfx::bands(left, 0.0, right - left, hz, l.sky, l.horizon, 8);
    if l.night > 0.05 {
        for i in 0..48u32 {
            let x = left + hash(i * 3 + 1) * (right - left);
            let y = hash(i * 3 + 2) * (hz - 8.0);
            let tw = ((time * (0.8 + hash(i) * 2.0) + i as f32).sin() * 0.5 + 0.5) * l.night;
            let c = mix(l.sky, rgb(0xF4F6FF), tw * (1.0 - y / hz * 0.7));
            gfx::px(x, y, c);
            if i % 9 == 0 && tw > 0.6 {
                gfx::px(x - 1.0, y, mix(l.sky, c, 0.5));
                gfx::px(x + 1.0, y, mix(l.sky, c, 0.5));
                gfx::px(x, y - 1.0, mix(l.sky, c, 0.5));
                gfx::px(x, y + 1.0, mix(l.sky, c, 0.5));
            }
        }
    }
    let (sx, sy) = sun_at(cam, l);
    if sy < hz + 8.0 && l.cloud < 0.9 {
        let behind = mix(l.sky, l.horizon, (sy / hz).clamp(0.0, 1.0));
        if l.night < 0.5 {
            gfx::circle(sx, sy, 14.0, mix(behind, l.sun, 0.14));
            gfx::circle(sx, sy, 11.0, mix(behind, l.sun, 0.3));
            gfx::circle(sx, sy, 8.0, l.sun);
            gfx::circle(sx - 2.0, sy - 2.0, 4.0, mix(l.sun, rgb(0xFFFFFF), 0.45));
        } else {
            gfx::circle(sx, sy, 9.0, mix(behind, l.sun, 0.12));
            gfx::circle(sx, sy, 6.0, l.sun);
            gfx::rect(sx - 2.0, sy - 2.0, 2.0, 2.0, shade(l.sun, 0.86));
            gfx::rect(sx + 1.0, sy + 1.0, 2.0, 1.0, shade(l.sun, 0.86));
            gfx::px(sx - 3.0, sy + 2.0, shade(l.sun, 0.9));
        }
    }
    // Clouds: the H106 game's count and colours, built up in three tones.
    let count = 3 + (l.cloud * 4.0) as u32 + 1;
    let wind = 1.0 + l.wind as f32;
    for i in 0..count {
        let span = right - left + 90.0;
        let x = left - 45.0 + (hash(i * 11) * span + time * wind * 0.8 * (0.6 + hash(i) * 0.6)).rem_euclid(span);
        let y = 14.0 + (hash(i * 13) * (hz * 0.55)).floor();
        let s = 0.7 + hash(i * 17) * 0.7 + l.cloud * 0.4;
        let body = mix(l.horizon, if l.night > 0.5 { rgb(0x3b4b61) } else { rgb(0xf5f6e9) }, 0.65 - l.cloud * 0.3);
        let under = mix(body, l.sky, 0.38);
        let top = mix(body, if l.night > 0.5 { rgb(0x8a98b0) } else { mix(rgb(0xFFFFFF), l.sun, 0.25) }, 0.55);
        let puffs = [(-14.0, 2.0, 7.0), (-5.0, -2.0, 9.0), (6.0, -1.0, 8.0), (15.0, 2.0, 6.0)];
        for &(dx, dy, r) in &puffs {
            gfx::ellipse(x + dx * s, y + dy * s + 2.0, r * s, r * s * 0.55, under);
        }
        for &(dx, dy, r) in &puffs {
            gfx::ellipse(x + dx * s, y + dy * s, r * s * 0.92, r * s * 0.5, body);
        }
        for &(dx, dy, r) in &puffs[1..3] {
            gfx::ellipse(x + dx * s - 1.0, y + dy * s - r * s * 0.2, r * s * 0.55, r * s * 0.22, top);
        }
        gfx::rect(x - 18.0 * s, y + 4.0 * s, 36.0 * s, 1.0, under);
    }
}

// ---- Water ----------------------------------------------------------------

/// Banded water from the horizon down, lighter where it meets the sky.
fn draw_water(cam: &Camera, l: &Light, surface: Color, deep: Color) {
    let (left, _, right, bottom) = gfx::edges();
    let hz = cam.horizon.floor();
    let top = mix(surface, l.horizon, 0.45);
    gfx::bands(left, hz, right - left, 14.0, top, surface, 3);
    gfx::bands(left, hz + 14.0, right - left, bottom - hz - 14.0, surface, deep, 6);
    gfx::rect(left, hz, right - left, 1.0, mix(l.horizon, rgb(0xFFFFFF), 0.2));
}

/// The sun's (or moon's) path on the water: the H106 game's glitter strips.
fn draw_glitter(cam: &Camera, l: &Light, surface: Color, time: f32) {
    let (sx, sy) = sun_at(cam, l);
    if sy > cam.horizon + 4.0 || l.cloud > 0.85 {
        return;
    }
    let warm = if l.night > 0.5 { rgb(0xC8D2F0) } else { mix(rgb(0xFFC884), l.sun, 0.4) };
    for i in 0..14 {
        let fi = i as f32;
        let w = (4.0 + fi * 1.6 + 2.0 * (1.4 * time + fi).sin()).max(2.0);
        let x = sx + 1.5 * (time + fi).sin();
        let y = cam.horizon + 2.0 + fi * 4.6;
        let c = mix(surface, warm, (0.55 - 0.03 * fi) * (1.0 - l.cloud));
        gfx::rect(x - w / 2.0, y, w, 1.0, c);
        if i % 3 == 1 {
            let k = (time * 3.0 + fi * 1.7).sin();
            if k > 0.3 {
                gfx::px(x + k * w * 0.6, y - 1.0, mix(c, rgb(0xFFFFFF), 0.6));
            }
        }
    }
}

/// Wave marks in perspective: a bright cap over a dark trough, moving with the water.
fn draw_marks(cam: &Camera, l: &Light, spot: Spot, surface: Color, time: f32) {
    let size = [0.45, 1.0, 1.4, 1.9][l.wind.min(3)] * if spot == Spot::Stream { 1.2 } else { 1.0 };
    let drift = match spot {
        Spot::Stream => time * 1.6,
        Spot::Sea => time * 0.45,
        Spot::Wetland => time * 0.08,
    };
    for row in 0..24 {
        let z0 = 2.0 * 1.16f32.powi(row);
        for k in 0..7u32 {
            let seed = row as u32 * 31 + k;
            let span = z0 * 0.16;
            let z = z0 + (hash(seed) * span - drift).rem_euclid(span);
            let x = (hash(seed + 99) - 0.5) * (6.0 + z * 1.7) + (time * 0.4 + seed as f32).sin() * 0.15;
            if !spot.is_water(V3::new(x, 0.0, z)) {
                continue;
            }
            let Some((px, py, d)) = cam.project(V3::new(x, 0.0, z)) else { continue };
            let w = (cam.scale(d) * 0.32 * size).clamp(1.0, 16.0).round();
            let life = (time * 0.9 + hash(seed + 3) * 6.0).sin();
            if life < -0.2 {
                continue;
            }
            let far = (z / 50.0).min(1.0);
            let cap = mix(mix(l.foam, rgb(0xFFFFFF), 0.25), surface, far * 0.7);
            let trough = mix(shade(surface, 0.8), surface, far);
            if w >= 4.0 {
                gfx::rect(px - w / 2.0, py + 1.0, w, 1.0, trough);
                gfx::rect(px - w * 0.3, py, w * 0.6, 1.0, cap);
                if w >= 9.0 && life > 0.6 {
                    gfx::px(px - w * 0.3 - 1.0, py + 1.0, cap);
                }
            } else {
                gfx::rect(px - w / 2.0, py, w, 1.0, cap);
            }
        }
    }
}

// ---- The bay ---------------------------------------------------------------

fn ridge_fill(top: &[(f32, f32)], base: f32, c: Color) {
    for w in top.windows(2) {
        gfx::quad([w[0], w[1], (w[1].0, base), (w[0].0, base)], c);
    }
}

/// A silhouette with a lit ridge: the shape in `light`, then again 2 pixels lower in `c`.
fn hill(top: &[(f32, f32)], base: f32, c: Color, light: Color) {
    ridge_fill(top, base, light);
    let lowered: Vec<(f32, f32)> = top.iter().map(|p| (p.0, (p.1 + 2.0).min(base))).collect();
    ridge_fill(&lowered, base, c);
}

fn draw_sea_far(cam: &Camera, l: &Light, time: f32) {
    let hz = cam.horizon.floor() + 1.0;
    let (left, _, right, _) = gfx::edges();
    // A far island chain and a near headland with a lighthouse.
    let far: Vec<(f32, f32)> = (0..=14)
        .map(|i| {
            let t = i as f32 / 14.0;
            (82.0 + t * 120.0, hz - (t * std::f32::consts::PI).sin().powf(0.8) * 12.0 - (t * 17.0).sin().abs() * 1.5)
        })
        .collect();
    hill(&far, hz, hazed(lit(0x556F62, l), l, 0.72), hazed(lit(0x7A9A86, l), l, 0.6));
    let near: Vec<(f32, f32)> = (0..=16)
        .map(|i| {
            let t = i as f32 / 16.0;
            (
                226.0 + t * (right + 10.0 - 226.0),
                hz - (t * 2.6).sin().max(0.0) * 17.0 - t * 4.0 - (t * 31.0).sin().abs() * 1.2,
            )
        })
        .collect();
    hill(&near, hz, hazed(lit(0x3F5E54, l), l, 0.5), hazed(lit(0x6E9278, l), l, 0.4));
    // Trees on the headland.
    for i in 0..9u32 {
        let x = 240.0 + i as f32 * 7.0 + hash(i) * 4.0;
        let t = ((x - 226.0) / (right + 10.0 - 226.0)).clamp(0.0, 1.0);
        let y = hz - (t * 2.6).sin().max(0.0) * 17.0 - t * 4.0 + 1.0;
        gfx::ellipse(x, y - 2.0, 3.0, 2.0, hazed(lit(0x2F4A3E, l), l, 0.45));
    }
    // The lighthouse.
    let (lx, ly) = (262.0, hz - 21.0);
    let wall = lit(0xF2EEE6, l);
    gfx::rect(lx - 2.0, ly, 5.0, 12.0, wall);
    gfx::rect(lx + 1.0, ly, 2.0, 12.0, shade(wall, 0.85));
    gfx::rect(lx - 2.0, ly + 3.0, 5.0, 2.0, lit(0xC6463A, l));
    gfx::rect(lx - 2.0, ly + 8.0, 5.0, 2.0, lit(0xC6463A, l));
    gfx::rect(lx - 3.0, ly - 1.0, 7.0, 1.0, lit(0x2E3440, l));
    gfx::rect(lx - 2.0, ly - 4.0, 5.0, 3.0, lit(0x2E3440, l));
    gfx::rect(lx - 1.0, ly - 6.0, 3.0, 2.0, lit(0x2E3440, l));
    let on = (time * 1.3).sin() > 0.0 || l.night < 0.3;
    gfx::rect(lx - 1.0, ly - 3.0, 3.0, 1.0, if on { rgb(0xFFE7A0) } else { lit(0x8A7A50, l) });
    if l.night > 0.3 && on {
        let dir = if (time * 0.65).sin() > 0.0 { 1.0 } else { -1.0 };
        let beam = gfx::fade(rgb(0xFFE7A0), 0.22 * l.night);
        gfx::quad([(lx, ly - 4.0), (lx, ly - 2.0), (lx + dir * 120.0, ly + 4.0), (lx + dir * 120.0, ly - 10.0)], beam);
        gfx::circle(lx, ly - 3.0, 3.0, gfx::fade(rgb(0xFFF4C8), 0.4));
    }
    // A sailboat crossing far out.
    let span = right - left + 40.0;
    let bx = (left - 20.0 + (time * 2.2).rem_euclid(span)).floor();
    let by = hz + 1.0;
    let sail = hazed(lit(0xFAF6EE, l), l, 0.3);
    gfx::tri((bx, by - 9.0), (bx, by - 2.0), (bx + 5.0, by - 2.0), sail);
    gfx::tri((bx - 1.0, by - 7.0), (bx - 1.0, by - 2.0), (bx - 4.0, by - 2.0), shade(sail, 0.88));
    gfx::rect(bx - 4.0, by - 2.0, 10.0, 2.0, hazed(lit(0x5A4636, l), l, 0.3));
}

/// Reefs under the surface: dark patches with a lighter rim, as the H106 game drew them.
fn draw_cover_patches(cam: &Camera, l: &Light, spot: Spot, surface: Color, deep: Color) {
    if spot != Spot::Sea {
        return;
    }
    for &(x, z, r) in spot.cover() {
        let Some((px, py, d)) = cam.project(V3::new(x, 0.0, z)) else { continue };
        let s = cam.scale(d);
        gfx::ellipse(px, py, r * s, r * s * 0.22, mix(surface, deep, 0.75));
        gfx::ellipse(px - r * s * 0.15, py, r * s * 0.7, r * s * 0.13, shade(mix(surface, deep, 0.9), 0.9));
        let _ = l;
    }
}

fn draw_gulls(l: &Light, time: f32) {
    if l.night > 0.6 {
        return;
    }
    let c = mix(rgb(0x2a2e36), l.sky, 0.15);
    for i in 0..3u32 {
        let t = time * 0.18 + i as f32 * 2.1;
        let x = (160.0 + (t * 0.7).sin() * 130.0).floor();
        let y = (38.0 + (t * 1.1).cos() * 14.0 + i as f32 * 7.0).floor();
        let up = (time * 5.0 + i as f32).sin() > 0.0;
        let f = if up { -2.0 } else { 0.0 };
        gfx::line(x - 4.0, y + f + 1.0, x - 1.0, y, c);
        gfx::line(x + 1.0, y, x + 4.0, y + f + 1.0, c);
        gfx::px(x, y, c);
    }
}

/// The boat's bow under the rod: the H106 game's polygons, carried to the canvas's right edge.
fn draw_bow(l: &Light) {
    let (_, _, right, _) = gfx::edges();
    let k = 240.0 / 448.0;
    let edge = right + 1.0;
    let at = |x: f32, y: f32| if x >= 368.0 { (edge, y * k) } else { ((x + 80.0) * k + 40.0, y * k) };
    let shape = |pts: &[(f32, f32)], hex: u32| {
        let p: Vec<(f32, f32)> = pts.iter().map(|&(x, y)| at(x, y)).collect();
        gfx::fill(&p, lit(hex, l));
    };
    shape(&[(288.0, 448.0), (328.0, 390.0), (338.0, 382.0), (348.0, 384.0), (368.0, 394.0), (368.0, 448.0)], 0xf6eed9);
    shape(&[(298.0, 448.0), (333.0, 397.0), (341.0, 390.0), (350.0, 393.0), (368.0, 402.0), (368.0, 448.0)], 0xcdb793);
    shape(&[(306.0, 448.0), (339.0, 401.0), (345.0, 397.0), (368.0, 409.0), (368.0, 448.0)], 0x806348);
    shape(&[(316.0, 448.0), (344.0, 408.0), (349.0, 405.0), (368.0, 415.0), (368.0, 448.0)], 0xad8960);
    shape(&[(323.0, 436.0), (333.0, 423.0), (368.0, 427.0), (368.0, 439.0)], 0xbc976c);
    shape(&[(338.0, 417.0), (346.0, 406.0), (368.0, 417.0), (368.0, 425.0)], 0xa17b53);
    shape(&[(315.0, 448.0), (322.0, 438.0), (368.0, 441.0), (368.0, 448.0)], 0xc5a073);
    let seam = |a: (f32, f32), b: (f32, f32), hex: u32| {
        let (p, q) = (at(a.0, a.1), at(b.0, b.1));
        gfx::line(p.0, p.1, if b.0 >= 367.0 { edge } else { q.0 }, q.1, lit(hex, l));
    };
    seam((332.0, 424.0), (367.0, 429.0), 0x896641);
    seam((322.0, 437.0), (367.0, 442.0), 0x94714c);
    seam((342.0, 411.0), (365.0, 420.0), 0x97704b);
    // Details: a brass cleat, nail heads and a coil of rope on the deck.
    let (cx, cy) = at(352.0, 401.0);
    gfx::rect(cx - 3.0, cy, 7.0, 1.0, lit(0xC8A050, l));
    gfx::rect(cx - 1.0, cy + 1.0, 3.0, 1.0, lit(0x8A6A30, l));
    for (x, y) in [(330.0, 427.0), (345.0, 430.0), (356.0, 432.0), (335.0, 440.0)] {
        let (nx, ny) = at(x, y);
        gfx::px(nx, ny, lit(0x5A3C22, l));
    }
    let (rx, ry) = at(362.0, 436.0);
    for (i, r) in [5.0f32, 3.5, 2.0].iter().enumerate() {
        gfx::ellipse(
            rx + 6.0,
            ry - i as f32,
            *r + 1.0,
            r * 0.45 + 0.5,
            lit(if i % 2 == 0 { 0x9A7A48 } else { 0xD8BC80 }, l),
        );
    }
}

// ---- The wetland ----------------------------------------------------------------

fn wet_water(l: &Light) -> (Color, Color) {
    (mix(l.sea, lit(0x3E6A4A, l), 0.6), mix(l.deep, lit(0x1E3A2A, l), 0.65))
}

fn crown(x: f32, y: f32, r: f32, dark: Color, light: Color) {
    gfx::ellipse(x, y, r, r * 0.85, dark);
    gfx::ellipse(x - r * 0.25, y - r * 0.3, r * 0.6, r * 0.45, light);
    gfx::px(x - r * 0.45, y - r * 0.55, shade(light, 1.15));
}

fn draw_wetland_far(cam: &Camera, l: &Light) {
    let (left, _, right, _) = gfx::edges();
    let hz = cam.horizon.floor() + 1.0;
    let hills: Vec<(f32, f32)> = (0..=24)
        .map(|i| {
            let t = i as f32 / 24.0;
            (left + t * (right - left), hz - 10.0 - ((t * 5.0 + 1.3).sin() * 0.5 + (t * 11.0).sin() * 0.25 + 0.6) * 9.0)
        })
        .collect();
    hill(&hills, hz, hazed(lit(0x58735A, l), l, 0.6), hazed(lit(0x7D9878, l), l, 0.55));
    let dark = hazed(lit(0x2F4E36, l), l, 0.35);
    let light = hazed(lit(0x4E7A4A, l), l, 0.35);
    gfx::rect(left, hz - 4.0, right - left, 4.0, dark);
    let mut x = left - 4.0;
    let mut i = 0u32;
    while x < right + 6.0 {
        let r = 4.0 + hash(i) * 4.0;
        crown(x, hz - 3.0 - r * 0.6, r, dark, light);
        x += 5.0 + hash(i + 40) * 6.0;
        i += 1;
    }
    // Mist lying along the far bank.
    gfx::dither(left, hz - 5.0, right - left, 3.0, l.horizon, 1);
    gfx::dither(left, hz - 2.0, right - left, 3.0, l.horizon, 2);
}

/// The tree line upside down in the still water, broken by ripples.
fn draw_wetland_reflection(cam: &Camera, l: &Light, surface: Color, time: f32) {
    let (left, _, right, _) = gfx::edges();
    let hz = cam.horizon.floor() + 1.0;
    let refl = mix(hazed(lit(0x2F4E36, l), l, 0.35), surface, 0.45);
    gfx::rect(left, hz, right - left, 5.0, refl);
    gfx::dither(left, hz + 5.0, right - left, 3.0, refl, 2);
    gfx::dither(left, hz + 8.0, right - left, 2.0, refl, 1);
    for k in 0..4 {
        let y = hz + 1.0 + k as f32 * 2.0;
        let off = (time * 6.0 + k as f32 * 13.0).rem_euclid(right - left);
        gfx::rect(left + off, y, 18.0 + k as f32 * 4.0, 1.0, mix(surface, l.horizon, 0.35));
    }
}

/// A lily pad of radius `r` pixels, with its notch, and maybe a flower.
fn lily(x: f32, y: f32, r: f32, seed: u32, l: &Light, surface: Color) {
    let ry = (r * 0.32).max(1.0);
    gfx::ellipse(x + 1.0, y + 1.0, r, ry, shade(surface, 0.75));
    gfx::ellipse(x, y, r, ry, lit(0x3E8A47, l));
    gfx::ellipse(x - r * 0.2, y - ry * 0.25, r * 0.55, (ry * 0.45).max(0.5), lit(0x5CA85C, l));
    // The notch: a wedge of water.
    let dir = if hash(seed) > 0.5 { 1.0 } else { -1.0 };
    gfx::tri((x, y), (x + dir * (r + 1.0), y - ry * 0.5), (x + dir * (r + 1.0), y + ry * 0.4), surface);
    if r >= 4.0 && hash(seed + 7) > 0.6 {
        // A lotus: petals stepped in two pinks around a gold heart.
        let (fx, fy) = (x - dir * r * 0.3, y - ry - 1.0);
        let petal = lit(0xF2A6C0, l);
        gfx::rect(fx - 2.0, fy, 5.0, 2.0, petal);
        gfx::rect(fx - 1.0, fy - 2.0, 3.0, 2.0, lit(0xFAD0DE, l));
        gfx::px(fx - 3.0, fy - 1.0, petal);
        gfx::px(fx + 3.0, fy - 1.0, petal);
        gfx::px(fx, fy - 1.0, lit(0xFFE07A, l));
    } else if r >= 5.0 && hash(seed + 11) > 0.85 {
        // A frog sitting on the pad.
        let (gx, gy) = (x + dir * 1.0, y - ry);
        gfx::rect(gx - 2.0, gy - 1.0, 4.0, 2.0, lit(0x5A9A3A, l));
        gfx::px(gx - 2.0, gy - 2.0, lit(0x7ABA4A, l));
        gfx::px(gx + 1.0, gy - 2.0, lit(0x7ABA4A, l));
        gfx::px(gx - 2.0, gy - 2.0, lit(0x101010, l));
    }
}

fn draw_lilies(cam: &Camera, l: &Light, surface: Color, time: f32) {
    let mut pads: Vec<(f32, f32, u32)> = Vec::new();
    for (b, &(cx, cz, r)) in WEED_BEDS.iter().enumerate() {
        for k in 0..6u32 {
            let seed = b as u32 * 17 + k;
            pads.push((cx + (hash(seed) - 0.5) * 2.0 * r, cz + (hash(seed + 5) - 0.5) * r, seed));
        }
    }
    for i in 0..12u32 {
        pads.push(((hash(i * 9) - 0.5) * 30.0, 3.0 + hash(i * 5) * 36.0, 300 + i));
    }
    pads.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (x, z, seed) in pads {
        let Some((px, py, d)) = cam.project(V3::new(x, 0.0, z)) else { continue };
        let bob = ((time * 1.1 + seed as f32).sin() * 0.6).round();
        let r = (cam.scale(d) * (0.32 + hash(seed + 3) * 0.2)).clamp(1.5, 14.0);
        lily(px.floor(), py.floor() + bob, r, seed, l, surface);
    }
    // Rings where insects touch the water.
    for i in 0..5u32 {
        let t = (time * 0.5 + hash(i) * 4.0).fract();
        let z = 4.0 + hash(i + 20) * 24.0;
        let x = (hash(i + 30) - 0.5) * 14.0;
        let Some((px, py, d)) = cam.project(V3::new(x, 0.0, z)) else { continue };
        let r = 1.0 + t * cam.scale(d) * 0.5;
        gfx::ring(px, py, r, r * 0.3, mix(mix(surface, l.horizon, 0.6), surface, t));
    }
}

/// Reeds and cattails, swaying. `near` draws the tall ones framing the view.
fn draw_reeds(l: &Light, time: f32, near: bool) {
    let (left, _, right, bottom) = gfx::edges();
    let count = if near { 22 } else { 16 };
    for i in 0..count {
        let seed = i as u32 + if near { 500 } else { 0 };
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        if near && side > 0.0 && hash(seed) > 0.35 {
            continue; // The jetty takes most of the right.
        }
        let edge = if side < 0.0 { left } else { right };
        let inset = hash(seed + 1) * if near { 46.0 } else { 34.0 };
        let x = (edge - side * inset).floor();
        let base = if near { bottom + 2.0 } else { bottom - 62.0 + hash(seed + 2) * 18.0 };
        let h = if near { 90.0 + hash(seed + 3) * 70.0 } else { 34.0 + hash(seed + 3) * 22.0 };
        let sway = (time * (0.9 + hash(seed + 4) * 0.5) + hash(seed) * 6.0).sin() * if near { 4.0 } else { 2.0 };
        let lean = -side * (3.0 + hash(seed + 5) * 9.0);
        let pts: Vec<(f32, f32)> = (0..=6)
            .map(|k| {
                let t = k as f32 / 6.0;
                ((x + (lean + sway) * t * t).floor(), (base - h * t).floor())
            })
            .collect();
        let dark = lit(if near { 0x2D4A26 } else { 0x46663A }, l);
        let pale = lit(if near { 0x8DA65A } else { 0x9DB070 }, l);
        let w = if near { 3.0 } else { 2.0 };
        gfx::ribbon(&pts, w, 1.0, dark);
        // A lit edge on the sun side.
        for p in pts.windows(2).take(4) {
            gfx::line(p[0].0 + 1.0, p[0].1, p[1].0 + 1.0, p[1].1, pale);
        }
        if hash(seed + 6) > 0.5 {
            let (tx, ty) = pts[5];
            let (hw, hh) = if near { (3.0, 9.0) } else { (2.0, 5.0) };
            gfx::rect(tx - hw / 2.0, ty - hh / 2.0, hw, hh, lit(0x6B4426, l));
            gfx::rect(tx - hw / 2.0, ty - hh / 2.0, 1.0, hh - 1.0, lit(0x9A6A3C, l));
            gfx::line(tx, ty - hh / 2.0 - 1.0, pts[6].0, pts[6].1, dark);
        } else {
            let (bx, by) = pts[2];
            let tip = ((bx - side * h * 0.22 + sway).floor(), (by - h * 0.2).floor());
            gfx::ribbon(&[(bx, by), ((bx + tip.0) / 2.0, by - h * 0.16), tip], w, 1.0, dark);
        }
    }
}

fn draw_wetland_life(l: &Light, time: f32) {
    if l.night > 0.3 {
        for i in 0..12u32 {
            let x = (30.0 + hash(i) * 260.0 + (time * 0.4 + i as f32).sin() * 14.0).floor();
            let y = (125.0 + hash(i + 9) * 90.0 + (time * 0.7 + i as f32 * 2.0).cos() * 8.0).floor();
            let on = ((time * 1.5 + hash(i) * 6.0).sin() * 0.5 + 0.5).powf(2.0) * l.night;
            if on > 0.25 {
                let glow = gfx::fade(rgb(0xD6FF7A), on * 0.35);
                gfx::rect(x - 1.0, y, 3.0, 1.0, glow);
                gfx::rect(x, y - 1.0, 1.0, 3.0, glow);
                gfx::px(x, y, mix(rgb(0x8AA040), rgb(0xF4FFC8), on));
            }
        }
    } else {
        for i in 0..2u32 {
            let t = time * 0.35 + i as f32 * 3.0;
            let x = (160.0 + (t * 0.9).sin() * 110.0 + (t * 2.3).sin() * 18.0).floor();
            let y = (140.0 + (t * 1.3).cos() * 36.0).floor();
            let c = lit(if i == 0 { 0x2F7FD0 } else { 0xC0402E }, l);
            gfx::rect(x - 4.0, y, 9.0, 1.0, c);
            gfx::px(x + 5.0, y, shade(c, 0.6));
            let flap = (time * 30.0 + i as f32).sin() > 0.0;
            let wing = lit(0xD8E8F4, l);
            if flap {
                gfx::rect(x - 1.0, y - 2.0, 4.0, 1.0, wing);
                gfx::rect(x - 2.0, y - 1.0, 2.0, 1.0, wing);
            } else {
                gfx::rect(x - 1.0, y + 1.0, 4.0, 1.0, wing);
            }
        }
    }
}

/// The wooden jetty the angler stands on.
fn draw_jetty(l: &Light, time: f32) {
    let (_, _, right, bottom) = gfx::edges();
    let x0 = 214.0;
    let top = 206.0;
    // Posts in the water, with their reflections.
    for (px, h) in [(x0 + 6.0, 18.0), (right - 10.0, 22.0)] {
        gfx::rect(px, top - 4.0, 4.0, h, lit(0x5A3C22, l));
        gfx::rect(px, top - 4.0, 1.0, h, lit(0x7A5432, l));
        let wob = ((time * 2.0 + px).sin()).round();
        gfx::rect(px + wob, top - 4.0 + h, 4.0, 3.0, lit(0x24402E, l));
    }
    // The deck, in planks.
    let deck = [(x0, top), (right + 1.0, top - 6.0), (right + 1.0, bottom + 1.0), (x0 - 14.0, bottom + 1.0)];
    gfx::quad(deck, lit(0x8A6238, l));
    for k in 0..7 {
        let t = k as f32 / 7.0;
        let y = top + (bottom - top) * t;
        let xa = x0 - 14.0 * t;
        let ya = y - 6.0 * (1.0 - t) * 0.0;
        gfx::line(xa, ya, right + 1.0, ya - 6.0 * (1.0 - t), lit(0x5A3C22, l));
        gfx::line(xa, ya + 1.0, right + 1.0, ya + 1.0 - 6.0 * (1.0 - t), lit(0xA67A4A, l));
    }
    gfx::line(x0, top, right + 1.0, top - 6.0, lit(0xC09060, l));
    gfx::line(x0 - 14.0, bottom, x0, top, lit(0x4A321E, l));
    // A tackle box and a lantern.
    let (bx, by) = (x0 + 30.0, top + 12.0);
    gfx::rect(bx, by, 16.0, 8.0, lit(0x2E6A9A, l));
    gfx::rect(bx, by, 16.0, 2.0, lit(0x4A8ACA, l));
    gfx::rect(bx + 6.0, by - 2.0, 4.0, 2.0, lit(0x1E3A55, l));
    gfx::rect(bx + 7.0, by + 3.0, 2.0, 2.0, lit(0xC8A050, l));
    let (lx, ly) = (x0 + 64.0, top + 4.0);
    gfx::rect(lx, ly, 5.0, 7.0, lit(0x2A2A2A, l));
    let lamp = if l.night > 0.3 { rgb(0xFFD070) } else { lit(0xC8B890, l) };
    gfx::rect(lx + 1.0, ly + 2.0, 3.0, 4.0, lamp);
    gfx::rect(lx + 1.0, ly - 2.0, 3.0, 2.0, lit(0x2A2A2A, l));
    if l.night > 0.3 {
        gfx::circle(lx + 2.0, ly + 4.0, 9.0, gfx::fade(rgb(0xFFD070), 0.12 * l.night));
    }
}

// ---- The stream -----------------------------------------------------------------

fn stream_water(l: &Light) -> (Color, Color) {
    (mix(l.sea, lit(0x5CA8B0, l), 0.55), mix(l.deep, lit(0x235A62, l), 0.55))
}

/// A pine of height `h` pixels with its base at (x, y).
fn pine(x: f32, y: f32, h: f32, dark: Color, light: Color) {
    let x = x.floor();
    gfx::rect(x - 1.0, y - h * 0.18, 2.0, h * 0.18 + 1.0, shade(dark, 0.6));
    for k in 0..3 {
        let k = k as f32;
        let top = y - h * (0.5 + k * 0.2);
        let base = y - h * (0.1 + k * 0.2);
        let w = (h * (0.3 - k * 0.07)).max(1.5);
        gfx::tri((x, top - h * 0.14), (x - w, base), (x + w, base), dark);
        gfx::tri((x, top - h * 0.14), (x - w * 0.9, base), (x - w * 0.25, base), light);
    }
}

fn draw_stream_far(cam: &Camera, l: &Light, time: f32) {
    let (left, _, right, _) = gfx::edges();
    let hz = cam.horizon.floor() + 1.0;
    let ridge = |base: f32, amp: f32, seed: f32, steps: usize| -> Vec<(f32, f32)> {
        (0..=steps)
            .map(|i| {
                let t = i as f32 / steps as f32;
                let h =
                    ((t * 5.0 + seed).sin() * 0.5 + (t * 11.0 + seed * 2.0).sin() * 0.3 + (t * 23.0).sin() * 0.1 + 0.6)
                        * amp;
                ((left + t * (right - left)).floor(), (base - h).floor())
            })
            .collect()
    };
    // Far snowy peaks.
    let far = ridge(hz - 34.0, 30.0, 1.7, 18);
    hill(&far, hz, hazed(lit(0x7088A2, l), l, 0.55), hazed(lit(0x9CB0C8, l), l, 0.5));
    for w in far.windows(3) {
        if w[1].1 < w[0].1 && w[1].1 < w[2].1 && w[1].1 < hz - 52.0 {
            let (x, y) = w[1];
            let snow = hazed(lit(0xF4F8FF, l), l, 0.3);
            gfx::rect(x - 1.0, y, 3.0, 2.0, snow);
            gfx::rect(x - 3.0, y + 2.0, 3.0, 1.0, snow);
            gfx::rect(x + 1.0, y + 2.0, 2.0, 2.0, snow);
        }
    }
    hill(&ridge(hz - 18.0, 22.0, 4.2, 22), hz, hazed(lit(0x4E6E62, l), l, 0.4), hazed(lit(0x6A8A70, l), l, 0.35));
    // The cliff and the waterfall at the stream's head.
    let Some((cx, cy, d)) = cam.project(V3::new(-1.0, 0.0, 54.0)) else { return };
    let s = cam.scale(d);
    let rock = hazed(lit(0x6A6862, l), l, 0.25);
    gfx::fill(
        &[
            (cx - 9.0 * s, cy),
            (cx - 7.5 * s, cy - 10.0 * s),
            (cx - 2.0 * s, cy - 12.0 * s),
            (cx + 6.0 * s, cy - 11.5 * s),
            (cx + 10.0 * s, cy),
        ],
        rock,
    );
    gfx::fill(
        &[(cx + 2.0 * s, cy - 12.0 * s), (cx + 6.0 * s, cy - 11.5 * s), (cx + 10.0 * s, cy), (cx + 4.0 * s, cy)],
        shade(rock, 0.8),
    );
    for k in 0..4 {
        let y = cy - (2.0 + k as f32 * 2.5) * s;
        gfx::line(cx - 8.0 * s, y, cx - 4.0 * s, y + 1.0, shade(rock, 0.7));
    }
    let fall_w = (2.2 * s).round().max(3.0);
    let top = (cy - 11.0 * s).round();
    let x0 = (cx - fall_w / 2.0).round();
    gfx::rect(x0, top, fall_w, cy - top, lit(0xDCEEF8, l));
    for k in 0..fall_w as i32 {
        let speed = 40.0 + hash(k as u32) * 25.0;
        let off = (time * speed + hash(k as u32 + 9) * 40.0).rem_euclid(cy - top);
        gfx::rect(x0 + k as f32, top + off, 1.0, ((cy - top) * 0.25).max(2.0), lit(0xFFFFFF, l));
        if k % 2 == 1 {
            gfx::rect(x0 + k as f32, top + (off * 1.7).rem_euclid(cy - top), 1.0, 2.0, lit(0xA8CCE0, l));
        }
    }
    gfx::rect(x0, top, fall_w, 1.0, lit(0x9AB8C8, l));
    // Spray at its foot.
    for k in 0..6u32 {
        let t = (time * 0.9 + hash(k) * 3.0).fract();
        gfx::ellipse(
            cx + (hash(k + 5) - 0.5) * fall_w * 2.0,
            cy - t * 3.0,
            2.0 + t * 3.0,
            1.0 + t,
            mix(lit(0xFFFFFF, l), l.horizon, t),
        );
    }
    // Pines along both banks, far to near.
    let mut trees: Vec<(f32, f32, u32)> = Vec::new();
    for side in [-1.0f32, 1.0] {
        for i in 0..16u32 {
            let seed = i + if side > 0.0 { 100 } else { 0 };
            let z = 6.0 + i as f32 * 3.1 + hash(seed * 7) * 2.0;
            let (lb, rb) = stream_banks(z);
            let x = if side < 0.0 { lb - 1.5 - hash(seed) * 7.0 } else { rb + 1.5 + hash(seed + 50) * 7.0 };
            trees.push((x, z, seed));
        }
    }
    trees.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (x, z, seed) in trees {
        let Some((px, py, d)) = cam.project(V3::new(x, 0.0, z)) else { continue };
        let h = cam.scale(d) * (6.0 + hash(seed * 3) * 5.0);
        let k = (z / 60.0).min(1.0) * 0.55;
        pine(px, py.floor(), h.min(140.0), hazed(lit(0x1F4A3A, l), l, k), hazed(lit(0x3A7A54, l), l, k));
    }
}

fn draw_stream_banks(cam: &Camera, l: &Light) {
    let (left, _, right, _) = gfx::edges();
    let grass = lit(0x4E7A3E, l);
    let grass_hi = lit(0x6A9A4E, l);
    let lip = lit(0x8A8270, l);
    for side in [0, 1] {
        let mut edge = Vec::new();
        for i in 0..=18 {
            let z = 1.6 * 1.24f32.powi(i);
            let (lb, rb) = stream_banks(z);
            if let Some((px, py, _)) = cam.project(V3::new(if side == 0 { lb } else { rb }, 0.0, z)) {
                edge.push((px.floor(), py.floor()));
            }
        }
        let outer = if side == 0 { left - 1.0 } else { right + 1.0 };
        for w in edge.windows(2) {
            let (a, b) = (w[0], w[1]);
            gfx::quad([a, b, (outer, b.1), (outer, a.1)], grass);
            let s = if side == 0 { -1.0 } else { 1.0 };
            let lip_w = 2.0 + (a.1 - cam.horizon) * 0.04;
            gfx::quad([a, b, (b.0 + s * lip_w * 0.5, b.1), (a.0 + s * lip_w, a.1)], lip);
            gfx::line(a.0 + s * (lip_w + 1.0), a.1, b.0 + s * lip_w * 0.6, b.1, grass_hi);
        }
        // Pebbles and grass tufts along the lip.
        for (i, &(x, y)) in edge.iter().enumerate() {
            if i < 2 {
                continue;
            }
            let s = if side == 0 { -1.0 } else { 1.0 };
            gfx::px(x + s * 3.0, y + 1.0, lit(0xB0A890, l));
            gfx::px(x + s * 6.0, y - 1.0, grass_hi);
            gfx::px(x + s * 6.0, y - 2.0, grass_hi);
        }
    }
}

/// Rocks in the stream with white water round them and a wake downstream.
fn draw_stream_rocks(cam: &Camera, l: &Light, time: f32, surface: Color) {
    let mut rocks = STREAM_ROCKS.to_vec();
    rocks.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (i, &(x, z, r)) in rocks.iter().enumerate() {
        let Some((px, py, d)) = cam.project(V3::new(x, 0.0, z)) else { continue };
        let s = cam.scale(d) * r;
        let foam = mix(lit(0xF4FBFF, l), surface, 0.2);
        // The wake: V-shaped foam streaks downstream (towards the angler, lower on screen).
        for k in 0..4 {
            let t = (time * 1.4 + k as f32 * 0.25 + i as f32 * 0.3).fract();
            let y = py + s * 0.15 + t * s * 0.9;
            let w = s * (0.6 + t * 0.7);
            let c = mix(foam, surface, t);
            gfx::rect(px - w, y, (w * 0.5).max(1.0), 1.0, c);
            gfx::rect(px + w * 0.5, y, (w * 0.5).max(1.0), 1.0, c);
        }
        gfx::ellipse(px, py + 1.0, s * 0.85, (s * 0.2).max(1.0), foam);
        gfx::ellipse(px, py - s * 0.15, s * 0.7, s * 0.4, lit(0x55585A, l));
        gfx::ellipse(px - s * 0.12, py - s * 0.3, s * 0.48, s * 0.24, lit(0x7E8280, l));
        gfx::ellipse(px - s * 0.2, py - s * 0.38, s * 0.22, (s * 0.09).max(0.5), lit(0xA8ACA4, l));
        if s > 6.0 {
            gfx::rect(px + s * 0.15, py - s * 0.45, s * 0.25, 1.0, lit(0x4A7A3A, l));
        }
    }
}

/// The boulder the angler stands on, with moss and a few pebbles.
fn draw_boulder(l: &Light) {
    let (_, _, right, bottom) = gfx::edges();
    let base = lit(0x7A7870, l);
    let pts = [
        (204.0, bottom + 1.0),
        (214.0, 214.0),
        (236.0, 202.0),
        (268.0, 198.0),
        (300.0, 200.0),
        (right + 1.0, 204.0),
        (right + 1.0, bottom + 1.0),
    ];
    gfx::fill(&pts, shade(base, 0.7));
    let top = [
        (212.0, 220.0),
        (220.0, 210.0),
        (240.0, 203.0),
        (268.0, 200.0),
        (298.0, 202.0),
        (right + 1.0, 206.0),
        (right + 1.0, 222.0),
        (260.0, 226.0),
    ];
    gfx::fill(&top, base);
    gfx::fill(
        &[(226.0, 208.0), (244.0, 203.0), (270.0, 201.0), (286.0, 203.0), (262.0, 207.0), (236.0, 210.0)],
        shade(base, 1.2),
    );
    for (x, y, w) in [(240.0, 202.0, 10.0), (276.0, 199.0, 14.0), (300.0, 201.0, 8.0)] {
        gfx::rect(x, y, w, 1.0, lit(0x5A8A3A, l));
        gfx::rect(x + 2.0, y - 1.0, w - 4.0, 1.0, lit(0x7AAA4A, l));
    }
    for i in 0..6u32 {
        let x = 214.0 + hash(i) * 90.0;
        let y = 226.0 + hash(i + 3) * 12.0;
        gfx::line(x, y, x + 3.0 + hash(i + 7) * 4.0, y - 1.0, shade(base, 0.6));
    }
}

// ---- Putting it together ----------------------------------------------------------

/// The water's own colours at this spot: (surface, deep).
pub fn water_colors(spot: Spot, l: &Light) -> (Color, Color) {
    match spot {
        Spot::Sea => (l.sea, l.deep),
        Spot::Wetland => wet_water(l),
        Spot::Stream => stream_water(l),
    }
}

/// Everything behind the line and the rod.
pub fn draw_world(spot: Spot, cam: &Camera, l: &Light, time: f32) {
    draw_sky(cam, l, time);
    let (surface, deep) = water_colors(spot, l);
    match spot {
        Spot::Sea => {
            draw_sea_far(cam, l, time);
            draw_water(cam, l, surface, deep);
            draw_glitter(cam, l, surface, time);
            draw_cover_patches(cam, l, spot, surface, deep);
            draw_marks(cam, l, spot, surface, time);
            draw_gulls(l, time);
        }
        Spot::Wetland => {
            draw_wetland_far(cam, l);
            draw_water(cam, l, surface, deep);
            draw_wetland_reflection(cam, l, surface, time);
            draw_glitter(cam, l, surface, time);
            draw_marks(cam, l, spot, surface, time);
            draw_lilies(cam, l, surface, time);
            draw_reeds(l, time, false);
        }
        Spot::Stream => {
            draw_stream_far(cam, l, time);
            draw_water(cam, l, surface, deep);
            draw_glitter(cam, l, surface, time);
            draw_stream_banks(cam, l);
            draw_marks(cam, l, spot, surface, time);
            draw_stream_rocks(cam, l, time, surface);
        }
    }
}

/// What stands in front of the water: drawn after the line, before the rod.
pub fn draw_foreground(spot: Spot, l: &Light, time: f32) {
    match spot {
        Spot::Sea => draw_bow(l),
        Spot::Wetland => {
            draw_jetty(l, time);
            draw_reeds(l, time, true);
            draw_wetland_life(l, time);
        }
        Spot::Stream => draw_boulder(l),
    }
}

/// A small picture of a spot for menus, framed, drawn through the spot's own
/// camera squeezed into the box.
pub fn draw_postcard(spot: Spot, x: f32, y: f32, w: f32, h: f32, l: &Light, time: f32) {
    let (surface, deep) = water_colors(spot, l);
    let hz = (y + h * 0.48).floor();
    gfx::bands(x, y, w, hz - y, l.sky, l.horizon, 4);
    let land = |hex: u32, k: f32| hazed(lit(hex, l), l, k);
    match spot {
        Spot::Sea => {
            hill(
                &[
                    (x + w * 0.55, hz),
                    (x + w * 0.62, hz - h * 0.1),
                    (x + w * 0.8, hz - h * 0.14),
                    (x + w, hz - h * 0.08),
                ],
                hz,
                land(0x3F5E54, 0.4),
                land(0x6E9278, 0.35),
            );
            gfx::circle(x + w * 0.25, hz - h * 0.22, (h * 0.06).max(2.0), l.sun);
        }
        Spot::Wetland => {
            gfx::rect(x, hz - 3.0, w, 3.0, land(0x2F4E36, 0.3));
            let mut cx = x + 3.0;
            while cx < x + w - 2.0 {
                crown(cx, hz - 4.0, 3.0, land(0x2F4E36, 0.3), land(0x4E7A4A, 0.3));
                cx += 5.0;
            }
        }
        Spot::Stream => {
            hill(
                &[
                    (x, hz - h * 0.2),
                    (x + w * 0.3, hz - h * 0.38),
                    (x + w * 0.6, hz - h * 0.18),
                    (x + w, hz - h * 0.32),
                ],
                hz,
                land(0x4E6E62, 0.3),
                land(0x6A8A70, 0.3),
            );
            gfx::rect(x + w * 0.47, hz - h * 0.2, (w * 0.06).max(2.0), h * 0.2, lit(0xEAF6FF, l));
        }
    }
    gfx::bands(x, hz, w, y + h - hz, mix(surface, l.horizon, 0.35), deep, 4);
    for k in 0..5 {
        let yy = hz + 3.0 + k as f32 * (y + h - hz - 4.0) / 5.0;
        let off = (time * 8.0 + k as f32 * 17.0).rem_euclid(w * 0.8);
        gfx::rect(x + off, yy.floor(), (w * 0.12).max(2.0), 1.0, mix(l.foam, surface, 0.3));
    }
    match spot {
        Spot::Wetland => {
            for k in 0..4 {
                lily(
                    x + w * (0.18 + k as f32 * 0.22),
                    hz + h * (0.2 + (k % 2) as f32 * 0.14),
                    3.0 + (k % 2) as f32,
                    40 + k,
                    l,
                    surface,
                );
            }
            for k in 0..5 {
                let bx = x + 2.0 + k as f32 * 3.0;
                gfx::line(bx, y + h, bx + (time + k as f32).sin(), y + h * 0.45, lit(0x46663A, l));
            }
        }
        Spot::Stream => {
            gfx::fill(&[(x, hz), (x + w * 0.35, hz), (x, y + h)], lit(0x4E7A3E, l));
            gfx::fill(&[(x + w * 0.65, hz), (x + w, hz), (x + w, y + h)], lit(0x4E7A3E, l));
            for k in 0..3 {
                pine(x + 4.0 + k as f32 * 5.0, hz + 2.0, h * 0.3, land(0x1F4A3A, 0.2), land(0x3A7A54, 0.2));
                pine(x + w - 4.0 - k as f32 * 5.0, hz + 2.0, h * 0.28, land(0x1F4A3A, 0.2), land(0x3A7A54, 0.2));
            }
        }
        Spot::Sea => {
            gfx::fill(
                &[(x + w * 0.7, y + h), (x + w * 0.86, y + h * 0.82), (x + w, y + h * 0.86), (x + w, y + h)],
                lit(0xCDB793, l),
            );
        }
    }
    let _ = Align::Left;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_and_depth_are_sane() {
        for spot in SPOTS {
            assert!(!spot.cover().is_empty());
            for &(x, z, _) in spot.cover() {
                assert!(spot.is_water(V3::new(x, 0.0, z)), "{spot:?} cover on land");
                assert!(spot.depth(x, z) > 0.2);
            }
        }
        assert!((Spot::Sea.depth(0.0, 2.0) - 1.5).abs() < 1e-4);
    }
}
