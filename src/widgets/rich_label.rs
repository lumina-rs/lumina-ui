//! Rich text label widget.
//!
//! Displays formatted text with multiple styles using Lumina's `RichText`.
//! Each [`TextSpan`] becomes a child `View` with per-span styling applied.
//!
//! # Example
//!
//! ```ignore
//! use lumina::{RichText, Color};
//! use lumina_ui::widgets::rich_label;
//!
//! let text = RichText::new()
//!     .text("Hello, ")
//!     .bold("world")
//!     .colored("!", Color::hex(0xFF3B30));
//!
//! let view = rich_label(text).build();
//! ```

use lumina::{
    AlignItems, Color, FontWeight, RichText, Space, SpanStyle, Style, TextOverflow, View,
};

use crate::theme::{TextMetrics, TextTier, Theme, ThemeContext};

// =============================================================================
// Theme data
// =============================================================================

/// Resolved theme defaults for rich text rendering.
#[derive(Debug, Clone)]
struct RichLabelThemeData {
    font: TextMetrics,
    text_color: Color,
    font_family: String,
}

impl RichLabelThemeData {
    fn from_theme(theme: &dyn Theme) -> Self {
        let label = theme.label();
        let colors = theme.colors();
        Self {
            font: theme.text_style(TextTier::Body),
            text_color: label.color.unwrap_or(colors.text),
            font_family: theme.font_family().to_string(),
        }
    }
}

// =============================================================================
// RichLabel builder
// =============================================================================

/// Builder for a rich text label widget.
///
/// Created via [`rich_label()`]. Configure with builder methods, then call
/// [`.build()`](RichLabel::build) to produce a [`View`].
pub struct RichLabel {
    content: RichText,
    font_size: Option<f32>,
    color: Option<Color>,
    line_height: Option<f32>,
    overflow: TextOverflow,
    selectable: bool,
    theme_data: Option<RichLabelThemeData>,
}

impl RichLabel {
    fn new(content: RichText) -> Self {
        Self {
            content,
            font_size: None,
            color: None,
            line_height: None,
            overflow: TextOverflow::Wrap { max_lines: None },
            selectable: false,
            theme_data: None,
        }
    }

    /// Sets the base font size. Spans without a font_size override use this.
    ///
    /// Prefer [`tier`](Self::tier) or one of its presets: a bare size carries
    /// no weight and no leading, and it does not move when the theme does.
    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = Some(size);
        self
    }

    /// Styles the label as a tier of the theme's type ramp — size, weight and
    /// leading together — which spans then override individually.
    ///
    /// A later [`font_size`](Self::font_size) still wins and keeps the tier's
    /// leading ratio.
    pub fn tier(mut self, tier: TextTier) -> Self {
        let style = ThemeContext::current_theme().text_style(tier);
        self.font_size = Some(style.size);
        self.line_height = Some(style.line_height);
        self
    }

    /// Page title: the [`TextTier::Title`] tier in the theme's text color.
    pub fn title(self) -> Self {
        let color = ThemeContext::current_theme().colors().text;
        self.tier(TextTier::Title).color(color)
    }

    /// Section heading: the [`TextTier::Heading`] tier in the theme's text
    /// color.
    pub fn heading(self) -> Self {
        let color = ThemeContext::current_theme().colors().text;
        self.tier(TextTier::Heading).color(color)
    }

    /// Reading text: the [`TextTier::Body`] tier in the theme's text color.
    pub fn body(self) -> Self {
        let color = ThemeContext::current_theme().colors().text;
        self.tier(TextTier::Body).color(color)
    }

    /// Secondary description: the [`TextTier::Caption`] tier in the theme's
    /// secondary text color.
    pub fn caption(self) -> Self {
        let color = ThemeContext::current_theme().colors().text_secondary;
        self.tier(TextTier::Caption).color(color)
    }

    /// Sets the base text color. Spans without a color override use this.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Sets the line height.
    pub fn line_height(mut self, height: f32) -> Self {
        self.line_height = Some(height);
        self
    }

    /// Sets text overflow behavior.
    pub fn overflow(mut self, overflow: TextOverflow) -> Self {
        self.overflow = overflow;
        self
    }

    /// Truncates text with trailing ellipsis.
    pub fn truncate(self) -> Self {
        self.overflow(TextOverflow::Ellipsis)
    }

    /// Wraps onto as many lines as the width needs — the default, restated
    /// after a [`truncate`](Self::truncate).
    pub fn wrap(self) -> Self {
        self.overflow(TextOverflow::Wrap { max_lines: None })
    }

    /// Wraps onto at most `lines` lines, truncating the last with an
    /// ellipsis.
    pub fn max_lines(self, lines: u32) -> Self {
        self.overflow(TextOverflow::Wrap {
            max_lines: Some(lines),
        })
    }

    /// Makes the text selectable (pointer events enabled).
    pub fn selectable(mut self, selectable: bool) -> Self {
        self.selectable = selectable;
        self
    }

    /// Applies theme styling.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.theme_data = Some(RichLabelThemeData::from_theme(theme));
        self
    }

    /// Applies the dark (Obsidian) theme.
    pub fn dark(self) -> Self {
        self.theme(&*ThemeContext::current_dark())
    }

    /// Builds the rich label into a [`View`].
    ///
    /// Each span becomes a child View with per-span font size, color, weight,
    /// and style applied. The container is a wrapping row so spans flow inline.
    pub fn build(self) -> View {
        let theme_data = self
            .theme_data
            .unwrap_or_else(|| RichLabelThemeData::from_theme(&*ThemeContext::current_theme()));
        let td = &theme_data;
        let base_size = self.font_size.unwrap_or(td.font.size);
        let base_color = self.color.unwrap_or(td.text_color);
        let line_height = self
            .line_height
            .unwrap_or_else(|| td.font.with_size(base_size).line_height);

        let children: Vec<View> = self
            .content
            .spans
            .iter()
            .filter(|span| !span.text.is_empty())
            .map(|span| {
                let (size, color, family) = resolve_span_style(
                    span.span_style.as_ref(),
                    base_size,
                    base_color,
                    &td.font_family,
                );

                let mut view = View::new()
                    .text(&span.text)
                    .font_size(size)
                    .text_color(color)
                    .font_family(&family)
                    .line_height(line_height)
                    .text_overflow(self.overflow);

                // Apply weight via style if not Normal
                if let Some(ref ss) = span.span_style
                    && matches!(ss.weight, Some(FontWeight::Bold))
                {
                    view = view.style(
                        Style::new()
                            .pointer_events(self.selectable)
                            .flex_shrink(0.0),
                    );
                }

                if !self.selectable {
                    view = view.with_style(|s| s.pointer_events(false).flex_shrink(0.0));
                } else {
                    view = view.with_style(|s| s.flex_shrink(0.0));
                }

                view
            })
            .collect();

        // If there are no non-empty spans, return an empty view
        if children.is_empty() {
            return View::new();
        }

        // If there's only one span, skip the container
        if children.len() == 1 {
            // SAFETY: just checked len == 1
            return children.into_iter().next().unwrap_or_default();
        }

        let container_style = Style::new()
            .row()
            .gap(Space::Px(0.0))
            .align(AlignItems::Center);

        if !self.selectable {
            View::new()
                .style(container_style.pointer_events(false))
                .children(children)
        } else {
            View::new().style(container_style).children(children)
        }
    }
}

impl From<RichLabel> for View {
    fn from(label: RichLabel) -> Self {
        label.build()
    }
}

// =============================================================================
// Helpers
// =============================================================================

/// Resolves a span's effective font size, color, and font family.
fn resolve_span_style(
    span_style: Option<&SpanStyle>,
    base_size: f32,
    base_color: Color,
    base_family: &str,
) -> (f32, Color, String) {
    match span_style {
        Some(ss) => {
            let size = ss.font_size.unwrap_or(base_size);
            let color = ss.color.unwrap_or(base_color);
            let family = ss.font_family.as_deref().unwrap_or(base_family).to_string();
            (size, color, family)
        }
        None => (base_size, base_color, base_family.to_string()),
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a rich text label from a [`RichText`].
///
/// # Example
///
/// ```ignore
/// use lumina::{RichText, Color};
/// use lumina_ui::widgets::rich_label;
///
/// let view = rich_label(
///     RichText::new()
///         .text("Status: ")
///         .colored("Online", Color::hex(0x34C759))
/// ).build();
/// ```
pub fn rich_label(content: RichText) -> RichLabel {
    RichLabel::new(content)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use lumina::{Color, FontWeight, RichText, SpanStyle, TextSpan};

    #[test]
    fn empty_rich_text() {
        let view = rich_label(RichText::new()).build();
        let _ = view.id();
    }

    #[test]
    fn single_plain_span() {
        let view = rich_label(RichText::new().text("Hello")).build();
        let _ = view.id();
    }

    #[test]
    fn multiple_spans() {
        let view = rich_label(RichText::new().text("Hello, ").bold("world").text("!")).build();
        let _ = view.id();
    }

    #[test]
    fn colored_spans() {
        let view = rich_label(
            RichText::new()
                .text("Status: ")
                .colored("OK", Color::hex(0x34C759)),
        )
        .build();
        let _ = view.id();
    }

    #[test]
    fn with_font_size() {
        let view = rich_label(RichText::new().text("Big"))
            .font_size(24.0)
            .build();
        let _ = view.id();
    }

    #[test]
    fn with_color_override() {
        let view = rich_label(RichText::new().text("Red"))
            .color(Color::hex(0xFF0000))
            .build();
        let _ = view.id();
    }

    #[test]
    fn with_theme() {
        let view = rich_label(RichText::new().text("Themed"))
            .theme(&crate::theme::ObsidianTheme::new())
            .build();
        let _ = view.id();
    }

    #[test]
    fn dark_theme() {
        let view = rich_label(RichText::new().text("Dark")).dark().build();
        let _ = view.id();
    }

    #[test]
    fn into_view() {
        let _: View = rich_label(RichText::new().text("Convert")).into();
    }

    #[test]
    fn span_style_override() {
        let view = rich_label(
            RichText::new().push(
                TextSpan::new("Custom").style(
                    SpanStyle::new()
                        .font_size(20.0)
                        .color(Color::hex(0x0000FF))
                        .weight(FontWeight::Bold),
                ),
            ),
        )
        .build();
        let _ = view.id();
    }

    #[test]
    fn truncate() {
        let view = rich_label(RichText::new().text("Long text"))
            .truncate()
            .build();
        let _ = view.id();
    }

    #[test]
    fn wrap_text() {
        let view = rich_label(RichText::new().text("Wrapping"))
            .max_lines(3)
            .build();
        let _ = view.id();
    }

    #[test]
    fn selectable() {
        let view = rich_label(RichText::new().text("Select me"))
            .selectable(true)
            .build();
        let _ = view.id();
    }

    #[test]
    fn skips_empty_spans() {
        let view = rich_label(RichText::new().text("").text("visible").text("")).build();
        let _ = view.id();
    }

    #[test]
    fn resolve_span_defaults() {
        let (size, color, family) = resolve_span_style(None, 14.0, Color::BLACK, "sans-serif");
        assert_eq!(size, 14.0);
        assert_eq!(color, Color::BLACK);
        assert_eq!(family, "sans-serif");
    }

    #[test]
    fn resolve_span_overrides() {
        let ss = SpanStyle::new().font_size(20.0).color(Color::hex(0xFF0000));
        let (size, color, _) = resolve_span_style(Some(&ss), 14.0, Color::BLACK, "sans-serif");
        assert_eq!(size, 20.0);
        assert_eq!(color, Color::hex(0xFF0000));
    }
}
