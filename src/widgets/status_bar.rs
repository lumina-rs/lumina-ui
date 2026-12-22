//! Status bar widget — bottom bar with left, center, and right sections.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::status_bar;
//! use lumina::View;
//!
//! let view = status_bar()
//!     .left(vec![View::new().text("Ready")])
//!     .center(vec![View::new().text("Line 42, Col 8")])
//!     .right(vec![View::new().text("UTF-8")])
//!     .build();
//! ```

use lumina::{AlignItems, Color, JustifyContent, Material, Space, Style, View};

use lumina::Role;

use crate::theme::{TextMetrics, Theme, ThemeContext};

/// How far an interactive item sits inside the bar's inner height, top and
/// bottom, so its hover pill stays clear of the top border and the window's
/// bottom edge. Shared with [`Select::in_status_bar`](super::select::Select::in_status_bar).
#[cfg(feature = "overlays")]
pub(crate) const ITEM_INSET: f32 = 2.0;

// =============================================================================
// Theme Data
// =============================================================================

#[derive(Debug, Clone)]
struct StatusBarThemeData {
    background: Color,
    text_color: Color,
    border_color: Color,
    border_width: f32,
    height: f32,
    padding_horizontal: f32,
    font: TextMetrics,
    item_gap: f32,
    material: Option<Material>,
}

impl StatusBarThemeData {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.status_bar().debug_validate();
        let colors = theme.colors();
        let sb = theme.status_bar();

        Self {
            background: sb.background.unwrap_or(colors.surface),
            text_color: sb.text_color.unwrap_or(colors.text_secondary),
            border_color: sb.border_color.unwrap_or(colors.border),
            border_width: sb.border_width,
            height: sb.height,
            padding_horizontal: sb.padding_horizontal,
            font: theme.text_style(sb.text),
            item_gap: sb.item_gap,
            material: sb.material.clone(),
        }
    }
}

// =============================================================================
// Status Bar Builder
// =============================================================================

/// Builder for the status bar widget.
pub struct StatusBar {
    left: Vec<View>,
    center: Vec<View>,
    right: Vec<View>,
    colors: Option<StatusBarThemeData>,
}

impl StatusBar {
    fn new() -> Self {
        Self {
            left: Vec::new(),
            center: Vec::new(),
            right: Vec::new(),
            colors: None,
        }
    }

    /// Sets the left-aligned content.
    pub fn left(mut self, views: Vec<View>) -> Self {
        self.left = views;
        self
    }

    /// Sets the center-aligned content.
    pub fn center(mut self, views: Vec<View>) -> Self {
        self.center = views;
        self
    }

    /// Sets the right-aligned content.
    pub fn right(mut self, views: Vec<View>) -> Self {
        self.right = views;
        self
    }

    /// Uses a specific theme.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(StatusBarThemeData::from_theme(theme));
        self
    }

    /// Builds the status bar view.
    pub fn build(self) -> View {
        let colors = self
            .colors
            .unwrap_or_else(|| StatusBarThemeData::from_theme(&*ThemeContext::current_theme()));
        let tc = &colors;

        // Text color and typography both inherit through Style so nested
        // Body labels pick up the bar's metrics automatically while explicit
        // caller overrides (.color, .font_size) and non-Body tiers are preserved.
        //
        // The side sections grow from nothing rather than from their
        // content (CSS `flex: 1 1 0`), so they come out equal and the centre
        // section sits in the bar's middle whatever each side holds.
        let left_section = View::new()
            .style(
                Style::new()
                    .row()
                    .align(AlignItems::Center)
                    .gap(Space::Px(tc.item_gap))
                    .flex_grow(1.0)
                    .flex_basis(0.0)
                    .text_color(tc.text_color),
            )
            .children(self.left);

        let center_section = View::new()
            .style(
                Style::new()
                    .row()
                    .align(AlignItems::Center)
                    .justify(JustifyContent::Center)
                    .gap(Space::Px(tc.item_gap))
                    .text_color(tc.text_color),
            )
            .children(self.center);

        let right_section = View::new()
            .style(
                Style::new()
                    .row()
                    .align(AlignItems::Center)
                    .justify(JustifyContent::End)
                    .gap(Space::Px(tc.item_gap))
                    .flex_grow(1.0)
                    .flex_basis(0.0)
                    .text_color(tc.text_color),
            )
            .children(self.right);

        let base_bar = Style::new()
            .row()
            .align(AlignItems::Center)
            .height(tc.height)
            .flex_shrink(0.0)
            .padding_inline(Space::Px(tc.padding_horizontal))
            .gap(Space::Px(tc.item_gap))
            .typography(tc.font);

        let bar_style = if let Some(mut material) = tc.material.clone() {
            if tc.border_width > 0.0 {
                material = material.border_top(tc.border_width, tc.border_color);
            }
            base_bar
                .background(Color::TRANSPARENT)
                .with_material(material)
        } else {
            base_bar
                .background(tc.background)
                .border_top(tc.border_width, tc.border_color)
        };

        let mut bar = View::new().style(bar_style).children(vec![
            left_section,
            center_section,
            right_section,
        ]);

        {
            bar = bar.role(Role::Navigation).label("Status bar");
        }

        bar
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a status bar.
///
/// # Example
///
/// ```ignore
/// status_bar()
///     .left(vec![View::new().text("Ready")])
///     .right(vec![View::new().text("UTF-8")])
///     .build()
/// ```
pub fn status_bar() -> StatusBar {
    StatusBar::new()
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_bar_empty() {
        let _view = status_bar().build();
    }

    #[test]
    fn status_bar_with_sections() {
        let _view = status_bar()
            .left(vec![View::new().text("Ready")])
            .center(vec![View::new().text("Line 1")])
            .right(vec![View::new().text("UTF-8")])
            .build();
    }

    #[test]
    fn status_bar_left_only() {
        let _view = status_bar().left(vec![View::new().text("Status")]).build();
    }

    #[test]
    fn status_bar_inherits_default_and_preserves_caller_color_overrides() {
        use lumina::ViewTree;

        use crate::layout::{hstack, label};
        use crate::theme::{FrostedTheme, TextColorRole};

        let theme = FrostedTheme::new();
        let default_text = theme
            .status_bar()
            .text_color
            .unwrap_or(theme.colors().text_secondary);
        let override_red = Color::hex(0xD93025);
        let override_green = Color::hex(0x188038);
        let tertiary = theme.colors().resolve_text_role(TextColorRole::Tertiary);

        let bar = status_bar()
            .theme(&theme)
            .left(vec![
                View::new().text("Plain"),
                label("Error").color(override_red).build(),
            ])
            .center(vec![
                label("Center Default").build(),
                label("Center Role")
                    .color_role(TextColorRole::Tertiary)
                    .build(),
            ])
            .right(vec![
                View::new().text("Raw Override").text_color(override_green),
                hstack([
                    label("Nested Default").build(),
                    label("Nested Override").color(override_red).build(),
                ])
                .build(),
            ])
            .build();

        let mut tree = ViewTree::new(bar).expect("tree");
        tree.compute_layout(600.0, 32.0).expect("layout");
        let texts = tree.generate_positioned_text(None);

        let assert_color = |needle: &str, expected: Color| {
            let actual = Color::from_linear_array(
                texts
                    .iter()
                    .find(|t| t.text == needle)
                    .unwrap_or_else(|| panic!("missing text run {needle:?}"))
                    .color,
            );
            assert!(
                (actual.linear_r() - expected.linear_r()).abs() < 0.002
                    && (actual.linear_g() - expected.linear_g()).abs() < 0.002
                    && (actual.linear_b() - expected.linear_b()).abs() < 0.002
                    && (actual.alpha() - expected.alpha()).abs() < 0.002,
                "{needle}: expected {expected:?}, got {actual:?}"
            );
        };

        assert_color("Plain", default_text);
        assert_color("Error", override_red);
        assert_color("Center Default", default_text);
        assert_color("Center Role", tertiary);
        assert_color("Raw Override", override_green);
        assert_color("Nested Default", default_text);
        assert_color("Nested Override", override_red);

        // Typography also inherits through nested containers while respecting
        // explicit caller overrides.
        let bar_font = theme.text_style(theme.status_bar().text);
        for needle in ["Plain", "Center Default", "Nested Default"] {
            let run = texts
                .iter()
                .find(|t| t.text == needle)
                .unwrap_or_else(|| panic!("missing text run {needle:?}"));
            assert!(
                (run.font_size - bar_font.size).abs() < 1e-3,
                "{needle}: expected inherited font_size {}, got {}",
                bar_font.size,
                run.font_size
            );
            assert!(
                (run.line_height - bar_font.line_height).abs() < 1e-3,
                "{needle}: expected inherited line_height {}, got {}",
                bar_font.line_height,
                run.line_height
            );
        }
    }
}
