//! The language the player reads: Simplified Chinese or English. Strings live
//! next to what they describe as `tr("中文", "English")` pairs.
//! `scripts/fonts.py` subsets the bundled fonts to the characters in src/.

use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn set_english(on: bool) {
    ENGLISH.store(on, Ordering::Relaxed);
}

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

/// The string in the current language.
pub fn tr(zh: &'static str, en: &'static str) -> &'static str {
    if english() {
        en
    } else {
        zh
    }
}

/// "1.25 kg", "860 g".
pub fn weight(kg: f32) -> String {
    if kg < 1.0 {
        format!("{} g", (kg * 1000.0).round() as u32)
    } else {
        format!("{kg:.2} kg")
    }
}

/// "38 cm".
pub fn length(cm: f32) -> String {
    format!("{} cm", cm.round() as u32)
}

/// A number with thousands separators: 12,480.
pub fn coins(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Day `n` of the angler's log.
pub fn day(n: u32) -> String {
    if english() {
        format!("Day {n}")
    } else {
        format!("第 {n} 天")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_read_naturally() {
        assert_eq!(weight(0.86), "860 g");
        assert_eq!(weight(2.4), "2.40 kg");
        assert_eq!(coins(12480), "12,480");
        assert_eq!(coins(999), "999");
    }
}
