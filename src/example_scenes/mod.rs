//! Example scene functions for smoke testing.
//!
//! Each submodule contains a `scene(...)` function that builds the same view
//! tree as the corresponding example's build closure. This allows both the
//! interactive example (`fn main()`) and the headless smoke test to call the
//! same code — no duplication, no drift.
//!
//! Zero-param wrappers at the bottom of this file create default state so
//! the smoke test harness can call `example_scenes::menu_demo()` without
//! providing signals or theme context.
//!
//! # Usage
//!
//! ```ignore
//! // In an example:
//! use lumina_ui::example_scenes::menu_demo;
//! let view = menu_demo::scene(dark_mode.get());
//!
//! // In a smoke test:
//! use lumina_ui::example_scenes;
//! let view = example_scenes::menu_demo();
//! ```

use lumina::{ColorScheme, Signal, View};

use crate::theme::ThemeContext;

pub mod component_os_shell;
pub mod drag_demo;
pub mod effects_showcase;
pub mod form_demo;
pub mod glass_workshop;
pub mod image_viewer;
pub mod list_demo;
pub mod menu_demo;
pub mod overlay_demo;
pub mod scroll_demos;
pub mod scroll_story;
pub mod select_demo;
pub mod themes;
pub mod tree_demo;
pub mod widgets_demo;

// Re-export key types used by examples
pub use drag_demo::CardPayload;
pub use select_demo::DemoTheme;
pub use widgets_demo::WidgetsDemoState;

// =============================================================================
// Zero-param smoke test wrappers
// =============================================================================

/// Menu demo with light theme defaults.
pub fn menu_demo() -> View {
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Light));
    let state = menu_demo::MenuDemoState::new();
    menu_demo::scene(false, &state)
}

/// Effects showcase, first page, light theme.
pub fn effects_showcase() -> View {
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Light));
    effects_showcase::scene(false, 0)
}

/// Scroll quads demo with fresh controller.
pub fn scroll_quads_demo() -> View {
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Dark));
    let scroll = crate::ScrollController::new(400.0, 2000.0);
    scroll_demos::scroll_quads_scene(&scroll)
}

/// Horizontal scroll demo with fresh controller.
pub fn horizontal_scroll_demo() -> View {
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Dark));
    let scroll = crate::ScrollController::horizontal(500.0, 2000.0);
    scroll_demos::horizontal_scroll_scene(&scroll)
}

/// Scroll demo with light theme defaults.
pub fn scroll_demo() -> View {
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Light));
    let scroll = crate::ScrollController::new(400.0, 1500.0);
    scroll_demos::scroll_scene(&scroll, crate::ScrollOverscroll::Bounce, 0)
}

/// Scroll story with fresh controllers, before any scrolling.
pub fn scroll_story() -> View {
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Dark));
    let page = crate::ScrollController::new(0.0, 0.0);
    let cards = crate::ScrollController::horizontal(scroll_story::CAROUSEL_WIDTH, 0.0);
    scroll_story::scene(&page, &cards, 0)
}

/// Overlay demo with light theme defaults.
pub fn overlay_demo() -> View {
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Light));
    let show_modal = Signal::new(false);
    let status = Signal::new("Ready".to_string());
    overlay_demo::scene(&show_modal, &status)
}

/// List demo with 10k items, light theme.
pub fn list_demo() -> View {
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Light));
    let subjects = [
        "Meeting notes - Q1 planning session",
        "Invoice #4521 - Acme Corp",
        "Build failed - CI pipeline #8842",
        "Reservation confirmed - Flight SFO\u{2192}JFK",
        "Weekly digest - Engineering updates",
        "PR review requested - Auth refactor",
        "Subscription renewal - Cloud Pro plan",
        "Incident report - API latency spike",
        "Design feedback - Dashboard mockups v3",
        "Onboarding checklist - New hire setup",
        "Expense report - March travel receipts",
        "Release notes - v2.14.0 changelog",
    ];
    let items: std::rc::Rc<[crate::ListItem<String>]> = (0..10_000u64)
        .map(|i| {
            crate::ListItem::new(
                i,
                format!("{:>5}  {}", i, subjects[i as usize % subjects.len()]),
            )
        })
        .collect();
    list_demo::scene(items, &crate::ListState::new(), true)
}

/// Select demo with light theme defaults.
pub fn select_demo() -> View {
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Light));
    let selected = Signal::new(Some(1usize));
    let open = Signal::new(false);
    let menu_radius = Signal::new(8.0f32);
    let menu_border = Signal::new(0.5f32);
    let item_radius = Signal::new(0.0f32);
    let highlight_inset = Signal::new(0.0f32);
    select_demo::scene(
        false,
        &selected,
        &open,
        &menu_radius,
        &menu_border,
        &item_radius,
        &highlight_inset,
        None,
    )
}

/// Form demo with default state.
pub fn form_demo() -> View {
    let state = form_demo::FormDemoState::new();
    state.apply_theme();
    form_demo::scene(&state)
}

/// Drag demo with light theme defaults.
pub fn drag_demo() -> View {
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Light));
    let slots: Signal<Vec<Option<CardPayload>>> = Signal::new(vec![None; 5]);
    let drag_pos: Signal<Option<[f32; 2]>> = Signal::new(None);
    let last_source: Signal<Option<CardPayload>> = Signal::new(None);
    drag_demo::scene(&slots, &drag_pos, &last_source)
}

/// Tree demo with light theme defaults.
pub fn tree_demo() -> View {
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Light));
    let nodes = tree_demo::generate_file_tree(3, 5);
    let expanded = Signal::new(tree_demo::default_expanded(&nodes));
    let selected: Signal<Option<u64>> = Signal::new(None);
    let scroll = crate::ScrollController::new(500.0, 0.0);
    tree_demo::scene(&nodes, &expanded, &selected, &scroll)
}

/// Widget gallery at its index screen, Frosted theme.
pub fn widgets_demo() -> View {
    themes::install_theme(1);
    let state = WidgetsDemoState::new();
    widgets_demo::scene(&state, 1)
}

/// Component OS shell with the §4d benchmark target topology — 16
/// windows, 23 total `component()` callsites. Light theme.
pub fn component_os_shell() -> View {
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Light));
    let state = component_os_shell::OsShellState::new(16);
    component_os_shell::scene(&state)
}

/// Glass Workshop at its default scene — a replica of lumina's nested
/// two-panel backdrop scene.
pub fn glass_workshop() -> View {
    ThemeContext::set_current(ThemeContext::system());
    let state = glass_workshop::WorkshopState::default_scene();
    glass_workshop::scene(&state)
}

/// The image viewer's library pane over the generated sample plates.
pub fn image_viewer() -> View {
    let state = image_viewer::ViewerState::with_samples();
    state.apply_theme();
    image_viewer::scene(&state)
}

/// Returns all available scene functions with names and recommended dimensions.
pub fn all_scenes() -> Vec<(&'static str, fn() -> View, u32, u32)> {
    vec![
        (
            "effects_showcase",
            effects_showcase as fn() -> View,
            900,
            700,
        ),
        ("menu_demo", menu_demo, 700, 500),
        ("horizontal_scroll_demo", horizontal_scroll_demo, 600, 350),
        ("scroll_quads_demo", scroll_quads_demo, 500, 500),
        ("scroll_demo", scroll_demo, 600, 600),
        ("scroll_story", scroll_story, 480, 720),
        ("select_demo", select_demo, 700, 500),
        ("overlay_demo", overlay_demo, 800, 600),
        ("list_demo", list_demo, 600, 700),
        ("form_demo", form_demo, 640, 820),
        ("drag_demo", drag_demo, 740, 420),
        ("widgets_demo", widgets_demo, 900, 700),
        ("tree_demo", tree_demo, 700, 750),
        ("component_os_shell", component_os_shell, 1100, 720),
        ("glass_workshop", glass_workshop, 1100, 720),
        ("image_viewer", image_viewer, 1100, 760),
    ]
}
