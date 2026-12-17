//! Glass Workshop — interactive material inspector.
//!
//! Layered glass panels over a patterned backdrop, with live property controls
//! on the side. Opens to lumina's nested two-panel backdrop scene
//! (`tests/visual/clipped_backdrop_nested.rs`): two clear glass panels
//! (upper rotated 25°) with a red rectangle and blue→red gradient circle
//! between them. `docs/completed/GLASS_WORKSHOP_PLAN.md` is the design.
//!
//! # Running
//!
//! ```bash
//! cargo ex glass_workshop
//! ```
//!
//! # Controls
//!
//! - **Click element**: select (inspector shows Transform tab).
//! - **Click canvas background**: clear selection.
//! - **Tab / Shift+Tab**: move focus; focusing a canvas element selects it.
//! - **Alt + drag inside element**: rotate. Arrow keys and `0` rotate the
//!   focused element.
//! - **Shift+D**: duplicate the focused element. **Delete / Backspace**: delete it.
//! - **[ / ]**: move the focused element down / up in z-order.
//! - **Escape**: clear selection (closes any open popover first).
//! - **Image… button** or **drop an image file on the window**: use it as
//!   the backdrop.
//! - **Cmd/Ctrl+Q**: quit.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lumina::{FileDialog, Key, Modifier, Shortcut};
use lumina_ui::FileDropEvent;
use lumina_ui::example_scenes::glass_workshop::{WorkshopState, scene};

fn main() {
    let state = WorkshopState::default_scene();

    lumina_ui::app("Glass Workshop — lumina-ui")
        .size(1100, 720)
        .min_size(700, 500)
        // The whole window is the drop target, so a hover highlight has
        // nothing to communicate; only the drop itself matters.
        .on_file_drop({
            let state = state.clone();
            move |event| {
                if let FileDropEvent::Dropped { path } = event
                    && let Err(e) = state.set_backdrop_image(&path)
                {
                    FileDialog::error(
                        "Cannot use file as backdrop",
                        &format!("{}: {e}", path.display()),
                    );
                }
            }
        })
        // Escape clears selection even when no widget holds keyboard focus.
        // Open overlays and editing number inputs consume Escape during tree
        // dispatch before app shortcuts run.
        .global_shortcut(Shortcut::key_only(Key::Escape), "Clear selection", {
            let state = state.clone();
            move || {
                state.handle_escape();
            }
        })
        // Quit moves to the platform-standard chord since Escape belongs to
        // popover dismissal and selection clearing.
        .global_shortcut(Shortcut::new(Modifier::Primary, Key::Q), "Quit", || {
            lumina_ui::request_close();
        })
        .build({
            let state = state.clone();
            move |_cx| scene(&state)
        })
        .run()
        .expect("failed to run app");
}
