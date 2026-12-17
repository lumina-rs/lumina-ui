//! Lumina UI ScrollView Demo
//!
//! Demonstrates the scroll view widget with:
//! - General scrollable container (not just lists)
//! - Momentum scrolling with spring physics
//! - Auto-hiding scrollbar with fade animation
//! - Keyboard navigation (arrows, Page Up/Down, Home/End)
//! - Dark/light theme support
//! - **Overscroll modes**: Bounce (rubber-band), Clamp (hard stop), Glow (edge glow)
//!
//! # Running
//!
//! ```bash
//! cargo ex scroll_demo
//! ```
//!
//! # Controls
//!
//! - **Mouse wheel**: Scroll the content
//! - **Arrow Up/Down**: Scroll by line
//! - **Page Up/Down**: Scroll by page
//! - **Home/End**: Jump to top/bottom
//! - **O**: Cycle overscroll mode (Bounce → Clamp → Glow)
//! - **⌘D**: Toggle dark mode
//! - **Q**: Quit

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lumina::{Key, Modifier, Shortcut, Signal};
use lumina_ui::{ScrollController, ScrollOverscroll};

fn cycle_overscroll(mode: ScrollOverscroll) -> ScrollOverscroll {
    match mode {
        ScrollOverscroll::Bounce => ScrollOverscroll::Clamp,
        ScrollOverscroll::Clamp => ScrollOverscroll::Glow,
        ScrollOverscroll::Glow => ScrollOverscroll::Bounce,
    }
}

fn main() {
    // Content height starts at 0 — will be auto-measured after layout.
    let scroll = ScrollController::new(400.0, 0.0);
    let overscroll_mode = Signal::new(ScrollOverscroll::Bounce);
    let rebuild_count = Signal::new(0u32);

    lumina_ui::app("Lumina UI - ScrollView Demo")
        .size(600, 600)
        .min_size(400, 400)
        .shortcut(Shortcut::key_only(Key::Q), "Quit", lumina_ui::request_close)
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            lumina_ui::toggle_color_scheme,
        )
        .shortcut(Shortcut::key_only(Key::O), "Cycle Overscroll", {
            let overscroll_mode = overscroll_mode.clone();
            let mut scroll = scroll.clone();
            move || {
                overscroll_mode.update(|m| *m = cycle_overscroll(*m));
                scroll.set_overscroll_mode(overscroll_mode.get());
            }
        })
        .after_build({
            let rebuild_count = rebuild_count.clone();
            move |_tree| rebuild_count.update(|c| *c += 1)
        })
        .build({
            let scroll = scroll.clone();
            let overscroll_mode = overscroll_mode.clone();
            let rebuild_count = rebuild_count.clone();

            move |_cx| {
                let dark = lumina_ui::preferences().color_scheme.is_dark();
                let current_overscroll = overscroll_mode.get();
                lumina_ui::example_scenes::scroll_demos::scroll_scene(
                    dark,
                    &scroll,
                    current_overscroll,
                    rebuild_count.get_untracked(),
                )
            }
        })
        .run()
        .expect("failed to run app");
}
