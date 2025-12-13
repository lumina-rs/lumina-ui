//! Button widget with hover/press states and spring animations.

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

/// Button style variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonStyle {
    /// Primary action button (filled, prominent).
    #[default]
    Primary,
    /// Secondary action button (outlined).
    Secondary,
    /// Subtle/ghost button (minimal styling).
    Ghost,
    /// Danger/destructive action button.
    Danger,
}

/// Internal button state.
#[derive(Debug, Clone, Default)]
pub struct ButtonState {
    /// Spring animation progress for press effect (0.0 to 1.0).
    pub press_animation: f32,
}

/// A clickable button widget.
pub struct Button {
    /// Common widget state.
    pub state: WidgetState,
    /// Button-specific state.
    pub button_state: ButtonState,
    /// Button label text.
    pub label: String,
    /// Button style variant.
    pub style: ButtonStyle,
    /// Click callback.
    on_click: Option<Box<dyn Fn()>>,
}

impl Button {
    /// Create a new button with the given label.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            state: WidgetState::new(),
            button_state: ButtonState::default(),
            label: label.into(),
            style: ButtonStyle::Primary,
            on_click: None,
        }
    }

    /// Set the button style variant.
    pub fn style(mut self, style: ButtonStyle) -> Self {
        self.style = style;
        self
    }

    /// Set the click callback.
    pub fn on_click<F: Fn() + 'static>(mut self, callback: F) -> Self {
        self.on_click = Some(Box::new(callback));
        self
    }

    /// Set whether the button is enabled.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.state.enabled = enabled;
        self
    }
}

impl Widget for Button {
    fn state(&self) -> &WidgetState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut WidgetState {
        &mut self.state
    }

    fn update(&mut self, input: &InputState) -> WidgetResponse {
        let mut response = WidgetResponse::none();
        let [x, y, w, h] = self.state.bounds;

        if !self.state.enabled {
            self.state.hovered = false;
            self.state.pressed = false;
            return response;
        }

        // Update hover
        self.state.hovered = input.pointer_in_rect(x, y, w, h);

        // Update pressed
        if self.state.hovered && input.pointer_just_pressed {
            self.state.pressed = true;
        }

        // Handle click
        if self.state.pressed && input.pointer_just_released {
            self.state.pressed = false;
            if self.state.hovered {
                response.clicked = true;
                if let Some(callback) = &self.on_click {
                    callback();
                }
            }
        }

        // Request pointer cursor when hovered
        if self.state.hovered {
            response.cursor = Some(CursorStyle::Pointer);
        }

        response
    }

    fn render(&self, theme: &dyn Theme) -> WidgetRenderOutput {
        let mut output = WidgetRenderOutput::new();
        let [x, y, w, h] = self.state.bounds;
        let colors = theme.colors();
        let radii = theme.radii();

        // Determine colors based on style and state
        let (bg_color, text_color, border_color) = match self.style {
            ButtonStyle::Primary => {
                let bg = if !self.state.enabled {
                    colors.disabled
                } else if self.state.pressed {
                    colors.primary // Would be darker in full impl
                } else if self.state.hovered {
                    colors.primary // Would be slightly darker
                } else {
                    colors.primary
                };
                (bg, colors.background, Color::TRANSPARENT)
            }
            ButtonStyle::Secondary => {
                let bg = if self.state.pressed {
                    colors.primary.with_alpha(0.1)
                } else if self.state.hovered {
                    colors.primary.with_alpha(0.05)
                } else {
                    Color::TRANSPARENT
                };
                (bg, colors.primary, colors.primary)
            }
            ButtonStyle::Ghost => {
                let bg = if self.state.pressed {
                    colors.press_overlay
                } else if self.state.hovered {
                    colors.hover_overlay
                } else {
                    Color::TRANSPARENT
                };
                (bg, colors.text, Color::TRANSPARENT)
            }
            ButtonStyle::Danger => {
                let bg = if !self.state.enabled {
                    colors.disabled
                } else {
                    colors.error
                };
                (bg, colors.background, Color::TRANSPARENT)
            }
        };

        // Background quad
        let mut bg_quad = quad([x, y], [w, h], color_to_array(bg_color));
        bg_quad.radii = [radii.md; 4];
        bg_quad.border_width = if matches!(self.style, ButtonStyle::Secondary) { 1.0 } else { 0.0 };
        bg_quad.border_color = color_to_array(border_color);
        output.push_quad(bg_quad);

        // Focus ring
        if self.state.focused {
            let mut ring = quad([x - 2.0, y - 2.0], [w + 4.0, h + 4.0], [0.0, 0.0, 0.0, 0.0]);
            ring.radii = [radii.md + 2.0; 4];
            ring.border_width = theme.focus_ring_width();
            ring.border_color = color_to_array(colors.focus_ring);
            output.push_quad(ring);
        }

        // Text would be rendered here with TextRenderer
        let _ = text_color; // Suppress unused warning

        output
    }

    #[cfg(feature = "a11y")]
    fn accessibility(&self) -> Option<AccessibilityAttrs> {
        Some(AccessibilityAttrs {
            role: Role::Button,
            label: Some(self.label.clone()),
            ..Default::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_click_detection() {
        let mut button = Button::new("Test");
        button.state.bounds = [0.0, 0.0, 100.0, 40.0];

        let mut input = InputState::new();

        // Hover
        input.handle_event(&crate::input::InputEvent::PointerMove { x: 50.0, y: 20.0 });
        let response = button.update(&input);
        assert!(!response.clicked);

        // Press
        input.handle_event(&crate::input::InputEvent::PointerDown { x: 50.0, y: 20.0, button: 0 });
        let response = button.update(&input);
        assert!(button.state.pressed);
        assert!(!response.clicked);

        // Release (click)
        input.begin_frame();
        input.handle_event(&crate::input::InputEvent::PointerUp { x: 50.0, y: 20.0, button: 0 });
        let response = button.update(&input);
        assert!(response.clicked);
    }

    #[test]
    fn button_disabled_ignores_input() {
        let mut button = Button::new("Test").enabled(false);
        button.state.bounds = [0.0, 0.0, 100.0, 40.0];

        let mut input = InputState::new();
        input.handle_event(&crate::input::InputEvent::PointerDown { x: 50.0, y: 20.0, button: 0 });

        let response = button.update(&input);
        assert!(!button.state.pressed);
        assert!(!response.clicked);
    }
}
