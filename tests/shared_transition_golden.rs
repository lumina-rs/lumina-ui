//! Golden image tests for shared-element (hero) transitions.
//!
//! The fixtures follow the render-fixture rule: both routes have opaque,
//! visibly different backgrounds and text-carrying heroes, so a frame that
//! silently dropped the morph (or certified an empty tree) cannot match.

#![cfg(feature = "testing")]

mod golden;

use std::collections::HashSet;

use golden::WidgetTestHarness;
use lumina::layout::ViewTree;
use lumina::{Color, View};
use lumina_ui::{Radius, Space, label, shared_transition};

const W: u32 = 420;
const H: u32 = 320;
const DT: f32 = 1.0 / 60.0;

/// The old route: a small rounded red card, top-left, on a dark slate page.
fn card_route() -> View {
    View::new()
        .with_style(|s| {
            s.background(Color::srgb(0.15, 0.14, 0.18))
                .width_percent(100.0)
                .height_percent(100.0)
                .column()
                .padding(Space::Px(20.0))
        })
        .child(
            View::new()
                .transition_id("hero")
                .with_style(|s| {
                    s.width(150.0)
                        .height(60.0)
                        .background(Color::srgb(0.80, 0.24, 0.26))
                        .corner_radius(Radius::Px(16.0))
                        .padding(Space::Px(12.0))
                })
                .child(label("Card").color(Color::WHITE).build()),
        )
}

/// The new route: a wide square-cornered blue header, lower down, on a dark
/// green page.
fn detail_route() -> View {
    View::new()
        .with_style(|s| {
            s.background(Color::srgb(0.10, 0.17, 0.14))
                .width_percent(100.0)
                .height_percent(100.0)
                .column()
                .gap(Space::Px(0.0))
        })
        .child(View::new().with_style(|s| s.height(110.0)))
        .child(
            View::new()
                .transition_id("hero")
                .with_style(|s| {
                    s.width(360.0)
                        .height(130.0)
                        .background(Color::srgb(0.18, 0.34, 0.78))
                        .padding(Space::Px(16.0))
                })
                .child(label("Detail").title().color(Color::WHITE).build()),
        )
}

/// Populates the scene-fragment cache — the state a live app is in after its
/// normal frame loop has rendered at least once (heroes must be cached
/// before arming, or their pair is skipped).
fn warm_fragment_cache(harness: &mut WidgetTestHarness, tree: &mut ViewTree) {
    let ctx = harness.context_mut();
    let _ = tree.generate_clipped_scene_with_cache(ctx.interaction_state(), 1.0, &HashSet::new());
}

/// Runs the card→detail rebuild up to the point where the morph is armed,
/// resolved, and its destination content bound — exactly the state the app
/// runner reaches one frame after `transition_group`.
fn begin_morph(harness: &mut WidgetTestHarness) -> ViewTree {
    let mut tree = harness.view_to_tree(card_route()).expect("card tree");
    warm_fragment_cache(harness, &mut tree);

    // The public consumer mapping: builder → engine spring.
    tree.begin_shared_transition(shared_transition().duration(0.45).transition());
    harness
        .set_root(&mut tree, detail_route())
        .expect("set_root");
    harness.layout(&mut tree).expect("layout");

    // One warm render + cache pass binds the destination's content, as the
    // first live frame after the rebuild does in production.
    let _ = harness
        .context_mut()
        .render_clipped_view_tree(&tree, wgpu::Color::BLACK)
        .expect("warm render");
    warm_fragment_cache(harness, &mut tree);

    let morphs = tree.shared_transition().map(|t| t.morphs.len());
    assert_eq!(morphs, Some(1), "the tagged hero must match into one morph");
    tree
}

/// Mid-flight frame: the interpolated container (rect between card and
/// header, radius sweeping 16→0, red→blue) with both texts cross-fading,
/// over the destination route — the live destination itself suppressed.
#[test]
fn shared_transition_midflight() {
    let mut harness =
        pollster::block_on(WidgetTestHarness::new(W, H)).expect("Failed to create test harness");
    let mut tree = begin_morph(&mut harness);

    for _ in 0..3 {
        tree.update_shared_transition(DT);
    }
    let progress = tree.shared_transition().expect("running morph").progress;
    assert!(
        (0.2..0.85).contains(&progress),
        "three 60Hz ticks should land mid-flight, got {progress}"
    );

    let result = harness
        .compare_tree("shared_transition_midflight", &tree)
        .expect("compare");
    assert!(
        result.matches,
        "midflight mismatch: {:.2}% different ({} pixels)",
        result.diff_percentage(),
        result.differing_pixels
    );
}

/// Settled and cleared: pixel-wise the plain detail route — the morph hands
/// off to the live destination invisibly.
#[test]
fn shared_transition_settled() {
    let mut harness =
        pollster::block_on(WidgetTestHarness::new(W, H)).expect("Failed to create test harness");
    let mut tree = begin_morph(&mut harness);

    let mut guard = 0;
    while tree.update_shared_transition(DT) && guard < 600 {
        guard += 1;
    }
    assert!(
        tree.shared_transition().is_some_and(|t| t.is_completed()),
        "spring must settle within 10 simulated seconds"
    );
    tree.clear_shared_transition();

    let result = harness
        .compare_tree("shared_transition_settled", &tree)
        .expect("compare");
    assert!(
        result.matches,
        "settled mismatch: {:.2}% different ({} pixels)",
        result.diff_percentage(),
        result.differing_pixels
    );
}
