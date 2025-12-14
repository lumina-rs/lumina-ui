//! Button widget with hover/press states and spring animations.

use crate::{
    widget::{Widget, WidgetState, WidgetResponse, WidgetRenderOutput, CursorStyle},
    input::InputState,
    theme::Theme,
    text::{TextLayout, TextAlign, TextVerticalAlign, darken_color},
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
        use crate::input::KeyCode;

        let mut response = WidgetResponse::none();
        let [x, y, w, h] = self.state.bounds;

        if !self.state.enabled {
            self.state.hovered = false;
            self.state.pressed = false;
            return response;
        }

        // Update hover
        self.state.hovered = input.pointer_in_rect(x, y, w, h);

        // Update pressed state from pointer
        if self.state.hovered && input.pointer_just_pressed {
            self.state.pressed = true;
        }

        // Handle pointer click
        if self.state.pressed && input.pointer_just_released {
            self.state.pressed = false;
            if self.state.hovered {
                response.clicked = true;
                if let Some(callback) = &self.on_click {
                    callback();
                }
            }
        }

        // Handle keyboard activation when focused
        if self.state.focused {
            for key in &input.keys_pressed {
                match key {
                    KeyCode::Enter | KeyCode::Space => {
                        response.clicked = true;
                        if let Some(callback) = &self.on_click {
                            callback();
                        }
                    }
                    _ => {}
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
        let button_theme = theme.button();

        // Determine colors based on style and state
        let (bg_color, text_color, border_color) = match self.style {
            ButtonStyle::Primary => {
                let base_bg = button_theme.primary_background.unwrap_or(colors.primary);
                let bg = if !self.state.enabled {
                    button_theme.disabled_background.unwrap_or(colors.disabled)
                } else if self.state.pressed {
                    // Darken by 20% on press
                    darken_color(base_bg, 0.2)
                } else if self.state.hovered {
                    // Darken by 10% on hover
                    darken_color(base_bg, 0.1)
                } else {
                    base_bg
                };
                let text = button_theme.primary_text.unwrap_or(colors.background);
                (bg, text, Color::TRANSPARENT)
            }
            ButtonStyle::Secondary => {
                let base_bg = button_theme.secondary_background.unwrap_or(Color::TRANSPARENT);
                let bg = if !self.state.enabled {
                    button_theme.disabled_background.unwrap_or(colors.disabled)
                } else if self.state.pressed {
                    colors.primary.with_alpha(0.1)
                } else if self.state.hovered {
                    colors.primary.with_alpha(0.05)
                } else {
                    base_bg
                };
                let text = button_theme.secondary_text.unwrap_or(colors.primary);
                let border = colors.primary;
                (bg, text, border)
            }
            ButtonStyle::Ghost => {
                let bg = if !self.state.enabled {
                    button_theme.disabled_background.unwrap_or(colors.disabled)
                } else if self.state.pressed {
                    colors.press_overlay
                } else if self.state.hovered {
                    button_theme.ghost_hover_background.unwrap_or(colors.hover_overlay)
                } else {
                    Color::TRANSPARENT
                };
                let text = colors.text;
                (bg, text, Color::TRANSPARENT)
            }
            ButtonStyle::Danger => {
                let base_bg = colors.error;
                let bg = if !self.state.enabled {
                    button_theme.disabled_background.unwrap_or(colors.disabled)
                } else if self.state.pressed {
                    darken_color(base_bg, 0.2)
                } else if self.state.hovered {
                    darken_color(base_bg, 0.1)
                } else {
                    base_bg
                };
                let text = colors.background;
                (bg, text, Color::TRANSPARENT)
            }
        };

        // Apply disabled text color if not enabled
        let final_text_color = if self.state.enabled {
            text_color
        } else {
            button_theme.disabled_text.unwrap_or(colors.text_secondary)
        };

        // Background quad
        let mut bg_quad = quad([x, y], [w, h], color_to_array(bg_color));
        let corner_radius = button_theme.corner_radius;
        bg_quad.radii = [corner_radius; 4];
        bg_quad.border_width = if matches!(self.style, ButtonStyle::Secondary) { button_theme.border_width } else { 0.0 };
        bg_quad.border_color = color_to_array(border_color);
        output.push_quad(bg_quad);

        // Focus ring
        if self.state.focused {
            let mut ring = quad([x - 2.0, y - 2.0], [w + 4.0, h + 4.0], [0.0, 0.0, 0.0, 0.0]);
            ring.radii = [corner_radius + 2.0; 4];
            ring.border_width = theme.focus_ring_width();
            ring.border_color = color_to_array(colors.focus_ring);
            output.push_quad(ring);
        }

        // Text label - use TextLayout for deferred rendering
        if !self.label.is_empty() {
            let font_size = button_theme.font_size;
            let text_layout = TextLayout::new(&self.label)
                .font_size(font_size)
                .color_value(final_text_color)
                .align(TextAlign::Center)
                .vertical_align(TextVerticalAlign::Middle);

            output.push_text_layout(text_layout, [x, y], [w, h]);
        }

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

    #[test]
    fn button_keyboard_activation() {
        use crate::input::{InputEvent, KeyCode, Modifiers};

        let mut button = Button::new("Test");
        button.state.bounds = [0.0, 0.0, 100.0, 40.0];
        button.state.focused = true;

        let mut input = InputState::new();

        // Space key should trigger click when focused
        input.handle_event(&InputEvent::KeyDown {
            key: KeyCode::Space,
            modifiers: Modifiers::default(),
        });
        let response = button.update(&input);
        assert!(response.clicked);

        // Enter key should also trigger click
        input.begin_frame();
        input.handle_event(&InputEvent::KeyDown {
            key: KeyCode::Enter,
            modifiers: Modifiers::default(),
        });
        let response = button.update(&input);
        assert!(response.clicked);

        // Unfocused button should not respond to keyboard
        button.state.focused = false;
        input.begin_frame();
        input.handle_event(&InputEvent::KeyDown {
            key: KeyCode::Space,
            modifiers: Modifiers::default(),
        });
        let response = button.update(&input);
        assert!(!response.clicked);
    }
}
