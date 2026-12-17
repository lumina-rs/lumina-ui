//! Lumina UI Horizontal Scroll Demo
//!
//! Demonstrates the scroll view widget with horizontal scrolling:
//! - Horizontal scrollable container
//! - Momentum scrolling with spring physics
//! - Auto-hiding horizontal scrollbar with fade animation
//! - Keyboard navigation (Left/Right, Home/End)
//!
//! # Running
//!
//! ```bash
//! cargo ex horizontal_scroll_demo
//! ```
//!
//! # Controls
//!
//! - **Mouse wheel / Shift + wheel**: Scroll horizontally
//! - **Arrow Left/Right**: Scroll by step
//! - **Home/End**: Jump to start/end
//! - **Q**: Quit

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lumina::{ColorScheme, Key, Shortcut};
use lumina_ui::ScrollController;
use lumina_ui::theme::ThemeContext;

const VIEWPORT_WIDTH: f32 = 500.0;
const CONTENT_WIDTH: f32 = 2000.0;

fn main() {
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Dark));
    let scroll = ScrollController::horizontal(VIEWPORT_WIDTH, CONTENT_WIDTH);

    lumina_ui::app("Horizontal Scroll Demo")
        .size(600, 350)
        .min_size(400, 300)
        .shortcut(Shortcut::key_only(Key::Q), "Quit", lumina_ui::request_close)
        .build({
            let scroll = scroll.clone();

            move |_cx| lumina_ui::example_scenes::scroll_demos::horizontal_scroll_scene(&scroll)
        })
        .run()
        .expect("failed to run app");
}
