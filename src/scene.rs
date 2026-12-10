//! The three fishing spots, drawn in code at 640×480 pixel resolution:
//! the bay seen over a wooden boat's bow, a reed wetland from a weathered
//! jetty, and a mountain stream from a mossy boulder under a waterfall.
//! Every surface keeps hard pixel edges, flat colours and Bayer dithering
//! under the hour's light (`sky`).

use crate::gfx::{self, mix, rgb, shade};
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
                // Clear shallow mountain cobble stream: ~0.22 m at banks, ~0.85 m mid-channel,
                // deepening to ~1.4 m in the plunge pool right under the waterfall.
                0.22 + 0.63 * (mid * std::f32::consts::PI).sin() + if (z - 30.0).abs() < 6.0 { 0.55 } else { 0.0 }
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

/// The sun's place in the sky (rises smoothly out of and sinks cleanly below the horizon).
fn sun_at(cam: &Camera, l: &Light) -> (f32, f32) {
    let (left, _, right, _) = gfx::edges();
    (
        left + 68.0 + l.sun_across * (right - left - 136.0),
        cam.horizon - l.sun_height * (cam.horizon - 52.0),
    )
}

/// The moon's place in the sky (independent continuous 24h orbital curve).
fn moon_at(cam: &Camera, l: &Light) -> (f32, f32) {
    let (left, _, right, _) = gfx::edges();
    (
        left + 68.0 + l.moon_across * (right - left - 136.0),
        cam.horizon - l.moon_height * (cam.horizon - 52.0),
    )
}

// ---- Sky ------------------------------------------------------------------

fn draw_sky(cam: &Camera, l: &Light, time: f32) {
    let (left, _, right, _) = gfx::edges();
    let hz = cam.horizon.floor();
    gfx::bands(left, 0.0, right - left, hz, l.sky, l.horizon, 12);

    // Night stars and a smooth milky star-dust band (fades smoothly with `l.night`).
    if l.night > 0.02 {
        let dust_k = ((l.night - 0.25) / 0.40).clamp(0.0, 1.0) * (1.0 - l.cloud).max(0.0);
        if dust_k > 0.01 {
            let dust = mix(l.sky, rgb(0x3a4d78), 0.25 * dust_k);
            for i in 0..7 {
                let bx = left + (right - left) * (0.14 + i as f32 * 0.12);
                let by = 18.0 + i as f32 * 14.0;
                gfx::dither(bx, by, 76.0, 22.0, dust, 1);
            }
        }
        for i in 0..86u32 {
            let x = (left + hash(i * 3 + 1) * (right - left)).floor();
            let y = (hash(i * 3 + 2) * (hz - 16.0)).floor();
            let tw = ((time * (0.8 + hash(i) * 2.2) + i as f32).sin() * 0.5 + 0.5) * l.night;
            let tint = match i % 5 {
                0 => rgb(0xd8e8ff),
                1 => rgb(0xfff2d2),
                _ => rgb(0xf4f6ff),
            };
            let c = mix(l.sky, tint, tw * (1.0 - y / hz * 0.65));
            gfx::px(x, y, c);
            if i % 8 == 0 && tw > 0.55 {
                let arm = if tw > 0.85 { 2.0 } else { 1.0 };
                let mid = mix(l.sky, c, 0.55);
                gfx::rect(x - arm, y, arm * 2.0 + 1.0, 1.0, mid);
                gfx::rect(x, y - arm, 1.0, arm * 2.0 + 1.0, mid);
                gfx::px(x, y, c);
            }
        }
    }

    // Sun on its own continuous arc (sinks genuinely behind the horizon terrain/ocean at sunset).
    let (sx, sy) = sun_at(cam, l);
    let clear = (1.0 - (l.cloud - 0.55).max(0.0) / 0.35).clamp(0.0, 1.0);
    if sy < hz + 34.0 && clear > 0.01 {
        let vis = ((hz + 34.0 - sy) / 24.0).clamp(0.0, 1.0) * clear;
        let behind = mix(l.sky, l.horizon, (sy / hz).clamp(0.0, 1.0));
        gfx::circle(sx, sy, 32.0, mix(behind, l.sun, 0.09 * vis));
        gfx::circle(sx, sy, 24.0, mix(behind, l.sun, 0.18 * vis));
        gfx::circle(sx, sy, 19.0, mix(behind, l.sun, 0.34 * vis));
        gfx::circle(sx, sy, 14.0, mix(behind, l.sun, vis));
        gfx::circle(sx - 3.0, sy - 3.0, 8.0, mix(behind, mix(l.sun, rgb(0xFFFFFF), 0.45), vis));
        gfx::circle(sx - 5.0, sy - 5.0, 3.0, mix(behind, rgb(0xFFFDF0), vis));
    }

    // Cratered moon on its own continuous night arc (rises cleanly from behind the horizon after sunset).
    let (mx, my) = moon_at(cam, l);
    if my < hz + 26.0 && clear > 0.01 {
        let vis = ((hz + 26.0 - my) / 22.0).clamp(0.0, 1.0) * clear;
        let moon = rgb(0xE8ECFF);
        let behind = mix(l.sky, l.horizon, (my / hz).clamp(0.0, 1.0));
        gfx::circle(mx, my, 22.0, mix(behind, moon, 0.08 * vis));
        gfx::circle(mx, my, 16.0, mix(behind, moon, 0.16 * vis));
        gfx::circle(mx, my, 12.0, mix(behind, moon, vis));
        let m1 = mix(behind, shade(moon, 0.86), vis);
        let m2 = mix(behind, shade(moon, 0.78), vis);
        gfx::ellipse(mx - 4.0, my - 3.0, 3.5, 2.5, m1);
        gfx::ellipse(mx + 3.0, my + 2.0, 4.0, 2.5, m1);
        gfx::ellipse(mx - 5.0, my + 4.0, 2.5, 2.0, m2);
        gfx::rect(mx + 2.0, my - 5.0, 3.0, 2.0, m2);
        gfx::px(mx - 1.0, my + 1.0, m2);
        gfx::circle(mx - 5.0, my - 5.0, 2.5, mix(behind, rgb(0xFFFFFF), vis));
    }

    // High thin cirrus wisps near the distant horizon (smooth day-to-night tint).
    let wind = 1.0 + l.wind as f32;
    let wisp_base = mix(rgb(0xfdf8ee), rgb(0x4a5d78), l.night);
    let wisp_c = mix(l.horizon, wisp_base, 0.35);
    for i in 0..4u32 {
        let span = right - left + 160.0;
        let x = left - 80.0 + (hash(i * 29 + 7) * span + time * wind * 0.55).rem_euclid(span);
        let y = hz - 24.0 - hash(i * 31) * 44.0;
        let w = 44.0 + hash(i * 37) * 56.0;
        gfx::rect(x, y, w, 2.0, wisp_c);
        gfx::rect(x + 10.0, y - 2.0, w * 0.55, 1.0, wisp_c);
    }

    // Volumetric 4-tone pixel cumulus clouds (smoothly blended across day/sunset/night).
    let count = 4 + (l.cloud * 5.0) as u32;
    let cloud_base = mix(rgb(0xf6f6ea), rgb(0x3b4d66), l.night);
    let cloud_crown = mix(mix(rgb(0xFFFFFF), l.sun, 0.28), rgb(0x8fa0ba), l.night);
    let rim_k = 0.45 - 0.30 * l.night;
    for i in 0..count {
        let span = right - left + 200.0;
        let x = left - 100.0 + (hash(i * 11) * span + time * wind * 1.5 * (0.6 + hash(i) * 0.6)).rem_euclid(span);
        let y = 26.0 + (hash(i * 13) * (hz * 0.54)).floor();
        let s = 0.75 + hash(i * 17) * 0.72 + l.cloud * 0.35;
        let body = mix(l.horizon, cloud_base, 0.68 - l.cloud * 0.28);
        let deep_sh = mix(body, l.sky, 0.48);
        let mid_sh = mix(body, l.sky, 0.26);
        let top = mix(body, cloud_crown, 0.62);
        let rim = mix(top, rgb(0xFFFFFF), rim_k);

        let puffs = [
            (-32.0, 5.0, 12.0),
            (-18.0, -1.0, 16.0),
            (-3.0, -7.0, 19.0),
            (13.0, -4.0, 17.0),
            (28.0, 2.0, 14.0),
            (38.0, 6.0, 9.0),
        ];
        // Deep flat-bottomed under-shadow.
        for &(dx, dy, r) in &puffs {
            gfx::ellipse(x + dx * s, y + dy * s + 4.0 * s, r * s * 1.02, r * s * 0.56, deep_sh);
        }
        gfx::rect(x - 38.0 * s, y + 6.0 * s, 78.0 * s, 5.0 * s, deep_sh);
        // Cool mid-shadow transition.
        for &(dx, dy, r) in &puffs {
            gfx::ellipse(x + dx * s, y + dy * s + 1.5 * s, r * s * 0.96, r * s * 0.52, mid_sh);
        }
        // Main lit cumulus body.
        for &(dx, dy, r) in &puffs {
            gfx::ellipse(x + dx * s - 1.0, y + dy * s - 1.0, r * s * 0.88, r * s * 0.46, body);
        }
        // Sunlit top crowns & bright rim flecks.
        for &(dx, dy, r) in &puffs[1..5] {
            gfx::ellipse(x + dx * s - 2.0, y + dy * s - r * s * 0.22, r * s * 0.64, r * s * 0.26, top);
            gfx::ellipse(x + dx * s - 3.0, y + dy * s - r * s * 0.30, r * s * 0.36, (r * s * 0.12).max(1.0), rim);
        }
        // Crisp horizontal cloud bottom trim.
        gfx::rect(x - 36.0 * s, y + 9.0 * s, 74.0 * s, 2.0, deep_sh);
    }
}

fn draw_gulls(l: &Light, time: f32) {
    let vis = ((0.68 - l.night) / 0.28).clamp(0.0, 1.0);
    if vis <= 0.01 {
        return;
    }
    let body = gfx::fade(mix(rgb(0xECEFF2), l.sky, 0.15), vis);
    let dark = gfx::fade(mix(rgb(0x2A3038), l.sky, 0.18), vis);
    for i in 0..4u32 {
        let t = time * (0.16 + i as f32 * 0.025) + i as f32 * 1.9;
        let x = (320.0 + (t * 0.7).sin() * 260.0).floor();
        let y = (70.0 + (t * 1.1).cos() * 28.0 + i as f32 * 16.0).floor();
        let k = if i == 3 { 0.7 } else { 1.0 };
        let flap = (time * 4.8 + i as f32 * 1.3).sin();
        let tip_y = flap * 4.5 * k;
        let mid_y = -2.5 * k + flap * 1.8 * k;
        // Articulated 4-segment gull wings (bright inner wing + dark outer tip).
        gfx::stroke(x - 1.0, y, x - 5.0 * k, y + mid_y, 2.0 * k, body);
        gfx::stroke(x + 1.0, y, x + 5.0 * k, y + mid_y, 2.0 * k, body);
        gfx::line(x - 5.0 * k, y + mid_y, x - 9.0 * k, y + tip_y, dark);
        gfx::line(x + 5.0 * k, y + mid_y, x + 9.0 * k, y + tip_y, dark);
        gfx::rect(x - 1.0, y, 3.0, 2.0, dark);
    }
}

/// The wooden fishing boat's bow under the rod at 640×480: bevelled gunwale,
/// perspective deck planks with wood grain and nails, 3D brass cleat, coiled
/// hemp rope and bait bucket rim.
fn draw_bow(l: &Light) {
    let (_, _, right, _) = gfx::edges();
    let k = 480.0 / 448.0;
    let edge = right + 2.0;
    let at = |x: f32, y: f32| if x >= 368.0 { (edge, y * k) } else { ((x + 80.0) * k + 80.0, y * k) };
    let shape = |pts: &[(f32, f32)], hex: u32| {
        let p: Vec<(f32, f32)> = pts.iter().map(|&(x, y)| at(x, y)).collect();
        gfx::fill(&p, lit(hex, l));
    };

    // Dark hull outline lip along the outer bow curve.
    shape(&[(285.0, 448.0), (326.0, 388.0), (337.0, 380.0), (349.0, 382.0), (368.0, 392.0), (368.0, 448.0)], 0x26323c);
    // Sunlit painted gunwale cap rail.
    shape(&[(288.0, 448.0), (328.0, 390.0), (338.0, 382.0), (348.0, 384.0), (368.0, 394.0), (368.0, 448.0)], 0xf7f0dd);
    // Warm shaded inner gunwale trim.
    shape(&[(298.0, 448.0), (333.0, 397.0), (341.0, 390.0), (350.0, 393.0), (368.0, 402.0), (368.0, 448.0)], 0xd0ba94);
    // Deep shadow lip under the gunwale.
    shape(&[(306.0, 448.0), (339.0, 401.0), (345.0, 397.0), (368.0, 409.0), (368.0, 448.0)], 0x6e523a);
    // Main teak deck planks in varied warm tones.
    shape(&[(316.0, 448.0), (344.0, 408.0), (349.0, 405.0), (368.0, 415.0), (368.0, 448.0)], 0xad8960);
    shape(&[(338.0, 417.0), (346.0, 406.0), (368.0, 417.0), (368.0, 425.0)], 0x9f7951);
    shape(&[(323.0, 436.0), (333.0, 423.0), (368.0, 427.0), (368.0, 439.0)], 0xbe986d);
    shape(&[(315.0, 448.0), (322.0, 438.0), (368.0, 441.0), (368.0, 448.0)], 0xc6a174);

    // Crisp dark plank seams + sunlit lower plank bevels + wood grain streaks.
    let seam = |a: (f32, f32), b: (f32, f32), hex: u32, hi_hex: u32| {
        let (p, q) = (at(a.0, a.1), at(b.0, b.1));
        let qx = if b.0 >= 367.0 { edge } else { q.0 };
        gfx::stroke(p.0, p.1, qx, q.1, 2.0, lit(hex, l));
        gfx::line(p.0, p.1 + 2.0, qx, q.1 + 2.0, lit(hi_hex, l));
    };
    seam((342.0, 411.0), (367.0, 420.0), 0x7a5838, 0xc8a478);
    seam((332.0, 424.0), (367.0, 429.0), 0x725132, 0xd0ae82);
    seam((322.0, 437.0), (367.0, 442.0), 0x785636, 0xd4b286);

    // Subtle wood grain lines along the deck.
    for (a, b) in [
        ((336.0, 428.0), (355.0, 431.0)),
        ((326.0, 441.0), (348.0, 443.0)),
        ((346.0, 415.0), (364.0, 421.0)),
    ] {
        let (p, q) = (at(a.0, a.1), at(b.0, b.1));
        gfx::line(p.0, p.1, q.0, q.1, lit(0x96724a, l));
    }

    // Recessed dark brass/iron deck nail heads with tiny specular glint.
    for (x, y) in [(330.0, 427.0), (345.0, 430.0), (356.0, 432.0), (335.0, 440.0), (352.0, 442.0), (344.0, 417.0)] {
        let (nx, ny) = at(x, y);
        gfx::rect(nx, ny, 2.0, 2.0, lit(0x4a301a, l));
        gfx::px(nx, ny, lit(0x8a6842, l));
    }

    // Detailed 3D brass cleat on the gunwale.
    let (cx, cy) = at(352.0, 399.0);
    gfx::rect(cx - 7.0, cy + 2.0, 15.0, 3.0, lit(0x6e5434, l));
    gfx::rect(cx - 4.0, cy + 1.0, 9.0, 3.0, lit(0x7c5a22, l));
    gfx::rect(cx - 8.0, cy - 1.0, 17.0, 3.0, lit(0xd2a84e, l));
    gfx::rect(cx - 7.0, cy - 1.0, 15.0, 1.0, lit(0xffe494, l));
    gfx::px(cx - 2.0, cy + 2.0, lit(0x4a3414, l));
    gfx::px(cx + 2.0, cy + 2.0, lit(0x4a3414, l));

    // Detailed coiled hemp rope on the deck with drop shadow and twisted turns.
    let (rx, ry) = at(357.0, 435.0);
    let rcx = rx + 6.0;
    let rcy = ry + 1.0;
    gfx::ellipse(rcx + 2.0, rcy + 2.0, 15.0, 7.0, lit(0x64482c, l));
    for (i, r) in [13.5f32, 10.5, 7.5, 4.5].iter().enumerate() {
        let col = lit(if i % 2 == 0 { 0x987846 } else { 0xd8bc82 }, l);
        let hi = lit(0xf0daa4, l);
        gfx::ellipse(rcx, rcy - i as f32 * 1.4, *r, r * 0.44 + 0.5, col);
        if i % 2 == 1 {
            gfx::ellipse(rcx - 2.0, rcy - i as f32 * 1.4 - 1.0, *r * 0.65, r * 0.22, hi);
        }
    }
    gfx::ellipse(rcx, rcy - 4.5, 2.5, 1.2, lit(0x765836, l));
}

// ---- The wetland ----------------------------------------------------------------

fn wet_water(l: &Light) -> (Color, Color) {
    (mix(l.sea, lit(0x3E6A4A, l), 0.6), mix(l.deep, lit(0x1E3A2A, l), 0.65))
}

/// Swaying reeds, arching blades and velvet cattails. `near` frames the foreground.
fn draw_reeds(l: &Light, time: f32, near: bool) {
    let (left, _, right, bottom) = gfx::edges();
    let count = if near { 26 } else { 20 };
    for i in 0..count {
        let seed = i as u32 + if near { 500 } else { 0 };
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        if near && side > 0.0 && hash(seed) > 0.35 {
            continue; // Leave space for the wooden jetty on the right.
        }
        let edge = if side < 0.0 { left } else { right };
        let inset = hash(seed + 1) * if near { 96.0 } else { 72.0 };
        let x = (edge - side * inset).floor();
        let base = if near { bottom + 4.0 } else { bottom - 124.0 + hash(seed + 2) * 36.0 };
        let h = if near { 176.0 + hash(seed + 3) * 142.0 } else { 68.0 + hash(seed + 3) * 46.0 };
        let sway = (time * (0.9 + hash(seed + 4) * 0.5) + hash(seed) * 6.0).sin() * if near { 8.0 } else { 4.0 };
        let lean = -side * (6.0 + hash(seed + 5) * 18.0);
        let pts: Vec<(f32, f32)> = (0..=7)
            .map(|k| {
                let t = k as f32 / 7.0;
                ((x + (lean + sway) * t * t).floor(), (base - h * t).floor())
            })
            .collect();
        let outline = lit(if near { 0x1A2E16 } else { 0x2F4828 }, l);
        let dark = lit(if near { 0x2F5228 } else { 0x46683A }, l);
        let pale = lit(if near { 0x90AC5E } else { 0x9EB474 }, l);
        let w = if near { 6.0 } else { 4.0 };
        gfx::ribbon(&pts, w + 1.5, 2.0, outline);
        gfx::ribbon(&pts, w, 1.2, dark);
        // Sunlit edge & stalk node joints.
        for p in pts.windows(2).take(5) {
            gfx::line(p[0].0 + 1.0, p[0].1, p[1].0 + 1.0, p[1].1, pale);
        }
        if near {
            for &node in &[pts[2], pts[4]] {
                gfx::rect(node.0 - 2.0, node.1, 4.0, 2.0, outline);
            }
        }
        if hash(seed + 6) > 0.48 {
            // Plump velvet cattail head with dark border, sunlit ridge and top spike.
            let (tx, ty) = pts[5];
            let (hw, hh) = if near { (7.0, 20.0) } else { (4.0, 11.0) };
            gfx::panel(tx - hw / 2.0 - 1.0, ty - hh / 2.0 - 1.0, hw + 2.0, hh + 2.0, lit(0x2E1A0E, l));
            gfx::panel(tx - hw / 2.0, ty - hh / 2.0, hw, hh, lit(0x6C4224, l));
            gfx::rect(tx - hw / 2.0 + 1.0, ty - hh / 2.0 + 1.0, (hw * 0.35).max(1.0), hh - 2.0, lit(0x9E6C3E, l));
            gfx::stroke(tx, ty - hh / 2.0 - 1.0, pts[7].0, pts[7].1, 1.5, dark);
        } else {
            // Arching companion reed blade.
            let (bx, by) = pts[2];
            let tip = ((bx - side * h * 0.24 + sway).floor(), (by - h * 0.22).floor());
            let mid = ((bx + tip.0) * 0.5, by - h * 0.18);
            gfx::ribbon(&[(bx, by), mid, tip], w * 0.85, 1.0, dark);
            gfx::line(bx + 1.0, by, mid.0 + 1.0, mid.1, pale);
        }
    }
}

fn draw_wetland_life(l: &Light, time: f32) {
    let firefly_k = ((l.night - 0.22) / 0.35).clamp(0.0, 1.0);
    if firefly_k > 0.01 {
        // Warm pulsing fireflies fading in smoothly at dusk.
        for i in 0..20u32 {
            let x = (60.0 + hash(i) * 520.0 + (time * 0.4 + i as f32).sin() * 28.0).floor();
            let y = (250.0 + hash(i + 9) * 180.0 + (time * 0.7 + i as f32 * 2.0).cos() * 16.0).floor();
            let on = ((time * 1.5 + hash(i) * 6.0).sin() * 0.5 + 0.5).powf(2.0) * firefly_k;
            if on > 0.08 {
                let halo = gfx::fade(rgb(0xC8FF68), on * 0.22);
                let glow = gfx::fade(rgb(0xE2FF90), on * 0.45);
                gfx::circle(x, y, 5.0, halo);
                gfx::rect(x - 3.0, y, 7.0, 1.0, glow);
                gfx::rect(x, y - 3.0, 1.0, 7.0, glow);
                gfx::rect(x - 1.0, y - 1.0, 2.0, 2.0, gfx::fade(mix(rgb(0x9AB848), rgb(0xF8FFD6), on), on.min(1.0)));
            }
        }
    }
    let dragonfly_k = ((0.42 - l.night) / 0.24).clamp(0.0, 1.0);
    if dragonfly_k > 0.01 {
        // Iridescent dragonflies fading out smoothly at dusk.
        for i in 0..3u32 {
            let t = time * 0.34 + i as f32 * 2.4;
            let x = (320.0 + (t * 0.9).sin() * 220.0 + (t * 2.3).sin() * 34.0).floor();
            let y = (275.0 + (t * 1.3).cos() * 72.0).floor();
            let c = lit(match i {
                0 => 0x2F8AE0,
                1 => 0xD24432,
                _ => 0x38A86A,
            }, l);
            let dark = gfx::fade(shade(c, 0.55), dragonfly_k);
            gfx::rect(x - 9.0, y, 16.0, 2.0, gfx::fade(c, dragonfly_k));
            for s in 0..4 {
                gfx::px(x - 7.0 + s as f32 * 3.0, y + 1.0, dark);
            }
            gfx::rect(x + 7.0, y - 1.0, 3.0, 3.0, dark);
            gfx::px(x + 9.0, y - 1.0, gfx::fade(lit(0xF8F4D0, l), dragonfly_k));
            let flap = (time * 32.0 + i as f32).sin() > 0.0;
            let wing = gfx::fade(lit(0xE0F0FC, l), 0.78 * dragonfly_k);
            if flap {
                gfx::ellipse(x + 2.0, y - 4.0, 5.0, 1.5, wing);
                gfx::ellipse(x - 2.0, y - 3.0, 4.0, 1.2, wing);
            } else {
                gfx::ellipse(x + 2.0, y + 3.0, 5.0, 1.5, wing);
                gfx::ellipse(x - 2.0, y + 2.5, 4.0, 1.2, wing);
            }
        }
    }
}

/// The weathered wooden jetty in the wetland foreground: mossy pilings,
/// textured planks, detailed tackle box, and glowing brass storm lantern.
fn draw_jetty(l: &Light, time: f32) {
    let (_, _, right, bottom) = gfx::edges();
    let x0 = 428.0;
    let top = 412.0;

    // Pilings driven into the water with wet mossy waterline & reflections.
    for (px, h) in [(x0 + 12.0, 38.0), (right - 22.0, 44.0)] {
        gfx::rect(px - 1.0, top - 9.0, 10.0, h + 1.0, lit(0x2E1E12, l));
        gfx::rect(px, top - 8.0, 8.0, h, lit(0x5A3C22, l));
        gfx::rect(px, top - 8.0, 2.0, h, lit(0x825A36, l));
        gfx::rect(px + 6.0, top - 8.0, 2.0, h, lit(0x422A16, l));
        // Rope lashing & wet waterline algae band.
        gfx::rect(px - 1.0, top - 2.0, 10.0, 3.0, lit(0xA68854, l));
        gfx::rect(px, top - 8.0 + h - 6.0, 8.0, 6.0, lit(0x2B442A, l));
        let wob = ((time * 2.0 + px).sin() * 2.0).round();
        gfx::rect(px + wob, top - 8.0 + h, 8.0, 5.0, lit(0x203828, l));
        gfx::rect(px - wob, top - 2.0 + h, 6.0, 3.0, lit(0x182C20, l));
    }

    // Perspective wooden deck planks.
    let deck = [(x0, top), (right + 2.0, top - 12.0), (right + 2.0, bottom + 2.0), (x0 - 28.0, bottom + 2.0)];
    gfx::quad(deck, lit(0x8A6238, l));
    for k in 0..8 {
        let t = k as f32 / 8.0;
        let y = top + (bottom - top) * t;
        let xa = x0 - 28.0 * t;
        let dy = -12.0 * (1.0 - t);
        gfx::stroke(xa, y, right + 2.0, y + dy, 2.0, lit(0x4E321C, l));
        gfx::line(xa, y + 2.0, right + 2.0, y + 2.0 + dy, lit(0xAE8250, l));
        // Subtle plank grain & nail heads.
        let nx = xa + 24.0 + (k % 3) as f32 * 44.0;
        let ny = y + dy * ((nx - xa) / (right - xa).max(1.0)) + 5.0;
        gfx::rect(nx, ny, 2.0, 2.0, lit(0x3A2412, l));
        gfx::line(nx + 12.0, ny, nx + 48.0, ny - 1.0, lit(0x76522E, l));
    }
    gfx::stroke(x0, top, right + 2.0, top - 12.0, 2.0, lit(0xC89866, l));
    gfx::stroke(x0 - 28.0, bottom, x0, top, 3.0, lit(0x3E2614, l));

    // Detailed cobalt-blue tackle box with lid, clasps, handle and cast shadow.
    let (bx, by) = (x0 + 60.0, top + 22.0);
    gfx::rect(bx + 4.0, by + 16.0, 34.0, 4.0, lit(0x462E18, l));
    gfx::rect(bx - 1.0, by - 1.0, 34.0, 18.0, lit(0x162838, l));
    gfx::rect(bx, by, 32.0, 16.0, lit(0x2C6898, l));
    gfx::rect(bx, by, 32.0, 5.0, lit(0x4C90CE, l));
    gfx::rect(bx + 2.0, by + 1.0, 28.0, 1.0, lit(0x88C2F4, l));
    gfx::rect(bx, by + 5.0, 32.0, 1.0, lit(0x1A4266, l));
    // Carrying handle & twin brass latches.
    gfx::rect(bx + 10.0, by - 5.0, 12.0, 2.0, lit(0x1E3A55, l));
    gfx::rect(bx + 10.0, by - 3.0, 2.0, 3.0, lit(0x1E3A55, l));
    gfx::rect(bx + 20.0, by - 3.0, 2.0, 3.0, lit(0x1E3A55, l));
    gfx::rect(bx + 7.0, by + 5.0, 4.0, 4.0, lit(0xD4AA52, l));
    gfx::rect(bx + 21.0, by + 5.0, 4.0, 4.0, lit(0xD4AA52, l));

    // Detailed brass storm lantern with smooth dusk-to-night glow ramp.
    let (lx, ly) = (x0 + 128.0, top + 6.0);
    let lamp_on = ((l.night - 0.15) / 0.30).clamp(0.0, 1.0);
    if lamp_on > 0.01 {
        gfx::ellipse(lx + 5.0, ly + 15.0, 38.0, 12.0, gfx::fade(rgb(0xFFB848), 0.14 * lamp_on));
        gfx::circle(lx + 5.0, ly + 8.0, 24.0, gfx::fade(rgb(0xFFD06A), 0.12 * lamp_on));
        gfx::circle(lx + 5.0, ly + 8.0, 14.0, gfx::fade(rgb(0xFFE698), 0.20 * lamp_on));
    }
    gfx::rect(lx + 1.0, ly + 15.0, 12.0, 3.0, lit(0x3E2816, l));
    gfx::rect(lx - 1.0, ly + 12.0, 12.0, 4.0, lit(0x303236, l));
    gfx::rect(lx, ly, 10.0, 13.0, lit(0x282A2E, l));
    let lamp = mix(lit(0xC8B890, l), rgb(0xFFD474), lamp_on);
    gfx::rect(lx + 2.0, ly + 3.0, 6.0, 9.0, lamp);
    if lamp_on > 0.1 {
        let fl = ((time * 11.0).sin() > 0.0) as i32 as f32;
        gfx::rect(lx + 4.0, ly + 5.0 - fl, 2.0, 5.0 + fl, gfx::fade(rgb(0xFFFBE0), lamp_on));
    }
    // Lantern guard wire & vented hood.
    gfx::rect(lx + 5.0, ly + 3.0, 1.0, 9.0, lit(0x3A3A38, l));
    gfx::rect(lx - 1.0, ly, 12.0, 3.0, lit(0x46484E, l));
    gfx::rect(lx + 2.0, ly - 4.0, 6.0, 4.0, lit(0x32343A, l));
    gfx::ring(lx + 5.0, ly - 4.0, 3.5, 2.5, lit(0x787C82, l));
}

// ---- The stream -----------------------------------------------------------------

fn stream_water(l: &Light) -> (Color, Color) {
    (mix(l.sea, lit(0x5CA8B0, l), 0.55), mix(l.deep, lit(0x235A62, l), 0.55))
}

/// The sculpted mossy riverside boulder the angler stands on at 640×480.
fn draw_boulder(l: &Light) {
    let (_, _, right, bottom) = gfx::edges();
    let base = lit(0x7A7870, l);
    let deep = shade(base, 0.56);
    let dark = shade(base, 0.74);
    let hi = shade(base, 1.24);
    let rim = shade(base, 1.40);

    // Outer dark boulder outline & deep lower shadow.
    let pts = [
        (406.0, bottom + 2.0),
        (426.0, 426.0),
        (470.0, 402.0),
        (534.0, 394.0),
        (600.0, 398.0),
        (right + 2.0, 406.0),
        (right + 2.0, bottom + 2.0),
    ];
    gfx::fill(&pts, deep);

    let mid = [
        (416.0, bottom + 2.0),
        (434.0, 430.0),
        (474.0, 406.0),
        (536.0, 398.0),
        (600.0, 402.0),
        (right + 2.0, 410.0),
        (right + 2.0, bottom + 2.0),
    ];
    gfx::fill(&mid, dark);

    // Sculpted upper granite ledge.
    let top = [
        (426.0, 442.0),
        (440.0, 420.0),
        (480.0, 406.0),
        (536.0, 400.0),
        (596.0, 404.0),
        (right + 2.0, 412.0),
        (right + 2.0, 444.0),
        (520.0, 452.0),
    ];
    gfx::fill(&top, base);

    // Sunlit top plane & rim highlight.
    gfx::fill(
        &[(452.0, 416.0), (488.0, 406.0), (540.0, 402.0), (576.0, 406.0), (528.0, 416.0), (472.0, 422.0)],
        hi,
    );
    gfx::line(476.0, 406.0, 536.0, 401.0, rim);
    gfx::line(536.0, 401.0, 594.0, 405.0, rim);

    // Granite strata cracks & surface pebbles.
    for i in 0..9u32 {
        let x = 428.0 + hash(i) * 184.0;
        let y = 446.0 + hash(i + 3) * 28.0;
        gfx::stroke(x, y, x + 8.0 + hash(i + 7) * 10.0, y - 2.0, 2.0, deep);
        gfx::line(x, y + 2.0, x + 8.0 + hash(i + 7) * 10.0, y, hi);
    }

    // Lush mossy cushions with tiny grass sprouts.
    for (x, y, w) in [(478.0, 404.0, 24.0), (550.0, 398.0, 32.0), (602.0, 402.0, 20.0)] {
        gfx::ellipse(x + w * 0.5, y + 2.0, w * 0.55, 4.0, lit(0x3C6828, l));
        gfx::ellipse(x + w * 0.48, y, w * 0.48, 3.0, lit(0x5E943C, l));
        gfx::rect(x + 4.0, y - 2.0, w - 10.0, 2.0, lit(0x84BC52, l));
        gfx::line(x + w * 0.3, y - 2.0, x + w * 0.3 - 2.0, y - 7.0, lit(0x76AE48, l));
        gfx::line(x + w * 0.6, y - 2.0, x + w * 0.6 + 2.0, y - 6.0, lit(0x5E943C, l));
    }

    // Scattered wet river pebbles resting on the boulder shelf.
    for (px, py, rx) in [(458.0, 428.0, 5.0), (470.0, 432.0, 3.5), (512.0, 436.0, 4.5)] {
        gfx::ellipse(px, py + 1.0, rx, rx * 0.5, deep);
        gfx::ellipse(px, py, rx * 0.9, rx * 0.45, lit(0x989488, l));
        gfx::px(px - rx * 0.3, py - 1.0, rim);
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

/// Subtle animated water sparkles and wave caps over the realistic water texture.
fn draw_marks_live(cam: &Camera, l: &Light, spot: Spot, surface: Color, time: f32) {
    let size = [0.45, 0.9, 1.3, 1.7][l.wind.min(3)] * if spot == Spot::Stream { 1.15 } else { 1.0 };
    let drift = match spot {
        Spot::Stream => time * 1.7,
        Spot::Sea => time * 0.48,
        Spot::Wetland => time * 0.08,
    };
    let rows = if spot == Spot::Wetland { 16 } else { 22 };
    for row in 0..rows {
        let z0 = 2.0 * 1.16f32.powi(row);
        for k in 0..5u32 {
            let seed = row as u32 * 37 + k;
            let span = z0 * 0.16;
            let z = z0 + (hash(seed) * span - drift).rem_euclid(span);
            let x = (hash(seed + 99) - 0.5) * (6.2 + z * 1.65) + (time * 0.4 + seed as f32).sin() * 0.15;
            if !spot.is_water(V3::new(x, 0.0, z)) {
                continue;
            }
            let Some((px, py, d)) = cam.project(V3::new(x, 0.0, z)) else { continue };
            let w = (cam.scale(d) * 0.28 * size).clamp(2.0, 26.0).round();
            let life = (time * 0.95 + hash(seed + 3) * 6.0).sin();
            if life < 0.05 {
                continue;
            }
            let far = (z / 52.0).min(1.0);
            let alpha = ((life - 0.05) * (1.0 - far * 0.6) * if spot == Spot::Wetland { 0.34 } else { 0.52 }).clamp(0.0, 0.65);
            let cap = mix(l.foam, rgb(0xFFFFFF), 0.35);
            let trough = shade(surface, 0.65);
            gfx::rect(px - w / 2.0, py + 1.0, w, 1.0, gfx::fade(trough, alpha * 0.55));
            gfx::rect(px - w * 0.38, py, (w * 0.76).max(2.0), if w >= 12.0 { 2.0 } else { 1.0 }, gfx::fade(cap, alpha));
        }
    }
}

/// Translucent sun or moon glitter column over the realistic water texture, fading smoothly
/// as each body rises from or sinks below the horizon.
fn draw_glitter_body(
    cam: &Camera,
    l: &Light,
    spot: Spot,
    bx: f32,
    by: f32,
    warm: Color,
    spark: Color,
    strength: f32,
    time: f32,
) {
    let vis = ((cam.horizon + 18.0 - by) / 36.0).clamp(0.0, 1.0) * strength * (1.0 - l.cloud).clamp(0.0, 1.0);
    if vis <= 0.01 {
        return;
    }
    let start_y = match spot {
        Spot::Sea => cam.horizon + 4.0,
        Spot::Wetland => cam.horizon + 14.0,
        Spot::Stream => cam.horizon + 26.0,
    };
    for i in 0..24 {
        let fi = i as f32;
        let frac = fi / 23.0;
        let w = (8.0 + fi * 2.2 + 4.0 * (1.4 * time + fi * 0.8).sin()).max(4.0);
        let x = bx + 3.0 * (time * 1.1 + fi * 0.7).sin();
        let y = start_y + fi * 5.0 + frac * frac * 22.0;
        let (mut x0, mut x1) = (x - w / 2.0, x + w / 2.0);
        if spot == Spot::Stream {
            // Keep sun glitter strictly inside the widening mountain river channel, never over grassy banks.
            let depth = ((y - (cam.horizon + 16.0)) / 246.0).clamp(0.0, 1.0);
            let river_l = 247.0 - depth * 295.0;
            let river_r = 392.0 + depth * 295.0;
            x0 = x0.max(river_l);
            x1 = x1.min(river_r);
            if x1 <= x0 + 2.0 {
                continue;
            }
        }
        let bw = x1 - x0;
        let alpha = ((0.44 - 0.014 * fi) * vis).clamp(0.0, 0.55);
        gfx::rect(x0, y, bw, 2.0, gfx::fade(warm, alpha));
        if i % 2 == 0 {
            let cw = bw * 0.42;
            let cx = (x0 + x1) * 0.5;
            gfx::rect(cx - cw / 2.0, y, cw, 1.0, gfx::fade(spark, (alpha * 1.2).min(0.75)));
        }
        if i % 3 == 1 {
            let k = (time * 3.0 + fi * 1.7).sin();
            if k > 0.32 {
                let gx = ((x0 + x1) * 0.5 + k * bw * 0.45).round();
                if gx >= x0 && gx <= x1 {
                    gfx::rect(gx, y - 1.0, 2.0, 2.0, gfx::fade(spark, 0.85 * vis));
                }
            }
        }
    }
}

fn draw_glitter_live(cam: &Camera, l: &Light, spot: Spot, time: f32) {
    let (sx, sy) = sun_at(cam, l);
    draw_glitter_body(cam, l, spot, sx, sy, mix(rgb(0xFFCC86), l.sun, 0.45), rgb(0xFFF9DC), 1.0, time);
    let (mx, my) = moon_at(cam, l);
    draw_glitter_body(cam, l, spot, mx, my, rgb(0xCFD8F4), rgb(0xF2F6FF), 0.9, time);
}

/// Animated waterfall spray and plunge-pool mist aligned to the mountain stream backdrop.
fn draw_stream_waterfall_fx(cam: &Camera, l: &Light, time: f32) {
    let dy = (cam.horizon - 218.0).round();
    // Waterfall falls down x=320 (856-wide x=428 -> 640-wide x=320), y=114..226.
    let cx = 320.0;
    let top = 114.0 + dy;
    let bot = 224.0 + dy;
    let span = bot - top;
    let bright = lit(0xF6FCFF, l);
    let mist = mix(lit(0xE8F6FF, l), l.horizon, 0.3);
    for i in 0..10u32 {
        let fi = i as f32;
        let t = (time * (1.8 + (i % 3) as f32 * 0.3) + fi * 0.11).fract();
        let x = cx - 8.0 + (i % 5) as f32 * 3.5 - t * 6.0;
        let y = top + t * span;
        gfx::rect(x.round(), y.round(), 2.0, 7.0, gfx::fade(bright, 0.72));
    }
    for k in 0..8u32 {
        let t = (time * 0.95 + hash(k) * 3.0).fract();
        let mx = cx - 6.0 + (hash(k + 5) - 0.5) * 34.0;
        let my = bot - t * 12.0;
        gfx::ellipse(mx, my, 5.0 + t * 9.0, 2.0 + t * 3.0, gfx::fade(mist, (1.0 - t) * 0.55));
    }
}

/// Pulsing lighthouse beacon & night searchlight beam aligned to the sea backdrop's headland.
fn draw_sea_lighthouse_fx(cam: &Camera, l: &Light, time: f32) {
    let (_, _, right, _) = gfx::edges();
    let dy = (cam.horizon - 218.0).round();
    // Lighthouse lantern sits at x=750 in the 856-wide texture -> x=642 in 640-wide canvas.
    let lx = 642.0;
    if lx > right - 4.0 {
        return;
    }
    let ly = 186.0 + dy;
    let pulse = 0.35 + 0.65 * ((time * 2.2).sin() * 0.5 + 0.5).powi(2);
    let beam = ((l.night - 0.15) / 0.35).clamp(0.0, 1.0);
    if beam > 0.01 {
        let sweep = (time * 0.9).sin();
        let bx = lx - 140.0 + sweep * 40.0;
        let by = ly - 16.0 - sweep.abs() * 14.0;
        gfx::tri(
            (lx, ly),
            (bx, by - 14.0),
            (bx, by + 18.0),
            gfx::fade(rgb(0xfff0b0), beam * 0.22 * pulse),
        );
    }
    gfx::circle(lx, ly, 8.0, gfx::fade(rgb(0xffe69c), (0.18 + l.night * 0.35) * pulse));
    gfx::circle(lx, ly, 3.0, gfx::fade(rgb(0xfff8dc), (0.45 + l.night * 0.5) * pulse));
}

/// Everything behind the line and the rod.
pub fn draw_world(spot: Spot, cam: &Camera, l: &Light, time: f32) {
    draw_sky(cam, l, time);
    let (surface, _deep) = water_colors(spot, l);
    // Natural time-of-day lighting over the sky-keyed realistic landscape backdrop.
    let world_tint = mix(l.tint, rgb(0x283454), l.night * 0.42);
    gfx::world_backdrop(spot.index() as usize, cam.horizon, time, world_tint);
    draw_glitter_live(cam, l, spot, time);
    draw_marks_live(cam, l, spot, surface, time);
    match spot {
        Spot::Sea => {
            draw_sea_lighthouse_fx(cam, l, time);
            draw_gulls(l, time);
        }
        Spot::Wetland => {
            draw_reeds(l, time, false);
        }
        Spot::Stream => {
            draw_stream_waterfall_fx(cam, l, time);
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
