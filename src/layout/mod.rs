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

use lumina::{AlignItems, Color, FlexDirection, FontWeight, JustifyContent, Style, TextOverflow, View};

use crate::theme::ThemeContext;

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
        let style = Style::new()
            .align(self.align)
            .justify(self.justify);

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

        if let Some(color) = self.color {
            view = view.text_color(color);
        }

        if let Some(weight) = self.weight {
            view = view.text_weight(weight);
        }

        if self.centered {
            view = view.text_centered();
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
    vstack([
        label(label_text).caption().into(),
        content.into(),
    ])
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
