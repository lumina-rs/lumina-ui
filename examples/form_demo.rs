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

use lumina::{Color, ColorScheme, RichText, Signal, SpanStyle, Style, View};
use lumina_ui::layout::{hstack, label, spacer, vstack};
use lumina_ui::theme::{FrostedTheme, ObsidianTheme, Theme, ThemeContext};
use lumina_ui::widgets::validation::{Email, MaxLength, MinLength, Required};
use lumina_ui::widgets::{button, rich_label, text_input, ButtonVariant};
use lumina_ui::TextFieldState;

use winit::keyboard::KeyCode;

// =============================================================================
// Helpers
// =============================================================================

fn field_row(lbl: &str, input: View, color: Color) -> View {
    vstack([
        label(lbl).font_size(12.0).color(color).build(),
        input,
    ])
    .gap(4.0)
    .build()
}

// =============================================================================
// Main
// =============================================================================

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
        .global_shortcut(KeyCode::Escape, || std::process::exit(0))
        .shortcut(KeyCode::KeyD, {
            let dark_mode = dark_mode.clone();
            move || dark_mode.update(|d| *d = !*d)
        })
        .on_tick({
            let name_field = name_field.clone();
            let email_field = email_field.clone();
            let bio_field = bio_field.clone();
            let field_revision = field_revision.clone();
            let mut last_rev = 0u64;
            move |_dt| {
                let rev = name_field.revision()
                    + email_field.revision()
                    + bio_field.revision();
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
                // Read revision signal so the Effect tracks text field changes
                let _rev = field_revision.get();
                let dark = dark_mode.get();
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
                let text_primary = colors.text;
                let text_secondary = colors.text_secondary;

                // =============================================================
                // Rich Text Header
                // =============================================================

                let title = rich_label(
                    RichText::new()
                        .text("Form ")
                        .push(lumina::TextSpan::new("Demo").style(
                            SpanStyle::new()
                                .color(colors.primary)
                                .bold(),
                        )),
                )
                .font_size(28.0)
                .color(text_primary)
                .theme(&*theme)
                .build();

                let subtitle = rich_label(
                    RichText::new()
                        .text("Rich text labels and ")
                        .bold("declarative validation")
                        .text(" for text inputs."),
                )
                .font_size(13.0)
                .color(text_secondary)
                .theme(&*theme)
                .build();

                // =============================================================
                // Rich Text Showcase
                // =============================================================

                let rich_section_title = label("Rich Text")
                    .font_size(11.0)
                    .color(text_secondary)
                    .build();

                let rich_example_1 = rich_label(
                    RichText::new()
                        .text("Status: ")
                        .colored("Online", Color::hex(0x34C759)),
                )
                .font_size(14.0)
                .color(text_primary)
                .theme(&*theme)
                .build();

                let rich_example_2 = rich_label(
                    RichText::new()
                        .text("Press ")
                        .push(lumina::TextSpan::new("Cmd+S").style(
                            SpanStyle::new()
                                .bold()
                                .color(colors.primary),
                        ))
                        .text(" to save, ")
                        .push(lumina::TextSpan::new("Esc").style(
                            SpanStyle::new()
                                .bold()
                                .color(colors.primary),
                        ))
                        .text(" to quit."),
                )
                .font_size(13.0)
                .color(text_secondary)
                .theme(&*theme)
                .build();

                let rich_example_3 = rich_label(
                    RichText::new()
                        .push(lumina::TextSpan::new("Error: ").style(
                            SpanStyle::new().bold().color(colors.error),
                        ))
                        .colored("Connection timed out after 30s", colors.error),
                )
                .font_size(13.0)
                .color(text_primary)
                .theme(&*theme)
                .build();

                let rich_card = View::new()
                    .style(
                        Style::new()
                            .background(colors.surface)
                            .corner_radius(12.0)
                            .padding(20.0)
                            .width(500.0),
                    )
                    .children([vstack([
                        rich_section_title,
                        rich_example_1,
                        rich_example_2,
                        rich_example_3,
                    ])
                    .gap(10.0)
                    .build()]);

                // =============================================================
                // Validated Form
                // =============================================================

                let form_section_title = label("Form Validation")
                    .font_size(11.0)
                    .color(text_secondary)
                    .build();

                // Name: required, min 2 chars
                let name_input = text_input(&name_field)
                    .key("name")
                    .placeholder("Enter your name")
                    .validate(Required)
                    .validate(MinLength(2))
                    .theme(&*theme)
                    .build();

                // Email: required, valid email
                let email_input = {
                    let submitted = submitted.clone();
                    text_input(&email_field)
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

                // Bio: max 80 chars (shows warning when approaching)
                let bio_input = text_input(&bio_field)
                    .key("bio")
                    .placeholder("Tell us about yourself")
                    .validate(MaxLength(80))
                    .theme(&*theme)
                    .build();

                // Disabled field
                let disabled_input = text_input(&disabled_field)
                    .key("disabled")
                    .disabled(true)
                    .theme(&*theme)
                    .build();

                let form_card = View::new()
                    .style(
                        Style::new()
                            .background(colors.surface)
                            .corner_radius(12.0)
                            .padding(20.0)
                            .width(500.0),
                    )
                    .children([vstack([
                        form_section_title,
                        field_row("Name *", name_input, text_secondary),
                        field_row("Email * (Enter to submit)", email_input, text_secondary),
                        field_row("Bio (max 80 chars)", bio_input, text_secondary),
                        field_row("Disabled", disabled_input, text_secondary),
                    ])
                    .gap(12.0)
                    .build()]);

                // =============================================================
                // Live Preview
                // =============================================================

                let preview = {
                    let name_val = name_field.get_untracked();
                    let email_val = email_field.get_untracked();
                    let bio_val = bio_field.get_untracked();

                    let name_display = if name_val.is_empty() {
                        RichText::new().colored("(empty)", text_secondary)
                    } else {
                        RichText::new().text(&name_val)
                    };

                    let email_display = if email_val.is_empty() {
                        RichText::new().colored("(empty)", text_secondary)
                    } else {
                        RichText::new().text(&email_val)
                    };

                    let bio_display = if bio_val.is_empty() {
                        RichText::new().colored("(empty)", text_secondary)
                    } else {
                        let count = bio_val.chars().count();
                        RichText::new()
                            .text(&bio_val)
                            .colored(format!(" ({}/80)", count), text_secondary)
                    };

                    View::new()
                        .style(
                            Style::new()
                                .background(colors.surface)
                                .corner_radius(8.0)
                                .padding(16.0)
                                .width(500.0),
                        )
                        .children([vstack([
                            label("Live Values")
                                .font_size(11.0)
                                .color(text_secondary)
                                .build(),
                            hstack([
                                label("Name: ").font_size(12.0).color(text_secondary).build(),
                                rich_label(name_display)
                                    .font_size(12.0)
                                    .color(text_primary)
                                    .theme(&*theme)
                                    .build(),
                            ])
                            .build(),
                            hstack([
                                label("Email: ").font_size(12.0).color(text_secondary).build(),
                                rich_label(email_display)
                                    .font_size(12.0)
                                    .color(text_primary)
                                    .theme(&*theme)
                                    .build(),
                            ])
                            .build(),
                            hstack([
                                label("Bio: ").font_size(12.0).color(text_secondary).build(),
                                rich_label(bio_display)
                                    .font_size(12.0)
                                    .color(text_primary)
                                    .theme(&*theme)
                                    .build(),
                            ])
                            .build(),
                        ])
                        .gap(6.0)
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
                    .color(text_secondary)
                    .theme(&*theme)
                    .build()
                } else {
                    label(&submit_msg)
                        .font_size(13.0)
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
                        .push(lumina::TextSpan::new("D").style(SpanStyle::new().bold()))
                        .text(": Dark mode  |  ")
                        .push(lumina::TextSpan::new("Esc").style(SpanStyle::new().bold()))
                        .text(": Quit"),
                )
                .font_size(11.0)
                .color(text_secondary)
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
                .gap(4.0)
                .padding(32.0)
                .build()
            }
        })
        .run();
}
