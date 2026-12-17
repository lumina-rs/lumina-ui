//! Self-contained Menu System Demo
//!
//! Isolated menu bar for debugging hover, submenu, and keyboard navigation.
//!
//! ```bash
//! cargo ex menu_demo
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lumina_ui::example_scenes::menu_demo::MenuDemoState;
use lumina_ui::prelude::*;

fn main() {
    let state = MenuDemoState::new();

    lumina_ui::app("Menu Demo")
        .size(700, 500)
        .min_size(400, 200)
        .shortcut(Shortcut::key_only(Key::Q), "Quit", lumina_ui::request_close)
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            lumina_ui::toggle_color_scheme,
        )
        .shortcut(Shortcut::new_file(), "New", {
            let state = state.clone();
            move || state.trigger("File → New (shortcut)")
        })
        .shortcut(Shortcut::open(), "Open", {
            let state = state.clone();
            move || state.trigger("File → Open… (shortcut)")
        })
        .shortcut(Shortcut::save(), "Save", {
            let state = state.clone();
            move || state.trigger("File → Save (shortcut)")
        })
        .shortcut(
            Shortcut::with_modifiers([Modifier::Primary, Modifier::Shift], Key::S),
            "Save As",
            {
                let state = state.clone();
                move || state.trigger("File → Save As… (shortcut)")
            },
        )
        .shortcut(Shortcut::undo(), "Undo", {
            let state = state.clone();
            move || state.undo()
        })
        .shortcut(Shortcut::redo(), "Redo", {
            let state = state.clone();
            move || state.redo()
        })
        .shortcut(Shortcut::cut(), "Cut", {
            let state = state.clone();
            move || state.trigger("Edit → Cut (shortcut)")
        })
        .shortcut(Shortcut::copy(), "Copy", {
            let state = state.clone();
            move || state.trigger("Edit → Copy (shortcut)")
        })
        .shortcut(Shortcut::paste(), "Paste", {
            let state = state.clone();
            move || state.trigger("Edit → Paste (shortcut)")
        })
        .shortcut(Shortcut::new(Modifier::Primary, Key::Plus), "Zoom In", {
            let state = state.clone();
            move || state.zoom_in()
        })
        .shortcut(Shortcut::new(Modifier::Primary, Key::Minus), "Zoom Out", {
            let state = state.clone();
            move || state.zoom_out()
        })
        .build({
            let state = state.clone();
            move |_cx| {
                lumina_ui::example_scenes::menu_demo::scene(
                    lumina_ui::preferences().color_scheme.is_dark(),
                    &state,
                )
            }
        })
        .run()
        .expect("failed to run app");
}
