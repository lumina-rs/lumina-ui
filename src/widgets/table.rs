//! View-based table / data grid widget for multi-column data display.
//!
//! Provides a `table()` function that creates a virtualized, scrollable table
//! with a fixed header, column resize, sort indicators, and row selection.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::{table, TableColumn};
//! use lumina::Signal;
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

use lumina::{
    AlignItems, Color, CursorStyle, EventResult, Key, KeyEvent, Overflow, PointerEvent, Position,
    SharedViewPool, Signal, Space, Style, StyleOverride, Transition, View,
};

use lumina::Role;
use lumina::a11y::SortDirection as A11ySortDirection;

use crate::icons::WidgetIcons;
use crate::scroll_registry::ScrollContainer;
use crate::theme::{StyledText, TextMetrics, Theme, ThemeContext};
use crate::widgets::icon::{IconSource, icon};
use crate::widgets::list::SelectionState;
use crate::widgets::scroll_controller::{ScrollAxis, ScrollController, ScrollState};
use crate::widgets::scrollbar::{ScrollbarConfig, ScrollbarState, bar_build_state, scrollbar_view};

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

    // General
    text_color: Color,
    cell_font: TextMetrics,
    font_family: String,
}

impl TableThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.table().debug_validate();
        let colors = theme.colors();
        let t = theme.table();
        let list = theme.list();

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
            selected_bg: list.selected_background.unwrap_or(colors.primary),
            selected_text: list.selected_text.unwrap_or(Color::WHITE),

            text_color: colors.text,
            cell_font: theme.text_style(t.cell_text),
            font_family: theme.font_family().to_string(),
        }
    }
}

// =============================================================================
// Table Builder
// =============================================================================

/// A table builder that creates a `View` when finalized.
///
/// Use `table(columns, rows, render_cell)` to create a builder, then
/// configure and call `.build()` to produce the `View`.
pub struct Table<T: Clone, F: Fn(&T, usize, bool) -> View> {
    columns: Vec<TableColumn>,
    rows: Vec<T>,
    render_cell: F,
    row_id_fn: Option<Box<dyn Fn(&T, usize) -> u64>>,
    viewport_height: f32,
    selection: Option<Signal<SelectionState>>,
    scroll: Option<Signal<ScrollState>>,
    scrollbar: Option<Signal<ScrollbarState>>,
    column_widths: Option<Signal<Vec<f32>>>,
    sort_column: Option<usize>,
    sort_direction: Option<SortDirection>,
    on_sort: Option<Box<dyn Fn(usize, SortDirection) + 'static>>,
    on_activate: Option<Box<dyn Fn(u64) + 'static>>,
    striped: Option<bool>,
    colors: Option<TableThemeColors>,
    scrollbar_config: ScrollbarConfig,
    widget_icons: Option<WidgetIcons>,
    pool: Option<SharedViewPool>,
}

impl<T: Clone, F: Fn(&T, usize, bool) -> View> Table<T, F> {
    fn new(columns: Vec<TableColumn>, rows: Vec<T>, render_cell: F) -> Self {
        let default_theme = ThemeContext::current_theme();
        Self {
            columns,
            rows,
            render_cell,
            row_id_fn: None,
            viewport_height: 400.0,
            selection: None,
            scroll: None,
            scrollbar: None,
            column_widths: None,
            sort_column: None,
            sort_direction: None,
            on_sort: None,
            on_activate: None,
            striped: None,
            colors: None,
            scrollbar_config: ScrollbarConfig::from_theme(&*default_theme),
            widget_icons: default_theme.widget_icons(),
            pool: None,
        }
    }

    /// Sets the theme for this table.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(TableThemeColors::from_theme(theme));
        self.scrollbar_config = ScrollbarConfig::from_theme(theme);
        self.widget_icons = theme.widget_icons();
        self
    }

    /// Uses the dark (Obsidian) theme.
    pub fn dark(mut self) -> Self {
        let dark = ThemeContext::current_dark();
        self.colors = Some(TableThemeColors::from_theme(&*dark));
        self.scrollbar_config = ScrollbarConfig::from_theme(&*dark);
        self
    }

    /// Sets the viewport height (visible area).
    pub fn viewport_height(mut self, height: f32) -> Self {
        self.viewport_height = height;
        self
    }

    /// Binds row selection to a signal.
    pub fn selection(mut self, state: &Signal<SelectionState>) -> Self {
        self.selection = Some(state.clone());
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

    /// Sets the callback when a row is double-clicked.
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
    ///
    /// When set, the table acquires row views from the pool instead of
    /// allocating fresh ones each frame. This eliminates allocation churn
    /// for virtualized tables with many rows.
    pub fn pool(mut self, pool: SharedViewPool) -> Self {
        self.pool = Some(pool);
        self
    }

    /// Returns the row ID for a given row.
    fn get_row_id(&self, row: &T, index: usize) -> u64 {
        if let Some(ref id_fn) = self.row_id_fn {
            id_fn(row, index)
        } else {
            index as u64
        }
    }

    /// Builds the table `View`.
    pub fn build(mut self) -> View {
        // Extract on_sort early — wrapping in Rc for sharing across header cell closures.
        // Must happen before any &self borrows.
        let on_sort_rc: Option<std::rc::Rc<dyn Fn(usize, SortDirection)>> =
            self.on_sort.take().map(|f| std::rc::Rc::from(f) as _);

        let colors = self
            .colors
            .take()
            .unwrap_or_else(|| TableThemeColors::from_theme(&*ThemeContext::current_theme()));
        let tc = &colors;
        let num_cols = self.columns.len();
        let num_rows = self.rows.len();
        let row_height = tc.row_height;
        let viewport_height = self.viewport_height;
        let content_height = num_rows as f32 * row_height;
        let striped = self.striped.unwrap_or(tc.striped);

        // Resolve column widths
        let col_widths: Vec<f32> = if let Some(ref sig) = self.column_widths {
            let stored = sig.get_untracked();
            if stored.len() == num_cols {
                stored
            } else {
                self.columns.iter().map(|c| c.width).collect()
            }
        } else {
            self.columns.iter().map(|c| c.width).collect()
        };

        let num_separators = num_cols.saturating_sub(1);
        let total_width: f32 =
            col_widths.iter().sum::<f32>() + num_separators as f32 * tc.border_width;

        // Scroll offset
        let scroll_offset = self
            .scroll
            .as_ref()
            .map(|s| s.get().offset())
            .unwrap_or(0.0);

        // Selection state
        let selection = self.selection.as_ref().map(|s| s.get()).unwrap_or_default();

        // Build header row
        let header_row = self.build_header(&col_widths, tc, on_sort_rc, self.widget_icons);
        let header = View::new()
            .key("table-header")
            .style(
                Style::new()
                    .height(tc.header_height + tc.border_width)
                    .background(tc.header_bg)
                    .column()
                    .gap(Space::Px(0.0))
                    .z_index(1.0),
            )
            .children(vec![
                header_row,
                View::new().style(
                    Style::new()
                        .height(tc.border_width)
                        .background(tc.border_color)
                        .pointer_events(false),
                ),
            ]);

        // Build visible rows (virtualized) — only rows whose y falls within [0, viewport_height)
        let first_visible = (scroll_offset / row_height).floor().max(0.0) as usize;
        // Strict: only rows that START within viewport (ceil gives the count that fit + 1 partial)
        let fits = (viewport_height / row_height).ceil() as usize;
        let last_visible = (first_visible + fits).min(num_rows);

        let mut row_views: Vec<View> =
            Vec::with_capacity(last_visible.saturating_sub(first_visible));

        for i in first_visible..last_visible {
            let row_data = &self.rows[i];
            let row_id = self.get_row_id(row_data, i);
            let is_selected = selection.is_selected(row_id);
            let is_striped = striped && i % 2 == 1;

            let row_view = self.build_row(
                row_data,
                i,
                row_id,
                is_selected,
                is_striped,
                &col_widths,
                total_width,
                scroll_offset,
                tc,
            );
            row_views.push(row_view);
        }

        // Scroll viewport — clips rows to viewport height.
        // Uses width_percent + explicit height so layout computes real bounds for scissor clipping.
        let mut scroll_viewport = View::new()
            .key("table-scroll-viewport")
            .style(
                Style::new()
                    .width_percent(100.0)
                    .height(viewport_height)
                    .overflow(Overflow::Hidden),
            )
            .children(row_views);

        // Wire scroll handler — use Clamp overscroll so it works without tick() in render loop
        if let Some(ref scroll_sig) = self.scroll {
            // Ensure scroll state has clamped overscroll and correct bounds
            {
                let mut state = scroll_sig.get();
                state.set_overscroll_mode(crate::theme::ScrollOverscroll::Clamp);
                state.set_bounds(0.0, 0.0, content_height, viewport_height);
                scroll_sig.set(state);
            }

            let sig = scroll_sig.clone();
            scroll_viewport = scroll_viewport.on_scroll(move |event| {
                let mut state = sig.get();
                state.set_bounds(0.0, 0.0, content_height, viewport_height);
                // Pinned at the end this event pushes toward, the table
                // declines: the gesture goes to the scroller or pan above it.
                if !state.can_consume_vertical(event) {
                    return EventResult::Propagate;
                }
                state.apply_event_vertical(event);
                sig.set(state);
                EventResult::Consume
            });

            // Keyboard navigation
            let sig_key = scroll_sig.clone();
            let sel_sig = self.selection.clone();
            let row_count = num_rows;
            let row_ids: Vec<u64> = self
                .rows
                .iter()
                .enumerate()
                .map(|(i, r)| self.get_row_id(r, i))
                .collect();

            scroll_viewport = scroll_viewport.on_key_down(move |event| {
                let (key, modifiers) = match event {
                    KeyEvent::Down { key, modifiers } => (key, modifiers),
                    _ => return EventResult::Propagate,
                };

                let max_scroll = (content_height - viewport_height).max(0.0);

                // Selection navigation
                if let Some(ref sel) = sel_sig {
                    let current = sel.get();
                    let focused_idx = current
                        .focused
                        .and_then(|fid| row_ids.iter().position(|&id| id == fid));

                    let new_idx = match key {
                        Key::Up => focused_idx.map(|i| i.saturating_sub(1)).or(Some(0)),
                        Key::Down => focused_idx
                            .map(|i| (i + 1).min(row_count.saturating_sub(1)))
                            .or(Some(0)),
                        Key::Home => Some(0),
                        Key::End => Some(row_count.saturating_sub(1)),
                        Key::PageUp => focused_idx.map(|i| {
                            let page = (viewport_height / row_height) as usize;
                            i.saturating_sub(page)
                        }),
                        Key::PageDown => focused_idx.map(|i| {
                            let page = (viewport_height / row_height) as usize;
                            (i + page).min(row_count.saturating_sub(1))
                        }),
                        _ => None,
                    };

                    if let Some(idx) = new_idx
                        && idx < row_ids.len()
                    {
                        let id = row_ids[idx];
                        let mut new_sel = current.clone();
                        if modifiers.shift {
                            new_sel.select_range(id, &row_ids);
                        } else if modifiers.meta || modifiers.ctrl {
                            new_sel.toggle(id);
                        } else {
                            new_sel.select_single(id);
                        }
                        sel.set(new_sel);

                        // Scroll to keep focused row visible
                        let row_top = idx as f32 * row_height;
                        let row_bottom = row_top + row_height;
                        let mut scroll = sig_key.get();
                        let current_offset = scroll.offset();
                        if row_top < current_offset {
                            scroll.scroll_to(row_top, true);
                            sig_key.set(scroll);
                        } else if row_bottom > current_offset + viewport_height {
                            scroll.scroll_to(
                                (row_bottom - viewport_height).clamp(0.0, max_scroll),
                                true,
                            );
                            sig_key.set(scroll);
                        }

                        return EventResult::Consume;
                    }

                    // Select all
                    if matches!(key, Key::A) && (modifiers.meta || modifiers.ctrl) {
                        let mut new_sel = current.clone();
                        new_sel.select_all(&row_ids);
                        sel.set(new_sel);
                        return EventResult::Consume;
                    }

                    // Escape clears selection
                    if matches!(key, Key::Escape) && !current.selected.is_empty() {
                        sel.set(SelectionState::new());
                        return EventResult::Consume;
                    }
                }

                EventResult::Propagate
            });
        }

        // Focusable for keyboard navigation
        scroll_viewport = scroll_viewport.focusable(true).tab_index(0);

        scroll_viewport = scroll_viewport
            .role(Role::Table)
            .label(format!("Table with {num_rows} rows and {num_cols} columns"));

        // Scrollbar
        let bar = bar_build_state(self.scrollbar.as_ref());

        // Rows are positioned at build, so only the thumb is runner-driven.
        let scrollbar = if content_height > viewport_height {
            scrollbar_view(
                content_height,
                viewport_height,
                bar,
                &self.scrollbar_config,
                self.scroll.clone(),
                self.scrollbar.clone(),
                Some("table"),
            )
            .map(|parts| {
                if let Some(scroll_signal) = &self.scroll {
                    let controller = ScrollController::from_signals(
                        scroll_signal,
                        self.scrollbar.as_ref(),
                        None,
                        ScrollAxis::Vertical,
                    );
                    crate::scroll_registry::register_scroll_container(
                        ScrollContainer::new("table-scroll-viewport", &controller)
                            .extent(None)
                            .thumb(parts.thumb)
                            .fade(parts.fade),
                    );
                }
                parts.view
            })
        } else {
            None
        };

        // Rows area — relative wrapper gives the absolute viewport a positioning context.
        // Height is fixed to viewport_height so the table has a predictable size.
        let mut rows_wrapper_children = vec![scroll_viewport];
        if let Some(sb) = scrollbar {
            rows_wrapper_children.push(sb);
        }

        let rows_wrapper = View::new()
            .key("table-scroll-container")
            .style(
                Style::new()
                    .width_percent(100.0)
                    .height(viewport_height)
                    .position(Position::Relative),
            )
            .children(rows_wrapper_children);

        // Outer container: header + rows area + bottom border
        View::new()
            .style(
                Style::new()
                    .column()
                    .gap(Space::Px(0.0))
                    .width_percent(100.0),
            )
            .children(vec![
                header,
                rows_wrapper,
                View::new().style(
                    Style::new()
                        .height(tc.border_width)
                        .background(tc.border_color)
                        .pointer_events(false),
                ),
            ])
    }

    /// Builds the header row with sort indicators and resize handles.
    fn build_header(
        &self,
        col_widths: &[f32],
        tc: &TableThemeColors,
        on_sort: Option<std::rc::Rc<dyn Fn(usize, SortDirection)>>,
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
                    .font_family(&tc.font_family)
                    .text_color(tc.header_text)
                    .with_style(|s| s.pointer_events(false)),
            ];

            // Sort indicator — rotates a single ascending arrow 180° for
            // descending order so toggling sort direction animates smoothly.
            if col.sortable
                && let Some(dir) = current_dir
            {
                let source = match widget_icons {
                    Some(icons) => icons.sort_asc,
                    None => IconSource::glyph('\u{25B2}'),
                };
                let degrees = match dir {
                    SortDirection::Ascending => 0.0,
                    SortDirection::Descending => 180.0,
                };
                label_children.push(
                    icon(source)
                        .size(tc.header_font.size)
                        .color(tc.sort_indicator_color)
                        .build()
                        .key(format!("table-sort-{col_idx}"))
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
                .padding_left(Space::Px(tc.cell_padding_h))
                .padding_right(Space::Px(tc.cell_padding_h));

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
                let handler = handler.clone();
                let next_dir = match current_dir {
                    Some(SortDirection::Ascending) => SortDirection::Descending,
                    _ => SortDirection::Ascending,
                };
                cell = cell.on_click(move || {
                    handler(col_idx, next_dir);
                });
            }

            cell = cell.role(Role::ColumnHeader).label(&col.header);
            // A reader deciding whether to sort a column needs to know which
            // way it is sorted now; a sortable column that is not sorted
            // carries no direction at all.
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

                    let handle = View::new()
                        .style(
                            Style::new()
                                .position(Position::Absolute)
                                .width(handle_w)
                                .height(tc.header_height)
                                .right(-(handle_w - tc.border_width) / 2.0)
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
                                    let delta = e.local_x - handle_w / 2.0;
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

    /// Builds a single data row.
    #[allow(clippy::too_many_arguments)]
    fn build_row(
        &self,
        row_data: &T,
        row_index: usize,
        row_id: u64,
        is_selected: bool,
        is_striped: bool,
        col_widths: &[f32],
        total_width: f32,
        scroll_offset: f32,
        tc: &TableThemeColors,
    ) -> View {
        let row_height = tc.row_height;
        let y = row_index as f32 * row_height - scroll_offset;

        let bg = if is_selected {
            tc.selected_bg
        } else if is_striped {
            tc.stripe_color
        } else {
            Color::TRANSPARENT
        };

        let mut cells: Vec<View> = Vec::with_capacity(self.columns.len() * 2);

        for (col_idx, _col) in self.columns.iter().enumerate() {
            let w = col_widths[col_idx];

            // User-provided cell content
            let cell_content = (self.render_cell)(row_data, col_idx, is_selected);

            let cell_text_color = if is_selected {
                tc.selected_text
            } else {
                tc.text_color
            };

            let cell = View::new()
                .style(
                    Style::new()
                        .width(w)
                        .height(row_height)
                        .padding_left(Space::Px(tc.cell_padding_h))
                        .padding_right(Space::Px(tc.cell_padding_h))
                        .padding_top(Space::Px(tc.cell_padding_v))
                        .padding_bottom(Space::Px(tc.cell_padding_v))
                        .align(AlignItems::Center)
                        .overflow(Overflow::Hidden)
                        .text_color(cell_text_color)
                        .pointer_events(false),
                )
                .typography(tc.cell_font)
                .role(Role::Cell)
                .child(cell_content);

            cells.push(cell);

            // Column border between cells
            if col_idx < self.columns.len() - 1 {
                cells.push(
                    View::new()
                        .style(
                            Style::new()
                                .width(tc.border_width)
                                .height(row_height)
                                .background(tc.border_color)
                                .pointer_events(false),
                        )
                        .a11y_hidden(true),
                );
            }
        }

        // A row spans the table as its header does, so its stripe, selection
        // and rule reach past the last column; narrower than its columns,
        // it keeps them whole and the viewport clips it.
        let row_style = Style::new()
            .position(Position::Absolute)
            .top(y)
            .left(0.0)
            .width_percent(100.0)
            .min_width(total_width)
            .height(row_height)
            .row()
            .gap(Space::Px(0.0))
            .background(bg);

        let base_row = match self.pool {
            Some(ref pool) => pool.acquire(),
            None => View::new(),
        };
        let mut row = base_row
            .key(format!("row-{}", row_id))
            .style(row_style)
            .animate_style_changes()
            .children(cells);

        // Hover style (not for selected rows)
        if !is_selected {
            let hover_bg = crate::theme::composite_over_srgb(tc.hover_bg, bg);
            row = row.hover_style(StyleOverride::new().background(hover_bg));
        }

        // Click handler for selection
        if let Some(ref sel_sig) = self.selection {
            let sig = sel_sig.clone();

            row = row.on_click(move || {
                let mut state = sig.get();
                state.select_single(row_id);
                sig.set(state);
            });
        }

        // Bottom border for each row
        row = row.child(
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

        row = row
            .role(Role::Row)
            .label(format!("Row {}", row_index + 1))
            .a11y_selected(is_selected);

        row
    }
}

impl<T: Clone, F: Fn(&T, usize, bool) -> View> From<Table<T, F>> for View {
    fn from(table: Table<T, F>) -> Self {
        table.build()
    }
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
pub fn table<T: Clone, F: Fn(&T, usize, bool) -> View>(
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
        let rgba = |c: Color| [c.r, c.g, c.b, c.a];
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
        let view = table(&cols, &rows, render_cell).dark().build();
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

        let light_lum =
            0.2126 * light.header_bg.r + 0.7152 * light.header_bg.g + 0.0722 * light.header_bg.b;
        let dark_lum =
            0.2126 * dark.header_bg.r + 0.7152 * dark.header_bg.g + 0.0722 * dark.header_bg.b;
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
        let scroll = Signal::new(ScrollState::new());
        // Should not create 10k views
        let view = table(&cols, &rows, render_cell)
            .scroll(&scroll)
            .viewport_height(400.0)
            .build();
        let _ = view.id();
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
