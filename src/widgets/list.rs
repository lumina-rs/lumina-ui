//! Selectable list: `virtual_list` plus a selection model and keyboard
//! navigation.
//!
//! [`list_view`] takes a [`ListState`] — the scroll state the visible window
//! derives from, and the selection signal the rows read and write — a shared
//! slice of [`ListItem`]s, and a closure that renders one item's content. It
//! owns the row chrome: selection and hover highlights, stripes, the click
//! model, activation, and the accessibility roles.
//!
//! # Interaction model
//!
//! - **Click** selects one row; **Cmd/Ctrl+click** toggles a row in the
//!   selection; **Shift+click** selects the range from the anchor.
//! - **Arrows**, **Page Up/Down**, **Home/End** move the focused row and
//!   scroll it into view; **Shift** extends the range. **Cmd/Ctrl+A** selects
//!   all, **Escape** clears.
//! - **Double-click** or **Enter** *activates* the focused row — the "open"
//!   action, reported through [`on_activate`](ListView::on_activate).
//!
//! Selection lives in data space: item ids, never row positions or views.
//! Clicks on controls inside a row reach those controls; the row's own
//! handler runs only for clicks on its passive content.
//!
//! # Example
//!
//! ```ignore
//! use std::rc::Rc;
//! use lumina_ui::prelude::*;
//!
//! let state = ListState::new();
//! let items: Rc<[ListItem<String>]> = (0..10_000)
//!     .map(|i| ListItem::new(i, format!("Item {i}")))
//!     .collect();
//!
//! lumina_ui::app("Items")
//!     .build(move |_| {
//!         list_view(&state, items.clone(), |data, _selected| label(data).build())
//!             .on_activate(|id| println!("open {id}"))
//!             .build()
//!     })
//!     .run();
//! ```

use std::collections::HashSet;
use std::rc::Rc;

use lumina::{
    AccessibilityAttrs, Color, CursorStyle, EventResult, JustifyContent, Key, KeyEvent, Position,
    Radius, Role, Signal, Style, StyleOverride, View,
};

use crate::theme::{FocusIndicatorStyle, Gloss, ScrollOverscroll, Space, Theme, ThemeContext};
use crate::widgets::scrollbar::ScrollbarConfig;
use crate::widgets::virtual_list::{RowExtent, VirtualListState, virtual_list};

// =============================================================================
// List Item
// =============================================================================

/// A single item in a list.
///
/// Items have a unique `id` used for:
/// - Stable View keys (preserving state across rebuilds)
/// - Selection tracking
/// - Event callbacks
#[derive(Debug, Clone)]
pub struct ListItem<T> {
    /// Unique identifier for this item.
    pub id: u64,
    /// User-provided data for this item.
    pub data: T,
}

impl<T> ListItem<T> {
    /// Creates a new list item with the given ID and data.
    pub fn new(id: u64, data: T) -> Self {
        Self { id, data }
    }
}

// =============================================================================
// Selection State
// =============================================================================

/// Selection state for multi-select lists.
///
/// Tracks which items are selected and maintains an anchor point for
/// Shift+click range selection.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SelectionState {
    /// Set of selected item IDs.
    pub selected: HashSet<u64>,
    /// Anchor item for range selection (Shift+click).
    pub anchor: Option<u64>,
    /// Last focused item (for keyboard navigation).
    pub focused: Option<u64>,
}

impl SelectionState {
    /// Creates an empty selection state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a selection with a single item selected.
    pub fn with_selected(id: u64) -> Self {
        let mut selected = HashSet::new();
        selected.insert(id);
        Self {
            selected,
            anchor: Some(id),
            focused: Some(id),
        }
    }

    /// Returns whether the given item is selected.
    pub fn is_selected(&self, id: u64) -> bool {
        self.selected.contains(&id)
    }

    /// Selects a single item, clearing other selections.
    pub fn select_single(&mut self, id: u64) {
        self.selected.clear();
        self.selected.insert(id);
        self.anchor = Some(id);
        self.focused = Some(id);
    }

    /// Toggles selection of an item (for Cmd/Ctrl+click).
    pub fn toggle(&mut self, id: u64) {
        if self.selected.contains(&id) {
            self.selected.remove(&id);
        } else {
            self.selected.insert(id);
        }
        self.anchor = Some(id);
        self.focused = Some(id);
    }

    /// Selects a range of items (for Shift+click).
    ///
    /// Requires item IDs in order to determine the range.
    pub fn select_range(&mut self, target_id: u64, item_ids: &[u64]) {
        let Some(anchor_id) = self.anchor else {
            self.select_single(target_id);
            return;
        };

        let anchor_idx = item_ids.iter().position(|&id| id == anchor_id);
        let target_idx = item_ids.iter().position(|&id| id == target_id);

        match (anchor_idx, target_idx) {
            (Some(a), Some(t)) => self.select_range_between(a, t, |i| item_ids[i]),
            _ => self.select_single(target_id),
        }
    }

    /// Selects every item between two positions, inclusive, keeping the
    /// anchor and focusing the target. `id_at` maps a position to its id, so
    /// a long list never materializes an id slice for one Shift+click.
    pub fn select_range_between(
        &mut self,
        anchor_index: usize,
        target_index: usize,
        id_at: impl Fn(usize) -> u64,
    ) {
        let (start, end) = if anchor_index <= target_index {
            (anchor_index, target_index)
        } else {
            (target_index, anchor_index)
        };
        self.selected.clear();
        self.selected.extend((start..=end).map(&id_at));
        self.focused = Some(id_at(target_index));
    }

    /// Selects all items.
    pub fn select_all(&mut self, item_ids: &[u64]) {
        self.select_all_by(item_ids.len(), |i| item_ids[i]);
    }

    /// Selects all `len` items, ids given by position.
    pub fn select_all_by(&mut self, len: usize, id_at: impl Fn(usize) -> u64) {
        self.selected.clear();
        self.selected.extend((0..len).map(id_at));
    }

    /// Clears all selections.
    pub fn clear(&mut self) {
        self.selected.clear();
        self.anchor = None;
    }
}

// =============================================================================
// List State
// =============================================================================

/// Persistent state of a [`list_view`]: the rows' scroll state and the
/// selection. Construct once and hold it across rebuilds; clones share the
/// same signals.
#[derive(Debug, Clone)]
pub struct ListState {
    /// Scroll position, measured viewport, and row layout.
    pub rows: VirtualListState,
    /// Selected ids, range anchor, and keyboard focus.
    pub selection: Signal<SelectionState>,
}

impl Default for ListState {
    fn default() -> Self {
        Self::new()
    }
}

impl ListState {
    /// Fresh state: nothing selected, scrolled to the top.
    pub fn new() -> Self {
        Self {
            rows: VirtualListState::new(),
            selection: Signal::new(SelectionState::new()),
        }
    }

    /// State with one item selected and focused.
    pub fn with_selected(id: u64) -> Self {
        Self {
            rows: VirtualListState::new(),
            selection: Signal::new(SelectionState::with_selected(id)),
        }
    }

    /// State around an existing selection signal, for a list whose selection
    /// other widgets share.
    pub fn with_selection(selection: &Signal<SelectionState>) -> Self {
        Self {
            rows: VirtualListState::new(),
            selection: selection.clone(),
        }
    }
}

// =============================================================================
// Theme Colors
// =============================================================================

#[derive(Debug, Clone)]
struct ListThemeColors {
    text: Color,
    selected_text: Color,
    selected_secondary_text: Color,
    hover_background: Color,
    selected_background: Color,
    selected_gloss: Option<Gloss>,
    item_radius: f32,
    item_padding: f32,
    highlight_inset: f32,
    striped: bool,
    stripe_color: Color,
    focus_style: FocusIndicatorStyle,
    focus_ring: Color,
    focus_width: f32,
    focus_offset: f32,
}

impl ListThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.list().debug_validate();
        let colors = theme.colors();
        let list = theme.list();
        let focus = theme.focus_ring();
        let (selected_background, selected_inks) = list.resolved_selection_with_secondary(colors);

        Self {
            text: colors.text,
            selected_text: selected_inks.primary,
            selected_secondary_text: selected_inks.secondary,
            hover_background: list.hover_background.unwrap_or(colors.hover_overlay),
            selected_gloss: list.selected_gloss.clone(),
            selected_background,
            item_radius: list.item_radius,
            item_padding: list.item_padding,
            highlight_inset: list.highlight_inset,
            striped: list.striped,
            stripe_color: list.stripe_color.unwrap_or(colors.row_stripe),
            focus_style: focus.style,
            focus_ring: focus.color,
            focus_width: focus.width,
            focus_offset: focus.offset,
        }
    }
}

const DEFAULT_ITEM_HEIGHT: f32 = 44.0;

// =============================================================================
// ListView Builder
// =============================================================================

/// Builder for selectable lists. Created by [`list_view`].
pub struct ListView<T, F> {
    state: ListState,
    items: Rc<[ListItem<T>]>,
    render: F,
    key: Option<String>,
    extent: RowExtent<T>,
    viewport_height: Option<f32>,
    show_scrollbar: bool,
    striped: Option<bool>,
    colors: Option<ListThemeColors>,
    scrollbar_config: Option<ScrollbarConfig>,
    overscroll: Option<ScrollOverscroll>,
    on_activate: Option<Rc<dyn Fn(u64)>>,
}

/// Creates a selectable list of `items`.
///
/// `render` receives an item's data and whether it is selected, and returns
/// the row's content; the list wraps it in the row chrome. Text in it that
/// sets no colour, a plain [`label`](crate::label), takes the row's, which
/// turns to the theme's selected text on a selected row. Items convert from
/// a `Vec`, a slice (cloned), or an `Rc<[_]>` held outside the build.
pub fn list_view<T, F>(
    state: &ListState,
    items: impl Into<Rc<[ListItem<T>]>>,
    render: F,
) -> ListView<T, F>
where
    T: 'static,
    F: Fn(&T, bool) -> View + Clone + 'static,
{
    ListView {
        state: state.clone(),
        items: items.into(),
        render,
        key: None,
        extent: RowExtent::Fixed(DEFAULT_ITEM_HEIGHT),
        viewport_height: None,
        show_scrollbar: true,
        striped: None,
        colors: None,
        scrollbar_config: None,
        overscroll: None,
        on_activate: None,
    }
}

impl<T, F> ListView<T, F>
where
    T: 'static,
    F: Fn(&T, bool) -> View + Clone + 'static,
{
    /// Stable key for the list. Defaults to a positional widget key.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets a callback for item activation — double-clicking an item, or
    /// pressing Enter with the list focused. Distinct from selection (a single
    /// click): activation is the "open this item" action.
    pub fn on_activate<C: Fn(u64) + 'static>(mut self, callback: C) -> Self {
        self.on_activate = Some(Rc::new(callback));
        self
    }

    /// Sets whether to show the scrollbar (default: true).
    pub fn show_scrollbar(mut self, show: bool) -> Self {
        self.show_scrollbar = show;
        self
    }

    /// Colors, scrollbar, and overscroll from a theme. Default: the ambient
    /// theme at build time.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(ListThemeColors::from_theme(theme));
        self.scrollbar_config = Some(ScrollbarConfig::from_theme(theme));
        self.overscroll = Some(theme.scroll_overscroll());
        self
    }

    /// Overscroll behavior, overriding the theme's.
    pub fn overscroll(mut self, mode: ScrollOverscroll) -> Self {
        self.overscroll = Some(mode);
        self
    }

    /// Every row the same height. Default 44px.
    pub fn item_height(mut self, height: f32) -> Self {
        self.extent = RowExtent::Fixed(height);
        self
    }

    /// Row heights: fixed, per item, or auto-measured ([`RowExtent::Estimated`]).
    pub fn row_extent(mut self, extent: RowExtent<T>) -> Self {
        self.extent = extent;
        self
    }

    /// Pins the visible height instead of filling the parent.
    ///
    /// By default a list **fills its parent** and learns its height from
    /// layout; a fixed height sizes it to a set number of rows.
    pub fn viewport_height(mut self, height: f32) -> Self {
        self.viewport_height = Some(height);
        self
    }

    /// Stripes alternate rows, or doesn't, whatever the theme's
    /// [`striped`](crate::theme::ListTheme::striped) says.
    pub fn striped(mut self, enabled: bool) -> Self {
        self.striped = Some(enabled);
        self
    }

    /// Builds the list View.
    pub fn build(self) -> View {
        let explicit_colors = self.colors;
        let colors = explicit_colors
            .clone()
            .unwrap_or_else(|| ListThemeColors::from_theme(&*ThemeContext::current_theme()));
        let key = self.key.unwrap_or_else(|| {
            crate::widgets::claim_scoped_key(&format!("list-{:?}", self.state.selection.id()), None)
        });

        let state = self.state;
        let items = self.items;
        let total_items = items.len();
        let render = self.render;
        let explicit_striped = self.striped;
        let on_activate = self.on_activate;
        let selection = state.selection.clone();

        let row = {
            let selection = selection.clone();
            let items = Rc::clone(&items);
            let on_activate = on_activate.clone();
            move |index: usize, item: &ListItem<T>| -> View {
                let colors = explicit_colors.clone().unwrap_or_else(|| {
                    ListThemeColors::from_theme(&*ThemeContext::current_theme())
                });
                let striped = explicit_striped.unwrap_or(colors.striped);
                let is_selected = selection.get().is_selected(item.id);
                let content = {
                    let _ink_guard = is_selected.then(|| {
                        crate::theme::enter_selection_ink_scope(crate::theme::SelectionInks {
                            primary: colors.selected_text,
                            secondary: colors.selected_secondary_text,
                        })
                    });
                    render(&item.data, is_selected)
                };

                let bg = if is_selected {
                    colors.selected_background
                } else if striped && index % 2 == 1 {
                    colors.stripe_color
                } else {
                    Color::TRANSPARENT
                };
                // The row is its own highlight: interactive styles make a
                // view a hit target, so the handlers and the highlight must
                // sit on the same view. The theme's inset comes from margins,
                // and the padding inside them makes the content's inset from
                // the list's edge the theme's item padding, as a tree row's.
                let text = if is_selected {
                    colors.selected_text
                } else {
                    colors.text
                };
                let padding = Space::Px(colors.item_padding - colors.highlight_inset);
                let row_style = Style::new()
                    .column()
                    .justify(JustifyContent::Center)
                    .margin_inline(colors.highlight_inset)
                    .padding_inline(padding)
                    .corner_radius(Radius::Px(colors.item_radius))
                    .text_color(text)
                    .cursor(CursorStyle::Pointer);
                let row_style = match colors.selected_gloss.as_ref().filter(|_| is_selected) {
                    Some(gloss) => gloss.apply(row_style),
                    None => row_style.background(bg),
                };
                let item_id = item.id;
                let hover_bg = if is_selected {
                    colors.hover_background
                } else {
                    crate::theme::composite_over_srgb(colors.hover_background, bg)
                };
                let mut row = View::new()
                    .style(row_style)
                    .child(content)
                    .hover_style(StyleOverride::new().background(hover_bg))
                    .accessibility(
                        AccessibilityAttrs::new()
                            .role(Role::ListItem)
                            .label(format!("item {} of {}", index + 1, total_items))
                            .selected(is_selected),
                    );
                // A glossy selection is a gradient, and `StyleOverride` can
                // only animate flat colors — the gradient would paint over any
                // background it set. Selection redraws through the selection
                // signal instead, so the state override is simply dropped.
                if colors.selected_gloss.is_none() {
                    row = row.selected_style(
                        StyleOverride::new().background(colors.selected_background),
                    );
                }

                row = row.on_click_event({
                    let selection = selection.clone();
                    let items = Rc::clone(&items);
                    move |event| {
                        let mut sel = selection.get();
                        if event.modifiers.meta || event.modifiers.ctrl {
                            sel.toggle(item_id);
                        } else if event.modifiers.shift {
                            match sel.anchor.and_then(|id| index_of(&items, id)) {
                                Some(anchor) => {
                                    sel.select_range_between(anchor, index, |i| items[i].id)
                                }
                                None => sel.select_single(item_id),
                            }
                        } else {
                            sel.select_single(item_id);
                        }
                        selection.set(sel);
                        EventResult::Consume
                    }
                });

                // Double-click activates the item — the "open" action, separate
                // from the single-click selection above.
                if let Some(activate) = &on_activate {
                    let activate = activate.clone();
                    row = row.on_double_click(move |_| {
                        activate(item_id);
                        EventResult::Consume
                    });
                }

                row
            }
        };

        let mut rows = virtual_list(&state.rows, Rc::clone(&items), row)
            .key(format!("{key}-rows"))
            .extent(self.extent)
            .show_scrollbar(self.show_scrollbar)
            // The list navigates by the keys the viewport would scroll by,
            // and scrolls through its selection instead.
            .keyboard_scroll(false);
        if let Some(config) = self.scrollbar_config {
            rows = rows.scrollbar_config(config);
        }
        if let Some(mode) = self.overscroll {
            rows = rows.overscroll(mode);
        }
        if let Some(px) = self.viewport_height {
            rows = rows.viewport_height(px);
        }
        let rows = rows.build();

        // The focusable wrapper carries the keyboard model: keys reach it from
        // a focused row as well as when it holds focus itself.
        let mut outer_style = Style::new()
            .column()
            .width_percent(100.0)
            .position(Position::Relative);
        outer_style = match self.viewport_height {
            Some(px) => outer_style.height(px),
            None => outer_style.flex_grow(1.0).flex_shrink(1.0).min_height(0.0),
        };
        let outer = super::focus::focus_on_itself(
            View::new()
                .key(key)
                .style(outer_style)
                .child(rows)
                .role(Role::List)
                .label(format!("List, {total_items} items"))
                .focusable(true),
            colors.focus_style,
            colors.focus_width,
            colors.focus_ring,
            colors.focus_offset,
        );

        outer
            .on_command({
                let items = Rc::clone(&items);
                let selection = selection.clone();
                move |cmd| {
                    if cmd == lumina::StandardCommand::SelectAll && !items.is_empty() {
                        let mut sel = selection.get();
                        sel.select_all_by(items.len(), |i| items[i].id);
                        selection.set(sel);
                        return EventResult::Consume;
                    }
                    EventResult::Propagate
                }
            })
            .on_key_down({
                let rows_state = state.rows.clone();
                move |event| {
                    let KeyEvent::Down { key, modifiers } = event else {
                        return EventResult::Propagate;
                    };
                    if items.is_empty() {
                        return EventResult::Propagate;
                    }

                    let mut sel = selection.get();
                    let current = sel.focused.and_then(|id| index_of(&items, id)).unwrap_or(0);
                    let last = items.len() - 1;
                    let page = page_rows(&rows_state);

                    let target = match key {
                        Key::Down => (current + 1).min(last),
                        Key::Up => current.saturating_sub(1),
                        Key::PageDown => (current + page).min(last),
                        Key::PageUp => current.saturating_sub(page),
                        Key::Home => 0,
                        Key::End => last,
                        Key::A if modifiers.meta || modifiers.ctrl => {
                            sel.select_all_by(items.len(), |i| items[i].id);
                            selection.set(sel);
                            return EventResult::Consume;
                        }
                        // Escape with nothing to clear is not the list's: it goes
                        // on to a dialog or the app's back.
                        Key::Escape if !sel.selected.is_empty() => {
                            sel.clear();
                            selection.set(sel);
                            return EventResult::Consume;
                        }
                        Key::Enter => {
                            if let (Some(activate), Some(id)) = (&on_activate, sel.focused) {
                                activate(id);
                                return EventResult::Consume;
                            }
                            return EventResult::Propagate;
                        }
                        _ => return EventResult::Propagate,
                    };

                    if modifiers.shift {
                        let anchor = sel
                            .anchor
                            .and_then(|id| index_of(&items, id))
                            .unwrap_or(current);
                        sel.select_range_between(anchor, target, |i| items[i].id);
                    } else {
                        sel.select_single(items[target].id);
                    }
                    selection.set(sel);
                    rows_state.scroll_to_index(target, false);
                    EventResult::Consume
                }
            })
    }
}

/// Position of the item with `id`, searched only on user input.
fn index_of<T>(items: &[ListItem<T>], id: u64) -> Option<usize> {
    items.iter().position(|item| item.id == id)
}

/// Rows in one page: the viewport over the mean row height, at least one.
fn page_rows(rows: &VirtualListState) -> usize {
    let viewport = rows.viewport_size().get_untracked().height;
    rows.layout()
        .filter(|layout| !layout.is_empty() && layout.total() > 0.0)
        .map(|layout| {
            let mean = layout.total() / layout.len() as f32;
            ((viewport / mean).floor() as usize).max(1)
        })
        .unwrap_or(1)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use lumina::api::events::{PointerEvent, PointerEventKind};
    use lumina::{InteractionContext, Modifiers, ViewTree};

    fn make_items(count: u64) -> Rc<[ListItem<String>]> {
        (0..count)
            .map(|i| ListItem::new(i, format!("Item {i}")))
            .collect()
    }

    fn laid_out_in(view: View, width: f32, height: f32) -> ViewTree {
        let root = View::new()
            .style(Style::new().width(width).height(height))
            .child(view);
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(width, height).expect("layout");
        tree
    }

    #[test]
    fn selection_state_single() {
        let mut state = SelectionState::new();
        state.select_single(5);
        assert!(state.is_selected(5));
        assert!(!state.is_selected(3));
    }

    #[test]
    fn selection_state_toggle() {
        let mut state = SelectionState::new();
        state.toggle(1);
        state.toggle(2);
        assert!(state.is_selected(1));
        assert!(state.is_selected(2));
        state.toggle(1);
        assert!(!state.is_selected(1));
    }

    #[test]
    fn selection_state_range() {
        let ids: Vec<u64> = (0..10).collect();
        let mut state = SelectionState::new();
        state.select_single(2);
        state.select_range(5, &ids);
        assert!(state.is_selected(2));
        assert!(state.is_selected(3));
        assert!(state.is_selected(4));
        assert!(state.is_selected(5));
        assert!(!state.is_selected(6));
        assert_eq!(state.anchor, Some(2), "the anchor survives a range");
        assert_eq!(state.focused, Some(5));
    }

    #[test]
    fn range_between_runs_either_direction_without_an_id_slice() {
        let mut state = SelectionState::new();
        state.select_single(7);
        state.select_range_between(7, 3, |i| i as u64 * 10);
        let mut got: Vec<u64> = state.selected.iter().copied().collect();
        got.sort_unstable();
        assert_eq!(got, vec![30, 40, 50, 60, 70]);
        assert_eq!(state.focused, Some(30));

        state.select_all_by(3, |i| i as u64);
        assert_eq!(state.selected.len(), 3);
    }

    /// A plain label takes its row's text colour: the theme's selected text
    /// on a selected row, its text on the rest.
    #[test]
    fn a_plain_label_takes_its_rows_text_colour() {
        let theme = ThemeContext::current_theme();
        let (text, selected) = (
            theme.colors().text,
            theme
                .list()
                .selected_text
                .expect("the theme flips selected text"),
        );
        assert_ne!(text, selected);
        let state = ListState::with_selected(1);
        let view = list_view(&state, make_items(3), |data, _| crate::label(data).build()).build();
        let tree = laid_out_in(view, 300.0, 400.0);
        let drawn = tree.generate_positioned_text(None);
        let color_of = |s: &str| drawn.iter().find(|t| t.text == s).expect("drawn").color;
        let rgba = |c: Color| [c.linear_r(), c.linear_g(), c.linear_b(), c.alpha()];
        assert_eq!(color_of("Item 1"), rgba(selected));
        assert_eq!(color_of("Item 0"), rgba(text));
    }

    #[test]
    fn list_view_fills_by_default() {
        let state = ListState::new();
        let view = list_view(&state, make_items(100), |data, _| {
            View::new().text(data.clone())
        })
        .key("l")
        .build();
        let tree = laid_out_in(view, 300.0, 400.0);
        let (_, outer) = tree.view_by_key("l").expect("list");
        assert_eq!(outer.height, 400.0, "a fresh list fills its container");
        assert!(tree.id_for_key("l-rows-row-0").is_some());
    }

    /// A list that says nothing stripes as its theme does, in the theme's
    /// row stripe, and a list that says otherwise wins.
    #[test]
    fn a_list_stripes_as_its_theme_says_unless_told() {
        let theme = crate::theme::DefaultTheme {
            list: crate::theme::ListTheme {
                striped: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let row_fill = |striped: Option<bool>| {
            let mut list = list_view(&ListState::new(), make_items(4), |data, _| {
                View::new().text(data.clone())
            })
            .key("l")
            .theme(&theme);
            if let Some(striped) = striped {
                list = list.striped(striped);
            }
            let tree = laid_out_in(list.build(), 300.0, 400.0);
            let row = tree.id_for_key("l-rows-row-1").expect("row 1");
            tree.get_style(row).expect("a style").background
        };
        assert_eq!(row_fill(None), theme.colors.row_stripe, "the theme stripes");
        assert_eq!(
            row_fill(Some(false)),
            Color::TRANSPARENT,
            "the list says no"
        );
    }

    #[test]
    fn viewport_height_opts_out_of_fill() {
        let state = ListState::new();
        let view = list_view(&state, make_items(10), |data, _| {
            View::new().text(data.clone())
        })
        .key("l")
        .viewport_height(200.0)
        .build();
        let tree = laid_out_in(view, 300.0, 400.0);
        let (_, outer) = tree.view_by_key("l").expect("list");
        assert_eq!(outer.height, 200.0);
    }

    /// Five 20px rows in a 200px list: row `i` spans `y = 20i .. 20i + 20`.
    fn five_rows(
        state: &ListState,
        render: impl Fn(&String, bool) -> View + Clone + 'static,
    ) -> ViewTree {
        let view = list_view(state, make_items(5), render)
            .key("l")
            .item_height(20.0)
            .viewport_height(200.0)
            .build();
        laid_out_in(view, 300.0, 200.0)
    }

    fn click(tree: &mut ViewTree, x: f32, y: f32, modify: impl Fn(&mut Modifiers)) {
        let mut ctx = InteractionContext::new();
        let mut event = PointerEvent::new(x, y);
        modify(&mut event.modifiers);
        tree.handle_pointer_event(&mut ctx, event, PointerEventKind::Down);
        tree.handle_pointer_event(&mut ctx, event, PointerEventKind::Up);
    }

    /// A list long enough to scroll, with its first row clicked: the click
    /// focuses the row, so every key the list navigates by starts below the
    /// scroll viewport. Returns the tree and the context holding that focus.
    fn clicked_long_list(state: &ListState) -> (ViewTree, InteractionContext) {
        let view = list_view(state, make_items(50), |data, _| {
            View::new().text(data.clone())
        })
        .key("l")
        .item_height(20.0)
        .viewport_height(200.0)
        .build();
        let mut tree = laid_out_in(view, 300.0, 200.0);
        let mut ctx = InteractionContext::new();
        let press = PointerEvent::new(100.0, 10.0);
        tree.handle_pointer_event(&mut ctx, press, PointerEventKind::Down);
        tree.handle_pointer_event(&mut ctx, press, PointerEventKind::Up);
        assert_eq!(state.selection.get().selected, HashSet::from([0]));
        (tree, ctx)
    }

    #[test]
    fn arrows_navigate_after_a_row_is_clicked() {
        let state = ListState::new();
        let (mut tree, mut ctx) = clicked_long_list(&state);

        let down = lumina::KeyEvent::down(Key::Down, Modifiers::default());
        assert!(tree.handle_key_event(&mut ctx, down));

        assert_eq!(state.selection.get().selected, HashSet::from([1]));
    }

    /// Escape clears a selection; with nothing selected it means nothing to
    /// the list, so it goes on to whatever else answers it (app back).
    #[test]
    fn escape_with_nothing_selected_is_not_the_lists() {
        let state = ListState::new();
        let (mut tree, mut ctx) = clicked_long_list(&state);
        let escape = lumina::KeyEvent::down(Key::Escape, Modifiers::default());

        assert!(tree.handle_key_event(&mut ctx, escape.clone()));
        assert!(state.selection.get().selected.is_empty());

        assert!(!tree.handle_key_event(&mut ctx, escape));
    }

    #[test]
    fn clicks_select_toggle_and_range() {
        let state = ListState::new();
        let mut tree = five_rows(&state, |data, _| View::new().text(data.clone()));

        click(&mut tree, 100.0, 10.0, |_| {});
        assert_eq!(state.selection.get().selected, HashSet::from([0]));

        // Ctrl+click is the context click on macOS, so the toggle there is Cmd.
        click(&mut tree, 100.0, 50.0, |m| {
            if cfg!(target_os = "macos") {
                m.meta = true;
            } else {
                m.ctrl = true;
            }
        });
        assert_eq!(state.selection.get().selected, HashSet::from([0, 2]));

        click(&mut tree, 100.0, 90.0, |m| m.shift = true);
        assert_eq!(
            state.selection.get().selected,
            HashSet::from([2, 3, 4]),
            "shift extends from the anchor (the last toggled row)"
        );

        click(&mut tree, 100.0, 30.0, |_| {});
        assert_eq!(state.selection.get().selected, HashSet::from([1]));
    }

    #[test]
    fn a_control_inside_a_row_keeps_its_click() {
        use std::cell::Cell;
        let pressed = Rc::new(Cell::new(0));
        let state = ListState::new();
        let mut tree = five_rows(&state, {
            let pressed = pressed.clone();
            move |data, _| {
                View::new()
                    .style(Style::new().width(60.0).height(20.0))
                    .text(data.clone())
                    .on_click({
                        let pressed = pressed.clone();
                        move || pressed.set(pressed.get() + 1)
                    })
            }
        });

        click(&mut tree, 20.0, 10.0, |_| {});
        assert_eq!(pressed.get(), 1, "the button took the click");
        assert!(state.selection.get().selected.is_empty(), "the row did not");

        click(&mut tree, 200.0, 10.0, |_| {});
        assert_eq!(state.selection.get().selected, HashSet::from([0]));
    }

    #[test]
    fn keyboard_moves_focus_and_activates() {
        use std::cell::Cell;
        let activated = Rc::new(Cell::new(None));
        let state = ListState::new();
        let view = list_view(&state, make_items(5), |data, _| {
            View::new().text(data.clone())
        })
        .key("l")
        .item_height(20.0)
        .viewport_height(200.0)
        .on_activate({
            let activated = activated.clone();
            move |id| activated.set(Some(id))
        })
        .build();
        let mut tree = laid_out_in(view, 300.0, 200.0);
        let mut ctx = InteractionContext::new();
        ctx.set_focused(Some("l"));

        let mut press = |key: Key, shift: bool| {
            let modifiers = Modifiers {
                shift,
                ..Modifiers::default()
            };
            tree.handle_key_event(&mut ctx, KeyEvent::Down { key, modifiers })
        };

        press(Key::Down, false);
        assert_eq!(state.selection.get().focused, Some(1));
        press(Key::Down, true);
        assert_eq!(state.selection.get().selected, HashSet::from([1, 2]));
        press(Key::End, false);
        assert_eq!(state.selection.get().focused, Some(4));
        press(Key::Enter, false);
        assert_eq!(activated.get(), Some(4));
        press(Key::Escape, false);
        assert!(state.selection.get().selected.is_empty());
    }
}
