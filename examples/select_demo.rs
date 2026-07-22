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

use std::cell::Cell;
use std::rc::Rc;

use lumina::{ColorScheme, Key, Modifier, Shortcut, Signal};
use lumina_ui::WidgetIcons;

fn main() {
    let dark_mode = Signal::new(ColorScheme::detect().is_dark());
    let selected = Signal::new(Some(1usize));
    let open = Signal::new(false);

    let menu_radius = Signal::new(8.0f32);
    let menu_border = Signal::new(0.5f32);
    let item_radius = Signal::new(0.0f32);
    let highlight_inset = Signal::new(0.0f32);

    let widget_icons: Rc<Cell<Option<WidgetIcons>>> = Rc::new(Cell::new(None));

    lumina_ui::app("Select Theme Playground")
        .size(700, 500)
        .min_size(500, 400)
        .on_setup({
            let icons = widget_icons.clone();
            move |cx| {
                #[cfg(feature = "svg")]
                {
                    icons.set(WidgetIcons::load(cx.renderer, 16));
                }
                let _ = cx;
            }
        })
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
        .build({
            let dark_mode = dark_mode.clone();
            let selected = selected.clone();
            let open = open.clone();
            let menu_radius = menu_radius.clone();
            let menu_border = menu_border.clone();
            let item_radius = item_radius.clone();
            let highlight_inset = highlight_inset.clone();
            let widget_icons = widget_icons.clone();

            move |_cx| {
                let dark = dark_mode.get();
                let icons = widget_icons.get();
                lumina_ui::example_scenes::select_demo::scene(
                    dark,
                    &selected,
                    &open,
                    &menu_radius,
                    &menu_border,
                    &item_radius,
                    &highlight_inset,
                    &dark_mode,
                    icons,
                )
            }
        })
        .run()
        .expect("failed to run app");
}
