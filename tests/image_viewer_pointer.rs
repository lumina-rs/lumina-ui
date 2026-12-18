//! What the viewer's pointer affordances say, and what a press on a
//! photograph claims.
//!
//! The cursor is the only thing that tells a reader a photograph can be
//! dragged, and a press that captures the pointer must have something to move
//! — a fitted photograph has nothing, and a capture there is a drag that does
//! nothing with no way to tell.

#![cfg(feature = "example-scenes")]

use lumina::ViewTree;
use lumina::api::CursorStyle;
use lumina::api::events::{PointerEvent, PointerEventKind};
use lumina::layout::InteractionContext;
use lumina_ui::example_scenes::image_viewer::{ViewerState, scene};

const W: f32 = 900.0;
const H: f32 = 600.0;

/// The viewer with the first photograph open, laid out twice so the measured
/// pane sizes the build reads are the ones layout granted.
fn viewer_with_photo_open(zoom: f32) -> (ViewTree, InteractionContext, ViewerState) {
    let state = ViewerState::with_samples();
    state.open_index(0);
    let mut tree = ViewTree::new(scene(&state)).expect("scene builds a tree");
    tree.compute_layout(W, H).expect("layout");
    // The pane's measured size is what fit and pan limits are computed from;
    // the runner feeds it back a frame later.
    lumina_ui::apply_measured_sizes(&tree);
    let pane = state.detail_pane().get_untracked();
    assert!(pane.width > 0.0, "the pane measured {pane:?}");
    if zoom != 1.0 {
        let photo = state.photos()[0].data.size;
        state.set_zoom(zoom, (0.0, 0.0), photo, (pane.width, pane.height));
    }
    tree.set_root(scene(&state)).expect("rebuild");
    tree.compute_layout(W, H).expect("layout");
    (tree, InteractionContext::new(), state)
}

/// A point inside the detail pane.
fn on_the_photo(tree: &ViewTree) -> (f32, f32) {
    let (_, bounds) = tree.view_by_key("detail").expect("the detail pane");
    (
        bounds.x + bounds.width / 2.0,
        bounds.y + bounds.height / 2.0,
    )
}

#[test]
fn a_fitted_photograph_offers_no_drag_and_claims_no_press() {
    let (mut tree, mut ctx, _state) = viewer_with_photo_open(1.0);
    let (x, y) = on_the_photo(&tree);

    tree.handle_pointer_event(&mut ctx, PointerEvent::new(x, y), PointerEventKind::Move);
    assert_eq!(
        tree.hovered_cursor(&ctx),
        CursorStyle::Default,
        "nothing to drag, so nothing says drag"
    );

    tree.handle_pointer_event(&mut ctx, PointerEvent::new(x, y), PointerEventKind::Down);
    assert_eq!(
        tree.captured(),
        None,
        "a capture here is a drag that moves nothing"
    );
}

#[test]
fn a_zoomed_photograph_says_it_can_be_dragged_and_takes_the_press() {
    let (mut tree, mut ctx, state) = viewer_with_photo_open(4.0);
    let (x, y) = on_the_photo(&tree);

    tree.handle_pointer_event(&mut ctx, PointerEvent::new(x, y), PointerEventKind::Move);
    assert_eq!(tree.hovered_cursor(&ctx), CursorStyle::Grab);

    tree.handle_pointer_event(&mut ctx, PointerEvent::new(x, y), PointerEventKind::Down);
    assert!(tree.captured().is_some(), "the drag owns the pointer");
    assert_eq!(
        tree.hovered_cursor(&ctx),
        CursorStyle::Grabbing,
        "held, not merely grabbable"
    );

    tree.handle_pointer_event(
        &mut ctx,
        PointerEvent::new(x - 40.0, y),
        PointerEventKind::Move,
    );
    assert!(
        state.pan().get_untracked().0 < 0.0,
        "the photograph moved with the pointer: {:?}",
        state.pan().get_untracked()
    );

    tree.handle_pointer_event(
        &mut ctx,
        PointerEvent::new(x - 40.0, y),
        PointerEventKind::Up,
    );
    assert_eq!(tree.hovered_cursor(&ctx), CursorStyle::Grab, "let go");
}

#[test]
fn a_library_tile_says_it_can_be_opened() {
    let state = ViewerState::with_samples();
    let mut tree = ViewTree::new(scene(&state)).expect("scene");
    tree.compute_layout(W, H).expect("layout");
    lumina_ui::apply_measured_sizes(&tree);
    tree.set_root(scene(&state)).expect("rebuild");
    tree.compute_layout(W, H).expect("layout");
    let mut ctx = InteractionContext::new();

    let (_, tile) = tree.view_by_key("photo-1").expect("the first tile");
    tree.handle_pointer_event(
        &mut ctx,
        PointerEvent::new(tile.x + tile.width / 2.0, tile.y + tile.height / 2.0),
        PointerEventKind::Move,
    );

    assert_eq!(tree.hovered_cursor(&ctx), CursorStyle::Pointer);
}

/// A file dragged over the window has to show that the viewer will take it,
/// on the pane it will land in.
#[test]
fn the_library_pane_shows_that_a_file_can_be_dropped() {
    let state = ViewerState::with_samples();
    state.drop_target().set(true);
    let mut tree = ViewTree::new(scene(&state)).expect("scene");
    tree.compute_layout(W, H).expect("layout");
    let (_, pane) = tree.view_by_key("library").expect("the library pane");
    assert!(pane.width > 0.0);

    let library = tree.find_view_by_key("library").expect("library");
    let hinted = tree.get_style(library).expect("style").outline_width_val();
    assert!(hinted > 0.0, "the pane shows a drop affordance");

    state.drop_target().set(false);
    tree.set_root(scene(&state)).expect("rebuild");
    let library = tree.find_view_by_key("library").expect("library");
    let plain = tree.get_style(library).expect("style").outline_width_val();
    assert_eq!(plain, 0.0, "and drops it when the drag leaves");
}
