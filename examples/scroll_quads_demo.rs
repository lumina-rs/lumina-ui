//! Lumina UI ScrollView Demo (Quads Only)
//!
//! A minimal scroll demo using only colored quads (no text rendering).
//! This helps isolate whether scroll jitter is caused by:
//! - Scroll physics/interpolation
//! - Text rendering/layout
//!
//! # Running
//!
//! ```bash
//! cargo ex scroll_quads_demo
//! ```
//!
//! # Controls
//!
//! - **Mouse wheel**: Scroll the content
//! - **Q**: Quit

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lumina::{ColorScheme, Key, Shortcut};
use lumina_ui::ScrollController;
use lumina_ui::theme::ThemeContext;

const VIEWPORT_HEIGHT: f32 = 400.0;
const CONTENT_HEIGHT: f32 = 2000.0;

fn main() {
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Dark));
    let scroll = ScrollController::new(VIEWPORT_HEIGHT, CONTENT_HEIGHT);

    lumina_ui::app("Scroll Demo (Quads Only)")
        .size(500, 500)
        .min_size(300, 300)
        .shortcut(Shortcut::key_only(Key::Q), "Quit", lumina_ui::request_close)
        .build({
            let scroll = scroll.clone();

            move |_cx| lumina_ui::example_scenes::scroll_demos::scroll_quads_scene(&scroll)
        })
        .run()
        .expect("failed to run app");
}
