//! One fishing session at a spot: the rod, the line and whatever is on it,
//! stepped at a fixed 120 Hz. The states, the encounter schedule, the bite,
//! the auto hook-set, the fight's actions and losses and the balance needle
//! are the H106 game's (`tick_sim` and friends); the cast now comes from the
//! stick or the gauge (`cast`), and the reel can be held or driven by R2.

use crate::cast::Throw;
use crate::fish::{self, Diet, Species};
use crate::gear::{self, LineSpec, LureKind, LureSpec, ReelKind, ReelSpec, RodSpec, Setup};
use crate::proj::Camera;
use crate::rod::{self, smooth, Load, Rod, Style, H};
use crate::rope::{Line, V3};
use crate::scene::Spot;

/// A small seeded random source (Park–Miller, as the H106 game used).
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        // Scramble small seeds, whose first Park–Miller draws would all be tiny.
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        Rng((z ^ (z >> 31)) % 2_147_483_646 + 1)
    }
    pub fn next(&mut self) -> f32 {
        self.0 = self.0 * 48271 % 2_147_483_647;
        self.0 as f32 / 2_147_483_647.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Ready,
    /// The rod is loaded behind the shoulder (stick pulled back, or A held).
    Aiming,
    Casting,
    Flight,
    Waiting,
    Fight,
    /// The fish comes over the rail.
    Lifting,
    /// The catch card is up.
    Landed,
    Retrieved,
    /// The line broke; a fresh rig in a moment.
    Lost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Approach,
    Peck,
    Take,
}

#[derive(Clone, Debug)]
pub struct Encounter {
    pub species: &'static Species,
    pub kg: f32,
    pub cm: f32,
    pub phase: Phase,
    pub clock: f32,
    pub pos: V3,
    pub prev: V3,
    pub bite_side: f32,
    pub surface_attack: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Run,
    Turn,
    Shake,
    Dive,
    Jump,
    Recover,
}

const ACTS: [Act; 6] = [Act::Run, Act::Turn, Act::Shake, Act::Dive, Act::Jump, Act::Recover];

/// The needle the player keeps in the green with left and right.
#[derive(Clone, Debug, Default)]
pub struct Balance {
    pub x: f32,
    v: f32,
    left: f32,
    right: f32,
    at: f32,
    edge: f32,
    fish: f32,
}

pub const GREEN: f32 = 0.16;

impl Balance {
    fn decay(&mut self, now: f32) {
        let dt = (now - self.at).max(0.0);
        self.left *= (-dt / 0.3).exp();
        self.right *= (-dt / 0.3).exp();
        self.at = self.at.max(now);
    }

    pub fn tap(&mut self, right: bool, now: f32) {
        self.decay(now);
        let side = if right { &mut self.right } else { &mut self.left };
        *side = (*side + 0.65).min(2.8);
    }

    /// Returns the side pull for the rod, and true when the needle sat at an end too long.
    fn step(&mut self, h: f32, now: f32, force: f32, energy: f32) -> (f32, bool) {
        let age = (now - self.at).max(0.0);
        let (l, r) = (self.left * (-age / 0.3).exp(), self.right * (-age / 0.3).exp());
        let effort = force * 0.7 * (0.35 + 0.65 * energy);
        self.fish += (effort - self.fish) * (1.0 - (-h / 0.12).exp());
        self.v += (self.fish + 1.8 * (r - l) - 2.2 * self.v) * h;
        self.x = (self.x + 1.7 * self.v * h).clamp(-1.0, 1.0);
        self.edge = if self.x.abs() >= 0.995 { self.edge + h } else { 0.0 };
        (((r - l) * 0.18).clamp(-0.48, 0.48), self.edge >= 1.2)
    }
}

#[derive(Clone, Debug)]
pub struct Hooked {
    pub species: &'static Species,
    pub kg: f32,
    pub cm: f32,
    pub energy: f32,
    pub action: Act,
    action_clock: f32,
    action_duration: f32,
    cooldown: f32,
    pub slack_risk: f32,
    pub hook_damage: f32,
    pub line_health: f32,
    heading: f32,
    side: f32,
    wind_clock: f32,
    wind_active: bool,
    start_angle: f32,
    pub break_stress: f32,
    quality: f32,
    hook_limit: f32,
    pub balance: Balance,
    pub near: bool,
    cover: Option<(f32, f32, f32)>,
    cover_clock: f32,
    loss: Option<Loss>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loss {
    LineBreak,
    Abrasion,
    HookTear,
    Slack,
    Balance,
}

impl Loss {
    pub fn text(self) -> &'static str {
        use crate::text::tr;
        match self {
            Loss::LineBreak => tr("断线了！", "The line snapped!"),
            Loss::Abrasion => tr("鱼线被礁石磨断了", "Cut off on the cover"),
            Loss::HookTear => tr("脱钩了", "The hook pulled"),
            Loss::Slack => tr("线松了，鱼跑了", "Slack line: it got away"),
            Loss::Balance => tr("没稳住，鱼跑了", "Lost the balance: it got away"),
        }
    }
}

/// What a landed catch was.
#[derive(Clone, Debug)]
pub enum Haul {
    Fish { species: &'static Species, kg: f32, cm: f32 },
    Junk { junk: &'static fish::Junk },
}

impl PartialEq for Haul {
    fn eq(&self, o: &Haul) -> bool {
        match (self, o) {
            (Haul::Fish { species: a, kg: x, .. }, Haul::Fish { species: b, kg: y, .. }) => a.id == b.id && x == y,
            (Haul::Junk { junk: a }, Haul::Junk { junk: b }) => a.id == b.id,
            _ => false,
        }
    }
}

impl Haul {
    pub fn value(&self) -> u32 {
        match self {
            Haul::Fish { species, kg, .. } => species.value(*kg),
            Haul::Junk { .. } => 1,
        }
    }
}

/// Things that happened this step, for sound and the screen.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Cast,
    Splash(V3),
    Pop(V3),
    Nibble,
    Bite,
    Hook,
    Reel,
    Drag,
    Lost(Loss),
    Landed(Haul),
}

#[derive(Clone, Copy, Debug)]
pub struct Rig {
    pub rod: &'static RodSpec,
    pub reel: &'static ReelSpec,
    pub line: &'static LineSpec,
    pub lure: &'static LureSpec,
}

impl Rig {
    pub fn starter() -> Rig {
        Rig {
            rod: gear::rod(gear::STARTER[0]).unwrap(),
            reel: gear::reel(gear::STARTER[1]).unwrap(),
            line: gear::line(gear::STARTER[2]).unwrap(),
            lure: gear::lure(gear::STARTER[3]).unwrap(),
        }
    }
    pub fn fly(&self) -> bool {
        self.rod.style == Style::Fly
    }
    pub fn float(&self) -> bool {
        self.lure.kind == LureKind::Bait
    }
    pub fn setup(&self) -> Setup {
        gear::setup(self.reel, self.line)
    }
    pub fn price(&self) -> u32 {
        self.rod.price + self.reel.price + self.lure.price + self.line.price
    }
}

#[derive(Clone, Debug, Default)]
struct Retrieve {
    queue: u32,
    active: bool,
    clock: f32,
    duration: f32,
    amount: f32,
    amplitude: f32,
    walk_side: f32,
    popped: bool,
}

/// A splash or pop on the water, aged in seconds.
#[derive(Clone, Copy, Debug)]
pub struct Ripple {
    pub at: V3,
    pub age: f32,
    pub strength: f32,
}

pub struct Sim {
    pub spot: Spot,
    pub rig: Rig,
    pub state: State,
    pub rod: Rod,
    pub line: Option<Line>,
    low_angle: f32,
    pub elapsed: f32,
    /// Seconds since the session began: the needle's clock.
    pub now: f32,
    accumulator: f32,
    cast_clock: f32,
    cast_power: f32,
    pub aim: f32,
    /// How far the rod is loaded back while aiming, 0..1.
    pub load: f32,
    release_angle: f32,
    splash_angle: f32,
    retrieve_end: (f32, f32),
    retrieve: Retrieve,
    /// Wind continuously: A held, or R2's pull (0..1).
    pub reel_hold: f32,
    pub encounter: Option<Encounter>,
    encounter_clock: f32,
    next_encounter: Option<f32>,
    pub fish: Option<Hooked>,
    pub hook_clock: f32,
    setup: Setup,
    lift_clock: f32,
    lift_y: f32,
    pub landing_clock: f32,
    pub haul: Option<Haul>,
    junk: Option<&'static fish::Junk>,
    loss_clock: f32,
    pub last_loss: Option<Loss>,
    pub range: f32,
    pub ripples: Vec<Ripple>,
    pub events: Vec<Event>,
    rng: Rng,
    /// The hour of day (for feeding) and the wind level (0–3).
    pub hour: f32,
    pub wind: usize,
    drag_tick: f32,
}

impl Sim {
    pub fn new(spot: Spot, rig: Rig, seed: u64) -> Sim {
        let rod = Rod::new(rig.rod.length_m(), rig.rod.power, rig.rod.action);
        let low_angle = rod.low_angle();
        let mut s = Sim {
            spot,
            rig,
            state: State::Ready,
            rod,
            line: None,
            low_angle,
            elapsed: 0.0,
            now: 0.0,
            accumulator: 0.0,
            cast_clock: 0.0,
            cast_power: 0.0,
            aim: 0.0,
            load: 0.0,
            release_angle: rod::FORWARD,
            splash_angle: rod::FORWARD,
            retrieve_end: (rod::FORWARD, 0.0),
            retrieve: Retrieve::default(),
            reel_hold: 0.0,
            encounter: None,
            encounter_clock: 0.0,
            next_encounter: None,
            fish: None,
            hook_clock: 0.0,
            setup: rig.setup(),
            lift_clock: 0.0,
            lift_y: 0.0,
            landing_clock: 0.0,
            haul: None,
            junk: None,
            loss_clock: 0.0,
            last_loss: None,
            range: 0.0,
            ripples: Vec::new(),
            events: Vec::new(),
            rng: Rng::new(seed),
            hour: 9.0,
            wind: 1,
            drag_tick: 0.0,
        };
        s.reset();
        s
    }

    /// Back to the rod in hand with the lure hanging, keeping the rig.
    pub fn reset(&mut self) {
        let aim = self.aim;
        self.rod = Rod::new(self.rig.rod.length_m(), self.rig.rod.power, self.rig.rod.action);
        self.rod.yaw = aim;
        self.state = State::Ready;
        self.elapsed = 0.0;
        self.accumulator = 0.0;
        self.encounter = None;
        self.fish = None;
        self.junk = None;
        self.retrieve = Retrieve::default();
        self.next_encounter = None;
        self.encounter_clock = 0.0;
        self.setup = self.rig.setup();
        self.line = Some(self.fresh_line(false));
    }

    pub fn set_rig(&mut self, rig: Rig) {
        self.rig = rig;
        self.low_angle = Rod::new(rig.rod.length_m(), rig.rod.power, rig.rod.action).low_angle();
        self.reset();
    }

    fn fresh_line(&self, fly: bool) -> Line {
        let lure = self.rig.lure;
        let mut line = Line::new(self.rod.tip(), lure.grams, lure.water(), fly);
        line.spin_reel = self.rig.reel.kind == ReelKind::Spin;
        line.axial *= self.rig.line.stiffness;
        line
    }

    /// Whether a cast can start now.
    pub fn can_cast(&self) -> bool {
        matches!(self.state, State::Ready | State::Retrieved | State::Aiming)
    }

    /// The rod is being loaded (stick back or gauge): 0 at rest, 1 fully back.
    pub fn set_load(&mut self, load: f32, aim: f32) {
        if !self.can_cast() {
            return;
        }
        self.aim = aim;
        self.load = load;
        if load > 0.02 {
            if self.state != State::Aiming {
                self.state = State::Aiming;
                self.elapsed = 0.0;
            }
        } else if self.state == State::Aiming {
            self.state = State::Ready;
        }
    }

    /// Throws: the forward stroke starts at once from the loaded rod.
    pub fn throw(&mut self, t: Throw) {
        if !self.can_cast() {
            return;
        }
        let aim = t.aim;
        let loaded = if self.state == State::Aiming { self.load } else { 0.0 };
        let rod = self.rod.clone();
        self.reset();
        if loaded > 0.0 {
            // Keep the loaded rod and the lure swinging behind it.
            self.rod = rod;
        }
        self.aim = aim;
        self.rod.yaw = aim;
        self.cast_power = t.power.clamp(0.0, 1.0);
        // Join the stroke where the loaded rod already is: the stick (or gauge) did the backswing.
        self.cast_clock = rod::loaded_start(self.rig.rod.style) * loaded;
        self.state = State::Casting;
        if loaded == 0.0 || self.rig.fly() {
            self.line = Some(self.fresh_line(self.rig.fly()));
        }
        // Junk is rolled once per cast; cheaper rigs snag more.
        let odds = match self.rig.price() {
            p if p >= 1500 => 0.003,
            p if p >= 900 => 0.01,
            p if p >= 360 => 0.03,
            _ => 0.06,
        };
        let r = self.rng.next();
        self.junk = if self.spot == Spot::Stream {
            None
        } else if r < odds {
            Some(&fish::JUNK[0])
        } else if r < odds + 0.02 {
            Some(&fish::JUNK[if self.spot == Spot::Wetland { 3 } else { 1 }])
        } else if r < odds + 0.03 && self.spot == Spot::Sea {
            Some(&fish::JUNK[2])
        } else {
            None
        };
        self.events.push(Event::Cast);
    }

    /// One turn of the reel handle (A while the lure is out).
    pub fn reel_click(&mut self) {
        if self.state != State::Waiting {
            return;
        }
        let Some(line) = &mut self.line else { return };
        line.minimum = if self.rig.float() { 0.85 } else { 0.65 };
        line.retrieving_started = true;
        self.retrieve.queue = (self.retrieve.queue + 1).min(3);
    }

    /// Left or right during a fight.
    pub fn tap(&mut self, right: bool) {
        let now = self.now;
        if let Some(f) = &mut self.fish {
            f.balance.tap(right, now);
        }
    }

    /// Dismisses the catch card.
    pub fn dismiss(&mut self) -> bool {
        if self.state == State::Landed && self.landing_clock >= 1.2 {
            self.reset();
            self.state = State::Retrieved;
            return true;
        }
        false
    }

    pub fn released(&self) -> bool {
        matches!(self.state, State::Flight | State::Waiting | State::Retrieved) || self.fish.is_some()
    }

    /// The hook's place: the float rig's hook hangs below the float.
    pub fn hook_point(&self) -> Option<V3> {
        let line = self.line.as_ref()?;
        let p = line.end();
        if self.rig.float() && self.fish.is_none() {
            let floor = -self.spot.depth(p.x, p.z) + 0.08;
            Some(V3::new(p.x, (p.y - self.rig.lure.leader_m).max(floor), p.z))
        } else {
            Some(p)
        }
    }

    /// Advances by `dt` seconds of real time.
    pub fn update(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.1);
        self.now += dt;
        for r in &mut self.ripples {
            r.age += dt;
        }
        self.ripples.retain(|r| r.age < 1.6);
        match self.state {
            State::Landed => {
                self.landing_clock += dt;
                return;
            }
            State::Lifting => {
                self.lift(dt);
                return;
            }
            _ => {}
        }
        self.accumulator += dt;
        while self.accumulator + 1e-9 >= H {
            self.accumulator -= H;
            self.step();
            if matches!(self.state, State::Landed | State::Lifting) {
                self.accumulator = 0.0;
                return;
            }
        }
    }

    fn lift(&mut self, dt: f32) {
        self.lift_clock = (self.lift_clock + dt).min(0.45);
        self.elapsed += dt;
        if let Some(line) = &mut self.line {
            let p = line.end();
            let up = V3::new(p.x, self.lift_y + 0.9 * smooth(0.0, 1.0, self.lift_clock / 0.45), p.z);
            line.set_end(up, p);
            let len = up.sub(line.p[0]).len();
            line.set_single_span(len);
        }
        if self.lift_clock >= 0.45 {
            if let Some(f) = self.fish.take() {
                self.haul = Some(Haul::Fish { species: f.species, kg: f.kg, cm: f.cm });
                self.events.push(Event::Landed(self.haul.clone().unwrap()));
            }
            self.state = State::Landed;
            self.landing_clock = 0.0;
            self.line = None;
            self.rod.fight_dir = None;
            self.rod.rail_blend = 0.0;
        }
    }

    fn step(&mut self) {
        self.elapsed += H;
        if self.state == State::Lost {
            self.loss_clock += H;
            if self.loss_clock > 1.0 {
                self.reset();
            }
        }
        let mut releasing = false;
        let mut target = match self.state {
            State::Aiming => smooth(rod::REST, rod::AIM, self.load),
            State::Casting => {
                self.cast_clock += H;
                let (a, r) = rod::cast_motion(self.cast_clock, self.rig.rod.style);
                releasing = r;
                a
            }
            State::Flight => smooth(self.release_angle, rod::FORWARD, self.elapsed / 0.75),
            State::Waiting => smooth(self.splash_angle, self.low_angle, self.elapsed / 1.1),
            State::Retrieved => smooth(self.retrieve_end.0, rod::FORWARD, (self.elapsed - self.retrieve_end.1) / 0.9),
            _ => rod::REST,
        };
        let bite_load = self.step_encounter();
        if self.fish.is_some() {
            let motion = self.step_fish_before();
            let f = self.fish.as_ref().unwrap();
            target = smooth(f.start_angle, if f.near { -2.40 } else { -2.08 }, self.hook_clock / 0.7) + motion;
        }
        target += self.step_retrieve();
        if self.state == State::Landed {
            return;
        }
        let lure_g = if self.state == State::Casting { self.rig.lure.grams } else { 0.0 };
        let line_n =
            self.line.as_ref().map_or(0.0, |l| l.tension.min(if self.fish.is_some() { 40.0 } else { 0.7 })) + bite_load;
        self.rod.step(Load { handle_angle: target, lure_g, line_n, drag_n: gear::beam_drag(self.rig.reel) });
        let side = self.fish.as_ref().map_or(0.0, |f| f.side);
        self.rod.yaw +=
            (self.aim + side - self.rod.yaw).clamp(-0.8 * H, 0.8 * H) * if self.fish.is_some() { 1.0 } else { 6.0 };
        if self.line.is_none() {
            return;
        }
        let tip = self.rod.tip();
        let released = self.released();
        let (spot, time) = (self.spot, self.now);
        let drag = self.setup.drag;
        let lure_drag = self.rig.lure.drag;
        {
            let line = self.line.as_mut().unwrap();
            line.current =
                if line.landed && self.fish.is_none() { spot.current(line.end(), time) } else { V3::default() };
            line.step(tip, released, lure_drag, drag);
            // The bed: nothing sinks through it.
            if line.landed {
                let e = line.end();
                let bed = -spot.depth(e.x, e.z) + 0.04;
                if e.y < bed {
                    let n = line.p.len() - 1;
                    line.p[n].y = bed;
                    line.prev[n].y = line.prev[n].y.max(bed);
                }
            }
        }
        if self.fish.is_some() {
            self.step_fish_after(tip);
            if matches!(self.state, State::Lifting | State::Landed) {
                return;
            }
        }
        if self.fish.is_some() {
            let payout = self.line.as_ref().map_or(0.0, |l| l.payout);
            self.drag_tick -= H;
            if payout > 0.05 && self.drag_tick <= 0.0 {
                self.drag_tick = 0.12;
                self.events.push(Event::Drag);
            }
        }
        if releasing && self.state == State::Casting {
            self.state = State::Flight;
            self.elapsed = 0.0;
            self.release_angle = self.rod.angle;
            let fly = self.rig.fly();
            let power = self.cast_power;
            let line = self.line.as_mut().unwrap();
            line.surface = self.rig.lure.surface();
            if fly {
                let speed = 12.0 + 12.0 * power;
                let (s, c) = self.aim.sin_cos();
                line.set_velocity(V3::new(-0.1 * speed * c + speed * s, 4.0, speed * c + 0.1 * speed * s));
            } else {
                // The H106 game scaled the stroke's line velocity by 0.3..1.0 with the
                // charge; the stick's flick reaches further, to 1.7, for the larger spots.
                line.scale_velocity(0.3 + 1.4 * power);
            }
        } else if self.state == State::Flight && self.line.as_ref().is_some_and(|l| l.landed) {
            self.state = State::Waiting;
            self.elapsed = 0.0;
            self.splash_angle = self.rod.angle;
            let line = self.line.as_ref().unwrap();
            if let Some(p) = line.impact {
                self.range = (p.x - rod::BUTT.0).hypot(p.z - rod::BUTT.1);
                let strength =
                    (line.impact_speed / 8.0).clamp(0.4, 1.6) * (self.rig.lure.grams / 14.0).sqrt().clamp(0.4, 1.4);
                self.ripples.push(Ripple { at: p, age: 0.0, strength });
                self.events.push(Event::Splash(p));
            }
        }
    }

    // ---- Reeling in ----------------------------------------------------------------

    fn step_retrieve(&mut self) -> f32 {
        if self.state != State::Waiting {
            return 0.0;
        }
        let Some(line) = &mut self.line else { return 0.0 };
        let r = &mut self.retrieve;
        if self.reel_hold > 0.05 {
            line.minimum = if self.rig.float() { 0.85 } else { 0.65 };
            line.retrieving_started = true;
        }
        if line.paid <= line.minimum + 1e-7 {
            *r = Retrieve::default();
            if line.retrieving_started {
                self.state = State::Retrieved;
                self.retrieve_end = (self.rod.angle, self.elapsed);
                if let Some(j) = self.junk.take() {
                    self.haul = Some(Haul::Junk { junk: j });
                    self.events.push(Event::Landed(self.haul.clone().unwrap()));
                    self.state = State::Landed;
                    self.landing_clock = 0.6;
                    self.line = None;
                }
            }
            return 0.0;
        }
        let hold = self.reel_hold;
        if !r.active && (r.queue > 0 || hold > 0.05) {
            r.queue = r.queue.saturating_sub(1);
            r.active = true;
            r.clock = 0.0;
            r.walk_side = if r.walk_side > 0.0 { -1.0 } else { 1.0 };
            r.popped = false;
            let float = self.rig.float();
            r.duration =
                if float { 0.48 } else { 0.58 } / (0.6 + 0.4 * hold.max(if r.queue > 0 { 1.0 } else { 0.0 })).max(0.6);
            r.amount = if float {
                if hold > 0.05 {
                    0.55
                } else {
                    0.12
                }
            } else if self.rig.fly() {
                0.5
            } else {
                0.75
            };
            r.amplitude = if float { 0.025 } else { 0.095 };
            self.events.push(Event::Reel);
        }
        if !r.active {
            return 0.0;
        }
        let before = r.clock / r.duration;
        r.clock = (r.clock + H).min(r.duration);
        let u = r.clock / r.duration;
        // Topwater actions: the pencil walks from side to side, the popper spits.
        let lure = self.rig.lure;
        if lure.surface() && lure.kind == LureKind::Lure && self.fish.is_none() {
            match lure.art {
                gear::Art::Pencil | gear::Art::Frog => {
                    let (e, tip) = (line.end(), line.p[0]);
                    let (dx, dz) = (tip.x - e.x, tip.z - e.z);
                    let n = dx.hypot(dz).max(0.01);
                    let a = 7.0 * (std::f32::consts::PI * u).sin() * r.walk_side;
                    line.push_end(V3::new(-dz / n * a, 0.0, dx / n * a));
                }
                gear::Art::Popper if !r.popped && u >= 0.1 => {
                    r.popped = true;
                    let p = line.end();
                    self.ripples.push(Ripple { at: p, age: 0.0, strength: 0.7 });
                    self.events.push(Event::Pop(p));
                }
                _ => {}
            }
        }
        line.wind(r.amount * (smooth(0.0, 1.0, u) - smooth(0.0, 1.0, before)));
        let jerk = r.amplitude * (std::f32::consts::PI * u).sin().powi(2);
        if r.clock >= r.duration {
            r.active = false;
        }
        jerk
    }

    // ---- Encounters --------------------------------------------------------------

    fn habitat_weight(&self, s: &Species, distance: f32, depth: f32) -> f32 {
        let (d0, d1) = fish::reach(s);
        let h = s.habitat;
        if distance < d0 || distance > d1 || depth < h.depth.0 || depth > h.depth.1 {
            return 0.0;
        }
        let lure = self.rig.lure;
        match lure.kind {
            LureKind::Bait => {
                let (p, g, m) = lure.appeal;
                h.abundance
                    * match h.diet {
                        Diet::Predator => 0.2 * p,
                        Diet::Grazer => g,
                        Diet::Mixed => m,
                    }
            }
            LureKind::Fly | LureKind::Lure => match h.diet {
                Diet::Grazer => 0.0,
                Diet::Mixed => {
                    let soft =
                        lure.kind == LureKind::Fly || matches!(lure.art, gear::Art::PaddleTail | gear::Art::Worm);
                    h.abundance * if soft { 0.35 } else { 0.08 }
                }
                Diet::Predator => h.abundance,
            },
        }
    }

    fn pick_encounter(&mut self) -> Option<Encounter> {
        let p = self.hook_point()?;
        let depth = (-p.y).max(0.0);
        let distance = (p.x - rod::BUTT.0).hypot(p.z - rod::BUTT.1);
        let mut weights = Vec::new();
        let (mut total, mut baseline) = (0.0, 0.0);
        for s in fish::at(self.spot) {
            let base = self.habitat_weight(s, distance, depth);
            let w = base * fish::feeding(s.period, self.hour, self.wind);
            weights.push((s, w));
            total += w;
            baseline += base;
        }
        if total <= 0.0 || baseline <= 0.0 {
            return None;
        }
        // Clear water makes fish line-shy: stealthier line bites more there.
        let stealth = if self.spot == Spot::Stream { self.setup.stealth } else { self.setup.stealth.sqrt() };
        if self.rng.next() > 1.0 - (-0.8 * total / baseline * stealth).exp() {
            return None;
        }
        let mut pick = self.rng.next() * total;
        for (s, w) in weights {
            pick -= w;
            if pick <= 0.0 && w > 0.0 {
                let kg = s.min_kg + (s.max_kg - s.min_kg) * self.rng.next().powi(2);
                let kg = (kg * 100.0).round() / 100.0;
                let heading = self.rng.next() * std::f32::consts::TAU;
                let radius = 1.0 + self.rng.next() * 2.5;
                let x = p.x + heading.cos() * radius;
                let z = (p.z + heading.sin() * radius).max(1.0);
                let bed = -self.spot.depth(x, z) + 0.15;
                let y = (p.y - 0.2 - self.rng.next() * 1.8).clamp(bed.min(-0.12), -0.12);
                let pos = V3::new(x, y, z);
                return Some(Encounter {
                    species: s,
                    kg,
                    cm: s.cm(kg),
                    phase: Phase::Approach,
                    clock: 0.0,
                    pos,
                    prev: pos,
                    bite_side: if self.rng.next() < 0.5 { -1.0 } else { 1.0 },
                    surface_attack: self.rig.lure.kind == LureKind::Lure && self.rig.lure.surface(),
                });
            }
        }
        None
    }

    fn step_encounter(&mut self) -> f32 {
        if self.state != State::Waiting || self.junk.is_some() {
            return 0.0;
        }
        self.encounter_clock += H;
        if self.next_encounter.is_none() {
            self.next_encounter = Some(4.0 + self.rng.next() * 4.0);
        }
        let paid = self.line.as_ref().map_or(0.0, |l| l.paid);
        if self.encounter.is_none() && self.encounter_clock >= self.next_encounter.unwrap() && paid > 1.5 {
            self.encounter = self.pick_encounter();
            self.next_encounter = Some(self.encounter_clock + 5.0 + self.rng.next() * 5.0);
        }
        let Some(hook) = self.hook_point() else { return 0.0 };
        let float = self.rig.float();
        let spot = self.spot;
        let Some(e) = &mut self.encounter else { return 0.0 };
        e.clock += H;
        let line = self.line.as_mut().unwrap();
        let p = line.end();
        e.prev = e.pos;
        let target = V3::new(
            hook.x,
            if e.surface_attack && e.phase != Phase::Approach {
                p.y
            } else {
                (-0.12f32).min(hook.y - if float { 0.0 } else { 0.12 })
            },
            hook.z,
        );
        e.pos = e.pos.add(target.sub(e.pos).scale((H * 1.5).min(1.0)));
        e.pos.y = e.pos.y.max(-spot.depth(e.pos.x, e.pos.z) + 0.12);
        match e.phase {
            Phase::Approach => {
                if e.clock > 1.2 + e.species.behavior.caution * 0.006 {
                    e.phase = Phase::Peck;
                    e.clock = 0.0;
                    self.events.push(Event::Nibble);
                }
                0.0
            }
            Phase::Peck => {
                if e.clock > 0.65 {
                    if e.surface_attack {
                        self.ripples.push(Ripple { at: p, age: 0.0, strength: 1.8 });
                        line.surface = false;
                    }
                    e.phase = Phase::Take;
                    e.clock = 0.0;
                    self.events.push(Event::Bite);
                }
                0.18 * (e.clock * 20.0).sin().max(0.0)
            }
            Phase::Take => {
                if e.clock >= 0.35 {
                    self.start_hook();
                    return 0.0;
                }
                let side = e.bite_side;
                let n = line.prev.len() - 1;
                line.prev[n].x += side * 0.8 * H * H;
                if float || e.surface_attack {
                    line.surface = false;
                    line.prev[n].y += 2.8 * H * H;
                }
                0.65 + 0.3 * (e.clock * 12.0).sin().powi(2)
            }
        }
    }

    fn start_hook(&mut self) {
        let Some(e) = self.encounter.take() else { return };
        let b = e.species.behavior;
        self.setup = self.rig.setup();
        let quality = (0.92 - (e.clock - 0.55).abs() * 0.25).clamp(0.6, 0.94);
        let hook = self.hook_point().unwrap();
        let line = self.line.as_mut().unwrap();
        let mut prev = line.end_prev();
        let end = if self.rig.float() {
            prev.y += hook.y - line.end().y;
            line.paid += self.rig.lure.leader_m;
            hook
        } else {
            line.end()
        };
        line.hook(end, prev, e.kg);
        self.state = State::Fight;
        self.retrieve = Retrieve::default();
        self.hook_clock = 0.0;
        self.fish = Some(Hooked {
            species: e.species,
            kg: e.kg,
            cm: e.cm,
            energy: 1.0,
            action: if e.surface_attack { Act::Dive } else { Act::Recover },
            action_clock: 0.0,
            action_duration: if e.surface_attack { 0.9 } else { 0.65 },
            cooldown: 0.0,
            slack_risk: 0.0,
            hook_damage: 0.0,
            line_health: 1.0,
            heading: 1.0,
            side: 0.0,
            wind_clock: 0.0,
            wind_active: false,
            start_angle: self.rod.angle,
            break_stress: 0.0,
            quality,
            hook_limit: self.setup.drag * (0.78 + b.hook_hold * 0.007) * quality,
            balance: Balance { at: self.now, ..Balance::default() },
            near: false,
            cover: None,
            cover_clock: 0.0,
            loss: None,
        });
        self.events.push(Event::Hook);
    }

    fn choose_action(&mut self, p: V3) {
        let (cover, dist) = self.spot.nearest_cover(p);
        let roll = self.rng.next();
        let heading = if self.rng.next() < 0.5 { -1.0 } else { 1.0 };
        let extra = self.rng.next();
        let f = self.fish.as_mut().unwrap();
        let b = f.species.behavior;
        let last = ACTS.iter().position(|a| *a == f.action);
        let w = fish::action_weights(&b, f.kg, f.energy, dist < 7.0, p.y > -0.35, f.cooldown, last);
        let mut r = roll;
        let mut action = Act::Recover;
        for (i, a) in ACTS.iter().enumerate() {
            r -= w[i];
            if r <= 0.0 {
                action = *a;
                break;
            }
        }
        f.action = action;
        f.action_clock = 0.0;
        f.heading = heading;
        f.action_duration = if action == Act::Run { b.sprint_seconds } else { 1.0 + extra * 1.7 };
        if action == Act::Run {
            f.cooldown = f.action_duration + b.sprint_cooldown;
        }
        f.cover = Some(cover);
    }

    fn step_fish_before(&mut self) -> f32 {
        let p = self.line.as_ref().unwrap().end();
        {
            let f = self.fish.as_mut().unwrap();
            f.action_clock += H;
            f.cooldown = (f.cooldown - H).max(0.0);
            if f.action_clock >= f.action_duration {
                self.choose_action(p);
            }
        }
        self.hook_clock += H;
        let now = self.now;
        let drag = self.setup.drag;
        let spot = self.spot;
        let line = self.line.as_mut().unwrap();
        let f = self.fish.as_mut().unwrap();
        let b = f.species.behavior;
        f.near = (p.x - rod::RAIL.0).hypot(p.z - rod::RAIL.1) < 3.5;
        self.rod.rail_blend = (self.rod.rail_blend + if f.near { 0.8 * H } else { -0.8 * H }).clamp(0.0, 1.0);
        if f.near {
            line.minimum = (line.p[0].sub(p).len() - 0.005).max(0.85);
            if f.action == Act::Jump {
                f.action = Act::Recover;
            }
        }
        line.fish_near = f.near;
        line.fish_jumping = f.action == Act::Jump;
        let mut rate = if f.action == Act::Run { 0.075 } else { 0.005 + (100.0 - b.endurance) * 0.000_25 }
            + line.tension / f.kg.max(0.1) * 0.0015;
        if f.action == Act::Recover {
            rate *= 0.35;
        }
        let regain = if f.action == Act::Recover { b.recovery * 0.000_09 * H } else { 0.0 };
        f.energy = (f.energy - rate * H + regain).clamp(0.04, 1.0);
        let mut speed = (0.18 + b.burst * 0.009) * f.kg.powf(0.12).clamp(0.6, 1.7) * (0.22 + 0.78 * f.energy);
        let (mut x, mut y, mut z) = (0.0, 0.0, 0.0);
        match f.action {
            Act::Run => {
                x = f.heading * 0.5;
                z = 1.0;
                speed *= 2.2;
            }
            Act::Turn => {
                x = f.heading;
                z = 0.12;
            }
            Act::Shake => {
                x = f.heading * 0.3;
                z = 0.12;
                speed *= 0.45;
            }
            Act::Dive => {
                y = -0.7;
                z = 0.3;
                if let Some(c) = f.cover {
                    x = (c.0 - p.x) * 0.25;
                    z = (c.1 - p.z) * 0.25;
                }
            }
            Act::Jump => {
                y = if f.action_clock < 0.3 { 1.0 } else { -0.2 };
                x = f.heading * 0.3;
                speed *= 1.4;
            }
            Act::Recover => {
                if f.near {
                    x = rod::RAIL.0 - p.x;
                    z = rod::RAIL.1 - p.z;
                    y = 0.18;
                } else {
                    x = f.heading * 0.12;
                    z = -0.2;
                }
                speed *= 0.3;
            }
        }
        let shake = if f.action == Act::Shake { (f.action_clock * 26.0).sin() } else { 0.0 };
        let struggle =
            f.heading * (0.75 + b.agility * 0.007) * if f.action == Act::Run { 1.4 } else { 1.0 } + shake * 0.6;
        x += struggle * 0.3;
        let (side, lost) = f.balance.step(H, now, struggle, f.energy);
        f.side = side;
        if lost {
            f.loss = Some(Loss::Balance);
        }
        let dir = V3::new(x, y, z);
        let dir = if dir.len() > 0.001 { dir.scale(1.0 / dir.len()) } else { dir };
        let vel = p.sub(line.end_prev()).scale(1.0 / H);
        let response = 1.0 + b.agility * 0.015;
        let mut acc = dir.scale(speed).sub(vel).scale(response);
        let cap = (0.8 + b.burst * 0.028) * (0.3 + 0.7 * f.energy);
        if acc.len() > cap {
            acc = acc.scale(cap / acc.len());
        }
        if f.action == Act::Shake {
            acc.x += shake * (0.2 + b.headshake * 0.008);
        }
        line.push_end(acc);
        let n = line.p.len() - 1;
        let bed = -spot.depth(p.x, p.z) + 0.12;
        if line.p[n].y < bed {
            line.p[n].y = bed;
            line.prev[n].y = bed;
        }
        if line.p[n].z < 1.0 {
            line.p[n].z = 1.0;
            line.prev[n].z = line.prev[n].z.max(1.0);
        }
        // The reel winds on its own in strokes while the drag and the needle allow.
        if !f.wind_active {
            f.wind_active = true;
            f.wind_clock = 0.0;
        }
        let before = f.wind_clock / 0.55;
        f.wind_clock = (f.wind_clock + H).min(0.55);
        if line.tension < drag * 0.9 && f.balance.x.abs() < 0.6 {
            line.wind(0.38 * (smooth(0.0, 1.0, f.wind_clock / 0.55) - smooth(0.0, 1.0, before)));
        }
        let wind = if f.wind_active { 0.04 * (std::f32::consts::PI * f.wind_clock / 0.55).sin() } else { 0.0 };
        if f.wind_clock >= 0.55 {
            f.wind_active = false;
        }
        let hook = if self.hook_clock < 0.5 {
            0.06 * (std::f32::consts::PI * self.hook_clock / 0.5).sin().powi(2)
        } else {
            0.0
        };
        hook + wind
    }

    fn step_fish_after(&mut self, tip: V3) {
        let setup = self.setup;
        let spot = self.spot;
        let line = self.line.as_mut().unwrap();
        let f = self.fish.as_mut().unwrap();
        if let Some(loss) = f.loss {
            self.detach(loss);
            return;
        }
        let p = line.end();
        let d = p.sub(tip);
        let distance = d.len();
        if distance > 0.001 {
            self.rod.fight_dir = Some(d.scale(1.0 / distance));
        }
        let tension = line.tension;
        let speed = p.sub(line.end_prev()).len() / H;
        if tension < 0.12 && line.paid - distance > 0.15 {
            f.slack_risk += H * if f.action == Act::Shake { 1.7 } else { 0.5 };
        } else {
            f.slack_risk = (f.slack_risk - H * 0.5).max(0.0);
        }
        f.hook_damage += (tension - f.hook_limit).max(0.0) / f.hook_limit.max(1.0) * H * 0.65;
        // The line rubbing on cover.
        f.cover_clock += H;
        if f.cover_clock >= 0.05 {
            let elapsed = f.cover_clock;
            f.cover_clock = 0.0;
            let mut contact = false;
            'cover: for &(cx, cz, r) in spot.cover() {
                let top = -spot.depth(cx, cz) + 1.0;
                for w in line.p.windows(2) {
                    let (a, b) = (w[0], w[1]);
                    if a.y.min(b.y) >= top {
                        continue;
                    }
                    let (x, z) = (b.x - a.x, b.z - a.z);
                    let u = (((cx - a.x) * x + (cz - a.z) * z) / (x * x + z * z).max(1e-5)).clamp(0.0, 1.0);
                    let (dx, dz) = (a.x + u * x - cx, a.z + u * z - cz);
                    if dx * dx + dz * dz < r * r && a.y + u * (b.y - a.y) < top {
                        contact = true;
                        break 'cover;
                    }
                }
            }
            if contact {
                f.line_health -= elapsed * (0.05 + 0.025 * speed) * tension / setup.drag / setup.abrasion;
            }
        }
        let strength = setup.strength * f.line_health.max(0.2);
        f.break_stress =
            (f.break_stress + H * if tension > strength { (tension - strength) / strength } else { -0.5 }).max(0.0);
        let loss = if f.break_stress > 0.08 {
            Some(Loss::LineBreak)
        } else if f.line_health <= 0.05 {
            Some(Loss::Abrasion)
        } else if f.hook_damage > 1.0 {
            Some(Loss::HookTear)
        } else if f.slack_risk > 1.1 + f.quality * 1.8 {
            Some(Loss::Slack)
        } else {
            None
        };
        if let Some(loss) = loss {
            self.detach(loss);
            return;
        }
        let rail = (p.x - rod::RAIL.0).hypot(p.z - rod::RAIL.1);
        let (sx, sy) = Camera::standard().at(p);
        if rail < 0.65 && p.y > -0.18 && sy >= 214.0 && (196.0..258.0).contains(&sx) {
            self.state = State::Lifting;
            self.lift_clock = 0.0;
            self.lift_y = p.y;
        }
    }

    fn detach(&mut self, loss: Loss) {
        self.fish = None;
        self.encounter = None;
        self.rod.fight_dir = None;
        self.rod.rail_blend = 0.0;
        self.last_loss = Some(loss);
        self.events.push(Event::Lost(loss));
        self.state = State::Waiting;
        self.encounter_clock = 0.0;
        self.next_encounter = Some(9.0);
        let lure = self.rig.lure;
        if let Some(line) = &mut self.line {
            if self.rig.float() {
                let p = line.end();
                let float = V3::new(p.x, 0.0, p.z);
                line.set_end(float, float);
                line.paid = (line.paid - lure.leader_m).max(0.65);
                line.set_single_span(line.paid);
            }
            line.unhook(lure.grams, lure.water(), lure.surface());
        }
        if matches!(loss, Loss::LineBreak | Loss::Abrasion) {
            self.state = State::Lost;
            self.line = None;
            self.loss_clock = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cast::Throw;

    fn session(spot: Spot, seed: u64) -> Sim {
        let mut s = Sim::new(spot, Rig::starter(), seed);
        s.hour = 6.5;
        s
    }

    fn cast(s: &mut Sim, power: f32) {
        s.throw(Throw { power, aim: 0.0, stick: true });
        for _ in 0..1200 {
            s.update(1.0 / 60.0);
            if s.state == State::Waiting {
                return;
            }
        }
        panic!("the cast never landed: {:?}", s.state);
    }

    #[test]
    fn a_cast_lands_in_front_and_a_stronger_one_further() {
        let mut weak = session(Spot::Sea, 1);
        cast(&mut weak, 0.15);
        let mut strong = session(Spot::Sea, 1);
        cast(&mut strong, 1.0);
        assert!(weak.range > 2.0 && strong.range > weak.range * 1.5, "{} {}", weak.range, strong.range);
        assert!(strong.line.as_ref().unwrap().impact.unwrap().z > 1.3);
    }

    #[test]
    fn holding_the_reel_brings_the_rig_home() {
        let mut s = session(Spot::Wetland, 2);
        cast(&mut s, 0.6);
        s.reel_hold = 1.0;
        for _ in 0..60 * 60 {
            s.update(1.0 / 60.0);
            if s.state != State::Waiting && s.state != State::Fight {
                break;
            }
            if s.state == State::Fight {
                return; // A fish took it on the way: also fine.
            }
        }
        assert!(matches!(s.state, State::Retrieved | State::Landed), "{:?}", s.state);
    }

    #[test]
    fn fish_bite_at_every_spot_and_tapping_lands_one() {
        for (spot, seed) in [(Spot::Sea, 5), (Spot::Wetland, 7), (Spot::Stream, 11)] {
            let mut landed = false;
            for attempt in 0..12u64 {
                let mut s = session(spot, seed * 100 + attempt);
                cast(&mut s, 0.7);
                for _ in 0..60 * 90 {
                    s.update(1.0 / 60.0);
                    if let Some(f) = &s.fish {
                        // Tap against the needle, like a player.
                        if f.balance.x.abs() > GREEN {
                            let right = f.balance.x < 0.0;
                            s.tap(right);
                        }
                    }
                    if s.state == State::Landed {
                        landed = true;
                        break;
                    }
                    if s.state == State::Retrieved {
                        break;
                    }
                }
                if landed {
                    break;
                }
            }
            assert!(landed, "nothing landed at {spot:?}");
        }
    }

    #[test]
    fn an_unopposed_needle_loses_the_fish() {
        let mut b = Balance::default();
        let mut lost = false;
        for i in 0..600 {
            let (_, l) = b.step(H, i as f32 * H, 1.2, 1.0);
            lost |= l;
        }
        assert!(lost);
        // Tapping against it keeps it.
        let mut b = Balance::default();
        for i in 0..1200 {
            let now = i as f32 * H;
            if i % 15 == 0 && b.x > 0.0 {
                b.tap(false, now);
            }
            assert!(!b.step(H, now, 1.2, 1.0).1, "{i}");
        }
    }
}
