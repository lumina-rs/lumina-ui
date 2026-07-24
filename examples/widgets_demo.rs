//! Lumina UI Widget Gallery.
//!
//! A navigation-driven catalog of the toolkit: an index of nine sections, each
//! drilling into a page of live specimens. Built from the same pieces an app
//! would use — a `NavigationStack` for the screens, `page` for the bodies, a
//! drawer for lateral movement, and a toast host at the root.
//!
//! # Running
//!
//! ```bash
//! cargo run --example widgets_demo
//! ```
//!
//! # Controls
//!
//! - **Click a section card** to open it; **Escape**, the mouse back button, or
//!   a swipe in from the leading edge goes back.
//! - **⌘D** cycles the theme (the picker in the nav bar does the same).
//! - **⌘1–⌘9** jump straight to a section.
//! - **⌘Q** quits.

use lumina::{Key, Modifier, Shortcut};
use lumina_ui::WidgetIcons;
use lumina_ui::example_scenes::widgets_demo::{self, Route, WidgetsDemoState};

/// The chords that open each section, in [`SECTIONS`] order.
///
/// [`SECTIONS`]: lumina_ui::example_scenes::widgets_demo::SECTIONS
const SECTION_KEYS: [Key; 9] = [
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
    Key::Num7,
    Key::Num8,
    Key::Num9,
];

fn main() {
    let state = WidgetsDemoState::new();

    let mut app = lumina_ui::app("Lumina UI — Widget Gallery")
        .size(1024, 720)
        .min_size(420, 480)
        // Each screen scrolls its own body under a pinned nav bar, so the
        // runner's root-level scroll wrapper is off. Three callbacks drive the
        // shared controller: physics per frame, measured bounds after layout,
        // and the resolved offset onto the keyed content node.
        .scroll(false)
        .on_tick({
            let mut state = state.clone();
            move |dt| state.scroll.tick(dt)
        })
        .after_layout({
            let mut state = state.clone();
            move |tree| state.scroll.update_bounds(tree)
        })
        .after_tick({
            let state = state.clone();
            move |tree| {
                tree.set_scroll_offset_by_key(
                    &format!("{}-scroll-content", widgets_demo::SCROLL_PREFIX),
                    0.0,
                    -state.scroll.offset(),
                );
            }
        })
        .global_shortcut(Shortcut::new(Modifier::Primary, Key::Q), "Quit", || {
            std::process::exit(0)
        })
        .global_shortcut(Shortcut::new(Modifier::Primary, Key::D), "Cycle Theme", {
            let state = state.clone();
            move || state.cycle_theme()
        });

    // Jumping to a section replaces whatever is open rather than stacking
    // history, so back always means "return to the index".
    for (index, key) in SECTION_KEYS.into_iter().enumerate() {
        app = app.global_shortcut(Shortcut::new(Modifier::Primary, key), "Open Section", {
            let nav = state.nav.clone();
            move || {
                nav.pop_to_root();
                nav.push(Route::Section(index));
            }
        });
    }

    // Escape and the mouse back button need no wiring: the runner's back
    // dispatcher routes them to the open overlay first, then to the
    // NavigationStack.
    app.build(move |_cx| {
        let theme_index = state.theme_index();
        let icons = WidgetIcons::current();
        widgets_demo::scene(&state, theme_index, icons)
    })
    .run()
    .expect("failed to run app");
}
