//! Disclosure group: a header that smoothly expands or collapses a section of content.
//!
//! The open/closed state is a constructor argument. [`disclosure_group`]
//! takes a `Signal<bool>` and toggles it on click, Enter, or Space;
//! [`disclosure_group_controlled`] takes a `bool` and a toggle callback for
//! external or derived state (such as a shared `HashSet` of open sections);
//! [`disclosure_group_static`] renders a fixed state for visual tests and
//! previews and has nothing to activate.
//!
//! Toggling springs the body container's height smoothly between `0` and its
//! natural height via [`collapsible`](super::collapsible) while rotating the
//! header's disclosure chevron `90°` on a spring. Collapsed bodies stay
//! clipped at `0px`, marked inert and hidden from assistive technology, so
//! closing clips live content away cleanly while keeping hidden controls out
//! of pointer, keyboard, and screen-reader reach.
//!
//! # Example
//!
//! ```ignore
//! use lumina::Signal;
//! use lumina_ui::widgets::disclosure_group;
//!
//! let advanced_open = Signal::new(false);
//! let view = disclosure_group("Advanced", &advanced_open, || advanced_form())
//!     .build();
//! ```

use lumina::{
    AlignItems, Color, CursorStyle, Radius, Role, Signal, Space, Style, StyleOverride, View,
};

use crate::icons::WidgetIcons;
use crate::theme::{
    FocusIndicatorStyle, InteractionFeedback, StyledText, TextMetrics, TextTier, Theme,
    ThemeContext,
};
use crate::widgets::collapsible::collapsible;
use crate::widgets::focus::focus_on_itself_with;
use crate::widgets::icon::icon;

// =============================================================================
// Theme Colors
// =============================================================================

/// Theme values resolved once per build.
struct DisclosureThemeColors {
    text: Color,
    text_disabled: Color,
    chevron: Color,
    hover_bg: Color,
    font: TextMetrics,
    /// Gap between chevron and title.
    gap: f32,
    /// Gap between header and body.
    body_gap: f32,
    header_padding_v: f32,
    header_padding_h: f32,
    header_radius: f32,
    widget_icons: Option<WidgetIcons>,

    interaction_feedback: InteractionFeedback,
    density_scale: f32,

    focus_style: FocusIndicatorStyle,
    focus_width: f32,
    focus_offset: f32,
    focus_color: Color,
}

impl DisclosureThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        let spacing = theme.spacing();
        let focus = theme.focus_ring();

        Self {
            text: colors.text,
            text_disabled: colors.text_secondary,
            chevron: colors.text_secondary,
            hover_bg: colors.hover_overlay,
            font: theme.text_style(TextTier::Subheading),
            gap: spacing.xs,
            body_gap: spacing.sm,
            header_padding_v: spacing.xs,
            header_padding_h: spacing.xs,
            header_radius: theme.radii().sm,
            widget_icons: theme.widget_icons(),

            interaction_feedback: theme.interaction_feedback(),
            density_scale: theme.density().scale,

            focus_style: focus.style,
            focus_width: focus.width,
            focus_offset: focus.offset,
            focus_color: focus.color,
        }
    }
}

// =============================================================================
// Builder
// =============================================================================

/// A disclosure group builder that creates a `View` when finalized.
///
/// Construct with [`disclosure_group`], [`disclosure_group_controlled`], or
/// [`disclosure_group_static`].
pub struct DisclosureGroup {
    title: String,
    key: Option<String>,
    expanded: bool,
    expanded_signal: Option<Signal<bool>>,
    on_toggle: Option<Box<dyn Fn()>>,
    trailing: Option<View>,
    body: Box<dyn FnOnce() -> View>,
    colors: Option<DisclosureThemeColors>,
    disabled: bool,
    focused: bool,
}

impl DisclosureGroup {
    fn new(title: &str, expanded: bool, body: impl FnOnce() -> View + 'static) -> Self {
        Self {
            title: title.to_string(),
            key: None,
            expanded,
            expanded_signal: None,
            on_toggle: None,
            trailing: None,
            body: Box::new(body),
            colors: None,
            disabled: false,
            focused: false,
        }
    }

    /// Sets an explicit stable key for this disclosure group.
    ///
    /// By default a collision-free key is derived from the title (and bound
    /// signal, when present) within the current component scope, so callers
    /// only need an explicit key when groups with identical titles may reorder.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the theme for this group.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(DisclosureThemeColors::from_theme(theme));
        self
    }

    /// Disables the header: it keeps its current state and stops responding
    /// to pointer and keyboard input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Draws the focus indicator regardless of real focus, for visual tests
    /// and previews.
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Places a trailing accessory (such as an override-count badge or status
    /// indicator) at the far end of the header row.
    pub fn trailing(mut self, view: View) -> Self {
        self.trailing = Some(view);
        self
    }

    /// Builds the view: a header row and a height-animated body drawer beneath it.
    pub fn build(mut self) -> View {
        let tc = self
            .colors
            .take()
            .unwrap_or_else(|| DisclosureThemeColors::from_theme(&*ThemeContext::current_theme()));
        let density = tc.density_scale;
        let is_open = self.expanded;

        let group_key = match self.key.take() {
            Some(key) => key,
            None => {
                let sig_hint = self
                    .expanded_signal
                    .as_ref()
                    .map(|s| format!("{:?}", s.id()));
                super::claim_scoped_key(
                    &format!("__disclosure_{}", self.title),
                    sig_hint.as_deref(),
                )
            }
        };
        let header_key = format!("{group_key}::header");
        let chevron_key = format!("{group_key}::chevron");
        let body_key = format!("{group_key}::body");

        // Rotate one right-pointing chevron 90° clockwise on a spring so the
        // triangle turns smoothly instead of swapping icons in a single frame.
        let chevron_source =
            WidgetIcons::resolve(tc.widget_icons, |i| i.disclosure_right, '\u{25B8}');
        let chevron_color = if self.disabled {
            tc.text_disabled
        } else {
            tc.chevron
        };
        // A fixed slot keeps titles aligned when sibling groups mix glyph
        // and SVG chevrons.
        let slot = tc.font.size;
        let open_deg = if crate::current_direction().is_rtl() {
            -90.0
        } else {
            90.0
        };
        let chevron = icon(chevron_source)
            .size(tc.font.size)
            .color(chevron_color)
            .mirror_in_rtl(true)
            .build()
            .key(chevron_key.clone())
            .with_style(move |s| s.width(slot).pointer_events(false))
            .selected_style(StyleOverride::new().rotation_degrees(open_deg));

        crate::register_post_build(move |ctx| {
            ctx.set_selected(chevron_key.clone(), is_open);
        });

        let title_color = if self.disabled {
            tc.text_disabled
        } else {
            tc.text
        };
        let title = View::new()
            .text(&self.title)
            .typography(tc.font)
            .text_color(title_color)
            .with_style(|s| s.pointer_events(false));

        let mut header_style = Style::new()
            .row()
            .align(AlignItems::Center)
            .gap(Space::Px(tc.gap * density))
            .padding_vh(
                Space::Px(tc.header_padding_v * density),
                Space::Px(tc.header_padding_h * density),
            )
            .corner_radius(Radius::Px(tc.header_radius));
        if !self.disabled {
            header_style = header_style.cursor(CursorStyle::Pointer);
        }

        let mut header_children = vec![chevron, title];
        if let Some(trailing) = self.trailing.take() {
            header_children.push(
                View::new().style(
                    Style::new()
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .pointer_events(false),
                ),
            );
            header_children.push(trailing);
        }

        let mut header = View::new()
            .key(header_key)
            .style(header_style)
            .children(header_children)
            .role(Role::DisclosureTriangle)
            .label(&self.title)
            .a11y_expanded(is_open)
            .a11y_disabled(self.disabled);

        if !self.disabled {
            let (h, pressed_override) = tc.interaction_feedback.apply_to(
                header,
                StyleOverride::new()
                    .background(tc.hover_bg)
                    .brightness(-0.06),
                tc.text,
                None,
            );

            header = focus_on_itself_with(
                h.focusable(true)
                    .hover_style(StyleOverride::new().background(tc.hover_bg))
                    .pressed_style(pressed_override),
                tc.focus_style,
                tc.focus_width,
                tc.focus_color,
                tc.focus_offset,
                None,
                self.focused,
            );

            let signal = self.expanded_signal.take();
            let on_toggle = self.on_toggle.take();
            if signal.is_some() || on_toggle.is_some() {
                header = header.on_click(move || {
                    if let Some(ref sig) = signal {
                        sig.set(!sig.get_untracked());
                    }
                    if let Some(ref cb) = on_toggle {
                        cb();
                    }
                });
            }
        }

        // The body shares the chevron's left edge: the header's horizontal
        // padding exists for its hover and focus shapes, not for layout.
        // Putting `body_gap` as top padding inside the collapsible drawer lets
        // the gap grow and shrink with the body instead of leaving dead space
        // beneath a collapsed header. Wrap the caller's view in its own
        // container so padding never overwrites a body's own padding or gets
        // stripped on `patch_subtree` when the body is a bare `component(...)`.
        let body = View::new()
            .style(
                Style::new()
                    .column()
                    .width_percent(100.0)
                    .gap(Space::Px(0.0))
                    .padding_top(Space::Px(tc.body_gap * density))
                    .padding_inline_start(Space::Px(tc.header_padding_h * density)),
            )
            .child((self.body)());
        let drawer = collapsible(is_open, body).key(body_key).build();

        View::new()
            .key(group_key)
            .style(Style::new().column().gap(Space::Px(0.0)))
            .children(vec![header, drawer])
    }
}

impl From<DisclosureGroup> for View {
    fn from(group: DisclosureGroup) -> Self {
        group.build()
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a disclosure group bound to an open/closed signal.
///
/// Clicking the header, or pressing Enter or Space while it has focus,
/// flips the signal and springs the body smoothly between collapsed and open.
///
/// # Example
///
/// ```ignore
/// use lumina::Signal;
/// use lumina_ui::widgets::disclosure_group;
///
/// let open = Signal::new(true);
/// let view = disclosure_group("Shape Styling", &open, || styling_fields())
///     .build();
/// ```
pub fn disclosure_group(
    title: &str,
    expanded: &Signal<bool>,
    body: impl FnOnce() -> View + 'static,
) -> DisclosureGroup {
    // A tracked read: the reactive scope building this group must rebuild
    // when the header toggles the signal.
    let mut group = DisclosureGroup::new(title, expanded.get(), body);
    group.expanded_signal = Some(expanded.clone());
    group
}

/// Creates a disclosure group whose open state is owned externally.
///
/// Clicking the header, or pressing Enter or Space while it has focus,
/// invokes `on_toggle`. Use this when open state lives in a shared collection
/// (such as a `HashSet` of section keys) or is derived from another condition
/// (such as forcing sections open during a search).
pub fn disclosure_group_controlled(
    title: &str,
    expanded: bool,
    on_toggle: impl Fn() + 'static,
    body: impl FnOnce() -> View + 'static,
) -> DisclosureGroup {
    let mut group = DisclosureGroup::new(title, expanded, body);
    group.on_toggle = Some(Box::new(on_toggle));
    group
}

/// Creates a disclosure group with a fixed state and no interaction.
///
/// Use for visual tests and previews.
pub fn disclosure_group_static(
    title: &str,
    expanded: bool,
    body: impl FnOnce() -> View + 'static,
) -> DisclosureGroup {
    DisclosureGroup::new(title, expanded, body)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{FrostedTheme, ObsidianTheme};
    use crate::widgets::focus::tests::focus_ring;
    use std::cell::Cell;
    use std::rc::Rc;

    fn body() -> View {
        View::new().text("Body")
    }

    #[test]
    fn collapsed_group_keeps_header_and_collapsed_drawer() {
        let view = disclosure_group_static("Advanced", false, body).build();
        let children = view.child_views();
        assert_eq!(children.len(), 2);
        assert_eq!(children[0].a11y().role, Role::DisclosureTriangle);
        assert_eq!(children[0].a11y().label.as_deref(), Some("Advanced"));
        assert_eq!(children[0].a11y().expanded, Some(false));
        assert!(children[1].a11y().hidden);
        let drawer_id = children[1].id();
        let tree = lumina::ViewTree::new(view).expect("tree");
        assert!(tree.get_style(drawer_id).expect("drawer style").inert);
    }

    #[test]
    fn expanded_group_wraps_header_and_visible_drawer() {
        let view = disclosure_group_static("Advanced", true, body).build();
        let children = view.child_views();
        assert_eq!(children.len(), 2);
        assert_eq!(children[0].a11y().role, Role::DisclosureTriangle);
        assert_eq!(children[0].a11y().expanded, Some(true));
        assert!(!children[1].a11y().hidden);
        let drawer_id = children[1].id();
        let tree = lumina::ViewTree::new(view).expect("tree");
        assert!(!tree.get_style(drawer_id).expect("drawer style").inert);
    }

    #[test]
    fn opening_and_closing_spring_height_and_rotate_chevron() {
        use lumina::{InteractionContext, Rect, ViewTree};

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
                (0.0, 0.0)
            }
        }

        const DT: f32 = 1.0 / 60.0;
        let build_scene = |open: bool| {
            crate::widgets::reset_widget_keys();
            View::new()
                .style(
                    Style::new()
                        .column()
                        .gap(Space::Px(0.0))
                        .width(320.0)
                        .height(400.0),
                )
                .children(vec![
                    disclosure_group_static("Section", open, || {
                        View::new()
                            .key("section-content")
                            .style(Style::new().width_percent(100.0).height(100.0))
                    })
                    .key("sec")
                    .build(),
                    View::new()
                        .key("below")
                        .style(Style::new().width_percent(100.0).height(32.0)),
                ])
        };

        let bounds = |tree: &ViewTree, key: &str| -> Rect { tree.view_by_key(key).expect(key).1 };

        let mut ctx = InteractionContext::new();
        let mut tree = ViewTree::new(build_scene(false)).expect("tree");
        ctx.layout_frame(&mut tree, 320.0, 400.0, DT, &mut NoText)
            .expect("layout");
        crate::run_post_build(&mut ctx);
        ctx.init_animations_from_tree(&tree, lumina::Transition::SMOOTH);
        ctx.settle_animations();

        let header_h = bounds(&tree, "sec::header").height;
        assert_eq!(bounds(&tree, "sec::body").height, 0.0);
        assert!((bounds(&tree, "below").y - header_h).abs() < 0.01);

        let chevron_progress = |ctx: &InteractionContext| -> f32 {
            ctx.get_animation("sec::chevron")
                .expect("chevron animation")
                .selected()
                .position()
        };
        assert!(chevron_progress(&ctx).abs() < 0.01);

        // Open: height springs from 0 toward natural height, sibling moves in lockstep,
        // and chevron rotates smoothly toward 90°.
        tree.set_root(build_scene(true)).expect("open");
        ctx.layout_frame(&mut tree, 320.0, 400.0, DT, &mut NoText)
            .expect("open frame");
        crate::run_post_build(&mut ctx);
        ctx.update_animations(DT);

        assert!(tree.has_animating_sizes());
        let open_mid = bounds(&tree, "sec::body").height;
        assert!(
            open_mid > 0.0 && open_mid < 100.0,
            "expected mid-flight opening height, got {open_mid}"
        );
        assert!(
            (bounds(&tree, "below").y - (header_h + open_mid)).abs() < 0.5,
            "sibling must stay flush below animating disclosure body"
        );
        let mid_rot = chevron_progress(&ctx);
        assert!(
            mid_rot > 0.0 && mid_rot < 1.0,
            "expected mid-flight chevron rotation spring, got {mid_rot}"
        );

        // Settle open.
        for _ in 0..300 {
            ctx.layout_frame(&mut tree, 320.0, 400.0, DT, &mut NoText)
                .expect("settle open");
            let anim = ctx.update_animations(DT);
            if !tree.has_animating_sizes() && !anim {
                break;
            }
        }
        assert!(!tree.has_animating_sizes());
        let open_full = bounds(&tree, "sec::body").height;
        assert!(
            open_full >= 100.0,
            "expected full body + gap, got {open_full}"
        );
        assert!(
            (chevron_progress(&ctx) - 1.0).abs() < 0.01,
            "settled open chevron spring must reach 1.0"
        );

        // Close: height springs back down while inner content keeps natural height.
        tree.set_root(build_scene(false)).expect("close");
        ctx.layout_frame(&mut tree, 320.0, 400.0, DT, &mut NoText)
            .expect("close frame");
        assert!(tree.has_animating_sizes());
        let close_mid = bounds(&tree, "sec::body").height;
        assert!(
            close_mid > 0.0 && close_mid < open_full,
            "expected mid-flight closing height, got {close_mid}"
        );
        assert_eq!(bounds(&tree, "section-content").height, 100.0);
    }

    #[test]
    fn interactive_group_reads_its_signal() {
        let open = Signal::new(true);
        let view = disclosure_group("Advanced", &open, body).build();
        assert_eq!(view.child_views()[0].a11y().expanded, Some(true));

        open.set(false);
        let view = disclosure_group("Advanced", &open, body).build();
        assert_eq!(view.child_views()[0].a11y().expanded, Some(false));
    }

    #[test]
    fn disabled_header_reports_disabled() {
        let open = Signal::new(false);
        let view = disclosure_group("Advanced", &open, body)
            .disabled(true)
            .build();
        assert!(view.child_views()[0].a11y().disabled);
    }

    /// A static `.focused(true)` draws the ring live focus draws: the
    /// header's own outline.
    #[test]
    fn focused_rings_the_header_as_live_focus_does() {
        let (header, ring) = focus_ring(
            disclosure_group_static("Advanced", false, body)
                .focused(true)
                .build(),
        );
        assert_eq!(
            (
                ring.position[0],
                ring.position[1],
                ring.size[0],
                ring.size[1]
            ),
            (header.x, header.y, header.width, header.height)
        );
    }

    #[test]
    fn disabled_suppresses_focus_indicator() {
        let view = disclosure_group_static("Advanced", false, body)
            .disabled(true)
            .focused(true)
            .build();
        let header_id = view.child_views()[0].id();
        assert_eq!(view.child_views()[0].child_views().len(), 2);
        let tree = lumina::ViewTree::new(view).expect("tree");
        assert_eq!(
            tree.get_style(header_id)
                .expect("header style")
                .outline_width_val(),
            0.0
        );
    }

    #[test]
    fn tab_focuses_the_header_and_space_or_enter_toggles_it() {
        use lumina::{InteractionContext, Key, KeyEvent, Modifiers, ViewTree};

        let open = Signal::new(false);
        let root = View::new()
            .style(Style::new().width(400.0).height(300.0))
            .child(disclosure_group("Advanced", &open, body).build());
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");
        let mut state = InteractionContext::new();

        tree.handle_key_event(&mut state, KeyEvent::down(Key::Tab, Modifiers::default()));
        assert!(state.focused().is_some(), "Tab must reach the header");

        tree.handle_key_event(&mut state, KeyEvent::down(Key::Space, Modifiers::default()));
        assert!(open.get_untracked(), "Space opens the group");

        tree.handle_key_event(&mut state, KeyEvent::down(Key::Enter, Modifiers::default()));
        assert!(!open.get_untracked(), "Enter closes it again");
    }

    #[test]
    fn disabled_header_is_not_focusable() {
        use lumina::{InteractionContext, Key, KeyEvent, Modifiers, ViewTree};

        let open = Signal::new(false);
        let root = View::new()
            .style(Style::new().width(400.0).height(300.0))
            .child(
                disclosure_group("Advanced", &open, body)
                    .disabled(true)
                    .build(),
            );
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");
        let mut state = InteractionContext::new();

        tree.handle_key_event(&mut state, KeyEvent::down(Key::Tab, Modifiers::default()));
        tree.handle_key_event(&mut state, KeyEvent::down(Key::Space, Modifiers::default()));
        assert!(!open.get_untracked());
    }

    #[test]
    fn theme_colors_differ_between_light_and_dark() {
        let light = DisclosureThemeColors::from_theme(&FrostedTheme::new());
        let dark = DisclosureThemeColors::from_theme(&ObsidianTheme::new());
        assert!(light.text.luminance() < dark.text.luminance());
    }

    #[test]
    fn converts_to_view() {
        let _view: View = disclosure_group_static("Advanced", true, body).into();
    }

    #[test]
    fn controlled_group_fires_on_toggle_on_click_and_keyboard() {
        use lumina::{
            InteractionContext, Key, KeyEvent, Modifiers, PointerEvent, PointerEventKind, ViewTree,
        };

        let toggles = Rc::new(Cell::new(0usize));
        let count_cb = toggles.clone();
        let root = View::new()
            .style(Style::new().width(400.0).height(300.0))
            .child(
                disclosure_group_controlled(
                    "Visual",
                    false,
                    move || count_cb.set(count_cb.get() + 1),
                    body,
                )
                .build(),
            );
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");
        let mut state = InteractionContext::new();

        // Keyboard focus + Space / Enter
        tree.handle_key_event(&mut state, KeyEvent::down(Key::Tab, Modifiers::default()));
        assert!(
            state.focused().is_some(),
            "Tab must reach controlled header"
        );
        tree.handle_key_event(&mut state, KeyEvent::down(Key::Space, Modifiers::default()));
        tree.handle_key_event(&mut state, KeyEvent::down(Key::Enter, Modifiers::default()));
        assert_eq!(toggles.get(), 2);

        // Pointer click on the header
        let mut header_bounds = None;
        tree.for_each_view(|v| {
            if v.a11y().role == Role::DisclosureTriangle {
                header_bounds = tree.get_bounds(v.id());
            }
        });
        let b = header_bounds.expect("header bounds");
        let pt = PointerEvent::new(b.x + 8.0, b.y + b.height / 2.0);
        tree.handle_pointer_event(&mut state, pt, PointerEventKind::Down);
        tree.handle_pointer_event(&mut state, pt, PointerEventKind::Up);
        assert_eq!(toggles.get(), 3);
    }

    #[test]
    fn disabled_controlled_group_suppresses_on_toggle() {
        use lumina::{InteractionContext, Key, KeyEvent, Modifiers, ViewTree};

        let toggles = Rc::new(Cell::new(0usize));
        let count_cb = toggles.clone();
        let root = View::new()
            .style(Style::new().width(400.0).height(300.0))
            .child(
                disclosure_group_controlled(
                    "Visual",
                    false,
                    move || count_cb.set(count_cb.get() + 1),
                    body,
                )
                .disabled(true)
                .build(),
            );
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");
        let mut state = InteractionContext::new();

        tree.handle_key_event(&mut state, KeyEvent::down(Key::Tab, Modifiers::default()));
        tree.handle_key_event(&mut state, KeyEvent::down(Key::Space, Modifiers::default()));
        assert_eq!(toggles.get(), 0);
    }

    #[test]
    fn trailing_view_sits_at_the_trailing_edge_of_the_header() {
        use lumina::ViewTree;

        let badge = View::new()
            .key("override-badge")
            .style(Style::new().width(24.0).height(16.0));
        let root = View::new()
            .style(Style::new().column().width(320.0).height(200.0))
            .child(
                disclosure_group_static("Visual", false, body)
                    .trailing(badge)
                    .build(),
            );
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(320.0, 200.0).expect("layout");

        let mut header_rect = None;
        tree.for_each_view(|v| {
            if v.a11y().role == Role::DisclosureTriangle {
                header_rect = tree.get_bounds(v.id());
            }
        });
        let header = header_rect.expect("header bounds");
        let badge_id = tree.find_view_by_key("override-badge").expect("badge");
        let badge_rect = tree.get_bounds(badge_id).expect("badge bounds");
        assert!(
            badge_rect.x > header.x + header.width * 0.5,
            "trailing view ({}) should sit past header midpoint ({})",
            badge_rect.x,
            header.x + header.width * 0.5
        );
        assert!(
            badge_rect.x + badge_rect.width <= header.x + header.width + 0.5,
            "trailing view must stay inside header bounds"
        );
    }

    #[test]
    fn component_body_preserves_padding_and_bounds_across_root_rebuild_and_patch_subtree() {
        use lumina::ViewTree;

        let count = Signal::new(0_i32);
        let build_root = {
            let count = count.clone();
            move || {
                crate::widgets::reset_widget_keys();
                let count = count.clone();
                View::new()
                    .style(Style::new().column().width(320.0).height(240.0))
                    .child(
                        disclosure_group_static("Details", true, move || {
                            let count = count.clone();
                            crate::component("dg-comp-body", move || {
                                let n = count.get();
                                View::new()
                                    .style(Style::new().width_percent(100.0).height(48.0))
                                    .text(format!("count={n}"))
                            })
                        })
                        .key("dg")
                        .build(),
                    )
            }
        };

        let mut tree = ViewTree::new(build_root()).expect("tree");
        crate::component::sync_components(&tree);
        tree.compute_layout(320.0, 240.0).expect("initial layout");

        let (_, header_bounds) = tree.view_by_key("dg::header").expect("header");
        let (_, initial_body) = tree.view_by_key("dg-comp-body").expect("component body");
        assert!(
            initial_body.x > 0.0,
            "body must receive inline-start padding, got x={}",
            initial_body.x
        );
        assert!(
            initial_body.y > header_bounds.y + header_bounds.height,
            "body must receive top gap padding below header, got y={} vs header bottom={}",
            initial_body.y,
            header_bounds.y + header_bounds.height
        );

        // Signal write triggers `patch_subtree` on `dg-comp-body` without rebuilding the root.
        count.set(1);
        let patched = crate::component::process_partial_updates(&mut tree, |k, e| {
            panic!("patch_subtree({k}) failed: {e}")
        });
        assert_eq!(patched, 1);
        tree.compute_layout(320.0, 240.0)
            .expect("post-patch layout");
        let (_, after_patch) = tree
            .view_by_key("dg-comp-body")
            .expect("component body after patch");
        assert_eq!(
            after_patch, initial_body,
            "patch_subtree must not strip disclosure_group body padding or shift bounds"
        );

        // A subsequent full root rebuild must produce identical bounds too.
        tree.set_root(build_root()).expect("root rebuild");
        crate::component::sync_components(&tree);
        tree.compute_layout(320.0, 240.0)
            .expect("post-root-rebuild layout");
        let (_, after_root_rebuild) = tree
            .view_by_key("dg-comp-body")
            .expect("component body after root rebuild");
        assert_eq!(
            after_root_rebuild, initial_body,
            "root rebuild and patch_subtree must produce identical component body bounds"
        );
    }
}
