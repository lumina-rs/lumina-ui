//! Lumina UI Horizontal Scroll Demo
//!
//! Demonstrates the scroll view widget with horizontal scrolling:
//! - Horizontal scrollable container
//! - Momentum scrolling with spring physics
//! - Auto-hiding horizontal scrollbar with fade animation
//! - Keyboard navigation (Left/Right, Home/End)
//!
//! # Controls
//!
//! - **Mouse wheel**: Scroll horizontally
//! - **Arrow Left/Right**: Scroll by step
//! - **Home/End**: Jump to start/end
//! - **Q**: Quit

use lumina::{Key, Shortcut};
use lumina_ui::{ScrollController, apply_scroll_offset_2d, apply_scroll_offset_2d_current};

const VIEWPORT_WIDTH: f32 = 500.0;
const CONTENT_WIDTH: f32 = 2000.0;

fn main() {
    let scroll = ScrollController::horizontal(VIEWPORT_WIDTH, CONTENT_WIDTH);

    lumina_ui::app("Horizontal Scroll Demo")
        .size(600, 350)
        .min_size(400, 300)
        .shortcut(Shortcut::key_only(Key::Q), "Quit", || std::process::exit(0))
        .on_tick({
            let mut scroll = scroll.clone();
            move |dt| scroll.tick(dt)
        })
        .after_tick({
            let scroll = scroll.clone();
            move |tree| {
                let offset_x = scroll.offset_x();
                apply_scroll_offset_2d_current(tree, offset_x, 0.0);
            }
        })
        .after_build({
            let scroll = scroll.clone();
            move |tree| {
                let offset_x = scroll.offset_x();
                apply_scroll_offset_2d(tree, offset_x, 0.0);
            }
        })
        .build({
            let scroll = scroll.clone();

            move |_cx| lumina_ui::example_scenes::scroll_demos::horizontal_scroll_scene(&scroll)
        })
        .run()
        .expect("failed to run app");
}
