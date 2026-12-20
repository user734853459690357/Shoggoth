//! The `WH_KEYBOARD_LL` hook, on the main thread.
//!
//! The callback must return quickly, or Windows silently removes the hook
//! (`LowLevelHooksTimeout`). So it only tracks modifier state, turns a key
//! press into an Engine [`Event`] and hands it to the worker; it never renders,
//! scores or injects. Never set a breakpoint here: log instead.

use std::cell::RefCell;

use shoggoth_engine::{Event, Keystroke};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::injector::INJECTED_TAG;
use crate::layouts;
use crate::worker::Events;

struct State {
    events: Events,
    left_shift: bool,
    right_shift: bool,
    caps_lock: bool,
    /// Right Alt, which is AltGr on the uk Layout.
    altgr: bool,
    ctrl: bool,
    alt: bool,
    win: bool,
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
        *state = Some(State {
            events,
            left_shift: false,
            right_shift: false,
            caps_lock,
            altgr: false,
            ctrl: false,
            alt: false,
            win: false,
        })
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
    match vk {
        VK_LSHIFT => state.left_shift = down,
        VK_RSHIFT => state.right_shift = down,
        VK_RMENU => state.altgr = down,
        VK_LMENU => state.alt = down,
        VK_LCONTROL | VK_RCONTROL => state.ctrl = down,
        VK_LWIN | VK_RWIN => state.win = down,
        VK_CAPITAL if down => state.caps_lock = !state.caps_lock,
        _ => {}
    }
    if !down {
        return;
    }
    if vk == VK_SPACE {
        state.events.send(Event::Space);
        return;
    }
    // AltGr also presses a fake left Ctrl, so Ctrl alone counts as a chord
    // only without AltGr. Chords and other keys reset the word once the word
    // boundaries (#17) arrive; until then they are not forwarded.
    let chord = state.alt || state.win || (state.ctrl && !state.altgr);
    if chord || !types_a_character(vk) {
        return;
    }
    let Some(layout) = layouts::foreground() else { return };
    state.events.send(Event::Key(Keystroke {
        layout,
        vk: vk.0,
        scan_code: key.scanCode as u16,
        shift: state.left_shift || state.right_shift,
        caps_lock: state.caps_lock,
        altgr: state.altgr,
    }));
}

/// Letters, digits and the punctuation keys (which are letters under uk).
fn types_a_character(vk: VIRTUAL_KEY) -> bool {
    matches!(vk.0, 0x30..=0x39 | 0x41..=0x5A | 0xBA..=0xC0 | 0xDB..=0xDF | 0xE2)
}
