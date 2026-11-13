//! Self-contained Menu System Demo
//!
//! Isolated menu bar for debugging hover, submenu, and keyboard navigation.
//!
//! ```bash
//! cargo run --example menu_demo --features overlays
//! ```

use lumina_ui::prelude::*;

fn main() {
    lumina_ui::app("Menu Demo")
        .size(700, 500)
        .min_size(400, 200)
        .shortcut(Shortcut::key_only(Key::Q), "Quit", || std::process::exit(0))
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            lumina_ui::toggle_color_scheme,
        )
        .build({
            move |_cx| {
                lumina_ui::example_scenes::menu_demo::scene(
                    lumina_ui::preferences().color_scheme.is_dark(),
                )
            }
        })
        .run()
        .expect("failed to run app");
}
