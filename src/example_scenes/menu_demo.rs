//! Scene function for `examples/menu_demo.rs`.

use lumina::{AlignItems, Key, Modifier, Shortcut, Signal, View};

use crate::WidgetIcons;
use crate::layout::{hstack, label, spacer, vstack};
use crate::theme::Space;
use crate::widgets::{
    ButtonVariant, MenuBarItem, button, menu_bar, menu_bar_item, menu_item, menu_separator,
};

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
        }
    }

    /// Records a named action in the status banner.
    pub fn trigger(&self, name: &str) {
        self.last_action.set(name.to_string());
    }

    /// Triggers Undo.
    pub fn undo(&self) {
        self.last_action.set("Edit → Undo".to_string());
    }

    /// Triggers Redo.
    pub fn redo(&self) {
        self.last_action.set("Edit → Redo".to_string());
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

/// Builds the menu bar items for [`scene`] and `examples/menu_demo.rs`.
pub fn menu_bar_items(state: &MenuDemoState) -> Vec<MenuBarItem> {
    let action = |name: &'static str| {
        let state = state.clone();
        move || state.trigger(name)
    };

    let sidebar_on = state.show_sidebar.get();
    let toolbar_on = state.show_toolbar.get();
    let status_bar_on = state.show_status_bar.get();

    vec![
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
                            .key("project.rs")
                            .action(action("File → Open Recent → project.rs"))
                            .into(),
                        menu_item("main.rs")
                            .key("main.rs")
                            .action(action("File → Open Recent → main.rs"))
                            .into(),
                        menu_item("lib.rs")
                            .key("lib.rs")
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
        crate::widgets::edit_menu(),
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
    ]
}

/// Builds the body of the menu demo without an inline menu bar, for apps using
/// [`AppBuilder::menu_bar`](crate::AppBuilder::menu_bar).
pub fn body(dark: bool, state: &MenuDemoState) -> View {
    let sidebar_on = state.show_sidebar.get();
    let toolbar_on = state.show_toolbar.get();
    let status_bar_on = state.show_status_bar.get();
    let zoom_pct = state.zoom_percent.get();

    let mode_label = if dark { "Dark Mode" } else { "Light Mode" };
    let on_off = |b: bool| if b { "On" } else { "Off" };
    let theme_hint = Shortcut::new(Modifier::Primary, Key::D).display();
    let quit_hint = Shortcut::key_only(Key::Q).display();

    let status_banner = crate::widgets::panel()
        .gap(Space::Xs)
        .padding(Space::Md)
        .corner_radius(lumina::Radius::Md)
        .build(vec![
            label(format!("Last action: {}", state.last_action.get()))
                .body()
                .build(),
            label(format!(
                "Sidebar: {}  ·  Toolbar: {}  ·  Status Bar: {}  ·  Zoom: {}%",
                on_off(sidebar_on),
                on_off(toolbar_on),
                on_off(status_bar_on),
                zoom_pct,
            ))
            .caption()
            .build(),
        ]);

    let header = hstack([
        vstack([
            label("Menu Demo").title().into(),
            label(mode_label).caption().into(),
        ])
        .gap(Space::Xs)
        .build(),
        spacer().into(),
        button(if dark { "Light" } else { "Dark" })
            .variant(ButtonVariant::Secondary)
            .icon(WidgetIcons::pick_or(|i| i.palette, '*'))
            .build()
            .on_click(crate::toggle_color_scheme),
    ])
    .align(AlignItems::Center)
    .build();

    vstack([
        header,
        status_banner,
        spacer().into(),
        label(format!("{theme_hint}: Toggle theme  ·  {quit_hint}: Quit"))
            .caption()
            .into(),
    ])
    .gap(Space::Md)
    .padding(Space::Xl)
    .build()
}

/// Builds the menu demo view with an inline drawn menu bar (used by headless
/// smoke tests).
pub fn scene(dark: bool, state: &MenuDemoState) -> View {
    let sidebar_on = state.show_sidebar.get();
    let toolbar_on = state.show_toolbar.get();
    let status_bar_on = state.show_status_bar.get();
    let zoom_pct = state.zoom_percent.get();

    let bar = menu_bar(menu_bar_items(state)).build();

    let mode_label = if dark { "Dark Mode" } else { "Light Mode" };
    let on_off = |b: bool| if b { "On" } else { "Off" };
    let theme_hint = Shortcut::new(Modifier::Primary, Key::D).display();
    let quit_hint = Shortcut::key_only(Key::Q).display();

    let status_banner = crate::widgets::panel()
        .gap(Space::Xs)
        .padding(Space::Md)
        .corner_radius(lumina::Radius::Md)
        .build(vec![
            label(format!("Last action: {}", state.last_action.get()))
                .body()
                .build(),
            label(format!(
                "Sidebar: {}  ·  Toolbar: {}  ·  Status Bar: {}  ·  Zoom: {}%",
                on_off(sidebar_on),
                on_off(toolbar_on),
                on_off(status_bar_on),
                zoom_pct,
            ))
            .caption()
            .build(),
        ]);

    vstack([
        label("Menu Demo").title().into(),
        label(mode_label).caption().into(),
        bar,
        status_banner,
        spacer().into(),
        label(format!("{theme_hint}: Toggle theme  ·  {quit_hint}: Quit"))
            .caption()
            .into(),
    ])
    .gap(Space::Md)
    .padding(Space::Xl)
    .build()
}
