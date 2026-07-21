//! Layout helpers for composing Views.
//!
//! This module provides SwiftUI-inspired layout functions that return
//! `lumina::View` instances configured with flexbox styling.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::layout::{vstack, hstack, spacer};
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
//!     ]).gap(8.0),
//! ]).padding(16.0).gap(12.0);
//! ```

use lumina::{
    AlignItems, Color, FlexDirection, FontWeight, GridTrack, JustifyContent, RepeatCount, Style,
    TextOverflow, TrackBound, View,
};

use crate::theme::ThemeContext;

pub mod composition;
pub use composition::{
    FormLayout, ListDetail, PageContainer, SidebarLayout, form, list_detail, page, sidebar_layout,
};

// =============================================================================
// Stack Builders
// =============================================================================

/// A vertical stack layout builder.
///
/// Creates a flexbox column layout. Chain methods to configure styling,
/// then use as a `View` via `Into<View>`.
pub struct VStack {
    children: Vec<View>,
    gap: f32,
    padding: f32,
    align: AlignItems,
    justify: JustifyContent,
}

impl VStack {
    /// Creates a new vertical stack with the given children.
    pub fn new(children: impl IntoIterator<Item = View>) -> Self {
        Self {
            children: children.into_iter().collect(),
            gap: 0.0,
            padding: 0.0,
            align: AlignItems::Stretch,
            justify: JustifyContent::Start,
        }
    }

    /// Sets the gap between children.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// Sets uniform padding on all sides.
    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = padding;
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
        let style = Style::new()
            .flex_direction(FlexDirection::Column)
            .gap(self.gap)
            .padding(self.padding)
            .align(self.align)
            .justify(self.justify);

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
    gap: f32,
    padding: f32,
    align: AlignItems,
    justify: JustifyContent,
}

impl HStack {
    /// Creates a new horizontal stack with the given children.
    pub fn new(children: impl IntoIterator<Item = View>) -> Self {
        Self {
            children: children.into_iter().collect(),
            gap: 0.0,
            padding: 0.0,
            align: AlignItems::Center, // Default to vertical centering for hstack
            justify: JustifyContent::Start,
        }
    }

    /// Sets the gap between children.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// Sets uniform padding on all sides.
    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = padding;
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

    /// Builds the stack as a View.
    pub fn build(self) -> View {
        let style = Style::new()
            .flex_direction(FlexDirection::Row)
            .gap(self.gap)
            .padding(self.padding)
            .align(self.align)
            .justify(self.justify);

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
    pub fn build(self) -> View {
        // For z-stack, we use a relative container with absolute children
        let style = Style::new().align(self.align).justify(self.justify);

        // Make overlay children absolute positioned
        let children: Vec<View> = self
            .children
            .into_iter()
            .enumerate()
            .map(|(i, child)| {
                if i == 0 {
                    // First child defines size (relative positioning)
                    child
                } else {
                    // Overlay children are absolute positioned to fill
                    child.with_style(|s| s.absolute().inset(0.0, 0.0, 0.0, 0.0))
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
    gap: f32,
    padding: f32,
}

impl ResponsiveGrid {
    /// Creates a new responsive grid with the given items.
    pub fn new(items: impl IntoIterator<Item = View>) -> Self {
        Self {
            items: items.into_iter().collect(),
            min_column_width: 280.0,
            gap: 0.0,
            padding: 0.0,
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

    /// Sets the gap between columns and rows.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// Sets uniform padding on all sides.
    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = padding;
        self
    }

    /// Builds the grid as a View.
    pub fn build(self) -> View {
        let style = Style::new()
            .grid_columns([GridTrack::repeat(
                RepeatCount::AutoFill,
                vec![GridTrack::minmax(
                    TrackBound::Px(self.min_column_width),
                    TrackBound::Fr(1.0),
                )],
            )])
            .gap(self.gap)
            .padding(self.padding);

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

/// A visual divider line.
pub struct Divider {
    thickness: f32,
    color: lumina::Color,
    vertical: bool,
}

impl Default for Divider {
    fn default() -> Self {
        Self {
            thickness: 1.0,
            color: lumina::Color::srgba(0.0, 0.0, 0.0, 0.1),
            vertical: false,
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

    /// Sets the divider color.
    pub fn color(mut self, color: lumina::Color) -> Self {
        self.color = color;
        self
    }

    /// Builds the divider as a View.
    pub fn build(self) -> View {
        let style = if self.vertical {
            Style::new()
                .width(self.thickness)
                .height_percent(100.0)
                .background(self.color)
        } else {
            Style::new()
                .height(self.thickness)
                .width_percent(100.0)
                .background(self.color)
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

/// A text label builder.
///
/// Creates a View with text content. Lumina handles text measurement
/// and positioning during layout.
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
///     .wrap(Some(3))
///     .build();
/// ```
pub struct Label {
    text: String,
    font_size: f32,
    color: Option<Color>,
    line_height: Option<f32>,
    centered: bool,
    overflow: TextOverflow,
    font_family: Option<String>,
    weight: Option<FontWeight>,
    scalable: bool,
}

impl Label {
    /// Creates a new label with the given text.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            font_size: 14.0,
            color: None,
            line_height: None,
            centered: false,
            overflow: TextOverflow::Clip,
            font_family: None,
            weight: None,
            scalable: false,
        }
    }

    /// Sets the font size.
    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = size;
        self
    }

    /// Sets the text color.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Sets the line height.
    pub fn line_height(mut self, height: f32) -> Self {
        self.line_height = Some(height);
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

    /// Truncates text with ellipsis ("...") when it overflows.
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

    /// Enables text wrapping with an optional line limit.
    ///
    /// # Arguments
    ///
    /// * `max_lines` - Maximum number of lines, or `None` for unlimited.
    pub fn wrap(mut self, max_lines: Option<u32>) -> Self {
        self.overflow = TextOverflow::Wrap { max_lines };
        self
    }

    /// Sets the font family.
    pub fn font_family(mut self, family: impl Into<String>) -> Self {
        self.font_family = Some(family.into());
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

    /// Page title style (22px, theme text color, heading weight).
    pub fn title(self) -> Self {
        let theme = ThemeContext::current_theme();
        let ts = theme.type_scale();
        self.font_size(22.0)
            .color(theme.colors().text)
            .weight(weight_from_u16(ts.heading_weight))
    }

    /// Section heading style (16px, theme text color, heading weight).
    pub fn heading(self) -> Self {
        let theme = ThemeContext::current_theme();
        let ts = theme.type_scale();
        self.font_size(16.0)
            .color(theme.colors().text)
            .weight(weight_from_u16(ts.heading_weight))
    }

    /// Subheading style (14px, theme text color, medium weight).
    pub fn subheading(self) -> Self {
        let theme = ThemeContext::current_theme();
        let ts = theme.type_scale();
        self.font_size(14.0)
            .color(theme.colors().text)
            .weight(weight_from_u16(ts.label_weight))
    }

    /// Body text style (14px, theme text color, body weight).
    pub fn body(self) -> Self {
        let theme = ThemeContext::current_theme();
        let ts = theme.type_scale();
        self.font_size(14.0)
            .color(theme.colors().text)
            .weight(weight_from_u16(ts.body_weight))
    }

    /// Caption/description style (12px, theme secondary text color, body weight).
    pub fn caption(self) -> Self {
        let theme = ThemeContext::current_theme();
        let ts = theme.type_scale();
        self.font_size(12.0)
            .color(theme.colors().text_secondary)
            .weight(weight_from_u16(ts.body_weight))
    }

    /// Builds the label as a View.
    pub fn build(self) -> View {
        // Default line height to 1.2x font size for tight layout
        let line_height = self.line_height.unwrap_or(self.font_size * 1.2);

        let mut view = View::new()
            .text(&self.text)
            .font_size(self.font_size)
            .line_height(line_height)
            .text_overflow(self.overflow);

        if let Some(family) = &self.font_family {
            view = view.font_family(family);
        }

        // Default to the theme's primary text color so a plain label is
        // readable on the current theme. Without this the renderer falls back
        // to black (view_tree_text.rs), which is invisible on dark themes.
        let color = self
            .color
            .unwrap_or_else(|| ThemeContext::current_theme().colors().text);
        view = view.text_color(color);

        if let Some(weight) = self.weight {
            view = view.text_weight(weight);
        }

        if self.centered {
            view = view.text_centered();
        }

        if self.scalable {
            view = view.text_scalable();
        }

        view
    }
}

/// Converts a numeric font weight (100–900) to a [`FontWeight`] variant.
fn weight_from_u16(w: u16) -> FontWeight {
    match w {
        0..=150 => FontWeight::Thin,
        151..=250 => FontWeight::ExtraLight,
        251..=350 => FontWeight::Light,
        351..=450 => FontWeight::Normal,
        451..=550 => FontWeight::Medium,
        551..=650 => FontWeight::SemiBold,
        651..=750 => FontWeight::Bold,
        _ => FontWeight::Bold,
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
/// let title = label("Hello World")
///     .font_size(24.0)
///     .color(palette::TEXT_PRIMARY)
///     .build();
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
    vstack([label(label_text).caption().into(), content.into()])
        .gap(4.0)
        .build()
}

/// Creates a vertical stack layout.
///
/// # Example
///
/// ```ignore
/// let ui = vstack([
///     label("Title"),
///     button("Click me").build(),
/// ]).gap(8.0).padding(16.0);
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
/// ]).gap(8.0);
/// ```
pub fn hstack(children: impl IntoIterator<Item = View>) -> HStack {
    HStack::new(children)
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
///     .gap(16.0)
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
/// ]).gap(8.0);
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
    /// publishes the real window size — and permanently, in golden tests and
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

    #[test]
    fn vstack_creates_view() {
        let view = vstack([View::new(), View::new()]).gap(8.0).build();
        let _ = view.id();
    }

    #[test]
    fn hstack_creates_view() {
        let view = hstack([View::new(), View::new()]).gap(8.0).build();
        let _ = view.id();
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
        .gap(8.0)
        .padding(16.0)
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
        let view = responsive_grid(items).gap(16.0).build();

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
            g.min_column_width(280.0).gap(16.0).padding(16.0)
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
        let tree = layout_grid(300.0, 3, |g| g.min_column_width(280.0).gap(12.0));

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

    #[test]
    fn label_defaults_to_theme_text_color() {
        // A plain label with no explicit color must resolve to the theme's
        // text color, not fall through to the renderer's black — otherwise
        // body text is invisible on dark themes.
        let expected = ThemeContext::current_theme().colors().text;
        let view = label("Body").build();
        assert_eq!(
            view.text_content().expect("label has text").color,
            Some(expected),
        );

        // An explicit color still wins.
        let red = Color::srgb(1.0, 0.0, 0.0);
        let view = label("Red").color(red).build();
        assert_eq!(
            view.text_content().expect("label has text").color,
            Some(red),
        );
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
        let view = label("Wrapped text").wrap(Some(3)).build();
        let _ = view.id();
    }

    #[test]
    fn label_wrap_unlimited() {
        let view = label("Wrapped text").wrap(None).build();
        let _ = view.id();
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
}
