//! PROTOTYPE: throwaway conversion spike (wayfinder ticket #6). Never merged.
//!
//! Question: where does backspace-then-retype Conversion break, and how much
//! delay between injected events do real apps need?
//!
//! Keys:
//!   F8          convert the word typed so far (press it BEFORE Space)
//!   F9          cycle the delay between injected events: 0, 2, 5, 10, 20 ms
//!   Ctrl+C      (in this console) quit
//!
//! Uses `windows-sys` (raw bindings) rather than `windows` to keep the spike
//! small; both are Microsoft's crates and link the same way.

use std::mem::{size_of, zeroed};
use std::sync::{mpsc, Mutex, OnceLock};
use std::{ptr, thread, time::Duration};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Marks our own injected events so the hook ignores them ("SHOG").
const TAG: usize = 0x5348_4F47;
const DELAYS_MS: [u64; 5] = [0, 2, 5, 10, 20];

#[derive(Clone, Copy)]
struct Key {
    vk: u32,
    sc: u32,
    shift: bool,
    caps: bool,
}

enum Job {
    Log(String),
    Convert { keys: Vec<Key>, delay: u64, fg: usize },
}

struct State {
    buf: Vec<Key>,
    shift_l: bool,
    shift_r: bool,
    ctrl: bool,
    caps: bool,
    delay_idx: usize,
    fg: usize,
    en: usize,
    uk: usize,
    tx: mpsc::Sender<Job>,
}

static STATE: OnceLock<Mutex<State>> = OnceLock::new();

/// Renders keystrokes as the text they would produce under one layout.
fn render(keys: &[Key], hkl: usize) -> String {
    let mut out = Vec::new();
    for k in keys {
        let mut ks = [0u8; 256];
        if k.shift {
            ks[VK_SHIFT as usize] = 0x80;
        }
        if k.caps {
            ks[VK_CAPITAL as usize] = 0x01;
        }
        let mut buf = [0u16; 8];
        // Flag 4: don't disturb the kernel's dead-key state (Win10 1607+).
        let n = unsafe { ToUnicodeEx(k.vk, k.sc, ks.as_ptr(), buf.as_mut_ptr(), 8, 4, hkl as HKL) };
        if n > 0 {
            out.extend_from_slice(&buf[..n as usize]);
        }
    }
    String::from_utf16_lossy(&out)
}

fn proc_name(hwnd: usize) -> String {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd as HWND, &mut pid);
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return format!("pid {pid} (no access)");
        }
        let mut buf = [0u16; 260];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
        CloseHandle(h);
        if ok == 0 {
            return format!("pid {pid}");
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        path.rsplit('\\').next().unwrap_or(&path).to_string()
    }
}

fn lang_name(hkl: usize) -> &'static str {
    match hkl & 0x3FF {
        0x09 => "en",
        0x22 => "uk",
        _ => "other",
    }
}

unsafe extern "system" fn hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let kb = &*(lp as *const KBDLLHOOKSTRUCT);
        if kb.dwExtraInfo != TAG && handle(wp as u32, kb) {
            return 1; // swallow
        }
    }
    CallNextHookEx(ptr::null_mut(), code, wp, lp)
}

/// Runs inside the hook callback: must stay fast. Printing happens on the
/// worker thread, because a blocked console would stall the hook.
fn handle(msg: u32, kb: &KBDLLHOOKSTRUCT) -> bool {
    let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
    let up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
    if !down && !up {
        return false;
    }
    let mut s = STATE.get().unwrap().lock().unwrap();
    let vk = kb.vkCode;
    let ours = vk == VK_F8 as u32 || vk == VK_F9 as u32;

    match vk as u16 {
        VK_LSHIFT => s.shift_l = down,
        VK_RSHIFT => s.shift_r = down,
        VK_LCONTROL | VK_RCONTROL => s.ctrl = down,
        VK_CAPITAL if down => s.caps = !s.caps,
        _ => {}
    }
    if !down {
        return ours;
    }

    let injected = kb.flags & LLKHF_INJECTED != 0;
    let fg = unsafe { GetForegroundWindow() } as usize;
    if fg != s.fg {
        s.fg = fg;
        s.buf.clear();
        let _ = s.tx.send(Job::Log(format!("── focus → {}", proc_name(fg))));
    }

    match vk as u16 {
        VK_F8 => {
            let keys = std::mem::take(&mut s.buf);
            let delay = DELAYS_MS[s.delay_idx];
            let _ = s.tx.send(Job::Convert { keys, delay, fg });
            return true;
        }
        VK_F9 => {
            s.delay_idx = (s.delay_idx + 1) % DELAYS_MS.len();
            let _ = s.tx.send(Job::Log(format!("delay between injected events: {} ms", DELAYS_MS[s.delay_idx])));
            return true;
        }
        VK_SPACE | VK_RETURN | VK_TAB => {
            s.buf.clear();
            let _ = s.tx.send(Job::Log("   word ended".into()));
            return false;
        }
        VK_BACK => {
            s.buf.pop();
        }
        VK_ESCAPE | VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_HOME | VK_END | VK_PRIOR | VK_NEXT
        | VK_DELETE => s.buf.clear(),
        VK_LSHIFT | VK_RSHIFT | VK_LCONTROL | VK_RCONTROL | VK_CAPITAL | VK_LMENU | VK_RMENU => {}
        _ if s.ctrl || kb.flags & LLKHF_ALTDOWN != 0 => s.buf.clear(),
        _ => {
            let k = Key { vk, sc: kb.scanCode, shift: s.shift_l || s.shift_r, caps: s.caps };
            if !render(&[k], s.en).is_empty() || !render(&[k], s.uk).is_empty() {
                s.buf.push(k);
            }
        }
    }
    let line = format!(
        "   key vk={vk:#04x}{}  buffer: en \"{}\"  uk \"{}\"",
        if injected { " (injected by someone else)" } else { "" },
        render(&s.buf, s.en),
        render(&s.buf, s.uk),
    );
    let _ = s.tx.send(Job::Log(line));
    false
}

fn ev(vk: u16, scan: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: TAG } },
    }
}

/// Returns how many events Windows accepted.
fn send(evs: &[INPUT], delay: u64) -> u32 {
    let size = size_of::<INPUT>() as i32;
    if delay == 0 {
        return unsafe { SendInput(evs.len() as u32, evs.as_ptr(), size) };
    }
    let mut n = 0;
    for e in evs {
        n += unsafe { SendInput(1, e, size) };
        thread::sleep(Duration::from_millis(delay));
    }
    n
}

fn convert(keys: Vec<Key>, delay: u64, fg: usize, en: usize, uk: usize) {
    if keys.is_empty() {
        println!("!! nothing to convert (press F8 before Space)");
        return;
    }
    let hwnd = fg as HWND;
    let tid = unsafe { GetWindowThreadProcessId(hwnd, ptr::null_mut()) };
    let before = unsafe { GetKeyboardLayout(tid) } as usize;
    let (from, target) = if lang_name(before) == "uk" { (uk, en) } else { (en, uk) };
    let typed = render(&keys, from);
    let text = render(&keys, target);

    let mut backs = Vec::new();
    for _ in 0..keys.len() {
        backs.push(ev(VK_BACK, 0, 0));
        backs.push(ev(VK_BACK, 0, KEYEVENTF_KEYUP));
    }
    let mut chars = Vec::new();
    for u in text.encode_utf16() {
        chars.push(ev(0, u, KEYEVENTF_UNICODE));
        chars.push(ev(0, u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
    }

    let sent_backs = send(&backs, delay);
    let posted = unsafe { PostMessageW(hwnd, WM_INPUTLANGCHANGEREQUEST, 0, target as isize) };
    let sent_chars = send(&chars, delay);
    thread::sleep(Duration::from_millis(150));
    let after = unsafe { GetKeyboardLayout(tid) } as usize;

    println!("══ CONVERSION in {}", proc_name(fg));
    println!("   \"{typed}\" → \"{text}\"   delay {delay} ms");
    println!("   backspaces accepted {sent_backs}/{}   chars accepted {sent_chars}/{}", backs.len(), chars.len());
    println!(
        "   layout switch posted: {}   layout before {} → after {}  {}",
        posted != 0,
        lang_name(before),
        lang_name(after),
        if lang_name(after) == lang_name(target) { "✓" } else { "✗ did not switch" },
    );
    println!("   → check the app: is the text exactly \"{text}\"? any leftover or missing letters?");
}

fn main() {
    let mut list: [HKL; 16] = [ptr::null_mut(); 16];
    let n = unsafe { GetKeyboardLayoutList(16, list.as_mut_ptr()) } as usize;
    let find = |lang| list[..n].iter().map(|h| *h as usize).find(|h| h & 0x3FF == lang);
    let (Some(en), Some(uk)) = (find(0x09), find(0x22)) else {
        eprintln!("Need both an English and a Ukrainian keyboard layout installed in Windows.");
        std::process::exit(1);
    };

    let (tx, rx) = mpsc::channel::<Job>();
    thread::spawn(move || {
        for job in rx {
            match job {
                Job::Log(s) => println!("{s}"),
                Job::Convert { keys, delay, fg } => convert(keys, delay, fg, en, uk),
            }
        }
    });

    let caps = unsafe { GetKeyState(VK_CAPITAL as i32) } & 1 != 0;
    let state = State { buf: Vec::new(), shift_l: false, shift_r: false, ctrl: false, caps, delay_idx: 0, fg: 0, en, uk, tx };
    let _ = STATE.set(Mutex::new(state));

    let h = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), GetModuleHandleW(ptr::null()), 0) };
    if h.is_null() {
        eprintln!("SetWindowsHookExW failed: {}", unsafe { GetLastError() });
        std::process::exit(1);
    }

    println!("PROTOTYPE conversion spike: hook installed.");
    println!("Type a word in the wrong layout in any app, then press F8 (before Space).");
    println!("F9          cycles the delay between injected events (starts at 0 ms). Ctrl+C here quits.\n");

    let mut msg: MSG = unsafe { zeroed() };
    while unsafe { GetMessageW(&mut msg, ptr::null_mut(), 0, 0) } > 0 {
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
