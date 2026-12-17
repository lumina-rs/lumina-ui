//! High-Level Overlay Components Demo
//!
//! Demonstrates the new declarative overlay API with:
//! - Modal with trigger button and content builder
//! - Tooltips on hover
//!
//! **Key Feature:** Zero overlay-specific code in the event loop!
//! The app runner installs `set_overlay_resolver()` automatically, and the
//! engine dismisses the topmost overlay on Escape — note there is no Escape
//! shortcut wired below; pressing Escape with the modal open closes it for free.
//!
//! # Running
//!
//! ```bash
//! cargo ex overlay_demo
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lumina::{Key, Modifier, Shortcut, Signal};

fn main() {
    let show_modal = Signal::new(false);
    let status = Signal::new("Ready".to_string());

    lumina_ui::app("High-Level Overlay Demo")
        .size(800, 600)
        .min_size(400, 300)
        .shortcut(Shortcut::key_only(Key::Q), "Quit", lumina_ui::request_close)
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            lumina_ui::toggle_color_scheme,
        )
        .shortcut(Shortcut::save(), "Save Document", {
            let status = status.clone();
            move || status.set("Document saved (shortcut).".to_string())
        })
        .build({
            let show_modal = show_modal.clone();
            let status = status.clone();

            move |_cx| {
                lumina_ui::example_scenes::overlay_demo::scene(
                    lumina_ui::preferences().color_scheme.is_dark(),
                    &show_modal,
                    &status,
                )
            }
        })
        .run()
        .expect("failed to run app");
}
