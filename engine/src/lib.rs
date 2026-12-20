//! Shoggoth's core: a Windows-free state machine. The Win32 shell turns what
//! the keyboard hook and the system report into [`Event`]s, feeds them to
//! [`Engine::handle`], and carries out the [`Action`]s it returns.
//!
//! Everything Windows-specific the Engine needs to ask is behind a port in
//! [`Ports`], so tests run it with fakes.

/// A keyboard Layout installed in Windows. Each one will get a Language pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Layout(&'static str);

impl Layout {
    pub const EN: Layout = Layout("en");
    pub const UK: Layout = Layout("uk");

    pub fn name(self) -> &'static str {
        self.0
    }
}

/// One key press as the hook saw it, with the modifier state needed to render
/// it faithfully under any Layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keystroke {
    /// Windows virtual-key code.
    pub vk: u16,
    pub scan_code: u16,
    pub shift: bool,
    pub caps_lock: bool,
    pub altgr: bool,
}

/// Something the user did that the Engine reacts to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A key that types a character.
    Key(Keystroke),
    Space,
}

/// Something the Win32 shell should do. No variants yet: the first Auto-conversion
/// (issue #13) adds them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {}

/// Renders keystrokes as the text they type under a Layout (`ToUnicodeEx` on
/// Windows).
pub trait Renderer {
    fn render(&self, keys: &[Keystroke], layout: Layout) -> String;
}

/// Whether the focused element is a password field (UI Automation on Windows).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasswordField {
    Yes,
    No,
    /// Couldn't tell. Treated as [`PasswordField::Yes`].
    Unknown,
}

pub trait PasswordFieldCheck {
    fn check(&self) -> PasswordField;
}

/// The user's Never-convert list and Excluded apps, as currently stored.
pub trait ListStore {
    fn never_convert(&self) -> Vec<String>;
    fn excluded_apps(&self) -> Vec<String>;
}

/// The Engine's view of the outside world.
pub struct Ports {
    pub renderer: Box<dyn Renderer + Send>,
    pub password_field: Box<dyn PasswordFieldCheck + Send>,
    pub lists: Box<dyn ListStore + Send>,
}

pub struct Engine {
    #[allow(dead_code)] // first read by the Auto-conversion in issue #13
    ports: Ports,
}

impl Engine {
    pub fn new(ports: Ports) -> Self {
        Engine { ports }
    }

    /// Reacts to one event and returns what the shell should do, in order.
    pub fn handle(&mut self, event: Event) -> Vec<Action> {
        let _ = event;
        Vec::new()
    }
}
