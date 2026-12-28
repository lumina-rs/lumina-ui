//! Resizable split view with a draggable divider.
//!
//! Provides `split_view(left, right)` that creates two panes separated by
//! a draggable divider. Supports horizontal and vertical splits, minimum
//! pane sizes, and double-click to collapse.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::split_view;
//! use lumina::Signal;
//!
//! let ratio = Signal::new(0.5);
//!
//! let view = split_view(left_panel, right_panel)
//!     .ratio(&ratio)
//!     .min_size(100.0)
//!     .build();
//! ```

use lumina::{
    AlignItems, Color, CursorStyle, EventResult, InteractionState, JustifyContent, Position,
    Radius, Signal, Space, Style, StyleOverride, View,
};

use lumina::Role;

use std::collections::HashMap;

use crate::theme::{Theme, ThemeContext};

/// Default minimum pointer reaction width (in logical pixels) along the split
/// axis, keeping thin (e.g. `1.0` px) visual dividers comfortable to grab
/// without widening their layout or painted bar.
const DEFAULT_MIN_DIVIDER_HIT_WIDTH: f32 = 8.0;

/// Visual divider thickness threshold below which a resizable divider omits the
/// 2 px grip pill and displays a centered 3 px hover/drag highlight bar over
/// the hairline without shifting layout.
const THIN_DIVIDER_BLOOM_WIDTH: f32 = 3.0;

#[derive(Clone, Copy)]
pub(crate) struct DividerDragState {
    /// Split-axis local coordinate (`local_x` or `local_y`) captured on
    /// `pointer_down`, preserving the pointer's grab offset inside the
    /// hit-slop overhang so dragging moves 1:1 with zero initial jump.
    grab_offset: f32,
    /// Becomes `true` on the first move with the primary button held; stays
    /// `false` on a stationary double-click so collapse still springs.
    dragging: bool,
}

pub(crate) type DividerDragMap = HashMap<String, DividerDragState>;

fn begin_press(divider: &str, grab_offset: f32) {
    crate::window_scope::with_ambient(|ambient| {
        ambient.divider_drags.borrow_mut().insert(
            divider.to_owned(),
            DividerDragState {
                grab_offset,
                dragging: false,
            },
        );
    });
}

fn update_drag(divider: &str, primary_down: bool, fallback_offset: f32) -> Option<f32> {
    crate::window_scope::with_ambient(|ambient| {
        let mut drags = ambient.divider_drags.borrow_mut();
        if !primary_down {
            drags.remove(divider);
            return None;
        }
        let state = drags.entry(divider.to_owned()).or_insert(DividerDragState {
            grab_offset: fallback_offset,
            dragging: true,
        });
        state.dragging = true;
        Some(state.grab_offset)
    })
}

fn end_drag(divider: &str) {
    crate::window_scope::with_ambient(|ambient| {
        ambient.divider_drags.borrow_mut().remove(divider);
    });
}

fn any_dragged() -> bool {
    crate::window_scope::with_ambient(|ambient| {
        ambient.divider_drags.borrow().values().any(|s| s.dragging)
    })
}

// =============================================================================
// Split Direction
// =============================================================================

/// The direction of a split view's divider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SplitDirection {
    /// Horizontal split: left | right panes, divider is vertical bar.
    #[default]
    Horizontal,
    /// Vertical split: top / bottom panes, divider is horizontal bar.
    Vertical,
}

// =============================================================================
// Theme Colors Snapshot
// =============================================================================

/// Snapshot of theme data extracted for split view rendering.
#[derive(Debug, Clone)]
struct SplitViewThemeColors {
    divider_color: Color,
    divider_hover_color: Color,
    divider_drag_color: Color,
    handle_color: Color,
    divider_width: f32,
    divider_hit_width: f32,
    divider_inset: f32,
    show_handle: bool,
    handle_length: f32,
    background: Color,
}

impl SplitViewThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.split_view().debug_validate();
        let colors = theme.colors();
        let sv = theme.split_view();

        Self {
            divider_color: sv.divider_color.unwrap_or(colors.divider),
            divider_hover_color: sv
                .divider_hover_color
                .unwrap_or(colors.primary.with_alpha(0.3)),
            divider_drag_color: sv.divider_drag_color.unwrap_or(colors.primary),
            handle_color: sv.handle_color.unwrap_or(colors.text_secondary),
            divider_width: sv.divider_width,
            divider_hit_width: if sv.divider_hit_width.is_finite() {
                sv.divider_hit_width.max(0.0)
            } else {
                DEFAULT_MIN_DIVIDER_HIT_WIDTH
            },
            divider_inset: if sv.divider_inset.is_finite() {
                sv.divider_inset.max(0.0)
            } else {
                0.0
            },
            show_handle: sv.show_handle,
            handle_length: sv.handle_length,
            background: colors.background,
        }
    }
}

// =============================================================================
// Ratio Clamping
// =============================================================================

/// Clamps a candidate ratio to satisfy per-pane min/max constraints.
///
/// All size values are in logical pixels. `parent_size` is the total size of
/// the split view container along the split axis. A constraint value of 0.0
/// means "no constraint".
fn clamp_ratio(
    ratio: f32,
    parent_size: f32,
    min_first: f32,
    min_second: f32,
    max_first: f32,
    max_second: f32,
) -> f32 {
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    if min_first > 0.0 {
        lo = lo.max(min_first / parent_size);
    }
    if max_first > 0.0 {
        hi = hi.min(max_first / parent_size);
    }
    if min_second > 0.0 {
        hi = hi.min(1.0 - min_second / parent_size);
    }
    if max_second > 0.0 {
        lo = lo.max(1.0 - max_second / parent_size);
    }
    hi = hi.max(lo);
    ratio.clamp(lo, hi)
}

/// Clamps a candidate first-pane pixel size to satisfy per-pane min/max
/// constraints, the fixed-size counterpart to [`clamp_ratio`].
///
/// All values are logical pixels. `parent_size` is the total size of the split
/// view along the split axis; a constraint of 0.0 means "no constraint". The
/// first pane can never grow past what leaves `min_second` for the second pane,
/// nor shrink below what `max_second` implies.
fn clamp_size(
    size: f32,
    parent_size: f32,
    min_first: f32,
    min_second: f32,
    max_first: f32,
    max_second: f32,
) -> f32 {
    let mut lo = min_first.max(0.0);
    let mut hi = parent_size.max(0.0);
    if max_first > 0.0 {
        hi = hi.min(max_first);
    }
    if min_second > 0.0 {
        hi = hi.min(parent_size - min_second);
    }
    if max_second > 0.0 {
        lo = lo.max(parent_size - max_second);
    }
    hi = hi.max(lo);
    size.clamp(lo, hi)
}

// =============================================================================
// Split View Builder
// =============================================================================

/// Builder-time sizing specification before uncontrolled signals are resolved.
enum SplitSizingSpec {
    RatioControlled(Signal<f32>),
    RatioUncontrolled(f32),
    FirstSizeControlled(Signal<f32>),
    FirstSizeUncontrolled(f32),
    SecondSizeControlled(Signal<f32>),
    SecondSizeUncontrolled(f32),
}

impl SplitSizingSpec {
    fn resolve(self, explicit_key: Option<&str>) -> SplitSizing {
        match self {
            Self::RatioControlled(s) => SplitSizing::Ratio(s),
            Self::RatioUncontrolled(init) => {
                let key = crate::widgets::uncontrolled_slot_key("split-ratio", explicit_key);
                SplitSizing::Ratio(crate::widgets::cached_uncontrolled_f32(&key, init))
            }
            Self::FirstSizeControlled(s) => SplitSizing::FirstSize(s),
            Self::FirstSizeUncontrolled(init) => {
                let key = crate::widgets::uncontrolled_slot_key("split-first", explicit_key);
                SplitSizing::FirstSize(crate::widgets::cached_uncontrolled_f32(&key, init))
            }
            Self::SecondSizeControlled(s) => SplitSizing::SecondSize(s),
            Self::SecondSizeUncontrolled(init) => {
                let key = crate::widgets::uncontrolled_slot_key("split-second", explicit_key);
                SplitSizing::SecondSize(crate::widgets::cached_uncontrolled_f32(&key, init))
            }
        }
    }
}

/// How the split view allocates space between its two panes along the split axis.
enum SplitSizing {
    /// Proportional allocation (`0.0..=1.0` to the first pane).
    Ratio(Signal<f32>),
    /// First pane pinned to a fixed pixel size; second pane flex-fills.
    FirstSize(Signal<f32>),
    /// Second pane pinned to a fixed pixel size; first pane flex-fills.
    SecondSize(Signal<f32>),
}

/// A resizable split view builder that creates a `View` when finalized.
///
/// Use `split_view(first, second)` to create a builder, then configure
/// and call `.build()` to produce the `View`.
pub struct SplitView {
    first: View,
    second: View,
    direction: SplitDirection,
    sizing: SplitSizingSpec,
    key: Option<String>,
    min_first: f32,
    min_second: f32,
    max_first: f32,
    max_second: f32,
    collapsible: bool,
    resizable: bool,
    divider_width: Option<f32>,
    divider_hit_width: Option<f32>,
    divider_inset: Option<f32>,
    background: Option<Color>,
    first_collapsed: Option<bool>,
    second_collapsed: Option<bool>,
    colors: Option<SplitViewThemeColors>,
}

impl SplitView {
    fn new(first: View, second: View) -> Self {
        Self {
            first,
            second,
            direction: SplitDirection::Horizontal,
            sizing: SplitSizingSpec::RatioUncontrolled(0.5),
            key: None,
            min_first: 0.0,
            min_second: 0.0,
            max_first: 0.0,
            max_second: 0.0,
            collapsible: false,
            resizable: true,
            divider_width: None,
            divider_hit_width: None,
            divider_inset: None,
            background: None,
            first_collapsed: None,
            second_collapsed: None,
            colors: None,
        }
    }

    /// Sets an explicit persistence key for uncontrolled split state
    /// (`initial_ratio`, `initial_first_size`, `initial_second_size`, or the
    /// default `0.5` ratio) so conditional sibling split views keep independent
    /// dragged positions across rebuilds.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the split direction.
    ///
    /// `Horizontal` (default) creates left | right panes.
    /// `Vertical` creates top / bottom panes.
    pub fn direction(mut self, direction: SplitDirection) -> Self {
        self.direction = direction;
        self
    }

    /// Sets the direction to vertical (top / bottom).
    pub fn vertical(mut self) -> Self {
        self.direction = SplitDirection::Vertical;
        self
    }

    /// Binds the split ratio to a signal for external control and persistence.
    ///
    /// The ratio is a value between 0.0 and 1.0 representing the proportion
    /// of the total size allocated to the first pane.
    pub fn ratio(mut self, ratio: &Signal<f32>) -> Self {
        self.sizing = SplitSizingSpec::RatioControlled(ratio.clone());
        self
    }

    /// Sets the initial ratio as a fixed value (0.0 to 1.0).
    ///
    /// The dragged ratio persists automatically across reactive rebuilds.
    pub fn initial_ratio(mut self, ratio: f32) -> Self {
        self.sizing = SplitSizingSpec::RatioUncontrolled(ratio.clamp(0.0, 1.0));
        self
    }

    /// Pins the first pane to a fixed pixel size along the split axis, bound to
    /// `size` for external control and persistence.
    ///
    /// This switches the split from proportional to fixed-pane sizing: the first
    /// pane holds `size` pixels as the container resizes (the second pane absorbs
    /// the change), and dragging the divider adjusts `size` directly in pixels,
    /// clamped to the `min_*`/`max_*` constraints. It is the model a docked
    /// sidebar wants — a nav pane keeps its width on a wider window rather than
    /// scaling up like [`ratio`](Self::ratio) would. Setting this overrides any
    /// ratio or [`second_size`](Self::second_size) binding.
    pub fn first_size(mut self, size: &Signal<f32>) -> Self {
        self.sizing = SplitSizingSpec::FirstSizeControlled(size.clone());
        self
    }

    /// Sets the first pane's fixed pixel size as an initial value the widget
    /// owns — the uncontrolled counterpart to [`first_size`](Self::first_size),
    /// for callers that don't need to persist or drive it.
    ///
    /// The dragged width persists automatically across reactive rebuilds.
    pub fn initial_first_size(mut self, size: f32) -> Self {
        self.sizing = SplitSizingSpec::FirstSizeUncontrolled(size.max(0.0));
        self
    }

    /// Pins the second pane to a fixed pixel size along the split axis, bound to
    /// `size` for external control and persistence.
    ///
    /// The trailing counterpart to [`first_size`](Self::first_size): the second
    /// pane holds `size` pixels as the container resizes (the first pane absorbs
    /// the change), and dragging the divider adjusts `size` directly in pixels.
    /// Ideal for right-docked inspectors and bottom drawers. Setting this
    /// overrides any ratio or [`first_size`](Self::first_size) binding.
    pub fn second_size(mut self, size: &Signal<f32>) -> Self {
        self.sizing = SplitSizingSpec::SecondSizeControlled(size.clone());
        self
    }

    /// Sets the second pane's fixed pixel size as an initial value the widget
    /// owns — the uncontrolled counterpart to [`second_size`](Self::second_size).
    ///
    /// The dragged width persists automatically across reactive rebuilds.
    pub fn initial_second_size(mut self, size: f32) -> Self {
        self.sizing = SplitSizingSpec::SecondSizeUncontrolled(size.max(0.0));
        self
    }

    /// Programmatically collapses or expands the first pane on a spring while
    /// keeping the split view mounted.
    ///
    /// When `collapsed` is `true`, the first pane and divider spring smoothly
    /// to `0px` (marked inert and hidden from accessibility) while the second
    /// pane expands to fill the full container. In [`first_size`](Self::first_size)
    /// mode, the pane's content holds its open size and slides cleanly off the
    /// leading edge rather than squishing while animating.
    pub fn first_collapsed(mut self, collapsed: bool) -> Self {
        self.first_collapsed = Some(collapsed);
        self
    }

    /// Programmatically collapses or expands the second pane on a spring while
    /// keeping the split view mounted.
    ///
    /// When `collapsed` is `true`, the second pane and divider spring smoothly
    /// to `0px` (marked inert and hidden from accessibility) while the first
    /// pane expands to fill the full container. In [`second_size`](Self::second_size)
    /// mode, the pane's content holds its open size and slides cleanly off the
    /// trailing edge rather than squishing while animating.
    pub fn second_collapsed(mut self, collapsed: bool) -> Self {
        self.second_collapsed = Some(collapsed);
        self
    }

    /// Sets the minimum size (in logical pixels) for both panes equally.
    ///
    /// When dragging the divider, neither pane will shrink below this size.
    /// Set to 0.0 to allow full collapse (default).
    ///
    /// For per-pane control, use `.min_first()` and `.min_second()` instead.
    pub fn min_size(mut self, min_size: f32) -> Self {
        self.min_first = min_size;
        self.min_second = min_size;
        self
    }

    /// Sets the minimum size (in logical pixels) for the first pane.
    pub fn min_first(mut self, min: f32) -> Self {
        self.min_first = min;
        self
    }

    /// Sets the minimum size (in logical pixels) for the second pane.
    pub fn min_second(mut self, min: f32) -> Self {
        self.min_second = min;
        self
    }

    /// Sets the maximum size (in logical pixels) for the first pane.
    /// Set to 0.0 for no maximum (default).
    pub fn max_first(mut self, max: f32) -> Self {
        self.max_first = max;
        self
    }

    /// Sets the maximum size (in logical pixels) for the second pane.
    /// Set to 0.0 for no maximum (default).
    pub fn max_second(mut self, max: f32) -> Self {
        self.max_second = max;
        self
    }

    /// Whether double-clicking the divider collapses/restores a pane.
    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }

    /// Whether the divider can be dragged to resize panes (default `true`).
    ///
    /// Pass `false` for static or preview layouts where the split proportions
    /// and divider visuals should match an interactive split without capturing
    /// pointer events, hover state, or resize cursors.
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    /// Overrides the divider's visual and layout thickness along the split axis
    /// (in logical pixels), replacing `theme.split_view().divider_width`.
    ///
    /// Pass `1.0` for a crisp single-pixel hairline divider (or `0.0` for an
    /// invisible seam). The pointer reaction zone stays ergonomic automatically
    /// via [`Style::hit_slop`](lumina::Style::hit_slop) (at least `8.0` px by
    /// default, or whatever [`divider_hit_width`](Self::divider_hit_width)
    /// specifies). Negative or non-finite values clamp to `0.0`.
    pub fn divider_width(mut self, width: f32) -> Self {
        self.divider_width = Some(if width.is_finite() {
            width.max(0.0)
        } else {
            0.0
        });
        self
    }

    /// Sets the pointer reaction zone width along the split axis (in logical
    /// pixels), decoupled from the divider's visual thickness.
    ///
    /// Overrides `theme.split_view().divider_hit_width` (which defaults to
    /// `8.0`). Expands symmetrically onto both adjacent panes via
    /// [`Style::hit_slop`](lumina::Style::hit_slop) without changing layout or
    /// pane spacing. Values smaller than the visual width clamp up to the
    /// visual width; non-finite values clamp to the visual width.
    pub fn divider_hit_width(mut self, width: f32) -> Self {
        self.divider_hit_width = Some(if width.is_finite() {
            width.max(0.0)
        } else {
            0.0
        });
        self
    }

    /// Insets both ends of the divider bar along its cross-axis (in logical
    /// pixels).
    ///
    /// Overrides `theme.split_view().divider_inset` (which defaults to `0.0`).
    /// In a horizontal split (`left | right`), this shortens the top and bottom
    /// of the vertical divider bar so it stops cleanly short of rounded pane
    /// corners; in a vertical split (`top / bottom`), it insets the left and
    /// right ends of the horizontal divider bar. When greater than `0.0`, the
    /// inset bar uses pill-rounded end caps (`Radius::Full`).
    ///
    /// Negative or non-finite values clamp to `0.0` (a full-span bar).
    pub fn divider_inset(mut self, inset: f32) -> Self {
        self.divider_inset = Some(if inset.is_finite() {
            inset.max(0.0)
        } else {
            0.0
        });
        self
    }

    /// Overrides the split view container's background color.
    ///
    /// Defaults to `theme.colors().background`. Pass [`Color::TRANSPARENT`]
    /// when panes have rounded corners or sit over a custom or glass backdrop
    /// so the container does not paint behind the corners or inset divider gaps.
    pub fn background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Sets the theme for this split view.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(SplitViewThemeColors::from_theme(theme));
        self
    }

    /// Builds the split view `View`.
    pub fn build(mut self) -> View {
        let colors = self
            .colors
            .take()
            .unwrap_or_else(|| SplitViewThemeColors::from_theme(&*ThemeContext::current_theme()));

        let sizing = self.sizing.resolve(self.key.as_deref());

        let a11y_ratio = match &sizing {
            SplitSizing::Ratio(r) => r.get(),
            SplitSizing::FirstSize(_) | SplitSizing::SecondSize(_) => 0.5,
        };

        tracing::trace!(
            direction = ?self.direction,
            ratio = a11y_ratio,
            min_first = self.min_first,
            min_second = self.min_second,
            max_first = self.max_first,
            max_second = self.max_second,
            first_collapsed = ?self.first_collapsed,
            second_collapsed = ?self.second_collapsed,
            "split_view: building"
        );

        let tc = &colors;
        let is_horizontal = self.direction == SplitDirection::Horizontal;
        let first_is_collapsed = self.first_collapsed == Some(true);
        let second_is_collapsed = self.second_collapsed == Some(true);
        let any_collapsed = first_is_collapsed || second_is_collapsed;
        let has_programmatic_collapse =
            self.first_collapsed.is_some() || self.second_collapsed.is_some();

        let cursor = if is_horizontal {
            CursorStyle::ColResize
        } else {
            CursorStyle::RowResize
        };

        let visual_width = self.divider_width.unwrap_or(tc.divider_width);
        let hit_width = self
            .divider_hit_width
            .unwrap_or(tc.divider_hit_width)
            .max(visual_width);
        let use_hover_bloom =
            self.resizable && !any_collapsed && visual_width < THIN_DIVIDER_BLOOM_WIDTH;

        // Build the handle indicator (centered dots/line in divider).
        // Omit the 2px grip pill on thin (< 3px) dividers so it never protrudes
        // past a 1–2px hairline.
        let handle = if tc.show_handle && visual_width >= THIN_DIVIDER_BLOOM_WIDTH {
            let handle_style = if is_horizontal {
                Style::new()
                    .size(2.0, tc.handle_length)
                    .corner_radius(Radius::Px(1.0))
                    .background(tc.handle_color)
                    .pointer_events(false)
            } else {
                Style::new()
                    .size(tc.handle_length, 2.0)
                    .corner_radius(Radius::Px(1.0))
                    .background(tc.handle_color)
                    .pointer_events(false)
            };

            let h = View::new().style(handle_style).a11y_hidden(true);
            Some(h)
        } else {
            None
        };

        // Build divider. When either pane is programmatically collapsed, the
        // divider springs to 0px and becomes inert so it disappears cleanly
        // alongside the pane instead of snapping or lingering at the edge.
        let divider_extent = if any_collapsed { 0.0 } else { visual_width };
        let divider_inset = self.divider_inset.unwrap_or(tc.divider_inset);
        let mut divider_style = if is_horizontal {
            let mut style = Style::new()
                .width(divider_extent)
                .flex_shrink(0.0)
                .background(tc.divider_color)
                .align(AlignItems::Center)
                .justify(JustifyContent::Center);
            if divider_inset > 0.0 {
                // Stretch minus cross-axis margin keeps the bar inset without
                // overflowing 100%, and min_height(0) prevents the grip child
                // from forcing the bar taller than short containers.
                style = style
                    .align_self(AlignItems::Stretch)
                    .min_height(0.0)
                    .margin_vh(divider_inset, 0.0)
                    .corner_radius(Radius::Full);
                if !use_hover_bloom {
                    style = style.overflow(lumina::Overflow::Hidden);
                }
            } else {
                style = style.height_percent(100.0);
            }
            style
        } else {
            let mut style = Style::new()
                .height(divider_extent)
                .flex_shrink(0.0)
                .background(tc.divider_color)
                .align(AlignItems::Center)
                .justify(JustifyContent::Center);
            if divider_inset > 0.0 {
                style = style
                    .align_self(AlignItems::Stretch)
                    .min_width(0.0)
                    .margin_vh(0.0, divider_inset)
                    .corner_radius(Radius::Full);
                if !use_hover_bloom {
                    style = style.overflow(lumina::Overflow::Hidden);
                }
            } else {
                style = style.width_percent(100.0);
            }
            style
        };
        if self.resizable {
            divider_style = divider_style.cursor(cursor);
            if !any_collapsed {
                let slop = ((hit_width - visual_width).max(0.0)) * 0.5;
                if slop > 0.0 {
                    divider_style = if is_horizontal {
                        divider_style.hit_slop_vh(0.0, slop)
                    } else {
                        divider_style.hit_slop_vh(slop, 0.0)
                    };
                }
                // Raise above sibling panes (z_index = 0) so hit slop and any
                // thin-divider hover bloom beat `second_pane` in tree order.
                if slop > 0.0 || use_hover_bloom {
                    divider_style = divider_style.z_index(1.0);
                }
            }
        } else {
            divider_style = divider_style.set_inert(true);
        }
        if has_programmatic_collapse {
            if !use_hover_bloom {
                divider_style = divider_style.overflow(lumina::Overflow::Hidden);
            }
            divider_style = divider_style.set_inert(any_collapsed || !self.resizable);
        }

        // Stable signal-derived keys for the divider AND both panes so nested
        // split views never steal each other's size springs via positional
        // auto-keys when an outer split mounts or unmounts.
        let (divider_key, first_pane_key, second_pane_key) = match &sizing {
            SplitSizing::FirstSize(s) => (
                format!("__split_divider_px_{:?}", s.id()),
                format!("__split_first_px_{:?}", s.id()),
                format!("__split_second_px_{:?}", s.id()),
            ),
            SplitSizing::SecondSize(s) => (
                format!("__split_divider_px2_{:?}", s.id()),
                format!("__split_first_px2_{:?}", s.id()),
                format!("__split_second_px2_{:?}", s.id()),
            ),
            SplitSizing::Ratio(r) => (
                format!("__split_divider_{:?}", r.id()),
                format!("__split_first_{:?}", r.id()),
                format!("__split_second_{:?}", r.id()),
            ),
        };

        let min_first = self.min_first;
        let min_second = self.min_second;
        let max_first = self.max_first;
        let max_second = self.max_second;

        // Suppress size springs across all split views while any divider is
        // actively dragged so nested splits track the pointer without lag.
        let dragged = any_dragged();

        // Critically damped spring using the ambient theme duration: zero
        // overshoot means 0px collapse never bounces off the floor clamp and
        // enter/exit trajectories are exact mirror images.
        let spring_duration = ThemeContext::current_theme()
            .motion_profile()
            .transition()
            .duration();
        let pane_transition = lumina::Transition::spring(spring_duration, 0.0);
        let resizable = self.resizable;
        let with_axis_transition = |v: View, animate: bool| -> View {
            if !animate || !resizable {
                v
            } else if is_horizontal {
                v.width_transition(pane_transition)
            } else {
                v.height_transition(pane_transition)
            }
        };

        let mut divider = View::new().key(divider_key.clone()).style(divider_style);
        if self.resizable {
            let drag_sizing = match &sizing {
                SplitSizing::Ratio(r) => SplitSizing::Ratio(r.clone()),
                SplitSizing::FirstSize(s) => SplitSizing::FirstSize(s.clone()),
                SplitSizing::SecondSize(s) => SplitSizing::SecondSize(s.clone()),
            };
            if use_hover_bloom {
                // Delegate hover/drag color to the 3px centered bloom child so
                // translucent hover tints do not double-blend over the 1px base.
                divider = divider
                    .interaction_group()
                    .hover_style(StyleOverride::new().background(Color::TRANSPARENT))
                    .pressed_style(StyleOverride::new().background(Color::TRANSPARENT))
                    .transition(lumina::Transition::SNAPPY);
            } else {
                divider = divider
                    .hover_style(StyleOverride::new().background(tc.divider_hover_color))
                    .pressed_style(StyleOverride::new().background(tc.divider_drag_color))
                    .transition(lumina::Transition::SNAPPY);
            }
            divider = divider
                // pointer_down: capture and record grab offset without moving panes
                .on_pointer_down({
                    let horizontal = is_horizontal;
                    let divider = divider_key.clone();
                    move |e: &lumina::PointerEvent| {
                        let offset = if horizontal { e.local_x } else { e.local_y };
                        begin_press(&divider, offset);
                        EventResult::ConsumeAndCapture
                    }
                })
                // pointer_move: apply the pixel delta to the bound size or ratio.
                // Only a move with the button held is a drag, so a double-click
                // that never moves still collapses on a spring.
                .on_pointer_move({
                    let horizontal = is_horizontal;
                    let rtl_sign = crate::current_direction().trailing_sign();
                    let divider = divider_key.clone();
                    move |e: &lumina::PointerEvent| {
                        // A release outside the window never reaches pointer_up.
                        let primary_down = e.buttons_down & 1 != 0;
                        let (local_pos, fallback_center, parent_size) = if horizontal {
                            (e.local_x, e.view_width * 0.5, e.parent_width)
                        } else {
                            (e.local_y, e.view_height * 0.5, e.parent_height)
                        };
                        if let Some(grab_offset) =
                            update_drag(&divider, primary_down, fallback_center)
                            && parent_size > 0.0
                        {
                            let offset_from_grab = if horizontal {
                                (local_pos - grab_offset) * rtl_sign
                            } else {
                                local_pos - grab_offset
                            };
                            match &drag_sizing {
                                SplitSizing::FirstSize(size) => {
                                    size.update(|s| {
                                        *s = clamp_size(
                                            *s + offset_from_grab,
                                            parent_size,
                                            min_first,
                                            min_second,
                                            max_first,
                                            max_second,
                                        );
                                    });
                                }
                                SplitSizing::SecondSize(size) => {
                                    size.update(|s| {
                                        *s = clamp_size(
                                            *s - offset_from_grab,
                                            parent_size,
                                            min_second,
                                            min_first,
                                            max_second,
                                            max_first,
                                        );
                                    });
                                }
                                SplitSizing::Ratio(ratio) => {
                                    let delta_ratio = offset_from_grab / parent_size;
                                    ratio.update(|r| {
                                        let new = (*r + delta_ratio).clamp(0.0, 1.0);
                                        *r = clamp_ratio(
                                            new,
                                            parent_size,
                                            min_first,
                                            min_second,
                                            max_first,
                                            max_second,
                                        );
                                    });
                                }
                            }
                        }
                        EventResult::Propagate
                    }
                })
                .on_pointer_up({
                    let divider = divider_key.clone();
                    move |_: &lumina::PointerEvent| {
                        end_drag(&divider);
                        EventResult::Release
                    }
                });
        }

        if use_hover_bloom {
            let bloom_offset = -(THIN_DIVIDER_BLOOM_WIDTH - visual_width) * 0.5;
            let mut bloom_style = if is_horizontal {
                Style::new()
                    .position(Position::Absolute)
                    .top(0.0)
                    .bottom(0.0)
                    .left(bloom_offset)
                    .width(THIN_DIVIDER_BLOOM_WIDTH)
            } else {
                Style::new()
                    .position(Position::Absolute)
                    .left(0.0)
                    .right(0.0)
                    .top(bloom_offset)
                    .height(THIN_DIVIDER_BLOOM_WIDTH)
            }
            .background(Color::TRANSPARENT)
            .pointer_events(false);
            if divider_inset > 0.0 {
                bloom_style = bloom_style.corner_radius(Radius::Full);
            }
            let bloom = View::new()
                .key(format!("{divider_key}_highlight"))
                .style(bloom_style)
                .hover_style(StyleOverride::new().background(tc.divider_hover_color))
                .pressed_style(StyleOverride::new().background(tc.divider_drag_color))
                .follow_group(InteractionState::Hover)
                .follow_group(InteractionState::Pressed)
                .transition(lumina::Transition::SNAPPY)
                .a11y_hidden(true);
            divider = divider.child(bloom);
        } else if let Some(h) = handle {
            divider = divider.child(h);
        }

        // Double-click divider to collapse/restore.
        if self.resizable && self.collapsible {
            match &sizing {
                SplitSizing::FirstSize(s) => {
                    let size = s.clone();
                    let restore = if max_first > 0.0 {
                        max_first
                    } else if min_first > 0.0 {
                        min_first
                    } else {
                        240.0
                    };
                    divider = divider.on_double_click(move |_| {
                        if size.get() > 1.0 {
                            size.set(0.0);
                        } else {
                            size.set(restore);
                        }
                        EventResult::Consume
                    });
                }
                SplitSizing::SecondSize(s) => {
                    let size = s.clone();
                    let restore = if max_second > 0.0 {
                        max_second
                    } else if min_second > 0.0 {
                        min_second
                    } else {
                        240.0
                    };
                    divider = divider.on_double_click(move |_| {
                        if size.get() > 1.0 {
                            size.set(0.0);
                        } else {
                            size.set(restore);
                        }
                        EventResult::Consume
                    });
                }
                SplitSizing::Ratio(r) => {
                    let collapse_sig = r.clone();
                    divider = divider.on_double_click(move |_| {
                        let current = collapse_sig.get();
                        if !(0.05..=0.95).contains(&current) {
                            collapse_sig.set(0.5);
                        } else {
                            collapse_sig.set(1.0);
                        }
                        EventResult::Consume
                    });
                }
            }
        }

        if self.resizable {
            divider = divider
                .role(Role::Slider)
                .label("Split view divider")
                .a11y_number(a11y_ratio as f64, 0.0..=1.0);
            if any_collapsed {
                divider = divider.a11y_hidden(true);
            }
        } else {
            divider = divider.a11y_hidden(true);
        }
        divider = with_axis_transition(divider, !dragged && has_programmatic_collapse);

        // Panes.
        let mut first_style = Style::new()
            .min_width(0.0)
            .min_height(0.0)
            .overflow(lumina::Overflow::Hidden);

        let mut second_style = Style::new()
            .min_width(0.0)
            .min_height(0.0)
            .overflow(lumina::Overflow::Hidden);

        let apply_bounds = |mut style: Style, min: f32, max: f32| -> Style {
            if is_horizontal {
                if min > 0.0 {
                    style = style.min_width(min);
                }
                if max > 0.0 {
                    style = style.max_width(max);
                }
            } else {
                if min > 0.0 {
                    style = style.min_height(min);
                }
                if max > 0.0 {
                    style = style.max_height(max);
                }
            }
            style
        };

        let clamp_fixed = |raw: f32, min: f32, max: f32| -> f32 {
            let mut v = raw.max(0.0);
            if min > 0.0 {
                v = v.max(min);
            }
            if max > 0.0 {
                v = v.min(max);
            }
            v
        };

        let (first_content, second_content, animate_first, animate_second) = match &sizing {
            SplitSizing::FirstSize(sig) => {
                let size = sig.get();
                if first_is_collapsed {
                    first_style = first_style.flex_grow(0.0).flex_shrink(0.0).set_inert(true);
                    first_style = if is_horizontal {
                        first_style.width(0.0)
                    } else {
                        first_style.height(0.0)
                    };
                } else {
                    first_style = first_style.flex_grow(0.0).flex_shrink(0.0);
                    first_style = if is_horizontal {
                        first_style.width(size)
                    } else {
                        first_style.height(size)
                    };
                    first_style = apply_bounds(first_style, min_first, max_first);
                }

                if second_is_collapsed {
                    second_style = second_style.flex_grow(0.0).flex_shrink(0.0).set_inert(true);
                    second_style = if is_horizontal {
                        second_style.width(0.0)
                    } else {
                        second_style.height(0.0)
                    };
                } else {
                    second_style = second_style.flex_grow(1.0).flex_shrink(1.0);
                    if !first_is_collapsed {
                        second_style = apply_bounds(second_style, min_second, max_second);
                    }
                }

                let first_child = if self.first_collapsed.is_some() {
                    let open_px = clamp_fixed(size, min_first, max_first);
                    first_style = if is_horizontal {
                        first_style.row().justify(JustifyContent::End)
                    } else {
                        first_style.column().justify(JustifyContent::End)
                    };
                    let inner_style = if is_horizontal {
                        Style::new()
                            .width(open_px)
                            .height_percent(100.0)
                            .flex_shrink(0.0)
                    } else {
                        Style::new()
                            .width_percent(100.0)
                            .height(open_px)
                            .flex_shrink(0.0)
                    };
                    View::new().style(inner_style).child(self.first)
                } else {
                    self.first
                };

                // In fixed-first mode, animating first_pane lets the flexing
                // second_pane reflow in lockstep on every frame with zero gap.
                (
                    first_child,
                    self.second,
                    !dragged && !second_is_collapsed,
                    !dragged && second_is_collapsed,
                )
            }
            SplitSizing::SecondSize(sig) => {
                let size = sig.get();
                if first_is_collapsed {
                    first_style = first_style.flex_grow(0.0).flex_shrink(0.0).set_inert(true);
                    first_style = if is_horizontal {
                        first_style.width(0.0)
                    } else {
                        first_style.height(0.0)
                    };
                } else {
                    first_style = first_style.flex_grow(1.0).flex_shrink(1.0);
                    if !second_is_collapsed {
                        first_style = apply_bounds(first_style, min_first, max_first);
                    }
                }

                if second_is_collapsed {
                    second_style = second_style.flex_grow(0.0).flex_shrink(0.0).set_inert(true);
                    second_style = if is_horizontal {
                        second_style.width(0.0)
                    } else {
                        second_style.height(0.0)
                    };
                } else {
                    second_style = second_style.flex_grow(0.0).flex_shrink(0.0);
                    second_style = if is_horizontal {
                        second_style.width(size)
                    } else {
                        second_style.height(size)
                    };
                    second_style = apply_bounds(second_style, min_second, max_second);
                }

                let second_child = if self.second_collapsed.is_some() {
                    let open_px = clamp_fixed(size, min_second, max_second);
                    second_style = if is_horizontal {
                        second_style.row().justify(JustifyContent::Start)
                    } else {
                        second_style.column().justify(JustifyContent::Start)
                    };
                    let inner_style = if is_horizontal {
                        Style::new()
                            .width(open_px)
                            .height_percent(100.0)
                            .flex_shrink(0.0)
                    } else {
                        Style::new()
                            .width_percent(100.0)
                            .height(open_px)
                            .flex_shrink(0.0)
                    };
                    View::new().style(inner_style).child(self.second)
                } else {
                    self.second
                };

                // In fixed-second mode, animating second_pane lets the flexing
                // first_pane reflow in lockstep on every frame with zero gap.
                (
                    self.first,
                    second_child,
                    !dragged && first_is_collapsed,
                    !dragged && !first_is_collapsed,
                )
            }
            SplitSizing::Ratio(sig) => {
                let ratio = sig.get();
                if first_is_collapsed {
                    first_style = first_style.flex_grow(0.0).flex_shrink(0.0).set_inert(true);
                    first_style = if is_horizontal {
                        first_style.width(0.0)
                    } else {
                        first_style.height(0.0)
                    };
                    if second_is_collapsed {
                        second_style = second_style.flex_grow(0.0).flex_shrink(0.0).set_inert(true);
                        second_style = if is_horizontal {
                            second_style.width(0.0)
                        } else {
                            second_style.height(0.0)
                        };
                    } else {
                        second_style = second_style.flex_grow(1.0).flex_shrink(1.0);
                    }
                    (self.first, self.second, !dragged, false)
                } else if second_is_collapsed {
                    first_style = first_style.flex_grow(1.0).flex_shrink(1.0);
                    second_style = second_style.flex_grow(0.0).flex_shrink(0.0).set_inert(true);
                    second_style = if is_horizontal {
                        second_style.width(0.0)
                    } else {
                        second_style.height(0.0)
                    };
                    (self.first, self.second, false, !dragged)
                } else {
                    // Ratio mode — use percentage bases from the ratio so taffy
                    // has an explicit flex basis. Without this, taffy does not
                    // redistribute freed space when a pane is capped by
                    // max_width (it just leaves dead space). Both panes get
                    // flex_grow=1 so that when one hits a max constraint, the
                    // other absorbs the freed space.
                    first_style = first_style.flex_grow(1.0).flex_shrink(1.0);
                    second_style = second_style.flex_grow(1.0).flex_shrink(1.0);
                    if is_horizontal {
                        first_style = first_style.width_percent(ratio * 100.0);
                        second_style = second_style.width_percent((1.0 - ratio) * 100.0);
                    } else {
                        first_style = first_style.height_percent(ratio * 100.0);
                        second_style = second_style.height_percent((1.0 - ratio) * 100.0);
                    }
                    first_style = apply_bounds(first_style, min_first, max_first);
                    second_style = apply_bounds(second_style, min_second, max_second);
                    (self.first, self.second, !dragged, !dragged)
                }
            }
        };

        let mut first_pane = View::new()
            .key(first_pane_key)
            .style(first_style)
            .child(first_content);
        if first_is_collapsed {
            first_pane = first_pane.a11y_hidden(true);
        }
        first_pane = with_axis_transition(first_pane, animate_first);

        let mut second_pane = View::new()
            .key(second_pane_key)
            .style(second_style)
            .child(second_content);
        if second_is_collapsed {
            second_pane = second_pane.a11y_hidden(true);
        }
        second_pane = with_axis_transition(second_pane, animate_second);

        // Container — no handlers, no cursor. Just layout.
        let container_bg = self.background.unwrap_or(tc.background);
        let container_style = if is_horizontal {
            Style::new()
                .row()
                .gap(Space::Px(0.0))
                .width_percent(100.0)
                .height_percent(100.0)
                .background(container_bg)
        } else {
            Style::new()
                .column()
                .gap(Space::Px(0.0))
                .width_percent(100.0)
                .height_percent(100.0)
                .background(container_bg)
        };

        View::new()
            .style(container_style)
            .children(vec![first_pane, divider, second_pane])
            .role(Role::Group)
            .label("Split view")
    }
}

impl From<SplitView> for View {
    fn from(split_view: SplitView) -> Self {
        split_view.build()
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a resizable split view with two panes and a draggable divider.
///
/// By default creates a horizontal split (left | right). Use `.vertical()`
/// or `.direction(SplitDirection::Vertical)` for a top / bottom split.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::split_view;
/// use lumina::Signal;
///
/// let ratio = Signal::new(0.3);
///
/// let view = split_view(sidebar, content)
///     .ratio(&ratio)
///     .min_size(200.0)
///     .collapsible(true)
///     .build();
/// ```
pub fn split_view(first: View, second: View) -> SplitView {
    SplitView::new(first, second)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{FrostedTheme, ObsidianTheme};

    #[test]
    fn split_view_creates_view() {
        let left = View::new().text("Left");
        let right = View::new().text("Right");
        let view = split_view(left, right).build();
        let _ = view.id();
    }

    #[test]
    fn split_view_horizontal() {
        let left = View::new().text("Left");
        let right = View::new().text("Right");
        let view = split_view(left, right)
            .direction(SplitDirection::Horizontal)
            .build();
        let _ = view.id();
    }

    #[test]
    fn split_view_vertical() {
        let top = View::new().text("Top");
        let bottom = View::new().text("Bottom");
        let view = split_view(top, bottom).vertical().build();
        let _ = view.id();
    }

    #[test]
    fn split_view_with_ratio() {
        let ratio = Signal::new(0.3);
        let left = View::new().text("Sidebar");
        let right = View::new().text("Content");
        let view = split_view(left, right).ratio(&ratio).build();
        let _ = view.id();
    }

    #[test]
    fn split_view_initial_ratio() {
        let left = View::new().text("Left");
        let right = View::new().text("Right");
        let view = split_view(left, right).initial_ratio(0.7).build();
        let _ = view.id();
    }

    #[test]
    fn split_view_initial_ratio_clamps() {
        let left = View::new().text("Left");
        let right = View::new().text("Right");
        let _ = split_view(left, right).initial_ratio(-0.5).build();

        let left = View::new().text("Left");
        let right = View::new().text("Right");
        let _ = split_view(left, right).initial_ratio(1.5).build();
    }

    #[test]
    fn split_view_min_size() {
        let left = View::new().text("Left");
        let right = View::new().text("Right");
        let view = split_view(left, right).min_size(100.0).build();
        let _ = view.id();
    }

    #[test]
    fn split_view_collapsible() {
        let left = View::new().text("Left");
        let right = View::new().text("Right");
        let view = split_view(left, right).collapsible(true).build();
        let _ = view.id();
    }

    #[test]
    fn split_view_dark_theme() {
        let dark = ObsidianTheme::new();
        let left = View::new().text("Left");
        let right = View::new().text("Right");
        let view = split_view(left, right).theme(&dark).build();
        let _ = view.id();
    }

    #[test]
    fn split_view_with_dark_theme_scope() {
        let left = View::new().text("Left");
        let right = View::new().text("Right");
        let view = crate::theme::with_dark_theme(|| split_view(left, right).build());
        let _ = view.id();
    }

    #[test]
    fn split_view_converts_to_view() {
        let left = View::new().text("Left");
        let right = View::new().text("Right");
        let _view: View = split_view(left, right).into();
    }

    #[test]
    fn split_view_theme_colors_differ() {
        let frosted = FrostedTheme::new();
        let obsidian = ObsidianTheme::new();
        let light = SplitViewThemeColors::from_theme(&frosted);
        let dark = SplitViewThemeColors::from_theme(&obsidian);

        // Light background should be lighter than dark background
        let light_lum = 0.2126 * light.background.linear_r()
            + 0.7152 * light.background.linear_g()
            + 0.0722 * light.background.linear_b();
        let dark_lum = 0.2126 * dark.background.linear_r()
            + 0.7152 * dark.background.linear_g()
            + 0.0722 * dark.background.linear_b();
        assert!(
            light_lum > dark_lum,
            "Light theme background should be brighter than dark theme background"
        );
    }

    #[test]
    fn split_view_nested() {
        let a = View::new().text("A");
        let b = View::new().text("B");
        let c = View::new().text("C");

        // Nest: split_view(split_view(A, B), C)
        let inner = split_view(a, b).vertical().build();
        let outer = split_view(inner, c).build();
        let _ = outer.id();
    }

    #[test]
    fn split_view_all_options() {
        let ratio = Signal::new(0.4);
        let left = View::new().text("Left");
        let right = View::new().text("Right");
        let view = crate::theme::with_dark_theme(|| {
            split_view(left, right)
                .direction(SplitDirection::Horizontal)
                .ratio(&ratio)
                .min_size(50.0)
                .collapsible(true)
                .build()
        });
        let _ = view.id();
    }

    // ── Per-pane constraint builder smoke tests ─────────────────────────

    #[test]
    fn split_view_min_first() {
        let left = View::new().text("Left");
        let right = View::new().text("Right");
        let view = split_view(left, right).min_first(100.0).build();
        let _ = view.id();
    }

    #[test]
    fn split_view_min_second() {
        let left = View::new().text("Left");
        let right = View::new().text("Right");
        let view = split_view(left, right).min_second(100.0).build();
        let _ = view.id();
    }

    #[test]
    fn split_view_max_first() {
        let left = View::new().text("Left");
        let right = View::new().text("Right");
        let view = split_view(left, right).max_first(300.0).build();
        let _ = view.id();
    }

    #[test]
    fn split_view_max_second() {
        let left = View::new().text("Left");
        let right = View::new().text("Right");
        let view = split_view(left, right).max_second(300.0).build();
        let _ = view.id();
    }

    #[test]
    fn split_view_asymmetric_constraints() {
        let left = View::new().text("Left");
        let right = View::new().text("Right");
        let view = split_view(left, right)
            .min_first(80.0)
            .min_second(200.0)
            .max_second(400.0)
            .build();
        let _ = view.id();
    }

    #[test]
    fn split_view_min_size_sets_both() {
        let left = View::new().text("Left");
        let right = View::new().text("Right");
        // min_size sets both min_first and min_second; further per-pane
        // calls should override individually.
        let view = split_view(left, right)
            .min_size(100.0)
            .min_second(200.0)
            .build();
        let _ = view.id();
    }

    // ── clamp_ratio unit tests ──────────────────────────────────────────

    #[test]
    fn clamp_ratio_no_constraints() {
        // No constraints → ratio passes through unchanged
        assert_eq!(clamp_ratio(0.5, 1000.0, 0.0, 0.0, 0.0, 0.0), 0.5);
        assert_eq!(clamp_ratio(0.0, 1000.0, 0.0, 0.0, 0.0, 0.0), 0.0);
        assert_eq!(clamp_ratio(1.0, 1000.0, 0.0, 0.0, 0.0, 0.0), 1.0);
    }

    #[test]
    fn clamp_ratio_min_first() {
        // min_first = 200px out of 1000px → ratio ≥ 0.2
        assert_eq!(clamp_ratio(0.1, 1000.0, 200.0, 0.0, 0.0, 0.0), 0.2);
        assert_eq!(clamp_ratio(0.5, 1000.0, 200.0, 0.0, 0.0, 0.0), 0.5);
    }

    #[test]
    fn clamp_ratio_min_second() {
        // min_second = 300px out of 1000px → ratio ≤ 0.7
        assert_eq!(clamp_ratio(0.9, 1000.0, 0.0, 300.0, 0.0, 0.0), 0.7);
        assert_eq!(clamp_ratio(0.5, 1000.0, 0.0, 300.0, 0.0, 0.0), 0.5);
    }

    #[test]
    fn clamp_ratio_max_first() {
        // max_first = 400px out of 1000px → ratio ≤ 0.4
        assert_eq!(clamp_ratio(0.6, 1000.0, 0.0, 0.0, 400.0, 0.0), 0.4);
        assert_eq!(clamp_ratio(0.3, 1000.0, 0.0, 0.0, 400.0, 0.0), 0.3);
    }

    #[test]
    fn clamp_ratio_max_second() {
        // max_second = 350px out of 1000px → ratio ≥ 0.65
        assert_eq!(clamp_ratio(0.5, 1000.0, 0.0, 0.0, 0.0, 350.0), 0.65);
        assert_eq!(clamp_ratio(0.8, 1000.0, 0.0, 0.0, 0.0, 350.0), 0.8);
    }

    #[test]
    fn clamp_ratio_combined_min_and_max() {
        // min_first=100, min_second=200, max_second=400 on 1000px
        // → lo = max(100/1000, 1-400/1000) = max(0.1, 0.6) = 0.6
        //   hi = min(1.0, 1-200/1000) = min(1.0, 0.8) = 0.8
        assert_eq!(clamp_ratio(0.3, 1000.0, 100.0, 200.0, 0.0, 400.0), 0.6);
        assert_eq!(clamp_ratio(0.7, 1000.0, 100.0, 200.0, 0.0, 400.0), 0.7);
        assert_eq!(clamp_ratio(0.9, 1000.0, 100.0, 200.0, 0.0, 400.0), 0.8);
    }

    #[test]
    fn clamp_ratio_symmetric_min_matches_legacy() {
        // Same min for both panes — equivalent to the old min_size behavior
        // min=200 on 1000px → ratio ∈ [0.2, 0.8]
        assert_eq!(clamp_ratio(0.1, 1000.0, 200.0, 200.0, 0.0, 0.0), 0.2);
        assert_eq!(clamp_ratio(0.5, 1000.0, 200.0, 200.0, 0.0, 0.0), 0.5);
        assert_eq!(clamp_ratio(0.9, 1000.0, 200.0, 200.0, 0.0, 0.0), 0.8);
    }

    #[test]
    fn clamp_ratio_conflicting_constraints_uses_lo() {
        // If constraints conflict (lo > hi), hi is raised to lo
        // min_first=800, min_second=800 on 1000px → lo=0.8, hi would be 0.2
        // hi = max(0.2, 0.8) = 0.8, so ratio is pinned to 0.8
        assert_eq!(clamp_ratio(0.5, 1000.0, 800.0, 800.0, 0.0, 0.0), 0.8);
    }

    // ── first_size (fixed pixel mode) tests ─────────────────────────────

    #[test]
    fn split_view_first_size_controlled() {
        let width = Signal::new(240.0);
        let view = split_view(View::new().text("Nav"), View::new().text("Body"))
            .first_size(&width)
            .min_first(180.0)
            .max_first(360.0)
            .build();
        let _ = view.id();
    }

    #[test]
    fn split_view_initial_first_size_clamps_negative() {
        // A negative initial size is floored to zero, not left negative.
        let view = split_view(View::new(), View::new())
            .initial_first_size(-50.0)
            .build();
        let _ = view.id();
    }

    #[test]
    fn split_view_first_size_collapsible() {
        let width = Signal::new(240.0);
        let view = split_view(View::new(), View::new())
            .first_size(&width)
            .collapsible(true)
            .build();
        let _ = view.id();
    }

    #[test]
    fn clamp_size_no_constraints() {
        // Only the parent bounds apply: size is held within [0, parent].
        assert_eq!(clamp_size(240.0, 1000.0, 0.0, 0.0, 0.0, 0.0), 240.0);
        assert_eq!(clamp_size(-10.0, 1000.0, 0.0, 0.0, 0.0, 0.0), 0.0);
        assert_eq!(clamp_size(1200.0, 1000.0, 0.0, 0.0, 0.0, 0.0), 1000.0);
    }

    #[test]
    fn clamp_size_min_max_first() {
        // First pane floored at min_first, capped at max_first.
        assert_eq!(clamp_size(100.0, 1000.0, 180.0, 0.0, 360.0, 0.0), 180.0);
        assert_eq!(clamp_size(500.0, 1000.0, 180.0, 0.0, 360.0, 0.0), 360.0);
        assert_eq!(clamp_size(240.0, 1000.0, 180.0, 0.0, 360.0, 0.0), 240.0);
    }

    #[test]
    fn clamp_size_min_second_caps_first() {
        // min_second=300 on 1000px leaves the first pane at most 700px.
        assert_eq!(clamp_size(900.0, 1000.0, 0.0, 300.0, 0.0, 0.0), 700.0);
        assert_eq!(clamp_size(500.0, 1000.0, 0.0, 300.0, 0.0, 0.0), 500.0);
    }

    #[test]
    fn clamp_size_max_second_floors_first() {
        // max_second=400 on 1000px forces the first pane to at least 600px.
        assert_eq!(clamp_size(500.0, 1000.0, 0.0, 0.0, 0.0, 400.0), 600.0);
        assert_eq!(clamp_size(800.0, 1000.0, 0.0, 0.0, 0.0, 400.0), 800.0);
    }

    #[test]
    fn clamp_size_conflicting_constraints_uses_lo() {
        // min_first=800 while min_second=800 on 1000px: lo=800, hi would be 200;
        // hi is raised to lo, pinning the size to 800.
        assert_eq!(clamp_size(500.0, 1000.0, 800.0, 800.0, 0.0, 0.0), 800.0);
    }

    #[test]
    fn clamp_ratio_small_parent() {
        // 500px parent, min_first=80, max_second=360
        // lo = max(80/500, 1-360/500) = max(0.16, 0.28) = 0.28
        // hi = 1.0 (no upper constraints from max_first or min_second)
        let r = clamp_ratio(0.1, 500.0, 80.0, 0.0, 0.0, 360.0);
        assert!((r - 0.28).abs() < 1e-6, "expected 0.28, got {r}");
    }

    struct NoText;

    impl lumina::TextMeasurer for NoText {
        fn measure_text(
            &mut self,
            _text: &str,
            _font_size: f32,
            _line_height: f32,
            _max_width: Option<f32>,
            _font_weight: Option<u16>,
            _font_family: Option<&str>,
        ) -> (f32, f32) {
            (0.0, 0.0)
        }
    }

    /// Builds a 400px split bound to `ratio`, the first pane keyed `first`.
    fn split(ratio: &Signal<f32>) -> View {
        View::new()
            .style(Style::new().width(400.0).height(100.0))
            .child(
                split_view(
                    View::new()
                        .key("first")
                        .style(Style::new().width_percent(100.0)),
                    View::new(),
                )
                .ratio(ratio)
                .collapsible(true)
                .build(),
            )
    }

    fn first_width(ctx: &mut lumina::InteractionContext, tree: &mut lumina::ViewTree) -> f32 {
        ctx.layout_frame(tree, 400.0, 100.0, 1.0 / 120.0, &mut NoText)
            .expect("layout");
        let first = tree.find_view_by_key("first").expect("first");
        tree.get_bounds(first).expect("bounds").width
    }

    #[test]
    fn a_collapse_moves_on_a_spring_and_a_drag_tracks_the_pointer() {
        let ratio = Signal::new(0.5);
        let divider = format!("__split_divider_{:?}", ratio.id());
        let mut ctx = lumina::InteractionContext::new();
        let mut tree = lumina::ViewTree::new(split(&ratio)).expect("tree");
        let open = first_width(&mut ctx, &mut tree);

        // A drag rebuilds on every move; the pane is where the ratio says.
        update_drag(&divider, true, 0.0);
        ratio.set(0.25);
        tree.set_root(split(&ratio)).expect("rebuild");
        let dragged = first_width(&mut ctx, &mut tree);
        assert!(!tree.has_animating_sizes());
        assert!(dragged < open);
        end_drag(&divider);

        // Collapsing is a change of state: the pane narrows over frames.
        ratio.set(0.0);
        tree.set_root(split(&ratio)).expect("rebuild");
        let first = first_width(&mut ctx, &mut tree);
        assert!(
            first < dragged && first > dragged / 2.0,
            "the collapse starts from {dragged}, got {first}"
        );
        while tree.has_animating_sizes() {
            first_width(&mut ctx, &mut tree);
        }
        assert_eq!(first_width(&mut ctx, &mut tree), 0.0);
    }

    #[test]
    fn first_and_second_collapsed_are_reciprocal_and_preserve_sidebar_content_width() {
        let left_w = Signal::new(230.0);
        let right_w = Signal::new(340.0);
        let dt = 1.0 / 60.0;

        let build = |show_left: bool, show_right: bool| -> View {
            let left = View::new()
                .key("left-content")
                .style(Style::new().width_percent(100.0).height_percent(100.0));
            let center = View::new()
                .key("center-stage")
                .style(Style::new().width_percent(100.0).height_percent(100.0));
            let right = View::new()
                .key("right-content")
                .style(Style::new().width_percent(100.0).height_percent(100.0));
            let inner = split_view(center, right)
                .second_size(&right_w)
                .second_collapsed(!show_right)
                .min_first(320.0)
                .min_second(280.0)
                .max_second(420.0)
                .build();
            View::new()
                .style(Style::new().width(1280.0).height(600.0))
                .child(
                    split_view(left, inner)
                        .first_size(&left_w)
                        .first_collapsed(!show_left)
                        .min_first(190.0)
                        .max_first(290.0)
                        .min_second(420.0)
                        .build(),
                )
        };

        let bounds_of = |tree: &lumina::ViewTree, key: &str| {
            tree.get_bounds(tree.find_view_by_key(key).expect(key))
                .expect("bounds")
        };

        let mut ctx = lumina::InteractionContext::new();
        let mut tree = lumina::ViewTree::new(build(true, true)).expect("tree");
        ctx.layout_frame(&mut tree, 1280.0, 600.0, dt, &mut NoText)
            .expect("initial");

        let open_center = bounds_of(&tree, "center-stage");
        let open_right = bounds_of(&tree, "right-content");
        assert!((open_right.width - 340.0).abs() <= 1.0);
        assert!((bounds_of(&tree, "left-content").width - 230.0).abs() <= 1.0);

        // Collapse left sidebar: center expands leftward, right stays steady,
        // left content slides off the left edge without squishing.
        tree.set_root(build(false, true)).expect("collapse left");
        let mut exit_center_w = Vec::new();
        let mut exit_center_x = Vec::new();
        loop {
            ctx.layout_frame(&mut tree, 1280.0, 600.0, dt, &mut NoText)
                .expect("exit step");
            let c = bounds_of(&tree, "center-stage");
            let l = bounds_of(&tree, "left-content");
            let r = bounds_of(&tree, "right-content");
            assert!(
                (l.width - 230.0).abs() <= 1.0,
                "left content must keep 230px width while sliding, got {}",
                l.width
            );
            assert!(
                (r.width - 340.0).abs() <= 1.0 && (r.x - open_right.x).abs() <= 1.0,
                "right inspector must stay stationary while left collapses: {r:?} vs {open_right:?}"
            );
            exit_center_w.push(c.width);
            exit_center_x.push(c.x);
            if !tree.has_animating_sizes() {
                break;
            }
            assert!(exit_center_w.len() < 300);
        }
        let closed_center = bounds_of(&tree, "center-stage");
        assert_eq!(closed_center.x, 0.0);
        assert!(closed_center.width > open_center.width + 225.0);
        assert!(
            exit_center_w.windows(2).all(|w| w[1] >= w[0]),
            "center width must widen monotonically on left collapse: {exit_center_w:?}"
        );
        assert!(
            exit_center_x.windows(2).all(|x| x[1] <= x[0]),
            "center x must slide left monotonically: {exit_center_x:?}"
        );

        // Expand left sidebar: exact mirror image of collapse.
        tree.set_root(build(true, true)).expect("expand left");
        let mut enter_center_w = Vec::new();
        let mut enter_center_x = Vec::new();
        loop {
            ctx.layout_frame(&mut tree, 1280.0, 600.0, dt, &mut NoText)
                .expect("enter step");
            let c = bounds_of(&tree, "center-stage");
            let l = bounds_of(&tree, "left-content");
            let r = bounds_of(&tree, "right-content");
            assert!((l.width - 230.0).abs() <= 1.0);
            assert!((r.width - 340.0).abs() <= 1.0 && (r.x - open_right.x).abs() <= 1.0);
            enter_center_w.push(c.width);
            enter_center_x.push(c.x);
            if !tree.has_animating_sizes() {
                break;
            }
            assert!(enter_center_w.len() < 300);
        }
        assert_eq!(
            exit_center_w.len(),
            enter_center_w.len(),
            "left collapse and expand must take identical frame counts"
        );
        let w_sum = open_center.width + closed_center.width;
        let x_sum = open_center.x + closed_center.x;
        for (i, ((ew, nw), (ex, nx))) in exit_center_w
            .iter()
            .zip(enter_center_w.iter())
            .zip(exit_center_x.iter().zip(enter_center_x.iter()))
            .enumerate()
        {
            assert!(
                ((ew + nw) - w_sum).abs() <= 2.0,
                "frame {i}: left exit/enter widths not reciprocal: exit={ew}, enter={nw}, sum={w_sum}"
            );
            assert!(
                ((ex + nx) - x_sum).abs() <= 2.0,
                "frame {i}: left exit/enter x not reciprocal: exit={ex}, enter={nx}, sum={x_sum}"
            );
        }

        // Collapse & expand right sidebar: reciprocal rightward expansion,
        // left sidebar stays stationary.
        tree.set_root(build(true, false)).expect("collapse right");
        let mut exit_right_w = Vec::new();
        loop {
            ctx.layout_frame(&mut tree, 1280.0, 600.0, dt, &mut NoText)
                .expect("right exit");
            let c = bounds_of(&tree, "center-stage");
            let r = bounds_of(&tree, "right-content");
            assert!((r.width - 340.0).abs() <= 1.0);
            assert!((c.x - open_center.x).abs() <= 1.0);
            exit_right_w.push(c.width);
            if !tree.has_animating_sizes() {
                break;
            }
            assert!(exit_right_w.len() < 300);
        }
        let right_closed_w = *exit_right_w.last().unwrap();
        assert!(right_closed_w > open_center.width + 335.0);
        assert!(exit_right_w.windows(2).all(|w| w[1] >= w[0]));

        tree.set_root(build(true, true)).expect("expand right");
        let mut enter_right_w = Vec::new();
        loop {
            ctx.layout_frame(&mut tree, 1280.0, 600.0, dt, &mut NoText)
                .expect("right enter");
            let c = bounds_of(&tree, "center-stage");
            let r = bounds_of(&tree, "right-content");
            assert!((r.width - 340.0).abs() <= 1.0);
            assert!((c.x - open_center.x).abs() <= 1.0);
            enter_right_w.push(c.width);
            if !tree.has_animating_sizes() {
                break;
            }
            assert!(enter_right_w.len() < 300);
        }
        assert_eq!(exit_right_w.len(), enter_right_w.len());
        let rw_sum = open_center.width + right_closed_w;
        for (i, (ew, nw)) in exit_right_w.iter().zip(enter_right_w.iter()).enumerate() {
            assert!(
                ((ew + nw) - rw_sum).abs() <= 2.0,
                "frame {i}: right exit/enter widths not reciprocal: exit={ew}, enter={nw}, sum={rw_sum}"
            );
        }
    }

    #[test]
    fn conditional_outer_split_does_not_steal_inner_pane_springs() {
        let outer_w = Signal::new(230.0);
        let inner_ratio = Signal::new(0.67);
        let dt = 1.0 / 60.0;

        let build = |show_outer: bool| -> View {
            let inner = split_view(
                View::new()
                    .key("center")
                    .style(Style::new().width_percent(100.0).height_percent(100.0)),
                View::new()
                    .key("right")
                    .style(Style::new().width_percent(100.0).height_percent(100.0)),
            )
            .ratio(&inner_ratio)
            .build();
            let body = if show_outer {
                split_view(
                    View::new()
                        .key("left")
                        .style(Style::new().width_percent(100.0).height_percent(100.0)),
                    inner,
                )
                .first_size(&outer_w)
                .build()
            } else {
                inner
            };
            View::new()
                .style(Style::new().width(1280.0).height(600.0))
                .child(body)
        };

        let mut ctx = lumina::InteractionContext::new();
        let mut tree = lumina::ViewTree::new(build(true)).expect("tree");
        ctx.layout_frame(&mut tree, 1280.0, 600.0, dt, &mut NoText)
            .expect("initial");
        let open_center = tree
            .get_bounds(tree.find_view_by_key("center").expect("center"))
            .expect("bounds")
            .width;

        // Unmounting outer must NOT let inner's first pane inherit outer's
        // 230px size spring via positional auto-key collision.
        tree.set_root(build(false)).expect("unmount outer");
        ctx.layout_frame(&mut tree, 1280.0, 600.0, dt, &mut NoText)
            .expect("frame 1");
        let after_center = tree
            .get_bounds(tree.find_view_by_key("center").expect("center"))
            .expect("bounds")
            .width;
        assert!(
            after_center >= open_center - 1.0,
            "inner center must never shrink to outer's 230px width (was {open_center}, got {after_center})"
        );
    }

    #[test]
    fn non_resizable_split_preserves_ratio_and_makes_divider_inert() {
        use std::cell::Cell;
        use std::rc::Rc;

        let outer_hits = Rc::new(Cell::new(0usize));
        let outer_hits_cb = outer_hits.clone();
        let pane_hits = Rc::new(Cell::new(0usize));
        let pane_hits_cb = pane_hits.clone();

        let sv = split_view(
            View::new()
                .key("p1")
                .style(Style::new().width_percent(100.0).height_percent(100.0))
                .on_pointer_down(move |_| {
                    pane_hits_cb.set(pane_hits_cb.get() + 1);
                    EventResult::Consume
                }),
            View::new()
                .key("p2")
                .style(Style::new().width_percent(100.0).height_percent(100.0)),
        )
        .initial_ratio(0.3)
        .resizable(false)
        .build()
        .with_style(|mut s| {
            s.pointer_events = false;
            s
        });

        let root = View::new()
            .key("outer")
            .style(Style::new().width(1000.0).height(400.0))
            .on_pointer_down(move |_| {
                outer_hits_cb.set(outer_hits_cb.get() + 1);
                EventResult::Consume
            })
            .child(sv);

        let mut tree = lumina::ViewTree::new(root).expect("tree");
        tree.compute_layout(1000.0, 400.0).expect("layout");

        let p1 = tree
            .get_bounds(tree.find_view_by_key("p1").expect("p1"))
            .expect("p1 bounds");
        let p2 = tree
            .get_bounds(tree.find_view_by_key("p2").expect("p2"))
            .expect("p2 bounds");
        let divider_x = p1.x + p1.width + (p2.x - (p1.x + p1.width)) * 0.5;
        assert!(
            (p1.width / (p1.width + p2.width) - 0.3).abs() < 0.02,
            "first pane ratio should match 0.3: p1={p1:?}, p2={p2:?}"
        );
        assert!(
            p2.x > p1.x + p1.width,
            "divider must still occupy space between panes"
        );

        let mut ctx = lumina::InteractionContext::new();
        // Clicking the divider passes through to the outer wrapper (inert divider).
        tree.handle_pointer_event(
            &mut ctx,
            lumina::PointerEvent::new(divider_x, 200.0),
            lumina::PointerEventKind::Down,
        );
        assert_eq!(
            outer_hits.get(),
            1,
            "divider click should reach outer wrapper"
        );
        assert_eq!(pane_hits.get(), 0);

        // Clicking inside pane 1 still hits pane 1.
        tree.handle_pointer_event(
            &mut ctx,
            lumina::PointerEvent::new(p1.x + 20.0, 200.0),
            lumina::PointerEventKind::Down,
        );
        assert_eq!(pane_hits.get(), 1, "pane 1 must remain interactive");
    }

    #[test]
    fn divider_inset_shortens_vertical_bar_in_horizontal_split() {
        let ratio = Signal::new(0.5);
        let divider_key = format!("__split_divider_{:?}", ratio.id());
        let divider_width = ThemeContext::current_theme().split_view().divider_width;

        let sv = split_view(
            View::new()
                .key("p1")
                .style(Style::new().width_percent(100.0).height_percent(100.0)),
            View::new()
                .key("p2")
                .style(Style::new().width_percent(100.0).height_percent(100.0)),
        )
        .ratio(&ratio)
        .divider_inset(16.0)
        .build();

        let root = View::new()
            .style(Style::new().width(400.0).height(300.0))
            .child(sv);
        let mut tree = lumina::ViewTree::new(root).expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");

        let d_id = tree.find_view_by_key(&divider_key).expect("divider");
        let d = tree.get_bounds(d_id).expect("divider bounds");
        let p1 = tree
            .get_bounds(tree.find_view_by_key("p1").expect("p1"))
            .expect("p1 bounds");
        let p2 = tree
            .get_bounds(tree.find_view_by_key("p2").expect("p2"))
            .expect("p2 bounds");

        assert!((d.y - 16.0).abs() < 0.5, "divider top inset: {d:?}");
        assert!(
            (d.height - 268.0).abs() < 0.5,
            "divider height should be 300 - 2*16 = 268: {d:?}"
        );
        assert!(
            (d.width - divider_width).abs() < 0.5,
            "divider width: {d:?}"
        );
        assert_eq!(
            tree.get_style(d_id).expect("style").corner_radius_steps(),
            [Radius::Full; 4]
        );
        assert!((p1.y).abs() < 0.5 && (p1.height - 300.0).abs() < 0.5);
        assert!((p2.y).abs() < 0.5 && (p2.height - 300.0).abs() < 0.5);

        // Negative and non-finite insets clamp to 0 (full span).
        for bad in [-8.0_f32, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let r = Signal::new(0.5);
            let k = format!("__split_divider_{:?}", r.id());
            let view = View::new()
                .style(Style::new().width(400.0).height(300.0))
                .child(
                    split_view(View::new(), View::new())
                        .ratio(&r)
                        .divider_inset(bad)
                        .build(),
                );
            let mut t = lumina::ViewTree::new(view).expect("tree");
            t.compute_layout(400.0, 300.0).expect("layout");
            let db = t
                .get_bounds(t.find_view_by_key(&k).expect("divider"))
                .expect("bounds");
            assert!(
                db.y.abs() < 0.5 && (db.height - 300.0).abs() < 0.5,
                "bad inset {bad:?} must clamp to full height: {db:?}"
            );
        }
    }

    #[test]
    fn divider_inset_shortens_horizontal_bar_in_vertical_split() {
        let ratio = Signal::new(0.5);
        let divider_key = format!("__split_divider_{:?}", ratio.id());
        let divider_width = ThemeContext::current_theme().split_view().divider_width;

        let sv = split_view(
            View::new()
                .key("p1")
                .style(Style::new().width_percent(100.0).height_percent(100.0)),
            View::new()
                .key("p2")
                .style(Style::new().width_percent(100.0).height_percent(100.0)),
        )
        .vertical()
        .ratio(&ratio)
        .divider_inset(20.0)
        .build();

        let root = View::new()
            .style(Style::new().width(400.0).height(300.0))
            .child(sv);
        let mut tree = lumina::ViewTree::new(root).expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");

        let d_id = tree.find_view_by_key(&divider_key).expect("divider");
        let d = tree.get_bounds(d_id).expect("divider bounds");
        let p1 = tree
            .get_bounds(tree.find_view_by_key("p1").expect("p1"))
            .expect("p1 bounds");
        let p2 = tree
            .get_bounds(tree.find_view_by_key("p2").expect("p2"))
            .expect("p2 bounds");

        assert!((d.x - 20.0).abs() < 0.5, "divider left inset: {d:?}");
        assert!(
            (d.width - 360.0).abs() < 0.5,
            "divider width should be 400 - 2*20 = 360: {d:?}"
        );
        assert!(
            (d.height - divider_width).abs() < 0.5,
            "divider height: {d:?}"
        );
        assert_eq!(
            tree.get_style(d_id).expect("style").corner_radius_steps(),
            [Radius::Full; 4]
        );
        assert!((p1.x).abs() < 0.5 && (p1.width - 400.0).abs() < 0.5);
        assert!((p2.x).abs() < 0.5 && (p2.width - 400.0).abs() < 0.5);
    }

    #[test]
    fn divider_inset_clamps_gracefully_in_short_container() {
        let ratio = Signal::new(0.5);
        let divider_key = format!("__split_divider_{:?}", ratio.id());

        let sv = split_view(
            View::new()
                .key("p1")
                .style(Style::new().width_percent(100.0).height_percent(100.0)),
            View::new()
                .key("p2")
                .style(Style::new().width_percent(100.0).height_percent(100.0)),
        )
        .ratio(&ratio)
        .divider_inset(24.0)
        .build();

        let root = View::new()
            .style(Style::new().width(400.0).height(30.0))
            .child(sv);
        let mut tree = lumina::ViewTree::new(root).expect("tree");
        tree.compute_layout(400.0, 30.0).expect("layout");

        let d = tree
            .get_bounds(tree.find_view_by_key(&divider_key).expect("divider"))
            .expect("divider bounds");
        let p1 = tree
            .get_bounds(tree.find_view_by_key("p1").expect("p1"))
            .expect("p1 bounds");
        let p2 = tree
            .get_bounds(tree.find_view_by_key("p2").expect("p2"))
            .expect("p2 bounds");

        assert!(
            d.height <= 0.5,
            "divider must collapse cleanly when 2*inset > height, got {d:?}"
        );
        assert!((p1.height - 30.0).abs() < 0.5 && (p2.height - 30.0).abs() < 0.5);
    }

    #[test]
    fn divider_inset_supports_pointer_drag_and_collapse() {
        let ratio = Signal::new(0.5);
        let divider_key = format!("__split_divider_{:?}", ratio.id());

        let build = |collapsed: bool| {
            View::new()
                .style(Style::new().width(400.0).height(300.0))
                .child(
                    split_view(
                        View::new()
                            .key("p1")
                            .style(Style::new().width_percent(100.0).height_percent(100.0)),
                        View::new()
                            .key("p2")
                            .style(Style::new().width_percent(100.0).height_percent(100.0)),
                    )
                    .ratio(&ratio)
                    .divider_inset(16.0)
                    .first_collapsed(collapsed)
                    .build(),
                )
        };

        let mut tree = lumina::ViewTree::new(build(false)).expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");

        let d = tree
            .get_bounds(tree.find_view_by_key(&divider_key).expect("divider"))
            .expect("divider bounds");
        let cx = d.x + d.width * 0.5;
        let cy = d.y + d.height * 0.5;

        let mut ctx = lumina::InteractionContext::new();
        let mut down = lumina::PointerEvent::new(cx, cy);
        down.buttons_down = 1;
        tree.handle_pointer_event(&mut ctx, down, lumina::PointerEventKind::Down);
        let mut drag = lumina::PointerEvent::new(cx + 40.0, cy);
        drag.buttons_down = 1;
        tree.handle_pointer_event(&mut ctx, drag, lumina::PointerEventKind::Move);
        tree.handle_pointer_event(
            &mut ctx,
            lumina::PointerEvent::new(cx + 40.0, cy),
            lumina::PointerEventKind::Up,
        );

        assert!(
            (ratio.get() - 0.6).abs() < 0.02,
            "dragging inset divider +40px on 400px split should move ratio from 0.5 to ~0.6, got {}",
            ratio.get()
        );

        // Collapsing first pane collapses the inset divider width to 0.
        let mut collapsed_tree = lumina::ViewTree::new(build(true)).expect("tree");
        collapsed_tree.compute_layout(400.0, 300.0).expect("layout");
        let collapsed_d = collapsed_tree
            .get_bounds(collapsed_tree.find_view_by_key(&divider_key).expect("div"))
            .expect("bounds");
        assert!(
            collapsed_d.width.abs() < 0.5,
            "collapsed inset divider width should be 0: {collapsed_d:?}"
        );
    }

    #[test]
    fn background_override_replaces_theme_background() {
        let theme_bg = ThemeContext::current_theme().colors().background;
        let default_view = split_view(View::new(), View::new()).build();
        let default_tree = lumina::ViewTree::new(default_view).expect("tree");
        assert_eq!(
            default_tree
                .get_style(default_tree.root().id())
                .expect("root style")
                .background,
            theme_bg
        );

        let transparent_view = split_view(View::new(), View::new())
            .background(Color::TRANSPARENT)
            .build();
        let transparent_tree = lumina::ViewTree::new(transparent_view).expect("tree");
        assert_eq!(
            transparent_tree
                .get_style(transparent_tree.root().id())
                .expect("root style")
                .background,
            Color::TRANSPARENT
        );

        let custom = Color::hex(0x112233);
        let custom_view = split_view(View::new(), View::new())
            .background(custom)
            .build();
        let custom_tree = lumina::ViewTree::new(custom_view).expect("tree");
        assert_eq!(
            custom_tree
                .get_style(custom_tree.root().id())
                .expect("root style")
                .background,
            custom
        );
    }

    #[test]
    fn single_pixel_divider_keeps_1px_layout_with_8px_reaction_zone_and_zero_grab_jump() {
        let size = Signal::new(200.0);
        let divider_key = format!("__split_divider_px_{:?}", size.id());

        let build = || {
            View::new()
                .style(Style::new().width(600.0).height(300.0))
                .child(
                    split_view(
                        View::new()
                            .key("left")
                            .style(Style::new().width_percent(100.0).height_percent(100.0)),
                        View::new()
                            .key("right")
                            .style(Style::new().width_percent(100.0).height_percent(100.0)),
                    )
                    .first_size(&size)
                    .divider_width(1.0)
                    .build(),
                )
        };

        let mut tree = lumina::ViewTree::new(build()).expect("tree");
        tree.compute_layout(600.0, 300.0).expect("layout");

        let divider_id = tree.find_view_by_key(&divider_key).expect("divider");
        let d = tree.get_bounds(divider_id).expect("divider bounds");
        let left = tree
            .get_bounds(tree.find_view_by_key("left").expect("left"))
            .expect("left bounds");
        let right = tree
            .get_bounds(tree.find_view_by_key("right").expect("right"))
            .expect("right bounds");

        // Layout stays a flush 1px line: left [0..200], divider [200..201], right [201..600].
        assert!(
            (d.width - 1.0).abs() < 0.01,
            "expected 1px divider, got {d:?}"
        );
        assert!((left.width - 200.0).abs() < 0.5);
        assert!((right.x - 201.0).abs() < 0.5);

        // Reaction zone spans 8px centered on [200..201] => [196.5 .. 204.5).
        assert_eq!(tree.node_at(197.0, 150.0), Some(divider_id));
        assert_eq!(tree.node_at(200.5, 150.0), Some(divider_id));
        assert_eq!(tree.node_at(204.0, 150.0), Some(divider_id));
        assert_ne!(tree.node_at(196.0, 150.0), Some(divider_id));
        assert_ne!(tree.node_at(205.0, 150.0), Some(divider_id));

        // Hover inside the left overhang activates ColResize cursor and hover bloom.
        let mut ctx = lumina::InteractionContext::new();
        tree.handle_pointer_event(
            &mut ctx,
            lumina::PointerEvent::new(197.0, 150.0),
            lumina::PointerEventKind::Move,
        );
        assert_eq!(tree.hovered_cursor(&ctx), CursorStyle::ColResize);
        assert!(ctx.is_hovered(&divider_key));

        // Grabbing 3px left of the hairline and dragging +10px right moves the
        // pane by +10px (200 -> 210), never snapping left to the cursor first.
        let mut down = lumina::PointerEvent::new(197.0, 150.0);
        down.buttons_down = 1;
        tree.handle_pointer_event(&mut ctx, down, lumina::PointerEventKind::Down);
        assert!((size.get() - 200.0).abs() < 0.01);

        let mut drag = lumina::PointerEvent::new(207.0, 150.0);
        drag.buttons_down = 1;
        tree.handle_pointer_event(&mut ctx, drag, lumina::PointerEventKind::Move);
        assert!(
            (size.get() - 210.0).abs() < 0.5,
            "dragging from overhang +10px should grow first pane from 200 to ~210, got {}",
            size.get()
        );

        tree.handle_pointer_event(
            &mut ctx,
            lumina::PointerEvent::new(207.0, 150.0),
            lumina::PointerEventKind::Up,
        );
    }

    #[test]
    fn custom_divider_hit_width_and_vertical_orientation_and_non_resizable() {
        let ratio = Signal::new(0.5);
        let divider_key = format!("__split_divider_{:?}", ratio.id());

        // Vertical 1px divider with custom 12px hit width (±5.5px).
        let root = View::new()
            .style(Style::new().width(300.0).height(401.0))
            .child(
                split_view(
                    View::new()
                        .key("top")
                        .style(Style::new().width_percent(100.0).height_percent(100.0)),
                    View::new()
                        .key("bottom")
                        .style(Style::new().width_percent(100.0).height_percent(100.0)),
                )
                .vertical()
                .ratio(&ratio)
                .divider_width(1.0)
                .divider_hit_width(12.0)
                .build(),
            );
        let mut tree = lumina::ViewTree::new(root).expect("tree");
        tree.compute_layout(300.0, 401.0).expect("layout");

        let divider_id = tree.find_view_by_key(&divider_key).expect("divider");
        let d = tree.get_bounds(divider_id).expect("divider bounds");
        assert!((d.height - 1.0).abs() < 0.01);
        assert_eq!(tree.node_at(150.0, d.y - 5.0), Some(divider_id));
        assert_eq!(tree.node_at(150.0, d.y + 6.0), Some(divider_id));
        assert_ne!(tree.node_at(150.0, d.y - 6.0), Some(divider_id));

        // Non-resizable 1px divider has no hit slop and never captures hits.
        let static_ratio = Signal::new(0.5);
        let static_key = format!("__split_divider_{:?}", static_ratio.id());
        let static_root = View::new()
            .style(Style::new().width(401.0).height(200.0))
            .child(
                split_view(
                    View::new()
                        .key("a")
                        .style(Style::new().width_percent(100.0).height_percent(100.0)),
                    View::new()
                        .key("b")
                        .style(Style::new().width_percent(100.0).height_percent(100.0)),
                )
                .ratio(&static_ratio)
                .divider_width(1.0)
                .resizable(false)
                .build(),
            );
        let mut static_tree = lumina::ViewTree::new(static_root).expect("static tree");
        static_tree.compute_layout(401.0, 200.0).expect("layout");
        let static_id = static_tree.find_view_by_key(&static_key).expect("div");
        let sd = static_tree.get_bounds(static_id).expect("bounds");
        assert_ne!(static_tree.node_at(sd.x + 0.5, 100.0), Some(static_id));
        assert_ne!(static_tree.node_at(sd.x - 2.0, 100.0), Some(static_id));
    }

    #[test]
    fn split_view_theme_divider_inset_and_hit_width_apply_and_can_be_overridden() {
        use crate::theme::{DefaultTheme, SplitViewTheme};

        let custom_theme = DefaultTheme::build(|t| {
            t.split_view = SplitViewTheme::build(|sv| {
                sv.divider_width = 1.0;
                sv.divider_hit_width = 15.0; // ±7.0px hit slop on 1px bar
                sv.divider_inset = 16.0;
            });
        });

        let ratio = Signal::new(0.5);
        let divider_key = format!("__split_divider_{:?}", ratio.id());
        let root = View::new()
            .style(Style::new().width(401.0).height(200.0))
            .child(
                split_view(
                    View::new()
                        .key("left")
                        .style(Style::new().width_percent(100.0).height_percent(100.0)),
                    View::new()
                        .key("right")
                        .style(Style::new().width_percent(100.0).height_percent(100.0)),
                )
                .ratio(&ratio)
                .theme(&custom_theme)
                .build(),
            );
        let mut tree = lumina::ViewTree::new(root).expect("tree");
        tree.compute_layout(401.0, 200.0).expect("layout");

        let divider_id = tree.find_view_by_key(&divider_key).expect("divider");
        let d = tree.get_bounds(divider_id).expect("divider bounds");
        assert!(
            (d.width - 1.0).abs() < 0.01,
            "visual width from theme: {d:?}"
        );
        assert!(
            (d.y - 16.0).abs() < 0.5 && (d.height - 168.0).abs() < 0.5,
            "divider_inset from theme must shorten vertical bar by 16px on each end, got {d:?}"
        );
        // Hit slop from theme's 15px hit width extends ±7px from the 1px bar.
        assert_eq!(tree.node_at(d.x - 6.5, 100.0), Some(divider_id));
        assert_eq!(tree.node_at(d.x + 7.5, 100.0), Some(divider_id));
        assert_ne!(tree.node_at(d.x - 8.0, 100.0), Some(divider_id));

        // Explicit builder overrides (including `.divider_inset(0.0)`) replace theme values.
        let override_ratio = Signal::new(0.5);
        let override_key = format!("__split_divider_{:?}", override_ratio.id());
        let override_root = View::new()
            .style(Style::new().width(401.0).height(200.0))
            .child(
                split_view(
                    View::new()
                        .key("left")
                        .style(Style::new().width_percent(100.0).height_percent(100.0)),
                    View::new()
                        .key("right")
                        .style(Style::new().width_percent(100.0).height_percent(100.0)),
                )
                .ratio(&override_ratio)
                .theme(&custom_theme)
                .divider_inset(0.0)
                .divider_hit_width(5.0)
                .build(),
            );
        let mut override_tree = lumina::ViewTree::new(override_root).expect("override tree");
        override_tree.compute_layout(401.0, 200.0).expect("layout");

        let ov_id = override_tree
            .find_view_by_key(&override_key)
            .expect("override divider");
        let ov = override_tree.get_bounds(ov_id).expect("override bounds");
        assert!(
            ov.y.abs() < 0.5 && (ov.height - 200.0).abs() < 0.5,
            "explicit .divider_inset(0.0) must override non-zero theme inset, got {ov:?}"
        );
        // Hit width overridden to 5px (±2px slop on 1px bar): 6.5px away must miss.
        assert_eq!(override_tree.node_at(ov.x - 1.5, 100.0), Some(ov_id));
        assert_ne!(override_tree.node_at(ov.x - 4.0, 100.0), Some(ov_id));
    }
}
