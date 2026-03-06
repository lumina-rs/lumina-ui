//! View-based panel widget for grouping content.
//!
//! Panels are container views with configurable background, border, shadow,
//! corner radius, and optional glassmorphism effect. Use them for cards,
//! sections, and grouped content areas.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::panel;
//! use lumina::{View, Color};
//!
//! // Simple card
//! let card = panel()
//!     .build(vec![
//!         View::new().text("Card content"),
//!     ]);
//!
//! // Glass panel (frosted glass effect)
//! let glass = panel()
//!     .glass(20.0)
//!     .build(vec![
//!         View::new().text("Glass content"),
//!     ]);
//!
//! // Custom styled panel
//! let custom = panel()
//!     .corner_radius(16.0)
//!     .shadow(8.0)
//!     .build(vec![
//!         View::new().text("Custom panel"),
//!     ]);
//! ```

use lumina::{Color, Style, View};

use crate::theme::{FrostedTheme, Theme};

// =============================================================================
// Panel Builder
// =============================================================================

/// A panel builder that creates a container `View` when finalized.
///
/// Use `panel()` to create a builder, configure it with chained methods,
/// then call `.build(children)` to produce the `View`.
pub struct Panel {
    corner_radius: Option<f32>,
    border_width: Option<f32>,
    border_color: Option<Color>,
    background: Option<Color>,
    shadow_softness: Option<f32>,
    shadow_color: Option<Color>,
    shadow_offset: Option<[f32; 2]>,
    padding: Option<f32>,
    glass_blur: Option<f32>,
    gap: Option<f32>,
    colors: PanelThemeColors,
}

/// Snapshot of theme colors for panel rendering.
#[derive(Debug, Clone)]
struct PanelThemeColors {
    surface: Color,
    border: Color,
    shadow_color: Color,
    corner_radius: f32,
    padding: f32,
    shadow_softness: f32,
}

impl PanelThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        let panel = theme.panel();
        Self {
            surface: panel.background.unwrap_or(colors.surface),
            border: panel.border_color.unwrap_or(colors.border),
            shadow_color: panel.shadow_color.unwrap_or(Color::from_rgba(0.0, 0.0, 0.0, 0.15)),
            corner_radius: panel.corner_radius,
            padding: panel.padding,
            shadow_softness: panel.shadow,
        }
    }

    fn frosted() -> Self {
        let theme = FrostedTheme::new();
        Self::from_theme(&theme)
    }
}

impl Panel {
    /// Creates a new panel builder.
    fn new() -> Self {
        Self {
            corner_radius: None,
            border_width: None,
            border_color: None,
            background: None,
            shadow_softness: None,
            shadow_color: None,
            shadow_offset: None,
            padding: None,
            glass_blur: None,
            gap: None,
            colors: PanelThemeColors::frosted(),
        }
    }

    /// Sets the theme for this panel.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = PanelThemeColors::from_theme(theme);
        self
    }

    /// Sets the corner radius.
    pub fn corner_radius(mut self, radius: f32) -> Self {
        self.corner_radius = Some(radius);
        self
    }

    /// Sets the border.
    pub fn border(mut self, width: f32, color: Color) -> Self {
        self.border_width = Some(width);
        self.border_color = Some(color);
        self
    }

    /// Sets the background color.
    ///
    /// Overrides the theme's surface color.
    pub fn background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Adds a box shadow.
    pub fn shadow(mut self, softness: f32) -> Self {
        self.shadow_softness = Some(softness);
        self
    }

    /// Sets the shadow color.
    pub fn shadow_color(mut self, color: Color) -> Self {
        self.shadow_color = Some(color);
        self
    }

    /// Sets the internal padding.
    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Sets the gap between children.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = Some(gap);
        self
    }

    /// Enables glassmorphism (backdrop blur) effect.
    ///
    /// The `blur` value controls the blur radius in pixels. Typical values
    /// are 10-40. When glass is enabled, the panel background should be
    /// semi-transparent to let the blur show through.
    pub fn glass(mut self, blur: f32) -> Self {
        self.glass_blur = Some(blur);
        self
    }

    /// Builds the panel `View` with the given child views.
    pub fn build(self, children: Vec<View>) -> View {
        let tc = &self.colors;

        let radius = self.corner_radius.unwrap_or(tc.corner_radius);
        let pad = self.padding.unwrap_or(tc.padding);
        let bg = self.background.unwrap_or(tc.surface);
        let border_w = self.border_width.unwrap_or(0.0);
        let border_c = self.border_color.unwrap_or(tc.border);
        let shadow_s = self.shadow_softness.unwrap_or(tc.shadow_softness);
        let shadow_c = self.shadow_color.unwrap_or(tc.shadow_color);

        let mut style = Style::new()
            .column()
            .background(bg)
            .corner_radius(radius)
            .padding(pad);

        if border_w > 0.0 {
            style = style.border(border_w, border_c);
        }

        if shadow_s > 0.0 {
            let offset = self.shadow_offset.unwrap_or([0.0, shadow_s / 4.0]);
            style = style.shadow(shadow_s, shadow_c, offset);
        }

        if let Some(blur) = self.glass_blur {
            style = style.backdrop(blur);
        }

        if let Some(gap) = self.gap {
            style = style.gap(gap);
        }

        View::new().style(style).children(children)
    }
}

impl From<Panel> for View {
    fn from(panel: Panel) -> Self {
        panel.build(vec![])
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a panel builder.
///
/// Panels are container views with themed background, border, shadow,
/// and optional glass blur.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::panel;
/// use lumina::View;
///
/// let card = panel()
///     .shadow(8.0)
///     .build(vec![
///         View::new().text("Content"),
///     ]);
///
/// // Glass panel
/// let glass = panel()
///     .glass(20.0)
///     .background(Color::WHITE.with_alpha(0.6))
///     .build(vec![
///         View::new().text("Frosted glass content"),
///     ]);
/// ```
pub fn panel() -> Panel {
    Panel::new()
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ObsidianTheme;

    #[test]
    fn panel_creates_view() {
        let view = panel().build(vec![]);
        let _ = view.id();
    }

    #[test]
    fn panel_with_children() {
        let view = panel().build(vec![
            View::new().text("Hello"),
            View::new().text("World"),
        ]);
        let _ = view.id();
    }

    #[test]
    fn panel_with_shadow() {
        let view = panel().shadow(8.0).build(vec![]);
        let _ = view.id();
    }

    #[test]
    fn panel_with_glass() {
        let view = panel()
            .glass(20.0)
            .background(Color::WHITE.with_alpha(0.6))
            .build(vec![]);
        let _ = view.id();
    }

    #[test]
    fn panel_with_custom_styling() {
        let view = panel()
            .corner_radius(16.0)
            .border(1.0, Color::from_rgba(0.0, 0.0, 0.0, 0.1))
            .padding(24.0)
            .gap(12.0)
            .build(vec![]);
        let _ = view.id();
    }

    #[test]
    fn panel_dark_theme() {
        let dark = ObsidianTheme::new();
        let view = panel().theme(&dark).build(vec![]);
        let _ = view.id();
    }

    #[test]
    fn panel_converts_to_view() {
        let _view: View = panel().into();
    }
}
