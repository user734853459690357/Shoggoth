//! Decides whether a word should be converted.
//!
//! A placeholder until the Detector rules (#15) and Language packs (#14): it
//! converts when the other Candidate is in a small starter word list and the
//! typed one isn't.

use crate::Layout;

const STARTER_EN: &[&str] = &[
    "hello", "world", "the", "and", "you", "this", "that", "with", "what", "have", "thanks", "please", "good",
    "time", "work", "today", "people", "because",
];

const STARTER_UK: &[&str] = &[
    "привіт", "світ", "дякую", "будь", "ласка", "добре", "сьогодні", "робота", "люди", "тому", "який", "можна",
    "треба", "зараз", "буде", "також", "тут", "так",
];

fn is_known(word: &str, layout: Layout) -> bool {
    let list = match layout {
        Layout::UK => STARTER_UK,
        _ => STARTER_EN,
    };
    list.contains(&word.to_lowercase().as_str())
}

/// Whether to replace `typed` (rendered under the active Layout) with
/// `candidate` (rendered under the other Layout).
pub fn should_convert(typed: &str, current: Layout, candidate: &str, other: Layout) -> bool {
    is_known(candidate, other) && !is_known(typed, current)
}
