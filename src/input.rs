//! Adapted from gizlet/overeaten (MIT).
//!
//! The Gizlet buttons from gizlet-device-input: the keyboard, the
//! controllers and, on Gizlet OS, the handheld's own devices, through the
//! player's mapping (`GIZLET_INPUT_CONFIG`), the defaults and the A/B setting.
//! In a browser the gizlet.io player reads them.
//!
//! Default keys: arrows or WASD move; Space, Enter or K is A; Backspace or J
//! is B; I is X; U is Y; Q and E are L1 and R1; Z and C are L2 and R2; P is
//! Start; O is Select; R and F push the right stick up and down.

use gizlet_device_input::{self as device, Frame, InputConfig};

/// A Gizlet button. Face buttons are named by position, Nintendo style:
/// A right, B bottom, X top, Y left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Button {
    Up,
    Down,
    Left,
    Right,
    A,
    B,
    X,
    Y,
    L1,
    R1,
    L2,
    R2,
    Select,
    Start,
    L3,
    R3,
}

pub const BUTTONS: usize = device::BUTTONS;

const DIRS: [Button; 4] = [Button::Up, Button::Down, Button::Left, Button::Right];

/// The stick also steers menus past this far, and never inside the dead zone.
const STEER: f32 = 0.6;

/// Menu auto-repeat for one direction: how long it has now been held, and
/// whether it repeats this frame. It repeats only while still held, first
/// after 0.38 s and then every 0.11 s.
fn repeat(held: f32, down: bool, dt: f32) -> (f32, bool) {
    const FIRST: f32 = 0.38;
    const EVERY: f32 = 0.11;
    if !down {
        return (0.0, false);
    }
    let now = held + dt;
    let fires = held >= FIRST && ((held - FIRST) / EVERY).floor() != ((now - FIRST) / EVERY).floor();
    (now, fires)
}

pub struct Controls {
    input: device::Input,
    cur: [bool; BUTTONS],
    prev: [bool; BUTTONS],
    /// Pressed and released again between two polls.
    taps: [bool; BUTTONS],
    /// Seconds each direction has been held, for menu auto-repeat.
    held: [f32; 4],
    repeat: [bool; 4],
    /// The controllers' A and B are swapped (Gizlet OS's setting): labels follow.
    swap_ab: bool,
    /// The left and right sticks past their dead zones, right and down positive.
    sticks: [(f32, f32); 2],
    /// L2 and R2, 0..1.
    triggers: [f32; 2],
    /// Whether the left stick also steers like the D-pad. Off while the stick casts.
    pub stick_steers: bool,
    /// On Gizlet OS, gate `gizlet-device-input`'s 2-second `/dev/input` rescan on
    /// directory `mtime` so ignored nodes (vibrator, headphones) are not reopened
    /// every 2 s for a 35–50 ms hitch.
    #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
    evdev_mtime: Option<std::time::SystemTime>,
    #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
    evdev_checked: f64,
    #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
    evdev_scan_time: f64,
}

impl Controls {
    pub fn new() -> Controls {
        let swap = std::env::var("GIZLET_SWAP_AB").is_ok_and(|v| v == "1");
        let mut config = InputConfig::load_mapping();
        config.swap_ab(swap);
        Controls::with_config(config, swap)
    }

    fn with_config(config: InputConfig, swap: bool) -> Controls {
        let swap_ab = swap && !config.from_file;
        Controls {
            input: device::Input::new(config),
            cur: [false; BUTTONS],
            prev: [false; BUTTONS],
            taps: [false; BUTTONS],
            held: [0.0; 4],
            repeat: [false; 4],
            swap_ab,
            sticks: [(0.0, 0.0); 2],
            triggers: [0.0; 2],
            stick_steers: true,
            #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
            evdev_mtime: None,
            #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
            evdev_checked: -10.0,
            #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
            evdev_scan_time: 0.0,
        }
    }

    pub fn poll(&mut self, dt: f32, time: f64) {
        #[cfg(all(target_os = "linux", feature = "gizlet-os"))]
        let read_time = {
            if time - self.evdev_checked >= 2.0 {
                self.evdev_checked = time;
                let mtime = std::fs::metadata("/dev/input").and_then(|m| m.modified()).ok();
                if self.evdev_mtime.is_none() {
                    self.evdev_mtime = mtime;
                } else if mtime != self.evdev_mtime {
                    self.evdev_mtime = mtime;
                    self.evdev_scan_time += 3.0;
                }
            }
            self.evdev_scan_time
        };
        #[cfg(not(all(target_os = "linux", feature = "gizlet-os")))]
        let read_time = time;
        let frame = self.input.read(read_time, false);
        self.update(&frame, dt);
    }

    fn update(&mut self, frame: &Frame, dt: f32) {
        self.sticks = frame.mapped.sticks;
        self.triggers = frame.mapped.triggers;
        let mut buttons = frame.mapped.buttons;
        let steer = STEER.max(self.input.config.deadzone[0]);
        let raw = frame.mapped.raw[0];
        if self.stick_steers {
            for (b, on) in [
                (Button::Up, raw.1 < -steer),
                (Button::Down, raw.1 > steer),
                (Button::Left, raw.0 < -steer),
                (Button::Right, raw.0 > steer),
            ] {
                buttons[b as usize] |= on;
            }
        }
        self.prev = self.cur;
        self.cur = buttons;
        self.taps = frame.presses;
        for (i, d) in DIRS.iter().enumerate() {
            (self.held[i], self.repeat[i]) = repeat(self.held[i], self.cur[*d as usize], dt);
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn down(&self, b: Button) -> bool {
        self.cur[b as usize]
    }

    /// The left (0) or right (1) stick past its dead zone, right and down positive.
    pub fn stick(&self, i: usize) -> (f32, f32) {
        self.sticks[i]
    }

    /// L2 (0) or R2 (1), 0..1.
    #[allow(dead_code)]
    pub fn trigger(&self, i: usize) -> f32 {
        self.triggers[i]
    }

    /// Pressed since the last poll: newly held, or tapped between two polls.
    pub fn pressed(&self, b: Button) -> bool {
        (self.cur[b as usize] && !self.prev[b as usize]) || self.taps[b as usize]
    }

    /// Pressed, or repeating while held: for menu directions.
    pub fn nav(&self, b: Button) -> bool {
        self.pressed(b) || DIRS.iter().position(|d| *d == b).is_some_and(|i| self.repeat[i])
    }

    /// True when the player is pressing any button, tapping, moving a stick, or pulling a trigger.
    pub fn any_activity(&self) -> bool {
        self.cur.iter().any(|&b| b)
            || self.taps.iter().any(|&b| b)
            || self.sticks[0].0.hypot(self.sticks[0].1) > 0.15
            || self.sticks[1].0.hypot(self.sticks[1].1) > 0.15
            || self.triggers[0] > 0.15
            || self.triggers[1] > 0.15
    }

    /// The button label to show for an action, after the A/B swap.
    pub fn label(&self, b: Button) -> &'static str {
        match (b, self.swap_ab) {
            (Button::A, false) | (Button::B, true) => "A",
            (Button::A, true) | (Button::B, false) => "B",
            (Button::X, _) => "X",
            (Button::Y, _) => "Y",
            (Button::Start, _) => "Start",
            (Button::Select, _) => "Select",
            _ => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gizlet_device_input::{Pad, Raw};

    fn frame(config: &InputConfig, keys: &[&str], pad: Option<Pad>) -> Frame {
        let mut raw = Raw::default();
        for k in keys {
            raw.set_key(k);
        }
        raw.pads.extend(pad);
        Frame { mapped: config.resolve(&raw), ..Frame::default() }
    }

    #[test]
    fn profile_rebinding_drives_the_full_game_without_default_keys_leaking() {
        let config = InputConfig::parse(
            r#"{"version":1,"keyboard":{"a":["KeyA"],"b":["KeyD"],"left":["ArrowLeft"],"right":["ArrowRight"]}}"#,
        )
        .unwrap();
        let mut controls = Controls::with_config(config.clone(), false);
        let mut sample = |key: &str| {
            controls.update(&frame(&config, &[key], None), 1.0 / 60.0);
            (controls.pressed(Button::A), controls.pressed(Button::B), controls.down(Button::Left))
        };
        assert_eq!(sample("KeyA"), (true, false, false));
        assert_eq!(sample("KeyA"), (false, false, false));
        assert_eq!(sample("KeyD"), (false, true, false));
        assert_eq!(sample("Space"), (false, false, false));
        assert_eq!(sample("ArrowLeft"), (false, false, true));
    }

    #[test]
    fn default_start_and_select_avoid_the_system_keys() {
        let config = InputConfig::default();
        let mut controls = Controls::with_config(config.clone(), false);
        controls.update(&frame(&config, &["KeyP", "KeyO"], None), 1.0 / 60.0);
        assert!(controls.pressed(Button::Start) && controls.pressed(Button::Select));
        let mut controls = Controls::with_config(config.clone(), false);
        controls.update(&frame(&config, &["Escape", "Tab"], None), 1.0 / 60.0);
        assert!(!controls.down(Button::Start) && !controls.down(Button::Select));
    }

    #[test]
    fn swapping_a_and_b_swaps_the_controller_and_the_labels() {
        let mut config = InputConfig::default();
        config.swap_ab(true);
        let mut controls = Controls::with_config(config.clone(), true);
        let mut east = Pad::default();
        east.buttons[device::position_index("east").unwrap()] = true;
        controls.update(&frame(&config, &[], Some(east)), 1.0 / 60.0);
        assert!(controls.pressed(Button::B));
        assert_eq!(controls.label(Button::B), "A");
    }

    #[test]
    fn a_tap_between_polls_is_pressed() {
        let config = InputConfig::default();
        let mut controls = Controls::with_config(config, false);
        let mut f = Frame::default();
        f.presses[Button::A as usize] = true;
        controls.update(&f, 1.0 / 60.0);
        assert!(controls.pressed(Button::A) && !controls.down(Button::A));
    }

    /// Counts repeats over `frames` held frames, then one released frame.
    fn run(frames: usize) -> (usize, bool) {
        let (mut held, mut n) = (0.0, 0);
        for _ in 0..frames {
            let (h, fires) = repeat(held, true, 1.0 / 60.0);
            held = h;
            n += fires as usize;
        }
        (n, repeat(held, false, 1.0 / 60.0).1)
    }

    #[test]
    fn repeats_while_held_only() {
        assert_eq!(run(20).0, 0, "no repeat before 0.38 s");
        let (n, on_release) = run(60);
        assert!((5..=6).contains(&n), "about one repeat per 0.11 s after 0.38 s, got {n}");
        assert!(!on_release, "releasing a held direction must not step the menu");
    }
}
