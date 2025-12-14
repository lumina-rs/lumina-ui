//! Core widget trait and types.
//!
//! All widgets in lumina-widgets implement the [`Widget`] trait, which provides
//! a consistent interface for rendering, input handling, and accessibility.

use lumina::{QuadInstance, TextInstance};

use crate::text::TextLayout;

#[cfg(feature = "a11y")]
use lumina::AccessibilityAttrs;

/// Unique identifier for a widget instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WidgetId(u64);

impl WidgetId {
    /// Create a new unique widget ID.
    pub fn new() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        Self(NEXT_ID.fetch_add(1, Ordering::Relaxed))
    }

    /// Get the raw ID value.
    pub fn raw(&self) -> u64 {
        self.0
    }
}

impl Default for WidgetId {
    fn default() -> Self {
        Self::new()
    }
}

/// Common state shared by all widgets.
#[derive(Debug, Clone)]
pub struct WidgetState {
    /// Unique identifier for this widget.
    pub id: WidgetId,
    /// Whether the widget is currently focused.
    pub focused: bool,
    /// Whether the widget is hovered by pointer.
    pub hovered: bool,
    /// Whether the widget is being pressed/activated.
    pub pressed: bool,
    /// Whether the widget is enabled (accepts input).
    pub enabled: bool,
    /// Bounding box: [x, y, width, height] in logical pixels.
    pub bounds: [f32; 4],
}

impl Default for WidgetState {
    fn default() -> Self {
        Self {
            id: WidgetId::new(),
            focused: false,
            hovered: false,
            pressed: false,
            enabled: true,
            bounds: [0.0, 0.0, 0.0, 0.0],
        }
    }
}

impl WidgetState {
    /// Create a new widget state with default values.
    pub fn new() -> Self {
        Self::default()
    }

    /// Check if a point (in logical pixels) is within the widget bounds.
    pub fn contains_point(&self, x: f32, y: f32) -> bool {
        let [bx, by, bw, bh] = self.bounds;
        x >= bx && x < bx + bw && y >= by && y < by + bh
    }

    /// Set the bounds of this widget.
    pub fn with_bounds(mut self, x: f32, y: f32, width: f32, height: f32) -> Self {
        self.bounds = [x, y, width, height];
        self
    }

    /// Set whether this widget is enabled.
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

/// Response from widget update, indicating what happened.
#[derive(Debug, Clone, Default)]
pub struct WidgetResponse {
    /// Widget was clicked/activated.
    pub clicked: bool,
    /// Widget value changed.
    pub changed: bool,
    /// Widget gained focus.
    pub focus_gained: bool,
    /// Widget lost focus.
    pub focus_lost: bool,
    /// Widget wants to capture subsequent input (e.g., during drag).
    pub capture_input: bool,
    /// Widget requests a specific cursor style.
    pub cursor: Option<CursorStyle>,
}

impl WidgetResponse {
    /// Create an empty response (nothing happened).
    pub fn none() -> Self {
        Self::default()
    }

    /// Create a response indicating the widget was clicked.
    pub fn clicked() -> Self {
        Self {
            clicked: true,
            ..Default::default()
        }
    }

    /// Create a response indicating the widget value changed.
    pub fn changed() -> Self {
        Self {
            changed: true,
            ..Default::default()
        }
    }

    /// Merge with another response (OR all fields).
    pub fn merge(self, other: Self) -> Self {
        Self {
            clicked: self.clicked || other.clicked,
            changed: self.changed || other.changed,
            focus_gained: self.focus_gained || other.focus_gained,
            focus_lost: self.focus_lost || other.focus_lost,
            capture_input: self.capture_input || other.capture_input,
            cursor: self.cursor.or(other.cursor),
        }
    }
}

/// Cursor styles that widgets can request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorStyle {
    /// Default arrow cursor.
    Default,
    /// Text insertion cursor (I-beam).
    Text,
    /// Pointer/hand cursor for clickable elements.
    Pointer,
    /// Grabbing/move cursor.
    Grab,
    /// Currently grabbing.
    Grabbing,
    /// Horizontal resize cursor.
    ResizeHorizontal,
    /// Vertical resize cursor.
    ResizeVertical,
    /// Not allowed/disabled cursor.
    NotAllowed,
}

/// Render output from a widget.
///
/// Contains both immediate render primitives (`quads`, `text`) and
/// declarative text descriptions (`text_layouts`). The application layer
/// processes `text_layouts` using `TextRenderer` to create actual `TextInstance`
/// objects.
#[derive(Debug, Default)]
pub struct WidgetRenderOutput {
    /// Quad instances to render.
    pub quads: Vec<QuadInstance>,
    /// Text instances to render (pre-rendered with UVs from glyph atlas).
    pub text: Vec<TextInstance>,
    /// Declarative text descriptions for deferred rendering.
    ///
    /// Widgets populate this with text they want rendered. The application
    /// layer processes these using `TextRenderer` to create `TextInstance`
    /// objects. Each layout includes position, size, color, and alignment info.
    pub text_layouts: Vec<PositionedTextLayout>,
}

/// A text layout with its render position.
#[derive(Debug, Clone)]
pub struct PositionedTextLayout {
    /// The text layout describing content and style.
    pub layout: TextLayout,
    /// Position [x, y] for the text (interpretation depends on alignment).
    pub position: [f32; 2],
    /// Bounds [width, height] for text wrapping and alignment.
    pub bounds: [f32; 2],
}

impl WidgetRenderOutput {
    /// Create an empty render output.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a quad to the output.
    pub fn push_quad(&mut self, quad: QuadInstance) {
        self.quads.push(quad);
    }

    /// Add a text instance to the output.
    pub fn push_text(&mut self, text: TextInstance) {
        self.text.push(text);
    }

    /// Add a text layout for deferred rendering.
    ///
    /// The application layer will process this using `TextRenderer` to
    /// create actual `TextInstance` objects for rendering.
    pub fn push_text_layout(&mut self, layout: TextLayout, position: [f32; 2], bounds: [f32; 2]) {
        self.text_layouts.push(PositionedTextLayout {
            layout,
            position,
            bounds,
        });
    }

    /// Merge with another render output.
    pub fn extend(&mut self, other: Self) {
        self.quads.extend(other.quads);
        self.text.extend(other.text);
        self.text_layouts.extend(other.text_layouts);
    }
}

/// The core widget trait.
///
/// All interactive UI elements implement this trait. It provides a unified
/// interface for the widget lifecycle:
///
/// 1. **Update**: Process input and update internal state
/// 2. **Render**: Generate render primitives (quads, text)
/// 3. **Accessibility**: Provide accessibility information
///
/// # Example Implementation
///
/// ```ignore
/// use lumina_widgets::{Widget, WidgetState, WidgetResponse, WidgetRenderOutput};
///
/// struct MyWidget {
///     state: WidgetState,
///     label: String,
/// }
///
/// impl Widget for MyWidget {
///     fn state(&self) -> &WidgetState {
///         &self.state
///     }
///
///     fn state_mut(&mut self) -> &mut WidgetState {
///         &mut self.state
///     }
///
///     fn update(&mut self, input: &InputState) -> WidgetResponse {
///         // Handle input...
///         WidgetResponse::none()
///     }
///
///     fn render(&self, theme: &dyn Theme) -> WidgetRenderOutput {
///         // Generate render primitives...
///         WidgetRenderOutput::new()
///     }
/// }
/// ```
pub trait Widget {
    /// Get a reference to the widget's common state.
    fn state(&self) -> &WidgetState;

    /// Get a mutable reference to the widget's common state.
    fn state_mut(&mut self) -> &mut WidgetState;

    /// Update the widget with the current input state.
    ///
    /// Called once per frame. Returns a response indicating what happened.
    fn update(&mut self, input: &crate::input::InputState) -> WidgetResponse;

    /// Render the widget to quads and text instances.
    ///
    /// Called once per frame after update.
    fn render(&self, theme: &dyn crate::theme::Theme) -> WidgetRenderOutput;

    /// Get accessibility attributes for this widget.
    ///
    /// Override this to provide custom accessibility information.
    /// This method is only available when the `a11y` feature is enabled.
    #[cfg(feature = "a11y")]
    fn accessibility(&self) -> Option<AccessibilityAttrs> {
        None
    }

    /// Get the widget's unique ID.
    fn id(&self) -> WidgetId {
        self.state().id
    }

    /// Check if the widget is focused.
    fn is_focused(&self) -> bool {
        self.state().focused
    }

    /// Check if the widget is hovered.
    fn is_hovered(&self) -> bool {
        self.state().hovered
    }

    /// Check if the widget is pressed.
    fn is_pressed(&self) -> bool {
        self.state().pressed
    }

    /// Check if the widget is enabled.
    fn is_enabled(&self) -> bool {
        self.state().enabled
    }

    /// Set whether the widget is focused.
    fn set_focused(&mut self, focused: bool) {
        self.state_mut().focused = focused;
    }

    /// Set the widget bounds.
    fn set_bounds(&mut self, x: f32, y: f32, width: f32, height: f32) {
        self.state_mut().bounds = [x, y, width, height];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widget_id_is_unique() {
        let id1 = WidgetId::new();
        let id2 = WidgetId::new();
        assert_ne!(id1, id2);
    }

    #[test]
    fn widget_state_contains_point() {
        let state = WidgetState::default().with_bounds(10.0, 20.0, 100.0, 50.0);

        assert!(state.contains_point(10.0, 20.0)); // top-left
        assert!(state.contains_point(50.0, 40.0)); // center
        assert!(state.contains_point(109.0, 69.0)); // near bottom-right

        assert!(!state.contains_point(9.0, 20.0)); // just left
        assert!(!state.contains_point(110.0, 20.0)); // just right
        assert!(!state.contains_point(50.0, 70.0)); // just below
    }

    #[test]
    fn widget_response_merge() {
        let a = WidgetResponse::clicked();
        let b = WidgetResponse::changed();
        let merged = a.merge(b);

        assert!(merged.clicked);
        assert!(merged.changed);
    }
}
