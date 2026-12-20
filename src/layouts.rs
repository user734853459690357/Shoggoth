//! Maps the Engine's Layouts to the Windows keyboard layouts (HKLs) installed
//! for this user, and back.

use shoggoth_engine::Layout;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList, HKL};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

/// The primary language ID each Layout's HKL carries in its low bits. Moves
/// into the Language packs (#14).
const LANGUAGES: [(Layout, usize); 2] = [(Layout::EN, 0x09), (Layout::UK, 0x22)];

/// Which Layout an HKL belongs to, if it is one Shoggoth converts between.
pub fn layout_of(hkl: HKL) -> Option<Layout> {
    let language = hkl.0 as usize & 0x3FF;
    LANGUAGES.iter().find(|&&(_, id)| id == language).map(|&(layout, _)| layout)
}

/// The Layout active in the foreground window, if it is one Shoggoth knows.
/// Cheap enough for the hook callback: no messages are sent.
pub fn foreground_layout() -> Option<Layout> {
    let thread = unsafe { GetWindowThreadProcessId(GetForegroundWindow(), None) };
    if thread == 0 {
        // No foreground window: GetKeyboardLayout(0) would answer for the
        // hook's own thread instead.
        return None;
    }
    layout_of(unsafe { GetKeyboardLayout(thread) })
}

/// The HKL installed for each Layout, read once at startup. Kept as
/// addresses so it can move to the worker thread.
#[derive(Clone, Default)]
pub struct Installed(Vec<(Layout, usize)>);

impl Installed {
    pub fn read() -> Self {
        let mut list = [HKL::default(); 32];
        let count = unsafe { GetKeyboardLayoutList(Some(&mut list)) }.max(0) as usize;
        let mut installed = Installed::default();
        for &hkl in &list[..count] {
            // The first HKL listed for a Layout wins.
            if let Some(layout) = layout_of(hkl).filter(|&layout| installed.hkl(layout).is_none()) {
                installed.0.push((layout, hkl.0 as usize));
            }
        }
        if installed.0.len() < LANGUAGES.len() {
            log!("Both an English and a Ukrainian keyboard Layout must be installed; Shoggoth won't convert.");
        }
        installed
    }

    pub fn hkl(&self, layout: Layout) -> Option<HKL> {
        self.0.iter().find(|&&(l, _)| l == layout).map(|&(_, address)| HKL(address as *mut _))
    }
}
