//! Rich text label widget.
//!
//! Displays formatted text with multiple styles using Lumina's `RichText`
//! rendered as a single shaped text view with native inline wrapping,
//! kerning, baseline alignment, and decorations.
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

use std::rc::Rc;

use lumina::{Color, RichText, Role, Style, TextOverflow, View};

use crate::theme::{FocusRingTheme, TextMetrics, TextTier, Theme, ThemeContext};
use crate::widgets::selectable_text::{
    SelectableText, SelectableTextConfig, SelectableTextState, build_selectable_text_view,
};

// =============================================================================
// Theme data
// =============================================================================

/// Resolved theme defaults for rich text rendering.
#[derive(Debug, Clone)]
struct RichLabelThemeData {
    font: TextMetrics,
    text_color: Color,
    secondary_color: Color,
    selection_color: Color,
    focus_ring: FocusRingTheme,
    focus_ring_color: Color,
}

impl RichLabelThemeData {
    fn from_theme(theme: &dyn Theme) -> Self {
        let label = theme.label();
        let colors = theme.colors();
        Self {
            font: theme.text_style(TextTier::Body),
            text_color: label.color.unwrap_or(colors.text),
            secondary_color: label.secondary_color.unwrap_or(colors.text_secondary),
            selection_color: theme
                .text_input()
                .selection_color
                .unwrap_or(colors.selection),
            focus_ring: theme.focus_ring().clone(),
            focus_ring_color: colors.focus_ring,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RichLabelColorRole {
    Primary,
    Secondary,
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
    color_role: Option<RichLabelColorRole>,
    line_height: Option<f32>,
    overflow: TextOverflow,
    selectable: bool,
    key: Option<String>,
    theme_data: Option<RichLabelThemeData>,
}

impl RichLabel {
    fn new(content: RichText) -> Self {
        Self {
            content,
            font_size: None,
            color: None,
            color_role: None,
            line_height: None,
            overflow: TextOverflow::Wrap { max_lines: None },
            selectable: false,
            key: None,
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
    pub fn title(mut self) -> Self {
        self.color_role = Some(RichLabelColorRole::Primary);
        self.tier(TextTier::Title)
    }

    /// Section heading: the [`TextTier::Heading`] tier in the theme's text
    /// color.
    pub fn heading(mut self) -> Self {
        self.color_role = Some(RichLabelColorRole::Primary);
        self.tier(TextTier::Heading)
    }

    /// Reading text: the [`TextTier::Body`] tier in the theme's text color.
    pub fn body(mut self) -> Self {
        self.color_role = Some(RichLabelColorRole::Primary);
        self.tier(TextTier::Body)
    }

    /// Secondary description: the [`TextTier::Caption`] tier in the theme's
    /// secondary text color.
    pub fn caption(mut self) -> Self {
        self.color_role = Some(RichLabelColorRole::Secondary);
        self.tier(TextTier::Caption)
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

    /// Makes the rich text selectable and copyable without requiring callers
    /// to allocate or manage a state object.
    ///
    /// When enabled, hovering displays an I-beam cursor (`CursorStyle::Text`),
    /// click-drag selects characters, double-click selects words, triple-click
    /// selects lines/paragraphs, `Shift+Click` and `Shift+Arrow`/`Home`/`End`
    /// extend the selection, `Cmd/Ctrl+A` selects all, `Cmd/Ctrl+C` copies the
    /// selected plain text to the clipboard, `Escape` clears the selection,
    /// and clicking elsewhere clears selection on blur. The view remains
    /// read-only (`Role::StaticText`) and never opens a soft keyboard.
    pub fn selectable(mut self, selectable: bool) -> Self {
        self.selectable = selectable;
        self
    }

    /// Assigns an explicit stable key to this rich label (used for selection
    /// persistence across sibling reorders and for test queries).
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Binds an explicit [`SelectableTextState`] handle for programmatic
    /// selection reads/updates and implicitly enables [`selectable(true)`](Self::selectable).
    ///
    /// Returns a [`SelectableText<RichLabel>`] wrapper so [`RichLabel`] itself
    /// remains `Send + Sync + UnwindSafe + RefUnwindSafe`.
    pub fn selection_state(self, state: &SelectableTextState) -> SelectableText<Self> {
        SelectableText::with_state(self, state.clone())
    }

    /// Registers a callback invoked whenever the selected plain text changes
    /// (`Some(slice)` when non-empty, `None` when cleared) and implicitly
    /// enables [`selectable(true)`](Self::selectable).
    ///
    /// Returns a [`SelectableText<RichLabel>`] wrapper so [`RichLabel`] itself
    /// remains `Send + Sync + UnwindSafe + RefUnwindSafe`.
    pub fn on_selection_change(self, f: impl Fn(Option<&str>) + 'static) -> SelectableText<Self> {
        SelectableText::with_callback(self, Rc::new(f))
    }

    /// Applies theme styling.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.theme_data = Some(RichLabelThemeData::from_theme(theme));
        self
    }

    /// Builds the rich label into a single [`View`] carrying styled spans
    /// (or a selectable static-text wrapper when [`selectable(true)`](Self::selectable)
    /// is enabled).
    pub fn build(self) -> View {
        self.build_with_selection(None, None)
    }

    pub(crate) fn build_with_selection(
        self,
        selection_state: Option<SelectableTextState>,
        on_selection_change: Option<Rc<dyn Fn(Option<&str>)>>,
    ) -> View {
        let has_visible = self.content.spans.iter().any(|span| !span.text.is_empty());
        if !has_visible {
            return View::new();
        }

        let explicit_theme = self.theme_data.is_some();
        let theme_data = self
            .theme_data
            .unwrap_or_else(|| RichLabelThemeData::from_theme(&*ThemeContext::current_theme()));
        let td = &theme_data;
        let base_color = if let Some(color) = self.color {
            color
        } else if let Some(inks) = crate::theme::current_selection_inks() {
            match self.color_role {
                Some(RichLabelColorRole::Secondary) => inks.secondary,
                Some(RichLabelColorRole::Primary) | None => inks.primary,
            }
        } else {
            match self.color_role {
                Some(RichLabelColorRole::Secondary) => td.secondary_color,
                Some(RichLabelColorRole::Primary) | None => td.text_color,
            }
        };

        let explicit_metrics =
            if explicit_theme || self.font_size.is_some() || self.line_height.is_some() {
                let base_size = self.font_size.unwrap_or(td.font.size);
                let line_height = self
                    .line_height
                    .unwrap_or_else(|| td.font.with_size(base_size).line_height);
                Some((base_size, line_height))
            } else {
                None
            };

        if !self.selectable {
            let mut view = View::new()
                .rich_text(self.content)
                .text_color(base_color)
                .text_overflow(self.overflow)
                .style(Style::new().pointer_events(false));

            if let Some((base_size, line_height)) = explicit_metrics {
                view = view.font_size(base_size).line_height(line_height);
            } else {
                view = view.text_tier(TextTier::Body);
            }
            if let Some(key) = self.key {
                view = view.key(key);
            }
            return view;
        }

        let plain_text: Rc<str> = Rc::from(self.content.plain_text());
        let content = self.content;
        let overflow = self.overflow;
        let key = self
            .key
            .unwrap_or_else(|| crate::widgets::uncontrolled_slot_key("selectable-text", None));
        let selection_color = explicit_theme.then_some(theme_data.selection_color);
        let focus_ring =
            explicit_theme.then(|| (theme_data.focus_ring.clone(), theme_data.focus_ring_color));

        let plain_for_base = Rc::clone(&plain_text);
        build_selectable_text_view(
            SelectableTextConfig {
                key,
                plain_text,
                external_state: selection_state,
                selection_color,
                focus_ring,
                on_selection_change,
                wrap_outer: true,
                #[cfg(feature = "markdown")]
                link_hooks: None,
            },
            move || {
                let mut view = View::new()
                    .rich_text(content.clone())
                    .text_color(base_color)
                    .text_overflow(overflow)
                    .role(Role::StaticText)
                    .label(plain_for_base.as_ref());

                if let Some((base_size, line_height)) = explicit_metrics {
                    view = view.font_size(base_size).line_height(line_height);
                } else {
                    view = view.text_tier(TextTier::Body);
                }
                view
            },
        )
    }
}

impl From<RichLabel> for View {
    fn from(label: RichLabel) -> Self {
        label.build()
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
        let view =
            crate::theme::with_dark_theme(|| rich_label(RichText::new().text("Dark")).build());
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
    fn builds_single_view_with_styled_spans() {
        let view = rich_label(
            RichText::new()
                .text("Hello, ")
                .bold("world")
                .colored("!", Color::hex(0xFF0000)),
        )
        .font_size(18.0)
        .build();
        assert!(
            view.child_views().is_empty(),
            "rich_label should emit one View"
        );
        let tc = view.text_content().expect("text content");
        assert_eq!(tc.text, "Hello, world!");
        assert_eq!(tc.font_size, 18.0);
        assert_eq!(tc.spans.len(), 2);
        assert_eq!(tc.spans[0].range, 7..12);
        assert_eq!(tc.spans[0].style.weight, Some(FontWeight::Bold));
        assert_eq!(tc.spans[1].range, 12..13);
        assert_eq!(tc.spans[1].style.color, Some(Color::hex(0xFF0000)));
    }
}
