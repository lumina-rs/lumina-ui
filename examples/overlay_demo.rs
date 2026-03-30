//! High-Level Overlay Components Demo
//!
//! Demonstrates the new declarative overlay API with:
//! - Modal with trigger button and content builder
//! - Tooltips on hover
//! - Dropdowns for menus
//!
//! **Key Feature:** Zero overlay-specific code in the event loop!
//! The app runner installs `set_overlay_resolver()` automatically.
//!
//! # Running
//!
//! ```bash
//! cargo run --example overlay_demo --features overlays
//! ```

use lumina::{ColorScheme, Key, Modifier, Shortcut, Signal};

fn main() {
    let dark_mode = Signal::new(ColorScheme::detect().is_dark());
    let show_modal = Signal::new(false);

    lumina_ui::app("High-Level Overlay Demo")
        .size(800, 600)
        .min_size(400, 300)
        .shortcut(Shortcut::key_only(Key::Q), "Quit", || std::process::exit(0))
        .shortcut(Shortcut::key_only(Key::Escape), "Quit", {
            let show_modal = show_modal.clone();
            move || {
                // Only exit if modal is closed (modal handles its own Escape)
                if !show_modal.get() {
                    std::process::exit(0);
                }
            }
        })
        .shortcut(Shortcut::new(Modifier::Primary, Key::D), "Toggle Dark Mode", {
            let dark_mode = dark_mode.clone();
            move || dark_mode.update(|d| *d = !*d)
        })
        .build({
            let dark_mode = dark_mode.clone();
            let show_modal = show_modal.clone();

            move |_cx| {
                lumina_ui::example_scenes::overlay_demo::scene(dark_mode.get(), &show_modal)
            }
        })
        .run();
}
