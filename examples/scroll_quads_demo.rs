//! Lumina UI ScrollView Demo (Quads Only)
//!
//! A minimal scroll demo using only colored quads (no text rendering).
//! This helps isolate whether scroll jitter is caused by:
//! - Scroll physics/interpolation
//! - Text rendering/layout
//!
//! # Controls
//!
//! - **Mouse wheel**: Scroll the content
//! - **Q**: Quit

use lumina::{Key, Shortcut};
use lumina_ui::{ScrollController, apply_scroll_offset, apply_scroll_offset_current};

const VIEWPORT_HEIGHT: f32 = 400.0;
const CONTENT_HEIGHT: f32 = 2000.0;

fn main() {
    let scroll = ScrollController::new(VIEWPORT_HEIGHT, CONTENT_HEIGHT);

    lumina_ui::app("Scroll Demo (Quads Only)")
        .size(500, 500)
        .min_size(300, 300)
        .shortcut(Shortcut::key_only(Key::Q), "Quit", || std::process::exit(0))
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
            move |tree| {
                let offset = scroll.offset();
                apply_scroll_offset(tree, offset);
            }
        })
        .build({
            let scroll = scroll.clone();

            move |_cx| lumina_ui::example_scenes::scroll_demos::scroll_quads_scene(&scroll)
        })
        .run()
        .expect("failed to run app");
}
