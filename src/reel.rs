//! Reading a reel crank from the right stick on the R36S.
//!
//! Rotate the right stick clockwise to reel line in and counter-clockwise to
//! pay line out. Coordinates follow `gizlet-device-input` (right and down
//! positive), so clockwise rotation increases `atan2(y, x)` (positive delta).

use std::f32::consts::{PI, TAU};

/// Minimum stick deflection from centre to engage the crank.
pub const RADIUS: f32 = 0.35;
/// Single-frame angle jumps larger than this (radians) are treated as crossing
/// through the centre rather than a smooth rotation, and ignored.
pub const MAX_STEP: f32 = 2.2;

#[derive(Clone, Copy, Debug, Default)]
pub struct Crank {
    angle: Option<f32>,
}

impl Crank {
    pub fn new() -> Crank {
        Crank { angle: None }
    }

    pub fn reset(&mut self) {
        self.angle = None;
    }

    /// Updates with this frame's right stick `(x, y)` (right and down positive)
    /// and returns signed revolutions turned since the last frame:
    /// positive = clockwise (reel in), negative = counter-clockwise (pay out).
    pub fn update(&mut self, stick: (f32, f32)) -> f32 {
        let (x, y) = stick;
        if x.hypot(y) < RADIUS {
            self.angle = None;
            return 0.0;
        }
        let now = y.atan2(x);
        let prev = self.angle.replace(now);
        let Some(prev) = prev else { return 0.0 };
        let mut delta = now - prev;
        if delta > PI {
            delta -= TAU;
        } else if delta < -PI {
            delta += TAU;
        }
        if delta.abs() > MAX_STEP {
            return 0.0;
        }
        delta / TAU
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Traces a circle starting at top (12 o'clock) for `turns` full revolutions.
    /// Positive `turns` = clockwise, negative = counter-clockwise.
    fn trace(turns: f32, steps: usize) -> f32 {
        let mut crank = Crank::new();
        let mut total = 0.0;
        for i in 0..=steps {
            let a = -std::f32::consts::FRAC_PI_2 + turns * TAU * (i as f32 / steps as f32);
            total += crank.update((a.cos(), a.sin()));
        }
        total
    }

    #[test]
    fn clockwise_is_positive_and_counter_clockwise_is_negative() {
        let cw = trace(2.0, 120);
        let ccw = trace(-2.0, 120);
        assert!((cw - 2.0).abs() < 1e-4, "expected +2.0 turns, got {cw}");
        assert!((ccw + 2.0).abs() < 1e-4, "expected -2.0 turns, got {ccw}");
    }

    #[test]
    fn dead_zone_and_centre_crossing_do_not_produce_turns() {
        let mut crank = Crank::new();
        // Inside dead zone produces nothing.
        assert_eq!(crank.update((0.2, 0.2)), 0.0);
        // Engage at left, jump straight across to right in one frame (> MAX_STEP).
        assert_eq!(crank.update((-1.0, 0.0)), 0.0);
        assert_eq!(crank.update((1.0, 0.0)), 0.0);
        // Return to centre then re-engage elsewhere: no spurious delta.
        assert_eq!(crank.update((0.0, 0.0)), 0.0);
        assert_eq!(crank.update((0.0, -1.0)), 0.0);
    }

    #[test]
    fn wraps_cleanly_across_negative_x_axis() {
        let mut crank = Crank::new();
        // Cross from bottom-left (just below -x) to top-left (just above -x): clockwise.
        let a0 = PI - 0.15;
        let a1 = -PI + 0.15;
        assert_eq!(crank.update((a0.cos(), a0.sin())), 0.0);
        let cw = crank.update((a1.cos(), a1.sin()));
        assert!((cw - 0.3 / TAU).abs() < 1e-4, "cw wrap: {cw}");
        // Cross back counter-clockwise.
        let ccw = crank.update((a0.cos(), a0.sin()));
        assert!((ccw + 0.3 / TAU).abs() < 1e-4, "ccw wrap: {ccw}");
    }
}
