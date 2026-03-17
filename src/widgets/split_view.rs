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
    AlignItems, Color, CursorStyle, EventResult, JustifyContent, Signal, Style, StyleOverride,
    View,
};

#[cfg(feature = "a11y")]
use lumina::Role;

use crate::theme::{Theme, ThemeContext};

// =============================================================================
// Split Direction
// =============================================================================

/// The direction of a split view's divider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitDirection {
    /// Horizontal split: left | right panes, divider is vertical bar.
    Horizontal,
    /// Vertical split: top / bottom panes, divider is horizontal bar.
    Vertical,
}

impl Default for SplitDirection {
    fn default() -> Self {
        Self::Horizontal
    }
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
            show_handle: sv.show_handle,
            handle_length: sv.handle_length,
            background: colors.background,
        }
    }
}

// =============================================================================
// Split View Builder
// =============================================================================

/// A resizable split view builder that creates a `View` when finalized.
///
/// Use `split_view(first, second)` to create a builder, then configure
/// and call `.build()` to produce the `View`.
pub struct SplitView {
    first: View,
    second: View,
    direction: SplitDirection,
    ratio: Signal<f32>,
    min_size: f32,
    collapsible: bool,
    colors: Option<SplitViewThemeColors>,
}

impl SplitView {
    fn new(first: View, second: View) -> Self {
        Self {
            first,
            second,
            direction: SplitDirection::Horizontal,
            ratio: Signal::new(0.5),
            min_size: 0.0,
            collapsible: false,
            colors: None,
        }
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
        self.ratio = ratio.clone();
        self
    }

    /// Sets the initial ratio as a fixed value (0.0 to 1.0).
    pub fn initial_ratio(mut self, ratio: f32) -> Self {
        self.ratio = Signal::new(ratio.clamp(0.0, 1.0));
        self
    }

    /// Sets the minimum size (in logical pixels) for each pane.
    ///
    /// When dragging the divider, panes will not shrink below this size.
    /// Set to 0.0 to allow full collapse (default).
    pub fn min_size(mut self, min_size: f32) -> Self {
        self.min_size = min_size;
        self
    }

    /// Whether double-clicking the divider collapses/restores a pane.
    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }

    /// Sets the theme for this split view.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(SplitViewThemeColors::from_theme(theme));
        self
    }

    /// Uses the dark (Obsidian) theme.
    pub fn dark(mut self) -> Self {
        self.colors = Some(SplitViewThemeColors::from_theme(&*ThemeContext::current_dark()));
        self
    }

    /// Builds the split view `View`.
    pub fn build(mut self) -> View {
        let colors = self.colors.take().unwrap_or_else(||
            SplitViewThemeColors::from_theme(&*ThemeContext::current_theme())
        );

        tracing::trace!(
            direction = ?self.direction,
            ratio = self.ratio.get(),
            min_size = self.min_size,
            "split_view: building"
        );

        let tc = &colors;
        let is_horizontal = self.direction == SplitDirection::Horizontal;

        let cursor = if is_horizontal {
            CursorStyle::ColResize
        } else {
            CursorStyle::RowResize
        };

        // Build the handle indicator (centered dots/line in divider)
        let handle = if tc.show_handle {
            let handle_style = if is_horizontal {
                Style::new()
                    .size(2.0, tc.handle_length)
                    .corner_radius(1.0)
                    .background(tc.handle_color)
                    .pointer_events(false)
            } else {
                Style::new()
                    .size(tc.handle_length, 2.0)
                    .corner_radius(1.0)
                    .background(tc.handle_color)
                    .pointer_events(false)
            };

            #[cfg(feature = "a11y")]
            let h = View::new().style(handle_style).a11y_hidden(true);
            #[cfg(not(feature = "a11y"))]
            let h = View::new().style(handle_style);
            Some(h)
        } else {
            None
        };

        // Build divider
        let divider_style = if is_horizontal {
            Style::new()
                .width(tc.divider_width)
                .height_percent(100.0)
                .flex_shrink(0.0)
                .background(tc.divider_color)
                .cursor(cursor)
                .align(AlignItems::Center)
                .justify(JustifyContent::Center)
        } else {
            Style::new()
                .width_percent(100.0)
                .height(tc.divider_width)
                .flex_shrink(0.0)
                .background(tc.divider_color)
                .cursor(cursor)
                .align(AlignItems::Center)
                .justify(JustifyContent::Center)
        };

        // Divider is interactive — owns drag handlers, hover/pressed styles,
        // and resize cursor. Uses parent_width/parent_height from PointerEvent
        // (added to Lumina) for pixel-perfect ratio computation via deltas.
        let divider_key = format!("__split_divider_{:?}", self.ratio.id());

        let ratio_sig = self.ratio.clone();
        let min_size = self.min_size;

        let mut divider = View::new()
            .key(divider_key)
            .style(divider_style)
            .hover_style(StyleOverride::new().background(tc.divider_hover_color))
            .pressed_style(StyleOverride::new().background(tc.divider_drag_color))
            .transition(lumina::Transition::SNAPPY)
            // pointer_down: just capture — don't change ratio on click
            .on_pointer_down(|_: &lumina::PointerEvent| EventResult::ConsumeAndCapture)
            // pointer_move: convert pixel delta to ratio delta using parent size
            .on_pointer_move({
                let ratio = ratio_sig.clone();
                let horizontal = is_horizontal;
                move |e: &lumina::PointerEvent| {
                    if e.buttons_down & 1 != 0 {
                        // local_x/local_y is relative to divider. During drag,
                        // the divider center should track the pointer. The offset
                        // from center = local - view_size/2. Convert to ratio
                        // delta using parent_width/parent_height.
                        let (offset_from_center, parent_size) = if horizontal {
                            (e.local_x - e.view_width / 2.0, e.parent_width)
                        } else {
                            (e.local_y - e.view_height / 2.0, e.parent_height)
                        };
                        if parent_size > 0.0 {
                            let delta_ratio = offset_from_center / parent_size;
                            ratio.update(|r| {
                                let new = (*r + delta_ratio).clamp(0.0, 1.0);
                                if min_size > 0.0 {
                                    let min_r = min_size / parent_size;
                                    let max_r = (1.0 - min_r).max(min_r);
                                    *r = new.clamp(min_r, max_r);
                                } else {
                                    *r = new;
                                }
                            });
                        }
                    }
                    EventResult::Propagate
                }
            })
            // pointer_up: release capture
            .on_pointer_up(|_: &lumina::PointerEvent| EventResult::Release);

        if let Some(h) = handle {
            divider = divider.child(h);
        }

        // Double-click divider to collapse/restore
        if self.collapsible {
            let collapse_sig = self.ratio.clone();
            divider = divider.on_double_click(move |_| {
                let current = collapse_sig.get();
                if current < 0.05 || current > 0.95 {
                    collapse_sig.set(0.5);
                } else {
                    collapse_sig.set(1.0);
                }
                EventResult::Consume
            });
        }

        #[cfg(feature = "a11y")]
        {
            divider = divider.role(Role::Slider).label("Split view divider");
        }

        // Panes — normal pointer_events so content is interactive
        let ratio = self.ratio.get();

        let first_pane = View::new()
            .style(
                Style::new()
                    .flex_grow(ratio)
                    .flex_shrink(1.0)
                    .min_width(0.0)
                    .min_height(0.0)
                    .overflow(lumina::Overflow::Hidden),
            )
            .child(self.first);

        let second_pane = View::new()
            .style(
                Style::new()
                    .flex_grow(1.0 - ratio)
                    .flex_shrink(1.0)
                    .min_width(0.0)
                    .min_height(0.0)
                    .overflow(lumina::Overflow::Hidden),
            )
            .child(self.second);

        // Container — no handlers, no cursor. Just layout.
        let container_style = if is_horizontal {
            Style::new()
                .row()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(tc.background)
        } else {
            Style::new()
                .column()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(tc.background)
        };

        #[cfg(feature = "a11y")]
        let container = View::new()
            .style(container_style)
            .children(vec![first_pane, divider, second_pane])
            .role(Role::Group)
            .label("Split view");

        #[cfg(not(feature = "a11y"))]
        let container = View::new()
            .style(container_style)
            .children(vec![first_pane, divider, second_pane]);

        container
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
    fn split_view_dark_convenience() {
        let left = View::new().text("Left");
        let right = View::new().text("Right");
        let view = split_view(left, right).dark().build();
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
        let light_lum = 0.2126 * light.background.r
            + 0.7152 * light.background.g
            + 0.0722 * light.background.b;
        let dark_lum = 0.2126 * dark.background.r
            + 0.7152 * dark.background.g
            + 0.0722 * dark.background.b;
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
        let view = split_view(left, right)
            .direction(SplitDirection::Horizontal)
            .ratio(&ratio)
            .min_size(50.0)
            .collapsible(true)
            .dark()
            .build();
        let _ = view.id();
    }
}
