//! Form Demo
//!
//! Demonstrates rich text labels and form validation:
//! - Rich text with bold, colored, and sized spans
//! - Text input with declarative validation (Required, MinLength, Email, MaxLength)
//! - Error and warning visual states (border, focus ring, inline message)
//! - Theme switching (Frosted / Obsidian)
//! - Live value preview, submission handling
//!
//! # Running
//!
//! ```bash
//! cargo run --example form_demo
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

    lumina_ui::app("Form Demo — lumina-ui")
        .size(640, 820)
        .min_size(400, 600)
        .scroll(false)
        .global_shortcut(Shortcut::key_only(Key::Escape), "Quit", || {
            std::process::exit(0)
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
        })
        .run()
        .expect("failed to run app");
}
