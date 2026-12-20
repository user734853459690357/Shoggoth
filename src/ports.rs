//! The Windows side of the Engine's ports.
//!
//! The renderer is real (`ToUnicodeEx`). The others are placeholders that
//! answer safely until their tickets replace them: the UI Automation
//! password-field check (#23) and the list files (#20, #22).

use shoggoth_engine::{Keystroke, Layout, ListStore, PasswordField, PasswordFieldCheck, Ports, Renderer};
use windows::Win32::UI::Input::KeyboardAndMouse::{ToUnicodeEx, VK_CAPITAL, VK_CONTROL, VK_MENU, VK_SHIFT};

use crate::layouts::Installed;

/// Renders keystrokes with `ToUnicodeEx`, under the installed HKL for each
/// Layout. A Layout that isn't installed renders nothing.
struct ToUnicodeRenderer {
    layouts: Installed,
}

/// `ToUnicodeEx` flag: leave the kernel's dead-key state alone (Windows 10
/// 1607+), so rendering never disturbs what the user is typing.
const KEEP_KEYBOARD_STATE: u32 = 1 << 2;

impl Renderer for ToUnicodeRenderer {
    fn render(&self, keys: &[Keystroke], layout: Layout) -> String {
        let Some(hkl) = self.layouts.hkl(layout) else { return String::new() };
        let mut text = Vec::new();
        for key in keys {
            let mut state = [0u8; 256];
            if key.shift {
                state[usize::from(VK_SHIFT.0)] = 0x80;
            }
            if key.caps_lock {
                state[usize::from(VK_CAPITAL.0)] = 0x01; // toggled on
            }
            if key.altgr {
                // AltGr is Ctrl+Alt to the layout's tables.
                state[usize::from(VK_CONTROL.0)] = 0x80;
                state[usize::from(VK_MENU.0)] = 0x80;
            }
            let mut out = [0u16; 8];
            let written = unsafe {
                ToUnicodeEx(key.vk.into(), key.scan_code.into(), &state, &mut out, KEEP_KEYBOARD_STATE, Some(hkl))
            };
            // Negative: a dead key, which types nothing by itself.
            if written > 0 {
                text.extend_from_slice(&out[..written as usize]);
            }
        }
        String::from_utf16_lossy(&text)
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

pub fn windows_ports(layouts: Installed) -> Ports {
    Ports {
        renderer: Box::new(ToUnicodeRenderer { layouts }),
        password_field: Box::new(NoPasswordFieldCheck),
        lists: Box::new(NoLists),
    }
}
