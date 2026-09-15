//! The photograph's flight between its tile in the library and the detail
//! pane, which is the image viewer's one piece of motion.
//!
//! Not a golden: what matters is where the morph starts and ends, and the
//! endpoints are numbers. A scrolled grid is the interesting case — the tile
//! is hundreds of pixels from where the unscrolled layout would put it, so a
//! morph that read layout positions instead of on-screen ones passes at
//! offset zero and fails here. Both directions are covered: the scroll
//! container is in the tree when the photograph opens and absent from it when
//! the photograph closes, and only the closing frame rebuilds the container
//! from nothing.

#![cfg(all(feature = "testing", feature = "example-scenes"))]

mod golden;

use std::collections::HashSet;

use golden::WidgetTestHarness;
use lumina::layout::ViewTree;
use lumina_ui::example_scenes::image_viewer::{ViewerState, scene};

const W: u32 = 720;
const H: u32 = 420;

/// Renders and caches the scene fragments — the state a live app is in after
/// a frame has drawn. Heroes freeze from that cache, so a tree that has never
/// rendered has nothing to fly.
fn draw(harness: &mut WidgetTestHarness, tree: &mut ViewTree) {
    let _ = harness
        .context_mut()
        .render_clipped_view_tree(tree, wgpu::Color::BLACK)
        .expect("render");
    let ctx = harness.context_mut();
    let _ = tree.generate_clipped_scene_with_cache(ctx.interaction_state(), 1.0, &HashSet::new());
}

/// Lays the scene out, feeds the measured sizes back, and draws — the app's
/// second frame, which is the first one the grid's column count is right in.
fn settle(harness: &mut WidgetTestHarness, state: &ViewerState) -> ViewTree {
    let mut tree = harness.view_to_tree(scene(state)).expect("tree");
    lumina_ui::apply_measured_sizes(&tree);
    tree.set_root(scene(state)).expect("set_root");
    harness.layout(&mut tree).expect("layout");
    draw(harness, &mut tree);
    tree
}

/// One frame of the runner, in the runner's order: rebuild, snapshot the
/// offsets for interpolation, follow the scroll containers, lay out, draw
/// (`app.rs`, `apply_pending_view` → `tick_scroll_offsets` → `drive_offsets`
/// → `layout_view_tree`).
///
/// Following the scroll containers *before* laying out is load-bearing, not
/// cosmetic: a shared element's destination resolves at the tail of
/// `compute_layout`, so a frame that drove its offsets afterwards would
/// resolve every destination against a tree scrolled to the top and
/// manufacture a bug the runner does not have.
fn frame(harness: &mut WidgetTestHarness, tree: &mut ViewTree, state: &ViewerState) {
    tree.set_root(scene(state)).expect("set_root");
    tree.tick_scroll_offsets();
    lumina_ui::scroll_registry::drive_offsets(tree);
    harness.layout(tree).expect("layout");
    draw(harness, tree);
}

/// Runs the flight to rest and clears the slot, as the runner's completion
/// handshake does — so the next transition arms against a settled tree
/// instead of interrupting one.
///
/// Ticks without redrawing: nothing here reads mid-flight content, and the
/// frame after the clear redraws the destination with its suppression lifted,
/// which is what the next capture freezes.
fn land(harness: &mut WidgetTestHarness, tree: &mut ViewTree, state: &ViewerState) {
    for _ in 0..1_000 {
        if !tree.update_shared_transition(1.0 / 60.0) {
            break;
        }
    }
    assert!(
        tree.shared_transition().is_some_and(|t| t.is_completed()),
        "the flight must reach rest before the next one arms"
    );
    tree.clear_shared_transition();
    frame(harness, tree, state);
}

/// The library scrolled two rows down, plus a tile the scrolled grid actually
/// shows — the one the flight is measured against.
fn scrolled_library(
    harness: &mut WidgetTestHarness,
    state: &ViewerState,
) -> (ViewTree, usize, u64) {
    let mut tree = settle(harness, state);

    // Two rows down, so a tile's laid-out position and its position on
    // screen are hundreds of pixels apart.
    state.grid().scroll_to_index(2, false);
    frame(harness, &mut tree, state);
    assert!(state.grid().offset() > 0.0, "the grid must have scrolled");

    let photos = state.photos();
    let (index, id) = photos
        .iter()
        .enumerate()
        .find(|(_, item)| {
            tree.view_by_key(&format!("photo-{}", item.id))
                .is_some_and(|(_, r)| r.y >= 0.0 && r.y + r.height <= H as f32)
        })
        .map(|(index, item)| (index, item.id))
        .expect("a tile the scrolled grid shows");
    (tree, index, id)
}

#[test]
fn the_photograph_flies_from_the_tile_it_was_opened_in() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(W, H)).expect("harness");
    let state = ViewerState::with_samples();
    let (mut tree, index, id) = scrolled_library(&mut harness, &state);

    let (_, tile) = tree
        .view_by_key(&format!("photo-{id}"))
        .expect("the tile's rect");

    tree.begin_shared_transition(lumina_ui::shared_transition().transition());
    state.open_index(index);
    frame(&mut harness, &mut tree, &state);

    let transition = tree.shared_transition().expect("an armed morph");
    assert_eq!(
        transition.morphs.len(),
        1,
        "the tile and the open photograph are one pair"
    );
    let morph = &transition.morphs[0];
    assert_eq!(morph.id, format!("photo-{id}"));
    assert_eq!(
        morph.from.bounds, tile,
        "the flight starts where the tile is on screen, not where an \
         unscrolled grid would have put it"
    );
    let (_, image) = tree.view_by_key("detail-image").expect("the open image");
    assert_eq!(morph.to.bounds, image, "and ends on the open photograph");
}

#[test]
fn the_photograph_flies_back_into_the_tile_it_came_from() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(W, H)).expect("harness");
    let state = ViewerState::with_samples();
    let (mut tree, index, id) = scrolled_library(&mut harness, &state);

    tree.begin_shared_transition(lumina_ui::shared_transition().transition());
    state.open_index(index);
    frame(&mut harness, &mut tree, &state);
    land(&mut harness, &mut tree, &state);

    let (_, image) = tree
        .view_by_key("detail-image")
        .expect("the open photograph's rect");

    // Closing rebuilds the scroll container from nothing — it left the tree
    // when the photograph opened, so the engine has no saved offset for it
    // and the frame's own `drive_offsets` is what makes the grid true again.
    tree.begin_shared_transition(lumina_ui::shared_transition().transition());
    state.close();
    frame(&mut harness, &mut tree, &state);

    let transition = tree.shared_transition().expect("an armed morph");
    assert_eq!(
        transition.morphs.len(),
        1,
        "the open photograph and the tile are one pair"
    );
    let morph = &transition.morphs[0];
    assert_eq!(morph.id, format!("photo-{id}"));
    assert_eq!(
        morph.from.bounds, image,
        "the flight starts on the open photograph"
    );

    let (_, tile) = tree
        .view_by_key(&format!("photo-{id}"))
        .expect("the tile the photograph shrinks into");
    assert!(
        state.grid().offset() > 0.0,
        "closing reveals the photograph's row, and it is not the first"
    );
    assert_eq!(
        morph.to.bounds, tile,
        "and ends where the tile is on screen, not where an unscrolled grid \
         would have put it"
    );
}
