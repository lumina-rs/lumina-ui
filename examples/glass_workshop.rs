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
//! - **Alt + drag inside element**: rotate. Arrow keys and `0` rotate the
//!   focused element once it has focus.
//! - **Escape**: quit.

use lumina::{ColorScheme, Key, Shortcut};
use lumina_ui::example_scenes::glass_workshop::{scene, WorkshopState};
#[cfg(feature = "svg")]
use lumina_ui::{theme::ThemeContext, FrostedTheme, ObsidianTheme, WidgetIcons};

fn main() {
    let state = WorkshopState::default_scene();

    lumina_ui::app("Glass Workshop — lumina-ui")
        .size(1100, 720)
        .min_size(700, 500)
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
        .global_shortcut(Shortcut::key_only(Key::Escape), "Quit", || std::process::exit(0))
        .build({
            let state = state.clone();
            move |_cx| scene(&state)
        })
        .run();
}
