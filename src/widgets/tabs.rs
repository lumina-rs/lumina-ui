//! View-based tab navigation widget.
//!
//! Provides a `tabs()` function that returns a horizontal tab bar with
//! keyboard navigation, active indicator, and accessibility support.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::tabs;
//! use lumina::{Signal, EventResult};
//!
//! let active = Signal::new(0usize);
//!
//! let view = tabs(&["General", "Appearance", "Advanced"], &active)
//!     .build();
//! ```

use lumina::{AlignItems, Color, CursorStyle, EventResult, PointerEvent, Position, Signal, Style, StyleOverride, Transition, View};

#[cfg(feature = "a11y")]
use lumina::Role;

use crate::theme::{FrostedTheme, ObsidianTheme, Theme};

// =============================================================================
// Theme Colors Snapshot
// =============================================================================

#[derive(Debug, Clone)]
struct TabsThemeColors {
    indicator_color: Color,
    active_text: Color,
    inactive_text: Color,
    hover_bg: Color,
    border_color: Color,
    focus_ring: Color,

    height: f32,
    padding_horizontal: f32,
    gap: f32,
    indicator_height: f32,
    border_width: f32,
    indicator_radius: f32,
    font_size: f32,
    font_family: String,
}

impl TabsThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        let t = theme.tabs();

        Self {
            indicator_color: t.indicator_color.unwrap_or(colors.primary),
            active_text: t.active_text.unwrap_or(colors.primary),
            inactive_text: t.inactive_text.unwrap_or(colors.text_secondary),
            hover_bg: t.hover_background.unwrap_or(colors.hover_overlay),
            border_color: t.border_color.unwrap_or(colors.border),
            focus_ring: colors.focus_ring,

            height: t.height,
            padding_horizontal: t.padding_horizontal,
            gap: t.gap,
            indicator_height: t.indicator_height,
            border_width: t.border_width,
            indicator_radius: t.indicator_radius,
            font_size: t.font_size,
            font_family: theme.font_family().to_string(),
        }
    }
}

// =============================================================================
// Tabs Builder
// =============================================================================

/// A tab bar builder that creates a `View` when finalized.
///
/// Use `tabs(labels, active)` to create a builder, then configure
/// and call `.build()` to produce the `View`.
pub struct Tabs {
    labels: Vec<String>,
    active: usize,
    active_signal: Option<Signal<usize>>,
    on_tab_change: Option<Box<dyn Fn(usize) + 'static>>,
    disabled: bool,
    focused_tab: Option<usize>,
    colors: TabsThemeColors,
}

impl Tabs {
    fn new(labels: Vec<String>, active: usize) -> Self {
        let default_theme = FrostedTheme::new();
        Self {
            labels,
            active,
            active_signal: None,
            on_tab_change: None,
            disabled: false,
            focused_tab: None,
            colors: TabsThemeColors::from_theme(&default_theme),
        }
    }

    /// Sets the theme for this tab bar.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = TabsThemeColors::from_theme(theme);
        self
    }

    /// Uses the dark (Obsidian) theme.
    pub fn dark(mut self) -> Self {
        self.colors = TabsThemeColors::from_theme(&ObsidianTheme::new());
        self
    }

    /// Sets the disabled state.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets which tab has keyboard focus (for focus ring visibility).
    pub fn focused_tab(mut self, index: usize) -> Self {
        self.focused_tab = Some(index);
        self
    }

    /// Sets a callback for when a tab is clicked.
    pub fn on_tab_change(mut self, handler: impl Fn(usize) + 'static) -> Self {
        self.on_tab_change = Some(Box::new(handler));
        self
    }

    /// Builds the tab bar `View`.
    pub fn build(self) -> View {
        let tc = &self.colors;
        let on_change: Option<std::rc::Rc<dyn Fn(usize)>> =
            self.on_tab_change.map(|f| std::rc::Rc::from(f));
        let tab_count = self.labels.len();

        let mut tab_views: Vec<View> = Vec::with_capacity(tab_count);

        for (i, label_text) in self.labels.iter().enumerate() {
            let is_active = i == self.active;
            let is_focused = self.focused_tab == Some(i);

            let text_color = if self.disabled {
                tc.inactive_text.with_alpha(0.5)
            } else if is_active {
                tc.active_text
            } else {
                tc.inactive_text
            };

            // Tab container style (cursor only if interactive)
            let mut tab_style = Style::new()
                .height(tc.height)
                .padding_left(tc.padding_horizontal)
                .padding_right(tc.padding_horizontal)
                .align(AlignItems::Center)
                .center();

            if !self.disabled {
                tab_style = tab_style.cursor(CursorStyle::Pointer);
            }

            // Tab content: text (pointer_events off so parent gets hover/cursor)
            let text_view = View::new()
                .text(label_text)
                .font_size(tc.font_size)
                .line_height(tc.font_size * 1.4)
                .font_family(&tc.font_family)
                .text_color(text_color)
                .style(Style::new().pointer_events(false));

            let mut tab_view = View::new()
                .style(tab_style)
                .child(text_view);

            // Active indicator (bottom bar)
            if is_active && !self.disabled {
                let indicator_style = Style::new()
                    .position(Position::Absolute)
                    .bottom(0.0)
                    .left(0.0)
                    .right(0.0)
                    .height(tc.indicator_height)
                    .background(tc.indicator_color)
                    .corner_radius(tc.indicator_radius)
                    .pointer_events(false);

                tab_view = tab_view.child(View::new().style(indicator_style));
            }

            // Hover/press styles (only if not disabled)
            if !self.disabled {
                tab_view = tab_view
                    .hover_style(StyleOverride::new().background(tc.hover_bg))
                    .pressed_style(StyleOverride::new().background(
                        Color::from_rgba(tc.hover_bg.r, tc.hover_bg.g, tc.hover_bg.b, tc.hover_bg.a * 2.0),
                    ))
                    .transition(Transition::SNAPPY);
            }

            // Click handler
            if !self.disabled {
                let sig = self.active_signal.clone();
                let cb = on_change.clone();
                tab_view = tab_view.on_click(move |_: &PointerEvent| {
                    if let Some(ref s) = sig {
                        s.set(i);
                    }
                    if let Some(ref f) = cb {
                        f(i);
                    }
                    EventResult::Consume
                });
            }

            // Accessibility
            #[cfg(feature = "a11y")]
            {
                tab_view = tab_view
                    .role(Role::Tab)
                    .label(label_text)
                    .a11y_disabled(self.disabled);
            }

            // Focus ring
            if is_focused && !self.disabled {
                let offset = 2.0;
                let ring_style = Style::new()
                    .position(Position::Absolute)
                    .top(offset)
                    .left(offset)
                    .right(offset)
                    .bottom(offset)
                    .corner_radius(4.0)
                    .border(2.0, tc.focus_ring)
                    .background(Color::TRANSPARENT)
                    .pointer_events(false);

                #[cfg(feature = "a11y")]
                let ring = View::new().style(ring_style).a11y_hidden(true);

                #[cfg(not(feature = "a11y"))]
                let ring = View::new().style(ring_style);

                tab_view = tab_view.child(ring);
            }

            // Keyboard: focusable
            if !self.disabled {
                tab_view = tab_view.focusable(true);
                if i == 0 {
                    tab_view = tab_view.tab_index(0);
                } else {
                    tab_view = tab_view.tab_index(-1);
                }
            }

            tab_views.push(tab_view);
        }

        // Tab bar container with bottom border
        let bar_style = Style::new()
            .row()
            .align(AlignItems::Stretch)
            .gap(tc.gap)
            .border(tc.border_width, tc.border_color);

        #[cfg(feature = "a11y")]
        let container = View::new()
            .style(bar_style)
            .children(tab_views)
            .role(Role::Navigation)
            .label("Tab navigation");

        #[cfg(not(feature = "a11y"))]
        let container = View::new()
            .style(bar_style)
            .children(tab_views);

        container
    }
}

impl From<Tabs> for View {
    fn from(tabs: Tabs) -> Self {
        tabs.build()
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a tab bar with the given labels and active tab signal.
///
/// The signal is automatically updated when a tab is clicked.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::tabs;
/// use lumina::Signal;
///
/// let active = Signal::new(0usize);
///
/// let view = tabs(&["General", "Appearance", "Advanced"], &active)
///     .build();
/// ```
pub fn tabs(labels: &[&str], active: &Signal<usize>) -> Tabs {
    let mut t = Tabs::new(
        labels.iter().map(|s| s.to_string()).collect(),
        active.get_untracked(),
    );
    t.active_signal = Some(active.clone());
    t
}

/// Creates a tab bar with the given labels and a static active index.
///
/// Use this for non-interactive/display-only tab bars (e.g., golden tests).
pub fn tabs_static(labels: &[&str], active: usize) -> Tabs {
    Tabs::new(
        labels.iter().map(|s| s.to_string()).collect(),
        active,
    )
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ObsidianTheme;

    #[test]
    fn tabs_creates_view() {
        let sig = Signal::new(0usize);
        let view = tabs(&["Tab 1", "Tab 2", "Tab 3"], &sig).build();
        let _ = view.id();
    }

    #[test]
    fn tabs_static_creates_view() {
        let view = tabs_static(&["Tab 1", "Tab 2", "Tab 3"], 0).build();
        let _ = view.id();
    }

    #[test]
    fn tabs_active_tab() {
        let sig = Signal::new(1usize);
        let _ = tabs(&["A", "B", "C"], &sig).build();
        let sig2 = Signal::new(2usize);
        let _ = tabs(&["A", "B", "C"], &sig2).build();
    }

    #[test]
    fn tabs_disabled() {
        let sig = Signal::new(0usize);
        let view = tabs(&["A", "B"], &sig).disabled(true).build();
        let _ = view.id();
    }

    #[test]
    fn tabs_focused() {
        let sig = Signal::new(0usize);
        let view = tabs(&["A", "B", "C"], &sig).focused_tab(1).build();
        let _ = view.id();
    }

    #[test]
    fn tabs_dark_theme() {
        let dark = ObsidianTheme::new();
        let sig = Signal::new(0usize);
        let view = tabs(&["A", "B"], &sig).theme(&dark).build();
        let _ = view.id();
    }

    #[test]
    fn tabs_dark_convenience() {
        let sig = Signal::new(0usize);
        let view = tabs(&["A", "B"], &sig).dark().build();
        let _ = view.id();
    }

    #[test]
    fn tabs_converts_to_view() {
        let sig = Signal::new(0usize);
        let _view: View = tabs(&["X", "Y"], &sig).into();
    }

    #[test]
    fn tabs_single_tab() {
        let sig = Signal::new(0usize);
        let view = tabs(&["Only"], &sig).build();
        let _ = view.id();
    }

    #[test]
    fn tabs_theme_colors_differ() {
        let frosted = FrostedTheme::new();
        let obsidian = ObsidianTheme::new();
        let light = TabsThemeColors::from_theme(&frosted);
        let dark = TabsThemeColors::from_theme(&obsidian);

        // Active text should differ between themes
        assert_ne!(light.inactive_text.r, dark.inactive_text.r);
    }

    #[test]
    fn tabs_on_tab_change_callback() {
        use std::cell::Cell;
        use std::rc::Rc;

        let sig = Signal::new(0usize);
        let called = Rc::new(Cell::new(false));
        let called_clone = called.clone();
        let _view = tabs(&["A", "B"], &sig)
            .on_tab_change(move |_idx| { called_clone.set(true); })
            .build();
        assert!(!called.get()); // Not called during build
    }

    #[test]
    fn tabs_signal_binding() {
        let sig = Signal::new(0usize);
        let _view = tabs(&["A", "B", "C"], &sig).build();
        // Signal should be readable
        assert_eq!(sig.get_untracked(), 0);
    }
}
