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

use crate::theme::{StyledText, TextMetrics, Theme, ThemeContext};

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

        // Apply default text styling to child views
        let style_children = |views: Vec<View>| -> Vec<View> {
            views
                .into_iter()
                .map(|v| v.typography(tc.font).text_color(tc.text_color))
                .collect()
        };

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
                    .flex_basis(0.0),
            )
            .children(style_children(self.left));

        let center_section = View::new()
            .style(
                Style::new()
                    .row()
                    .align(AlignItems::Center)
                    .justify(JustifyContent::Center)
                    .gap(Space::Px(tc.item_gap)),
            )
            .children(style_children(self.center));

        let right_section = View::new()
            .style(
                Style::new()
                    .row()
                    .align(AlignItems::Center)
                    .justify(JustifyContent::End)
                    .gap(Space::Px(tc.item_gap))
                    .flex_grow(1.0)
                    .flex_basis(0.0),
            )
            .children(style_children(self.right));

        let base_bar = Style::new()
            .row()
            .align(AlignItems::Center)
            .height(tc.height)
            .flex_shrink(0.0)
            .padding_left(Space::Px(tc.padding_horizontal))
            .padding_right(Space::Px(tc.padding_horizontal))
            .gap(Space::Px(tc.item_gap));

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
}
