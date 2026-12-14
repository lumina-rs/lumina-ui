//! Form Demo
//!
//! Demonstrates modern `lumina-ui` form controls, declarative validation,
//! IME content types, responsive scrolling, and touch text-selection chrome:
//! - Reactive `TextFieldState` and `NumberInputState` (zero `on_tick` polling)
//! - Single-line `text_input` (text, email, revealable password, disabled),
//!   `number_input`, and multi-line `text_area`
//! - Live theme switching between Apple (Frosted/Obsidian) and Material
//!   (Solstice/Ember) idioms plus Light/Dark mode
//! - Responsive scrolling `page()` container with safe-area padding
//!
//! # Running
//!
//! ```bash
//! cargo run --example form_demo
//! ```

use lumina::{Key, Modifier, Shortcut};
use lumina_ui::example_scenes::form_demo::{self, FormDemoState};

fn main() {
    let state = FormDemoState::new();

    lumina_ui::app("Form Demo — lumina-ui")
        .size(640, 820)
        .min_size(360, 480)
        .scroll(false)
        .global_shortcut(Shortcut::key_only(Key::Escape), "Quit", || {
            lumina_ui::request_close();
        })
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            lumina_ui::toggle_color_scheme,
        )
        .build(move |_cx| form_demo::scene(&state))
        .run()
        .expect("failed to run app");
}
