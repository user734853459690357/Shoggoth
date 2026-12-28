mod common;

use common::{TestKeyTables, test_engine, typed, typed_on};
use shoggoth_engine::{Event, Layout, Renderer};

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
