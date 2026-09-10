//! Scene function for `examples/form_demo.rs`.

use lumina::{ColorScheme, RichText, Signal, SpanStyle, Style, TextSpan, View};

use crate::layout::{hstack, label, spacer, vstack};
use crate::theme::{FrostedTheme, ObsidianTheme, Space, Theme, ThemeContext};
use crate::widgets::validation::{Email, MaxLength, MinLength, Required};
use crate::widgets::{ButtonVariant, TextFieldState, button, rich_label, text_input};

// =============================================================================
// Helpers
// =============================================================================

fn field_row(lbl: &str, input: View) -> View {
    vstack([label(lbl).caption().build(), input])
        .gap(Space::Sm)
        .build()
}

// =============================================================================
// Scene
// =============================================================================

/// Builds the form demo view.
pub fn scene(
    dark: bool,
    name_field: &TextFieldState,
    email_field: &TextFieldState,
    bio_field: &TextFieldState,
    disabled_field: &TextFieldState,
    submitted: &Signal<String>,
    dark_mode: &Signal<bool>,
) -> View {
    let theme: Box<dyn Theme> = if dark {
        Box::new(ObsidianTheme::new())
    } else {
        Box::new(FrostedTheme::new())
    };

    ThemeContext::set_current(if dark {
        ThemeContext::from_color_scheme(ColorScheme::Dark)
    } else {
        ThemeContext::from_color_scheme(ColorScheme::Light)
    });

    let colors = theme.colors();

    // =============================================================
    // Rich Text Header
    // =============================================================

    let title = rich_label(
        RichText::new()
            .text("Form ")
            .push(TextSpan::new("Demo").style(SpanStyle::new().color(colors.primary).bold())),
    )
    .font_size(22.0)
    .color(colors.text)
    .theme(&*theme)
    .build();

    let subtitle = rich_label(
        RichText::new()
            .text("Rich text labels and ")
            .bold("declarative validation")
            .text(" for text inputs."),
    )
    .font_size(12.0)
    .color(colors.text_secondary)
    .theme(&*theme)
    .build();

    // =============================================================
    // Rich Text Showcase
    // =============================================================

    let rich_section_title = label("Rich Text").caption().build();

    let rich_example_1 = rich_label(
        RichText::new()
            .text("Status: ")
            .colored("Online", colors.success),
    )
    .font_size(14.0)
    .color(colors.text)
    .theme(&*theme)
    .build();

    let rich_example_2 = rich_label(
        RichText::new()
            .text("Press ")
            .push(TextSpan::new("Cmd+S").style(SpanStyle::new().bold().color(colors.primary)))
            .text(" to save, ")
            .push(TextSpan::new("Esc").style(SpanStyle::new().bold().color(colors.primary)))
            .text(" to quit."),
    )
    .font_size(12.0)
    .color(colors.text_secondary)
    .theme(&*theme)
    .build();

    let rich_example_3 = rich_label(
        RichText::new()
            .push(TextSpan::new("Error: ").style(SpanStyle::new().bold().color(colors.error)))
            .colored("Connection timed out after 30s", colors.error),
    )
    .font_size(12.0)
    .color(colors.text)
    .theme(&*theme)
    .build();

    let rich_card = View::new()
        .style(
            Style::new()
                .background(colors.surface)
                .corner_radius(theme.radii().xl)
                .padding(20.0)
                .width(500.0),
        )
        .children([vstack([
            rich_section_title,
            rich_example_1,
            rich_example_2,
            rich_example_3,
        ])
        .gap(Space::Md)
        .build()]);

    // =============================================================
    // Validated Form
    // =============================================================

    let form_section_title = label("Form Validation").caption().build();

    let name_input = text_input(name_field)
        .key("name")
        .placeholder("Enter your name")
        .validate(Required)
        .validate(MinLength(2))
        .theme(&*theme)
        .build();

    let email_input = {
        let submitted = submitted.clone();
        text_input(email_field)
            .key("email")
            .placeholder("user@example.com")
            .validate(Required)
            .validate(Email)
            .on_submit(move |text: &str| {
                submitted.set(format!("Submitted: {}", text));
            })
            .theme(&*theme)
            .build()
    };

    let bio_input = text_input(bio_field)
        .key("bio")
        .placeholder("Tell us about yourself")
        .validate(MaxLength(80))
        .theme(&*theme)
        .build();

    let disabled_input = text_input(disabled_field)
        .key("disabled")
        .disabled(true)
        .theme(&*theme)
        .build();

    let form_card = View::new()
        .style(
            Style::new()
                .background(colors.surface)
                .corner_radius(theme.radii().xl)
                .padding(20.0)
                .width(500.0),
        )
        .children([vstack([
            form_section_title,
            field_row("Name *", name_input),
            field_row("Email * (Enter to submit)", email_input),
            field_row("Bio (max 80 chars)", bio_input),
            field_row("Disabled", disabled_input),
        ])
        .gap(Space::Lg)
        .build()]);

    // =============================================================
    // Live Preview
    // =============================================================

    let preview = {
        let name_val = name_field.get_untracked();
        let email_val = email_field.get_untracked();
        let bio_val = bio_field.get_untracked();

        let name_display = if name_val.is_empty() {
            RichText::new().colored("(empty)", colors.text_secondary)
        } else {
            RichText::new().text(&name_val)
        };

        let email_display = if email_val.is_empty() {
            RichText::new().colored("(empty)", colors.text_secondary)
        } else {
            RichText::new().text(&email_val)
        };

        let bio_display = if bio_val.is_empty() {
            RichText::new().colored("(empty)", colors.text_secondary)
        } else {
            let count = bio_val.chars().count();
            RichText::new()
                .text(&bio_val)
                .colored(format!(" ({}/80)", count), colors.text_secondary)
        };

        View::new()
            .style(
                Style::new()
                    .background(colors.surface)
                    .corner_radius(theme.radii().lg)
                    .padding(16.0)
                    .width(500.0),
            )
            .children([vstack([
                label("Live Values").caption().build(),
                hstack([
                    label("Name: ").caption().build(),
                    rich_label(name_display)
                        .font_size(12.0)
                        .color(colors.text)
                        .theme(&*theme)
                        .build(),
                ])
                .build(),
                hstack([
                    label("Email: ").caption().build(),
                    rich_label(email_display)
                        .font_size(12.0)
                        .color(colors.text)
                        .theme(&*theme)
                        .build(),
                ])
                .build(),
                hstack([
                    label("Bio: ").caption().build(),
                    rich_label(bio_display)
                        .font_size(12.0)
                        .color(colors.text)
                        .theme(&*theme)
                        .build(),
                ])
                .build(),
            ])
            .gap(Space::Md)
            .build()])
    };

    // =============================================================
    // Submit Status
    // =============================================================

    let submit_msg = submitted.get();
    let submit_label = if submit_msg.is_empty() {
        rich_label(
            RichText::new()
                .text("Press ")
                .bold("Enter")
                .text(" in the email field to submit"),
        )
        .font_size(12.0)
        .color(colors.text_secondary)
        .theme(&*theme)
        .build()
    } else {
        label(&submit_msg)
            .font_size(14.0)
            .color(colors.primary)
            .build()
    };

    // =============================================================
    // Theme Toggle
    // =============================================================

    let theme_button = button(if dark { "Light Mode" } else { "Dark Mode" })
        .variant(ButtonVariant::Secondary)
        .theme(&*theme)
        .build()
        .on_click({
            let dark_mode = dark_mode.clone();
            move || dark_mode.update(|d| *d = !*d)
        });

    // =============================================================
    // Instructions
    // =============================================================

    let instructions = rich_label(
        RichText::new()
            .text("Tab")
            .text(": Next field  |  ")
            .push(TextSpan::new("\u{2318}D").style(SpanStyle::new().bold()))
            .text(": Dark mode  |  ")
            .push(TextSpan::new("Esc").style(SpanStyle::new().bold()))
            .text(": Quit"),
    )
    .font_size(12.0)
    .color(colors.text_secondary)
    .theme(&*theme)
    .build();

    // =============================================================
    // Main Layout
    // =============================================================

    vstack([
        title,
        subtitle,
        spacer().min(12.0).into(),
        hstack([theme_button]).build(),
        spacer().min(12.0).into(),
        rich_card,
        spacer().min(8.0).into(),
        form_card,
        spacer().min(8.0).into(),
        preview,
        spacer().min(6.0).into(),
        submit_label,
        spacer().into(),
        instructions,
    ])
    .gap(Space::Sm)
    .padding(Space::Xxl)
    .build()
    .with_style(|s| {
        s.width_percent(100.0)
            .height_percent(100.0)
            .background(colors.background)
    })
}
