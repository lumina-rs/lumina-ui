//! View-based select/dropdown widget for choosing from a list of options.
//!
//! Provides a `select()` function that creates a trigger button with a
//! dropdown list of options. Uses the overlay system for positioning.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::select;
//! use lumina::Signal;
//!
//! let selected = Signal::new(Some(1usize));
//!
//! let view = select(&["Small", "Medium", "Large"], &selected)
//!     .placeholder("Choose size")
//!     .build();
//! ```

use lumina::{AlignItems, Color, CursorStyle, EventResult, JustifyContent, Overflow, PointerEvent, Position, Signal, Style, StyleOverride, Transition, View};

#[cfg(feature = "a11y")]
use lumina::Role;

use crate::overlay::Dropdown;
use crate::icons::WidgetIcons;
use crate::theme::{FrostedTheme, ObsidianTheme, Theme};
use crate::widgets::icon::{icon, IconSource};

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
    menu_corner_radius: f32,
    menu_border_width: f32,
    menu_padding: f32,
    menu_min_width: f32,
    menu_shadow: f32,
    menu_shadow_color: Color,
    item_hover: Color,
    selected_bg: Color,
    selected_text: Color,
    item_radius: f32,
    highlight_inset: f32,

    // Focus
    focus_border: Color,
    focus_ring: Color,

    // Trigger dimensions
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
        let sel = theme.select();

        Self {
            background: ti.background.unwrap_or(colors.background),
            border: ti.border_color.unwrap_or(colors.border),
            text: ti.text_color.unwrap_or(colors.text),
            placeholder: ti.placeholder_color.unwrap_or(colors.text_secondary),
            hover_bg: colors.hover_overlay,

            menu_bg: sel.menu_background.unwrap_or(colors.surface),
            menu_border: sel.menu_border_color.unwrap_or(colors.border),
            menu_corner_radius: sel.menu_corner_radius,
            menu_border_width: sel.menu_border_width,
            menu_padding: sel.menu_padding,
            menu_min_width: sel.menu_min_width,
            menu_shadow: sel.menu_shadow,
            menu_shadow_color: sel.menu_shadow_color,
            item_hover: list.hover_background.unwrap_or(colors.hover_overlay),
            selected_bg: list.selected_background.unwrap_or(colors.primary),
            selected_text: list.selected_text.unwrap_or(Color::WHITE),
            item_radius: list.item_radius,
            highlight_inset: list.highlight_inset,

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
    selected_signal: Option<Signal<Option<usize>>>,
    open_signal: Option<Signal<bool>>,
    on_change: Option<Box<dyn Fn(usize) + 'static>>,
    placeholder: String,
    disabled: bool,
    focused: bool,
    open: bool,
    colors: SelectThemeColors,
    widget_icons: Option<WidgetIcons>,
}

impl Select {
    fn new(options: Vec<String>, selected: Option<usize>) -> Self {
        let default_theme = FrostedTheme::new();
        Self {
            options,
            selected,
            selected_signal: None,
            open_signal: None,
            on_change: None,
            placeholder: "Select...".to_string(),
            disabled: false,
            focused: false,
            open: false,
            colors: SelectThemeColors::from_theme(&default_theme),
            widget_icons: None,
        }
    }

    /// Sets pre-loaded SVG icons for widget chrome.
    ///
    /// When set, uses crisp SVG-based chevrons instead of Unicode glyphs.
    /// Load icons via [`WidgetIcons::load()`] at application startup.
    pub fn icons(mut self, icons: WidgetIcons) -> Self {
        self.widget_icons = Some(icons);
        self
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

    /// Binds a signal that controls the open/closed state of the dropdown.
    ///
    /// When set, clicking the trigger toggles the signal, and selecting an
    /// item closes the dropdown automatically.
    pub fn open_signal(mut self, signal: &Signal<bool>) -> Self {
        self.open_signal = Some(signal.clone());
        self
    }

    /// Sets a callback for when a menu item is selected.
    pub fn on_change(mut self, handler: impl Fn(usize) + 'static) -> Self {
        self.on_change = Some(Box::new(handler));
        self
    }

    /// Builds the select `View`.
    ///
    /// This renders the trigger button. When `open` is true, also renders
    /// the dropdown menu below with clickable items.
    pub fn build(self) -> View {
        let Self {
            options,
            selected,
            selected_signal,
            open_signal,
            on_change,
            placeholder,
            disabled,
            focused,
            open,
            colors: tc,
            widget_icons,
        } = self;

        // Resolve open state: signal takes priority over static bool
        let open = open_signal
            .as_ref()
            .map(|s| s.get_untracked())
            .unwrap_or(open);

        let on_change: Option<std::rc::Rc<dyn Fn(usize)>> =
            on_change.map(|f| std::rc::Rc::from(f));

        // Display text
        let (display_text, text_color) = if let Some(idx) = selected {
            if idx < options.len() {
                (options[idx].clone(), tc.text)
            } else {
                (placeholder.clone(), tc.placeholder)
            }
        } else {
            (placeholder, tc.placeholder)
        };

        let text_color = if disabled {
            text_color.with_alpha(0.5)
        } else {
            text_color
        };

        // Text label (pointer_events off so trigger container gets hover/cursor)
        let label_view = View::new()
            .text(&display_text)
            .font_size(tc.font_size)
            .line_height(tc.font_size * 1.4)
            .font_family(&tc.font_family)
            .text_color(text_color)
            .style(Style::new().flex_grow(1.0).pointer_events(false));

        // Chevron indicator — visually prominent, pass-through for pointer
        let chevron_size = tc.font_size + 4.0;
        let chevron_source = if let Some(icons) = widget_icons {
            IconSource::Texture(icons.chevron_down)
        } else {
            IconSource::glyph('\u{25BE}') // ▾ fallback
        };
        let chevron = icon(chevron_source)
            .size(chevron_size)
            .color(text_color)
            .build()
            .with_style(|s| s
                .size(44.0, 44.0)
                .pointer_events(false));

        // Trigger style
        let border_color = if focused && !disabled {
            tc.focus_border
        } else {
            tc.border
        };

        let bg = if disabled {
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

        if !disabled {
            trigger_style = trigger_style.cursor(CursorStyle::Pointer);
        }

        let mut trigger = View::new()
            .style(trigger_style)
            .children(vec![label_view, chevron]);

        // Interactive styles
        if !disabled {
            trigger = trigger
                .hover_style(StyleOverride::new().background(tc.hover_bg))
                .transition(Transition::SNAPPY);
        }

        // Focusable
        if !disabled {
            trigger = trigger.focusable(true).tab_index(0);
        }

        // Accessibility
        #[cfg(feature = "a11y")]
        {
            let a11y_label = if let Some(idx) = selected {
                if idx < options.len() {
                    format!("Select: {}", options[idx])
                } else {
                    "Select".to_string()
                }
            } else {
                "Select".to_string()
            };
            trigger = trigger
                .role(Role::Menu)
                .label(&a11y_label)
                .a11y_disabled(disabled);
        }

        // Focus ring
        if focused && !disabled {
            let offset = 2.0;
            let ring_style = Style::new()
                .position(Position::Absolute)
                .top(-offset)
                .left(-offset)
                .right(-offset)
                .bottom(-offset)
                .corner_radius(tc.corner_radius + offset)
                .border(3.0, tc.focus_ring)
                .background(Color::TRANSPARENT)
                .pointer_events(false);

            #[cfg(feature = "a11y")]
            let ring = View::new().style(ring_style).a11y_hidden(true);

            #[cfg(not(feature = "a11y"))]
            let ring = View::new().style(ring_style);

            trigger = trigger.child(ring);
        }

        // Interactive mode: use the Dropdown overlay system for proper
        // positioning, event routing, and click-outside dismissal.
        if let Some(open_sig) = open_signal {
            if !disabled {
                let menu_options = options;
                let menu_selected_signal = selected_signal;
                let menu_open_signal = open_sig.clone();
                let menu_on_change = on_change;
                let menu_tc = tc;

                return Dropdown::new(&open_sig)
                    .trigger(trigger)
                    .content(move || {
                        let current = menu_selected_signal
                            .as_ref()
                            .and_then(|s| s.get_untracked());
                        build_menu(
                            &menu_options,
                            current,
                            &menu_selected_signal,
                            &Some(menu_open_signal.clone()),
                            &menu_on_change,
                            &menu_tc,
                        )
                    })
                    .build();
            }
        }

        // Static mode: inline column layout (for golden tests / previews).
        if open && !disabled {
            let menu = build_menu(&options, selected, &selected_signal, &None, &on_change, &tc);
            return View::new()
                .style(Style::new().column())
                .children(vec![trigger, menu]);
        }

        trigger
    }
}

/// Builds the dropdown menu view with clickable items.
fn build_menu(
    options: &[String],
    selected: Option<usize>,
    selected_signal: &Option<Signal<Option<usize>>>,
    open_signal: &Option<Signal<bool>>,
    on_change: &Option<std::rc::Rc<dyn Fn(usize)>>,
    tc: &SelectThemeColors,
) -> View {
    let mut items: Vec<View> = Vec::with_capacity(options.len());
    let last_idx = options.len().saturating_sub(1);
    let inset = tc.highlight_inset;
    // Inner radius for full-bleed first/last items to match the menu container
    let menu_inner_radius = (tc.menu_corner_radius - tc.menu_border_width).max(0.0);

    for (i, option) in options.iter().enumerate() {
        let is_selected = selected == Some(i);
        let is_first = i == 0;
        let is_last = i == last_idx;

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
            .background(item_bg)
            .cursor(CursorStyle::Pointer);

        if inset > 0.0 {
            // Inset mode: highlight pill is inset from menu edges (Apple-style).
            // All items use item_radius; no first/last special-casing needed.
            item_style = item_style
                .margin_left(inset)
                .margin_right(inset)
                .corner_radius(tc.item_radius);
        } else {
            // Full-bleed mode: items span the full menu width.
            // First/last items conform to the menu's inner corner radius.
            // corner_radii order: [top-left, top-right, bottom-right, bottom-left]
            let r = tc.item_radius;
            if is_first && is_last {
                item_style = item_style.corner_radii([menu_inner_radius; 4]);
            } else if is_first {
                let top = menu_inner_radius.max(r);
                item_style = item_style.corner_radii([top, top, r, r]);
            } else if is_last {
                let bot = menu_inner_radius.max(r);
                item_style = item_style.corner_radii([r, r, bot, bot]);
            } else if r > 0.0 {
                item_style = item_style.corner_radius(r);
            }
        }

        if is_selected {
            item_style = item_style.cursor(CursorStyle::Default);
        }

        let mut item = View::new()
            .style(item_style)
            .text(option)
            .font_size(tc.font_size)
            .font_family(&tc.font_family)
            .text_color(item_text);

        if !is_selected {
            item = item
                .hover_style(
                    StyleOverride::new()
                        .background(tc.item_hover),
                );
        }

        // Click handler for item selection
        {
            let sig = selected_signal.clone();
            let open = open_signal.clone();
            let cb = on_change.clone();
            item = item.on_click(move |_: &PointerEvent| {
                if let Some(ref s) = sig {
                    s.set(Some(i));
                }
                if let Some(ref o) = open {
                    o.set(false);
                }
                if let Some(ref f) = cb {
                    f(i);
                }
                EventResult::Consume
            });
        }

        #[cfg(feature = "a11y")]
        {
            item = item
                .role(Role::MenuItem)
                .label(option);
        }

        items.push(item);
    }

    let mut menu_style = Style::new()
        .column()
        .min_width(tc.menu_min_width)
        .background(tc.menu_bg)
        .border(tc.menu_border_width, tc.menu_border)
        .corner_radius(tc.menu_corner_radius)
        .overflow(Overflow::Hidden)
        .shadow(tc.menu_shadow, tc.menu_shadow_color, [0.0, 4.0]);

    if tc.menu_padding > 0.0 {
        menu_style = menu_style
            .padding_top(tc.menu_padding)
            .padding_bottom(tc.menu_padding);
    }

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

impl From<Select> for View {
    fn from(select: Select) -> Self {
        select.build()
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a select widget bound to a signal.
///
/// The signal is updated when an item is selected from the dropdown.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::select;
/// use lumina::Signal;
///
/// let selected = Signal::new(Some(1usize));
///
/// let view = select(&["Small", "Medium", "Large"], &selected).build();
/// ```
pub fn select(options: &[&str], selected: &Signal<Option<usize>>) -> Select {
    let mut s = Select::new(
        options.iter().map(|s| s.to_string()).collect(),
        selected.get_untracked(),
    );
    s.selected_signal = Some(selected.clone());
    s
}

/// Creates a select widget with a static selected index (no signal binding).
///
/// Use this for non-interactive/display-only selects (e.g., golden tests).
pub fn select_static(options: &[&str], selected: Option<usize>) -> Select {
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
        let sig = Signal::new(Some(0usize));
        let view = select(&["A", "B", "C"], &sig).build();
        let _ = view.id();
    }

    #[test]
    fn select_no_selection() {
        let sig = Signal::new(None);
        let view = select(&["A", "B"], &sig).build();
        let _ = view.id();
    }

    #[test]
    fn select_with_placeholder() {
        let sig = Signal::new(None);
        let view = select(&["A", "B"], &sig)
            .placeholder("Choose...")
            .build();
        let _ = view.id();
    }

    #[test]
    fn select_disabled() {
        let sig = Signal::new(Some(0usize));
        let view = select(&["A", "B"], &sig)
            .disabled(true)
            .build();
        let _ = view.id();
    }

    #[test]
    fn select_focused() {
        let sig = Signal::new(Some(1usize));
        let view = select(&["A", "B"], &sig)
            .focused(true)
            .build();
        let _ = view.id();
    }

    #[test]
    fn select_open() {
        let sig = Signal::new(Some(1usize));
        let view = select(&["Red", "Green", "Blue"], &sig)
            .open(true)
            .build();
        let _ = view.id();
    }

    #[test]
    fn select_dark_theme() {
        let dark = ObsidianTheme::new();
        let sig = Signal::new(Some(0usize));
        let view = select(&["A", "B"], &sig)
            .theme(&dark)
            .build();
        let _ = view.id();
    }

    #[test]
    fn select_dark_convenience() {
        let sig = Signal::new(Some(0usize));
        let view = select(&["A", "B"], &sig).dark().build();
        let _ = view.id();
    }

    #[test]
    fn select_converts_to_view() {
        let sig = Signal::new(Some(0usize));
        let _view: View = select(&["X", "Y"], &sig).into();
    }

    #[test]
    fn select_out_of_bounds_shows_placeholder() {
        let sig = Signal::new(Some(99usize));
        let view = select(&["A", "B"], &sig).build();
        let _ = view.id();
    }

    #[test]
    fn select_static_creates_view() {
        let view = select_static(&["A", "B", "C"], Some(0)).build();
        let _ = view.id();
    }

    #[test]
    fn select_on_change_callback() {
        use std::cell::Cell;
        use std::rc::Rc;

        let sig = Signal::new(None);
        let called = Rc::new(Cell::new(false));
        let called_clone = called.clone();
        let _view = select(&["A", "B"], &sig)
            .on_change(move |_idx| { called_clone.set(true); })
            .open(true)
            .build();
        assert!(!called.get()); // Not called during build
    }
}
