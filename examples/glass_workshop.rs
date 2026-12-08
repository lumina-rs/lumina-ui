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
//! cargo run --example glass_workshop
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

use lumina::{FileDialog, Key, Modifier, Shortcut};
use lumina_ui::FileDropEvent;
use lumina_ui::example_scenes::glass_workshop::{WorkshopState, scene};
#[cfg(feature = "svg")]
use lumina_ui::{FrostedTheme, HighContrastTheme, ObsidianTheme, WidgetIcons, theme::ThemeContext};

fn main() {
    let state = WorkshopState::default_scene();

    lumina_ui::app("Glass Workshop — lumina-ui")
        .size(1100, 720)
        .min_size(700, 500)
        // The workshop manages its own scrolling inside the inspector pane;
        // the canvas pane is fixed. Disable the app-level scroll wrapper to
        // prevent the whole window from scrolling when the inspector tries
        // to consume wheel events.
        .scroll(false)
        .on_setup(|_cx| {
            // Install the built-in SVG chrome icons (select chevrons,
            // number-input steppers, etc.) on the ambient theme so every
            // widget the scene builds picks them up — no per-widget plumbing.
            #[cfg(feature = "svg")]
            {
                let icons = WidgetIcons::builtin();
                ThemeContext::set_current(
                    ThemeContext::new(
                        FrostedTheme::new().with_widget_icons(icons),
                        ObsidianTheme::new().with_widget_icons(icons),
                    )
                    .with_high_contrast(
                        HighContrastTheme::new().with_widget_icons(icons),
                        HighContrastTheme::dark().with_widget_icons(icons),
                    ),
                );
            }
        })
        .after_layout({
            let state = state.clone();
            move |tree| {
                // Feed the measured canvas-pane size back to the scene so
                // Zoom::Fit tracks the split ratio and window size.
                // `Signal::set` dedupes on equality, so steady-state
                // layouts don't retrigger a canvas rebuild.
                if let Some(bounds) = tree
                    .find_view_by_key("workshop-canvas")
                    .and_then(|id| tree.get_bounds(id))
                {
                    state.canvas_pane.set([bounds.width, bounds.height]);
                }
            }
        })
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
            std::process::exit(0)
        })
        .build({
            let state = state.clone();
            move |_cx| scene(&state)
        })
        .run()
        .expect("failed to run app");
}
