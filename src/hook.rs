//! The `WH_KEYBOARD_LL` hook, on the main thread.
//!
//! The callback must return quickly, or Windows silently removes the hook
//! (`LowLevelHooksTimeout`). So it only tracks modifier state, turns a key
//! press into an Engine [`Event`] and hands it to the worker; it never renders,
//! scores or injects. Never set a breakpoint here: log instead.

use std::cell::RefCell;

use shoggoth_engine::{Event, Keystroke, Layout};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::injector::INJECTED_TAG;
use crate::layouts;
use crate::worker::Events;

struct State {
    events: Events,
    caps_lock: bool,
    /// Whether Caps Lock is held, so its auto-repeat doesn't toggle again.
    caps_lock_held: bool,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// The installed hook. Dropping it removes the hook.
pub struct Hook(HHOOK);

/// Installs the hook on this thread, which must run a message loop.
pub fn install(events: Events) -> windows::core::Result<Hook> {
    let caps_lock = unsafe { GetKeyState(VK_CAPITAL.0.into()) } & 1 != 0;
    STATE.with_borrow_mut(|state| {
        *state = Some(State { events, caps_lock, caps_lock_held: false })
    });
    let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(callback), None, 0) }?;
    Ok(Hook(hook))
}

impl Drop for Hook {
    fn drop(&mut self) {
        let _ = unsafe { UnhookWindowsHookEx(self.0) };
        STATE.with_borrow_mut(|state| *state = None);
    }
}

unsafe extern "system" fn callback(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let key = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        // Shoggoth's own injected keys never reach the Engine, so it never
        // converts its own output.
        if key.dwExtraInfo != INJECTED_TAG {
            let message = wparam.0 as u32;
            let down = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
            STATE.with_borrow_mut(|state| {
                if let Some(state) = state {
                    on_key(state, key, down);
                }
            });
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn on_key(state: &mut State, key: &KBDLLHOOKSTRUCT, down: bool) {
    let vk = VIRTUAL_KEY(key.vkCode as u16);
    if vk == VK_CAPITAL {
        if down && !state.caps_lock_held {
            state.caps_lock = !state.caps_lock;
        }
        state.caps_lock_held = down;
    }
    if !down {
        return;
    }
    // Modifiers are read as they are now, not tracked from their own events,
    // so a key-up the hook never sees (e.g. Win+L) can't leave one stuck.
    let held = |vk: VIRTUAL_KEY| unsafe { GetAsyncKeyState(vk.0.into()) } < 0;
    let layout = layouts::foreground_layout();
    // Right Alt is AltGr on uk, and plain Alt on en. AltGr also presses a fake
    // left Ctrl, so Ctrl counts only without it.
    let right_alt = held(VK_RMENU);
    let altgr = right_alt && layout == Some(Layout::UK);
    let chord = held(VK_LMENU)
        || held(VK_LWIN)
        || held(VK_RWIN)
        || (right_alt && !altgr)
        || (held(VK_CONTROL) && !altgr);
    if vk == VK_SPACE {
        // Win+Space, Alt+Space and the like are commands, not a word's end.
        // Other chords and keys reset the word once the word boundaries (#17)
        // arrive; until then they are not forwarded.
        if !chord && !altgr {
            state.events.send(Event::Space);
        }
        return;
    }
    if chord || !types_a_character(vk) {
        return;
    }
    let Some(layout) = layout else { return };
    state.events.send(Event::Key(Keystroke {
        layout,
        vk: vk.0,
        scan_code: key.scanCode as u16,
        shift: held(VK_SHIFT),
        caps_lock: state.caps_lock,
        altgr,
    }));
}

/// Letters, digits and the punctuation keys (which are letters under uk).
fn types_a_character(vk: VIRTUAL_KEY) -> bool {
    matches!(vk.0, 0x30..=0x39 | 0x41..=0x5A | 0xBA..=0xC0 | 0xDB..=0xDF | 0xE2)
}
