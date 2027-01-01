//! View-based select/dropdown widget for choosing from a list of options.
//!
//! Provides a `select()` function that creates a trigger button with a
//! dropdown list of options. Uses the [`Menu`](super::menu::Menu) widget
//! internally for the dropdown content, giving selects the same keyboard
//! navigation, type-ahead, and theming as standalone menus.
//!
//! Interaction is state-by-construction: [`select`] and [`select_items`] take
//! both the `selected` and `open` signals at construction, so a dropdown that
//! never opens is a compile error rather than a silently inert trigger.
//! [`select_static`] renders a display-only trigger from a fixed index for
//! visual tests and previews.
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
//! let open = Signal::new(false);  // persistent, on app state
//!
//! let view = select(&["Small", "Medium", "Large"], &selected, &open)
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
//! let open = Signal::new(false);
//!
//! let view = select_items(
//!     &[
//!         select_option("Small").on_select(|| set_size(Size::Small)),
//!         select_option("Medium").on_select(|| set_size(Size::Medium)),
//!         select_option("Large").on_select(|| set_size(Size::Large)),
//!     ],
//!     &selected,
//!     &open,
//! ).build();
//! ```

use lumina::{
    AlignItems, Color, CursorStyle, EventResult, JustifyContent, Key, KeyEvent, Overflow, Radius,
    Signal, Space, Style, StyleOverride, View,
};

use lumina::Role;

use super::focus::focus_on_itself_with;
use crate::icons::WidgetIcons;
use crate::overlay::Dropdown;
use crate::theme::{
    ControlSize, ControlSizeSet, FocusIndicatorStyle, Gloss, StyledText, TextMetrics, TextTier,
    Theme, ThemeContext, current_control_size,
};
use crate::widgets::icon::{IconSource, icon};
use crate::widgets::validation::ValidationResult;

use std::rc::Rc;

use super::menu::{Menu, MenuEntry, MenuThemeColors, NavState, menu_item};

// =============================================================================
// Select State
// =============================================================================

/// Persistent state for a [`select_with_state`] or [`select_items_with_state`]
/// widget, bundling the selected index and dropdown open state into one handle.
///
/// Store on app state so both signals survive rebuilds. Use [`sync`](Self::sync)
/// during reactive rebuilds to reconcile with an external model without
/// triggering redundant writes.
#[derive(Clone)]
pub struct SelectState {
    selected: Signal<Option<usize>>,
    open: Signal<bool>,
}

impl SelectState {
    /// Creates a new select state with the given initial selection and a closed dropdown.
    pub fn new(initial: Option<usize>) -> Self {
        Self {
            selected: Signal::new(initial),
            open: Signal::new(false),
        }
    }

    /// Returns a clone of the reactive selected-index signal.
    pub fn selected_signal(&self) -> Signal<Option<usize>> {
        self.selected.clone()
    }

    /// Returns a clone of the reactive dropdown-open signal.
    pub fn open_signal(&self) -> Signal<bool> {
        self.open.clone()
    }

    /// Returns the currently selected option index, tracking this read reactively.
    pub fn get(&self) -> Option<usize> {
        self.selected.get()
    }

    /// Returns the currently selected option index without establishing reactive tracking.
    pub fn get_untracked(&self) -> Option<usize> {
        self.selected.get_untracked()
    }

    /// Sets the selected option index.
    pub fn set(&self, selected: Option<usize>) {
        self.selected.set(selected);
    }

    /// Synchronizes the selected index with an external source, doing nothing
    /// if the stored value already equals `selected`.
    pub fn sync(&self, selected: Option<usize>) {
        if self.selected.get_untracked() == selected {
            return;
        }
        self.selected.set(selected);
    }

    /// Returns whether the dropdown is currently open, tracking this read reactively.
    pub fn is_open(&self) -> bool {
        self.open.get()
    }

    /// Sets whether the dropdown is open.
    pub fn set_open(&self, open: bool) {
        self.open.set(open);
    }

    /// Closes the dropdown.
    pub fn close(&self) {
        self.open.set(false);
    }
}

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
    trigger_gloss: Option<Gloss>,
    chevron_cap_gloss: Option<Gloss>,
    chevron_cap_color: Option<Color>,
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
    /// Space between the value and the chevron. A field trigger spreads the
    /// two across its minimum width, so this is only what keeps them apart
    /// when the value is long; a toolbar trigger is content-sized and this
    /// is the whole distance.
    label_gap: f32,
    font: TextMetrics,
    sizes: ControlSizeSet,
    density_scale: f32,

    // Platform abstractions
    focus_style: FocusIndicatorStyle,
    focus_width: f32,
    focus_offset: f32,
    focus_color: Color,
    error_color: Color,
    warning_color: Color,
    error_font: TextMetrics,
}

impl SelectTriggerColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.select().debug_validate();
        let colors = theme.colors();
        let ti = theme.text_input();
        let sel = theme.select();
        let focus = theme.focus_ring();

        let background = ti.background.unwrap_or(colors.background);
        Self {
            background,
            trigger_gloss: sel.trigger_gloss.clone(),
            chevron_cap_gloss: sel.chevron_cap_gloss.clone(),
            chevron_cap_color: sel.chevron_cap_color,
            border: ti.border_color.unwrap_or(colors.border),
            text: ti.text_color.unwrap_or(colors.text),
            placeholder: ti.placeholder_color.unwrap_or(colors.text_tertiary),
            hover_bg: colors.hover_on(background),

            focus_border: ti.focus_border_color.unwrap_or(colors.primary),

            height: ti.height,
            min_width: theme.select().trigger_min_width,
            corner_radius: ti.corner_radius,
            border_width: ti.border_width,
            padding_horizontal: ti.padding_horizontal,
            label_gap: FIELD_LABEL_GAP,
            font: theme.text_style(ti.text),
            sizes: ControlSizeSet::from_theme(theme, ti.text),
            density_scale: theme.density().scale,

            focus_style: focus.style,
            focus_width: focus.width,
            focus_offset: focus.offset,
            focus_color: focus.color,
            error_color: colors.error,
            warning_color: colors.warning,
            error_font: theme.text_style(TextTier::Caption),
        }
    }

    /// The trigger dressed as a toolbar item: the toolbar's button height,
    /// padding, radius, and text tier, no border or fill, the toolbar's
    /// hover highlight, and no minimum width — it is as wide as its value.
    ///
    /// A select's field form is a form field, and a form field in a toolbar
    /// is the loudest thing in it: taller than the buttons beside it, boxed
    /// when they are not, and held open to a width its one-word value never
    /// fills. Here the trigger is a button that happens to open a menu, so
    /// it sits in the bar's rhythm like one.
    fn for_toolbar(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        let tb = theme.toolbar();
        let focus = theme.focus_ring();

        Self {
            background: Color::TRANSPARENT,
            trigger_gloss: None,
            chevron_cap_gloss: None,
            chevron_cap_color: None,
            border: Color::TRANSPARENT,
            text: colors.text,
            placeholder: colors.text_tertiary,
            hover_bg: colors.hover_overlay,

            focus_border: Color::TRANSPARENT,

            height: tb.height - super::toolbar::ITEM_INSET * 2.0,
            min_width: 0.0,
            corner_radius: tb.item_radius,
            border_width: 0.0,
            padding_horizontal: tb.item_padding,
            label_gap: TOOLBAR_LABEL_GAP,
            font: theme.text_style(tb.text),
            sizes: ControlSizeSet::from_theme(theme, tb.text),
            density_scale: theme.density().scale,

            focus_style: focus.style,
            focus_width: focus.width,
            focus_offset: focus.offset,
            focus_color: focus.color,
            error_color: colors.error,
            warning_color: colors.warning,
            error_font: theme.text_style(TextTier::Caption),
        }
    }

    /// The trigger dressed as a status-bar item: fits inside the bar's inner
    /// height (below its top border), matches the status bar's text tier and
    /// colour, drops the field's border, fill and minimum width, and sizes to
    /// its value.
    fn for_status_bar(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        let sb = theme.status_bar();
        let focus = theme.focus_ring();
        let inner_height = (sb.height - sb.border_width).max(0.0);

        Self {
            background: Color::TRANSPARENT,
            trigger_gloss: None,
            chevron_cap_gloss: None,
            chevron_cap_color: None,
            border: Color::TRANSPARENT,
            text: sb.text_color.unwrap_or(colors.text_secondary),
            placeholder: colors.text_tertiary,
            hover_bg: colors.hover_overlay,

            focus_border: Color::TRANSPARENT,

            height: (inner_height - super::status_bar::ITEM_INSET * 2.0).max(0.0),
            min_width: 0.0,
            corner_radius: theme.radii().sm,
            border_width: 0.0,
            padding_horizontal: (sb.padding_horizontal * 0.75).max(4.0),
            label_gap: TOOLBAR_LABEL_GAP,
            font: theme.text_style(sb.text),
            sizes: ControlSizeSet::from_theme(theme, sb.text),
            density_scale: theme.density().scale,

            focus_style: focus.style,
            focus_width: focus.width,
            focus_offset: focus.offset,
            focus_color: focus.color,
            error_color: colors.error,
            warning_color: colors.warning,
            error_font: theme.text_style(TextTier::Caption),
        }
    }
}

/// Value-to-chevron gap in a field trigger. Only felt when the value fills
/// the field, since `SpaceBetween` spreads the two otherwise.
const FIELD_LABEL_GAP: f32 = 6.0;

/// Value-to-chevron gap in a toolbar trigger: close enough that the chevron
/// reads as part of the word, not as a second control after it.
const TOOLBAR_LABEL_GAP: f32 = 4.0;

// =============================================================================
// Select Builder
// =============================================================================

/// A select/dropdown builder that creates a `View` when finalized.
///
/// Use [`select`] or [`select_items`] (interactive, signal-backed) or
/// [`select_static`] (display-only) to create a builder, then configure and
/// call `.build()` to produce the `View`.
///
/// Internally uses [`Menu`] for the dropdown content, inheriting its
/// keyboard navigation (Up/Down arrows, type-ahead, Escape) and theming.
pub struct Select {
    options: Vec<SelectOption>,
    selected: Option<usize>,
    selected_signal: Option<Signal<Option<usize>>>,
    open_signal: Option<Signal<bool>>,
    on_change: Option<Box<dyn Fn(usize, &str) + 'static>>,
    on_blur: Option<Box<dyn Fn() + 'static>>,
    validation: Option<ValidationResult>,
    placeholder: String,
    label: Option<String>,
    disabled: bool,
    focused: bool,
    open: bool,
    /// Trigger colours from an explicit theme, in every dress — which one is
    /// worn is decided at build, so `theme()` and `in_toolbar()` /
    /// `in_status_bar()` compose in either order.
    trigger_colors: Option<TriggerDresses>,
    menu_colors: Option<MenuThemeColors>,
    widget_icons: Option<WidgetIcons>,
    leading_icon: Option<IconSource>,
    dress: TriggerDress,
    size: Option<ControlSize>,
}

/// Which chrome dress a select trigger wears.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TriggerDress {
    Field,
    Toolbar,
    StatusBar,
}

/// The ways a trigger can be dressed, resolved from one theme.
struct TriggerDresses {
    field: SelectTriggerColors,
    toolbar: SelectTriggerColors,
    status_bar: SelectTriggerColors,
}

impl TriggerDresses {
    fn from_theme(theme: &dyn Theme) -> Self {
        Self {
            field: SelectTriggerColors::from_theme(theme),
            toolbar: SelectTriggerColors::for_toolbar(theme),
            status_bar: SelectTriggerColors::for_status_bar(theme),
        }
    }

    fn wear(self, dress: TriggerDress) -> SelectTriggerColors {
        match dress {
            TriggerDress::Field => self.field,
            TriggerDress::Toolbar => self.toolbar,
            TriggerDress::StatusBar => self.status_bar,
        }
    }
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
            on_blur: None,
            validation: None,
            placeholder: {
                #[cfg(feature = "i18n")]
                {
                    crate::i18n::try_t("lumina-select-placeholder")
                        .unwrap_or_else(|| "Select...".to_string())
                }
                #[cfg(not(feature = "i18n"))]
                {
                    "Select...".to_string()
                }
            },
            disabled: false,
            label: None,
            focused: false,
            open: false,
            trigger_colors: None,
            menu_colors: None,
            widget_icons: default_theme.widget_icons(),
            leading_icon: None,
            dress: TriggerDress::Field,
            size: None,
        }
    }

    /// Overrides the ambient [`ControlSize`] for this trigger.
    ///
    /// Applies to the default field dress; [`in_toolbar`](Self::in_toolbar) and
    /// [`in_status_bar`](Self::in_status_bar) size directly to their bars.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = Some(size);
        self
    }

    /// Sets the accessibility label announced to screen readers for this
    /// combo box trigger.
    ///
    /// Attached directly to the `Role::ComboBox` trigger even when validation
    /// wraps the widget with an error drawer. Defaults to `"Select"` when
    /// unset or empty.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Dresses the trigger as a toolbar item instead of a form field.
    ///
    /// It takes the toolbar's button height, padding, radius, text tier and
    /// hover highlight, drops the field's border, fill and minimum width,
    /// and sizes to its value — so beside `ToolbarItem::text` buttons it is
    /// one more button in the bar's rhythm, not a form field standing in it.
    /// The menu it opens is unchanged.
    ///
    /// ```ignore
    /// toolbar(vec![
    ///     ToolbarItem::label("Sort"),
    ///     ToolbarItem::custom(select(&["Name", "Pixels"], &sel, &open).in_toolbar().build()),
    /// ])
    /// ```
    pub fn in_toolbar(mut self) -> Self {
        self.dress = TriggerDress::Toolbar;
        self
    }

    /// Dresses the trigger as a status-bar item instead of a form field.
    ///
    /// It fits inside the status bar's inner height, adopts the status bar's
    /// text tier and colour, drops the field's border, fill and minimum width,
    /// and sizes to its value — so it sits flush with adjacent status labels
    /// instead of overflowing the bar. The menu it opens is unchanged.
    ///
    /// ```ignore
    /// status_bar()
    ///     .right(vec![select(&["Obsidian", "Frosted"], &sel, &open).in_status_bar().build()])
    ///     .build()
    /// ```
    pub fn in_status_bar(mut self) -> Self {
        self.dress = TriggerDress::StatusBar;
        self
    }

    /// Sets the SVG icon set for widget chrome.
    ///
    /// When set, uses crisp SVG-based chevrons instead of Unicode glyphs.
    /// Defaults to the ambient theme's icons — install a set with
    /// `with_widget_icons(WidgetIcons::builtin())` on the theme.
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
        self.trigger_colors = Some(TriggerDresses::from_theme(theme));
        self.menu_colors = Some(MenuThemeColors::from_theme(theme));
        self.widget_icons = theme.widget_icons();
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

    /// Sets a callback for when a menu item is selected.
    ///
    /// The callback receives the index and label of the selected option.
    /// Fires on the interactive [`select`]/[`select_items`] path. On a
    /// [`select_static`] trigger there is no open signal to drive the dropdown,
    /// so the handler never fires.
    pub fn on_change(mut self, handler: impl Fn(usize, &str) + 'static) -> Self {
        self.on_change = Some(Box::new(handler));
        self
    }

    /// Sets a callback invoked when the select trigger loses focus.
    pub fn on_blur(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_blur = Some(Box::new(handler));
        self
    }

    /// Sets the validation state shown on the trigger border and helper text below.
    pub fn validation(mut self, result: ValidationResult) -> Self {
        self.validation = Some(result);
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
                    item = item.icon(*icon);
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
        let trigger_colors = self
            .trigger_colors
            .take()
            .unwrap_or_else(|| TriggerDresses::from_theme(&*ThemeContext::current_theme()))
            .wear(self.dress);
        let menu_colors = self
            .menu_colors
            .take()
            .unwrap_or_else(|| MenuThemeColors::from_theme(&*ThemeContext::current_theme()));
        let Self {
            options,
            selected,
            selected_signal,
            open_signal,
            on_change,
            on_blur,
            validation,
            placeholder,
            label,
            disabled,
            focused,
            open,
            trigger_colors: _,
            menu_colors: _,
            widget_icons,
            leading_icon,
            dress,
            size,
        } = self;
        let mut tc = trigger_colors;
        if dress == TriggerDress::Field {
            let size = size.unwrap_or_else(current_control_size);
            let resolved = tc.sizes.get(size);
            let density = tc.density_scale;
            tc.font = resolved.font;
            tc.height = resolved
                .metrics
                .resolve_row_height(tc.height, tc.font, density);
            tc.padding_horizontal =
                resolved
                    .metrics
                    .resolve_padding(tc.padding_horizontal, 8.0, density);
            if size != ControlSize::Regular {
                tc.min_width = (tc.min_width * resolved.metrics.height_scale).round() * density;
            }
        }

        if on_change.is_some() && open_signal.is_none() {
            crate::diagnostics::warn_once!(
                "select_static(...).on_change(...) — a static select has no open \
                 signal, so the dropdown never opens and the handler will never \
                 fire. Build an interactive select with select(opts, &selected, \
                 &open) instead."
            );
        }

        // Resolve open state (tracked so `.a11y_expanded` and the chevron
        // rotation spring update whenever the dropdown opens or closes).
        let open = open_signal.as_ref().map(|s| s.get()).unwrap_or(open);

        let on_change: Option<Rc<dyn Fn(usize, &str)>> = on_change.map(|f| Rc::from(f));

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
            .truncate()
            .typography(tc.font)
            .text_color(text_color)
            .style(Style::new().flex_grow(1.0).pointer_events(false));

        // Leading icon (optional) — before text, pointer-events off
        let leading_icon_view = leading_icon.map(|source| {
            icon(source)
                .size(tc.font.size)
                .color(text_color)
                .build()
                .with_style(|s| s.pointer_events(false).flex_shrink(0.0))
        });

        // Chevron indicator — rotates 180° on a spring while the dropdown is open.
        let chevron_size = tc.font.size;
        let chevron_source = WidgetIcons::resolve(widget_icons, |i| i.chevron_down, '\u{25BE}');
        let chevron_key = match open_signal.as_ref() {
            Some(sig) => super::claim_scoped_key(&format!("__select_chevron_{:?}", sig.id()), None),
            None => super::claim_scoped_key(&format!("__select_chevron_{display_text}"), None),
        };
        let chevron_color = if tc.chevron_cap_gloss.is_some() {
            let c = tc.chevron_cap_color.unwrap_or(tc.text);
            if disabled {
                c.with_alpha(c.alpha() * 0.5)
            } else {
                c
            }
        } else {
            text_color
        };
        let chevron = icon(chevron_source)
            .size(chevron_size)
            .color(chevron_color)
            .build()
            .key(chevron_key.clone())
            .with_style(|s| s.pointer_events(false))
            .selected_style(StyleOverride::new().rotation_degrees(180.0));
        crate::register_post_build(move |ctx| {
            ctx.set_selected(chevron_key.clone(), open);
        });

        // Trigger style
        let has_validation = validation.is_some();
        let validation = validation.unwrap_or(ValidationResult::Valid);
        let border_color = match &validation {
            ValidationResult::Error(_) => tc.error_color,
            ValidationResult::Warning(_) => tc.warning_color,
            ValidationResult::Valid if focused && !disabled => tc.focus_border,
            ValidationResult::Valid => tc.border,
        };

        let bg = if disabled {
            tc.background.with_alpha(0.5)
        } else {
            tc.background
        };

        let trigger_gloss = tc.trigger_gloss.as_ref().map(|g| {
            if disabled {
                g.with_opacity(0.5)
            } else {
                g.clone()
            }
        });
        let chevron_cap_gloss = tc.chevron_cap_gloss.as_ref().map(|g| {
            if disabled {
                g.with_opacity(0.5)
            } else {
                g.clone()
            }
        });
        let has_cap = chevron_cap_gloss.is_some();

        let mut trigger_style = Style::new()
            .height(tc.height)
            .min_width(tc.min_width)
            .row()
            .align(AlignItems::Center)
            .justify(JustifyContent::SpaceBetween)
            .gap(Space::Px(tc.label_gap))
            .padding_inline_start(Space::Px(tc.padding_horizontal))
            .padding_inline_end(Space::Px(if has_cap { 0.0 } else { tc.padding_horizontal }))
            .border(tc.border_width, border_color)
            .corner_radius(Radius::Px(tc.corner_radius));
        trigger_style = match &trigger_gloss {
            Some(gloss) => gloss.apply(trigger_style),
            None => trigger_style.background(bg),
        };
        if has_cap {
            trigger_style = trigger_style.overflow(Overflow::Hidden);
        }

        if !disabled {
            trigger_style = trigger_style.cursor(CursorStyle::Pointer);
        }

        let trailing = match &chevron_cap_gloss {
            Some(cap_gloss) => {
                let cap_style = cap_gloss.apply(
                    Style::new()
                        .width((tc.height * 0.85).max(20.0))
                        .height_percent(100.0)
                        .flex_shrink(0.0)
                        .center()
                        .pointer_events(false),
                );
                View::new().style(cap_style).child(chevron)
            }
            None => chevron,
        };

        let mut trigger_children = Vec::new();
        if let Some(icon_view) = leading_icon_view {
            trigger_children.push(icon_view);
        }
        trigger_children.push(label_view);
        trigger_children.push(trailing);

        let mut trigger = View::new().style(trigger_style).children(trigger_children);

        // Interactive styles
        if !disabled {
            let hover_override = if trigger_gloss.is_some() {
                StyleOverride::new().brightness(0.05)
            } else {
                StyleOverride::new().background(tc.hover_bg)
            };
            trigger = trigger.hover_style(hover_override);
        }

        // Keyboard focus draws what a static `.focused(true)` draws: the focus
        // border plus the theme's ring or underline indicator.
        if !disabled {
            let focus_border = match &validation {
                ValidationResult::Error(_) => tc.error_color,
                ValidationResult::Warning(_) => tc.warning_color,
                ValidationResult::Valid => tc.focus_border,
            };
            let focus_ring_color = match &validation {
                ValidationResult::Error(_) => tc.error_color.with_alpha(0.4),
                ValidationResult::Warning(_) => tc.warning_color.with_alpha(0.4),
                ValidationResult::Valid => tc.focus_color,
            };
            trigger = focus_on_itself_with(
                trigger.focusable(true).tab_index(0),
                tc.focus_style,
                tc.focus_width,
                focus_ring_color,
                tc.focus_offset,
                Some(StyleOverride::new().border_color(focus_border)),
                focused,
            );
            if let Some(cb) = on_blur {
                trigger = trigger.on_blur(move || {
                    cb();
                    EventResult::Propagate
                });
            }
        }

        // A trigger that shows the current choice and opens the rest is a
        // combo box; `Menu` is the popup's role, not the trigger's. The choice
        // is the value, so the name stays free for a caption or `.label(...)`
        // to replace.
        let a11y_label = label
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("Select");
        trigger = trigger
            .role(Role::ComboBox)
            .label(a11y_label)
            .a11y_value(&display_text)
            .a11y_expanded(open)
            // What opens is a menu, so a reader hears a menu is coming
            // rather than an action being taken.
            .a11y_has_popup(lumina::a11y::HasPopup::Menu)
            .a11y_disabled(disabled);
        if let Some(msg) = validation.message() {
            trigger = trigger.a11y_description(msg);
        }

        // Helper to append an animated validation message drawer below the
        // trigger while keeping any Dropdown registration anchored to the
        // trigger itself.
        let validation_key = match open_signal.as_ref() {
            Some(sig) => {
                super::claim_scoped_key(&format!("__select_validation_{:?}", sig.id()), None)
            }
            None => super::claim_scoped_key("__select_validation", None),
        };
        let attach_validation = |base: View| -> View {
            if has_validation {
                let drawer = crate::widgets::validation::validation_message_drawer(
                    &validation_key,
                    &validation,
                    tc.error_color,
                    tc.warning_color,
                    tc.error_font,
                );
                View::new()
                    .style(Style::new().column().gap(Space::Px(0.0)))
                    .children(vec![base, drawer])
            } else {
                base
            }
        };

        // Interactive mode: use the Dropdown overlay system for proper
        // positioning, event routing, and click-outside dismissal.
        // The dropdown content is a Menu widget with arrow key nav + type-ahead.
        if let Some(open_sig) = open_signal
            && !disabled
        {
            let menu_options = options;
            let menu_selected_signal = selected_signal;
            let menu_open_signal = open_sig.clone();
            let menu_on_change = on_change;
            let menu_mc = menu_colors;
            // Stable menu ID so item keys persist across overlay rebuilds,
            // and a highlight that persists with them: a select hosted in an
            // overlay is rebuilt every resolve, and a fresh signal each time
            // would drop the hovered row before it rendered.
            let stable_menu_id =
                super::claim_scoped_key(&format!("__select_menu_{:?}", open_sig.id()), None);
            let menu_highlighted = super::menu::cached_highlight(&stable_menu_id);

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

            let dropdown_key =
                super::claim_scoped_key(&format!("__select_dropdown_{:?}", open_sig.id()), None);
            let dropdown = Dropdown::new(&open_sig)
                .key(dropdown_key)
                .trigger(trigger)
                .content(move || {
                    let current = menu_selected_signal
                        .as_ref()
                        .and_then(|s| s.get_untracked());
                    let entries = Self::build_entries(&menu_options);
                    let mut m = Menu::with_colors(entries, menu_mc.clone());
                    m.id = stable_menu_id.clone();
                    m.highlighted = Some(menu_highlighted.clone());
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
            return attach_validation(dropdown);
        }

        // Static mode: inline column layout (for visual tests / previews).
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
            return attach_validation(
                View::new()
                    .style(Style::new().column().gap(Space::Px(0.0)))
                    .children(vec![trigger, menu_view]),
            );
        }

        attach_validation(trigger)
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

/// Creates an interactive select widget bound to a selection and open signal.
///
/// `selected` is updated when an item is chosen; `open` drives the dropdown's
/// visibility (clicking the trigger toggles it, choosing an item closes it).
/// Both are required at construction, so an inert select — a trigger whose
/// dropdown never opens — is a compile error. For per-item action callbacks,
/// use [`select_items()`]; for a display-only trigger, use [`select_static()`].
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::select;
/// use lumina::Signal;
///
/// let selected = Signal::new(Some(1usize));
/// let open = Signal::new(false);  // persistent, on app state
///
/// let view = select(&["Small", "Medium", "Large"], &selected, &open).build();
/// ```
pub fn select(options: &[&str], selected: &Signal<Option<usize>>, open: &Signal<bool>) -> Select {
    let mut s = Select::new(
        options.iter().map(|s| select_option(*s)).collect(),
        selected.get(),
    );
    s.selected_signal = Some(selected.clone());
    s.open_signal = Some(open.clone());
    s
}

/// Creates an interactive select widget with [`SelectOption`] items.
///
/// Each option can carry its own action callback via [`SelectOption::on_select`],
/// avoiding fragile index-based dispatch. Like [`select`], both `selected` and
/// `open` are required at construction.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::{select_items, select_option};
/// use lumina::Signal;
///
/// let selected = Signal::new(None);
/// let open = Signal::new(false);
///
/// let view = select_items(
///     &[
///         select_option("Small").on_select(|| set_size(Size::Small)),
///         select_option("Medium").on_select(|| set_size(Size::Medium)),
///         select_option("Large").on_select(|| set_size(Size::Large)),
///     ],
///     &selected,
///     &open,
/// ).build();
/// ```
pub fn select_items(
    options: &[SelectOption],
    selected: &Signal<Option<usize>>,
    open: &Signal<bool>,
) -> Select {
    let mut s = Select::new(options.to_vec(), selected.get());
    s.selected_signal = Some(selected.clone());
    s.open_signal = Some(open.clone());
    s
}

/// Creates an interactive select widget backed by a [`SelectState`] handle.
///
/// Equivalent to `select(options, &state.selected_signal(), &state.open_signal())`.
pub fn select_with_state(options: &[&str], state: &SelectState) -> Select {
    select(options, &state.selected, &state.open)
}

/// Creates an interactive select widget with [`SelectOption`] items backed by a
/// [`SelectState`] handle.
///
/// Equivalent to `select_items(options, &state.selected_signal(), &state.open_signal())`.
pub fn select_items_with_state(options: &[SelectOption], state: &SelectState) -> Select {
    select_items(options, &state.selected, &state.open)
}

/// Creates a select widget with a static selected index (no signal binding).
///
/// Use this for non-interactive/display-only selects (e.g., visual tests).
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
    use crate::widgets::focus::tests::focus_ring;

    #[test]
    fn select_creates_view() {
        let sig = Signal::new(Some(0usize));
        let open = Signal::new(false);
        let view = select(&["A", "B", "C"], &sig, &open).build();
        let _ = view.id();
    }

    #[test]
    fn select_no_selection() {
        let sig = Signal::new(None);
        let open = Signal::new(false);
        let view = select(&["A", "B"], &sig, &open).build();
        let _ = view.id();
    }

    #[test]
    fn select_with_placeholder() {
        let sig = Signal::new(None);
        let open = Signal::new(false);
        let view = select(&["A", "B"], &sig, &open)
            .placeholder("Choose...")
            .build();
        let _ = view.id();
    }

    #[test]
    fn select_disabled() {
        let sig = Signal::new(Some(0usize));
        let open = Signal::new(false);
        let view = select(&["A", "B"], &sig, &open).disabled(true).build();
        let _ = view.id();
    }

    /// The ring is the trigger's own outline.
    #[test]
    fn select_focused() {
        let sig = Signal::new(Some(1usize));
        let open = Signal::new(false);
        let (trigger, ring) = focus_ring(select(&["A", "B"], &sig, &open).focused(true).build());
        assert_eq!(
            (
                ring.position[0],
                ring.position[1],
                ring.size[0],
                ring.size[1]
            ),
            (trigger.x, trigger.y, trigger.width, trigger.height)
        );
    }

    #[test]
    fn select_static_open_renders_menu_inline() {
        let view = select_static(&["Red", "Green", "Blue"], Some(1))
            .open(true)
            .build();
        let _ = view.id();
    }

    #[test]
    fn select_dark_theme() {
        let dark = ObsidianTheme::new();
        let sig = Signal::new(Some(0usize));
        let open = Signal::new(false);
        let view = select(&["A", "B"], &sig, &open).theme(&dark).build();
        let _ = view.id();
    }

    #[test]
    fn select_with_dark_theme_scope() {
        let sig = Signal::new(Some(0usize));
        let open = Signal::new(false);
        let view = crate::theme::with_dark_theme(|| select(&["A", "B"], &sig, &open).build());
        let _ = view.id();
    }

    #[test]
    fn select_converts_to_view() {
        let sig = Signal::new(Some(0usize));
        let open = Signal::new(false);
        let _view: View = select(&["X", "Y"], &sig, &open).into();
    }

    #[test]
    fn select_out_of_bounds_shows_placeholder() {
        let sig = Signal::new(Some(99usize));
        let open = Signal::new(false);
        let view = select(&["A", "B"], &sig, &open).build();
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
        let open = Signal::new(false);
        let called = Rc::new(Cell::new(false));
        let called_clone = called.clone();
        let _view = select(&["A", "B"], &sig, &open)
            .on_change(move |_idx, _label| {
                called_clone.set(true);
            })
            .build();
        assert!(!called.get()); // Not called during build
    }

    #[test]
    fn select_signal_activates_interactive_build() {
        let selected = Signal::new(Some(0usize));
        let open = Signal::new(false);
        let view = select(&["A", "B"], &selected, &open)
            .on_change(|_idx, _label| {})
            .build();
        let _ = view.id();
    }

    #[test]
    fn select_static_uses_menu_internally() {
        // The static open path renders the dropdown as a Menu inline.
        let view = select_static(&["Apple", "Banana", "Cherry"], Some(1))
            .open(true)
            .build();
        let _ = view.id();
    }

    #[test]
    fn select_with_icon() {
        let sig = Signal::new(Some(0usize));
        let open = Signal::new(false);
        let view = select(&["Red", "Green", "Blue"], &sig, &open)
            .icon(IconSource::glyph('\u{1F3A8}'))
            .build();
        let _ = view.id();
    }

    #[test]
    fn select_items_creates_view() {
        let sig = Signal::new(Some(0usize));
        let open = Signal::new(false);
        let view = select_items(
            &[
                select_option("Small"),
                select_option("Medium"),
                select_option("Large"),
            ],
            &sig,
            &open,
        )
        .build();
        let _ = view.id();
    }

    #[test]
    fn select_items_with_actions() {
        use std::cell::Cell;
        use std::rc::Rc;

        let sig = Signal::new(None);
        let open = Signal::new(false);
        let small_called = Rc::new(Cell::new(false));
        let small_clone = small_called.clone();

        let _view = select_items(
            &[
                select_option("Small").on_select(move || small_clone.set(true)),
                select_option("Medium"),
                select_option("Large").disabled(true),
            ],
            &sig,
            &open,
        )
        .build();
        assert!(!small_called.get()); // Not called during build
    }

    #[test]
    fn select_items_with_icons() {
        let sig = Signal::new(Some(1usize));
        let open = Signal::new(false);
        let view = select_items(
            &[
                select_option("Red").icon(IconSource::glyph('R')),
                select_option("Green").icon(IconSource::glyph('G')),
                select_option("Blue").icon(IconSource::glyph('B')),
            ],
            &sig,
            &open,
        )
        .build();
        let _ = view.id();
    }

    #[test]
    fn select_items_disabled_option() {
        let sig = Signal::new(None);
        let open = Signal::new(false);
        let view = select_items(
            &[
                select_option("Available"),
                select_option("Unavailable").disabled(true),
            ],
            &sig,
            &open,
        )
        .build();
        let _ = view.id();
    }

    #[test]
    fn select_in_status_bar_composes_with_theme_in_either_order() {
        use lumina::layout::ViewTree;

        let dark = ObsidianTheme::new();
        let theme_first = select_static(&["Obsidian", "Frosted"], Some(0))
            .theme(&dark)
            .in_status_bar()
            .build();
        let dress_first = select_static(&["Obsidian", "Frosted"], Some(0))
            .in_status_bar()
            .theme(&dark)
            .build();

        let id_a = theme_first.id();
        let id_b = dress_first.id();
        let tree_a = ViewTree::new(theme_first).expect("tree_a");
        let tree_b = ViewTree::new(dress_first).expect("tree_b");
        let style_a = tree_a.get_style(id_a).expect("style_a");
        let style_b = tree_b.get_style(id_b).expect("style_b");

        assert_eq!(style_a.height, style_b.height);
        assert_eq!(style_a.border_widths(), style_b.border_widths());
        assert_eq!(style_a.border_widths(), [0.0; 4]);
        assert_eq!(style_a.background, Color::TRANSPARENT);
        assert_eq!(style_b.background, Color::TRANSPARENT);
    }

    #[test]
    fn small_select_matches_small_button_height() {
        use crate::widgets::button;
        use lumina::layout::ViewTree;

        let theme = crate::theme::FrostedTheme::new();
        let sel = select_static(&["Color Shapes", "Checker"], Some(0))
            .theme(&theme)
            .size(ControlSize::Small)
            .build();
        let btn = button("Rect")
            .theme(&theme)
            .size(ControlSize::Small)
            .build();

        let sel_id = sel.id();
        let btn_id = btn.id();
        let sel_tree = ViewTree::new(sel).expect("sel");
        let btn_tree = ViewTree::new(btn).expect("btn");
        let sel_h = sel_tree.get_style(sel_id).expect("sel style").height;
        let btn_h = btn_tree.get_style(btn_id).expect("btn style").height;
        assert_eq!(
            sel_h, btn_h,
            "small select and small button heights must match"
        );
    }

    #[test]
    fn select_validation_preserves_dropdown_and_renders_error() {
        use crate::overlay::OverlayRegistration;
        use lumina::layout::ViewTree;

        let selected = Signal::new(None);
        let open = Signal::new(false);
        let view = select(&["A", "B"], &selected, &open)
            .validation(ValidationResult::Error("Selection required".into()))
            .on_blur(|| {})
            .build();

        assert_eq!(view.child_views().len(), 2);
        let drawer = &view.child_views()[1];
        assert!(!drawer.a11y().hidden);
        let msg = drawer.child_views()[0].child_views()[0]
            .text_content()
            .expect("error message text");
        assert_eq!(msg.text, "Selection required");

        let tree = ViewTree::new(view).expect("tree");
        let dropdowns = tree
            .query_user_data::<OverlayRegistration>()
            .filter(|(_, _, r, _)| matches!(r, OverlayRegistration::Dropdown(_)))
            .count();
        assert_eq!(dropdowns, 1, "dropdown registration must remain on trigger");
    }

    #[test]
    fn select_open_rotates_chevron_via_selected_style() {
        use lumina::{InteractionContext, ViewTree};

        struct NoText;
        impl lumina::TextMeasurer for NoText {
            fn measure_text(
                &mut self,
                _: &str,
                _: f32,
                _: f32,
                _: Option<f32>,
                _: Option<u16>,
                _: Option<&str>,
            ) -> (f32, f32) {
                (40.0, 14.0)
            }
        }

        const DT: f32 = 1.0 / 60.0;
        let selected = Signal::new(Some(0usize));
        let open = Signal::new(false);
        let chevron_key = format!("__select_chevron_{:?}", open.id());

        let build_scene = || {
            crate::widgets::reset_widget_keys();
            select(&["One", "Two"], &selected, &open).build()
        };

        let mut ctx = InteractionContext::new();
        crate::run_post_build(&mut ctx);

        let closed_view = build_scene();
        assert_eq!(closed_view.a11y().expanded, Some(false));
        let mut tree = ViewTree::new(closed_view).expect("tree");
        ctx.layout_frame(&mut tree, 240.0, 60.0, DT, &mut NoText)
            .expect("layout");
        crate::run_post_build(&mut ctx);
        ctx.init_animations_from_tree(&tree, lumina::Transition::SMOOTH);
        ctx.settle_animations();

        let pos = |ctx: &InteractionContext| -> f32 {
            ctx.get_animation(&chevron_key)
                .expect("chevron animation")
                .selected()
                .position()
        };
        assert!(pos(&ctx).abs() < 0.01, "closed chevron starts at 0°");

        open.set(true);
        let open_view = build_scene();
        assert_eq!(open_view.a11y().expanded, Some(true));
        tree.set_root(open_view).expect("open root");
        ctx.layout_frame(&mut tree, 240.0, 60.0, DT, &mut NoText)
            .expect("open layout");
        crate::run_post_build(&mut ctx);
        ctx.update_animations(DT);

        let mid = pos(&ctx);
        assert!(
            mid > 0.0 && mid < 1.0,
            "chevron should rotate smoothly mid-flight, got {mid}"
        );

        ctx.settle_animations();
        assert!(
            (pos(&ctx) - 1.0).abs() < 0.01,
            "open chevron settles at 180° (selected = 1.0)"
        );
    }

    #[test]
    fn field_select_hover_stays_opaque_and_monotonic_in_srgb() {
        use crate::theme::{FrostedTheme, composite_over_srgb};
        use lumina::layout::ViewTree;

        for (name, theme, panel_bg, expect_lighter) in [
            (
                "Obsidian (dark)",
                Box::new(ObsidianTheme::new()) as Box<dyn Theme>,
                Color::hex(0x222226),
                true,
            ),
            (
                "Frosted (light)",
                Box::new(FrostedTheme::new()) as Box<dyn Theme>,
                Color::hex(0xF5F5F7),
                false,
            ),
        ] {
            let trigger = select_static(&["A", "B"], Some(0)).theme(&*theme).build();
            let id = trigger.id();
            let hover = trigger
                .interactive_styles()
                .and_then(|i| i.hover().cloned())
                .expect("field select hover override");
            let tree = ViewTree::new(trigger).expect("tree");
            let base = tree.get_style(id).expect("style").clone();

            let settled = base.apply_override(&hover, 1.0).background;
            assert!(
                (settled.alpha() - 1.0).abs() < 1e-5,
                "{name}: opaque field select must remain opaque on hover, got alpha {}",
                settled.alpha()
            );

            // Sample the sRGB-composited fill across the full hover ramp to
            // catch any mid-transition lighten-then-darken overshoot.
            let mut prev_luma: Option<f32> = None;
            let mut luma_values = Vec::new();
            for step in 0..=20 {
                let t = step as f32 / 20.0;
                let bg = base.apply_override(&hover, t).background;
                let composited = composite_over_srgb(bg, panel_bg);
                let [r, g, b, _] = composited.to_srgba();
                let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                if let Some(prev) = prev_luma {
                    if expect_lighter {
                        assert!(
                            luma + 1e-5 >= prev,
                            "{name}: hover darkened at t={t:.2} ({prev:.5} -> {luma:.5}); trajectory={luma_values:?}"
                        );
                    } else {
                        assert!(
                            luma - 1e-5 <= prev,
                            "{name}: hover lightened at t={t:.2} ({prev:.5} -> {luma:.5}); trajectory={luma_values:?}"
                        );
                    }
                }
                prev_luma = Some(luma);
                luma_values.push(luma);
            }
            let first = luma_values[0];
            let last = *luma_values.last().expect("samples");
            if expect_lighter {
                assert!(
                    last > first + 1e-3,
                    "{name}: dark select hover must lighten ({first:.5} -> {last:.5})"
                );
            } else {
                assert!(
                    last < first - 1e-3,
                    "{name}: light select hover must darken ({first:.5} -> {last:.5})"
                );
            }
        }
    }

    #[test]
    fn transparent_toolbar_select_keeps_hover_overlay() {
        let dark = ObsidianTheme::new();
        let trigger = select_static(&["A", "B"], Some(0))
            .theme(&dark)
            .in_toolbar()
            .build();
        let hover_bg = trigger
            .interactive_styles()
            .and_then(|i| i.hover())
            .and_then(|h| h.background)
            .expect("toolbar hover background");
        assert_eq!(hover_bg, dark.colors().hover_overlay);
    }

    #[test]
    fn select_state_sync_and_open_helpers() {
        use std::cell::Cell;
        use std::rc::Rc;

        let state = SelectState::new(Some(1));
        assert_eq!(state.get_untracked(), Some(1));
        assert!(!state.is_open());

        let runs = Rc::new(Cell::new(0usize));
        let _effect = lumina::Effect::new({
            let state = state.clone();
            let runs = runs.clone();
            move || {
                let _ = state.get();
                runs.set(runs.get() + 1);
            }
        });
        assert_eq!(runs.get(), 1);

        // No-op when value already matches.
        state.sync(Some(1));
        assert_eq!(runs.get(), 1);

        // Updates when value differs.
        state.sync(Some(2));
        assert_eq!(state.get_untracked(), Some(2));
        assert_eq!(runs.get(), 2);

        state.set(None);
        assert_eq!(state.get_untracked(), None);
        assert_eq!(runs.get(), 3);

        state.set_open(true);
        assert!(state.is_open());
        state.close();
        assert!(!state.is_open());

        assert_eq!(state.selected_signal().get_untracked(), None);
        assert!(!state.open_signal().get_untracked());

        let view = select_with_state(&["One", "Two", "Three"], &state).build();
        let _ = view.id();
        let items_view =
            select_items_with_state(&[select_option("One"), select_option("Two")], &state).build();
        let _ = items_view.id();
    }

    #[test]
    fn select_label_attaches_to_combobox_even_with_validation() {
        let state = SelectState::new(Some(0));
        let default_view = select_with_state(&["Dark", "Light"], &state).build();
        assert_eq!(default_view.a11y().role, Role::ComboBox);
        assert_eq!(default_view.a11y().label.as_deref(), Some("Select"));

        let labelled = select_with_state(&["Dark", "Light"], &state)
            .label("Theme")
            .build();
        assert_eq!(labelled.a11y().role, Role::ComboBox);
        assert_eq!(labelled.a11y().label.as_deref(), Some("Theme"));

        let validated = select_with_state(&["Dark", "Light"], &state)
            .label("Theme")
            .validation(ValidationResult::Error("Required".into()))
            .build();
        let trigger = &validated.child_views()[0];
        assert_eq!(trigger.a11y().role, Role::ComboBox);
        assert_eq!(trigger.a11y().label.as_deref(), Some("Theme"));
    }
}
