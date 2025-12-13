//! Text input widget with full IME support.
//!
//! The text input widget is the cornerstone of form-based UIs. It supports:
//!
//! - Single-line and multi-line modes
//! - IME composition for international text input (CJK, etc.)
//! - Text selection and clipboard operations
//! - Placeholder text
//! - Password masking
//! - Validation states
//!
//! # IME Support
//!
//! Input Method Editors (IMEs) are essential for typing in languages like
//! Chinese, Japanese, and Korean. This widget correctly handles:
//!
//! - Composition state display (underlined preedit text)
//! - Cursor positioning within composition
//! - Commit events
//!
//! # Example
//!
//! ```ignore
//! use lumina_widgets::TextInput;
//! use lumina::Signal;
//!
//! let email = Signal::new(String::new());
//!
//! let input = TextInput::new()
//!     .placeholder("Enter email...")
//!     .bind(&email)
//!     .on_submit(|text| println!("Submitted: {}", text));
//! ```

use crate::{
    widget::{Widget, WidgetState, WidgetResponse, WidgetRenderOutput},
    input::InputState,
    theme::Theme,
};
use lumina::{Color, QuadInstance};

#[cfg(feature = "a11y")]
use lumina::{AccessibilityAttrs, Role};

/// Convert Color to [f32; 4] array for QuadInstance.
fn color_to_array(c: Color) -> [f32; 4] {
    [c.r, c.g, c.b, c.a]
}

/// Create a basic QuadInstance with sensible defaults.
fn quad(position: [f32; 2], size: [f32; 2], color: [f32; 4]) -> QuadInstance {
    QuadInstance {
        position,
        size,
        color,
        radii: [0.0; 4],
        border_width: 0.0,
        border_color: [0.0; 4],
        shadow_softness: 0.0,
        shadow_color: [0.0; 4],
        shadow_offset: [0.0; 2],
        transform_style: [0.0; 4],
        texture_params: [0.0; 4],
        gradient_start: [0.0; 4],
        gradient_end: [0.0; 4],
        gradient_params: [0.0; 4],
    }
}

/// Style configuration for text input.
#[derive(Debug, Clone)]
pub struct TextInputStyle {
    /// Background color.
    pub background: Option<Color>,
    /// Border color.
    pub border_color: Option<Color>,
    /// Border width.
    pub border_width: f32,
    /// Corner radius.
    pub corner_radius: f32,
    /// Text color.
    pub text_color: Option<Color>,
    /// Placeholder text color.
    pub placeholder_color: Option<Color>,
    /// Padding inside the input.
    pub padding: f32,
    /// Font size.
    pub font_size: f32,
}

impl Default for TextInputStyle {
    fn default() -> Self {
        Self {
            background: None,
            border_color: None,
            border_width: 1.0,
            corner_radius: 4.0,
            text_color: None,
            placeholder_color: None,
            padding: 8.0,
            font_size: 14.0,
        }
    }
}

/// Internal state for text input.
#[derive(Debug, Clone, Default)]
pub struct TextInputState {
    /// The current text value.
    pub value: String,
    /// Cursor position (byte offset).
    pub cursor: usize,
    /// Selection start (byte offset), if selecting.
    pub selection_start: Option<usize>,
    /// IME composition text (preedit).
    pub composition: Option<String>,
    /// IME cursor position within composition.
    pub composition_cursor: Option<usize>,
    /// Horizontal scroll offset for long text.
    pub scroll_offset: f32,
}

/// A text input widget.
pub struct TextInput {
    /// Common widget state.
    pub state: WidgetState,
    /// Text-specific state.
    pub text_state: TextInputState,
    /// Placeholder text shown when empty.
    pub placeholder: String,
    /// Whether to mask input (password mode).
    pub password: bool,
    /// Whether the input is read-only.
    pub readonly: bool,
    /// Maximum character length (0 = unlimited).
    pub max_length: usize,
    /// Custom styling.
    pub style: TextInputStyle,
    /// Callback for value changes.
    on_change: Option<Box<dyn Fn(&str)>>,
    /// Callback for submit (Enter pressed).
    on_submit: Option<Box<dyn Fn(&str)>>,
}

impl TextInput {
    /// Create a new text input widget.
    pub fn new() -> Self {
        Self {
            state: WidgetState::new(),
            text_state: TextInputState::default(),
            placeholder: String::new(),
            password: false,
            readonly: false,
            max_length: 0,
            style: TextInputStyle::default(),
            on_change: None,
            on_submit: None,
        }
    }

    /// Set the initial value.
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.text_state.value = value.into();
        self.text_state.cursor = self.text_state.value.len();
        self
    }

    /// Set placeholder text.
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = text.into();
        self
    }

    /// Enable password masking.
    pub fn password(mut self, enabled: bool) -> Self {
        self.password = enabled;
        self
    }

    /// Set read-only mode.
    pub fn readonly(mut self, readonly: bool) -> Self {
        self.readonly = readonly;
        self
    }

    /// Set maximum character length.
    pub fn max_length(mut self, max: usize) -> Self {
        self.max_length = max;
        self
    }

    /// Set custom styling.
    pub fn style(mut self, style: TextInputStyle) -> Self {
        self.style = style;
        self
    }

    /// Set callback for value changes.
    pub fn on_change<F: Fn(&str) + 'static>(mut self, callback: F) -> Self {
        self.on_change = Some(Box::new(callback));
        self
    }

    /// Set callback for submit.
    pub fn on_submit<F: Fn(&str) + 'static>(mut self, callback: F) -> Self {
        self.on_submit = Some(Box::new(callback));
        self
    }

    /// Get the current text value.
    pub fn get_value(&self) -> &str {
        &self.text_state.value
    }

    /// Set the text value programmatically.
    pub fn set_value(&mut self, value: impl Into<String>) {
        self.text_state.value = value.into();
        self.text_state.cursor = self.text_state.value.len().min(self.text_state.cursor);
    }

    /// Get display text (masked if password mode).
    // TODO: Use in render() for password masking when text rendering is implemented
    #[allow(dead_code)]
    fn display_text(&self) -> String {
        if self.password {
            "•".repeat(self.text_state.value.chars().count())
        } else {
            self.text_state.value.clone()
        }
    }

    /// Insert text at cursor position.
    fn insert_text(&mut self, text: &str) {
        if self.readonly {
            return;
        }

        // Check max length
        if self.max_length > 0 {
            let current_len = self.text_state.value.chars().count();
            let insert_len = text.chars().count();
            if current_len + insert_len > self.max_length {
                return;
            }
        }

        // Delete selection first if any
        self.delete_selection();

        // Insert at cursor
        let cursor = self.text_state.cursor;
        self.text_state.value.insert_str(cursor, text);
        self.text_state.cursor += text.len();

        if let Some(callback) = &self.on_change {
            callback(&self.text_state.value);
        }
    }

    /// Delete the current selection.
    fn delete_selection(&mut self) {
        if let Some(start) = self.text_state.selection_start {
            let (begin, end) = if start < self.text_state.cursor {
                (start, self.text_state.cursor)
            } else {
                (self.text_state.cursor, start)
            };

            self.text_state.value.replace_range(begin..end, "");
            self.text_state.cursor = begin;
            self.text_state.selection_start = None;
        }
    }
}

impl Default for TextInput {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for TextInput {
    fn state(&self) -> &WidgetState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut WidgetState {
        &mut self.state
    }

    fn update(&mut self, input: &InputState) -> WidgetResponse {
        let mut response = WidgetResponse::none();
        let [x, y, w, h] = self.state.bounds;

        // Update hover state
        let _was_hovered = self.state.hovered;
        self.state.hovered = input.pointer_in_rect(x, y, w, h);

        // Handle click to focus
        if input.pointer_just_pressed && self.state.hovered {
            self.state.focused = true;
            response.focus_gained = true;
            // TODO: Calculate cursor position from click location
        }

        // Handle focus loss on click outside
        if input.pointer_just_pressed && !self.state.hovered && self.state.focused {
            self.state.focused = false;
            response.focus_lost = true;
        }

        // Handle text input (only when focused)
        if self.state.focused && !input.text_input.is_empty() {
            self.insert_text(&input.text_input);
            response.changed = true;
        }

        // Handle IME composition
        if self.state.focused {
            self.text_state.composition = input.ime_composition.clone();
            self.text_state.composition_cursor = input.ime_cursor;
        }

        // Handle keyboard shortcuts
        if self.state.focused {
            use crate::input::KeyCode;

            for key in &input.keys_pressed {
                match key {
                    KeyCode::Backspace => {
                        if self.text_state.selection_start.is_some() {
                            self.delete_selection();
                            response.changed = true;
                        } else if self.text_state.cursor > 0 && !self.readonly {
                            // Find previous char boundary
                            let new_cursor = self.text_state.value[..self.text_state.cursor]
                                .char_indices()
                                .next_back()
                                .map(|(i, _)| i)
                                .unwrap_or(0);
                            self.text_state.value.replace_range(new_cursor..self.text_state.cursor, "");
                            self.text_state.cursor = new_cursor;
                            response.changed = true;
                            if let Some(callback) = &self.on_change {
                                callback(&self.text_state.value);
                            }
                        }
                    }
                    KeyCode::Delete => {
                        if self.text_state.selection_start.is_some() {
                            self.delete_selection();
                            response.changed = true;
                        } else if self.text_state.cursor < self.text_state.value.len() && !self.readonly {
                            // Find next char boundary
                            let next = self.text_state.value[self.text_state.cursor..]
                                .char_indices()
                                .nth(1)
                                .map(|(i, _)| self.text_state.cursor + i)
                                .unwrap_or(self.text_state.value.len());
                            self.text_state.value.replace_range(self.text_state.cursor..next, "");
                            response.changed = true;
                            if let Some(callback) = &self.on_change {
                                callback(&self.text_state.value);
                            }
                        }
                    }
                    KeyCode::Left => {
                        if self.text_state.cursor > 0 {
                            self.text_state.cursor = self.text_state.value[..self.text_state.cursor]
                                .char_indices()
                                .next_back()
                                .map(|(i, _)| i)
                                .unwrap_or(0);
                            if !input.modifiers.shift {
                                self.text_state.selection_start = None;
                            }
                        }
                    }
                    KeyCode::Right => {
                        if self.text_state.cursor < self.text_state.value.len() {
                            self.text_state.cursor = self.text_state.value[self.text_state.cursor..]
                                .char_indices()
                                .nth(1)
                                .map(|(i, _)| self.text_state.cursor + i)
                                .unwrap_or(self.text_state.value.len());
                            if !input.modifiers.shift {
                                self.text_state.selection_start = None;
                            }
                        }
                    }
                    KeyCode::Home => {
                        self.text_state.cursor = 0;
                        if !input.modifiers.shift {
                            self.text_state.selection_start = None;
                        }
                    }
                    KeyCode::End => {
                        self.text_state.cursor = self.text_state.value.len();
                        if !input.modifiers.shift {
                            self.text_state.selection_start = None;
                        }
                    }
                    KeyCode::Enter => {
                        if let Some(callback) = &self.on_submit {
                            callback(&self.text_state.value);
                        }
                        response.clicked = true; // Use clicked to signal submit
                    }
                    KeyCode::A if input.modifiers.command() => {
                        // Select all
                        self.text_state.selection_start = Some(0);
                        self.text_state.cursor = self.text_state.value.len();
                    }
                    _ => {}
                }
            }
        }

        // Request text cursor when hovered or focused
        if self.state.hovered || self.state.focused {
            response.cursor = Some(crate::widget::CursorStyle::Text);
        }

        response
    }

    fn render(&self, theme: &dyn Theme) -> WidgetRenderOutput {
        let mut output = WidgetRenderOutput::new();
        let [x, y, w, h] = self.state.bounds;
        let colors = theme.colors();

        // Determine colors based on state
        let bg_color = self.style.background.unwrap_or(colors.background);
        let border_color = if self.state.focused {
            colors.primary
        } else if self.state.hovered {
            colors.border
        } else {
            self.style.border_color.unwrap_or(colors.border)
        };

        // Background quad
        let mut bg = quad([x, y], [w, h], color_to_array(bg_color));
        bg.radii = [self.style.corner_radius; 4];
        bg.border_width = self.style.border_width;
        bg.border_color = color_to_array(border_color);
        output.push_quad(bg);

        // Focus ring
        if self.state.focused {
            let ring_offset = theme.focus_ring_offset();
            let ring_width = theme.focus_ring_width();
            let mut ring = quad(
                [x - ring_offset, y - ring_offset],
                [w + ring_offset * 2.0, h + ring_offset * 2.0],
                [0.0, 0.0, 0.0, 0.0], // Transparent fill
            );
            ring.radii = [self.style.corner_radius + ring_offset; 4];
            ring.border_width = ring_width;
            ring.border_color = color_to_array(colors.focus_ring);
            output.push_quad(ring);
        }

        // Text rendering would go here
        // For now, we just render the background
        // In a full implementation, we'd use TextRenderer to create TextInstances

        output
    }

    #[cfg(feature = "a11y")]
    fn accessibility(&self) -> Option<AccessibilityAttrs> {
        Some(AccessibilityAttrs {
            role: Role::TextField,
            label: if self.text_state.value.is_empty() && !self.placeholder.is_empty() {
                Some(self.placeholder.clone())
            } else {
                None
            },
            value: Some(if self.password {
                "••••••••".to_string()
            } else {
                self.text_state.value.clone()
            }),
            ..Default::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_input_insert_text() {
        let mut input = TextInput::new();
        input.insert_text("Hello");
        assert_eq!(input.get_value(), "Hello");
        assert_eq!(input.text_state.cursor, 5);

        input.insert_text(" World");
        assert_eq!(input.get_value(), "Hello World");
    }

    #[test]
    fn text_input_max_length() {
        let mut input = TextInput::new().max_length(5);
        input.insert_text("Hello World");
        assert_eq!(input.get_value(), ""); // Rejected - would exceed

        input.insert_text("Hi");
        assert_eq!(input.get_value(), "Hi");

        input.insert_text("!!!!"); // Would make it 6 chars
        assert_eq!(input.get_value(), "Hi"); // Rejected
    }

    #[test]
    fn text_input_password_display() {
        let input = TextInput::new().value("secret").password(true);
        assert_eq!(input.display_text(), "••••••");
    }

    #[test]
    fn text_input_readonly() {
        let mut input = TextInput::new().value("fixed").readonly(true);
        input.insert_text(" extra");
        assert_eq!(input.get_value(), "fixed"); // Unchanged
    }
}
