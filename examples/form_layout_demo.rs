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

use lumina_ui::theme::{Space, ThemeContext};
use lumina_ui::widgets::text_input;
use lumina_ui::{SizeClass, TextFieldState, form, label, page, vstack, width_class};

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

            let layout_mode = match width_class() {
                SizeClass::Compact => "Compact (<600 px · stacked)",
                SizeClass::Regular => "Regular (600–1024 px · shared gutter)",
                SizeClass::Expanded => "Expanded (>1024 px · two columns)",
            };

            let header = vstack([
                label("Form Layout Demo").title().build(),
                label(format!(
                    "{layout_mode} · Resize across 600 px / 1024 px breakpoints"
                ))
                .caption()
                .build(),
            ])
            .gap(Space::Xs)
            .build();

            let fields = form()
                .field("First name", text_input(&first).build())
                .field("Last name", text_input(&last).build())
                .field("Email address", text_input(&email).build())
                .field("Phone", text_input(&phone).build())
                .section("Location & notes")
                .field("City", text_input(&city).build())
                .field("Notes", text_input(&notes).build())
                .columns_when_wide(2)
                .build();

            let body = vstack([header, fields]).gap(Space::Lg).build();

            page(body)
                .max_width(880.0)
                .build()
                .with_style(move |s| s.background(background))
        })
        .run()
        .expect("failed to run app");
}
