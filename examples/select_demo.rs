//! Select widget theme playground.
//!
//! Demonstrates a single select dropdown with toggleable theme settings:
//! highlight inset, menu corner radius, item radius, and border width.
//!
//! # Running
//!
//! ```bash
//! cargo run --example select_demo
//! ```

use lumina::{ColorScheme, Signal};
use winit::keyboard::KeyCode;

fn main() {
    let dark_mode = Signal::new(ColorScheme::detect().is_dark());
    let selected = Signal::new(Some(1usize));
    let open = Signal::new(false);

    let menu_radius = Signal::new(8.0f32);
    let menu_border = Signal::new(0.5f32);
    let item_radius = Signal::new(0.0f32);
    let highlight_inset = Signal::new(0.0f32);

    lumina_ui::app("Select Theme Playground")
        .size(700, 500)
        .min_size(500, 400)
        .shortcut(KeyCode::Escape, || std::process::exit(0))
        .shortcut(KeyCode::KeyQ, || std::process::exit(0))
        .shortcut({
            let dark_mode = dark_mode.clone();
            KeyCode::KeyD
        }, {
            let dark_mode = dark_mode.clone();
            move || dark_mode.update(|d| *d = !*d)
        })
        .build({
            let dark_mode = dark_mode.clone();
            let selected = selected.clone();
            let open = open.clone();
            let menu_radius = menu_radius.clone();
            let menu_border = menu_border.clone();
            let item_radius = item_radius.clone();
            let highlight_inset = highlight_inset.clone();

            move |_cx| {
                let dark = dark_mode.get();
                lumina_ui::example_scenes::select_demo::scene(dark, &selected, &open, &menu_radius, &menu_border, &item_radius, &highlight_inset, &dark_mode)
            }
        })
        .run();
}
