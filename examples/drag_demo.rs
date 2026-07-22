//! Drag and Drop Demo
//!
//! Demonstrates lumina-ui's drag-and-drop convenience layer:
//! - `draggable()` builder for drag sources with theme styling
//! - `drop_zone()` builder for drop targets with highlight feedback
//! - `drag_preview()` for floating cursor-tracking ghost images
//! - `on_frame()` to read drag position from ViewTree each frame
//! - Dark/light theme switching
//!
//! # Running
//!
//! ```bash
//! cargo run --example drag_demo
//! ```
//!
//! # Controls
//!
//! - **Mouse**: Drag colored cards from the top row into the slots below
//! - **⌘D**: Toggle dark/light mode
//! - **R**: Reset all slots
//! - **Escape**: Quit

use lumina::{Key, Modifier, Shortcut, Signal};
use lumina_ui::example_scenes::drag_demo::CardPayload;

// =============================================================================
// Main
// =============================================================================

fn main() {
    let dark_mode = Signal::new(lumina::ColorScheme::detect().is_dark());
    let slots: Signal<Vec<Option<CardPayload>>> = Signal::new(vec![None; 5]);
    let drag_pos: Signal<Option<[f32; 2]>> = Signal::new(None);
    let last_source: Signal<Option<CardPayload>> = Signal::new(None);

    lumina_ui::app("Drag & Drop Demo — lumina-ui")
        .size(740, 420)
        .min_size(500, 350)
        .global_shortcut(Shortcut::key_only(Key::Escape), "Quit", || {
            std::process::exit(0)
        })
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            {
                let dark_mode = dark_mode.clone();
                move || dark_mode.update(|d| *d = !*d)
            },
        )
        .shortcut(Shortcut::key_only(Key::R), "Reset Slots", {
            let slots = slots.clone();
            move || slots.set(vec![None; 5])
        })
        .on_frame({
            let drag_pos = drag_pos.clone();
            move |tree| {
                drag_pos.set(tree.drag_position());
            }
        })
        .build({
            let dark_mode = dark_mode.clone();
            let slots = slots.clone();
            let drag_pos = drag_pos.clone();
            let last_source = last_source.clone();
            move |_ctx: &lumina_ui::AppContext| {
                lumina_ui::example_scenes::drag_demo::scene(
                    dark_mode.get(),
                    &slots,
                    &drag_pos,
                    &last_source,
                )
            }
        })
        .run()
        .expect("failed to run app");
}
