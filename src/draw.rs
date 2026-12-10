//! The live fishing view at 640×480: the tapered rod with cork/EVA grip,
//! machined reel seat, guides and lit reel; the fishing line; lures and floats;
//! fish under and over the water; splashes and wakes; and the fight's balance
//! arc and tension meters.

use crate::art;
use crate::gear::{self, LureKind};
use crate::gfx::{self, mix, rgb, shade};
use crate::proj::Camera;
use crate::rod::POINTS;
use crate::rope::V3;
use crate::scene;
use crate::sim::{Act, Phase, Sim, State, GREEN};
use crate::sky::{self, Light};
use raylib_sys::Color;

const INK: Color = rgb(0x102532);

/// The fishing line: the line's own colour in the air, fading into the water below.
pub fn line(sim: &Sim, cam: &Camera, l: &Light) {
    let Some(line) = &sim.line else { return };
    let (surface, deep) = scene::water_colors(sim.spot, l);
    let dry = mix(rgb(sim.rig.line.color), l.horizon, 0.14);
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
            mix(dry, surface, ((z - 2.0) / 48.0).clamp(0.0, 0.5))
        };
        cols.push(c);
    }
    if pts.len() >= 2 {
        gfx::polyline(&pts, &cols);
    }
}

/// Computes a smooth unit normal perpendicular to the rod polyline at index `i`,
/// consistently pointing toward the rod's right / lower side on screen.
fn rod_normal(pts: &[(f32, f32)], i: usize) -> (f32, f32) {
    let a = pts[i.saturating_sub(1)];
    let b = pts[(i + 1).min(pts.len() - 1)];
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dy).max(1e-4);
    // Rod generally goes up-left (dy < 0): (-dy, dx) points right-downward.
    let (mut nx, mut ny) = (-dy / len, dx / len);
    if nx < 0.0 && dy < 0.0 {
        nx = -nx;
        ny = -ny;
    }
    (nx, ny)
}

/// The live fishing rod along its 65 beam points: continuous smooth taper,
/// sculpted cork or EVA split-grip, metallic reel seat, decorative wraps,
/// ferrules, ringed line guides, tip-top and a scene-lit reel.
pub fn rod(sim: &Sim, cam: &Camera, l: &Light) {
    let pose = sim.rod.pose();
    let pts: Vec<(f32, f32)> = pose.iter().map(|p| cam.at(*p)).collect();
    let spec = sim.rig.rod;
    let fly = spec.style == crate::rod::Style::Fly;
    let float = spec.style == crate::rod::Style::Float;
    let grip_end = if fly { 16 } else { 14 };

    let blank = sky::lit(rgb(spec.blank), l);
    let blank_hi = shade(blank, 1.50);
    let blank_sh = shade(blank, 0.70);
    let grip = sky::lit(if spec.cork { rgb(0xd8ac70) } else { rgb(0x323a42) }, l);
    let grip_hi = sky::lit(if spec.cork { rgb(0xf2cf92) } else { rgb(0x525c68) }, l);
    let grip_sh = sky::lit(if spec.cork { rgb(0xa4763e) } else { rgb(0x1c2228) }, l);
    let gold = sky::lit(rgb(0xe8be5e), l);
    let gold_hi = sky::lit(rgb(0xffeba4), l);
    let metal = sky::lit(rgb(0xa4aeb8), l);
    let metal_hi = sky::lit(rgb(0xe4edf5), l);
    let metal_dark = sky::lit(rgb(0x4a525c), l);
    let wrap_col = sky::lit(rgb(0x8e3a2a), l);
    let ink = sky::lit(INK, l);

    // Handle carried back past the butt.
    let (a, b) = (pts[0], pts[1]);
    let (dx, dy) = (a.0 - b.0, a.1 - b.1);
    let len = dx.hypot(dy).max(0.001);
    let (ux, uy) = (dx / len, dy / len);
    let butt = (a.0 + ux * 72.0, a.1 + uy * 72.0);
    let (bnx, bny) = rod_normal(&pts, 0);

    // Pass 1: Continuous dark ink silhouette for handle + tapered blank.
    gfx::stroke(a.0, a.1, butt.0, butt.1, 13.0, ink);
    for i in 1..POINTS {
        let (p, q) = (pts[i - 1], pts[i]);
        let w = if i < grip_end {
            13.0
        } else {
            let t = (i - grip_end) as f32 / (POINTS - 1 - grip_end) as f32;
            (9.6 - 6.6 * t.powf(0.85)).max(3.0)
        };
        gfx::stroke(p.0, p.1, q.0, q.1, w, ink);
    }

    // Pass 2: Handle fill (extended butt + grip section), with 3D cylindrical shading.
    gfx::stroke(a.0, a.1, butt.0, butt.1, 9.0, grip);
    gfx::stroke(a.0 - bnx * 2.2, a.1 - bny * 2.2, butt.0 - bnx * 2.2, butt.1 - bny * 2.2, 2.5, grip_hi);
    gfx::stroke(a.0 + bnx * 2.2, a.1 + bny * 2.2, butt.0 + bnx * 2.2, butt.1 + bny * 2.2, 2.5, grip_sh);

    for i in 1..grip_end {
        let (p, q) = (pts[i - 1], pts[i]);
        let (nx, ny) = rod_normal(&pts, i);
        // Modern non-cork lure rods show a split-grip carbon window in the lower handle.
        let split_gap = !spec.cork && spec.style == crate::rod::Style::Lure && (4..8).contains(&i);
        if split_gap {
            gfx::stroke(p.0, p.1, q.0, q.1, 6.2, blank);
            gfx::line(p.0 - nx * 1.6, p.1 - ny * 1.6, q.0 - nx * 1.6, q.1 - ny * 1.6, blank_hi);
        } else {
            gfx::stroke(p.0, p.1, q.0, q.1, 9.0, grip);
            gfx::stroke(p.0 - nx * 2.2, p.1 - ny * 2.2, q.0 - nx * 2.2, q.1 - ny * 2.2, 2.5, grip_hi);
            gfx::stroke(p.0 + nx * 2.2, p.1 + ny * 2.2, q.0 + nx * 2.2, q.1 + ny * 2.2, 2.5, grip_sh);
        }
    }

    // Cork ring seams & pore texture, or EVA accent collars.
    if spec.cork {
        for k in 1..=5 {
            let p = (a.0 + ux * (k as f32 * 12.0), a.1 + uy * (k as f32 * 12.0));
            gfx::line(p.0 - bnx * 4.0, p.1 - bny * 4.0, p.0 + bnx * 4.0, p.1 + bny * 4.0, grip_sh);
            gfx::px(p.0 - bnx * 1.0, p.1 - bny * 1.0, sky::lit(rgb(0x8a5e2c), l));
        }
        for i in (2..grip_end).step_by(3) {
            let p = pts[i];
            let (nx, ny) = rod_normal(&pts, i);
            gfx::line(p.0 - nx * 4.0, p.1 - ny * 4.0, p.0 + nx * 4.0, p.1 + ny * 4.0, grip_sh);
        }
    } else {
        let collar = pts[8.min(grip_end - 1)];
        let (nx, ny) = rod_normal(&pts, 8.min(grip_end - 1));
        gfx::stroke(collar.0 - nx * 4.5, collar.1 - ny * 4.5, collar.0 + nx * 4.5, collar.1 + ny * 4.5, 2.0, gold);
    }

    // Pass 3: Tapered blank core, underside shadow, and sunlit specular edge.
    for i in grip_end..POINTS {
        let (p, q) = (pts[i - 1], pts[i]);
        let t = (i - grip_end) as f32 / (POINTS - 1 - grip_end) as f32;
        let w = (6.6 - 5.1 * t.powf(0.85)).max(1.5);
        gfx::stroke(p.0, p.1, q.0, q.1, w, blank);
        if w >= 2.6 {
            let (nx, ny) = rod_normal(&pts, i);
            let off = (w * 0.32).max(1.0);
            gfx::line(p.0 - nx * off, p.1 - ny * off, q.0 - nx * off, q.1 - ny * off, blank_hi);
            gfx::line(p.0 + nx * off, p.1 + ny * off, q.0 + nx * off, q.1 + ny * off, blank_sh);
        }
    }

    // Winding check collar & decorative thread wrap at grip_end.
    let band = pts[grip_end];
    let (wnx, wny) = rod_normal(&pts, grip_end);
    gfx::stroke(band.0 - wnx * 5.2, band.1 - wny * 5.2, band.0 + wnx * 5.2, band.1 + wny * 5.2, 4.0, ink);
    gfx::stroke(band.0 - wnx * 4.6, band.1 - wny * 4.6, band.0 + wnx * 4.6, band.1 + wny * 4.6, 2.5, gold);
    gfx::line(band.0 - wnx * 4.2, band.1 - wny * 4.2, band.0, band.1, gold_hi);
    // Decorative cross-wrap just above the winding check.
    let wrap_a = pts[grip_end + 1];
    let wrap_b = pts[grip_end + 3];
    gfx::stroke(wrap_a.0, wrap_a.1, wrap_b.0, wrap_b.1, 6.4, wrap_col);
    gfx::line(wrap_a.0 - wnx * 2.2, wrap_a.1 - wny * 2.2, wrap_b.0 - wnx * 2.2, wrap_b.1 - wny * 2.2, gold);

    // Machined reel seat around the mounting point.
    let seat_i: usize = if fly { 3 } else { 11 };
    let seat_a = pts[seat_i.saturating_sub(2)];
    let seat_b = pts[(seat_i + 2).min(grip_end - 1)];
    let (snx, sny) = rod_normal(&pts, seat_i);
    gfx::stroke(seat_a.0, seat_a.1, seat_b.0, seat_b.1, 12.0, ink);
    gfx::stroke(seat_a.0, seat_a.1, seat_b.0, seat_b.1, 8.5, metal_dark);
    gfx::stroke(
        seat_a.0 - snx * 1.5,
        seat_a.1 - sny * 1.5,
        seat_b.0 - snx * 1.5,
        seat_b.1 - sny * 1.5,
        3.0,
        metal,
    );
    gfx::line(
        seat_a.0 - snx * 2.6,
        seat_a.1 - sny * 2.6,
        seat_b.0 - snx * 2.6,
        seat_b.1 - sny * 2.6,
        metal_hi,
    );

    // Ferrules / telescopic section joints.
    if float {
        for idx in [24, 35, 46, 55] {
            let p = pts[idx];
            let (nx, ny) = rod_normal(&pts, idx);
            let r = 3.2 - (idx as f32 / 65.0) * 1.4;
            gfx::stroke(p.0 - nx * r, p.1 - ny * r, p.0 + nx * r, p.1 + ny * r, 2.0, gold);
        }
    } else {
        let idx = 36;
        let p = pts[idx];
        let (nx, ny) = rod_normal(&pts, idx);
        gfx::stroke(p.0 - nx * 3.0, p.1 - ny * 3.0, p.0 + nx * 3.0, p.1 + ny * 3.0, 3.0, ink);
        gfx::stroke(p.0 - nx * 2.4, p.1 - ny * 2.4, p.0 + nx * 2.4, p.1 + ny * 2.4, 1.8, gold);
    }

    // The reel at its seat: under the rod for spinning/fly, on top for casters.
    let seat = pts[if fly { 3 } else { 12 }];
    let over = matches!(sim.rig.reel.kind, gear::ReelKind::Bait | gear::ReelKind::Round);
    let side = if over { 1.0 } else { -1.0 };
    let reel_x = seat.0 + 4.0;
    let reel_y = seat.1 + if over { -9.0 } else { 18.0 };
    art::reel_lit(sim.rig.reel, reel_x, reel_y, 1.08, Some(l));

    // Detailed ringed line guides along the blank (large stripper guide tapering to small runners).
    const GUIDES: [usize; 6] = [20, 29, 38, 46, 53, 59];
    let mut thread_pts = Vec::with_capacity(GUIDES.len() + 2);
    let spool_exit = match sim.rig.reel.kind {
        gear::ReelKind::Spin => (reel_x - 16.0, reel_y - 3.0),
        gear::ReelKind::Bait | gear::ReelKind::Round => (reel_x - 4.0, reel_y - 4.0),
        gear::ReelKind::Fly => (reel_x - 6.0, reel_y - 4.0),
    };
    thread_pts.push(spool_exit);
    for (k, &idx) in GUIDES.iter().enumerate() {
        let p = pts[idx];
        let (nx, ny) = rod_normal(&pts, idx);
        let g_len = (8.8 - k as f32 * 1.05).max(3.2);
        let ring_r = (2.6 - k as f32 * 0.28).max(1.1);
        // Guide thread wrap on blank.
        let wa = pts[idx.saturating_sub(1)];
        let wb = pts[(idx + 1).min(POINTS - 1)];
        gfx::stroke(wa.0, wa.1, wb.0, wb.1, (5.5 - k as f32 * 0.5).max(2.2), wrap_col);
        // Angled metallic guide frame leg.
        let tip = (p.0 + nx * side * g_len, p.1 + ny * side * g_len);
        gfx::stroke(p.0, p.1, tip.0, tip.1, 2.5, ink);
        gfx::line(p.0, p.1, tip.0, tip.1, metal);
        // Ceramic guide ring with metallic rim.
        gfx::circle(tip.0, tip.1, ring_r + 0.9, ink);
        gfx::circle(tip.0, tip.1, ring_r, metal_hi);
        if ring_r >= 1.5 {
            gfx::circle(tip.0, tip.1, (ring_r - 0.9).max(0.6), ink);
        }
        thread_pts.push(tip);
    }
    thread_pts.push(pts[POINTS - 1]);

    // Taut fishing line running from the reel spool cleanly through every guide ring to the tip-top.
    if sim.line.is_some() {
        let line_c = mix(rgb(sim.rig.line.color), l.horizon, 0.14);
        let cols = vec![line_c; thread_pts.len() - 1];
        gfx::polyline(&thread_pts, &cols);
    }

    // Reinforced tip-top guide with high-visibility tip wrap.
    let tip = pts[POINTS - 1];
    let pre = pts[POINTS - 3];
    gfx::stroke(pre.0, pre.1, tip.0, tip.1, 2.2, sky::lit(rgb(0xf27c44), l));
    gfx::circle(tip.0, tip.1, 2.2, ink);
    gfx::circle(tip.0, tip.1, 1.2, sky::lit(rgb(0xf4f8fc), l));
}

/// Art units across a fish drawing, nose to tail.
const FISH_UNITS: f32 = 46.0;

fn fish_scale(cam: &Camera, z: f32, cm: f32) -> f32 {
    (cam.scale(z) * cm / 100.0 / FISH_UNITS).clamp(0.16, 6.0)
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
            let ry = (rad * 0.3).max(1.5);
            let col = mix(l.foam, surface, age / 1.4);
            gfx::ring(x, y + 1.0, rad, ry, mix(shade(surface, 0.72), surface, age / 1.4));
            gfx::ring(x, y, rad, ry, col);
        }
        if r.age < 0.55 {
            for i in 0..14 {
                let a = 2.399 * i as f32;
                let speed = (0.55 + (i % 4) as f32 * 0.22) * r.strength;
                let up = (speed * r.age - 4.905 * r.age * r.age).max(0.0);
                let p = r.at.add(V3::new(a.cos() * r.age * 0.45, up, a.sin() * r.age * 0.45));
                if let Some((px, py, _)) = cam.project(p) {
                    let drop = if i % 3 == 0 { 2.0 } else { 1.0 };
                    gfx::rect(px, py, drop, drop, if i % 2 == 0 { rgb(0xf7ffff) } else { l.foam });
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
            // Cascading water droplets dripping off a leaping or lifted fish.
            for i in 1..=5 {
                let fi = i as f32;
                let dx = bx - 8.0 * s - fi * 5.0 + (time * 12.0 + fi).sin() * 2.0;
                let dy = by + 10.0 + fi * 4.5;
                gfx::rect(dx, dy, 4.0 + s * 2.0, 2.0, rgb(0x52c8f4));
                gfx::px(dx + 1.0, dy, rgb(0xf4ffff));
            }
        } else {
            let c = mix(shade(deep, 0.58), deep, (-end.y / 6.0).clamp(0.0, 0.85));
            art::fish_heading(f.species, bx, by, s, heading, f.struggle, flex, Some(c));
            if end.y > -0.45 && !matches!(f.action, Act::Recover) {
                // Thrashing wake and frothy whitewater when fighting near the surface.
                if let Some((wx, wy, _)) = cam.project(V3::new(end.x, 0.0, end.z)) {
                    let tail_x = wx - 10.0 * s * heading.cos();
                    let jitter = (f.struggle * 1.7).sin() * 4.5 * s;
                    gfx::rect(tail_x - 6.0 * s + jitter, wy + 1.0, 12.0 * s, 2.0, shade(surface, 0.72));
                    gfx::rect(tail_x - 5.0 * s + jitter, wy, 10.0 * s, 2.0, l.foam);
                    gfx::rect(tail_x + 6.5 * s - jitter, wy - 2.0, 3.0, 2.0, rgb(0xf4ffff));
                    gfx::rect(tail_x - 7.5 * s + jitter, wy - 1.0, 2.0, 2.0, l.foam);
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
                gfx::rect(hx - 1.0, hy - 1.0, 2.0, 2.0, mix(deep, rgb(0x102e39), 0.45));
            }
        }
        bobber(sim, x, y, z, cam, l, time, false);
        return;
    }
    let spec = sim.rig.lure;
    let s = (cam.scale(z) * spec.size_m.max(0.04) / 28.0 * 1.6).clamp(0.28, 2.8);
    if end.y > -0.02 {
        let prev = cam.at(line.end_prev());
        let (mx, my) = (x - prev.0, y - prev.1);
        let angle = if mx * mx + my * my > 0.02 { my.atan2(mx) + std::f32::consts::PI } else { 0.0 };
        let angle = if line.landed { 0.0 } else { angle };
        art::lure(spec, x, y, s, angle, None);
        if line.landed {
            gfx::ellipse(x, y + 3.0, 6.0 * s.max(0.7), 1.5, shade(surface, 0.75));
            gfx::rect(x - 4.5 * s.max(0.7), y + 2.0, 9.0 * s.max(0.7), 2.0, l.foam);
        }
    } else {
        let c = mix(shade(rgb(spec.colors.0), 0.5), deep, (-end.y / 8.0).clamp(0.0, 0.85));
        gfx::ellipse(x, y, (11.0 * s).max(2.0), (2.4 * s).max(1.0), c);
    }
}

#[allow(clippy::too_many_arguments)]
fn bobber(sim: &Sim, x: f32, y: f32, z: f32, cam: &Camera, l: &Light, time: f32, pulled: bool) {
    let s = (cam.scale(z) * 0.045 / 8.0 * 1.35 * 1.6).clamp(0.7, 2.4);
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
        gfx::ellipse(x, y, 3.5 * s.max(0.8), 1.5, mix(rgb(0x775b3e), surface, 0.6));
        return;
    }
    gfx::ellipse(x, y + 2.0, 4.5 * s.max(0.8), 1.5, shade(surface, 0.68));
    gfx::ring(x, y + 1.0, 6.5 * s.max(0.8), 2.0, mix(l.foam, surface, 0.45));
    art::lure(sim.rig.lure, x, y + bob.round() - 3.0 * s, s, 0.0, None);
    gfx::rect(x - 3.5 * s.max(0.8), y, 7.0 * s.max(0.8), 2.0, l.foam);
}

/// The H106 game's balance arc over the water, with its needle, rendered crisp at 640×480.
pub fn balance(sim: &Sim, flash: bool) {
    let Some(f) = &sim.fish else { return };
    let (cx, cy, r) = (320.0, 208.0, 92.0);
    let green = rgb(0x88dc2d);
    let gold = rgb(0xf9b83c);
    let red = rgb(0xe85137);
    let segs = 56;
    // Outer ink bezel, coloured arc, and sunlit inner highlight.
    for i in 0..segs {
        let a0 = (-130.0 + i as f32 * 80.0 / segs as f32).to_radians();
        let a1 = (-130.0 + (i + 1) as f32 * 80.0 / segs as f32).to_radians();
        let (p0, p1) = ((cx + a0.cos() * r, cy + a0.sin() * r), (cx + a1.cos() * r, cy + a1.sin() * r));
        gfx::stroke(p0.0, p0.1, p1.0, p1.1, 11.0, INK);
    }
    for i in 0..segs {
        let a0 = (-130.0 + i as f32 * 80.0 / segs as f32).to_radians();
        let a1 = (-130.0 + (i + 1) as f32 * 80.0 / segs as f32).to_radians();
        let v = (((i as f32 + 0.5) / (segs as f32 * 0.5)) - 1.0).abs();
        let c = if v <= GREEN {
            green
        } else if v < 0.58 {
            mix(green, gold, (v - GREEN) / (0.58 - GREEN))
        } else {
            mix(gold, red, (v - 0.58) / 0.42)
        };
        let (p0, p1) = ((cx + a0.cos() * r, cy + a0.sin() * r), (cx + a1.cos() * r, cy + a1.sin() * r));
        gfx::stroke(p0.0, p0.1, p1.0, p1.1, 6.5, c);
        let (h0, h1) = ((cx + a0.cos() * (r + 1.8), cy + a0.sin() * (r + 1.8)), (cx + a1.cos() * (r + 1.8), cy + a1.sin() * (r + 1.8)));
        gfx::line(h0.0, h0.1, h1.0, h1.1, shade(c, 1.32));
    }
    // Crisp tick marks showing the safe green-zone boundaries.
    for sgn in [-1.0f32, 1.0] {
        let a = (-90.0 + sgn * GREEN * 40.0).to_radians();
        gfx::stroke(
            cx + a.cos() * (r - 4.0),
            cy + a.sin() * (r - 4.0),
            cx + a.cos() * (r + 4.0),
            cy + a.sin() * (r + 4.0),
            2.0,
            INK,
        );
    }
    // Shaded pointer needle with pivot cap.
    let x = f.balance.x;
    let a = (-90.0 + x * 36.0).to_radians();
    let (c, s) = (a.cos(), a.sin());
    let (tx, ty) = (cx + c * (r + 7.0), cy + s * (r + 7.0));
    let (bx, by) = (cx + c * (r - 15.0), cy + s * (r - 15.0));
    gfx::tri((tx, ty), (bx - s * 6.5, by + c * 6.5), (bx + s * 6.5, by - c * 6.5), rgb(0x000000));
    gfx::tri(
        (tx - c * 2.0, ty - s * 2.0),
        (bx - s * 4.2 + c * 2.0, by + c * 4.2 + s * 2.0),
        (bx + s * 4.2 + c * 2.0, by - c * 4.2 + s * 2.0),
        rgb(0xf3dfad),
    );
    gfx::tri(
        (tx - c * 2.0, ty - s * 2.0),
        (bx - s * 3.5 + c * 2.0, by + c * 3.5 + s * 2.0),
        (bx + c * 2.0, by + s * 2.0),
        rgb(0xfff6dc),
    );
    gfx::circle(bx + c * 3.0, by + s * 3.0, 3.0, INK);
    gfx::circle(bx + c * 3.0, by + s * 3.0, 1.8, rgb(0xd8b058));

    // Which way to press: the side that brings the needle back flashes.
    if x.abs() > GREEN {
        let right = x < 0.0;
        let col = if flash { gold } else { rgb(0x7e8086) };
        let (ax, dir) = if right { (cx + r + 24.0, 1.0) } else { (cx - r - 24.0, -1.0) };
        let ay = cy - 36.0;
        gfx::tri((ax + dir * 9.0, ay), (ax - dir * 3.0, ay - 9.0), (ax - dir * 3.0, ay + 9.0), INK);
        gfx::tri((ax + dir * 6.0, ay), (ax - dir * 1.0, ay - 6.0), (ax - dir * 1.0, ay + 6.0), col);
    }
}

/// Line-strain and fish-stamina meters at 640×480.
pub fn meters(sim: &Sim, x: f32, y: f32) {
    let Some(f) = &sim.fish else { return };
    let Some(line) = &sim.line else { return };
    let setup = sim.rig.setup();
    let strain = (line.tension / (setup.strength * f.line_health.max(0.2))).clamp(0.0, 1.2);
    let bar = |y: f32, v: f32, c: Color, label: &str| {
        gfx::panel(x, y, 122.0, 12.0, INK);
        gfx::rect(x + 2.0, y + 2.0, 118.0, 8.0, rgb(0x162430));
        let fill = (118.0 * v.clamp(0.0, 1.0)).round();
        if fill > 0.0 {
            gfx::rect(x + 2.0, y + 2.0, fill, 8.0, c);
            gfx::rect(x + 2.0, y + 2.0, fill, 2.0, shade(c, 1.32));
            gfx::rect(x + 2.0, y + 8.0, fill, 2.0, shade(c, 0.78));
        }
        gfx::tiny(label, x - 6.0, y, 2.0, INK, gfx::Align::Right);
        gfx::tiny(label, x - 8.0, y - 2.0, 2.0, rgb(0xf3dfad), gfx::Align::Right);
    };
    let sc = if strain > 0.85 {
        rgb(0xe85137)
    } else if strain > 0.6 {
        rgb(0xf9b83c)
    } else {
        rgb(0x88dc2d)
    };
    bar(y, strain, sc, crate::text::tr("LINE", "LINE"));
    bar(y + 20.0, f.energy, rgb(0x5ab0e8), "FISH");
}
