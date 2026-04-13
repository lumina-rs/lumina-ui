//! Glass Workshop — interactive material inspector.
//!
//! Layered glass panels over a patterned backdrop, with live property controls
//! on the side. Opens to the `clipped_backdrop_nested_two_panels` golden's
//! layout: two glass_clear panels (upper rotated 25°) with a red rectangle
//! and blue→red gradient circle between them.
//!
//! This commit ships the canvas + stub inspector; selection, full inspector,
//! presets, and goldens arrive in later commits. See
//! `docs/GLASS_WORKSHOP_PLAN.md` for the sequence.
//!
//! # Running
//!
//! ```bash
//! cargo run --example glass_workshop
//! ```
//!
//! # Controls
//!
//! - **Mouse drag**: move any element.
//! - **Alt + drag**: rotate focused element.
//! - **Arrow keys** (when focused): rotate ±1° (hold Shift for 15°).
//! - **Escape**: quit.

use lumina::{Key, Shortcut};
use lumina_ui::example_scenes::glass_workshop::{scene, WorkshopState};

fn main() {
    let state = WorkshopState::default_scene();

    lumina_ui::app("Glass Workshop — lumina-ui")
        .size(1100, 720)
        .min_size(700, 500)
        .global_shortcut(Shortcut::key_only(Key::Escape), "Quit", || std::process::exit(0))
        .build({
            let state = state.clone();
            move |_cx| scene(&state)
        })
        .run();
}
