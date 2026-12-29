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

use lumina::{Color, FontFeatures, FontWeight, RichText, Role, Style, TextOverflow, View};

use crate::theme::{DesignTokens, FocusRingTheme, StyledText, TextTier, Theme, ThemeContext};
use crate::widgets::selectable_text::{
    SelectableText, SelectableTextConfig, SelectableTextState, build_selectable_text_view,
};

// =============================================================================
// Theme data
// =============================================================================

/// Resolved theme defaults for rich text rendering.
#[derive(Debug, Clone)]
struct RichLabelThemeData {
    tokens: DesignTokens,
    font_family: String,
    monospace_font_family: String,
    font_features: Option<FontFeatures>,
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
            tokens: theme.tokens(),
            font_family: theme.font_family().to_string(),
            monospace_font_family: theme.monospace_font_family().to_string(),
            font_features: theme.font_features(),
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
    tier: TextTier,
    font_size: Option<f32>,
    color: Option<Color>,
    color_role: Option<RichLabelColorRole>,
    line_height: Option<f32>,
    letter_spacing: Option<f32>,
    weight: Option<FontWeight>,
    font_family: Option<String>,
    use_monospace: bool,
    font_features: Option<FontFeatures>,
    font_variations: Option<lumina::FontVariations>,
    overflow: TextOverflow,
    selectable: bool,
    key: Option<String>,
    theme_data: Option<RichLabelThemeData>,
}

impl RichLabel {
    fn new(content: RichText) -> Self {
        Self {
            content,
            tier: TextTier::Body,
            font_size: None,
            color: None,
            color_role: None,
            line_height: None,
            letter_spacing: None,
            weight: None,
            font_family: None,
            use_monospace: false,
            font_features: None,
            font_variations: None,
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

    /// Styles the label as a tier of the theme's type ramp — size, weight,
    /// leading, and tracking together — which spans then override individually.
    ///
    /// Later [`font_size`](Self::font_size), [`line_height`](Self::line_height),
    /// and [`letter_spacing`](Self::letter_spacing) calls still win; a changed
    /// size keeps the tier's leading ratio.
    pub fn tier(mut self, tier: TextTier) -> Self {
        self.tier = tier;
        self.font_size = None;
        self.line_height = None;
        self.letter_spacing = None;
        self.weight = None;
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

    /// Sets run-level letter spacing (tracking) in logical pixels.
    pub fn letter_spacing(mut self, spacing: f32) -> Self {
        self.letter_spacing = Some(spacing);
        self
    }

    /// Uses the theme's [`monospace_font_family`](Theme::monospace_font_family).
    pub fn monospace(mut self) -> Self {
        self.use_monospace = true;
        self.font_family = None;
        self
    }

    /// Sets OpenType font features on the run (merged tag-by-tag on top of
    /// theme and font-family defaults; spans override individual tags).
    pub fn font_features(mut self, features: FontFeatures) -> Self {
        self.font_features = Some(match self.font_features {
            Some(existing) => existing.merged_with(&features),
            None => features,
        });
        self
    }

    /// Enables tabular (fixed-width) numerals (`tnum`).
    pub fn tabular_nums(self) -> Self {
        self.font_features(FontFeatures::new().tabular_figures())
    }

    /// Sets OpenType variable font axis settings on the run (merged
    /// tag-by-tag across chained calls; spans override individual tags).
    pub fn font_variations(mut self, variations: lumina::FontVariations) -> Self {
        self.font_variations = Some(match self.font_variations {
            Some(existing) => existing.merged_with(&variations),
            None => variations,
        });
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
        let scoped_family = if self.font_family.is_none() && !self.use_monospace && !explicit_theme
        {
            crate::theme::scoped_font_family_override()
        } else {
            None
        };
        let scoped_features = if !explicit_theme {
            crate::theme::scoped_font_features_override()
        } else {
            None
        };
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

        let tier = self.tier;
        let font_size = self.font_size;
        let line_height = self.line_height;
        let letter_spacing = self.letter_spacing;
        let weight = self.weight;
        let resolved_family = self
            .font_family
            .or_else(|| self.use_monospace.then(|| td.monospace_font_family.clone()));
        let font_features = self.font_features;
        let font_variations = self.font_variations;
        let explicit_tokens = explicit_theme.then_some(td.tokens);
        let explicit_family = explicit_theme.then(|| td.font_family.clone());
        let explicit_features =
            explicit_theme.then(|| td.font_features.clone().unwrap_or_default());

        let apply_text_props = move |mut view: View| -> View {
            if let Some(tokens) = explicit_tokens {
                let metrics = tokens.text(tier);
                view = view.typography(metrics);
                if let Some(size) = font_size {
                    view = view.font_size(size);
                    if line_height.is_none() {
                        let ratio = tokens.type_scale.ramp[tier].line_height;
                        view = view.line_height(size * ratio);
                    }
                }
                if let Some(lh) = line_height {
                    view = view.line_height(lh);
                }
                if let Some(w) = weight {
                    view = view.text_weight(w);
                }
                if let Some(ls) = letter_spacing {
                    view = view.letter_spacing(ls);
                }
            } else {
                view = view.text_tier(tier);
                if let Some(size) = font_size {
                    view = view.font_size(size);
                }
                if let Some(lh) = line_height {
                    view = view.line_height(lh);
                }
                if let Some(w) = weight {
                    view = view.text_weight(w);
                }
                if let Some(ls) = letter_spacing {
                    view = view.letter_spacing(ls);
                }
            }

            if let Some(ref fam) = resolved_family {
                view = view.font_family(fam);
            } else if let Some(ref fam) = explicit_family {
                view = view.font_family(fam);
            } else if let Some(ref fam) = scoped_family {
                let f = fam.clone();
                view = view.with_style(|mut s| {
                    if s.font_family.is_none() {
                        s.font_family = Some(f);
                    }
                    s
                });
            }

            if let Some(ref feats) = explicit_features {
                let f = feats.clone();
                view = view.with_style(|s| s.font_features(f));
            } else if let Some(ref feats) = scoped_features {
                let f = feats.clone();
                view = view.with_style(|mut s| {
                    if s.inherited_font_features().is_none() {
                        s = s.font_features(f);
                    }
                    s
                });
            }

            if let Some(ref feats) = font_features {
                view = view.font_features(feats.clone());
            }
            if let Some(ref vars) = font_variations {
                view = view.font_variations(vars.clone());
            }
            view
        };

        if !self.selectable {
            let mut view = View::new()
                .rich_text(self.content)
                .text_color(base_color)
                .text_overflow(self.overflow)
                .style(Style::new().pointer_events(false));
            view = apply_text_props(view);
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
                let view = View::new()
                    .rich_text(content.clone())
                    .text_color(base_color)
                    .text_overflow(overflow)
                    .role(Role::StaticText)
                    .label(plain_for_base.as_ref());
                apply_text_props(view)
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

    #[test]
    fn tier_preserves_weight_and_letter_spacing_with_theme_and_features() {
        let solstice = crate::theme::SolsticeTheme::new();
        let display = rich_label(RichText::new().text("1234"))
            .tier(TextTier::Display)
            .tabular_nums()
            .monospace()
            .theme(&solstice)
            .build();
        let tc = display.text_content().expect("text content");
        let expected = solstice.text_style(TextTier::Display);
        assert_eq!(tc.font_size, expected.size);
        assert_eq!(tc.line_height, expected.line_height);
        assert_eq!(tc.weight, Some(expected.weight));
        assert_eq!(tc.letter_spacing, expected.letter_spacing);
        assert!(
            tc.letter_spacing < 0.0,
            "Solstice Display has negative tracking"
        );
        assert_eq!(
            tc.font_family.as_deref(),
            Some(solstice.monospace_font_family())
        );
        assert_eq!(
            tc.font_features,
            Some(FontFeatures::new().tabular_figures())
        );

        let tracked = rich_label(RichText::new().text("WIDE"))
            .letter_spacing(3.0)
            .build();
        assert_eq!(tracked.text_content().expect("tc").letter_spacing, 3.0);
    }
}
