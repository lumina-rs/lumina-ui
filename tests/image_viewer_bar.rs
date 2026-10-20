//! The image viewer's bars at the window's minimum width.
//!
//! 420px is as narrow as the window goes, and the bar has to hold every
//! control there. It only knows whether it does after a layout with a text
//! measurer, so this settles the scene the way the runner does — build, feed
//! the measured sizes back, rebuild — and then asks what a user can reach.

#![cfg(all(feature = "testing", feature = "example-scenes"))]

mod golden;

use golden::WidgetTestHarness;
use lumina::layout::ViewTree;
use lumina::{View, a11y::Role};
use lumina_ui::example_scenes::image_viewer::{ViewerState, scene};

/// The window's minimum width, and a height that leaves room for the grid.
const NARROW: u32 = 420;
const H: u32 = 320;

fn settle(harness: &mut WidgetTestHarness, state: &ViewerState) -> ViewTree {
    let mut tree = harness.view_to_tree(scene(state)).expect("tree");
    lumina_ui::apply_measured_sizes(&tree);
    harness.set_root(&mut tree, scene(state)).expect("set_root");
    harness.layout(&mut tree).expect("layout");
    harness.context_mut().resolve_images(&mut tree, 1.0);
    lumina_ui::apply_measured_sizes(&tree);
    tree
}

/// Everything a user can reach in the bar, and the bar's own right edge.
fn bar_contents(tree: &ViewTree) -> (f32, Vec<(String, f32)>) {
    let mut bar = None;
    tree.for_each_view(|view| {
        if bar.is_none() && view.a11y().role == Role::Toolbar {
            bar = Some(view.id());
        }
    });
    let bar = bar.expect("the bar is published as a toolbar");
    let bounds = tree.get_bounds(bar).expect("bar bounds");

    fn walk(tree: &ViewTree, view: &View, out: &mut Vec<(String, f32)>) {
        if view.a11y().hidden {
            return;
        }
        let name = view
            .a11y()
            .label
            .clone()
            .or_else(|| view.text_content().map(|c| c.text.clone()));
        if let (Some(name), Some(rect)) = (name, tree.get_bounds(view.id()))
            && !name.is_empty()
            && rect.width > 0.0
        {
            out.push((name, rect.x + rect.width));
        }
        for child in view.child_views() {
            walk(tree, child, out);
        }
    }
    let mut out = Vec::new();
    walk(tree, tree.view_at(bar).expect("the bar"), &mut out);
    (bounds.x + bounds.width, out)
}

/// At the window's minimum the library bar keeps every control, palette and
/// all: the photograph count is the one thing that gives way, and it folds to
/// nothing rather than into a ⋯ — so the bar is not even carrying one.
#[test]
fn the_library_bar_keeps_its_controls_at_the_minimum_width() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(NARROW, H)).expect("harness");
    let state = ViewerState::with_samples();
    let tree = settle(&mut harness, &state);

    let (right, contents) = bar_contents(&tree);
    let names: Vec<&str> = contents.iter().map(|(name, _)| name.as_str()).collect();

    for expected in ["Sort", "Theme", "Info"] {
        assert!(
            names.contains(&expected),
            "{expected} is on the bar at {NARROW}px: {names:?}"
        );
    }
    assert!(
        !names.iter().any(|name| name.contains("photograph")),
        "the count folded away: {names:?}"
    );
    assert!(!names.contains(&"More"), "nothing needed the ⋯: {names:?}");

    let past: Vec<_> = contents
        .iter()
        .filter(|(_, edge)| *edge > right + 0.5)
        .collect();
    assert!(
        past.is_empty(),
        "the bar ends at {right} and these reach past it: {past:?}"
    );
}

/// The detail bar carries the same palette, and still fits: the filename is
/// what gives way there, as it did before the palette joined it.
#[test]
fn the_detail_bar_fits_the_palette_too() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(NARROW, H)).expect("harness");
    let state = ViewerState::with_samples();
    let _ = settle(&mut harness, &state);
    state.open_index(4);
    let tree = settle(&mut harness, &state);

    let (right, contents) = bar_contents(&tree);
    let names: Vec<&str> = contents.iter().map(|(name, _)| name.as_str()).collect();
    for expected in ["Back to the library", "Theme", "Info"] {
        assert!(
            names.contains(&expected),
            "{expected} is on the detail bar at {NARROW}px: {names:?}"
        );
    }
    let past: Vec<_> = contents
        .iter()
        .filter(|(_, edge)| *edge > right + 0.5)
        .collect();
    assert!(
        past.is_empty(),
        "the bar ends at {right} and these reach past it: {past:?}"
    );
}

/// The library bar as it is drawn at the window's minimum: the file actions,
/// the sort picker, the palette, and Info — with the photograph count folded
/// away and no ⋯, because nothing that folded had anywhere else to be.
#[test]
fn image_viewer_bar_narrow() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(NARROW, 44)).expect("harness");
    let state = ViewerState::with_samples();
    let tree = settle(&mut harness, &state);

    let result = harness
        .compare_tree("image_viewer_bar_narrow", &tree)
        .expect("render and compare");
    assert!(
        result.matches,
        "Golden image mismatch for 'image_viewer_bar_narrow': {:.2}% different ({} pixels, max error: {})",
        result.diff_percentage(),
        result.differing_pixels,
        result.max_error
    );
}
