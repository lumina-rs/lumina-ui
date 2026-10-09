//! Cost of a screen transition, measured on the real `widgets_demo` scene.
//!
//! A `ScreenTransition` composites two whole `ViewTree`s over the live main
//! tree, regenerating and re-rasterizing both every frame. Under a theme whose
//! surfaces carry backdrop blur that is three full renders of a blurred UI per
//! frame. This harness measures how much, so the snapshot work has a
//! before/after of record.
//!
//! Absolute numbers include a readback a windowed frame does not pay; the
//! ratios between the cases are the signal.
//!
//! ```sh
//! cargo test --release --features "testing,example-scenes" \
//!     --test bench_transition -- --nocapture
//! ```

#![cfg(all(feature = "testing", feature = "example-scenes"))]

mod golden;

use std::time::Instant;

use golden::WidgetTestHarness;
use lumina::Dropped;
use lumina::layout::{InteractionContext, ViewTree};
use lumina_ui::example_scenes::themes;
use lumina_ui::example_scenes::widgets_demo::{self, Route, WidgetsDemoState};
use lumina_ui::overlay::StandardResolver;

const W: u32 = 1024;
const H: u32 = 720;
const DT: f32 = 1.0 / 60.0;
const RENDERS: u32 = 20;

/// Theme indices into [`themes::THEME_NAMES`].
const FROSTED: usize = 1;
const GLASS: usize = themes::GLASS_THEME_INDEX;

/// Rebuilds the scene root and re-runs layout — the app runner's per-frame
/// pass, which is what discovers a route change and installs the transition.
fn relayout(
    harness: &mut WidgetTestHarness,
    tree: &mut ViewTree,
    state: &WidgetsDemoState,
    theme: usize,
) {
    tree.set_root(widgets_demo::scene(state, theme))
        .expect("set_root");
    harness.layout(tree).expect("layout");
    harness.context_mut().resolve_images(tree, 1.0);
}

/// A laid-out demo tree with the overlay resolver installed, sitting at the
/// gallery root.
fn settled_tree(harness: &mut WidgetTestHarness, theme: usize) -> (ViewTree, WidgetsDemoState) {
    let state = WidgetsDemoState::new();
    state.theme_choice.set(Some(theme));

    let mut tree = ViewTree::new(widgets_demo::scene(&state, theme)).expect("tree");
    tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
    harness.layout(&mut tree).expect("layout");
    harness.context_mut().resolve_images(&mut tree, 1.0);
    (tree, state)
}

/// Pushes a section route and ticks the shared spring to mid-slide.
fn drive_to_midflight(
    harness: &mut WidgetTestHarness,
    tree: &mut ViewTree,
    state: &WidgetsDemoState,
    theme: usize,
) {
    state.nav.push(Route::Section(0));
    relayout(harness, tree, state, theme);

    let progress = tree
        .screen_transition()
        .map(|t| t.progress)
        .expect("pushing a section must install a screen transition");
    assert_eq!(progress, 0.0, "a fresh push starts at progress 0");

    for _ in 0..3 {
        tree.update_screen_transition(DT);
        tree.update_shared_transition(DT);
    }
    let progress = tree.screen_transition().expect("running push").progress;
    assert!(
        (0.1..0.85).contains(&progress),
        "three 60Hz ticks should land mid-slide, got {progress}"
    );
}

/// Median-of-`RENDERS` milliseconds per rendered frame.
fn time_renders(harness: &mut WidgetTestHarness, tree: &ViewTree) -> f64 {
    // One warm render so atlas uploads and pipeline creation don't land in the
    // sample.
    harness.context_mut().allow_dropped(
        Dropped::TextInstance,
        "the text buffer grows only between frames, so the warm render's text past its \
         starting size is cut",
    );
    harness
        .context_mut()
        .render_clipped_view_tree(tree, wgpu::Color::BLACK)
        .expect("warm render");

    let mut samples = Vec::with_capacity(RENDERS as usize);
    for _ in 0..RENDERS {
        let start = Instant::now();
        harness
            .context_mut()
            .render_clipped_view_tree(tree, wgpu::Color::BLACK)
            .expect("render");
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    samples[samples.len() / 2]
}

fn case(theme: usize, name: &str) -> (f64, f64) {
    let mut harness = pollster::block_on(WidgetTestHarness::new(W, H)).expect("harness");
    let (mut tree, state) = settled_tree(&mut harness, theme);

    let settled = time_renders(&mut harness, &tree);

    drive_to_midflight(&mut harness, &mut tree, &state, theme);
    let midflight = time_renders(&mut harness, &tree);

    println!(
        "{name:<10} settled {settled:>6.2} ms   mid-flight {midflight:>6.2} ms   ratio {:.2}x",
        midflight / settled
    );
    (settled, midflight)
}

#[test]
fn transition_cost_frosted() {
    case(FROSTED, "Frosted");
}

#[test]
fn transition_cost_glass() {
    case(GLASS, "Glass");
}

/// The CPU half: how long the two screen-tree scene walks take, with no GPU
/// work at all. If this is small, the cost is GPU renders, not tree traversal.
#[test]
fn transition_cpu_scene_walk() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(W, H)).expect("harness");
    let (mut tree, state) = settled_tree(&mut harness, GLASS);
    drive_to_midflight(&mut harness, &mut tree, &state, GLASS);

    let transition = tree.screen_transition().expect("running push");
    let state_ctx = InteractionContext::new();
    let mut samples = Vec::with_capacity(RENDERS as usize);
    for _ in 0..RENDERS {
        let start = Instant::now();
        let (groups, text) = lumina::layout::collect_screen_transition_clipped(
            transition,
            &state_ctx,
            (W as f32, H as f32),
        );
        std::hint::black_box((groups, text));
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    println!(
        "CPU walk, both screen trees: {:.3} ms",
        samples[samples.len() / 2]
    );
}
