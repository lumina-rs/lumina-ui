//! Label widget for displaying text.

use crate::{
    widget::{Widget, WidgetState, WidgetResponse, WidgetRenderOutput},
    input::InputState,
    theme::Theme,
    text::{TextLayout, TextAlign, TextVerticalAlign},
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
    /// Vertical text alignment.
    pub vertical_align: TextVerticalAlign,
    /// Whether to truncate with ellipsis if too long.
    pub truncate: bool,
    /// Maximum width for text (if set, enables wrapping or truncation).
    pub max_width: Option<f32>,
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

    /// Set vertical text alignment.
    pub fn vertical_align(mut self, align: TextVerticalAlign) -> Self {
        self.style.vertical_align = align;
        self
    }

    /// Enable text truncation with ellipsis.
    pub fn truncate(mut self) -> Self {
        self.style.truncate = true;
        self
    }

    /// Set maximum width for text wrapping.
    pub fn max_width(mut self, width: f32) -> Self {
        self.style.max_width = Some(width);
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
        let mut output = WidgetRenderOutput::new();
        let [x, y, w, h] = self.state.bounds;
        let colors = theme.colors();
        let label_theme = theme.label();

        // Determine text color
        let text_color = self.style.color.unwrap_or_else(|| {
            if self.state.enabled {
                colors.text
            } else {
                colors.text_secondary
            }
        });

        // Determine font size
        let font_size = self.style.font_size.unwrap_or(label_theme.font_size);

        // Build text layout
        let mut text_layout = TextLayout::new(&self.text)
            .font_size(font_size)
            .color_value(text_color)
            .align(self.style.align)
            .vertical_align(self.style.vertical_align);

        // Apply max width if set
        if let Some(max_w) = self.style.max_width {
            text_layout = text_layout.max_width(max_w);
        }

        // Apply truncation if set
        if self.style.truncate {
            text_layout = text_layout.truncate();
        }

        output.push_text_layout(text_layout, [x, y], [w, h]);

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
