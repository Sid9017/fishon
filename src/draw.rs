//! The live fishing view: the rod, the line, the lure or float, fish under
//! and over the water, splashes, and the fight's balance arc. World things
//! are projected through `proj::Camera`; everything is hard-edged pixels.

use crate::art;
use crate::gear::{self, LureKind};
use crate::gfx::{self, mix, rgb, shade};
use crate::proj::Camera;
use crate::rod::POINTS;
use crate::rope::V3;
use crate::scene;
use crate::sim::{Act, Phase, Sim, State, GREEN};
use crate::sky::Light;
use raylib_sys::Color;

const INK: Color = rgb(0x102532);

/// The fishing line: the line's own colour in the air, fading into the water below.
pub fn line(sim: &Sim, cam: &Camera, l: &Light) {
    let Some(line) = &sim.line else { return };
    let (surface, deep) = scene::water_colors(sim.spot, l);
    let dry = mix(rgb(sim.rig.line.color), l.horizon, 0.15);
    let mut pts = Vec::with_capacity(line.p.len());
    let mut cols = Vec::with_capacity(line.p.len());
    for w in line.p.windows(2) {
        let Some((x, y, z)) = cam.project(w[0]) else { continue };
        if pts.is_empty() {
            pts.push((x, y));
        }
        let Some((x2, y2, _)) = cam.project(w[1]) else { continue };
        pts.push((x2, y2));
        let wet = w[0].y.min(w[1].y);
        let c = if wet < -0.01 {
            mix(l.foam, deep, (0.55 - 0.055 * wet).clamp(0.55, 0.94))
        } else {
            // Far line thins into the water's colour, as the H106 line style did.
            mix(dry, surface, ((z - 2.0) / 45.0).clamp(0.0, 0.5))
        };
        cols.push(c);
        let _ = (x, y);
    }
    if pts.len() >= 2 {
        gfx::polyline(&pts, &cols);
    }
}

/// The rod: the H106 game's ink outline and inner stroke along its 65 points,
/// in the rod's own colours, with the handle carried past the butt, the reel and the guides.
pub fn rod(sim: &Sim, cam: &Camera, l: &Light) {
    let pose = sim.rod.pose();
    let pts: Vec<(f32, f32)> = pose.iter().map(|p| cam.at(*p)).collect();
    let spec = sim.rig.rod;
    let fly = spec.style == crate::rod::Style::Fly;
    let grip_end = if fly { 16 } else { 14 };
    let blank = crate::sky::lit(rgb(spec.blank), l);
    let grip = crate::sky::lit(if spec.cork { rgb(0xd8ac70) } else { rgb(0x343c42) }, l);
    let ink = crate::sky::lit(INK, l);
    // The handle, carried back past the butt.
    let (a, b) = (pts[0], pts[1]);
    let (dx, dy) = (a.0 - b.0, a.1 - b.1);
    let len = dx.hypot(dy).max(0.001);
    let butt = (a.0 + dx / len * 35.0, a.1 + dy / len * 35.0);
    gfx::stroke(a.0, a.1, butt.0, butt.1, 6.0, ink);
    gfx::stroke(a.0, a.1, butt.0, butt.1, 4.0, grip);
    for i in 1..POINTS {
        let (p, q) = (pts[i - 1], pts[i]);
        let w = if i < grip_end {
            6.0
        } else if i < 45 {
            4.0
        } else {
            2.0
        };
        gfx::stroke(p.0, p.1, q.0, q.1, w, ink);
    }
    for i in 1..POINTS {
        let (p, q) = (pts[i - 1], pts[i]);
        let (w, c) = if i < grip_end {
            (4.0, grip)
        } else if i < 45 {
            (2.0, blank)
        } else {
            (1.0, blank)
        };
        gfx::stroke(p.0, p.1, q.0, q.1, w, c);
    }
    // A lit edge along the blank's lower half.
    for i in grip_end..40 {
        let (p, q) = (pts[i], pts[i + 1]);
        gfx::line(p.0 - 1.0, p.1, q.0 - 1.0, q.1, shade(blank, 1.45));
    }
    let band = pts[grip_end];
    gfx::rect(band.0 - 2.0, band.1 - 1.0, 4.0, 2.0, crate::sky::lit(rgb(0xffd976), l));
    // The reel at its seat, below the rod for spinning reels and on top for casters.
    let seat = pts[if fly { 3 } else { 12 }];
    let over = matches!(sim.rig.reel.kind, gear::ReelKind::Bait | gear::ReelKind::Round);
    art::reel(sim.rig.reel, seat.0 + 2.0, seat.1 + if over { -4.0 } else { 9.0 }, 0.55);
    for i in [20, 34, 48, 59] {
        let p = pts[i];
        gfx::rect(p.0 + if over { 1.0 } else { -2.0 }, p.1, 2.0, 2.0, ink);
    }
    gfx::px(pts[POINTS - 1].0, pts[POINTS - 1].1, crate::sky::lit(rgb(0xf0f0f0), l));
}

/// Art units across a fish drawing, nose to tail.
const FISH_UNITS: f32 = 46.0;

fn fish_scale(cam: &Camera, z: f32, cm: f32) -> f32 {
    (cam.scale(z) * cm / 100.0 / FISH_UNITS).clamp(0.08, 3.0)
}

/// Projects a 3D swimming direction at `pos` into a screen-space heading angle
/// (radians: 0 right, -π/2 up, +π/2 down, ±π left).
fn screen_heading(cam: &Camera, pos: V3, dir: V3) -> f32 {
    let len = dir.len();
    if len <= 1e-4 {
        return std::f32::consts::PI;
    }
    let u = dir.scale(0.35 / len);
    let a = cam.at(pos);
    let b = cam.at(pos.add(u));
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    if dx.hypot(dy) > 0.05 {
        dy.atan2(dx)
    } else if dir.x >= 0.0 {
        0.0
    } else {
        std::f32::consts::PI
    }
}

/// Lure, float, approaching fish, hooked fish, splashes.
pub fn tackle(sim: &Sim, cam: &Camera, l: &Light, time: f32) {
    let (surface, deep) = scene::water_colors(sim.spot, l);
    // Ripples and spray where things hit the water.
    for r in &sim.ripples {
        let Some((x, y, z)) = cam.project(r.at) else { continue };
        let s = cam.scale(z);
        for k in 0..3 {
            let age = r.age - 0.13 * k as f32;
            if !(0.0..1.4).contains(&age) {
                continue;
            }
            let rad = (0.04 + 0.6 * age) * s * r.strength.sqrt();
            gfx::ring(x, y, rad, (rad * 0.3).max(1.0), mix(l.foam, surface, age / 1.4));
        }
        if r.age < 0.5 {
            for i in 0..9 {
                let a = 2.399 * i as f32;
                let speed = (0.6 + (i % 3) as f32 * 0.25) * r.strength;
                let up = (speed * r.age - 4.905 * r.age * r.age).max(0.0);
                let p = r.at.add(V3::new(a.cos() * r.age * 0.42, up, a.sin() * r.age * 0.42));
                if let Some((px, py, _)) = cam.project(p) {
                    gfx::px(px, py, rgb(0xf7ffff));
                }
            }
        }
    }
    // The fish closing on the lure: a dark shape under the surface swimming along its 3D path.
    if let Some(e) = &sim.encounter {
        if let Some((x, y, z)) = cam.project(e.pos) {
            let s = fish_scale(cam, z, e.cm);
            let mut heading = screen_heading(cam, e.pos, e.swim);
            let (sway_speed, wiggle, flex_amp) = match e.phase {
                Phase::Approach => (6.0, 0.10, 1.6),
                Phase::Peck => (11.0, 0.22, 2.8),
                Phase::Take => (16.0, 0.34, 4.0),
            };
            heading += (time * sway_speed).sin() * wiggle;
            let flex = (time * sway_speed).sin() * flex_amp;
            let c = mix(shade(deep, 0.55), deep, (-e.pos.y / 6.0).clamp(0.0, 0.85));
            art::fish_heading(e.species, x, y, s, heading, time * sway_speed, flex, Some(c));
        }
    }
    let Some(line) = &sim.line else { return };
    let end = line.end();
    if let Some(f) = &sim.fish {
        let Some((x, y, z)) = cam.project(end) else { return };
        let s = fish_scale(cam, z, f.cm);
        let base_heading = screen_heading(cam, end, f.swim);
        let (heading, flex) = if sim.state == State::Lifting {
            // Pulled upward by the mouth, thrashing side to side out of the water.
            let h = -std::f32::consts::FRAC_PI_2 + (time * 16.0).sin() * 0.42;
            (h, (time * 18.0).sin() * 5.5)
        } else {
            let (wobble, flex_amp) = match f.action {
                Act::Shake => (0.52, 6.0),
                Act::Jump => (0.28, 5.0),
                Act::Turn => (0.30, 4.8),
                Act::Run => (0.24, 4.4),
                Act::Dive => (0.22, 4.2),
                Act::Recover => (0.16, 2.4),
            };
            let osc = (f.struggle * 1.15).sin();
            (base_heading + osc * wobble, osc * flex_amp)
        };
        // The mouth stays pinned to the line end; the body trails opposite `heading`.
        let nose = art::fish_nose(f.species);
        let (bx, by) = (x - nose * s * heading.cos(), y - nose * s * heading.sin());
        if sim.state == State::Lifting || end.y >= 0.0 {
            art::fish_heading(f.species, bx, by, s, heading, f.struggle, flex, None);
            for i in 1..=3 {
                let fi = i as f32;
                gfx::line(
                    bx - 12.0 * s - fi * 3.0,
                    by + 6.0 + fi * 2.0,
                    bx - 6.0 * s - fi * 3.0,
                    by + 6.0 + fi * 2.0,
                    rgb(0x32b8ed),
                );
            }
        } else {
            let c = mix(shade(deep, 0.6), deep, (-end.y / 6.0).clamp(0.0, 0.85));
            art::fish_heading(f.species, bx, by, s, heading, f.struggle, flex, Some(c));
            if end.y > -0.45 && !matches!(f.action, Act::Recover) {
                // Thrashing wake and foam flecks when fighting near the surface.
                if let Some((wx, wy, _)) = cam.project(V3::new(end.x, 0.0, end.z)) {
                    let tail_x = wx - 10.0 * s * heading.cos();
                    let jitter = (f.struggle * 1.7).sin() * 4.0 * s;
                    gfx::rect(tail_x - 5.0 * s + jitter, wy, 10.0 * s, 1.0, l.foam);
                    gfx::px(tail_x + 7.0 * s - jitter, wy - 1.0, l.foam);
                }
            }
        }
        if sim.rig.float() {
            // The float rides the line a leader's length above the fish.
            let tip = line.p[0];
            let d = tip.sub(end);
            let u = (sim.rig.lure.leader_m / d.len().max(0.01)).min(1.0);
            let fp = end.add(d.scale(u));
            if let Some((fx, fy, fz)) = cam.project(fp) {
                bobber(sim, fx, fy, fz, cam, l, time, true);
            }
        }
        return;
    }
    let Some((x, y, z)) = cam.project(end) else { return };
    if sim.rig.lure.kind == LureKind::Bait && line.landed {
        // The leader to the hook, then the float on the surface.
        if let Some(h) = sim.hook_point() {
            if let Some((hx, hy, _)) = cam.project(h) {
                gfx::line(x, y, hx, hy, mix(l.foam, deep, 0.78));
                gfx::px(hx, hy, mix(deep, rgb(0x102e39), 0.45));
            }
        }
        bobber(sim, x, y, z, cam, l, time, false);
        return;
    }
    let spec = sim.rig.lure;
    let s = (cam.scale(z) * spec.size_m.max(0.04) / 28.0 * 1.6).clamp(0.14, 1.4);
    if end.y > -0.02 {
        let prev = cam.at(line.end_prev());
        let (mx, my) = (x - prev.0, y - prev.1);
        let angle = if mx * mx + my * my > 0.02 { my.atan2(mx) + std::f32::consts::PI } else { 0.0 };
        let angle = if line.landed { 0.0 } else { angle };
        art::lure(spec, x, y, s, angle, None);
        if line.landed {
            gfx::rect(x - 4.0 * s.max(0.5), y + 2.0, 8.0 * s.max(0.5), 1.0, l.foam);
        }
    } else {
        let c = mix(shade(rgb(spec.colors.0), 0.5), deep, (-end.y / 8.0).clamp(0.0, 0.85));
        gfx::ellipse(x, y, (11.0 * s).max(1.0), (2.3 * s).max(0.5), c);
    }
}

#[allow(clippy::too_many_arguments)]
fn bobber(sim: &Sim, x: f32, y: f32, z: f32, cam: &Camera, l: &Light, time: f32, pulled: bool) {
    let s = (cam.scale(z) * 0.045 / 8.0 * 1.35 * 1.6).clamp(0.35, 1.2);
    let mut bob = (2.5 * time).sin() * s * 0.6;
    if let Some(e) = &sim.encounter {
        bob += match e.phase {
            crate::sim::Phase::Peck => (20.0 * e.clock).sin() * s * 1.4,
            crate::sim::Phase::Take => 3.0 * s,
            _ => 0.0,
        };
    }
    let (surface, _) = scene::water_colors(sim.spot, l);
    if pulled {
        gfx::ellipse(x, y, 3.0 * s.max(0.6), 1.0, mix(rgb(0x775b3e), surface, 0.6));
        return;
    }
    gfx::ellipse(x, y + 1.0, 4.0 * s.max(0.5), 1.0, shade(surface, 0.7));
    art::lure(sim.rig.lure, x, y + bob.round() - 3.0 * s, s, 0.0, None);
    gfx::rect(x - 3.0 * s.max(0.6), y, 6.0 * s.max(0.6), 1.0, l.foam);
}

/// The H106 game's balance arc over the water, with its needle.
pub fn balance(sim: &Sim, flash: bool) {
    let Some(f) = &sim.fish else { return };
    let (cx, cy, r) = (160.0, 104.0, 46.0);
    let green = rgb(0x88dc2d);
    let gold = rgb(0xf9b83c);
    let red = rgb(0xe85137);
    // The arc from -130° to -50°, 3 pixels thick.
    for i in 0..40 {
        let a0 = (-130.0 + i as f32 * 2.0f32).to_radians();
        let a1 = (-130.0 + (i + 1) as f32 * 2.0f32).to_radians();
        let v = ((i as f32 + 0.5) / 20.0 - 1.0).abs();
        let c = if v <= GREEN {
            green
        } else if v < 0.58 {
            mix(green, gold, (v - GREEN) / (0.58 - GREEN))
        } else {
            mix(gold, red, (v - 0.58) / 0.42)
        };
        let (p0, p1) = ((cx + a0.cos() * r, cy + a0.sin() * r), (cx + a1.cos() * r, cy + a1.sin() * r));
        gfx::stroke(p0.0, p0.1, p1.0, p1.1, 5.0, INK);
        gfx::stroke(p0.0, p0.1, p1.0, p1.1, 3.0, c);
    }
    let x = f.balance.x;
    let a = (-90.0 + x * 36.0).to_radians();
    let (c, s) = (a.cos(), a.sin());
    let (tx, ty) = (cx + c * (r + 3.0), cy + s * (r + 3.0));
    let (bx, by) = (cx + c * (r - 7.0), cy + s * (r - 7.0));
    gfx::tri((tx, ty), (bx - s * 3.0, by + c * 3.0), (bx + s * 3.0, by - c * 3.0), rgb(0x000000));
    gfx::tri(
        (tx - c, ty - s),
        (bx - s * 2.0 + c, by + c * 2.0 + s),
        (bx + s * 2.0 + c, by - c * 2.0 + s),
        rgb(0xf3dfad),
    );
    // Which way to press: the side that brings the needle back flashes.
    if x.abs() > GREEN {
        let right = x < 0.0;
        let col = if flash { gold } else { rgb(0x7e8086) };
        let (ax, dir) = if right { (cx + r + 12.0, 1.0) } else { (cx - r - 12.0, -1.0) };
        for k in 0..3 {
            let off = k as f32;
            gfx::rect(ax + dir * off, cy - 18.0 - 3.0 + off, 1.0, 7.0 - 2.0 * off, col);
        }
    }
}

/// A line-strain meter: how close the line is to breaking and the fish's stamina.
pub fn meters(sim: &Sim, x: f32, y: f32) {
    let Some(f) = &sim.fish else { return };
    let Some(line) = &sim.line else { return };
    let setup = sim.rig.setup();
    let strain = (line.tension / (setup.strength * f.line_health.max(0.2))).clamp(0.0, 1.2);
    let bar = |y: f32, v: f32, c: Color, label: &str| {
        gfx::rect(x, y, 60.0, 5.0, INK);
        gfx::rect(x + 1.0, y + 1.0, (58.0 * v.clamp(0.0, 1.0)).round(), 3.0, c);
        gfx::tiny(label, x - 3.0, y - 1.0, 1.0, rgb(0xf3dfad), gfx::Align::Right);
    };
    let sc = if strain > 0.85 {
        rgb(0xe85137)
    } else if strain > 0.6 {
        rgb(0xf9b83c)
    } else {
        rgb(0x88dc2d)
    };
    bar(y, strain, sc, crate::text::tr("LINE", "LINE"));
    bar(y + 9.0, f.energy, rgb(0x5ab0e8), "FISH");
}
