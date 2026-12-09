//! Reading a cast from the controls, redesigned for the R36S's sticks.
//!
//! - **Stick cast**: pull the left stick down to load the rod behind you, then
//!   flick it up. The quicker the flick from fully back to fully forward, the
//!   longer the cast; the stick's sideways lean at release aims it.
//! - **Button cast**: hold A and a power gauge swings; release to cast at its
//!   level. The D-pad's left and right aim. For keyboards and anyone who
//!   prefers buttons.
//!
//! Both produce the same [`Throw`], and both drive the rod's pose while
//! loading, so the rod on screen always shows what the hands are doing.

/// Pulled further than this is "back".
pub const BACK: f32 = 0.55;
/// Pushed further than this is "forward": the cast goes.
pub const FORWARD: f32 = -0.5;
/// A flick slower than this, back to forward, is a lob.
pub const SLOWEST: f32 = 0.42;
/// A flick this quick or quicker is full power.
pub const FASTEST: f32 = 0.07;
/// The button gauge's period, empty to full and back.
pub const GAUGE_PERIOD: f32 = 1.5;
/// How far the aim can turn, radians each way.
pub const AIM_RANGE: f32 = 0.45;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Throw {
    /// 0..1.
    pub power: f32,
    /// Radians, positive to the right.
    pub aim: f32,
    /// Whether it came from the stick (for the tutorial's praise).
    pub stick: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Idle,
    /// The stick is held back: loading the rod.
    Loaded {
        depth: f32,
    },
    /// Left the back zone at `since`: flicking forward.
    Flicking {
        since: f32,
        depth: f32,
    },
    /// A is held: the gauge swings.
    Gauge {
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
}

#[derive(Clone, Debug)]
pub struct Caster {
    stage: Stage,
    time: f32,
    /// The aim kept between casts, radians.
    pub aim: f32,
}

impl Default for Caster {
    fn default() -> Self {
        Caster::new()
    }
}

impl Caster {
    pub fn new() -> Caster {
        Caster { stage: Stage::Idle, time: 0.0, aim: 0.0 }
    }

    pub fn reset(&mut self) {
        self.stage = Stage::Idle;
    }

    /// How far back the rod is loaded, 0..1, for its pose.
    pub fn load(&self) -> f32 {
        match self.stage {
            Stage::Idle => 0.0,
            Stage::Loaded { depth } => depth,
            Stage::Flicking { depth, .. } => depth * 0.6,
            Stage::Gauge { held } => gauge(held) * 0.9 + 0.1,
        }
    }

    /// The gauge's level while A is held.
    pub fn gauge(&self) -> Option<f32> {
        match self.stage {
            Stage::Gauge { held } => Some(gauge(held)),
            _ => None,
        }
    }

    /// Advances by `dt` with this frame's hands. Returns a throw when the cast goes.
    pub fn update(&mut self, hands: Hands, dt: f32) -> Option<Throw> {
        self.time += dt;
        let (sx, sy) = hands.stick;
        // D-pad aims at any time; the stick aims while it casts.
        let steer = (hands.right as i32 - hands.left as i32) as f32;
        if steer != 0.0 {
            self.aim = (self.aim + steer * 0.9 * dt).clamp(-AIM_RANGE, AIM_RANGE);
        }
        match self.stage {
            Stage::Idle => {
                if sy > BACK {
                    self.stage = Stage::Loaded { depth: sy.min(1.0) };
                } else if hands.a_down {
                    self.stage = Stage::Gauge { held: 0.0 };
                }
                None
            }
            Stage::Loaded { depth } => {
                if sx.abs() > 0.2 {
                    self.aim = (sx * AIM_RANGE).clamp(-AIM_RANGE, AIM_RANGE);
                }
                if sy > BACK {
                    self.stage = Stage::Loaded { depth: depth.max(sy.min(1.0)) };
                } else {
                    self.stage = Stage::Flicking { since: self.time, depth };
                }
                None
            }
            Stage::Flicking { since, depth } => {
                let took = self.time - since;
                if sy <= FORWARD {
                    self.stage = Stage::Idle;
                    if sx.abs() > 0.2 {
                        self.aim = (sx * AIM_RANGE).clamp(-AIM_RANGE, AIM_RANGE);
                    }
                    return Some(Throw { power: flick_power(took, depth), aim: self.aim, stick: true });
                }
                if sy > BACK {
                    // Went back again: still loading.
                    self.stage = Stage::Loaded { depth };
                } else if took > SLOWEST * 1.6 {
                    // Let go of the stick without a flick: the rod settles, no cast.
                    self.stage = Stage::Idle;
                }
                None
            }
            Stage::Gauge { held } => {
                if hands.a_down {
                    self.stage = Stage::Gauge { held: held + dt };
                    None
                } else {
                    self.stage = Stage::Idle;
                    Some(Throw { power: gauge(held).max(0.08), aim: self.aim, stick: false })
                }
            }
        }
    }
}

/// The gauge after holding A for `held` seconds: up, down, up...
pub fn gauge(held: f32) -> f32 {
    let phase = (held / GAUGE_PERIOD).fract() * 2.0;
    if phase <= 1.0 {
        phase
    } else {
        2.0 - phase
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
    fn holding_a_swings_the_gauge_and_releasing_casts_at_its_level() {
        let mut c = Caster::new();
        let held = Hands { a_down: true, ..Hands::default() };
        for _ in 0..45 {
            assert_eq!(c.update(held, DT), None);
        }
        let level = c.gauge().unwrap();
        assert!((level - gauge(44.0 * DT)).abs() < 0.05);
        let t = c.update(Hands::default(), DT).unwrap();
        assert!(!t.stick && (t.power - level).abs() < 0.05);
        assert!((gauge(GAUGE_PERIOD / 2.0) - 1.0).abs() < 1e-4 && gauge(GAUGE_PERIOD) < 1e-4);
    }

    #[test]
    fn the_stick_and_the_d_pad_aim() {
        let mut c = Caster::new();
        c.update(Hands { stick: (0.0, 1.0), ..Hands::default() }, DT);
        c.update(Hands { stick: (0.8, 0.9), ..Hands::default() }, DT);
        let t = loop {
            if let Some(t) = c.update(Hands { stick: (0.8, -1.0), ..Hands::default() }, DT) {
                break t;
            }
        };
        assert!(t.aim > 0.3);
        let mut c = Caster::new();
        for _ in 0..30 {
            c.update(Hands { left: true, ..Hands::default() }, DT);
        }
        assert!(c.aim < -0.4);
    }
}
