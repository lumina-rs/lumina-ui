//! Self-contained Menu System Demo
//!
//! Isolated menu bar for debugging hover, submenu, and keyboard navigation.
//!
//! ```bash
//! cargo run --example menu_demo --features overlays
//! ```

use lumina::ColorScheme;
use lumina_ui::prelude::*;

use winit::keyboard::KeyCode;

fn main() {
    let dark_mode = Signal::new(ColorScheme::detect().is_dark());

    lumina_ui::app("Menu Demo")
        .size(700, 500)
        .min_size(400, 200)
        .shortcut(KeyCode::KeyQ, || std::process::exit(0))
        .shortcut(KeyCode::KeyD, {
            let dark_mode = dark_mode.clone();
            move || dark_mode.update(|d| *d = !*d)
        })
        .build({
            let dark_mode = dark_mode.clone();

            move |_cx| {
                lumina_ui::example_scenes::menu_demo::scene(dark_mode.get())
            }
        })
        .run();
}
