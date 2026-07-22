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
//! # Controls
//!
//! - **Mouse wheel**: Scroll the content
//! - **Arrow Up/Down**: Scroll by line
//! - **Page Up/Down**: Scroll by page
//! - **Home/End**: Jump to top/bottom
//! - **O**: Cycle overscroll mode (Bounce → Clamp → Glow)
//! - **⌘D**: Toggle dark mode
//! - **Q**: Quit

use lumina::{Key, Modifier, Shortcut, Signal};
use lumina_ui::{
    ScrollController, ScrollOverscroll, apply_scroll_offset, apply_scroll_offset_current,
};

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
    let dark_mode = Signal::new(true);
    let overscroll_mode = Signal::new(ScrollOverscroll::Bounce);
    let rebuild_count = Signal::new(0u32);

    lumina_ui::app("Lumina UI - ScrollView Demo")
        .size(600, 600)
        .min_size(400, 400)
        .shortcut(Shortcut::key_only(Key::Q), "Quit", || std::process::exit(0))
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            {
                let dark_mode = dark_mode.clone();
                move || dark_mode.update(|d| *d = !*d)
            },
        )
        .shortcut(Shortcut::key_only(Key::O), "Cycle Overscroll", {
            let overscroll_mode = overscroll_mode.clone();
            let mut scroll = scroll.clone();
            move || {
                overscroll_mode.update(|m| *m = cycle_overscroll(*m));
                scroll.set_overscroll_mode(overscroll_mode.get());
            }
        })
        .on_tick({
            let mut scroll = scroll.clone();
            move |dt| scroll.tick(dt)
        })
        .after_layout({
            let mut scroll = scroll.clone();
            move |tree| scroll.update_bounds(tree)
        })
        .after_tick({
            let scroll = scroll.clone();
            move |tree| {
                let offset = scroll.offset();
                apply_scroll_offset_current(tree, offset);
            }
        })
        .after_build({
            let scroll = scroll.clone();
            let rebuild_count = rebuild_count.clone();
            move |tree| {
                let offset = scroll.offset();
                apply_scroll_offset(tree, offset);
                rebuild_count.update(|c| *c += 1);
            }
        })
        .build({
            let scroll = scroll.clone();
            let dark_mode = dark_mode.clone();
            let overscroll_mode = overscroll_mode.clone();
            let rebuild_count = rebuild_count.clone();

            move |_cx| {
                let dark = dark_mode.get();
                let current_overscroll = overscroll_mode.get();
                lumina_ui::example_scenes::scroll_demos::scroll_scene(
                    dark,
                    &scroll,
                    current_overscroll,
                    rebuild_count.get(),
                )
            }
        })
        .run()
        .expect("failed to run app");
}
