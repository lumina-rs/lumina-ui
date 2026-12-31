//! Layout helpers for composing Views.
//!
//! This module provides declarative stack layout functions that return
//! `lumina::View` instances configured with flexbox styling.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::layout::{vstack, hstack, spacer};
//! use lumina_ui::theme::Space;
//! use lumina_ui::widgets::button;
//!
//! let ui = vstack([
//!     hstack([
//!         button("Cancel").build(),
//!         spacer(),
//!         button("Save").build(),
//!     ]),
//!     spacer(),
//!     hstack([
//!         button("Help").build(),
//!     ]).gap(Space::Md),
//! ]).padding(Space::Lg).gap(Space::Lg);
//! ```

use std::rc::Rc;

use lumina::{
    AlignItems, Color, FlexDirection, FlexWrap, FontWeight, GridTrack, JustifyContent, RepeatCount,
    Role, Style, TextOverflow, TrackBound, View,
};

use crate::theme::{
    DesignTokens, FocusRingTheme, Space, StyledText, TextColorRole as LayoutTextColorRole,
    TextMetrics, TextTier, Theme, ThemeColors, ThemeContext,
};
use crate::widgets::selectable_text::{
    SelectableText, SelectableTextConfig, SelectableTextState, build_selectable_text_view,
};

pub use crate::theme::TextColorRole;

pub mod composition;
pub use composition::{FormLayout, ListDetail, PageContainer, form, list_detail, page};
#[cfg(feature = "overlays")]
pub use composition::{SidebarLayout, sidebar_layout};

// =============================================================================
// Stack Builders
// =============================================================================

/// A vertical stack layout builder.
///
/// Creates a flexbox column layout. Chain methods to configure styling,
/// then use as a `View` via `Into<View>`.
pub struct VStack {
    children: Vec<View>,
    /// `None` means the theme's [`Space::Md`] — a gap separates siblings at
    /// every depth, so a scale step is the right default and it composes.
    gap: Option<Space>,
    /// Padding has no theme default: it is a container's inset, and defaulting
    /// it would compound at every level of a nested layout. Four steps, in the
    /// CSS order: top, right, bottom, left.
    padding: [Space; 4],
    align: AlignItems,
    justify: JustifyContent,
}

impl VStack {
    /// Creates a new vertical stack with the given children.
    pub fn new(children: impl IntoIterator<Item = View>) -> Self {
        Self {
            children: children.into_iter().collect(),
            gap: None,
            padding: [Space::None; 4],
            align: AlignItems::Stretch,
            justify: JustifyContent::Start,
        }
    }

    /// Sets the gap between children, as a [`Space`] step.
    ///
    /// Left unset, the gap is the theme's [`Space::Md`]. Pass [`Space::None`]
    /// for none.
    pub fn gap(mut self, gap: Space) -> Self {
        self.gap = Some(gap);
        self
    }

    /// Sets uniform padding on all sides, as a [`Space`] step.
    pub fn padding(mut self, padding: Space) -> Self {
        self.padding = [padding; 4];
        self
    }

    /// Sets padding per edge, in the CSS order: top, right, bottom, left.
    ///
    /// The shape chrome wants — a row that breathes more at the sides than at
    /// the ends — without dropping to raw pixels to express it.
    pub fn padding_edges(mut self, top: Space, right: Space, bottom: Space, left: Space) -> Self {
        self.padding = [top, right, bottom, left];
        self
    }

    /// Sets cross-axis alignment (horizontal for vstack).
    pub fn align(mut self, align: AlignItems) -> Self {
        self.align = align;
        self
    }

    /// Sets main-axis alignment (vertical for vstack).
    pub fn justify(mut self, justify: JustifyContent) -> Self {
        self.justify = justify;
        self
    }

    /// Centers children on both axes.
    pub fn center(mut self) -> Self {
        self.align = AlignItems::Center;
        self.justify = JustifyContent::Center;
        self
    }

    /// Builds the stack as a View.
    pub fn build(self) -> View {
        let [top, right, bottom, left] = self.padding;
        let style = crate::theme::apply_scoped_theme_defaults(
            Style::new()
                .flex_direction(FlexDirection::Column)
                .gap(self.gap.unwrap_or(Space::Md))
                .padding_edges(top, right, bottom, left)
                .align(self.align)
                .justify(self.justify),
        );

        View::new().style(style).children(self.children)
    }
}

impl From<VStack> for View {
    fn from(stack: VStack) -> Self {
        stack.build()
    }
}

/// A horizontal stack layout builder.
///
/// Creates a flexbox row layout. Chain methods to configure styling,
/// then use as a `View` via `Into<View>`.
pub struct HStack {
    children: Vec<View>,
    /// `None` means the theme's [`Space::Md`]; see [`VStack::gap`].
    gap: Option<Space>,
    /// No theme default; see [`VStack::padding`].
    padding: [Space; 4],
    align: AlignItems,
    justify: JustifyContent,
    flex_wrap: FlexWrap,
}

impl HStack {
    /// Creates a new horizontal stack with the given children.
    pub fn new(children: impl IntoIterator<Item = View>) -> Self {
        Self {
            children: children.into_iter().collect(),
            gap: None,
            padding: [Space::None; 4],
            align: AlignItems::Center, // Default to vertical centering for hstack
            justify: JustifyContent::Start,
            flex_wrap: FlexWrap::NoWrap,
        }
    }

    /// Sets the gap between children, as a [`Space`] step.
    ///
    /// Left unset, the gap is the theme's [`Space::Md`]. Pass [`Space::None`]
    /// for none.
    pub fn gap(mut self, gap: Space) -> Self {
        self.gap = Some(gap);
        self
    }

    /// Sets uniform padding on all sides, as a [`Space`] step.
    pub fn padding(mut self, padding: Space) -> Self {
        self.padding = [padding; 4];
        self
    }

    /// Sets padding per edge, in the CSS order: top, right, bottom, left.
    ///
    /// The shape chrome wants — a row that breathes more at the sides than at
    /// the ends — without dropping to raw pixels to express it.
    pub fn padding_edges(mut self, top: Space, right: Space, bottom: Space, left: Space) -> Self {
        self.padding = [top, right, bottom, left];
        self
    }

    /// Sets cross-axis alignment (vertical for hstack).
    pub fn align(mut self, align: AlignItems) -> Self {
        self.align = align;
        self
    }

    /// Sets main-axis alignment (horizontal for hstack).
    pub fn justify(mut self, justify: JustifyContent) -> Self {
        self.justify = justify;
        self
    }

    /// Centers children on both axes.
    pub fn center(mut self) -> Self {
        self.align = AlignItems::Center;
        self.justify = JustifyContent::Center;
        self
    }

    /// Sets line wrapping behavior for children (`flex-wrap`).
    ///
    /// Use [`FlexWrap::Wrap`] for standard multi-line chip/tag rows or
    /// [`FlexWrap::Balance`] for balanced line lengths.
    pub fn wrap(mut self, wrap: FlexWrap) -> Self {
        self.flex_wrap = wrap;
        self
    }

    /// Builds the stack as a View.
    pub fn build(self) -> View {
        let [top, right, bottom, left] = self.padding;
        let style = crate::theme::apply_scoped_theme_defaults(
            Style::new()
                .flex_direction(FlexDirection::Row)
                .flex_wrap(self.flex_wrap)
                .gap(self.gap.unwrap_or(Space::Md))
                .padding_edges(top, right, bottom, left)
                .align(self.align)
                .justify(self.justify),
        );

        View::new().style(style).children(self.children)
    }
}

impl From<HStack> for View {
    fn from(stack: HStack) -> Self {
        stack.build()
    }
}

/// A layered stack layout builder (z-axis stacking).
///
/// Creates an overlay layout where children are stacked on top of each other.
/// Uses absolute positioning for overlays.
pub struct ZStack {
    children: Vec<View>,
    align: AlignItems,
    justify: JustifyContent,
}

impl ZStack {
    /// Creates a new z-stack with the given children.
    ///
    /// Children are rendered in order, with later children on top.
    pub fn new(children: impl IntoIterator<Item = View>) -> Self {
        Self {
            children: children.into_iter().collect(),
            align: AlignItems::Center,
            justify: JustifyContent::Center,
        }
    }

    /// Sets alignment for children within the stack.
    pub fn align(mut self, align: AlignItems) -> Self {
        self.align = align;
        self
    }

    /// Sets justification for children within the stack.
    pub fn justify(mut self, justify: JustifyContent) -> Self {
        self.justify = justify;
        self
    }

    /// Builds the stack as a View.
    ///
    /// The first child defines the size, subsequent children are overlaid.
    /// Later children receive ascending `z_index` steps (unless they already
    /// carry an explicit non-zero `z_index`) so their quads occlude earlier
    /// children's text and internal widget chrome in the z-banded compositor.
    pub fn build(self) -> View {
        // For z-stack, we use a relative container with absolute children.
        // Step 16.0 clears internal widget z-offsets (e.g. scrollbars at z=10,
        // table headers at z=5, gel shines at z=2).
        const LAYER_Z_STEP: f32 = 16.0;
        let style = crate::theme::apply_scoped_theme_defaults(
            Style::new().align(self.align).justify(self.justify),
        );

        let children: Vec<View> = self
            .children
            .into_iter()
            .enumerate()
            .map(|(i, child)| {
                if i == 0 {
                    // First child defines size (relative positioning)
                    child
                } else {
                    let layer_z = (i as f32) * LAYER_Z_STEP;
                    if crate::component::is_registered(&child) {
                        // Keep absolute overlay positioning and z-index on a
                        // non-component layer wrapper so `patch_subtree` on a
                        // bare `component(...)` child cannot drop it back into
                        // normal flow.
                        let z = if child.get_style().z_index == 0.0 {
                            layer_z
                        } else {
                            child.get_style().z_index
                        };
                        View::new()
                            .style(
                                Style::new()
                                    .absolute()
                                    .inset(0.0, 0.0, 0.0, 0.0)
                                    .align(self.align)
                                    .justify(self.justify)
                                    .z_index(z)
                                    .pointer_events(false),
                            )
                            .child(child)
                    } else {
                        child.with_style(|s| {
                            let s = s.absolute().inset(0.0, 0.0, 0.0, 0.0);
                            if s.z_index == 0.0 {
                                s.z_index(layer_z)
                            } else {
                                s
                            }
                        })
                    }
                }
            })
            .collect();

        View::new().style(style).children(children)
    }
}

impl From<ZStack> for View {
    fn from(stack: ZStack) -> Self {
        stack.build()
    }
}

// =============================================================================
// Responsive Grid
// =============================================================================

/// A card grid that fits as many equal-width columns as its container allows.
///
/// Sugar over [`Style::grid_columns`] with a CSS
/// `repeat(auto-fill, minmax(min, 1fr))` template: the engine computes the
/// column count from the container's laid-out width, so the grid adapts
/// wherever it sits — beside a sidebar, inside a split pane, or spanning the
/// window — with no viewport queries. Items flow row by row; a partial last
/// row keeps the same column widths as the rows above.
///
/// Chain methods to configure, then use as a `View` via `build()` or
/// `Into<View>`.
pub struct ResponsiveGrid {
    items: Vec<View>,
    min_column_width: f32,
    /// `None` means the theme's [`Space::Md`]; see [`VStack::gap`].
    gap: Option<Space>,
    /// No theme default; see [`VStack::padding`].
    padding: [Space; 4],
}

impl ResponsiveGrid {
    /// Creates a new responsive grid with the given items.
    pub fn new(items: impl IntoIterator<Item = View>) -> Self {
        Self {
            items: items.into_iter().collect(),
            min_column_width: 280.0,
            gap: None,
            padding: [Space::None; 4],
        }
    }

    /// Sets the minimum column width in pixels. Default: 280.
    ///
    /// The grid fits as many columns of at least this width as possible,
    /// then stretches them equally to fill the remaining space.
    pub fn min_column_width(mut self, width: f32) -> Self {
        self.min_column_width = width;
        self
    }

    /// Sets the gap between columns and rows, as a [`Space`] step. Left
    /// unset, the gap is the theme's [`Space::Md`].
    pub fn gap(mut self, gap: Space) -> Self {
        self.gap = Some(gap);
        self
    }

    /// Sets uniform padding on all sides, as a [`Space`] step.
    pub fn padding(mut self, padding: Space) -> Self {
        self.padding = [padding; 4];
        self
    }

    /// Sets padding per edge, in the CSS order: top, right, bottom, left.
    ///
    /// The shape chrome wants — a row that breathes more at the sides than at
    /// the ends — without dropping to raw pixels to express it.
    pub fn padding_edges(mut self, top: Space, right: Space, bottom: Space, left: Space) -> Self {
        self.padding = [top, right, bottom, left];
        self
    }

    /// Builds the grid as a View.
    pub fn build(self) -> View {
        let [top, right, bottom, left] = self.padding;
        let style = Style::new()
            .grid_columns([GridTrack::repeat(
                RepeatCount::AutoFill,
                vec![GridTrack::minmax(
                    TrackBound::Px(self.min_column_width),
                    TrackBound::Fr(1.0),
                )],
            )])
            .gap(self.gap.unwrap_or(Space::Md))
            .padding_edges(top, right, bottom, left);

        View::new().style(style).children(self.items)
    }
}

impl From<ResponsiveGrid> for View {
    fn from(grid: ResponsiveGrid) -> Self {
        grid.build()
    }
}

// =============================================================================
// Spacer
// =============================================================================

/// A flexible spacer that fills available space.
///
/// In a stack layout, spacer will grow to fill remaining space,
/// pushing other elements apart.
#[derive(Default)]
pub struct Spacer {
    min_size: Option<f32>,
}

impl Spacer {
    /// Creates a new flexible spacer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets a minimum size for the spacer.
    pub fn min(mut self, size: f32) -> Self {
        self.min_size = Some(size);
        self
    }

    /// Builds the spacer as a View.
    pub fn build(self) -> View {
        let mut style = Style::new().flex_grow(1.0);

        if let Some(min) = self.min_size {
            style = style.min_width(min).min_height(min);
        }

        View::new().style(style)
    }
}

impl From<Spacer> for View {
    fn from(spacer: Spacer) -> Self {
        spacer.build()
    }
}

// =============================================================================
// Divider
// =============================================================================

/// A visual divider line, in the theme's divider colour unless given one.
pub struct Divider {
    thickness: f32,
    /// `None` takes the theme's divider colour when built.
    color: Option<lumina::Color>,
    vertical: bool,
    inset: f32,
}

impl Default for Divider {
    fn default() -> Self {
        Self {
            thickness: 1.0,
            color: None,
            vertical: false,
            inset: 0.0,
        }
    }
}

impl Divider {
    /// Creates a new horizontal divider.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a vertical divider.
    pub fn vertical() -> Self {
        Self {
            vertical: true,
            ..Self::default()
        }
    }

    /// Sets the divider thickness.
    pub fn thickness(mut self, thickness: f32) -> Self {
        self.thickness = thickness;
        self
    }

    /// Sets the divider color, in place of the theme's.
    pub fn color(mut self, color: lumina::Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Insets both ends of the divider along its length (in logical pixels).
    ///
    /// For a horizontal divider this insets the left and right ends; for a
    /// vertical divider ([`Divider::vertical`]) this insets the top and bottom
    /// ends so the line stops cleanly short of rounded corners or container
    /// edges. When greater than `0.0`, the divider also uses pill-rounded end
    /// caps (`Radius::Full`).
    ///
    /// Negative or non-finite values clamp to `0.0` (the default full-span
    /// divider).
    pub fn inset(mut self, inset: f32) -> Self {
        self.inset = if inset.is_finite() {
            inset.max(0.0)
        } else {
            0.0
        };
        self
    }

    /// Builds the divider as a View.
    pub fn build(self) -> View {
        let color = self
            .color
            .unwrap_or_else(|| ThemeContext::current_theme().colors().divider);
        let style = if self.vertical {
            let mut s = Style::new()
                .width(self.thickness)
                .flex_shrink(0.0)
                .background(color);
            if self.inset > 0.0 {
                s = s
                    .align_self(AlignItems::Stretch)
                    .min_height(0.0)
                    .margin_vh(self.inset, 0.0)
                    .corner_radius(lumina::Radius::Full);
            } else {
                s = s.height_percent(100.0);
            }
            s
        } else {
            let mut s = Style::new()
                .height(self.thickness)
                .flex_shrink(0.0)
                .background(color);
            if self.inset > 0.0 {
                s = s
                    .align_self(AlignItems::Stretch)
                    .min_width(0.0)
                    .margin_vh(0.0, self.inset)
                    .corner_radius(lumina::Radius::Full);
            } else {
                s = s.width_percent(100.0);
            }
            s
        };

        View::new().style(style)
    }
}

impl From<Divider> for View {
    fn from(divider: Divider) -> Self {
        divider.build()
    }
}

// =============================================================================
// Label (Text View)
// =============================================================================

/// Snapshot of theme tokens captured by [`Label::theme`].
#[derive(Debug, Clone)]
struct LabelThemeData {
    colors: ThemeColors,
    label_primary: Option<Color>,
    label_secondary: Option<Color>,
    selection_color: Color,
    focus_ring: FocusRingTheme,
    focus_ring_color: Color,
    tokens: DesignTokens,
    font_family: String,
    monospace_font_family: String,
    font_features: Option<lumina::FontFeatures>,
}

impl LabelThemeData {
    fn from_theme(theme: &dyn Theme) -> Self {
        let lbl = theme.label();
        let colors = theme.colors();
        Self {
            colors: colors.clone(),
            label_primary: lbl.color,
            label_secondary: lbl.secondary_color,
            selection_color: theme
                .text_input()
                .selection_color
                .unwrap_or(colors.selection),
            focus_ring: theme.focus_ring().clone(),
            focus_ring_color: colors.focus_ring,
            tokens: theme.tokens(),
            font_family: theme.font_family().to_string(),
            monospace_font_family: theme.monospace_font_family().to_string(),
            font_features: theme.font_features(),
        }
    }

    fn resolve_role(&self, role: LayoutTextColorRole) -> Color {
        match role {
            LayoutTextColorRole::Primary => self.label_primary.unwrap_or(self.colors.text),
            LayoutTextColorRole::Secondary => {
                self.label_secondary.unwrap_or(self.colors.text_secondary)
            }
            other => self.colors.resolve_text_role(other),
        }
    }
}

/// A text label builder.
///
/// Creates a View with text content. Lumina handles text measurement
/// and positioning during layout.
///
/// A label without [`color`](Label::color) takes the text colour of what it
/// sits in: the theme's text on the page, white on a selected list row, the
/// colour a button gives its content. Every root lumina-ui renders supplies
/// the theme's text colour, so a label is never left without one.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::layout::label;
/// use lumina::TextOverflow;
///
/// // Simple label
/// let title = label("Hello World").build();
///
/// // Truncated label with ellipsis
/// let truncated = label("This is a very long text that might overflow")
///     .truncate()
///     .build();
///
/// // Label with custom overflow behavior
/// let middle = label("path/to/some/very/long/filename.txt")
///     .overflow(TextOverflow::MiddleEllipsis)
///     .build();
///
/// // Wrapped label with max lines
/// let wrapped = label("Multi-line text that wraps")
///     .max_lines(3)
///     .build();
/// ```
pub struct Label {
    text: String,
    /// The tier the engine resolves against the tree's design tokens at
    /// layout; the metric fields below override it.
    tier: TextTier,
    font_size: Option<f32>,
    color: Option<Color>,
    color_role: Option<LayoutTextColorRole>,
    theme: Option<LabelThemeData>,
    line_height: Option<f32>,
    letter_spacing: Option<f32>,
    centered: bool,
    overflow: TextOverflow,
    font_family: Option<String>,
    use_monospace: bool,
    font_features: Option<lumina::FontFeatures>,
    font_variations: Option<lumina::FontVariations>,
    weight: Option<FontWeight>,
    scalable: bool,
    selectable: bool,
    key: Option<String>,
}

impl Label {
    /// Creates a new label with the given text.
    ///
    /// Without a tier or explicit size the label is body text: size, weight,
    /// leading, and tracking come from the theme's [`TextTier::Body`].
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            tier: TextTier::Body,
            font_size: None,
            color: None,
            color_role: None,
            theme: None,
            line_height: None,
            letter_spacing: None,
            centered: false,
            overflow: TextOverflow::Wrap { max_lines: None },
            font_family: None,
            use_monospace: false,
            font_features: None,
            font_variations: None,
            weight: None,
            scalable: false,
            selectable: false,
            key: None,
        }
    }

    /// Sets the font size.
    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = Some(size);
        self
    }

    /// Sets an explicit text color, overriding any [`color_role`](Self::color_role).
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Sets a semantic text color role resolved against the label's theme
    /// (or the ambient theme if [`theme`](Self::theme) is not set).
    ///
    /// An explicit [`color`](Self::color) call still takes precedence.
    pub fn color_role(mut self, role: LayoutTextColorRole) -> Self {
        self.color_role = Some(role);
        self
    }

    /// Uses the theme's secondary text color ([`TextColorRole::Secondary`]).
    pub fn secondary(self) -> Self {
        self.color_role(LayoutTextColorRole::Secondary)
    }

    /// Uses the theme's tertiary text color ([`TextColorRole::Tertiary`]).
    pub fn tertiary(self) -> Self {
        self.color_role(LayoutTextColorRole::Tertiary)
    }

    /// Resolves this label's typography tier, color role, and font family
    /// against `theme` instead of the ambient [`ThemeContext`].
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.theme = Some(LabelThemeData::from_theme(theme));
        self
    }

    /// Sets the line height in logical pixels.
    pub fn line_height(mut self, height: f32) -> Self {
        self.line_height = Some(height);
        self
    }

    /// Sets the letter spacing in logical pixels (negative tightens).
    pub fn letter_spacing(mut self, spacing: f32) -> Self {
        self.letter_spacing = Some(spacing);
        self
    }

    /// Uses the theme's [`monospace_font_family`](Theme::monospace_font_family)
    /// (for code, identifiers, shortcuts, or fixed-width data).
    pub fn monospace(mut self) -> Self {
        self.use_monospace = true;
        self.font_family = None;
        self
    }

    /// Sets OpenType font features on this label (merged tag-by-tag on top of
    /// theme and font-family defaults, and composable with
    /// [`tabular_nums`](Self::tabular_nums)).
    pub fn font_features(mut self, features: lumina::FontFeatures) -> Self {
        self.font_features = Some(match self.font_features {
            Some(existing) => existing.merged_with(&features),
            None => features,
        });
        self
    }

    /// Enables tabular (fixed-width) numerals (`tnum`) so updating counters,
    /// prices, timestamps, and numeric columns stay aligned without jitter.
    pub fn tabular_nums(self) -> Self {
        self.font_features(lumina::FontFeatures::new().tabular_figures())
    }

    /// Sets OpenType variable font axis settings on this label (merged
    /// tag-by-tag across chained calls).
    pub fn font_variations(mut self, variations: lumina::FontVariations) -> Self {
        self.font_variations = Some(match self.font_variations {
            Some(existing) => existing.merged_with(&variations),
            None => variations,
        });
        self
    }

    /// Styles the label as a tier of the theme's type ramp: size, weight,
    /// leading, and tracking together.
    ///
    /// Later `.font_size()`, `.weight()`, `.line_height()`, and
    /// `.letter_spacing()` calls still win; a changed size keeps the tier's
    /// leading ratio.
    pub fn tier(mut self, tier: TextTier) -> Self {
        self.tier = tier;
        self.font_size = None;
        self.weight = None;
        self.line_height = None;
        self.letter_spacing = None;
        self
    }

    /// Centers the text horizontally and vertically.
    pub fn centered(mut self) -> Self {
        self.centered = true;
        self
    }

    /// Sets the text overflow behavior.
    ///
    /// Controls what happens when text exceeds the available space.
    pub fn overflow(mut self, overflow: TextOverflow) -> Self {
        self.overflow = overflow;
        self
    }

    /// Keeps the label on one line, truncated with an ellipsis ("…") where
    /// it overflows: the mode for chrome that lives in a constrained row — a
    /// tab, a table cell, a menu item.
    ///
    /// Shorthand for `.overflow(TextOverflow::Ellipsis)`.
    pub fn truncate(self) -> Self {
        self.overflow(TextOverflow::Ellipsis)
    }

    /// Truncates text with ellipsis in the middle.
    ///
    /// Useful for paths or filenames where the end is important.
    /// Shorthand for `.overflow(TextOverflow::MiddleEllipsis)`.
    pub fn truncate_middle(self) -> Self {
        self.overflow(TextOverflow::MiddleEllipsis)
    }

    /// Wraps onto as many lines as the width needs — the default, restated
    /// after a [`truncate`](Self::truncate).
    pub fn wrap(mut self) -> Self {
        self.overflow = TextOverflow::Wrap { max_lines: None };
        self
    }

    /// Wraps onto at most `lines` lines, truncating the last with an
    /// ellipsis.
    pub fn max_lines(mut self, lines: u32) -> Self {
        self.overflow = TextOverflow::Wrap {
            max_lines: Some(lines),
        };
        self
    }

    /// Sets the font family.
    pub fn font_family(mut self, family: impl Into<String>) -> Self {
        self.font_family = Some(family.into());
        self.use_monospace = false;
        self
    }

    /// Sets the font weight.
    pub fn weight(mut self, weight: FontWeight) -> Self {
        self.weight = Some(weight);
        self
    }

    /// Renders this label with resolution-independent SDF text.
    ///
    /// Glyphs come from lumina's MTSDF atlas and stay sharp at any size —
    /// each glyph is cached once regardless of how many sizes it appears at,
    /// so this is the right choice for labels whose font size animates
    /// (pulsing headlines, zoomable UI). Leave it off for static body text;
    /// the raster atlas is more memory-efficient at fixed sizes.
    ///
    /// Requires lumina's `text-sdf` feature (forward it via lumina-ui's
    /// `text-sdf` feature). Without it the label compiles unchanged and
    /// falls back to raster rendering. Vibrant or shadow/outline styled text
    /// also renders raster — see [`View::text_scalable`] for the full rules.
    pub fn scalable(mut self) -> Self {
        self.scalable = true;
        self
    }

    /// Page title: the [`TextTier::Title`] tier.
    pub fn title(self) -> Self {
        self.tier(TextTier::Title)
    }

    /// Section heading: the [`TextTier::Heading`] tier.
    pub fn heading(self) -> Self {
        self.tier(TextTier::Heading)
    }

    /// Emphasized body: the [`TextTier::Subheading`] tier.
    pub fn subheading(self) -> Self {
        self.tier(TextTier::Subheading)
    }

    /// Reading text: the [`TextTier::Body`] tier.
    pub fn body(self) -> Self {
        self.tier(TextTier::Body)
    }

    /// Secondary description: the [`TextTier::Caption`] tier in the theme's
    /// secondary text color.
    pub fn caption(self) -> Self {
        self.tier(TextTier::Caption).secondary()
    }

    /// Makes this label's text selectable and copyable without requiring
    /// callers to allocate or manage a state object.
    ///
    /// When enabled, hovering displays an I-beam cursor (`CursorStyle::Text`),
    /// click-drag selects characters, double-click selects words, triple-click
    /// selects lines/paragraphs, `Shift+Click` and `Shift+Arrow`/`Home`/`End`
    /// extend the selection, `Cmd/Ctrl+A` selects all, `Cmd/Ctrl+C` copies the
    /// selected substring to the clipboard, `Escape` clears the selection, and
    /// clicking elsewhere clears selection on blur. The view remains
    /// read-only (`Role::StaticText`) and never opens a soft keyboard.
    pub fn selectable(mut self, selectable: bool) -> Self {
        self.selectable = selectable;
        self
    }

    /// Assigns an explicit stable key to this label (used for selection
    /// persistence across sibling reorders and for test queries).
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Binds an explicit [`SelectableTextState`] handle for programmatic
    /// selection reads/updates and implicitly enables [`selectable(true)`](Self::selectable).
    ///
    /// Returns a [`SelectableText<Label>`] wrapper so [`Label`] itself remains
    /// `Send + Sync + UnwindSafe + RefUnwindSafe`.
    pub fn selection_state(self, state: &SelectableTextState) -> SelectableText<Self> {
        SelectableText::with_state(self, state.clone())
    }

    /// Registers a callback invoked whenever the selected text changes
    /// (`Some(slice)` when non-empty, `None` when cleared) and implicitly
    /// enables [`selectable(true)`](Self::selectable).
    ///
    /// Returns a [`SelectableText<Label>`] wrapper so [`Label`] itself remains
    /// `Send + Sync + UnwindSafe + RefUnwindSafe`.
    pub fn on_selection_change(self, f: impl Fn(Option<&str>) + 'static) -> SelectableText<Self> {
        SelectableText::with_callback(self, Rc::new(f))
    }

    /// Builds the label as a View.
    pub fn build(self) -> View {
        self.build_with_selection(None, None)
    }

    pub(crate) fn build_with_selection(
        self,
        selection_state: Option<SelectableTextState>,
        on_selection_change: Option<Rc<dyn Fn(Option<&str>)>>,
    ) -> View {
        let scoped_family =
            if self.font_family.is_none() && !self.use_monospace && self.theme.is_none() {
                crate::theme::scoped_font_family_override()
            } else {
                None
            };
        let scoped_features = if self.theme.is_none() {
            crate::theme::scoped_font_features_override()
        } else {
            None
        };
        let resolved_monospace = if self.use_monospace {
            Some(match &self.theme {
                Some(td) => td.monospace_font_family.clone(),
                None => ThemeContext::current_theme()
                    .monospace_font_family()
                    .to_string(),
            })
        } else {
            None
        };

        let resolved_color = if let Some(color) = self.color {
            Some(color)
        } else if let Some(role) = self.color_role {
            match (role, crate::theme::current_selection_inks()) {
                (LayoutTextColorRole::Primary, Some(inks)) => Some(inks.primary),
                (LayoutTextColorRole::Secondary, Some(inks)) => Some(inks.secondary),
                _ => Some(match &self.theme {
                    Some(td) => td.resolve_role(role),
                    None => {
                        let theme = ThemeContext::current_theme();
                        match role {
                            LayoutTextColorRole::Primary => {
                                theme.label().color.unwrap_or(theme.colors().text)
                            }
                            LayoutTextColorRole::Secondary => theme
                                .label()
                                .secondary_color
                                .unwrap_or(theme.colors().text_secondary),
                            other => theme.colors().resolve_text_role(other),
                        }
                    }
                }),
            }
        } else {
            self.theme
                .as_ref()
                .map(|td| td.resolve_role(LayoutTextColorRole::Primary))
                .or_else(|| {
                    crate::theme::current_selection_inks()
                        .map(|inks| inks.primary)
                        .or_else(crate::theme::scoped_text_color_override)
                })
        };

        let tier = self.tier;
        let font_size = self.font_size;
        let line_height = self.line_height;
        let letter_spacing = self.letter_spacing;
        let centered = self.centered;
        let overflow = self.overflow;
        let font_family = self.font_family.or(resolved_monospace);
        let font_features = self.font_features;
        let font_variations = self.font_variations;
        let weight = self.weight;
        let scalable = self.scalable;
        let theme = self.theme;
        let plain_text: Rc<str> = Rc::from(self.text);

        let build_base = {
            let plain_text = Rc::clone(&plain_text);
            let theme = theme.clone();
            move |explicit_a11y: bool| {
                let mut view = View::new()
                    .text(plain_text.as_ref())
                    .text_overflow(overflow);

                if let Some(ref td) = theme {
                    let metrics = td.tokens.text(tier);
                    view = view.typography(metrics);
                    // Size before leading: if the caller overrode size without setting
                    // an explicit leading, keep the theme tier's leading ratio.
                    if let Some(size) = font_size {
                        view = view.font_size(size);
                        if line_height.is_none() {
                            let ratio = td.tokens.type_scale.ramp[tier].line_height;
                            view = view.line_height(size * ratio);
                        }
                    }
                    if let Some(lh) = line_height {
                        view = view.line_height(lh);
                    }
                    if let Some(w) = weight {
                        view = view.text_weight(w);
                    }
                    if let Some(spacing) = letter_spacing {
                        view = view.letter_spacing(spacing);
                    }
                } else {
                    view = view.text_tier(tier);
                    // Size before leading: the engine's `font_size` drops a leading set
                    // before it, and an explicit label leading wins in either order.
                    if let Some(size) = font_size {
                        view = view.font_size(size);
                    }
                    if let Some(lh) = line_height {
                        view = view.line_height(lh);
                    }
                    if let Some(w) = weight {
                        view = view.text_weight(w);
                    }
                    if let Some(spacing) = letter_spacing {
                        view = view.letter_spacing(spacing);
                    }
                }

                if let Some(ref family) = font_family {
                    view = view.font_family(family);
                } else if let Some(ref td) = theme {
                    view = view.font_family(&td.font_family);
                } else if let Some(ref family) = scoped_family {
                    let fam = family.clone();
                    view = view.with_style(|mut s| {
                        if s.font_family.is_none() {
                            s.font_family = Some(fam);
                        }
                        s
                    });
                }

                if let Some(ref td) = theme {
                    let theme_feats = td.font_features.clone().unwrap_or_default();
                    view = view.with_style(|s| s.font_features(theme_feats));
                } else if let Some(ref features) = scoped_features {
                    let feats = features.clone();
                    view = view.with_style(|mut s| {
                        if s.inherited_font_features().is_none() {
                            s = s.font_features(feats);
                        }
                        s
                    });
                }

                if let Some(ref features) = font_features {
                    view = view.font_features(features.clone());
                }

                if let Some(ref variations) = font_variations {
                    view = view.font_variations(variations.clone());
                }

                if let Some(color) = resolved_color {
                    view = view.text_color(color);
                }

                if centered {
                    view = view.text_centered();
                }

                if scalable {
                    view = view.text_scalable();
                }

                if explicit_a11y {
                    view = view.role(Role::StaticText).label(plain_text.as_ref());
                }

                view
            }
        };

        if !self.selectable || plain_text.is_empty() {
            let mut view = build_base(false);
            if let Some(key) = self.key {
                view = view.key(key);
            }
            return view;
        }

        let key = self
            .key
            .unwrap_or_else(|| crate::widgets::uncontrolled_slot_key("selectable-text", None));
        let selection_color = theme.as_ref().map(|td| td.selection_color);
        let focus_ring = theme
            .as_ref()
            .map(|td| (td.focus_ring.clone(), td.focus_ring_color));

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
            move || build_base(true),
        )
    }
}

impl StyledText for Label {
    /// Applies a resolved style: size, weight, absolute leading, tracking.
    ///
    /// Prefer [`Label::tier`] when the ambient theme is the right one; this
    /// is for a style resolved against an explicit theme.
    fn typography(mut self, style: TextMetrics) -> Self {
        self.font_size = Some(style.size);
        self.weight = Some(style.weight);
        self.line_height = Some(style.line_height);
        self.letter_spacing = Some(style.letter_spacing);
        self
    }

    fn text_tier(self, tier: TextTier) -> Self {
        self.tier(tier)
    }
}

impl From<Label> for View {
    fn from(label: Label) -> Self {
        label.build()
    }
}

// =============================================================================
// Public Functions
// =============================================================================

/// Creates a text label.
///
/// # Example
///
/// ```ignore
/// let title = label("Hello World").title().build();
/// ```
pub fn label(text: impl Into<String>) -> Label {
    Label::new(text)
}

/// Creates a section heading label.
///
/// Equivalent to `label(title).heading()`.
pub fn section(title: impl Into<String>) -> Label {
    label(title).heading()
}

/// Creates a form field with a caption label above the content.
///
/// # Example
///
/// ```ignore
/// field("Temperature:", slider(&temp, 0.0..=100.0))
/// ```
pub fn field(label_text: impl Into<String>, content: impl Into<View>) -> View {
    let (caption, content) = captioned(label_text, content.into());
    vstack([caption, content]).gap(Space::Sm).build()
}

/// A caption and the control it names, related so that assistive technology
/// announces the control by the caption's text.
///
/// The caption is given a key because the relation points at one, and a
/// generated one because two fields may read the same — a key shared between
/// them would be two nodes with one id, which is an update AccessKit rejects.
pub(crate) fn captioned(text: impl Into<String>, content: View) -> (View, View) {
    let text = text.into();
    let key = crate::widgets::claim_scoped_key(&format!("__field_caption_{text}"), None);
    let caption = label(text).caption().build().key(key.clone());
    (caption, content.a11y_labelled_by(key))
}

/// Creates a vertical stack layout.
///
/// # Example
///
/// ```ignore
/// let ui = vstack([
///     label("Title"),
///     button("Click me").build(),
/// ]).padding(Space::Lg);
/// ```
pub fn vstack(children: impl IntoIterator<Item = View>) -> VStack {
    VStack::new(children)
}

/// Creates a horizontal stack layout.
///
/// # Example
///
/// ```ignore
/// let ui = hstack([
///     button("Cancel").build(),
///     spacer(),
///     button("Save").build(),
/// ]);
/// ```
pub fn hstack(children: impl IntoIterator<Item = View>) -> HStack {
    HStack::new(children)
}

/// Creates a multi-column horizontal layout with [`AlignItems::Stretch`] and
/// [`Space::None`] gap.
///
/// Unlike [`hstack`] (which centers children vertically and separates them with
/// [`Space::Md`] for inline rows), `columns` stretches each column to match the
/// container height and packs panes flush so sidebars, vertical dividers, and
/// scrollable panes meet without seams. Pass `.gap(...)` to add gutter space.
///
/// # Example
///
/// ```ignore
/// let body = columns([
///     sidebar,
///     Divider::vertical().build(),
///     content,
/// ]);
/// ```
pub fn columns(children: impl IntoIterator<Item = View>) -> HStack {
    HStack::new(children)
        .align(AlignItems::Stretch)
        .gap(Space::None)
}

/// Creates a z-axis stack layout (overlays).
///
/// # Example
///
/// ```ignore
/// let ui = zstack([
///     image("background.png"),
///     vstack([label("Overlay text")]).center(),
/// ]);
/// ```
pub fn zstack(children: impl IntoIterator<Item = View>) -> ZStack {
    ZStack::new(children)
}

/// Creates a responsive card grid.
///
/// Columns are computed by the layout engine from the container's own
/// width — as many columns of at least `min_column_width` as fit, stretched
/// equally. No viewport queries, no manual column math.
///
/// # Example
///
/// ```ignore
/// let ui = responsive_grid(cards)
///     .min_column_width(280.0)
///     .gap(Space::Lg)
///     .build();
/// ```
pub fn responsive_grid(items: impl IntoIterator<Item = View>) -> ResponsiveGrid {
    ResponsiveGrid::new(items)
}

/// Creates a flexible spacer.
///
/// # Example
///
/// ```ignore
/// let ui = hstack([
///     button("Left").build(),
///     spacer(),  // Pushes buttons apart
///     button("Right").build(),
/// ]);
/// ```
pub fn spacer() -> Spacer {
    Spacer::new()
}

/// Creates a horizontal divider.
///
/// # Example
///
/// ```ignore
/// let ui = vstack([
///     label("Section 1"),
///     divider(),
///     label("Section 2"),
/// ]);
/// ```
pub fn divider() -> Divider {
    Divider::new()
}

// =============================================================================
// Viewport
// =============================================================================

/// The current viewport dimensions in logical pixels.
///
/// Read reactively via [`viewport()`](crate::viewport) — the app runner
/// keeps the ambient signal in sync with the window's content size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// Width in logical pixels.
    pub width: f32,
    /// Height in logical pixels.
    pub height: f32,
}

impl Viewport {
    /// The value [`viewport()`](crate::viewport) holds before the app runner
    /// publishes the real window size — and permanently, in visual tests and
    /// headless rendering. 800×600 matches the `AppBuilder` default size.
    pub const FALLBACK: Viewport = Viewport {
        width: 800.0,
        height: 600.0,
    };

    /// Width divided by height.
    pub fn aspect_ratio(&self) -> f32 {
        self.width / self.height
    }

    /// Whether the viewport is wider than it is tall.
    pub fn is_landscape(&self) -> bool {
        self.width > self.height
    }

    /// Whether the viewport is taller than it is wide.
    pub fn is_portrait(&self) -> bool {
        self.height > self.width
    }
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{DefaultTheme, FrostedTheme, ObsidianTheme};

    #[test]
    fn vstack_creates_view() {
        let view = vstack([View::new(), View::new()]).gap(Space::Md).build();
        let _ = view.id();
    }

    #[test]
    fn hstack_creates_view() {
        let view = hstack([View::new(), View::new()]).gap(Space::Md).build();
        let _ = view.id();
    }

    #[test]
    fn columns_stretches_children_to_container_height() {
        use lumina::ViewTree;

        let left = View::new().key("left").style(Style::new().width(120.0));
        let sep = Divider::vertical().build().key("sep");
        let right = View::new().key("right").style(Style::new().flex_grow(1.0));
        let row = columns([left, sep, right])
            .build()
            .with_style(|s| s.width(400.0).height(300.0));

        let mut tree = ViewTree::new(row).expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");

        let (_, left_b) = tree.view_by_key("left").expect("left");
        let (_, sep_b) = tree.view_by_key("sep").expect("sep");
        let (_, right_b) = tree.view_by_key("right").expect("right");
        assert_eq!(left_b.y, 0.0);
        assert_eq!(right_b.y, 0.0);
        assert_eq!(left_b.height, 300.0);
        assert_eq!(sep_b.x, left_b.right());
        assert_eq!(sep_b.width, 1.0);
        assert_eq!(sep_b.height, 300.0);
        assert_eq!(right_b.x, sep_b.right());
        assert_eq!(right_b.height, 300.0);
    }

    #[test]
    fn horizontal_divider_does_not_collapse_beside_growing_sibling() {
        use lumina::ViewTree;

        let sep = divider().build().key("sep");
        let body = View::new()
            .key("body")
            .style(Style::new().flex_grow(1.0).height(500.0));
        let col = vstack([sep, body])
            .gap(Space::None)
            .build()
            .with_style(|s| s.width(300.0).height(200.0));

        let mut tree = ViewTree::new(col).expect("tree");
        tree.compute_layout(300.0, 200.0).expect("layout");
        let (_, sep_b) = tree.view_by_key("sep").expect("sep");
        assert!(
            sep_b.height >= 1.0,
            "1px divider must not collapse: got {}",
            sep_b.height
        );
    }

    #[test]
    fn divider_inset_shortens_horizontal_and_vertical_bars() {
        use lumina::{Radius, ViewTree};

        // Horizontal divider in a vstack insets left & right edges.
        let h_sep = divider().thickness(2.0).inset(16.0).build().key("h_sep");
        let col = vstack([h_sep])
            .gap(Space::None)
            .build()
            .with_style(|s| s.width(300.0).height(100.0));
        let mut tree = ViewTree::new(col).expect("tree");
        tree.compute_layout(300.0, 100.0).expect("layout");
        let (h_id, h_b) = tree.view_by_key("h_sep").expect("h_sep");
        assert!((h_b.x - 16.0).abs() < 0.5, "horizontal inset x: {h_b:?}");
        assert!(
            (h_b.width - 268.0).abs() < 0.5,
            "horizontal inset width: {h_b:?}"
        );
        assert!((h_b.height - 2.0).abs() < 0.5);
        assert_eq!(
            tree.get_style(h_id).expect("style").corner_radius_steps(),
            [Radius::Full; 4]
        );

        // Vertical divider in columns insets top & bottom edges.
        let left = View::new().style(Style::new().width(100.0));
        let v_sep = Divider::vertical()
            .thickness(2.0)
            .inset(12.0)
            .build()
            .key("v_sep");
        let right = View::new().style(Style::new().flex_grow(1.0));
        let row = columns([left, v_sep, right])
            .build()
            .with_style(|s| s.width(400.0).height(200.0));
        let mut tree = ViewTree::new(row).expect("tree");
        tree.compute_layout(400.0, 200.0).expect("layout");
        let (v_id, v_b) = tree.view_by_key("v_sep").expect("v_sep");
        assert!((v_b.y - 12.0).abs() < 0.5, "vertical inset y: {v_b:?}");
        assert!(
            (v_b.height - 176.0).abs() < 0.5,
            "vertical inset height: {v_b:?}"
        );
        assert!((v_b.width - 2.0).abs() < 0.5);
        assert_eq!(
            tree.get_style(v_id).expect("style").corner_radius_steps(),
            [Radius::Full; 4]
        );

        // Negative / non-finite insets clamp to full span; oversized insets clamp to 0.
        for bad in [-4.0_f32, f32::NAN, f32::INFINITY] {
            let sep = divider().inset(bad).build().key("sep");
            let col = vstack([sep])
                .gap(Space::None)
                .build()
                .with_style(|s| s.width(200.0).height(40.0));
            let mut t = ViewTree::new(col).expect("tree");
            t.compute_layout(200.0, 40.0).expect("layout");
            let (_, b) = t.view_by_key("sep").expect("sep");
            assert!(
                b.x.abs() < 0.5 && (b.width - 200.0).abs() < 0.5,
                "bad inset {bad:?} must clamp to full width: {b:?}"
            );
        }

        let oversized = divider().inset(150.0).build().key("sep");
        let narrow = vstack([oversized])
            .gap(Space::None)
            .build()
            .with_style(|s| s.width(100.0).height(40.0));
        let mut t = ViewTree::new(narrow).expect("tree");
        t.compute_layout(100.0, 40.0).expect("layout");
        let (_, b) = t.view_by_key("sep").expect("sep");
        assert!(b.width <= 0.5, "oversized inset collapses cleanly: {b:?}");
    }

    #[test]
    fn viewport_orientation() {
        let wide = Viewport {
            width: 1200.0,
            height: 800.0,
        };
        assert!(wide.is_landscape());
        assert!(!wide.is_portrait());
        assert_eq!(wide.aspect_ratio(), 1.5);

        let tall = Viewport {
            width: 400.0,
            height: 800.0,
        };
        assert!(tall.is_portrait());
        assert!(!tall.is_landscape());

        // A square viewport is neither.
        let square = Viewport {
            width: 500.0,
            height: 500.0,
        };
        assert!(!square.is_landscape());
        assert!(!square.is_portrait());
    }

    #[test]
    fn viewport_fallback_matches_app_builder_default() {
        assert_eq!(Viewport::FALLBACK.width, 800.0);
        assert_eq!(Viewport::FALLBACK.height, 600.0);
        assert!(Viewport::FALLBACK.is_landscape());
    }

    #[test]
    fn zstack_creates_view() {
        let view = zstack([View::new(), View::new()]).build();
        let _ = view.id();
    }

    #[test]
    fn zstack_lifts_later_children_above_earlier_ones() {
        let view = zstack([
            View::new().key("base"),
            View::new().key("mid"),
            View::new().key("top"),
            View::new().key("custom").style(Style::new().z_index(100.0)),
        ])
        .build();
        let tree = lumina::ViewTree::new(view).expect("tree");
        let z_of = |key: &str| {
            let id = tree.find_view_by_key(key).expect(key);
            tree.get_style(id).expect("style").z_index
        };
        let zs = [z_of("base"), z_of("mid"), z_of("top"), z_of("custom")];
        assert_eq!(zs[0], 0.0);
        assert!(
            zs[1] > 10.0,
            "second layer must clear built-in chrome: {zs:?}"
        );
        assert!(zs[2] > zs[1], "layers must ascend in order: {zs:?}");
        assert_eq!(zs[3], 100.0, "explicit caller z_index must be preserved");
    }

    #[test]
    fn zstack_component_overlay_keeps_absolute_positioning_and_z_index_after_patch_subtree() {
        let rev = lumina::Signal::new(0_u32);
        let rev_for_comp = rev.clone();
        let view = zstack([
            View::new()
                .key("z-base")
                .style(Style::new().width(200.0).height(100.0)),
            crate::component("z-comp-overlay", move || {
                let n = rev_for_comp.get();
                View::new()
                    .style(Style::new().width(80.0).height(40.0))
                    .text(format!("badge {n}"))
            }),
        ])
        .build();

        let mut tree = lumina::ViewTree::new(view).expect("tree");
        crate::component::sync_components(&tree);
        tree.compute_layout(300.0, 200.0).expect("initial layout");

        let (_, base_bounds) = tree.view_by_key("z-base").expect("base");
        let (_, overlay_before) = tree.view_by_key("z-comp-overlay").expect("overlay");
        assert!(
            overlay_before.x >= base_bounds.x
                && overlay_before.x + overlay_before.width <= base_bounds.x + base_bounds.width,
            "overlay component must sit on top of base, not beside it: base={base_bounds:?}, overlay={overlay_before:?}"
        );

        rev.set(1);
        let patched = crate::component::process_partial_updates(&mut tree, |k, e| {
            panic!("patch_subtree({k}) failed: {e}")
        });
        assert_eq!(patched, 1);
        tree.compute_layout(300.0, 200.0)
            .expect("post-patch layout");

        let (_, overlay_after) = tree
            .view_by_key("z-comp-overlay")
            .expect("overlay after patch");
        assert_eq!(
            overlay_after, overlay_before,
            "patch_subtree must not drop ZStack overlay component back into normal flow"
        );
    }

    #[test]
    fn spacer_creates_view() {
        let view = spacer().build();
        let _ = view.id();
    }

    #[test]
    fn spacer_with_min_size() {
        let view = spacer().min(20.0).build();
        let _ = view.id();
    }

    #[test]
    fn divider_creates_view() {
        let view = divider().thickness(2.0).build();
        let _ = view.id();
    }

    #[test]
    fn vertical_divider() {
        let view = Divider::vertical().build();
        let _ = view.id();
    }

    /// A divider is drawn in the theme's divider colour, on a dark page as
    /// on a light one, unless it is given its own.
    #[test]
    fn a_divider_takes_the_themes_colour_unless_given_one() {
        use crate::theme::{FrostedTheme, ObsidianTheme};
        let fill = |divider: Divider| {
            let view = divider.build();
            let id = view.id();
            let tree = lumina::ViewTree::new(view).expect("tree");
            tree.get_style(id).expect("styled").background
        };
        for ctx in [
            ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new()),
            ThemeContext::new(ObsidianTheme::new(), FrostedTheme::new()),
        ] {
            ThemeContext::set_current(ctx);
            let divider_color = ThemeContext::current_theme().colors().divider;
            assert_eq!(fill(divider()), divider_color);
        }
        let own = lumina::Color::rgb(0x12, 0x34, 0x56);
        assert_eq!(fill(divider().color(own)), own);
    }

    #[test]
    fn stacks_convert_to_view() {
        let _: View = vstack([]).into();
        let _: View = hstack([]).into();
        let _: View = zstack([]).into();
        let _: View = spacer().into();
        let _: View = divider().into();
    }

    #[test]
    fn nested_stacks() {
        let view = vstack([
            hstack([View::new(), spacer().into(), View::new()]).into(),
            divider().into(),
            hstack([View::new()]).into(),
        ])
        .gap(Space::Md)
        .padding(Space::Lg)
        .build();

        let _ = view.id();
    }

    /// Builds a grid of keyed, fixed-height cells and returns the laid-out
    /// tree, so tests can assert real column geometry via `view_by_key`.
    fn layout_grid(
        grid_width: f32,
        cell_count: usize,
        configure: impl FnOnce(ResponsiveGrid) -> ResponsiveGrid,
    ) -> lumina::ViewTree {
        let cells = (0..cell_count).map(|i| {
            View::new()
                .key(format!("cell-{i}"))
                .style(Style::new().height(80.0))
        });
        let root = configure(responsive_grid(cells))
            .build()
            .with_style(move |s| s.width(grid_width));

        let mut tree = lumina::ViewTree::new(root).expect("grid view builds a tree");
        tree.compute_layout(grid_width, 600.0)
            .expect("layout succeeds");
        tree
    }

    fn cell_bounds(tree: &lumina::ViewTree, index: usize) -> lumina::Rect {
        let (_, bounds) = tree
            .view_by_key(&format!("cell-{index}"))
            .expect("cell is registered by key");
        bounds
    }

    /// Layout rounds to whole pixels and distributes fractional remainders
    /// across tracks, so computed geometry can differ from the ideal by up
    /// to a pixel.
    #[track_caller]
    fn assert_close(actual: f32, expected: f32, what: &str) {
        assert!(
            (actual - expected).abs() <= 1.0,
            "{what}: expected {expected}, got {actual}"
        );
    }

    #[test]
    fn responsive_grid_children_are_flat() {
        let items = (0..5).map(|i| View::new().key(format!("item-{i}")));
        let view = responsive_grid(items).gap(Space::Lg).build();

        // No row wrappers, no phantom cells: the items are the direct
        // children of a single grid container.
        assert_eq!(view.child_views().len(), 5);
        for (i, child) in view.child_views().iter().enumerate() {
            assert_eq!(child.get_key(), Some(format!("item-{i}").as_str()));
        }
    }

    #[test]
    fn responsive_grid_fits_columns_to_container_width() {
        // 920px container, 16px padding, 16px gap, 280px min column:
        // 888px of content fits 3 columns (3*280 + 2*16 = 872), each
        // stretched to (888 - 2*16) / 3 = 285.33px.
        let tree = layout_grid(920.0, 5, |g| {
            g.min_column_width(280.0).gap(Space::Lg).padding(Space::Lg)
        });
        let column = (888.0 - 2.0 * 16.0) / 3.0;

        let first = cell_bounds(&tree, 0);
        assert_close(first.x, 16.0, "cell 0 x");
        assert_close(first.y, 16.0, "cell 0 y");
        assert_close(first.width, column, "cell 0 width");

        // Cells 1 and 2 share the first row at successive column offsets.
        for i in 1..3 {
            let bounds = cell_bounds(&tree, i);
            assert_close(bounds.x, 16.0 + i as f32 * (column + 16.0), "row 1 cell x");
            assert_close(bounds.y, 16.0, "row 1 cell y");
            assert_close(bounds.width, column, "row 1 cell width");
        }

        // Cell 3 wraps to the second row, first column, one row + gap down.
        let wrapped = cell_bounds(&tree, 3);
        assert_close(wrapped.x, 16.0, "cell 3 x");
        assert_close(wrapped.y, 16.0 + 80.0 + 16.0, "cell 3 y");

        // The partial last row keeps the same column width — no stretching.
        let last = cell_bounds(&tree, 4);
        assert_close(last.width, column, "partial-row cell width");
    }

    #[test]
    fn responsive_grid_collapses_to_one_column_when_narrow() {
        // 300px container can't fit two 280px columns, so everything stacks
        // full-width.
        let tree = layout_grid(300.0, 3, |g| g.min_column_width(280.0).gap(Space::Px(12.0)));

        for i in 0..3 {
            let bounds = cell_bounds(&tree, i);
            assert_close(bounds.x, 0.0, "cell x");
            assert_close(bounds.y, i as f32 * (80.0 + 12.0), "cell y");
            assert_close(bounds.width, 300.0, "cell width");
        }
    }

    #[test]
    fn responsive_grid_converts_to_view() {
        let _: View = responsive_grid([View::new()]).into();
    }

    #[test]
    fn label_creates_view() {
        let view = label("Hello").build();
        let _ = view.id();
    }

    #[test]
    fn label_with_styling() {
        let view = label("Styled")
            .font_size(24.0)
            .color(Color::srgb(1.0, 0.0, 0.0))
            .line_height(28.0)
            .centered()
            .build();
        let _ = view.id();
    }

    #[test]
    fn label_converts_to_view() {
        let _: View = label("Convert").into();
    }

    #[test]
    fn label_scalable_sets_text_flag() {
        let view = label("Sharp").scalable().build();
        assert!(view.text_content().expect("label has text").scalable);

        let view = label("Soft").build();
        assert!(!view.text_content().expect("label has text").scalable);
    }

    /// A container that colours its content (a selected row, a button)
    /// colours a plain label in it, whatever its tier; an explicit colour
    /// still wins.
    #[test]
    fn a_label_takes_the_text_colour_of_what_it_sits_in() {
        let row = Color::rgb(250, 250, 250);
        let red = Color::rgb(255, 0, 0);
        let labels = [
            (label("plain").build(), row),
            (label("title").title().build(), row),
            (label("heading").heading().build(), row),
            (label("subheading").subheading().build(), row),
            (label("body").body().build(), row),
            (label("red").color(red).build(), red),
        ];
        let expected: Vec<_> = labels.iter().map(|(v, c)| (v.id(), *c)).collect();
        let container = View::new()
            .style(Style::new().column().text_color(row))
            .children(labels.into_iter().map(|(v, _)| v));

        let mut tree = lumina::ViewTree::new(container).expect("tree");
        tree.compute_layout(400.0, 400.0).expect("layout");
        let text = tree.generate_positioned_text(None);
        for (id, color) in expected {
            let run = text.iter().find(|t| t.view_id == id).expect("label drawn");
            assert_eq!(
                run.color,
                [
                    color.linear_r(),
                    color.linear_g(),
                    color.linear_b(),
                    color.alpha()
                ]
            );
        }
    }

    #[test]
    fn label_truncate() {
        let view = label("Truncated").truncate().build();
        let _ = view.id();
    }

    #[test]
    fn label_truncate_middle() {
        let view = label("path/to/file.txt").truncate_middle().build();
        let _ = view.id();
    }

    #[test]
    fn label_wrap() {
        let view = label("Wrapped text").max_lines(3).build();
        let _ = view.id();
    }

    #[test]
    fn label_wrap_unlimited() {
        let view = label("Wrapped text").wrap().build();
        let _ = view.id();
    }

    /// A label wraps by default inside a bounded width, truncates to one
    /// ellipsized line on request, and stays one line where nothing bounds it.
    #[test]
    fn label_tiers_resolve_against_the_tokens_of_the_tree() {
        use crate::theme::{Theme, VistaTheme};
        use lumina::ViewTree;

        let text_of = |tree: &ViewTree| {
            tree.root()
                .child_views()
                .first()
                .and_then(View::text_content)
                .cloned()
                .expect("label text")
        };
        let root = |label: Label| View::new().child(label.build());

        // Vista's control tier is 12px; the default theme's is 14.
        let mut tree = ViewTree::new(root(label("Save").tier(TextTier::Control))).expect("tree");
        tree.set_design_tokens(VistaTheme::new().tokens());
        let control = text_of(&tree);
        assert_eq!(control.font_size, 12.0);

        // A later size keeps the tier and its leading ratio; an explicit
        // leading wins whichever side of the size it was set on.
        let resized = label("Save").tier(TextTier::Control).font_size(20.0);
        let mut tree = ViewTree::new(root(resized)).expect("tree");
        tree.set_design_tokens(VistaTheme::new().tokens());
        let resized = text_of(&tree);
        assert_eq!(resized.font_size, 20.0);
        assert!((resized.line_height - 20.0 * control.line_height / 12.0).abs() < 1e-4);

        let led = label("Save").line_height(30.0).font_size(20.0);
        let tree = ViewTree::new(root(led)).expect("tree");
        assert_eq!(text_of(&tree).line_height, 30.0);

        // A tier after explicit metrics starts over from the tier.
        let reset = label("Save").font_size(30.0).tier(TextTier::Caption);
        let tree = ViewTree::new(root(reset)).expect("tree");
        assert_eq!(text_of(&tree).font_size, 12.0);
    }

    #[test]
    fn label_wraps_by_default_and_truncates_on_request() {
        use lumina::{TextMeasurer, ViewTree};
        struct Wrapping;
        impl TextMeasurer for Wrapping {
            fn measure_text(
                &mut self,
                text: &str,
                font_size: f32,
                line_height: f32,
                max_width: Option<f32>,
                _: Option<u16>,
                _: Option<&str>,
            ) -> (f32, f32) {
                let natural = text.len() as f32 * font_size * 0.6;
                match max_width {
                    Some(w) if natural > w => (w, (natural / w).ceil() * line_height),
                    _ => (natural, line_height),
                }
            }
        }
        // 40 chars at 16 px measure 384 px: two lines in a 200 px column.
        let sentence = "a sentence that is wider than its column";
        let height = |view: View, container: Style| {
            let id = view.id();
            let root = View::new().style(container).child(view);
            let mut tree = ViewTree::new(root).expect("tree");
            tree.compute_layout_with_text(800.0, 600.0, &mut Wrapping)
                .expect("layout");
            tree.get_bounds(id).expect("bounds").height
        };
        let column = || Style::new().column().width(200.0).height(600.0);
        let line = |view: View| {
            height(
                view,
                Style::new()
                    .row()
                    .width(800.0)
                    .height(600.0)
                    .align(AlignItems::Start),
            )
        };

        let wrapped = height(
            label(sentence).font_size(16.0).line_height(20.0).build(),
            column(),
        );
        assert_eq!(wrapped, 40.0, "two lines by default");

        let truncated = height(
            label(sentence)
                .font_size(16.0)
                .line_height(20.0)
                .truncate()
                .build(),
            column(),
        );
        assert_eq!(truncated, 20.0, "one line when truncated");

        let capped = height(
            label(sentence)
                .font_size(16.0)
                .line_height(20.0)
                .max_lines(1)
                .build(),
            column(),
        );
        assert_eq!(capped, 20.0, "one line when capped");

        let hugging = line(label(sentence).font_size(16.0).line_height(20.0).build());
        assert_eq!(hugging, 20.0, "one line with no bound");
    }

    #[test]
    fn label_overflow() {
        let view = label("Ellipsis").overflow(TextOverflow::Ellipsis).build();
        let _ = view.id();
    }

    #[test]
    fn label_with_font_family() {
        let view = label("text").font_family("Inter").build();
        let _ = view.id();
    }

    #[test]
    fn label_without_font_family() {
        let view = label("text").build();
        let _ = view.id();
    }

    fn text_of(view: &View) -> &lumina::TextContent {
        view.text_content().expect("label has text")
    }

    #[test]
    fn label_presets_take_their_tier_from_the_theme() {
        let theme = ThemeContext::current_theme();
        let cases = [
            (label("t").title(), TextTier::Title),
            (label("h").heading(), TextTier::Heading),
            (label("s").subheading(), TextTier::Subheading),
            (label("b").body(), TextTier::Body),
            (label("c").caption(), TextTier::Caption),
        ];
        for (label, tier) in cases {
            let style = theme.text_style(tier);
            let tc = text_of(&label.build()).clone();
            assert_eq!(tc.font_size, style.size, "{tier:?} size");
            assert_eq!(tc.line_height, style.line_height, "{tier:?} leading");
            assert_eq!(tc.weight, Some(style.weight), "{tier:?} weight");
        }
    }

    #[test]
    fn bare_label_is_body_text() {
        let body = ThemeContext::current_theme().text_style(TextTier::Body);
        let view = label("plain").build();
        let tc = text_of(&view);
        assert_eq!(tc.font_size, body.size);
        assert_eq!(tc.line_height, body.line_height);
        assert_eq!(tc.weight, Some(body.weight));
    }

    #[test]
    fn font_size_after_a_tier_keeps_the_tier_leading_ratio() {
        let theme = ThemeContext::current_theme();
        let ratio = theme.type_scale().ramp[TextTier::Title].line_height;
        let view = label("big").title().font_size(40.0).build();
        let tc = text_of(&view);
        assert_eq!(tc.font_size, 40.0);
        assert!((tc.line_height - 40.0 * ratio).abs() < 1e-4);
    }

    #[test]
    fn explicit_line_height_wins_over_the_tier() {
        let view = label("tight").body().line_height(15.0).build();
        assert_eq!(text_of(&view).line_height, 15.0);

        let view = label("tight").line_height(15.0).font_size(30.0).build();
        assert_eq!(text_of(&view).line_height, 15.0);
    }

    #[test]
    fn caption_uses_the_label_themes_secondary_color() {
        let theme = ThemeContext::current_theme();
        let expected = theme
            .label()
            .secondary_color
            .unwrap_or(theme.colors().text_secondary);
        assert_eq!(
            label("c").caption().build().get_style().text_color,
            Some(expected)
        );
    }

    #[test]
    fn a_label_theme_secondary_color_overrides_the_global_token() {
        // The field is load-bearing: a theme that mutes labels differently
        // from the rest of its secondary text gets that, and this fails if
        // `caption()` goes back to reading the global token directly.
        let mut theme = DefaultTheme::new();
        let distinct = lumina::Color::hex(0xAB12CD);
        assert_ne!(distinct, theme.colors.text_secondary);
        theme.label.secondary_color = Some(distinct);

        ThemeContext::set_current(ThemeContext::new(theme, ObsidianTheme::new()));
        let captioned = label("c").caption().build().get_style().text_color;
        // The ambient theme is thread-local and a thread runs several tests,
        // so put back what an unset context resolves to.
        ThemeContext::set_current(ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new()));

        assert_eq!(captioned, Some(distinct));
    }

    #[test]
    fn typography_applies_a_resolved_style_whole() {
        let style = DefaultTheme::new().text_style(TextTier::Body).with(|m| {
            m.size = 17.0;
            m.weight = FontWeight::Bold;
            m.line_height = 23.0;
            m.letter_spacing = -0.4;
        });
        let view = label("styled").typography(style).build();
        let tc = text_of(&view);
        assert_eq!(tc.font_size, 17.0);
        assert_eq!(tc.weight, Some(FontWeight::Bold));
        assert_eq!(tc.line_height, 23.0);
        assert_eq!(tc.letter_spacing, -0.4);

        // A later explicit size does not rescale absolute leading.
        let view = label("styled").typography(style).font_size(34.0).build();
        assert_eq!(text_of(&view).line_height, 23.0);
    }

    #[test]
    fn label_semantic_color_roles_and_explicit_color_precedence() {
        let dark = ObsidianTheme::new();
        let dc = dark.colors();

        assert_eq!(
            label("p")
                .color_role(TextColorRole::Primary)
                .theme(&dark)
                .build()
                .get_style()
                .text_color,
            Some(dark.label().color.unwrap_or(dc.text))
        );
        assert_eq!(
            label("s")
                .secondary()
                .theme(&dark)
                .build()
                .get_style()
                .text_color,
            Some(dark.label().secondary_color.unwrap_or(dc.text_secondary))
        );
        assert_eq!(
            label("t")
                .tertiary()
                .theme(&dark)
                .build()
                .get_style()
                .text_color,
            Some(dc.text_tertiary)
        );
        assert_eq!(
            label("a")
                .color_role(TextColorRole::Accent)
                .theme(&dark)
                .build()
                .get_style()
                .text_color,
            Some(dc.primary)
        );
        assert_eq!(
            label("e")
                .color_role(TextColorRole::Error)
                .theme(&dark)
                .build()
                .get_style()
                .text_color,
            Some(dc.error)
        );
        assert_eq!(
            label("w")
                .color_role(TextColorRole::Warning)
                .theme(&dark)
                .build()
                .get_style()
                .text_color,
            Some(dc.warning)
        );
        assert_eq!(
            label("ok")
                .color_role(TextColorRole::Success)
                .theme(&dark)
                .build()
                .get_style()
                .text_color,
            Some(dc.success)
        );
        assert_eq!(
            label("d")
                .color_role(TextColorRole::Disabled)
                .theme(&dark)
                .build()
                .get_style()
                .text_color,
            Some(dc.resolve_text_role(TextColorRole::Disabled))
        );
        assert_eq!(
            label("op")
                .color_role(TextColorRole::OnPrimary)
                .theme(&dark)
                .build()
                .get_style()
                .text_color,
            Some(crate::theme::best_ink(dc.primary))
        );

        // Explicit .color() wins over .color_role() / .secondary() in either order.
        let explicit = lumina::Color::hex(0xFF00AA);
        assert_eq!(
            label("x")
                .secondary()
                .color(explicit)
                .theme(&dark)
                .build()
                .get_style()
                .text_color,
            Some(explicit)
        );
        assert_eq!(
            label("y")
                .color(explicit)
                .secondary()
                .theme(&dark)
                .build()
                .get_style()
                .text_color,
            Some(explicit)
        );
    }

    #[test]
    fn label_theme_resolves_tier_metrics_font_family_and_overrides() {
        let mut custom = DefaultTheme::new();
        custom.density = crate::theme::Density::build(|d| {
            d.scale = 0.85;
            d.min_target_size = 24.0;
            d.text = crate::theme::TextDensity::Compact;
        });
        custom.colors.text = lumina::Color::hex(0x112233);
        custom.colors.text_secondary = lumina::Color::hex(0x445566);
        custom.label.color = None;
        custom.label.secondary_color = None;

        // Tier typography resolves against custom theme (regardless of order with .theme()).
        let expected_heading = custom.text_style(TextTier::Heading);
        let v1 = label("H").heading().theme(&custom).build();
        let v2 = label("H").theme(&custom).heading().build();
        for v in [&v1, &v2] {
            let tc = text_of(v);
            assert_eq!(tc.font_size, expected_heading.size);
            assert_eq!(tc.line_height, expected_heading.line_height);
            assert_eq!(tc.weight, Some(expected_heading.weight));
            assert_eq!(v.get_style().text_color, Some(custom.colors.text));
            assert_eq!(tc.font_family.as_deref(), Some(custom.font_family()));
        }

        // Caption after or before .theme() uses custom theme's secondary color + caption size.
        let cap = label("C").caption().theme(&custom).build();
        assert_eq!(
            cap.get_style().text_color,
            Some(custom.colors.text_secondary)
        );
        assert_eq!(
            text_of(&cap).font_size,
            custom.text_style(TextTier::Caption).size
        );

        // Explicit .font_size() and .typography() still win over .tier() with .theme().
        let override_size = label("Big")
            .heading()
            .font_size(32.0)
            .theme(&custom)
            .build();
        assert_eq!(text_of(&override_size).font_size, 32.0);
        let custom_metrics = custom.text_style(TextTier::Body).with(|m| {
            m.size = 19.0;
            m.weight = FontWeight::Bold;
            m.line_height = 25.0;
            m.letter_spacing = 0.5;
        });
        let override_typo = label("Custom")
            .typography(custom_metrics)
            .theme(&custom)
            .build();
        let tc = text_of(&override_typo);
        assert_eq!(tc.font_size, 19.0);
        assert_eq!(tc.weight, Some(FontWeight::Bold));
        assert_eq!(tc.line_height, 25.0);
        assert_eq!(tc.letter_spacing, 0.5);
    }

    #[test]
    fn with_theme_seeds_scoped_text_color_on_labels_and_stacks() {
        ThemeContext::set_current(ThemeContext::new(
            crate::theme::ObsidianTheme::new(),
            crate::theme::ObsidianTheme::new(),
        ));
        let light: std::rc::Rc<dyn Theme> = std::rc::Rc::new(crate::theme::FrostedTheme::new());
        let expected = light.label().color.unwrap_or(light.colors().text);

        let (plain_label, stack_view) = crate::theme::with_theme(light, || {
            (
                label("Production Cluster").subheading().build(),
                vstack([label("Child").build()]).build().key("scoped-stack"),
            )
        });
        ThemeContext::set_current(ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new()));

        assert_eq!(plain_label.get_style().text_color, Some(expected));
        let tree = lumina::layout::ViewTree::new(stack_view).expect("tree");
        let id = tree.find_view_by_key("scoped-stack").expect("stack id");
        assert_eq!(
            tree.get_style(id).expect("stack style").text_color,
            Some(expected)
        );
    }

    #[test]
    fn label_monospace_tabular_nums_and_theme_font_features() {
        #[derive(Clone)]
        struct MonoFeatureTheme(FrostedTheme);
        impl Theme for MonoFeatureTheme {
            fn colors(&self) -> &ThemeColors {
                self.0.colors()
            }
            fn spacing(&self) -> &crate::theme::SpacingScale {
                self.0.spacing()
            }
            fn radii(&self) -> &crate::theme::RadiusScale {
                self.0.radii()
            }
            fn timing(&self) -> &crate::theme::ThemeTiming {
                self.0.timing()
            }
            fn focus_ring(&self) -> &FocusRingTheme {
                self.0.focus_ring()
            }
            fn button(&self) -> &crate::theme::ButtonTheme {
                self.0.button()
            }
            fn text_input(&self) -> &crate::theme::TextInputTheme {
                self.0.text_input()
            }
            fn checkbox(&self) -> &crate::theme::CheckboxTheme {
                self.0.checkbox()
            }
            fn slider(&self) -> &crate::theme::SliderTheme {
                self.0.slider()
            }
            fn label(&self) -> &crate::theme::LabelTheme {
                self.0.label()
            }
            fn panel(&self) -> &crate::theme::PanelTheme {
                self.0.panel()
            }
            fn list(&self) -> &crate::theme::ListTheme {
                self.0.list()
            }
            fn select(&self) -> &crate::theme::SelectTheme {
                self.0.select()
            }
            fn scroll_view(&self) -> &crate::theme::ScrollViewTheme {
                self.0.scroll_view()
            }
            fn tabs(&self) -> &crate::theme::TabsTheme {
                self.0.tabs()
            }
            fn menu(&self) -> &crate::theme::MenuTheme {
                self.0.menu()
            }
            fn menu_bar(&self) -> &crate::theme::MenuBarTheme {
                self.0.menu_bar()
            }
            fn toast(&self) -> &crate::theme::ToastTheme {
                self.0.toast()
            }
            fn toggle(&self) -> &crate::theme::ToggleTheme {
                self.0.toggle()
            }
            fn radio(&self) -> &crate::theme::RadioTheme {
                self.0.radio()
            }
            fn progress(&self) -> &crate::theme::ProgressTheme {
                self.0.progress()
            }
            fn split_view(&self) -> &crate::theme::SplitViewTheme {
                self.0.split_view()
            }
            fn table(&self) -> &crate::theme::TableTheme {
                self.0.table()
            }
            fn icon_button(&self) -> &crate::theme::IconButtonMetrics {
                self.0.icon_button()
            }
            fn monospace_font_family(&self) -> &str {
                "JetBrains Mono"
            }
            fn font_features(&self) -> Option<lumina::FontFeatures> {
                Some(lumina::FontFeatures::new().enable(b"cv11"))
            }
        }

        let custom = MonoFeatureTheme(FrostedTheme::new());

        let mono = label("0xDEAD").monospace().theme(&custom).build();
        let tc = text_of(&mono);
        assert_eq!(tc.font_family.as_deref(), Some("JetBrains Mono"));
        assert_eq!(
            mono.get_style().inherited_font_features(),
            Some(&lumina::FontFeatures::new().enable(b"cv11"))
        );

        let counter = label("12,345.67")
            .tabular_nums()
            .font_features(lumina::FontFeatures::new().slashed_zero())
            .build();
        let feats = text_of(&counter)
            .font_features
            .as_ref()
            .expect("font features");
        assert!(
            feats
                .as_slice()
                .iter()
                .any(|f| &f.tag == b"tnum" && f.value == 1)
        );
        assert!(
            feats
                .as_slice()
                .iter()
                .any(|f| &f.tag == b"zero" && f.value == 1)
        );

        // Scoped with_theme resets ambient theme font_features so outer tags never leak.
        ThemeContext::set_current(ThemeContext::new(custom.clone(), custom));
        let plain_theme: std::rc::Rc<dyn Theme> = std::rc::Rc::new(FrostedTheme::new());
        let scoped_view = crate::theme::with_theme(plain_theme, || label("Scoped").build());
        ThemeContext::set_current(ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new()));
        assert_eq!(
            scoped_view.get_style().inherited_font_features(),
            Some(&lumina::FontFeatures::new()),
            "with_theme to a theme with font_features=None must reset inherited features"
        );
    }

    #[test]
    fn hstack_wrap_wraps_and_balances_children() {
        let make_row = |wrap: FlexWrap| {
            let chips: Vec<View> = (0..4)
                .map(|i| {
                    View::new()
                        .key(format!("chip-{i}"))
                        .style(Style::new().size(60.0, 20.0).flex_shrink(0.0))
                })
                .collect();
            let root = hstack(chips)
                .gap(Space::None)
                .wrap(wrap)
                .build()
                .with_style(|s| {
                    s.width(200.0)
                        .height(100.0)
                        .align_content(lumina::AlignContent::Start)
                });
            let mut tree = lumina::ViewTree::new(root).expect("tree");
            tree.compute_layout(200.0, 100.0).expect("layout");
            (0..4)
                .map(|i| {
                    let b = tree
                        .get_bounds(tree.find_view_by_key(&format!("chip-{i}")).expect("chip"))
                        .expect("bounds");
                    (b.x, b.y)
                })
                .collect::<Vec<_>>()
        };

        let wrapped = make_row(FlexWrap::Wrap);
        assert_eq!(
            wrapped,
            vec![(0.0, 0.0), (60.0, 0.0), (120.0, 0.0), (0.0, 20.0)]
        );

        let balanced = make_row(FlexWrap::Balance);
        assert_eq!(
            balanced,
            vec![(0.0, 0.0), (60.0, 0.0), (0.0, 20.0), (60.0, 20.0)]
        );
    }
}
