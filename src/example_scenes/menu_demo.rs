//! Scene function for `examples/menu_demo.rs`.

use lumina::{ColorScheme, Key, Modifier, Shortcut, Style, View};

use crate::layout::{label, vstack};
use crate::theme::{Space, ThemeContext};
use crate::widgets::{menu_bar, menu_bar_item, menu_item, menu_separator};

/// Builds the menu demo view.
///
/// The example creates `dark_mode` signal and keyboard shortcuts; this
/// function only builds the view for a single frame.
pub fn scene(dark: bool) -> View {
    ThemeContext::set_current(if dark {
        ThemeContext::from_color_scheme(ColorScheme::Dark)
    } else {
        ThemeContext::from_color_scheme(ColorScheme::Light)
    });

    let bar = menu_bar(vec![
        menu_bar_item(
            "File",
            vec![
                menu_item("New").shortcut(Shortcut::new_file()).into(),
                menu_item("Open…").shortcut(Shortcut::open()).into(),
                menu_item("Open Recent")
                    .submenu(vec![
                        menu_item("project.rs").into(),
                        menu_item("main.rs").shortcut(Shortcut::undo()).into(),
                        menu_item("lib.rs").shortcut(Shortcut::redo()).into(),
                    ])
                    .into(),
                menu_separator(),
                menu_item("Save").shortcut(Shortcut::save()).into(),
                menu_item("Save As…")
                    .shortcut(Shortcut::with_modifiers(
                        [Modifier::Primary, Modifier::Shift],
                        Key::S,
                    ))
                    .into(),
            ],
        ),
        menu_bar_item(
            "Edit",
            vec![
                menu_item("Undo").shortcut(Shortcut::undo()).into(),
                menu_item("Redo")
                    .shortcut(Shortcut::redo())
                    .disabled(true)
                    .into(),
                menu_separator(),
                menu_item("Cut").shortcut(Shortcut::cut()).into(),
                menu_item("Copy").shortcut(Shortcut::copy()).into(),
                menu_item("Paste").shortcut(Shortcut::paste()).into(),
            ],
        ),
        menu_bar_item(
            "View",
            vec![
                menu_item("Sidebar").checked(true).into(),
                menu_item("Toolbar").checked(true).into(),
                menu_item("Status Bar").checked(false).into(),
                menu_separator(),
                menu_item("Zoom In")
                    .shortcut(Shortcut::new(Modifier::Primary, Key::Plus))
                    .into(),
                menu_item("Zoom Out")
                    .shortcut(Shortcut::new(Modifier::Primary, Key::Minus))
                    .into(),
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
        label("Menu Demo").title().into(),
        label(mode_label).caption().into(),
        bar,
        View::new().style(Style::new().flex_grow(1.0)),
        label("\u{2318}D: toggle theme  |  Q: quit")
            .caption()
            .into(),
    ])
    .gap(Space::Md)
    .padding(Space::Xl)
    .build()
    .with_style(|s| {
        let bg = ThemeContext::current_theme().colors().background;
        s.width_percent(100.0).height_percent(100.0).background(bg)
    })
}
