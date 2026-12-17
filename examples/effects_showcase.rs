//! Effects Showcase — Material Effect Test Bench
//!
//! Each page shows one material effect applied to a variety of shapes:
//! circles, pills, hexagons, stars, rounded rects, and more.
//!
//! # Running
//!
//! ```bash
//! cargo ex effects_showcase
//! ```
//!
//! # Controls
//!
//! - **Left/Right** — Page through effects
//! - **⌘D** — Toggle dark/light theme
//! - **Mouse** — Move over shapes for cursor-tracking effects
//! - **Q/Escape** — Quit

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lumina_ui::prelude::*;

// =============================================================================
// Main
// =============================================================================

fn main() {
    let total = lumina_ui::example_scenes::effects_showcase::effect_catalog().len();

    let page = Signal::new(0usize);

    lumina_ui::app("Effects Showcase — Lumina UI")
        .size(900, 700)
        .min_size(700, 550)
        .shortcut(
            Shortcut::key_only(Key::Escape),
            "Quit",
            lumina_ui::request_close,
        )
        .shortcut(Shortcut::key_only(Key::Q), "Quit", lumina_ui::request_close)
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            lumina_ui::toggle_color_scheme,
        )
        .shortcut(Shortcut::key_only(Key::Right), "Next Effect", {
            let page = page.clone();
            move || {
                let cur = page.get();
                page.set(if cur + 1 < total { cur + 1 } else { 0 });
            }
        })
        .shortcut(Shortcut::key_only(Key::Left), "Previous Effect", {
            let page = page.clone();
            move || {
                let cur = page.get();
                page.set(if cur > 0 { cur - 1 } else { total - 1 });
            }
        })
        .build({
            let page = page.clone();

            move |_cx| {
                let dark = lumina_ui::preferences().color_scheme.is_dark();
                let cur_page = page.get();

                lumina_ui::example_scenes::effects_showcase::scene(dark, cur_page)
            }
        })
        .run()
        .expect("failed to run app");
}
