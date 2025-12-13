//! Panel widget for grouping content with visual styling.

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

/// Panel style configuration.
#[derive(Debug, Clone)]
pub struct PanelStyle {
    /// Background color.
    pub background: Option<Color>,
    /// Border color.
    pub border_color: Option<Color>,
    /// Border width.
    pub border_width: f32,
    /// Corner radius.
    pub corner_radius: f32,
    /// Shadow softness (0 = no shadow).
    pub shadow: f32,
    /// Padding inside panel.
    pub padding: f32,
    /// Glass blur amount (requires compositor support).
    pub glass_blur: f32,
}

impl Default for PanelStyle {
    fn default() -> Self {
        Self {
            background: None,
            border_color: None,
            border_width: 0.0,
            corner_radius: 8.0,
            shadow: 0.0,
            padding: 16.0,
            glass_blur: 0.0,
        }
    }
}

/// A container panel widget.
pub struct Panel {
    /// Common widget state.
    pub state: WidgetState,
    /// Custom styling.
    pub style: PanelStyle,
}

impl Panel {
    /// Create a new panel.
    pub fn new() -> Self {
        Self {
            state: WidgetState::new(),
            style: PanelStyle::default(),
        }
    }

    /// Set background color.
    pub fn background(mut self, color: Color) -> Self {
        self.style.background = Some(color);
        self
    }

    /// Set border.
    pub fn border(mut self, width: f32, color: Color) -> Self {
        self.style.border_width = width;
        self.style.border_color = Some(color);
        self
    }

    /// Set corner radius.
    pub fn corner_radius(mut self, radius: f32) -> Self {
        self.style.corner_radius = radius;
        self
    }

    /// Enable shadow.
    pub fn shadow(mut self, softness: f32) -> Self {
        self.style.shadow = softness;
        self
    }

    /// Set padding.
    pub fn padding(mut self, padding: f32) -> Self {
        self.style.padding = padding;
        self
    }

    /// Enable glass blur effect.
    pub fn glass(mut self, blur: f32) -> Self {
        self.style.glass_blur = blur;
        self
    }

    /// Get content bounds (inside padding).
    pub fn content_bounds(&self) -> [f32; 4] {
        let [x, y, w, h] = self.state.bounds;
        let p = self.style.padding;
        [x + p, y + p, w - p * 2.0, h - p * 2.0]
    }
}

impl Default for Panel {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Panel {
    fn state(&self) -> &WidgetState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut WidgetState {
        &mut self.state
    }

    fn update(&mut self, _input: &InputState) -> WidgetResponse {
        WidgetResponse::none()
    }

    fn render(&self, theme: &dyn Theme) -> WidgetRenderOutput {
        let mut output = WidgetRenderOutput::new();
        let [x, y, w, h] = self.state.bounds;
        let colors = theme.colors();

        let bg = self.style.background.unwrap_or(colors.surface);
        let border = self.style.border_color.unwrap_or(colors.border);

        let mut panel = quad([x, y], [w, h], color_to_array(bg));
        panel.radii = [self.style.corner_radius; 4];
        panel.border_width = self.style.border_width;
        panel.border_color = color_to_array(border);
        panel.shadow_softness = self.style.shadow;
        panel.shadow_color = if self.style.shadow > 0.0 { [0.0, 0.0, 0.0, 0.15] } else { [0.0; 4] };
        panel.shadow_offset = [0.0, self.style.shadow / 4.0];
        output.push_quad(panel);

        output
    }
}
