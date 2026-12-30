//! Image viewer — a photo library.
//!
//! A reflowing grid of every photograph in the library, virtualized so the
//! pane holds a real folder, over thirteen plates the example draws itself.
//! Opening one fills the window with it, pannable and zoomable.
//!
//! # Running
//!
//! ```bash
//! cargo ex image_viewer
//! ```
//!
//! # Controls
//!
//! Everything here can be done with the pointer alone. The toolbar changes
//! with the pane: over the library it offers what to open, how to order it
//! and how much there is; over a photograph it offers the way back, which
//! photograph this is, its neighbours, and the zoom. Each button's tooltip
//! names its key.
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
//! - **Toolbar**: back to the library, previous and next photograph, zoom out
//!   and in around the percentage, and fit to the window.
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
//! - **Sort**: by name, or by pixel count, largest first.
//! - **Theme**, or **⌘D / Ctrl+D** from either pane: change the theme.
//!
//! `Escape` and `i` are registered on the app rather than on a pane. A pane's
//! key handler runs only while that pane holds the keyboard, and clicking any
//! toolbar button moves the keyboard to it — so bound to a pane, the one key
//! that leaves a photograph died the moment someone used the chrome. The
//! runner suppresses an app-level `Escape` the tree already consumed, so the
//! library still clears its selection with it.
//!

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lumina::{Key, Modifier, Shortcut};
use lumina_ui::example_scenes::image_viewer::{ViewerState, scene, transform_driver};

fn main() {
    let state = ViewerState::with_samples();
    state.apply_theme();

    let mut app = lumina_ui::app("Photos")
        .size(1100, 760)
        .min_size(420, 320)
        // The pan reaches the screen from here rather than from a rebuild.
        .after_tick(transform_driver(&state))
        // Two commands belong to the app rather than to whichever pane holds
        // the keyboard. A pane's key handler only runs while that pane is
        // focused, and clicking any toolbar button moves focus to it — so
        // Escape and `i` bound to the panes went dead the moment someone
        // used the chrome. The runner suppresses an app-level Escape that
        // the tree already consumed, so a pane that has its own meaning for
        // it (the library clears its selection) still wins.
        .shortcut(Shortcut::key_only(Key::Escape), "Back to the library", {
            let state = state.clone();
            move || state.close()
        })
        .shortcut(Shortcut::key_only(Key::I), "Photograph information", {
            let state = state.clone();
            move || state.toggle_info()
        })
        .shortcut(Shortcut::new(Modifier::Primary, Key::D), "Cycle theme", {
            let state = state.clone();
            move || state.cycle_theme()
        });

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
                        lumina::FileDialog::present_error(
                            "Cannot open that file",
                            &format!("{}: {e}", path.display()),
                        );
                        #[cfg(not(feature = "file-dialogs"))]
                        let _ = e;
                    }
                }
                _ => {}
            }
        });
    }

    app.build(move |_| scene(&state))
        .run()
        .expect("run the viewer");
}
