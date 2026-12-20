//! At most one Shoggoth per user session, so two keyboard hooks never compete.

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::w;

/// Proof that this process is the only Shoggoth. Dropping it lets the next
/// launch run.
pub struct Instance(HANDLE);

/// Claims the session's single Shoggoth slot, or returns `None` if another
/// Shoggoth may already hold it. If the slot can't even be checked, Shoggoth
/// doesn't run: two hooks competing would be worse than none.
pub fn claim() -> Option<Instance> {
    // "Local\": per session, so another signed-in user can run their own.
    let handle = match unsafe { CreateMutexW(None, false, w!("Local\\Shoggoth.SingleInstance")) } {
        Ok(handle) => handle,
        Err(e) => {
            log!("CreateMutexW failed: {e}");
            return None;
        }
    };
    // CreateMutexW succeeds on an existing mutex and says so here.
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        let _ = unsafe { CloseHandle(handle) };
        return None;
    }
    Some(Instance(handle))
}

impl Drop for Instance {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
