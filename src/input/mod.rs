//! Input handling for widgets.
//!
//! This module provides a unified input model for keyboard, mouse, touch,
//! and IME (Input Method Editor) events. It abstracts over platform-specific
//! input handling to provide a consistent interface.
//!
//! # Input Flow
//!
//! ```text
//! Platform Events (winit)
//!        │
//!        ▼
//!   InputState::update()
//!        │
//!        ▼
//!   Widget::update(&input)
//!        │
//!        ▼
//!   WidgetResponse
//! ```

mod keys;
pub use keys::{KeyCode, Modifiers};

/// A single input event.
#[derive(Debug, Clone)]
pub enum InputEvent {
    /// Keyboard key pressed.
    KeyDown {
        /// The key that was pressed.
        key: KeyCode,
        /// Active modifiers.
        modifiers: Modifiers,
    },
    /// Keyboard key released.
    KeyUp {
        /// The key that was released.
        key: KeyCode,
        /// Active modifiers.
        modifiers: Modifiers,
    },
    /// Text input received (after IME processing).
    TextInput {
        /// The text that was input.
        text: String,
    },
    /// Mouse/pointer button pressed.
    PointerDown {
        /// Position in logical pixels.
        x: f32,
        /// Position in logical pixels.
        y: f32,
        /// Which button (0 = primary, 1 = secondary, 2 = middle).
        button: u8,
    },
    /// Mouse/pointer button released.
    PointerUp {
        /// Position in logical pixels.
        x: f32,
        /// Position in logical pixels.
        y: f32,
        /// Which button.
        button: u8,
    },
    /// Mouse/pointer moved.
    PointerMove {
        /// Position in logical pixels.
        x: f32,
        /// Position in logical pixels.
        y: f32,
    },
    /// Mouse wheel scrolled.
    Scroll {
        /// Horizontal scroll amount.
        delta_x: f32,
        /// Vertical scroll amount.
        delta_y: f32,
    },
    /// IME composition started/updated.
    ImeComposition {
        /// The composition text (preedit).
        text: String,
        /// Cursor position within composition.
        cursor: Option<usize>,
    },
    /// IME composition committed.
    ImeCommit {
        /// The final committed text.
        text: String,
    },
    /// Focus gained by the application/window.
    FocusGained,
    /// Focus lost by the application/window.
    FocusLost,
}

/// Accumulated input state for a frame.
///
/// Widgets query this to understand current input without processing events directly.
#[derive(Debug, Clone, Default)]
pub struct InputState {
    /// Current pointer position in logical pixels.
    pub pointer_pos: Option<(f32, f32)>,
    /// Whether the primary pointer button is currently down.
    pub pointer_down: bool,
    /// Whether the pointer button was just pressed this frame.
    pub pointer_just_pressed: bool,
    /// Whether the pointer button was just released this frame.
    pub pointer_just_released: bool,
    /// Current modifier key state.
    pub modifiers: Modifiers,
    /// Keys that were pressed this frame.
    pub keys_pressed: Vec<KeyCode>,
    /// Keys that are currently held down.
    pub keys_held: Vec<KeyCode>,
    /// Text input received this frame.
    pub text_input: String,
    /// Scroll delta this frame.
    pub scroll_delta: (f32, f32),
    /// Whether we have window focus.
    pub has_focus: bool,
    /// IME composition state (if any).
    pub ime_composition: Option<String>,
    /// IME cursor position within composition.
    pub ime_cursor: Option<usize>,
}

impl InputState {
    /// Create a new empty input state.
    pub fn new() -> Self {
        Self {
            has_focus: true,
            ..Default::default()
        }
    }

    /// Clear per-frame state (call at start of each frame).
    pub fn begin_frame(&mut self) {
        self.pointer_just_pressed = false;
        self.pointer_just_released = false;
        self.keys_pressed.clear();
        self.text_input.clear();
        self.scroll_delta = (0.0, 0.0);
    }

    /// Process an input event.
    pub fn handle_event(&mut self, event: &InputEvent) {
        match event {
            InputEvent::KeyDown { key, modifiers } => {
                self.modifiers = *modifiers;
                if !self.keys_held.contains(key) {
                    self.keys_pressed.push(*key);
                    self.keys_held.push(*key);
                }
            }
            InputEvent::KeyUp { key, modifiers } => {
                self.modifiers = *modifiers;
                self.keys_held.retain(|k| k != key);
            }
            InputEvent::TextInput { text } => {
                self.text_input.push_str(text);
            }
            InputEvent::PointerDown { x, y, button } => {
                // Only update position if valid (non-zero or we already have no position)
                // This prevents corrupting position when caller doesn't have position info
                // (e.g., winit's MouseInput doesn't include position)
                if *x != 0.0 || *y != 0.0 || self.pointer_pos.is_none() {
                    self.pointer_pos = Some((*x, *y));
                }
                if *button == 0 {
                    self.pointer_down = true;
                    self.pointer_just_pressed = true;
                }
            }
            InputEvent::PointerUp { x, y, button } => {
                // Only update position if valid (non-zero or we already have no position)
                if *x != 0.0 || *y != 0.0 || self.pointer_pos.is_none() {
                    self.pointer_pos = Some((*x, *y));
                }
                if *button == 0 {
                    self.pointer_down = false;
                    self.pointer_just_released = true;
                }
            }
            InputEvent::PointerMove { x, y } => {
                self.pointer_pos = Some((*x, *y));
            }
            InputEvent::Scroll { delta_x, delta_y } => {
                self.scroll_delta.0 += delta_x;
                self.scroll_delta.1 += delta_y;
            }
            InputEvent::ImeComposition { text, cursor } => {
                self.ime_composition = Some(text.clone());
                self.ime_cursor = *cursor;
            }
            InputEvent::ImeCommit { text } => {
                self.text_input.push_str(text);
                self.ime_composition = None;
                self.ime_cursor = None;
            }
            InputEvent::FocusGained => {
                self.has_focus = true;
            }
            InputEvent::FocusLost => {
                self.has_focus = false;
                // Release all keys when focus is lost
                self.keys_held.clear();
                self.pointer_down = false;
            }
        }
    }

    /// Check if a specific key was just pressed this frame.
    pub fn key_pressed(&self, key: KeyCode) -> bool {
        self.keys_pressed.contains(&key)
    }

    /// Check if a specific key is currently held down.
    pub fn key_held(&self, key: KeyCode) -> bool {
        self.keys_held.contains(&key)
    }

    /// Check if the pointer is within a rectangular region.
    pub fn pointer_in_rect(&self, x: f32, y: f32, width: f32, height: f32) -> bool {
        if let Some((px, py)) = self.pointer_pos {
            px >= x && px < x + width && py >= y && py < y + height
        } else {
            false
        }
    }

    /// Check if a click occurred within a rectangular region.
    pub fn clicked_in_rect(&self, x: f32, y: f32, width: f32, height: f32) -> bool {
        self.pointer_just_released && self.pointer_in_rect(x, y, width, height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_state_tracks_pointer() {
        let mut input = InputState::new();

        input.handle_event(&InputEvent::PointerMove { x: 100.0, y: 200.0 });
        assert_eq!(input.pointer_pos, Some((100.0, 200.0)));

        input.handle_event(&InputEvent::PointerDown { x: 100.0, y: 200.0, button: 0 });
        assert!(input.pointer_down);
        assert!(input.pointer_just_pressed);

        input.begin_frame();
        assert!(input.pointer_down);
        assert!(!input.pointer_just_pressed);
    }

    #[test]
    fn input_state_tracks_keys() {
        let mut input = InputState::new();

        input.handle_event(&InputEvent::KeyDown {
            key: KeyCode::A,
            modifiers: Modifiers::default(),
        });

        assert!(input.key_pressed(KeyCode::A));
        assert!(input.key_held(KeyCode::A));

        input.begin_frame();
        assert!(!input.key_pressed(KeyCode::A));
        assert!(input.key_held(KeyCode::A));

        input.handle_event(&InputEvent::KeyUp {
            key: KeyCode::A,
            modifiers: Modifiers::default(),
        });
        assert!(!input.key_held(KeyCode::A));
    }

    #[test]
    fn input_state_accumulates_text() {
        let mut input = InputState::new();

        input.handle_event(&InputEvent::TextInput { text: "Hello".to_string() });
        input.handle_event(&InputEvent::TextInput { text: " World".to_string() });

        assert_eq!(input.text_input, "Hello World");
    }

    #[test]
    fn input_state_handles_ime() {
        let mut input = InputState::new();

        // Start composition
        input.handle_event(&InputEvent::ImeComposition {
            text: "とう".to_string(),
            cursor: Some(2),
        });
        assert_eq!(input.ime_composition, Some("とう".to_string()));

        // Commit
        input.handle_event(&InputEvent::ImeCommit { text: "東京".to_string() });
        assert_eq!(input.ime_composition, None);
        assert_eq!(input.text_input, "東京");
    }
}
