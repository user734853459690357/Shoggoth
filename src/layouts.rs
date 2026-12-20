//! Maps the Engine's Layouts to the Windows keyboard layouts (HKLs) installed
//! for this user, and back.

use shoggoth_engine::Layout;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList, HKL};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

/// The primary language ID each Layout's HKL carries in its low bits.
fn primary_language(layout: Layout) -> usize {
    match layout {
        Layout::UK => 0x22, // LANG_UKRAINIAN
        _ => 0x09,          // LANG_ENGLISH
    }
}

/// Which Layout an HKL belongs to, if it is one Shoggoth converts between.
pub fn layout_of(hkl: HKL) -> Option<Layout> {
    let language = hkl.0 as usize & 0x3FF;
    Layout::ALL.into_iter().find(|&layout| primary_language(layout) == language)
}

/// The Layout active in the foreground window, if it is one Shoggoth knows.
/// Cheap enough for the hook callback: no messages are sent.
pub fn foreground() -> Option<Layout> {
    let thread = unsafe { GetWindowThreadProcessId(GetForegroundWindow(), None) };
    layout_of(unsafe { GetKeyboardLayout(thread) })
}

/// The HKLs installed for each Layout, read once at startup. Kept as
/// addresses so it can move to the worker thread.
#[derive(Clone, Copy, Default)]
pub struct Installed {
    en: Option<usize>,
    uk: Option<usize>,
}

impl Installed {
    pub fn read() -> Self {
        let mut list = [HKL::default(); 32];
        let count = unsafe { GetKeyboardLayoutList(Some(&mut list)) }.max(0) as usize;
        let mut installed = Installed::default();
        for &hkl in list[..count].iter().rev() {
            // In reverse, so the first HKL listed for a language wins.
            match layout_of(hkl) {
                Some(Layout::UK) => installed.uk = Some(hkl.0 as usize),
                Some(_) => installed.en = Some(hkl.0 as usize),
                None => {}
            }
        }
        if installed.en.is_none() || installed.uk.is_none() {
            log!("Both an English and a Ukrainian keyboard Layout must be installed; Shoggoth won't convert.");
        }
        installed
    }

    pub fn hkl(&self, layout: Layout) -> Option<HKL> {
        let address = if layout == Layout::UK { self.uk } else { self.en };
        address.map(|address| HKL(address as *mut _))
    }
}
