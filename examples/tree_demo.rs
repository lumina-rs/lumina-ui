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
//! cargo run --example tree_demo
//! ```

use lumina::{Key, Modifier, Shortcut, Signal};
use lumina_ui::{ScrollController, WidgetIcons};

fn main() {
    // Generate a file-system-like tree: depth 3, branching 5 → ~780 total nodes
    let nodes = lumina_ui::example_scenes::tree_demo::generate_file_tree(3, 5);
    let total = lumina_ui::example_scenes::tree_demo::count_nodes(&nodes);

    let expanded = Signal::new(lumina_ui::example_scenes::tree_demo::default_expanded(
        &nodes,
    ));
    let selected: Signal<Option<u64>> = Signal::new(None);

    // Item height must match the theme's list().item_height (used by tree_view internally).
    // Obsidian and Frosted both use 44.0.
    let item_height = 44.0f32;
    let viewport_height = 500.0f32;

    let visible = lumina_ui::example_scenes::tree_demo::count_visible(&nodes, &expanded.get());
    let content_height = visible as f32 * item_height;
    let scroll = ScrollController::new(viewport_height, content_height);

    println!("Tree demo: {total} total nodes, {visible} initially visible");

    lumina_ui::app("Lumina UI - Virtualized Tree View")
        .size(700, 750)
        .min_size(400, 400)
        .shortcut(Shortcut::key_only(Key::Q), "Quit", || std::process::exit(0))
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            lumina_ui::toggle_color_scheme,
        )
        .on_tick({
            let mut scroll = scroll.clone();
            let expanded = expanded.clone();
            let nodes = nodes.clone();
            move |_dt| {
                // Update content height when expand/collapse changes the visible count
                let visible =
                    lumina_ui::example_scenes::tree_demo::count_visible(&nodes, &expanded.get());
                let new_content_height = visible as f32 * item_height;
                scroll.set_content_height(new_content_height);
            }
        })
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
                    WidgetIcons::current(),
                )
            }
        })
        .run()
        .expect("failed to run app");
}
