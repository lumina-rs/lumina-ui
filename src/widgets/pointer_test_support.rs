//! Pointer input for widget tests, at the shape the runner delivers it: a
//! press and a release at a window position, dispatched through the tree.

use lumina::{InteractionContext, PointerEvent, PointerEventKind, Style, View, ViewId, ViewTree};

/// Lays `view` out as the only child of a `width`×`height` root.
pub(crate) fn laid_out(view: View, width: f32, height: f32) -> ViewTree {
    let root = View::new()
        .style(Style::new().width(width).height(height))
        .child(view);
    let mut tree = ViewTree::new(root).expect("tree");
    tree.compute_layout(width, height).expect("layout");
    tree
}

/// The centre of a view's laid-out bounds.
pub(crate) fn center_of(tree: &ViewTree, id: ViewId) -> (f32, f32) {
    let bounds = tree.get_bounds(id).expect("view is laid out");
    (
        bounds.x + bounds.width / 2.0,
        bounds.y + bounds.height / 2.0,
    )
}

/// Presses at `(x, y)` and hands back the context the release must reuse.
pub(crate) fn press(tree: &mut ViewTree, x: f32, y: f32) -> InteractionContext {
    let mut ctx = InteractionContext::new();
    tree.handle_pointer_event(&mut ctx, PointerEvent::new(x, y), PointerEventKind::Down);
    ctx
}

/// Releases the press `ctx` holds at `(x, y)`.
pub(crate) fn release(tree: &mut ViewTree, ctx: &mut InteractionContext, x: f32, y: f32) {
    tree.handle_pointer_event(ctx, PointerEvent::new(x, y), PointerEventKind::Up);
}

/// Presses and releases at the centre of `id`.
pub(crate) fn click_center(tree: &mut ViewTree, id: ViewId) {
    let (x, y) = center_of(tree, id);
    let mut ctx = press(tree, x, y);
    release(tree, &mut ctx, x, y);
}
