//! Shoggoth: notices words typed in the wrong keyboard Layout and fixes them.
//!
//! This binary is the Win32 shell around `shoggoth_engine`. Two threads:
//! - the main thread owns the keyboard hook, the tray and the Win32 message
//!   loop;
//! - the worker thread owns the Engine and carries out its actions.

/// Debug builds print to the console (the WSL terminal under `cargo run`).
/// Release builds compile logging out entirely, so typed text can never reach
/// a log.
macro_rules! log {
    ($($arg:tt)*) => {
        if cfg!(debug_assertions) {
            eprintln!($($arg)*);
        }
    };
}

#[cfg(windows)]
mod hook;
#[cfg(windows)]
mod injector;
#[cfg(windows)]
mod layouts;
#[cfg(windows)]
mod ports;
#[cfg(windows)]
mod single_instance;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod worker;

#[cfg(windows)]
fn main() {
    // Held for the whole run: while it exists, later launches exit.
    let Some(_instance) = single_instance::claim() else {
        log!("Shoggoth is already running (or the single-instance check failed); exiting.");
        return;
    };

    let worker = worker::spawn();
    // The hook runs on this thread, so the tray's message loop serves it.
    let hook = match hook::install(worker.events()) {
        Ok(hook) => hook,
        Err(e) => {
            log!("Installing the keyboard hook failed: {e}");
            worker.stop();
            return;
        }
    };
    log!("Shoggoth started.");
    tray::run(); // returns after Quit
    drop(hook);
    worker.stop();
    log!("Shoggoth stopped.");
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Shoggoth runs on Windows only. Use `cargo run` (it builds for Windows by default).");
    std::process::exit(1);
}
