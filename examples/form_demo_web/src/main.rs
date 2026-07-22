//! Form Demo — browser harness.
//!
//! The same scene as `cargo run --example form_demo`, run through the app
//! runner's wasm path. The runner creates the canvas, drives winit via
//! `spawn_app`, and owns the web text-input driver — nothing here is
//! web-specific except dropping the quit shortcut (no process to exit) and
//! enabling the root scroll (the browser window is the viewport, and
//! keyboard avoidance needs a scroll container to work with).
//!
//! # Running
//!
//! ```bash
//! cd examples/form_demo_web
//! trunk serve --release
//! ```

use lumina::{ColorScheme, Key, Modifier, Shortcut, Signal};
use lumina_ui::TextFieldState;

fn main() {
    let dark_mode = Signal::new(ColorScheme::detect().is_dark());
    let submitted = Signal::new(String::new());

    let name_field = TextFieldState::new("");
    let email_field = TextFieldState::new("");
    let bio_field = TextFieldState::new("");
    let disabled_field = TextFieldState::new("This field is read-only");

    // Revision signal — polled each tick to trigger rebuilds when text changes.
    // TextFieldState isn't a Signal, so the Effect can't track it directly.
    let field_revision = Signal::new(0u64);

    let app = lumina_ui::app("Form Demo — lumina-ui")
        .size(640, 820)
        .min_size(400, 600)
        .scroll(true)
        // The wasm build only bundles Inter — no system font directory to
        // fall back to for CJK (or any other script), so typed hanzi/kana
        // would render as tofu boxes. On-demand fallback fetches the right
        // Noto slice from Google Fonts the moment a codepoint shapes to
        // `.notdef`, so any script works without bundling fonts; the
        // Han-unification variant follows the browser's language.
        .on_setup(|ctx| {
            #[cfg(target_arch = "wasm32")]
            ctx.renderer
                .enable_font_fallback()
                .expect("app runner always enables text support");
            #[cfg(not(target_arch = "wasm32"))]
            let _ = ctx;
        })
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            {
                let dark_mode = dark_mode.clone();
                move || dark_mode.update(|d| *d = !*d)
            },
        )
        .on_tick({
            let name_field = name_field.clone();
            let email_field = email_field.clone();
            let bio_field = bio_field.clone();
            let field_revision = field_revision.clone();
            let mut last_rev = 0u64;
            move |_dt| {
                let rev = name_field.revision() + email_field.revision() + bio_field.revision();
                if rev != last_rev {
                    last_rev = rev;
                    field_revision.set(rev);
                }
            }
        })
        .build({
            let dark_mode = dark_mode.clone();
            let submitted = submitted.clone();
            let field_revision = field_revision.clone();

            move |_cx| {
                let _rev = field_revision.get();
                lumina_ui::example_scenes::form_demo::scene(
                    dark_mode.get(),
                    &name_field,
                    &email_field,
                    &bio_field,
                    &disabled_field,
                    &submitted,
                    &dark_mode,
                )
            }
        });

    // Escape-to-quit only makes sense where there's a process to exit.
    #[cfg(not(target_arch = "wasm32"))]
    let app = app.global_shortcut(Shortcut::key_only(Key::Escape), "Quit", || {
        std::process::exit(0)
    });

    app.run().expect("failed to run app");
}
