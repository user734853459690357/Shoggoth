//! The hooks, on the main thread: `WH_KEYBOARD_LL` for keys, `WH_MOUSE_LL` for
//! clicks, and a WinEvent hook for foreground-window changes.
//!
//! The low-level callbacks must return quickly, or Windows silently removes
//! the hook (`LowLevelHooksTimeout`). So they only track modifier state, turn
//! what happened into an Engine [`Event`] and hand it to the worker; they
//! never render, score or inject. Never set a breakpoint here: log instead.

use std::cell::RefCell;

use shoggoth_engine::{Event, Keystroke, Layout};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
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

/// The installed hooks. Dropping it removes them.
pub struct Hook {
    keyboard: HHOOK,
    mouse: Option<HHOOK>,
    foreground: Option<HWINEVENTHOOK>,
}

/// Installs the hooks on this thread, which must run a message loop.
pub fn install(events: Events) -> windows::core::Result<Hook> {
    let caps_lock = unsafe { GetKeyState(VK_CAPITAL.0.into()) } & 1 != 0;
    STATE.with_borrow_mut(|state| {
        *state = Some(State { events, caps_lock, caps_lock_held: false })
    });
    let mut hook = Hook { keyboard: HHOOK::default(), mouse: None, foreground: None };
    // Built up one hook at a time, so a failure drops (and removes) the ones
    // already installed.
    hook.keyboard = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_callback), None, 0) }?;
    hook.mouse = Some(unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_callback), None, 0) }?);
    let foreground = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(foreground_callback),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };
    if foreground.is_invalid() {
        return Err(windows::core::Error::from_thread());
    }
    hook.foreground = Some(foreground);
    Ok(hook)
}

impl Drop for Hook {
    fn drop(&mut self) {
        if let Some(foreground) = self.foreground {
            let _ = unsafe { UnhookWinEvent(foreground) };
        }
        if let Some(mouse) = self.mouse {
            let _ = unsafe { UnhookWindowsHookEx(mouse) };
        }
        if !self.keyboard.is_invalid() {
            let _ = unsafe { UnhookWindowsHookEx(self.keyboard) };
        }
        STATE.with_borrow_mut(|state| *state = None);
    }
}

fn send(event: Event) {
    STATE.with_borrow(|state| {
        if let Some(state) = state {
            state.events.send(event);
        }
    });
}

/// A click anywhere may move the caret, so the word is dropped.
unsafe extern "system" fn mouse_callback(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32
        && matches!(wparam.0 as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN)
    {
        send(Event::MouseClick);
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// Runs from this thread's message loop (`WINEVENT_OUTOFCONTEXT`).
unsafe extern "system" fn foreground_callback(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _window: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    send(Event::ForegroundChange);
}

unsafe extern "system" fn keyboard_callback(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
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
    if is_modifier(vk) {
        return;
    }
    if chord {
        // Ctrl, Alt and Win chords are commands (Ctrl+V, Ctrl+Backspace,
        // Win+Space...), and may move the caret or change the text.
        state.events.send(Event::Reset);
        return;
    }
    let event = match vk {
        // AltGr+Space is neither a command nor a word's end.
        VK_SPACE if altgr => return,
        VK_SPACE => Event::Space,
        VK_RETURN => Event::Enter,
        VK_TAB => Event::Tab,
        VK_BACK => Event::Backspace,
        // With or without Shift: moving the caret or selecting loses the word.
        VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_HOME | VK_END | VK_PRIOR | VK_NEXT | VK_DELETE | VK_ESCAPE => {
            Event::Reset
        }
        _ => return on_character_key(state, key, vk, layout, altgr, held(VK_SHIFT)),
    };
    state.events.send(event);
}

/// A key that may type a character, AltGr ones included: it joins the word.
fn on_character_key(state: &State, key: &KBDLLHOOKSTRUCT, vk: VIRTUAL_KEY, layout: Option<Layout>, altgr: bool, shift: bool) {
    if !types_a_character(vk) {
        return;
    }
    let Some(layout) = layout else { return };
    state.events.send(Event::Key(Keystroke {
        layout,
        vk: vk.0,
        scan_code: key.scanCode as u16,
        shift,
        caps_lock: state.caps_lock,
        altgr,
    }));
}

/// Letters, digits, the punctuation keys (which are letters under uk) and the
/// numeric keypad's digits and operators.
fn types_a_character(vk: VIRTUAL_KEY) -> bool {
    matches!(vk.0, 0x30..=0x39 | 0x41..=0x5A | 0x60..=0x6B | 0x6D..=0x6F | 0xBA..=0xC0 | 0xDB..=0xDF | 0xE2)
}

/// Shift, Ctrl, Alt, Win and the lock keys: pressed alone, they leave the word as it is.
fn is_modifier(vk: VIRTUAL_KEY) -> bool {
    matches!(
        vk,
        VK_SHIFT | VK_LSHIFT | VK_RSHIFT | VK_CONTROL | VK_LCONTROL | VK_RCONTROL | VK_MENU | VK_LMENU | VK_RMENU
            | VK_LWIN | VK_RWIN | VK_CAPITAL | VK_NUMLOCK | VK_SCROLL
    )
}
