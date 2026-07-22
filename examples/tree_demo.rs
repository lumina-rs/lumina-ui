//! Virtualized Tree View Demo
//!
//! Demonstrates the tree view widget with viewport-culled virtualization:
//! thousands of nodes in the tree, but only visible rows are rendered.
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

use std::cell::Cell;
use std::rc::Rc;

use lumina::{Key, Modifier, Shortcut, Signal};
use lumina_ui::{ScrollController, WidgetIcons};

fn main() {
    // Generate a file-system-like tree: depth 3, branching 5 → ~780 total nodes
    let nodes = lumina_ui::example_scenes::tree_demo::generate_file_tree(3, 5);
    let total = lumina_ui::example_scenes::tree_demo::count_nodes(&nodes);

    let dark_mode = Signal::new(true);
    let expanded = Signal::new(lumina_ui::example_scenes::tree_demo::default_expanded(
        &nodes,
    ));
    let selected: Signal<Option<u64>> = Signal::new(None);

    // Item height must match the theme's list().item_height (used by tree_view internally).
    // ObsidianTheme (dark default) uses 44.0; FrostedTheme (light) also uses 44.0.
    let item_height = 44.0f32;
    let viewport_height = 500.0f32;

    let visible = lumina_ui::example_scenes::tree_demo::count_visible(&nodes, &expanded.get());
    let content_height = visible as f32 * item_height;
    let scroll = ScrollController::new(viewport_height, content_height);
    let widget_icons: Rc<Cell<Option<WidgetIcons>>> = Rc::new(Cell::new(None));

    println!("Tree demo: {total} total nodes, {visible} initially visible");

    lumina_ui::app("Lumina UI - Virtualized Tree View")
        .size(700, 750)
        .min_size(400, 400)
        .on_setup({
            let icons = widget_icons.clone();
            move |cx| {
                #[cfg(feature = "svg")]
                {
                    icons.set(WidgetIcons::load(cx.renderer, 16));
                }
                let _ = cx;
            }
        })
        .shortcut(Shortcut::key_only(Key::Q), "Quit", || std::process::exit(0))
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            {
                let dark_mode = dark_mode.clone();
                move || dark_mode.update(|d| *d = !*d)
            },
        )
        .on_tick({
            let mut scroll = scroll.clone();
            let expanded = expanded.clone();
            let nodes = nodes.clone();
            move |dt| {
                // Update content height when expand/collapse changes the visible count
                let visible =
                    lumina_ui::example_scenes::tree_demo::count_visible(&nodes, &expanded.get());
                let new_content_height = visible as f32 * item_height;
                scroll.set_content_height(new_content_height);
                scroll.tick(dt);
            }
        })
        .build({
            let dark_mode = dark_mode.clone();
            let expanded = expanded.clone();
            let selected = selected.clone();
            let scroll = scroll.clone();
            let nodes = nodes.clone();

            move |_cx| {
                lumina_ui::example_scenes::tree_demo::scene(
                    dark_mode.get(),
                    &nodes,
                    &expanded,
                    &selected,
                    &scroll,
                    widget_icons.get(),
                )
            }
        })
        .run()
        .expect("failed to run app");
}
