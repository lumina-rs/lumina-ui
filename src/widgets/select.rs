//! View-based select/dropdown widget for choosing from a list of options.
//!
//! Provides a `select()` function that creates a trigger button with a
//! dropdown list of options. Uses the overlay system for positioning.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::select;
//!
//! let view = select(&["Small", "Medium", "Large"], 1)
//!     .placeholder("Choose size")
//!     .build();
//! ```

use lumina::{AlignItems, Color, CursorStyle, JustifyContent, Position, Style, StyleOverride, Transition, View};

#[cfg(feature = "a11y")]
use lumina::Role;

use crate::theme::{FrostedTheme, ObsidianTheme, Theme};

// =============================================================================
// Theme Colors Snapshot
// =============================================================================

#[derive(Debug, Clone)]
struct SelectThemeColors {
    // Trigger button
    background: Color,
    border: Color,
    text: Color,
    placeholder: Color,
    hover_bg: Color,

    // Dropdown menu
    menu_bg: Color,
    menu_border: Color,
    menu_shadow: f32,
    menu_shadow_color: Color,
    item_hover: Color,
    selected_bg: Color,
    selected_text: Color,

    // Focus
    focus_border: Color,
    focus_ring: Color,

    // Dimensions
    height: f32,
    corner_radius: f32,
    border_width: f32,
    padding_horizontal: f32,
    font_size: f32,
    font_family: String,
    item_height: f32,
    item_padding: f32,
}

impl SelectThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        let ti = theme.text_input();
        let list = theme.list();

        Self {
            background: ti.background.unwrap_or(colors.background),
            border: ti.border_color.unwrap_or(colors.border),
            text: ti.text_color.unwrap_or(colors.text),
            placeholder: ti.placeholder_color.unwrap_or(colors.text_secondary),
            hover_bg: colors.hover_overlay,

            menu_bg: colors.surface,
            menu_border: colors.border,
            menu_shadow: 8.0,
            menu_shadow_color: Color::from_rgba(0.0, 0.0, 0.0, 0.15),
            item_hover: list.hover_background.unwrap_or(colors.hover_overlay),
            selected_bg: list.selected_background.unwrap_or(colors.primary),
            selected_text: list.selected_text.unwrap_or(Color::WHITE),

            focus_border: ti.focus_border_color.unwrap_or(colors.primary),
            focus_ring: colors.focus_ring,

            height: ti.height,
            corner_radius: ti.corner_radius,
            border_width: ti.border_width,
            padding_horizontal: ti.padding_horizontal,
            font_size: ti.font_size,
            font_family: theme.font_family().to_string(),
            item_height: list.item_height,
            item_padding: list.item_padding,
        }
    }
}

// =============================================================================
// Select Builder
// =============================================================================

/// A select/dropdown builder that creates a `View` when finalized.
///
/// Use `select(options, selected)` to create a builder, then configure
/// and call `.build()` to produce the `View`.
pub struct Select {
    options: Vec<String>,
    selected: Option<usize>,
    placeholder: String,
    disabled: bool,
    focused: bool,
    open: bool,
    colors: SelectThemeColors,
}

impl Select {
    fn new(options: Vec<String>, selected: Option<usize>) -> Self {
        let default_theme = FrostedTheme::new();
        Self {
            options,
            selected,
            placeholder: "Select...".to_string(),
            disabled: false,
            focused: false,
            open: false,
            colors: SelectThemeColors::from_theme(&default_theme),
        }
    }

    /// Sets the theme for this select.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = SelectThemeColors::from_theme(theme);
        self
    }

    /// Uses the dark (Obsidian) theme.
    pub fn dark(mut self) -> Self {
        self.colors = SelectThemeColors::from_theme(&ObsidianTheme::new());
        self
    }

    /// Sets the placeholder text shown when no option is selected.
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = text.into();
        self
    }

    /// Sets the disabled state.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the focused state (for focus ring visibility).
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Sets whether the dropdown is currently open (for static rendering).
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Builds the select `View`.
    ///
    /// This renders the trigger button. When used with the overlay system,
    /// wrap with `Dropdown::new()` for the popup behavior.
    pub fn build(self) -> View {
        let tc = &self.colors;

        // Display text
        let (display_text, text_color) = if let Some(idx) = self.selected {
            if idx < self.options.len() {
                (self.options[idx].clone(), tc.text)
            } else {
                (self.placeholder.clone(), tc.placeholder)
            }
        } else {
            (self.placeholder.clone(), tc.placeholder)
        };

        let text_color = if self.disabled {
            text_color.with_alpha(0.5)
        } else {
            text_color
        };

        // Text label
        let label_view = View::new()
            .text(&display_text)
            .font_size(tc.font_size)
            .line_height(tc.font_size * 1.4)
            .font_family(&tc.font_family)
            .text_color(text_color)
            .style(Style::new().flex_grow(1.0));

        // Chevron indicator
        let chevron_color = if self.disabled {
            tc.text.with_alpha(0.3)
        } else {
            tc.text.with_alpha(0.5)
        };
        let chevron = View::new()
            .text("\u{25BE}") // ▾ down-pointing triangle
            .font_size(tc.font_size)
            .text_color(chevron_color);

        // Trigger style
        let border_color = if self.focused && !self.disabled {
            tc.focus_border
        } else {
            tc.border
        };

        let bg = if self.disabled {
            tc.background.with_alpha(0.5)
        } else {
            tc.background
        };

        let mut trigger_style = Style::new()
            .height(tc.height)
            .row()
            .align(AlignItems::Center)
            .justify(JustifyContent::SpaceBetween)
            .padding_left(tc.padding_horizontal)
            .padding_right(tc.padding_horizontal)
            .background(bg)
            .border(tc.border_width, border_color)
            .corner_radius(tc.corner_radius);

        if !self.disabled {
            trigger_style = trigger_style.cursor(CursorStyle::Pointer);
        }

        let mut trigger = View::new()
            .style(trigger_style)
            .children(vec![label_view, chevron]);

        // Interactive styles
        if !self.disabled {
            trigger = trigger
                .hover_style(StyleOverride::new().background(tc.hover_bg))
                .transition(Transition::SNAPPY);
        }

        // Accessibility
        #[cfg(feature = "a11y")]
        {
            let a11y_label = if let Some(idx) = self.selected {
                if idx < self.options.len() {
                    format!("Select: {}", self.options[idx])
                } else {
                    "Select".to_string()
                }
            } else {
                "Select".to_string()
            };
            trigger = trigger
                .role(Role::Menu)
                .label(&a11y_label)
                .a11y_disabled(self.disabled);
        }

        // Focus ring
        if self.focused && !self.disabled {
            let offset = 2.0;
            let ring_style = Style::new()
                .position(Position::Absolute)
                .top(-offset)
                .left(-offset)
                .right(-offset)
                .bottom(-offset)
                .corner_radius(tc.corner_radius + offset)
                .border(3.0, tc.focus_ring)
                .background(Color::TRANSPARENT);

            #[cfg(feature = "a11y")]
            let ring = View::new().style(ring_style).a11y_hidden(true);

            #[cfg(not(feature = "a11y"))]
            let ring = View::new().style(ring_style);

            trigger = trigger.child(ring);
        }

        // If open, render menu below (for static/golden test rendering)
        if self.open && !self.disabled {
            let container_style = Style::new().column();
            let menu = self.build_menu();

            return View::new()
                .style(container_style)
                .children(vec![trigger, menu]);
        }

        trigger
    }

    /// Builds the dropdown menu view (for static rendering).
    fn build_menu(&self) -> View {
        let tc = &self.colors;
        let mut items: Vec<View> = Vec::with_capacity(self.options.len());

        for (i, option) in self.options.iter().enumerate() {
            let is_selected = self.selected == Some(i);

            let (item_bg, item_text) = if is_selected {
                (tc.selected_bg, tc.selected_text)
            } else {
                (Color::TRANSPARENT, tc.text)
            };

            let mut item_style = Style::new()
                .height(tc.item_height)
                .padding_left(tc.item_padding)
                .padding_right(tc.item_padding)
                .align(AlignItems::Center)
                .background(item_bg);

            if !is_selected {
                item_style = item_style.cursor(CursorStyle::Pointer);
            }

            let mut item = View::new()
                .style(item_style)
                .child(
                    View::new()
                        .text(option)
                        .font_size(tc.font_size)
                        .font_family(&tc.font_family)
                        .text_color(item_text),
                );

            if !is_selected {
                item = item
                    .hover_style(StyleOverride::new().background(tc.item_hover));
            }

            #[cfg(feature = "a11y")]
            {
                item = item
                    .role(Role::MenuItem)
                    .label(option);
            }

            items.push(item);
        }

        let menu_style = Style::new()
            .column()
            .background(tc.menu_bg)
            .border(tc.border_width, tc.menu_border)
            .corner_radius(tc.corner_radius)
            .shadow(tc.menu_shadow, tc.menu_shadow_color, [0.0, 4.0])
            .margin_top(4.0);

        #[cfg(feature = "a11y")]
        let menu = View::new()
            .style(menu_style)
            .children(items)
            .role(Role::List);

        #[cfg(not(feature = "a11y"))]
        let menu = View::new()
            .style(menu_style)
            .children(items);

        menu
    }
}

impl From<Select> for View {
    fn from(select: Select) -> Self {
        select.build()
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a select widget with the given options and selected index.
///
/// Pass `None` for the selected index to show the placeholder.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::select;
///
/// // With a selected option
/// let view = select(&["Small", "Medium", "Large"], Some(1)).build();
///
/// // With no selection (shows placeholder)
/// let view = select(&["Red", "Green", "Blue"], None)
///     .placeholder("Pick a color")
///     .build();
/// ```
pub fn select(options: &[&str], selected: Option<usize>) -> Select {
    Select::new(
        options.iter().map(|s| s.to_string()).collect(),
        selected,
    )
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ObsidianTheme;

    #[test]
    fn select_creates_view() {
        let view = select(&["A", "B", "C"], Some(0)).build();
        let _ = view.id();
    }

    #[test]
    fn select_no_selection() {
        let view = select(&["A", "B"], None).build();
        let _ = view.id();
    }

    #[test]
    fn select_with_placeholder() {
        let view = select(&["A", "B"], None)
            .placeholder("Choose...")
            .build();
        let _ = view.id();
    }

    #[test]
    fn select_disabled() {
        let view = select(&["A", "B"], Some(0))
            .disabled(true)
            .build();
        let _ = view.id();
    }

    #[test]
    fn select_focused() {
        let view = select(&["A", "B"], Some(1))
            .focused(true)
            .build();
        let _ = view.id();
    }

    #[test]
    fn select_open() {
        let view = select(&["Red", "Green", "Blue"], Some(1))
            .open(true)
            .build();
        let _ = view.id();
    }

    #[test]
    fn select_dark_theme() {
        let dark = ObsidianTheme::new();
        let view = select(&["A", "B"], Some(0))
            .theme(&dark)
            .build();
        let _ = view.id();
    }

    #[test]
    fn select_dark_convenience() {
        let view = select(&["A", "B"], Some(0)).dark().build();
        let _ = view.id();
    }

    #[test]
    fn select_converts_to_view() {
        let _view: View = select(&["X", "Y"], Some(0)).into();
    }

    #[test]
    fn select_out_of_bounds_shows_placeholder() {
        // Selected index beyond options should show placeholder
        let view = select(&["A", "B"], Some(99)).build();
        let _ = view.id();
    }
}
