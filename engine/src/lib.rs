//! Shoggoth's core: a Windows-free state machine. The Win32 shell turns what
//! the keyboard hook and the system report into [`Event`]s, feeds them to
//! [`Engine::handle`], and carries out the [`Action`]s it returns.
//!
//! Everything Windows-specific the Engine needs to ask is behind a port in
//! [`Ports`], so tests run it with fakes.

mod detector;

/// A keyboard Layout installed in Windows. Each one will get a Language pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Layout(&'static str);

impl Layout {
    pub const EN: Layout = Layout("en");
    pub const UK: Layout = Layout("uk");

    /// Every Layout Shoggoth converts between.
    pub const ALL: [Layout; 2] = [Layout::EN, Layout::UK];
}

/// One key press as the hook saw it, with the modifier state needed to render
/// it faithfully under any Layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keystroke {
    /// The Layout that was active when the key was pressed.
    pub layout: Layout,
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
    /// Ends the word and triggers Auto-conversion.
    Space,
    /// Ends the word without converting it.
    Enter,
    /// Ends the word without converting it. It may move to other text (a
    /// form's next field), so the tie-break context is cleared too.
    Tab,
    /// Removes the last keystroke from the word, if there is one.
    Backspace,
    /// A key or chord that may move the caret, select or change the text: Ctrl,
    /// Alt or Win chords, arrows (with or without Shift), Home, End, PgUp,
    /// PgDn, Delete, Esc and any other key that types no character. Drops the
    /// word without converting it, and the tie-break context.
    Reset,
    /// A mouse click anywhere. Drops the word without converting it, and the
    /// tie-break context.
    MouseClick,
    /// Another window came to the foreground. Drops the word without
    /// converting it, and the tie-break context.
    ForegroundChange,
}

/// Something the Win32 shell should do. A Conversion is three actions, in
/// this order: [`Action::Backspace`], [`Action::SwitchLayout`], [`Action::Type`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Press Backspace `count` times.
    Backspace { count: usize },
    /// Make `Layout` the foreground window's active Layout.
    SwitchLayout(Layout),
    /// Type this text as Unicode characters, whatever the active Layout.
    Type(String),
}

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
    ports: Ports,
    /// The keystrokes of the word being typed.
    word: Vec<Keystroke>,
    /// The Layout of the previous word in this text: the tie-break context.
    /// Survives Space and Enter; Tab, a Reset, a click or a foreground change
    /// clears it.
    previous_word_layout: Option<Layout>,
}

impl Engine {
    pub fn new(ports: Ports) -> Self {
        Engine { ports, word: Vec::new(), previous_word_layout: None }
    }

    /// Reacts to one event and returns what the shell should do, in order.
    pub fn handle(&mut self, event: Event) -> Vec<Action> {
        match event {
            Event::Key(key) => {
                self.word.push(key);
                Vec::new()
            }
            Event::Space => {
                let word = std::mem::take(&mut self.word);
                self.auto_convert(&word)
            }
            Event::Backspace => {
                self.word.pop();
                Vec::new()
            }
            Event::Enter => {
                // Ended, but never converted: the word keeps the Layout it was typed in.
                if let Some(key) = self.word.last() {
                    self.previous_word_layout = Some(key.layout);
                }
                self.word.clear();
                Vec::new()
            }
            // Each may leave the text (a form's next field, another browser
            // tab), so the previous word's Layout no longer applies. Clearing
            // it only skips a tie-break; keeping it could convert wrongly.
            Event::Tab | Event::Reset | Event::MouseClick | Event::ForegroundChange => {
                self.word.clear();
                self.previous_word_layout = None;
                Vec::new()
            }
        }
    }

    /// The Auto-conversion for a word just ended with Space (already typed).
    /// Records the Layout the word ends up in as the tie-break context.
    fn auto_convert(&mut self, word: &[Keystroke]) -> Vec<Action> {
        let Some(current) = word.last().map(|key| key.layout) else { return Vec::new() };
        let previous = self.previous_word_layout.replace(current);
        let Some(other) = Layout::ALL.into_iter().find(|&layout| layout != current) else { return Vec::new() };
        let typed = self.ports.renderer.render(word, current);
        let candidate = self.ports.renderer.render(word, other);
        if !detector::should_convert(&typed, current, &candidate, other, previous) {
            return Vec::new();
        }
        self.previous_word_layout = Some(other);
        vec![
            // The word and the space after it.
            Action::Backspace { count: typed.chars().count() + 1 },
            Action::SwitchLayout(other),
            Action::Type(candidate + " "),
        ]
    }
}
