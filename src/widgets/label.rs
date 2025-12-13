//! Label widget for displaying text.

use crate::{
    widget::{Widget, WidgetState, WidgetResponse, WidgetRenderOutput},
    input::InputState,
    theme::Theme,
};
use lumina::Color;

#[cfg(feature = "a11y")]
use lumina::{AccessibilityAttrs, Role};

/// Label style configuration.
#[derive(Debug, Clone, Default)]
pub struct LabelStyle {
    /// Text color override.
    pub color: Option<Color>,
    /// Font size override.
    pub font_size: Option<f32>,
    /// Whether text is bold.
    pub bold: bool,
    /// Whether text is italic.
    pub italic: bool,
    /// Text alignment.
    pub align: TextAlign,
}

/// Text alignment options.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TextAlign {
    /// Align text to the left edge.
    #[default]
    Left,
    /// Center text horizontally.
    Center,
    /// Align text to the right edge.
    Right,
}

/// A text label widget.
pub struct Label {
    /// Common widget state.
    pub state: WidgetState,
    /// The text to display.
    pub text: String,
    /// Custom styling.
    pub style: LabelStyle,
}

impl Label {
    /// Create a new label with the given text.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            state: WidgetState::new(),
            text: text.into(),
            style: LabelStyle::default(),
        }
    }

    /// Set the text color.
    pub fn color(mut self, color: Color) -> Self {
        self.style.color = Some(color);
        self
    }

    /// Set the font size.
    pub fn font_size(mut self, size: f32) -> Self {
        self.style.font_size = Some(size);
        self
    }

    /// Set bold text.
    pub fn bold(mut self) -> Self {
        self.style.bold = true;
        self
    }

    /// Set italic text.
    pub fn italic(mut self) -> Self {
        self.style.italic = true;
        self
    }

    /// Set text alignment.
    pub fn align(mut self, align: TextAlign) -> Self {
        self.style.align = align;
        self
    }

    /// Update the text content.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }
}

impl Widget for Label {
    fn state(&self) -> &WidgetState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut WidgetState {
        &mut self.state
    }

    fn update(&mut self, _input: &InputState) -> WidgetResponse {
        // Labels don't handle input
        WidgetResponse::none()
    }

    fn render(&self, theme: &dyn Theme) -> WidgetRenderOutput {
        let output = WidgetRenderOutput::new();
        let _colors = theme.colors();

        // Text rendering would go here using TextRenderer
        // For now, return empty output

        output
    }

    #[cfg(feature = "a11y")]
    fn accessibility(&self) -> Option<AccessibilityAttrs> {
        Some(AccessibilityAttrs {
            role: Role::Label,
            label: Some(self.text.clone()),
            ..Default::default()
        })
    }
}
