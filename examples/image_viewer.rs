//! Image viewer — a photo library.
//!
//! A reflowing grid of every photograph in the library, virtualized so the
//! pane holds a real folder, over twelve plates the example draws itself.
//! Opening one fills the window with it, pannable and zoomable.
//!
//! # Running
//!
//! ```bash
//! cargo run --example image_viewer
//! ```
//!
//! # Controls
//!
//! In the library:
//!
//! - **Click a tile**: select it. **Double-click**, **Enter** or **Space**: open it.
//! - **Arrow keys**: move the selection — left and right through the library
//!   in order, up and down by a row.
//! - **Home / End**: first and last photograph. **Escape**: clear the selection.
//!
//! With one photograph open:
//!
//! - **Drag**: pan. **Pinch** or **Ctrl+wheel**: zoom about the pointer.
//!   **Wheel**: pan.
//! - **Double-click**: toggle between fitting the window and the
//!   photograph's own pixels.
//! - **`+` / `-`**: zoom in and out. **`0`**: fit. **`1`**: 100%.
//! - **Arrow keys**: pan while there is somewhere to pan to, and otherwise
//!   step through the library. **Home / End**: first and last.
//! - **Escape**: back to the library.

use lumina_ui::example_scenes::image_viewer::{ViewerState, scene, transform_driver};

fn main() {
    let state = ViewerState::with_samples();

    lumina_ui::app("Photos")
        .size(1100, 760)
        .min_size(420, 320)
        // The pan reaches the screen from here rather than from a rebuild.
        .after_tick(transform_driver(&state))
        .build(move |_| scene(&state))
        .run()
        .expect("run the viewer");
}
