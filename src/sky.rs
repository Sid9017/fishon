//! The time of day and the weather: the H106 game's sky stops (sky, horizon,
//! sea, deep) blended through the hours, its cloud cover and its wind, plus a
//! tint for land and a moon at night.
//!
//! A trip starts at dawn and the clock runs `HOUR_SECONDS` real seconds an hour.

use crate::gfx::{mix, rgb};
use raylib_sys::Color;

/// Real seconds per in-game hour.
pub const HOUR_SECONDS: f32 = 40.0;

/// The H106 game's sky stops: hour, sky, horizon, sea, deep.
const STOPS: [(f32, u32, u32, u32, u32); 10] = [
    (0.0, 0x08182f, 0x233348, 0x123746, 0x082735),
    (5.0, 0x102744, 0x685369, 0x26495b, 0x10384c),
    (6.5, 0x398eb4, 0xf2c18a, 0x34879d, 0x12657e),
    (9.0, 0x29b6fd, 0x7bdaff, 0x0072d3, 0x005ebc),
    (14.0, 0x29b6fd, 0x8edcfa, 0x087fcc, 0x075cae),
    (16.5, 0x719cc7, 0xffc488, 0x3a8ba3, 0x286987),
    (18.0, 0x746987, 0xfa9a63, 0x756a84, 0x344e6c),
    (19.0, 0x24344f, 0x986375, 0x364e6b, 0x182f4b),
    (21.0, 0x08182f, 0x233348, 0x123746, 0x082735),
    (24.0, 0x08182f, 0x233348, 0x123746, 0x082735),
];

#[derive(Clone, Copy, Debug)]
pub struct Light {
    #[allow(dead_code)]
    pub hour: f32,
    pub sky: Color,
    pub horizon: Color,
    pub sea: Color,
    pub deep: Color,
    /// White water and wave caps.
    pub foam: Color,
    /// The sun's colour (always warm sunlit; moon uses its own silver tone).
    pub sun: Color,
    /// Multiplies land and props.
    pub tint: Color,
    /// 0 day … 1 night: stars, lamps, fireflies.
    pub night: f32,
    /// 0 clear … 1 overcast.
    pub cloud: f32,
    /// The sun's height (-0.4..1.0) and horizontal progress (0..1) across the sky.
    pub sun_height: f32,
    pub sun_across: f32,
    /// The moon's height (-0.4..0.78) and horizontal progress (0..1) across the sky.
    pub moon_height: f32,
    pub moon_across: f32,
    /// Wind level 0–3.
    pub wind: usize,
}

/// Smoothstep `0..1` over `x` in `a..b`.
fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The light at `hour` with `cloud` cover and wind level `wind`.
pub fn light(hour: f32, cloud: f32, wind: usize) -> Light {
    let h = hour.rem_euclid(24.0);
    let mut i = 0;
    while i + 2 < STOPS.len() && h >= STOPS[i + 1].0 {
        i += 1;
    }
    let (a, b) = (STOPS[i], STOPS[i + 1]);
    let t = ((h - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    let m = |x: u32, y: u32| mix(rgb(x), rgb(y), t);
    // Cloud greys the sky towards a flat overcast, as the H106 game did.
    let daylight = (1.0 - (h - 12.0).abs() / 7.0).clamp(0.0, 1.0);
    let grey = mix(rgb(0x162936), rgb(0x7b98a3), daylight);
    let c = |x: Color| mix(x, grey, cloud * 0.65);
    let night = if h < 5.0 || h >= 20.5 {
        1.0
    } else if h < 6.5 {
        1.0 - smoothstep(5.0, 6.5, h)
    } else if h >= 18.5 {
        smoothstep(18.5, 20.5, h)
    } else {
        0.0
    };
    let sea = c(m(a.3, b.3));
    let dusk = (1.0 - (h - 18.2).abs() / 1.4).max(0.0).max(1.0 - (h - 6.0).abs() / 1.2);
    let tint = mix(mix(rgb(0xFFFFFF), rgb(0xFFC89A), dusk * 0.6), rgb(0x46507A), night * 0.85);

    // Smooth C-infinity 24-hour orbital curves: sun rises at 06:00, peaks at 12:00, sets at 18:00;
    // moon rises at 18:30, peaks at 00:30, sets at 06:30 — genuinely crossing below the horizon
    // with zero discontinuities, teleports, or sudden day/night morphs.
    let sun_phase = (h - 6.0) / 24.0 * std::f32::consts::TAU;
    let sun_height = sun_phase.sin();
    let sun_across = 0.5 - 0.5 * sun_phase.cos();

    let moon_phase = (h - 18.5) / 24.0 * std::f32::consts::TAU;
    let moon_height = moon_phase.sin() * 0.78;
    let moon_across = 0.5 - 0.5 * moon_phase.cos();

    let sun_warmth = smoothstep(15.5, 18.5, h).max(1.0 - smoothstep(5.5, 8.2, h)).max(dusk * 0.6);
    Light {
        hour: h,
        sky: c(m(a.1, b.1)),
        horizon: c(m(a.2, b.2)),
        sea,
        deep: c(m(a.4, b.4)),
        foam: mix(sea, mix(rgb(0xd7f2eb), rgb(0x708d9e), night), 0.65),
        sun: mix(rgb(0xFFEDB0), rgb(0xFF8C42), sun_warmth),
        tint: mix(tint, grey, cloud * 0.3),
        night,
        cloud,
        sun_height,
        sun_across,
        moon_height,
        moon_across,
        wind,
    }
}

/// A colour under this light.
pub fn lit(c: Color, l: &Light) -> Color {
    Color {
        r: (c.r as u16 * l.tint.r as u16 / 255) as u8,
        g: (c.g as u16 * l.tint.g as u16 / 255) as u8,
        b: (c.b as u16 * l.tint.b as u16 / 255) as u8,
        a: c.a,
    }
}

/// "06:30".
pub fn clock(hour: f32) -> String {
    let h = hour.rem_euclid(24.0);
    let m = ((h.fract() * 60.0) as u32 / 10) * 10;
    format!("{:02}:{:02}", h as u32, m)
}

/// The H106 game's weather cycle: 180 s epochs of sunny, cloudy, cloudy, cloudy,
/// sunny, calm, blended over 25 s. Returns (cloud cover, wind m/s).
pub fn weather(seconds: f32, seed: u32) -> (f32, f32) {
    const CYCLE: [(f32, f32); 6] = [(0.0, 2.0), (0.65, 3.0), (0.65, 4.6), (0.65, 2.6), (0.0, 1.4), (0.0, 0.3)];
    let epoch = (seconds / 180.0).floor() as usize + seed as usize;
    let now = CYCLE[epoch % 6];
    let before = CYCLE[(epoch + 5) % 6];
    let t = ((seconds % 180.0) / 25.0).clamp(0.0, 1.0);
    (before.0 + (now.0 - before.0) * t, before.1 + (now.1 - before.1) * t)
}

/// The H106 game's wind levels.
pub fn wind_level(wind: f32) -> usize {
    if wind < 0.5 {
        0
    } else if wind < 2.5 {
        1
    } else if wind < 4.5 {
        2
    } else {
        3
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noon_is_bright_and_midnight_is_dark() {
        let noon = light(12.5, 0.0, 1);
        let night = light(23.0, 0.0, 1);
        assert!(noon.night == 0.0 && night.night == 1.0);
        assert!(noon.tint.r > night.tint.r && noon.sun_height > 0.9);
        assert_eq!(noon.sky.r, 0x29);
        for i in 0..480 {
            let a = light(i as f32 / 20.0, 0.0, 1);
            let b = light(((i + 1) % 480) as f32 / 20.0, 0.0, 1);
            let diff = |x: Color, y: Color| {
                (x.r as i32 - y.r as i32)
                    .abs()
                    .max((x.g as i32 - y.g as i32).abs())
                    .max((x.b as i32 - y.b as i32).abs())
            };
            assert!(diff(a.sky, b.sky) < 24, "sky jump at step {i}");
            assert!(diff(a.horizon, b.horizon) < 24, "horizon jump at step {i}");
            assert!(diff(a.foam, b.foam) < 20, "foam jump at step {i}");
            assert!(diff(a.sun, b.sun) < 20, "sun jump at step {i}");
            assert!(diff(a.tint, b.tint) < 20, "tint jump at step {i}");
            assert!((a.night - b.night).abs() < 0.08, "night jump at step {i}");
            assert!((a.sun_height - b.sun_height).abs() < 0.08, "sun_height jump at step {i}");
            assert!((a.moon_height - b.moon_height).abs() < 0.08, "moon_height jump at step {i}");
        }
        assert_eq!(clock(6.55), "06:30");
        assert_eq!((wind_level(0.2), wind_level(3.0), wind_level(5.0)), (0, 2, 3));
    }
}
