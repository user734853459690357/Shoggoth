//! At most one Shoggoth per user session, so two keyboard hooks never compete.

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::w;

/// Proof that this process is the only Shoggoth. Dropping it lets the next
/// launch run.
pub struct Instance(HANDLE);

/// Claims the session's single Shoggoth slot, or returns `None` if another
/// Shoggoth already holds it.
pub fn claim() -> Option<Instance> {
    // "Local\": per session, so another signed-in user can run their own.
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, w!("Local\\Shoggoth.SingleInstance")) };
    let already_running = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    if handle.is_null() {
        // Couldn't create the mutex at all: running unguarded beats not running.
        log!("CreateMutexW failed ({}); running without the single-instance guard.", unsafe { GetLastError() });
        return Some(Instance(handle));
    }
    if already_running {
        unsafe { CloseHandle(handle) };
        return None;
    }
    Some(Instance(handle))
}

impl Drop for Instance {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseHandle(self.0) };
        }
    }
}
