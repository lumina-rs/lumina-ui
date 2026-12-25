//! Select widget theme playground.
//!
//! Demonstrates a single select dropdown with toggleable theme settings:
//! highlight inset, menu corner radius, item radius, and border width.
//!
//! # Running
//!
//! ```bash
//! cargo ex select_demo
//! ```
//!
//! # Controls
//!
//! - **Click**: Open dropdown and pick an option, or drag theme sliders
//! - **⌘D**: Toggle dark/light theme
//! - **Q / Esc**: Quit

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lumina::{Key, Modifier, Shortcut, Signal};
use lumina_ui::WidgetIcons;

fn main() {
    let selected = Signal::new(Some(1usize));
    let open = Signal::new(false);

    let menu_radius = Signal::new(8.0f32);
    let menu_border = Signal::new(0.5f32);
    let item_radius = Signal::new(0.0f32);
    let highlight_inset = Signal::new(0.0f32);

    lumina_ui::app("Select Theme Playground")
        .size(700, 580)
        .min_size(500, 440)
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
        .build({
            let selected = selected.clone();
            let open = open.clone();
            let menu_radius = menu_radius.clone();
            let menu_border = menu_border.clone();
            let item_radius = item_radius.clone();
            let highlight_inset = highlight_inset.clone();

            move |_cx| {
                let dark = lumina_ui::preferences().color_scheme.is_dark();
                let icons = WidgetIcons::current();
                lumina_ui::example_scenes::select_demo::scene(
                    dark,
                    &selected,
                    &open,
                    &menu_radius,
                    &menu_border,
                    &item_radius,
                    &highlight_inset,
                    icons,
                )
            }
        })
        .run()
        .expect("failed to run app");
}
