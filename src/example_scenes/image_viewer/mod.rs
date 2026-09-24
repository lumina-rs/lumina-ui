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
mod navigator;
mod samples;
mod state;

pub use detail::transform_driver;
pub use state::{Drag, Photo, ViewerState};

use lumina::{AlignItems, ChildAnimation, Edge, Style, View};

use crate::example_scenes::themes;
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
    // First, so everything below is built in the chosen theme.
    themes::install_theme(state.theme().get());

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
    // After the pane, which is what registers the measured size the detail
    // bar reads its zoom percentage against.
    let toolbar = chrome::toolbar_view(state, open.as_ref().map(|(_, photo)| photo));

    // The info panel describes whatever the viewer is looking at: the open
    // photograph, or the selected one back in the library.
    let described = open.clone().or_else(|| shown(state.selected().get()));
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
            state,
            described.as_ref().map(|(_, photo)| photo),
            open.as_ref().map(|(_, photo)| photo),
        ));
    }

    let theme = ThemeContext::current_theme();

    View::new()
        .style(Style::new().column().gap(Space::Px(0.0)).fill())
        .child(toolbar)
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
                    ChildAnimation::slide(Edge::Right, theme.tokens().space(Space::Xxl))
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

    /// The library's tiles, in reading order.
    fn tiles(tree: &ViewTree) -> Vec<lumina::ViewId> {
        let mut tiles = Vec::new();
        tree.for_each_view(|v| {
            if v.a11y().role == lumina::Role::ListItem {
                tiles.push(v.id());
            }
        });
        tiles
    }

    /// The mouse-then-keyboard hand-off: a click on a tile selects and
    /// focuses it, and the library's keys still work from there — arrows move
    /// the selection, Enter opens it.
    #[test]
    fn a_clicked_tile_hands_on_to_the_librarys_keys() {
        use lumina::{Key, KeyEvent, Modifiers};

        let state = ViewerState::with_samples();
        let (mut ctx, mut tree) = settled(&state);
        let first = *tiles(&tree).first().expect("a tile");
        let (x, y) = {
            let b = tree.get_bounds(first).expect("tile bounds");
            (b.x + b.width / 2.0, b.y + b.height / 2.0)
        };
        let press = lumina::PointerEvent::new(x, y);
        tree.handle_pointer_event(&mut ctx, press, lumina::PointerEventKind::Down);
        tree.handle_pointer_event(&mut ctx, press, lumina::PointerEventKind::Up);
        let photos = state.photos();
        assert_eq!(state.selected().get_untracked(), Some(photos[0].id));

        let none = Modifiers::default();
        assert!(tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Down, none)));
        let moved = state.selected().get_untracked();
        assert!(
            moved.is_some() && moved != Some(photos[0].id),
            "Down moves the selection, got {moved:?}"
        );

        assert!(tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Enter, none)));
        assert_eq!(state.open().get_untracked(), moved, "Enter opens it");
    }

    #[test]
    fn escape_with_nothing_selected_is_not_the_librarys() {
        use lumina::{Key, KeyEvent, Modifiers};

        let state = ViewerState::with_samples();
        let (mut ctx, mut tree) = settled(&state);
        let first = *tiles(&tree).first().expect("a tile");
        let b = tree.get_bounds(first).expect("tile bounds");
        let press = lumina::PointerEvent::new(b.x + 4.0, b.y + 4.0);
        tree.handle_pointer_event(&mut ctx, press, lumina::PointerEventKind::Down);
        tree.handle_pointer_event(&mut ctx, press, lumina::PointerEventKind::Up);
        let escape = KeyEvent::down(Key::Escape, Modifiers::default());

        assert!(
            tree.handle_key_event(&mut ctx, escape.clone()),
            "clears the selection"
        );
        assert_eq!(state.selected().get_untracked(), None);
        assert!(
            !tree.handle_key_event(&mut ctx, escape),
            "then means nothing here"
        );
    }

    /// Every toolbar button is keyed `tb-<its accessible label>` by the
    /// tooltip it carries, which is how these tests reach into the bar.
    fn toolbar_button(tree: &ViewTree, label: &str) -> bool {
        tree.id_for_key(&format!("tb-{label}")).is_some()
    }

    /// The detail pane is somewhere the viewer *goes*, so there has to be a
    /// way back that does not require knowing about Escape. Someone browsing
    /// a photo library with one hand on the mouse never finds a key they
    /// were not told about.
    #[test]
    fn an_open_photograph_can_be_left_with_the_pointer() {
        let state = ViewerState::with_samples();
        let (_, mut tree) = settled(&state);
        assert!(
            !toolbar_button(&tree, "Back to the library"),
            "nothing to go back from while the library is showing"
        );

        state.open_index(4);
        rebuild(&state, &mut tree);

        assert!(toolbar_button(&tree, "Back to the library"));
        assert!(toolbar_button(&tree, "Previous photograph"));
        assert!(toolbar_button(&tree, "Next photograph"));
        assert!(toolbar_button(&tree, "Zoom in"));
        assert!(toolbar_button(&tree, "Zoom out"));
    }

    /// The bar describes the pane that is showing. Sorting a library nobody
    /// can see, from a control sitting over a photograph, reorders what the
    /// chevrons step through underneath the reader.
    #[test]
    fn the_librarys_own_controls_go_when_a_photograph_opens() {
        let state = ViewerState::with_samples();
        let (_, mut tree) = settled(&state);
        let sort = tree.id_for_key("select-trigger").is_some()
            || tree.id_for_key("library-grid").is_some();
        assert!(sort, "the library is showing (precondition)");

        state.open_index(4);
        rebuild(&state, &mut tree);

        assert!(
            tree.id_for_key("library-grid").is_none(),
            "the grid is gone, and so is the bar that describes it"
        );
    }

    /// The window's minimum is 420 wide. The bar has to keep every control
    /// on it there — the name is the part that gives way, because a filename
    /// is as long as someone's filename is and the way out is not
    /// negotiable.
    #[test]
    fn the_name_gives_way_before_the_controls_do() {
        const NARROW: f32 = 420.0;
        let state = ViewerState::with_samples();
        let (_, mut tree) = settled(&state);
        state.open_index(4);
        rebuild(&state, &mut tree);
        tree.compute_layout(NARROW, 320.0).expect("layout");

        for label in [
            "Back to the library",
            "Previous photograph",
            "Next photograph",
            "Zoom out",
            "Zoom in",
            "Fit",
            "Info",
        ] {
            let id = tree
                .id_for_key(&format!("tb-{label}"))
                .unwrap_or_else(|| panic!("{label} is on the bar"));
            let bounds = tree.get_rendered_bounds(id).expect("laid out");
            assert!(
                bounds.x >= 0.0 && bounds.x + bounds.width <= NARROW + 0.5,
                "{label} is off the bar at {NARROW}px: {bounds:?}"
            );
            assert!(bounds.width > 0.0, "{label} collapsed: {bounds:?}");
        }
    }

    /// The title takes the space the bar has, not zero of it: an ellipsized
    /// label's min-content width is nothing, and the bar's overflow slots are
    /// content-sized, which is how the name once laid out 0px wide with
    /// half the bar empty beside it.
    #[test]
    fn the_name_takes_the_room_the_bar_has() {
        let state = ViewerState::with_samples();
        let (_, mut tree) = settled(&state);
        state.open_index(4);
        rebuild(&state, &mut tree);
        // The bar measures itself on the first layout and lays out to it on
        // the next; the second pass is the one on screen.
        rebuild(&state, &mut tree);

        let name = &state.photos()[4].data.name;
        let id = tree
            .id_for_key(&format!("tb-label-{name}"))
            .expect("the name is on the bar");
        let bounds = tree.get_rendered_bounds(id).expect("laid out");
        assert!(bounds.width > 60.0, "the name has room: {bounds:?}");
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
