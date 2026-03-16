//! Self-contained Menu System Demo
//!
//! Isolated menu bar for debugging hover, submenu, and keyboard navigation.
//!
//! ```bash
//! cargo run --example menu_demo --features overlays
//! ```

use lumina::ColorScheme;
use lumina_ui::prelude::*;

use winit::keyboard::KeyCode;

fn main() {
    let dark_mode = Signal::new(ColorScheme::detect().is_dark());

    lumina_ui::app("Menu Demo")
        .size(700, 500)
        .min_size(400, 200)
        .shortcut(KeyCode::KeyQ, || std::process::exit(0))
        .shortcut(KeyCode::KeyD, {
            let dark_mode = dark_mode.clone();
            move || dark_mode.update(|d| *d = !*d)
        })
        .build({
            let dark_mode = dark_mode.clone();

            move |_cx| {
                let dark = dark_mode.get();

                ThemeContext::set_current(if dark {
                    ThemeContext::from_color_scheme(ColorScheme::Dark)
                } else {
                    ThemeContext::from_color_scheme(ColorScheme::Light)
                });

                let theme = ThemeContext::current_theme();
                let colors = theme.colors();

                let bar = menu_bar(vec![
                    menu_bar_item(
                        "File",
                        vec![
                            menu_item("New").shortcut("⌘N").into(),
                            menu_item("Open…").shortcut("⌘O").into(),
                            menu_item("Open Recent")
                                .submenu(vec![
                                    menu_item("project.rs").into(),
                                    menu_item("main.rs").shortcut("⌘Z").into(),
                                    menu_item("lib.rs").shortcut("⇧⌘Z").into(),
                                ])
                                .into(),
                            menu_separator(),
                            menu_item("Save").shortcut("⌘S").into(),
                            menu_item("Save As…").shortcut("⇧⌘S").into(),
                        ],
                    ),
                    menu_bar_item(
                        "Edit",
                        vec![
                            menu_item("Undo").shortcut("⌘Z").into(),
                            menu_item("Redo").shortcut("⇧⌘Z").disabled(true).into(),
                            menu_separator(),
                            menu_item("Cut").shortcut("⌘X").into(),
                            menu_item("Copy").shortcut("⌘C").into(),
                            menu_item("Paste").shortcut("⌘V").into(),
                        ],
                    ),
                    menu_bar_item(
                        "View",
                        vec![
                            menu_item("Sidebar").checked(true).into(),
                            menu_item("Toolbar").checked(true).into(),
                            menu_item("Status Bar").checked(false).into(),
                            menu_separator(),
                            menu_item("Zoom In").shortcut("⌘+").into(),
                            menu_item("Zoom Out").shortcut("⌘-").into(),
                        ],
                    ),
                    menu_bar_item(
                        "Help",
                        vec![
                            menu_item("Documentation").into(),
                            menu_item("Release Notes").into(),
                            menu_separator(),
                            menu_item("About").into(),
                        ],
                    ),
                ])
                .build();

                let mode_label = if dark { "Dark Mode" } else { "Light Mode" };

                vstack([
                    label("Menu Demo")
                        .font_size(20.0)
                        .color(colors.text)
                        .build(),
                    label(mode_label)
                        .font_size(12.0)
                        .color(colors.text_secondary)
                        .build(),
                    bar,
                    View::new().style(Style::new().flex_grow(1.0)),
                    label("D: toggle theme  |  Q: quit")
                        .font_size(11.0)
                        .color(colors.text_secondary)
                        .build(),
                ])
                .gap(8.0)
                .padding(24.0)
                .build()
            }
        })
        .run();
}
