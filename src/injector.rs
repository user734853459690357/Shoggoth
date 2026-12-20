//! Carries out the Engine's actions by injecting input into the foreground
//! window, as the conversion spike (#6) proved: backspaces, then the Layout
//! switch, then the text as Unicode characters.

use std::mem::size_of;
use std::thread;
use std::time::Duration;

use shoggoth_engine::{Action, Layout};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, PostMessageW, WM_INPUTLANGCHANGEREQUEST};

use crate::layouts::Installed;

/// Tags Shoggoth's own injected events in `dwExtraInfo`, so the hook ignores
/// them ("SHOG").
pub const INJECTED_TAG: usize = 0x5348_4F47;

/// Pause between injected events. Every app tested in the spike took them at
/// 0 ms in one batch; raise this if some app drops events.
const DELAY: Duration = Duration::from_millis(0);

pub struct Injector {
    layouts: Installed,
}

impl Injector {
    pub fn new(layouts: Installed) -> Self {
        Injector { layouts }
    }

    pub fn perform(&self, action: Action) {
        match action {
            Action::Backspace { count } => {
                let inputs: Vec<INPUT> = (0..count).flat_map(|_| press(VK_BACK, 0, KEYBD_EVENT_FLAGS(0))).collect();
                send(&inputs);
            }
            Action::SwitchLayout(layout) => self.switch_layout(layout),
            Action::Type(text) => {
                let inputs: Vec<INPUT> =
                    text.encode_utf16().flat_map(|unit| press(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE)).collect();
                send(&inputs);
            }
        }
    }

    fn switch_layout(&self, layout: Layout) {
        let Some(hkl) = self.layouts.hkl(layout) else {
            log!("No {layout:?} Layout installed to switch to");
            return;
        };
        let window = unsafe { GetForegroundWindow() };
        if let Err(e) = unsafe { PostMessageW(Some(window), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(hkl.0 as isize)) } {
            log!("Layout switch failed: {e}");
        }
    }
}

/// A key's down and up events, tagged as Shoggoth's own.
fn press(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> [INPUT; 2] {
    let event = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: INJECTED_TAG },
        },
    };
    [event(flags), event(flags | KEYEVENTF_KEYUP)]
}

/// Injects the events in one batch, or one by one when [`DELAY`] is set.
fn send(inputs: &[INPUT]) {
    let size = size_of::<INPUT>() as i32;
    let sent = if DELAY.is_zero() {
        unsafe { SendInput(inputs, size) }
    } else {
        inputs
            .iter()
            .map(|input| {
                let sent = unsafe { SendInput(std::slice::from_ref(input), size) };
                thread::sleep(DELAY);
                sent
            })
            .sum()
    };
    if sent as usize != inputs.len() {
        log!("SendInput accepted {sent} of {} events", inputs.len());
    }
}
