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
use lumina_ui::{Radius, Space, WidgetIcons, label};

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
                .corner_radius(Radius::Px(12.0))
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
                .padding(Space::Px(24.0))
                .gap(Space::Px(16.0))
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

/// Lays out the tree the screens slide over. It is the app's own root, so
/// unlike a screen it goes through the runner's root preparation.
fn host(harness: &mut WidgetTestHarness, view: View) -> ViewTree {
    let root = harness.app_root(view);
    laid_out(harness, root)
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

    let mut tree = host(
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

    harness.context_mut().resolve_images(&mut tree, 1.0);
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

/// A screen that is see-through, carrying overlapping translucent plates and a
/// backdrop-blurred bar.
///
/// This is the fixture for what compositing a screen through its own target
/// means, and every element of it is load-bearing. The main tree beneath is a
/// bright split field, so a screen that blurred *through* itself would pull
/// those colours up into its bar. The two plates overlap at 50% alpha over a
/// screen the slide is dimming, so per-primitive opacity (which darkens the
/// overlap twice) and group opacity (which fades the finished screen once) do
/// not agree. And the screen's own body is translucent, so what sits behind it
/// is visible rather than painted over.
fn translucent_screen(title: &str, page: Color, plate: Color) -> View {
    let stacked = |dx: f32| {
        View::new().with_style(move |s| {
            s.width(150.0)
                .height(110.0)
                .background(plate.with_alpha(0.5))
                .corner_radius(Radius::Px(14.0))
                .absolute()
                .left(dx)
                .top(0.0)
        })
    };
    View::new()
        .with_style(|s| {
            s.background(page.with_alpha(0.55))
                .width_percent(100.0)
                .height_percent(100.0)
                .column()
                .padding(Space::Px(24.0))
                .gap(Space::Px(16.0))
        })
        .child(
            View::new()
                .with_style(|s| {
                    s.width_percent(100.0)
                        .height(56.0)
                        .background(Color::srgba(1.0, 1.0, 1.0, 0.12))
                        .backdrop(18.0)
                        .corner_radius(Radius::Px(12.0))
                        .center()
                })
                .child(label(title).title().color(Color::WHITE).build()),
        )
        .child(
            View::new()
                .with_style(|s| s.width_percent(100.0).height(140.0))
                .children([stacked(0.0), stacked(90.0)]),
        )
}

/// Mid-slide with both screens see-through: the group-opacity fixture.
///
/// The parallaxing screen is dimmed by the slide, and its two plates overlap.
/// Fading each primitive separately darkens that overlap twice; fading the
/// finished screen once does not.
#[test]
fn screen_transition_translucent_screens() {
    let mut harness =
        pollster::block_on(WidgetTestHarness::new(W, H)).expect("Failed to create test harness");

    let outgoing = laid_out(
        &mut harness,
        translucent_screen(
            "Index",
            Color::srgb(0.13, 0.13, 0.16),
            Color::srgb(0.90, 0.35, 0.28),
        ),
    );
    let incoming = laid_out(
        &mut harness,
        translucent_screen(
            "Section",
            Color::srgb(0.10, 0.18, 0.15),
            Color::srgb(0.25, 0.45, 0.95),
        ),
    );
    let mut tree = host(&mut harness, split_field());
    tree.begin_screen_transition(ScreenTransition::new(
        outgoing,
        incoming,
        ScreenTransitionStyle::slide(),
        NavDirection::Push,
        Transition::SMOOTH,
    ));
    for _ in 0..3 {
        tree.update_screen_transition(DT);
        tree.update_shared_transition(DT);
    }

    let result = harness
        .compare_tree("screen_transition_translucent", &tree)
        .expect("compare");
    assert!(
        result.matches,
        "translucent mismatch: {:.2}% different ({} pixels)",
        result.diff_percentage(),
        result.differing_pixels
    );
}

/// **The master invariant.** A frame composited from a cached screen is
/// byte-identical to the same frame that rendered the screen fresh.
///
/// Screens are rendered once and reused for the ~250 ms they slide, so every
/// frame after the first serves from a texture captured at a *different*
/// progress. This is what says that reuse is invisible.
///
/// Two harnesses reach the same progress by different routes. The first renders
/// at progress(3) — populating its cache — then again at progress(4), which
/// serves. The second ticks straight to progress(4) and renders, and its
/// transition carries a different id, so nothing it does can hit a cache. The
/// screens must come out identical: content does not depend on progress, only
/// position does.
#[test]
fn cached_screen_frame_matches_a_freshly_rendered_one() {
    let mut cached_harness =
        pollster::block_on(WidgetTestHarness::new(W, H)).expect("Failed to create test harness");
    let mut fresh_harness =
        pollster::block_on(WidgetTestHarness::new(W, H)).expect("Failed to create test harness");

    // Backdrop-blurred screens: the most expensive path, and the one where a
    // stale or mis-sampled cache would show up first.
    let build = |harness: &mut WidgetTestHarness, ticks: usize| -> ViewTree {
        let outgoing = laid_out(
            harness,
            blurred_screen(
                "Index",
                Color::srgb(0.13, 0.13, 0.16),
                Color::srgb(0.80, 0.30, 0.24),
            ),
        );
        let incoming = laid_out(
            harness,
            blurred_screen(
                "Section",
                Color::srgb(0.10, 0.18, 0.15),
                Color::srgb(0.20, 0.36, 0.78),
            ),
        );
        let mut tree = host(harness, split_field());
        tree.begin_screen_transition(ScreenTransition::new(
            outgoing,
            incoming,
            ScreenTransitionStyle::slide(),
            NavDirection::Push,
            Transition::SMOOTH,
        ));
        for _ in 0..ticks {
            tree.update_screen_transition(DT);
            tree.update_shared_transition(DT);
        }
        tree
    };

    // Capture at progress(3), then advance one tick and serve from the cache.
    let mut tree = build(&mut cached_harness, 3);
    cached_harness
        .context_mut()
        .render_clipped_view_tree(&tree, wgpu::Color::BLACK)
        .expect("capture frame");
    tree.update_screen_transition(DT);
    tree.update_shared_transition(DT);
    let progress_cached = tree.screen_transition().expect("running").progress;
    let cached = cached_harness
        .context_mut()
        .render_clipped_view_tree(&tree, wgpu::Color::BLACK)
        .expect("cache-served frame");

    let fresh_tree = build(&mut fresh_harness, 4);
    let progress_fresh = fresh_tree.screen_transition().expect("running").progress;
    let fresh = fresh_harness
        .context_mut()
        .render_clipped_view_tree(&fresh_tree, wgpu::Color::BLACK)
        .expect("fresh frame");

    assert_eq!(
        progress_cached, progress_fresh,
        "the two routes must reach the same progress, or the comparison is \
         between two different frames"
    );
    let differing = cached
        .as_chunks::<4>()
        .0
        .iter()
        .zip(fresh.as_chunks::<4>().0)
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(
        differing, 0,
        "{differing} pixels differ between a cache-served frame and the same \
         frame rendered fresh — reusing a screen's texture is supposed to be \
         invisible"
    );
}

/// A bright two-colour field — something a blur would be unmissable over.
fn split_field() -> View {
    View::new()
        .with_style(|s| {
            s.width_percent(100.0)
                .height_percent(100.0)
                .row()
                .gap(Space::Px(0.0))
        })
        .children([
            View::new().with_style(|s| {
                s.flex_grow(1.0)
                    .height_percent(100.0)
                    .background(Color::srgb(0.95, 0.75, 0.10))
            }),
            View::new().with_style(|s| {
                s.flex_grow(1.0)
                    .height_percent(100.0)
                    .background(Color::srgb(0.10, 0.70, 0.85))
            }),
        ])
}

/// An opaque screen carrying a backdrop-blurred bar over patterned content of
/// its own.
fn blurred_screen(title: &str, page: Color, stripe: Color) -> View {
    View::new()
        .with_style(move |s| {
            s.background(page)
                .width_percent(100.0)
                .height_percent(100.0)
                .column()
                .gap(Space::Px(0.0))
        })
        .children([
            // Something screen-local for the bar to blur.
            View::new().with_style(move |s| s.width_percent(100.0).height(90.0).background(stripe)),
            View::new()
                .with_style(|s| {
                    s.width_percent(100.0)
                        .height(70.0)
                        .margin_top(-40.0)
                        .background(Color::srgba(1.0, 1.0, 1.0, 0.12))
                        .backdrop(20.0)
                        .center()
                })
                .child(label(title).title().color(Color::WHITE).build()),
        ])
}

/// **The isolation invariant.** A screen composites as if it were alone on the
/// display, so what sits beneath the transition cannot reach its pixels.
///
/// Both screens are opaque — nothing can legitimately show through them — and
/// each carries a backdrop-blurred bar. Rendering the identical transition over
/// two completely different main trees must produce byte-identical pixels
/// wherever the screens cover. Before screens rendered into targets of their
/// own, the bars sampled the accumulating scene and this failed.
#[test]
fn screen_transition_blur_cannot_reach_the_tree_beneath() {
    let mut harness =
        pollster::block_on(WidgetTestHarness::new(W, H)).expect("Failed to create test harness");

    let render_over = |harness: &mut WidgetTestHarness, main: View| -> Vec<u8> {
        let outgoing = laid_out(
            harness,
            blurred_screen(
                "Index",
                Color::srgb(0.13, 0.13, 0.16),
                Color::srgb(0.80, 0.30, 0.24),
            ),
        );
        let incoming = laid_out(
            harness,
            blurred_screen(
                "Section",
                Color::srgb(0.10, 0.18, 0.15),
                Color::srgb(0.20, 0.36, 0.78),
            ),
        );
        let mut tree = host(harness, main);
        tree.begin_screen_transition(ScreenTransition::new(
            outgoing,
            incoming,
            ScreenTransitionStyle::slide(),
            NavDirection::Push,
            Transition::SMOOTH,
        ));
        for _ in 0..3 {
            tree.update_screen_transition(DT);
            tree.update_shared_transition(DT);
        }
        harness
            .context_mut()
            .render_clipped_view_tree(&tree, wgpu::Color::BLACK)
            .expect("render")
    };

    let over_split = render_over(&mut harness, split_field());
    let over_black = render_over(
        &mut harness,
        View::new().with_style(|s| {
            s.width_percent(100.0)
                .height_percent(100.0)
                .background(Color::BLACK)
        }),
    );

    let count_differing = |xs: std::ops::Range<usize>| {
        let mut n = 0usize;
        for y in 0..H as usize {
            for x in xs.clone() {
                let i = (y * W as usize + x) * 4;
                if over_split[i..i + 4] != over_black[i..i + 4] {
                    n += 1;
                }
            }
        }
        n
    };

    // The on-top screen starts at the slide offset and runs to the right edge —
    // a band both renders cover opaquely under either main tree.
    let covered_from = (W as f32 * 0.75) as usize;
    assert_eq!(
        count_differing(covered_from..W as usize),
        0,
        "pixels under the on-top screen changed when the tree beneath it changed — \
         the screen's backdrop blur is still sampling the scene instead of its own \
         content"
    );

    // And the comparison is worth something only if the two main trees really
    // do differ where nothing covers them.
    assert!(
        count_differing(0..8) > 0,
        "the two main trees rendered identically at the left edge, so the \
         assertion above would hold no matter what the screens sampled"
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
