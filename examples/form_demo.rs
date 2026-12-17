//! Form Demo
//!
//! Demonstrates modern `lumina-ui` form controls, declarative validation,
//! IME content types, responsive scrolling, and touch text-selection chrome:
//! - Reactive `TextFieldState` and `NumberInputState` (zero `on_tick` polling)
//! - Single-line `text_input` (text, email, revealable password, disabled),
//!   `number_input`, and multi-line `text_area`
//! - Live theme switching across all built-in themes via the shared theme picker
//! - Responsive scrolling `page()` container with safe-area padding
//!
//! # Running
//!
//! ```bash
//! cargo ex form_demo
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lumina::{Key, Modifier, Shortcut};
use lumina_ui::example_scenes::form_demo::{self, FormDemoState};

fn main() {
    let state = FormDemoState::new();
    state.apply_theme();
    let cycle_state = state.clone();

    lumina_ui::app("Form Demo — lumina-ui")
        .size(640, 820)
        .min_size(360, 480)
        .global_shortcut(Shortcut::key_only(Key::Escape), "Quit", || {
            lumina_ui::request_close();
        })
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Cycle Theme",
            move || cycle_state.cycle_theme(),
        )
        .build(move |_cx| form_demo::scene(&state))
        .run()
        .expect("failed to run app");
}
