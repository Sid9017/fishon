//! Sound effects synthesized at start-up, and the two music loops carried over
//! from the H106 game (`assets/music/`, credited in ASSETS.md). The audio device
//! is opened once and kept open, so no sound waits on ALSA during play.

use raylib_sys as ffi;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    /// Moving through a menu.
    Click,
    /// Confirming, buying, equipping.
    Confirm,
    /// Not allowed.
    Deny,
    /// The rod whips through the air.
    Whoosh,
    /// The lure lands on the water.
    Splash,
    /// A fish taps the bait.
    Nibble,
    /// The float goes under: strike now.
    Bite,
    /// The reel's ratchet while winding.
    Reel,
    /// The drag slips under a run.
    Drag,
    /// The line parts.
    Snap,
    /// A fish lands in the net.
    Catch,
    /// A new species for the book.
    Fanfare,
    /// A page of the book turns.
    Page,
}

const ALL: [Sfx; 13] = [
    Sfx::Click,
    Sfx::Confirm,
    Sfx::Deny,
    Sfx::Whoosh,
    Sfx::Splash,
    Sfx::Nibble,
    Sfx::Bite,
    Sfx::Reel,
    Sfx::Drag,
    Sfx::Snap,
    Sfx::Catch,
    Sfx::Fanfare,
    Sfx::Page,
];
const RATE: u32 = 22_050;

/// Which music loop plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tune {
    Calm,
    Fight,
}

static CALM: &[u8] = include_bytes!("../assets/music/calm.ogg");
static FIGHT: &[u8] = include_bytes!("../assets/music/fight.ogg");

pub struct Sounds {
    sounds: Vec<ffi::Sound>,
    music: Vec<ffi::Music>,
    playing: Option<Tune>,
    volume: f32,
    target: f32,
}

impl Sounds {
    /// Needs the audio device open.
    pub fn new() -> Sounds {
        let music = [CALM, FIGHT]
            .iter()
            .map(|bytes| unsafe {
                let m = ffi::LoadMusicStreamFromMemory(c".ogg".as_ptr(), bytes.as_ptr(), bytes.len() as i32);
                ffi::SetMusicVolume(m, 0.0);
                m
            })
            .collect();
        Sounds {
            sounds: ALL.iter().map(|&s| load(&samples(s))).collect(),
            music,
            playing: None,
            volume: 0.0,
            target: 0.0,
        }
    }

    pub fn play(&self, s: Sfx) {
        if let Some(&sound) = self.sounds.get(s as usize) {
            unsafe { ffi::PlaySound(sound) };
        }
    }

    /// Plays `s` with its pitch shifted, for repeated ticks that should not drone.
    pub fn play_pitched(&self, s: Sfx, pitch: f32) {
        if let Some(&sound) = self.sounds.get(s as usize) {
            unsafe {
                ffi::SetSoundPitch(sound, pitch);
                ffi::PlaySound(sound);
            }
        }
    }

    /// Crossfades to `tune` (or to silence) and keeps the stream fed; call every frame.
    pub fn music(&mut self, tune: Option<Tune>, dt: f32) {
        if tune != self.playing {
            // Fade out first, then switch.
            self.target = 0.0;
            if self.volume <= 0.01 {
                if let Some(old) = self.playing {
                    unsafe { ffi::StopMusicStream(self.music[old as usize]) };
                }
                self.playing = tune;
                if let Some(new) = tune {
                    unsafe { ffi::PlayMusicStream(self.music[new as usize]) };
                }
            }
        } else {
            self.target = match tune {
                Some(Tune::Calm) => 0.45,
                Some(Tune::Fight) => 0.55,
                None => 0.0,
            };
        }
        let rate = if self.target > self.volume { 0.8 } else { 2.5 };
        self.volume += (self.target - self.volume).clamp(-rate * dt, rate * dt);
        if let Some(t) = self.playing {
            let m = self.music[t as usize];
            unsafe {
                ffi::SetMusicVolume(m, self.volume);
                ffi::UpdateMusicStream(m);
            }
        }
    }
}

impl Drop for Sounds {
    fn drop(&mut self) {
        for s in self.sounds.drain(..) {
            unsafe { ffi::UnloadSound(s) };
        }
        for m in self.music.drain(..) {
            unsafe { ffi::UnloadMusicStream(m) };
        }
    }
}

fn load(pcm: &[i16]) -> ffi::Sound {
    let mut data = pcm.to_vec();
    let wave = ffi::Wave {
        frameCount: data.len() as u32,
        sampleRate: RATE,
        sampleSize: 16,
        channels: 1,
        data: data.as_mut_ptr().cast(),
    };
    // raylib copies the samples into the sound's own buffer.
    unsafe { ffi::LoadSoundFromWave(wave) }
}

/// A small deterministic noise source (xorshift), -1..1.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

fn duration(s: Sfx) -> f32 {
    match s {
        Sfx::Click => 0.04,
        Sfx::Confirm => 0.16,
        Sfx::Deny => 0.26,
        Sfx::Whoosh => 0.38,
        Sfx::Splash => 0.55,
        Sfx::Nibble => 0.09,
        Sfx::Bite => 0.3,
        Sfx::Reel => 0.035,
        Sfx::Drag => 0.22,
        Sfx::Snap => 0.35,
        Sfx::Catch => 0.6,
        Sfx::Fanfare => 1.2,
        Sfx::Page => 0.18,
    }
}

pub(crate) fn samples(s: Sfx) -> Vec<i16> {
    let mut noise = Noise(0x1234_5678 ^ (s as u32 + 1).wrapping_mul(2_654_435_761));
    let length = duration(s);
    let n = (length * RATE as f32) as usize;
    let (mut low, mut band) = (0.0f32, 0.0f32);
    let mut phase = 0.0f32;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let u = t / length;
            let x = match s {
                Sfx::Click => (TAU * 1700.0 * t).sin() * (-t * 170.0).exp() * 0.5,
                Sfx::Confirm => {
                    let f = if t < 0.07 { 880.0 } else { 1320.0 };
                    let local = if t < 0.07 { t } else { t - 0.07 };
                    ((TAU * f * t).sin() + 0.25 * (TAU * 2.0 * f * t).sin()) * (-local * 30.0).exp() * 0.4
                }
                Sfx::Deny => {
                    let f = if t < 0.12 { 300.0 } else { 220.0 };
                    let local = if t < 0.12 { t } else { t - 0.13 };
                    let sq = if (f * t).fract() < 0.5 { 1.0 } else { -1.0 };
                    if (0.12..0.13).contains(&t) {
                        0.0
                    } else {
                        sq * 0.2 * (-local * 14.0).exp()
                    }
                }
                Sfx::Whoosh => {
                    // Band-passed noise sweeping up, loudest in the middle.
                    let raw = noise.next();
                    let k = 0.05 + 0.5 * u;
                    low += (raw - low) * k;
                    band += (low - band) * k * 0.5;
                    (low - band) * (u * std::f32::consts::PI).sin().powf(1.5) * 2.2
                }
                Sfx::Splash => {
                    let raw = noise.next();
                    low += (raw - low) * (0.6 - 0.5 * u);
                    let plop = (TAU * (180.0 - 120.0 * u) * t).sin() * (-t * 30.0).exp();
                    let drops = if noise.next() > 0.995 { noise.next() * (1.0 - u) } else { 0.0 };
                    low * (-t * 7.0).exp() * 0.9 + plop * 0.6 + drops * 0.6
                }
                Sfx::Nibble => {
                    phase += TAU * (520.0 - 1800.0 * t) / RATE as f32;
                    phase.sin() * (-t * 45.0).exp() * 0.45
                }
                Sfx::Bite => {
                    // A deep "bloop" and a bright ping on top: strike!
                    phase += TAU * (140.0 + 260.0 * (-t * 12.0).exp()) / RATE as f32;
                    let bloop = phase.sin() * (-t * 9.0).exp();
                    let ping = (TAU * 1560.0 * t).sin() * (-t * 18.0).exp();
                    bloop * 0.65 + ping * 0.3
                }
                Sfx::Reel => {
                    let click = noise.next() * (-t * 380.0).exp();
                    click * 0.55 + (TAU * 3100.0 * t).sin() * (-t * 260.0).exp() * 0.25
                }
                Sfx::Drag => {
                    // A buzzing ratchet: fast clicks.
                    let tick = ((t * 90.0).fract() < 0.18) as i32 as f32;
                    (noise.next() * 0.6 + (TAU * 2400.0 * t).sin() * 0.3) * tick * (1.0 - u) * 0.8
                }
                Sfx::Snap => {
                    let crack = noise.next() * (-t * 28.0).exp();
                    let twang = (TAU * (900.0 - 600.0 * u) * t).sin() * (-t * 10.0).exp();
                    crack * 0.7 + twang * 0.35
                }
                Sfx::Catch => {
                    let raw = noise.next();
                    low += (raw - low) * 0.3;
                    let splash = low * (-t * 9.0).exp() * 0.7;
                    let notes = [659.25f32, 987.77];
                    let tune: f32 = notes
                        .iter()
                        .enumerate()
                        .map(|(k, &f)| {
                            let start = 0.12 + k as f32 * 0.1;
                            if t < start {
                                0.0
                            } else {
                                let v = t - start;
                                (TAU * f * v).sin() * (-v * 6.0).exp()
                            }
                        })
                        .sum();
                    splash + tune * 0.3
                }
                Sfx::Fanfare => {
                    [523.25f32, 659.25, 783.99, 1046.5, 1318.5]
                        .iter()
                        .enumerate()
                        .map(|(k, &f)| {
                            let start = k as f32 * 0.1;
                            if t < start {
                                0.0
                            } else {
                                let v = t - start;
                                let hold = if k == 4 { 2.2 } else { 5.0 };
                                ((TAU * f * v).sin()
                                    + 0.35 * (TAU * 2.0 * f * v).sin()
                                    + 0.12 * (TAU * 3.0 * f * v).sin())
                                    * (-v * hold).exp()
                            }
                        })
                        .sum::<f32>()
                        * 0.2
                }
                Sfx::Page => {
                    let raw = noise.next();
                    low += (raw - low) * 0.5;
                    (raw - low) * (u * std::f32::consts::PI).sin() * 0.7
                }
            };
            (x.clamp(-1.0, 1.0) * 32767.0 * 0.8) as i16
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_short_audible_and_ends_quietly() {
        for s in ALL {
            let pcm = samples(s);
            assert!(!pcm.is_empty() && pcm.len() <= 2 * RATE as usize, "{s:?}");
            let peak = pcm.iter().map(|x| x.unsigned_abs()).max().unwrap();
            assert!(peak > 2_000, "{s:?} is audible: {peak}");
            let tail = pcm[pcm.len() - pcm.len() / 20..].iter().map(|x| x.unsigned_abs()).max().unwrap();
            assert!(tail < peak / 2, "{s:?} fades out");
        }
    }
}
