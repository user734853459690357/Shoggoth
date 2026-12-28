//! Decides whether a word should be converted.
//!
//! A placeholder until the Detector rules (#15) and Language packs (#14): it
//! converts when the other Candidate is in a small starter word list and the
//! typed one isn't. When both are, the previous word's language breaks the tie.

use crate::Layout;

const STARTER_EN: &[&str] = &[
    "hello", "world", "the", "and", "you", "this", "that", "with", "what", "have", "thanks", "please", "good",
    "time", "work", "today", "people", "because", "her",
];

const STARTER_UK: &[&str] = &[
    "привіт", "світ", "дякую", "будь", "ласка", "добре", "сьогодні", "робота", "люди", "тому", "який", "можна",
    "треба", "зараз", "буде", "також", "тут", "так", "лоб", "рук",
];

/// A Candidate without its leading and trailing punctuation: what gets scored.
fn scored_part(candidate: &str) -> &str {
    candidate.trim_matches(|c: char| !c.is_alphanumeric())
}

fn is_known(word: &str, layout: Layout) -> bool {
    let list = match layout {
        Layout::UK => STARTER_UK,
        _ => STARTER_EN,
    };
    list.contains(&scored_part(word).to_lowercase().as_str())
}

/// Whether to replace `typed` (rendered under the active Layout) with
/// `candidate` (rendered under the other Layout). Each is scored without its
/// own leading and trailing punctuation. `previous` is the previous word's
/// language, if there is one in this text.
pub fn should_convert(typed: &str, current: Layout, candidate: &str, other: Layout, previous: Option<Layout>) -> bool {
    match (is_known(typed, current), is_known(candidate, other)) {
        (false, true) => true,
        (true, true) => previous == Some(other),
        _ => false,
    }
}
