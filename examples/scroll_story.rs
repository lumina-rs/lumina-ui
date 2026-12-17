//! Lumina UI Scroll Story
//!
//! Scroll-driven styles evaluated by the engine after layout: a hero that
//! recedes, sections that rise into view, a card row with its own
//! timeline, and a dot navigation that fills with page progress. The build
//! counter in the corner does not move while the page scrolls.
//!
//! # Running
//!
//! ```bash
//! cargo ex scroll_story
//! ```
//!
//! # Controls
//!
//! - **Mouse wheel / arrows / Page Up/Down**: scroll the page
//! - **Shift + wheel** or trackpad horizontal scroll: scroll the card row
//! - **Q**: Quit

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lumina::{ColorScheme, Key, Shortcut, Signal};
use lumina_ui::ScrollController;
use lumina_ui::example_scenes::scroll_story;
use lumina_ui::theme::ThemeContext;

fn main() {
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Dark));
    // Both viewport and content extents start at 0 and are measured after layout.
    let page = ScrollController::new(0.0, 0.0);
    let cards = ScrollController::horizontal(scroll_story::CAROUSEL_WIDTH, 0.0);
    let builds = Signal::new(0u32);

    lumina_ui::app("Lumina UI - Scroll Story")
        .size(480, 720)
        .min_size(360, 480)
        .shortcut(Shortcut::key_only(Key::Q), "Quit", lumina_ui::request_close)
        .after_build({
            let builds = builds.clone();
            move |_tree| builds.update(|c| *c += 1)
        })
        .build({
            let page = page.clone();
            let cards = cards.clone();
            let builds = builds.clone();
            move |_cx| scroll_story::scene(&page, &cards, builds.get_untracked())
        })
        .run()
        .expect("failed to run app");
}
