//! An icon that opens a menu.
//!
//! The one trigger the crate did not have. A [`select`](super::select) opens a
//! menu but always shows its value, and a [`icon_button`](super::icon_button)
//! is an icon with an action — a bar that is out of room needs an icon with a
//! *choice* behind it.

use lumina::a11y::HasPopup;
use lumina::{
    AlignItems, Color, CursorStyle, EventResult, JustifyContent, Key, KeyEvent, Style,
    StyleOverride, View,
};
use lumina::{Radius, Role};

use crate::icons::WidgetIcons;
use crate::overlay::{Dropdown, Tooltip};
use crate::theme::{
    ControlSize, ControlSizeSet, FocusIndicatorStyle, Theme, ThemeContext, current_control_size,
};
use crate::widgets::icon::{IconSource, icon};

use super::menu::{Menu, MenuEntry, MenuThemeColors, NavState, cached_highlight, cached_open};

/// The icon size an `icon_button` draws at, and so the one a standalone menu
/// button matches.
const DEFAULT_ICON_SIZE: f32 = 24.0;

/// How a menu button's face is dressed, resolved from one theme.
///
/// Both dresses are computed so `theme()` and [`in_toolbar`](MenuButton::in_toolbar)
/// compose in either order, as a select's trigger dresses do.
struct ButtonDresses {
    standalone: ButtonFace,
    toolbar: ButtonFace,
}

impl ButtonDresses {
    fn from_theme(theme: &dyn Theme) -> Self {
        Self {
            standalone: ButtonFace::standalone(theme),
            toolbar: ButtonFace::for_toolbar(theme),
        }
    }

    fn wear(self, in_toolbar: bool) -> ButtonFace {
        if in_toolbar {
            self.toolbar
        } else {
            self.standalone
        }
    }
}

/// The square the icon sits in, and how it answers the pointer.
struct ButtonFace {
    size: f32,
    radius: f32,
    icon_size: f32,
    icon_color: Color,
    disabled_color: Color,
    hover_bg: Color,
    /// The fill while the menu is open, so the button reads as the source of
    /// what is on screen above it.
    open_bg: Color,
    /// `None` where the surrounding buttons have no pressed state: a menu
    /// button in a toolbar sits among icon items that do not take one, and
    /// one button flashing alone reads as a different kind of control.
    press_bg: Option<Color>,
    focus_style: FocusIndicatorStyle,
    focus_width: f32,
    focus_offset: f32,
    focus_color: Color,
    button_height: f32,
    density_scale: f32,
    sizes: ControlSizeSet,
}

impl ButtonFace {
    fn standalone(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        let focus = theme.focus_ring();
        let button = theme.button();
        // The proportions of an `icon_button`: an icon in a square padded by
        // a quarter of its size.
        let icon_size = DEFAULT_ICON_SIZE;
        let size = icon_size + (icon_size * 0.25).max(4.0) * 2.0;
        Self {
            size,
            radius: size * 0.25,
            icon_size,
            icon_color: colors.text,
            disabled_color: colors.text_tertiary,
            hover_bg: colors.hover_overlay,
            open_bg: colors.press_overlay,
            press_bg: Some(colors.press_overlay),
            focus_style: focus.style,
            focus_width: focus.width,
            focus_offset: focus.offset,
            focus_color: focus.color,
            button_height: button.height,
            density_scale: theme.density().scale,
            sizes: ControlSizeSet::from_theme(theme, button.text),
        }
    }

    fn for_toolbar(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        let tb = theme.toolbar();
        let focus = theme.focus_ring();
        let button = theme.button();
        Self {
            size: tb.height - super::toolbar::ITEM_INSET * 2.0,
            radius: tb.item_radius,
            icon_size: tb.icon_size,
            icon_color: colors.text,
            disabled_color: colors.text_tertiary,
            hover_bg: colors.hover_overlay,
            open_bg: tb.active_background.unwrap_or(colors.hover_overlay),
            press_bg: None,
            focus_style: focus.style,
            focus_width: focus.width,
            focus_offset: focus.offset,
            focus_color: focus.color,
            button_height: button.height,
            density_scale: theme.density().scale,
            sizes: ControlSizeSet::from_theme(theme, button.text),
        }
    }
}

/// An icon button that opens a menu. Build it with [`menu_button`].
pub struct MenuButton {
    icon: IconSource,
    label: String,
    entries: Vec<MenuEntry>,
    tooltip: Option<String>,
    disabled: bool,
    in_toolbar: bool,
    size: Option<ControlSize>,
    dresses: Option<ButtonDresses>,
    menu_colors: Option<MenuThemeColors>,
    widget_icons: Option<WidgetIcons>,
}

/// An icon that opens a menu, labelled for those who cannot see the icon.
///
/// The label names the choice the menu offers ("Theme"), not the act of
/// opening it, and it is both the accessible name and the default tooltip.
///
/// ```ignore
/// menu_button(icons.palette, "Theme")
///     .entries(vec![
///         menu_item("Frosted").checked(current == 0).action(pick(0)).into(),
///         menu_item("Obsidian").checked(current == 1).action(pick(1)).into(),
///     ])
///     .build()
/// ```
///
/// A menu button owns whether its menu is open, keyed by the menu's stable
/// id, so the caller holds no signal and a rebuild underneath an open menu
/// does not shut it.
pub fn menu_button(source: IconSource, label: impl Into<String>) -> MenuButton {
    MenuButton {
        icon: source,
        label: label.into(),
        entries: Vec::new(),
        tooltip: None,
        disabled: false,
        in_toolbar: false,
        size: None,
        dresses: None,
        menu_colors: None,
        widget_icons: ThemeContext::current_theme().widget_icons(),
    }
}

impl MenuButton {
    /// Sets what the menu holds.
    ///
    /// Mark the current choice with [`MenuItem::checked`](super::MenuItem::checked)
    /// on every row rather than only the chosen one, or the labels of a
    /// picker's rows do not line up.
    pub fn entries(mut self, entries: Vec<MenuEntry>) -> Self {
        self.entries = entries;
        self
    }

    /// Sets tooltip text that differs from the label, e.g. to add a shortcut.
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// Dresses the button as a toolbar item: the bar's button size, radius
    /// and icon size, so it sits in the same rhythm as the bar's icons.
    pub fn in_toolbar(mut self) -> Self {
        self.in_toolbar = true;
        self
    }

    /// Overrides the ambient [`ControlSize`] for standalone menu buttons.
    ///
    /// [`in_toolbar`](Self::in_toolbar) menu buttons size directly to the
    /// toolbar height.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = Some(size);
        self
    }

    /// Greys the button out and stops it opening.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the theme for the button and its menu.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.dresses = Some(ButtonDresses::from_theme(theme));
        self.menu_colors = Some(MenuThemeColors::from_theme(theme));
        self.widget_icons = theme.widget_icons();
        self
    }

    /// Sets the SVG icon set the menu draws its checkmarks and arrows with.
    pub fn icons(mut self, icons: WidgetIcons) -> Self {
        self.widget_icons = Some(icons);
        self
    }

    /// Builds the button.
    ///
    /// The result is two nested views: an outer one carrying the tooltip and
    /// the trigger inside it carrying the menu. Each of those is one key and
    /// one overlay registration, and a view holds one of each — written onto
    /// the same view they erase one another, leaving a button that either
    /// has no tooltip or opens nothing.
    pub fn build(self) -> View {
        let theme = ThemeContext::current_theme();
        let mut face = self
            .dresses
            .unwrap_or_else(|| ButtonDresses::from_theme(&*theme))
            .wear(self.in_toolbar);
        if !self.in_toolbar {
            let cs = self.size.unwrap_or_else(current_control_size);
            if cs != ControlSize::Regular {
                let resolved = face.sizes.get(cs);
                let box_size = resolved.metrics.resolve_row_height(
                    face.button_height,
                    resolved.font,
                    face.density_scale,
                );
                face.size = box_size;
                face.radius = box_size * 0.25;
                face.icon_size = (box_size * 0.55).round().max(12.0);
            }
        }
        let menu_colors = self
            .menu_colors
            .unwrap_or_else(|| MenuThemeColors::from_theme(&*theme));

        let menu_id = if self.label.is_empty() {
            super::claim_scoped_key("__menu_btn", None)
        } else {
            super::claim_scoped_key(&format!("__menu_btn_{}", self.label), None)
        };
        let open_signal = cached_open(&menu_id);
        let open = open_signal.get();
        let disabled = self.disabled;

        let color = if disabled {
            face.disabled_color
        } else {
            face.icon_color
        };
        let icon_view = icon(self.icon).size(face.icon_size).color(color).build();

        let mut style = Style::new()
            .width(face.size)
            .height(face.size)
            .justify(JustifyContent::Center)
            .align(AlignItems::Center)
            .corner_radius(Radius::Px(face.radius));
        if open {
            style = style.background(face.open_bg);
        }
        if !disabled {
            style = style.cursor(CursorStyle::Pointer);
        }

        let mut trigger = View::new()
            .key(format!("{menu_id}-trigger"))
            .style(style)
            .animate_style_changes()
            .child(icon_view);
        trigger = trigger
            .role(Role::Button)
            .label(&self.label)
            .a11y_expanded(open)
            .a11y_has_popup(HasPopup::Menu)
            .a11y_disabled(disabled);

        if disabled {
            return View::new().child(trigger.focusable(false));
        }

        trigger = super::focus::focus_on_itself(
            trigger
                .focusable(true)
                .hover_style(StyleOverride::new().background(face.hover_bg)),
            face.focus_style,
            face.focus_width,
            face.focus_color,
            face.focus_offset,
        );
        if let Some(press) = face.press_bg {
            trigger = trigger.pressed_style(StyleOverride::new().background(press));
        }

        let highlighted = cached_highlight(&menu_id);
        let nav = NavState::from_entries(
            &self.entries,
            highlighted.clone(),
            Some(open_signal.clone()),
            None,
            None,
        );
        let open_for_key = open_signal.clone();
        trigger = trigger.on_key_down(move |event: &KeyEvent| {
            let Some(key) = event.key() else {
                return EventResult::Propagate;
            };
            if open_for_key.get() {
                let result = nav.handle_key(key);
                if result != EventResult::Propagate {
                    return result;
                }
            }
            match key {
                Key::Down | Key::Enter | Key::Space if !open_for_key.get() => {
                    open_for_key.set(true);
                    EventResult::Consume
                }
                _ => EventResult::Propagate,
            }
        });

        let entries = self.entries;
        let content_open = open_signal.clone();
        let content_id = menu_id.clone();
        let content_icons = self.widget_icons;
        let inner = Dropdown::new(&open_signal)
            .key(format!("{menu_id}::menu"))
            .trigger(trigger)
            .content(move || {
                let mut menu = Menu::with_colors(entries.clone(), menu_colors.clone())
                    .stable_id(content_id.clone())
                    .stable_highlighted(highlighted.clone())
                    .close_signal(&content_open);
                if let Some(icons) = content_icons {
                    menu = menu.icons(icons);
                }
                menu.build()
            })
            .build();

        // The tooltip goes on a view of its own, and stands down while the
        // menu is open: a tip explaining the button under a menu the button
        // just opened is noise over the answer.
        let outer = View::new().child(inner);
        if open {
            outer.key(format!("{menu_id}::tip"))
        } else {
            let text = self.tooltip.unwrap_or(self.label);
            Tooltip::new(text)
                .key(format!("{menu_id}::tip"))
                .trigger(outer)
                .build()
        }
    }
}

impl From<MenuButton> for View {
    fn from(button: MenuButton) -> Self {
        button.build()
    }
}
