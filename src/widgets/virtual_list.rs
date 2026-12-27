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
//! - **Extents** are either model-driven ([`RowExtent::Fixed`] is arithmetic,
//!   [`RowExtent::PerItem`] is a prefix sum computed once per build) or
//!   layout-measured ([`RowExtent::Estimated`] lets rows lay out at their
//!   natural height, caches each height by [`ListItem::id`], updates spacers
//!   in O(log n) via a Fenwick tree, and compensates the scroll offset when
//!   rows above the viewport change height).
//!
//! Declared extents ([`RowExtent::Fixed`] and [`RowExtent::PerItem`]) clamp
//! each row to its declared height; use [`RowExtent::Estimated`] when rows
//! wrap or size to their own contents.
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
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::{Rc, Weak};

use lumina::a11y::Role;
use lumina::{Computed, Signal, Space, Style, View, ViewTree};

use crate::layout::Viewport;

use crate::component::component;
use crate::theme::{ScrollOverscroll, Theme, ThemeContext};
use crate::widgets::list::ListItem;
use crate::widgets::scroll_controller::{ScrollController, ScrollState};
use crate::widgets::scroll_view::{ScrollbarGutter, scroll_view};
use crate::widgets::scrollbar::ScrollbarConfig;

const DEFAULT_ROW_HEIGHT: f32 = 44.0;
const DEFAULT_OVERSCAN: usize = 8;
/// Deadband for measured height and width comparisons, preventing sub-pixel
/// layout jitter from triggering rebuild loops.
const MEASURE_DEADBAND: f32 = 0.5;
/// Maximum post-measurement settle passes for a single `scroll_to_index` call
/// in [`RowExtent::Estimated`] mode.
const MAX_SCROLL_TO_SETTLES: u8 = 4;

fn sanitize_estimate(height: f32) -> f32 {
    if height.is_finite() && height > 0.0 {
        height.max(1.0)
    } else {
        DEFAULT_ROW_HEIGHT
    }
}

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
    /// Auto-measured variable row heights, seeded with an estimated height (in
    /// logical pixels) until each row enters the visible window.
    ///
    /// Rows lay out at their natural height rather than being clamped to the
    /// estimate. After layout, mounted rows are measured and cached by
    /// [`ListItem::id`], spacers and scroll bounds update without rebuilding
    /// the parent view, and rows above the viewport compensate the scroll
    /// offset so visible rows stay stationary when scrolling upward.
    Estimated(f32),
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
            Self::Estimated(h) => Self::Estimated(*h),
        }
    }
}

impl<T> std::fmt::Debug for RowExtent<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Fixed(h) => f.debug_tuple("Fixed").field(h).finish(),
            Self::PerItem(_) => f.write_str("PerItem(..)"),
            Self::Estimated(h) => f.debug_tuple("Estimated").field(h).finish(),
        }
    }
}

#[derive(Debug, Clone)]
enum RowLayoutKind {
    Fixed(f32),
    /// `len + 1` prefix sums (`tops[0] == 0.0`).
    Prefix(Vec<f64>),
    /// O(log n) point-updatable variable heights backed by a 1-indexed Fenwick
    /// (Binary Indexed) tree.
    Fenwick {
        heights: Vec<f32>,
        /// Length `len + 1`, with `tree[0] == 0.0`.
        tree: Vec<f64>,
        total: f64,
    },
}

/// Resolved row positions for one build: where every row starts and the
/// total extent.
///
/// Fixed extents are arithmetic; variable extents keep f64 prefix sums (or an
/// f64 Fenwick tree when heights are measured incrementally) so a million-row
/// total stays exact (taffy's f32 layout is the real ceiling).
#[derive(Debug, Clone)]
pub struct RowLayout {
    len: usize,
    kind: RowLayoutKind,
    /// Empty content above the first row and below the last. See
    /// [`with_inset`](Self::with_inset).
    inset: f32,
}

impl PartialEq for RowLayout {
    fn eq(&self, other: &Self) -> bool {
        if self.len != other.len || self.inset != other.inset {
            return false;
        }
        match (&self.kind, &other.kind) {
            (RowLayoutKind::Fixed(a), RowLayoutKind::Fixed(b)) => a == b,
            (RowLayoutKind::Prefix(a), RowLayoutKind::Prefix(b)) => a == b,
            (
                RowLayoutKind::Fenwick { heights: a, .. },
                RowLayoutKind::Fenwick { heights: b, .. },
            ) => a == b,
            _ => (0..self.len).all(|i| self.height(i) == other.height(i)),
        }
    }
}

impl RowLayout {
    /// Positions for `len` rows of `height` each.
    pub fn fixed(len: usize, height: f32) -> Self {
        Self {
            len,
            kind: RowLayoutKind::Fixed(height.max(0.0)),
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
            kind: RowLayoutKind::Prefix(tops),
            inset: 0.0,
        }
    }

    /// Positions for rows of the given heights, backed by an O(log n)
    /// point-updatable Fenwick tree (built in linear O(n) time).
    pub(crate) fn fenwick(heights: impl IntoIterator<Item = f32>) -> Self {
        let heights: Vec<f32> = heights
            .into_iter()
            .map(|h| if h.is_finite() { h.max(0.0) } else { 0.0 })
            .collect();
        let len = heights.len();
        let mut tree = vec![0.0_f64; len + 1];
        let mut total = 0.0_f64;
        for (i, &h) in heights.iter().enumerate() {
            let h64 = f64::from(h);
            total += h64;
            let idx = i + 1;
            tree[idx] += h64;
            let parent = idx + (idx & idx.wrapping_neg());
            if parent <= len {
                tree[parent] += tree[idx];
            }
        }
        Self {
            len,
            kind: RowLayoutKind::Fenwick {
                heights,
                tree,
                total,
            },
            inset: 0.0,
        }
    }

    /// Updates a single row's height in O(log n) time when backed by a Fenwick
    /// tree, returning the signed delta (`new - old`).
    pub(crate) fn set_height(&mut self, index: usize, new_height: f32) -> f32 {
        let new_h = if new_height.is_finite() {
            new_height.max(0.0)
        } else {
            return 0.0;
        };
        let RowLayoutKind::Fenwick {
            heights,
            tree,
            total,
        } = &mut self.kind
        else {
            return 0.0;
        };
        if index >= heights.len() {
            return 0.0;
        }
        let old_h = heights[index];
        let delta = f64::from(new_h) - f64::from(old_h);
        if delta == 0.0 {
            return 0.0;
        }
        heights[index] = new_h;
        *total = (*total + delta).max(0.0);
        let len = heights.len();
        let mut idx = index + 1;
        while idx <= len {
            tree[idx] += delta;
            idx += idx & idx.wrapping_neg();
        }
        delta as f32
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
        let top = match &self.kind {
            RowLayoutKind::Fixed(h) => (index as f64 * f64::from(*h)) as f32,
            RowLayoutKind::Prefix(tops) => tops[index] as f32,
            RowLayoutKind::Fenwick { tree, total, .. } => {
                if index == self.len {
                    *total as f32
                } else {
                    let mut sum = 0.0_f64;
                    let mut idx = index;
                    while idx > 0 {
                        sum += tree[idx];
                        idx &= idx - 1;
                    }
                    sum as f32
                }
            }
        };
        top + self.inset
    }

    /// Height of row `index`.
    pub fn height(&self, index: usize) -> f32 {
        match &self.kind {
            RowLayoutKind::Fixed(h) => *h,
            RowLayoutKind::Prefix(tops) if index < self.len => {
                (tops[index + 1] - tops[index]) as f32
            }
            RowLayoutKind::Fenwick { heights, .. } if index < self.len => heights[index],
            RowLayoutKind::Prefix(_) | RowLayoutKind::Fenwick { .. } => 0.0,
        }
    }

    /// The row containing vertical position `y`, clamped to the last row.
    /// Zero for an empty layout.
    pub fn row_at(&self, y: f32) -> usize {
        if self.len == 0 {
            return 0;
        }
        let y = f64::from((y - self.inset).max(0.0));
        let row = match &self.kind {
            RowLayoutKind::Fixed(h) if *h > 0.0 => (y / f64::from(*h)) as usize,
            RowLayoutKind::Fixed(_) => 0,
            // First row whose bottom is past `y`.
            RowLayoutKind::Prefix(tops) => tops[1..].partition_point(|&bottom| bottom <= y),
            RowLayoutKind::Fenwick { tree, .. } => {
                let mut idx = 0usize;
                let mut acc = 0.0_f64;
                let mut step = 1usize << (usize::BITS - 1 - self.len.leading_zeros());
                while step > 0 {
                    let next = idx + step;
                    if next <= self.len && acc + tree[next] <= y {
                        acc += tree[next];
                        idx = next;
                    }
                    step >>= 1;
                }
                idx
            }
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

#[derive(Debug, Clone, Copy)]
struct PendingScrollTo {
    index: usize,
    animated: bool,
    remaining_settles: u8,
}

#[derive(Debug, Clone)]
struct MountedRow {
    index: usize,
    item_id: u64,
    row_key: String,
}

#[derive(Debug)]
struct MeasuredStore {
    /// Cached measured heights keyed by [`ListItem::id`].
    heights: HashMap<u64, f32>,
    /// Viewport width at which `heights` were measured.
    measured_width: Option<f32>,
    /// Fallback height (logical pixels) for unmeasured rows.
    estimate: f32,
    /// Vertical inset (padding) in logical pixels.
    padding: f32,
    /// Live Fenwick-backed layout when in [`RowExtent::Estimated`] mode.
    fenwick: Option<RowLayout>,
    /// Lazily refreshed `Rc<RowLayout>` snapshot for [`VirtualListState::layout`].
    cached_layout: Option<Rc<RowLayout>>,
    /// Rows mounted in the most recent build of the list's component.
    mounted: Vec<MountedRow>,
    /// Pending post-measurement settle for [`VirtualListState::scroll_to_index`].
    pending_scroll_to: Option<PendingScrollTo>,
}

impl MeasuredStore {
    fn new() -> Self {
        Self {
            heights: HashMap::new(),
            measured_width: None,
            estimate: DEFAULT_ROW_HEIGHT,
            padding: 0.0,
            fenwick: None,
            cached_layout: None,
            mounted: Vec::new(),
            pending_scroll_to: None,
        }
    }
}

#[derive(Clone)]
pub(crate) struct MeasuredListEntry {
    measured: Weak<RefCell<MeasuredStore>>,
    scroll: Signal<ScrollState>,
    measure_rev: Signal<u64>,
}

pub(crate) type MeasuredListMap = HashMap<String, MeasuredListEntry>;

fn register_measured_list(viewport_key: String, state: &VirtualListState) {
    crate::window_scope::with_ambient(|ambient| {
        ambient.measured_lists.borrow_mut().insert(
            viewport_key,
            MeasuredListEntry {
                measured: Rc::downgrade(&state.measured),
                scroll: state.scroll.scroll_signal().clone(),
                measure_rev: state.measure_rev.clone(),
            },
        );
    });
}

fn unregister_measured_list(viewport_key: &str) {
    crate::window_scope::with_ambient(|ambient| {
        ambient.measured_lists.borrow_mut().remove(viewport_key);
    });
}

/// Computes the minimal vertical scroll offset that brings `index` into view
/// inside `[offset, offset + viewport]`, or `None` if already visible.
///
/// Oversized rows (taller than `viewport`) align their leading edge so repeated
/// calls never ping-pong between top and bottom.
fn reveal_row_offset(layout: &RowLayout, index: usize, offset: f32, viewport: f32) -> Option<f32> {
    if index >= layout.len() {
        return None;
    }
    // An edge row reveals the inset beside it: stopping flush against
    // the viewport would drop the gutter every other edge of the content
    // still has.
    let top = if index == 0 { 0.0 } else { layout.top(index) };
    let bottom = if index + 1 == layout.len() {
        layout.total()
    } else {
        layout.top(index) + layout.height(index)
    };
    if bottom - top > viewport {
        if (top - offset).abs() > MEASURE_DEADBAND {
            Some(top)
        } else {
            None
        }
    } else if top < offset {
        Some(top)
    } else if bottom > offset + viewport {
        Some(bottom - viewport)
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum PostMeasureScrollAction {
    None,
    Shift(f32),
    ScrollTo { target: f32, animated: bool },
}

/// Measures mounted rows of every live [`RowExtent::Estimated`] virtual list
/// after layout, updating Fenwick heights, compensating the scroll offset when
/// rows above the viewport change height, and settling pending
/// `scroll_to_index` jumps.
///
/// Returns `(any_changed, shifted_viewport_keys)` so callers with mutable
/// access to the `ViewTree` can immediately snap the shifted scroll offsets
/// before rendering the current frame.
pub(crate) fn apply_measured_row_heights(tree: &ViewTree) -> (bool, Vec<String>) {
    let entries: Vec<(
        String,
        Rc<RefCell<MeasuredStore>>,
        Signal<ScrollState>,
        Signal<u64>,
    )> = crate::window_scope::with_ambient(|ambient| {
        let mut map = ambient.measured_lists.borrow_mut();
        map.retain(|_, entry| entry.measured.strong_count() > 0);
        map.iter()
            .filter_map(|(key, entry)| {
                entry.measured.upgrade().map(|measured| {
                    (
                        key.clone(),
                        measured,
                        entry.scroll.clone(),
                        entry.measure_rev.clone(),
                    )
                })
            })
            .collect()
    });

    let mut any_dirty = false;
    let mut shifted_viewport_keys = Vec::new();

    for (viewport_key, measured, scroll_signal, measure_rev) in entries {
        let Some((owner_tree, _, viewport_rect)) = crate::find_tree_with_key(tree, &viewport_key)
        else {
            continue;
        };
        let scroll_before = scroll_signal.get_untracked();
        let scroll_offset = scroll_before.offset();
        let viewport_h = if viewport_rect.height > MEASURE_DEADBAND {
            viewport_rect.height
        } else {
            scroll_before.viewport_height()
        };

        let (layout_changed, new_total, scroll_action) = {
            let mut m = measured.borrow_mut();
            let estimate = m.estimate;
            let padding = m.padding;
            let Some(len) = m.fenwick.as_ref().map(RowLayout::len) else {
                continue;
            };
            if len == 0 {
                m.pending_scroll_to = None;
                continue;
            }

            let anchor_eligible = scroll_offset > MEASURE_DEADBAND && !m.mounted.is_empty();
            let (anchor_index, old_anchor_top) = match m.fenwick.as_ref() {
                Some(f) => {
                    let idx = f.row_at(scroll_offset);
                    (idx, f.top(idx))
                }
                None => continue,
            };
            let anchor_in_window = m
                .mounted
                .first()
                .is_some_and(|first| anchor_index >= first.index)
                && m.mounted
                    .last()
                    .is_some_and(|last| anchor_index <= last.index);

            // Invalidate cached heights when the viewport width changes so
            // wrapped text and width-dependent rows re-measure cleanly.
            let mut invalidated = false;
            if viewport_rect.width > MEASURE_DEADBAND {
                match m.measured_width {
                    None => {
                        m.measured_width = Some(viewport_rect.width);
                    }
                    Some(prev_w) if (viewport_rect.width - prev_w).abs() > MEASURE_DEADBAND => {
                        m.measured_width = Some(viewport_rect.width);
                        m.heights.clear();
                        if let Some(fenwick) = m.fenwick.as_mut() {
                            invalidated = (0..len)
                                .any(|i| (fenwick.height(i) - estimate).abs() > MEASURE_DEADBAND);
                            *fenwick = RowLayout::fenwick(std::iter::repeat_n(estimate, len))
                                .with_inset(padding);
                        }
                    }
                    Some(_) => {}
                }
            }

            let mut any_row_changed = false;
            let mut updates: Vec<(usize, u64, f32)> = Vec::new();
            for mounted in &m.mounted {
                if mounted.index >= len {
                    continue;
                }
                let Some((_, rect)) = owner_tree.view_by_key(&mounted.row_key) else {
                    continue;
                };
                if !rect.height.is_finite() {
                    continue;
                }
                let measured_h = rect.height.max(0.0);
                if m.heights
                    .get(&mounted.item_id)
                    .is_some_and(|&cached| (measured_h - cached).abs() <= MEASURE_DEADBAND)
                {
                    continue;
                }
                updates.push((mounted.index, mounted.item_id, measured_h));
            }
            for (index, item_id, measured_h) in updates {
                m.heights.insert(item_id, measured_h);
                if let Some(fenwick) = m.fenwick.as_mut() {
                    let prev_h = fenwick.height(index);
                    if (measured_h - prev_h).abs() > MEASURE_DEADBAND {
                        fenwick.set_height(index, measured_h);
                        any_row_changed = true;
                    }
                }
            }

            let layout_changed = any_row_changed || invalidated;
            if layout_changed {
                m.cached_layout = None;
            }

            let (new_total, raw_anchor_delta) = match m.fenwick.as_ref() {
                Some(f) => (f.total(), f.top(anchor_index) - old_anchor_top),
                None => continue,
            };

            let mut scroll_action = PostMeasureScrollAction::None;
            if let Some(mut pending) = m.pending_scroll_to {
                if pending.index >= len {
                    m.pending_scroll_to = None;
                } else {
                    let target_mounted = m.mounted.iter().any(|r| r.index == pending.index);
                    if !pending.animated {
                        if target_mounted {
                            let reveal = m.fenwick.as_ref().and_then(|f| {
                                reveal_row_offset(f, pending.index, scroll_offset, viewport_h)
                            });
                            if let Some(target) = reveal
                                && (target - scroll_offset).abs() > MEASURE_DEADBAND
                            {
                                scroll_action = PostMeasureScrollAction::ScrollTo {
                                    target,
                                    animated: false,
                                };
                                if pending.remaining_settles > 1 {
                                    pending.remaining_settles -= 1;
                                    m.pending_scroll_to = Some(pending);
                                } else {
                                    m.pending_scroll_to = None;
                                }
                            } else {
                                m.pending_scroll_to = None;
                            }
                        }
                    } else if target_mounted {
                        let ref_offset = scroll_before.scroll_target().unwrap_or(scroll_offset);
                        let reveal = m.fenwick.as_ref().and_then(|f| {
                            reveal_row_offset(f, pending.index, ref_offset, viewport_h)
                        });
                        if let Some(target) = reveal
                            && (target - ref_offset).abs() > MEASURE_DEADBAND
                        {
                            scroll_action = PostMeasureScrollAction::ScrollTo {
                                target,
                                animated: true,
                            };
                        }
                        if pending.remaining_settles > 1 && layout_changed {
                            pending.remaining_settles -= 1;
                            m.pending_scroll_to = Some(pending);
                        } else {
                            m.pending_scroll_to = None;
                        }
                    } else if scroll_before.scroll_target().is_none() {
                        // Animated scroll completed or was cancelled by user input
                        // before reaching the target row.
                        m.pending_scroll_to = None;
                    } else if anchor_eligible
                        && anchor_in_window
                        && raw_anchor_delta.abs() > MEASURE_DEADBAND
                    {
                        scroll_action = PostMeasureScrollAction::Shift(raw_anchor_delta);
                    }
                }
            } else if anchor_eligible
                && anchor_in_window
                && raw_anchor_delta.abs() > MEASURE_DEADBAND
            {
                scroll_action = PostMeasureScrollAction::Shift(raw_anchor_delta);
            }

            (layout_changed, new_total, scroll_action)
        };

        let mut after = scroll_signal.get_untracked();
        let mut offset_shifted = false;
        if (after.content_height() - new_total).abs() > MEASURE_DEADBAND
            || scroll_action != PostMeasureScrollAction::None
        {
            after.set_vertical_bounds(new_total, viewport_h);
        }
        match scroll_action {
            PostMeasureScrollAction::None => {}
            PostMeasureScrollAction::Shift(delta) => {
                after.shift_vertical_offset(delta);
                offset_shifted = true;
            }
            PostMeasureScrollAction::ScrollTo { target, animated } => {
                after.scroll_to(target, animated);
                offset_shifted = !animated;
            }
        }

        let scroll_changed = after != scroll_before;
        if scroll_changed || layout_changed {
            any_dirty = true;
            lumina::batch(|| {
                if scroll_changed {
                    scroll_signal.set(after);
                }
                if layout_changed {
                    measure_rev.set(measure_rev.get_untracked().wrapping_add(1));
                }
            });
        }
        if offset_shifted {
            shifted_viewport_keys.push(viewport_key);
        }
    }

    (any_dirty, shifted_viewport_keys)
}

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
    measured: Rc<RefCell<MeasuredStore>>,
    measure_rev: Signal<u64>,
}

impl Default for VirtualListState {
    fn default() -> Self {
        Self::new()
    }
}

impl VirtualListState {
    /// Fresh state at scroll position zero.
    pub fn new() -> Self {
        Self::from_controller(ScrollController::new(0.0, 0.0))
    }

    /// Creates virtual list state backed by an existing [`ScrollController`],
    /// sharing its scroll and scrollbar signals.
    pub(crate) fn from_controller(scroll: ScrollController) -> Self {
        Self {
            scroll,
            viewport_size: Signal::new(Viewport {
                width: 0.0,
                height: 0.0,
            }),
            layout: Rc::new(RefCell::new(None)),
            measured: Rc::new(RefCell::new(MeasuredStore::new())),
            measure_rev: Signal::new(0),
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
        if let Some(layout) = self.layout.borrow().as_ref() {
            return Some(Rc::clone(layout));
        }
        let mut m = self.measured.borrow_mut();
        if let Some(cached) = m.cached_layout.as_ref() {
            return Some(Rc::clone(cached));
        }
        let snapshot = Rc::new(m.fenwick.as_ref()?.clone());
        m.cached_layout = Some(Rc::clone(&snapshot));
        Some(snapshot)
    }

    /// Clears cached row heights measured in [`RowExtent::Estimated`] mode so
    /// rows re-measure on the next layout pass (for example after changing font
    /// scale or row density without resizing the viewport).
    pub fn invalidate_measured_heights(&self) {
        let changed = {
            let mut m = self.measured.borrow_mut();
            let had_heights = !m.heights.is_empty();
            m.heights.clear();
            m.cached_layout = None;
            let estimate = m.estimate;
            let padding = m.padding;
            if let Some(fenwick) = m.fenwick.as_mut() {
                let len = fenwick.len();
                *fenwick =
                    RowLayout::fenwick(std::iter::repeat_n(estimate, len)).with_inset(padding);
                had_heights
            } else {
                false
            }
        };
        if changed {
            self.measure_rev
                .set(self.measure_rev.get_untracked().wrapping_add(1));
        }
    }

    /// Scrolls the least distance that brings row `index` fully into view.
    ///
    /// Returns `false` when the list has not been built yet or `index` is out
    /// of range. An already-visible row leaves the position alone.
    pub fn scroll_to_index(&self, index: usize, animated: bool) -> bool {
        let signal = self.scroll.scroll_signal();
        let mut state = signal.get_untracked();
        let viewport = state.viewport_height();

        let (found, target, is_estimated) = if let Some(layout) = self.layout.borrow().as_ref() {
            if index >= layout.len() {
                (false, None, false)
            } else {
                (
                    true,
                    reveal_row_offset(layout, index, state.offset(), viewport),
                    false,
                )
            }
        } else {
            let m = self.measured.borrow();
            match m.fenwick.as_ref() {
                Some(fenwick) if index < fenwick.len() => (
                    true,
                    reveal_row_offset(fenwick, index, state.offset(), viewport),
                    true,
                ),
                _ => (false, None, false),
            }
        };

        if !found {
            return false;
        }
        if is_estimated {
            self.measured.borrow_mut().pending_scroll_to = Some(PendingScrollTo {
                index,
                animated,
                remaining_settles: MAX_SCROLL_TO_SETTLES,
            });
        }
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
    scrollbar_gutter: Option<ScrollbarGutter>,
    overscroll: Option<ScrollOverscroll>,
    content_padding: Space,
    keyboard_scroll: bool,
    rows_role: Role,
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
        scrollbar_gutter: None,
        overscroll: None,
        content_padding: Space::Px(0.0),
        keyboard_scroll: true,
        rows_role: Role::List,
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

    /// Overrides the accessibility [`Role`] on the inner rows container
    /// (default: [`Role::List`]). Tables and trees pass
    /// [`Role::GenericContainer`] so their outer `Role::Table` / `Role::Tree`
    /// is not wrapped around a redundant list node.
    pub(crate) fn rows_role(mut self, role: Role) -> Self {
        self.rows_role = role;
        self
    }

    /// Overrides the scroll view's [`ScrollbarGutter`] mode (defaults to
    /// [`scroll_view`]'s [`ScrollbarGutter::Auto`]). Tables pass
    /// [`ScrollbarGutter::Overlay`] so row rules and highlights align
    /// edge-to-edge with the table header even on classic always-visible
    /// scrollbar themes.
    pub(crate) fn scrollbar_gutter(mut self, gutter: ScrollbarGutter) -> Self {
        self.scrollbar_gutter = Some(gutter);
        self
    }

    /// Builds the list.
    pub fn build(self) -> View {
        let key = self.key.unwrap_or_else(|| {
            crate::widgets::claim_scoped_key(
                &format!("virtual-list-{:?}", self.state.viewport_size.id()),
                None,
            )
        });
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
        let fixed_layout: Option<Rc<RowLayout>> = match &self.extent {
            RowExtent::Fixed(h) => {
                unregister_measured_list(&viewport_key);
                let mut m = self.state.measured.borrow_mut();
                m.fenwick = None;
                m.cached_layout = None;
                m.mounted.clear();
                m.pending_scroll_to = None;
                let layout = Rc::new(RowLayout::fixed(self.items.len(), *h).with_inset(padding));
                *self.state.layout.borrow_mut() = Some(Rc::clone(&layout));
                Some(layout)
            }
            RowExtent::PerItem(f) => {
                unregister_measured_list(&viewport_key);
                let mut m = self.state.measured.borrow_mut();
                m.fenwick = None;
                m.cached_layout = None;
                m.mounted.clear();
                m.pending_scroll_to = None;
                let layout = Rc::new(
                    RowLayout::variable(self.items.iter().map(|item| f(item))).with_inset(padding),
                );
                *self.state.layout.borrow_mut() = Some(Rc::clone(&layout));
                Some(layout)
            }
            RowExtent::Estimated(h) => {
                let estimate = sanitize_estimate(*h);
                {
                    let mut m = self.state.measured.borrow_mut();
                    m.estimate = estimate;
                    m.padding = padding;
                    // Prune stale IDs when item churn grows the cache well past
                    // the active item count so streaming lists stay O(n).
                    let prune_threshold = self.items.len().saturating_mul(2).max(256);
                    if m.heights.len() > prune_threshold {
                        let live: HashSet<u64> = self.items.iter().map(|item| item.id).collect();
                        m.heights.retain(|id, _| live.contains(id));
                    }
                    let fenwick = RowLayout::fenwick(
                        self.items
                            .iter()
                            .map(|item| m.heights.get(&item.id).copied().unwrap_or(estimate)),
                    )
                    .with_inset(padding);
                    m.fenwick = Some(fenwick);
                    m.cached_layout = None;
                }
                *self.state.layout.borrow_mut() = None;
                register_measured_list(viewport_key, &self.state);
                None
            }
        };

        let state = self.state;
        let items = self.items;
        let row = self.row;
        let overscan = self.overscan;
        let fixed_height = self.viewport_height;
        let show_scrollbar = self.show_scrollbar;
        let scrollbar_config = self.scrollbar_config;
        let scrollbar_gutter = self.scrollbar_gutter;
        let overscroll = self.overscroll;
        let keyboard_scroll = self.keyboard_scroll;
        let rows_role = self.rows_role;
        let component_key = key.clone();

        component(component_key, move || {
            // Subscribe unconditionally so theme changes invalidate cached rows
            // even when the list is currently empty.
            let theme = ThemeContext::current_theme();
            let is_estimated = fixed_layout.is_none();
            if is_estimated {
                // Track measurement updates on this component's effect only, so
                // spacer/content-height updates never rebuild the parent view.
                let _rev = state.measure_rev.get();
            }

            // The window is the only scroll-tracked read: a per-build Computed
            // the effect keeps alive. Every physics tick recomputes it (O(log n))
            // and, while the range holds, the effect skips this closure.
            let window = Computed::new({
                let scroll = state.scroll.scroll_signal().clone();
                let viewport_size = viewport_size.clone();
                let fixed_layout = fixed_layout.clone();
                let measured = Rc::clone(&state.measured);
                move || {
                    let offset = scroll.get().offset();
                    let vh = viewport_size.get().height;
                    if let Some(layout) = fixed_layout.as_ref() {
                        window(layout, offset, vh, overscan)
                    } else {
                        let m = measured.borrow();
                        match m.fenwick.as_ref() {
                            Some(layout) => window(layout, offset, vh, overscan),
                            None => 0..0,
                        }
                    }
                }
            });
            let range = window.get();

            let (total, lead_height, trail_height) = if let Some(layout) = fixed_layout.as_ref() {
                let total = layout.total();
                (
                    total,
                    layout.top(range.start),
                    (total - layout.top(range.end)).max(0.0),
                )
            } else {
                let m = state.measured.borrow();
                match m.fenwick.as_ref() {
                    Some(layout) => {
                        let total = layout.total();
                        (
                            total,
                            layout.top(range.start),
                            (total - layout.top(range.end)).max(0.0),
                        )
                    }
                    None => (0.0, 0.0, 0.0),
                }
            };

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
            children.push(spacer("lead", lead_height));
            let total_rows = items.len();
            let mut mounted = if is_estimated {
                Vec::with_capacity(range.len())
            } else {
                Vec::new()
            };
            for index in range.clone() {
                let item = &items[index];
                let row_key = format!("{key}-row-{}", item.id);
                // Rows stretch to the column's width. Declared extents pin the
                // height; estimated extents leave height unconstrained so layout
                // measures each row's natural height without clipping. When a
                // row closure returns a bare `component(...)`, wrap it in a
                // dedicated slot so the slot owns `row_key`, height, and
                // `flex_shrink(0.0)` without overwriting the component's key or
                // losing style on `patch_subtree`.
                let row_view = row(index, item);
                let view = if crate::component::is_registered(&row_view) {
                    let slot_style = if let Some(layout) = fixed_layout.as_ref() {
                        Style::new()
                            .column()
                            .width_percent(100.0)
                            .gap(Space::Px(0.0))
                            .height(layout.height(index))
                            .flex_shrink(0.0)
                    } else {
                        mounted.push(MountedRow {
                            index,
                            item_id: item.id,
                            row_key: row_key.clone(),
                        });
                        Style::new()
                            .column()
                            .width_percent(100.0)
                            .gap(Space::Px(0.0))
                            .flex_shrink(0.0)
                    };
                    View::new()
                        .key(row_key)
                        .a11y_in_set(index, total_rows)
                        .style(slot_style)
                        .child(row_view)
                } else if let Some(layout) = fixed_layout.as_ref() {
                    let height = layout.height(index);
                    row_view
                        .key(row_key)
                        .a11y_in_set(index, total_rows)
                        .with_style(move |s| s.height(height).flex_shrink(0.0))
                } else {
                    mounted.push(MountedRow {
                        index,
                        item_id: item.id,
                        row_key: row_key.clone(),
                    });
                    row_view
                        .key(row_key)
                        .a11y_in_set(index, total_rows)
                        .with_style(|s| s.flex_shrink(0.0))
                };
                children.push(view);
            }
            if is_estimated {
                state.measured.borrow_mut().mounted = mounted;
            }
            children.push(spacer("trail", trail_height));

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
                .role(rows_role)
                // AccessKit reads the total from the nearest ancestor that
                // declares one; ARIA reads it from the row.
                .a11y_set_size(total_rows);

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
            if let Some(gutter) = scrollbar_gutter {
                scrolling = scrolling.scrollbar_gutter(gutter);
            }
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

    #[test]
    fn fenwick_layout_matches_variable_prefix_layout_across_mutations() {
        let mut heights = vec![10.0, 30.0, 0.0, 20.0, 55.0, 12.5, 44.0, 100.0, 18.0];
        let mut fenwick = RowLayout::fenwick(heights.iter().copied()).with_inset(7.0);

        let verify = |fenwick: &RowLayout, heights: &[f32]| {
            let reference = RowLayout::variable(heights.iter().copied()).with_inset(7.0);
            assert_eq!(fenwick.len(), reference.len());
            assert!((fenwick.total() - reference.total()).abs() < 1e-3);
            for i in 0..=heights.len() {
                assert!(
                    (fenwick.top(i) - reference.top(i)).abs() < 1e-3,
                    "top({i}) mismatch: {} vs {}",
                    fenwick.top(i),
                    reference.top(i)
                );
            }
            for i in 0..heights.len() {
                assert_eq!(fenwick.height(i), reference.height(i));
            }
            let max_y = reference.total() + 20.0;
            let mut y = -5.0;
            while y <= max_y {
                assert_eq!(
                    fenwick.row_at(y),
                    reference.row_at(y),
                    "row_at({y}) mismatch"
                );
                y += 3.5;
            }
        };

        verify(&fenwick, &heights);

        for &(idx, new_h) in &[(0, 88.0), (2, 16.0), (4, 0.0), (8, 250.0), (1, 14.0)] {
            let delta = fenwick.set_height(idx, new_h);
            assert!((delta - (new_h - heights[idx])).abs() < 1e-4);
            heights[idx] = new_h;
            verify(&fenwick, &heights);
        }
    }

    #[test]
    fn fenwick_handles_100k_rows_accurately() {
        let n = 100_000usize;
        let mut fenwick = RowLayout::fenwick(std::iter::repeat_n(44.0, n));
        assert_eq!(fenwick.len(), n);
        assert_eq!(fenwick.total(), 4_400_000.0);
        assert_eq!(fenwick.row_at(2_200_000.0), 50_000);

        let delta = fenwick.set_height(49_999, 144.0);
        assert_eq!(delta, 100.0);
        assert_eq!(fenwick.total(), 4_400_100.0);
        assert_eq!(fenwick.top(50_000), 2_200_100.0);
        assert_eq!(fenwick.row_at(2_200_050.0), 49_999);
        assert_eq!(fenwick.row_at(2_200_100.0), 50_000);
    }

    #[test]
    fn estimated_fractional_heights_settle_within_deadband_with_zero_oscillation() {
        let state = VirtualListState::new();
        // Fractional heights under Taffy's pixel rounding produce alternating
        // rounded row heights (64px / 65px) and must still converge cleanly.
        let build_list = || {
            virtual_list(&state, items(30), |_, _| {
                View::new().child(View::new().style(Style::new().height(64.3)))
            })
            .key("vl-deadband")
            .extent(RowExtent::Estimated(44.3))
            .viewport_height(200.0)
            .overscan(4)
            .build()
        };

        let mut tree = ViewTree::new(build_list()).expect("tree");
        tree.compute_layout(300.0, 200.0).expect("layout");
        assert!(
            crate::apply_measured_sizes_with_dirty(&tree),
            "first pass records rounded fractional heights vs estimate"
        );
        // Rebuild with updated spacers and re-layout: must settle cleanly.
        tree.set_root(build_list()).expect("rebuilt root");
        tree.compute_layout(300.0, 200.0).expect("rebuilt layout");
        assert!(
            !crate::apply_measured_sizes_with_dirty(&tree),
            "settled fractional heights must not oscillate"
        );

        // Sub-0.5px jitter on an aligned row stays within the deadband and must
        // not dirty the list.
        let aligned_state = VirtualListState::new();
        let aligned = virtual_list(&aligned_state, items(10), |_, _| {
            View::new().child(View::new().style(Style::new().height(64.0)))
        })
        .key("vl-deadband-aligned")
        .extent(RowExtent::Estimated(44.0))
        .viewport_height(200.0)
        .overscan(4)
        .build();
        tree.set_root(aligned).expect("aligned root");
        tree.compute_layout(300.0, 200.0).expect("aligned layout");
        assert!(crate::apply_measured_sizes_with_dirty(&tree));

        let jittered = virtual_list(&aligned_state, items(10), |i, _| {
            let h = if i == 0 { 64.1 } else { 64.0 };
            View::new().child(View::new().style(Style::new().height(h)))
        })
        .key("vl-deadband-aligned")
        .extent(RowExtent::Estimated(44.0))
        .viewport_height(200.0)
        .overscan(4)
        .build();
        tree.set_root(jittered).expect("jittered root");
        tree.compute_layout(300.0, 200.0).expect("jittered layout");
        assert!(
            !crate::apply_measured_sizes_with_dirty(&tree),
            "sub-0.5px jitter must stay suppressed by deadband"
        );
    }

    #[test]
    fn apply_measured_sizes_and_sync_snaps_shifted_offset_on_same_frame() {
        let state = VirtualListState::new();
        let tall_items: Rc<[ListItem<f32>]> = (0..100u64)
            .map(|i| ListItem::new(i, if i < 50 { 120.0 } else { 44.0 }))
            .collect();
        let view = virtual_list(&state, Rc::clone(&tall_items), |_, item| {
            View::new().child(View::new().style(Style::new().height(item.data)))
        })
        .key("vl-sync")
        .extent(RowExtent::Estimated(44.0))
        .viewport_height(200.0)
        .overscan(4)
        .build();

        let mut tree = ViewTree::new(view).expect("tree");
        crate::component::sync_components(&tree);
        tree.compute_layout(400.0, 200.0).expect("initial layout");
        crate::scroll_registry::drive_bounds_and_sync(&mut tree);
        let _ = crate::apply_measured_sizes_and_sync(&mut tree);
        let _ = crate::component::process_partial_updates(&mut tree, |k, e| {
            panic!("patch failed for {k}: {e:?}")
        });
        tree.compute_layout(400.0, 200.0).expect("settled layout");

        // Jump to row 52 (offset = 52 * 44 = 2288) where rows < 50 are unmeasured,
        // then patch + layout so unmeasured 120px rows enter the leading overscan.
        let mut scroller = state.scroll_signal().get_untracked();
        scroller.scroll_to(state.layout().expect("layout").top(52), false);
        state.scroll_signal().set(scroller);
        let _ = crate::component::process_partial_updates(&mut tree, |k, e| {
            panic!("patch failed for {k}: {e:?}")
        });
        tree.compute_layout(400.0, 200.0).expect("jump layout");

        // Same-frame `apply_measured_sizes_and_sync` must update the tree's
        // scroll offset for `vl-sync-scroll-content` immediately before render.
        assert!(crate::apply_measured_sizes_and_sync(&mut tree));
        let shifted_offset = state.offset();
        let viewport_id = tree
            .id_for_key("vl-sync-scroll-viewport")
            .expect("scroll viewport key");
        let (_, tree_scroll_y) = tree
            .scroll_offset(viewport_id)
            .expect("scroll offset snapped on same frame");
        assert!(
            (tree_scroll_y - (-shifted_offset)).abs() < 0.5,
            "tree scroll offset ({tree_scroll_y}) must immediately match -shifted_offset ({})",
            -shifted_offset
        );

        tree.set_root(View::new()).expect("clear root");
        crate::component::sync_components(&tree);
    }

    #[test]
    fn estimated_invalidate_and_churn_prune_cache() {
        let state = VirtualListState::new();
        let build_with = |list_items: Rc<[ListItem<String>]>| {
            virtual_list(&state, list_items, |_, _| {
                View::new().child(View::new().style(Style::new().height(90.0)))
            })
            .key("vl-churn")
            .extent(RowExtent::Estimated(44.0))
            .viewport_height(200.0)
            .overscan(4)
            .build()
        };

        let mut tree = ViewTree::new(build_with(items(20))).expect("tree");
        tree.compute_layout(300.0, 200.0).expect("layout");
        assert!(crate::apply_measured_sizes_with_dirty(&tree));
        assert_eq!(state.layout().expect("layout").height(0), 90.0);

        // Explicit invalidation resets cached heights back to estimate.
        state.invalidate_measured_heights();
        assert_eq!(state.layout().expect("layout").height(0), 44.0);

        // Seed 300 stale IDs into the cache, then rebuild with 10 fresh IDs:
        // prune threshold is max(2 * 10, 256) = 256, so stale IDs must be evicted.
        {
            let mut m = state.measured.borrow_mut();
            for stale_id in 10_000..10_300u64 {
                m.heights.insert(stale_id, 77.0);
            }
        }
        let fresh: Rc<[ListItem<String>]> = (20_000..20_010u64)
            .map(|id| ListItem::new(id, format!("Fresh {id}")))
            .collect();
        let _ = build_with(fresh);
        assert!(
            state.measured.borrow().heights.len() <= 10,
            "churned stale IDs should be pruned on rebuild"
        );
    }

    #[test]
    fn scroll_to_index_aligns_leading_edge_for_oversized_row() {
        let state = VirtualListState::new();
        let _ = virtual_list(&state, items(5), |_, _| View::new())
            .extent(RowExtent::per_item(
                |item| {
                    if item.id == 2 { 400.0 } else { 40.0 }
                },
            ))
            .viewport_height(150.0)
            .build();

        assert!(state.scroll_to_index(2, false));
        assert_eq!(state.offset(), 80.0, "oversized row aligns its top edge");
        // Calling again must be idempotent (no top/bottom ping-pong).
        assert!(state.scroll_to_index(2, false));
        assert_eq!(state.offset(), 80.0);
    }

    #[test]
    fn component_rows_patch_in_place_without_losing_height_or_key() {
        let state = VirtualListState::new();
        let rev = Signal::new(0_u32);
        let view = virtual_list(&state, items(5), {
            let rev = rev.clone();
            move |_, item| {
                let rev = rev.clone();
                let id = item.id;
                crate::component(format!("item-card-{id}"), move || {
                    let n = rev.get();
                    View::new()
                        .style(Style::new().width_percent(100.0).height(20.0))
                        .text(format!("card {id} rev {n}"))
                })
            }
        })
        .key("vl-card")
        .extent(RowExtent::Fixed(40.0))
        .viewport_height(200.0)
        .build();

        let mut tree = ViewTree::new(view).expect("tree");
        crate::component::sync_components(&tree);
        tree.compute_layout(320.0, 200.0).expect("initial layout");

        let (_, slot_before) = tree.view_by_key("vl-card-row-0").expect("row slot");
        let (_, card_before) = tree.view_by_key("item-card-0").expect("component row");
        assert!(
            (slot_before.height - 40.0).abs() <= 0.5,
            "slot must enforce 40px fixed row height, got {}",
            slot_before.height
        );

        rev.set(1);
        let patched = crate::component::process_partial_updates(&mut tree, |k, e| {
            panic!("patch_subtree({k}) failed: {e}")
        });
        assert!(
            patched >= 5,
            "all mounted component rows must patch cleanly"
        );
        tree.compute_layout(320.0, 200.0)
            .expect("post-patch layout");

        let (_, slot_after) = tree.view_by_key("vl-card-row-0").expect("row slot after");
        let (_, card_after) = tree
            .view_by_key("item-card-0")
            .expect("component row after");
        assert_eq!(slot_after, slot_before);
        assert_eq!(card_after, card_before);
    }
}
