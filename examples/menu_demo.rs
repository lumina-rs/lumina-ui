//! Self-contained Menu System Demo
//!
//! Isolated menu bar for debugging hover, submenu, and keyboard navigation.
//!
//! ```bash
//! cargo run --example menu_demo --features overlays
//! ```

use lumina::ColorScheme;
use lumina_ui::prelude::*;

fn main() {
    let dark_mode = Signal::new(ColorScheme::detect().is_dark());

    lumina_ui::app("Menu Demo")
        .size(700, 500)
        .min_size(400, 200)
        .shortcut(Shortcut::key_only(Key::Q), "Quit", || std::process::exit(0))
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            {
                let dark_mode = dark_mode.clone();
                move || dark_mode.update(|d| *d = !*d)
            },
        )
        .build({
            let dark_mode = dark_mode.clone();

            move |_cx| lumina_ui::example_scenes::menu_demo::scene(dark_mode.get())
        })
        .run()
        .expect("failed to run app");
}
