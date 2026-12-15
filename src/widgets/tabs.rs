//! View-based tab navigation widget.
//!
//! Provides a `tabs()` function that returns a horizontal tab bar with
//! keyboard navigation, active indicator, and accessibility support.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::tabs;
//! use lumina::Signal;
//!
//! let active = Signal::new(0usize);
//!
//! let view = tabs(&["General", "Appearance", "Advanced"], &active)
//!     .build();
//! ```

use lumina::{
    AlignItems, ChildAnimation, Color, CursorStyle, EventResult, Key, KeyEvent, Position, Radius,
    Signal, Space, Style, StyleOverride, View, ViewTransition,
};

use lumina::Role;

use crate::theme::{
    ControlSize, ControlSizeSet, FocusIndicatorStyle, Gloss, InteractionFeedback, SeparatorStyle,
    StyledText, Theme, ThemeContext, current_control_size,
};
use crate::widgets::icon::{IconSource, icon};

// =============================================================================
// Theme Colors Snapshot
// =============================================================================

#[derive(Debug, Clone)]
struct TabsThemeColors {
    indicator_color: Color,
    active_text: Color,
    inactive_text: Color,
    hover_bg: Color,
    text_primary: Color,

    height: f32,
    padding_horizontal: f32,
    gap: f32,
    indicator_height: f32,
    border_top: Option<(f32, Color)>,
    border_right: Option<(f32, Color)>,
    border_bottom: Option<(f32, Color)>,
    border_left: Option<(f32, Color)>,
    indicator_radius: f32,
    active_gloss: Option<Gloss>,
    inactive_gloss: Option<Gloss>,
    active_border: Option<(f32, Color)>,
    tab_corner_radii: [f32; 4],
    sizes: ControlSizeSet,
    font_family: String,

    // Platform abstractions
    interaction_feedback: InteractionFeedback,
    separator_style: SeparatorStyle,
    density_scale: f32,

    // Focus
    focus_style: FocusIndicatorStyle,
    focus_width: f32,
    focus_offset: f32,
    focus_color: Color,
}

impl TabsThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.tabs().debug_validate();
        let colors = theme.colors();
        let t = theme.tabs();
        let focus = theme.focus_ring();
        let density = theme.density();

        Self {
            indicator_color: t.indicator_color.unwrap_or(colors.primary),
            active_text: t.active_text.unwrap_or(colors.primary),
            inactive_text: t.inactive_text.unwrap_or(colors.text_secondary),
            hover_bg: t.hover_background.unwrap_or(colors.hover_overlay),
            text_primary: colors.text,

            height: t.height,
            padding_horizontal: t.padding_horizontal,
            gap: t.gap,
            indicator_height: t.indicator_height,
            border_top: t.border_top,
            border_right: t.border_right,
            border_bottom: t.border_bottom,
            border_left: t.border_left,
            indicator_radius: t.indicator_radius,
            active_gloss: t.active_gloss.clone(),
            inactive_gloss: t.inactive_gloss.clone(),
            active_border: t.active_border,
            tab_corner_radii: t.tab_corner_radii,
            sizes: ControlSizeSet::from_theme(theme, t.text),
            font_family: theme.font_family().to_string(),

            interaction_feedback: theme.interaction_feedback(),
            separator_style: theme.separator_style(),
            density_scale: density.scale,

            focus_style: focus.style,
            focus_width: focus.width,
            focus_offset: focus.offset,
            focus_color: focus.color,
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
    icons: Vec<Option<IconSource>>,
    active: usize,
    active_signal: Option<Signal<usize>>,
    on_tab_change: Option<Box<dyn Fn(usize) + 'static>>,
    disabled: bool,
    focused_tab: Option<usize>,
    size: Option<ControlSize>,
    colors: Option<TabsThemeColors>,
}

impl Tabs {
    fn new(labels: Vec<String>, active: usize) -> Self {
        Self {
            labels,
            icons: Vec::new(),
            active,
            active_signal: None,
            on_tab_change: None,
            disabled: false,
            focused_tab: None,
            size: None,
            colors: None,
        }
    }

    /// Overrides the ambient [`ControlSize`] for this tab bar.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = Some(size);
        self
    }

    /// Sets the theme for this tab bar.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(TabsThemeColors::from_theme(theme));
        self
    }

    /// Uses the dark (Obsidian) theme.
    pub fn dark(mut self) -> Self {
        self.colors = Some(TabsThemeColors::from_theme(&*ThemeContext::current_dark()));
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

    /// Sets per-tab icons, parallel to the labels vector.
    ///
    /// Use `None` for tabs that should have no icon.
    ///
    /// # Example
    ///
    /// ```ignore
    /// tabs(&["Home", "Settings", "Help"], &active)
    ///     .icons(vec![
    ///         Some(IconSource::glyph('⌂')),
    ///         Some(IconSource::glyph('⚙')),
    ///         None,
    ///     ])
    ///     .build();
    /// ```
    pub fn icons(mut self, icons: Vec<Option<IconSource>>) -> Self {
        self.icons = icons;
        self
    }

    /// Sets a callback for when a tab is clicked.
    pub fn on_tab_change(mut self, handler: impl Fn(usize) + 'static) -> Self {
        self.on_tab_change = Some(Box::new(handler));
        self
    }

    /// Builds the tab bar `View`.
    pub fn build(mut self) -> View {
        let colors = self
            .colors
            .take()
            .unwrap_or_else(|| TabsThemeColors::from_theme(&*ThemeContext::current_theme()));
        let tc = &colors;
        let density = tc.density_scale;
        let control_size = self.size.unwrap_or_else(current_control_size);
        let resolved = tc.sizes.get(control_size);
        let tab_font = resolved.font;
        let tab_height = resolved
            .metrics
            .resolve_row_height(tc.height, tab_font, density);
        let tab_pad_h = resolved
            .metrics
            .resolve_padding(tc.padding_horizontal, 8.0, density);
        let on_change: Option<std::rc::Rc<dyn Fn(usize)>> =
            self.on_tab_change.map(std::rc::Rc::from);
        let tab_count = self.labels.len();
        let bar_key = super::generate_widget_key("tabs");
        let tab_keys: Vec<String> = (0..tab_count).map(|i| format!("{bar_key}-{i}")).collect();
        let measured_slots = crate::register_slot_bounds(&bar_key, tab_keys.clone());
        let use_sliding_indicator = !self.disabled
            && tc.indicator_height > 0.0
            && measured_slots.is_some()
            && self.active < tab_count;

        let mut tab_views: Vec<View> =
            Vec::with_capacity(tab_count + usize::from(use_sliding_indicator));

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

            // A raised active tab: the theme's gloss becomes the tab body,
            // with its own per-corner radii (a folder tab rounds only the top).
            // Themes like Aqua also dress inactive tabs with a matching silver
            // gel body (`inactive_gloss`).
            let active_body_gloss = tc
                .active_gloss
                .as_ref()
                .filter(|_| is_active && !self.disabled)
                .map(|g| g.scaled(density));
            let inactive_body_gloss = tc
                .inactive_gloss
                .as_ref()
                .filter(|_| !is_active && !self.disabled)
                .map(|g| g.scaled(density));
            let body_gloss = active_body_gloss.as_ref().or(inactive_body_gloss.as_ref());

            // Tab container style with control-size and density scaling
            let mut tab_style = Style::new()
                .height(tab_height)
                .padding_left(Space::Px(tab_pad_h))
                .padding_right(Space::Px(tab_pad_h))
                .align(AlignItems::Center)
                .center();

            if let Some(gloss) = body_gloss {
                tab_style = gloss
                    .apply(tab_style)
                    .corner_radii(tc.tab_corner_radii.map(|r| r * density).map(Radius::Px));
            }
            if active_body_gloss.is_some() {
                if let Some((bw, bc)) = tc.active_border {
                    tab_style = tab_style
                        .border_top(bw, bc)
                        .border_left(bw, bc)
                        .border_right(bw, bc);
                }
                // Classic CSS raised tab: extend down through the bar's bottom
                // border by a negative margin so the tab's body covers the
                // rule and opens seamlessly into the pane below, while keeping
                // the label vertically aligned with inactive tabs.
                if let Some((rule_w, _)) = tc.border_bottom
                    && rule_w > 0.0
                {
                    tab_style = tab_style
                        .height(tab_height + rule_w)
                        .padding_bottom(Space::Px(rule_w))
                        .margin_bottom(-rule_w);
                }
            }

            if !self.disabled {
                tab_style = tab_style.cursor(CursorStyle::Pointer);
            }

            // Tab content: optional icon + text
            let text_view = View::new()
                .text(label_text)
                .truncate()
                .typography(tab_font)
                .font_family(&tc.font_family)
                .text_color(text_color)
                .style(Style::new().pointer_events(false));

            let tab_icon = self.icons.get(i).and_then(|opt| opt.as_ref());

            let content_view = if let Some(source) = tab_icon {
                // Icon + text row
                let icon_view = icon(*source)
                    .size(tab_font.size)
                    .color(text_color)
                    .build()
                    .with_style(|s| s.pointer_events(false).flex_shrink(0.0));

                View::new()
                    .style(
                        Style::new()
                            .row()
                            .gap(Space::Px(6.0 * density))
                            .align(AlignItems::Center)
                            .pointer_events(false),
                    )
                    .child(icon_view)
                    .child(text_view)
            } else {
                text_view
            };

            let mut tab_view = View::new()
                .key(tab_keys[i].clone())
                .style(tab_style)
                .child(content_view);

            // Active indicator (bottom bar): on the first frame before layout
            // measures tab widths, attach inline on the active tab so single-
            // pass renders are pixel-exact; once measured, a single keyed
            // bar-level indicator glides across tabs on a spring.
            if is_active && !self.disabled && tc.indicator_height > 0.0 && !use_sliding_indicator {
                let indicator_style = Style::new()
                    .position(Position::Absolute)
                    .bottom(0.0)
                    .left(0.0)
                    .right(0.0)
                    .height(tc.indicator_height)
                    .background(tc.indicator_color)
                    .corner_radius(Radius::Px(tc.indicator_radius))
                    .pointer_events(false);

                tab_view = tab_view.child(View::new().style(indicator_style));
            }

            // Hover/press styles with interaction feedback
            if !self.disabled {
                // The active tab's gradient body would paint over any
                // background the hover override sets; lighten it instead.
                let hover_override = match body_gloss {
                    Some(_) => StyleOverride::new().brightness(0.05),
                    None => StyleOverride::new().background(tc.hover_bg),
                };
                let pressed_bg = tc.hover_bg.with_alpha(tc.hover_bg.a * 2.0);
                let mut pressed_override = StyleOverride::new().background(pressed_bg);

                match tc.interaction_feedback {
                    InteractionFeedback::Scale { factor } => {
                        pressed_override = pressed_override.scale(factor);
                    }
                    InteractionFeedback::Ripple => {
                        tab_view = tab_view.ripple(tc.text_primary.with_alpha(0.12));
                    }
                    InteractionFeedback::Reveal => {
                        tab_view = tab_view.reveal_highlight(tc.text_primary.with_alpha(0.08));
                    }
                    InteractionFeedback::Tint | InteractionFeedback::None => {}
                }

                tab_view = tab_view
                    .hover_style(hover_override)
                    .pressed_style(pressed_override);
            }

            // Click handler
            if !self.disabled {
                let sig = self.active_signal.clone();
                let cb = on_change.clone();
                tab_view = tab_view.on_click(move || {
                    if let Some(ref s) = sig {
                        s.set(i);
                    }
                    if let Some(ref f) = cb {
                        f(i);
                    }
                });
            }

            // Accessibility
            {
                tab_view = tab_view
                    .role(Role::Tab)
                    .label(label_text)
                    .a11y_selected(is_active)
                    .a11y_disabled(self.disabled);
            }

            // Focus indicator
            if is_focused && !self.disabled {
                let indicator_style = match tc.focus_style {
                    FocusIndicatorStyle::Ring => {
                        let offset = tc.focus_offset;
                        Style::new()
                            .position(Position::Absolute)
                            .top(offset)
                            .left(offset)
                            .right(offset)
                            .bottom(offset)
                            .corner_radius(Radius::Px(4.0))
                            .border(tc.focus_width, tc.focus_color)
                            .background(Color::TRANSPARENT)
                            .pointer_events(false)
                    }
                    FocusIndicatorStyle::Underline => Style::new()
                        .position(Position::Absolute)
                        .left(0.0)
                        .right(0.0)
                        .bottom(0.0)
                        .height(tc.focus_width)
                        .background(tc.focus_color)
                        .pointer_events(false),
                };

                let focus_view = View::new().style(indicator_style).a11y_hidden(true);

                tab_view = tab_view.child(focus_view);
            }

            // Roving focus: Tab enters the bar at the active tab and the
            // arrow keys move between tabs from there, selecting as they go.
            if !self.disabled {
                tab_view = tab_view
                    .focusable(true)
                    .tab_index(if is_active { 0 } else { -1 });
                if let FocusIndicatorStyle::Ring = tc.focus_style {
                    tab_view = tab_view.focused_style(
                        StyleOverride::new()
                            .outline(tc.focus_width, tc.focus_color)
                            .outline_offset(tc.focus_offset),
                    );
                }
                if let Some(sig) = &self.active_signal {
                    let sig = sig.clone();
                    let cb = on_change.clone();
                    tab_view = tab_view.on_key_down(move |event: &KeyEvent| {
                        let KeyEvent::Down { key, .. } = event else {
                            return EventResult::Propagate;
                        };
                        let current = sig.get_untracked();
                        let target = match key {
                            Key::Left => (current + tab_count - 1) % tab_count,
                            Key::Right => (current + 1) % tab_count,
                            Key::Home => 0,
                            Key::End => tab_count - 1,
                            _ => return EventResult::Propagate,
                        };
                        if target != current {
                            sig.set(target);
                            if let Some(f) = &cb {
                                f(target);
                            }
                        }
                        EventResult::Consume
                    });
                }
            }

            // Theme separator styles between tabs are intentionally not drawn:
            if i > 0
                && let SeparatorStyle::FullWidth | SeparatorStyle::Inset { .. } = tc.separator_style
            {
                // Separators between tabs are typically not used, but we respect the theme
                // The tab bar's bottom border already handles separation from content
            }

            tab_views.push(tab_view);
        }

        // Focus inside the bar rides the active tab, so an arrow key or a
        // click leaves focus on the tab it selected.
        if let Some(sig) = &self.active_signal {
            let sig = sig.clone();
            let keys = tab_keys;
            crate::register_post_build(move |ctx| {
                let Some(active) = keys.get(sig.get_untracked()) else {
                    return;
                };
                let inside = ctx.focused().is_some_and(|f| keys.iter().any(|k| k == f));
                if inside && ctx.focused() != Some(active.as_str()) {
                    ctx.set_focused(Some(active.clone()));
                }
            });
        }

        // Tab bar container — borders reserve their own layout space in Taffy,
        // so tabs, hover fills and indicator strips sit cleanly inside them
        // while a raised active tab overlaps the bottom rule via negative margin.
        let mut bar_style = Style::new()
            .row()
            .align(AlignItems::Stretch)
            .gap(Space::Px(tc.gap * density));
        if let Some((w, c)) = tc.border_top {
            bar_style = bar_style.border_top(w, c);
        }
        if let Some((w, c)) = tc.border_right {
            bar_style = bar_style.border_right(w, c);
        }
        if let Some((w, c)) = tc.border_bottom {
            bar_style = bar_style.border_bottom(w, c);
        }
        if let Some((w, c)) = tc.border_left {
            bar_style = bar_style.border_left(w, c);
        }

        let left_bw = tc.border_left.map_or(0.0, |(w, _)| w);
        if use_sliding_indicator
            && let Some(slots) = &measured_slots
            && let Some(&(rel_x, slot_w)) = slots.get(self.active)
        {
            let ind_left = (rel_x - left_bw).max(0.0);
            let indicator = View::new()
                .key(format!("{bar_key}::indicator"))
                .style(
                    Style::new()
                        .position(Position::Absolute)
                        .bottom(0.0)
                        .left(ind_left)
                        .width(slot_w)
                        .height(tc.indicator_height)
                        .background(tc.indicator_color)
                        .corner_radius(Radius::Px(tc.indicator_radius))
                        .pointer_events(false),
                )
                .animate_layout(true)
                .animate_width()
                .a11y_hidden(true);
            tab_views.push(indicator);
        }

        let identity = ViewTransition {
            opacity: 1.0,
            scale: 1.0,
            scale_anchor: [0.5, 0.5],
            offset: [0.0, 0.0],
        };
        let motion = ThemeContext::current_theme().motion_profile().transition();

        View::new()
            .key(bar_key)
            .style(bar_style)
            .animate_children(
                ChildAnimation::new()
                    .enter(identity.clone())
                    .exit(identity)
                    .layout(false)
                    .spring(motion),
            )
            .children(tab_views)
            .role(Role::TabList)
            .label("Tab navigation")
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
/// Use this for non-interactive/display-only tab bars (e.g., visual tests).
pub fn tabs_static(labels: &[&str], active: usize) -> Tabs {
    Tabs::new(labels.iter().map(|s| s.to_string()).collect(), active)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{FrostedTheme, ObsidianTheme};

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
            .on_tab_change(move |_idx| {
                called_clone.set(true);
            })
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

    #[test]
    fn tabs_with_icons() {
        use crate::widgets::icon::IconSource;

        let sig = Signal::new(0usize);
        let view = tabs(&["Home", "Settings", "Help"], &sig)
            .icons(vec![
                Some(IconSource::glyph('⌂')),
                Some(IconSource::glyph('⚙')),
                None,
            ])
            .build();
        let _ = view.id();
    }

    #[test]
    fn tabs_with_icons_empty_vec() {
        // Empty icons vec should behave like no icons at all
        let sig = Signal::new(1usize);
        let view = tabs(&["A", "B", "C"], &sig).icons(Vec::new()).build();
        let _ = view.id();
    }

    #[test]
    fn tabs_static_with_icons() {
        use crate::widgets::icon::IconSource;

        let view = tabs_static(&["Files", "Search"], 0)
            .icons(vec![
                Some(IconSource::glyph('📁')),
                Some(IconSource::glyph('🔍')),
            ])
            .build();
        let _ = view.id();
    }

    #[test]
    fn arrow_keys_select_the_neighbouring_tab_and_wrap() {
        use lumina::{InteractionContext, Key, KeyEvent, Modifiers, ViewTree};

        let active = Signal::new(1usize);
        let root = View::new()
            .style(Style::new().width(400.0).height(100.0))
            .child(tabs(&["A", "B", "C"], &active).build());
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(400.0, 100.0).expect("layout");
        let mut state = InteractionContext::new();
        fn press(tree: &mut ViewTree, state: &mut InteractionContext, key: Key) {
            tree.handle_key_event(state, KeyEvent::down(key, Modifiers::default()));
        }

        press(&mut tree, &mut state, Key::Tab);
        assert!(
            state.focused().is_some_and(|k| k.ends_with("-1")),
            "Tab enters the bar at the active tab, got {:?}",
            state.focused()
        );

        let expected = [
            (Key::Right, 2, "Right selects the next tab"),
            (Key::Right, 0, "Right wraps to the first tab"),
            (Key::Left, 2, "Left wraps to the last tab"),
            (Key::Home, 0, "Home selects the first tab"),
            (Key::End, 2, "End selects the last tab"),
        ];
        for (key, index, why) in expected {
            press(&mut tree, &mut state, key);
            assert_eq!(active.get_untracked(), index, "{why}");
        }
    }

    #[test]
    fn focus_inside_the_bar_follows_the_active_tab() {
        use lumina::InteractionContext;

        let mut state = InteractionContext::new();
        // Builds elsewhere on this thread may have left callbacks queued.
        crate::run_post_build(&mut state);
        super::super::reset_widget_keys();

        let active = Signal::new(0usize);
        let _bar = tabs(&["A", "B"], &active).build();
        state.set_focused(Some("tabs-0-0"));
        active.set(1);
        crate::run_post_build(&mut state);
        assert_eq!(state.focused(), Some("tabs-0-1"));

        // Focus outside the bar is left alone.
        let _bar = tabs(&["A", "B"], &active).build();
        state.set_focused(Some("elsewhere"));
        crate::run_post_build(&mut state);
        assert_eq!(state.focused(), Some("elsewhere"));
    }

    #[test]
    fn sliding_indicator_glides_and_resizes_across_tabs() {
        use lumina::{InteractionContext, Rect, ViewTree};

        struct WidthText;
        impl lumina::TextMeasurer for WidthText {
            fn measure_text(
                &mut self,
                text: &str,
                _: f32,
                _: f32,
                _: Option<f32>,
                _: Option<u16>,
                _: Option<&str>,
            ) -> (f32, f32) {
                (text.len() as f32 * 8.0, 14.0)
            }
        }

        const DT: f32 = 1.0 / 60.0;
        let active = Signal::new(0usize);
        let theme = FrostedTheme::new();
        let build_scene = || {
            super::super::reset_widget_keys();
            tabs(&["Go", "Configuration"], &active)
                .theme(&theme)
                .build()
        };
        let bounds = |tree: &ViewTree, key: &str| -> Rect { tree.view_by_key(key).expect(key).1 };

        let mut ctx = InteractionContext::new();
        let mut tree = ViewTree::new(build_scene()).expect("frame 0");
        ctx.layout_frame(&mut tree, 360.0, 60.0, DT, &mut WidthText)
            .expect("layout 0");
        crate::apply_measured_sizes(&tree);

        // Frame 1: measured slots mount the bar-level sliding indicator under tab 0.
        tree.set_root(build_scene()).expect("frame 1");
        ctx.layout_frame(&mut tree, 360.0, 60.0, DT, &mut WidthText)
            .expect("layout 1");
        ctx.update_presence_animations(&mut tree, DT);
        for _ in 0..60 {
            ctx.layout_frame(&mut tree, 360.0, 60.0, DT, &mut WidthText)
                .expect("settle 1");
            ctx.update_presence_animations(&mut tree, DT);
        }

        let tab0 = bounds(&tree, "tabs-0-0");
        let tab1 = bounds(&tree, "tabs-0-1");
        assert!(
            tab1.width > tab0.width + 20.0,
            "tabs must have distinct widths to exercise width spring"
        );
        let ind0 = bounds(&tree, "tabs-0::indicator");
        assert!((ind0.x - tab0.x).abs() < 1.0);
        assert!((ind0.width - tab0.width).abs() < 1.0);

        // Switch active tab: indicator FLIP-glides in X and springs its width to tab 1.
        active.set(1);
        tree.set_root(build_scene()).expect("frame 2");
        ctx.layout_frame(&mut tree, 360.0, 60.0, DT, &mut WidthText)
            .expect("layout 2");
        let presence_active = ctx.update_presence_animations(&mut tree, DT);
        assert!(presence_active, "indicator should FLIP-glide horizontally");
        assert!(
            tree.has_animating_sizes(),
            "indicator width should spring toward wider tab"
        );
        let mid_w = bounds(&tree, "tabs-0::indicator").width;
        assert!(
            mid_w > tab0.width && mid_w < tab1.width,
            "expected mid-flight indicator width between {} and {}, got {mid_w}",
            tab0.width,
            tab1.width
        );

        for _ in 0..90 {
            ctx.layout_frame(&mut tree, 360.0, 60.0, DT, &mut WidthText)
                .expect("settle 2");
            ctx.update_presence_animations(&mut tree, DT);
        }
        let ind1 = bounds(&tree, "tabs-0::indicator");
        assert!((ind1.x - tab1.x).abs() < 1.0);
        assert!((ind1.width - tab1.width).abs() < 1.0);
    }
}
