//! Effects Showcase — Material Effect Test Bench
//!
//! Each page shows one material effect applied to a variety of shapes:
//! circles, pills, hexagons, stars, rounded rects, and more.
//!
//! # Controls
//!
//! - **Left/Right** — Page through effects
//! - **⌘D** — Toggle dark/light theme
//! - **Mouse** — Move over shapes for cursor-tracking effects
//! - **Q/Escape** — Quit

use lumina::ColorScheme;
use lumina_ui::prelude::*;

// =============================================================================
// Main
// =============================================================================

fn main() {
    let total = lumina_ui::example_scenes::effects_showcase::effect_catalog().len();

    let dark_mode = Signal::new(true);
    let page = Signal::new(0usize);

    lumina_ui::app("Effects Showcase — Lumina UI")
        .size(900, 700)
        .min_size(700, 550)
        .shortcut(Shortcut::key_only(Key::Escape), "Quit", || {
            std::process::exit(0)
        })
        .shortcut(Shortcut::key_only(Key::Q), "Quit", || std::process::exit(0))
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            {
                let dark_mode = dark_mode.clone();
                move || dark_mode.update(|d| *d = !*d)
            },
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
            let dark_mode = dark_mode.clone();
            let page = page.clone();

            move |_cx| {
                let dark = dark_mode.get();
                let cur_page = page.get();

                ThemeContext::set_current(if dark {
                    ThemeContext::from_color_scheme(ColorScheme::Dark)
                } else {
                    ThemeContext::from_color_scheme(ColorScheme::Light)
                });

                lumina_ui::example_scenes::effects_showcase::scene(dark, cur_page)
            }
        })
        .run()
        .expect("failed to run app");
}
