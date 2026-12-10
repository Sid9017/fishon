//! The rod: a reduced-order elastic beam that bends under the cast's
//! acceleration and the line's load, posed in 3D as 65 points along a curved
//! blank. Ported from the H106 game's `RodPhysics` and `rod_pose`: the same
//! storyboard rest pose, Rodrigues rotation about the casting axis, distributed
//! bending by the rod's action, and the bend towards a fish while fighting.

use crate::rope::V3;

/// Fixed physics step, seconds.
pub const H: f32 = 1.0 / 120.0;
/// The handle angle at rest, radians.
pub const REST: f32 = -1.98;
/// Raised behind the shoulder, loaded for a cast.
pub const AIM: f32 = -1.56;
/// Pointing out over the water after the cast.
pub const FORWARD: f32 = -2.62;
/// The rotation axis of the casting stroke (unit).
const AXIS: V3 = V3::new(0.75, 0.5, 0.433_012_7);
/// Points along the blank.
pub const POINTS: usize = 65;
/// Where the rod's butt rests on the boat, and the casting range is measured from.
pub const BUTT: (f32, f32) = (0.915, 1.3);
/// Where a landed fish comes over the rail.
pub const RAIL: (f32, f32) = (1.05, 1.85);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    UL,
    L,
    ML,
    M,
    MH,
    H,
}

impl Power {
    pub fn stiffness(self) -> f32 {
        match self {
            Power::UL => 0.55,
            Power::L => 0.75,
            Power::ML => 1.0,
            Power::M => 1.25,
            Power::MH => 1.6,
            Power::H => 2.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    R,
    RF,
    F,
    XF,
}

impl Action {
    /// Where along the blank the bend starts, 0..1.
    pub fn onset(self) -> f32 {
        match self {
            Action::R => 0.12,
            Action::RF => 0.28,
            Action::F => 0.48,
            Action::XF => 0.64,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Action::R => "R",
            Action::RF => "RF",
            Action::F => "F",
            Action::XF => "XF",
        }
    }
}

/// The kind of casting a rod does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Spinning and baitcasting rods for lures.
    Lure,
    /// Long float rods for bait under a float.
    Float,
    /// Fly rods: false casts, then the line shoots.
    Fly,
}

/// Inputs to the beam for one step.
#[derive(Clone, Copy, Debug, Default)]
pub struct Load {
    pub handle_angle: f32,
    /// The lure's weight in grams while it is being thrown.
    pub lure_g: f32,
    /// The line's pull, newtons.
    pub line_n: f32,
    /// The reel's drag limit, newtons.
    pub drag_n: f32,
    /// Elastic backswing load stored in the blank while loading a cast, newtons.
    pub backswing_n: f32,
}

#[derive(Clone, Debug)]
pub struct Rod {
    pub length_m: f32,
    omega: f32,
    damping: f32,
    ei: f32,
    /// Deflection of the blank, radians at the tip.
    pub q: f32,
    v: f32,
    /// The handle angle, radians.
    pub angle: f32,
    last_speed: f32,
    /// Turned left or right about the vertical, radians (aim, and the fight's side pull).
    pub yaw: f32,
    /// Casting roll plane: -1 backhand (tilted left), 0 overhead, +1 sidearm (tilted right).
    pub cast_roll: f32,
    /// While fighting: the unit direction from the tip to the fish.
    pub fight_dir: Option<V3>,
    /// 0..1: how far the rod has swung over the rail to lift a fish.
    pub rail_blend: f32,
    /// Segment vectors of the rest pose scaled to this rod, with their bend weights.
    segments: Vec<(V3, f32)>,
    root_vec: V3,
    pivot: V3,
}

/// The storyboard rest pose: a screen-space cubic through the H106 board,
/// unprojected with its camera (focal 260, centre 184, horizon 203, eye 1.6).
fn base() -> [V3; POINTS] {
    let mut out = [V3::default(); POINTS];
    for (i, p) in out.iter_mut().enumerate() {
        let u = i as f32 / 64.0;
        let v = 1.0 - u;
        let x = v * v * v * 367.0 + 3.0 * v * v * u * 339.0 + 3.0 * v * u * u * 278.0 + u * u * u * 236.0;
        let y = v * v * v * 447.0 + 3.0 * v * v * u * 345.0 + 3.0 * v * u * u * 195.0 + u * u * u * 123.0;
        let z = 1.3 + 0.5 * u;
        *p = V3::new((x - 184.0) * z / 260.0, 1.6 + (203.0 - y) * z / 260.0, z);
    }
    out
}

fn rotate(v: V3, ca: f32, sa: f32) -> V3 {
    let k = AXIS;
    let dot = k.x * v.x + k.y * v.y + k.z * v.z;
    V3::new(
        v.x * ca + (k.y * v.z - k.z * v.y) * sa + k.x * dot * (1.0 - ca),
        v.y * ca + (k.z * v.x - k.x * v.z) * sa + k.y * dot * (1.0 - ca),
        v.z * ca + (k.x * v.y - k.y * v.x) * sa + k.z * dot * (1.0 - ca),
    )
}

pub fn smooth(a: f32, b: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let t = t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    a + (b - a) * t
}

impl Rod {
    pub fn new(length_m: f32, power: Power, action: Action) -> Rod {
        let stiff = power.stiffness();
        let b = base();
        let scale = length_m / 2.03;
        let onset = action.onset();
        let segments = (1..POINTS)
            .map(|i| {
                let u = i as f32 / 64.0;
                let d = b[i].sub(b[i - 1]).scale(scale);
                (d, ((u - onset) / (1.0 - onset)).max(0.0).powf(1.5))
            })
            .collect();
        let d = b[1].sub(b[0]);
        let root_vec = d.scale(0.25 / d.len());
        Rod {
            length_m,
            omega: (18.0 * stiff.sqrt() / (length_m / 1.9).powf(1.3)).clamp(5.0, 30.0),
            damping: 0.16 + 0.05 * stiff,
            ei: 24.0 * stiff,
            q: 0.0,
            v: 0.0,
            angle: REST,
            last_speed: 0.0,
            yaw: 0.0,
            cast_roll: 0.0,
            fight_dir: None,
            rail_blend: 0.0,
            segments,
            root_vec,
            pivot: b[0].sub(root_vec),
        }
    }

    /// One fixed step towards `load.handle_angle`.
    pub fn step(&mut self, load: Load) {
        let delta = (load.handle_angle - self.angle).clamp(-8.0 * H, 8.0 * H);
        self.angle += delta;
        let speed = delta / H;
        let acc = ((speed - self.last_speed) / H).clamp(-120.0, 120.0);
        self.last_speed = speed;
        let tension = 0.0f32.min(if load.drag_n > 0.0 { load.drag_n } else { 80.0 });
        let lure = load.lure_g.max(0.0) / 1000.0;
        let force = tension + load.line_n.max(0.0) + lure * (9.81 + acc.abs() * self.length_m * 0.3) - load.backswing_n.max(0.0);
        let raw = -force * self.length_m * self.length_m / (2.0 * self.ei);
        let eq = 1.5 * raw / (1.0 + raw.abs());
        let aa = self.omega * self.omega * (eq - self.q) - 2.0 * self.damping * self.omega * self.v - acc * 0.42;
        self.v = (self.v + aa * H).clamp(-18.0, 18.0);
        self.q = (self.q + self.v * H).clamp(-1.6, 1.6);
    }

    /// The blank's 65 points, butt first.
    pub fn pose(&self) -> [V3; POINTS] {
        let mut pts = [V3::default(); POINTS];
        let a0 = -(self.angle - REST);
        let (sa0, ca0) = a0.sin_cos();
        let root = self.pivot.add(rotate(self.root_vec, ca0, sa0));
        pts[0] = root;
        let (sy, cy) = self.yaw.sin_cos();
        let roll_rad = self.cast_roll.clamp(-1.0, 1.0) * 0.82;
        let (sr, cr) = roll_rad.sin_cos();
        let mut last = root;
        for (i, &(seg, shape)) in self.segments.iter().enumerate() {
            let mut d = if self.fight_dir.is_some() {
                rotate(seg, ca0, sa0)
            } else {
                let a = a0 - self.q * shape;
                let (s, c) = a.sin_cos();
                rotate(seg, c, s)
            };
            if roll_rad.abs() > 1e-4 {
                // Tilt the casting plane around +z: -1 leans left (backhand), +1 leans right (sidearm).
                d = V3::new(d.x * cr + d.y * sr, -d.x * sr + d.y * cr, d.z);
            }
            if self.yaw != 0.0 {
                d = V3::new(d.x * cy + d.z * sy, d.y, -d.x * sy + d.z * cy);
            }
            if let Some(f) = self.fight_dir {
                let len = d.len();
                let axial = (f.x * d.x + f.y * d.y + f.z * d.z) / len.max(1e-8);
                let gain = self.q.abs() * shape * 1.5;
                let n = V3::new(
                    d.x + len * gain * (f.x - axial * d.x / len),
                    d.y + len * gain * (f.y - axial * d.y / len),
                    d.z + len * gain * (f.z - axial * d.z / len),
                );
                d = n.scale(len / n.len().max(1e-8));
            }
            last = last.add(d);
            pts[i + 1] = last;
        }
        if self.rail_blend > 0.0 {
            // Swing the whole rod about the grip so the tip comes over the rail.
            let a = last.sub(root);
            let span = a.len();
            let a = a.scale(1.0 / span);
            let (tx, tz) = (RAIL.0 - root.x, RAIL.1 - root.z);
            let ty = (span * span - tx * tx - tz * tz).max(0.01).sqrt();
            let t = V3::new(tx, ty, tz);
            let t = t.scale(1.0 / t.len());
            let blend = self.rail_blend;
            let b = a.scale(1.0 - blend).add(t.scale(blend));
            let b = b.scale(1.0 / b.len());
            let k = V3::new(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x);
            let c = (1.0 + a.x * b.x + a.y * b.y + a.z * b.z).max(0.001);
            for p in pts.iter_mut().skip(1) {
                let r = p.sub(root);
                let v = V3::new(k.y * r.z - k.z * r.y, k.z * r.x - k.x * r.z, k.x * r.y - k.y * r.x);
                let kv = V3::new(k.y * v.z - k.z * v.y, k.z * v.x - k.x * v.z, k.x * v.y - k.y * v.x);
                *p = root.add(r).add(v).add(kv.scale(1.0 / c));
            }
            pts[POINTS - 1] = root.add(b.scale(span));
        }
        pts
    }

    pub fn tip(&self) -> V3 {
        self.pose()[POINTS - 1]
    }

    /// The handle angle that holds the unloaded tip 0.30 m over the water.
    pub fn low_angle(&self) -> f32 {
        let mut probe = Rod::new(self.length_m, Power::ML, Action::RF);
        probe.segments = self.segments.clone();
        let (mut low, mut high) = (-3.8f32, -2.62f32);
        for _ in 0..14 {
            probe.angle = (low + high) / 2.0;
            if probe.tip().y > 0.30 {
                high = probe.angle;
            } else {
                low = probe.angle;
            }
        }
        (low + high) / 2.0
    }
}

/// The scripted handle stroke of a cast: (handle angle, release now).
/// `time` runs from the start of the stroke.
pub fn cast_motion(time: f32, style: Style) -> (f32, bool) {
    match style {
        Style::Fly => {
            let cycle = (time / 1.8).floor();
            let u = time % 1.8;
            if cycle >= 3.0 {
                return (-2.43, true);
            }
            if u < 0.32 {
                (smooth(if cycle == 0.0 { REST } else { -2.43 }, AIM, u / 0.32), false)
            } else if u < 0.90 {
                (AIM, false)
            } else if u < 1.22 {
                (smooth(AIM, -2.43, (u - 0.90) / 0.32), false)
            } else {
                (-2.43, cycle == 2.0 && u >= 1.48)
            }
        }
        Style::Float => {
            if time < 0.5 {
                (smooth(REST, -2.42, time / 0.5), false)
            } else if time < 0.93 {
                (smooth(-2.42, -1.72, (time - 0.5) / 0.43), false)
            } else {
                (smooth(-1.72, -2.45, (time - 0.93) / 0.36), time >= 1.19)
            }
        }
        Style::Lure => {
            if time < 0.52 {
                (smooth(REST, AIM, time / 0.52), false)
            } else if time < 0.66 {
                (AIM, false)
            } else {
                (smooth(AIM, FORWARD, (time - 0.66) / 0.33), time >= 0.88)
            }
        }
    }
}

/// Where in `cast_motion` a stroke starts when the rod is already loaded behind
/// the shoulder (the stick or the gauge did the backswing): the forward stroke.
pub fn loaded_start(style: Style) -> f32 {
    match style {
        Style::Lure => 0.52,
        Style::Float => 0.5,
        Style::Fly => 3.6,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle(rod: &mut Rod, load: Load, seconds: f32) {
        for _ in 0..(seconds / H) as usize {
            rod.step(load);
        }
    }

    #[test]
    fn heavier_load_bends_more_and_a_light_rod_more_than_a_heavy_one() {
        let load = |n| Load { handle_angle: REST, line_n: n, ..Load::default() };
        let mut a = Rod::new(2.44, Power::ML, Action::RF);
        let mut b = Rod::new(2.44, Power::ML, Action::RF);
        settle(&mut a, load(2.0), 3.0);
        settle(&mut b, load(8.0), 3.0);
        assert!(b.q < a.q && a.q < 0.0, "{} {}", a.q, b.q);
        let mut light = Rod::new(2.0, Power::L, Action::RF);
        let mut heavy = Rod::new(2.0, Power::H, Action::RF);
        settle(&mut light, load(5.0), 3.0);
        settle(&mut heavy, load(5.0), 3.0);
        assert!(light.q < heavy.q);
        let mut rest = Rod::new(2.0, Power::M, Action::F);
        settle(&mut rest, load(5.0), 2.0);
        settle(&mut rest, load(0.0), 4.0);
        assert!(rest.q.abs() < 0.01, "returns to rest");
    }

    #[test]
    fn low_angle_holds_the_tip_just_over_the_water() {
        for (len, power) in [(2.03, Power::M), (2.44, Power::ML), (5.3, Power::ML), (1.68, Power::UL)] {
            let mut rod = Rod::new(len, power, Action::RF);
            rod.angle = rod.low_angle();
            assert!((rod.tip().y - 0.30).abs() < 0.002, "{len}: {}", rod.tip().y);
        }
    }

    #[test]
    fn the_rest_pose_matches_the_storyboard() {
        let rod = Rod::new(2.03, Power::M, Action::RF);
        let p = rod.pose();
        let butt = p[0];
        assert!((butt.z - 1.3).abs() < 0.2 && butt.y < 0.6);
        let tip = p[POINTS - 1];
        assert!(tip.y > 1.6 && tip.z > 1.5, "the tip stands up and out: {tip:?}");
        // The blank keeps its length.
        let len: f32 = p.windows(2).skip(1).map(|w| w[1].sub(w[0]).len()).sum();
        assert!((len - 2.03).abs() < 0.25, "{len}");
    }

    #[test]
    fn the_lure_stroke_releases_on_the_way_forward() {
        let (a, r) = cast_motion(0.3, Style::Lure);
        assert!(!r && a > REST);
        let (a, r) = cast_motion(0.9, Style::Lure);
        assert!(r && a < AIM);
        assert!(cast_motion(1.2, Style::Float).1 && !cast_motion(1.1, Style::Float).1);
        assert!(!cast_motion(4.0, Style::Fly).1 && cast_motion(5.1, Style::Fly).1);
    }
}
