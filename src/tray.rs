//! The tray icon and its menu, on the main thread's Win32 message loop.

use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT, CTRL_CLOSE_EVENT, SetConsoleCtrlHandler};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::BOOL;
use windows_sys::w;

/// The message Windows sends the tray window when the icon is clicked.
const WM_TRAY: u32 = WM_APP + 1;
const ICON_ID: u32 = 1;
const MENU_QUIT: usize = 1;

/// The tray window, for the console Ctrl+C handler (which runs on its own thread).
static WINDOW: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(null_mut());
/// Sent by Explorer when the taskbar is recreated (e.g. after Explorer restarts):
/// every tray icon has to be added again.
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

/// Shows the tray icon and runs the message loop until the user picks Quit.
pub fn run() {
    unsafe {
        let instance = GetModuleHandleW(null());
        let class = w!("Shoggoth.Tray");
        let wc = WNDCLASSW { lpfnWndProc: Some(window_proc), hInstance: instance, lpszClassName: class, ..zeroed() };
        if RegisterClassW(&wc) == 0 {
            log!("RegisterClassW failed");
            return;
        }
        TASKBAR_CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), Ordering::Relaxed);

        // A hidden top-level window: it is never shown, but unlike a
        // message-only window it receives the TaskbarCreated broadcast.
        let hwnd = CreateWindowExW(0, class, w!("Shoggoth"), WS_OVERLAPPED, 0, 0, 0, 0, null_mut(), null_mut(), instance, null());
        if hwnd.is_null() {
            log!("CreateWindowExW failed");
            return;
        }
        WINDOW.store(hwnd, Ordering::Relaxed);
        add_icon(hwnd);
        SetConsoleCtrlHandler(Some(on_console_ctrl), 1);

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut data: NOTIFYICONDATAW = unsafe { zeroed() };
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = ICON_ID;
    data
}

fn add_icon(hwnd: HWND) {
    let mut data = icon_data(hwnd);
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    data.uCallbackMessage = WM_TRAY;
    // The stock application icon until #24 embeds Shoggoth's own.
    data.hIcon = unsafe { LoadIconW(null_mut(), IDI_APPLICATION) };
    let tip: Vec<u16> = "Shoggoth".encode_utf16().collect();
    data.szTip[..tip.len()].copy_from_slice(&tip);
    if unsafe { Shell_NotifyIconW(NIM_ADD, &data) } == 0 {
        log!("Shell_NotifyIconW(NIM_ADD) failed");
    }
}

fn remove_icon(hwnd: HWND) {
    unsafe { Shell_NotifyIconW(NIM_DELETE, &icon_data(hwnd)) };
}

fn show_menu(hwnd: HWND) {
    unsafe {
        let menu = CreatePopupMenu();
        AppendMenuW(menu, MF_STRING, MENU_QUIT, w!("Quit"));
        let mut at = POINT { x: 0, y: 0 };
        GetCursorPos(&mut at);
        // Without this the menu doesn't close when the user clicks elsewhere.
        SetForegroundWindow(hwnd);
        let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, at.x, at.y, 0, hwnd, null());
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        if picked as usize == MENU_QUIT {
            DestroyWindow(hwnd);
        }
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_TRAY => {
            let mouse = (lparam & 0xFFFF) as u32;
            if mouse == WM_RBUTTONUP || mouse == WM_CONTEXTMENU {
                show_menu(hwnd);
            }
            0
        }
        WM_CLOSE => {
            unsafe { DestroyWindow(hwnd) };
            0
        }
        WM_DESTROY => {
            remove_icon(hwnd);
            unsafe { PostQuitMessage(0) };
            0
        }
        _ if msg != 0 && msg == TASKBAR_CREATED.load(Ordering::Relaxed) => {
            add_icon(hwnd);
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Ctrl+C in the console (debug runs from WSL) quits like the menu does, so the
/// tray icon doesn't linger.
unsafe extern "system" fn on_console_ctrl(kind: u32) -> BOOL {
    if matches!(kind, CTRL_C_EVENT | CTRL_BREAK_EVENT | CTRL_CLOSE_EVENT) {
        let hwnd = WINDOW.load(Ordering::Relaxed);
        if !hwnd.is_null() {
            unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
            return 1;
        }
    }
    0
}
