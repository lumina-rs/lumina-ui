//! Form Demo — browser harness.
//!
//! The same responsive, scrollable scene as `cargo run --example form_demo`,
//! run through the app runner's wasm path. The runner creates the canvas,
//! drives winit via `spawn_app`, and owns the web text-input driver (IME
//! composition, soft keyboards, clipboard, keyboard avoidance, and touch
//! selection handles/magnifier).
//!
//! # Running
//!
//! ```bash
//! cd examples/form_demo_web
//! trunk serve --release
//! ```

use lumina::{Key, Modifier, Shortcut};
use lumina_ui::example_scenes::form_demo::{self, FormDemoState};

fn main() {
    let state = FormDemoState::new();
    let cycle_state = state.clone();

    let app = lumina_ui::app("Form Demo — lumina-ui")
        .size(640, 820)
        .min_size(360, 480)
        // `form_demo::scene` wraps its content in a scrolling `page()` container
        // with safe-area padding, so disable the outer runner wrapper to avoid
        // nesting two vertical scrollers.
        .scroll(false)
        // The wasm build only bundles Inter — no system font directory to
        // fall back to for CJK (or any other script), so typed hanzi/kana
        // would render as tofu boxes. On-demand fallback fetches the right
        // Noto slice from Google Fonts the moment a codepoint shapes to
        // `.notdef`, so any script works without bundling fonts; the
        // Han-unification variant follows the browser's language.
        .on_setup(|ctx| {
            #[cfg(target_arch = "wasm32")]
            if let Some(renderer) = ctx.renderer() {
                renderer
                    .enable_font_fallback()
                    .expect("app runner always enables text support");
            }
            #[cfg(not(target_arch = "wasm32"))]
            let _ = ctx;
        })
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Cycle Theme",
            move || cycle_state.cycle_theme(),
        )
        .build(move |_cx| form_demo::scene(&state));

    #[cfg(not(target_arch = "wasm32"))]
    let app = app.global_shortcut(Shortcut::key_only(Key::Escape), "Quit", || {
        lumina_ui::request_close();
    });

    app.run().expect("failed to run app");
}
