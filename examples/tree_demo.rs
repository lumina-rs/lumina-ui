//! Virtualized Tree View Demo
//!
//! Demonstrates the tree view widget with viewport-culled virtualization:
//! hundreds of nodes in a large virtualized tree, where only visible rows are rendered.
//!
//! # Controls
//!
//! - **Mouse wheel**: Scroll the tree
//! - **Click**: Select a node / expand or collapse directories
//! - **⌘D**: Toggle dark mode
//! - **Q**: Quit
//!
//! ```bash
//! cargo ex tree_demo
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lumina::{Key, Modifier, Shortcut, Signal};
use lumina_ui::ScrollController;

fn main() {
    // Generate a file-system-like tree: depth 3, branching 5 → ~780 total nodes
    let nodes = lumina_ui::example_scenes::tree_demo::generate_file_tree(3, 5);
    let total = lumina_ui::example_scenes::tree_demo::count_nodes(&nodes);

    let expanded = Signal::new(lumina_ui::example_scenes::tree_demo::default_expanded(
        &nodes,
    ));
    let selected: Signal<Option<u64>> = Signal::new(None);
    let visible = lumina_ui::example_scenes::tree_demo::count_visible(&nodes, &expanded.get());
    let scroll = ScrollController::new(500.0, 0.0);

    println!("Tree demo: {total} total nodes, {visible} initially visible");

    lumina_ui::app("Lumina UI - Virtualized Tree View")
        .size(700, 750)
        .min_size(400, 400)
        .shortcut(Shortcut::key_only(Key::Q), "Quit", lumina_ui::request_close)
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            lumina_ui::toggle_color_scheme,
        )
        .build({
            let expanded = expanded.clone();
            let selected = selected.clone();
            let scroll = scroll.clone();
            let nodes = nodes.clone();

            move |_cx| {
                lumina_ui::example_scenes::tree_demo::scene(
                    lumina_ui::preferences().color_scheme.is_dark(),
                    &nodes,
                    &expanded,
                    &selected,
                    &scroll,
                )
            }
        })
        .run()
        .expect("failed to run app");
}
