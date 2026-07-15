//! Keyboard key codes and modifier state.

/// Physical keyboard key codes.
///
/// These represent physical keys, not characters. Use `TextInput` events
/// for actual text input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub enum KeyCode {
    // Letters
    A, B, C, D, E, F, G, H, I, J, K, L, M,
    N, O, P, Q, R, S, T, U, V, W, X, Y, Z,

    // Numbers (top row)
    Key0, Key1, Key2, Key3, Key4, Key5, Key6, Key7, Key8, Key9,

    // Function keys
    F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12,

    // Modifiers
    Shift, Control, Alt, Meta, // Meta = Cmd on Mac, Win on Windows

    // Navigation
    Up, Down, Left, Right,
    Home, End, PageUp, PageDown,

    // Editing
    Backspace, Delete, Insert,
    Enter, Tab,

    // Whitespace and punctuation
    Space,
    Escape,

    // Numpad
    Numpad0, Numpad1, Numpad2, Numpad3, Numpad4,
    Numpad5, Numpad6, Numpad7, Numpad8, Numpad9,
    NumpadAdd, NumpadSubtract, NumpadMultiply, NumpadDivide,
    NumpadEnter, NumpadDecimal,

    // Punctuation (common)
    Minus, Equals,
    BracketLeft, BracketRight,
    Semicolon, Quote,
    Comma, Period, Slash,
    Backslash, Grave,

    // Other
    CapsLock, NumLock, ScrollLock,
    PrintScreen, Pause,

    /// Unknown or unmapped key.
    Unknown,
}

/// Modifier key state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers {
    /// Shift key is held.
    pub shift: bool,
    /// Control key is held (Ctrl on Windows/Linux).
    pub ctrl: bool,
    /// Alt key is held (Option on Mac).
    pub alt: bool,
    /// Meta key is held (Cmd on Mac, Win on Windows).
    pub meta: bool,
}

impl Modifiers {
    /// No modifiers pressed.
    pub const NONE: Self = Self {
        shift: false,
        ctrl: false,
        alt: false,
        meta: false,
    };

    /// Check if any modifier is pressed.
    pub fn any(&self) -> bool {
        self.shift || self.ctrl || self.alt || self.meta
    }

    /// Check if the "command" modifier is pressed.
    ///
    /// On macOS this is Meta (Cmd), on other platforms this is Ctrl.
    /// Use this for platform-agnostic shortcuts like Cmd+C / Ctrl+C.
    pub fn command(&self) -> bool {
        // Runtime, not cfg: on web the same binary serves every platform.
        if lumina::platform::mac_keyboard_conventions() {
            self.meta
        } else {
            self.ctrl
        }
    }

    /// Check if only Shift is pressed (no other modifiers).
    pub fn only_shift(&self) -> bool {
        self.shift && !self.ctrl && !self.alt && !self.meta
    }

    /// Create with Shift pressed.
    pub fn with_shift(mut self) -> Self {
        self.shift = true;
        self
    }

    /// Create with Ctrl pressed.
    pub fn with_ctrl(mut self) -> Self {
        self.ctrl = true;
        self
    }

    /// Create with Alt pressed.
    pub fn with_alt(mut self) -> Self {
        self.alt = true;
        self
    }

    /// Create with Meta pressed.
    pub fn with_meta(mut self) -> Self {
        self.meta = true;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers_any() {
        assert!(!Modifiers::NONE.any());
        assert!(Modifiers::NONE.with_shift().any());
        assert!(Modifiers::NONE.with_ctrl().any());
    }

    #[test]
    fn modifiers_only_shift() {
        let shift = Modifiers::NONE.with_shift();
        assert!(shift.only_shift());

        let shift_ctrl = shift.with_ctrl();
        assert!(!shift_ctrl.only_shift());
    }
}
