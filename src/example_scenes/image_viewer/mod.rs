//! Image viewer — a photo library that browses, not a widget catalogue.
//!
//! The library is a reflowing grid of square tiles over a virtualized list of
//! rows: the column count comes from the pane's measured width, so the grid
//! answers a window resize, and only the rows in view are built, so a folder
//! of ten thousand photographs costs what a screen of them costs.
//!
//! What the viewer holds is every photograph's *encoded* bytes. The engine
//! sizes each decode to the box the tile lands in and evicts the textures
//! behind it, so the resident cost of a large library is the files, not the
//! pixels. A viewer that decoded eagerly, or held what it decoded, would be
//! the same program and would not survive a real folder.
//!
//! It opens on twelve plates it draws itself — see [`samples`] for why it
//! ships no photographs.

mod chrome;
mod detail;
mod library;
mod samples;
mod state;

pub use detail::transform_driver;
pub use state::{Drag, Photo, ViewerState};

use lumina::{AlignItems, ChildAnimation, Edge, Style, View};

use crate::layout::hstack;
use crate::theme::{Space, ThemeContext};

/// Builds the viewer. The caller owns the [`ViewerState`] so the interactive
/// binary and a headless test drive the same scene.
///
/// One photograph open replaces the library rather than covering it: the
/// detail pane is a place the viewer goes, not a layer over where it was, and
/// a library left built underneath would keep a screen of decoded thumbnails
/// resident for nothing.
pub fn scene(state: &ViewerState) -> View {
    let photos = state.photos();
    let shown = |id: Option<u64>| {
        id.and_then(|id| photos.iter().find(|item| item.id == id))
            .map(|item| (item.id, item.data.clone()))
    };

    let open = shown(state.open().get());
    let content: View = match &open {
        Some((id, photo)) => detail::detail(state, *id, photo),
        None => library::library(state),
    };

    // The info panel describes whatever the viewer is looking at: the open
    // photograph, or the selected one back in the library.
    let described = open.or_else(|| shown(state.selected().get()));
    // One key for whichever pane is showing. The row animates its keyed
    // children, and the library and the detail pane are the same child as far
    // as it is concerned: the swap between them is the photograph's flight,
    // not a pane sliding out from under the info panel.
    let mut row = vec![
        View::new()
            .key("viewer-pane")
            .style(
                Style::new()
                    .column()
                    .flex_grow(1.0)
                    .flex_shrink(1.0)
                    .min_width(0.0),
            )
            .child(content),
    ];
    if state.info_open().get() {
        row.push(chrome::info_panel(
            described.as_ref().map(|(_, photo)| photo),
        ));
    }

    let theme = ThemeContext::current_theme();

    View::new()
        .style(Style::new().column().fill())
        .child(chrome::toolbar_view(state))
        .child(
            // Stretch, or the panes collapse to their content height and an
            // absolutely-positioned photograph renders in the middle of
            // nowhere. See docs/reference/LAYOUT_PATTERNS.md.
            hstack(row)
                .align(AlignItems::Stretch)
                .build()
                .key("viewer-row")
                // The info panel arrives and leaves rather than blinking on
                // and off. The pane's width is taffy's and snaps — a slot
                // cannot animate its size — so the panel's travel is short
                // and fades: a long slide would arrive well after the grid
                // had already reflowed underneath it.
                .animate_children(
                    ChildAnimation::slide(Edge::Right, Space::Xxl.resolve(&*theme))
                        .spring(theme.motion_profile().transition()),
                )
                .with_style(|s| s.flex_grow(1.0).min_height(0.0)),
        )
}

#[cfg(test)]
mod tests {
    use lumina::{InteractionContext, ViewTree};

    use super::*;

    const W: f32 = 1100.0;
    const H: f32 = 760.0;

    fn settled(state: &ViewerState) -> (InteractionContext, ViewTree) {
        let mut ctx = InteractionContext::new();
        let mut tree = ViewTree::new(scene(state)).expect("tree");
        tree.compute_layout(W, H).expect("layout");
        while ctx.update_presence_animations(&mut tree, 1.0 / 60.0) {}
        (ctx, tree)
    }

    fn rebuild(state: &ViewerState, tree: &mut ViewTree) {
        tree.set_root(scene(state)).expect("set_root");
        tree.compute_layout(W, H).expect("layout");
    }

    /// The info panel arrives from the trailing edge instead of blinking into
    /// place, and settles onto its slot.
    #[test]
    fn the_info_panel_arrives_rather_than_appearing() {
        let state = ViewerState::with_samples();
        let (mut ctx, mut tree) = settled(&state);
        assert!(tree.id_for_key("info-panel").is_none(), "closed to begin");

        state.toggle_info();
        rebuild(&state, &mut tree);
        assert!(
            ctx.update_presence_animations(&mut tree, 1.0 / 60.0),
            "the panel owes at least one frame"
        );

        let panel = tree
            .id_for_key("info-panel")
            .expect("the panel is in the tree");
        let entering = tree
            .get_node_transform(panel)
            .expect("an entering child carries the transform it animates on");
        assert!(
            entering.offset.0 > 0.0,
            "still short of its slot, off toward the trailing edge: {entering:?}"
        );
        assert!(entering.opacity < 1.0, "and still fading in: {entering:?}");

        let mut ticks = 0;
        while ctx.update_presence_animations(&mut tree, 1.0 / 60.0) {
            ticks += 1;
            assert!(ticks < 600, "the panel's enter never settled");
        }
        let rest = tree.get_node_transform(panel);
        assert!(
            rest.is_none_or(|nt| nt.offset.0.abs() < 0.5 && nt.opacity > 0.99),
            "settled onto its slot: {rest:?}"
        );

        // The exit is not asserted here: a ghost freezes a rendered scene
        // fragment, and a tree that has never rendered has none, so the
        // engine's documented graceful path snaps it instead. That half needs
        // the GPU harness.
    }

    /// Opening a photograph swaps what the pane holds, not the pane. The row
    /// animates its keyed children, and a pane that entered and exited would
    /// slide the library out from under the info panel while the photograph
    /// was already flying — two motions for one gesture.
    #[test]
    fn the_pane_is_the_same_child_whichever_photograph_is_open() {
        let state = ViewerState::with_samples();
        let (mut ctx, mut tree) = settled(&state);
        let before = tree.id_for_key("viewer-pane").expect("the pane");

        state.open_index(0);
        rebuild(&state, &mut tree);
        let _ = ctx.update_presence_animations(&mut tree, 1.0 / 60.0);

        let after = tree.id_for_key("viewer-pane").expect("still the pane");
        assert_ne!(before, after, "a rebuild makes new ids (precondition)");
        assert!(
            tree.get_node_transform(after).is_none(),
            "the pane neither enters nor exits, so it carries no transform"
        );
    }
}
