//! Transitions: a screen push mid-slide, plain, flying a hero and with
//! see-through screens, and a card → detail hero morph mid-flight and
//! settled.
//!
//! Each frame is checked against the engine's own account of it. A screen's
//! place and opacity come from `ScreenTransition::layer_transform`; a hero's
//! container, corners and cross-fade weights from `SharedElementMorph::sample`
//! at the transition's progress. Outside a hero's container the frame is a
//! twin's whose heroes are bare, drawn in the same run, so the live endpoints
//! must be hidden; inside it, clear of content, the endpoints' backgrounds
//! sum at their weights. Fixture colours are sRGB bytes, so a GPU stores
//! each as itself.
//!
//! Screen trees are laid out but never resolved on their own, as a
//! navigation stack builds them: rasterizing their SVG sources is the host
//! tree's per-frame resolve pass's job.

use std::collections::HashSet;
use std::time::Duration;

use lumina::layout::{
    FrozenFragment, LayerTransform, MorphFrame, NavDirection, Rect, ScreenRole, ScreenTransition,
    ScreenTransitionStyle, SharedElementMorph, SharedElementSnapshot, ViewTree,
};
use lumina::testing::{Fuzz, capture, compare_renders};
use lumina::{Color, Transition, View};
#[cfg(feature = "svg")]
use lumina_ui::WidgetIcons;
#[cfg(feature = "svg")]
use lumina_ui::widgets::{IconSource, icon};
use lumina_ui::{Radius, Space, label, shared_transition};

#[cfg(feature = "svg")]
use crate::common::inspect::onto;
use crate::common::inspect::{children, srgb};
use crate::common::{Rendered, WidgetTestHarness, harness, pixel};

const W: u32 = 420;
const H: u32 = 320;
const DT: f32 = 1.0 / 60.0;
const VIEWPORT: (f32, f32) = (W as f32, H as f32);

const INDEX_PAGE: Color = Color::rgb(33, 33, 41);
const INDEX_PLATE: Color = Color::rgb(204, 77, 61);
const SECTION_PAGE: Color = Color::rgb(26, 46, 38);
const SECTION_PLATE: Color = Color::rgb(51, 92, 199);
const YELLOW: Color = Color::rgb(242, 191, 26);
const CYAN: Color = Color::rgb(26, 179, 217);
const CARD_PAGE: Color = Color::rgb(38, 36, 46);
const CARD: Color = Color::rgb(204, 61, 66);
const DETAIL_PAGE: Color = Color::rgb(26, 43, 36);
const HEADER: Color = Color::rgb(46, 87, 199);

/// Whether `actual` is within `tolerance` levels of `expected` in every
/// channel.
fn near(actual: [u8; 4], expected: [f32; 3], tolerance: f32) -> bool {
    (0..3).all(|c| (f32::from(actual[c]) - expected[c]).abs() <= tolerance)
}

/// A pixel's colour as sRGB levels.
fn levels(p: [u8; 4]) -> [f32; 3] {
    [p[0], p[1], p[2]].map(f32::from)
}

/// `layers`, sRGB levels each at its alpha, composited in order over
/// `ground` one at a time.
fn stack(layers: &[([f32; 3], f32)], ground: [f32; 3]) -> [f32; 3] {
    layers.iter().fold(ground, |under, &(color, alpha)| {
        [0, 1, 2].map(|c| color[c] * alpha + under[c] * (1.0 - alpha))
    })
}

/// `layers` composited as one group, alone, and the finished group at
/// `opacity` over `ground`: group opacity.
fn group(layers: &[([f32; 3], f32)], opacity: f32, ground: [f32; 3]) -> [f32; 3] {
    let (premultiplied, coverage) =
        layers
            .iter()
            .fold(([0.0; 3], 0.0), |(under, covered), &(color, alpha)| {
                (
                    [0, 1, 2].map(|c| color[c] * alpha + under[c] * (1.0 - alpha)),
                    alpha + covered * (1.0 - alpha),
                )
            });
    [0, 1, 2].map(|c| opacity * premultiplied[c] + (1.0 - opacity * coverage) * ground[c])
}

// =============================================================================
// Screen pushes
// =============================================================================

/// What a screen's plate carries.
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg(feature = "svg")]
enum Plate {
    /// The plate and its icon.
    Plain,
    /// The plate and its icon, tagged so the push flies it as a hero.
    Hero,
    /// Nothing, at the plate's size: the twin of a push that flies its
    /// plates, showing what lies around them.
    Bare,
}

/// A screen: a titled plate carrying one large SVG icon, on an opaque page.
#[cfg(feature = "svg")]
fn screen(
    title: &str,
    page: Color,
    plate_color: Color,
    source: IconSource,
    size: f32,
    plate: Plate,
) -> View {
    let mut plate_view = View::new().with_style(|s| s.width(size).height(size));
    if plate != Plate::Bare {
        plate_view = plate_view
            .with_style(|s| {
                s.background(plate_color)
                    .corner_radius(Radius::Px(12.0))
                    .center()
            })
            .child(icon(source).size(size * 0.6).color(Color::WHITE).build());
    }
    if plate == Plate::Hero {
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

/// Lays out a screen as a navigation stack does: no SVG resolve pass of its
/// own, since a screen tree is only ever reached through the host tree the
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

/// A main tree of one colour, filling the window.
fn ground(color: Color) -> View {
    View::new().with_style(move |s| {
        s.width_percent(100.0)
            .height_percent(100.0)
            .background(color)
    })
}

/// Begins a push from `outgoing` to `incoming` over `main` and ticks it
/// `ticks` frames at 60 Hz.
fn push(
    harness: &mut WidgetTestHarness,
    outgoing: View,
    incoming: View,
    main: View,
    style: ScreenTransitionStyle,
    ticks: usize,
) -> ViewTree {
    let outgoing = laid_out(harness, outgoing);
    let incoming = laid_out(harness, incoming);
    let mut tree = host(harness, main);
    tree.begin_screen_transition(ScreenTransition::new(
        outgoing,
        incoming,
        style,
        NavDirection::Push,
        Transition::SMOOTH,
    ));
    for _ in 0..ticks {
        tree.update_screen_transition(DT);
        tree.update_shared_transition(DT);
    }
    tree
}

/// The Index → Section push three frames in, over a black main tree, in the
/// app runner's per-frame order: tick, then resolve the SVG sources of
/// everything the host tree reaches.
#[cfg(feature = "svg")]
fn index_to_section(harness: &mut WidgetTestHarness, plate: Plate) -> ViewTree {
    let icons = WidgetIcons::builtin();
    let mut tree = push(
        harness,
        screen("Index", INDEX_PAGE, INDEX_PLATE, icons.home, 120.0, plate),
        screen(
            "Section",
            SECTION_PAGE,
            SECTION_PLATE,
            icons.settings,
            180.0,
            plate,
        ),
        ground(Color::BLACK),
        ScreenTransitionStyle::slide(),
        3,
    );
    let progress = tree.screen_transition().expect("a push in flight").progress;
    assert!(
        (0.1..0.85).contains(&progress),
        "three 60 Hz ticks land mid-slide, not at {progress}"
    );
    harness.context_mut().resolve_images(&mut tree, 1.0);
    tree
}

/// Where the screen in `role` draws its icon: its laid-out rect, moved by
/// the screen's layer, as `[x0, y0, x1, y1]`.
#[track_caller]
#[cfg(feature = "svg")]
fn icon_rect(push: &ScreenTransition, role: ScreenRole) -> [f32; 4] {
    let screen = push.tree_for(role);
    let requests = screen.collect_svg_image_requests(1.0);
    assert_eq!(requests.len(), 1, "the screen draws one icon");
    let b = screen
        .get_bounds(requests[0].view_id)
        .expect("the icon was laid out");
    let [x, y, w, h] = push
        .layer_transform(role, 0.0, VIEWPORT)
        .apply_rect([b.x, b.y, b.width, b.height]);
    [x, y, x + w, y + h]
}

/// Asserts an icon stencils its plate inside `[x0, y0, x1, y1]`: between a
/// tenth and six tenths of its pixels are `ink`, and a fifth or more are
/// `plate`. An icon drawn unresolved is a solid square of ink.
#[track_caller]
#[cfg(feature = "svg")]
fn assert_stencils(
    scene: &Rendered,
    [x0, y0, x1, y1]: [f32; 4],
    ink: [f32; 3],
    plate: [f32; 3],
    what: &str,
) {
    let (mut inked, mut bare, mut all) = (0, 0, 0);
    for y in (y0.ceil() as u32 + 1)..(y1.floor() as u32 - 1) {
        for x in (x0.ceil() as u32 + 1)..(x1.floor() as u32 - 1) {
            let p = scene.pixel(x, y);
            all += 1;
            inked += usize::from(near(p, ink, 2.0));
            bare += usize::from(near(p, plate, 2.0));
        }
    }
    let (inked, bare) = (inked as f32 / all as f32, bare as f32 / all as f32);
    assert!(
        (0.1..=0.6).contains(&inked) && bare >= 0.2,
        "{what}: {inked:.2} of its box is ink and {bare:.2} plate"
    );
}

/// A push mid-slide: the incoming screen rides in over the outgoing one,
/// which parallaxes and dims over the black main tree; both screens' icons
/// are rasterized by the host tree's resolve pass.
#[cfg(feature = "svg")]
#[test]
fn screen_transition_midflight() {
    let mut harness = harness(W, H);
    let tree = index_to_section(&mut harness, Plate::Plain);
    assert!(
        tree.shared_transition().is_none(),
        "untagged plates fly no hero"
    );
    let scene = harness
        .render_tree("screen_transition_midflight", tree)
        .expect("render");
    let push = scene.tree.screen_transition().expect("a push in flight");
    let outgoing = push.layer_transform(ScreenRole::Outgoing, 0.0, VIEWPORT);
    let incoming = push.layer_transform(ScreenRole::Incoming, 0.0, VIEWPORT);
    let (o, edge) = (
        outgoing.opacity,
        incoming.apply_rect([0.0, 0.0, 1.0, 1.0])[0],
    );
    assert!(
        o < 1.0 && incoming.opacity == 1.0,
        "the slide dims the outgoing screen alone"
    );

    // The bottom row is page on both screens. The outgoing screen is opaque,
    // so at its opacity it lets the black beneath through and nothing else.
    // One level: the screen's layer stores its page, then fades over black.
    let dimmed = |color: Color| onto(color.with_alpha(o), [0.0; 3]);
    let y = H - 8;
    for x in 0..W {
        let (px, p) = (x as f32 + 0.5, scene.pixel(x, y));
        if px < edge - 1.0 {
            assert!(
                near(p, dimmed(INDEX_PAGE), 1.0),
                "({x}, {y}), on the outgoing page, reads {p:?}, expected {:?}",
                dimmed(INDEX_PAGE)
            );
        } else if px > edge + 1.0 {
            assert!(
                near(p, srgb(SECTION_PAGE), 1.0),
                "({x}, {y}), on the incoming page left of the edge at {edge}, reads {p:?}"
            );
        }
    }

    assert_stencils(
        &scene,
        icon_rect(push, ScreenRole::Outgoing),
        dimmed(Color::WHITE),
        dimmed(INDEX_PLATE),
        "the outgoing icon",
    );
    assert_stencils(
        &scene,
        icon_rect(push, ScreenRole::Incoming),
        srgb(Color::WHITE),
        srgb(SECTION_PLATE),
        "the incoming icon",
    );
}

/// The same push with both plates tagged: the flying hero carries the two
/// screens' icons, cross-fading between them. The endpoints froze during
/// layout, before the resolve pass rasterized them, so this holds only if
/// the resolve retakes that freeze.
#[cfg(feature = "svg")]
#[test]
fn screen_transition_hero_midflight() {
    let mut harness = harness(W, H);
    let bare = index_to_section(&mut harness, Plate::Bare);
    let twin = harness.draw(&bare).expect("twin");
    let tree = index_to_section(&mut harness, Plate::Hero);
    let hero = Hero::of(&tree);
    assert_eq!(
        hero.progress,
        bare.screen_transition().expect("a push in flight").progress,
        "the hero rides the push, and the twin is at the same point in it"
    );
    let scene = harness
        .render_tree("screen_transition_hero_midflight", tree)
        .expect("render");

    assert_outside_matches(&scene, &twin, &hero, "the hero");
    assert_interior(&scene, &hero, "the hero");

    // Where the two icons overlap, a pixel shows the home icon's ink or the
    // Index plate in the outgoing lane, and the settings icon's ink or the
    // Section plate in the incoming one, summed at their weights. An icon
    // drawn unresolved is a solid square, and leaves classes empty.
    let sample = hero.sample();
    let [from, to] = [
        content_rects(&hero.morph.from, &sample.from_xform),
        content_rects(&hero.morph.to, &sample.to_xform),
    ];
    assert!(
        from.len() == 1 && to.len() == 1,
        "each plate carries its icon"
    );
    let ([a0, b0, a1, b1], [c0, d0, c1, d1]) = (from[0], to[0]);
    let (x0, y0, x1, y1) = (a0.max(c0), b0.max(d0), a1.min(c1), b1.min(d1));
    let blend =
        |outgoing: Color, incoming: Color| hero.blend(srgb(outgoing), srgb(incoming), &sample);
    let white = Color::WHITE;
    let classes = [
        ("neither ink", blend(INDEX_PLATE, SECTION_PLATE)),
        ("the home icon's ink alone", blend(white, SECTION_PLATE)),
        ("the settings icon's ink alone", blend(INDEX_PLATE, white)),
        ("both inks", blend(white, white)),
    ];
    let mut counts = [0; 4];
    for y in (y0.ceil() as u32 + 1)..(y1.floor() as u32 - 1) {
        for x in (x0.ceil() as u32 + 1)..(x1.floor() as u32 - 1) {
            let p = scene.pixel(x, y);
            for (count, (_, expected)) in counts.iter_mut().zip(&classes) {
                *count += usize::from(near(p, *expected, 3.0));
            }
        }
    }
    for (count, (class, _)) in counts.iter().zip(&classes) {
        assert!(
            *count >= 10,
            "the icons cross-fade, but only {count} pixels show {class}"
        );
    }
}

/// A see-through screen: a translucent page carrying two overlapping
/// translucent plates under a backdrop-blurred bar.
///
/// Every element is load-bearing. The main tree beneath is a bright split
/// field, so a bar that blurred *through* its screen would smear the field's
/// edge. The plates overlap at half alpha, so per-primitive opacity (which
/// darkens the overlap twice) and group opacity (which fades the finished
/// screen once) disagree there. And the page is translucent, so what sits
/// behind the screen shows rather than being painted over.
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
                        .background(Color::WHITE.with_alpha(0.12))
                        .backdrop(18.0)
                        .corner_radius(Radius::Px(12.0))
                        .center()
                })
                .child(label(title).title().color(Color::WHITE).build()),
        )
        .child(
            View::new()
                .with_style(|s| s.width_percent(100.0).height(140.0))
                .children([stacked(0.0), stacked(70.0)]),
        )
}

/// A bright two-colour field, split at the middle: something a blur would
/// be unmissable over.
fn split_field() -> View {
    View::new()
        .with_style(|s| {
            s.width_percent(100.0)
                .height_percent(100.0)
                .row()
                .gap(Space::Px(0.0))
        })
        .children([YELLOW, CYAN].map(|color| {
            View::new()
                .with_style(move |s| s.flex_grow(1.0).height_percent(100.0).background(color))
        }))
}

/// Mid-slide with both screens see-through: the outgoing screen fades as one
/// finished layer, so its overlapping plates darken once, and its bar's
/// backdrop blur samples its own screen, never the field beneath.
///
/// The slide dims harder than iOS does: group and per-primitive opacity
/// part by about o(1 − o) of the colours, a level or two at the default 8%
/// dim, and a fixture must show the difference it guards.
#[test]
fn screen_transition_translucent() {
    let mut harness = harness(W, H);
    let tree = push(
        &mut harness,
        translucent_screen("Index", INDEX_PAGE, Color::rgb(230, 89, 71)),
        translucent_screen("Section", SECTION_PAGE, Color::rgb(64, 115, 242)),
        split_field(),
        ScreenTransitionStyle::Slide {
            parallax: 0.30,
            dim: 0.6,
        },
        3,
    );
    let scene = harness
        .render_tree("screen_transition_translucent", tree)
        .expect("render");
    let push = scene.tree.screen_transition().expect("a push in flight");
    let outgoing = push.layer_transform(ScreenRole::Outgoing, 0.0, VIEWPORT);
    let incoming = push.layer_transform(ScreenRole::Incoming, 0.0, VIEWPORT);
    let edge = incoming.apply_rect([0.0, 0.0, 1.0, 1.0])[0];
    let o = outgoing.opacity;

    // The outgoing screen's parts, by where its own tree laid them out.
    let screen = push.tree_for(ScreenRole::Outgoing);
    let parts = children(screen, screen.root().id());
    let plates = children(screen, parts[1]);
    let place = |id| {
        let b = screen.get_bounds(id).expect("laid out");
        outgoing.apply_rect([b.x, b.y, b.width, b.height])
    };
    let (bar, row, a, b) = (
        place(parts[0]),
        place(parts[1]),
        place(plates[0]),
        place(plates[1]),
    );
    let (field, split) = (srgb(YELLOW), (W / 2) as f32);
    assert!(
        b[0] + b[2] < split && split + 3.0 < edge,
        "the outgoing plates lie over yellow, and some of the outgoing bar over cyan"
    );

    let page = (srgb(INDEX_PAGE), 0.55);
    let plate = (srgb(Color::rgb(230, 89, 71)), 0.5);
    let centre_y = a[1] + a[3] / 2.0;
    // A layer's store and its fade each round to a level.
    for (what, x, y, layers) in [
        (
            "the page",
            split / 2.0,
            (row[1] + row[3] + H as f32) / 2.0,
            &[page][..],
        ),
        (
            "one plate",
            (a[0].max(0.0) + b[0]) / 2.0,
            centre_y,
            &[page, plate][..],
        ),
        (
            "the plates' overlap",
            (b[0] + a[0] + a[2]) / 2.0,
            centre_y,
            &[page, plate, plate][..],
        ),
    ] {
        let expected = group(layers, o, field);
        let p = scene.pixel(x as u32, y as u32);
        assert!(
            near(p, expected, 2.0),
            "{what} at ({x}, {y}) reads {p:?}, the group composite {expected:?}"
        );
    }
    let faded: Vec<([f32; 3], f32)> = [page, plate, plate]
        .into_iter()
        .map(|(color, alpha)| (color, alpha * o))
        .collect();
    let (grouped, primitive) = (group(&[page, plate, plate], o, field), stack(&faded, field));
    let apart = (0..3)
        .map(|c| (grouped[c] - primitive[c]).abs())
        .fold(0.0, f32::max);
    assert!(
        apart > 4.0,
        "per-primitive opacity lands {apart} levels from group opacity at the overlap, too \
         close to tell apart"
    );

    // Under the bar the field's yellow/cyan step at the window's middle stays
    // one pixel wide: a blur through the screen would smear it over pixels.
    let (y, mid) = ((bar[1] + 4.0) as u32, split as u32);
    let under_bar = |x: u32| scene.pixel(x, y);
    let (left, right) = (under_bar(mid - 5), under_bar(mid + 1));
    for x in mid - 14..mid {
        assert!(
            near(under_bar(x), levels(left), 1.0),
            "({x}, {y}), under the bar on yellow, reads {:?} beside {left:?}",
            under_bar(x)
        );
    }
    for x in mid..edge as u32 - 1 {
        assert!(
            near(under_bar(x), levels(right), 1.0),
            "({x}, {y}), under the bar on cyan, reads {:?} beside {right:?}",
            under_bar(x)
        );
    }
    assert!(
        !near(left, levels(right), 20.0),
        "the bar shows the field's step"
    );

    // Where the parallaxed screen still reaches, the incoming one, undimmed,
    // composites over it: each see-through page over what lies beneath it.
    let reach = outgoing.apply_rect([0.0, 0.0, W as f32, H as f32]);
    let x = (edge + reach[0] + reach[2]) / 2.0;
    let beneath = group(&[page], o, srgb(CYAN));
    let expected = group(&[(srgb(SECTION_PAGE), 0.55)], 1.0, beneath);
    let p = scene.pixel(x as u32, H - 8);
    assert!(
        near(p, expected, 2.0),
        "({x}, {}), on both pages, reads {p:?}, expected {expected:?}",
        H - 8
    );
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
                        .background(Color::WHITE.with_alpha(0.12))
                        .backdrop(20.0)
                        .center()
                })
                .child(label(title).title().color(Color::WHITE).build()),
        ])
}

/// The Index → Section push between blurred screens, `ticks` frames in.
fn blurred_push(harness: &mut WidgetTestHarness, main: View, ticks: usize) -> ViewTree {
    push(
        harness,
        blurred_screen("Index", INDEX_PAGE, INDEX_PLATE),
        blurred_screen("Section", SECTION_PAGE, SECTION_PLATE),
        main,
        ScreenTransitionStyle::slide(),
        ticks,
    )
}

/// **The master invariant.** A frame composited from a cached screen is
/// byte-identical to the same frame that rendered the screen fresh.
///
/// Screens are rendered once and reused for the ~250 ms they slide, so every
/// frame after the first serves from a texture captured at a *different*
/// progress. This is what says that reuse is invisible.
///
/// Two harnesses reach the same progress by different routes. The first
/// renders at progress(3), populating its cache, then again at progress(4),
/// which serves. The second ticks straight to progress(4) and renders, and
/// its transition carries a different id, so nothing it does can hit a
/// cache. The screens must come out identical: content does not depend on
/// progress, only position does. Backdrop-blurred screens are the most
/// expensive path, and the one where a stale or mis-sampled cache would
/// show first.
#[test]
fn screen_transition_cached() {
    let mut cached_harness = harness(W, H);
    let mut fresh_harness = harness(W, H);

    let mut tree = blurred_push(&mut cached_harness, split_field(), 3);
    cached_harness.draw(&tree).expect("capturing frame");
    tree.update_screen_transition(DT);
    tree.update_shared_transition(DT);
    let cached = cached_harness.draw(&tree).expect("cache-served frame");

    let fresh_tree = blurred_push(&mut fresh_harness, split_field(), 4);
    let fresh = fresh_harness.draw(&fresh_tree).expect("fresh frame");
    assert_eq!(
        tree.screen_transition().expect("running").progress,
        fresh_tree.screen_transition().expect("running").progress,
        "the two routes reach the same progress, or they draw two different frames"
    );

    capture("screen_transition_cached", &cached, W, H).expect("capture");
    compare_renders(
        "screen_transition_cached",
        &fresh,
        &cached,
        W,
        H,
        Fuzz::EXACT,
    )
    .expect("a cache-served frame is the frame rendered fresh");
}

/// **The isolation invariant.** A screen composites as if it were alone on
/// the display, so what sits beneath the transition cannot reach its
/// pixels.
///
/// Both screens are opaque, so nothing can legitimately show through them,
/// and each carries a backdrop-blurred bar. The identical transition over
/// two completely different main trees must draw the same pixels wherever
/// the on-top screen covers. Before screens rendered into targets of their
/// own, the bars sampled the accumulating scene and this failed.
#[test]
fn screen_transition_isolated() {
    let mut harness = harness(W, H);
    let mut render_over = |name: &str, main: View| {
        let tree = blurred_push(&mut harness, main, 3);
        let edge = tree
            .screen_transition()
            .expect("a push in flight")
            .layer_transform(ScreenRole::Incoming, 0.0, VIEWPORT)
            .apply_rect([0.0, 0.0, 1.0, 1.0])[0];
        let pixels = harness.draw(&tree).expect("render");
        capture(name, &pixels, W, H).expect("capture");
        (pixels, edge.ceil() as u32 + 1)
    };
    let (over_split, from) = render_over("screen_transition_isolated_split", split_field());
    let (over_black, _) = render_over("screen_transition_isolated_black", ground(Color::BLACK));

    let band = |pixels: &[u8], xs: std::ops::Range<u32>| -> Vec<u8> {
        (0..H)
            .flat_map(|y| xs.clone().flat_map(move |x| pixel(pixels, W, x, y)))
            .collect()
    };
    compare_renders(
        "screen_transition_isolated",
        &band(&over_black, from..W),
        &band(&over_split, from..W),
        W - from,
        H,
        Fuzz::EXACT,
    )
    .expect("the on-top screen draws the same over any tree beneath it");
    assert_ne!(
        band(&over_black, 0..8),
        band(&over_split, 0..8),
        "the two main trees differ where nothing covers them, or the comparison \
         above holds whatever the screens sample"
    );
}

// =============================================================================
// Heroes
// =============================================================================

/// A hero in flight: its morph, and the progress the frame draws it at.
struct Hero {
    morph: SharedElementMorph,
    progress: f32,
}

impl Hero {
    #[track_caller]
    fn of(tree: &ViewTree) -> Self {
        let transition = tree
            .shared_transition()
            .expect("a shared-element transition is in flight");
        assert_eq!(
            transition.morphs.len(),
            1,
            "the tagged pair matches into one morph"
        );
        Self {
            morph: transition.morphs[0].clone(),
            progress: transition.progress,
        }
    }

    fn sample(&self) -> MorphFrame {
        self.morph.sample(self.progress)
    }

    /// What the container shows where the outgoing endpoint's content is
    /// `outgoing` and the incoming's `incoming`, as sRGB levels: each endpoint
    /// flattens into its own layer, the two sum at their cross-fade weights,
    /// and they cover the container by as much as that sum.
    fn blend(&self, outgoing: [f32; 3], incoming: [f32; 3], sample: &MorphFrame) -> [f32; 3] {
        let (from, to) = (sample.from_xform.opacity, sample.to_xform.opacity);
        let container = srgb(sample.background);
        [0, 1, 2].map(|c| from * outgoing[c] + to * incoming[c] + (1.0 - from - to) * container[c])
    }
}

/// Signed distance from `(px, py)` to a rounded rect with corner radii
/// `[top-left, top-right, bottom-right, bottom-left]`; negative inside.
fn rounded_rect_distance(rect: Rect, radii: [f32; 4], px: f32, py: f32) -> f32 {
    let (dx, dy) = (
        px - (rect.x + rect.width / 2.0),
        py - (rect.y + rect.height / 2.0),
    );
    let radius = match (dx >= 0.0, dy >= 0.0) {
        (false, false) => radii[0],
        (true, false) => radii[1],
        (true, true) => radii[2],
        (false, true) => radii[3],
    };
    let qx = dx.abs() - rect.width / 2.0 + radius;
    let qy = dy.abs() - rect.height / 2.0 + radius;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius
}

/// Where an endpoint's text runs land under its rect-map, as `[x0, y0, x1,
/// y1]`. Glyphs scale with the map's vertical factor.
fn text_rects(fragment: &FrozenFragment, map: &LayerTransform) -> Vec<[f32; 4]> {
    fragment
        .text
        .iter()
        .map(|text| {
            let mut mapped = text.clone();
            map.apply_text(&mut mapped);
            [
                mapped.x,
                mapped.y,
                mapped.x + text.width * map.scale[1],
                mapped.y + text.height * map.scale[1],
            ]
        })
        .collect()
}

/// Where an endpoint's content quads (all but its own background) land
/// under its rect-map, as `[x0, y0, x1, y1]`.
fn content_rects(end: &SharedElementSnapshot, map: &LayerTransform) -> Vec<[f32; 4]> {
    let own = |position: &[f32], size: [f32; 2]| {
        size == [end.bounds.width, end.bounds.height] && position == [end.bounds.x, end.bounds.y]
    };
    end.fragment
        .quads
        .iter()
        .filter(|quad| !own(&quad.position[..2], quad.size))
        .map(|quad| {
            let [x, y, w, h] = map.apply_rect([
                quad.position[0],
                quad.position[1],
                quad.size[0],
                quad.size[1],
            ]);
            [x, y, x + w, y + h]
        })
        .collect()
}

fn inside([x0, y0, x1, y1]: [f32; 4], px: f32, py: f32) -> bool {
    px > x0 && px < x1 && py > y0 && py < y1
}

/// Asserts that every pixel more than a pixel outside the hero's container
/// is its twin's: the live endpoints stay hidden, and nothing of the flight
/// strays past its box.
#[track_caller]
fn assert_outside_matches(scene: &Rendered, twin: &[u8], hero: &Hero, what: &str) {
    let sample = hero.sample();
    let mut strays = Vec::new();
    for y in 0..H {
        for x in 0..W {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            if rounded_rect_distance(sample.rect, sample.corner_radii, px, py) <= 1.0 {
                continue;
            }
            let (drawn, bare) = (scene.pixel(x, y), pixel(twin, W, x, y));
            if drawn != bare {
                strays.push((x, y, drawn, bare));
            }
        }
    }
    assert!(
        strays.is_empty(),
        "{what}: {} pixels outside its container at {:?} differ from the twin's, first \
         (x, y, drawn, twin) {:?}",
        strays.len(),
        sample.rect,
        strays.first()
    );
}

/// Asserts every pixel more than a pixel inside the hero's container, clear
/// of the endpoints' text and content and of the corners their backgrounds
/// round, is the endpoints' backgrounds summed at their weights. Returns how
/// many pixels inside each endpoint's text differ visibly from that: the
/// labels' ink.
///
/// Two levels: each endpoint's layer accumulates in a float target, where
/// sums land about a twentieth of a level apart by add order, and the frame
/// stores the result to a level.
#[track_caller]
fn assert_interior(scene: &Rendered, hero: &Hero, what: &str) -> [usize; 2] {
    let sample = hero.sample();
    let texts = [
        text_rects(&hero.morph.from.fragment, &sample.from_xform),
        text_rects(&hero.morph.to.fragment, &sample.to_xform),
    ];
    let skipped: Vec<[f32; 4]> = texts
        .iter()
        .flatten()
        .copied()
        .chain(content_rects(&hero.morph.from, &sample.from_xform))
        .chain(content_rects(&hero.morph.to, &sample.to_xform))
        .map(|[x0, y0, x1, y1]| [x0 - 3.0, y0 - 3.0, x1 + 3.0, y1 + 3.0])
        .collect();
    // An endpoint's background keeps its own corner radii under its map, and
    // the container rounds its own: leave every corner, out to the largest
    // of those radii, to the pixels' coverage.
    let corner = hero
        .morph
        .from
        .corner_radii
        .into_iter()
        .chain(hero.morph.to.corner_radii)
        .chain(sample.corner_radii)
        .fold(0.0_f32, f32::max)
        + 1.0;
    let rect = sample.rect;
    let interior = hero.blend(
        srgb(hero.morph.from.background),
        srgb(hero.morph.to.background),
        &sample,
    );

    let mut ink = [0; 2];
    for y in 0..H {
        for x in 0..W {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            if rounded_rect_distance(rect, sample.corner_radii, px, py) > -1.0 {
                continue;
            }
            let p = scene.pixel(x, y);
            for (lane, rects) in texts.iter().enumerate() {
                if rects.iter().any(|&r| inside(r, px, py)) && !near(p, interior, 16.0) {
                    ink[lane] += 1;
                }
            }
            let in_corner = (px < rect.x + corner || px > rect.x + rect.width - corner)
                && (py < rect.y + corner || py > rect.y + rect.height - corner);
            if in_corner || skipped.iter().any(|&r| inside(r, px, py)) {
                continue;
            }
            assert!(
                near(p, interior, 2.0),
                "{what}: ({x}, {y}) inside the container reads {p:?}, the cross-fade \
                 {interior:?}"
            );
        }
    }
    ink
}

/// Whether the detail route's header is the hero's destination or bare.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Header {
    Hero,
    Bare,
}

/// The old route: a small rounded red card, top-left, on a dark slate page.
fn card_route() -> View {
    View::new()
        .with_style(|s| {
            s.background(CARD_PAGE)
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
                        .background(CARD)
                        .corner_radius(Radius::Px(16.0))
                        .padding(Space::Px(12.0))
                })
                .child(label("Card").color(Color::WHITE).build()),
        )
}

/// The new route: a wide square-cornered blue header, lower down, on a dark
/// green page; or, bare, only its page, the twin of a morph into it.
fn detail_route(header: Header) -> View {
    let mut hero = View::new().with_style(|s| s.width(360.0).height(130.0));
    if header == Header::Hero {
        hero = hero
            .transition_id("hero")
            .with_style(|s| s.background(HEADER).padding(Space::Px(16.0)))
            .child(label("Detail").title().color(Color::WHITE).build());
    }
    View::new()
        .with_style(|s| {
            s.background(DETAIL_PAGE)
                .width_percent(100.0)
                .height_percent(100.0)
                .column()
                .gap(Space::Px(0.0))
        })
        .child(View::new().with_style(|s| s.height(110.0)))
        .child(hero)
}

/// Populates the scene-fragment cache: the state a live app is in after its
/// frame loop has rendered once. Heroes must be cached before arming, or
/// their pair is skipped.
fn warm_fragment_cache(harness: &mut WidgetTestHarness, tree: &mut ViewTree) {
    let ctx = harness.context_mut();
    let _ = tree.generate_clipped_scene_with_cache(ctx.interaction_state(), 1.0, &HashSet::new());
}

/// Runs the card → detail rebuild to where the morph is armed, resolved, and
/// its destination's content bound: the state the app runner reaches one
/// frame after `transition_group`.
fn begin_morph(harness: &mut WidgetTestHarness) -> ViewTree {
    let mut tree = harness.view_to_tree(card_route()).expect("card tree");
    warm_fragment_cache(harness, &mut tree);

    // The public consumer mapping: builder → engine spring.
    tree.begin_shared_transition(
        shared_transition()
            .duration(Duration::from_millis(150))
            .transition(),
    );
    harness
        .set_root(&mut tree, detail_route(Header::Hero))
        .expect("set_root");
    harness.layout(&mut tree).expect("layout");

    // One warm render and cache pass binds the destination's content, as the
    // first live frame after the rebuild does.
    harness.draw(&tree).expect("warm render");
    warm_fragment_cache(harness, &mut tree);
    tree
}

/// The card → detail morph three frames in: the container between card and
/// header, its radius sweeping 16 → 0 and red → blue, both labels
/// cross-fading, over the detail route with its live header hidden.
#[test]
fn shared_transition_midflight() {
    let mut harness = harness(W, H);
    let mut tree = begin_morph(&mut harness);
    for _ in 0..3 {
        tree.update_shared_transition(DT);
    }
    let hero = Hero::of(&tree);
    assert!(
        (0.2..0.85).contains(&hero.progress),
        "three 60 Hz ticks of a 150 ms morph land mid-flight, not at {}",
        hero.progress
    );
    let bare = harness
        .view_to_tree(detail_route(Header::Bare))
        .expect("twin");
    let twin = harness.draw(&bare).expect("twin");
    let scene = harness
        .render_tree("shared_transition_midflight", tree)
        .expect("render");

    assert_outside_matches(&scene, &twin, &hero, "the morph");
    let [card, detail] = assert_interior(&scene, &hero, "the morph");
    assert!(
        card >= 10 && detail >= 10,
        "both labels ink as they cross-fade: {card} pixels of Card's, {detail} of Detail's"
    );
}

/// Settled and cleared, the tree draws the plain detail route byte for
/// byte: the morph hands off to the live destination invisibly.
#[test]
fn shared_transition_settled() {
    let mut harness = harness(W, H);
    let mut tree = begin_morph(&mut harness);
    let mut ticks = 0;
    while tree.update_shared_transition(DT) && ticks < 600 {
        ticks += 1;
    }
    assert!(
        tree.shared_transition().is_some_and(|t| t.is_completed()),
        "the spring settles within 10 simulated seconds"
    );
    tree.clear_shared_transition();
    let settled = harness
        .render_tree("shared_transition_settled", tree)
        .expect("render");

    let plain = harness
        .view_to_tree(detail_route(Header::Hero))
        .expect("the detail route");
    compare_renders(
        "shared_transition_settled",
        &harness.draw(&plain).expect("render"),
        &settled.pixels,
        W,
        H,
        Fuzz::EXACT,
    )
    .expect("the settled morph draws the plain detail route");
}
