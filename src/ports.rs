//! The Windows side of the Engine's ports.
//!
//! Placeholders for the walking skeleton: nothing feeds the Engine events yet,
//! so none of these is consulted. Each answers safely (never "convert") until
//! its ticket replaces it: the `ToUnicodeEx` renderer (#13), the UI Automation
//! password-field check (#23), and the list files (#20, #22).

use shoggoth_engine::{Keystroke, Layout, ListStore, PasswordField, PasswordFieldCheck, Ports, Renderer};

struct NoRenderer;

impl Renderer for NoRenderer {
    fn render(&self, _keys: &[Keystroke], _layout: Layout) -> String {
        String::new()
    }
}

struct NoPasswordFieldCheck;

impl PasswordFieldCheck for NoPasswordFieldCheck {
    fn check(&self) -> PasswordField {
        PasswordField::Unknown
    }
}

struct NoLists;

impl ListStore for NoLists {
    fn never_convert(&self) -> Vec<String> {
        Vec::new()
    }
    fn excluded_apps(&self) -> Vec<String> {
        Vec::new()
    }
}

pub fn windows_ports() -> Ports {
    Ports {
        renderer: Box::new(NoRenderer),
        password_field: Box::new(NoPasswordFieldCheck),
        lists: Box::new(NoLists),
    }
}
