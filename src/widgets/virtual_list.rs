//! Virtualized rows: only the visible window of a long list is built.
//!
//! [`virtual_list`] takes a [`VirtualListState`] — the scroll state is
//! required, because the visible window is derived from it — a shared slice
//! of [`ListItem`]s, and a closure that builds one row. It composes
//! `scroll_view` and adds the windowing:
//!
//! - The **window** is a change-only `Computed<Range<usize>>` quantized to
//!   blocks of [`overscan`](VirtualList::overscan) rows. The physics tick
//!   writes the scroll signal every frame; the list's build re-runs only when
//!   the window crosses a block boundary, and then only the list's subtree
//!   rebuilds (it is a [`component`]).
//! - **Layout honesty**: a lead and a trail spacer hold the extent of the rows
//!   outside the window, so the content's laid-out height is the full extent
//!   and the scrollbar, focus reveal, and nested scroll arbitration all see
//!   the true size.
//! - **Identity**: each row is keyed by its [`ListItem::id`], so hover, press,
//!   and presence follow the datum across window shifts and insertions.
//! - **Extents** are model-driven: [`RowExtent::Fixed`] is arithmetic,
//!   [`RowExtent::PerItem`] is a prefix sum computed once per build.
//!
//! Row heights are declared, not measured; a row taller than its extent is
//! clipped by the row below.
//!
//! # Example
//!
//! ```ignore
//! use std::rc::Rc;
//! use lumina_ui::prelude::*;
//!
//! // Hold the state and the items outside the build.
//! let state = VirtualListState::new();
//! let items: Rc<[ListItem<String>]> = (0..100_000)
//!     .map(|i| ListItem::new(i, format!("Row {i}")))
//!     .collect();
//!
//! lumina_ui::app("Rows")
//!     .build(move |_| {
//!         virtual_list(&state, items.clone(), |_, item| label(&item.data).build())
//!             .extent(RowExtent::Fixed(32.0))
//!             .build()
//!     })
//!     .run();
//! ```

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use lumina::a11y::Role;
use lumina::{Computed, Signal, Space, Style, View};

use crate::layout::Viewport;

use crate::component::component;
use crate::theme::{ScrollOverscroll, Theme, ThemeContext};
use crate::widgets::list::ListItem;
use crate::widgets::scroll_controller::{ScrollController, ScrollState};
use crate::widgets::scroll_view::scroll_view;
use crate::widgets::scrollbar::ScrollbarConfig;

const DEFAULT_ROW_HEIGHT: f32 = 44.0;
const DEFAULT_OVERSCAN: usize = 8;

// =============================================================================
// Row extents
// =============================================================================

/// How tall each row is.
#[non_exhaustive]
pub enum RowExtent<T> {
    /// Every row has the same height.
    Fixed(f32),
    /// Each row declares its own height. Evaluated for every item once per
    /// build of the list, so keep it cheap.
    PerItem(Rc<dyn Fn(&ListItem<T>) -> f32>),
}

impl<T> RowExtent<T> {
    /// A per-item extent from a closure.
    pub fn per_item(f: impl Fn(&ListItem<T>) -> f32 + 'static) -> Self {
        Self::PerItem(Rc::new(f))
    }
}

impl<T> Clone for RowExtent<T> {
    fn clone(&self) -> Self {
        match self {
            Self::Fixed(h) => Self::Fixed(*h),
            Self::PerItem(f) => Self::PerItem(Rc::clone(f)),
        }
    }
}

impl<T> std::fmt::Debug for RowExtent<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Fixed(h) => f.debug_tuple("Fixed").field(h).finish(),
            Self::PerItem(_) => f.write_str("PerItem(..)"),
        }
    }
}

/// Resolved row positions for one build: where every row starts and the
/// total extent.
///
/// Fixed extents are arithmetic; variable extents keep f64 prefix sums so a
/// million-row total stays exact (taffy's f32 layout is the real ceiling).
#[derive(Debug, Clone, PartialEq)]
pub struct RowLayout {
    len: usize,
    fixed: Option<f32>,
    /// `len + 1` prefix sums when extents vary; empty when fixed.
    tops: Vec<f64>,
    /// Empty content above the first row and below the last. See
    /// [`with_inset`](Self::with_inset).
    inset: f32,
}

impl RowLayout {
    /// Positions for `len` rows of `height` each.
    pub fn fixed(len: usize, height: f32) -> Self {
        Self {
            len,
            fixed: Some(height.max(0.0)),
            tops: Vec::new(),
            inset: 0.0,
        }
    }

    /// Positions for rows of the given heights.
    pub fn variable(heights: impl IntoIterator<Item = f32>) -> Self {
        let mut tops = vec![0.0_f64];
        for h in heights {
            let last = tops[tops.len() - 1];
            tops.push(last + f64::from(h.max(0.0)));
        }
        Self {
            len: tops.len() - 1,
            fixed: None,
            tops,
            inset: 0.0,
        }
    }

    /// The same rows with `inset` pixels of empty content above the first and
    /// below the last.
    ///
    /// The inset is content, not viewport: it scrolls with the rows, and
    /// [`total`](Self::total), [`top`](Self::top) and [`row_at`](Self::row_at)
    /// all speak the one padded coordinate space, so a caller that knows
    /// nothing about the inset stays correct.
    pub fn with_inset(mut self, inset: f32) -> Self {
        self.inset = inset.max(0.0);
        self
    }

    /// Number of rows.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether there are no rows.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Height of all rows together, plus the inset above and below them.
    pub fn total(&self) -> f32 {
        self.top(self.len) + self.inset
    }

    /// Top edge of row `index`; `index == len` is the bottom of the last row.
    pub fn top(&self, index: usize) -> f32 {
        let index = index.min(self.len);
        let top = match self.fixed {
            Some(h) => (index as f64 * f64::from(h)) as f32,
            None => self.tops[index] as f32,
        };
        top + self.inset
    }

    /// Height of row `index`.
    pub fn height(&self, index: usize) -> f32 {
        match self.fixed {
            Some(h) => h,
            None if index < self.len => (self.tops[index + 1] - self.tops[index]) as f32,
            None => 0.0,
        }
    }

    /// The row containing vertical position `y`, clamped to the last row.
    /// Zero for an empty layout.
    pub fn row_at(&self, y: f32) -> usize {
        if self.len == 0 {
            return 0;
        }
        let y = f64::from((y - self.inset).max(0.0));
        let row = match self.fixed {
            Some(h) if h > 0.0 => (y / f64::from(h)) as usize,
            Some(_) => 0,
            // First row whose bottom is past `y`.
            None => self.tops[1..].partition_point(|&bottom| bottom <= y),
        };
        row.min(self.len - 1)
    }
}

/// The block-quantized window of rows to build for a viewport `[offset,
/// offset + viewport_height)`.
///
/// Rows are grouped in blocks of `overscan`; the window spans from the block
/// before the first visible row to the block after the last, so it changes
/// only when one of the two visible edges crosses a block boundary.
pub fn window(
    layout: &RowLayout,
    offset: f32,
    viewport_height: f32,
    overscan: usize,
) -> Range<usize> {
    if layout.is_empty() {
        return 0..0;
    }
    let block = overscan.max(1);
    let first = layout.row_at(offset);
    let last = layout.row_at(offset + viewport_height.max(0.0));
    let start = (first / block).saturating_sub(1) * block;
    let end = ((last / block + 2) * block).min(layout.len());
    start..end
}

// =============================================================================
// State
// =============================================================================

/// Persistent state of a [`virtual_list`]: the scroll controller, the
/// measured viewport height, and the row layout of the latest build.
///
/// Construct once and hold it across rebuilds; clones share the same signals.
/// The app runner ticks its physics; a headless loop ticks
/// [`controller`](Self::controller) itself.
#[derive(Debug, Clone)]
pub struct VirtualListState {
    scroll: ScrollController,
    viewport_size: Signal<Viewport>,
    layout: Rc<RefCell<Option<Rc<RowLayout>>>>,
}

impl Default for VirtualListState {
    fn default() -> Self {
        Self::new()
    }
}

impl VirtualListState {
    /// Fresh state at scroll position zero.
    pub fn new() -> Self {
        Self {
            scroll: ScrollController::new(0.0, 0.0),
            viewport_size: Signal::new(Viewport {
                width: 0.0,
                height: 0.0,
            }),
            layout: Rc::new(RefCell::new(None)),
        }
    }

    /// The scroll controller driving the list.
    pub fn controller(&self) -> &ScrollController {
        &self.scroll
    }

    /// The scroll signal — the single authority over the list's position.
    pub fn scroll_signal(&self) -> &Signal<ScrollState> {
        self.scroll.scroll_signal()
    }

    /// Current scroll offset in pixels, read without tracking.
    pub fn offset(&self) -> f32 {
        self.scroll.scroll_signal().get_untracked().offset()
    }

    /// The viewport as last measured by layout (or seeded before the first
    /// frame). The list windows on its height; its width is here because
    /// layout measures a box, and a row that wants to know how wide it may
    /// draw has nowhere else to ask. Tracking: reading it inside a build
    /// re-runs that build on resize.
    pub fn viewport_size(&self) -> &Signal<Viewport> {
        &self.viewport_size
    }

    /// Row positions from the latest build, if the list has been built.
    pub fn layout(&self) -> Option<Rc<RowLayout>> {
        self.layout.borrow().clone()
    }

    /// Scrolls the least distance that brings row `index` fully into view.
    ///
    /// Returns `false` when the list has not been built yet or `index` is out
    /// of range. An already-visible row leaves the position alone.
    pub fn scroll_to_index(&self, index: usize, animated: bool) -> bool {
        let Some(layout) = self.layout() else {
            return false;
        };
        if index >= layout.len() {
            return false;
        }
        let signal = self.scroll.scroll_signal();
        let mut state = signal.get_untracked();
        let viewport = state.viewport_height();
        // An edge row reveals the inset beside it: stopping flush against
        // the viewport would drop the gutter every other edge of the content
        // still has.
        let top = if index == 0 { 0.0 } else { layout.top(index) };
        let bottom = if index + 1 == layout.len() {
            layout.total()
        } else {
            layout.top(index) + layout.height(index)
        };
        let target = if top < state.offset() {
            Some(top)
        } else if bottom > state.offset() + viewport {
            Some(bottom - viewport)
        } else {
            None
        };
        if let Some(target) = target {
            state.scroll_to(target, animated);
            signal.set(state);
        }
        true
    }
}

// =============================================================================
// Builder
// =============================================================================

/// Builder for a virtualized list. Created by [`virtual_list`].
pub struct VirtualList<T, F> {
    state: VirtualListState,
    items: Rc<[ListItem<T>]>,
    row: F,
    key: Option<String>,
    extent: RowExtent<T>,
    overscan: usize,
    viewport_height: Option<f32>,
    show_scrollbar: bool,
    scrollbar_config: Option<ScrollbarConfig>,
    overscroll: Option<ScrollOverscroll>,
    content_padding: Space,
    keyboard_scroll: bool,
}

/// Creates a virtualized list of `items`, one row per item built by `row`.
///
/// `row` receives the item's index and the item and returns the row view.
/// The list keys that view by the item's id and sets its height from the
/// [`extent`](VirtualList::extent); style the rest as you like. Items convert
/// from a `Vec`, a slice (cloned), or an `Rc<[_]>` held outside the build
/// (shared for free).
pub fn virtual_list<T, F>(
    state: &VirtualListState,
    items: impl Into<Rc<[ListItem<T>]>>,
    row: F,
) -> VirtualList<T, F>
where
    T: 'static,
    F: Fn(usize, &ListItem<T>) -> View + Clone + 'static,
{
    VirtualList {
        state: state.clone(),
        items: items.into(),
        row,
        key: None,
        extent: RowExtent::Fixed(DEFAULT_ROW_HEIGHT),
        overscan: DEFAULT_OVERSCAN,
        viewport_height: None,
        show_scrollbar: true,
        scrollbar_config: None,
        overscroll: None,
        content_padding: Space::Px(0.0),
        keyboard_scroll: true,
    }
}

impl<T, F> VirtualList<T, F>
where
    T: 'static,
    F: Fn(usize, &ListItem<T>) -> View + Clone + 'static,
{
    /// Stable key for the list. Defaults to a positional widget key; set one
    /// when lists come and go around it so their scroll state stays put.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Row heights. Default: every row 44px.
    pub fn extent(mut self, extent: RowExtent<T>) -> Self {
        self.extent = extent;
        self
    }

    /// Rows built beyond each visible edge, and the quantum the window moves
    /// in: the list rebuilds once per `rows` rows scrolled. Default 8.
    pub fn overscan(mut self, rows: usize) -> Self {
        self.overscan = rows.max(1);
        self
    }

    /// Pins the visible height instead of filling the parent.
    ///
    /// By default the list fills its flex parent and learns its height from
    /// layout; a fixed height sizes it to a set number of rows.
    pub fn viewport_height(mut self, height: f32) -> Self {
        self.viewport_height = Some(height.max(1.0));
        self
    }

    /// Insets the rows from the viewport's edges by `padding` on all four
    /// sides. Default none.
    ///
    /// The inset belongs to the content, which is what padding the list's
    /// parent cannot give: the viewport clips on its own edge, so a parent's
    /// padding leaves the clip lying exactly along the rows and cuts whatever
    /// a row draws outside its box — a selection ring, a focus outline, a
    /// hover lift. Inset content keeps that room inside the clip, and the top
    /// and bottom insets scroll away with the rows they belong to.
    pub fn content_padding(mut self, padding: Space) -> Self {
        self.content_padding = padding;
        self
    }

    /// Whether to show the scrollbar (default: true).
    pub fn show_scrollbar(mut self, show: bool) -> Self {
        self.show_scrollbar = show;
        self
    }

    /// Scrollbar appearance and overscroll from a theme. Default: the
    /// ambient theme at build time.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.scrollbar_config = Some(ScrollbarConfig::from_theme(theme));
        self.overscroll = Some(theme.scroll_overscroll());
        self
    }

    /// Overscroll behavior, overriding the theme's.
    pub fn overscroll(mut self, mode: ScrollOverscroll) -> Self {
        self.overscroll = Some(mode);
        self
    }

    /// Whether arrows, Page Up/Down and Home/End scroll the list. Default
    /// `true`; a list that navigates its rows by those keys turns it off (see
    /// [`ScrollViewBuilder::keyboard_scroll`](crate::widgets::ScrollViewBuilder::keyboard_scroll)).
    pub fn keyboard_scroll(mut self, enabled: bool) -> Self {
        self.keyboard_scroll = enabled;
        self
    }

    /// Scrollbar appearance directly, for callers that resolved a theme
    /// earlier than this build.
    pub fn scrollbar_config(mut self, config: ScrollbarConfig) -> Self {
        self.scrollbar_config = Some(config);
        self
    }

    /// Builds the list.
    pub fn build(self) -> View {
        let key = self
            .key
            .unwrap_or_else(|| crate::widgets::generate_widget_key("virtual-list"));
        let viewport_key = format!("{key}-scroll-viewport");

        // The size signal persists in the state. Layout resolves the real size
        // a frame after the build that needs it, so a build with nothing
        // measured yet seeds — from the pinned height if there is one and from
        // the window otherwise — and the measurement owns both axes from then
        // on. Seeding rather than re-pinning every build is what keeps the two
        // from fighting: a pinned height the parent refuses to grant would be
        // rewritten by the measurement and re-forced by the rebuild that
        // followed it, once per frame, forever. Quietly, because this runs
        // inside the build that is about to read it.
        let viewport_size = self.state.viewport_size.clone();
        if viewport_size.get_untracked().height <= 0.0 {
            let ambient = crate::viewport().get_untracked();
            viewport_size.set_quiet(Viewport {
                width: ambient.width,
                height: self.viewport_height.unwrap_or(ambient.height).max(1.0),
            });
        }
        crate::register_measured_size(viewport_key.clone(), &viewport_size);

        // Positions are resolved once per build of the list's parent — O(1)
        // for a fixed extent, one pass over the items otherwise — and handed
        // to the state for `scroll_to_index`.
        // The vertical inset rides in the layout, so the lead and trail
        // spacers hold it and every position the list and its callers trade
        // in — window, bounds, reveal — is already in content space.
        // The rows' positions are arithmetic on the inset, so it resolves
        // here, against the theme whose tokens the tree lays out with.
        let padding = ThemeContext::current_theme()
            .tokens()
            .space(self.content_padding)
            .max(0.0);
        let layout = Rc::new(
            match &self.extent {
                RowExtent::Fixed(h) => RowLayout::fixed(self.items.len(), *h),
                RowExtent::PerItem(f) => RowLayout::variable(self.items.iter().map(|item| f(item))),
            }
            .with_inset(padding),
        );
        *self.state.layout.borrow_mut() = Some(Rc::clone(&layout));

        let state = self.state;
        let items = self.items;
        let row = self.row;
        let overscan = self.overscan;
        let fixed_height = self.viewport_height;
        let show_scrollbar = self.show_scrollbar;
        let scrollbar_config = self.scrollbar_config;
        let overscroll = self.overscroll;
        let keyboard_scroll = self.keyboard_scroll;
        let component_key = key.clone();

        component(component_key, move || {
            // The window is the only tracked read: a per-build Computed the
            // effect keeps alive. Every physics tick recomputes it (O(log n))
            // and, while the range holds, the effect skips this closure.
            let window = Computed::new({
                let scroll = state.scroll.scroll_signal().clone();
                let viewport_size = viewport_size.clone();
                let layout = Rc::clone(&layout);
                move || {
                    let offset = scroll.get().offset();
                    let vh = viewport_size.get().height;
                    window(&layout, offset, vh, overscan)
                }
            });
            let range = window.get();

            let total = layout.total();
            // The spacers stand in for the rows that are not built; a reader
            // counting the list must not count them.
            let spacer = |name: &str, height: f32| {
                View::new()
                    .key(format!("{key}-{name}"))
                    .style(
                        Style::new()
                            .height(height)
                            .width_percent(100.0)
                            .flex_shrink(0.0),
                    )
                    .a11y_hidden(true)
            };
            let mut children = Vec::with_capacity(range.len() + 2);
            children.push(spacer("lead", layout.top(range.start)));
            let total_rows = items.len();
            for index in range.clone() {
                let item = &items[index];
                let height = layout.height(index);
                // Rows stretch to the column's width; only the height is the
                // list's to set. Where a row stands is stated, not counted:
                // only the rows on screen are built, and the first of those is
                // rarely the first of the list. What a row *is* stays the
                // caller's to say — a row here may be one item or a whole
                // shelf of them, and the list cannot tell.
                let view = row(index, item)
                    .key(format!("{key}-row-{}", item.id))
                    .a11y_in_set(index, total_rows)
                    .with_style(move |s| s.height(height).flex_shrink(0.0));
                children.push(view);
            }
            children.push(spacer("trail", total - layout.top(range.end)));

            let rows = View::new()
                .key(format!("{key}-rows"))
                .style(
                    Style::new()
                        .column()
                        // Rows stand at the tops the layout states, so
                        // nothing may sit between them.
                        .gap(Space::Px(0.0))
                        .width_percent(100.0)
                        .padding_vh(Space::Px(0.0), Space::Px(padding)),
                )
                .children(children)
                .role(Role::List)
                // AccessKit reads the total from the nearest ancestor that
                // declares one; ARIA reads it from the row.
                .a11y_set_size(total_rows);

            let theme = ThemeContext::current_theme();
            let scrollbar_config = scrollbar_config
                .clone()
                .unwrap_or_else(|| ScrollbarConfig::from_theme(&*theme));
            let overscroll = overscroll.unwrap_or_else(|| theme.scroll_overscroll());
            let mut scrolling = scroll_view(rows)
                .controller(&state.scroll)
                .key_prefix(key.clone())
                .content_height(total)
                .show_scrollbar(show_scrollbar)
                .scrollbar_config(scrollbar_config)
                .overscroll(overscroll)
                .keyboard_scroll(keyboard_scroll);
            scrolling = match fixed_height {
                Some(px) => scrolling.viewport_height(px),
                None => scrolling.fill(),
            };

            // The component's own key must sit on a node of its own, not on
            // the scroll viewport the registry and the measured-height signal
            // look up by name.
            let outer = match fixed_height {
                Some(px) => Style::new().column().width_percent(100.0).height(px),
                None => Style::new()
                    .column()
                    .width_percent(100.0)
                    .flex_grow(1.0)
                    .flex_shrink(1.0)
                    .min_height(0.0),
            };
            View::new().style(outer).child(scrolling.build())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumina::ViewTree;

    fn items(n: u64) -> Rc<[ListItem<String>]> {
        (0..n)
            .map(|i| ListItem::new(i, format!("Row {i}")))
            .collect()
    }

    #[test]
    fn fixed_layout_positions() {
        let layout = RowLayout::fixed(10, 20.0);
        assert_eq!(layout.total(), 200.0);
        assert_eq!(layout.top(3), 60.0);
        assert_eq!(layout.top(10), 200.0);
        assert_eq!(layout.height(9), 20.0);
        assert_eq!(layout.row_at(0.0), 0);
        assert_eq!(layout.row_at(59.9), 2);
        assert_eq!(layout.row_at(60.0), 3);
        assert_eq!(
            layout.row_at(10_000.0),
            9,
            "past the end clamps to the last row"
        );
        assert_eq!(layout.row_at(-5.0), 0, "a bounce above the top is row 0");
    }

    #[test]
    fn variable_layout_positions() {
        let layout = RowLayout::variable([10.0, 30.0, 20.0]);
        assert_eq!(layout.len(), 3);
        assert_eq!(layout.total(), 60.0);
        assert_eq!(layout.top(1), 10.0);
        assert_eq!(layout.top(2), 40.0);
        assert_eq!(layout.height(1), 30.0);
        assert_eq!(layout.row_at(9.9), 0);
        assert_eq!(layout.row_at(10.0), 1);
        assert_eq!(layout.row_at(39.9), 1);
        assert_eq!(layout.row_at(40.0), 2);
        assert_eq!(layout.row_at(999.0), 2);
    }

    #[test]
    fn an_inset_layout_is_one_padded_coordinate_space() {
        let layout = RowLayout::fixed(10, 20.0).with_inset(8.0);
        assert_eq!(layout.top(0), 8.0, "the first row starts below the inset");
        assert_eq!(layout.top(3), 68.0);
        assert_eq!(layout.top(10), 208.0, "the bottom of the last row");
        assert_eq!(layout.total(), 216.0, "both insets are content");
        assert_eq!(layout.height(3), 20.0, "rows are unchanged");
        assert_eq!(layout.row_at(0.0), 0, "the top inset belongs to row 0");
        assert_eq!(layout.row_at(27.9), 0);
        assert_eq!(layout.row_at(28.0), 1);
        assert_eq!(layout.row_at(1_000.0), 9, "the bottom inset to the last");
    }

    #[test]
    fn an_inset_variable_layout_shifts_the_same_way() {
        let layout = RowLayout::variable([10.0, 30.0, 20.0]).with_inset(5.0);
        assert_eq!(layout.top(0), 5.0);
        assert_eq!(layout.top(2), 45.0);
        assert_eq!(layout.total(), 70.0);
        assert_eq!(layout.row_at(14.9), 0);
        assert_eq!(layout.row_at(15.0), 1);
    }

    #[test]
    fn empty_layout_is_inert() {
        let layout = RowLayout::fixed(0, 20.0);
        assert!(layout.is_empty());
        assert_eq!(layout.total(), 0.0);
        assert_eq!(layout.row_at(50.0), 0);
        assert_eq!(window(&layout, 0.0, 300.0, 8), 0..0);
    }

    #[test]
    fn window_is_quantized_to_blocks() {
        let layout = RowLayout::fixed(1000, 10.0);
        // Rows 0..=30 visible: last row 30 is in block 3, so the window
        // ends after block 4.
        assert_eq!(window(&layout, 0.0, 300.0, 8), 0..40);
        // Neither edge has crossed a block boundary yet.
        assert_eq!(window(&layout, 19.9, 300.0, 8), 0..40);
        // The trailing edge reaches row 32 (block 4): one more block.
        assert_eq!(window(&layout, 20.0, 300.0, 8), 0..48);
        // The leading edge reaches row 16 (block 2): the lead block moves.
        assert_eq!(window(&layout, 160.0, 300.0, 8), 8..56);
        // Deep in the list.
        assert_eq!(window(&layout, 5000.0, 300.0, 8), 488..544);
        // The end never passes the item count.
        assert_eq!(window(&layout, 9_900.0, 300.0, 8), 976..1000);
    }

    #[test]
    fn overscan_of_one_is_per_row() {
        let layout = RowLayout::fixed(100, 10.0);
        assert_eq!(window(&layout, 0.0, 50.0, 1), 0..7);
        assert_eq!(window(&layout, 10.0, 50.0, 1), 0..8);
        assert_eq!(window(&layout, 20.0, 50.0, 1), 1..9);
    }

    #[test]
    fn viewport_taller_than_content_builds_everything() {
        let layout = RowLayout::fixed(5, 10.0);
        assert_eq!(window(&layout, 0.0, 300.0, 8), 0..5);
    }

    /// The reactive contract the widget rests on: an effect reading a
    /// window Computed re-runs only when the range changes, however often
    /// the scroll signal underneath it is written.
    #[test]
    fn window_computed_suppresses_unchanged_ranges() {
        use std::cell::Cell;

        let scroll = Signal::new(ScrollState::new());
        let layout = Rc::new(RowLayout::fixed(1000, 10.0));
        let runs = Rc::new(Cell::new(0));
        let _effect = lumina::Effect::new({
            let scroll = scroll.clone();
            let layout = Rc::clone(&layout);
            let runs = runs.clone();
            move || {
                let computed = Computed::new({
                    let scroll = scroll.clone();
                    let layout = Rc::clone(&layout);
                    move || window(&layout, scroll.get().offset(), 320.0, 8)
                });
                let _ = computed.get();
                runs.set(runs.get() + 1);
            }
        });
        assert_eq!(runs.get(), 1);

        let mut state = scroll.get();
        state.set_bounds(0.0, 0.0, 10_000.0, 320.0);
        scroll.set(state);
        // Viewport 320px shows rows first..=first+32; for offsets below 80
        // the leading edge stays in block 0 and the trailing in block 4.
        for offset in [10.0, 25.0, 60.0, 79.0] {
            let mut state = scroll.get();
            state.scroll_to(offset, false);
            scroll.set(state);
        }
        assert_eq!(runs.get(), 1, "scrolling inside the window must not re-run");

        let mut state = scroll.get();
        state.scroll_to(80.0, false);
        scroll.set(state);
        assert_eq!(runs.get(), 2, "crossing a block boundary re-runs once");
    }

    /// The pinned height is a seed, not a pin the build re-forces. If it
    /// were, a parent that granted less than the pin would have the
    /// measurement and the rebuild overwrite each other once a frame forever.
    #[test]
    fn a_measured_height_survives_the_next_build() {
        let state = VirtualListState::new();
        let build = || {
            virtual_list(&state, items(100), |_, item| {
                View::new().text(item.data.clone())
            })
            .key("vl")
            .extent(RowExtent::Fixed(10.0))
            .viewport_height(300.0)
            .build()
        };

        let mut tree = ViewTree::new(build()).expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");
        assert_eq!(state.viewport_size().get_untracked().height, 300.0);

        // What layout actually granted, which need not be what was asked for.
        state.viewport_size().set(Viewport {
            width: 400.0,
            height: 120.0,
        });
        let _ = build();

        assert_eq!(state.viewport_size().get_untracked().height, 120.0);
    }

    #[test]
    fn builds_only_the_window_with_honest_spacers() {
        let state = VirtualListState::new();
        let view = virtual_list(&state, items(1000), |_, item| {
            View::new().text(item.data.clone())
        })
        .key("vl")
        .extent(RowExtent::Fixed(10.0))
        .viewport_height(300.0)
        .build();
        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");

        assert!(tree.id_for_key("vl-row-0").is_some());
        assert!(tree.id_for_key("vl-row-39").is_some());
        assert!(tree.id_for_key("vl-row-40").is_none(), "past the window");
        let (_, lead) = tree.view_by_key("vl-lead").expect("lead spacer");
        assert_eq!(lead.height, 0.0);
        let (_, trail) = tree.view_by_key("vl-trail").expect("trail spacer");
        assert_eq!(trail.height, 9600.0);
        let (_, rows) = tree.view_by_key("vl-rows").expect("rows");
        assert_eq!(rows.height, 10_000.0, "content is the full extent");

        let bounds = state.scroll_signal().get();
        assert_eq!(bounds.content_height(), 10_000.0);
        assert_eq!(bounds.viewport_height(), 300.0);
        assert_eq!(state.layout().map(|l| l.len()), Some(1000));
    }

    #[test]
    fn scroll_to_index_reveals_minimally() {
        let state = VirtualListState::new();
        let _ = virtual_list(&state, items(100), |_, _| View::new())
            .extent(RowExtent::per_item(|item| {
                if item.id % 2 == 0 { 20.0 } else { 40.0 }
            }))
            .viewport_height(100.0)
            .build();

        assert!(
            state.scroll_to_index(1, false),
            "already visible: still true"
        );
        assert_eq!(state.offset(), 0.0);

        assert!(state.scroll_to_index(5, false));
        // Rows 0..=5 are 20,40,20,40,20,40 → row 5 spans 140..180; viewport
        // 100 → offset 80.
        assert_eq!(state.offset(), 80.0);

        assert!(state.scroll_to_index(0, false));
        assert_eq!(state.offset(), 0.0);

        assert!(!state.scroll_to_index(100, false), "out of range");
        assert!(
            !VirtualListState::new().scroll_to_index(0, false),
            "unbuilt list has no layout"
        );
    }

    /// The padding is content: the spacers hold it, the scroll bounds count
    /// it, and the rows sit inside it on every side.
    #[test]
    fn content_padding_insets_the_rows_inside_the_viewport() {
        let state = VirtualListState::new();
        let view = virtual_list(&state, items(1000), |_, item| {
            View::new().text(item.data.clone())
        })
        .key("vl")
        .extent(RowExtent::Fixed(10.0))
        .viewport_height(300.0)
        .content_padding(Space::Px(12.0))
        .build();
        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");

        let (_, lead) = tree.view_by_key("vl-lead").expect("lead spacer");
        assert_eq!(lead.height, 12.0, "the top padding is the lead spacer");
        let (_, rows) = tree.view_by_key("vl-rows").expect("rows");
        assert_eq!(rows.height, 10_024.0, "the extent plus both paddings");
        let (_, viewport) = tree.view_by_key("vl-scroll-viewport").expect("viewport");
        let (_, row) = tree.view_by_key("vl-row-0").expect("first row");
        assert_eq!(
            row.width,
            viewport.width - 24.0,
            "rows are inset horizontally inside the viewport"
        );
        assert_eq!(row.x, 12.0);
        assert_eq!(row.y, 12.0);

        assert_eq!(state.scroll_signal().get().content_height(), 10_024.0);
    }

    /// Revealing an edge row brings its padding with it, rather than parking
    /// the row flush against an edge every other side of the content pads.
    #[test]
    fn scroll_to_index_reveals_the_edge_padding() {
        let state = VirtualListState::new();
        let _ = virtual_list(&state, items(100), |_, _| View::new())
            .extent(RowExtent::Fixed(10.0))
            .viewport_height(100.0)
            .content_padding(Space::Px(12.0))
            .build();

        assert!(state.scroll_to_index(99, false));
        assert_eq!(state.offset(), 924.0, "1024 of content, 100 of viewport");

        assert!(state.scroll_to_index(0, false));
        assert_eq!(state.offset(), 0.0);
    }

    #[test]
    fn animated_scroll_to_index_moves_under_ticks() {
        let state = VirtualListState::new();
        let _ = virtual_list(&state, items(10_000), |_, _| View::new())
            .extent(RowExtent::Fixed(10.0))
            .viewport_height(200.0)
            .build();
        assert!(state.scroll_to_index(5_000, true));
        assert_eq!(state.offset(), 0.0, "animated: nothing moves until a tick");
        for _ in 0..120 {
            state.controller().tick(1.0 / 120.0);
        }
        let offset = state.offset();
        assert!(
            offset > 40_000.0,
            "offset after a second of ticks: {offset}"
        );
    }

    #[test]
    fn rows_keep_their_own_view_and_gain_size() {
        let state = VirtualListState::new();
        let view = virtual_list(&state, items(3), |i, _| {
            View::new()
                .style(Style::new().background(lumina::Color::RED))
                .text(format!("{i}"))
        })
        .key("vl")
        .extent(RowExtent::Fixed(25.0))
        .viewport_height(200.0)
        .build();
        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(300.0, 200.0).expect("layout");
        let (_, viewport) = tree.view_by_key("vl-scroll-viewport").expect("viewport");
        let (_, r1) = tree.view_by_key("vl-row-1").expect("row 1");
        assert_eq!(r1.height, 25.0);
        assert_eq!(r1.y, 25.0);
        assert_eq!(r1.width, viewport.width);
    }
}
