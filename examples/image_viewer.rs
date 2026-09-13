//! Image viewer — a photo library.
//!
//! A reflowing grid of every photograph in the library, virtualized so the
//! pane holds a real folder, over twelve plates the example draws itself.
//!
//! # Running
//!
//! ```bash
//! cargo run --example image_viewer
//! ```
//!
//! # Controls
//!
//! - **Click a tile**: select it.
//! - **Arrow keys**: move the selection — left and right through the library
//!   in order, up and down by a row.
//! - **Home / End**: first and last photograph.
//! - **Escape**: clear the selection.
//! - **Tab**: focus the grid.

use lumina_ui::example_scenes::image_viewer::{ViewerState, scene};

fn main() {
    let state = ViewerState::with_samples();

    lumina_ui::app("Photos")
        .size(1100, 760)
        .min_size(420, 320)
        .build(move |_| scene(&state))
        .run()
        .expect("run the viewer");
}
