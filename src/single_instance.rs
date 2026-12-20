//! At most one Shoggoth per user session, so two keyboard hooks never compete.

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::w;

/// Proof that this process is the only Shoggoth. Dropping it lets the next
/// launch run.
pub struct Instance(HANDLE);

/// Claims the session's single Shoggoth slot, or returns `None` if another
/// Shoggoth may already hold it. If the slot can't even be checked, Shoggoth
/// doesn't run: two hooks competing would be worse than none.
pub fn claim() -> Option<Instance> {
    // "Local\": per session, so another signed-in user can run their own.
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, w!("Local\\Shoggoth.SingleInstance")) };
    let error = unsafe { GetLastError() };
    if handle.is_null() {
        log!("CreateMutexW failed ({error}).");
        return None;
    }
    if error == ERROR_ALREADY_EXISTS {
        unsafe { CloseHandle(handle) };
        return None;
    }
    Some(Instance(handle))
}

impl Drop for Instance {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}
