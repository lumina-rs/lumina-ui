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

use lumina_ui::example_scenes::widgets_demo::{WidgetsDemoState, make_theme, THEME_NAMES};
use lumina_ui::WidgetIcons;

use winit::keyboard::KeyCode;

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
    println!("  D: Cycle themes (Default \u{2192} Frosted \u{2192} Obsidian)");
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
        .shortcut(KeyCode::Escape, || std::process::exit(0))
        .shortcut(KeyCode::KeyQ, || std::process::exit(0))
        .shortcut(KeyCode::KeyD, {
            let ti = state.theme_index.clone();
            move || { ti.update(|i| *i = (*i + 1) % 3); }
        })
        .shortcut(KeyCode::Digit1, { let at = state.active_tab.clone(); move || at.set(0) })
        .shortcut(KeyCode::Digit2, { let at = state.active_tab.clone(); move || at.set(1) })
        .shortcut(KeyCode::Digit3, { let at = state.active_tab.clone(); move || at.set(2) })
        .shortcut(KeyCode::Digit4, { let at = state.active_tab.clone(); move || at.set(3) })
        .shortcut(KeyCode::Digit5, { let at = state.active_tab.clone(); move || at.set(4) })
        .shortcut(KeyCode::Digit6, { let at = state.active_tab.clone(); move || at.set(5) })
        .shortcut(KeyCode::Digit7, { let at = state.active_tab.clone(); move || at.set(6) })
        .shortcut(KeyCode::Digit8, { let at = state.active_tab.clone(); move || at.set(7) })
        .shortcut(KeyCode::Digit9, { let at = state.active_tab.clone(); move || at.set(8) })
        .build(move |cx| {
            let theme_idx = state.theme_index.get_untracked();
            let icons = widget_icons.get();
            lumina_ui::example_scenes::widgets_demo::scene(&state, theme_idx, icons, cx.elapsed())
        })
        .run();
}
