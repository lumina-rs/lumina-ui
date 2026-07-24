//! Golden image tests for a screen transition mid-flight.
//!
//! The fixtures follow the render-fixture rule: both screens have opaque,
//! visibly different backgrounds and carry a large SVG icon over a contrasting
//! plate, so a frame that dropped the icons — they composite as the bare tinted
//! squares their rasterized alpha is meant to stencil — cannot match.
//!
//! Screen trees are laid out but never resolved on their own here, exactly as a
//! navigation stack builds them: rasterizing their SVG sources is the host
//! tree's per-frame resolve pass's job.

#![cfg(all(feature = "testing", feature = "svg"))]

mod golden;

use golden::WidgetTestHarness;
use lumina::layout::ViewTree;
use lumina::{Color, NavDirection, ScreenTransition, ScreenTransitionStyle, Transition, View};
use lumina_ui::widgets::{IconSource, icon};
use lumina_ui::{WidgetIcons, label};

const W: u32 = 420;
const H: u32 = 320;
const DT: f32 = 1.0 / 60.0;

/// A screen: a titled plate carrying one large SVG icon, on an opaque page.
/// `hero` tags the plate for shared-element matching.
fn screen(
    title: &str,
    page: Color,
    plate: Color,
    source: IconSource,
    plate_size: f32,
    hero: bool,
) -> View {
    let mut plate_view = View::new()
        .with_style(|s| {
            s.width(plate_size)
                .height(plate_size)
                .background(plate)
                .corner_radius(12.0)
                .center()
        })
        .child(
            icon(source)
                .size(plate_size * 0.6)
                .color(Color::WHITE)
                .build(),
        );
    if hero {
        plate_view = plate_view.transition_id("hero");
    }
    View::new()
        .with_style(|s| {
            s.background(page)
                .width_percent(100.0)
                .height_percent(100.0)
                .column()
                .padding(24.0)
                .gap(16.0)
        })
        .child(label(title).title().color(Color::WHITE).build())
        .child(plate_view)
}

/// Lays out a screen the way a navigation stack does — no SVG resolve pass of
/// its own, since a screen tree is only ever reached through the host tree the
/// app runner resolves.
fn laid_out(harness: &mut WidgetTestHarness, view: View) -> ViewTree {
    let mut tree = ViewTree::new(view).expect("screen tree");
    harness.layout(&mut tree).expect("layout");
    tree
}

/// Installs a push and runs it to mid-flight, in the app runner's per-frame
/// order: tick, then resolve the SVG sources of everything the host tree
/// reaches.
fn begin_push(harness: &mut WidgetTestHarness, heroes: bool) -> ViewTree {
    let icons = WidgetIcons::builtin();
    let outgoing = laid_out(
        harness,
        screen(
            "Index",
            Color::srgb(0.13, 0.13, 0.16),
            Color::srgb(0.80, 0.30, 0.24),
            icons.home,
            120.0,
            heroes,
        ),
    );
    let incoming = laid_out(
        harness,
        screen(
            "Section",
            Color::srgb(0.10, 0.18, 0.15),
            Color::srgb(0.20, 0.36, 0.78),
            icons.settings,
            180.0,
            heroes,
        ),
    );

    let mut tree = laid_out(
        harness,
        View::new().with_style(|s| s.background(Color::BLACK)),
    );
    tree.begin_screen_transition(ScreenTransition::new(
        outgoing,
        incoming,
        ScreenTransitionStyle::slide(),
        NavDirection::Push,
        Transition::SMOOTH,
    ));
    assert_eq!(
        tree.shared_transition().map(|t| t.morphs.len()),
        heroes.then_some(1),
        "tagged plates must auto-match into one morph, untagged ones into none"
    );

    for _ in 0..3 {
        tree.update_screen_transition(DT);
        tree.update_shared_transition(DT);
    }
    let progress = tree.screen_transition().expect("running push").progress;
    assert!(
        (0.1..0.85).contains(&progress),
        "three 60Hz ticks should land mid-slide, got {progress}"
    );

    harness.context_mut().resolve_svg_images(&mut tree, 1.0);
    tree
}

/// Mid-slide frame: the incoming section riding in over the parallaxing index,
/// both screens' icons rasterized.
#[test]
fn screen_transition_midflight_resolves_svg_icons() {
    let mut harness =
        pollster::block_on(WidgetTestHarness::new(W, H)).expect("Failed to create test harness");
    let tree = begin_push(&mut harness, false);

    let result = harness
        .compare_tree("screen_transition_midflight", &tree)
        .expect("compare");
    assert!(
        result.matches,
        "midflight mismatch: {:.2}% different ({} pixels)",
        result.diff_percentage(),
        result.differing_pixels
    );
}

/// The same push with both plates tagged: the flying hero carries the two
/// screens' icons, cross-fading between them. The endpoints froze during the
/// layout pass — before the resolve pass existed to rasterize them — so this
/// only holds if the resolve retakes that freeze.
#[test]
fn screen_transition_hero_carries_svg_icons() {
    let mut harness =
        pollster::block_on(WidgetTestHarness::new(W, H)).expect("Failed to create test harness");
    let tree = begin_push(&mut harness, true);

    let result = harness
        .compare_tree("screen_transition_hero_midflight", &tree)
        .expect("compare");
    assert!(
        result.matches,
        "hero midflight mismatch: {:.2}% different ({} pixels)",
        result.diff_percentage(),
        result.differing_pixels
    );
}
