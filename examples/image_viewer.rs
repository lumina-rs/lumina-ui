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
//!
//! Anywhere:
//!
//! - **`i`**: show or hide the info panel.
//! - **Open… / Folder…**: add image files to the library. **Drop** files on
//!   the window for the same thing.
//! - **Sort**: by name, or largest first.

use lumina_ui::example_scenes::image_viewer::{ViewerState, scene, transform_driver};

fn main() {
    let state = ViewerState::with_samples();

    let mut app = lumina_ui::app("Photos")
        .size(1100, 760)
        .min_size(420, 320)
        // The pan reaches the screen from here rather than from a rebuild.
        .after_tick(transform_driver(&state));

    #[cfg(not(target_arch = "wasm32"))]
    {
        let dropped = state.clone();
        app = app.on_file_drop(move |event| {
            use lumina_ui::FileDropEvent;
            match event {
                FileDropEvent::Hovered { .. } => dropped.drop_target().set(true),
                FileDropEvent::Cancelled => dropped.drop_target().set(false),
                FileDropEvent::Dropped { path } => {
                    if let Err(e) = dropped.drop_file(&path) {
                        #[cfg(feature = "file-dialogs")]
                        lumina::FileDialog::error(
                            "Cannot open that file",
                            &format!("{}: {e}", path.display()),
                        );
                        #[cfg(not(feature = "file-dialogs"))]
                        let _ = e;
                    }
                }
            }
        });
    }

    app.build(move |_| scene(&state))
        .run()
        .expect("run the viewer");
}
