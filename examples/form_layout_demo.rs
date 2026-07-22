//! FormLayout Demo
//!
//! A labelled form whose label/field pairs align on a shared gutter (sized to
//! the widest label by the CSS Grid `Auto` track) and lay out two pairs per
//! row when wide. Resize below 600 px and it stacks to one column with labels
//! above their fields.
//!
//! ```bash
//! cargo run --example form_layout_demo
//! ```

use lumina_ui::theme::ThemeContext;
use lumina_ui::widgets::text_input;
use lumina_ui::{TextFieldState, form, page};

fn main() {
    // Field state — the form is a pure function of these.
    let first = TextFieldState::new("");
    let last = TextFieldState::new("");
    let email = TextFieldState::new("");
    let phone = TextFieldState::new("");
    let city = TextFieldState::new("");
    let notes = TextFieldState::new("");

    lumina_ui::app("FormLayout Demo")
        .size(1100, 640)
        .min_size(360, 400)
        .build(move |_cx| {
            let theme = ThemeContext::current_theme();
            let background = theme.colors().background;

            let body = form()
                .field("First name", text_input(&first).build())
                .field("Last name", text_input(&last).build())
                .field("Email address", text_input(&email).build())
                .field("Phone", text_input(&phone).build())
                .section("Location & notes")
                .field("City", text_input(&city).build())
                .field("Notes", text_input(&notes).build())
                .columns_when_wide(2)
                .build();

            page(body)
                .max_width(880.0)
                .build()
                .with_style(move |s| s.background(background))
        })
        .run()
        .expect("failed to run app");
}
