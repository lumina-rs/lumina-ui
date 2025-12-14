//! ScrollView widget with momentum scrolling and spring physics.

use crate::{
    widget::{Widget, WidgetState, WidgetResponse, WidgetRenderOutput},
    input::InputState,
    theme::Theme,
};
use lumina::{Color, QuadInstance};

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

/// ScrollView style configuration.
#[derive(Debug, Clone)]
pub struct ScrollViewStyle {
    /// Scrollbar width.
    pub scrollbar_width: f32,
    /// Scrollbar color.
    pub scrollbar_color: Option<Color>,
    /// Scrollbar track color.
    pub track_color: Option<Color>,
    /// Minimum thumb height.
    pub min_thumb_height: f32,
    /// Show scrollbar only on hover.
    pub auto_hide: bool,
}

impl Default for ScrollViewStyle {
    fn default() -> Self {
        Self {
            scrollbar_width: 8.0,
            scrollbar_color: None,
            track_color: None,
            min_thumb_height: 32.0,
            auto_hide: true,
        }
    }
}

/// ScrollView internal state.
#[derive(Debug, Clone, Default)]
pub struct ScrollViewState {
    /// Current scroll offset.
    pub scroll_offset: f32,
    /// Scroll velocity (for momentum).
    pub velocity: f32,
    /// Content height.
    pub content_height: f32,
    /// Whether scrollbar is hovered.
    pub scrollbar_hovered: bool,
    /// Whether currently dragging scrollbar.
    pub dragging: bool,
}

/// A scrollable container widget.
pub struct ScrollView {
    /// Common widget state.
    pub state: WidgetState,
    /// Scroll-specific state.
    pub scroll_state: ScrollViewState,
    /// Custom styling.
    pub style: ScrollViewStyle,
}

impl ScrollView {
    /// Create a new scroll view.
    pub fn new() -> Self {
        Self {
            state: WidgetState::new(),
            scroll_state: ScrollViewState::default(),
            style: ScrollViewStyle::default(),
        }
    }

    /// Set the content height.
    pub fn content_height(mut self, height: f32) -> Self {
        self.scroll_state.content_height = height;
        self
    }

    /// Set initial scroll offset.
    pub fn scroll_offset(mut self, offset: f32) -> Self {
        self.scroll_state.scroll_offset = offset;
        self
    }

    /// Scroll to top.
    pub fn scroll_to_top(&mut self) {
        self.scroll_state.scroll_offset = 0.0;
        self.scroll_state.velocity = 0.0;
    }

    /// Scroll to bottom.
    pub fn scroll_to_bottom(&mut self) {
        let max = self.max_scroll();
        self.scroll_state.scroll_offset = max;
        self.scroll_state.velocity = 0.0;
    }

    /// Get maximum scroll offset.
    fn max_scroll(&self) -> f32 {
        (self.scroll_state.content_height - self.state.bounds[3]).max(0.0)
    }

    /// Clamp scroll offset to valid range.
    fn clamp_scroll(&mut self) {
        let max = self.max_scroll();
        self.scroll_state.scroll_offset = self.scroll_state.scroll_offset.clamp(0.0, max);
    }
}

impl Default for ScrollView {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for ScrollView {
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

        // Handle scroll wheel
        if self.state.hovered && input.scroll_delta.1.abs() > 0.0 {
            self.scroll_state.scroll_offset -= input.scroll_delta.1 * 40.0;
            self.clamp_scroll();
            response.changed = true;
        }

        // Handle keyboard navigation when focused
        if self.state.focused {
            let line_scroll = 40.0; // Scroll amount for arrow keys
            let page_scroll = h * 0.9; // Scroll amount for page up/down

            for key in &input.keys_pressed {
                let old_offset = self.scroll_state.scroll_offset;
                match key {
                    KeyCode::Up => {
                        self.scroll_state.scroll_offset -= line_scroll;
                    }
                    KeyCode::Down => {
                        self.scroll_state.scroll_offset += line_scroll;
                    }
                    KeyCode::PageUp => {
                        self.scroll_state.scroll_offset -= page_scroll;
                    }
                    KeyCode::PageDown => {
                        self.scroll_state.scroll_offset += page_scroll;
                    }
                    KeyCode::Home => {
                        self.scroll_state.scroll_offset = 0.0;
                    }
                    KeyCode::End => {
                        self.scroll_state.scroll_offset = self.max_scroll();
                    }
                    _ => {}
                }
                self.clamp_scroll();
                if (self.scroll_state.scroll_offset - old_offset).abs() > f32::EPSILON {
                    response.changed = true;
                }
            }
        }

        // Apply momentum (simplified - would use spring physics in full impl)
        if self.scroll_state.velocity.abs() > 0.1 {
            self.scroll_state.scroll_offset += self.scroll_state.velocity;
            self.scroll_state.velocity *= 0.95; // Decay
            self.clamp_scroll();
            response.changed = true;
        } else {
            self.scroll_state.velocity = 0.0;
        }

        response
    }

    fn render(&self, theme: &dyn Theme) -> WidgetRenderOutput {
        let mut output = WidgetRenderOutput::new();
        let [x, y, w, h] = self.state.bounds;
        let colors = theme.colors();

        // Only show scrollbar if content overflows
        let max_scroll = self.max_scroll();
        if max_scroll > 0.0 {
            let scrollbar_x = x + w - self.style.scrollbar_width;
            let visible_ratio = h / self.scroll_state.content_height;
            let thumb_height = (h * visible_ratio).max(self.style.min_thumb_height);
            let scroll_ratio = self.scroll_state.scroll_offset / max_scroll;
            let thumb_y = y + scroll_ratio * (h - thumb_height);

            // Scrollbar track (only if not auto-hiding or hovered)
            if !self.style.auto_hide || self.state.hovered {
                let track_color = self.style.track_color
                    .unwrap_or(colors.border.with_alpha(0.3));
                let mut track = quad([scrollbar_x, y], [self.style.scrollbar_width, h], color_to_array(track_color));
                track.radii = [self.style.scrollbar_width / 2.0; 4];
                output.push_quad(track);

                // Scrollbar thumb
                let thumb_color = self.style.scrollbar_color
                    .unwrap_or(colors.text_secondary.with_alpha(0.5));
                let mut thumb = quad([scrollbar_x, thumb_y], [self.style.scrollbar_width, thumb_height], color_to_array(thumb_color));
                thumb.radii = [self.style.scrollbar_width / 2.0; 4];
                output.push_quad(thumb);
            }
        }

        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{InputEvent, KeyCode, Modifiers};

    #[test]
    fn scroll_view_keyboard_navigation() {
        let mut scroll = ScrollView::new().content_height(1000.0);
        scroll.state.bounds = [0.0, 0.0, 200.0, 300.0]; // 300px viewport, 1000px content
        scroll.state.focused = true;

        let mut input = InputState::new();

        // Down arrow should scroll down
        input.handle_event(&InputEvent::KeyDown {
            key: KeyCode::Down,
            modifiers: Modifiers::default(),
        });
        let response = scroll.update(&input);
        assert!(response.changed);
        assert!(scroll.scroll_state.scroll_offset > 0.0);

        // Up arrow should scroll back up
        let prev_offset = scroll.scroll_state.scroll_offset;
        input.begin_frame();
        input.handle_event(&InputEvent::KeyUp {
            key: KeyCode::Down,
            modifiers: Modifiers::default(),
        });
        input.handle_event(&InputEvent::KeyDown {
            key: KeyCode::Up,
            modifiers: Modifiers::default(),
        });
        scroll.update(&input);
        assert!(scroll.scroll_state.scroll_offset < prev_offset);
    }

    #[test]
    fn scroll_view_home_end() {
        let mut scroll = ScrollView::new().content_height(1000.0);
        scroll.state.bounds = [0.0, 0.0, 200.0, 300.0];
        scroll.state.focused = true;
        scroll.scroll_state.scroll_offset = 500.0; // Start in middle

        let mut input = InputState::new();

        // Home should go to top
        input.handle_event(&InputEvent::KeyDown {
            key: KeyCode::Home,
            modifiers: Modifiers::default(),
        });
        scroll.update(&input);
        assert!((scroll.scroll_state.scroll_offset - 0.0).abs() < f32::EPSILON);

        // End should go to bottom
        input.begin_frame();
        input.handle_event(&InputEvent::KeyUp {
            key: KeyCode::Home,
            modifiers: Modifiers::default(),
        });
        input.handle_event(&InputEvent::KeyDown {
            key: KeyCode::End,
            modifiers: Modifiers::default(),
        });
        scroll.update(&input);
        let max = scroll.max_scroll();
        assert!((scroll.scroll_state.scroll_offset - max).abs() < f32::EPSILON);
    }

    #[test]
    fn scroll_view_unfocused_ignores_keyboard() {
        let mut scroll = ScrollView::new().content_height(1000.0);
        scroll.state.bounds = [0.0, 0.0, 200.0, 300.0];
        scroll.state.focused = false;

        let mut input = InputState::new();
        input.handle_event(&InputEvent::KeyDown {
            key: KeyCode::Down,
            modifiers: Modifiers::default(),
        });
        let response = scroll.update(&input);

        assert!(!response.changed);
        assert!((scroll.scroll_state.scroll_offset - 0.0).abs() < f32::EPSILON);
    }
}
