//! Lumina UI Widgets Demo
//!
//! Demonstrates interactive widgets:
//! - Tabs: horizontal tab bar with active indicator
//! - Select: dropdown trigger with option list
//! - Toast: notification variants with accent bars
//! - Tree View: collapsible hierarchical list
//! - Color Picker: 2D saturation-value area with hue bar
//! - Menu: standalone menus, menu bar with dropdown menus, and context menus
//! - Form Controls: toggle, radio group, progress, text area, number input
//! - Table: multi-column data grid with selection, sorting, and column resize
//!
//! # Running
//!
//! ```bash
//! cargo run --example widgets_demo
//! ```

use std::cell::Cell;
use std::rc::Rc;

use lumina_ui::WidgetIcons;
use lumina_ui::example_scenes::widgets_demo::WidgetsDemoState;

use lumina::{Key, Modifier, Shortcut};

// =============================================================================
// Main
// =============================================================================

fn main() {
    let state = WidgetsDemoState::new();
    let widget_icons: Rc<Cell<Option<WidgetIcons>>> = Rc::new(Cell::new(None));

    println!("Lumina UI \u{2014} Widgets Demo");
    println!("=============================");
    println!();
    println!("Controls:");
    println!("  Click tabs/buttons to interact");
    println!(
        "  \u{2318}D: Cycle themes (Default \u{2192} Frosted \u{2192} Obsidian \u{2192} Ember \u{2192} Solstice \u{2192} Glass \u{2192} Aqua)"
    );
    println!("  1-8: Switch tab panels");
    #[cfg(feature = "inspector")]
    println!("  F12: Toggle inspector panel");
    println!("  Q/Escape: Quit");

    lumina_ui::app("Lumina UI \u{2014} Widgets Demo")
        .size(900, 700)
        .min_size(600, 400)
        .on_setup({
            let icons = widget_icons.clone();
            move |cx| {
                #[cfg(feature = "svg")]
                {
                    icons.set(WidgetIcons::load(cx.renderer, 16));
                }
                let _ = cx; // suppress unused warning when svg feature is off
            }
        })
        .shortcut(Shortcut::key_only(Key::Escape), "Quit", || {
            std::process::exit(0)
        })
        .shortcut(Shortcut::key_only(Key::Q), "Quit", || std::process::exit(0))
        .shortcut(Shortcut::new(Modifier::Primary, Key::D), "Cycle Theme", {
            let ti = state.theme_index.clone();
            move || {
                ti.update(|i| *i = (*i + 1) % lumina_ui::example_scenes::widgets_demo::THEME_COUNT);
            }
        })
        .shortcut(Shortcut::key_only(Key::Num1), "Tab 1", {
            let at = state.active_tab.clone();
            move || at.set(0)
        })
        .shortcut(Shortcut::key_only(Key::Num2), "Tab 2", {
            let at = state.active_tab.clone();
            move || at.set(1)
        })
        .shortcut(Shortcut::key_only(Key::Num3), "Tab 3", {
            let at = state.active_tab.clone();
            move || at.set(2)
        })
        .shortcut(Shortcut::key_only(Key::Num4), "Tab 4", {
            let at = state.active_tab.clone();
            move || at.set(3)
        })
        .shortcut(Shortcut::key_only(Key::Num5), "Tab 5", {
            let at = state.active_tab.clone();
            move || at.set(4)
        })
        .shortcut(Shortcut::key_only(Key::Num6), "Tab 6", {
            let at = state.active_tab.clone();
            move || at.set(5)
        })
        .shortcut(Shortcut::key_only(Key::Num7), "Tab 7", {
            let at = state.active_tab.clone();
            move || at.set(6)
        })
        .shortcut(Shortcut::key_only(Key::Num8), "Tab 8", {
            let at = state.active_tab.clone();
            move || at.set(7)
        })
        .shortcut(Shortcut::key_only(Key::Num9), "Tab 9", {
            let at = state.active_tab.clone();
            move || at.set(8)
        })
        .build(move |_cx| {
            let theme_idx = state.theme_index.get();
            let icons = widget_icons.get();
            lumina_ui::example_scenes::widgets_demo::scene(&state, theme_idx, icons)
        })
        .run()
        .expect("failed to run app");
}
