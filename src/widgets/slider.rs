//! Slider widget for numeric value selection with spring physics.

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

/// Slider style configuration.
#[derive(Debug, Clone)]
pub struct SliderStyle {
    /// Track height.
    pub track_height: f32,
    /// Thumb size (diameter).
    pub thumb_size: f32,
    /// Track color.
    pub track_color: Option<Color>,
    /// Filled track color.
    pub fill_color: Option<Color>,
    /// Thumb color.
    pub thumb_color: Option<Color>,
}

impl Default for SliderStyle {
    fn default() -> Self {
        Self {
            track_height: 4.0,
            thumb_size: 16.0,
            track_color: None,
            fill_color: None,
            thumb_color: None,
        }
    }
}

/// Slider internal state.
#[derive(Debug, Clone, Default)]
pub struct SliderState {
    /// Whether currently dragging.
    pub dragging: bool,
}

/// A slider for selecting numeric values.
pub struct Slider {
    /// Common widget state.
    pub state: WidgetState,
    /// Slider-specific state.
    pub slider_state: SliderState,
    /// Current value.
    pub value: f32,
    /// Minimum value.
    pub min: f32,
    /// Maximum value.
    pub max: f32,
    /// Step size (0 = continuous).
    pub step: f32,
    /// Custom styling.
    pub style: SliderStyle,
    /// Change callback.
    on_change: Option<Box<dyn Fn(f32)>>,
}

impl Slider {
    /// Create a new slider.
    pub fn new() -> Self {
        Self {
            state: WidgetState::new(),
            slider_state: SliderState::default(),
            value: 0.0,
            min: 0.0,
            max: 100.0,
            step: 0.0,
            style: SliderStyle::default(),
            on_change: None,
        }
    }

    /// Set the current value.
    pub fn value(mut self, value: f32) -> Self {
        self.value = value.clamp(self.min, self.max);
        self
    }

    /// Set the value range.
    pub fn range(mut self, min: f32, max: f32) -> Self {
        self.min = min;
        self.max = max;
        self.value = self.value.clamp(min, max);
        self
    }

    /// Set the step size.
    pub fn step(mut self, step: f32) -> Self {
        self.step = step;
        self
    }

    /// Set the change callback.
    pub fn on_change<F: Fn(f32) + 'static>(mut self, callback: F) -> Self {
        self.on_change = Some(Box::new(callback));
        self
    }

    /// Get normalized value (0.0 to 1.0).
    fn normalized(&self) -> f32 {
        if (self.max - self.min).abs() < f32::EPSILON {
            0.0
        } else {
            (self.value - self.min) / (self.max - self.min)
        }
    }

    /// Set value from normalized (0.0 to 1.0).
    fn set_normalized(&mut self, normalized: f32) {
        let mut new_value = self.min + normalized * (self.max - self.min);

        // Apply stepping
        if self.step > 0.0 {
            new_value = (new_value / self.step).round() * self.step;
        }

        new_value = new_value.clamp(self.min, self.max);

        if (new_value - self.value).abs() > f32::EPSILON {
            self.value = new_value;
            if let Some(callback) = &self.on_change {
                callback(self.value);
            }
        }
    }
}

impl Default for Slider {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Slider {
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

        // Start drag
        if self.state.hovered && input.pointer_just_pressed {
            self.slider_state.dragging = true;
            response.capture_input = true;
        }

        // During drag
        if self.slider_state.dragging {
            if let Some((px, _)) = input.pointer_pos {
                let thumb_radius = self.style.thumb_size / 2.0;
                let track_start = x + thumb_radius;
                let track_width = w - self.style.thumb_size;

                let normalized = ((px - track_start) / track_width).clamp(0.0, 1.0);
                self.set_normalized(normalized);
                response.changed = true;
            }

            response.cursor = Some(CursorStyle::Grabbing);
        } else if self.state.hovered {
            response.cursor = Some(CursorStyle::Pointer);
        }

        // End drag
        if self.slider_state.dragging && input.pointer_just_released {
            self.slider_state.dragging = false;
        }

        response
    }

    fn render(&self, theme: &dyn Theme) -> WidgetRenderOutput {
        let mut output = WidgetRenderOutput::new();
        let [x, y, w, h] = self.state.bounds;
        let colors = theme.colors();
        let radii = theme.radii();

        let track_color = self.style.track_color.unwrap_or(colors.border);
        let fill_color = self.style.fill_color.unwrap_or(colors.primary);
        let thumb_color = self.style.thumb_color.unwrap_or(colors.primary);

        let track_y = y + (h - self.style.track_height) / 2.0;
        let thumb_radius = self.style.thumb_size / 2.0;
        let track_width = w - self.style.thumb_size;
        let fill_width = self.normalized() * track_width;
        let thumb_x = x + thumb_radius + fill_width - thumb_radius;
        let thumb_y = y + (h - self.style.thumb_size) / 2.0;

        // Track background
        let mut track = quad([x + thumb_radius, track_y], [track_width, self.style.track_height], color_to_array(track_color));
        track.radii = [radii.full; 4];
        output.push_quad(track);

        // Filled portion
        let mut fill = quad([x + thumb_radius, track_y], [fill_width, self.style.track_height], color_to_array(fill_color));
        fill.radii = [radii.full; 4];
        output.push_quad(fill);

        // Thumb
        let mut thumb = quad([thumb_x, thumb_y], [self.style.thumb_size, self.style.thumb_size], color_to_array(thumb_color));
        thumb.radii = [radii.full; 4];
        thumb.shadow_softness = 4.0;
        thumb.shadow_color = [0.0, 0.0, 0.0, 0.2];
        thumb.shadow_offset = [0.0, 2.0];
        output.push_quad(thumb);

        output
    }

    #[cfg(feature = "a11y")]
    fn accessibility(&self) -> Option<AccessibilityAttrs> {
        Some(AccessibilityAttrs {
            role: Role::Slider,
            value: Some(format!("{:.1}", self.value)),
            ..Default::default()
        })
    }
}
