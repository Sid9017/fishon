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
use crate::gfx::{self, ease_back, ease_out, fade, mix, rgb, shade, Align};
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
            toast: None,
            card: None,
            shake: 0.0,
            a_block: false,
            sounds,
            autopilot: false,
            auto_t: 0.0,
            seconds: 0.0,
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
        self.hour = 5.5 + (self.time * 0.08) % 18.0;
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
                2 => self.go(Screen::Tackle),
                _ => self.set_lang(!text::english()),
            }
        }
    }

    fn spots(&mut self, dt: f32, c: &Controls) {
        if c.nav(Button::Right) {
            self.spot_sel = (self.spot_sel + 1) % 3;
            self.spot_target += 1.0;
            self.sfx(Sfx::Click);
        }
        if c.nav(Button::Left) {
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

    fn pause_items() -> [&'static str; 6] {
        [
            tr("继续钓鱼", "Resume"),
            tr("鱼类图鉴", "Fish Book"),
            tr("渔具店", "Tackle Shop"),
            tr("换个钓点", "Change Spot"),
            tr("English", "中文"),
            tr("回到标题", "Title Screen"),
        ]
    }

    fn fishing(&mut self, dt: f32, c: &Controls) {
        if let Some(sel) = self.paused {
            self.crank.reset();
            let n = 6;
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
                    1 => self.go(Screen::Book),
                    2 => self.go(Screen::Tackle),
                    3 => {
                        self.spot_sel = self.sim.spot.index() as usize;
                        self.go(Screen::Spots)
                    }
                    4 => {
                        self.paused = Some(sel);
                        self.set_lang(!text::english());
                    }
                    5 => self.go(Screen::Title),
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
            let a_down = c.down(Button::A) && !self.a_block;
            let hands = Hands { stick: c.stick(0), a_down, left: c.down(Button::Left), right: c.down(Button::Right) };
            if let Some(t) = self.caster.update(hands, dt) {
                self.sim.throw(t);
                if !self.save.taught {
                    self.save.taught = true;
                    self.save.store();
                }
            } else {
                self.sim.set_load(self.caster.load(), self.caster.aim);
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
                self.sim.throw(crate::cast::Throw { power: 0.75, aim: 0.0, stick: true });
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
    const CARD_W: f32 = 56.0;
    const CARD_H: f32 = 52.0;

    fn card_rect(&self, i: usize) -> (f32, f32, f32, f32) {
        let col = (i % Self::COLS) as f32;
        let row = (i / Self::COLS) as f32;
        (
            12.0 + col * (Self::CARD_W + 4.0),
            46.0 + row * (Self::CARD_H + 4.0) - self.book_scroll,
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
        let row = (self.book_sel / cols) as f32 * (Self::CARD_H + 4.0);
        let target =
            (row - (Self::CARD_H + 4.0)).clamp(0.0, (n.div_ceil(cols) as f32 * (Self::CARD_H + 4.0) - 164.0).max(0.0));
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
        // Owned first in catalogue order, then the rest by price.
        ids.sort_by_key(|id| (!self.save.owns(id), if self.save.owns(id) { 0 } else { gear::price(id) }));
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
        let row = (self.shop_sel / 3) as f32 * 58.0;
        let target_scroll = (row - 58.0).clamp(0.0, ((ids.len() as f32 / 3.0).ceil() * 58.0 - 174.0).max(0.0));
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
            let w = gfx::measure(&t.text, 1.0) + 16.0;
            // Keep toasts clear of top HUD/meters during fishing and clear of the bottom buy button in menus.
            let base_y = if self.screen == Screen::Fishing { 196.0 } else { 20.0 };
            let slide = (1.0 - ease_out(t.t * 4.0)) * 8.0;
            let y = if self.screen == Screen::Fishing { base_y + slide } else { base_y - slide };
            gfx::bevel(160.0 - w / 2.0, y, w, 18.0, fade(PANEL, a * 0.92), fade(t.color, a));
            gfx::text(&t.text, 160.0, y + 1.0, 1.0, fade(CREAM, a), Align::Center);
        }
    }

    fn hint(&self, items: &[(&str, &str)], c: &Controls) {
        let (left, _, right, _) = gfx::edges();
        gfx::rect(left, 224.0, right - left, 16.0, fade(rgb(0x0a1018), 0.72));
        let mut x = 8.0;
        for (key, what) in items {
            let key = match *key {
                "A" => c.label(Button::A),
                "B" => c.label(Button::B),
                k => k,
            };
            let tiny = key.chars().all(|ch| ch == ' ' || ch.is_ascii_alphanumeric());
            let kw = if tiny { gfx::tiny_width(key, 1.0) } else { gfx::measure(key, 1.0) } + 6.0;
            gfx::panel(x, 227.0, kw, 11.0, CREAM);
            if tiny {
                gfx::tiny(key, x + 3.0, 229.0, 1.0, INK, Align::Left);
            } else {
                gfx::text(key, x + 3.0, 224.0, 1.0, INK, Align::Left);
            }
            x += kw + 3.0;
            x += gfx::text(what, x, 224.0, 1.0, CREAM, Align::Left) + 9.0;
        }
    }

    fn draw_title(&self, cam: &Camera, l: &sky::Light, c: &Controls) {
        scene::draw_world(Spot::Sea, cam, l, self.time);
        // A fish leaping across the bay now and then.
        let cycle = self.time % 7.0;
        if cycle < 1.2 {
            let u = cycle / 1.2;
            let s = &fish::SPECIES[11];
            let x = 70.0 + u * 70.0;
            let y = 150.0 - (u * std::f32::consts::PI).sin() * 40.0;
            art::fish_heading(s, x, y, 0.7, (u - 0.5) * 1.6, self.time * 14.0, (self.time * 10.0).sin() * 2.5, None);
            if u > 0.85 || u < 0.15 {
                gfx::ring(if u < 0.5 { 70.0 } else { 140.0 }, 150.0, 6.0, 2.0, l.foam);
            }
        }
        scene::draw_foreground(Spot::Sea, l, self.time);
        let bob = (self.time * 1.6).sin() * 2.0;
        art::title_logo(160.0, 26.0 + bob.round(), self.time);
        let items = Self::title_items();
        let (bx, by, bw) = (110.0, 120.0, 100.0);
        gfx::bevel(bx, by, bw, 8.0 + items.len() as f32 * 18.0, fade(PANEL, 0.88), DARKWOOD);
        let sel_y = (by + 4.0 + self.menu_pos * 18.0).round();
        gfx::panel(bx + 4.0, sel_y, bw - 8.0, 17.0, CREAM);
        let off = ((self.time * 6.0).sin() > 0.0) as i32 as f32;
        gfx::tri(
            (bx + 8.0 + off, sel_y + 4.0),
            (bx + 8.0 + off, sel_y + 12.0),
            (bx + 12.0 + off, sel_y + 8.0),
            DARKWOOD,
        );
        for (i, it) in items.iter().enumerate() {
            let y = by + 4.0 + i as f32 * 18.0;
            gfx::text(it, 160.0, y, 1.0, if i == self.menu { DARKWOOD } else { CREAM }, Align::Center);
        }
        self.hint(&[("A", tr("确定", "Choose")), ("O", tr("切换语言", "Language"))], c);
    }

    fn draw_spots(&self, l: &sky::Light, c: &Controls) {
        let (left, _, right, _) = gfx::edges();
        gfx::bands(left, 0.0, right - left, 240.0, rgb(0x16324a), rgb(0x0b1622), 6);
        gfx::text_shadow(tr("选择钓点", "Choose a Spot"), 160.0, 8.0, 1.0, CREAM, INK, Align::Center);
        let light = sky::light(9.0 + 0.0 * l.hour, 0.0, 1);

        // Compute wrapped horizontal offset in [-1.5, 1.5] and draw side cards before the focused centre card.
        let mut order: [(usize, f32); 3] = std::array::from_fn(|i| {
            let mut d = (i as f32 - self.spot_pos).rem_euclid(3.0);
            if d > 1.5 {
                d -= 3.0;
            }
            (i, d)
        });
        order.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));

        for (i, d) in order {
            let spot = SPOTS[i];
            let focus = (1.0 - d.abs()).clamp(0.0, 1.0);
            let w = (116.0 + (184.0 - 116.0) * focus).round();
            let h = (80.0 + (126.0 - 80.0) * focus).round();
            let lift = if focus > 0.7 { (self.time * 3.0).sin() * 2.0 * focus } else { 0.0 };
            let cx = (160.0 + d * 164.0).round();
            let cy = (98.0 - focus * 3.0 - lift).round();
            let (x, y) = ((cx - w / 2.0).round(), (cy - h / 2.0).round());

            let border = if focus > 0.65 { GOLD } else { DARKWOOD };
            gfx::bevel(x - 3.0, y - 3.0, w + 6.0, h + 6.0, border, INK);
            gfx::clip(x, y, w, h);
            scene::draw_postcard(spot, x, y, w, h, &light, self.time);
            if focus < 0.99 {
                gfx::rect(x, y, w, h, fade(INK, (1.0 - focus) * 0.45));
            }
            gfx::unclip();
        }

        // Subtle animated left/right carousel arrows beside the centre card.
        let nudge = ((self.time * 4.0).sin() * 1.5).round();
        let ay = 95.0;
        for (dir, base_x) in [(-1.0f32, 56.0 - nudge), (1.0f32, 264.0 + nudge)] {
            gfx::tri((base_x + dir * 6.0, ay), (base_x - dir * 2.0, ay - 7.0), (base_x - dir * 2.0, ay + 7.0), INK);
            gfx::tri((base_x + dir * 4.0, ay), (base_x - dir * 1.0, ay - 5.0), (base_x - dir * 1.0, ay + 5.0), GOLD);
        }

        // Selected spot title, collection count, and 3-dot carousel indicator.
        let spot = SPOTS[self.spot_sel];
        let caught = fish::at(spot).filter(|s| self.save.fish.get(s.id).is_some_and(|r| r.count > 0)).count();
        let total = fish::at(spot).count();
        let name = spot.name();
        for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (2.0, 2.0)] {
            gfx::text(name, 160.0 + dx, 163.0 + dy, 2.0, INK, Align::Center);
        }
        gfx::text(name, 160.0, 163.0, 2.0, GOLD, Align::Center);
        gfx::tiny(&format!("{caught}/{total}"), 160.0, 195.0, 1.0, CREAM, Align::Center);

        for i in 0..3 {
            let px = 160.0 + (i as f32 - 1.0) * 12.0;
            let py = 211.0;
            if i == self.spot_sel {
                gfx::rect(px - 3.0, py - 3.0, 7.0, 7.0, INK);
                gfx::rect(px - 2.0, py - 2.0, 5.0, 5.0, GOLD);
            } else {
                gfx::rect(px - 2.0, py - 2.0, 5.0, 5.0, INK);
                gfx::rect(px - 1.0, py - 1.0, 3.0, 3.0, MUTED);
            }
        }

        self.hint(&[("←→", tr("选择", "Choose")), ("A", tr("出发", "Go")), ("B", tr("返回", "Back"))], c);
    }

    fn draw_fishing(&self, cam: &Camera, l: &sky::Light, c: &Controls) {
        let spot = self.sim.spot;
        scene::draw_world(spot, cam, l, self.time);
        draw::tackle(&self.sim, cam, l, self.time);
        draw::line(&self.sim, cam, l);
        scene::draw_foreground(spot, l, self.time);
        draw::rod(&self.sim, cam, l);
        // The top bar: spot, clock and weather on the left, coins on the right (no boxes).
        let name = spot.name();
        gfx::text_shadow(name, 8.0, 5.0, 1.0, CREAM, INK, Align::Left);
        let clock_x = 8.0 + gfx::measure(name, 1.0) + 8.0;
        let clock = sky::clock(self.hour);
        gfx::tiny(&clock, clock_x + 1.0, 11.0, 1.0, INK, Align::Left);
        gfx::tiny(&clock, clock_x, 10.0, 1.0, CREAM, Align::Left);
        let weather_x = clock_x + gfx::tiny_width(&clock, 1.0) + 6.0;
        weather_icon(l, weather_x, 6.0, self.time);
        coins(self.save.coins, 314.0, 5.0);
        let state = self.sim.state;
        if state == State::Fight {
            draw::balance(&self.sim, (self.time * 8.0) as i32 % 2 == 0);
            draw::meters(&self.sim, 248.0, 28.0);
        }
        if matches!(state, State::Aiming | State::Ready | State::Retrieved) {
            self.draw_aim(cam, l);
        }
        if state == State::Waiting && self.sim.elapsed < 2.5 && self.sim.range > 0.0 {
            let a = (2.5 - self.sim.elapsed).min(1.0);
            gfx::text_outline(
                &format!("{:.1} m", self.sim.range),
                160.0,
                92.0 - self.sim.elapsed * 6.0,
                1.0,
                fade(CREAM, a),
                fade(INK, a),
                Align::Center,
            );
        }
        if state == State::Waiting {
            if let Some(line) = &self.sim.line {
                let depth = (-line.end().y).max(0.0);
                gfx::tiny(&format!("{:.1}m", line.paid), 316.0, 22.0, 1.0, CREAM, Align::Right);
                if depth > 0.05 {
                    gfx::tiny(&format!("-{depth:.1}m"), 316.0, 31.0, 1.0, rgb(0x91dfec), Align::Right);
                }
            }
        }
        if !self.save.taught && matches!(state, State::Ready | State::Aiming) {
            self.draw_tutorial();
        }
        match state {
            State::Ready | State::Retrieved | State::Aiming => self.hint(
                &[
                    ("L", tr("后拉前推抛竿", "Cast")),
                    ("A", tr("蓄力", "Gauge")),
                    ("X", tr("图鉴", "Book")),
                    ("Y", tr("渔具", "Shop")),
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
        let reach = 4.0 + load * 10.0;
        for k in 0..6 {
            let d = 3.0 + k as f32 * reach / 6.0;
            let p = crate::rope::V3::new(crate::rod::BUTT.0 + aim.sin() * d, 0.0, crate::rod::BUTT.1 + aim.cos() * d);
            if let Some((x, y, _)) = cam.project(p) {
                let on = ((self.time * 4.0 - k as f32 * 0.5).sin() > 0.0) as i32 as f32;
                gfx::rect(x - 1.0, y, 2.0 + on, 1.0, fade(l.foam, 0.5 + load * 0.5));
            }
        }
        if let Some(g) = self.caster.gauge() {
            let (x, y, h) = (292.0, 96.0, 70.0);
            gfx::bevel(x - 3.0, y - 3.0, 14.0, h + 6.0, INK, DARKWOOD);
            let fill = (g * h).round();
            let c = mix(GREEN, RED, g);
            gfx::rect(x, y + h - fill, 8.0, fill, c);
            gfx::rect(x, y + h - fill, 8.0, 1.0, shade(c, 1.4));
            gfx::tiny("PWR", x + 4.0, y + h + 6.0, 1.0, CREAM, Align::Center);
        }
    }

    fn draw_tutorial(&self) {
        let (x, y) = (160.0, 150.0);
        gfx::bevel(x - 80.0, y - 26.0, 160.0, 52.0, fade(PANEL, 0.9), GOLD);
        // The stick moving back and flicking forward.
        let u = (self.time * 0.8).fract();
        let k = if u < 0.5 {
            ease_out(u * 2.0) * 8.0
        } else if u < 0.62 {
            8.0 - ease_out((u - 0.5) / 0.12) * 16.0
        } else {
            -8.0 * (1.0 - (u - 0.62) / 0.38)
        };
        gfx::circle(x - 56.0, y, 10.0, INK);
        gfx::circle(x - 56.0, y, 9.0, rgb(0x3a4048));
        gfx::circle(x - 56.0, y + k, 5.0, CREAM);
        gfx::circle(x - 57.0, y + k - 1.0, 2.0, rgb(0xFFFFFF));
        gfx::text(tr("摇杆往后拉", "Pull the stick back,"), x - 40.0, y - 21.0, 1.0, CREAM, Align::Left);
        gfx::text(tr("再快速往前推", "flick it forward:"), x - 40.0, y - 6.0, 1.0, CREAM, Align::Left);
        gfx::text(tr("越快抛得越远", "faster flies further"), x - 40.0, y + 9.0, 1.0, GOLD, Align::Left);
    }

    fn draw_card(&self, l: &sky::Light, c: &Controls) {
        let Some(haul) = &self.sim.haul else { return };
        let t = self.sim.landing_clock;
        let rise = ease_back(t * 2.2);
        let (w, h) = (232.0, 164.0);
        let x = 160.0 - w / 2.0;
        let y = 30.0 + (1.0 - rise) * 200.0;
        gfx::bevel(x - 2.0, y - 2.0, w + 4.0, h + 4.0, DARKWOOD, INK);
        gfx::bevel(x + 2.0, y + 2.0, w - 4.0, h - 4.0, rgb(0xe9d2a0), rgb(0xa47c4c));
        let (surface, deep) = scene::water_colors(self.sim.spot, l);
        gfx::bands(x + 8.0, y + 24.0, w - 16.0, 70.0, mix(surface, rgb(0xFFFFFF), 0.15), deep, 4);
        gfx::frame(x + 8.0, y + 24.0, w - 16.0, 70.0, 1.0, rgb(0x6a4a2a));
        for k in 0..5 {
            let bx = x + 20.0 + ((k * 47) % 190) as f32;
            let by = y + 88.0 - ((self.time * 18.0 + k as f32 * 13.0) % 60.0);
            gfx::ring(bx, by, 1.5, 1.5, fade(rgb(0xFFFFFF), 0.5));
        }
        let (name, sub) = match haul {
            Haul::Fish { species, kg, cm } => {
                // As large as the window allows, flopping included, then smaller for small fish.
                let frame = (x + 8.0, y + 24.0, w - 16.0, 70.0);
                let (_, _, full) = art::fit_fish(species, frame, 6.0, 4.0, 3.6);
                let (fx, fy, s) = art::fit_fish(species, frame, 6.0, 4.0, full * (cm / 80.0).clamp(0.45, 1.0));
                let flop = (t * 10.0).sin() * 4.0 * (1.0 - (t / 1.5).min(1.0));
                art::fish(species, fx, fy, s, 0.0, t * 6.0, flop, None);
                (species.name(), format!("{} · {}", text::length(*cm), text::weight(*kg)))
            }
            Haul::Junk { junk } => {
                art::junk(junk.id, 160.0, y + 58.0, 2.0, (t * 3.0).sin() * 0.2);
                (tr(junk.zh, junk.en), tr("不是鱼……", "Not a fish…").to_string())
            }
        };
        gfx::text(tr("钓到了！", "Caught!"), x + 10.0, y + 5.0, 1.0, rgb(0x6a4a2a), Align::Left);
        gfx::text(name, 160.0, y + 96.0, 2.0, rgb(0x3a2a1a), Align::Center);
        gfx::text(&sub, 160.0, y + 126.0, 1.0, rgb(0x6a4a2a), Align::Center);
        if let Some((new, best, value)) = self.card {
            coins_inline(value, 160.0, y + 144.0, t);
            if new && t > 0.5 {
                let s = ease_back((t - 0.5) * 3.0);
                let (sx, sy) = (x + w - 32.0, y + 13.0);
                gfx::bevel(sx - 22.0 * s, sy - 8.0 * s, 44.0 * s, 16.0 * s, RED, rgb(0x7a1a10));
                if s > 0.8 {
                    gfx::text(tr("新发现", "NEW!"), sx, sy - 8.0, 1.0, CREAM, Align::Center);
                }
            } else if best && t > 0.5 {
                gfx::bevel(x + w - 58.0, y + 5.0, 50.0, 16.0, GOLD, rgb(0x7a5a10));
                gfx::text(tr("新纪录", "Record!"), x + w - 33.0, y + 5.0, 1.0, INK, Align::Center);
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
        gfx::dither(left, 0.0, right - left, 240.0, rgb(0x05070c), 2);
        let items = Self::pause_items();
        let (w, h) = (130.0, 24.0 + items.len() as f32 * 18.0);
        let (x, y) = (160.0 - w / 2.0, 120.0 - h / 2.0);
        gfx::bevel(x, y, w, h, PANEL, DARKWOOD);
        gfx::text(tr("暂停", "Paused"), 160.0, y + 3.0, 1.0, GOLD, Align::Center);
        let sel_y = (y + 20.0 + self.pause_pos * 18.0).round();
        gfx::panel(x + 4.0, sel_y, w - 8.0, 17.0, CREAM);
        for (i, it) in items.iter().enumerate() {
            let yy = y + 20.0 + i as f32 * 18.0;
            gfx::text(it, 160.0, yy, 1.0, if i == sel { DARKWOOD } else { CREAM }, Align::Center);
        }
    }

    // ---- Book drawing -------------------------------------------------------------------------

    fn book_bg(&self) {
        let (left, _, right, _) = gfx::edges();
        // Wood planks, as the H106 inventory.
        for row in 0..9 {
            let y = row as f32 * 27.0;
            let tone = [0x79512e, 0x744d2b, 0x6f4a29, 0x7a522f][row % 4];
            gfx::rect(left, y, right - left, 27.0, rgb(tone));
            gfx::rect(left, y + 25.0, right - left, 2.0, rgb(0x5a3a20));
            for k in 0..4 {
                let gx = left + ((k * 83 + row * 47) % 330) as f32;
                gfx::rect(gx, y + 8.0 + (k % 3) as f32 * 5.0, 20.0, 1.0, rgb(0x6a4425));
            }
        }
    }

    fn tabs(&self, labels: &[&str], sel: usize, sel_pos: f32, x: f32, y: f32, w: f32) {
        let n = labels.len() as f32;
        let tw = w / n;
        gfx::panel(x, y, w, 18.0, DARKWOOD);
        let hi_x = (x + sel_pos * tw + 2.0).round();
        gfx::panel(hi_x, y + 2.0, (tw - 4.0).round(), 14.0, CREAM);
        for (i, lab) in labels.iter().enumerate() {
            let tx = x + i as f32 * tw;
            gfx::text(lab, tx + tw / 2.0, y + 1.0, 1.0, if i == sel { DARKWOOD } else { CREAM }, Align::Center);
        }
        gfx::tiny("L1", x - 4.0, y + 6.0, 1.0, CREAM, Align::Right);
        gfx::tiny("R1", x + w + 4.0, y + 6.0, 1.0, CREAM, Align::Left);
    }

    fn known(&self, s: &Species) -> bool {
        self.save.fish.get(s.id).is_some_and(|r| r.count > 0)
    }

    fn draw_book(&self, l: &sky::Light, c: &Controls) {
        self.book_bg();
        let list = self.book_list();
        let caught = list.iter().filter(|s| self.known(s)).count();
        gfx::text_shadow(tr("鱼类图鉴", "Fish Book"), 12.0, 4.0, 1.0, CREAM, INK, Align::Left);
        gfx::tiny(&format!("{caught}/{}", list.len()), 308.0, 9.0, 1.0, CREAM, Align::Right);
        let names = [tr("海湾", "Bay"), tr("芦苇湿地", "Wetland"), tr("山间溪流", "Stream")];
        self.tabs(&names, self.book_spot.index() as usize, self.book_tab_pos, 46.0, 22.0, 228.0);
        let water = scene::water_colors(self.book_spot, &sky::light(10.0, 0.0, 1));
        let (left, _, right, _) = gfx::edges();
        gfx::clip(left, 44.0, right - left, 164.0);
        for (i, s) in list.iter().enumerate() {
            let (x, y, w, h) = self.card_rect(i);
            if y + h < 44.0 || y > 222.0 {
                continue;
            }
            let sel = i == self.book_sel;
            let known = self.known(s);
            gfx::bevel(x, y, w, h, if known { mix(water.0, water.1, 0.4) } else { rgb(0x2a2319) }, rgb(0x3a2a18));
            // The fish fits above the stars, tail sway included.
            let (fx, fy, sc) = art::fit_fish(s, (x + 1.0, y + 1.0, w - 2.0, h - 12.0), 2.0, 0.0, 1.1);
            let sway = if sel { self.time * 8.0 } else { 0.0 };
            if known {
                art::fish(s, fx, fy, sc, 0.0, sway, 0.0, None);
                let n = self.save.fish[s.id].count;
                gfx::tiny(&format!("{n}"), x + w - 4.0, y + h - 10.0, 1.0, CREAM, Align::Right);
            } else {
                art::shadow(s, fx, fy, sc, 0.0, 0.0, rgb(0x15110c));
                gfx::tiny("?", x + w / 2.0, y + (h - 12.0) / 2.0 - 3.0, 1.0, rgb(0x5a4a38), Align::Center);
            }
            stars(s.rarity(), x + 4.0, y + h - 9.0, known);
        }
        let cx = (12.0 + self.book_cursor.0 * (Self::CARD_W + 4.0)).round();
        let cy = (46.0 + self.book_cursor.1 * (Self::CARD_H + 4.0) - self.book_scroll).round();
        let pulse = ((self.time * 5.0).sin() > 0.0) as i32 as f32;
        gfx::frame(cx, cy, Self::CARD_W, Self::CARD_H, 1.0, GOLD);
        gfx::frame(
            cx - 1.0 - pulse,
            cy - 1.0 - pulse,
            Self::CARD_W + 2.0 + 2.0 * pulse,
            Self::CARD_H + 2.0 + 2.0 * pulse,
            1.0,
            CREAM,
        );
        gfx::unclip();
        gfx::rect(left, 40.0, right - left, 4.0, rgb(0x5a3a20));
        let sel = list[self.book_sel];
        let name = if self.known(sel) { sel.name() } else { "？？？" };
        gfx::rect(left, 208.0, right - left, 16.0, fade(rgb(0x2a1a0c), 0.85));
        gfx::text(name, 12.0, 208.0, 1.0, CREAM, Align::Left);
        if let Some(p) = &self.page {
            self.draw_page(p, list[p.index], c);
        } else {
            self.hint(&[("A", tr("打开", "Open")), ("L1 R1", tr("换钓点", "Spot")), ("B", tr("返回", "Back"))], c);
        }
        let _ = l;
    }

    fn draw_page(&self, p: &Page, s: &'static Species, c: &Controls) {
        let (left, _, right, _) = gfx::edges();
        let full = (8.0, 6.0, 304.0, 214.0);
        // The open and close zoom from the card.
        let k = if p.closing { 1.0 - ease_out(p.t / 0.25) } else { ease_back(p.t / 0.32) };
        let lerp = |a: f32, b: f32| a + (b - a) * k;
        let (x, y, w, h) =
            (lerp(p.from.0, full.0), lerp(p.from.1, full.1), lerp(p.from.2, full.2), lerp(p.from.3, full.3));
        let dim = if p.closing { 1.0 - p.t / 0.25 } else { (p.t / 0.2).min(1.0) };
        if dim > 0.3 {
            gfx::dither(left, 0.0, right - left, 240.0, rgb(0x05070c), if dim > 0.7 { 2 } else { 1 });
        }
        gfx::bevel(x - 2.0, y - 2.0, w + 4.0, h + 4.0, DARKWOOD, INK);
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
        gfx::text(name, x + 10.0, y + 4.0, 1.0, ink, Align::Left);
        let other = if text::english() { s.zh } else { s.en };
        if known {
            gfx::text(other, x + 16.0 + gfx::measure(name, 1.0), y + 4.0, 1.0, soft, Align::Left);
        }
        stars(s.rarity(), x + w - 46.0, y + 8.0, true);
        gfx::rect(x + 8.0, y + 21.0, w - 16.0, 1.0, rgb(0xb8986a));
        // The illustration: its water, light rays, the fish swimming in.
        let (ix, iy, iw, ih) = (x + 8.0, y + 25.0, 176.0, 90.0);
        let water = scene::water_colors(s.spot, &sky::light(10.0, 0.0, 1));
        gfx::bands(ix, iy, iw, ih, mix(water.0, rgb(0xFFFFFF), 0.18), water.1, 5);
        for r in 0..3 {
            let rx = ix + 30.0 + r as f32 * 52.0 + (self.time * 4.0 + r as f32).sin() * 4.0;
            gfx::quad(
                [(rx, iy), (rx + 8.0, iy), (rx + 26.0, iy + ih), (rx + 12.0, iy + ih)],
                fade(rgb(0xFFFFFF), 0.08),
            );
        }
        // Weed and stones on the bed.
        for k in 0..7 {
            let bx = ix + 6.0 + k as f32 * 26.0;
            let tall = 10.0 + ((k * 7) % 5) as f32 * 4.0;
            let sway = (self.time * 1.5 + k as f32).sin() * 2.0;
            gfx::ribbon(
                &[(bx, iy + ih), (bx + sway * 0.5, iy + ih - tall * 0.5), (bx + sway, iy + ih - tall)],
                2.0,
                1.0,
                mix(rgb(0x3e7a3a), water.1, 0.3),
            );
            if k < 6 {
                gfx::ellipse(bx + 12.0, iy + ih - 4.0, 5.0, 2.0, mix(rgb(0x6a6a5a), water.1, 0.4));
            }
        }
        for k in 0..6 {
            let bx = ix + 12.0 + ((k * 61) % 150) as f32;
            let by = iy + ih - 4.0 - ((self.time * 14.0 + k as f32 * 15.0) % (ih - 8.0));
            gfx::ring(bx, by, 1.0 + (k % 2) as f32, 1.0 + (k % 2) as f32, fade(rgb(0xFFFFFF), 0.45));
        }
        // The fish grows into the frame and drifts in the space it leaves, never past the frame.
        let swim = reveal(0.05);
        let flex = 1.5;
        let frame = (ix, iy, iw, ih);
        let (_, _, full) = art::fit_fish(s, frame, 6.0, flex, 4.0);
        let (fx, fy, size) = art::fit_fish(s, frame, 6.0, flex, full * (0.6 + 0.4 * swim));
        let (l, t, r, b) = art::fish_bounds(s, flex);
        let slack_x = ((iw - 12.0 - 2.0 - (r - l) * size) / 2.0).max(0.0);
        let slack_y = ((ih - 12.0 - 2.0 - (b - t) * size) / 2.0).max(0.0);
        let fx = fx + (self.time * 0.5).sin() * slack_x.min(10.0);
        let fy = fy + (self.time * 1.3).sin() * slack_y.min(2.0);
        if known {
            art::fish(s, fx, fy, size, 0.0, self.time * 5.0, (self.time * 2.0).sin() * flex, None);
        } else {
            art::shadow(s, fx, fy, size, 0.0, self.time * 5.0, mix(water.1, rgb(0x000000), 0.5));
        }
        gfx::frame(ix, iy, iw, ih, 1.0, rgb(0x6a4a2a));
        // Facts beside the illustration.
        let (rx, ry) = (x + 192.0, y + 26.0);
        let a = reveal(0.1);
        for (row, (label, value, icon)) in facts(s).iter().enumerate() {
            let yy = ry + row as f32 * 18.0 + (1.0 - a) * 6.0;
            gfx::text(label, rx, yy, 1.0, fade(soft, a), Align::Left);
            gfx::text(value, x + w - 10.0, yy, 1.0, fade(ink, a), Align::Right);
            if *icon {
                period_icon(s.period, x + w - 16.0 - gfx::measure(value, 1.0), yy + 6.0);
            }
        }
        // Tabs and their content.
        let tabs = [tr("记录", "Record"), tr("习性", "Habits"), tr("笔记", "Notes")];
        let (tx, ty, tw) = (x + 8.0, y + 120.0, w - 16.0);
        for i in 0..tabs.len() {
            gfx::panel(tx + i as f32 * 62.0, ty, 58.0, 16.0, rgb(0xd8c08a));
        }
        gfx::panel((tx + p.tab_pos * 62.0).round(), ty, 58.0, 16.0, rgb(0x6a4a2a));
        for (i, label) in tabs.iter().enumerate() {
            let bx = tx + i as f32 * 62.0;
            let on = i == p.tab;
            gfx::text(label, bx + 29.0, ty, 1.0, if on { CREAM } else { soft }, Align::Center);
        }
        gfx::rect(tx, ty + 16.0, tw, 1.0, rgb(0x6a4a2a));
        let (cx, cy) = (tx + 2.0, ty + 22.0 + (1.0 - ease_out(p.tab_t)) * 8.0);
        let ca = ease_out(p.tab_t) * reveal(0.15);
        let col = fade(ink, ca);
        let soft_a = fade(soft, ca);
        match p.tab {
            0 => {
                if let Some(r) = self.save.fish.get(s.id).filter(|r| r.count > 0) {
                    // Three columns: length at the left, weight in the middle, count against the right edge.
                    let (len, kg, n) = (text::length(r.best_cm), text::weight(r.best_kg), format!("×{}", r.count));
                    let right = tx + tw - 4.0;
                    let mid = cx + 100.0;
                    let fits = |k: f32| {
                        gfx::measure(&len, k) + 8.0 <= mid - cx
                            && mid + gfx::measure(&kg, k) + 8.0 <= right - gfx::measure(&n, k)
                    };
                    let k = if fits(2.0) { 2.0 } else { 1.0 };
                    let vy = if k == 2.0 { cy + 14.0 } else { cy + 20.0 };
                    gfx::text(tr("最长", "Longest"), cx, cy, 1.0, soft_a, Align::Left);
                    gfx::text(&len, cx, vy, k, col, Align::Left);
                    gfx::text(tr("最重", "Heaviest"), mid, cy, 1.0, soft_a, Align::Left);
                    gfx::text(&kg, mid, vy, k, col, Align::Left);
                    gfx::text(tr("钓获", "Caught"), right, cy, 1.0, soft_a, Align::Right);
                    gfx::text(&n, right, vy, k, col, Align::Right);
                    let first = format!(
                        "{} {} · {}",
                        tr("首次：", "First:"),
                        text::day(r.first_day.max(1)),
                        Spot::from_index(r.spot).name()
                    );
                    gfx::text(&first, cx, cy + 52.0, 1.0, soft_a, Align::Left);
                    // A ruler: the record against the largest the species grows.
                    let max = s.cm(s.max_kg);
                    let rw = (r.best_cm / max).clamp(0.05, 1.0) * (tw - 8.0);
                    gfx::rect(cx, cy + 47.0, tw - 8.0, 2.0, fade(rgb(0xd8c08a), ca));
                    for k in 0..=10 {
                        gfx::rect(
                            cx + k as f32 * (tw - 8.0) / 10.0,
                            cy + 45.0,
                            1.0,
                            if k % 5 == 0 { 4.0 } else { 2.0 },
                            fade(soft, ca),
                        );
                    }
                    gfx::rect(cx, cy + 47.0, rw * ease_out(p.tab_t), 2.0, fade(GOLD, ca));
                } else {
                    gfx::text(tr("还没有钓到过。", "Not caught yet."), cx, cy, 1.0, col, Align::Left);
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
                    gfx::paragraph(&hint, cx, cy + 18.0, tw - 8.0, 15.0, soft_a);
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
                    let col_x = cx + (i / 3) as f32 * 144.0;
                    let yy = cy + (i % 3) as f32 * 16.0;
                    gfx::text(lab, col_x, yy, 1.0, soft_a, Align::Left);
                    let bx = col_x + 40.0;
                    gfx::rect(bx, yy + 6.0, 90.0, 5.0, fade(rgb(0xd8c08a), ca));
                    let grow = ease_out((p.tab_t * 1.4 - i as f32 * 0.08).clamp(0.0, 1.0));
                    let fill = (v / 100.0 * 88.0 * grow).round();
                    let c = mix(GREEN, RED, v / 100.0);
                    gfx::rect(bx + 1.0, yy + 7.0, fill, 3.0, fade(c, ca));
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
                gfx::text(&line, cx, cy + 50.0, 1.0, col, Align::Left);
            }
            _ => {
                if known {
                    // The Latin name, then the note: at most three lines (FISHON_CHECK_TEXT=1 measures them).
                    gfx::text(s.latin, cx, cy - 2.0, 1.0, fade(soft, ca), Align::Left);
                    gfx::paragraph(s.note(), cx, cy + 14.0, tw - 8.0, 14.0, col);
                } else {
                    gfx::text(tr("钓到后解锁笔记。", "Catch one to unlock its notes."), cx, cy, 1.0, col, Align::Left);
                }
            }
        }
        // Turning to a neighbour: a sheet of paper wipes across the page, inside its border.
        if p.flip_t < 1.0 {
            let cover = ((1.0 - ease_out(p.flip_t)) * (w - 8.0)).round();
            let wx = if p.flip > 0.0 { x + w - 4.0 - cover } else { x + 4.0 };
            gfx::rect(wx, y + 3.0, cover, h - 6.0, rgb(0xeedcae));
            let edge = if p.flip > 0.0 { wx } else { wx + cover - 1.0 };
            gfx::rect(edge, y + 3.0, 1.0, h - 6.0, rgb(0xb8986a));
        }
        let _ = c;
        let (_, _, _, _) = (left, right, 0, 0);
        self.hint(&[("←→", tr("翻页", "Turn")), ("↑↓", tr("分页", "Tab")), ("B", tr("合上", "Close"))], c);
    }

    // ---- Tackle drawing -------------------------------------------------------------------------

    fn draw_tackle(&self, _l: &sky::Light, c: &Controls) {
        self.book_bg();
        gfx::text_shadow(tr("渔具店", "Tackle Shop"), 12.0, 4.0, 1.0, CREAM, INK, Align::Left);
        coins(self.save.coins, 316.0, 3.0);
        let labels: Vec<&str> = SLOTS.iter().map(|s| s.name()).collect();
        self.tabs(&labels, self.shop_slot, self.shop_tab_pos, 68.0, 22.0, 184.0);
        let ids = self.shop_ids();
        let slot = SLOTS[self.shop_slot];
        let rod = self.rig_rod();
        let equipped = self.save.equipped(slot.key());
        let (left, _, _, _) = gfx::edges();
        gfx::clip(left, 44.0, 204.0 - left, 180.0);
        for (i, id) in ids.iter().enumerate() {
            let col = (i % 3) as f32;
            let row = (i / 3) as f32;
            let (x, y, w, h) = (10.0 + col * 64.0, 46.0 + row * 58.0 - self.shop_scroll, 60.0, 54.0);
            if y + h < 44.0 || y > 222.0 {
                continue;
            }
            let sel = i == self.shop_sel;
            let owned = self.save.owns(id);
            let fits = slot == Slot::Rod || gear::fits(rod, id);
            gfx::bevel(x, y, w, h, if owned { rgb(0x3a2e20) } else { rgb(0x2a2319) }, rgb(0x3a2a18));
            item_art(slot, id, x + w / 2.0, y + h / 2.0 - 3.0, 0.62, self.time, sel);
            if Some(*id) == equipped {
                gfx::rect(x + 4.0, y + 4.0, 7.0, 7.0, GREEN);
                gfx::rect(x + 6.0, y + 6.0, 3.0, 3.0, rgb(0xFFFFFF));
            }
            if !owned {
                gfx::rect(x + 3.0, y + h - 13.0, w - 6.0, 10.0, rgb(0x302b25));
                gfx::circle(x + 9.0, y + h - 8.0, 3.0, GOLD);
                gfx::tiny(&text::coins(gear::price(id)), x + w - 5.0, y + h - 11.0, 1.0, GOLD, Align::Right);
            } else if !fits {
                gfx::rect(x + 3.0, y + h - 13.0, w - 6.0, 10.0, rgb(0x5a2a20));
                gfx::tiny("NOT FIT", x + w / 2.0, y + h - 11.0, 1.0, CREAM, Align::Center);
            }
        }
        let cx = (10.0 + self.shop_cursor.0 * 64.0).round();
        let cy = (46.0 + self.shop_cursor.1 * 58.0 - self.shop_scroll).round();
        gfx::frame(cx, cy, 60.0, 54.0, 1.0, GOLD);
        gfx::frame(cx - 1.0, cy - 1.0, 62.0, 56.0, 1.0, CREAM);
        gfx::unclip();
        gfx::rect(left, 40.0, 204.0 - left, 4.0, rgb(0x5a3a20));
        // The detail panel.
        let id = ids[self.shop_sel];
        let (px, py, pw, ph) = (206.0, 44.0, 106.0, 178.0);
        gfx::bevel(px, py, pw, ph, rgb(0xeedcae), rgb(0xa47c4c));
        gfx::bands(px + 4.0, py + 4.0, pw - 8.0, 50.0, rgb(0x3a5068), rgb(0x1c2a3a), 3);
        item_art(
            slot,
            id,
            px + pw / 2.0,
            py + 29.0,
            if matches!(slot, Slot::Rod | Slot::Reel) { 0.96 } else { 1.25 },
            self.time,
            true,
        );
        let ink = rgb(0x3a2a1a);
        let soft = rgb(0x7a5a3a);
        if let Some(brand) = gear::brand(id) {
            art::brand_logo(brand, px + 5.0, py + 57.0);
        }
        let mut yy = py + 70.0;
        let name_lines = gfx::wrap(gear::name(id), pw - 10.0, 1.0);
        let shown_lines = name_lines.len().min(2);
        for line in name_lines.iter().take(shown_lines) {
            gfx::text(line, px + 5.0, yy, 1.0, ink, Align::Left);
            yy += 13.0;
        }
        yy += 2.0;
        let row_step = if shown_lines > 1 { 12.0 } else { 13.0 };
        let rows = specs(slot, id);
        let bar_x = rows
            .iter()
            .filter(|(_, _, frac)| frac.is_some())
            .map(|(lab, _, _)| px + 5.0 + gfx::measure(lab, 1.0) + 5.0)
            .fold(px + 40.0, f32::max);
        let bar_w = (px + pw - 5.0 - bar_x).max(18.0);
        for (lab, v, frac) in rows {
            gfx::text(lab, px + 5.0, yy, 1.0, soft, Align::Left);
            if let Some(f) = frac {
                gfx::rect(bar_x, yy + 6.0, bar_w, 4.0, rgb(0xd8c08a));
                gfx::rect(bar_x, yy + 6.0, (bar_w * f.clamp(0.0, 1.0)).round(), 4.0, rgb(0x6a8a3a));
            } else {
                gfx::text(&v, px + pw - 5.0, yy, 1.0, ink, Align::Right);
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
        gfx::bevel(px + 6.0, py + ph - 22.0, pw - 12.0, 18.0, shade(col, 0.45), col);
        gfx::text(&label, px + pw / 2.0, py + ph - 21.0, 1.0, CREAM, Align::Center);
        self.hint(
            &[("A", tr("购买/装备", "Buy / equip")), ("L1 R1", tr("分类", "Kind")), ("B", tr("返回", "Back"))],
            c,
        );
    }
}

/// The book page's fact column for a species: (label, value, has the period icon).
/// Each value is shortened when the long form would run into its label.
pub fn facts(s: &Species) -> Vec<(&'static str, String, bool)> {
    // The column is 102 pixels (x+192 to x+294); keep 6 pixels between label and value, 12 for an icon.
    const COLUMN: f32 = 102.0;
    let pick = |label: &str, long: String, short: String, icon: bool| {
        let room = COLUMN - gfx::measure(label, 1.0) - 6.0 - if icon { 12.0 } else { 0.0 };
        if gfx::measure(&long, 1.0) <= room {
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

/// A row of 1–5 pixel stars.
fn stars(n: u8, x: f32, y: f32, lit: bool) {
    for i in 0..5 {
        let sx = x + i as f32 * 8.0;
        let c = if i < n as i32 && lit {
            GOLD
        } else if i < n as i32 {
            rgb(0x5a4a38)
        } else {
            rgb(0x3a2e22)
        };
        gfx::rect(sx + 2.0, y, 1.0, 1.0, c);
        gfx::rect(sx + 1.0, y + 1.0, 3.0, 1.0, c);
        gfx::rect(sx, y + 2.0, 5.0, 1.0, c);
        gfx::rect(sx + 1.0, y + 3.0, 3.0, 1.0, c);
        gfx::rect(sx, y + 4.0, 2.0, 1.0, c);
        gfx::rect(sx + 3.0, y + 4.0, 2.0, 1.0, c);
    }
}

/// Coins in the top-right corner: a pixel coin and the count (no box).
fn coins(n: u32, right: f32, y: f32) {
    let s = text::coins(n);
    let w = gfx::tiny_width(&s, 1.0);
    let cx = right - w - 10.0;
    let cy = y + 8.0;
    gfx::circle(cx + 1.0, cy + 1.0, 4.0, INK);
    gfx::circle(cx, cy, 4.0, rgb(0xc88a20));
    gfx::circle(cx, cy - 1.0, 3.0, GOLD);
    gfx::rect(cx - 1.0, cy - 3.0, 1.0, 3.0, rgb(0xffe8a0));
    gfx::tiny(&s, right + 1.0, y + 6.0, 1.0, INK, Align::Right);
    gfx::tiny(&s, right, y + 5.0, 1.0, CREAM, Align::Right);
}

/// "+46" in coins, counting up.
fn coins_inline(n: u32, x: f32, y: f32, t: f32) {
    let shown = ((t / 0.8).min(1.0) * n as f32).round() as u32;
    let s = format!("+{}", text::coins(shown));
    let w = gfx::tiny_width(&s, 2.0);
    gfx::circle(x - w / 2.0 - 8.0, y + 6.0, 5.0, rgb(0xc88a20));
    gfx::circle(x - w / 2.0 - 8.0, y + 5.0, 4.0, GOLD);
    gfx::tiny(&s, x + 4.0, y, 2.0, rgb(0x8a5a10), Align::Center);
}

fn weather_icon(l: &sky::Light, x: f32, y: f32, time: f32) {
    let (cx, cy) = (x + 6.0, y + 7.0);
    if l.night > 0.5 {
        const MOON: [(f32, f32); 14] = [
            (0.0, -3.0),
            (1.0, -3.0),
            (-1.0, -2.0),
            (0.0, -2.0),
            (-2.0, -1.0),
            (-1.0, -1.0),
            (-2.0, 0.0),
            (-1.0, 0.0),
            (-2.0, 1.0),
            (-1.0, 1.0),
            (-1.0, 2.0),
            (0.0, 2.0),
            (0.0, 3.0),
            (1.0, 3.0),
        ];
        for (dx, dy) in MOON {
            gfx::px(cx + dx + 1.0, cy + dy + 1.0, INK);
        }
        for (dx, dy) in MOON {
            gfx::px(cx + dx, cy + dy, rgb(0xe8ecff));
        }
    } else {
        gfx::circle(cx + 1.0, cy + 1.0, 3.0, INK);
        gfx::circle(cx, cy, 3.0, GOLD);
        for k in 0..4 {
            let a = k as f32 * std::f32::consts::FRAC_PI_2 + time * 0.5;
            gfx::px(cx + a.cos() * 5.0 + 1.0, cy + a.sin() * 5.0 + 1.0, INK);
            gfx::px(cx + a.cos() * 5.0, cy + a.sin() * 5.0, GOLD);
        }
    }
    if l.cloud > 0.3 {
        gfx::ellipse(cx + 4.0, cy + 4.0, 5.0, 2.0, INK);
        gfx::ellipse(cx + 3.0, cy + 3.0, 5.0, 2.0, rgb(0xd8dce0));
    }
    for i in 0..l.wind.min(3) {
        let yy = y + 3.0 + i as f32 * 4.0;
        gfx::rect(x + 15.0, yy + 1.0, 7.0 - i as f32, 1.0, INK);
        gfx::rect(x + 14.0, yy, 7.0 - i as f32, 1.0, rgb(0x91dfec));
    }
}

fn period_icon(p: Period, x: f32, y: f32) {
    match p {
        Period::Day => {
            gfx::circle(x, y, 3.0, GOLD);
        }
        Period::Twilight => {
            gfx::circle(x, y + 1.0, 3.0, rgb(0xff9b54));
            gfx::rect(x - 4.0, y + 2.0, 9.0, 2.0, rgb(0xeedcae));
        }
        Period::Night => {
            gfx::circle(x, y, 3.0, rgb(0x8a98c8));
            gfx::circle(x + 2.0, y - 1.0, 2.0, rgb(0xeedcae));
        }
    }
}

/// A shop item's model, centred at (x, y).
fn item_art(slot: Slot, id: &str, x: f32, y: f32, k: f32, time: f32, live: bool) {
    match slot {
        Slot::Rod => {
            if let Some(r) = gear::rod(id) {
                // Long rods stop short of the card's edges.
                let w = (40.0 + r.feet * 5.5).min(84.0) * k * 1.05;
                art::rod(r, x - w / 2.0, y + 12.0 * k, w, 0.42);
            }
        }
        Slot::Reel => {
            if let Some(r) = gear::reel(id) {
                art::reel(r, x, y + 2.0, k * 1.7);
            }
        }
        Slot::Line => {
            if let Some(l) = gear::line(id) {
                art::spool(l, x, y, k * 1.4);
            }
        }
        Slot::Lure => {
            if let Some(l) = gear::lure(id) {
                let wiggle = if live { (time * 6.0).sin() * 0.08 } else { 0.0 };
                art::lure(l, x, y, 1.5 * k, wiggle, None);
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
}
