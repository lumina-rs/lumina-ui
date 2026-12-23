//! View-based table / data grid widget for multi-column data display.
//!
//! Provides a [`table`] builder that creates a virtualized, scrollable table
//! with a fixed header, column resize, sort indicators, row selection,
//! keyboard navigation, and focus indication.
//!
//! Rows are rendered through [`virtual_list`](crate::widgets::virtual_list),
//! inheriting block-quantized windowing, unified runner-driven scroll physics,
//! render-time scrollbar fades, and [`RowExtent`] (including auto-measured
//! variable-height [`RowExtent::Estimated`] rows).
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::{table, TableColumn};
//! use lumina::View;
//!
//! let columns = vec![
//!     TableColumn::new("Name", 200.0),
//!     TableColumn::new("Age", 80.0).sortable(true),
//!     TableColumn::new("Email", 250.0).resizable(true),
//! ];
//!
//! let rows: Vec<Vec<String>> = vec![
//!     vec!["Alice".into(), "30".into(), "alice@example.com".into()],
//!     vec!["Bob".into(), "25".into(), "bob@example.com".into()],
//! ];
//!
//! let view = table(&columns, &rows, |row, col_idx, _selected| {
//!     View::new().text(&row[col_idx])
//! })
//! .viewport_height(400.0)
//! .build();
//! ```

use std::rc::Rc;

use lumina::Role;
use lumina::a11y::SortDirection as A11ySortDirection;
use lumina::{
    AlignItems, Color, CursorStyle, EventResult, Key, KeyEvent, Overflow, PointerEvent, Position,
    SharedViewPool, Signal, Space, Style, StyleOverride, Transition, View,
};

use crate::icons::WidgetIcons;
use crate::theme::{
    FocusIndicatorStyle, ScrollOverscroll, StyledText, TextMetrics, Theme, ThemeContext,
};
use crate::widgets::icon::icon;
use crate::widgets::list::{ListItem, SelectionState};
use crate::widgets::scroll_controller::{ScrollAxis, ScrollController, ScrollState};
use crate::widgets::scrollbar::{ScrollbarConfig, ScrollbarState};
use crate::widgets::virtual_list::{RowExtent, VirtualListState, virtual_list};

const DEFAULT_TABLE_VIEWPORT_HEIGHT: f32 = 400.0;

// =============================================================================
// Sort Direction
// =============================================================================

/// Direction of column sorting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDirection {
    /// Ascending order (A→Z, 0→9).
    Ascending,
    /// Descending order (Z→A, 9→0).
    Descending,
}

// =============================================================================
// Table Column
// =============================================================================

/// Definition of a single table column.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct TableColumn {
    /// Header label text.
    pub header: String,
    /// Column width in logical pixels.
    pub width: f32,
    /// Minimum width when resizing.
    pub min_width: f32,
    /// Maximum width when resizing.
    pub max_width: f32,
    /// Whether this column can be resized by dragging.
    pub resizable: bool,
    /// Whether this column shows a sort indicator and fires sort events.
    pub sortable: bool,
}

impl TableColumn {
    /// Creates a new column with the given header and width.
    pub fn new(header: impl Into<String>, width: f32) -> Self {
        Self {
            header: header.into(),
            width,
            min_width: 40.0,
            max_width: f32::INFINITY,
            resizable: false,
            sortable: false,
        }
    }

    /// Sets whether this column can be resized.
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    /// Sets whether this column is sortable.
    pub fn sortable(mut self, sortable: bool) -> Self {
        self.sortable = sortable;
        self
    }

    /// Sets the minimum width for resize.
    pub fn min_width(mut self, min_width: f32) -> Self {
        self.min_width = min_width;
        self
    }

    /// Sets the maximum width for resize.
    pub fn max_width(mut self, max_width: f32) -> Self {
        self.max_width = max_width;
        self
    }
}

// =============================================================================
// Theme Colors Snapshot
// =============================================================================

/// Snapshot of theme data extracted for table rendering.
#[derive(Debug, Clone)]
struct TableThemeColors {
    header_bg: Color,
    header_text: Color,
    header_font: TextMetrics,
    header_height: f32,
    row_height: f32,
    cell_padding_h: f32,
    cell_padding_v: f32,
    border_color: Color,
    border_width: f32,
    striped: bool,
    stripe_color: Color,
    resize_handle_width: f32,
    resize_handle_color: Color,
    sort_indicator_color: Color,

    // From list theme (for selection)
    hover_bg: Color,
    selected_bg: Color,
    selected_text: Color,
    selected_secondary_text: Color,

    // General
    text_color: Color,
    cell_font: TextMetrics,

    // Focus
    focus_style: FocusIndicatorStyle,
    focus_ring: Color,
    focus_width: f32,
    focus_offset: f32,
}

impl TableThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.table().debug_validate();
        let colors = theme.colors();
        let t = theme.table();
        let list = theme.list();
        let focus = theme.focus_ring();
        let (selected_bg, selected_inks) = list.resolved_selection_with_secondary(colors);

        Self {
            header_bg: t.header_background.unwrap_or(colors.surface),
            header_text: t.header_text_color.unwrap_or(colors.text_secondary),
            header_font: theme.text_style(t.header_text),
            header_height: t.header_height,
            row_height: t.row_height,
            cell_padding_h: t.cell_padding_h,
            cell_padding_v: t.cell_padding_v,
            border_color: t.border_color.unwrap_or(colors.divider),
            border_width: t.border_width,
            striped: t.striped,
            stripe_color: t.stripe_color.unwrap_or(colors.row_stripe),
            resize_handle_width: t.resize_handle_width,
            resize_handle_color: t
                .resize_handle_color
                .unwrap_or(colors.primary.with_alpha(0.4)),
            sort_indicator_color: t.sort_indicator_color.unwrap_or(colors.text_secondary),

            hover_bg: list.hover_background.unwrap_or(colors.hover_overlay),
            selected_bg,
            selected_text: selected_inks.primary,
            selected_secondary_text: selected_inks.secondary,

            text_color: colors.text,
            cell_font: theme.text_style(t.cell_text),

            focus_style: focus.style,
            focus_ring: focus.color,
            focus_width: focus.width,
            focus_offset: focus.offset,
        }
    }
}

// =============================================================================
// Table Builder
// =============================================================================

/// A table builder that creates a `View` when finalized.
///
/// Use [`table`] to create a builder, then configure and call `.build()` to
/// produce the `View`.
pub struct Table<T: Clone + 'static, F: Fn(&T, usize, bool) -> View + 'static> {
    columns: Vec<TableColumn>,
    rows: Vec<T>,
    render_cell: F,
    row_id_fn: Option<Box<dyn Fn(&T, usize) -> u64>>,
    key: Option<String>,
    viewport_height: Option<f32>,
    extent: Option<RowExtent<T>>,
    overscan: Option<usize>,
    show_scrollbar: bool,
    selection: Option<Signal<SelectionState>>,
    virtual_state: Option<VirtualListState>,
    controller: Option<ScrollController>,
    scroll: Option<Signal<ScrollState>>,
    scrollbar: Option<Signal<ScrollbarState>>,
    column_widths: Option<Signal<Vec<f32>>>,
    sort_column: Option<usize>,
    sort_direction: Option<SortDirection>,
    on_sort: Option<Box<dyn Fn(usize, SortDirection) + 'static>>,
    on_activate: Option<Box<dyn Fn(u64) + 'static>>,
    striped: Option<bool>,
    colors: Option<TableThemeColors>,
    scrollbar_config: Option<ScrollbarConfig>,
    overscroll: Option<ScrollOverscroll>,
    widget_icons: Option<WidgetIcons>,
    pool: Option<SharedViewPool>,
}

impl<T: Clone + 'static, F: Fn(&T, usize, bool) -> View + 'static> Table<T, F> {
    fn new(columns: Vec<TableColumn>, rows: Vec<T>, render_cell: F) -> Self {
        let default_theme = ThemeContext::current_theme();
        Self {
            columns,
            rows,
            render_cell,
            row_id_fn: None,
            key: None,
            viewport_height: Some(DEFAULT_TABLE_VIEWPORT_HEIGHT),
            extent: None,
            overscan: None,
            show_scrollbar: true,
            selection: None,
            virtual_state: None,
            controller: None,
            scroll: None,
            scrollbar: None,
            column_widths: None,
            sort_column: None,
            sort_direction: None,
            on_sort: None,
            on_activate: None,
            striped: None,
            colors: None,
            scrollbar_config: None,
            overscroll: None,
            widget_icons: default_theme.widget_icons(),
            pool: None,
        }
    }

    /// Sets a stable key prefix for the table and its internal virtual list.
    /// Defaults to `"table"`.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the theme for this table.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(TableThemeColors::from_theme(theme));
        self.scrollbar_config = Some(ScrollbarConfig::from_theme(theme));
        self.overscroll = Some(theme.scroll_overscroll());
        self.widget_icons = theme.widget_icons();
        self
    }

    /// Sets a fixed viewport height for the rows area.
    pub fn viewport_height(mut self, height: f32) -> Self {
        self.viewport_height = Some(height.max(1.0));
        self
    }

    /// Lets the table fill its bounded flex parent instead of using a fixed
    /// viewport height.
    pub fn fill(mut self) -> Self {
        self.viewport_height = None;
        self
    }

    /// Sets a uniform row height, overriding the theme's `table.row_height`.
    pub fn row_height(mut self, height: f32) -> Self {
        self.extent = Some(RowExtent::Fixed(height));
        self
    }

    /// Sets the row height strategy: fixed, per-item, or auto-measured
    /// variable-height rows ([`RowExtent::Estimated`]).
    pub fn row_extent(mut self, extent: RowExtent<T>) -> Self {
        self.extent = Some(extent);
        self
    }

    /// Rows built beyond each visible edge (window quantum). Default: 8.
    pub fn overscan(mut self, rows: usize) -> Self {
        self.overscan = Some(rows.max(1));
        self
    }

    /// Sets whether to show the vertical scrollbar (default: `true`).
    pub fn show_scrollbar(mut self, show: bool) -> Self {
        self.show_scrollbar = show;
        self
    }

    /// Sets the overscroll behavior, overriding the theme's.
    pub fn overscroll(mut self, mode: ScrollOverscroll) -> Self {
        self.overscroll = Some(mode);
        self
    }

    /// Binds row selection to a signal.
    pub fn selection(mut self, state: &Signal<SelectionState>) -> Self {
        self.selection = Some(state.clone());
        self
    }

    /// Binds persistent [`VirtualListState`] (scroll physics, measured row
    /// heights for [`RowExtent::Estimated`], and `scroll_to_index`).
    pub fn state(mut self, state: &VirtualListState) -> Self {
        self.virtual_state = Some(state.clone());
        self
    }

    /// Binds scrolling to a [`ScrollController`].
    pub fn controller(mut self, controller: &ScrollController) -> Self {
        self.controller = Some(controller.clone());
        self
    }

    /// Binds scroll state to a signal.
    pub fn scroll(mut self, state: &Signal<ScrollState>) -> Self {
        self.scroll = Some(state.clone());
        self
    }

    /// Binds scrollbar animation state to a signal.
    pub fn scrollbar(mut self, state: &Signal<ScrollbarState>) -> Self {
        self.scrollbar = Some(state.clone());
        self
    }

    /// Binds column widths to a signal for interactive resize persistence.
    pub fn column_widths(mut self, widths: &Signal<Vec<f32>>) -> Self {
        self.column_widths = Some(widths.clone());
        self
    }

    /// Sets the currently sorted column and direction.
    pub fn sort(mut self, column: usize, direction: SortDirection) -> Self {
        self.sort_column = Some(column);
        self.sort_direction = Some(direction);
        self
    }

    /// Sets the callback when a sortable column header is clicked.
    pub fn on_sort(mut self, handler: impl Fn(usize, SortDirection) + 'static) -> Self {
        self.on_sort = Some(Box::new(handler));
        self
    }

    /// Sets the callback when a row is activated (double-clicked or Enter pressed).
    pub fn on_activate(mut self, handler: impl Fn(u64) + 'static) -> Self {
        self.on_activate = Some(Box::new(handler));
        self
    }

    /// Sets a function to extract a unique ID from a row.
    ///
    /// If not set, the row index is used as the ID.
    pub fn row_id(mut self, id_fn: impl Fn(&T, usize) -> u64 + 'static) -> Self {
        self.row_id_fn = Some(Box::new(id_fn));
        self
    }

    /// Overrides the theme's striped setting.
    pub fn striped(mut self, striped: bool) -> Self {
        self.striped = Some(striped);
        self
    }

    /// Binds a view pool for recycling row view allocations.
    pub fn pool(mut self, pool: SharedViewPool) -> Self {
        self.pool = Some(pool);
        self
    }

    /// Builds the table `View`.
    pub fn build(mut self) -> View {
        let on_sort_rc: Option<Rc<dyn Fn(usize, SortDirection)>> =
            self.on_sort.take().map(Rc::from);
        let on_activate_rc: Option<Rc<dyn Fn(u64)>> = self.on_activate.take().map(Rc::from);

        let default_theme = ThemeContext::current_theme();
        let colors = self
            .colors
            .take()
            .unwrap_or_else(|| TableThemeColors::from_theme(&*default_theme));
        let key = self.key.take().unwrap_or_else(|| "table".to_string());
        let num_cols = self.columns.len();
        let num_rows = self.rows.len();
        let striped = self.striped.unwrap_or(colors.striped);

        // Resolve column widths
        let col_widths: Rc<[f32]> = if let Some(ref sig) = self.column_widths {
            let stored = sig.get_untracked();
            if stored.len() == num_cols {
                Rc::from(stored)
            } else {
                self.columns.iter().map(|c| c.width).collect()
            }
        } else {
            self.columns.iter().map(|c| c.width).collect()
        };

        let num_separators = num_cols.saturating_sub(1);
        let total_width: f32 =
            col_widths.iter().sum::<f32>() + num_separators as f32 * colors.border_width;

        // Build header row
        let header_row =
            self.build_header(&key, &col_widths, &colors, on_sort_rc, self.widget_icons);
        let header = View::new()
            .key(format!("{key}-header"))
            .style(
                Style::new()
                    .height(colors.header_height + colors.border_width)
                    .flex_shrink(0.0)
                    .background(colors.header_bg)
                    .column()
                    .gap(Space::Px(0.0))
                    .z_index(1.0),
            )
            .children(vec![
                header_row,
                View::new().style(
                    Style::new()
                        .height(colors.border_width)
                        .flex_shrink(0.0)
                        .background(colors.border_color)
                        .pointer_events(false),
                ),
            ]);

        // Resolve persistent VirtualListState so scroll physics, fades, and
        // RowExtent::Estimated measurements persist across rebuilds.
        let virtual_state = if let Some(state) = self.virtual_state.take() {
            state
        } else if let Some(ctrl) = self.controller.take() {
            let cache_key = format!("table:{key}:ctrl:{:?}", ctrl.scroll_signal().id());
            super::cached_uncontrolled_virtual_list(&cache_key, || {
                VirtualListState::from_controller(ctrl)
            })
        } else if let Some(scroll_sig) = self.scroll.take() {
            let scrollbar_sig = self.scrollbar.take();
            let cache_key = format!("table:{key}:sig:{:?}", scroll_sig.id());
            super::cached_uncontrolled_virtual_list(&cache_key, || {
                let ctrl = ScrollController::from_signals(
                    &scroll_sig,
                    scrollbar_sig.as_ref(),
                    None,
                    ScrollAxis::Vertical,
                );
                VirtualListState::from_controller(ctrl)
            })
        } else {
            let cache_key = format!("table:{key}:uncontrolled");
            super::cached_uncontrolled_virtual_list(&cache_key, VirtualListState::new)
        };

        // Pack rows into ListItem<T> once per build.
        let row_id_fn = self.row_id_fn.take();
        let items: Rc<[ListItem<T>]> = self
            .rows
            .into_iter()
            .enumerate()
            .map(|(i, row)| {
                let id = row_id_fn.as_ref().map_or(i as u64, |f| f(&row, i));
                ListItem::new(id, row)
            })
            .collect();

        let extent = self
            .extent
            .take()
            .unwrap_or(RowExtent::Fixed(colors.row_height));
        let render_cell = Rc::new(self.render_cell);
        let selection = self.selection.take();
        let pool = self.pool.take();

        let row_builder = {
            let tc = colors.clone();
            let col_widths = Rc::clone(&col_widths);
            let render_cell = Rc::clone(&render_cell);
            let selection = selection.clone();
            let items = Rc::clone(&items);
            let on_activate = on_activate_rc.clone();
            let pool = pool.clone();
            move |row_index: usize, item: &ListItem<T>| -> View {
                let row_id = item.id;
                let is_selected = selection
                    .as_ref()
                    .is_some_and(|s| s.get().is_selected(row_id));
                let is_striped = striped && row_index % 2 == 1;

                let bg = if is_selected {
                    tc.selected_bg
                } else if is_striped {
                    tc.stripe_color
                } else {
                    Color::TRANSPARENT
                };

                let mut cells: Vec<View> = Vec::with_capacity(num_cols * 2);
                let _selection_ink_guard = is_selected.then(|| {
                    crate::theme::enter_selection_ink_scope(crate::theme::SelectionInks {
                        primary: tc.selected_text,
                        secondary: tc.selected_secondary_text,
                    })
                });
                for (col_idx, &w) in col_widths.iter().enumerate() {
                    let cell_content = render_cell(&item.data, col_idx, is_selected);
                    let cell_text_color = if is_selected {
                        tc.selected_text
                    } else {
                        tc.text_color
                    };

                    let cell = View::new()
                        .style(
                            Style::new()
                                .row()
                                .width(w)
                                .padding_inline(Space::Px(tc.cell_padding_h))
                                .padding_top(Space::Px(tc.cell_padding_v))
                                .padding_bottom(Space::Px(tc.cell_padding_v))
                                .align(AlignItems::Center)
                                .overflow(Overflow::Hidden)
                                .text_color(cell_text_color)
                                .typography(tc.cell_font)
                                .pointer_events(false),
                        )
                        .role(Role::Cell)
                        .child(cell_content);

                    cells.push(cell);

                    if col_idx + 1 < num_cols {
                        cells.push(
                            View::new()
                                .style(
                                    Style::new()
                                        .width(tc.border_width)
                                        .flex_shrink(0.0)
                                        .background(tc.border_color)
                                        .pointer_events(false),
                                )
                                .a11y_hidden(true),
                        );
                    }
                }

                // Bottom rule sits flush against the row's actual bottom edge,
                // working identically for fixed and auto-measured variable rows.
                cells.push(
                    View::new()
                        .style(
                            Style::new()
                                .position(Position::Absolute)
                                .bottom(0.0)
                                .left(0.0)
                                .width_percent(100.0)
                                .height(tc.border_width)
                                .background(tc.border_color)
                                .pointer_events(false),
                        )
                        .a11y_hidden(true),
                );

                // A row spans the table as its header does, so its stripe,
                // selection, and rule reach past the last column; narrower
                // than its columns, it keeps them whole and the viewport clips.
                let row_style = Style::new()
                    .position(Position::Relative)
                    .width_percent(100.0)
                    .min_width(total_width)
                    .row()
                    .align(AlignItems::Stretch)
                    .gap(Space::Px(0.0))
                    .background(bg);

                let base_row = match &pool {
                    Some(pool) => pool.acquire(),
                    None => View::new(),
                };
                let mut row = base_row
                    .style(row_style)
                    .animate_style_changes()
                    .children(cells);

                if !is_selected {
                    let hover_bg = crate::theme::composite_over_srgb(tc.hover_bg, bg);
                    row = row.hover_style(StyleOverride::new().background(hover_bg));
                }

                if let Some(ref sel_sig) = selection {
                    let sig = sel_sig.clone();
                    let items = Rc::clone(&items);
                    row = row.on_click_event(move |event| {
                        let mut sel = sig.get();
                        if event.modifiers.meta || event.modifiers.ctrl {
                            sel.toggle(row_id);
                        } else if event.modifiers.shift {
                            match sel.anchor.and_then(|id| index_of(&items, id)) {
                                Some(anchor) => {
                                    sel.select_range_between(anchor, row_index, |i| items[i].id)
                                }
                                None => sel.select_single(row_id),
                            }
                        } else {
                            sel.select_single(row_id);
                        }
                        sig.set(sel);
                        EventResult::Consume
                    });
                }

                if let Some(ref activate) = on_activate {
                    let activate = Rc::clone(activate);
                    row = row.on_double_click(move |_| {
                        activate(row_id);
                        EventResult::Consume
                    });
                }

                row.role(Role::Row)
                    .label(format!("Row {}", row_index + 1))
                    .a11y_selected(is_selected)
            }
        };

        let mut rows_list = virtual_list(&virtual_state, Rc::clone(&items), row_builder)
            .key(key.clone())
            .extent(extent)
            .rows_role(Role::GenericContainer)
            .scrollbar_gutter(super::scroll_view::ScrollbarGutter::Overlay)
            .show_scrollbar(self.show_scrollbar)
            .keyboard_scroll(false);
        if let Some(overscan) = self.overscan {
            rows_list = rows_list.overscan(overscan);
        }
        if let Some(config) = self.scrollbar_config {
            rows_list = rows_list.scrollbar_config(config);
        }
        if let Some(mode) = self.overscroll {
            rows_list = rows_list.overscroll(mode);
        }
        if let Some(vh) = self.viewport_height {
            rows_list = rows_list.viewport_height(vh);
        }
        let rows_view = rows_list.build();

        let bottom_border = View::new().style(
            Style::new()
                .height(colors.border_width)
                .flex_shrink(0.0)
                .background(colors.border_color)
                .pointer_events(false),
        );

        let mut outer_style = Style::new()
            .column()
            .gap(Space::Px(0.0))
            .width_percent(100.0)
            .position(Position::Relative);
        if self.viewport_height.is_none() {
            outer_style = outer_style.flex_grow(1.0).flex_shrink(1.0).min_height(0.0);
        }

        let mut outer = super::focus::focus_on_itself(
            View::new()
                .key(format!("{key}-outer"))
                .style(outer_style)
                .children(vec![header, rows_view, bottom_border])
                .role(Role::Table)
                .label(format!("Table with {num_rows} rows and {num_cols} columns"))
                .focusable(true)
                .tab_index(0),
            colors.focus_style,
            colors.focus_width,
            colors.focus_ring,
            colors.focus_offset,
        );

        if selection.is_some() || on_activate_rc.is_some() {
            let sel_sig = selection.clone();
            let cmd_sel_sig = selection;
            let cmd_items = Rc::clone(&items);
            let vstate = virtual_state;
            let on_activate = on_activate_rc;
            outer = outer
                .on_command(move |cmd| {
                    if cmd == lumina::StandardCommand::SelectAll
                        && !cmd_items.is_empty()
                        && let Some(ref sel) = cmd_sel_sig
                    {
                        let mut current = sel.get();
                        current.select_all_by(cmd_items.len(), |i| cmd_items[i].id);
                        sel.set(current);
                        return EventResult::Consume;
                    }
                    EventResult::Propagate
                })
                .on_key_down(move |event| {
                    let KeyEvent::Down { key, modifiers } = event else {
                        return EventResult::Propagate;
                    };
                    if items.is_empty() {
                        return EventResult::Propagate;
                    }

                    let Some(ref sel) = sel_sig else {
                        return EventResult::Propagate;
                    };

                    let mut current = sel.get();
                    let focused_idx = current.focused.and_then(|fid| index_of(&items, fid));
                    let last = items.len() - 1;
                    let page = page_rows(&vstate);

                    let target = match key {
                        Key::Up => focused_idx.map(|i| i.saturating_sub(1)).or(Some(0)),
                        Key::Down => focused_idx.map(|i| (i + 1).min(last)).or(Some(0)),
                        Key::Home => Some(0),
                        Key::End => Some(last),
                        Key::PageUp => Some(focused_idx.unwrap_or(0).saturating_sub(page)),
                        Key::PageDown => Some((focused_idx.unwrap_or(0) + page).min(last)),
                        Key::A if modifiers.meta || modifiers.ctrl => {
                            current.select_all_by(items.len(), |i| items[i].id);
                            sel.set(current);
                            return EventResult::Consume;
                        }
                        Key::Escape if !current.selected.is_empty() => {
                            current.clear();
                            sel.set(current);
                            return EventResult::Consume;
                        }
                        Key::Enter => {
                            if let (Some(activate), Some(id)) = (&on_activate, current.focused) {
                                activate(id);
                                return EventResult::Consume;
                            }
                            return EventResult::Propagate;
                        }
                        _ => return EventResult::Propagate,
                    };

                    if let Some(idx) = target {
                        if modifiers.shift {
                            let anchor = current
                                .anchor
                                .and_then(|id| index_of(&items, id))
                                .or(focused_idx)
                                .unwrap_or(idx);
                            current.select_range_between(anchor, idx, |i| items[i].id);
                        } else {
                            current.select_single(items[idx].id);
                        }
                        sel.set(current);
                        vstate.scroll_to_index(idx, false);
                        return EventResult::Consume;
                    }

                    EventResult::Propagate
                });
        }

        outer
    }

    /// Builds the header row with sort indicators and resize handles.
    fn build_header(
        &self,
        key: &str,
        col_widths: &[f32],
        tc: &TableThemeColors,
        on_sort: Option<Rc<dyn Fn(usize, SortDirection)>>,
        widget_icons: Option<WidgetIcons>,
    ) -> View {
        let mut header_cells: Vec<View> = Vec::with_capacity(self.columns.len() * 2);
        let sort_col = self.sort_column;
        let sort_dir = self.sort_direction;

        for (col_idx, col) in self.columns.iter().enumerate() {
            let w = col_widths[col_idx];
            let is_sorted = sort_col == Some(col_idx);
            let current_dir = if is_sorted { sort_dir } else { None };

            // Header label
            let mut label_children: Vec<View> = vec![
                View::new()
                    .text(&col.header)
                    .truncate()
                    .typography(tc.header_font)
                    .text_color(tc.header_text)
                    .with_style(|s| s.pointer_events(false)),
            ];

            // Sort indicator — rotates a single ascending arrow 180° for
            // descending order so toggling sort direction animates smoothly.
            if col.sortable
                && let Some(dir) = current_dir
            {
                let source = WidgetIcons::resolve(widget_icons, |i| i.sort_asc, '\u{25B2}');
                let degrees = match dir {
                    SortDirection::Ascending => 0.0,
                    SortDirection::Descending => 180.0,
                };
                label_children.push(
                    icon(source)
                        .size(tc.header_font.size)
                        .color(tc.sort_indicator_color)
                        .build()
                        .key(format!("{key}-sort-{col_idx}"))
                        .with_style(|s| s.pointer_events(false).rotate_degrees(degrees))
                        .animate_style_changes(),
                );
            }

            let mut cell_style = Style::new()
                .width(w)
                .height(tc.header_height)
                .row()
                .align(AlignItems::Center)
                .gap(Space::Px(4.0))
                .padding_inline(Space::Px(tc.cell_padding_h));

            if col.sortable {
                cell_style = cell_style.cursor(CursorStyle::Pointer);
            }

            let mut cell = View::new().style(cell_style).children(label_children);

            // Hover feedback on all headers
            cell = cell.hover_style(StyleOverride::new().background(tc.hover_bg));

            // Sort click handler
            if col.sortable
                && let Some(ref handler) = on_sort
            {
                let handler = Rc::clone(handler);
                let next_dir = match current_dir {
                    Some(SortDirection::Ascending) => SortDirection::Descending,
                    _ => SortDirection::Ascending,
                };
                cell = cell.on_click(move || {
                    handler(col_idx, next_dir);
                });
            }

            cell = cell.role(Role::ColumnHeader).label(&col.header);
            if let Some(direction) = current_dir {
                cell = cell.a11y_sort_direction(match direction {
                    SortDirection::Ascending => A11ySortDirection::Ascending,
                    SortDirection::Descending => A11ySortDirection::Descending,
                });
            }

            header_cells.push(cell);

            // Column border
            if col_idx < self.columns.len() - 1 {
                if col.resizable
                    && let Some(ref widths_sig) = self.column_widths
                {
                    let handle_w = tc.resize_handle_width;
                    let handle_color = tc.resize_handle_color;
                    let min_w = col.min_width;
                    let max_w = col.max_width;

                    let rtl_sign = crate::current_direction().trailing_sign();
                    let handle = View::new()
                        .style(
                            Style::new()
                                .position(Position::Absolute)
                                .width(handle_w)
                                .height(tc.header_height)
                                .inset_inline_end(-(handle_w - tc.border_width) / 2.0)
                                .top(0.0)
                                .cursor(CursorStyle::ColResize)
                                .z_index(5.0),
                        )
                        .hover_style(StyleOverride::new().background(handle_color))
                        .transition(Transition::SNAPPY)
                        .on_pointer_down(|_: &PointerEvent| EventResult::ConsumeAndCapture)
                        .on_pointer_move({
                            let sig = widths_sig.clone();
                            move |e: &PointerEvent| {
                                if e.buttons_down & 1 != 0 {
                                    let delta = (e.local_x - handle_w / 2.0) * rtl_sign;
                                    sig.update(|widths| {
                                        if col_idx < widths.len() {
                                            widths[col_idx] =
                                                (widths[col_idx] + delta).clamp(min_w, max_w);
                                        }
                                    });
                                }
                                EventResult::Propagate
                            }
                        })
                        .on_pointer_up(|_: &PointerEvent| EventResult::Release);

                    header_cells.push(
                        View::new()
                            .style(
                                Style::new()
                                    .width(tc.border_width)
                                    .height(tc.header_height)
                                    .background(tc.border_color)
                                    .position(Position::Relative),
                            )
                            .a11y_hidden(true)
                            .child(handle),
                    );
                    continue;
                }

                header_cells.push(
                    View::new()
                        .style(
                            Style::new()
                                .width(tc.border_width)
                                .height(tc.header_height)
                                .background(tc.border_color)
                                .pointer_events(false),
                        )
                        .a11y_hidden(true),
                );
            }
        }

        View::new()
            .style(
                Style::new()
                    .row()
                    .gap(Space::Px(0.0))
                    .height(tc.header_height),
            )
            .children(header_cells)
            .role(Role::Row)
    }
}

impl<T: Clone + 'static, F: Fn(&T, usize, bool) -> View + 'static> From<Table<T, F>> for View {
    fn from(table: Table<T, F>) -> Self {
        table.build()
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
// Public API
// =============================================================================

/// Creates a table with the given columns, rows, and cell render function.
///
/// The render function receives `(row_data, column_index, is_selected)` and
/// returns a `View` for that cell.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::{table, TableColumn};
/// use lumina::View;
///
/// let columns = vec![
///     TableColumn::new("Name", 200.0),
///     TableColumn::new("Value", 100.0),
/// ];
///
/// let rows = vec![
///     vec!["Alpha".to_string(), "1".to_string()],
///     vec!["Beta".to_string(), "2".to_string()],
/// ];
///
/// let view = table(&columns, &rows, |row, col, _selected| {
///     View::new().text(&row[col])
/// })
/// .viewport_height(300.0)
/// .build();
/// ```
pub fn table<T: Clone + 'static, F: Fn(&T, usize, bool) -> View + 'static>(
    columns: &[TableColumn],
    rows: &[T],
    render_cell: F,
) -> Table<T, F> {
    Table::new(columns.to_vec(), rows.to_vec(), render_cell)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ObsidianTheme;

    fn sample_columns() -> Vec<TableColumn> {
        vec![
            TableColumn::new("Name", 200.0),
            TableColumn::new("Age", 80.0).sortable(true),
            TableColumn::new("Email", 250.0).resizable(true),
        ]
    }

    fn sample_rows() -> Vec<Vec<String>> {
        vec![
            vec!["Alice".into(), "30".into(), "alice@example.com".into()],
            vec!["Bob".into(), "25".into(), "bob@example.com".into()],
            vec!["Charlie".into(), "35".into(), "charlie@example.com".into()],
        ]
    }

    // `&Vec` (not `&[_]`) because `table()` binds this as `Fn(&T, ..)` with
    // `T = Vec<String>`, so the parameter type must be exactly `&Vec<String>`.
    #[allow(clippy::ptr_arg)]
    fn render_cell(row: &Vec<String>, col: usize, _selected: bool) -> View {
        View::new().text(&row[col]).truncate()
    }

    #[test]
    fn table_creates_view() {
        let cols = sample_columns();
        let rows = sample_rows();
        let view = table(&cols, &rows, render_cell).build();
        let _ = view.id();
    }

    #[test]
    fn table_empty_rows() {
        let cols = sample_columns();
        let rows: Vec<Vec<String>> = vec![];
        let view = table(&cols, &rows, render_cell).build();
        let _ = view.id();
    }

    #[test]
    fn table_single_column() {
        let cols = vec![TableColumn::new("Name", 200.0)];
        let rows = vec![vec!["Alice".into()]];
        let view = table(&cols, &rows, render_cell).build();
        let _ = view.id();
    }

    /// Cell text that sets no colour takes the cell's: the selection's on
    /// the selected row, the table's on the rest.
    #[test]
    fn a_cells_plain_text_takes_its_rows_text_colour() {
        let tc = TableThemeColors::from_theme(&*ThemeContext::current_theme());
        let cols = sample_columns();
        let rows = sample_rows();
        let sel = Signal::new(SelectionState::with_selected(0));
        let view = table(&cols, &rows, render_cell).selection(&sel).build();
        let mut tree = lumina::ViewTree::new(view).expect("tree");
        tree.compute_layout(600.0, 400.0).expect("layout");
        let text = tree.generate_positioned_text(None);
        let color_of = |s: &str| text.iter().find(|t| t.text == s).expect("drawn").color;
        let rgba = |c: Color| [c.linear_r(), c.linear_g(), c.linear_b(), c.alpha()];
        assert_eq!(color_of("Alice"), rgba(tc.selected_text));
        assert_eq!(color_of("Bob"), rgba(tc.text_color));
    }

    /// Pinned at the top, a table declines a scroll that pushes further up,
    /// so the page or sheet around it takes the gesture; the other direction
    /// scrolls the table.
    #[test]
    fn table_declines_a_scroll_only_when_pinned_against_it() {
        use crate::widgets::pointer_test_support::{center_of, laid_out};
        use lumina::InteractionContext;
        use lumina::api::events::{ScrollEvent, ScrollPhase};

        let cols = sample_columns();
        let rows: Vec<Vec<String>> = (0..100)
            .map(|i| vec![format!("Row {i}"), i.to_string(), String::new()])
            .collect();
        let scroll = Signal::new(ScrollState::new());
        let view = table(&cols, &rows, render_cell)
            .scroll(&scroll)
            .viewport_height(200.0)
            .build();
        let mut tree = laid_out(view, 600.0, 400.0);
        let (viewport, _) = tree
            .view_by_key("table-scroll-viewport")
            .expect("scroll viewport");
        let (x, y) = center_of(&tree, viewport);
        let mut wheel = |delta_y| {
            let event = ScrollEvent::new(x, y, 0.0, delta_y).with_phase(ScrollPhase::Moved);
            tree.handle_scroll_event(&mut InteractionContext::new(), event)
        };

        assert!(!wheel(50.0), "pinned at the top, an upward push declines");
        assert!(wheel(-50.0), "the table scrolls down");
    }

    #[test]
    fn table_with_scroll() {
        let cols = sample_columns();
        let rows = sample_rows();
        let scroll = Signal::new(ScrollState::new());
        let view = table(&cols, &rows, render_cell).scroll(&scroll).build();
        let _ = view.id();
    }

    #[test]
    fn table_with_sort() {
        let cols = sample_columns();
        let rows = sample_rows();
        let view = table(&cols, &rows, render_cell)
            .sort(1, SortDirection::Ascending)
            .build();
        let _ = view.id();
    }

    #[test]
    fn table_dark_theme() {
        let cols = sample_columns();
        let rows = sample_rows();
        let view = crate::theme::with_dark_theme(|| table(&cols, &rows, render_cell).build());
        let _ = view.id();
    }

    #[test]
    fn table_striped() {
        let cols = sample_columns();
        let rows = sample_rows();
        let view = table(&cols, &rows, render_cell).striped(true).build();
        let _ = view.id();
    }

    #[test]
    fn table_viewport_height() {
        let cols = sample_columns();
        let rows = sample_rows();
        let view = table(&cols, &rows, render_cell)
            .viewport_height(200.0)
            .build();
        let _ = view.id();
    }

    #[test]
    fn table_converts_to_view() {
        let cols = sample_columns();
        let rows = sample_rows();
        let _view: View = table(&cols, &rows, render_cell).into();
    }

    #[test]
    fn table_column_builder() {
        let col = TableColumn::new("Test", 100.0)
            .resizable(true)
            .sortable(true)
            .min_width(50.0)
            .max_width(300.0);

        assert_eq!(col.header, "Test");
        assert_eq!(col.width, 100.0);
        assert!(col.resizable);
        assert!(col.sortable);
        assert_eq!(col.min_width, 50.0);
        assert_eq!(col.max_width, 300.0);
    }

    #[test]
    fn table_with_row_id() {
        let cols = sample_columns();
        let rows = sample_rows();
        let view = table(&cols, &rows, render_cell)
            .row_id(|_row, idx| (idx * 100) as u64)
            .build();
        let _ = view.id();
    }

    #[test]
    fn table_with_column_widths_signal() {
        let cols = sample_columns();
        let rows = sample_rows();
        let widths = Signal::new(vec![200.0, 80.0, 250.0]);
        let view = table(&cols, &rows, render_cell)
            .column_widths(&widths)
            .build();
        let _ = view.id();
    }

    #[test]
    fn table_theme_colors_differ() {
        let frosted = crate::theme::FrostedTheme::new();
        let obsidian = ObsidianTheme::new();
        let light = TableThemeColors::from_theme(&frosted);
        let dark = TableThemeColors::from_theme(&obsidian);

        let light_lum = 0.2126 * light.header_bg.linear_r()
            + 0.7152 * light.header_bg.linear_g()
            + 0.0722 * light.header_bg.linear_b();
        let dark_lum = 0.2126 * dark.header_bg.linear_r()
            + 0.7152 * dark.header_bg.linear_g()
            + 0.0722 * dark.header_bg.linear_b();
        assert!(
            light_lum > dark_lum,
            "Light header bg should be brighter than dark"
        );
    }

    #[test]
    fn sort_direction_values() {
        assert_ne!(SortDirection::Ascending, SortDirection::Descending);
    }

    #[test]
    fn large_dataset_virtualization() {
        let cols = vec![TableColumn::new("Item", 200.0)];
        let rows: Vec<Vec<String>> = (0..10_000).map(|i| vec![format!("Item {}", i)]).collect();
        let state = VirtualListState::new();
        let view = table(&cols, &rows, render_cell)
            .key("large-table")
            .state(&state)
            .viewport_height(400.0)
            .build();
        let mut tree = lumina::ViewTree::new(view).expect("tree");
        tree.compute_layout(400.0, 500.0).expect("layout");
        assert!(tree.view_by_key("large-table-row-0").is_some());
        assert!(
            tree.view_by_key("large-table-row-9999").is_none(),
            "off-screen rows must stay unmounted"
        );
    }

    #[test]
    fn table_estimated_row_heights_measure_and_stretch_cells() {
        let cols = vec![
            TableColumn::new("Title", 160.0),
            TableColumn::new("Notes", 200.0),
        ];
        // Row 0 is short (24px content), row 1 is tall (84px content).
        let rows: Vec<(String, f32)> = vec![("Short".into(), 24.0), ("Tall".into(), 84.0)];
        let state = VirtualListState::new();
        let view = table(&cols, &rows, |row, col, _| {
            if col == 0 {
                View::new().style(Style::new().width(100.0).height(20.0))
            } else {
                View::new().style(Style::new().width(100.0).height(row.1))
            }
        })
        .key("est-table")
        .state(&state)
        .row_extent(RowExtent::Estimated(40.0))
        .viewport_height(240.0)
        .build();

        let mut tree = lumina::ViewTree::new(view).expect("tree");
        crate::component::sync_components(&tree);
        tree.compute_layout(400.0, 320.0).expect("layout 1");
        let (dirty, _) = crate::widgets::virtual_list::apply_measured_row_heights(&tree);
        assert!(
            dirty,
            "measuring variable table rows updates Fenwick heights"
        );

        let layout = state.layout().expect("measured layout");
        let h0 = layout.height(0);
        let h1 = layout.height(1);
        assert!(
            h1 > h0 + 50.0,
            "tall row ({h1}) must measure substantially taller than short row ({h0})"
        );
        let (_, r0) = tree.view_by_key("est-table-row-0").expect("row 0");
        let (_, r1) = tree.view_by_key("est-table-row-1").expect("row 1");
        assert!((r0.height - h0).abs() < 0.5);
        assert!((r1.height - h1).abs() < 0.5);
        assert!(
            (r1.y - (r0.y + r0.height)).abs() < 0.5,
            "row 1 must stack flush beneath row 0"
        );
    }

    #[test]
    fn table_keyboard_navigation_and_activation() {
        use lumina::{InteractionContext, Key, KeyEvent, Modifiers};
        use std::cell::Cell;

        let cols = sample_columns();
        let rows = sample_rows();
        let sel = Signal::new(SelectionState::new());
        let state = VirtualListState::new();
        let activated = Rc::new(Cell::new(None::<u64>));
        let act_clone = Rc::clone(&activated);

        let view = table(&cols, &rows, render_cell)
            .key("kb-table")
            .state(&state)
            .selection(&sel)
            .viewport_height(200.0)
            .on_activate(move |id| act_clone.set(Some(id)))
            .build();

        let mut tree = lumina::ViewTree::new(view).expect("tree");
        tree.compute_layout(600.0, 300.0).expect("layout");
        let mut ctx = InteractionContext::new();

        // Tab focuses the table; Down selects row 0, Down again selects row 1, Enter activates row 1.
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Tab, Modifiers::default()));
        assert!(ctx.is_focus_visible());
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Down, Modifiers::default()));
        assert_eq!(sel.get_untracked().focused, Some(0));
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Down, Modifiers::default()));
        assert_eq!(sel.get_untracked().focused, Some(1));
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Enter, Modifiers::default()));
        assert_eq!(activated.get(), Some(1));
    }

    #[test]
    fn table_sort_arrow_and_row_selection_animate_across_rebuilds() {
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
        let cols = vec![TableColumn::new("Name", 160.0).sortable(true)];
        let rows = vec![vec!["Alice".to_string()], vec!["Bob".to_string()]];
        let theme = crate::theme::FrostedTheme::new();
        let build = |dir: SortDirection, selected_row: Option<u64>| {
            let mut sel = SelectionState::new();
            if let Some(id) = selected_row {
                sel.select_single(id);
            }
            let sel_sig = Signal::new(sel);
            table(&cols, &rows, render_cell)
                .sort(0, dir)
                .selection(&sel_sig)
                .theme(&theme)
                .build()
        };

        let mut ctx = InteractionContext::new();
        let mut tree = ViewTree::new(build(SortDirection::Ascending, None)).expect("tree");
        ctx.layout_frame(&mut tree, 260.0, 160.0, DT, &mut NoText)
            .expect("layout 0");
        assert!(!ctx.is_animating());

        tree.set_root(build(SortDirection::Descending, Some(0)))
            .expect("sort + select");
        ctx.layout_frame(&mut tree, 260.0, 160.0, DT, &mut NoText)
            .expect("layout 1");
        assert!(ctx.is_animating());

        ctx.settle_animations();
        assert!(!ctx.is_animating());
    }
}
