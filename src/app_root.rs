//! The root the app runner lays out for an app's view.

use lumina::{Dimension, Direction, EventResult, Overflow, Signal, Style, View};

use crate::ScrollState;
use crate::theme::{ThemeContext, seed_theme_defaults};

/// The view the app runner lays out for an app whose build returns `view`.
///
/// Seeds the theme's text colour on the root and fills the window on any axis
/// the root left `Auto`. Without `scroll` (the runner's default), the root
/// fills the window directly; with `scroll` (an app built with `.scroll(true)`),
/// the root goes inside the window's scroll viewport, driven by that state.
///
/// Rendering a view anywhere but the runner — a test harness, a host that
/// owns its own loop — goes through this to draw what an app draws.
pub fn app_root(view: View, scroll: Option<&Signal<ScrollState>>) -> View {
    let theme = ThemeContext::current_theme();
    let text_color = theme.colors().text;
    let font_family = theme.font_family();
    // Which axes need help differs by mode: the scrollable wrapper stretches
    // width and must leave height content-driven, while an unwrapped root
    // fills both axes directly.
    //
    // Text colour and font family must sit on a non-component ancestor: when
    // `view` itself is a `component(...)` (such as a root `NavigationStack`),
    // the first `patch_subtree` replaces `view` with its closure's output and
    // would wipe anything attached to `view` directly.
    let root = match scroll {
        Some(scroll) => seed_theme_defaults(
            wrap_in_scroll_container(fill_auto_scroll_root(view), scroll),
            &*theme,
        ),
        None if crate::component::is_registered(&view) => View::new()
            .key("app-root-container")
            .style(
                Style::new()
                    .column()
                    .width_percent(100.0)
                    .height_percent(100.0)
                    .text_color(text_color)
                    .font_family(font_family),
            )
            .child(fill_auto_root_axes(view)),
        None => fill_auto_root_axes(seed_theme_defaults(view, &*theme)),
    };
    if crate::current_direction().is_rtl() {
        root.with_style(|s| {
            if s.direction.is_none() {
                s.direction(Direction::Rtl)
            } else {
                s
            }
        })
    } else {
        root
    }
}

/// Sizes the root view to fill the window on any axis the app left `Auto`.
///
/// An unsized root collapses to fit-content: layout still "works", the tree
/// just doesn't reach the window edges — a silent failure every windowed app
/// used to paper over with `.width_percent(100.0).height_percent(100.0)`.
/// The fill is per-axis and touches only `Auto`, so a root that sizes itself
/// (px or percent, on either axis) keeps that size.
///
/// This is the non-scrollable variant; roots headed into the scroll wrapper
/// go through [`fill_auto_scroll_root`] instead, because a definite height
/// would cap the scrollable extent at one screen.
fn fill_auto_root_axes(view: View) -> View {
    view.with_style(|mut s| {
        if matches!(s.width, Dimension::Auto) {
            s.width = Dimension::Percent(100.0);
        }
        if matches!(s.height, Dimension::Auto) {
            s.height = Dimension::Percent(100.0);
        }
        s
    })
}

/// Prepares the app root for the scrollable wrapper.
///
/// Inside the column-direction wrapper an `Auto` width already stretches to
/// the window (flex cross-axis stretch), and an `Auto` height must stay
/// content-driven so content taller than the window produces a scrollable
/// extent. The one gap is content *shorter* than the window: a pure-auto
/// root would stop above the bottom edge, so an `Auto` height gains
/// `min_height: 100%` — tall content still grows past it and scrolls.
fn fill_auto_scroll_root(view: View) -> View {
    view.with_style(|mut s| {
        if matches!(s.height, Dimension::Auto) && matches!(s.min_height, Dimension::Auto) {
            s.min_height = Dimension::Percent(100.0);
        }
        s
    })
}

/// Wraps the app root in the window's scroll viewport.
///
/// The viewport fills the window and clips overflow. The content wrapper
/// gets scroll offset applied after layout to enable smooth scrolling.
fn wrap_in_scroll_container(content: View, scroll: &Signal<ScrollState>) -> View {
    let scroll_signal = scroll.clone();

    // The viewport→content chain is column-direction on purpose: heights are
    // then flex MAIN-axis sizes, which taffy derives from content, so a tall
    // app root propagates its full extent up to the viewport's content size
    // (what `content_size_by_key` reports and scrolling runs on). In a row
    // chain, heights are cross-axis sizes and align-items stretch clamps
    // every level to the window — the scroll extent can never exceed one
    // screen. Widths are unaffected: the cross-axis stretch is exactly what
    // makes the content fill the window horizontally.
    View::new()
        .key("app-scroll-viewport")
        .style(
            Style::new()
                .column()
                .width_percent(100.0)
                .height_percent(100.0)
                .overflow(Overflow::Scroll),
        )
        .on_scroll(move |event| {
            let mut state = scroll_signal.get();

            // This viewport scrolls only vertically, so it must not claim a drag
            // it cannot apply. A horizontal-dominant event (trackpad swipe,
            // shift+wheel) belongs to a horizontal scroller or the pan waiting on
            // this edge; a vertical event pinned at its bound (or with nothing to
            // scroll) belongs to whatever is behind it. Everything else propagates
            // — which on the touch path is `ScrollDelivery::Declined`, keeping the
            // sequence for the waiting recognizer instead of starving it into a
            // scroll. `can_consume_vertical` is judged on the clamped offset, so a
            // rubber-band bounce is not mistaken for room.
            let vertical_intent = event.delta_y.abs() >= event.delta_x.abs();
            if !vertical_intent || !state.can_consume_vertical(event) {
                return EventResult::Propagate;
            }

            state.apply_event_vertical(event);
            scroll_signal.set(state);
            EventResult::Consume
        })
        .child({
            let mut style = Style::new().column().width_percent(100.0);
            style.min_height = Dimension::Percent(100.0);
            style.flex_shrink = 0.0;
            View::new()
                .key("app-scroll-content")
                .style(style)
                .child(content)
        })
}

#[cfg(test)]
mod root_fill_tests {
    use super::*;
    use lumina::ViewTree;

    fn bounds_of(tree: &ViewTree, key: &str) -> lumina::Rect {
        let (_, bounds) = tree.view_by_key(key).expect("view is registered by key");
        bounds
    }

    #[test]
    fn auto_sized_root_fills_the_window() {
        let child = View::new().style(Style::new().width(100.0).height(50.0));
        let root = fill_auto_root_axes(View::new().key("root").child(child));

        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(800.0, 600.0).expect("layout");

        let bounds = bounds_of(&tree, "root");
        assert_eq!(bounds.width, 800.0, "auto width fills the window");
        assert_eq!(bounds.height, 600.0, "auto height fills the window");
    }

    /// A raw text view with no colour of its own inherits the theme's text
    /// colour through the seeded root rather than the engine's black fallback.
    #[test]
    fn raw_text_under_the_root_inherits_the_theme_colour() {
        ThemeContext::ensure_current();
        let expected = ThemeContext::current_theme().colors().text;
        let caption = View::new().text("hello");
        let caption_id = caption.id();
        let root = app_root(View::new().key("root").child(caption), None);

        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(800.0, 600.0).expect("layout");
        let text = tree.generate_positioned_text(None);
        let caption = text
            .iter()
            .find(|t| t.view_id == caption_id)
            .expect("caption is positioned");
        assert_eq!(
            caption.color,
            [
                expected.linear_r(),
                expected.linear_g(),
                expected.linear_b(),
                expected.alpha()
            ],
            "raw text takes the theme text colour"
        );
    }

    /// A root that sets its own text colour keeps it.
    #[test]
    fn root_text_colour_is_left_alone() {
        ThemeContext::ensure_current();
        let caption = View::new().text("hello");
        let caption_id = caption.id();
        let root = app_root(
            View::new()
                .style(Style::new().text_color(lumina::Color::RED))
                .child(caption),
            None,
        );

        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(800.0, 600.0).expect("layout");
        let text = tree.generate_positioned_text(None);
        let caption = text
            .iter()
            .find(|t| t.view_id == caption_id)
            .expect("caption is positioned");
        assert_eq!(
            caption.color,
            [1.0, 0.0, 0.0, 1.0],
            "the root's own colour wins"
        );
    }

    /// Installs `ObsidianTheme` (dark background, light text) for the duration
    /// of a test and restores the default thread-local theme on drop.
    struct DarkThemeGuard;

    impl DarkThemeGuard {
        fn enter() -> (Self, lumina::Color) {
            use crate::theme::Theme;
            let dark = crate::theme::ObsidianTheme::new();
            let expected = dark.colors().text;
            ThemeContext::set_current(ThemeContext::new(dark.clone(), dark));
            (Self, expected)
        }
    }

    impl Drop for DarkThemeGuard {
        fn drop(&mut self) {
            ThemeContext::set_current(ThemeContext::system());
        }
    }

    /// Asserts that a root `component(...)` keeps inheriting the seeded theme
    /// text colour after an in-component signal triggers `patch_subtree`, in
    /// both scrollable and non-scrollable `app_root` modes.
    #[test]
    fn component_root_keeps_theme_text_colour_after_patch_subtree() {
        let (_guard, expected) = DarkThemeGuard::enter();
        assert_ne!(
            [
                expected.linear_r(),
                expected.linear_g(),
                expected.linear_b()
            ],
            [0.0, 0.0, 0.0],
            "dark theme text must not be black"
        );

        for (mode, use_scroll) in [("scrollable", true), ("non-scrollable", false)] {
            let count = Signal::new(0usize);
            let comp_key = format!("root-comp-{mode}");
            let count_for_build = count.clone();
            let comp = crate::component(comp_key.clone(), move || {
                let n = count_for_build.get();
                View::new().child(View::new().key("caption").text(format!("tick {n}")))
            });

            let scroll = Signal::new(ScrollState::new());
            let root = app_root(comp, use_scroll.then_some(&scroll));
            let mut tree = ViewTree::new(root).expect("tree");
            crate::sync_components(&tree);
            tree.compute_layout(800.0, 600.0).expect("initial layout");

            // Trigger an isolated subtree patch of the root component.
            count.set(1);
            let patched = crate::process_partial_updates(&mut tree, |k, e| {
                panic!("{mode}: patch_subtree({k}) failed: {e}");
            });
            assert_eq!(patched, 1, "{mode}: root component should patch in place");
            tree.compute_layout(800.0, 600.0).expect("patched layout");

            let (caption_id, _) = tree.view_by_key("caption").expect("caption present");
            let text = tree.generate_positioned_text(None);
            let caption = text
                .iter()
                .find(|t| t.view_id == caption_id)
                .expect("caption is positioned");
            assert_eq!(
                caption.color,
                [
                    expected.linear_r(),
                    expected.linear_g(),
                    expected.linear_b(),
                    expected.alpha()
                ],
                "{mode}: patched root component must still inherit theme text colour"
            );
        }
    }

    /// A root `NavigationStack` (whose screens are per-entry `component`s)
    /// keeps inheriting the dark theme's text colour after an in-screen signal
    /// patches the active screen.
    #[test]
    fn navigation_stack_root_keeps_theme_text_colour_after_screen_patch() {
        let (_guard, expected) = DarkThemeGuard::enter();
        let nav = crate::NavPath::new("Home");
        let checked = Signal::new(false);
        let checked_in_dest = checked.clone();
        let stack = crate::NavigationStack::new(&nav)
            .destination(move |_route, _scope| {
                let state = if checked_in_dest.get() { "on" } else { "off" };
                View::new().child(View::new().key("nav-label").text(state))
            })
            .build();

        let scroll = Signal::new(ScrollState::new());
        let mut tree = ViewTree::new(app_root(stack, Some(&scroll))).expect("tree");
        crate::sync_components(&tree);
        tree.compute_layout(800.0, 600.0).expect("initial layout");

        checked.set(true);
        let patched = crate::process_partial_updates(&mut tree, |k, e| {
            panic!("patch_subtree({k}) failed: {e}");
        });
        assert_eq!(patched, 1, "active screen component should patch");
        tree.compute_layout(800.0, 600.0).expect("patched layout");

        let (label_id, _) = tree.view_by_key("nav-label").expect("label present");
        let text = tree.generate_positioned_text(None);
        let entry = text
            .iter()
            .find(|t| t.view_id == label_id)
            .expect("label positioned");
        assert_eq!(
            entry.color,
            [
                expected.linear_r(),
                expected.linear_g(),
                expected.linear_b(),
                expected.alpha()
            ],
            "patched NavigationStack screen must inherit theme text colour"
        );
    }

    /// Even when wrapped by a seeded root container, a component that sets its
    /// own explicit text colour still overrides the theme default after patch.
    #[test]
    fn component_root_explicit_text_colour_wins_after_patch() {
        let (_guard, _) = DarkThemeGuard::enter();
        let tick = Signal::new(0usize);
        let tick_for_build = tick.clone();
        let comp = crate::component("colored-root-comp", move || {
            let n = tick_for_build.get();
            View::new()
                .style(Style::new().text_color(lumina::Color::RED))
                .child(View::new().key("red-caption").text(format!("red {n}")))
        });

        let mut tree = ViewTree::new(app_root(comp, None)).expect("tree");
        crate::sync_components(&tree);
        tree.compute_layout(800.0, 600.0).expect("initial layout");

        tick.set(1);
        let patched = crate::process_partial_updates(&mut tree, |k, e| {
            panic!("patch_subtree({k}) failed: {e}");
        });
        assert_eq!(patched, 1);
        tree.compute_layout(800.0, 600.0).expect("patched layout");

        let (caption_id, _) = tree.view_by_key("red-caption").expect("caption present");
        let text = tree.generate_positioned_text(None);
        let caption = text
            .iter()
            .find(|t| t.view_id == caption_id)
            .expect("caption positioned");
        assert_eq!(
            caption.color,
            [1.0, 0.0, 0.0, 1.0],
            "explicit text colour on root component must override seeded theme colour"
        );
    }

    #[test]
    fn explicitly_sized_axis_is_left_alone() {
        let root = fill_auto_root_axes(View::new().key("root").style(Style::new().width(300.0)));

        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(800.0, 600.0).expect("layout");

        let bounds = bounds_of(&tree, "root");
        assert_eq!(bounds.width, 300.0, "explicit width is respected");
        assert_eq!(bounds.height, 600.0, "the auto axis still fills");
    }

    /// Lays out an app root through the same path the build effect uses in
    /// scrollable mode: root-fill, then the scroll wrapper.
    fn layout_scrollable(app_root: View, w: f32, h: f32) -> ViewTree {
        let signal = Signal::new(ScrollState::new());
        let wrapped = wrap_in_scroll_container(fill_auto_scroll_root(app_root), &signal);
        let mut tree = ViewTree::new(wrapped).expect("tree");
        tree.compute_layout(w, h).expect("layout");
        tree
    }

    /// A view fading inside the app renders as one layer: the scroll
    /// viewport's clip rides the layer's composite instead of forcing every
    /// fade to premultiply per primitive.
    #[test]
    fn a_fade_under_the_scroll_viewport_renders_as_one_layer() {
        let card = View::new()
            .key("card")
            .style(
                Style::new()
                    .width(200.0)
                    .height(100.0)
                    .background(lumina::Color::RED),
            )
            .child(
                View::new().style(
                    Style::new()
                        .width(80.0)
                        .height(20.0)
                        .background(lumina::Color::WHITE),
                ),
            );
        let mut tree = layout_scrollable(View::new().key("root").child(card), 800.0, 600.0);
        assert!(tree.set_node_transform_by_key(
            "card",
            lumina::layout::NodeTransform {
                opacity: 0.5,
                ..Default::default()
            },
        ));

        let scene = tree.generate_clipped_scene(&lumina::layout::InteractionContext::new(), 0.0);
        let group = scene
            .quad_groups
            .iter()
            .find(|g| g.filter.as_ref().is_some_and(|f| f.is_fade()))
            .expect("the fading card renders in a fade region");
        assert_eq!(group.filter.as_ref().map(|f| f.opacity), Some(0.5));
        assert_eq!(group.quads.len(), 2, "the card and its child are one layer");
        let viewport = bounds_of(&tree, "app-scroll-viewport");
        assert_eq!(
            group.clip_rect,
            Some([viewport.x, viewport.y, viewport.width, viewport.height]),
            "the viewport's clip is the layer's"
        );
    }

    /// Content taller than the window: the viewport fills the window while
    /// its content size — what the runner reads via `content_size_by_key`
    /// to drive scrolling — reports the full overflowing extent, and the
    /// auto-width root still stretches to the window edge.
    #[test]
    fn scrollable_root_reports_overflowing_extent() {
        let app_root = View::new()
            .key("app-root")
            .style(Style::new().column())
            .child(View::new().style(Style::new().width(100.0).height(900.0)));
        let tree = layout_scrollable(app_root, 400.0, 600.0);

        let viewport = bounds_of(&tree, "app-scroll-viewport");
        assert_eq!(viewport.width, 400.0, "viewport fills the window width");
        assert_eq!(viewport.height, 600.0, "viewport fills the window height");

        let root = bounds_of(&tree, "app-root");
        assert_eq!(root.width, 400.0, "auto-width root stretches to the window");
        assert_eq!(root.height, 900.0, "root height stays content-driven");

        let (_, extent) = tree
            .content_size_by_key("app-scroll-viewport")
            .expect("viewport reports a content size");
        assert_eq!(
            extent, 900.0,
            "scrollable extent is the full content height"
        );
    }

    /// Content shorter than the window: the root's min-height fill keeps its
    /// background reaching the bottom edge, and the extent matches the
    /// window so scrolling never engages.
    #[test]
    fn scrollable_root_shorter_than_window_reaches_the_bottom() {
        let app_root = View::new()
            .key("app-root")
            .style(Style::new().column())
            .child(View::new().style(Style::new().width(100.0).height(100.0)));
        let tree = layout_scrollable(app_root, 400.0, 600.0);

        let root = bounds_of(&tree, "app-root");
        assert_eq!(root.width, 400.0, "root stretches to the window width");
        assert_eq!(root.height, 600.0, "root reaches the bottom edge");

        let (_, extent) = tree
            .content_size_by_key("app-scroll-viewport")
            .expect("viewport reports a content size");
        assert_eq!(extent, 600.0, "nothing to scroll");
    }

    /// Builds a tree through the real scroll wrapper with the content/viewport
    /// heights the runner would measure post-layout. `content_h > viewport_h`
    /// puts the wrapper in its "content overflows" state — the state in which
    /// the pre-fix handler consumed *every* event regardless of axis.
    fn scrollable_wrapper(content_h: f32, viewport_h: f32) -> (ViewTree, Signal<ScrollState>) {
        // Bounds the registry driver would push after layout.
        let mut seeded = ScrollState::new();
        seeded.set_bounds(0.0, 0.0, content_h, viewport_h);
        let signal = Signal::new(seeded);
        let app_root = View::new()
            .key("app-root")
            .style(Style::new().column())
            .child(View::new().style(Style::new().width_percent(100.0).height(content_h)));
        let wrapped = wrap_in_scroll_container(fill_auto_scroll_root(app_root), &signal);
        let mut tree = ViewTree::new(wrapped).expect("tree");
        tree.compute_layout(400.0, viewport_h).expect("layout");
        (tree, signal)
    }

    /// A horizontal scroll over a vertically-scrollable root is not claimed:
    /// the wrapper only ever applies vertical motion, so consuming a horizontal
    /// swipe would silently drop it. A shift+wheel (`delta_x` dominant with a
    /// residual `delta_y`) must not be misread as vertical either.
    #[test]
    fn a_horizontal_scroll_is_not_consumed_by_the_vertical_wrapper() {
        let (mut tree, signal) = scrollable_wrapper(900.0, 600.0);
        let mut ctx = lumina::InteractionContext::new();
        let before = signal.get().offset();

        let pure_horizontal = lumina::ScrollEvent::new(200.0, 300.0, -80.0, 0.0).with_precise(true);
        assert!(
            !tree.handle_scroll_event(&mut ctx, pure_horizontal),
            "a vertical-only viewport must propagate a horizontal scroll, not swallow it"
        );

        let shift_wheel = lumina::ScrollEvent::new(200.0, 300.0, -80.0, -20.0);
        assert!(
            !tree.handle_scroll_event(&mut ctx, shift_wheel),
            "a horizontal-dominant wheel is not vertical intent"
        );

        assert_eq!(
            signal.get().offset(),
            before,
            "and neither moves the vertical offset"
        );
    }

    /// Vertical scrolling still consumes and still moves the offset.
    #[test]
    fn a_vertical_scroll_still_consumes_and_moves_the_offset() {
        let (mut tree, signal) = scrollable_wrapper(900.0, 600.0);
        let mut ctx = lumina::InteractionContext::new();

        // A downward wheel: negative `delta_y` scrolls the content down, so the
        // offset advances from the top where there is room to travel.
        let event = lumina::ScrollEvent::new(200.0, 300.0, 0.0, -120.0).with_precise(true);
        assert!(
            tree.handle_scroll_event(&mut ctx, event),
            "a vertical scroll with room is consumed"
        );
        assert!(
            signal.get().offset() > 0.0,
            "and the offset advances, got {}",
            signal.get().offset()
        );
    }

    /// Pinned at the top, a further scroll-up has nowhere to go, so the wrapper
    /// propagates rather than claim it. This is the deliberate edge behaviour §2
    /// relies on: the touch tri-state reads it as `Declined` and keeps the
    /// sequence for a waiting pan / ancestor instead of stranding the drag.
    #[test]
    fn a_vertical_scroll_pinned_at_the_edge_propagates() {
        let (mut tree, signal) = scrollable_wrapper(900.0, 600.0);
        let mut ctx = lumina::InteractionContext::new();

        // At offset 0, a scroll *up* (positive `delta_y`) pushes past the top.
        let event = lumina::ScrollEvent::new(200.0, 300.0, 0.0, 120.0).with_precise(true);
        assert!(
            !tree.handle_scroll_event(&mut ctx, event),
            "a scroller pinned at its edge propagates"
        );
        assert_eq!(signal.get().offset(), 0.0, "and stays put");
    }

    /// Content shorter than the window: `max_scroll` is 0, so even a vertical
    /// wheel has no room. Guards the removed `content <= viewport` early return,
    /// now folded into `can_consume_vertical`.
    #[test]
    fn a_vertical_scroll_with_nothing_to_scroll_propagates() {
        let (mut tree, signal) = scrollable_wrapper(400.0, 600.0);
        let mut ctx = lumina::InteractionContext::new();

        let event = lumina::ScrollEvent::new(200.0, 300.0, 0.0, -120.0).with_precise(true);
        assert!(
            !tree.handle_scroll_event(&mut ctx, event),
            "nothing to scroll: propagate"
        );
        assert_eq!(signal.get().offset(), 0.0);
    }

    /// The behaviour the fix protects, at runtime shape: a non-edge horizontal
    /// pan under the wrapper claims a horizontal touch drag. It is *not*
    /// edge-filtered, so `13e1ece`'s edge exemption does not cover it — only the
    /// wrapper declining the horizontal offer keeps it from being starved into a
    /// vertical scroll. The lumina-side analog is
    /// `an_edge_pan_outranks_a_hungry_scroller_under_the_finger`, but that drives
    /// a stub scroller; this drives the real `wrap_in_scroll_container`.
    #[test]
    fn a_horizontal_pan_under_the_wrapper_claims_the_touch_drag() {
        use lumina::{InteractionContext, PanAxis, PanGesture, PanPhase};
        use std::sync::{Arc, Mutex};
        use winit::event::TouchPhase;

        let began = Arc::new(Mutex::new(false));
        let began_in = began.clone();

        let mut seeded = ScrollState::new();
        seeded.set_bounds(0.0, 0.0, 2000.0, 600.0);
        let signal = Signal::new(seeded);
        let app_root = View::new()
            .key("app-root")
            .style(Style::new().column().width_percent(100.0).height(2000.0))
            .on_pan(PanGesture::new(PanAxis::Horizontal), move |phase| {
                if matches!(phase, PanPhase::Begin { .. }) {
                    *began_in.lock().unwrap() = true;
                }
                EventResult::Consume
            });
        let wrapped = wrap_in_scroll_container(fill_auto_scroll_root(app_root), &signal);
        let mut tree = ViewTree::new(wrapped).expect("tree");
        tree.compute_layout(400.0, 600.0).expect("layout");

        let mut ctx = InteractionContext::new();
        // A real phone flick: the first move jumps past the 8 px touch slop
        // horizontally, so arbitration runs on a fully-formed horizontal drag.
        tree.handle_touch(&mut ctx, 1, TouchPhase::Started, 200.0, 300.0);
        tree.compute_layout(400.0, 600.0).expect("layout");
        tree.handle_touch(&mut ctx, 1, TouchPhase::Moved, 240.0, 304.0);

        assert!(
            *began.lock().unwrap(),
            "the wrapper is a vertical scroller; a horizontal drag must reach the \
             pan under it, not be swallowed as a vertical scroll"
        );
    }

    /// A list scroll view inside the runner's own wrapper, dragged by touch at
    /// runtime shape. Returns the tree, the list's scroll signal seeded at
    /// `list_offset` (of a 700 px range), and the page's.
    fn list_in_a_tall_page(
        list_offset: f32,
    ) -> (ViewTree, Signal<ScrollState>, Signal<ScrollState>) {
        let mut list_state = ScrollState::new();
        list_state.set_bounds(0.0, 0.0, 1000.0, 300.0);
        list_state.set_offset(list_offset);
        let list_signal = Signal::new(list_state);
        let list = crate::widgets::scroll_view(
            View::new().style(Style::new().width(400.0).height(1000.0)),
        )
        .scroll(&list_signal)
        .viewport_height(300.0)
        .content_height(1000.0)
        .build();

        let mut page_state = ScrollState::new();
        page_state.set_bounds(0.0, 0.0, 2000.0, 600.0);
        let page_signal = Signal::new(page_state);
        let app_root = View::new()
            .key("app-root")
            .style(Style::new().column().width_percent(100.0).height(2000.0))
            .child(list);
        let wrapped = wrap_in_scroll_container(fill_auto_scroll_root(app_root), &page_signal);
        let mut tree = ViewTree::new(wrapped).expect("tree");
        tree.compute_layout(400.0, 600.0).expect("layout");
        (tree, list_signal, page_signal)
    }

    /// A list already at its end hands a new drag to the page, as a browser
    /// page does under a pinned inner list.
    #[test]
    fn a_drag_on_a_list_at_its_end_scrolls_the_page() {
        use lumina::InteractionContext;
        use winit::event::TouchPhase;

        let (mut tree, list, page) = list_in_a_tall_page(700.0);
        let mut ctx = InteractionContext::new();

        // The finger moves up: the content would scroll down, past the list's end.
        tree.handle_touch(&mut ctx, 1, TouchPhase::Started, 200.0, 250.0);
        tree.handle_touch(&mut ctx, 1, TouchPhase::Moved, 200.0, 200.0);
        tree.handle_touch(&mut ctx, 1, TouchPhase::Moved, 200.0, 150.0);

        assert_eq!(list.get().offset(), 700.0, "the list is at its end");
        assert!(page.get().offset() > 0.0, "the page takes the drag");
    }

    /// A drag the list took stays with the list when it reaches its end: the
    /// page moves only on the next gesture.
    #[test]
    fn a_drag_that_runs_a_list_out_does_not_scroll_the_page() {
        use lumina::InteractionContext;
        use winit::event::TouchPhase;

        let (mut tree, list, page) = list_in_a_tall_page(690.0);
        let mut ctx = InteractionContext::new();

        tree.handle_touch(&mut ctx, 1, TouchPhase::Started, 200.0, 250.0);
        tree.handle_touch(&mut ctx, 1, TouchPhase::Moved, 200.0, 200.0);
        tree.handle_touch(&mut ctx, 1, TouchPhase::Moved, 200.0, 150.0);
        tree.handle_touch(&mut ctx, 1, TouchPhase::Moved, 200.0, 100.0);

        assert!(list.get().offset() > 690.0, "the list took the drag");
        assert_eq!(page.get().offset(), 0.0, "the page never moves mid-gesture");
    }

    /// A theme with a custom `font_family()` propagates to `Label` both at
    /// `app_root` and inside a nested `with_theme(...)` scope (bare or inside
    /// a container), while an explicit `Label::font_family(...)` still wins.
    #[test]
    fn label_inherits_theme_font_family_at_app_root_and_in_with_theme() {
        use std::rc::Rc;

        use crate::theme::{DefaultTheme, Theme, with_theme};

        #[derive(Clone)]
        struct CustomFontTheme {
            inner: DefaultTheme,
            family: &'static str,
        }

        impl Theme for CustomFontTheme {
            fn colors(&self) -> &crate::theme::ThemeColors {
                self.inner.colors()
            }
            fn spacing(&self) -> &crate::theme::SpacingScale {
                self.inner.spacing()
            }
            fn radii(&self) -> &crate::theme::RadiusScale {
                self.inner.radii()
            }
            fn timing(&self) -> &crate::theme::ThemeTiming {
                self.inner.timing()
            }
            fn focus_ring(&self) -> &crate::theme::FocusRingTheme {
                self.inner.focus_ring()
            }
            fn button(&self) -> &crate::theme::ButtonTheme {
                self.inner.button()
            }
            fn text_input(&self) -> &crate::theme::TextInputTheme {
                self.inner.text_input()
            }
            fn checkbox(&self) -> &crate::theme::CheckboxTheme {
                self.inner.checkbox()
            }
            fn slider(&self) -> &crate::theme::SliderTheme {
                self.inner.slider()
            }
            fn label(&self) -> &crate::theme::LabelTheme {
                self.inner.label()
            }
            fn panel(&self) -> &crate::theme::PanelTheme {
                self.inner.panel()
            }
            fn list(&self) -> &crate::theme::ListTheme {
                self.inner.list()
            }
            fn select(&self) -> &crate::theme::SelectTheme {
                self.inner.select()
            }
            fn scroll_view(&self) -> &crate::theme::ScrollViewTheme {
                self.inner.scroll_view()
            }
            fn tabs(&self) -> &crate::theme::TabsTheme {
                self.inner.tabs()
            }
            fn menu(&self) -> &crate::theme::MenuTheme {
                self.inner.menu()
            }
            fn menu_bar(&self) -> &crate::theme::MenuBarTheme {
                self.inner.menu_bar()
            }
            fn toast(&self) -> &crate::theme::ToastTheme {
                self.inner.toast()
            }
            fn toggle(&self) -> &crate::theme::ToggleTheme {
                self.inner.toggle()
            }
            fn radio(&self) -> &crate::theme::RadioTheme {
                self.inner.radio()
            }
            fn progress(&self) -> &crate::theme::ProgressTheme {
                self.inner.progress()
            }
            fn split_view(&self) -> &crate::theme::SplitViewTheme {
                self.inner.split_view()
            }
            fn table(&self) -> &crate::theme::TableTheme {
                self.inner.table()
            }
            fn icon_button(&self) -> &crate::theme::IconButtonMetrics {
                self.inner.icon_button()
            }
            fn font_family(&self) -> &str {
                self.family
            }
        }

        let georgia = CustomFontTheme {
            inner: DefaultTheme::new(),
            family: "Georgia",
        };
        let courier = CustomFontTheme {
            inner: DefaultTheme::new(),
            family: "Courier New",
        };

        ThemeContext::set_current(ThemeContext::new(georgia.clone(), georgia));

        let root_lbl = crate::label("At root").build();
        let root_lbl_id = root_lbl.id();

        let courier_rc: Rc<dyn Theme> = Rc::new(courier);
        let (scoped_lbl_id, scoped_btn_id, bare_lbl_id, explicit_lbl_id, scoped_subtree) =
            with_theme(Rc::clone(&courier_rc), || {
                let scoped_lbl = crate::label("Scoped in stack").build();
                let scoped_lbl_id = scoped_lbl.id();
                let scoped_btn = crate::widgets::button("Scoped btn").build();
                let scoped_btn_id = scoped_btn.id();
                let explicit_lbl = crate::label("Explicit")
                    .font_family("JetBrains Mono")
                    .build();
                let explicit_lbl_id = explicit_lbl.id();
                let stack = crate::vstack([scoped_lbl, scoped_btn, explicit_lbl]).build();
                let bare_lbl = crate::label("Bare scoped").build();
                let bare_lbl_id = bare_lbl.id();
                let wrapper = View::new().child(stack).child(bare_lbl);
                (
                    scoped_lbl_id,
                    scoped_btn_id,
                    bare_lbl_id,
                    explicit_lbl_id,
                    wrapper,
                )
            });

        let root = app_root(View::new().child(root_lbl).child(scoped_subtree), None);
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(800.0, 600.0).expect("layout");
        let texts = tree.generate_positioned_text(None);

        let family_of = |id| {
            texts
                .iter()
                .find(|t| t.view_id == id)
                .expect("text positioned")
                .font_family
                .clone()
        };

        assert_eq!(family_of(root_lbl_id).as_deref(), Some("Georgia"));
        assert_eq!(family_of(scoped_lbl_id).as_deref(), Some("Courier New"));
        assert_eq!(family_of(scoped_btn_id).as_deref(), Some("Courier New"));
        assert_eq!(family_of(bare_lbl_id).as_deref(), Some("Courier New"));
        assert_eq!(
            family_of(explicit_lbl_id).as_deref(),
            Some("JetBrains Mono")
        );

        ThemeContext::set_current(ThemeContext::system());
    }
}
