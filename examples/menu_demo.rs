//! Self-contained Menu System Demo
//!
//! Demonstrates `AppBuilder::menu_bar(...)` (native screen-top menu bar on
//! macOS, drawn bar on Windows/Linux/web) with reactive menu items, unified
//! shortcuts, and `StandardCommand` responder routing. Pass `--drawn` to force
//! the in-window drawn bar on macOS.
//!
//! ```bash
//! cargo ex menu_demo
//! cargo ex menu_demo -- --drawn
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lumina_ui::example_scenes::menu_demo::{MenuDemoState, body, menu_bar_items};
use lumina_ui::prelude::*;
use lumina_ui::widgets::{TextFieldState, text_input};

fn main() {
    let state = MenuDemoState::new();
    let scratchpad = TextFieldState::new("Focus here and try Edit → Cut / Copy / Paste / Undo");
    let force_drawn = std::env::args().any(|a| a == "--drawn");

    lumina_ui::app("Menu Demo")
        .size(700, 460)
        .min_size(400, 260)
        .menu_bar_style(if force_drawn {
            MenuBarStyle::Drawn
        } else {
            MenuBarStyle::Platform
        })
        .menu_bar({
            let state = state.clone();
            move |_cx| menu_bar_items(&state)
        })
        .on_command({
            let state = state.clone();
            move |cmd| {
                match cmd {
                    StandardCommand::Undo => state.undo(),
                    StandardCommand::Redo => state.redo(),
                    StandardCommand::Cut => state.trigger("Document ← Cut"),
                    StandardCommand::Copy => state.trigger("Document ← Copy"),
                    StandardCommand::Paste => state.trigger("Document ← Paste"),
                    StandardCommand::SelectAll => state.trigger("Document ← Select All"),
                    _ => return false,
                }
                true
            }
        })
        .shortcut(Shortcut::key_only(Key::Q), "Quit", lumina_ui::request_close)
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            lumina_ui::toggle_color_scheme,
        )
        .build({
            let state = state.clone();
            let scratchpad = scratchpad.clone();
            move |_cx| {
                let copy_key = Shortcut::copy().display();
                let paste_key = Shortcut::paste().display();
                let undo_key = Shortcut::undo().display();
                vstack([
                    body(lumina_ui::preferences().color_scheme.is_dark(), &state),
                    vstack([
                        label("Notes Scratchpad").caption().build(),
                        text_input(&scratchpad)
                            .key("scratchpad")
                            .placeholder(format!(
                                "Type here, then use Edit menu or {copy_key} / {paste_key} / {undo_key}"
                            ))
                            .build(),
                    ])
                    .gap(Space::Xs)
                    .padding(Space::Xl)
                    .build(),
                ])
                .build()
            }
        })
        .run()
        .expect("failed to run app");
}
