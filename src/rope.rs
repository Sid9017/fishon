//! The fishing line: Verlet particles joined by compliant, tension-only
//! distance constraints (XPBD), one whole-span constraint, the water and the
//! air, then velocity smoothing. A port of the H106 game's rope, which ran this
//! scheme through native vector buffers; the plain-math version here is its
//! test suite's scalar reference.
//!
//! World units are metres: x to the right, y up (the water is y = 0), z away
//! from the angler. Node 0 is pinned to the rod tip; the last node is the lure,
//! the float, or once hooked the fish's mouth. Line pays out at the guide by
//! splicing short spans in there, never by stretching the spans already out.

use crate::rod::H;

/// The most nodes a line may have.
pub const MAX_NODES: usize = 72;
/// The most line a cast can pay out, metres.
pub const MAX_CAST: f32 = 55.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl V3 {
    pub const fn new(x: f32, y: f32, z: f32) -> V3 {
        V3 { x, y, z }
    }
    pub fn add(self, o: V3) -> V3 {
        V3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
    pub fn sub(self, o: V3) -> V3 {
        V3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
    pub fn scale(self, k: f32) -> V3 {
        V3::new(self.x * k, self.y * k, self.z * k)
    }
    pub fn dot(self, o: V3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn lerp(self, o: V3, t: f32) -> V3 {
        self.add(o.sub(self).scale(t))
    }
    /// Horizontal length, ignoring height.
    #[cfg(test)]
    pub fn flat_len(self) -> f32 {
        self.x.hypot(self.z)
    }
}

/// How the end of the line behaves in the water.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Water {
    pub mass: f32,
    /// Buoyancy minus weight per mass, m/s² (positive floats).
    pub acceleration: f32,
    /// Quadratic drag, kg/m.
    pub drag: f32,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub p: Vec<V3>,
    pub prev: Vec<V3>,
    /// Rest length of each span; they add up to `paid`.
    pub rest: Vec<f32>,
    lambda: Vec<f32>,
    pub paid: f32,
    /// Line mass per metre, kg.
    pub density: f32,
    /// Axial stiffness, N.
    pub axial: f32,
    /// Mass at the end: the lure, or the fish.
    pub mass: f32,
    pub fly: bool,
    pub landed: bool,
    /// The end is held at the surface (a topwater lure or a float).
    pub surface: bool,
    pub retrieving_started: bool,
    pub water: Water,
    /// A spinning reel's open spool lets line go more easily than a baitcaster's.
    pub spin_reel: bool,
    /// The line's pull at the tip, newtons.
    pub tension: f32,
    /// Line leaving the spool, m/s.
    pub payout: f32,
    /// Winding never takes the line shorter than this.
    pub minimum: f32,
    pub impact: Option<V3>,
    pub impact_speed: f32,
    /// A fish holds the end.
    pub fish: bool,
    /// The fish is leaping: the end may leave the water.
    pub fish_jumping: bool,
    /// The fish is at the boat.
    pub fish_near: bool,
    /// The water's drift on a lure, m/s.
    pub current: V3,
}

impl Line {
    /// A new line hanging from `tip` with `lure_g` grams on the end.
    pub fn new(tip: V3, lure_g: f32, water: Water, fly: bool) -> Line {
        let paid = if fly { 5.4 } else { 0.65 };
        let n = if fly { 24 } else { 6 };
        let mut p = Vec::with_capacity(MAX_NODES);
        for i in 0..=n {
            let u = i as f32 / n as f32;
            p.push(if fly {
                V3::new(tip.x - 0.35 * u, tip.y * (1.0 - u), tip.z + paid * 0.92 * u)
            } else {
                V3::new(tip.x, tip.y - paid * u, tip.z)
            });
        }
        Line {
            prev: p.clone(),
            p,
            rest: vec![paid / n as f32; n],
            lambda: vec![0.0; n],
            paid,
            density: if fly { 0.0014 } else { 0.00013 },
            axial: if fly { 1200.0 } else { 8000.0 },
            mass: (lure_g / 1000.0).max(0.001),
            fly,
            landed: false,
            surface: false,
            retrieving_started: false,
            water,
            spin_reel: true,
            tension: 0.0,
            payout: 0.0,
            minimum: 0.65,
            impact: None,
            impact_speed: 0.0,
            fish: false,
            fish_jumping: false,
            fish_near: false,
            current: V3::default(),
        }
    }

    pub fn end(&self) -> V3 {
        self.p[self.p.len() - 1]
    }

    pub fn end_prev(&self) -> V3 {
        self.prev[self.prev.len() - 1]
    }

    pub fn set_end(&mut self, p: V3, prev: V3) {
        let n = self.p.len() - 1;
        self.p[n] = p;
        self.prev[n] = prev;
    }

    /// Adds `a` m/s² to the end for one step (Verlet: through its previous position).
    pub fn push_end(&mut self, a: V3) {
        let n = self.prev.len() - 1;
        self.prev[n] = self.prev[n].sub(a.scale(H * H));
    }

    fn weights(&self, i: usize) -> (f32, f32) {
        let node = (self.density * self.rest[i]).max(0.000_02);
        let wa = if i == 0 { 0.0 } else { 1.0 / node };
        let wb = if i + 2 == self.p.len() { 1.0 / self.mass } else { 1.0 / node };
        (wa, wb)
    }

    /// Scales every free node's velocity by `k` (the cast's strength at release).
    pub fn scale_velocity(&mut self, k: f32) {
        for i in 1..self.p.len() {
            self.prev[i] = self.p[i].sub(self.p[i].sub(self.prev[i]).scale(k));
        }
    }

    /// Gives every free node the velocity `v` (a fly line's final haul).
    pub fn set_velocity(&mut self, v: V3) {
        for i in 1..self.p.len() {
            self.prev[i] = self.p[i].sub(v.scale(H));
        }
    }

    /// Collapses the line to one span from the tip to `end` for a fight.
    pub fn hook(&mut self, end: V3, prev: V3, fish_kg: f32) {
        let tip = self.p[0];
        self.p = vec![tip, end];
        self.prev = vec![tip, prev];
        self.paid = self.paid.min(end.sub(tip).len());
        self.rest = vec![self.paid];
        self.lambda = vec![0.0];
        self.mass = fish_kg;
        self.fish = true;
        self.surface = false;
        self.minimum = 0.85;
        self.retrieving_started = true;
        self.water = Water { mass: fish_kg, acceleration: 0.0, drag: 0.5 * 1025.0 * 0.005 * fish_kg.powf(2.0 / 3.0) };
    }

    /// Back to a lure on the end after a fish lets go.
    pub fn unhook(&mut self, lure_g: f32, water: Water, surface: bool) {
        self.fish = false;
        self.fish_jumping = false;
        self.fish_near = false;
        self.mass = (lure_g / 1000.0).max(0.001);
        self.water = water;
        self.surface = surface;
        self.minimum = 0.65;
    }

    /// One step of `H` with the tip at `tip`. `released`: the bail is open
    /// (flying) or the rig is fishing; `lure_drag` scales the end's air drag;
    /// `drag_n` is the reel's drag while a fish pulls.
    pub fn step(&mut self, tip: V3, released: bool, lure_drag: f32, drag_n: f32) {
        let h = H;
        let n = self.p.len();
        let last = self.p[n - 1];
        let vel = last.sub(self.prev[n - 1]).scale(1.0 / h);
        let d = last.sub(tip);
        let distance = d.len();
        // 1. Pay out at the guide while flying, splicing short spans there.
        if released && !self.landed {
            let outward = (d.dot(vel) / distance.max(0.01)).max(0.0);
            let deficit = (distance + outward * h + if self.fly { 0.08 } else { 0.025 } - self.paid).max(0.0);
            let add = deficit.min((MAX_CAST - self.paid).max(0.0));
            self.paid += add;
            self.payout = deficit / h;
            self.rest[0] += add;
            if self.rest[0] > 0.48 && self.p.len() < MAX_NODES {
                let (a, b) = (self.p[0], self.p[1]);
                let q = a.lerp(b, 0.24 / self.rest[0]);
                let total = self.rest[0];
                self.rest[0] = 0.24;
                self.rest.insert(1, total - 0.24);
                self.lambda.push(0.0);
                self.p.insert(1, q);
                self.prev.insert(1, q);
            }
        }
        // 2. Integrate.
        self.integrate(released, d, distance, lure_drag);
        // 3. A fish takes line through the drag.
        if self.fish {
            let e = self.end();
            let dist = e.sub(tip).len();
            let required = dist / (1.0 + drag_n / self.axial) - self.paid;
            let add = required.clamp(0.0, (5.0 * h).min((100.0 - self.paid).max(0.0)));
            self.payout = add / h;
            if add > 0.0 {
                self.paid += add;
                self.rest[0] += add;
            }
        }
        // 4. Pin the root.
        self.p[0] = tip;
        self.prev[0] = tip;
        // 5. Solve.
        let span = self.solve(if self.fish { 2 } else { 6 });
        // 6. Smooth.
        if released || self.landed {
            self.damp();
        }
        let first = self.lambda[0];
        // 8. A hooked fish stays under unless it leaps.
        if self.fish && (self.fish_near || !self.fish_jumping) {
            let n = self.p.len() - 1;
            if self.p[n].y > -0.06 {
                self.p[n].y = -0.06;
                self.prev[n].y = self.prev[n].y.min(-0.06);
            }
        }
        // 9. The pull at the tip.
        self.tension = ((first.abs() + span.abs()) / (h * h)).min(if self.fish { 500.0 } else { 8.0 });
        // 10. Splashdown.
        let n = self.p.len() - 1;
        if released && !self.landed && self.p[n].y <= 0.0 {
            let (e, pe) = (self.p[n], self.prev[n]);
            let iv = e.sub(pe).scale(1.0 / h);
            let u = (pe.y / (pe.y - e.y).max(0.000_01)).clamp(0.0, 1.0);
            let hit = V3::new(pe.x + u * (e.x - pe.x), 0.0, pe.z + u * (e.z - pe.z));
            self.p[n] = hit;
            self.impact = Some(hit);
            self.impact_speed = iv.y.abs();
            self.landed = true;
            let keep = if self.surface { 0.0 } else { 0.12 };
            self.prev[n] = hit.sub(iv.scale(h * keep));
            self.payout = 0.0;
        }
    }

    fn integrate(&mut self, released: bool, d: V3, distance: f32, lure_drag: f32) {
        let h = H;
        let n = self.p.len();
        for i in 1..n {
            let x = self.p[i];
            let mut u = x.sub(self.prev[i]).scale(1.0 / h);
            let speed = u.len();
            let end = i == n - 1;
            let next = if end && self.landed && x.y <= 0.0 {
                // The end in the water: buoyancy and drag, carried by any current.
                // Drag acts on the lure's speed through the water, which may itself be moving.
                let flow = if self.fish { V3::default() } else { V3::new(self.current.x, 0.0, self.current.z) };
                let rel = u.sub(flow);
                let f = 1.0 / (1.0 + self.water.drag / self.water.mass * rel.len() * h);
                u = flow.add(V3::new(rel.x * f, (rel.y + self.water.acceleration * h) * f, rel.z * f));
                let mut p = x.add(u.scale(h));
                if !self.fish_jumping {
                    p.y = p.y.min(0.0);
                }
                if self.surface {
                    p.y = 0.0;
                }
                p
            } else if !end && self.landed && x.y <= 0.0 {
                // Wet line: draggy, a little buoyant.
                let f = 1.0 / (1.0 + 5.0 * h + 0.3 * speed * h);
                V3::new(x.x + u.x * f * h, (x.y + (u.y * f + 0.15 * h) * h).min(0.0), x.z + u.z * f * h)
            } else {
                // In the air: quadratic drag; heavier lures keep their speed.
                let k = if end { 0.000_045 * lure_drag / self.mass } else { 0.016 };
                u = u.scale(1.0 / (1.0 + k * speed * h));
                if !end && x.y <= 0.005 {
                    u.x /= 1.0 + 10.0 * h;
                    u.z /= 1.0 + 10.0 * h;
                }
                if released && end && !self.fly && distance > 0.1 {
                    let resistance = if self.spin_reel { 0.0015 } else { 0.0028 } + speed * speed * 0.000_012;
                    let decel = (speed / h).min(resistance / self.mass);
                    u = u.sub(d.scale(decel / distance * h));
                }
                let mut p = x.add(u.scale(h)).add(V3::new(0.0, -9.81 * h * h, 0.0));
                if !end && p.y < 0.0 && !self.landed {
                    p.y = 0.0;
                }
                p
            };
            self.prev[i] = x;
            self.p[i] = next;
        }
    }

    fn constraint(&mut self, i: usize, alpha: f32) {
        let (a, b) = (self.p[i], self.p[i + 1]);
        let dv = b.sub(a);
        let dl = dv.len();
        if dl < 1e-8 {
            return;
        }
        let (wa, wb) = self.weights(i);
        let alpha = alpha * self.rest[i];
        let old = self.lambda[i];
        // Tension only: a slack span never pushes its ends apart.
        let new = (old + (-(dl - self.rest[i]) - alpha * old) / (wa + wb + alpha)).min(0.0);
        self.lambda[i] = new;
        let k = (new - old) / dl;
        if wa > 0.0 {
            self.p[i] = a.sub(dv.scale(wa * k));
        }
        if wb > 0.0 {
            self.p[i + 1] = b.add(dv.scale(wb * k));
        }
    }

    fn solve(&mut self, iterations: usize) -> f32 {
        let h = H;
        let spans = self.rest.len();
        self.lambda.resize(spans, 0.0);
        self.lambda.iter_mut().for_each(|l| *l = 0.0);
        let alpha = 1.0 / self.axial / (h * h);
        let mut span_lambda = 0.0;
        let tip = self.p[0];
        let n = self.p.len();
        for it in 1..=iterations {
            if it % 2 == 1 {
                for i in 0..spans {
                    self.constraint(i, alpha);
                }
            } else {
                for i in (0..spans).rev() {
                    self.constraint(i, alpha);
                }
            }
            if spans > 1 {
                let e = self.p[n - 1].sub(tip);
                let dist = e.len();
                if dist > self.paid {
                    let w = 1.0 / self.mass;
                    let a = self.paid / self.axial / (h * h);
                    let dl = (-(dist - self.paid) - a * span_lambda) / (w + a);
                    span_lambda += dl;
                    self.p[n - 1] = self.p[n - 1].add(e.scale(w * dl / dist));
                }
            }
            if !self.landed {
                for q in self.p.iter_mut().take(n.saturating_sub(1)).skip(1) {
                    q.y = q.y.max(0.0);
                }
            } else if !self.retrieving_started {
                let y = &mut self.p[n - 1].y;
                *y = if self.surface { 0.0 } else { y.min(0.0) };
            }
        }
        span_lambda
    }

    #[allow(clippy::needless_range_loop)]
    fn damp(&mut self) {
        let h = H;
        let n = self.p.len();
        let blend = 1.0 - (-(if self.fly { 14.0 } else { 45.0 }) * h).exp();
        let axial_blend = if self.fish { 0.0 } else { 1.0 - (-80.0 * h).exp() };
        let v: Vec<V3> = (0..n).map(|i| self.p[i].sub(self.prev[i]).scale(1.0 / h)).collect();
        for i in 1..n.saturating_sub(1) {
            let mean = v[i - 1].add(v[i + 1]).scale(0.5);
            let vi = v[i].add(mean.sub(v[i]).scale(blend));
            self.prev[i] = self.p[i].sub(vi.scale(h));
        }
        if axial_blend <= 0.0 {
            return;
        }
        for i in 0..self.rest.len() {
            let dv = self.p[i + 1].sub(self.p[i]);
            let dl = dv.len();
            if dl >= self.rest[i] * 0.998 && dl > 1e-8 {
                let rel = self.p[i + 1].sub(self.prev[i + 1]).sub(self.p[i].sub(self.prev[i]));
                let s = rel.dot(dv) / (h * dl);
                if s > 0.0 {
                    let (wa, wb) = self.weights(i);
                    let imp = s * axial_blend / (wa + wb) * h / dl;
                    self.prev[i] = self.prev[i].sub(dv.scale(wa * imp));
                    self.prev[i + 1] = self.prev[i + 1].add(dv.scale(wb * imp));
                }
            }
        }
    }

    /// Winds `amount` metres in at the guide, removing the spans it consumes.
    pub fn wind(&mut self, amount: f32) {
        let mut take = amount.max(0.0).min((self.paid - self.minimum).max(0.0));
        self.paid -= take;
        let mut removed = 0;
        while take > 1e-10 {
            if take >= self.rest[0] && self.rest.len() > 1 {
                take -= self.rest[0];
                self.rest.remove(0);
                removed += 1;
            } else {
                self.rest[0] -= take;
                take = 0.0;
            }
        }
        if self.rest.len() > 1 && self.rest[0] < 0.025 {
            let r = self.rest.remove(0);
            self.rest[0] += r;
            removed += 1;
        }
        for _ in 0..removed {
            self.p.remove(1);
            self.prev.remove(1);
        }
        self.lambda.truncate(self.rest.len());
    }

    /// Pays `amount` metres out at the guide up to `max_paid`, splicing short
    /// spans when needed for multi-span lines. Returns the metres paid out.
    pub fn pay_out(&mut self, amount: f32, max_paid: f32) -> f32 {
        let add = amount.max(0.0).min((max_paid - self.paid).max(0.0));
        if add <= 0.0 {
            return 0.0;
        }
        self.paid += add;
        self.rest[0] += add;
        if !self.fish {
            while self.rest[0] > 0.48 && self.p.len() < MAX_NODES {
                let (a, b) = (self.p[0], self.p[1]);
                let q = a.lerp(b, 0.24 / self.rest[0]);
                let total = self.rest[0];
                self.rest[0] = 0.24;
                self.rest.insert(1, total - 0.24);
                self.lambda.push(0.0);
                self.p.insert(1, q);
                self.prev.insert(1, q);
            }
        }
        add
    }

    /// Sets the single span's length directly (lifting a fish).
    pub fn set_single_span(&mut self, len: f32) {
        self.paid = len;
        if let Some(r) = self.rest.first_mut() {
            *r = len;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Buoyancy {
    Surface,
    Float,
    Suspend,
    SlowSink,
    Sink,
}

/// How a lure behaves in water, from its build.
pub fn water_profile(grams: f32, size_m: f32, soft: bool, buoyancy: Buoyancy, drag: f32) -> Water {
    let mass = (grams / 1000.0).max(0.001);
    let displaced = match buoyancy {
        Buoyancy::Suspend => 1.0,
        Buoyancy::Float | Buoyancy::Surface => 1.06,
        Buoyancy::SlowSink => 0.93,
        Buoyancy::Sink => 0.82,
    };
    let area = size_m * if soft { 0.009 } else { 0.016 };
    Water { mass, acceleration: 9.81 * (displaced - 1.0), drag: 0.5 * 1025.0 * area * drag }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::rod::{self, Action, Power, Rod, Style};

    /// Casts with the lure stroke at `charge` and returns the line at splashdown and the range.
    pub fn cast(charge: f32, grams: f32, rod: &mut Rod) -> (Line, f32) {
        cast_at(charge, grams, rod, 0.88)
    }

    pub fn cast_at(charge: f32, grams: f32, rod: &mut Rod, release: f32) -> (Line, f32) {
        let water = water_profile(grams, 0.09, false, Buoyancy::Float, 0.9);
        let mut line = Line::new(rod.tip(), grams, water, false);
        let mut clock = 0.0;
        let mut flying = false;
        for _ in 0..(12.0 / H) as usize {
            let target = if flying {
                rod::FORWARD
            } else {
                clock += H;
                rod::cast_motion(clock, Style::Lure).0
            };
            rod.step(rod::Load {
                handle_angle: target,
                lure_g: if flying { 0.0 } else { grams },
                ..Default::default()
            });
            line.step(rod.tip(), flying, 0.9, 0.0);
            if !flying && clock >= release {
                flying = true;
                line.scale_velocity(0.3 + 0.7 * charge);
            }
            if line.landed {
                break;
            }
        }
        let range = line.impact.map(|p| (p.x - rod::BUTT.0).hypot(p.z - rod::BUTT.1)).unwrap_or(0.0);
        (line, range)
    }

    #[test]
    fn a_full_cast_flies_far_and_a_weak_one_short() {
        let (line, full) = cast(1.0, 14.0, &mut Rod::new(2.44, Power::ML, Action::RF));
        let (_, weak) = cast(0.1, 14.0, &mut Rod::new(2.44, Power::ML, Action::RF));
        assert!(line.landed && line.end().y == 0.0);
        assert!(full > 8.0 && full < MAX_CAST, "full {full}");
        assert!(weak > 2.0 && weak < full * 0.7, "weak {weak} full {full}");
        assert!(line.impact.unwrap().z > 1.3);
        let total: f32 = line.rest.iter().sum();
        assert!((total - line.paid).abs() < 1e-3, "rest adds up to paid");
        assert!(line.p.len() <= MAX_NODES);
    }

    #[test]
    fn winding_takes_line_in_without_going_under_the_minimum() {
        let (mut line, _) = cast(0.8, 14.0, &mut Rod::new(2.44, Power::ML, Action::RF));
        let tip = line.p[0];
        let before = line.end().sub(tip).flat_len();
        for _ in 0..600 {
            line.retrieving_started = true;
            line.wind(0.75 / 0.58 * H);
            line.step(tip, true, 0.9, 0.0);
        }
        let after = line.end().sub(tip).flat_len();
        assert!(after < before - 3.0, "{before} -> {after}");
        for _ in 0..20_000 {
            line.wind(0.02);
            line.step(tip, true, 0.9, 0.0);
        }
        assert!((line.paid - line.minimum).abs() < 1e-4);
        let total: f32 = line.rest.iter().sum();
        assert!((total - line.paid).abs() < 1e-3);
    }

    #[test]
    fn paying_out_extends_line_and_keeps_rest_consistent() {
        let (mut line, _) = cast(0.4, 14.0, &mut Rod::new(2.44, Power::ML, Action::RF));
        let before = line.paid;
        let added = line.pay_out(3.0, MAX_CAST);
        assert!((added - 3.0).abs() < 1e-4);
        assert!((line.paid - (before + 3.0)).abs() < 1e-4);
        let total: f32 = line.rest.iter().sum();
        assert!((total - line.paid).abs() < 1e-3, "rest adds up to paid");
        assert!(line.p.len() <= MAX_NODES);
        // Never pays past the cap.
        line.pay_out(1000.0, MAX_CAST);
        assert!((line.paid - MAX_CAST).abs() < 1e-4);
        assert_eq!(line.pay_out(1.0, MAX_CAST), 0.0);
        // Single-span hooked line also extends cleanly.
        let end = line.end();
        line.hook(end, end, 2.0);
        let hooked_paid = line.paid;
        let out = line.pay_out(2.5, 100.0);
        assert!((out - 2.5).abs() < 1e-4);
        assert!((line.paid - (hooked_paid + 2.5)).abs() < 1e-4);
        assert_eq!(line.rest.len(), 1);
        assert!((line.rest[0] - line.paid).abs() < 1e-4);
    }

    #[test]
    fn a_floater_rises_and_a_sinker_sinks() {
        let tip = V3::new(0.0, 1.5, 1.5);
        let mut float = Line::new(tip, 10.0, water_profile(10.0, 0.09, false, Buoyancy::Float, 1.0), false);
        let mut sink = Line::new(tip, 10.0, water_profile(10.0, 0.09, false, Buoyancy::Sink, 1.0), false);
        for line in [&mut float, &mut sink] {
            line.landed = true;
            line.paid = 3.0;
            line.rest = vec![0.5; 6];
            let n = line.p.len() - 1;
            line.p[n] = V3::new(0.0, -0.5, 3.0);
            line.prev[n] = line.p[n];
            for _ in 0..240 {
                line.step(tip, true, 1.0, 0.0);
            }
        }
        assert!(float.end().y > -0.35, "rises: {}", float.end().y);
        assert!(sink.end().y < -0.6, "{}", sink.end().y);
    }
}
