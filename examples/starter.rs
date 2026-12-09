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

/// Snapshot of the last saved backup settings, used by Cancel to revert edits.
#[derive(Clone, PartialEq)]
pub struct SavedSettings {
    name: String,
    destination: String,
    schedule: String,
    verify: bool,
}

impl SavedSettings {
    /// Captures a saved snapshot of the form fields.
    pub fn new(
        name: impl Into<String>,
        destination: impl Into<String>,
        schedule: impl Into<String>,
        verify: bool,
    ) -> Self {
        Self {
            name: name.into(),
            destination: destination.into(),
            schedule: schedule.into(),
            verify,
        }
    }
}

/// The whole screen, as a pure function of its state.
pub fn screen(
    name: &TextFieldState,
    destination: &TextFieldState,
    schedule: &TextFieldState,
    verify: &Signal<bool>,
    saved: &Signal<SavedSettings>,
    status: &Signal<String>,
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

    let cancel_btn = button("Cancel")
        .variant(ButtonVariant::Ghost)
        .build()
        .on_click({
            let name = name.clone();
            let destination = destination.clone();
            let schedule = schedule.clone();
            let verify = verify.clone();
            let saved = saved.clone();
            let status = status.clone();
            move || {
                let s = saved.get_untracked();
                name.set(&s.name);
                destination.set(&s.destination);
                schedule.set(&s.schedule);
                verify.set(s.verify);
                status.set("Reset to saved settings.".to_string());
            }
        });

    let save_btn = button("Save")
        .variant(ButtonVariant::Primary)
        .build()
        .on_click({
            let name = name.clone();
            let destination = destination.clone();
            let schedule = schedule.clone();
            let verify = verify.clone();
            let saved = saved.clone();
            let status = status.clone();
            move || {
                saved.set(SavedSettings {
                    name: name.get(),
                    destination: destination.get(),
                    schedule: schedule.get(),
                    verify: verify.get_untracked(),
                });
                status.set("Saved.".to_string());
            }
        });

    // The primary action sits at the trailing edge, the way a confirmation row
    // reads on every desktop platform.
    let status_text = status.get();
    let actions = hstack([
        label(status_text).caption().build(),
        spacer().into(),
        cancel_btn,
        save_btn,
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
    let initial = SavedSettings::new("Nightly archive", "/srv/backups", "Daily at 02:00", true);
    let name = TextFieldState::new(&initial.name);
    let destination = TextFieldState::new(&initial.destination);
    let schedule = TextFieldState::new(&initial.schedule);
    let verify = Signal::new(initial.verify);
    let saved = Signal::new(initial);
    let status = Signal::new(String::new());

    lumina_ui::app("Backup Settings")
        .size(900, 620)
        .min_size(360, 420)
        .build(move |_cx| screen(&name, &destination, &schedule, &verify, &saved, &status))
        .run()
        .expect("failed to run app");
}
