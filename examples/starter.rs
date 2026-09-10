//! Starter — the file to copy when beginning an app.
//!
//! It is deliberately small and contains no measured values. Spacing comes
//! from the theme's scale, type comes from the ramp, colour comes from the
//! semantic tokens, and the stacks that want the ordinary gap simply do not
//! mention one. Swap the theme and the whole screen re-proportions itself
//! without a line below changing.
//!
//! ```bash
//! cargo run --example starter
//! ```

use lumina::{Signal, View};
use lumina_ui::layout::{hstack, label, section, spacer, vstack};
use lumina_ui::theme::{Space, ThemeContext};
use lumina_ui::widgets::{button, text_input, toggle};
use lumina_ui::{ButtonVariant, TextFieldState, form, page, panel};

/// The whole screen, as a pure function of its state.
pub fn screen(
    name: &TextFieldState,
    destination: &TextFieldState,
    schedule: &TextFieldState,
    verify: &Signal<bool>,
) -> View {
    let theme = ThemeContext::current_theme();
    let background = theme.colors().background;

    let heading = vstack([
        section("Backup settings").build(),
        label("Where this machine copies its data, and how often.")
            .caption()
            .build(),
    ])
    .gap(Space::Sm)
    .build();

    let fields = form()
        .field("Name", text_input(name).build())
        .field("Destination", text_input(destination).build())
        .field("Schedule", text_input(schedule).build())
        .build();

    let options = toggle(verify, "Verify each file after copying").build();

    // The primary action sits at the trailing edge, the way a confirmation row
    // reads on every desktop platform.
    let actions = hstack([
        spacer().into(),
        button("Cancel").variant(ButtonVariant::Ghost).build(),
        button("Save").variant(ButtonVariant::Primary).build(),
    ])
    .build()
    .with_style(|s| s.width_percent(100.0));

    // Xl between the card's regions, the ordinary gap inside them: the step up
    // is what makes them read as separate groups.
    let card = panel().theme(&*theme).build(vec![
        vstack([heading, fields, options, actions])
            .gap(Space::Xl)
            .build(),
    ]);

    page(card)
        .build()
        .with_style(move |s| s.background(background))
}

fn main() {
    let name = TextFieldState::new("Nightly archive");
    let destination = TextFieldState::new("/srv/backups");
    let schedule = TextFieldState::new("Daily at 02:00");
    let verify = Signal::new(true);

    lumina_ui::app("Backup Settings")
        .size(900, 620)
        .min_size(360, 420)
        .build(move |_cx| screen(&name, &destination, &schedule, &verify))
        .run()
        .expect("failed to run app");
}
