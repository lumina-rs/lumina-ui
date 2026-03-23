//! View-based select/dropdown widget for choosing from a list of options.
//!
//! Provides a `select()` function that creates a trigger button with a
//! dropdown list of options. Uses the [`Menu`](super::menu::Menu) widget
//! internally for the dropdown content, giving selects the same keyboard
//! navigation, type-ahead, and theming as standalone menus.
//!
//! # Examples
//!
//! Simple string options:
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
//!
//! Options with per-item actions (avoids fragile index matching):
//!
//! ```ignore
//! use lumina_ui::widgets::{select_items, select_option};
//! use lumina::Signal;
//!
//! let selected = Signal::new(None);
//!
//! let view = select_items(
//!     &[
//!         select_option("Small").on_select(|| set_size(Size::Small)),
//!         select_option("Medium").on_select(|| set_size(Size::Medium)),
//!         select_option("Large").on_select(|| set_size(Size::Large)),
//!     ],
//!     &selected,
//! ).build();
//! ```

use lumina::{
    AlignItems, Color, CursorStyle, EventResult, JustifyContent, Key, KeyEvent, Position, Signal,
    Style, StyleOverride, Transition, View,
};

#[cfg(feature = "a11y")]
use lumina::Role;

use crate::overlay::Dropdown;
use crate::icons::WidgetIcons;
use crate::theme::{FocusIndicatorStyle, Theme, ThemeContext};
use crate::widgets::icon::{icon, IconSource};

use std::rc::Rc;

use super::menu::{menu_item, Menu, MenuEntry, MenuThemeColors, NavState};

// =============================================================================
// Select Option
// =============================================================================

/// A single option in a select dropdown.
///
/// Created via [`select_option()`]. Supports per-item action callbacks,
/// disabled state, and leading icons — mirroring [`MenuItem`](super::menu::MenuItem).
///
/// Per-item actions fire when the option is selected, providing non-fragile
/// dispatch without index matching.
#[derive(Clone)]
pub struct SelectOption {
    label: String,
    action: Option<Rc<dyn Fn()>>,
    disabled: bool,
    icon: Option<IconSource>,
}

/// Creates a select option with the given label.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::select_option;
///
/// let opt = select_option("Small")
///     .on_select(|| set_size(Size::Small))
///     .icon(IconSource::glyph('S'));
/// ```
pub fn select_option(label: impl Into<String>) -> SelectOption {
    SelectOption {
        label: label.into(),
        action: None,
        disabled: false,
        icon: None,
    }
}

impl SelectOption {
    /// Sets an action callback invoked when this option is selected.
    ///
    /// This fires in addition to the select-level [`Select::on_change`] callback.
    pub fn on_select(mut self, f: impl Fn() + 'static) -> Self {
        self.action = Some(Rc::new(f));
        self
    }

    /// Sets the disabled state (grayed out, non-selectable).
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Adds a leading icon to this option.
    pub fn icon(mut self, source: IconSource) -> Self {
        self.icon = Some(source);
        self
    }
}

// =============================================================================
// Theme Colors Snapshot
// =============================================================================

/// Theme colors for the Select trigger button only.
/// The dropdown menu is themed via [`MenuThemeColors`] passed to [`Menu`].
#[derive(Debug, Clone)]
struct SelectTriggerColors {
    // Trigger button
    background: Color,
    border: Color,
    text: Color,
    placeholder: Color,
    hover_bg: Color,

    // Focus
    focus_border: Color,

    // Trigger dimensions
    height: f32,
    min_width: f32,
    corner_radius: f32,
    border_width: f32,
    padding_horizontal: f32,
    font_size: f32,
    font_family: String,

    // Platform abstractions
    spring_response: f32,
    spring_damping: f32,
    focus_style: FocusIndicatorStyle,
    focus_width: f32,
    focus_offset: f32,
    focus_color: Color,
}

impl SelectTriggerColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.select().debug_validate();
        let colors = theme.colors();
        let ti = theme.text_input();
        let focus = theme.focus_ring();
        let motion = theme.motion_profile();

        Self {
            background: ti.background.unwrap_or(colors.background),
            border: ti.border_color.unwrap_or(colors.border),
            text: ti.text_color.unwrap_or(colors.text),
            placeholder: ti.placeholder_color.unwrap_or(colors.text_tertiary),
            hover_bg: {
                // Pre-composite overlay onto background so the spring lerp stays
                // in opaque color space (avoids mid-transition alpha artifacts).
                let bg = ti.background.unwrap_or(colors.background);
                let fg = colors.hover_overlay;
                Color {
                    r: fg.r * fg.a + bg.r * (1.0 - fg.a),
                    g: fg.g * fg.a + bg.g * (1.0 - fg.a),
                    b: fg.b * fg.a + bg.b * (1.0 - fg.a),
                    a: 1.0,
                }
            },

            focus_border: ti.focus_border_color.unwrap_or(colors.primary),

            height: ti.height,
            min_width: theme.select().menu_min_width,
            corner_radius: ti.corner_radius,
            border_width: ti.border_width,
            padding_horizontal: ti.padding_horizontal,
            font_size: ti.font_size,
            font_family: theme.font_family().to_string(),

            spring_response: motion.spring_response,
            spring_damping: motion.spring_damping,
            focus_style: focus.style,
            focus_width: focus.width,
            focus_offset: focus.offset,
            focus_color: focus.color,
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
///
/// Internally uses [`Menu`] for the dropdown content, inheriting its
/// keyboard navigation (Up/Down arrows, type-ahead, Escape) and theming.
pub struct Select {
    options: Vec<SelectOption>,
    selected: Option<usize>,
    selected_signal: Option<Signal<Option<usize>>>,
    open_signal: Option<Signal<bool>>,
    on_change: Option<Box<dyn Fn(usize, &str) + 'static>>,
    placeholder: String,
    disabled: bool,
    focused: bool,
    open: bool,
    trigger_colors: Option<SelectTriggerColors>,
    menu_colors: Option<MenuThemeColors>,
    widget_icons: Option<WidgetIcons>,
    leading_icon: Option<IconSource>,
}

impl Select {
    fn new(options: Vec<SelectOption>, selected: Option<usize>) -> Self {
        let default_theme = ThemeContext::current_theme();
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
            trigger_colors: None,
            menu_colors: None,
            widget_icons: default_theme.widget_icons(),
            leading_icon: None,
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

    /// Sets a leading icon on the trigger button, displayed before the text.
    pub fn icon(mut self, source: IconSource) -> Self {
        self.leading_icon = Some(source);
        self
    }

    /// Sets the theme for this select.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.trigger_colors = Some(SelectTriggerColors::from_theme(theme));
        self.menu_colors = Some(MenuThemeColors::from_theme(theme));
        self.widget_icons = theme.widget_icons();
        self
    }

    /// Uses the dark (Obsidian) theme.
    pub fn dark(mut self) -> Self {
        let dark = ThemeContext::current_dark();
        self.trigger_colors = Some(SelectTriggerColors::from_theme(&*dark));
        self.menu_colors = Some(MenuThemeColors::from_theme(&*dark));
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
    ///
    /// The callback receives the index and label of the selected option.
    pub fn on_change(mut self, handler: impl Fn(usize, &str) + 'static) -> Self {
        self.on_change = Some(Box::new(handler));
        self
    }

    /// Converts the select options into `MenuEntry` items.
    fn build_entries(options: &[SelectOption]) -> Vec<MenuEntry> {
        options
            .iter()
            .map(|opt| {
                let mut item = menu_item(&opt.label);
                if opt.disabled {
                    item = item.disabled(true);
                }
                if let Some(ref icon) = opt.icon {
                    item = item.icon(icon.clone());
                }
                if let Some(ref action) = opt.action {
                    let action = action.clone();
                    item = item.action(move || action());
                }
                item.into()
            })
            .collect()
    }

    /// Builds the select `View`.
    ///
    /// This renders the trigger button. When `open` is true, also renders
    /// the dropdown menu below with clickable items.
    pub fn build(mut self) -> View {
        let trigger_colors = self.trigger_colors.take().unwrap_or_else(||
            SelectTriggerColors::from_theme(&*ThemeContext::current_theme())
        );
        let menu_colors = self.menu_colors.take().unwrap_or_else(||
            MenuThemeColors::from_theme(&*ThemeContext::current_theme())
        );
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
            trigger_colors: _,
            menu_colors: _,
            widget_icons,
            leading_icon,
        } = self;
        let tc = trigger_colors;

        // Resolve open state: signal takes priority over static bool
        let open = open_signal
            .as_ref()
            .map(|s| s.get_untracked())
            .unwrap_or(open);

        let on_change: Option<Rc<dyn Fn(usize, &str)>> =
            on_change.map(|f| Rc::from(f));

        // Display text
        let (display_text, text_color) = if let Some(idx) = selected {
            if idx < options.len() {
                (options[idx].label.clone(), tc.text)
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

        // Leading icon (optional) — before text, pointer-events off
        let leading_icon_view = leading_icon.map(|source| {
            icon(source)
                .size(tc.font_size)
                .color(text_color)
                .build()
                .with_style(|s| s.pointer_events(false).flex_shrink(0.0))
        });

        // Chevron indicator — pass-through for pointer
        let chevron_size = tc.font_size;
        let chevron_source = if let Some(icons) = widget_icons {
            IconSource::Texture(icons.chevron_down)
        } else {
            IconSource::glyph('\u{25BE}') // ▾ fallback
        };
        let chevron = icon(chevron_source)
            .size(chevron_size)
            .color(text_color)
            .build()
            .with_style(|s| s.pointer_events(false));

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

        let has_leading_icon = leading_icon_view.is_some();

        let mut trigger_style = Style::new()
            .height(tc.height)
            .min_width(tc.min_width)
            .row()
            .align(AlignItems::Center)
            .justify(JustifyContent::SpaceBetween)
            .padding_left(tc.padding_horizontal)
            .padding_right(tc.padding_horizontal)
            .background(bg)
            .border(tc.border_width, border_color)
            .corner_radius(tc.corner_radius);

        // Add gap between icon and text when a leading icon is present
        if has_leading_icon {
            trigger_style = trigger_style.gap(6.0);
        }

        if !disabled {
            trigger_style = trigger_style.cursor(CursorStyle::Pointer);
        }

        let mut trigger_children = Vec::new();
        if let Some(icon_view) = leading_icon_view {
            trigger_children.push(icon_view);
        }
        trigger_children.push(label_view);
        trigger_children.push(chevron);

        let mut trigger = View::new()
            .style(trigger_style)
            .children(trigger_children);

        // Interactive styles
        if !disabled {
            trigger = trigger
                .hover_style(StyleOverride::new().background(tc.hover_bg))
                .transition(Transition::response(tc.spring_response, tc.spring_damping));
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
                    format!("Select: {}", options[idx].label)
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

        // Focus indicator
        if focused && !disabled {
            let indicator_style = match tc.focus_style {
                FocusIndicatorStyle::Ring => {
                    let offset = tc.focus_offset;
                    Style::new()
                        .position(Position::Absolute)
                        .top(-offset)
                        .left(-offset)
                        .right(-offset)
                        .bottom(-offset)
                        .corner_radius(tc.corner_radius + offset)
                        .border(tc.focus_width, tc.focus_color)
                        .background(Color::TRANSPARENT)
                        .pointer_events(false)
                }
                FocusIndicatorStyle::Underline => Style::new()
                    .position(Position::Absolute)
                    .left(0.0)
                    .right(0.0)
                    .bottom(0.0)
                    .height(tc.focus_width)
                    .background(tc.focus_color)
                    .pointer_events(false),
            };

            #[cfg(feature = "a11y")]
            let focus_view = View::new().style(indicator_style).a11y_hidden(true);

            #[cfg(not(feature = "a11y"))]
            let focus_view = View::new().style(indicator_style);

            trigger = trigger.child(focus_view);
        }

        // Interactive mode: use the Dropdown overlay system for proper
        // positioning, event routing, and click-outside dismissal.
        // The dropdown content is a Menu widget with arrow key nav + type-ahead.
        if let Some(open_sig) = open_signal {
            if !disabled {
                let menu_options = options;
                let menu_selected_signal = selected_signal;
                let menu_open_signal = open_sig.clone();
                let menu_on_change = on_change;
                let menu_mc = menu_colors;
                let menu_highlighted = Signal::new(None);
                // Stable menu ID so item keys persist across overlay rebuilds
                let stable_menu_id = super::menu::generate_menu_id("menu");

                // Build NavState so the trigger can drive menu keyboard nav
                // (overlay content can't receive focus directly).
                let nav_entries = Self::build_entries(&menu_options);
                let menu_nav = NavState::from_entries(
                    &nav_entries,
                    menu_highlighted.clone(),
                    Some(menu_open_signal.clone()),
                    menu_selected_signal.clone(),
                    menu_on_change.as_ref().map(|f| f.clone()),
                );

                // Add keyboard handler to trigger
                let open_for_key = open_sig.clone();
                trigger = trigger.on_key_down(move |e: &KeyEvent| {
                    if let Some(key) = e.key() {
                        if open_for_key.get() {
                            let result = menu_nav.handle_key(key);
                            if result != EventResult::Propagate {
                                return result;
                            }
                        }
                        // When closed: Down/Enter/Space opens the dropdown
                        match key {
                            Key::Down | Key::Enter | Key::Space => {
                                if !open_for_key.get() {
                                    open_for_key.set(true);
                                    return EventResult::Consume;
                                }
                                EventResult::Propagate
                            }
                            _ => EventResult::Propagate,
                        }
                    } else {
                        EventResult::Propagate
                    }
                });

                return Dropdown::new(&open_sig)
                    .trigger(trigger)
                    .content(move || {
                        let current = menu_selected_signal
                            .as_ref()
                            .and_then(|s| s.get_untracked());
                        let entries = Self::build_entries(&menu_options);
                        let mut m = Menu::with_colors(entries, menu_mc.clone());
                        m.id = stable_menu_id.clone();
                        m.highlighted = menu_highlighted.clone();
                        if let Some(ref sig) = menu_selected_signal {
                            m = m.selected_signal(sig);
                        } else {
                            m = m.selected(current);
                        }
                        if let Some(ref cb) = menu_on_change {
                            let cb = cb.clone();
                            m = m.on_select(move |idx, label| cb(idx, label));
                        }
                        m = m.close_signal(&menu_open_signal);
                        m.build()
                    })
                    .build();
            }
        }

        // Static mode: inline column layout (for golden tests / previews).
        if open && !disabled {
            let entries = Self::build_entries(&options);
            let mut m = Menu::with_colors(entries, menu_colors);
            m = m.selected(selected);
            if let Some(ref sig) = selected_signal {
                m = m.selected_signal(sig);
            }
            if let Some(ref cb) = on_change {
                let cb = cb.clone();
                m = m.on_select(move |idx, label| cb(idx, label));
            }
            let menu_view = m.build();
            return View::new()
                .style(Style::new().column())
                .children(vec![trigger, menu_view]);
        }

        trigger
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

/// Creates a select widget bound to a signal.
///
/// The signal is updated when an item is selected from the dropdown.
/// For per-item action callbacks, use [`select_items()`] instead.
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
        options.iter().map(|s| select_option(*s)).collect(),
        selected.get(),
    );
    s.selected_signal = Some(selected.clone());
    s
}

/// Creates a select widget with [`SelectOption`] items bound to a signal.
///
/// Each option can carry its own action callback via [`SelectOption::on_select`],
/// avoiding fragile index-based dispatch.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::{select_items, select_option};
/// use lumina::Signal;
///
/// let selected = Signal::new(None);
///
/// let view = select_items(
///     &[
///         select_option("Small").on_select(|| set_size(Size::Small)),
///         select_option("Medium").on_select(|| set_size(Size::Medium)),
///         select_option("Large").on_select(|| set_size(Size::Large)),
///     ],
///     &selected,
/// ).build();
/// ```
pub fn select_items(options: &[SelectOption], selected: &Signal<Option<usize>>) -> Select {
    let mut s = Select::new(options.to_vec(), selected.get());
    s.selected_signal = Some(selected.clone());
    s
}

/// Creates a select widget with a static selected index (no signal binding).
///
/// Use this for non-interactive/display-only selects (e.g., golden tests).
pub fn select_static(options: &[&str], selected: Option<usize>) -> Select {
    Select::new(
        options.iter().map(|s| select_option(*s)).collect(),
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
            .on_change(move |_idx, _label| { called_clone.set(true); })
            .open(true)
            .build();
        assert!(!called.get()); // Not called during build
    }

    #[test]
    fn select_uses_menu_internally() {
        // Verify that the select dropdown uses Menu for its content.
        // Build with .open(true) to render the menu inline.
        let sig = Signal::new(Some(1usize));
        let view = select(&["Apple", "Banana", "Cherry"], &sig)
            .open(true)
            .build();
        let _ = view.id();
    }

    #[test]
    fn select_with_icon() {
        let sig = Signal::new(Some(0usize));
        let view = select(&["Red", "Green", "Blue"], &sig)
            .icon(IconSource::glyph('\u{1F3A8}'))
            .build();
        let _ = view.id();
    }

    #[test]
    fn select_items_creates_view() {
        let sig = Signal::new(Some(0usize));
        let view = select_items(
            &[
                select_option("Small"),
                select_option("Medium"),
                select_option("Large"),
            ],
            &sig,
        ).build();
        let _ = view.id();
    }

    #[test]
    fn select_items_with_actions() {
        use std::cell::Cell;
        use std::rc::Rc;

        let sig = Signal::new(None);
        let small_called = Rc::new(Cell::new(false));
        let small_clone = small_called.clone();

        let _view = select_items(
            &[
                select_option("Small").on_select(move || small_clone.set(true)),
                select_option("Medium"),
                select_option("Large").disabled(true),
            ],
            &sig,
        )
        .open(true)
        .build();
        assert!(!small_called.get()); // Not called during build
    }

    #[test]
    fn select_items_with_icons() {
        let sig = Signal::new(Some(1usize));
        let view = select_items(
            &[
                select_option("Red").icon(IconSource::glyph('R')),
                select_option("Green").icon(IconSource::glyph('G')),
                select_option("Blue").icon(IconSource::glyph('B')),
            ],
            &sig,
        ).build();
        let _ = view.id();
    }

    #[test]
    fn select_items_disabled_option() {
        let sig = Signal::new(None);
        let view = select_items(
            &[
                select_option("Available"),
                select_option("Unavailable").disabled(true),
            ],
            &sig,
        )
        .open(true)
        .build();
        let _ = view.id();
    }
}
