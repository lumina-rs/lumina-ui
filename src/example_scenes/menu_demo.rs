//! Scene function for `examples/menu_demo.rs`.

use lumina::{ColorScheme, Key, Modifier, Shortcut, Signal, Style, View};

use crate::layout::{label, vstack};
use crate::theme::{Space, ThemeContext};
use crate::widgets::{menu_bar, menu_bar_item, menu_item, menu_separator};

/// Persistent reactive state for the menu demo.
#[derive(Clone)]
pub struct MenuDemoState {
    /// Human-readable description of the most recent menu action or shortcut.
    pub last_action: Signal<String>,
    /// Whether `View → Sidebar` is checked.
    pub show_sidebar: Signal<bool>,
    /// Whether `View → Toolbar` is checked.
    pub show_toolbar: Signal<bool>,
    /// Whether `View → Status Bar` is checked.
    pub show_status_bar: Signal<bool>,
    /// Current zoom percentage controlled by `View → Zoom In / Out`.
    pub zoom_percent: Signal<i32>,
    /// Enabled state for `Edit → Redo` (enabled after `Undo` is triggered).
    pub can_redo: Signal<bool>,
}

impl Default for MenuDemoState {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuDemoState {
    /// Creates default state for the menu demo.
    pub fn new() -> Self {
        Self {
            last_action: Signal::new("None yet — choose a menu item or shortcut".to_string()),
            show_sidebar: Signal::new(true),
            show_toolbar: Signal::new(true),
            show_status_bar: Signal::new(false),
            zoom_percent: Signal::new(100),
            can_redo: Signal::new(false),
        }
    }

    /// Records a named action in the status banner.
    pub fn trigger(&self, name: &str) {
        self.last_action.set(name.to_string());
    }

    /// Triggers Undo and enables Redo.
    pub fn undo(&self) {
        self.can_redo.set(true);
        self.last_action.set("Edit → Undo".to_string());
    }

    /// Triggers Redo if currently enabled.
    pub fn redo(&self) {
        if self.can_redo.get_untracked() {
            self.can_redo.set(false);
            self.last_action.set("Edit → Redo".to_string());
        }
    }

    /// Steps zoom up by 10% (capped at 200%).
    pub fn zoom_in(&self) {
        let next = (self.zoom_percent.get_untracked() + 10).min(200);
        self.zoom_percent.set(next);
        self.last_action.set(format!("View → Zoom In ({next}%)"));
    }

    /// Steps zoom down by 10% (floored at 50%).
    pub fn zoom_out(&self) {
        let next = (self.zoom_percent.get_untracked() - 10).max(50);
        self.zoom_percent.set(next);
        self.last_action.set(format!("View → Zoom Out ({next}%)"));
    }
}

/// Builds the menu demo view.
///
/// The example creates `MenuDemoState` and wires matching keyboard shortcuts;
/// this function builds the view for a single frame.
pub fn scene(dark: bool, state: &MenuDemoState) -> View {
    ThemeContext::set_current(if dark {
        ThemeContext::from_color_scheme(ColorScheme::Dark)
    } else {
        ThemeContext::from_color_scheme(ColorScheme::Light)
    });

    let action = |name: &'static str| {
        let state = state.clone();
        move || state.trigger(name)
    };

    let sidebar_on = state.show_sidebar.get();
    let toolbar_on = state.show_toolbar.get();
    let status_bar_on = state.show_status_bar.get();
    let can_redo = state.can_redo.get();
    let zoom_pct = state.zoom_percent.get();

    let bar = menu_bar(vec![
        menu_bar_item(
            "File",
            vec![
                menu_item("New")
                    .shortcut(Shortcut::new_file())
                    .action(action("File → New"))
                    .into(),
                menu_item("Open…")
                    .shortcut(Shortcut::open())
                    .action(action("File → Open…"))
                    .into(),
                menu_item("Open Recent")
                    .submenu(vec![
                        menu_item("project.rs")
                            .action(action("File → Open Recent → project.rs"))
                            .into(),
                        menu_item("main.rs")
                            .action(action("File → Open Recent → main.rs"))
                            .into(),
                        menu_item("lib.rs")
                            .action(action("File → Open Recent → lib.rs"))
                            .into(),
                    ])
                    .into(),
                menu_separator(),
                menu_item("Save")
                    .shortcut(Shortcut::save())
                    .action(action("File → Save"))
                    .into(),
                menu_item("Save As…")
                    .shortcut(Shortcut::with_modifiers(
                        [Modifier::Primary, Modifier::Shift],
                        Key::S,
                    ))
                    .action(action("File → Save As…"))
                    .into(),
            ],
        ),
        menu_bar_item(
            "Edit",
            vec![
                menu_item("Undo")
                    .shortcut(Shortcut::undo())
                    .action({
                        let state = state.clone();
                        move || state.undo()
                    })
                    .into(),
                menu_item("Redo")
                    .shortcut(Shortcut::redo())
                    .disabled(!can_redo)
                    .action({
                        let state = state.clone();
                        move || state.redo()
                    })
                    .into(),
                menu_separator(),
                menu_item("Cut")
                    .shortcut(Shortcut::cut())
                    .action(action("Edit → Cut"))
                    .into(),
                menu_item("Copy")
                    .shortcut(Shortcut::copy())
                    .action(action("Edit → Copy"))
                    .into(),
                menu_item("Paste")
                    .shortcut(Shortcut::paste())
                    .action(action("Edit → Paste"))
                    .into(),
            ],
        ),
        menu_bar_item(
            "View",
            vec![
                menu_item("Sidebar")
                    .checked(sidebar_on)
                    .action({
                        let state = state.clone();
                        move || {
                            let next = !state.show_sidebar.get_untracked();
                            state.show_sidebar.set(next);
                            state.trigger(if next {
                                "View → Sidebar (shown)"
                            } else {
                                "View → Sidebar (hidden)"
                            });
                        }
                    })
                    .into(),
                menu_item("Toolbar")
                    .checked(toolbar_on)
                    .action({
                        let state = state.clone();
                        move || {
                            let next = !state.show_toolbar.get_untracked();
                            state.show_toolbar.set(next);
                            state.trigger(if next {
                                "View → Toolbar (shown)"
                            } else {
                                "View → Toolbar (hidden)"
                            });
                        }
                    })
                    .into(),
                menu_item("Status Bar")
                    .checked(status_bar_on)
                    .action({
                        let state = state.clone();
                        move || {
                            let next = !state.show_status_bar.get_untracked();
                            state.show_status_bar.set(next);
                            state.trigger(if next {
                                "View → Status Bar (shown)"
                            } else {
                                "View → Status Bar (hidden)"
                            });
                        }
                    })
                    .into(),
                menu_separator(),
                menu_item("Zoom In")
                    .shortcut(Shortcut::new(Modifier::Primary, Key::Plus))
                    .action({
                        let state = state.clone();
                        move || state.zoom_in()
                    })
                    .into(),
                menu_item("Zoom Out")
                    .shortcut(Shortcut::new(Modifier::Primary, Key::Minus))
                    .action({
                        let state = state.clone();
                        move || state.zoom_out()
                    })
                    .into(),
            ],
        ),
        menu_bar_item(
            "Help",
            vec![
                menu_item("Documentation")
                    .action(action("Help → Documentation"))
                    .into(),
                menu_item("Release Notes")
                    .action(action("Help → Release Notes"))
                    .into(),
                menu_separator(),
                menu_item("About").action(action("Help → About")).into(),
            ],
        ),
    ])
    .build();

    let colors = ThemeContext::current_theme().colors().clone();
    let mode_label = if dark { "Dark Mode" } else { "Light Mode" };
    let on_off = |b: bool| if b { "On" } else { "Off" };

    let status_banner = View::new()
        .style(
            Style::new()
                .column()
                .gap(Space::Xs)
                .padding(Space::Md)
                .background(colors.surface)
                .corner_radius(lumina::Radius::Md)
                .border(1.0, colors.border),
        )
        .child(
            label(format!("Last action: {}", state.last_action.get()))
                .body()
                .color(colors.text)
                .build(),
        )
        .child(
            label(format!(
                "Sidebar: {}  ·  Toolbar: {}  ·  Status Bar: {}  ·  Zoom: {}%",
                on_off(sidebar_on),
                on_off(toolbar_on),
                on_off(status_bar_on),
                zoom_pct,
            ))
            .caption()
            .build(),
        );

    vstack([
        label("Menu Demo").title().into(),
        label(mode_label).caption().into(),
        bar,
        status_banner,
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
