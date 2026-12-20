//! Test doubles for the Engine's ports.
//!
//! The key tables mirror the Windows "US" and "Ukrainian (Enhanced)" Layouts
//! for the keys Shoggoth cares about: letters, the punctuation keys that are
//! letters under uk, digits and their shifted symbols. A key missing from a
//! table renders nothing, as an unmapped key does under `ToUnicodeEx`.

#![allow(dead_code)] // each test binary uses a different subset

use shoggoth_engine::{Engine, Keystroke, Layout, ListStore, PasswordField, PasswordFieldCheck, Ports, Renderer};

/// One physical key: its virtual-key code, then the character it types under
/// each Layout without Shift, with Shift, and with AltGr (`None`: nothing).
struct Key {
    vk: u16,
    en: [Option<char>; 2],
    uk: [Option<char>; 2],
    uk_altgr: [Option<char>; 2],
}

const fn k(vk: u16, en: char, en_shift: char, uk: char, uk_shift: char) -> Key {
    Key { vk, en: [Some(en), Some(en_shift)], uk: [Some(uk), Some(uk_shift)], uk_altgr: [None, None] }
}

const KEYS: &[Key] = &[
    k(0x41, 'a', 'A', 'ф', 'Ф'),
    k(0x42, 'b', 'B', 'и', 'И'),
    k(0x43, 'c', 'C', 'с', 'С'),
    k(0x44, 'd', 'D', 'в', 'В'),
    k(0x45, 'e', 'E', 'у', 'У'),
    k(0x46, 'f', 'F', 'а', 'А'),
    k(0x47, 'g', 'G', 'п', 'П'),
    k(0x48, 'h', 'H', 'р', 'Р'),
    k(0x49, 'i', 'I', 'ш', 'Ш'),
    k(0x4A, 'j', 'J', 'о', 'О'),
    k(0x4B, 'k', 'K', 'л', 'Л'),
    k(0x4C, 'l', 'L', 'д', 'Д'),
    k(0x4D, 'm', 'M', 'ь', 'Ь'),
    k(0x4E, 'n', 'N', 'т', 'Т'),
    k(0x4F, 'o', 'O', 'щ', 'Щ'),
    k(0x50, 'p', 'P', 'з', 'З'),
    k(0x51, 'q', 'Q', 'й', 'Й'),
    k(0x52, 'r', 'R', 'к', 'К'),
    k(0x53, 's', 'S', 'і', 'І'),
    k(0x54, 't', 'T', 'е', 'Е'),
    Key { vk: 0x55, en: [Some('u'), Some('U')], uk: [Some('г'), Some('Г')], uk_altgr: [Some('ґ'), Some('Ґ')] },
    k(0x56, 'v', 'V', 'м', 'М'),
    k(0x57, 'w', 'W', 'ц', 'Ц'),
    k(0x58, 'x', 'X', 'ч', 'Ч'),
    k(0x59, 'y', 'Y', 'н', 'Н'),
    k(0x5A, 'z', 'Z', 'я', 'Я'),
    k(0xDB, '[', '{', 'х', 'Х'), // VK_OEM_4
    k(0xDD, ']', '}', 'ї', 'Ї'), // VK_OEM_6
    k(0xBA, ';', ':', 'ж', 'Ж'), // VK_OEM_1
    k(0xDE, '\'', '"', 'є', 'Є'), // VK_OEM_7
    k(0xBC, ',', '<', 'б', 'Б'), // VK_OEM_COMMA
    k(0xBE, '.', '>', 'ю', 'Ю'), // VK_OEM_PERIOD
    k(0xBF, '/', '?', '.', ','), // VK_OEM_2
    Key { vk: 0xC0, en: [Some('`'), Some('~')], uk: [Some('\''), None], uk_altgr: [None, None] }, // VK_OEM_3
    k(0x31, '1', '!', '1', '!'),
    k(0x32, '2', '@', '2', '"'),
    k(0x33, '3', '#', '3', '№'),
    k(0x34, '4', '$', '4', ';'),
    k(0x35, '5', '%', '5', '%'),
    k(0x36, '6', '^', '6', ':'),
    k(0x37, '7', '&', '7', '?'),
    k(0x38, '8', '*', '8', '*'),
    k(0x39, '9', '(', '9', '('),
    k(0x30, '0', ')', '0', ')'),
];

fn is_letter(c: char) -> bool {
    c.is_alphabetic()
}

/// Renders a keystroke the way Windows does: Caps Lock flips the case of
/// letters only, and AltGr uses the AltGr row.
fn render_key(key: &Key, ks: &Keystroke, layout: Layout) -> Option<char> {
    let row = match (layout, ks.altgr) {
        (Layout::EN, false) => key.en,
        (Layout::UK, false) => key.uk,
        (Layout::UK, true) => key.uk_altgr,
        _ => [None, None],
    };
    let base = row[0]?;
    let shifted = if is_letter(base) { ks.shift ^ ks.caps_lock } else { ks.shift };
    row[usize::from(shifted)]
}

/// The fake renderer port: the key tables above.
pub struct TestKeyTables;

impl Renderer for TestKeyTables {
    fn render(&self, keys: &[Keystroke], layout: Layout) -> String {
        keys.iter()
            .filter_map(|ks| KEYS.iter().find(|key| key.vk == ks.vk).and_then(|key| render_key(key, ks, layout)))
            .collect()
    }
}

/// The keystrokes a user makes to type `text` while `layout` is active,
/// without Caps Lock. Panics on a character the tables can't type.
pub fn typed_on(layout: Layout, text: &str) -> Vec<Keystroke> {
    text.chars()
        .map(|c| {
            for key in KEYS {
                for altgr in [false, true] {
                    for shift in [false, true] {
                        // Scan codes are left 0: only the real renderer reads them.
                        let ks = Keystroke { vk: key.vk, scan_code: 0, shift, caps_lock: false, altgr };
                        if render_key(key, &ks, layout) == Some(c) {
                            return ks;
                        }
                    }
                }
            }
            panic!("the test key tables can't type {c:?} under {layout:?}")
        })
        .collect()
}

/// The keystrokes a user makes to type `text` while en is active.
pub fn typed(text: &str) -> Vec<Keystroke> {
    typed_on(Layout::EN, text)
}

pub struct FakePasswordField(pub PasswordField);

impl PasswordFieldCheck for FakePasswordField {
    fn check(&self) -> PasswordField {
        self.0
    }
}

#[derive(Default)]
pub struct FakeLists {
    pub never_convert: Vec<String>,
    pub excluded_apps: Vec<String>,
}

impl ListStore for FakeLists {
    fn never_convert(&self) -> Vec<String> {
        self.never_convert.clone()
    }
    fn excluded_apps(&self) -> Vec<String> {
        self.excluded_apps.clone()
    }
}

/// An Engine wired to the test key tables, outside any password field, with
/// empty lists.
pub fn test_engine() -> Engine {
    Engine::new(Ports {
        renderer: Box::new(TestKeyTables),
        password_field: Box::new(FakePasswordField(PasswordField::No)),
        lists: Box::new(FakeLists::default()),
    })
}
