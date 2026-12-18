//! Drag and drop: sources and drop zones, at rest and under a real drag.
//!
//! The pointer goes through the tree as the runner delivers it (a press on
//! a source, a move past the drag threshold, a move over a zone), so the
//! states these scenes draw are the ones a user's drag produces, accepting
//! zone and all. What a state paints is read from the frame: a source
//! lifting, a source held, a zone's highlight.

use lumina::layout::ViewTree;
use lumina::testing::{Fuzz, compare_renders};
use lumina::{Color, PointerEvent, PointerEventKind};
use lumina_ui::theme::{Theme, ThemeContext};

use crate::common::inspect::{assert_reads, bounds, keyed, over, page, srgb, theme};
use crate::common::{Rendered, WidgetTestHarness, harness, pixel, scenes};

const DRAG_WIDTH: u32 = 500;
const DRAG_HEIGHT: u32 = 200;

/// The centre of the view keyed `key`.
fn centre(tree: &ViewTree, key: &str) -> (f32, f32) {
    let b = bounds(tree, keyed(tree, key));
    (b.x + b.width / 2.0, b.y + b.height / 2.0)
}

/// Drags from the view keyed `from` to the centre of the view keyed `to`, as
/// a user does, and holds it there.
fn drag(harness: &mut WidgetTestHarness, tree: &mut ViewTree, from: &str, to: &str) {
    let held = |(x, y): (f32, f32)| {
        let mut e = PointerEvent::new(x, y);
        e.buttons_down = 1;
        e
    };
    let (start, end) = (centre(tree, from), centre(tree, to));
    harness.pointer(tree, PointerEventKind::Down, held(start));
    // Past the drag threshold, still over the source.
    harness.pointer(tree, PointerEventKind::Move, held((start.0 + 8.0, start.1)));
    harness.pointer(tree, PointerEventKind::Move, held(end));
}

/// The theme's drag source and drop zone metrics.
struct Drag {
    highlight: Color,
    border: f32,
    fill_alpha: f32,
    scale: f32,
    opacity: f32,
}

impl Drag {
    fn of(theme: &dyn Theme) -> Self {
        let drag = theme.drag();
        Self {
            highlight: drag.drop_highlight_color.unwrap_or(theme.colors().primary),
            border: drag.drop_highlight_border_width,
            fill_alpha: drag.drop_highlight_background_alpha,
            scale: drag.source_drag_scale,
            opacity: drag.source_drag_opacity,
        }
    }
}

/// Asserts the zone keyed `zone` shows `drag`'s highlight over `behind`: its
/// border band in the highlight, its fill the highlight at the theme's alpha.
#[track_caller]
fn assert_highlighted(scene: &Rendered, zone: &str, drag: &Drag, behind: Color) {
    let b = bounds(&scene.tree, keyed(&scene.tree, zone));
    let x = (b.x + b.width / 2.0) as u32;
    let band = (b.y + drag.border / 2.0) as u32;
    assert_reads(
        scene.pixel(x, band),
        srgb(drag.highlight),
        1.0,
        &format!("{zone}'s border"),
    );
    let inside = ((b.x + 8.0) as u32, (b.y + b.height / 2.0) as u32);
    assert_reads(
        scene.pixel(inside.0, inside.1),
        over(drag.highlight.with_alpha(drag.fill_alpha), behind),
        1.0,
        &format!("{zone}'s fill"),
    );
}

/// Asserts the source keyed `source`, held in a drag, shrinks to the theme's
/// scale about its centre and fades to its opacity over `behind`; `rest` is
/// the frame before the drag.
#[track_caller]
fn assert_held(
    scene: &Rendered,
    rest: &[u8],
    source: &str,
    drag: &Drag,
    fill: Color,
    behind: Color,
) {
    let b = bounds(&scene.tree, keyed(&scene.tree, source));
    let inset = b.width * (1.0 - drag.scale) / 2.0;
    assert!(inset >= 1.0, "the scale pulls the edge in by a whole pixel");
    let (edge, y) = (b.x as u32, (b.y + b.height / 2.0) as u32);
    assert_reads(
        pixel(rest, DRAG_WIDTH, edge, y),
        srgb(fill),
        0.5,
        &format!("{source}'s edge at rest"),
    );
    // Pulled in, the edge shows what lies behind it, under the source's own
    // shadow, faded with it: a level or two darker for one that casts one.
    assert_reads(
        scene.pixel(edge, y),
        srgb(behind),
        3.0,
        &format!("{source}'s edge, held"),
    );
    // The fade draws through a layer, an 8-bit round trip a level wide.
    let inside = ((b.x + 8.0) as u32, y);
    assert_reads(
        scene.pixel(inside.0, inside.1),
        over(fill.with_alpha(drag.opacity), behind),
        1.5,
        &format!("{source}, held"),
    );
}

/// `draggable` keeps its card's own style: at rest the cards draw exactly
/// as the bare cards do. Hovered, a card lifts a pixel, and its shadow takes
/// the theme's accent.
fn check_drag_sources(harness: &mut WidgetTestHarness) {
    let rest = harness
        .render("drag_sources", scenes::drag_sources())
        .expect("render");
    let bare = harness
        .view_to_tree(scenes::drag_source_cards(false))
        .expect("layout");
    let reference = harness.draw(&bare).expect("render");
    compare_renders(
        "drag_sources",
        &rest.pixels,
        &reference,
        DRAG_WIDTH,
        DRAG_HEIGHT,
        Fuzz::EXACT,
    )
    .expect("a draggable card draws as the bare card");

    let card = bounds(&rest.tree, keyed(&rest.tree, "red"));
    let mut tree = harness
        .view_to_tree(scenes::drag_sources())
        .expect("layout");
    let (x, y) = centre(&tree, "red");
    harness.pointer(&mut tree, PointerEventKind::Move, PointerEvent::new(x, y));
    let hovered = harness
        .render_tree("drag_source_hovered", tree)
        .expect("render");

    let red = srgb(Color::hex(0xEF4444));
    let column = (card.x + 16.0) as u32;
    let (top, low) = (card.y as u32, (card.y + card.height) as u32);
    assert!(
        rest.pixel(column, top - 1)[..3] != hovered.pixel(column, top - 1)[..3],
        "the row above the card changes"
    );
    assert_reads(
        hovered.pixel(column, top - 1),
        red,
        0.5,
        "the lifted card's top row",
    );
    assert_reads(
        rest.pixel(column, low - 1),
        red,
        0.5,
        "the card's bottom row at rest",
    );
    assert!(
        hovered.pixel(column, low - 1)[..3] != rest.pixel(column, low - 1)[..3],
        "the lifted card leaves its bottom row"
    );

    // Below the card the shadow is the theme's accent, not the card's black.
    let accent = srgb(Drag::of(&*theme()).highlight);
    let below = |scene: &Rendered| {
        let pixel = scene.pixel((card.x + card.width / 2.0) as u32, low + 3);
        f32::from(pixel[2]) - f32::from(pixel[0])
    };
    assert!(accent[2] > accent[0], "the accent is blue");
    assert!(
        below(&hovered) > below(&rest),
        "the hovered shadow takes the accent's hue"
    );
}

/// Dragging the card over the middle slot highlights it, and only it: its
/// border band takes the theme's highlight and its fill the highlight at
/// the theme's alpha. The card, held, shrinks and fades.
fn check_drop_zones(harness: &mut WidgetTestHarness) {
    let mut tree = harness.view_to_tree(scenes::drop_zones()).expect("layout");
    let rest = harness.draw(&tree).expect("render");
    drag(harness, &mut tree, "source", "slot-2");
    let scene = harness.render_tree("drop_zones", tree).expect("render");

    let drag = Drag::of(&*theme());
    assert_highlighted(&scene, "slot-2", &drag, page());
    for slot in ["slot-1", "slot-3"] {
        let b = bounds(&scene.tree, keyed(&scene.tree, slot));
        for y in b.y as u32..(b.y + b.height) as u32 {
            for x in b.x as u32..(b.x + b.width) as u32 {
                assert_eq!(
                    scene.pixel(x, y),
                    pixel(&rest, DRAG_WIDTH, x, y),
                    "{slot} at ({x}, {y}) is as at rest"
                );
            }
        }
    }
    assert_held(&scene, &rest, "source", &drag, Color::hex(0x6366F1), page());
}

/// A source and zone given the dark theme take its highlight under a drag,
/// over the dark page the scene lays them on.
fn check_drag_dark(harness: &mut WidgetTestHarness) {
    let mut tree = harness.view_to_tree(scenes::drag_dark()).expect("layout");
    let rest = harness.draw(&tree).expect("render");
    drag(harness, &mut tree, "source", "zone");
    let scene = harness.render_tree("drag_dark", tree).expect("render");

    let dark = Drag::of(&*ThemeContext::current_dark());
    let light = Drag::of(&*theme());
    let apart = (0..3)
        .map(|c| (srgb(dark.highlight)[c] - srgb(light.highlight)[c]).abs())
        .fold(0.0, f32::max);
    assert!(
        apart > 4.0,
        "the dark highlight reads apart from the light one"
    );
    assert_highlighted(&scene, "zone", &dark, scenes::DRAG_DARK_PAGE);
    assert_held(
        &scene,
        &rest,
        "source",
        &dark,
        scenes::DRAG_DARK_CARD,
        scenes::DRAG_DARK_PAGE,
    );
}

/// All drag-and-drop scenes (sources at rest and hovered, light drop zones,
/// and dark drop zone) rendered on one shared GPU harness.
#[test]
fn drag_and_drop() {
    let mut harness = harness(DRAG_WIDTH, DRAG_HEIGHT);
    check_drag_sources(&mut harness);
    harness.reset_interaction_state();
    check_drop_zones(&mut harness);
    harness.reset_interaction_state();
    check_drag_dark(&mut harness);
}
