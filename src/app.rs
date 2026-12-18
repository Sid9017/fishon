//! Screens, buttons to actions, sounds and saving.
//!
//! R36S controls while fishing: pull the left stick back and flick it forward
//! to cast (its sideways lean aims), or hold A for the power gauge and let go;
//! rotate the right stick clockwise to reel in and counter-clockwise to pay
//! line out (both while waiting and during a fight); during a fight ←/→ (or
//! L1/R1) keep the needle in the green; B brings the rig home; X opens the
//! fish book, Y the tackle shop, Start pauses.

use crate::art;
use crate::cast::{Caster, Hands};
use crate::draw;
use crate::fish::{self, Period, Species};
use crate::gear::{self, Slot, SLOTS};
use crate::gfx::{self, ease_back, ease_out, fade, mix, rgb, shade, Align, UiBg};
use crate::input::{Button, Controls};
use crate::proj::Camera;
use crate::reel::Crank;
use crate::save::Save;
use crate::scene::{self, Spot, SPOTS};
use crate::sim::{Event, Haul, Rig, Sim, State};
use crate::sky;
use crate::sound::{Sfx, Sounds, Tune};
use crate::text::{self, tr};
use raylib_sys::Color;

const INK: Color = rgb(0x102532);
const CREAM: Color = rgb(0xf3dfad);
const GOLD: Color = rgb(0xf9b83c);
const DARKWOOD: Color = rgb(0x53391f);
const PANEL: Color = rgb(0x2a2319);
const GREEN: Color = rgb(0x88dc2d);
const RED: Color = rgb(0xe85137);
const MUTED: Color = rgb(0xa89878);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Title,
    Spots,
    Fishing,
    Book,
    Tackle,
}

/// The fish book's open page and its animation.
#[derive(Clone, Copy, Debug)]
pub struct Page {
    pub index: usize,
    /// Seconds since it opened (or, closing, a negative countdown).
    pub t: f32,
    pub closing: bool,
    /// Which tab: record, habits, notes.
    pub tab: usize,
    pub tab_pos: f32,
    pub tab_t: f32,
    /// Where it opened from, for the zoom.
    pub from: (f32, f32, f32, f32),
    /// The direction of the last flip to a neighbour (-1, 0, 1), for the slide.
    pub flip: f32,
    pub flip_t: f32,
}

pub struct Toast {
    pub text: String,
    pub t: f32,
    pub color: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HintCtx {
    Title,
    Spots,
    Cast,
    Wait,
    Fight,
    Card,
    Book,
    Page,
    Tackle,
}

impl HintCtx {
    fn bit(self) -> u16 {
        1 << (self as u16)
    }
    /// Active gameplay phases show a brief first-time prompt until the player acts.
    fn prompt_on_first(self) -> bool {
        matches!(self, HintCtx::Cast | HintCtx::Wait | HintCtx::Fight)
    }
    fn idle_delay(self) -> f32 {
        match self {
            HintCtx::Card => 2.2,
            _ => 3.6,
        }
    }
}

pub struct App {
    pub screen: Screen,
    /// Where B returns to from the book or the shop.
    back_to: Screen,
    pub save: Save,
    pub sim: Sim,
    pub caster: Caster,
    pub crank: Crank,
    pub time: f32,
    /// The hour of day at the spot.
    pub hour: f32,
    pub menu: usize,
    menu_pos: f32,
    pub paused: Option<usize>,
    pause_pos: f32,
    pub spot_sel: usize,
    spot_pos: f32,
    spot_target: f32,
    pub book_spot: Spot,
    book_tab_pos: f32,
    pub book_sel: usize,
    book_cursor: (f32, f32),
    pub book_scroll: f32,
    pub page: Option<Page>,
    pub shop_slot: usize,
    shop_tab_pos: f32,
    pub shop_sel: usize,
    shop_cursor: (f32, f32),
    pub shop_scroll: f32,
    /// When true, the tackle screen acts as the angler's Tackle Box (owned gear only, no buying).
    pub shop_owned_only: bool,
    pub toast: Option<Toast>,
    /// The catch card: (new species, new record, coins earned).
    pub card: Option<(bool, bool, u32)>,
    pub shake: f32,
    /// A was used for something else and must be let go before it charges a cast.
    a_block: bool,
    pub sounds: Option<Sounds>,
    pub autopilot: bool,
    auto_t: f32,
    seconds: f32,
    hint_ctx: HintCtx,
    hint_idle: f32,
    hint_shown: bool,
    hint_alpha: f32,
    hint_seen: u16,
}

/// Exponentially eases `cur` toward `target` and snaps once close enough.
fn approach(cur: f32, target: f32, dt: f32, rate: f32) -> f32 {
    let diff = target - cur;
    if diff.abs() < 0.002 {
        target
    } else {
        cur + diff * (1.0 - (-dt * rate).exp())
    }
}

fn rig_from(save: &Save) -> Rig {
    let starter = Rig::starter();
    let rod = save.equipped("rod").and_then(gear::rod).unwrap_or(starter.rod);
    let reel = save.equipped("reel").and_then(gear::reel).filter(|r| gear::reel_fits(rod, r));
    let lure = save.equipped("lure").and_then(gear::lure).filter(|l| gear::lure_fits(rod, l));
    let line = save.equipped("line").and_then(gear::line).unwrap_or(starter.line);
    let reel = reel
        .or_else(|| gear::REELS.iter().find(|r| save.owns(r.id) && gear::reel_fits(rod, r)))
        .unwrap_or(starter.reel);
    let lure = lure
        .or_else(|| gear::LURES.iter().find(|l| save.owns(l.id) && gear::lure_fits(rod, l)))
        .unwrap_or(starter.lure);
    if !gear::reel_fits(rod, reel) || !gear::lure_fits(rod, lure) {
        return starter;
    }
    Rig { rod, reel, line, lure }
}

impl App {
    pub fn new(mut save: Save, sounds: Option<Sounds>) -> App {
        let english = match save.lang.as_str() {
            "en" => true,
            "zh" => false,
            _ => std::env::var("GIZLET_LANG").is_ok_and(|l| l.starts_with("en")),
        };
        text::set_english(english);
        for id in gear::STARTER {
            if !save.owns(id) {
                save.owned.push(id.to_string());
            }
        }
        for (slot, id) in SLOTS.iter().zip(gear::STARTER) {
            if save.equipped(slot.key()).is_none() {
                save.equipped.insert(slot.key().to_string(), id.to_string());
            }
        }
        if std::env::var("FISHON_RICH").is_ok_and(|v| v == "1") {
            save.coins = save.coins.max(99_999);
        }
        let spot = Spot::from_index(save.spot);
        let seed =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_millis() as u64);
        let sim = Sim::new(spot, rig_from(&save), seed);
        App {
            screen: Screen::Title,
            back_to: Screen::Title,
            save,
            sim,
            caster: Caster::new(),
            crank: Crank::new(),
            time: 0.0,
            hour: 6.0,
            menu: 0,
            menu_pos: 0.0,
            paused: None,
            pause_pos: 0.0,
            spot_sel: spot.index() as usize,
            spot_pos: spot.index() as f32,
            spot_target: spot.index() as f32,
            book_spot: spot,
            book_tab_pos: spot.index() as f32,
            book_sel: 0,
            book_cursor: (0.0, 0.0),
            book_scroll: 0.0,
            page: None,
            shop_slot: 0,
            shop_tab_pos: 0.0,
            shop_sel: 0,
            shop_cursor: (0.0, 0.0),
            shop_scroll: 0.0,
            shop_owned_only: false,
            toast: None,
            card: None,
            shake: 0.0,
            a_block: false,
            sounds,
            autopilot: false,
            auto_t: 0.0,
            seconds: 0.0,
            hint_ctx: HintCtx::Title,
            hint_idle: 0.0,
            hint_shown: false,
            hint_alpha: 0.0,
            hint_seen: 0,
        }
    }

    fn sfx(&self, s: Sfx) {
        if let Some(sounds) = &self.sounds {
            sounds.play(s);
        }
    }

    fn toast(&mut self, text: impl Into<String>, color: Color) {
        self.toast = Some(Toast { text: text.into(), t: 0.0, color });
    }

    pub fn light(&self) -> sky::Light {
        let (cloud, wind) = sky::weather(self.seconds, self.save.day);
        sky::light(self.hour, cloud, sky::wind_level(wind))
    }

    pub fn go(&mut self, screen: Screen) {
        if matches!(screen, Screen::Book | Screen::Tackle) && !matches!(self.screen, Screen::Book | Screen::Tackle) {
            self.back_to = self.screen;
        }
        if screen == Screen::Book {
            self.page = None;
            self.book_tab_pos = self.book_spot.index() as f32;
            self.book_cursor = ((self.book_sel % Self::COLS) as f32, (self.book_sel / Self::COLS) as f32);
        }
        if screen == Screen::Tackle {
            let n = self.shop_ids().len();
            if self.shop_sel >= n {
                self.shop_sel = 0;
                self.shop_scroll = 0.0;
            }
            self.shop_tab_pos = self.shop_slot as f32;
            self.shop_cursor = ((self.shop_sel % 3) as f32, (self.shop_sel / 3) as f32);
        }
        if screen == Screen::Spots {
            self.spot_pos = self.spot_sel as f32;
            self.spot_target = self.spot_sel as f32;
        }
        self.screen = screen;
        self.menu = 0;
        self.menu_pos = 0.0;
        self.caster.reset();
        self.crank.reset();
    }

    fn set_lang(&mut self, english: bool) {
        text::set_english(english);
        self.save.lang = if english { "en" } else { "zh" }.to_string();
        self.save.store();
    }

    pub fn start_fishing(&mut self, spot: Spot) {
        self.save.spot = spot.index();
        self.save.day += 1;
        self.save.store();
        self.sim = Sim::new(spot, rig_from(&self.save), self.save.day as u64 * 7919 + spot.index() as u64);
        self.hour = 5.75;
        self.seconds = 0.0;
        self.card = None;
        self.paused = None;
        self.go(Screen::Fishing);
    }

    fn current_hint_ctx(&self) -> HintCtx {
        match self.screen {
            Screen::Title => HintCtx::Title,
            Screen::Spots => HintCtx::Spots,
            Screen::Book => {
                if self.page.is_some() {
                    HintCtx::Page
                } else {
                    HintCtx::Book
                }
            }
            Screen::Tackle => HintCtx::Tackle,
            Screen::Fishing => match self.sim.state {
                State::Waiting => HintCtx::Wait,
                State::Fight => HintCtx::Fight,
                State::Landed => HintCtx::Card,
                _ => HintCtx::Cast,
            },
        }
    }

    fn update_hint(&mut self, dt: f32, c: &Controls) {
        let ctx = self.current_hint_ctx();
        let active = c.any_activity();
        if ctx != self.hint_ctx {
            self.hint_ctx = ctx;
            self.hint_idle = 0.0;
            // Only prompt immediately on first entry into active gameplay actions; menus stay clean.
            self.hint_shown = !self.autopilot && ctx.prompt_on_first() && (self.hint_seen & ctx.bit()) == 0;
        }
        if active {
            self.hint_shown = false;
            self.hint_idle = 0.0;
            self.hint_seen |= ctx.bit();
        } else if self.paused.is_none() && !self.autopilot {
            self.hint_idle += dt;
            if self.hint_idle >= ctx.idle_delay() {
                self.hint_shown = true;
            }
        }
        let target = if self.hint_shown && self.paused.is_none() { 1.0 } else { 0.0 };
        let rate = if target > self.hint_alpha { 7.0 } else { 14.0 };
        self.hint_alpha = approach(self.hint_alpha, target, dt, rate);
    }

    pub fn update(&mut self, dt: f32, c: &mut Controls) {
        self.time += dt;
        self.shake = (self.shake - dt * 2.5).max(0.0);
        if let Some(t) = &mut self.toast {
            t.t += dt;
            if t.t > 2.4 {
                self.toast = None;
            }
        }
        c.stick_steers = self.screen != Screen::Fishing || self.paused.is_some();
        match self.screen {
            Screen::Title => self.title(dt, c),
            Screen::Spots => self.spots(dt, c),
            Screen::Fishing => self.fishing(dt, c),
            Screen::Book => self.book(dt, c),
            Screen::Tackle => self.tackle(dt, c),
        }
        self.update_hint(dt, c);
        if self.screen != Screen::Fishing && self.screen != Screen::Title {
            // The world keeps its clock while the book or shop is open.
            self.hour += dt / sky::HOUR_SECONDS * 0.25;
        }
        let tune = match (self.screen, self.sim.state) {
            (Screen::Fishing, State::Fight) if self.paused.is_none() => Some(Tune::Fight),
            _ => Some(Tune::Calm),
        };
        if let Some(s) = &mut self.sounds {
            s.music(tune, dt);
        }
    }

    // ---- Title and spots -------------------------------------------------------------

    fn title_items() -> [&'static str; 4] {
        [tr("出发", "Go Fishing"), tr("鱼类图鉴", "Fish Book"), tr("渔具店", "Tackle Shop"), tr("English", "中文")]
    }

    fn title(&mut self, dt: f32, c: &Controls) {
        self.hour = (5.5 + self.time * 0.08).rem_euclid(24.0);
        self.seconds += dt;
        let n = 4;
        if c.nav(Button::Down) {
            self.menu = (self.menu + 1) % n;
            self.sfx(Sfx::Click);
        }
        if c.nav(Button::Up) {
            self.menu = (self.menu + n - 1) % n;
            self.sfx(Sfx::Click);
        }
        self.menu_pos = approach(self.menu_pos, self.menu as f32, dt, 18.0);
        if c.pressed(Button::Select) {
            self.set_lang(!text::english());
        }
        if c.pressed(Button::A) || c.pressed(Button::Start) {
            self.sfx(Sfx::Confirm);
            match self.menu {
                0 => self.go(Screen::Spots),
                1 => self.go(Screen::Book),
                2 => {
                    self.shop_owned_only = false;
                    self.go(Screen::Tackle);
                }
                _ => self.set_lang(!text::english()),
            }
        }
    }

    fn spots(&mut self, dt: f32, c: &Controls) {
        if c.nav(Button::Right) || c.pressed(Button::R1) {
            self.spot_sel = (self.spot_sel + 1) % 3;
            self.spot_target += 1.0;
            self.sfx(Sfx::Click);
        }
        if c.nav(Button::Left) || c.pressed(Button::L1) {
            self.spot_sel = (self.spot_sel + 2) % 3;
            self.spot_target -= 1.0;
            self.sfx(Sfx::Click);
        }
        let diff = self.spot_target - self.spot_pos;
        if diff.abs() < 0.001 {
            self.spot_pos = self.spot_target;
        } else {
            self.spot_pos += diff * (1.0 - (-dt * 12.0).exp());
        }
        if c.pressed(Button::A) || c.pressed(Button::Start) {
            self.sfx(Sfx::Confirm);
            self.start_fishing(SPOTS[self.spot_sel]);
        } else if c.pressed(Button::B) {
            self.sfx(Sfx::Click);
            self.go(Screen::Title);
        }
    }

    // ---- Fishing -------------------------------------------------------------------------

    fn pause_items() -> [&'static str; 4] {
        [
            tr("继续钓鱼", "Resume"),
            tr("装备箱", "Tackle Box"),
            tr("鱼类图鉴", "Fish Book"),
            tr("回到标题", "Title Screen"),
        ]
    }

    fn fishing(&mut self, dt: f32, c: &Controls) {
        if let Some(sel) = self.paused {
            self.crank.reset();
            let n = 4;
            if c.nav(Button::Down) {
                self.paused = Some((sel + 1) % n);
                self.sfx(Sfx::Click);
            }
            if c.nav(Button::Up) {
                self.paused = Some((sel + n - 1) % n);
                self.sfx(Sfx::Click);
            }
            if let Some(cur) = self.paused {
                self.pause_pos = approach(self.pause_pos, cur as f32, dt, 18.0);
            }
            if c.pressed(Button::B) || c.pressed(Button::Start) {
                self.paused = None;
            } else if c.pressed(Button::A) {
                self.sfx(Sfx::Confirm);
                self.paused = None;
                match sel {
                    1 => {
                        self.shop_owned_only = true;
                        self.go(Screen::Tackle);
                    }
                    2 => self.go(Screen::Book),
                    3 => self.go(Screen::Title),
                    _ => {}
                }
            }
            return;
        }
        self.pause_pos = 0.0;
        self.hour += dt / sky::HOUR_SECONDS;
        self.seconds += dt;
        if c.pressed(Button::Start) {
            self.paused = Some(0);
            self.pause_pos = 0.0;
            self.sfx(Sfx::Click);
            return;
        }
        let state = self.sim.state;
        let fighting = matches!(state, State::Fight | State::Lifting);
        if !fighting && state != State::Landed {
            if c.pressed(Button::X) {
                self.sfx(Sfx::Page);
                self.go(Screen::Book);
                return;
            }
            if c.pressed(Button::Y) {
                self.sfx(Sfx::Page);
                self.shop_owned_only = true;
                self.go(Screen::Tackle);
                return;
            }
        }
        if self.autopilot {
            self.autoplay(dt);
        } else {
            self.play(dt, c);
        }
        self.sim.hour = self.hour;
        self.sim.wind = self.light().wind;
        self.sim.update(dt);
        let events: Vec<Event> = std::mem::take(&mut self.sim.events);
        for e in events {
            self.on_event(e);
        }
    }

    fn play(&mut self, dt: f32, c: &Controls) {
        let state = self.sim.state;
        if !c.down(Button::A) {
            self.a_block = false;
        }
        if self.sim.can_cast() {
            self.crank.reset();
            self.caster.tune(self.sim.rig.rod.power.stiffness(), self.sim.rig.lure.grams);
            let a_down = c.down(Button::A) && !self.a_block;
            let hands = Hands {
                stick: c.stick(0),
                a_down,
                left: c.down(Button::Left),
                right: c.down(Button::Right),
                up: c.down(Button::Up),
                down: c.down(Button::Down),
            };
            if let Some(t) = self.caster.update(hands, dt) {
                self.sim.throw(t);
                if !self.save.taught {
                    self.save.taught = true;
                    self.save.store();
                }
            } else {
                self.sim.set_load(self.caster.load(), self.caster.elastic(), self.caster.aim, self.caster.roll);
            }
            return;
        }
        self.caster.reset();
        match state {
            State::Waiting => {
                let turns = self.crank.update(c.stick(1));
                if turns != 0.0 {
                    self.sim.crank(turns);
                }
                if c.pressed(Button::B) {
                    self.crank.reset();
                    self.sfx(Sfx::Reel);
                    self.sim.reset();
                }
            }
            State::Fight => {
                let turns = self.crank.update(c.stick(1));
                if turns != 0.0 {
                    self.sim.crank(turns);
                }
                for (b, right) in
                    [(Button::Left, false), (Button::Right, true), (Button::L1, false), (Button::R1, true)]
                {
                    if c.pressed(b) {
                        self.sim.tap(right);
                        self.sfx(Sfx::Click);
                    }
                }
            }
            State::Landed => {
                self.crank.reset();
                if c.pressed(Button::X) {
                    if let Some(Haul::Fish { species, .. }) = &self.sim.haul {
                        self.open_book_at(species.id);
                        return;
                    }
                }
                if (c.pressed(Button::A) || c.pressed(Button::B)) && self.sim.dismiss() {
                    self.card = None;
                    self.a_block = true;
                    self.sfx(Sfx::Click);
                }
            }
            _ => self.crank.reset(),
        }
    }

    /// Plays by itself, for captures and the browser test.
    fn autoplay(&mut self, dt: f32) {
        self.auto_t += dt;
        match self.sim.state {
            State::Ready | State::Retrieved if self.auto_t > 1.0 => {
                self.auto_t = 0.0;
                self.sim.throw(crate::cast::Throw { power: 0.75, aim: 0.0, roll: 0.0, stick: true, sweet: false });
            }
            State::Fight => {
                if let Some(f) = &self.sim.fish {
                    if f.balance.x.abs() > crate::sim::GREEN && self.auto_t > 0.12 {
                        self.auto_t = 0.0;
                        let right = f.balance.x < 0.0;
                        self.sim.tap(right);
                    }
                }
            }
            State::Waiting => {
                if self.sim.elapsed > 25.0 {
                    self.sim.crank(dt * 1.5);
                }
            }
            State::Landed if self.auto_t > 3.0 => {
                self.auto_t = 0.0;
                self.sim.dismiss();
                self.card = None;
            }
            _ => {}
        }
    }

    fn on_event(&mut self, e: Event) {
        match e {
            Event::Cast => self.sfx(Sfx::Whoosh),
            Event::Splash(_) => self.sfx(Sfx::Splash),
            Event::Pop(_) => self.sfx(Sfx::Splash),
            Event::Nibble => self.sfx(Sfx::Nibble),
            Event::Bite => {
                self.sfx(Sfx::Bite);
                self.shake = 0.3;
            }
            Event::Hook => {
                self.sfx(Sfx::Bite);
                self.toast(tr("中鱼了！稳住指针", "Fish on! Keep the needle steady"), GOLD);
                self.shake = 0.5;
            }
            Event::Reel => {
                if let Some(s) = &self.sounds {
                    s.play_pitched(Sfx::Reel, 0.9 + (self.time * 7.0).sin().abs() * 0.3);
                }
            }
            Event::Drag => self.sfx(Sfx::Drag),
            Event::Lost(loss) => {
                self.sfx(Sfx::Snap);
                self.toast(loss.text(), RED);
                self.shake = 0.4;
            }
            Event::Landed(haul) => {
                let spot = self.sim.spot.index();
                let value = haul.value();
                let (new, best) = match &haul {
                    Haul::Fish { species, kg, cm } => self.save.record(species.id, *cm, *kg, spot),
                    Haul::Junk { junk } => self.save.record(junk.id, junk.cm, junk.kg, spot),
                };
                let bonus = if new && matches!(haul, Haul::Fish { .. }) { 20 } else { 0 };
                self.save.coins = self.save.coins.saturating_add(value + bonus).min(999_999_999);
                self.save.store();
                if self.save.failed {
                    self.toast(tr("存档失败", "Could not save"), RED);
                }
                self.card = Some((new, best, value + bonus));
                self.sfx(if new { Sfx::Fanfare } else { Sfx::Catch });
            }
        }
    }

    // ---- The fish book ------------------------------------------------------------------

    fn book_list(&self) -> Vec<&'static Species> {
        fish::at(self.book_spot).collect()
    }

    pub fn open_book_at(&mut self, id: &str) {
        let Some(s) = fish::by_id(id) else { return };
        self.go(Screen::Book);
        self.book_spot = s.spot;
        self.book_tab_pos = s.spot.index() as f32;
        let list = self.book_list();
        self.book_sel = list.iter().position(|x| x.id == id).unwrap_or(0);
        self.book_cursor = ((self.book_sel % Self::COLS) as f32, (self.book_sel / Self::COLS) as f32);
        let (x, y, w, h) = self.card_rect(self.book_sel);
        self.page = Some(Page {
            index: self.book_sel,
            t: 0.0,
            closing: false,
            tab: 0,
            tab_pos: 0.0,
            tab_t: 1.0,
            from: (x, y, w, h),
            flip: 0.0,
            flip_t: 1.0,
        });
    }

    const COLS: usize = 5;
    const CARD_W: f32 = 112.0;
    const CARD_H: f32 = 104.0;

    fn card_rect(&self, i: usize) -> (f32, f32, f32, f32) {
        let col = (i % Self::COLS) as f32;
        let row = (i / Self::COLS) as f32;
        (
            24.0 + col * (Self::CARD_W + 8.0),
            92.0 + row * (Self::CARD_H + 8.0) - self.book_scroll,
            Self::CARD_W,
            Self::CARD_H,
        )
    }

    fn book(&mut self, dt: f32, c: &Controls) {
        let n = self.book_list().len();
        if let Some(p) = &mut self.page {
            p.t += dt;
            p.tab_pos = approach(p.tab_pos, p.tab as f32, dt, 18.0);
            p.tab_t = (p.tab_t + dt * 5.0).min(1.0);
            p.flip_t = (p.flip_t + dt * 4.5).min(1.0);
            if p.closing {
                if p.t >= 0.25 {
                    self.page = None;
                }
                return;
            }
            if c.pressed(Button::B) {
                p.closing = true;
                p.t = 0.0;
                self.sfx(Sfx::Page);
                return;
            }
            let mut flip = 0i32;
            if c.nav(Button::Right) {
                flip = 1;
            }
            if c.nav(Button::Left) {
                flip = -1;
            }
            if flip != 0 {
                p.index = (p.index as i32 + flip).rem_euclid(n as i32) as usize;
                p.flip = flip as f32;
                p.flip_t = 0.0;
                self.book_sel = p.index;
                self.book_cursor = ((self.book_sel % Self::COLS) as f32, (self.book_sel / Self::COLS) as f32);
                if let Some(s) = &self.sounds {
                    s.play(Sfx::Page);
                }
            }
            let mut tab = None;
            if c.nav(Button::Down) || c.pressed(Button::R1) || c.pressed(Button::A) {
                tab = Some((p.tab + 1) % 3);
            }
            if c.nav(Button::Up) || c.pressed(Button::L1) {
                tab = Some((p.tab + 2) % 3);
            }
            if let Some(t) = tab {
                p.tab = t;
                p.tab_t = 0.0;
                if let Some(s) = &self.sounds {
                    s.play(Sfx::Click);
                }
            }
            return;
        }
        if c.pressed(Button::B) || c.pressed(Button::X) {
            self.sfx(Sfx::Page);
            self.screen = self.back_to;
            return;
        }
        for (b, d) in [(Button::L1, -1i32), (Button::R1, 1)] {
            if c.pressed(b) {
                let i = (self.book_spot.index() as i32 + d).rem_euclid(3);
                self.book_spot = Spot::from_index(i as u8);
                self.book_sel = 0;
                self.book_cursor = (0.0, 0.0);
                self.book_scroll = 0.0;
                self.sfx(Sfx::Page);
            }
        }
        let cols = Self::COLS;
        let mut sel = self.book_sel as i32;
        if c.nav(Button::Right) {
            sel += 1;
        }
        if c.nav(Button::Left) {
            sel -= 1;
        }
        if c.nav(Button::Down) {
            sel += cols as i32;
        }
        if c.nav(Button::Up) {
            sel -= cols as i32;
        }
        let sel = sel.clamp(0, n as i32 - 1) as usize;
        if sel != self.book_sel {
            self.book_sel = sel;
            self.sfx(Sfx::Click);
        }
        self.book_tab_pos = approach(self.book_tab_pos, self.book_spot.index() as f32, dt, 18.0);
        self.book_cursor.0 = approach(self.book_cursor.0, (self.book_sel % cols) as f32, dt, 18.0);
        self.book_cursor.1 = approach(self.book_cursor.1, (self.book_sel / cols) as f32, dt, 18.0);
        // Keep the selected row in view.
        let row = (self.book_sel / cols) as f32 * (Self::CARD_H + 8.0);
        let target =
            (row - (Self::CARD_H + 8.0)).clamp(0.0, (n.div_ceil(cols) as f32 * (Self::CARD_H + 8.0) - 328.0).max(0.0));
        self.book_scroll = approach(self.book_scroll, target, dt, 14.0);
        if c.pressed(Button::A) {
            self.sfx(Sfx::Page);
            let from = self.card_rect(self.book_sel);
            self.page = Some(Page {
                index: self.book_sel,
                t: 0.0,
                closing: false,
                tab: 0,
                tab_pos: 0.0,
                tab_t: 1.0,
                from,
                flip: 0.0,
                flip_t: 1.0,
            });
        }
    }

    // ---- The tackle shop ------------------------------------------------------------------

    fn shop_ids(&self) -> Vec<&'static str> {
        let slot = SLOTS[self.shop_slot];
        let mut ids = slot.ids();
        if self.shop_owned_only {
            ids.retain(|id| self.save.owns(id));
        } else {
            // Owned first in catalogue order, then the rest by price.
            ids.sort_by_key(|id| (!self.save.owns(id), if self.save.owns(id) { 0 } else { gear::price(id) }));
        }
        ids
    }

    fn rig_rod(&self) -> &'static gear::RodSpec {
        rig_from(&self.save).rod
    }

    fn tackle(&mut self, dt: f32, c: &Controls) {
        if c.pressed(Button::B) || c.pressed(Button::Y) {
            self.sfx(Sfx::Page);
            self.screen = self.back_to;
            if self.screen == Screen::Fishing {
                let rig = rig_from(&self.save);
                let same = std::ptr::eq(rig.rod, self.sim.rig.rod)
                    && std::ptr::eq(rig.reel, self.sim.rig.reel)
                    && std::ptr::eq(rig.line, self.sim.rig.line)
                    && std::ptr::eq(rig.lure, self.sim.rig.lure);
                if !same {
                    self.sim.set_rig(rig);
                }
            }
            return;
        }
        for (b, d) in [(Button::L1, 3usize), (Button::R1, 1)] {
            if c.pressed(b) {
                self.shop_slot = (self.shop_slot + d) % 4;
                self.shop_sel = 0;
                self.shop_cursor = (0.0, 0.0);
                self.shop_scroll = 0.0;
                self.sfx(Sfx::Page);
            }
        }
        let ids = self.shop_ids();
        let n = ids.len() as i32;
        let mut sel = self.shop_sel as i32;
        if c.nav(Button::Right) {
            sel += 1;
        }
        if c.nav(Button::Left) {
            sel -= 1;
        }
        if c.nav(Button::Down) {
            sel += 3;
        }
        if c.nav(Button::Up) {
            sel -= 3;
        }
        let sel = sel.clamp(0, n - 1) as usize;
        if sel != self.shop_sel {
            self.shop_sel = sel;
            self.sfx(Sfx::Click);
        }
        self.shop_tab_pos = approach(self.shop_tab_pos, self.shop_slot as f32, dt, 18.0);
        self.shop_cursor.0 = approach(self.shop_cursor.0, (self.shop_sel % 3) as f32, dt, 18.0);
        self.shop_cursor.1 = approach(self.shop_cursor.1, (self.shop_sel / 3) as f32, dt, 18.0);
        let row = (self.shop_sel / 3) as f32 * 116.0;
        let target_scroll = (row - 116.0).clamp(0.0, ((ids.len() as f32 / 3.0).ceil() * 116.0 - 348.0).max(0.0));
        self.shop_scroll = approach(self.shop_scroll, target_scroll, dt, 14.0);
        if c.pressed(Button::A) {
            let id = ids[self.shop_sel];
            let slot = SLOTS[self.shop_slot];
            let rod = self.rig_rod();
            if !self.save.owns(id) {
                let price = gear::price(id);
                if self.save.coins >= price {
                    self.save.coins -= price;
                    self.save.owned.push(id.to_string());
                    self.sfx(Sfx::Fanfare);
                    self.toast(format!("{} {}", tr("买下了", "Bought"), gear::name(id)), GOLD);
                    self.equip(slot, id);
                } else {
                    self.sfx(Sfx::Deny);
                    self.toast(tr("金币不够", "Not enough coins"), RED);
                }
            } else if slot != Slot::Rod && !gear::fits(rod, id) {
                self.sfx(Sfx::Deny);
                self.toast(tr("和现在的鱼竿不配套", "Doesn't fit this rod"), RED);
            } else {
                self.equip(slot, id);
                self.sfx(Sfx::Confirm);
            }
        }
    }

    fn equip(&mut self, slot: Slot, id: &str) {
        let rod_ok = |save: &Save| rig_from(save).rod.id;
        if slot == Slot::Rod {
            if let Some(r) = gear::rod(id) {
                self.save.equipped.insert("rod".into(), id.into());
                // Bring along an owned reel and lure that fit the new rod.
                if !self.save.equipped("reel").and_then(gear::reel).is_some_and(|x| gear::reel_fits(r, x)) {
                    if let Some(x) = gear::REELS.iter().find(|x| self.save.owns(x.id) && gear::reel_fits(r, x)) {
                        self.save.equipped.insert("reel".into(), x.id.into());
                    }
                }
                if !self.save.equipped("lure").and_then(gear::lure).is_some_and(|x| gear::lure_fits(r, x)) {
                    if let Some(x) = gear::LURES.iter().find(|x| self.save.owns(x.id) && gear::lure_fits(r, x)) {
                        self.save.equipped.insert("lure".into(), x.id.into());
                    }
                }
                if rod_ok(&self.save) != id {
                    self.toast(tr("还缺配套的渔轮或饵", "Needs a reel and lure that fit"), GOLD);
                }
            }
        } else if gear::fits(self.rig_rod(), id) {
            self.save.equipped.insert(slot.key().into(), id.into());
        }
        self.save.store();
    }

    // ---- Drawing ---------------------------------------------------------------------------

    pub fn draw(&self, c: &Controls) {
        let cam = Camera::standard();
        let l = self.light();
        match self.screen {
            Screen::Title => self.draw_title(&cam, &l, c),
            Screen::Spots => self.draw_spots(&l, c),
            Screen::Fishing => self.draw_fishing(&cam, &l, c),
            Screen::Book => self.draw_book(&l, c),
            Screen::Tackle => self.draw_tackle(&l, c),
        }
        if let Some(t) = &self.toast {
            let a = (t.t * 6.0).min(1.0).min((2.4 - t.t) * 4.0);
            let w = gfx::measure(&t.text, 2.0) + 32.0;
            // Keep toasts clear of top HUD/meters during fishing and clear of the bottom buy button in menus.
            let base_y = if self.screen == Screen::Fishing { 392.0 } else { 40.0 };
            let slide = (1.0 - ease_out(t.t * 4.0)) * 16.0;
            let y = if self.screen == Screen::Fishing { base_y + slide } else { base_y - slide };
            gfx::bevel(320.0 - w / 2.0, y, w, 36.0, fade(PANEL, a * 0.92), fade(t.color, a));
            gfx::text(&t.text, 320.0, y + 2.0, 2.0, fade(CREAM, a), Align::Center);
        }
    }

    fn hint(&self, items: &[(&str, &str)], c: &Controls) {
        let a = self.hint_alpha;
        if a <= 0.01 {
            return;
        }
        let (left, _, right, _) = gfx::edges();
        let dy = ((1.0 - a) * 16.0).round();
        let y0 = 448.0 + dy;
        gfx::rect(left, y0, right - left, 32.0, fade(rgb(0x0a1018), 0.72 * a));
        gfx::rect(left, y0, right - left, 1.0, fade(rgb(0x3a4a5a), 0.5 * a));
        let mut x = 16.0;
        for (key, what) in items {
            let key = match *key {
                "A" => c.label(Button::A),
                "B" => c.label(Button::B),
                k => k,
            };
            let tiny = key.chars().all(|ch| ch == ' ' || ch.is_ascii_alphanumeric());
            let kw = if tiny { gfx::tiny_width(key, 2.0) } else { gfx::measure(key, 2.0) } + 12.0;
            gfx::panel(x, y0 + 6.0, kw, 22.0, fade(CREAM, a));
            if tiny {
                gfx::tiny(key, x + 6.0, y0 + 10.0, 2.0, fade(INK, a), Align::Left);
            } else {
                gfx::text(key, x + 6.0, y0, 2.0, fade(INK, a), Align::Left);
            }
            x += kw + 6.0;
            x += gfx::text(what, x, y0, 2.0, fade(CREAM, a), Align::Left) + 18.0;
        }
    }

    fn draw_title(&self, cam: &Camera, l: &sky::Light, c: &Controls) {
        scene::draw_world(Spot::Sea, cam, l, self.time);
        // A fish leaping across the bay now and then.
        let cycle = self.time % 7.0;
        if cycle < 1.2 {
            let u = cycle / 1.2;
            let s = &fish::SPECIES[11];
            let x = 140.0 + u * 140.0;
            let y = 300.0 - (u * std::f32::consts::PI).sin() * 80.0;
            art::fish_heading(s, x, y, 1.4, (u - 0.5) * 1.6, self.time * 14.0, (self.time * 10.0).sin() * 2.5, None);
            if u > 0.85 || u < 0.15 {
                gfx::ring(if u < 0.5 { 140.0 } else { 280.0 }, 300.0, 12.0, 4.0, l.foam);
                gfx::ring(if u < 0.5 { 140.0 } else { 280.0 }, 300.0, 7.0, 2.0, rgb(0xf7ffff));
            }
        }
        scene::draw_foreground(Spot::Sea, l, self.time);
        let bob = (self.time * 1.6).sin() * 4.0;
        art::title_logo(320.0, 52.0 + bob.round(), self.time);
        let items = Self::title_items();
        let (bx, by, bw) = (220.0, 240.0, 200.0);
        gfx::bevel(bx, by, bw, 16.0 + items.len() as f32 * 36.0, fade(PANEL, 0.88), DARKWOOD);
        let sel_y = (by + 8.0 + self.menu_pos * 36.0).round();
        gfx::glow_pill(320.0, sel_y + 17.0, 86.0, 17.0, GOLD, self.time);
        let off = ((self.time * 6.0).sin() > 0.0) as i32 as f32 * 2.0;
        gfx::tri(
            (bx + 18.0 + off, sel_y + 9.0),
            (bx + 18.0 + off, sel_y + 25.0),
            (bx + 27.0 + off, sel_y + 17.0),
            INK,
        );
        gfx::tri(
            (bx + 16.0 + off, sel_y + 8.0),
            (bx + 16.0 + off, sel_y + 24.0),
            (bx + 25.0 + off, sel_y + 16.0),
            GOLD,
        );
        for (i, it) in items.iter().enumerate() {
            let y = by + 8.0 + i as f32 * 36.0;
            if i == self.menu {
                gfx::text_outline(it, 320.0, y, 2.0, rgb(0xfff4c8), INK, Align::Center);
            } else {
                gfx::text(it, 320.0, y, 2.0, fade(CREAM, 0.85), Align::Center);
            }
        }
        self.hint(&[("A", tr("确定", "Choose")), ("O", tr("切换语言", "Language"))], c);
    }

    fn draw_spots(&self, _l: &sky::Light, c: &Controls) {
        let (left, _, right, bottom) = gfx::edges();
        let view_w = right - left;
        let white = rgb(0xFFFFFF);

        // Fullscreen pixelated landscape backdrop with smooth horizontal slide transitions.
        let base = self.spot_pos.floor();
        let frac = self.spot_pos - base;
        let cur = (base as i32).rem_euclid(3) as usize;
        let next = (cur + 1) % 3;
        if frac < 0.001 {
            gfx::spot_backdrop(cur, 0.0, self.time, white);
            draw_spot_water_fx(cur, 0.0, self.time);
        } else {
            let split = (right - frac * view_w).round();
            if split > left {
                gfx::clip(left, 0.0, split - left, bottom);
                gfx::spot_backdrop(cur, -frac * view_w, self.time, white);
                draw_spot_water_fx(cur, -frac * view_w, self.time);
                gfx::unclip();
            }
            if split < right {
                gfx::clip(split, 0.0, right - split, bottom);
                gfx::spot_backdrop(next, (1.0 - frac) * view_w, self.time, white);
                draw_spot_water_fx(next, (1.0 - frac) * view_w, self.time);
                gfx::unclip();
            }
        }

        // Smooth stepped top & bottom scrims (no boxes, no hard bands) so overlaid text stays crisp.
        let dark = rgb(0x060c14);
        for i in 0..10 {
            let t = i as f32 / 10.0;
            let a = (1.0 - t).powi(2) * 0.46;
            gfx::rect(left, i as f32 * 6.0, view_w, 6.0, fade(dark, a));
        }
        for i in 0..28 {
            let t = i as f32 / 27.0;
            let a = t * t * 0.72;
            gfx::rect(left, 256.0 + i as f32 * 8.0, view_w, 8.0, fade(dark, a));
        }

        // Smooth left & right dark vignettes signalling horizontal selection, with pulsing translucent L1 / R1 cues.
        for i in 0..16 {
            let t = i as f32 / 15.0;
            let a = (1.0 - t).powi(2) * 0.56;
            let off = i as f32 * 6.0;
            gfx::rect(left + off, 0.0, 6.0, bottom, fade(dark, a));
            gfx::rect(right - off - 6.0, 0.0, 6.0, bottom, fade(dark, a));
        }

        let pulse = 0.42 + 0.46 * (self.time * 2.8).sin().abs();
        let nudge = ((self.time * 2.8).sin() * 3.0).round();
        let ay = 220.0;
        for (dir, label, edge_x) in [(-1.0f32, "L1", left + 18.0), (1.0f32, "R1", right - 18.0)] {
            let bw = 38.0;
            let bh = 26.0;
            let bx = if dir < 0.0 { edge_x + 18.0 } else { edge_x - 18.0 - bw };
            let by = ay - bh / 2.0;
            // Semi-transparent pulsing L1 / R1 keycap pill inside the edge vignette.
            gfx::panel(bx, by, bw, bh, fade(rgb(0x0b1624), pulse * 0.68));
            gfx::frame(bx + 1.0, by + 1.0, bw - 2.0, bh - 2.0, 1.0, fade(CREAM, pulse * 0.72));
            gfx::tiny(label, bx + bw / 2.0 + 1.0, by + 7.0, 2.0, fade(INK, pulse * 0.8), Align::Center);
            gfx::tiny(label, bx + bw / 2.0, by + 6.0, 2.0, fade(CREAM, pulse), Align::Center);
            // Pulsing chevron arrow pointing outward.
            let ax = if dir < 0.0 { edge_x + 4.0 - nudge } else { edge_x - 4.0 + nudge };
            gfx::tri(
                (ax + dir * 10.0, ay),
                (ax - dir * 2.0, ay - 11.0),
                (ax - dir * 2.0, ay + 11.0),
                fade(INK, pulse * 0.75),
            );
            gfx::tri(
                (ax + dir * 7.0, ay),
                (ax - dir * 1.0, ay - 8.0),
                (ax - dir * 1.0, ay + 8.0),
                fade(GOLD, pulse),
            );
        }

        // Top heading overlaid directly on the sky (no box).
        gfx::text_outline(tr("选择钓点", "Choose a Spot"), 320.0, 14.0, 2.0, CREAM, INK, Align::Center);

        // Selected spot title, collection count, blurb and 3-dot indicator directly over the scene.
        let spot = SPOTS[self.spot_sel];
        let caught = fish::at(spot).filter(|s| self.save.fish.get(s.id).is_some_and(|r| r.count > 0)).count();
        let total = fish::at(spot).count();
        let name = spot.name();
        for (dx, dy) in [(-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0), (4.0, 4.0)] {
            gfx::text(name, 320.0 + dx, 274.0 + dy, 4.0, INK, Align::Center);
        }
        gfx::text(name, 320.0, 274.0, 4.0, GOLD, Align::Center);

        let count_s = format!("{caught}/{total}");
        gfx::tiny(&count_s, 322.0, 336.0, 2.0, INK, Align::Center);
        gfx::tiny(&count_s, 320.0, 334.0, 2.0, CREAM, Align::Center);

        let blurb_lines = gfx::wrap(spot.blurb(), view_w - 32.0, 2.0);
        let blurb_y = if blurb_lines.len() == 1 { 369.0 } else { 356.0 };
        for (idx, line) in blurb_lines.iter().take(2).enumerate() {
            let ly = blurb_y + idx as f32 * 26.0;
            gfx::text_outline(line, 320.0, ly, 2.0, rgb(0xf6ecd0), INK, Align::Center);
        }

        for i in 0..3 {
            let px = 320.0 + (i as f32 - 1.0) * 26.0;
            let py = 424.0;
            if i == self.spot_sel {
                gfx::rect(px - 6.0, py - 6.0, 14.0, 14.0, INK);
                gfx::rect(px - 4.0, py - 4.0, 10.0, 10.0, GOLD);
            } else {
                gfx::rect(px - 4.0, py - 4.0, 10.0, 10.0, INK);
                gfx::rect(px - 2.0, py - 2.0, 6.0, 6.0, MUTED);
            }
        }

        self.hint(&[("←→", tr("选择", "Choose")), ("L1 R1", tr("切换", "Switch")), ("A", tr("出发", "Go")), ("B", tr("返回", "Back"))], c);
    }

    fn draw_fishing(&self, cam: &Camera, l: &sky::Light, c: &Controls) {
        let spot = self.sim.spot;
        scene::draw_world(spot, cam, l, self.time);
        if self.sim.released() {
            draw::tackle(&self.sim, cam, l, self.time);
            draw::line(&self.sim, cam, l);
            scene::draw_foreground(spot, l, self.time);
            draw::rod(&self.sim, cam, l);
        } else {
            // Before release the lure hangs right off the rod tip in front of the angler,
            // so draw it after the foreground to prevent clipping behind the bow or reeds.
            scene::draw_foreground(spot, l, self.time);
            draw::rod(&self.sim, cam, l);
            draw::line(&self.sim, cam, l);
            draw::tackle(&self.sim, cam, l, self.time);
        }
        // The top bar: spot, clock and weather on the left, coins on the right (no boxes).
        let name = spot.name();
        gfx::text_shadow(name, 16.0, 10.0, 2.0, CREAM, INK, Align::Left);
        let clock_x = 16.0 + gfx::measure(name, 2.0) + 16.0;
        let clock = sky::clock(self.hour);
        gfx::tiny(&clock, clock_x + 2.0, 22.0, 2.0, INK, Align::Left);
        gfx::tiny(&clock, clock_x, 20.0, 2.0, CREAM, Align::Left);
        let weather_x = clock_x + gfx::tiny_width(&clock, 2.0) + 12.0;
        weather_icon(l, weather_x, 12.0, self.time);
        coins(self.save.coins, 628.0, 10.0);
        let state = self.sim.state;
        if state == State::Fight {
            draw::balance(&self.sim, (self.time * 8.0) as i32 % 2 == 0);
            draw::meters(&self.sim, 496.0, 56.0);
        }
        if matches!(state, State::Aiming | State::Ready | State::Retrieved) {
            self.draw_aim(cam, l);
        }
        if state == State::Waiting && self.sim.elapsed < 2.5 && self.sim.range > 0.0 {
            let a = (2.5 - self.sim.elapsed).min(1.0);
            gfx::text_outline(
                &format!("{:.1} m", self.sim.range),
                320.0,
                184.0 - self.sim.elapsed * 12.0,
                2.0,
                fade(CREAM, a),
                fade(INK, a),
                Align::Center,
            );
        }
        if state == State::Waiting {
            if let Some(line) = &self.sim.line {
                let depth = (-line.end().y).max(0.0);
                gfx::tiny(&format!("{:.1}m", line.paid), 634.0, 46.0, 2.0, INK, Align::Right);
                gfx::tiny(&format!("{:.1}m", line.paid), 632.0, 44.0, 2.0, CREAM, Align::Right);
                if depth > 0.05 {
                    gfx::tiny(&format!("-{depth:.1}m"), 634.0, 64.0, 2.0, INK, Align::Right);
                    gfx::tiny(&format!("-{depth:.1}m"), 632.0, 62.0, 2.0, rgb(0x91dfec), Align::Right);
                }
            }
        }
        if !self.save.taught && state == State::Ready && self.hint_shown {
            self.draw_tutorial();
        }
        match state {
            State::Ready | State::Retrieved | State::Aiming => self.hint(
                &[
                    ("←↑→", tr("抛竿角", "Angle")),
                    ("A", tr("发力抛", "Snap")),
                    ("X", tr("图鉴", "Book")),
                    ("Y", tr("装备箱", "Box")),
                ],
                c,
            ),
            State::Waiting => {
                self.hint(&[("R", tr("旋转收/出线", "Spin: reel / pay out")), ("B", tr("收回", "Bring in"))], c)
            }
            State::Fight => self.hint(
                &[
                    ("←→", tr("稳住指针", "Steady")),
                    ("L1 R1", tr("也可以", "also")),
                    ("R", tr("旋转收/出线", "Reel / pay out")),
                ],
                c,
            ),
            _ => {}
        }
        if state == State::Landed {
            self.draw_card(l, c);
        }
        if let Some(sel) = self.paused {
            self.draw_pause(sel);
        }
    }

    fn draw_aim(&self, cam: &Camera, l: &sky::Light) {
        // Where the cast will head: a dotted line on the water.
        let aim = self.caster.aim;
        let load = self.caster.load();
        let elastic = self.caster.elastic();
        let reach = 4.0 + (load.max(elastic)) * 10.0;
        for k in 0..8 {
            let d = 3.0 + k as f32 * reach / 8.0;
            let p = crate::rope::V3::new(crate::rod::BUTT.0 + aim.sin() * d, 0.0, crate::rod::BUTT.1 + aim.cos() * d);
            if let Some((x, y, _)) = cam.project(p) {
                let on = ((self.time * 4.0 - k as f32 * 0.5).sin() > 0.0) as i32 as f32;
                gfx::rect(x - 2.0, y, 4.0 + on * 2.0, 2.0, fade(l.foam, 0.55 + load * 0.45));
            }
        }
        // Subtle floating cast-angle indicator (Backhand / Overhead / Sidearm), no bulky box.
        let (ax, ay) = (38.0, 426.0);
        let arc_r = 16.0;
        for i in 0..10 {
            let a0 = (-145.0 + i as f32 * 11.0).to_radians();
            let a1 = (-145.0 + (i + 1) as f32 * 11.0).to_radians();
            gfx::stroke(
                ax + a0.cos() * arc_r,
                ay + a0.sin() * arc_r,
                ax + a1.cos() * arc_r,
                ay + a1.sin() * arc_r,
                2.0,
                fade(CREAM, 0.45),
            );
        }
        let ang = (-90.0 + self.caster.roll * 52.0).to_radians();
        gfx::stroke(ax, ay, ax + ang.cos() * (arc_r + 3.0), ay + ang.sin() * (arc_r + 3.0), 4.0, INK);
        gfx::stroke(ax, ay, ax + ang.cos() * (arc_r + 2.0), ay + ang.sin() * (arc_r + 2.0), 2.0, GOLD);
        gfx::circle(ax, ay, 3.0, INK);
        gfx::circle(ax, ay, 2.0, CREAM);
        gfx::text_outline(self.caster.style().name(), ax + 24.0, ay - 22.0, 2.0, CREAM, INK, Align::Left);

        // Elastic snap gauge: surges up into the golden sweet-spot band, then drains if over-held.
        let gauge_state = self.caster.gauge().or_else(|| (load > 0.1).then_some((elastic, elastic < load * 0.85)));
        if let Some((g, overheld)) = gauge_state {
            let (x, y, h) = (584.0, 176.0, 152.0);
            let sweet = self.caster.in_sweet_spot();
            let border = if sweet { GOLD } else { DARKWOOD };
            gfx::bevel(x - 6.0, y - 6.0, 28.0, h + 12.0, INK, border);
            // Golden sweet-spot target window at the top of the elastic load bar.
            let sweet_h = (h * 0.16).round();
            gfx::rect(x - 2.0, y, 20.0, sweet_h, fade(GOLD, if sweet { 0.55 } else { 0.25 }));
            gfx::rect(x - 4.0, y + sweet_h, 24.0, 2.0, GOLD);
            let fill = (g * h).round();
            let c = if sweet {
                GOLD
            } else if overheld {
                rgb(0x8a929a)
            } else {
                mix(rgb(0x5ab0e8), GREEN, g)
            };
            gfx::rect(x, y + h - fill, 16.0, fill, c);
            if fill >= 3.0 {
                gfx::rect(x, y + h - fill, 16.0, 3.0, shade(c, 1.4));
                gfx::rect(x, y + h - fill, 3.0, fill, shade(c, 1.2));
            }
            if sweet {
                gfx::text_outline(tr("发力!", "SNAP!"), x + 8.0, y - 34.0, 2.0, GOLD, INK, Align::Center);
            } else if overheld {
                gfx::text_outline(tr("卸力", "WEAK"), x + 8.0, y - 34.0, 2.0, MUTED, INK, Align::Center);
            }
            gfx::tiny("FLEX", x + 8.0, y + h + 12.0, 2.0, CREAM, Align::Center);
        }
    }

    fn draw_tutorial(&self) {
        let (x, y) = (320.0, 300.0);
        gfx::bevel(x - 160.0, y - 52.0, 320.0, 104.0, fade(PANEL, 0.9), GOLD);
        // The stick moving back and flicking forward.
        let u = (self.time * 0.8).fract();
        let k = if u < 0.5 {
            ease_out(u * 2.0) * 16.0
        } else if u < 0.62 {
            16.0 - ease_out((u - 0.5) / 0.12) * 32.0
        } else {
            -16.0 * (1.0 - (u - 0.62) / 0.38)
        };
        gfx::circle(x - 112.0, y, 20.0, INK);
        gfx::circle(x - 112.0, y, 18.0, rgb(0x3a4048));
        gfx::circle(x - 112.0, y + k, 10.0, CREAM);
        gfx::circle(x - 114.0, y + k - 2.0, 4.0, rgb(0xFFFFFF));
        gfx::text(tr("摇杆往后拉", "Pull the stick back,"), x - 80.0, y - 42.0, 2.0, CREAM, Align::Left);
        gfx::text(tr("再快速往前推", "flick it forward:"), x - 80.0, y - 12.0, 2.0, CREAM, Align::Left);
        gfx::text(tr("越快抛得越远", "faster flies further"), x - 80.0, y + 18.0, 2.0, GOLD, Align::Left);
    }

    fn draw_card(&self, _l: &sky::Light, c: &Controls) {
        let Some(haul) = &self.sim.haul else { return };
        let t = self.sim.landing_clock;
        let rise = ease_back(t * 2.2);
        let (w, h) = (464.0, 328.0);
        let x = 320.0 - w / 2.0;
        let y = 60.0 + (1.0 - rise) * 400.0;
        gfx::bevel(x - 4.0, y - 4.0, w + 8.0, h + 8.0, DARKWOOD, INK);
        gfx::bevel(x + 4.0, y + 4.0, w - 8.0, h - 8.0, rgb(0xe9d2a0), rgb(0xa47c4c));
        let (wx, wy, ww, wh) = (x + 16.0, y + 48.0, w - 32.0, 140.0);
        gfx::ui_bg(UiBg::DeepSea, wx, wy, ww, wh, rgb(0xFFFFFF));
        // Subtle sunlit water shafts inside the catch window.
        for r in 0..3 {
            let rx = wx + 54.0 + r as f32 * 130.0 + (self.time * 3.0 + r as f32).sin() * 6.0;
            gfx::quad(
                [(rx, wy), (rx + 18.0, wy), (rx + 56.0, wy + wh), (rx + 26.0, wy + wh)],
                fade(rgb(0x9ce4ff), 0.06),
            );
        }
        gfx::frame(wx, wy, ww, wh, 2.0, rgb(0x6a4a2a));
        for k in 0..7 {
            let bx = wx + 28.0 + ((k * 73) % 380) as f32;
            let by = wy + wh - 10.0 - ((self.time * 34.0 + k as f32 * 23.0) % (wh - 18.0));
            let rad = 2.0 + (k % 3) as f32;
            gfx::ring(bx, by, rad, rad, fade(rgb(0xFFFFFF), 0.5));
            gfx::px(bx - rad * 0.4, by - rad * 0.4, fade(rgb(0xFFFFFF), 0.8));
        }
        let (name, sub) = match haul {
            Haul::Fish { species, kg, cm } => {
                // As large as the window allows, flopping included, then smaller for small fish.
                let frame = (wx, wy, ww, wh);
                let (_, _, full) = art::fit_fish(species, frame, 12.0, 4.0, 7.2);
                let (fx, fy, s) = art::fit_fish(species, frame, 12.0, 4.0, full * (cm / 80.0).clamp(0.45, 1.0));
                let flop = (t * 10.0).sin() * 4.0 * (1.0 - (t / 1.5).min(1.0));
                art::fish(species, fx, fy, s, 0.0, t * 6.0, flop, None);
                (species.name(), format!("{} · {}", text::length(*cm), text::weight(*kg)))
            }
            Haul::Junk { junk } => {
                art::junk_in_box(junk.id, (wx, wy, ww, wh), 14.0, (t * 3.0).sin() * 0.2, 0.22);
                (tr(junk.zh, junk.en), tr("不是鱼……", "Not a fish…").to_string())
            }
        };
        gfx::text(tr("钓到了！", "Caught!"), x + 20.0, y + 10.0, 2.0, rgb(0x6a4a2a), Align::Left);
        // Fit long species names inside the same margins as the fish above.
        let k = [4.0, 3.0].into_iter().find(|&k| gfx::measure(name, k) <= ww).unwrap_or(2.0);
        let name_y = y + 192.0 + (4.0 - k) * gfx::FONT_PX as f32 / 2.0;
        gfx::text(name, 320.0, name_y, k, rgb(0x3a2a1a), Align::Center);
        gfx::text(&sub, 320.0, y + 252.0, 2.0, rgb(0x6a4a2a), Align::Center);
        if let Some((new, best, value)) = self.card {
            coins_inline(value, 320.0, y + 288.0, t);
            if new && t > 0.5 {
                let s = ease_back((t - 0.5) * 3.0);
                let (sx, sy) = (x + w - 64.0, y + 26.0);
                gfx::bevel(sx - 44.0 * s, sy - 16.0 * s, 88.0 * s, 32.0 * s, RED, rgb(0x7a1a10));
                if s > 0.8 {
                    gfx::text(tr("新发现", "NEW!"), sx, sy - 16.0, 2.0, CREAM, Align::Center);
                }
            } else if best && t > 0.5 {
                gfx::bevel(x + w - 116.0, y + 10.0, 100.0, 32.0, GOLD, rgb(0x7a5a10));
                gfx::text(tr("新纪录", "Record!"), x + w - 66.0, y + 10.0, 2.0, INK, Align::Center);
            }
        }
        if t > 1.2 {
            let mut hints = vec![("A", tr("继续", "Continue"))];
            if matches!(haul, Haul::Fish { .. }) {
                hints.push(("X", tr("查看图鉴", "Open in the book")));
            }
            self.hint(&hints, c);
        }
    }

    fn draw_pause(&self, sel: usize) {
        let (left, _, right, _) = gfx::edges();
        gfx::dither(left, 0.0, right - left, 480.0, rgb(0x05070c), 2);
        let items = Self::pause_items();
        let (w, h) = (260.0, 48.0 + items.len() as f32 * 36.0);
        let (x, y) = (320.0 - w / 2.0, 240.0 - h / 2.0);
        gfx::bevel(x, y, w, h, PANEL, DARKWOOD);
        gfx::text(tr("暂停", "Paused"), 320.0, y + 6.0, 2.0, GOLD, Align::Center);
        let sel_y = (y + 40.0 + self.pause_pos * 36.0).round();
        gfx::glow_pill(320.0, sel_y + 17.0, 112.0, 17.0, GOLD, self.time);
        for (i, it) in items.iter().enumerate() {
            let yy = y + 40.0 + i as f32 * 36.0;
            if i == sel {
                gfx::text_outline(it, 320.0, yy, 2.0, rgb(0xfff4c8), INK, Align::Center);
            } else {
                gfx::text(it, 320.0, yy, 2.0, fade(CREAM, 0.85), Align::Center);
            }
        }
    }

    // ---- Book drawing -------------------------------------------------------------------------

    fn book_bg(&self) {
        let (left, _, right, _) = gfx::edges();
        // Weathered wood planks with bevelled seams, grain streaks and nail heads.
        for row in 0..9 {
            let y = row as f32 * 54.0;
            let tone = [0x79512e, 0x744d2b, 0x6f4a29, 0x7a522f][row % 4];
            gfx::rect(left, y, right - left, 54.0, rgb(tone));
            gfx::rect(left, y, right - left, 2.0, rgb(0x885c36));
            gfx::rect(left, y + 51.0, right - left, 3.0, rgb(0x56361c));
            for k in 0..6 {
                let gx = left + ((k * 137 + row * 89) % 660) as f32;
                let gy = y + 12.0 + (k % 3) as f32 * 12.0;
                gfx::rect(gx, gy, 38.0 + (k % 2) as f32 * 18.0, 2.0, rgb(0x684224));
                gfx::rect(gx + 6.0, gy + 2.0, 22.0, 1.0, rgb(0x825732));
            }
            let seam_x = left + 90.0 + ((row * 173) % 480) as f32;
            gfx::rect(seam_x, y, 2.0, 51.0, rgb(0x56361c));
            gfx::rect(seam_x - 8.0, y + 10.0, 3.0, 3.0, rgb(0x462b16));
            gfx::rect(seam_x - 8.0, y + 38.0, 3.0, 3.0, rgb(0x462b16));
            gfx::rect(seam_x + 7.0, y + 10.0, 3.0, 3.0, rgb(0x462b16));
            gfx::rect(seam_x + 7.0, y + 38.0, 3.0, 3.0, rgb(0x462b16));
        }
    }

    fn tabs(&self, labels: &[&str], sel: usize, sel_pos: f32, x: f32, y: f32, w: f32) {
        let n = labels.len() as f32;
        let tw = w / n;
        gfx::panel(x, y, w, 36.0, fade(DARKWOOD, 0.86));
        let hi_cx = (x + (sel_pos + 0.5) * tw).round();
        gfx::glow_pill(hi_cx, y + 18.0, tw * 0.44, 15.0, GOLD, self.time);
        for (i, lab) in labels.iter().enumerate() {
            let tx = x + i as f32 * tw;
            if i == sel {
                gfx::text_outline(lab, tx + tw / 2.0, y + 2.0, 2.0, rgb(0xfff4c8), INK, Align::Center);
            } else {
                gfx::text(lab, tx + tw / 2.0, y + 2.0, 2.0, fade(CREAM, 0.78), Align::Center);
            }
        }
        gfx::tiny("L1", x - 8.0, y + 12.0, 2.0, CREAM, Align::Right);
        gfx::tiny("R1", x + w + 8.0, y + 12.0, 2.0, CREAM, Align::Left);
    }

    fn known(&self, s: &Species) -> bool {
        self.save.fish.get(s.id).is_some_and(|r| r.count > 0)
    }

    fn draw_book(&self, l: &sky::Light, c: &Controls) {
        self.book_bg();
        let list = self.book_list();
        let caught = list.iter().filter(|s| self.known(s)).count();
        gfx::text_shadow(tr("鱼类图鉴", "Fish Book"), 24.0, 8.0, 2.0, CREAM, INK, Align::Left);
        gfx::tiny(&format!("{caught}/{}", list.len()), 616.0, 18.0, 2.0, CREAM, Align::Right);
        let names = [tr("海湾", "Bay"), tr("芦苇湿地", "Wetland"), tr("山间溪流", "Stream")];
        self.tabs(&names, self.book_spot.index() as usize, self.book_tab_pos, 92.0, 44.0, 456.0);
        let (left, _, right, _) = gfx::edges();
        gfx::clip(left, 80.0, right - left, 340.0);
        // Soft golden aura halo behind the selected card (no rectangular cursor frame).
        let cx = (24.0 + self.book_cursor.0 * (Self::CARD_W + 8.0)).round();
        let cy = (92.0 + self.book_cursor.1 * (Self::CARD_H + 8.0) - self.book_scroll).round();
        gfx::glow_halo(cx, cy, Self::CARD_W, Self::CARD_H, GOLD, self.time);
        for (i, s) in list.iter().enumerate() {
            let (x, y, w, h) = self.card_rect(i);
            if y + h < 84.0 || y > 444.0 {
                continue;
            }
            let sel = i == self.book_sel;
            let known = self.known(s);
            gfx::bevel(x, y, w, h, rgb(0x091620), rgb(0x1f3644));
            gfx::ui_bg(
                UiBg::DeepSea,
                x + 2.0,
                y + 2.0,
                w - 4.0,
                h - 4.0,
                if known { rgb(0xFFFFFF) } else { rgb(0x42525e) },
            );
            // The fish fits above the stars, tail sway included.
            let (fx, fy, sc) = art::fit_fish(s, (x + 2.0, y + 2.0, w - 4.0, h - 24.0), 4.0, 0.0, 2.2);
            let sway = if sel { self.time * 8.0 } else { 0.0 };
            if known {
                art::fish(s, fx, fy, sc, 0.0, sway, 0.0, None);
                let n = self.save.fish[s.id].count;
                gfx::tiny(&format!("{n}"), x + w - 8.0, y + h - 20.0, 2.0, CREAM, Align::Right);
            } else {
                art::shadow(s, fx, fy, sc, 0.0, 0.0, rgb(0x0b1218));
                gfx::tiny("?", x + w / 2.0, y + (h - 24.0) / 2.0 - 6.0, 2.0, rgb(0x526a7a), Align::Center);
            }
            stars(s.rarity(), x + 8.0, y + h - 18.0, known);
        }
        gfx::glow_card_rim(cx, cy, Self::CARD_W, Self::CARD_H, GOLD, self.time);
        gfx::unclip();
        gfx::rect(left, 80.0, right - left, 8.0, rgb(0x5a3a20));
        let sel = list[self.book_sel];
        let name = if self.known(sel) { sel.name() } else { "？？？" };
        gfx::rect(left, 416.0, right - left, 32.0, fade(rgb(0x2a1a0c), 0.85));
        gfx::text(name, 24.0, 416.0, 2.0, CREAM, Align::Left);
        if let Some(p) = &self.page {
            self.draw_page(p, list[p.index], c);
        } else {
            self.hint(&[("A", tr("打开", "Open")), ("L1 R1", tr("换钓点", "Spot")), ("B", tr("返回", "Back"))], c);
        }
        let _ = l;
    }

    fn draw_page(&self, p: &Page, s: &'static Species, c: &Controls) {
        let (left, _, right, _) = gfx::edges();
        let full = (16.0, 12.0, 608.0, 428.0);
        // The open and close zoom from the card.
        let k = if p.closing { 1.0 - ease_out(p.t / 0.25) } else { ease_back(p.t / 0.32) };
        let lerp = |a: f32, b: f32| a + (b - a) * k;
        let (x, y, w, h) =
            (lerp(p.from.0, full.0), lerp(p.from.1, full.1), lerp(p.from.2, full.2), lerp(p.from.3, full.3));
        let dim = if p.closing { 1.0 - p.t / 0.25 } else { (p.t / 0.2).min(1.0) };
        if dim > 0.3 {
            gfx::dither(left, 0.0, right - left, 480.0, rgb(0x05070c), if dim > 0.7 { 2 } else { 1 });
        }
        gfx::bevel(x - 4.0, y - 4.0, w + 8.0, h + 8.0, DARKWOOD, INK);
        gfx::bevel(x, y, w, h, rgb(0xeedcae), rgb(0xa47c4c));
        let ready = if p.closing { false } else { p.t > 0.24 };
        if !ready {
            return;
        }
        let known = self.known(s);
        let reveal = |delay: f32| ease_out((p.t - 0.24 - delay) / 0.25);
        let ink = rgb(0x3a2a1a);
        let soft = rgb(0x7a5a3a);
        // Header: name, English name, rarity.
        let name = if known { s.name() } else { "？？？" };
        gfx::text(name, x + 20.0, y + 8.0, 2.0, ink, Align::Left);
        let other = if text::english() { s.zh } else { s.en };
        if known {
            gfx::text(other, x + 32.0 + gfx::measure(name, 2.0), y + 8.0, 2.0, soft, Align::Left);
        }
        stars(s.rarity(), x + w - 92.0, y + 16.0, true);
        gfx::rect(x + 16.0, y + 42.0, w - 32.0, 2.0, rgb(0xb8986a));

        // The illustration: deep-sea abyssal texture, dappled light shafts, swaying kelp, stones & bubbles.
        let (ix, iy, iw, ih) = (x + 16.0, y + 50.0, 352.0, 180.0);
        let deep_col = rgb(0x0b2232);
        gfx::ui_bg(UiBg::DeepSea, ix, iy, iw, ih, rgb(0xFFFFFF));
        for r in 0..4 {
            let rx = ix + 48.0 + r as f32 * 82.0 + (self.time * 3.5 + r as f32).sin() * 7.0;
            gfx::quad(
                [(rx, iy), (rx + 16.0, iy), (rx + 52.0, iy + ih), (rx + 24.0, iy + ih)],
                fade(rgb(0x9ce4ff), 0.06),
            );
        }
        // Swaying kelp fronds and layered riverbed stones harmonized with the deep-sea tone.
        for k in 0..8 {
            let bx = ix + 14.0 + k as f32 * 46.0;
            let tall = 22.0 + ((k * 7) % 5) as f32 * 9.0;
            let sway = (self.time * 1.5 + k as f32).sin() * 4.0;
            let weed_c = mix(rgb(0x285a38), deep_col, 0.42);
            let weed_hi = mix(rgb(0x468456), deep_col, 0.36);
            gfx::ribbon(
                &[(bx, iy + ih), (bx + sway * 0.5, iy + ih - tall * 0.5), (bx + sway, iy + ih - tall)],
                4.0,
                1.5,
                weed_c,
            );
            gfx::line(bx - 1.0, iy + ih, bx + sway - 1.0, iy + ih - tall, weed_hi);
            if k < 7 {
                let sx = bx + 22.0;
                let sy = iy + ih - 7.0;
                gfx::ellipse(sx, sy + 2.0, 11.0, 4.5, mix(rgb(0x303638), deep_col, 0.55));
                gfx::ellipse(sx - 1.0, sy, 9.0, 3.5, mix(rgb(0x525a5c), deep_col, 0.48));
                gfx::rect(sx - 5.0, sy - 2.0, 5.0, 1.0, mix(rgb(0x7c8a90), deep_col, 0.45));
            }
        }
        for k in 0..8 {
            let bx = ix + 24.0 + ((k * 97) % 300) as f32;
            let by = iy + ih - 8.0 - ((self.time * 28.0 + k as f32 * 26.0) % (ih - 16.0));
            let r = 2.0 + (k % 3) as f32;
            gfx::ring(bx, by, r, r, fade(rgb(0xd4f4ff), 0.42));
            gfx::px(bx - r * 0.4, by - r * 0.4, fade(rgb(0xFFFFFF), 0.78));
        }

        // The fish grows into the frame and drifts in the space it leaves, never past the frame.
        let swim = reveal(0.05);
        let flex = 1.5;
        let frame = (ix, iy, iw, ih);
        let (_, _, full) = art::fit_fish(s, frame, 12.0, flex, 8.0);
        let (fx, fy, size) = art::fit_fish(s, frame, 12.0, flex, full * (0.6 + 0.4 * swim));
        let (l, t, r, b) = art::fish_bounds(s, flex);
        let slack_x = ((iw - 24.0 - 4.0 - (r - l) * size) / 2.0).max(0.0);
        let slack_y = ((ih - 24.0 - 4.0 - (b - t) * size) / 2.0).max(0.0);
        let fx = fx + (self.time * 0.5).sin() * slack_x.min(20.0);
        let fy = fy + (self.time * 1.3).sin() * slack_y.min(4.0);
        if known {
            art::fish(s, fx, fy, size, 0.0, self.time * 5.0, (self.time * 2.0).sin() * flex, None);
        } else {
            art::shadow(s, fx, fy, size, 0.0, self.time * 5.0, rgb(0x050e15));
        }
        gfx::frame(ix, iy, iw, ih, 2.0, rgb(0x6a4a2a));

        // Facts beside the illustration.
        let (rx, ry) = (x + 384.0, y + 52.0);
        let a = reveal(0.1);
        for (row, (label, value, icon)) in facts(s).iter().enumerate() {
            let yy = ry + row as f32 * 36.0 + (1.0 - a) * 12.0;
            gfx::text(label, rx, yy, 2.0, fade(soft, a), Align::Left);
            gfx::text(value, x + w - 20.0, yy, 2.0, fade(ink, a), Align::Right);
            if *icon {
                period_icon(s.period, x + w - 32.0 - gfx::measure(value, 2.0), yy + 12.0);
            }
        }

        // Tabs and their content (soft golden glow halo under active tab instead of solid rectangle).
        let tabs = [tr("记录", "Record"), tr("习性", "Habits"), tr("笔记", "Notes")];
        let (tx, ty, tw) = (x + 16.0, y + 240.0, w - 32.0);
        gfx::glow_pill(tx + p.tab_pos * 124.0 + 58.0, ty + 16.0, 56.0, 15.0, rgb(0xd49a38), self.time);
        for (i, label) in tabs.iter().enumerate() {
            let bx = tx + i as f32 * 124.0;
            let on = i == p.tab;
            gfx::text(label, bx + 58.0, ty, 2.0, if on { ink } else { soft }, Align::Center);
        }
        gfx::rect(tx, ty + 32.0, tw, 2.0, rgb(0x6a4a2a));
        let (cx, cy) = (tx + 4.0, ty + 44.0 + (1.0 - ease_out(p.tab_t)) * 16.0);
        let ca = ease_out(p.tab_t) * reveal(0.15);
        let col = fade(ink, ca);
        let soft_a = fade(soft, ca);
        match p.tab {
            0 => {
                if let Some(r) = self.save.fish.get(s.id).filter(|r| r.count > 0) {
                    // Three columns: length at the left, weight in the middle, count against the right edge.
                    let (len, kg, n) = (text::length(r.best_cm), text::weight(r.best_kg), format!("×{}", r.count));
                    let right = tx + tw - 8.0;
                    let mid = cx + 200.0;
                    let fits = |k: f32| {
                        gfx::measure(&len, k) + 16.0 <= mid - cx
                            && mid + gfx::measure(&kg, k) + 16.0 <= right - gfx::measure(&n, k)
                    };
                    let k = if fits(4.0) { 4.0 } else { 2.0 };
                    let vy = if k == 4.0 { cy + 28.0 } else { cy + 40.0 };
                    gfx::text(tr("最长", "Longest"), cx, cy, 2.0, soft_a, Align::Left);
                    gfx::text(&len, cx, vy, k, col, Align::Left);
                    gfx::text(tr("最重", "Heaviest"), mid, cy, 2.0, soft_a, Align::Left);
                    gfx::text(&kg, mid, vy, k, col, Align::Left);
                    gfx::text(tr("钓获", "Caught"), right, cy, 2.0, soft_a, Align::Right);
                    gfx::text(&n, right, vy, k, col, Align::Right);
                    let first = format!(
                        "{} {} · {}",
                        tr("首次：", "First:"),
                        text::day(r.first_day.max(1)),
                        Spot::from_index(r.spot).name()
                    );
                    gfx::text(&first, cx, cy + 104.0, 2.0, soft_a, Align::Left);
                    // A ruler: the record against the largest the species grows.
                    let max = s.cm(s.max_kg);
                    let rw = (r.best_cm / max).clamp(0.05, 1.0) * (tw - 16.0);
                    gfx::rect(cx, cy + 94.0, tw - 16.0, 4.0, fade(rgb(0xd8c08a), ca));
                    for k in 0..=10 {
                        gfx::rect(
                            cx + k as f32 * (tw - 16.0) / 10.0,
                            cy + 90.0,
                            2.0,
                            if k % 5 == 0 { 8.0 } else { 4.0 },
                            fade(soft, ca),
                        );
                    }
                    gfx::rect(cx, cy + 94.0, rw * ease_out(p.tab_t), 4.0, fade(GOLD, ca));
                } else {
                    gfx::text(tr("还没有钓到过。", "Not caught yet."), cx, cy, 2.0, col, Align::Left);
                    let hint = format!(
                        "{} {}，{} {:.0}-{:.0} m，{} {:.1}-{:.1} m",
                        tr("在", "Try"),
                        s.spot.name(),
                        tr("离岸", "out"),
                        fish::reach(s).0,
                        fish::reach(s).1,
                        tr("水深", "deep"),
                        s.habitat.depth.0,
                        s.habitat.depth.1
                    );
                    gfx::paragraph(&hint, cx, cy + 36.0, tw - 16.0, 30.0, 2.0, soft_a);
                }
            }
            1 => {
                let b = s.behavior;
                let bars = [
                    (tr("爆发", "Burst"), b.burst),
                    (tr("耐力", "Stamina"), b.endurance),
                    (tr("敏捷", "Agility"), b.agility),
                    (tr("甩头", "Shake"), b.headshake),
                    (tr("下潜", "Dive"), b.dive),
                    (tr("跳跃", "Leap"), b.leap),
                ];
                for (i, (lab, v)) in bars.iter().enumerate() {
                    let col_x = cx + (i / 3) as f32 * 288.0;
                    let yy = cy + (i % 3) as f32 * 32.0;
                    gfx::text(lab, col_x, yy, 2.0, soft_a, Align::Left);
                    let bx = col_x + 80.0;
                    gfx::rect(bx, yy + 12.0, 180.0, 10.0, fade(rgb(0xd8c08a), ca));
                    let grow = ease_out((p.tab_t * 1.4 - i as f32 * 0.08).clamp(0.0, 1.0));
                    let fill = (v / 100.0 * 176.0 * grow).round();
                    let c = mix(GREEN, RED, v / 100.0);
                    gfx::rect(bx + 2.0, yy + 14.0, fill, 6.0, fade(c, ca));
                    gfx::rect(bx + 2.0, yy + 14.0, fill, 2.0, fade(shade(c, 1.28), ca));
                }
                let (lo, hi) = fish::reach(s);
                let line = format!(
                    "{} {:.0}-{:.0} m · {} {:.1}-{:.1} m",
                    tr("离岸", "Out"),
                    lo,
                    hi,
                    tr("水深", "Depth"),
                    s.habitat.depth.0,
                    s.habitat.depth.1
                );
                gfx::text(&line, cx, cy + 100.0, 2.0, col, Align::Left);
            }
            _ => {
                if known {
                    // The Latin name, then the note: at most three lines (FISHON_CHECK_TEXT=1 measures them).
                    gfx::text(s.latin, cx, cy - 4.0, 2.0, fade(soft, ca), Align::Left);
                    gfx::paragraph(s.note(), cx, cy + 28.0, tw - 16.0, 28.0, 2.0, col);
                } else {
                    gfx::text(tr("钓到后解锁笔记。", "Catch one to unlock its notes."), cx, cy, 2.0, col, Align::Left);
                }
            }
        }
        // Turning to a neighbour: a sheet of paper wipes across the page, inside its border.
        if p.flip_t < 1.0 {
            let cover = ((1.0 - ease_out(p.flip_t)) * (w - 16.0)).round();
            let wx = if p.flip > 0.0 { x + w - 8.0 - cover } else { x + 8.0 };
            gfx::rect(wx, y + 6.0, cover, h - 12.0, rgb(0xeedcae));
            let edge = if p.flip > 0.0 { wx } else { wx + cover - 2.0 };
            gfx::rect(edge, y + 6.0, 2.0, h - 12.0, rgb(0xb8986a));
        }
        let _ = (left, right);
        self.hint(&[("←→", tr("翻页", "Turn")), ("↑↓", tr("分页", "Tab")), ("B", tr("合上", "Close"))], c);
    }

    // ---- Tackle drawing -------------------------------------------------------------------------

    fn draw_tackle(&self, _l: &sky::Light, c: &Controls) {
        self.book_bg();
        let title = if self.shop_owned_only { tr("装备箱", "Tackle Box") } else { tr("渔具店", "Tackle Shop") };
        gfx::text_shadow(title, 24.0, 8.0, 2.0, CREAM, INK, Align::Left);
        if !self.shop_owned_only {
            coins(self.save.coins, 632.0, 6.0);
        }
        let labels: Vec<&str> = SLOTS.iter().map(|s| s.name()).collect();
        self.tabs(&labels, self.shop_slot, self.shop_tab_pos, 136.0, 44.0, 368.0);
        let ids = self.shop_ids();
        let slot = SLOTS[self.shop_slot];
        let rod = self.rig_rod();
        let slot_bg = match slot {
            Slot::Rod => UiBg::Rod,
            Slot::Reel => UiBg::Reel,
            Slot::Line => UiBg::Line,
            Slot::Lure => UiBg::Lure,
        };
        let equipped = self.save.equipped(slot.key());
        let (left, _, _, _) = gfx::edges();
        gfx::clip(left, 82.0, 412.0 - left, 372.0);
        // Soft golden aura halo behind the selected tackle card (no rectangular cursor frame).
        let cx = (20.0 + self.shop_cursor.0 * 128.0).round();
        let cy = (92.0 + self.shop_cursor.1 * 116.0 - self.shop_scroll).round();
        gfx::glow_halo(cx, cy, 120.0, 108.0, GOLD, self.time);
        for (i, id) in ids.iter().enumerate() {
            let col = (i % 3) as f32;
            let row = (i / 3) as f32;
            let (x, y, w, h) = (20.0 + col * 128.0, 92.0 + row * 116.0 - self.shop_scroll, 120.0, 108.0);
            if y + h < 84.0 || y > 450.0 {
                continue;
            }
            let sel = i == self.shop_sel;
            let owned = self.save.owns(id);
            let fits = slot == Slot::Rod || gear::fits(rod, id);
            gfx::bevel(x, y, w, h, rgb(0x181410), rgb(0x3a2a18));
            gfx::ui_bg(
                slot_bg,
                x + 2.0,
                y + 2.0,
                w - 4.0,
                h - 4.0,
                if owned { rgb(0xFFFFFF) } else { rgb(0x9a9ea6) },
            );
            // Reserve the bottom 26 px for the price/status bar so gear never clips the card border or price tag.
            item_art_in_box(slot, id, (x + 8.0, y + 8.0, w - 16.0, h - 36.0), 6.0, self.time, sel);
            if Some(*id) == equipped {
                gfx::rect(x + 8.0, y + 8.0, 14.0, 14.0, GREEN);
                gfx::rect(x + 12.0, y + 12.0, 6.0, 6.0, rgb(0xFFFFFF));
            }
            if !owned {
                gfx::rect(x + 6.0, y + h - 26.0, w - 12.0, 20.0, fade(rgb(0x12100e), 0.72));
                gfx::circle(x + 18.0, y + h - 16.0, 6.0, rgb(0xc88a20));
                gfx::circle(x + 18.0, y + h - 17.0, 4.5, GOLD);
                gfx::tiny(&text::coins(gear::price(id)), x + w - 10.0, y + h - 22.0, 2.0, GOLD, Align::Right);
            } else if !fits {
                gfx::rect(x + 6.0, y + h - 26.0, w - 12.0, 20.0, fade(rgb(0x5a2218), 0.85));
                gfx::tiny("NOT FIT", x + w / 2.0, y + h - 22.0, 2.0, CREAM, Align::Center);
            }
        }
        gfx::glow_card_rim(cx, cy, 120.0, 108.0, GOLD, self.time);
        gfx::unclip();
        gfx::rect(left, 80.0, 408.0 - left, 4.0, rgb(0x5a3a20));

        // The detail panel.
        let id = ids[self.shop_sel];
        let (px, py, pw, ph) = (412.0, 88.0, 212.0, 356.0);
        gfx::bevel(px, py, pw, ph, rgb(0xeedcae), rgb(0xa47c4c));
        let preview = (px + 8.0, py + 8.0, pw - 16.0, 100.0);
        gfx::ui_bg(slot_bg, preview.0, preview.1, preview.2, preview.3, rgb(0xFFFFFF));
        item_art_in_box(slot, id, preview, 10.0, self.time, true);
        gfx::frame(preview.0, preview.1, preview.2, preview.3, 2.0, rgb(0x6a4a2a));
        let ink = rgb(0x3a2a1a);
        let soft = rgb(0x7a5a3a);
        if let Some(brand) = gear::brand(id) {
            art::brand_logo(brand, px + 10.0, py + 114.0);
        }
        let mut yy = py + 140.0;
        let name_lines = gfx::wrap(gear::name(id), pw - 20.0, 2.0);
        let shown_lines = name_lines.len().min(2);
        for line in name_lines.iter().take(shown_lines) {
            gfx::text(line, px + 10.0, yy, 2.0, ink, Align::Left);
            yy += 24.0;
        }
        yy += 4.0;
        let row_step = if shown_lines > 1 { 22.0 } else { 25.0 };
        let rows = specs(slot, id);
        let bar_x = rows
            .iter()
            .filter(|(_, _, frac)| frac.is_some())
            .map(|(lab, _, _)| px + 10.0 + gfx::measure(lab, 2.0) + 10.0)
            .fold(px + 80.0, f32::max);
        let bar_w = (px + pw - 10.0 - bar_x).max(36.0);
        for (lab, v, frac) in rows {
            gfx::text(lab, px + 10.0, yy, 2.0, soft, Align::Left);
            if let Some(f) = frac {
                gfx::rect(bar_x, yy + 12.0, bar_w, 8.0, rgb(0xd8c08a));
                let fill = (bar_w * f.clamp(0.0, 1.0)).round();
                gfx::rect(bar_x, yy + 12.0, fill, 8.0, rgb(0x6a8a3a));
                gfx::rect(bar_x, yy + 12.0, fill, 2.0, rgb(0x92ba56));
            } else {
                gfx::text(&v, px + pw - 10.0, yy, 2.0, ink, Align::Right);
            }
            yy += row_step;
        }
        let owned = self.save.owns(id);
        let fits = slot == Slot::Rod || gear::fits(rod, id);
        let (label, col) = if Some(id) == equipped {
            (tr("使用中", "In use").to_string(), GREEN)
        } else if !owned {
            (
                format!("{} {}", tr("购买", "Buy"), text::coins(gear::price(id))),
                if self.save.coins >= gear::price(id) { GOLD } else { MUTED },
            )
        } else if !fits {
            (tr("不配套", "Doesn't fit").to_string(), RED)
        } else {
            (tr("装备", "Equip").to_string(), CREAM)
        };
        gfx::bevel(px + 12.0, py + ph - 44.0, pw - 24.0, 36.0, shade(col, 0.45), col);
        gfx::text(&label, px + pw / 2.0, py + ph - 42.0, 2.0, CREAM, Align::Center);
        let action_hint = if self.shop_owned_only { tr("装备", "Equip") } else { tr("购买/装备", "Buy / equip") };
        self.hint(&[("A", action_hint), ("L1 R1", tr("分类", "Kind")), ("B", tr("返回", "Back"))], c);
    }
}

/// The book page's fact column for a species: (label, value, has the period icon).
/// Each value is shortened when the long form would run into its label.
pub fn facts(s: &Species) -> Vec<(&'static str, String, bool)> {
    // The column is 204 pixels (x+384 to x+588); keep 12 pixels between label and value, 24 for an icon.
    const COLUMN: f32 = 204.0;
    let pick = |label: &str, long: String, short: String, icon: bool| {
        let room = COLUMN - gfx::measure(label, 2.0) - 12.0 - if icon { 24.0 } else { 0.0 };
        if gfx::measure(&long, 2.0) <= room {
            long
        } else {
            short
        }
    };
    let (period, period_short) = match s.period {
        Period::Day => (tr("白天", "Day"), tr("白天", "Day")),
        Period::Twilight => (tr("晨昏", "Dawn, dusk"), tr("晨昏", "Dusk")),
        Period::Night => (tr("夜间", "Night"), tr("夜间", "Night")),
    };
    let diet = match s.habitat.diet {
        fish::Diet::Predator => tr("掠食", "Hunter"),
        fish::Diet::Grazer => tr("素食", "Grazer"),
        fish::Diet::Mixed => tr("杂食", "Omnivore"),
    };
    let size = format!("{}-{}cm", s.cm(s.min_kg), s.cm(s.max_kg));
    let spot_short = match s.spot {
        Spot::Sea => tr("海湾", "Bay"),
        Spot::Wetland => tr("湿地", "Wetland"),
        Spot::Stream => tr("溪流", "Stream"),
    };
    let rows = [
        (tr("活跃", "Active"), period.to_string(), period_short.to_string(), true),
        (tr("食性", "Diet"), diet.to_string(), diet.to_string(), false),
        (tr("体长", "Size"), size.clone(), size, false),
        (tr("单价", "Price"), format!("{}/kg", s.coins_per_kg), format!("{}", s.coins_per_kg), false),
        (tr("钓点", "Spot"), s.spot.name().to_string(), spot_short.to_string(), false),
    ];
    rows.into_iter().map(|(label, long, short, icon)| (label, pick(label, long, short, icon), icon)).collect()
}

/// A row of 1–5 crisp pixel stars at 640×480.
fn stars(n: u8, x: f32, y: f32, lit: bool) {
    for i in 0..5 {
        let sx = x + i as f32 * 16.0;
        let on = i < n as i32 && lit;
        let c = if on {
            GOLD
        } else if i < n as i32 {
            rgb(0x5a4a38)
        } else {
            rgb(0x3a2e22)
        };
        let hi = if on { rgb(0xfff0a8) } else { shade(c, 1.2) };
        gfx::rect(sx + 4.0, y, 2.0, 2.0, c);
        gfx::rect(sx + 3.0, y + 2.0, 4.0, 2.0, c);
        gfx::rect(sx, y + 4.0, 10.0, 2.0, c);
        gfx::rect(sx + 2.0, y + 6.0, 6.0, 2.0, c);
        gfx::rect(sx + 1.0, y + 8.0, 3.0, 2.0, c);
        gfx::rect(sx + 6.0, y + 8.0, 3.0, 2.0, c);
        if on {
            gfx::rect(sx + 4.0, y + 2.0, 2.0, 2.0, hi);
            gfx::rect(sx + 2.0, y + 4.0, 2.0, 1.0, hi);
        }
    }
}

/// Coins in the top-right corner: an embossed pixel coin and the count (no box).
fn coins(n: u32, right: f32, y: f32) {
    let s = text::coins(n);
    let w = gfx::tiny_width(&s, 2.0);
    let cx = right - w - 20.0;
    let cy = y + 16.0;
    gfx::circle(cx + 2.0, cy + 2.0, 9.0, INK);
    gfx::circle(cx, cy, 9.0, INK);
    gfx::circle(cx, cy, 7.5, rgb(0xc88a20));
    gfx::circle(cx, cy - 1.0, 6.0, GOLD);
    gfx::circle(cx, cy - 1.0, 4.2, rgb(0xe4a82a));
    gfx::rect(cx - 2.0, cy - 5.0, 2.0, 7.0, rgb(0xfff0aa));
    gfx::px(cx - 3.0, cy - 4.0, rgb(0xffffff));
    gfx::tiny(&s, right + 2.0, y + 12.0, 2.0, INK, Align::Right);
    gfx::tiny(&s, right, y + 10.0, 2.0, CREAM, Align::Right);
}

/// "+46" in coins, counting up.
fn coins_inline(n: u32, x: f32, y: f32, t: f32) {
    let shown = ((t / 0.8).min(1.0) * n as f32).round() as u32;
    let s = format!("+{}", text::coins(shown));
    let w = gfx::tiny_width(&s, 4.0);
    let cx = x - w / 2.0 - 16.0;
    let cy = y + 12.0;
    gfx::circle(cx, cy, 10.5, rgb(0x6a4410));
    gfx::circle(cx, cy, 9.0, rgb(0xc88a20));
    gfx::circle(cx, cy - 1.5, 7.2, GOLD);
    gfx::rect(cx - 2.0, cy - 6.0, 2.0, 8.0, rgb(0xfff0aa));
    gfx::tiny(&s, x + 8.0, y, 4.0, rgb(0x8a5a10), Align::Center);
}

fn weather_icon(l: &sky::Light, x: f32, y: f32, time: f32) {
    let (cx, cy) = (x + 12.0, y + 14.0);
    if l.night > 0.5 {
        // Crisp 2× pixel-art crescent moon with clean ink drop shadow (no opaque background circle).
        const MOON: [(f32, f32); 16] = [
            (0.0, -3.5),
            (1.0, -3.5),
            (-1.0, -2.5),
            (0.0, -2.5),
            (-2.0, -1.5),
            (-1.0, -1.5),
            (-2.5, -0.5),
            (-1.5, -0.5),
            (-2.5, 0.5),
            (-1.5, 0.5),
            (-2.0, 1.5),
            (-1.0, 1.5),
            (-1.0, 2.5),
            (0.0, 2.5),
            (0.0, 3.5),
            (1.0, 3.5),
        ];
        for (dx, dy) in MOON {
            gfx::rect(cx + dx * 2.0 + 2.0, cy + dy * 2.0 + 2.0, 2.0, 2.0, INK);
        }
        for (dx, dy) in MOON {
            gfx::rect(cx + dx * 2.0, cy + dy * 2.0, 2.0, 2.0, rgb(0xe8ecff));
        }
        gfx::rect(cx - 4.0, cy - 3.0, 2.0, 2.0, rgb(0xffffff));
    } else {
        // Draw all shadows first, then the sun disc and centred rays with clean clearance.
        let r_ray = 9.5f32;
        for k in 0..8 {
            let a = k as f32 * std::f32::consts::FRAC_PI_4 + time * 0.5;
            let rx = (cx + a.cos() * r_ray - 1.0).round();
            let ry = (cy + a.sin() * r_ray - 1.0).round();
            gfx::rect(rx + 2.0, ry + 2.0, 2.0, 2.0, INK);
        }
        gfx::circle(cx + 2.0, cy + 2.0, 5.2, INK);
        gfx::circle(cx, cy, 5.2, GOLD);
        gfx::circle(cx - 1.5, cy - 1.5, 2.4, rgb(0xfff4b0));
        for k in 0..8 {
            let a = k as f32 * std::f32::consts::FRAC_PI_4 + time * 0.5;
            let rx = (cx + a.cos() * r_ray - 1.0).round();
            let ry = (cy + a.sin() * r_ray - 1.0).round();
            gfx::rect(rx, ry, 2.0, 2.0, GOLD);
        }
    }
    if l.cloud > 0.3 {
        gfx::ellipse(cx + 8.0, cy + 8.0, 10.0, 4.5, INK);
        gfx::ellipse(cx + 6.0, cy + 6.0, 10.0, 4.2, rgb(0xd8dce0));
        gfx::ellipse(cx + 4.0, cy + 4.5, 6.0, 2.5, rgb(0xf4f8fc));
    }
    for i in 0..l.wind.min(3) {
        let yy = y + 6.0 + i as f32 * 8.0;
        let len = 14.0 - i as f32 * 2.0;
        gfx::rect(x + 30.0, yy + 2.0, len, 2.0, INK);
        gfx::rect(x + 28.0, yy, len, 2.0, rgb(0x91dfec));
        gfx::px(x + 28.0 + len, yy - 1.0, rgb(0xd8f8ff));
    }
}

fn draw_spot_water_fx(index: usize, offset_x: f32, time: f32) {
    let dx = ((gfx::W - 856.0) / 2.0 + offset_x).round();
    match index {
        0 => {
            // Sea: shimmering sunlit wave glints on the cove + pulsing warm lighthouse lantern.
            for i in 0..22u32 {
                let fi = i as f32;
                let phase = (time * (1.3 + (i % 5) as f32 * 0.25) + fi * 1.9).sin();
                if phase < 0.35 {
                    continue;
                }
                let row = (i % 11) as f32 / 10.0;
                let y = (206.0 + row * row * 224.0).round();
                let max_x = if y < 330.0 { 410.0 } else { 790.0 };
                let x = dx + 80.0 + ((fi * 73.0 + time * 8.0) % (max_x - 80.0));
                let w = (4.0 + row * 12.0 * phase).round();
                let alpha = (phase - 0.35) * 0.85;
                gfx::rect(x, y, w, 2.0, fade(rgb(0xfff4d6), alpha));
            }
            // Lighthouse lantern beacon on the headland (in 856-wide image at x=603, y=104).
            let lx = dx + 603.0;
            let ly = 104.0;
            let glow = 0.35 + 0.65 * ((time * 2.2).sin() * 0.5 + 0.5).powi(2);
            gfx::circle(lx, ly, 9.0, fade(rgb(0xffe49e), glow * 0.24));
            gfx::circle(lx, ly, 4.0, fade(rgb(0xfff6d2), glow * 0.65));
            gfx::rect(lx - 1.0, ly - 1.0, 2.0, 2.0, rgb(0xffffff));
        }
        1 => {
            // Wetland: serene pond surface glints, slow expanding rings, and drifting dusk fireflies.
            for i in 0..14u32 {
                let fi = i as f32;
                let phase = (time * 1.1 + fi * 2.3).sin();
                if phase < 0.45 {
                    continue;
                }
                let y = (206.0 + (i % 7) as f32 * 28.0).round();
                let x = dx + 220.0 + ((fi * 61.0) % 340.0);
                let w = (6.0 + (phase - 0.45) * 18.0).round();
                gfx::rect(x, y, w, 1.0, fade(rgb(0xfff7dc), (phase - 0.45) * 0.75));
            }
            // Two subtle expanding water ripples on the open pond.
            for k in 0..2 {
                let t = (time * 0.32 + k as f32 * 0.52).fract();
                let rx = dx + if k == 0 { 385.0 } else { 495.0 };
                let ry = if k == 0 { 246.0 } else { 296.0 };
                let r = 4.0 + t * 22.0;
                gfx::ring(rx, ry, r, r * 0.28, fade(rgb(0xe8f6ec), (1.0 - t) * 0.45));
            }
            for i in 0..8u32 {
                let fi = i as f32;
                let fx = dx + 170.0 + ((fi * 89.0) % 520.0) + (time * 0.7 + fi).sin() * 14.0;
                let fy = 220.0 + ((fi * 47.0) % 140.0) + (time * 1.1 + fi * 1.7).cos() * 8.0;
                let b = ((time * 2.4 + fi * 1.3).sin() * 0.5 + 0.5).powi(2);
                if b > 0.25 {
                    gfx::rect(fx.round(), fy.round(), 2.0, 2.0, fade(rgb(0xf6f098), b * 0.85));
                }
            }
        }
        _ => {
            // Stream: cascading waterfall streaks, rising mist, and rushing river sparkles.
            let fx = dx + 498.0;
            for i in 0..9u32 {
                let fi = i as f32;
                let t = (time * (1.7 + (i % 3) as f32 * 0.35) + fi * 0.13).fract();
                let x = fx - 14.0 + (i % 5) as f32 * 6.0 - t * 14.0;
                let y = 142.0 + t * 88.0;
                gfx::rect(x.round(), y.round(), 2.0, 7.0, fade(rgb(0xf4fbff), 0.75 * (1.0 - t * 0.3)));
            }
            for k in 0..6u32 {
                let t = (time * 0.9 + k as f32 * 0.17).fract();
                let mx = fx - 18.0 + ((k * 13) % 28) as f32;
                let my = 232.0 - t * 14.0;
                gfx::ellipse(mx, my, 6.0 + t * 9.0, 2.5 + t * 3.0, fade(rgb(0xe8f6ff), (1.0 - t) * 0.38));
            }
            for i in 0..20u32 {
                let fi = i as f32;
                let t = (time * (0.9 + (i % 4) as f32 * 0.22) + fi * 0.19).fract();
                let y = 254.0 + t * 212.0;
                let cx = dx + 465.0 - t * 115.0 + ((fi * 37.0) % 100.0 - 50.0) * (0.4 + t * 1.4);
                let w = (4.0 + t * 14.0).round();
                gfx::rect(cx.round(), y.round(), w, 2.0, fade(rgb(0xf0fbff), (1.0 - (t - 0.5).abs() * 1.6).clamp(0.0, 0.72)));
            }
        }
    }
}

fn period_icon(p: Period, x: f32, y: f32) {
    match p {
        Period::Day => {
            gfx::circle(x, y, 6.5, rgb(0xc88a20));
            gfx::circle(x, y, 5.5, GOLD);
            gfx::circle(x - 1.5, y - 1.5, 2.0, rgb(0xfff4b0));
        }
        Period::Twilight => {
            gfx::circle(x, y + 2.0, 6.0, rgb(0xff9b54));
            gfx::circle(x - 1.0, y + 1.0, 3.0, rgb(0xffd088));
            gfx::rect(x - 8.0, y + 4.0, 18.0, 4.0, rgb(0xeedcae));
            gfx::rect(x - 7.0, y + 3.0, 16.0, 1.0, rgb(0xb87848));
        }
        Period::Night => {
            gfx::circle(x, y, 6.0, rgb(0x7c8cc0));
            gfx::circle(x + 3.5, y - 2.0, 4.5, rgb(0xeedcae));
        }
    }
}

/// A shop or tackle-box item's model, strictly fitted inside `bx` with `margin` pixels spare.
fn item_art_in_box(slot: Slot, id: &str, bx: (f32, f32, f32, f32), margin: f32, time: f32, live: bool) {
    match slot {
        Slot::Rod => {
            if let Some(r) = gear::rod(id) {
                art::rod_in_box(r, bx, margin);
            }
        }
        Slot::Reel => {
            if let Some(r) = gear::reel(id) {
                art::reel_in_box(r, bx, margin);
            }
        }
        Slot::Line => {
            if let Some(l) = gear::line(id) {
                art::spool_in_box(l, bx, margin);
            }
        }
        Slot::Lure => {
            if let Some(l) = gear::lure(id) {
                let wiggle = if live { (time * 6.0).sin() * 0.08 } else { 0.0 };
                art::lure_in_box(l, bx, margin, wiggle, 0.08);
            }
        }
    }
}

/// Spec rows for the shop's panel: (label, value, or a 0..1 bar).
fn specs(slot: Slot, id: &str) -> Vec<(&'static str, String, Option<f32>)> {
    let mut v = Vec::new();
    match slot {
        Slot::Rod => {
            if let Some(r) = gear::rod(id) {
                v.push((tr("型号", "Model"), r.model.to_string(), None));
                v.push((tr("长度", "Length"), r.length_label(), None));
                v.push((tr("硬度", "Power"), format!("{} {}", r.label, r.action.label()), None));
                v.push((tr("腰力", "Backbone"), String::new(), Some(r.power.stiffness() / 2.5)));
                let kind = match r.style {
                    crate::rod::Style::Lure => tr("路亚", "Lure"),
                    crate::rod::Style::Float => tr("浮漂", "Float"),
                    crate::rod::Style::Fly => tr("飞蝇", "Fly"),
                };
                v.push((tr("类型", "Kind"), kind.to_string(), None));
            }
        }
        Slot::Reel => {
            if let Some(r) = gear::reel(id) {
                let kind = match r.kind {
                    gear::ReelKind::Spin => tr("纺车", "Spinning"),
                    gear::ReelKind::Bait => tr("水滴", "Baitcast"),
                    gear::ReelKind::Round => tr("鼓轮", "Round"),
                    gear::ReelKind::Fly => tr("飞蝇", "Fly"),
                };
                v.push((tr("型号", "Model"), r.model.to_string(), None));
                v.push((tr("类型", "Kind"), kind.to_string(), None));
                v.push((tr("卸力", "Drag"), r.drag_kg.map_or("—".to_string(), |d| format!("{d}kg")), None));
                v.push((tr("速比", "Ratio"), format!("{:.1}:1", r.ratio), None));
                v.push((tr("自重", "Weight"), format!("{}g", r.grams), None));
            }
        }
        Slot::Line => {
            if let Some(l) = gear::line(id) {
                v.push((tr("拉力", "Strength"), String::new(), Some(l.strength / 2.2)));
                v.push((tr("耐磨", "Abrasion"), String::new(), Some(l.abrasion / 2.2)));
                v.push((tr("隐蔽", "Stealth"), String::new(), Some(l.stealth / 1.5)));
                v.push((tr("型号", "Model"), l.model.to_string(), None));
            }
        }
        Slot::Lure => {
            if let Some(l) = gear::lure(id) {
                let kind = match l.buoyancy {
                    crate::rope::Buoyancy::Surface => tr("水面", "Topwater"),
                    crate::rope::Buoyancy::Float => tr("浮水", "Floating"),
                    crate::rope::Buoyancy::Suspend => tr("悬浮", "Suspending"),
                    crate::rope::Buoyancy::SlowSink => tr("缓沉", "Slow sink"),
                    crate::rope::Buoyancy::Sink => tr("沉水", "Sinking"),
                };
                let kind = match l.kind {
                    gear::LureKind::Bait => tr("浮漂钓饵", "Float bait"),
                    gear::LureKind::Fly => tr("毛钩", "Fly"),
                    gear::LureKind::Lure => kind,
                };
                v.push((tr("类型", "Kind"), kind.to_string(), None));
                v.push((tr("重量", "Weight"), format!("{}g", (l.grams * 10.0).round() / 10.0), None));
                v.push((tr("长度", "Length"), format!("{}mm", (l.size_m * 1000.0).round()), None));
                v.push((tr("型号", "Model"), l.model.to_string(), None));
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_save_gets_the_starter_rig_and_the_shop_sorts_owned_first() {
        let app = App::new(Save::default(), None);
        let rig = rig_from(&app.save);
        assert_eq!(rig.rod.id, gear::STARTER[0]);
        assert!(app.save.owns(gear::STARTER[3]));
        let mut app = app;
        app.shop_slot = 3;
        let ids = app.shop_ids();
        assert_eq!(ids[0], gear::STARTER[3]);
    }

    #[test]
    fn equipping_a_float_rod_brings_an_owned_bait() {
        let mut app = App::new(Save::default(), None);
        app.save.owned.push("rod.reedbed45".into());
        app.save.owned.push("lure.worm".into());
        app.equip(Slot::Rod, "rod.reedbed45");
        let rig = rig_from(&app.save);
        assert_eq!((rig.rod.id, rig.lure.id), ("rod.reedbed45", "lure.worm"));
    }

    #[test]
    fn tackle_box_lists_only_owned_gear() {
        let mut app = App::new(Save::default(), None);
        app.shop_owned_only = true;
        for slot in 0..SLOTS.len() {
            app.shop_slot = slot;
            let ids = app.shop_ids();
            assert_eq!(ids.len(), 1);
            assert!(app.save.owns(ids[0]));
        }
    }

    #[test]
    fn hints_stay_hidden_until_needed_and_dismiss_on_input() {
        let mut app = App::new(Save::default(), None);
        let mut c = Controls::new();
        // Title screen starts clean with no fixed button bar.
        app.update(0.5, &mut c);
        assert!(!app.hint_shown && app.hint_alpha < 0.01);
        // After idling past the timeout without input, contextual hint appears.
        for _ in 0..40 {
            app.update(0.1, &mut c);
        }
        assert!(app.hint_shown && app.hint_alpha > 0.5);
        // Entering active fishing shows a first-time cast prompt; once seen, re-entering stays clean.
        app.start_fishing(Spot::Sea);
        app.update(0.1, &mut c);
        assert!(app.hint_shown);
        app.hint_seen |= HintCtx::Cast.bit();
        app.hint_shown = false;
        app.go(Screen::Title);
        app.update(0.1, &mut c);
        assert!(!app.hint_shown);
        app.go(Screen::Fishing);
        app.update(0.1, &mut c);
        assert!(!app.hint_shown);
    }
}
