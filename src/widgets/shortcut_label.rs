//! Keyboard shortcut display widgets.
//!
//! `shortcut_label` renders a keyboard shortcut as a platform-aware inline label
//! (e.g., "⌘S" on macOS, "Ctrl+S" on Windows/Linux).
//!
//! # Example
//!
//! ```ignore
//! use lumina::{Shortcut, Modifier, Key};
//! use lumina_ui::widgets::shortcut_label;
//!
//! // Renders "⌘S" on macOS, "Ctrl+S" on Windows/Linux
//! let label = shortcut_label(&Shortcut::save()).build();
//!
//! // Multi-modifier
//! let label = shortcut_label(&Shortcut::redo()).build(); // "⇧⌘Z" / "Ctrl+Shift+Z"
//! ```

use lumina::{Color, Radius, Shortcut, ShortcutRegistry, Style, View};
use std::fmt::Display;

use lumina::Role;

use crate::layout::hstack;
use crate::theme::{Space, StyledText, TextMetrics, Theme, ThemeContext};

// =============================================================================
// Theme Data
// =============================================================================

#[derive(Debug, Clone)]
struct ShortcutThemeData {
    text_color: Color,
    font: TextMetrics,
    font_family: String,
}

impl ShortcutThemeData {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.shortcut().debug_validate();
        let colors = theme.colors();
        let st = theme.shortcut();

        Self {
            text_color: st.text_color.unwrap_or(colors.text_secondary),
            font: theme.text_style(st.text),
            font_family: theme.font_family().to_string(),
        }
    }
}

// =============================================================================
// Shortcut Label Builder
// =============================================================================

/// Builder for the shortcut label widget.
pub struct ShortcutLabel {
    display_text: String,
    colors: Option<ShortcutThemeData>,
}

impl ShortcutLabel {
    fn new(shortcut: &Shortcut) -> Self {
        Self {
            display_text: shortcut.display(),
            colors: None,
        }
    }

    /// Uses a specific theme.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(ShortcutThemeData::from_theme(theme));
        self
    }

    /// Uses the dark theme from the ambient context.
    pub fn dark(mut self) -> Self {
        self.colors = Some(ShortcutThemeData::from_theme(&*ThemeContext::current_dark()));
        self
    }

    /// Builds the shortcut label view.
    pub fn build(self) -> View {
        let colors = self
            .colors
            .unwrap_or_else(|| ShortcutThemeData::from_theme(&*ThemeContext::current_theme()));
        let tc = &colors;

        View::new()
            .text(&self.display_text)
            .truncate()
            .typography(tc.font)
            .font_family(&tc.font_family)
            .text_color(tc.text_color)
            .style(Style::new().pointer_events(false))
    }
}

// =============================================================================
// Shortcut Overlay Builder
// =============================================================================

/// Builder for a modal overlay showing all registered keyboard shortcuts.
///
/// Takes a `ShortcutRegistry` and renders each entry as a row with
/// the action name on the left and the shortcut display on the right.
pub struct ShortcutOverlay {
    entries: Vec<(String, String)>,
    title: String,
    colors: Option<ShortcutOverlayThemeData>,
}

#[derive(Debug, Clone)]
struct ShortcutOverlayThemeData {
    background: Color,
    text_color: Color,
    shortcut_color: Color,
    heading_color: Color,
    border_color: Color,
    font: TextMetrics,
    heading: TextMetrics,
    font_family: String,
    width: f32,
    padding: f32,
    row_height: f32,
    row_gap: f32,
    corner_radius: f32,
}

impl ShortcutOverlayThemeData {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.shortcut().debug_validate();
        let colors = theme.colors();
        let st = theme.shortcut();

        Self {
            background: colors.surface_elevated,
            text_color: colors.text,
            shortcut_color: st.text_color.unwrap_or(colors.text_secondary),
            heading_color: colors.text,
            border_color: colors.border,
            font: theme.text_style(st.text),
            heading: theme.text_style(st.overlay_title),
            font_family: theme.font_family().to_string(),
            width: st.overlay_width,
            padding: st.overlay_padding,
            row_height: st.overlay_row_height,
            row_gap: st.overlay_row_gap,
            corner_radius: theme.radii().lg,
        }
    }
}

impl ShortcutOverlay {
    fn new<T: Clone + Display>(registry: &ShortcutRegistry<T>) -> Self {
        let entries: Vec<(String, String)> = registry
            .iter()
            .map(|(shortcut, action)| (action.to_string(), shortcut.display()))
            .collect();

        Self {
            entries,
            title: "Keyboard Shortcuts".to_string(),
            colors: None,
        }
    }

    /// Sets the title shown at the top.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Uses a specific theme.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(ShortcutOverlayThemeData::from_theme(theme));
        self
    }

    /// Uses the dark theme from the ambient context.
    pub fn dark(mut self) -> Self {
        self.colors = Some(ShortcutOverlayThemeData::from_theme(
            &*ThemeContext::current_dark(),
        ));
        self
    }

    /// Builds the shortcut overlay panel view.
    pub fn build(self) -> View {
        let colors = self.colors.unwrap_or_else(|| {
            ShortcutOverlayThemeData::from_theme(&*ThemeContext::current_theme())
        });
        let tc = &colors;

        // Title
        let title_view = View::new()
            .text(&self.title)
            .truncate()
            .typography(tc.heading)
            .font_family(&tc.font_family)
            .text_color(tc.heading_color);

        // Shortcut rows
        let rows: Vec<View> = self
            .entries
            .iter()
            .map(|(action, shortcut_text)| {
                let action_label = View::new()
                    .text(action)
                    .truncate()
                    .typography(tc.font)
                    .font_family(&tc.font_family)
                    .text_color(tc.text_color)
                    .style(Style::new().flex_grow(1.0));

                let shortcut_view = View::new()
                    .text(shortcut_text)
                    .truncate()
                    .typography(tc.font)
                    .font_family(&tc.font_family)
                    .text_color(tc.shortcut_color);

                hstack([action_label, shortcut_view])
                    .gap(Space::Lg)
                    .build()
                    .with_style(|s| s.height(tc.row_height).center())
            })
            .collect();

        let mut content = vec![title_view];
        content.extend(rows);

        let panel_style = Style::new()
            .column()
            .width(tc.width)
            .padding(Space::Px(tc.padding))
            .gap(Space::Px(tc.row_gap))
            .background(tc.background)
            .border(1.0, tc.border_color)
            .corner_radius(Radius::Px(tc.corner_radius));

        let shadow = ThemeContext::current_theme().shadow_preset(crate::ShadowLevel::Lg);
        let panel_style = panel_style.shadow(shadow.softness, shadow.color, shadow.offset);

        let mut panel = View::new().style(panel_style).children(content);

        {
            panel = panel.role(Role::Dialog).label(&self.title);
        }

        panel
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a shortcut label for inline display.
///
/// Renders a platform-aware keyboard shortcut string:
/// - macOS: "⌘S", "⇧⌘Z"
/// - Windows/Linux: "Ctrl+S", "Ctrl+Shift+Z"
pub fn shortcut_label(shortcut: &Shortcut) -> ShortcutLabel {
    ShortcutLabel::new(shortcut)
}

/// Creates a shortcut overlay panel showing all registered shortcuts.
///
/// Reads entries from a `ShortcutRegistry` and renders them as
/// action/shortcut rows in a dialog-like panel.
pub fn shortcut_overlay<T: Clone + Display>(registry: &ShortcutRegistry<T>) -> ShortcutOverlay {
    ShortcutOverlay::new(registry)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use lumina::Key;

    #[test]
    fn shortcut_label_save() {
        let sc = Shortcut::save();
        let view = shortcut_label(&sc).build();
        let text = &view.text_content().unwrap().text;
        assert!(text.contains('S'), "Should contain key letter S: {text}");
    }

    #[test]
    fn shortcut_label_multi_modifier() {
        let sc = Shortcut::redo();
        let view = shortcut_label(&sc).build();
        let text = &view.text_content().unwrap().text;
        assert!(text.contains('Z'), "Should contain key letter Z: {text}");
    }

    #[test]
    fn shortcut_label_key_only() {
        let sc = Shortcut::key_only(Key::F5);
        let view = shortcut_label(&sc).build();
        let text = &view.text_content().unwrap().text;
        assert!(text.contains("F5"), "Should contain F5: {text}");
    }

    #[test]
    fn shortcut_overlay_from_registry() {
        let mut registry = ShortcutRegistry::<String>::new();
        registry.register(Shortcut::save(), "Save".to_string());
        registry.register(Shortcut::copy(), "Copy".to_string());
        let _view = shortcut_overlay(&registry).build();
    }

    #[test]
    fn shortcut_overlay_custom_title() {
        let registry = ShortcutRegistry::<String>::new();
        let _view = shortcut_overlay(&registry).title("Help").build();
    }
}
