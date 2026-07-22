//! Glass Workshop — interactive material inspector.
//!
//! Layered glass panels over a patterned backdrop, with live property controls
//! on the side. Opens to the `clipped_backdrop_nested_two_panels` golden's
//! layout: two glass_clear panels (upper rotated 25°) with a red rectangle
//! and blue→red gradient circle between them.
//!
//! This commit ships the canvas + selection + Transform tab; full inspector
//! tabs, presets, and goldens arrive in later commits. See
//! `docs/GLASS_WORKSHOP_PLAN.md` for the sequence.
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
//! - **Cmd/Ctrl+Q**: quit.

use lumina::{ColorScheme, Key, Modifier, Shortcut};
use lumina_ui::example_scenes::glass_workshop::{WorkshopState, scene};
#[cfg(feature = "svg")]
use lumina_ui::{FrostedTheme, ObsidianTheme, WidgetIcons, theme::ThemeContext};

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
        .on_setup(|cx| {
            // SVG chrome icons (select chevrons, number-input steppers, etc.)
            // must upload to the GPU after the renderer is live, so the load
            // happens here. Install them on the ambient theme so every widget
            // the scene builds picks them up — no per-widget plumbing.
            #[cfg(feature = "svg")]
            if let Some(icons) = WidgetIcons::load(cx.renderer, 16) {
                let light = FrostedTheme::new().with_widget_icons(icons);
                let dark = ObsidianTheme::new().with_widget_icons(icons);
                let ctx = ThemeContext::new(light, dark);
                ctx.apply_color_scheme(ColorScheme::detect());
                ThemeContext::set_current(ctx);
            }
            let _ = cx; // suppress unused warning when svg feature is off
        })
        // Drive the inspector scroll controller. Three callbacks, each
        // taking its own clone of the shared `WorkshopState` (ScrollController
        // clones share the underlying signal state, so mutating the clone
        // updates the controller every other clone observes):
        //   1. `on_tick(dt)` runs the scroll physics each frame so momentum
        //      and rubber-band animations interpolate smoothly.
        //   2. `after_layout(tree)` reads the measured viewport + content
        //      heights via `update_bounds`, which writes back into the
        //      shared ScrollState so bounds-check and physics use the
        //      live layout.
        //   3. `after_tick(tree)` applies the post-physics offset to the
        //      keyed scroll-content node so the rendered view actually
        //      shifts. The `inspector-scroll-content` key comes from
        //      `ScrollController::new(...).key_prefix("inspector")`.
        .on_tick({
            let mut state = state.clone();
            move |dt| state.inspector_scroll.tick(dt)
        })
        .after_layout({
            let mut state = state.clone();
            move |tree| {
                state.inspector_scroll.update_bounds(tree);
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
        .after_tick({
            let state = state.clone();
            move |tree| {
                let offset = state.inspector_scroll.offset();
                tree.set_scroll_offset_by_key("inspector-scroll-content", 0.0, -offset);
            }
        })
        // Escape now belongs to the scene (clear selection) and the overlay
        // system (dismiss popovers), so quit moves to the platform-standard
        // chord.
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
