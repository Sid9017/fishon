//! Progress in `GIZLET_SAVE_DIR/progress.txt`, one fact per line:
//!
//! ```text
//! lang zh
//! coins 340
//! day 12
//! own rod.bamboo
//! equip rod rod.bamboo
//! fish sea.mackerel 7 41.5 1.32 3 1
//! ```
//!
//! A `fish` line is the species, how many were caught, the longest (cm), the
//! heaviest (kg), the day it was first caught and the spot. Unknown lines are
//! skipped, so older and newer saves still load. In a browser gizlet-input
//! keeps the file (web/saves.js).

use std::collections::BTreeMap;
use std::path::PathBuf;

const FILE: &str = "progress.txt";

#[cfg(target_os = "emscripten")]
unsafe extern "C" {
    fn fi_restore_save();
    fn fi_flush_save() -> i32;
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Record {
    pub count: u32,
    pub best_cm: f32,
    pub best_kg: f32,
    pub first_day: u32,
    pub spot: u8,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Save {
    dir: PathBuf,
    /// `zh` or `en` once the player has chosen.
    pub lang: String,
    pub coins: u32,
    /// Fishing trips started.
    pub day: u32,
    /// Gear ids owned.
    pub owned: Vec<String>,
    /// Slot → gear id.
    pub equipped: BTreeMap<String, String>,
    /// Species id → record.
    pub fish: BTreeMap<String, Record>,
    /// The last spot fished.
    pub spot: u8,
    /// The player has seen the cast tutorial.
    pub taught: bool,
    pub failed: bool,
}

impl Save {
    pub fn load() -> Save {
        #[cfg(target_os = "emscripten")]
        unsafe {
            fi_restore_save()
        };
        let dir = std::env::var_os("GIZLET_SAVE_DIR")
            .map(PathBuf::from)
            .or_else(|| {
                if cfg!(target_os = "macos") {
                    std::env::var_os("HOME")
                        .map(|home| PathBuf::from(home).join("Library/Application Support/io.gizlet.fishon"))
                } else if cfg!(windows) {
                    std::env::var_os("LOCALAPPDATA").map(|base| PathBuf::from(base).join("Fishon/saves"))
                } else {
                    None
                }
            })
            .unwrap_or_else(|| PathBuf::from("save"));
        let mut s = Save { dir, ..Save::default() };
        if let Ok(text) = std::fs::read_to_string(s.dir.join(FILE)) {
            s.parse(&text);
        }
        s
    }

    pub fn parse(&mut self, text: &str) {
        for line in text.lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            match words.as_slice() {
                ["lang", l] if *l == "zh" || *l == "en" => self.lang = l.to_string(),
                ["coins", n] => self.coins = n.parse().unwrap_or(self.coins),
                ["day", n] => self.day = n.parse().unwrap_or(self.day),
                ["spot", n] => self.spot = n.parse().unwrap_or(0),
                ["taught"] => self.taught = true,
                ["own", id] => {
                    if !self.owned.iter().any(|o| o == id) {
                        self.owned.push(id.to_string());
                    }
                }
                ["equip", slot, id] => {
                    self.equipped.insert(slot.to_string(), id.to_string());
                }
                ["fish", id, count, cm, kg, day, spot] => {
                    let (Ok(count), Ok(best_cm), Ok(best_kg), Ok(first_day), Ok(spot)) =
                        (count.parse(), cm.parse(), kg.parse(), day.parse(), spot.parse())
                    else {
                        continue;
                    };
                    self.fish.insert(id.to_string(), Record { count, best_cm, best_kg, first_day, spot });
                }
                _ => {}
            }
        }
    }

    pub fn text(&self) -> String {
        let mut out = String::new();
        if !self.lang.is_empty() {
            out.push_str(&format!("lang {}\n", self.lang));
        }
        out.push_str(&format!("coins {}\nday {}\nspot {}\n", self.coins, self.day, self.spot));
        if self.taught {
            out.push_str("taught\n");
        }
        for id in &self.owned {
            out.push_str(&format!("own {id}\n"));
        }
        for (slot, id) in &self.equipped {
            out.push_str(&format!("equip {slot} {id}\n"));
        }
        for (id, r) in &self.fish {
            out.push_str(&format!(
                "fish {id} {} {:.1} {:.3} {} {}\n",
                r.count, r.best_cm, r.best_kg, r.first_day, r.spot
            ));
        }
        out
    }

    pub fn store(&mut self) {
        if self.dir.as_os_str().is_empty() {
            return; // A save made in a test, with nowhere to go.
        }
        let ok = std::fs::create_dir_all(&self.dir).and_then(|_| {
            let tmp = self.dir.join("progress.tmp");
            std::fs::write(&tmp, self.text())?;
            std::fs::rename(&tmp, self.dir.join(FILE))
        });
        self.failed = ok.is_err();
        #[cfg(target_os = "emscripten")]
        {
            self.failed = self.failed || unsafe { fi_flush_save() } == 0;
        }
    }

    pub fn owns(&self, id: &str) -> bool {
        self.owned.iter().any(|o| o == id)
    }

    pub fn equipped(&self, slot: &str) -> Option<&str> {
        self.equipped.get(slot).map(String::as_str)
    }

    /// Records a catch. Returns (new species, new length record).
    pub fn record(&mut self, id: &str, cm: f32, kg: f32, spot: u8) -> (bool, bool) {
        let day = self.day;
        let r = self.fish.entry(id.to_string()).or_insert_with(|| Record { first_day: day, spot, ..Record::default() });
        let new = r.count == 0;
        let best = cm > r.best_cm;
        r.count += 1;
        r.best_cm = r.best_cm.max(cm);
        r.best_kg = r.best_kg.max(kg);
        (new, best && !new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_skips_unknown_lines() {
        let mut s = Save::default();
        s.parse(
            "lang en\ncoins 120\nday 4\nown rod.bamboo\nown rod.bamboo\nequip rod rod.bamboo\n\
             fish sea.mackerel 3 41.5 1.25 2 0\nfish broken 1\nfuture thing 9\ntaught\n",
        );
        assert_eq!((s.lang.as_str(), s.coins, s.day, s.owned.len()), ("en", 120, 4, 1));
        assert_eq!(s.equipped("rod"), Some("rod.bamboo"));
        assert_eq!(s.fish["sea.mackerel"].count, 3);
        assert!(s.taught && s.fish.len() == 1);
        let mut again = Save::default();
        again.parse(&s.text());
        assert_eq!(again.text(), s.text());
    }

    #[test]
    fn a_catch_is_new_once_and_keeps_the_best() {
        let mut s = Save { day: 3, ..Save::default() };
        assert_eq!(s.record("x", 30.0, 0.5, 1), (true, false));
        assert_eq!(s.record("x", 28.0, 0.6, 1), (false, false));
        assert_eq!(s.record("x", 35.0, 0.4, 1), (false, true));
        let r = &s.fish["x"];
        assert_eq!((r.count, r.best_cm, r.best_kg, r.first_day), (3, 35.0, 0.6, 3));
    }
}
