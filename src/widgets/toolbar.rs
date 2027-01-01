//! Toolbar widget — horizontal bar with icon buttons, separators, and spacers.
//!
//! Unlike a menu bar (text labels → dropdown menus), a toolbar provides
//! direct-action icon buttons for common operations (save, undo, bold, etc.).
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::{toolbar, ToolbarItem, IconSource};
//!
//! let view = toolbar(vec![
//!     ToolbarItem::icon(IconSource::Glyph('📄'), "New", || {}),
//!     ToolbarItem::icon(IconSource::Glyph('📂'), "Open", || {}),
//!     ToolbarItem::Separator,
//!     ToolbarItem::icon(IconSource::Glyph('💾'), "Save", || {}),
//!     ToolbarItem::Spacer,
//!     ToolbarItem::icon(IconSource::Glyph('⚙'), "Settings", || {}),
//! ]).build();
//! ```

use lumina::{
    AlignItems, Color, CursorStyle, Material, Overflow, Position, Radius, Signal, Space, Style,
    View,
};
use std::rc::Rc;

use lumina::{AccessibilityAttrs, Role};

use crate::overlay::{Alignment, Tooltip};
use crate::theme::{StyledText, TextMetrics, Theme, ThemeContext};
use crate::widgets::icon::{IconSource, icon};
use crate::widgets::menu::{MenuEntry, menu_item};
use crate::widgets::toolbar_overflow::{Slot, ToolbarOverflow, ToolbarPriority, fit};

// =============================================================================
// Toolbar Item
// =============================================================================

/// An item in a toolbar.
// `Custom(View)` is far larger than the other variants, but a toolbar holds a
// handful of short-lived items — boxing every item to shrink the enum would
// trade the `Custom(view)` construction ergonomics for a memory saving that
// never matters at this scale.
#[allow(clippy::large_enum_variant)]
#[non_exhaustive]
pub enum ToolbarItem {
    /// An icon button with a label for accessibility.
    Icon {
        /// Icon source (glyph, SVG, or texture).
        source: IconSource,
        /// Accessibility label.
        label: String,
        /// Click handler, shared with the item's form in an overflow menu.
        on_click: Rc<dyn Fn()>,
        /// Whether this button is disabled.
        disabled: bool,
        /// Optional tooltip text shown on hover.
        tooltip: Option<String>,
        /// Two-state control: `Some` engaged or not, `None` for a plain
        /// button. See [`ToolbarItem::toggled`].
        toggled: Option<bool>,
        /// What gives way first. See [`ToolbarItem::priority`].
        priority: ToolbarPriority,
    },
    /// A text-only button (for toolbars without icons).
    Text {
        /// Button label.
        label: String,
        /// Click handler, shared with the item's form in an overflow menu.
        on_click: Rc<dyn Fn()>,
        /// Whether this button is disabled.
        disabled: bool,
        /// Optional tooltip text shown on hover.
        tooltip: Option<String>,
        /// Two-state control: `Some` engaged or not, `None` for a plain
        /// button. See [`ToolbarItem::toggled`].
        toggled: Option<bool>,
        /// What gives way first. See [`ToolbarItem::priority`].
        priority: ToolbarPriority,
    },
    /// Static text in the bar's own rhythm: the name of an axis before the
    /// control that sets it ("Sort"), or a readout at the quiet end ("13
    /// photographs"). Not a button — it has no hover, no cursor, and no role.
    ///
    /// A label folds away rather than into the ⋯ menu, so give a readout
    /// [`ToolbarPriority::Low`] and it is the first thing a narrow bar drops.
    Label(String),
    /// The bar's title: what the bar is *of*, in the label's dress, taking
    /// the free space between the items before it and the items after —
    /// and giving that space back first. A filename is as long as someone's
    /// filename is, and the controls are not negotiable: past the width it
    /// has, the title truncates. It never folds, and it is not in the
    /// overflow arithmetic at all, the way a [`Spacer`](Self::Spacer) is not.
    Title(String),
    /// An icon that opens a menu — a picker in one icon's width.
    ///
    /// The first-class form rather than a [`Custom`](Self::Custom) holding a
    /// [`menu_button`](crate::menu_button), so the bar can see it is a menu
    /// and offer its entries elsewhere when there is no room for the button.
    Menu {
        /// Icon source (glyph, SVG, or texture).
        source: IconSource,
        /// Accessibility label, and the tooltip: the choice the menu offers.
        label: String,
        /// What the menu holds.
        entries: Vec<MenuEntry>,
        /// Tooltip text, when it should differ from the label.
        tooltip: Option<String>,
        /// Whether the button is disabled.
        disabled: bool,
        /// What gives way first. See [`ToolbarItem::priority`].
        priority: ToolbarPriority,
    },
    /// A picker with the axis it sets: the name ("Sort") and the trigger
    /// showing the current value, as one item.
    ///
    /// A trigger showing "Name" says nothing about what "Name" is for, so a
    /// bar pairs it with its axis — the rule is built into the item rather
    /// than left to every bar, and the pair moves, folds and measures as the
    /// one thing it reads as.
    Select {
        /// What the choice sets, shown before the trigger.
        axis: String,
        /// The options, in order.
        options: Vec<String>,
        /// Which option is current. Set by the menu, and read by the app.
        selected: Signal<Option<usize>>,
        /// Called with the chosen option's index, for an app whose axis is
        /// its own type rather than a position.
        on_change: Option<Rc<dyn Fn(usize)>>,
        /// What gives way first. See [`ToolbarItem::priority`].
        priority: ToolbarPriority,
    },
    /// A mutually exclusive mode or view switcher embedded directly in the bar.
    ///
    /// Renders as a compact [`segmented_control`](crate::segmented_control)
    /// vertically centered in the bar, and folds into a checked submenu inside
    /// the `⋯` overflow menu when the bar runs out of room.
    Segmented {
        /// Accessible group label, and submenu title when folded into `⋯`.
        label: String,
        /// Segment labels, in order.
        options: Vec<String>,
        /// Optional per-segment icons, parallel to `options`.
        icons: Vec<Option<IconSource>>,
        /// Hide visual text labels on segments that have an icon.
        icon_only: bool,
        /// Active segment index.
        selected: Signal<usize>,
        /// Called with the chosen segment index, beside updating `selected`.
        on_change: Option<Rc<dyn Fn(usize)>>,
        /// Whether all segments are disabled.
        disabled: bool,
        /// What gives way first. See [`ToolbarItem::priority`].
        priority: ToolbarPriority,
    },
    /// A custom view placed in the toolbar.
    Custom(View),
    /// A thin vertical separator line.
    Separator,
    /// Flexible space that pushes subsequent items to the end.
    Spacer,
}

impl ToolbarItem {
    /// Creates a toolbar icon button.
    pub fn icon(
        source: IconSource,
        label: impl Into<String>,
        on_click: impl Fn() + 'static,
    ) -> Self {
        Self::Icon {
            source,
            label: label.into(),
            on_click: Rc::new(on_click),
            disabled: false,
            tooltip: None,
            toggled: None,
            priority: ToolbarPriority::Normal,
        }
    }

    /// Creates a toolbar icon that opens a menu.
    ///
    /// Mark the current choice on every row with
    /// [`MenuItem::checked`](crate::MenuItem::checked), not only on the chosen
    /// one, or the labels of a picker's rows do not line up.
    ///
    /// ```ignore
    /// ToolbarItem::menu(icons.palette, "Theme", themes.iter().enumerate()
    ///     .map(|(i, t)| menu_item(t.name).checked(i == current).action(..).into())
    ///     .collect())
    /// ```
    pub fn menu(source: IconSource, label: impl Into<String>, entries: Vec<MenuEntry>) -> Self {
        Self::Menu {
            source,
            label: label.into(),
            entries,
            tooltip: None,
            disabled: false,
            priority: ToolbarPriority::Normal,
        }
    }

    /// Creates a picker labelled with the axis it sets.
    ///
    /// Whether the menu is open belongs to the item, not to the app: a bar
    /// holds no signal for it.
    ///
    /// ```ignore
    /// ToolbarItem::select("Sort", ["Name", "Pixels"], &sort_order)
    /// ```
    pub fn select<S: Into<String>>(
        axis: impl Into<String>,
        options: impl IntoIterator<Item = S>,
        selected: &Signal<Option<usize>>,
    ) -> Self {
        Self::Select {
            axis: axis.into(),
            options: options.into_iter().map(Into::into).collect(),
            selected: selected.clone(),
            on_change: None,
            priority: ToolbarPriority::Normal,
        }
    }

    /// Creates a toolbar segmented control that folds into a checked submenu
    /// when the bar runs out of room.
    ///
    /// Chain [`icons`](Self::icons), [`icon_only`](Self::icon_only),
    /// [`on_change`](Self::on_change), [`disabled`](Self::disabled), or
    /// [`priority`](Self::priority) to configure it.
    ///
    /// ```ignore
    /// ToolbarItem::segmented("View", ["List", "Grid", "Split"], &view_mode)
    /// ```
    pub fn segmented<S: Into<String>>(
        label: impl Into<String>,
        options: impl IntoIterator<Item = S>,
        selected: &Signal<usize>,
    ) -> Self {
        Self::Segmented {
            label: label.into(),
            options: options.into_iter().map(Into::into).collect(),
            icons: Vec::new(),
            icon_only: false,
            selected: selected.clone(),
            on_change: None,
            disabled: false,
            priority: ToolbarPriority::Normal,
        }
    }

    /// Sets per-segment icons on a [`ToolbarItem::Segmented`] item.
    ///
    /// Does nothing on any other item.
    pub fn icons<I, T>(mut self, icons: I) -> Self
    where
        I: IntoIterator<Item = T>,
        T: Into<Option<IconSource>>,
    {
        if let Self::Segmented { icons: slots, .. } = &mut self {
            *slots = icons.into_iter().map(Into::into).collect();
        }
        self
    }

    /// Hides visual text labels on icon-bearing segments of a
    /// [`ToolbarItem::Segmented`] item, keeping the option strings as
    /// accessibility labels, downward hover tooltips, and overflow menu items.
    ///
    /// Does nothing on any other item.
    pub fn icon_only(mut self, icon_only: bool) -> Self {
        if let Self::Segmented {
            icon_only: flag, ..
        } = &mut self
        {
            *flag = icon_only;
        }
        self
    }

    /// Sets whether an interactive toolbar item is disabled.
    ///
    /// Applies to [`Icon`](Self::Icon), [`Text`](Self::Text),
    /// [`Menu`](Self::Menu), and [`Segmented`](Self::Segmented); does nothing
    /// on non-interactive items.
    pub fn disabled(mut self, disabled: bool) -> Self {
        match &mut self {
            Self::Icon { disabled: d, .. }
            | Self::Text { disabled: d, .. }
            | Self::Menu { disabled: d, .. }
            | Self::Segmented { disabled: d, .. } => *d = disabled,
            Self::Select { .. }
            | Self::Label(_)
            | Self::Title(_)
            | Self::Custom(_)
            | Self::Separator
            | Self::Spacer => {}
        }
        self
    }

    /// Creates a disabled toolbar icon button.
    pub fn icon_disabled(source: IconSource, label: impl Into<String>) -> Self {
        Self::Icon {
            source,
            label: label.into(),
            on_click: Rc::new(|| {}),
            disabled: true,
            tooltip: None,
            toggled: None,
            priority: ToolbarPriority::Normal,
        }
    }

    /// Creates a toolbar text button (fallback when no icon is available).
    pub fn text(label: impl Into<String>, on_click: impl Fn() + 'static) -> Self {
        Self::Text {
            label: label.into(),
            on_click: Rc::new(on_click),
            disabled: false,
            tooltip: None,
            toggled: None,
            priority: ToolbarPriority::Normal,
        }
    }

    /// Creates a disabled toolbar text button.
    pub fn text_disabled(label: impl Into<String>) -> Self {
        Self::Text {
            label: label.into(),
            on_click: Rc::new(|| {}),
            disabled: true,
            tooltip: None,
            toggled: None,
            priority: ToolbarPriority::Normal,
        }
    }

    /// Creates a label: text that names or reports, and does nothing.
    ///
    /// It carries the same inner padding as a text button, so a label and
    /// the button after it keep the same distance as two buttons, and the
    /// toolbar's text tier, so their baselines meet. A `label(..)` view put
    /// in as `Custom` does neither, and the bar reads as two rhythms.
    pub fn label(text: impl Into<String>) -> Self {
        Self::Label(text.into())
    }

    /// Creates the bar's title. See [`ToolbarItem::Title`].
    pub fn title(text: impl Into<String>) -> Self {
        Self::Title(text.into())
    }

    /// Creates a custom view item.
    pub fn custom(view: View) -> Self {
        Self::Custom(view)
    }

    /// Makes this a two-state control that shows whether it is engaged.
    ///
    /// A plain button is not a toggle that happens to be off, so this is
    /// what separates the two: a button left alone announces itself as a
    /// button, and one marked here announces its state as well — screen
    /// readers say "pressed", and the engaged look is the theme's
    /// `active_background`.
    pub fn toggled(mut self, on: bool) -> Self {
        match &mut self {
            Self::Icon { toggled, .. } | Self::Text { toggled, .. } => {
                *toggled = Some(on);
            }
            Self::Menu { .. }
            | Self::Select { .. }
            | Self::Segmented { .. }
            | Self::Label(_)
            | Self::Title(_)
            | Self::Custom(_)
            | Self::Separator
            | Self::Spacer => {}
        }
        self
    }

    /// Sets what to call when a picker or segmented control's choice changes,
    /// beside updating its signal.
    ///
    /// Does nothing on any other item.
    pub fn on_change(mut self, handler: impl Fn(usize) + 'static) -> Self {
        match &mut self {
            Self::Select { on_change, .. } | Self::Segmented { on_change, .. } => {
                *on_change = Some(Rc::new(handler));
            }
            _ => {}
        }
        self
    }

    /// Sets what gives way first when the bar runs out of room.
    ///
    /// Only meaningful on a bar with an [`overflow`](Toolbar::overflow); on a
    /// separator, a spacer or a custom view it does nothing, since none of
    /// those fold.
    pub fn priority(mut self, priority: ToolbarPriority) -> Self {
        match &mut self {
            Self::Icon { priority: p, .. }
            | Self::Text { priority: p, .. }
            | Self::Menu { priority: p, .. }
            | Self::Select { priority: p, .. }
            | Self::Segmented { priority: p, .. } => *p = priority,
            Self::Label(_) | Self::Title(_) | Self::Custom(_) | Self::Separator | Self::Spacer => {}
        }
        self
    }

    /// What gives way first. A label has no priority of its own: it folds
    /// away rather than into the menu, so a bar that wants a readout dropped
    /// first says so with the items around it.
    fn item_priority(&self) -> ToolbarPriority {
        match self {
            Self::Icon { priority, .. }
            | Self::Text { priority, .. }
            | Self::Menu { priority, .. }
            | Self::Select { priority, .. }
            | Self::Segmented { priority, .. } => *priority,
            Self::Label(_) => ToolbarPriority::Low,
            Self::Title(_) | Self::Custom(_) | Self::Separator | Self::Spacer => {
                ToolbarPriority::High
            }
        }
    }

    /// Whether this item can leave the bar. A custom view cannot: the bar
    /// knows nothing about it, so there is no form for it to fold into.
    fn folds(&self) -> bool {
        match self {
            Self::Icon { .. }
            | Self::Text { .. }
            | Self::Menu { .. }
            | Self::Select { .. }
            | Self::Segmented { .. }
            | Self::Label(_) => true,
            Self::Title(_) | Self::Custom(_) | Self::Separator | Self::Spacer => false,
        }
    }

    /// Whether folding this item puts something in the ⋯ menu. A readout
    /// folds away instead: a count in a menu is a row that does not act,
    /// which reads as a command that is broken.
    fn has_menu_form(&self) -> bool {
        match self {
            Self::Icon { .. }
            | Self::Text { .. }
            | Self::Menu { .. }
            | Self::Select { .. }
            | Self::Segmented { .. } => true,
            Self::Label(_) | Self::Title(_) | Self::Custom(_) | Self::Separator | Self::Spacer => {
                false
            }
        }
    }

    /// Whether the item is the bar's free space rather than something with
    /// a width of its own: laid out unslotted, and outside the fit.
    fn is_flexible(&self) -> bool {
        matches!(self, Self::Title(_) | Self::Spacer)
    }

    /// Sets a tooltip shown on hover.
    pub fn with_tooltip(mut self, text: impl Into<String>) -> Self {
        let text = text.into();
        match &mut self {
            Self::Icon { tooltip, .. }
            | Self::Text { tooltip, .. }
            | Self::Menu { tooltip, .. } => {
                *tooltip = Some(text);
            }
            Self::Select { .. }
            | Self::Segmented { .. }
            | Self::Label(_)
            | Self::Title(_)
            | Self::Custom(_)
            | Self::Separator
            | Self::Spacer => {}
        }
        self
    }
}

/// How far a button sits inside the bar's height, top and bottom, so its
/// hover highlight is a pill within the bar rather than a band across it.
/// Shared with [`Select::in_toolbar`](super::select::Select::in_toolbar),
/// which has to land on the same height.
pub(crate) const ITEM_INSET: f32 = 4.0;

// =============================================================================
// Theme Data
// =============================================================================

#[derive(Debug, Clone)]
struct ToolbarThemeData {
    background: Color,
    border_color: Color,
    border_width: f32,
    height: f32,
    item_gap: f32,
    padding_horizontal: f32,
    separator_color: Color,
    separator_width: f32,
    separator_margin: f32,

    text_color: Color,
    text_disabled: Color,
    label_color: Color,
    hover_bg: Color,
    icon_size: f32,
    font: TextMetrics,
    item_padding: f32,
    item_radius: f32,
    active_bg: Color,
    active_text: Color,
    material: Option<Material>,
}

impl ToolbarThemeData {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.toolbar().debug_validate();
        let colors = theme.colors();
        let tb = theme.toolbar();

        Self {
            background: tb.background.unwrap_or(colors.surface),
            border_color: tb.border_color.unwrap_or(colors.border),
            border_width: tb.border_width,
            height: tb.height,
            item_gap: tb.item_gap,
            padding_horizontal: tb.padding_horizontal,
            separator_color: tb.separator_color.unwrap_or(colors.divider),
            separator_width: tb.separator_width,
            separator_margin: tb.separator_margin,

            text_color: colors.text,
            text_disabled: colors.text_secondary,
            label_color: colors.text_secondary,
            hover_bg: colors.hover_overlay,
            icon_size: tb.icon_size,
            font: theme.text_style(tb.text),
            item_padding: tb.item_padding,
            item_radius: tb.item_radius,
            active_bg: tb.active_background.unwrap_or(colors.selection),
            active_text: tb.active_text.unwrap_or(colors.text),
            material: tb.material.clone(),
        }
    }
}

// =============================================================================
// Toolbar Builder
// =============================================================================

/// Wraps a toolbar button in a tooltip if tooltip text is provided.
/// Falls back to using the accessibility label as a stable key.
fn wrap_tooltip(btn: View, tooltip: Option<String>, label: &str) -> View {
    match tooltip {
        Some(text) => Tooltip::new(&text)
            .key(format!("tb-{label}"))
            .trigger(btn)
            .placement(Alignment::Bottom)
            .build(),
        None => btn,
    }
}

/// The bar's children: every item in its place, and — when the bar measures
/// itself — the ⋯ that holds what did not fit, with the folded items laid out
/// where nothing can see or reach them.
fn build_children(
    items: Vec<ToolbarItem>,
    overflow: Option<&ToolbarOverflow>,
    padding_horizontal: f32,
    tc: &ToolbarThemeData,
) -> Vec<View> {
    let Some(overflow) = overflow else {
        return items.into_iter().map(|item| build_item(item, tc)).collect();
    };

    let slots = overflow.slots(items.len());
    let metrics: Vec<Slot> = items
        .iter()
        .zip(&slots)
        .map(|(item, (_, width))| Slot {
            width: *width,
            priority: item.item_priority(),
            foldable: item.folds(),
            in_menu: item.has_menu_form(),
            separator: matches!(item, ToolbarItem::Separator),
        })
        .collect();

    // The ⋯ is an icon item, so its width is the theme's, not a measurement:
    // it is not in the tree until the fit says it should be, and a bar cannot
    // wait a frame to learn the width of the thing that makes room.
    let more_width = tc.height - ITEM_INSET * 2.0;
    let available = (overflow.measured_width() - padding_horizontal * 2.0).max(0.0);
    let fit = fit(&metrics, available, tc.item_gap, more_width);

    let mut bar = Vec::new();
    let mut hidden = Vec::new();
    let mut entries: Vec<MenuEntry> = Vec::new();
    for (index, item) in items.into_iter().enumerate() {
        let folded = fit.folded[index];
        let collapsed = fit.collapsed[index];
        if folded && !collapsed {
            entries.extend(menu_form(&item));
        }
        if collapsed {
            entries.push(MenuEntry::Separator);
        }
        let flexible = item.is_flexible();
        let view = build_item(item, tc);
        // The bar's free space is never wrapped in a slot that holds its own
        // width: a slot is content-sized, and free space has no content.
        let view = if flexible {
            view
        } else {
            View::new()
                .key(slots[index].0.clone())
                .style(
                    Style::new()
                        .row()
                        .align(AlignItems::Center)
                        .flex_shrink(0.0)
                        .gap(Space::Px(tc.item_gap)),
                )
                .child(view)
        };
        if folded || collapsed {
            hidden.push(view);
        } else {
            bar.push(view);
        }
    }

    if fit.show_more {
        // The ⋯ is the bar's own chrome, so it is drawn from the crate's icon
        // rather than from the app's set: a theme that installs no icons
        // still has to be able to show what it folded away.
        let source = crate::icons::WidgetIcons::resolve(
            ThemeContext::current_theme().widget_icons(),
            |set| set.more_horizontal,
            '\u{22EF}',
        );
        bar.push(build_item(
            ToolbarItem::menu(source, "More", collapse_menu_separators(entries)),
            tc,
        ));
    }

    if !hidden.is_empty() {
        bar.push(fold_row(hidden, tc));
    }
    bar
}

/// The folded items, laid out so their widths stay exact, inside a box with no
/// size that clips them away.
///
/// They are measured every frame in the theme, font and scale they would be
/// shown in, so no width can go stale — the cost of that is views in the tree
/// that must reach nobody: the box hides them from assistive technology and
/// from the pointer, and clips them from view.
fn fold_row(items: Vec<View>, tc: &ToolbarThemeData) -> View {
    View::new()
        .style(
            Style::new()
                .position(Position::Absolute)
                .width(0.0)
                .height(0.0)
                .overflow(Overflow::Hidden),
        )
        .a11y_hidden(true)
        .child(
            View::new()
                .style(
                    Style::new()
                        .position(Position::Absolute)
                        .left(0.0)
                        .top(0.0)
                        .row()
                        .align(AlignItems::Center)
                        .gap(Space::Px(tc.item_gap))
                        .pointer_events(false),
                )
                .children(items),
        )
}

/// What a folded item becomes in the ⋯ menu, if anything.
///
/// A readout becomes nothing: a count in a menu is a row that does not act,
/// which reads as a command that is broken.
fn menu_form(item: &ToolbarItem) -> Option<MenuEntry> {
    match item {
        ToolbarItem::Icon {
            label,
            on_click,
            disabled,
            toggled,
            ..
        }
        | ToolbarItem::Text {
            label,
            on_click,
            disabled,
            toggled,
            ..
        } => {
            let click = on_click.clone();
            let mut row = menu_item(label.clone())
                .disabled(*disabled)
                .action(move || click());
            if let Some(on) = toggled {
                row = row.checked(*on);
            }
            Some(row.into())
        }
        ToolbarItem::Menu {
            label,
            entries,
            disabled,
            ..
        } => Some(
            menu_item(label.clone())
                .disabled(*disabled)
                .submenu(entries.clone())
                .into(),
        ),
        ToolbarItem::Select {
            axis,
            options,
            selected,
            on_change,
            ..
        } => {
            let current = selected.get();
            let rows: Vec<MenuEntry> = options
                .iter()
                .enumerate()
                .map(|(index, option)| {
                    let selected = selected.clone();
                    let notify = on_change.clone();
                    menu_item(option.clone())
                        .checked(current == Some(index))
                        .action(move || {
                            selected.set(Some(index));
                            if let Some(handler) = &notify {
                                handler(index);
                            }
                        })
                        .into()
                })
                .collect();
            Some(menu_item(axis.clone()).submenu(rows).into())
        }
        ToolbarItem::Segmented {
            label,
            options,
            selected,
            on_change,
            disabled,
            ..
        } => {
            let current = selected.get();
            let rows: Vec<MenuEntry> = options
                .iter()
                .enumerate()
                .map(|(index, option)| {
                    let selected = selected.clone();
                    let notify = on_change.clone();
                    menu_item(option.clone())
                        .disabled(*disabled)
                        .checked(current == index)
                        .action(move || {
                            selected.set(index);
                            if let Some(handler) = &notify {
                                handler(index);
                            }
                        })
                        .into()
                })
                .collect();
            Some(
                menu_item(label.clone())
                    .disabled(*disabled)
                    .submenu(rows)
                    .into(),
            )
        }
        ToolbarItem::Separator => Some(MenuEntry::Separator),
        ToolbarItem::Label(_)
        | ToolbarItem::Title(_)
        | ToolbarItem::Custom(_)
        | ToolbarItem::Spacer => None,
    }
}

/// Drops the menu separators with nothing to separate — at either end, or
/// beside another — the way the bar drops its own.
fn collapse_menu_separators(entries: Vec<MenuEntry>) -> Vec<MenuEntry> {
    let mut kept: Vec<MenuEntry> = Vec::with_capacity(entries.len());
    for entry in entries {
        let separator = matches!(entry, MenuEntry::Separator);
        if separator && matches!(kept.last(), None | Some(MenuEntry::Separator)) {
            continue;
        }
        kept.push(entry);
    }
    if matches!(kept.last(), Some(MenuEntry::Separator)) {
        kept.pop();
    }
    kept
}

/// One item's view. Every item is exactly one view, so a bar can address it by
/// position — to measure it, and to move it between the bar and the fold row.
fn build_item(item: ToolbarItem, tc: &ToolbarThemeData) -> View {
    match item {
        ToolbarItem::Icon {
            source,
            label,
            on_click,
            disabled,
            tooltip,
            toggled,
            ..
        } => {
            let color = match (disabled, toggled) {
                (true, _) => tc.text_disabled,
                (false, Some(true)) => tc.active_text,
                (false, _) => tc.text_color,
            };

            let icon_view = icon(source).size(tc.icon_size).color(color).build();

            let mut btn_style = Style::new()
                .width(tc.height - ITEM_INSET * 2.0)
                .height(tc.height - ITEM_INSET * 2.0)
                .center()
                .corner_radius(Radius::Px(tc.item_radius));
            if toggled == Some(true) {
                btn_style = btn_style.background(tc.active_bg);
            }

            let btn_style = if disabled {
                btn_style
            } else {
                btn_style.cursor(CursorStyle::Pointer)
            };

            let mut btn = View::new()
                .style(btn_style)
                .animate_style_changes()
                .child(icon_view);

            if !disabled {
                btn = btn
                    .hover_style(lumina::StyleOverride::new().background(tc.hover_bg))
                    .pressed_style(lumina::StyleOverride::new().scale(0.96).brightness(-0.08))
                    .on_click(move || on_click());
            }

            {
                let mut attrs = AccessibilityAttrs::new().role(Role::Button).label(&label);
                if let Some(on) = toggled {
                    attrs = attrs.checked(on);
                }
                btn = btn.accessibility(attrs.disabled(disabled));
            }

            wrap_tooltip(btn, tooltip, &label)
        }
        ToolbarItem::Text {
            label,
            on_click,
            disabled,
            tooltip,
            toggled,
            ..
        } => {
            let text_color = match (disabled, toggled) {
                (true, _) => tc.text_disabled,
                (false, Some(true)) => tc.active_text,
                (false, _) => tc.text_color,
            };

            let mut btn_style = Style::new()
                .padding_inline(Space::Px(tc.item_padding))
                .height(tc.height - ITEM_INSET * 2.0)
                .center()
                .corner_radius(Radius::Px(tc.item_radius));
            if toggled == Some(true) {
                btn_style = btn_style.background(tc.active_bg);
            }

            let btn_style = if disabled {
                btn_style
            } else {
                btn_style.cursor(CursorStyle::Pointer)
            };

            let mut btn = View::new()
                .style(btn_style)
                .text(&label)
                .truncate()
                .typography(tc.font)
                .text_color(text_color)
                .animate_style_changes();

            if !disabled {
                btn = btn
                    .hover_style(lumina::StyleOverride::new().background(tc.hover_bg))
                    .pressed_style(lumina::StyleOverride::new().scale(0.96).brightness(-0.08))
                    .on_click(move || on_click());
            }

            {
                let mut attrs = AccessibilityAttrs::new().role(Role::Button).label(&label);
                if let Some(on) = toggled {
                    attrs = attrs.checked(on);
                }
                btn = btn.accessibility(attrs.disabled(disabled));
            }

            wrap_tooltip(btn, tooltip, &label)
        }
        ToolbarItem::Label(text) => bar_label(&text, tc),
        // The title is the row's flexible child: it takes the gap a spacer
        // would otherwise hold, and, truncating, shrinks before anything with
        // a width.
        ToolbarItem::Title(text) => bar_label(&text, tc).with_style(|s| s.flex_grow(1.0)),
        ToolbarItem::Menu {
            source,
            label,
            entries,
            tooltip,
            disabled,
            ..
        } => {
            let mut button = crate::menu_button(source, label)
                .entries(entries)
                .disabled(disabled)
                .in_toolbar();
            if let Some(text) = tooltip {
                button = button.tooltip(text);
            }
            button.build()
        }
        ToolbarItem::Select {
            axis,
            options,
            selected,
            on_change,
            ..
        } => {
            let axis_label = bar_label(&axis, tc);
            let open = crate::widgets::menu::cached_open(&super::claim_scoped_key(
                &format!("__toolbar_select_{axis}"),
                None,
            ));
            let options: Vec<&str> = options.iter().map(String::as_str).collect();
            View::new()
                .style(
                    Style::new()
                        .row()
                        .align(AlignItems::Center)
                        .gap(Space::Px(tc.item_gap)),
                )
                .child(axis_label)
                .child({
                    let mut picker = crate::widgets::select(&options, &selected, &open)
                        .label(&axis)
                        .in_toolbar();
                    if let Some(handler) = on_change {
                        picker = picker.on_change(move |index, _| handler(index));
                    }
                    picker.build()
                })
        }
        ToolbarItem::Segmented {
            label,
            options,
            icons,
            icon_only,
            selected,
            on_change,
            disabled,
            ..
        } => {
            let opts: Vec<&str> = options.iter().map(String::as_str).collect();
            let mut ctrl = crate::widgets::segmented_control(&opts, &selected)
                .key(super::claim_scoped_key(&format!("tb-seg-{label}"), None))
                .label(&label)
                .size(crate::widgets::ControlSize::Small)
                .disabled(disabled)
                .icon_only(icon_only)
                .tooltip_placement(Alignment::Bottom);
            if !icons.is_empty() {
                ctrl = ctrl.icons(icons);
            }
            if let Some(handler) = on_change {
                ctrl = ctrl.on_change(move |index| handler(index));
            }
            ctrl.build()
        }
        ToolbarItem::Custom(view) => view,
        ToolbarItem::Separator => View::new().style(
            Style::new()
                .width(tc.separator_width)
                .height(tc.height - tc.separator_margin * 2.0)
                .background(tc.separator_color),
        ),
        ToolbarItem::Spacer => View::new().style(Style::new().flex_grow(1.0)),
    }
}

/// Static text in the bar's rhythm: a readout, or the axis before the control
/// that sets it. Shared so a labelled picker and a bare label cannot drift
/// apart.
fn bar_label(text: &str, tc: &ToolbarThemeData) -> View {
    View::new()
        .style(
            Style::new()
                .padding_inline(Space::Px(tc.item_padding))
                .height(tc.height - ITEM_INSET * 2.0)
                .center(),
        )
        .text(text)
        .truncate()
        .typography(tc.font)
        .text_color(tc.label_color)
        .key(format!("tb-label-{text}"))
}

/// Builder for the toolbar widget.
pub struct Toolbar {
    items: Vec<ToolbarItem>,
    colors: Option<ToolbarThemeData>,
    content_inset: Option<Space>,
    overflow: Option<ToolbarOverflow>,
}

impl Toolbar {
    fn new(items: Vec<ToolbarItem>) -> Self {
        Self {
            items,
            colors: None,
            content_inset: None,
            overflow: None,
        }
    }

    /// Lets the bar give way when it runs out of room: what does not fit
    /// folds into a trailing ⋯ menu instead of drawing over its neighbours.
    ///
    /// The measurements live in `state`, held by the app, because they come
    /// back from layout a frame later — so the first frame shows everything
    /// and the one after is right. A bar without this keeps its items
    /// whatever the width, which is what every bar did before.
    ///
    /// Order what gives way with [`ToolbarItem::priority`].
    pub fn overflow(mut self, state: &ToolbarOverflow) -> Self {
        self.overflow = Some(state.clone());
        self
    }

    /// Lines the first item's text up with content that starts `inset`
    /// from the window's edge, and the last item's with content ending
    /// there.
    ///
    /// The bar's own padding puts the first *highlight* at the theme's
    /// inset and the text one button-padding further in. Over a grid or a
    /// page padded by more than that, the text starts a few pixels before
    /// the column below it, and the bar reads as slightly off. Pass the step
    /// the content below is padded by: the text is what the eye lines up.
    pub fn content_inset(mut self, inset: Space) -> Self {
        self.content_inset = Some(inset);
        self
    }

    /// Uses a specific theme.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(ToolbarThemeData::from_theme(theme));
        self
    }

    /// Builds the toolbar view.
    pub fn build(self) -> View {
        let colors = self
            .colors
            .unwrap_or_else(|| ToolbarThemeData::from_theme(&*ThemeContext::current_theme()));
        let tc = &colors;

        let padding_horizontal = self.content_inset.map_or(tc.padding_horizontal, |inset| {
            let inset = ThemeContext::current_theme().tokens().space(inset);
            (inset - tc.item_padding).max(0.0)
        });
        let base_bar = Style::new()
            .row()
            .align(AlignItems::Center)
            .height(tc.height)
            .flex_shrink(0.0)
            .padding_inline(Space::Px(padding_horizontal))
            .gap(Space::Px(tc.item_gap));

        let bar_style = if let Some(mut material) = tc.material.clone() {
            if tc.border_width > 0.0 {
                material = material.border_bottom(tc.border_width, tc.border_color);
            }
            base_bar
                .background(Color::TRANSPARENT)
                .with_material(material)
        } else {
            base_bar
                .background(tc.background)
                .border_bottom(tc.border_width, tc.border_color)
        };

        let children = build_children(self.items, self.overflow.as_ref(), padding_horizontal, tc);

        let mut toolbar_view = View::new().style(bar_style).children(children);
        if let Some(overflow) = &self.overflow {
            toolbar_view = toolbar_view.key(overflow.key().to_owned());
        }

        {
            toolbar_view = toolbar_view.role(Role::Toolbar).label("Toolbar");
        }

        toolbar_view
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a toolbar with the given items.
///
/// # Example
///
/// ```ignore
/// toolbar(vec![
///     ToolbarItem::icon(IconSource::Glyph('💾'), "Save", || {}),
///     ToolbarItem::Separator,
///     ToolbarItem::Spacer,
///     ToolbarItem::icon(IconSource::Glyph('⚙'), "Settings", || {}),
/// ]).build()
/// ```
pub fn toolbar(items: Vec<ToolbarItem>) -> Toolbar {
    Toolbar::new(items)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolbar_empty() {
        let _view = toolbar(vec![]).build();
    }

    #[test]
    fn toolbar_with_icon_buttons() {
        let _view = toolbar(vec![
            ToolbarItem::icon(IconSource::Glyph('\u{21B6}'), "Undo", || {}),
            ToolbarItem::icon(IconSource::Glyph('\u{21B7}'), "Redo", || {}),
        ])
        .build();
    }

    #[test]
    fn toolbar_with_text_buttons() {
        let _view = toolbar(vec![
            ToolbarItem::text("New", || {}),
            ToolbarItem::text("Open", || {}),
        ])
        .build();
    }

    #[test]
    fn toolbar_with_separator_and_spacer() {
        let _view = toolbar(vec![
            ToolbarItem::icon(IconSource::Glyph('A'), "Copy", || {}),
            ToolbarItem::Separator,
            ToolbarItem::Spacer,
            ToolbarItem::icon(IconSource::Glyph('B'), "Settings", || {}),
        ])
        .build();
    }

    /// The axis and the value are one item, and the pair reads as it did when
    /// every bar spelled it out: the axis before the trigger, in the bar's own
    /// label rhythm.
    #[test]
    fn a_select_item_shows_its_axis_and_its_value() {
        let selected = Signal::new(Some(1));
        let view = toolbar(vec![ToolbarItem::select(
            "Sort",
            ["Name", "Pixels"],
            &selected,
        )])
        .build();
        let mut tree = lumina::ViewTree::new(view).expect("builds a tree");
        tree.compute_layout(400.0, 60.0).expect("layout");

        let mut texts = Vec::new();
        tree.for_each_view(|v| {
            if let Some(content) = v.text_content() {
                texts.push(content.text.clone());
            }
        });
        assert!(
            texts.iter().any(|t| t == "Sort"),
            "the axis is named: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t == "Pixels"),
            "the trigger shows the current value: {texts:?}"
        );
    }

    /// A toggle has to *report* its state, not just carry it: an Info button
    /// that looks identical open and closed tells a sighted user nothing, and
    /// a plain `Role::Button` tells a screen reader nothing.
    #[test]
    fn a_toggle_announces_whether_it_is_engaged() {
        let checked = |on: bool| {
            let view = toolbar(vec![
                ToolbarItem::text("Info", || {})
                    .toggled(on)
                    .with_tooltip("Photograph information"),
            ])
            .build();
            let tree = lumina::ViewTree::new(view).expect("tree");
            let id = tree
                .id_for_key("tb-Info")
                .expect("the tooltip keys its trigger");
            tree.get_a11y(id).expect("a11y attrs").checked
        };

        assert_eq!(checked(true), Some(true));
        assert_eq!(checked(false), Some(false));
    }

    /// A plain button is not a toggle that happens to be off. Reporting
    /// `Toggled::False` on Open… would announce a two-state control that
    /// does not exist.
    #[test]
    fn a_plain_button_reports_no_toggle_state() {
        let view = toolbar(vec![
            ToolbarItem::text("Open", || {}).with_tooltip("Open a file"),
        ])
        .build();
        let tree = lumina::ViewTree::new(view).expect("tree");
        let id = tree.id_for_key("tb-Open").expect("keyed by its tooltip");

        assert_eq!(tree.get_a11y(id).expect("a11y attrs").checked, None);
    }

    /// The bar has one rhythm. A label and a select dressed for the bar
    /// land on the height of the text button beside them, so the three read
    /// as one row — the failure this pins was a 36px bordered field between
    /// 32px quiet buttons, held open to the menu's minimum width.
    #[test]
    fn a_label_and_a_toolbar_select_share_the_text_buttons_height() {
        use crate::widgets::select;
        use lumina::{Signal, Style, ViewTree};

        let selected = Signal::new(Some(0));
        let open = Signal::new(false);
        let root = View::new()
            .style(Style::new().width(600.0).height(60.0))
            .child(
                toolbar(vec![
                    ToolbarItem::text("Open", || {}).with_tooltip("Open"),
                    ToolbarItem::label("Sort"),
                    ToolbarItem::custom(
                        select(&["Name", "Pixels"], &selected, &open)
                            .in_toolbar()
                            .build()
                            .key("sort"),
                    ),
                ])
                .build(),
            );
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(600.0, 60.0).expect("layout");

        let bounds = |key: &str| {
            let id = tree
                .id_for_key(key)
                .unwrap_or_else(|| panic!("{key} is keyed"));
            tree.get_bounds(id).expect("laid out")
        };
        let button = bounds("tb-Open");
        let label = bounds("tb-label-Sort");
        let trigger = bounds("sort");

        assert_eq!(label.height, button.height, "label matches the button");
        assert_eq!(trigger.height, button.height, "trigger matches the button");
        assert_eq!(label.y, button.y, "and sits on the same line");
        assert_eq!(trigger.y, button.y);
        assert!(
            trigger.width < 120.0,
            "a toolbar trigger is as wide as its value, not the menu ({})",
            trigger.width
        );
    }

    /// A label is text, not a button: no role, so a screen reader reads it
    /// as the word it is rather than announcing a control that does nothing.
    #[test]
    fn a_label_is_not_announced_as_a_control() {
        let view = toolbar(vec![ToolbarItem::label("Sort")]).build();
        let tree = lumina::ViewTree::new(view).expect("tree");
        let id = tree.id_for_key("tb-label-Sort").expect("keyed");
        assert!(
            tree.get_a11y(id)
                .is_none_or(|a| a.role == Role::GenericContainer)
        );
    }

    /// The inset aligns the *text*, so the bar's padding is the inset less
    /// the button's own padding — and never negative when a theme's button
    /// padding is wider than the inset asked for.
    #[test]
    fn content_inset_lands_the_first_label_on_the_column() {
        use lumina::{Style, ViewTree};

        let root = View::new()
            .style(Style::new().width(600.0).height(60.0))
            .child(
                toolbar(vec![ToolbarItem::text("Open", || {}).with_tooltip("Open")])
                    .content_inset(Space::Px(24.0))
                    .build(),
            );
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(600.0, 60.0).expect("layout");
        let id = tree.id_for_key("tb-Open").expect("keyed");
        let button = tree.get_bounds(id).expect("laid out");
        let padding = ToolbarThemeData::from_theme(&*ThemeContext::current_theme()).item_padding;
        assert_eq!(button.x + padding, 24.0);

        let tight = toolbar(vec![]).content_inset(Space::Px(0.0)).build();
        let _ = ViewTree::new(tight).expect("a zero inset clamps rather than fails");
    }

    #[test]
    fn toolbar_disabled_button() {
        let _view = toolbar(vec![ToolbarItem::icon_disabled(
            IconSource::Glyph('P'),
            "Paste",
        )])
        .build();
    }

    #[test]
    fn segmented_item_centers_vertically_and_folds_into_checked_submenu() {
        use lumina::{Style, ViewTree};
        use std::cell::Cell;

        let mode = Signal::new(1usize);
        let changed = Rc::new(Cell::new(None));
        let changed_cb = changed.clone();

        let item = ToolbarItem::segmented("View", ["List", "Grid", "Split"], &mode)
            .icons([
                IconSource::glyph('L'),
                IconSource::glyph('G'),
                IconSource::glyph('S'),
            ])
            .on_change(move |idx| changed_cb.set(Some(idx)));

        assert!(item.folds());
        assert!(item.has_menu_form());

        // Overflow menu form is a submenu titled "View" with active index 1 checked.
        let Some(MenuEntry::Item(menu_row)) = menu_form(&item) else {
            panic!("expected submenu item for folded segmented control");
        };
        assert_eq!(menu_row.label, "View");
        let sub = menu_row.submenu.expect("submenu entries");
        assert_eq!(sub.len(), 3);
        let checked: Vec<bool> = sub
            .iter()
            .map(|e| match e {
                MenuEntry::Item(i) => i.checked == Some(true),
                _ => false,
            })
            .collect();
        assert_eq!(checked, vec![false, true, false]);

        // Invoking folded submenu entry 2 updates the signal and calls on_change.
        if let MenuEntry::Item(entry) = &sub[2] {
            (entry.action.as_ref().expect("action"))();
        }
        assert_eq!(mode.get_untracked(), 2);
        assert_eq!(changed.get(), Some(2));

        // Rendered inside a toolbar, the segmented control is vertically centered.
        let root = View::new()
            .style(Style::new().width(500.0).height(60.0))
            .child(
                toolbar(vec![item, ToolbarItem::text("Export", || {})])
                    .build()
                    .key("tb-bar"),
            );
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(500.0, 60.0).expect("layout");
        let bar_id = tree.id_for_key("tb-bar").expect("bar keyed");
        let seg_id = tree.id_for_key("tb-seg-View").expect("seg keyed");
        let bar_b = tree.get_bounds(bar_id).expect("bar bounds");
        let seg_b = tree.get_bounds(seg_id).expect("seg bounds");
        let bar_cy = bar_b.y + bar_b.height * 0.5;
        let seg_cy = seg_b.y + seg_b.height * 0.5;
        assert!(
            (seg_cy - bar_cy).abs() <= 0.5,
            "segmented toolbar item should center vertically: seg_cy={seg_cy}, bar_cy={bar_cy}"
        );
    }

    #[test]
    fn toolbar_select_forwards_axis_name_as_combobox_a11y_label() {
        fn find_combobox_label(view: &View) -> Option<String> {
            if view.a11y().role == Role::ComboBox {
                return view.a11y().label.clone();
            }
            view.child_views().iter().find_map(find_combobox_label)
        }

        let sel = Signal::new(Some(0usize));
        let bar = toolbar(vec![ToolbarItem::select("Sort", ["Name", "Size"], &sel)]).build();
        assert_eq!(find_combobox_label(&bar).as_deref(), Some("Sort"));
    }
}
