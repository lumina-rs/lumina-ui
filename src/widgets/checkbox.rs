//! Checkbox widget for boolean values.

use crate::{
    widget::{Widget, WidgetState, WidgetResponse, WidgetRenderOutput, CursorStyle},
    input::InputState,
    theme::Theme,
    text::{TextLayout, TextAlign, TextVerticalAlign},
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

/// Checkbox style configuration.
#[derive(Debug, Clone)]
pub struct CheckboxStyle {
    /// Size of the checkbox box.
    pub size: f32,
    /// Border width.
    pub border_width: f32,
    /// Corner radius.
    pub corner_radius: f32,
    /// Gap between box and label.
    pub gap: f32,
}

impl Default for CheckboxStyle {
    fn default() -> Self {
        Self {
            size: 18.0,
            border_width: 2.0,
            corner_radius: 4.0,
            gap: 8.0,
        }
    }
}

/// Checkbox internal state.
#[derive(Debug, Clone, Default)]
pub struct CheckboxState {
    /// Animation progress for check mark.
    pub check_animation: f32,
}

/// A checkbox widget.
pub struct Checkbox {
    /// Common widget state.
    pub state: WidgetState,
    /// Checkbox-specific state.
    pub checkbox_state: CheckboxState,
    /// Whether checked.
    pub checked: bool,
    /// Optional label text.
    pub label: Option<String>,
    /// Custom styling.
    pub style: CheckboxStyle,
    /// Change callback.
    on_change: Option<Box<dyn Fn(bool)>>,
}

impl Checkbox {
    /// Create a new checkbox.
    pub fn new() -> Self {
        Self {
            state: WidgetState::new(),
            checkbox_state: CheckboxState::default(),
            checked: false,
            label: None,
            style: CheckboxStyle::default(),
            on_change: None,
        }
    }

    /// Set the checked state.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Set the label text.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Set the change callback.
    pub fn on_change<F: Fn(bool) + 'static>(mut self, callback: F) -> Self {
        self.on_change = Some(Box::new(callback));
        self
    }

    /// Toggle the checked state.
    pub fn toggle(&mut self) {
        self.checked = !self.checked;
        if let Some(callback) = &self.on_change {
            callback(self.checked);
        }
    }
}

impl Default for Checkbox {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Checkbox {
    fn state(&self) -> &WidgetState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut WidgetState {
        &mut self.state
    }

    fn update(&mut self, input: &InputState) -> WidgetResponse {
        use crate::input::KeyCode;

        let mut response = WidgetResponse::none();
        let [x, y, w, h] = self.state.bounds;

        self.state.hovered = input.pointer_in_rect(x, y, w, h);

        // Handle pointer click
        if self.state.hovered && input.pointer_just_released && self.state.enabled {
            self.toggle();
            response.clicked = true;
            response.changed = true;
        }

        // Handle keyboard activation when focused
        if self.state.focused && self.state.enabled {
            for key in &input.keys_pressed {
                if matches!(key, KeyCode::Space | KeyCode::Enter) {
                    self.toggle();
                    response.clicked = true;
                    response.changed = true;
                    break;
                }
            }
        }

        if self.state.hovered {
            response.cursor = Some(CursorStyle::Pointer);
        }

        response
    }

    fn render(&self, theme: &dyn Theme) -> WidgetRenderOutput {
        let mut output = WidgetRenderOutput::new();
        let [x, y, _, h] = self.state.bounds;
        let colors = theme.colors();

        let box_y = y + (h - self.style.size) / 2.0;

        // Checkbox box
        let (bg, border) = if self.checked {
            (colors.primary, colors.primary)
        } else if self.state.hovered {
            (colors.hover_overlay, colors.primary)
        } else {
            (Color::TRANSPARENT, colors.border)
        };

        let mut checkbox = quad([x, box_y], [self.style.size, self.style.size], color_to_array(bg));
        checkbox.radii = [self.style.corner_radius; 4];
        checkbox.border_width = self.style.border_width;
        checkbox.border_color = color_to_array(border);
        output.push_quad(checkbox);

        // Check mark - rendered as a centered horizontal bar (dash style)
        // This is a clean, recognizable "selected" indicator that works well
        // with axis-aligned quads and looks good at all sizes
        if self.checked {
            let check_color = color_to_array(colors.background);
            let size = self.style.size;
            let stroke = (size * 0.18).max(2.5); // Line thickness

            // Centered horizontal dash - simple and clean
            let dash_w = size * 0.5;
            let dash_x = x + (size - dash_w) / 2.0;
            let dash_y = box_y + (size - stroke) / 2.0;
            let mut dash = quad([dash_x, dash_y], [dash_w, stroke], check_color);
            dash.radii = [stroke / 2.0; 4];
            output.push_quad(dash);
        }

        // Focus ring
        if self.state.focused {
            let mut ring = quad([x - 2.0, box_y - 2.0], [self.style.size + 4.0, self.style.size + 4.0], [0.0, 0.0, 0.0, 0.0]);
            ring.radii = [self.style.corner_radius + 2.0; 4];
            ring.border_width = 2.0;
            ring.border_color = color_to_array(colors.focus_ring);
            output.push_quad(ring);
        }

        // Label text (to the right of the checkbox box)
        if let Some(label_text) = &self.label {
            let checkbox_theme = theme.checkbox();
            let label_x = x + self.style.size + self.style.gap;
            let text_color = if self.state.enabled {
                colors.text
            } else {
                colors.text_secondary
            };

            let text_layout = TextLayout::new(label_text)
                .font_size(checkbox_theme.font_size)
                .color_value(text_color)
                .align(TextAlign::Left)
                .vertical_align(TextVerticalAlign::Middle);

            output.push_text_layout(text_layout, [label_x, y], [self.state.bounds[2] - self.style.size - self.style.gap, h]);
        }

        output
    }

    #[cfg(feature = "a11y")]
    fn accessibility(&self) -> Option<AccessibilityAttrs> {
        Some(AccessibilityAttrs {
            role: Role::Checkbox,
            label: self.label.clone(),
            checked: Some(self.checked),
            ..Default::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{InputEvent, KeyCode, Modifiers};

    #[test]
    fn checkbox_keyboard_toggle() {
        let mut checkbox = Checkbox::new();
        checkbox.state.bounds = [0.0, 0.0, 100.0, 24.0];
        checkbox.state.focused = true;

        assert!(!checkbox.checked);

        let mut input = InputState::new();

        // Space should toggle
        input.handle_event(&InputEvent::KeyDown {
            key: KeyCode::Space,
            modifiers: Modifiers::default(),
        });
        let response = checkbox.update(&input);
        assert!(response.clicked);
        assert!(response.changed);
        assert!(checkbox.checked);

        // Release Space, then press again to toggle back
        input.begin_frame();
        input.handle_event(&InputEvent::KeyUp {
            key: KeyCode::Space,
            modifiers: Modifiers::default(),
        });
        input.handle_event(&InputEvent::KeyDown {
            key: KeyCode::Space,
            modifiers: Modifiers::default(),
        });
        checkbox.update(&input);
        assert!(!checkbox.checked);

        // Enter should also work (release Space first)
        input.begin_frame();
        input.handle_event(&InputEvent::KeyUp {
            key: KeyCode::Space,
            modifiers: Modifiers::default(),
        });
        input.handle_event(&InputEvent::KeyDown {
            key: KeyCode::Enter,
            modifiers: Modifiers::default(),
        });
        checkbox.update(&input);
        assert!(checkbox.checked);
    }

    #[test]
    fn checkbox_unfocused_ignores_keyboard() {
        let mut checkbox = Checkbox::new();
        checkbox.state.bounds = [0.0, 0.0, 100.0, 24.0];
        checkbox.state.focused = false;

        let mut input = InputState::new();
        input.handle_event(&InputEvent::KeyDown {
            key: KeyCode::Space,
            modifiers: Modifiers::default(),
        });
        let response = checkbox.update(&input);

        assert!(!response.clicked);
        assert!(!checkbox.checked);
    }

    #[test]
    fn checkbox_disabled_ignores_keyboard() {
        let mut checkbox = Checkbox::new();
        checkbox.state.bounds = [0.0, 0.0, 100.0, 24.0];
        checkbox.state.focused = true;
        checkbox.state.enabled = false;

        let mut input = InputState::new();
        input.handle_event(&InputEvent::KeyDown {
            key: KeyCode::Space,
            modifiers: Modifiers::default(),
        });
        let response = checkbox.update(&input);

        assert!(!response.clicked);
        assert!(!checkbox.checked);
    }
}
