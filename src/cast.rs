//! Reading a cast from the controls, modelled on real lure casting:
//!
//! - **Cast angle (出竿角度)**: D-pad ← / ↑ / → or left-stick tilt selects
//!   Backhand (`反手抛`, -1), Overhead (`过头抛`, 0), or Sidearm (`侧抛`, +1)
//!   while steering horizontal aim.
//! - **Elastic snap cast (弹性发力点)**: pulling back or holding A loads the
//!   lure's weight into the rod blank's elastic spring. Power peaks sharply at
//!   the backswing's elastic sweet spot (`peak_time`) and *bleeds off* if held
//!   too long — holding longer never casts further; releasing right at the
//!   elastic peak catapults the lure using the rod's recoil.
//! - **Stick flick**: pull the left stick back to load, then flick it forward
//!   promptly; a quicker flick while the backswing load is fresh flies further.

/// Pulled further than this is "back".
pub const BACK: f32 = 0.55;
/// Pushed further than this is "forward": the cast goes.
pub const FORWARD: f32 = -0.5;
/// A flick slower than this, back to forward, is a lob.
pub const SLOWEST: f32 = 0.42;
/// A flick this quick or quicker is full power.
pub const FASTEST: f32 = 0.07;
/// Default time from start of backswing to peak elastic rod load, seconds.
pub const DEFAULT_PEAK: f32 = 0.48;
/// Half-width of the golden elastic sweet-spot window around `peak_time`, seconds.
pub const SWEET_HALF: f32 = 0.085;
/// How far the aim can turn, radians each way.
pub const AIM_RANGE: f32 = 0.45;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastStyle {
    Backhand,
    Overhead,
    Sidearm,
}

impl CastStyle {
    pub fn from_roll(roll: f32) -> CastStyle {
        if roll < -0.35 {
            CastStyle::Backhand
        } else if roll > 0.35 {
            CastStyle::Sidearm
        } else {
            CastStyle::Overhead
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            CastStyle::Backhand => crate::text::tr("反手抛", "Backhand"),
            CastStyle::Overhead => crate::text::tr("过头抛", "Overhead"),
            CastStyle::Sidearm => crate::text::tr("侧抛", "Sidearm"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Throw {
    /// 0..1 elastic release power.
    pub power: f32,
    /// Radians, positive to the right.
    pub aim: f32,
    /// Cast roll plane: -1 backhand, 0 overhead, +1 sidearm.
    pub roll: f32,
    /// Whether it came from the stick (for the tutorial's praise).
    pub stick: bool,
    /// Whether the release hit the rod's elastic sweet spot.
    pub sweet: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Idle,
    /// The stick is held back: loading the rod's elastic spring.
    Loaded {
        depth: f32,
        held: f32,
    },
    /// Left the back zone at `since`: flicking forward.
    Flicking {
        since: f32,
        depth: f32,
        held: f32,
    },
    /// A is held: backswing loads the blank to its elastic peak, then bleeds off if over-held.
    Snap {
        held: f32,
    },
}

/// One frame of the controls the cast cares about.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hands {
    /// The left stick, down positive.
    pub stick: (f32, f32),
    pub a_down: bool,
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
}

#[derive(Clone, Debug)]
pub struct Caster {
    stage: Stage,
    time: f32,
    /// Horizontal aim kept between casts, radians.
    pub aim: f32,
    /// Rod roll plane kept between casts: -1 backhand, 0 overhead, +1 sidearm.
    pub roll: f32,
    /// Seconds to reach peak elastic rod flex for the current rod + lure combo.
    pub peak_time: f32,
}

impl Default for Caster {
    fn default() -> Self {
        Caster::new()
    }
}

impl Caster {
    pub fn new() -> Caster {
        Caster { stage: Stage::Idle, time: 0.0, aim: 0.0, roll: 0.0, peak_time: DEFAULT_PEAK }
    }

    pub fn reset(&mut self) {
        self.stage = Stage::Idle;
    }

    /// Tunes the elastic loading window to the equipped rod's action/stiffness and lure weight.
    pub fn tune(&mut self, stiffness: f32, lure_g: f32) {
        let weight_factor = (lure_g.clamp(2.0, 45.0) / 14.0).powf(0.18);
        let stiff_factor = (1.0 / stiffness.clamp(0.55, 2.0)).powf(0.22);
        self.peak_time = (DEFAULT_PEAK * weight_factor * stiff_factor).clamp(0.36, 0.62);
    }

    pub fn style(&self) -> CastStyle {
        CastStyle::from_roll(self.roll)
    }

    /// How far back the rod handle is pulled, 0..1, for its pose.
    pub fn load(&self) -> f32 {
        match self.stage {
            Stage::Idle => 0.0,
            Stage::Loaded { depth, .. } => depth,
            Stage::Flicking { depth, .. } => depth * 0.6,
            Stage::Snap { held } => (held / (self.peak_time * 0.85)).clamp(0.15, 1.0),
        }
    }

    /// Current elastic energy stored in the rod blank (0..1): peaks at the sweet spot,
    /// then sags if the angler holds too long past the backswing peak.
    pub fn elastic(&self) -> f32 {
        match self.stage {
            Stage::Idle => 0.0,
            Stage::Loaded { depth, held } | Stage::Flicking { depth, held, .. } => {
                let stale = stick_freshness(held, self.peak_time);
                (depth * stale).clamp(0.0, 1.0)
            }
            Stage::Snap { held } => elastic_curve(held, self.peak_time),
        }
    }

    /// The gauge's elastic level while A is held (0..1), plus whether it is over-held past the peak.
    pub fn gauge(&self) -> Option<(f32, bool)> {
        match self.stage {
            Stage::Snap { held } => Some((elastic_curve(held, self.peak_time), held > self.peak_time + SWEET_HALF)),
            _ => None,
        }
    }

    /// Whether the rod is right in the golden elastic release window.
    pub fn in_sweet_spot(&self) -> bool {
        match self.stage {
            Stage::Snap { held } => (held - self.peak_time).abs() <= SWEET_HALF,
            Stage::Loaded { held, depth } => depth > 0.72 && held <= self.peak_time + 0.35,
            _ => false,
        }
    }

    /// Advances by `dt` with this frame's hands. Returns a throw when the cast goes.
    pub fn update(&mut self, hands: Hands, dt: f32) -> Option<Throw> {
        self.time += dt;
        let (sx, sy) = hands.stick;
        // D-pad ← / → steers aim and tilts cast plane toward Backhand (-1) or Sidearm (+1);
        // D-pad ↑ returns cleanly to Overhead (0) without shifting horizontal aim.
        let steer = (hands.right as i32 - hands.left as i32) as f32;
        if steer != 0.0 {
            self.aim = (self.aim + steer * 0.9 * dt).clamp(-AIM_RANGE, AIM_RANGE);
            self.roll = (self.roll + steer * 2.4 * dt).clamp(-1.0, 1.0);
        } else if hands.up {
            let step = 3.2 * dt;
            if self.roll.abs() <= step {
                self.roll = 0.0;
            } else {
                self.roll -= self.roll.signum() * step;
            }
        }
        // Left stick outside the back-load zone smoothly sets the cast plane (left/up/right) and aims.
        if matches!(self.stage, Stage::Idle | Stage::Snap { .. }) && sy <= BACK {
            if sx.abs() > 0.22 {
                let target_roll = sx.clamp(-1.0, 1.0);
                self.roll += (target_roll - self.roll) * (dt * 9.0).min(1.0);
                self.aim = (self.aim + sx * 0.85 * dt).clamp(-AIM_RANGE, AIM_RANGE);
            } else if sy < -0.35 {
                self.roll += (0.0 - self.roll) * (dt * 9.0).min(1.0);
            }
        }

        match self.stage {
            Stage::Idle => {
                if sy > BACK {
                    self.stage = Stage::Loaded { depth: sy.min(1.0), held: 0.0 };
                } else if hands.a_down {
                    self.stage = Stage::Snap { held: 0.0 };
                }
                None
            }
            Stage::Loaded { depth, held } => {
                if sx.abs() > 0.2 {
                    self.aim = (sx * AIM_RANGE).clamp(-AIM_RANGE, AIM_RANGE);
                    self.roll = sx.clamp(-1.0, 1.0);
                }
                if sy > BACK {
                    self.stage = Stage::Loaded { depth: depth.max(sy.min(1.0)), held: held + dt };
                } else {
                    self.stage = Stage::Flicking { since: self.time, depth, held };
                }
                None
            }
            Stage::Flicking { since, depth, held } => {
                let took = self.time - since;
                if sy <= FORWARD {
                    self.stage = Stage::Idle;
                    if sx.abs() > 0.2 {
                        self.aim = (sx * AIM_RANGE).clamp(-AIM_RANGE, AIM_RANGE);
                        self.roll = sx.clamp(-1.0, 1.0);
                    }
                    let fresh = stick_freshness(held, self.peak_time);
                    let power = (flick_power(took, depth) * fresh).clamp(0.12, 1.0);
                    return Some(Throw {
                        power,
                        aim: self.aim,
                        roll: self.roll,
                        stick: true,
                        sweet: fresh >= 0.94 && power >= 0.82,
                    });
                }
                if sy > BACK {
                    // Went back again: re-loading fresh backswing momentum.
                    self.stage = Stage::Loaded { depth, held: 0.0 };
                } else if took > SLOWEST * 1.6 {
                    // Let go of the stick without a flick: the rod settles, no cast.
                    self.stage = Stage::Idle;
                }
                None
            }
            Stage::Snap { held } => {
                if hands.a_down {
                    self.stage = Stage::Snap { held: held + dt };
                    None
                } else {
                    self.stage = Stage::Idle;
                    let power = elastic_curve(held, self.peak_time).max(0.10);
                    let sweet = (held - self.peak_time).abs() <= SWEET_HALF;
                    Some(Throw { power, aim: self.aim, roll: self.roll, stick: false, sweet })
                }
            }
        }
    }
}

/// Elastic spring energy stored in the blank after holding back for `held` seconds:
/// rises briskly to 1.0 at the backswing's instant release peak (`peak`), holds briefly
/// across the sweet spot, then decays as the lure loses backswing inertia — holding longer
/// never gives a stronger cast.
pub fn elastic_curve(held: f32, peak: f32) -> f32 {
    let peak = peak.max(0.2);
    if held <= peak {
        let u = (held / peak).clamp(0.0, 1.0);
        // Smooth ease-out rise to peak spring load.
        0.10 + 0.90 * (1.0 - (1.0 - u).powi(2))
    } else if held <= peak + SWEET_HALF {
        // Brief golden plateau at peak rod deflection.
        1.0
    } else {
        // Over-held past peak: elastic energy bleeds off as the lure sags dead.
        let over = held - (peak + SWEET_HALF);
        0.34 + 0.66 * (-over * 2.4).exp()
    }
}

/// Freshness multiplier for a stick backswing held for `held` seconds:
/// full elastic recoil when flicked briskly; gently bleeds if held dead-back too long.
fn stick_freshness(held: f32, peak: f32) -> f32 {
    let grace = peak + 0.45;
    if held <= grace {
        1.0
    } else {
        0.72 + 0.28 * (-(held - grace) * 1.4).exp()
    }
}

/// Power from a flick that took `took` seconds from a load `depth` deep.
pub fn flick_power(took: f32, depth: f32) -> f32 {
    let speed = 1.0 - ((took - FASTEST) / (SLOWEST - FASTEST)).clamp(0.0, 1.0);
    // A shallow load can't make a full cast.
    let load = ((depth - BACK) / (1.0 - BACK)).clamp(0.0, 1.0) * 0.25 + 0.75;
    (0.18 + 0.82 * speed.powf(0.8)) * load
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn stick(y: f32) -> Hands {
        Hands { stick: (0.0, y), ..Hands::default() }
    }

    /// Pull back, hold, then move to full forward over `frames` frames.
    fn flick(frames: usize) -> Throw {
        let mut c = Caster::new();
        for _ in 0..20 {
            assert_eq!(c.update(stick(1.0), DT), None);
        }
        assert!(c.load() > 0.9, "the rod loads while the stick is back");
        for i in 1..=frames {
            let y = 1.0 - 2.0 * i as f32 / frames as f32;
            if let Some(t) = c.update(stick(y), DT) {
                return t;
            }
        }
        panic!("no cast");
    }

    #[test]
    fn a_quicker_flick_casts_further() {
        let quick = flick(4).power;
        let slow = flick(40).power;
        assert!(quick > 0.85, "{quick}");
        assert!(slow < 0.6 && slow > 0.1, "{slow}");
    }

    #[test]
    fn letting_the_stick_drift_back_to_centre_does_not_cast() {
        let mut c = Caster::new();
        for _ in 0..20 {
            c.update(stick(1.0), DT);
        }
        for _ in 0..120 {
            assert_eq!(c.update(stick(0.0), DT), None);
        }
        assert_eq!(c.load(), 0.0);
    }

    #[test]
    fn elastic_snap_peaks_at_sweet_spot_and_bleeds_when_overheld() {
        let mut c = Caster::new();
        let held = Hands { a_down: true, ..Hands::default() };
        // Hold right into the elastic sweet spot (~0.48s = 29 frames).
        for _ in 0..29 {
            assert_eq!(c.update(held, DT), None);
        }
        assert!(c.in_sweet_spot());
        let (peak_level, over) = c.gauge().unwrap();
        assert!(!over && peak_level > 0.96, "{peak_level}");
        let sweet_throw = c.update(Hands::default(), DT).unwrap();
        assert!(sweet_throw.sweet && sweet_throw.power > 0.96);

        // Holding much longer bleeds elastic load instead of casting further.
        let mut c2 = Caster::new();
        for _ in 0..110 {
            assert_eq!(c2.update(held, DT), None);
        }
        let (stale_level, over2) = c2.gauge().unwrap();
        assert!(over2 && stale_level < 0.55, "over-holding should bleed load: {stale_level}");
        let stale_throw = c2.update(Hands::default(), DT).unwrap();
        assert!(!stale_throw.sweet && stale_throw.power < sweet_throw.power - 0.35);
    }

    #[test]
    fn the_stick_and_the_d_pad_aim_and_select_cast_style() {
        let mut c = Caster::new();
        c.update(Hands { stick: (0.0, 1.0), ..Hands::default() }, DT);
        c.update(Hands { stick: (0.8, 0.9), ..Hands::default() }, DT);
        let t = loop {
            if let Some(t) = c.update(Hands { stick: (0.8, -1.0), ..Hands::default() }, DT) {
                break t;
            }
        };
        assert!(t.aim > 0.3 && CastStyle::from_roll(t.roll) == CastStyle::Sidearm);

        let mut c = Caster::new();
        for _ in 0..30 {
            c.update(Hands { left: true, ..Hands::default() }, DT);
        }
        assert!(c.aim < -0.4 && c.style() == CastStyle::Backhand);

        // Pressing up returns smoothly to Overhead while keeping aim.
        let aim_before = c.aim;
        for _ in 0..30 {
            c.update(Hands { up: true, ..Hands::default() }, DT);
        }
        assert_eq!(c.style(), CastStyle::Overhead);
        assert!((c.aim - aim_before).abs() < 1e-4);
    }
}
