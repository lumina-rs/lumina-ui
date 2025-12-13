//! Checkbox widget for boolean values.

use crate::{
    widget::{Widget, WidgetState, WidgetResponse, WidgetRenderOutput, CursorStyle},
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
        let mut response = WidgetResponse::none();
        let [x, y, w, h] = self.state.bounds;

        self.state.hovered = input.pointer_in_rect(x, y, w, h);

        // Handle click
        if self.state.hovered && input.pointer_just_released && self.state.enabled {
            self.toggle();
            response.clicked = true;
            response.changed = true;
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

        // Check mark (would be rendered with proper path in full impl)
        if self.checked {
            let inset = self.style.size * 0.25;
            let mut check = quad([x + inset, box_y + inset], [self.style.size - inset * 2.0, self.style.size - inset * 2.0], color_to_array(colors.background));
            check.radii = [2.0; 4];
            output.push_quad(check);
        }

        // Focus ring
        if self.state.focused {
            let mut ring = quad([x - 2.0, box_y - 2.0], [self.style.size + 4.0, self.style.size + 4.0], [0.0, 0.0, 0.0, 0.0]);
            ring.radii = [self.style.corner_radius + 2.0; 4];
            ring.border_width = 2.0;
            ring.border_color = color_to_array(colors.focus_ring);
            output.push_quad(ring);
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
