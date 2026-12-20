mod common;

use common::{TestKeyTables, test_engine, typed, typed_on};
use shoggoth_engine::{Action, Event, Layout, Renderer};

/// Guards the fake renderer against drift: these renderings are what Windows
/// types for the same keys (examples from issues #5 and the spike, #6).
#[test]
fn test_key_tables_type_what_windows_types() {
    let tables = TestKeyTables;
    assert_eq!(tables.render(&typed("ghbdsn"), Layout::EN), "ghbdsn");
    assert_eq!(tables.render(&typed("ghbdsn"), Layout::UK), "привіт");
    assert_eq!(tables.render(&typed("Ghbdsn"), Layout::UK), "Привіт");
    assert_eq!(tables.render(&typed("kj,"), Layout::UK), "лоб");
    assert_eq!(tables.render(&typed("ghbdsn?"), Layout::UK), "привіт,");
    assert_eq!(tables.render(&typed_on(Layout::UK, "руддщ"), Layout::EN), "hello");
    assert_eq!(tables.render(&typed_on(Layout::UK, "ґанок"), Layout::UK), "ґанок");
}

#[test]
fn a_word_typed_in_its_correct_layout_is_left_alone() {
    let mut engine = test_engine();
    let mut actions = Vec::new();
    for key in typed("hello") {
        actions.extend(engine.handle(Event::Key(key)));
    }
    actions.extend(engine.handle(Event::Space));
    assert_eq!(actions, vec![]);
}

/// Types each keystroke, then Space, and returns every action the Engine asked for.
fn type_word_then_space(engine: &mut shoggoth_engine::Engine, keys: Vec<shoggoth_engine::Keystroke>) -> Vec<Action> {
    let mut actions = Vec::new();
    for key in keys {
        actions.extend(engine.handle(Event::Key(key)));
    }
    actions.extend(engine.handle(Event::Space));
    actions
}

#[test]
fn a_uk_word_typed_on_en_is_converted_to_uk() {
    let mut engine = test_engine();
    let actions = type_word_then_space(&mut engine, typed("ghbdsn"));
    assert_eq!(
        actions,
        vec![
            Action::Backspace { count: 7 }, // the word and its space
            Action::SwitchLayout(Layout::UK),
            Action::Type("привіт ".into()),
        ]
    );
}

#[test]
fn an_en_word_typed_on_uk_is_converted_to_en() {
    let mut engine = test_engine();
    let actions = type_word_then_space(&mut engine, typed_on(Layout::UK, "руддщ"));
    assert_eq!(
        actions,
        vec![Action::Backspace { count: 6 }, Action::SwitchLayout(Layout::EN), Action::Type("hello ".into())]
    );
}
