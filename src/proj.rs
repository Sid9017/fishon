//! The fishing camera: the angler's eye 1.6 m over the water looking out along
//! +z, as in the H106 game, scaled from its 448-unit board onto the 480-pixel
//! tall canvas (the board's square sits at x 80..560 of the 640 centre column).
//! World units are metres, as in `rope`.

/// The H106 board's 448 units in canvas pixels.
const K: f32 = 480.0 / 448.0;
pub const FOCAL: f32 = 260.0 * K;
pub const HORIZON: f32 = 203.0 * K;
/// The board's centre (184, plus its 36-unit scene offset), moved into the 640 column.
pub const CENTRE: f32 = (184.0 + 36.0) * K + 80.0;

use crate::rope::V3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Where the eye is.
    pub eye: V3,
    /// Focal length in canvas pixels.
    pub focal: f32,
    /// The canvas row the horizon sits on.
    pub horizon: f32,
    /// The canvas column straight ahead.
    pub centre: f32,
    /// Turned to the right by this many radians.
    pub yaw: f32,
}

impl Camera {
    pub const fn standard() -> Camera {
        Camera { eye: V3::new(0.0, 1.6, 0.0), focal: FOCAL, horizon: HORIZON, centre: CENTRE, yaw: 0.0 }
    }

    /// The point on the canvas, and its depth; None behind the eye.
    pub fn project(&self, p: V3) -> Option<(f32, f32, f32)> {
        let d = p.sub(self.eye);
        let (s, c) = self.yaw.sin_cos();
        let (x, z) = (d.x * c - d.z * s, d.x * s + d.z * c);
        if z < 0.05 {
            return None;
        }
        Some((self.centre + self.focal * x / z, self.horizon - self.focal * d.y / z, z))
    }

    /// Like `project`, for points known to be in front.
    pub fn at(&self, p: V3) -> (f32, f32) {
        self.project(p).map(|(x, y, _)| (x, y)).unwrap_or((self.centre, self.horizon))
    }

    /// Pixels per metre at depth `z` (for sizing things there).
    pub fn scale(&self, z: f32) -> f32 {
        self.focal / z.max(0.05)
    }

    /// The water point (y = 0) under a canvas point below the horizon.
    #[cfg(test)]
    pub fn unproject_water(&self, sx: f32, sy: f32) -> Option<V3> {
        let dy = sy - self.horizon;
        if dy <= 0.5 {
            return None;
        }
        let z = self.focal * self.eye.y / dy;
        let x = (sx - self.centre) * z / self.focal;
        let (s, c) = self.yaw.sin_cos();
        Some(V3::new(self.eye.x + x * c + z * s, 0.0, self.eye.z - x * s + z * c))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_points_round_trip_and_far_water_meets_the_horizon() {
        let cam = Camera::standard();
        let p = V3::new(3.0, 0.0, 18.0);
        let (x, y) = cam.at(p);
        let back = cam.unproject_water(x, y).unwrap();
        assert!(back.sub(p).len() < 1e-3);
        let (_, far) = cam.at(V3::new(0.0, 0.0, 5000.0));
        assert!((far - cam.horizon).abs() < 1.0);
        assert!(cam.project(V3::new(0.0, 0.0, -5.0)).is_none());
    }
}
