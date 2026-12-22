//! End-to-end GPU composition seam integration tests.
//!
//! Each test drives the full `lumina-ui` + `lumina` app-runner pipeline
//! (`app_root` → `StandardResolver` → `InteractionContext::layout_frame` →
//! `run_post_build` → `sync_components` → `HeadlessFrame::animated_view_tree`)
//! across multi-screen navigations, modal exits, scroll caching, rounded
//! ancestors, and 2× HiDPI scaling so interactions between subsystems are
//! locked in directly rather than only tested in isolation.
//!
//! Run locally with:
//! ```sh
//! cargo test --features testing --test composition_seams
//! ```

use std::sync::{Mutex, MutexGuard};

use lumina::backend::headless::{HeadlessConfig, HeadlessContext};
use lumina::layout::ViewTree;
use lumina::{AlignItems, Color, Dimension, Overflow, Radius, Signal, Space, Style, View};
use lumina_ui::overlay::StandardResolver;
use lumina_ui::theme::{FrostedTheme, ObsidianTheme, ThemeContext};
use lumina_ui::{
    BadgeVariant, ButtonVariant, NavPath, NavTransition, NavigationStack, PanelVariant, PresentExt,
    Presentation, TextFieldState, app_root, badge, button, chip, hstack, label, panel,
    run_post_build, scroll_view, sync_components, text_input, toggle, vstack,
};

const DT: f32 = 1.0 / 60.0;

/// Serializes tests that mutate process-global `ThemeContext` / `dark_mode`
/// so `cargo test --features testing --test composition_seams` is race-free
/// even under default multi-threaded test execution.
static THEME_LOCK: Mutex<()> = Mutex::new(());

fn lock_theme() -> MutexGuard<'static, ()> {
    THEME_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn make_context(logical_w: u32, logical_h: u32, scale: f32, dark: bool) -> HeadlessContext {
    let pw = (logical_w as f32 * scale).round() as u32;
    let ph = (logical_h as f32 * scale).round() as u32;
    let config = HeadlessConfig::new(pw, ph)
        .with_text()
        .bundled_fonts_only()
        .format(wgpu::TextureFormat::Rgba8Unorm);
    let mut ctx = pollster::block_on(HeadlessContext::new(config)).expect("headless context");
    ctx.set_scale_factor(scale);

    let theme_ctx = if dark {
        ThemeContext::from_boxed(
            Box::new(ObsidianTheme::new()),
            Box::new(ObsidianTheme::new()),
        )
    } else {
        ThemeContext::from_boxed(Box::new(FrostedTheme::new()), Box::new(FrostedTheme::new()))
    };
    ThemeContext::set_current(theme_ctx);
    let tokens = ThemeContext::current_theme_untracked().tokens();
    ctx.set_design_tokens(tokens);
    ctx
}

fn install_tree(ctx: &mut HeadlessContext, view: View, logical_w: f32, logical_h: f32) -> ViewTree {
    let mut tree = ViewTree::new(app_root(view, None)).expect("view tree");
    tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
    sync_components(&tree);
    step_frame(ctx, &mut tree, logical_w, logical_h, DT);
    tree
}

fn rebuild_tree(
    ctx: &mut HeadlessContext,
    tree: &mut ViewTree,
    view: View,
    logical_w: f32,
    logical_h: f32,
) {
    tree.set_root(app_root(view, None)).expect("set_root");
    sync_components(tree);
    step_frame(ctx, tree, logical_w, logical_h, DT);
}

/// Mirrors one tick of `AppRunner`: advances springs, runs `layout_frame`,
/// drains `post_build` callbacks, and syncs screen-transition snapshot springs.
fn step_frame(
    ctx: &mut HeadlessContext,
    tree: &mut ViewTree,
    logical_w: f32,
    logical_h: f32,
    dt: f32,
) {
    tree.update_overlay_animations(dt);
    tree.update_screen_transition(dt);
    tree.update_shared_transition(dt);
    ctx.interaction_state_mut().update_animations(dt);
    ctx.layout_view_tree(tree, logical_w, logical_h, dt)
        .expect("layout_view_tree");
    run_post_build(ctx.interaction_state_mut());
    if let Some(st) = tree.screen_transition() {
        let ambient = tree.design_tokens().motion.transition();
        ctx.interaction_state_mut()
            .init_animations_from_tree(&st.outgoing, ambient);
        ctx.interaction_state_mut()
            .init_animations_from_tree(&st.incoming, ambient);
    }
}

fn settle_navigation<F>(
    ctx: &mut HeadlessContext,
    tree: &mut ViewTree,
    build: &F,
    logical_w: f32,
    logical_h: f32,
) where
    F: Fn() -> View,
{
    for _ in 0..300 {
        step_frame(ctx, tree, logical_w, logical_h, DT);
        if tree
            .screen_transition()
            .is_none_or(lumina::layout::ScreenTransition::is_completed)
        {
            break;
        }
    }
    // One extra frame lets `StandardResolver` flip `reg.completed`, then the
    // rebuild drops the registration and clears the engine slot.
    step_frame(ctx, tree, logical_w, logical_h, DT);
    rebuild_tree(ctx, tree, build(), logical_w, logical_h);
    assert!(
        tree.screen_transition().is_none(),
        "screen transition must clear after handoff rebuild"
    );
}

fn render(ctx: &mut HeadlessContext, tree: &ViewTree, clear: Color) -> Vec<u8> {
    let wgpu_clear = wgpu::Color {
        r: f64::from(clear.linear_r()),
        g: f64::from(clear.linear_g()),
        b: f64::from(clear.linear_b()),
        a: f64::from(clear.alpha()),
    };
    ctx.frame(wgpu_clear)
        .animated_view_tree(tree)
        .render()
        .expect("render view tree")
}

fn pixel(buf: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let idx = ((y * width + x) * 4) as usize;
    [buf[idx], buf[idx + 1], buf[idx + 2], buf[idx + 3]]
}

fn mean_abs_diff_rect(a: &[u8], b: &[u8], width: u32, x0: u32, y0: u32, x1: u32, y1: u32) -> f32 {
    let mut sum = 0u64;
    let mut count = 0u64;
    for y in y0..y1 {
        for x in x0..x1 {
            let pa = pixel(a, width, x, y);
            let pb = pixel(b, width, x, y);
            for c in 0..3 {
                sum += u64::from(pa[c].abs_diff(pb[c]));
            }
            count += 3;
        }
    }
    sum as f32 / count.max(1) as f32
}

/// Seam 1: Closing a modal whose root panel uses a backdrop-blur material
/// (`PanelVariant::Elevated`) must fade the blurred glass in lockstep with the
/// modal's exit spring instead of leaving a 100%-opaque blur slab until removal.
#[test]
fn modal_backdrop_blur_fades_in_lockstep_with_close_spring() {
    let _guard = lock_theme();
    const W: u32 = 520;
    const H: u32 = 360;
    let clear = Color::rgb(18, 20, 26);
    let mut ctx = make_context(W, H, 1.0, false);
    let visible = Signal::new(false);

    let build = {
        let visible = visible.clone();
        move || {
            // High-contrast striped background so backdrop blur produces a large,
            // easily measurable difference from the sharp scene.
            let stripes: Vec<View> = (0..12)
                .map(|i| {
                    let bg = if i % 2 == 0 {
                        Color::rgb(235, 240, 250)
                    } else {
                        Color::rgb(25, 32, 48)
                    };
                    View::new().style(
                        Style::new()
                            .width_percent(100.0)
                            .height(30.0)
                            .background(bg),
                    )
                })
                .collect();
            let base = View::new()
                .style(Style::new().column().fill())
                .children(stripes);
            base.present(
                &visible,
                Presentation::Modal {
                    max_width: Some(300.0),
                    max_height: None,
                },
                || {
                    panel()
                        .variant(PanelVariant::Elevated)
                        .build(vec![
                            vstack([
                                label("New Task").title().build(),
                                label("Modal content").build(),
                            ])
                            .gap(Space::Md)
                            .padding(Space::Lg)
                            .build(),
                        ])
                        .with_style(|s| s.width(280.0).height(160.0))
                },
            )
        }
    };

    let mut tree = install_tree(&mut ctx, build(), W as f32, H as f32);
    let plain = render(&mut ctx, &tree, clear);

    // Open the modal and settle its enter spring.
    visible.set(true);
    rebuild_tree(&mut ctx, &mut tree, build(), W as f32, H as f32);
    for _ in 0..120 {
        step_frame(&mut ctx, &mut tree, W as f32, H as f32, DT);
    }
    let open = render(&mut ctx, &tree, clear);

    // Interior of the centered modal (away from rounded edges).
    let open_delta = mean_abs_diff_rect(&plain, &open, W, 160, 120, 360, 240);
    assert!(
        open_delta > 25.0,
        "sanity: open frosted modal must visibly alter the striped background (delta={open_delta:.2})"
    );

    // Close the modal and advance until its exit spring is nearly faded out
    // (where a non-fading blur slab used to linger at full opacity).
    visible.set(false);
    rebuild_tree(&mut ctx, &mut tree, build(), W as f32, H as f32);
    let mut mid_close_frame = None;
    for _ in 0..120 {
        step_frame(&mut ctx, &mut tree, W as f32, H as f32, DT);
        if let Some(layer) = tree.overlays().find(|o| o.is_closing)
            && layer.animation_progress > 0.05
            && layer.animation_progress < 0.25
        {
            mid_close_frame = Some((layer.animation_progress, render(&mut ctx, &tree, clear)));
            break;
        }
    }
    let (progress, mid_close) =
        mid_close_frame.expect("closing modal must pass through low-opacity fade window");
    let mid_delta = mean_abs_diff_rect(&plain, &mid_close, W, 160, 120, 360, 240);
    assert!(
        mid_delta < open_delta * 0.45,
        "at exit progress {progress:.3}, modal blur must fade with opacity \
         (mid_delta={mid_delta:.2} vs open_delta={open_delta:.2})"
    );

    // Finish closing and verify exact return to plain scene.
    for _ in 0..180 {
        step_frame(&mut ctx, &mut tree, W as f32, H as f32, DT);
    }
    let closed = render(&mut ctx, &tree, clear);
    let closed_delta = mean_abs_diff_rect(&plain, &closed, W, 0, 0, W, H);
    assert!(
        closed_delta < 0.01,
        "fully closed modal must leave plain scene untouched (delta={closed_delta:.4})"
    );
}

/// Seam 2: Switching from a screen with a populated unprefixed `ScrollView`
/// (`Dashboard`) to a screen with an empty unprefixed `ScrollView` (`Tasks`)
/// must never blit the previous screen's cached scroll RTT into the empty page.
#[test]
fn scroll_view_switching_from_populated_to_empty_screen_never_bleeds_rtt() {
    let _guard = lock_theme();
    const W: u32 = 480;
    const H: u32 = 320;
    let clear = Color::rgb(20, 22, 28);
    let mut ctx = make_context(W, H, 1.0, false);

    #[derive(Clone, PartialEq)]
    enum Route {
        Dashboard,
        Tasks,
        Settings,
    }

    let nav = NavPath::new(Route::Dashboard);
    let build = {
        let nav = nav.clone();
        move || {
            NavigationStack::new(&nav)
                .clip_to_bounds(true)
                .destination(|route, _| match route {
                    Route::Dashboard => scroll_view(
                        vstack([View::new().style(
                            Style::new()
                                .width(360.0)
                                .height(220.0)
                                .background(Color::rgb(230, 35, 35)),
                        )])
                        .padding(Space::Lg)
                        .build(),
                    )
                    .build(),
                    Route::Tasks => {
                        scroll_view(View::new().style(Style::new().column().width_percent(100.0)))
                            .build()
                    }
                    Route::Settings => scroll_view(
                        panel()
                            .variant(PanelVariant::Elevated)
                            .build(vec![label("Settings").build()])
                            .with_style(|s| s.width(260.0).height(120.0)),
                    )
                    .build(),
                })
                .build()
        }
    };

    let mut tree = install_tree(&mut ctx, build(), W as f32, H as f32);
    let dash_frame = render(&mut ctx, &tree, clear);
    let dash_center = pixel(&dash_frame, W, 160, 120);
    assert!(
        dash_center[0] > 200 && dash_center[1] < 80,
        "sanity: Dashboard scroll content must draw bright red, got {dash_center:?}"
    );

    // Dashboard -> Tasks (empty unprefixed ScrollView).
    nav.set_root_with_transition(Route::Tasks, NavTransition::Fade);
    rebuild_tree(&mut ctx, &mut tree, build(), W as f32, H as f32);
    settle_navigation(&mut ctx, &mut tree, &build, W as f32, H as f32);

    let tasks_first = render(&mut ctx, &tree, clear);
    let tasks_idle = render(&mut ctx, &tree, clear);
    for (tag, frame) in [("first", &tasks_first), ("idle", &tasks_idle)] {
        let p = pixel(frame, W, 160, 120);
        assert!(
            p[0] < 60 && p[1] < 60 && p[2] < 70,
            "Tasks ({tag}) must stay empty without Dashboard's red RTT bleeding in, got {p:?}"
        );
    }

    // Round-trip Tasks -> Settings -> Dashboard -> Tasks.
    for target in [Route::Settings, Route::Dashboard, Route::Tasks] {
        nav.set_root_with_transition(target, NavTransition::Fade);
        rebuild_tree(&mut ctx, &mut tree, build(), W as f32, H as f32);
        settle_navigation(&mut ctx, &mut tree, &build, W as f32, H as f32);
        let _ = render(&mut ctx, &tree, clear);
    }
    let final_tasks = render(&mut ctx, &tree, clear);
    let p = pixel(&final_tasks, W, 160, 120);
    assert!(
        p[0] < 60 && p[1] < 60 && p[2] < 70,
        "Tasks after round-trip must stay clean, got {p:?}"
    );
}

/// Seam 3: Repeated `NavigationStack` transitions between screens that place an
/// unselected chip (`Backend`) and a selected chip (`All`) at the same
/// positional widget index (`chip-1`) must never cross-fade from the prior
/// transition's snapshot state or freeze the wrong highlight in the snapshot RTT.
#[test]
fn repeated_nav_transitions_never_bleed_chip_style_transitions_or_freeze_stale_state() {
    let _guard = lock_theme();
    const W: u32 = 540;
    const H: u32 = 300;
    let clear = Color::rgb(18, 20, 26);
    let mut ctx = make_context(W, H, 1.0, true);

    #[derive(Clone, PartialEq)]
    enum Page {
        Dashboard,
        Tasks,
    }

    let filter = TextFieldState::new("");
    let nav = NavPath::new(Page::Dashboard);
    let build = {
        let nav = nav.clone();
        let filter = filter.clone();
        move || {
            NavigationStack::new(&nav)
                .clip_to_bounds(true)
                .destination({
                    let filter = filter.clone();
                    move |route, _| match route {
                        Page::Dashboard => View::new()
                            .style(
                                Style::new()
                                    .column()
                                    .fill()
                                    .padding(Space::Px(24.0))
                                    .gap(Space::Px(12.0)),
                            )
                            .child(chip("Design").selected(false).build())
                            .child(chip("Backend").selected(false).build()),
                        Page::Tasks => View::new()
                            .style(
                                Style::new()
                                    .column()
                                    .fill()
                                    .padding(Space::Px(24.0))
                                    .gap(Space::Px(12.0)),
                            )
                            .child(text_input(&filter).build())
                            .child(chip("All").selected(true).build()),
                    }
                })
                .build()
        }
    };

    let mut tree = install_tree(&mut ctx, build(), W as f32, H as f32);
    let _ = render(&mut ctx, &tree, clear);

    // Transition 1: Dashboard -> Tasks, settle.
    nav.push(Page::Tasks);
    rebuild_tree(&mut ctx, &mut tree, build(), W as f32, H as f32);
    settle_navigation(&mut ctx, &mut tree, &build, W as f32, H as f32);
    let settled_tasks = render(&mut ctx, &tree, clear);

    // Locate the bright blue pixels of the selected "All" chip on settled Tasks.
    let mut blue_coords = Vec::new();
    for y in 40..H {
        for x in 10..200 {
            let p = pixel(&settled_tasks, W, x, y);
            if p[2] > 180 && p[0] < 90 {
                blue_coords.push((x, y));
            }
        }
    }
    assert!(
        blue_coords.len() > 200,
        "sanity: settled Tasks must show the blue 'All' chip, found {} blue px",
        blue_coords.len()
    );

    // Transition 2: Tasks -> Dashboard (Fade). Mid-transition, Dashboard's
    // unselected "Backend" chip must NOT inherit blue from Tasks's "All".
    nav.set_root_with_transition(Page::Dashboard, NavTransition::Fade);
    rebuild_tree(&mut ctx, &mut tree, build(), W as f32, H as f32);
    for _ in 0..10 {
        step_frame(&mut ctx, &mut tree, W as f32, H as f32, DT);
    }
    let mid_dash = render(&mut ctx, &tree, clear);
    let mid_dash_slice = mid_dash.as_slice();
    let dash_blue_px = (40..140)
        .flat_map(|y| (10..200).map(move |x| pixel(mid_dash_slice, W, x, y)))
        .filter(|p| p[2] > 180 && p[0] < 90)
        .count();
    assert!(
        dash_blue_px < 40,
        "Dashboard mid-transition must not paint 'Backend' blue (found {dash_blue_px} blue px)"
    );
    settle_navigation(&mut ctx, &mut tree, &build, W as f32, H as f32);

    // Transition 3: Dashboard -> Tasks (SlidePush). On mid-slide frames, the
    // incoming "All" chip must ALREADY be painted bright blue inside the
    // sliding snapshot (not dark/unselected waiting for transition settle).
    nav.push(Page::Tasks);
    rebuild_tree(&mut ctx, &mut tree, build(), W as f32, H as f32);
    for _ in 0..8 {
        step_frame(&mut ctx, &mut tree, W as f32, H as f32, DT);
    }
    let mid_tasks = render(&mut ctx, &tree, clear);
    let mid_tasks_slice = mid_tasks.as_slice();
    let mid_blue_px = (40..H)
        .flat_map(|y| (0..W).map(move |x| pixel(mid_tasks_slice, W, x, y)))
        .filter(|p| p[2] > 180 && p[0] < 90)
        .count();
    assert!(
        mid_blue_px > 200,
        "incoming Tasks snapshot on transition 3 must paint 'All' blue immediately \
         (found only {mid_blue_px} blue px)"
    );
}

/// Seam 4a: A pane-scoped `NavigationStack::clip_to_bounds(true)` sitting flush
/// against a rounded bordered `overflow: Hidden` ancestor (like Builder Live
/// Preview's `preview-artboard`) must preserve the outer rounded corners during
/// both `Fade` and `SlidePush` transitions while keeping the inner split edge
/// against the sidebar crisp.
#[test]
fn subregion_nav_transition_in_rounded_frame_preserves_corners_during_slide_and_fade() {
    let _guard = lock_theme();
    const W: u32 = 520;
    const H: u32 = 340;
    const SCALE: f32 = 2.0;
    let pw = (W as f32 * SCALE) as u32;
    let canvas_bg = Color::rgb(30, 28, 26);
    let mut ctx = make_context(W, H, SCALE, false);

    #[derive(Clone, PartialEq)]
    enum Page {
        First,
        Second,
    }

    let nav = NavPath::new(Page::First);
    let build = {
        let nav = nav.clone();
        move || {
            let stack = NavigationStack::new(&nav)
                .clip_to_bounds(true)
                .destination(|route, _| {
                    let bg = match route {
                        Page::First => Color::rgb(235, 238, 244),
                        Page::Second => Color::rgb(245, 246, 250),
                    };
                    View::new()
                        .style(Style::new().column().fill().background(bg))
                        .child(label("Pane Content").build())
                })
                .build()
                .with_style(|mut s| {
                    s.width = Dimension::Percent(100.0);
                    s.height = Dimension::Percent(100.0);
                    s = s.flex_grow(1.0);
                    s
                });

            let sidebar = View::new().style(
                Style::new()
                    .width(120.0)
                    .height_percent(100.0)
                    .flex_shrink(0.0)
                    .background(Color::rgb(20, 90, 200)),
            );

            let frame = View::new()
                .style(
                    Style::new()
                        .row()
                        .width(420.0)
                        .height(260.0)
                        .corner_radius(Radius::Px(14.0))
                        .border(1.0, Color::rgb(90, 90, 95))
                        .overflow(Overflow::Hidden)
                        .background(Color::rgb(240, 242, 246)),
                )
                .child(sidebar)
                .child(stack);

            View::new()
                .style(
                    Style::new()
                        .width_percent(100.0)
                        .height_percent(100.0)
                        .padding_left(Space::Px(50.0))
                        .padding_top(Space::Px(40.0))
                        .background(canvas_bg),
                )
                .child(frame)
        }
    };

    let mut tree = install_tree(&mut ctx, build(), W as f32, H as f32);
    let _ = render(&mut ctx, &tree, canvas_bg);

    for (label_name, target, transition) in [
        ("SlidePush", Page::Second, NavTransition::SlidePush),
        ("Fade", Page::First, NavTransition::Fade),
    ] {
        nav.set_root_with_transition(target, transition);
        rebuild_tree(&mut ctx, &mut tree, build(), W as f32, H as f32);
        for _ in 0..8 {
            step_frame(&mut ctx, &mut tree, W as f32, H as f32, DT);
        }
        let mid = render(&mut ctx, &tree, canvas_bg);

        // Frame outer rect in logical px: x=[50, 470], y=[40, 300]
        // Physical px at 2×: x=[100, 940], y=[80, 600]
        // 3 physical px inside top-right & bottom-right corners is outside the
        // 28 physical px corner arc, so it must stay at dark canvas_bg.
        let tr = pixel(&mid, pw, 937, 83);
        let br = pixel(&mid, pw, 937, 597);
        assert!(
            tr[0] < 50 && tr[1] < 50 && tr[2] < 50,
            "{label_name}: top-right corner must stay clipped to dark canvas, got {tr:?}"
        );
        assert!(
            br[0] < 50 && br[1] < 50 && br[2] < 50,
            "{label_name}: bottom-right corner must stay clipped to dark canvas, got {br:?}"
        );

        // Sidebar interior (logical x=100 -> physical x=200, y=200) must stay
        // untouched blue (never covered by the sliding/fading pane).
        let sb = pixel(&mid, pw, 200, 200);
        assert!(
            sb[2] > 160 && sb[0] < 60,
            "{label_name}: sidebar must remain untouched by pane transition, got {sb:?}"
        );

        settle_navigation(&mut ctx, &mut tree, &build, W as f32, H as f32);
    }
}

/// Seam 4b: At 2× HiDPI, a settled pane-scoped transition snapshot must match
/// the live destination tree pixel-for-pixel across handoff — locking out the
/// `scale_factor = 1.0` snapshot rounding bug that shifted `.5` pt elements by
/// 1–2 physical pixels when the spring ended.
#[test]
fn hidpi_2x_subregion_transition_handoff_has_zero_layout_shift() {
    let _guard = lock_theme();
    const W: u32 = 560;
    const H: u32 = 380;
    const SCALE: f32 = 2.0;
    let pw = (W as f32 * SCALE) as u32;
    let ph = (H as f32 * SCALE) as u32;
    let canvas_bg = Color::rgb(28, 28, 32);
    let mut ctx = make_context(W, H, SCALE, false);

    #[derive(Clone, PartialEq)]
    enum Page {
        Home,
        Settings,
    }

    let email_digests = Signal::new(true);
    let mention_alerts = Signal::new(false);
    let nav = NavPath::new(Page::Home);
    let build = {
        let nav = nav.clone();
        let email_digests = email_digests.clone();
        let mention_alerts = mention_alerts.clone();
        move || {
            let email_digests = email_digests.clone();
            let mention_alerts = mention_alerts.clone();
            let stack = NavigationStack::new(&nav)
                .clip_to_bounds(true)
                .destination(move |route, _| match route {
                    Page::Home => View::new()
                        .style(
                            Style::new()
                                .column()
                                .fill()
                                .padding(Space::Px(16.0))
                                .background(Color::rgb(236, 238, 242)),
                        )
                        .child(label("Home").title().build()),
                    Page::Settings => View::new()
                        .style(
                            Style::new()
                                .column()
                                .fill()
                                .padding(Space::Px(15.0))
                                .gap(Space::Px(9.0))
                                .background(Color::rgb(236, 238, 242)),
                        )
                        .child(
                            hstack([
                                label("Settings").title().build(),
                                badge("Synced").variant(BadgeVariant::Success).build(),
                            ])
                            .gap(Space::Px(11.0))
                            .build()
                            .with_style(|s| s.align(AlignItems::Center)),
                        )
                        .child(panel().build(vec![
                                vstack([
                                    label("Appearance").build(),
                                    toggle(&email_digests, "Email digests").build(),
                                    toggle(&mention_alerts, "Mention alerts").build(),
                                ])
                                .gap(Space::Px(7.0))
                                .padding(Space::Px(11.0))
                                .build(),
                            ]))
                        .child(
                            hstack([
                                button("Cancel").variant(ButtonVariant::Ghost).build(),
                                button("Save").variant(ButtonVariant::Primary).build(),
                            ])
                            .gap(Space::Px(9.0))
                            .build(),
                        ),
                })
                .build()
                .with_style(|mut s| {
                    s.width = Dimension::Percent(100.0);
                    s.height = Dimension::Percent(100.0);
                    s = s.flex_grow(1.0);
                    s
                });

            let sidebar = View::new().style(
                Style::new()
                    .width(120.0)
                    .height_percent(100.0)
                    .flex_shrink(0.0)
                    .background(Color::rgb(248, 249, 251)),
            );

            let frame = View::new()
                .style(
                    Style::new()
                        .row()
                        .width(460.0)
                        .height(320.0)
                        .corner_radius(Radius::Px(10.0))
                        .border(1.0, Color::rgb(120, 120, 128))
                        .overflow(Overflow::Hidden)
                        .background(Color::rgb(236, 238, 242)),
                )
                .child(sidebar)
                .child(stack);

            View::new()
                .style(
                    Style::new()
                        .width_percent(100.0)
                        .height_percent(100.0)
                        .padding_left(Space::Px(50.0))
                        .padding_top(Space::Px(30.0))
                        .background(canvas_bg),
                )
                .child(frame)
        }
    };

    let mut tree = install_tree(&mut ctx, build(), W as f32, H as f32);
    let _ = render(&mut ctx, &tree, canvas_bg);

    nav.set_root_with_transition(Page::Settings, NavTransition::Fade);
    rebuild_tree(&mut ctx, &mut tree, build(), W as f32, H as f32);

    // Advance until the screen transition spring reaches `is_completed()`
    // (`progress = 1.0`) while the settled snapshot is STILL composited over
    // the hidden live screen — the exact frame immediately before handoff.
    for _ in 0..300 {
        step_frame(&mut ctx, &mut tree, W as f32, H as f32, DT);
        if tree
            .screen_transition()
            .is_some_and(lumina::layout::ScreenTransition::is_completed)
        {
            break;
        }
    }
    assert!(
        tree.screen_transition()
            .is_some_and(lumina::layout::ScreenTransition::is_completed),
        "transition must reach settled state before handoff capture"
    );
    let before_handoff = render(&mut ctx, &tree, canvas_bg);

    // Complete handoff to the live destination screen.
    step_frame(&mut ctx, &mut tree, W as f32, H as f32, DT);
    rebuild_tree(&mut ctx, &mut tree, build(), W as f32, H as f32);
    assert!(tree.screen_transition().is_none());
    let after_handoff = render(&mut ctx, &tree, canvas_bg);

    // Every pixel in the entire viewport (including rounded corners and `.5` pt
    // widgets/text) must agree across handoff without any 1-2 px jump.
    let mut shifted_pixels = 0usize;
    let mut max_diff = 0u8;
    for y in 0..ph {
        for x in 0..pw {
            let pa = pixel(&before_handoff, pw, x, y);
            let pb = pixel(&after_handoff, pw, x, y);
            let d = (0..3).map(|c| pa[c].abs_diff(pb[c])).max().unwrap_or(0);
            if d > max_diff {
                max_diff = d;
            }
            if d > 10 {
                shifted_pixels += 1;
            }
        }
    }
    assert_eq!(
        shifted_pixels, 0,
        "2× HiDPI handoff must produce zero shifted pixels (found {shifted_pixels}, max_diff={max_diff})"
    );
}
