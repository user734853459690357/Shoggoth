mod common;

use common::{test_engine, type_keys, type_word_then_space, typed, typed_on};
use shoggoth_engine::{Action, Event, Layout};

#[test]
fn trailing_punctuation_that_is_a_letter_under_uk_converts_as_a_letter() {
    let mut engine = test_engine();
    let actions = type_word_then_space(&mut engine, typed("kj,"));
    assert_eq!(
        actions,
        vec![Action::Backspace { count: 4 }, Action::SwitchLayout(Layout::UK), Action::Type("лоб ".into())]
    );
}

#[test]
fn each_candidate_strips_its_own_punctuation_for_scoring_and_keeps_it_when_retyped() {
    let mut engine = test_engine();
    let actions = type_word_then_space(&mut engine, typed("ghbdsn?"));
    assert_eq!(
        actions,
        vec![Action::Backspace { count: 8 }, Action::SwitchLayout(Layout::UK), Action::Type("привіт, ".into())]
    );
}

#[test]
fn enter_and_tab_end_a_wrong_layout_word_without_converting_it() {
    for end in [Event::Enter, Event::Tab] {
        let mut engine = test_engine();
        let mut actions = type_keys(&mut engine, typed("ghbdsn"));
        actions.extend(engine.handle(end));
        // The word is over: a Space now has nothing to convert.
        actions.extend(engine.handle(Event::Space));
        assert_eq!(actions, vec![], "after {end:?}");
    }
}

/// Every event after which Shoggoth no longer knows where the caret is.
const RESETS: [Event; 3] = [Event::Reset, Event::MouseClick, Event::ForegroundChange];

#[test]
fn a_reset_drops_the_word_so_the_next_space_does_not_convert_it() {
    for reset in RESETS {
        let mut engine = test_engine();
        let mut actions = type_keys(&mut engine, typed("ghbdsn"));
        actions.extend(engine.handle(reset));
        actions.extend(engine.handle(Event::Space));
        assert_eq!(actions, vec![], "after {reset:?}");
    }
}

#[test]
fn the_keys_typed_after_a_reset_make_a_fresh_word() {
    for reset in RESETS {
        let mut engine = test_engine();
        type_keys(&mut engine, typed("zz"));
        engine.handle(reset);
        let actions = type_word_then_space(&mut engine, typed("ghbdsn"));
        assert_eq!(
            actions,
            vec![Action::Backspace { count: 7 }, Action::SwitchLayout(Layout::UK), Action::Type("привіт ".into())],
            "after {reset:?}"
        );
    }
}

#[test]
fn backspace_mid_word_removes_the_last_keystroke() {
    let mut engine = test_engine();
    let mut actions = type_keys(&mut engine, typed("ghbdsnn"));
    actions.extend(engine.handle(Event::Backspace));
    actions.extend(engine.handle(Event::Space));
    assert_eq!(
        actions,
        vec![Action::Backspace { count: 7 }, Action::SwitchLayout(Layout::UK), Action::Type("привіт ".into())]
    );
}

#[test]
fn backspace_on_an_empty_word_does_nothing() {
    let mut engine = test_engine();
    type_word_then_space(&mut engine, typed("hello"));
    // Deletes the space after "hello" in the text, but there is no word to edit.
    assert_eq!(engine.handle(Event::Backspace), vec![]);
    let actions = type_word_then_space(&mut engine, typed("ghbdsn"));
    assert_eq!(
        actions,
        vec![Action::Backspace { count: 7 }, Action::SwitchLayout(Layout::UK), Action::Type("привіт ".into())]
    );
}

#[test]
fn an_altgr_letter_stays_in_the_word() {
    let mut engine = test_engine();
    let ghe = typed_on(Layout::UK, "ґ");
    assert!(ghe[0].altgr);
    let mut actions = type_keys(&mut engine, typed_on(Layout::UK, "руддщ"));
    actions.extend(type_keys(&mut engine, ghe));
    // Only if ґ joined the word does this Backspace remove it, leaving "руддщ".
    actions.extend(engine.handle(Event::Backspace));
    actions.extend(engine.handle(Event::Space));
    assert_eq!(
        actions,
        vec![Action::Backspace { count: 6 }, Action::SwitchLayout(Layout::EN), Action::Type("hello ".into())]
    );
}

/// `рук` typed on uk is `her` under en: a real word either way, so only the
/// previous word's language decides.
fn ambiguous_word() -> Vec<shoggoth_engine::Keystroke> {
    typed_on(Layout::UK, "рук")
}

#[test]
fn an_ambiguous_word_with_no_previous_word_is_left_alone() {
    let mut engine = test_engine();
    assert_eq!(type_word_then_space(&mut engine, ambiguous_word()), vec![]);
}

#[test]
fn an_ambiguous_word_follows_the_previous_words_language() {
    let mut engine = test_engine();
    type_word_then_space(&mut engine, typed("hello"));
    assert_eq!(
        type_word_then_space(&mut engine, ambiguous_word()),
        vec![Action::Backspace { count: 4 }, Action::SwitchLayout(Layout::EN), Action::Type("her ".into())]
    );
}

#[test]
fn the_previous_words_language_survives_enter() {
    let mut engine = test_engine();
    type_word_then_space(&mut engine, typed("hello"));
    engine.handle(Event::Enter);
    assert_eq!(
        type_word_then_space(&mut engine, ambiguous_word()),
        vec![Action::Backspace { count: 4 }, Action::SwitchLayout(Layout::EN), Action::Type("her ".into())]
    );
}

#[test]
fn a_click_or_a_foreground_change_clears_the_previous_words_language() {
    for clear in [Event::MouseClick, Event::ForegroundChange] {
        let mut engine = test_engine();
        type_word_then_space(&mut engine, typed("hello"));
        engine.handle(clear);
        assert_eq!(type_word_then_space(&mut engine, ambiguous_word()), vec![], "after {clear:?}");
    }
}
