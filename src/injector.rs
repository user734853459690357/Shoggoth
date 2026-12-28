//! Carries out the Engine's actions by injecting input into the foreground
//! window, as the conversion spike (#6) proved: backspaces, then the Layout
//! switch, then the text as Unicode characters.

use std::mem::size_of;
use std::thread;
use std::time::Duration;

use shoggoth_engine::{Action, Layout};
use windows::Win32::Foundation::{CloseHandle, LPARAM, WPARAM};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, PostMessageW, WM_INPUTLANGCHANGEREQUEST};
use windows::core::PWSTR;

use crate::layouts::Installed;

/// Tags Shoggoth's own injected events in `dwExtraInfo`, so the hook ignores
/// them ("SHOG").
pub const INJECTED_TAG: usize = 0x5348_4F47;

/// Pause between injected events. Every app tested in the spike took them at
/// 0 ms in one batch; [`APP_DELAYS`] slows down the apps that can't.
const DELAY: Duration = Duration::from_millis(0);

/// Apps that need a pause between injected events, by process name.
///
/// Notepad's autocorrect runs when a word ends with Space and clashes with a
/// Conversion arriving at once: the retyped letters come out as spaces. With
/// 10 ms between events, the letters arrive after it is done (found by hand
/// while testing #13).
const APP_DELAYS: &[(&str, Duration)] = &[("notepad.exe", Duration::from_millis(10))];

pub struct Injector {
    layouts: Installed,
}

impl Injector {
    pub fn new(layouts: Installed) -> Self {
        Injector { layouts }
    }

    pub fn perform(&self, action: Action) {
        let delay = foreground_delay();
        match action {
            Action::Backspace { count } => {
                let inputs: Vec<INPUT> = (0..count).flat_map(|_| press(VK_BACK, 0, KEYBD_EVENT_FLAGS(0))).collect();
                send(&inputs, delay);
            }
            Action::SwitchLayout(layout) => self.switch_layout(layout),
            Action::Type(text) => {
                let inputs: Vec<INPUT> =
                    text.encode_utf16().flat_map(|unit| press(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE)).collect();
                send(&inputs, delay);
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

/// The pause between injected events for the foreground app.
fn foreground_delay() -> Duration {
    let Some(name) = foreground_process_name() else { return DELAY };
    APP_DELAYS.iter().find(|(app, _)| name.eq_ignore_ascii_case(app)).map_or(DELAY, |&(_, delay)| delay)
}

/// The executable name of the foreground window's process, e.g. `notepad.exe`.
fn foreground_process_name() -> Option<String> {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut path = [0u16; 260];
    let mut len = path.len() as u32;
    let named = unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut len) };
    let _ = unsafe { CloseHandle(process) };
    named.ok()?;
    let path = String::from_utf16_lossy(&path[..len as usize]);
    path.rsplit('\\').next().map(str::to_owned)
}

/// Injects the events in one batch, or one by one when `delay` is set.
fn send(inputs: &[INPUT], delay: Duration) {
    let size = size_of::<INPUT>() as i32;
    let sent = if delay.is_zero() {
        unsafe { SendInput(inputs, size) }
    } else {
        inputs
            .iter()
            .map(|input| {
                let sent = unsafe { SendInput(std::slice::from_ref(input), size) };
                thread::sleep(delay);
                sent
            })
            .sum()
    };
    if sent as usize != inputs.len() {
        log!("SendInput accepted {sent} of {} events", inputs.len());
    }
}
