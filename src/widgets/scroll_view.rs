//! View-based scroll container widget.
//!
//! Provides a `scroll_view()` function that returns a `lumina::View` with
//! momentum scrolling, spring physics, and auto-hiding scrollbars.
//!
//! # Features
//!
//! - **Momentum scrolling**: Physics-based scroll with friction
//! - **Spring bounce**: Apple-style bounce at edges using `spring_step()`
//! - **Auto-hiding scrollbar**: Fades out when not scrolling
//! - **Keyboard navigation**: Page Up/Down, Home/End support
//! - **Themable**: Works with light and dark themes
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::prelude::*;
//! use lumina::Signal;
//!
//! // Create scroll state signal
//! let scroll = Signal::new(ScrollState::new());
//!
//! // Build content (any View)
//! let content = vstack([
//!     label("Item 1").build(),
//!     label("Item 2").build(),
//!     // ... more items
//! ]).build();
//!
//! // Wrap in scroll view
//! let scrollable = scroll_view(content)
//!     .scroll(&scroll)
//!     .viewport_height(300.0)
//!     .content_height(1000.0)
//!     .build();
//! ```

use lumina::{EventResult, Key, KeyEvent, Overflow, Position, Signal, Style, View};

#[cfg(feature = "a11y")]
use lumina::Role;

use crate::theme::Theme;
use crate::widgets::list_view::{
    scrollbar_view_interactive, ScrollbarConfig, ScrollbarState, ScrollController, ScrollState,
    DEFAULT_SCROLL_SENSITIVITY,
};

// =============================================================================
// Constants
// =============================================================================

const DEFAULT_VIEWPORT_HEIGHT: f32 = 300.0;

// =============================================================================
// ScrollView Builder
// =============================================================================

/// Builder for scroll view containers.
///
/// Created via `scroll_view()`. Configure with builder methods, then call `.build()`.
pub struct ScrollViewBuilder {
    content: View,
    scroll: Option<Signal<ScrollState>>,
    scrollbar: Option<Signal<ScrollbarState>>,
    viewport_height: f32,
    content_height: f32,
    scrollbar_config: ScrollbarConfig,
    show_scrollbar: bool,
    is_dark: bool,
}

impl ScrollViewBuilder {
    fn new(content: View) -> Self {
        Self {
            content,
            scroll: None,
            scrollbar: None,
            viewport_height: DEFAULT_VIEWPORT_HEIGHT,
            content_height: 0.0,
            scrollbar_config: ScrollbarConfig::light(),
            show_scrollbar: true,
            is_dark: false,
        }
    }

    /// Binds scroll state to a Signal.
    ///
    /// The widget will automatically handle scroll events.
    /// You must call `ScrollState::tick()` in your render loop for momentum.
    pub fn scroll(mut self, state: &Signal<ScrollState>) -> Self {
        self.scroll = Some(state.clone());
        self
    }

    /// Binds scrollbar state to a Signal for animated visibility.
    ///
    /// When provided, the scrollbar will animate in/out based on scroll activity.
    /// You must call `ScrollbarState::tick()` in your render loop for animation.
    pub fn scrollbar(mut self, state: &Signal<ScrollbarState>) -> Self {
        self.scrollbar = Some(state.clone());
        self
    }

    /// Binds to a ScrollController for managed scroll state.
    ///
    /// This is the recommended way to use scroll views. The controller
    /// handles physics, scrollbar animation, and rebuild detection.
    ///
    /// # Example
    ///
    /// ```ignore
    /// let controller = ScrollController::new(400.0, 1200.0);
    ///
    /// let view = scroll_view(content)
    ///     .controller(&controller)
    ///     .build();
    /// ```
    pub fn controller(mut self, controller: &ScrollController) -> Self {
        self.scroll = Some(controller.scroll_signal().clone());
        self.scrollbar = Some(controller.scrollbar_signal().clone());
        self.viewport_height = controller.viewport_height();
        self.content_height = controller.content_height();
        self
    }

    /// Sets the viewport (visible area) height.
    pub fn viewport_height(mut self, height: f32) -> Self {
        self.viewport_height = height;
        self
    }

    /// Sets the total content height.
    ///
    /// This is required for scrollbar calculations. If not set, the scrollbar
    /// won't appear (content is assumed to fit in viewport).
    pub fn content_height(mut self, height: f32) -> Self {
        self.content_height = height;
        self
    }

    /// Sets whether to show the scrollbar (default: true).
    pub fn show_scrollbar(mut self, show: bool) -> Self {
        self.show_scrollbar = show;
        self
    }

    /// Sets the theme.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.scrollbar_config = ScrollbarConfig::from_theme(theme);
        let bg = theme.colors().background;
        self.is_dark = 0.2126 * bg.r + 0.7152 * bg.g + 0.0722 * bg.b < 0.5;
        self
    }

    /// Uses dark theme.
    pub fn dark(mut self) -> Self {
        self.scrollbar_config = ScrollbarConfig::dark();
        self.is_dark = true;
        self
    }

    /// Uses light theme.
    pub fn light(mut self) -> Self {
        self.scrollbar_config = ScrollbarConfig::light();
        self.is_dark = false;
        self
    }

    /// Builds the scroll view.
    ///
    /// # Scroll Offset Application
    ///
    /// The scroll offset is NOT baked into the View's style. Instead, use
    /// `ViewTree::set_scroll_offset_by_key("scroll-content", 0.0, -offset)` to
    /// apply the scroll position at render time. This allows efficient scrolling
    /// without rebuilding the entire ViewTree.
    pub fn build(self) -> View {
        let scroll_offset = self.scroll.as_ref().map(|s| s.get().offset).unwrap_or(0.0);
        let viewport_height = self.viewport_height;
        let content_height = self.content_height;

        // Inner container that holds the content
        // Note: Scroll offset is applied via ViewTree::set_scroll_offset_by_key(),
        // NOT via Style::top(), to enable efficient render-time updates.
        let inner = View::new()
            .key("scroll-content")
            .style(
                Style::new()
                    .position(Position::Relative)
                    .width_percent(100.0)
                    .min_width(0.0),  // Allow shrinking below content width
            )
            .child(self.content);

        // Clipping container
        let outer_style = Style::new()
            .height(viewport_height)
            .width_percent(100.0)
            .min_width(0.0)  // Allow shrinking below content width
            .overflow(Overflow::Hidden)
            .position(Position::Relative);

        let mut outer = View::new()
            .key("scroll-viewport")
            .style(outer_style)
            .child(inner);

        // Add scroll handler
        if let Some(scroll_signal) = self.scroll.clone() {
            outer = outer.on_scroll(move |event| {
                let mut state = scroll_signal.get();
                // Negate delta_y: positive scroll delta = scroll up = decrease offset
                state.apply_delta(-event.delta_y, DEFAULT_SCROLL_SENSITIVITY);
                scroll_signal.set(state);
                EventResult::Consume
            });
        }

        // Add keyboard handler
        let scroll_for_keys = self.scroll.clone();

        outer = outer.on_key_down(move |event| {
            let (key, _modifiers) = match event {
                KeyEvent::Down { key, modifiers } => (key, modifiers),
                _ => return EventResult::Propagate,
            };

            let Some(ref scroll_sig) = scroll_for_keys else {
                return EventResult::Propagate;
            };

            let mut scroll = scroll_sig.get();
            let line_scroll = 40.0;
            let page_scroll = viewport_height * 0.9;
            let max_scroll = (content_height - viewport_height).max(0.0);

            let old_offset = scroll.offset;

            match key {
                Key::Up => scroll.offset -= line_scroll,
                Key::Down => scroll.offset += line_scroll,
                Key::PageUp => scroll.offset -= page_scroll,
                Key::PageDown => scroll.offset += page_scroll,
                Key::Home => scroll.offset = 0.0,
                Key::End => scroll.offset = max_scroll,
                _ => return EventResult::Propagate,
            }

            scroll.offset = scroll.offset.clamp(0.0, max_scroll);

            if (scroll.offset - old_offset).abs() > 0.1 {
                scroll.velocity = 0.0; // Stop momentum on keyboard nav
                scroll_sig.set(scroll);
                return EventResult::Consume;
            }

            EventResult::Propagate
        });

        #[cfg(feature = "a11y")]
        {
            outer = outer.role(Role::Group).label("Scrollable region");
        }

        // Add scrollbar if enabled
        if self.show_scrollbar {
            let scrollbar_opacity = self
                .scrollbar
                .as_ref()
                .map(|s| s.get().opacity)
                .unwrap_or(1.0);
            let scrollbar_hovered = self
                .scrollbar
                .as_ref()
                .map(|s| s.get().hovered)
                .unwrap_or(false);

            if let Some(scrollbar) = scrollbar_view_interactive(
                scroll_offset,
                content_height,
                viewport_height,
                scrollbar_opacity,
                scrollbar_hovered,
                &self.scrollbar_config,
                self.scroll.clone(),
                self.scrollbar.clone(),
            ) {
                // Wrap outer and scrollbar in a container
                // Scrollbar must come first for hit testing (checked before outer which is 100% width)
                outer = View::new()
                    .key("scroll-with-scrollbar")
                    .style(
                        Style::new()
                            .width_percent(100.0)
                            .height(viewport_height)
                            .position(Position::Relative),
                    )
                    .children([scrollbar, outer]);
            }
        }

        outer
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Applies scroll offset to a scroll_view's content.
///
/// This updates the content position using the ViewTree's scroll offset system,
/// enabling smooth interpolated scrolling without rebuilding the UI.
///
/// Note: The scrollbar thumb is positioned via Style, updated on rebuild.
///
/// # Arguments
///
/// * `tree` - The ViewTree containing the scroll_view
/// * `offset` - Current scroll offset in pixels
/// * `_content_height` - Unused, kept for API compatibility
/// * `_viewport_height` - Unused, kept for API compatibility
pub fn apply_scroll_offset(
    tree: &mut lumina::ViewTree,
    offset: f32,
    _content_height: f32,
    _viewport_height: f32,
) {
    tree.set_scroll_offset_by_key("scroll-content", 0.0, -offset);
}

/// Same as `apply_scroll_offset` but only updates the "current" value for interpolation.
///
/// Use this during physics ticks, after calling `tree.tick_scroll_offsets()` once at frame start.
pub fn apply_scroll_offset_current(
    tree: &mut lumina::ViewTree,
    offset: f32,
    _content_height: f32,
    _viewport_height: f32,
) {
    tree.set_scroll_offset_current_by_key("scroll-content", 0.0, -offset);
}

/// Creates a scrollable container for any content.
///
/// # Arguments
///
/// * `content` - The View to make scrollable
///
/// # Example
///
/// ```ignore
/// use lumina_ui::prelude::*;
/// use lumina::Signal;
///
/// let scroll = Signal::new(ScrollState::new());
///
/// let content = vstack([
///     label("Line 1").build(),
///     label("Line 2").build(),
///     label("Line 3").build(),
/// ]).build();
///
/// let scrollable = scroll_view(content)
///     .scroll(&scroll)
///     .viewport_height(200.0)
///     .content_height(600.0)
///     .build();
/// ```
pub fn scroll_view(content: View) -> ScrollViewBuilder {
    ScrollViewBuilder::new(content)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_view_builds() {
        let content = View::new().text("Hello");
        let view = scroll_view(content)
            .viewport_height(200.0)
            .content_height(500.0)
            .build();
        let _ = view.id();
    }

    #[test]
    fn scroll_view_with_signal() {
        let scroll = Signal::new(ScrollState::new());
        let content = View::new().text("Content");
        let view = scroll_view(content)
            .scroll(&scroll)
            .viewport_height(300.0)
            .content_height(1000.0)
            .build();
        let _ = view.id();
    }

    #[test]
    fn scroll_view_dark_theme() {
        let content = View::new().text("Dark content");
        let view = scroll_view(content).dark().build();
        let _ = view.id();
    }

    #[test]
    fn scroll_view_no_scrollbar() {
        let content = View::new().text("No scrollbar");
        let view = scroll_view(content).show_scrollbar(false).build();
        let _ = view.id();
    }
}
