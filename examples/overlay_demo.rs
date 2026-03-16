//! High-Level Overlay Components Demo
//!
//! Demonstrates the new declarative overlay API with:
//! - Modal with trigger button and content builder
//! - Tooltips on hover
//! - Dropdowns for menus
//!
//! **Key Feature:** Zero overlay-specific code in the event loop!
//! The app runner installs `set_overlay_resolver()` automatically.
//!
//! # Running
//!
//! ```bash
//! cargo run --example overlay_demo --features overlays
//! ```

use lumina::{Color, ColorScheme, Signal, Style, View};
use lumina_ui::layout::{hstack, label, spacer, vstack};
use lumina_ui::overlay::{Modal, Tooltip};
use lumina_ui::theme::{FrostedTheme, ObsidianTheme, Theme, ThemeContext};
use lumina_ui::widgets::{button, ButtonVariant};
use lumina_ui::{Alignment, ModalBackdrop};
use winit::keyboard::KeyCode;

/// Builds modal content as a free function.
fn build_modal_content(dark_mode: bool, show_modal: Signal<bool>) -> View {
    let theme: Box<dyn Theme> = if dark_mode {
        Box::new(ObsidianTheme::new())
    } else {
        Box::new(FrostedTheme::new())
    };
    let colors = theme.colors();
    let text_primary = colors.text;
    let text_secondary = colors.text_secondary;
    let card_bg = colors.surface;

    let cancel_btn = button("Cancel")
        .variant(ButtonVariant::Secondary)
        .theme(&*theme)
        .build()
        .key("modal-cancel-btn");
    let delete_btn = button("Delete")
        .variant(ButtonVariant::Danger)
        .theme(&*theme)
        .build()
        .key("modal-delete-btn");

    let show_modal_cancel = show_modal.clone();
    let show_modal_delete = show_modal;

    vstack([
        label("Confirm Action")
            .font_size(20.0)
            .color(text_primary)
            .build(),
        spacer().min(12.0).into(),
        label("Are you sure you want to proceed?\nThis action cannot be undone.")
            .font_size(14.0)
            .color(text_secondary)
            .build(),
        spacer().min(24.0).into(),
        hstack([
            cancel_btn.on_click(move || {
                show_modal_cancel.set(false);
            }),
            delete_btn.on_click(move || {
                println!("Delete action confirmed!");
                show_modal_delete.set(false);
            }),
        ])
        .gap(12.0)
        .build(),
    ])
    .gap(4.0)
    .build()
    .with_style(|s| {
        s.background(card_bg)
            .corner_radius(12.0)
            .padding(24.0)
            .width(340.0)
            .shadow(16.0, Color::BLACK.with_alpha(0.3), [0.0, 8.0])
    })
}

fn main() {
    let dark_mode = Signal::new(ColorScheme::detect().is_dark());
    let show_modal = Signal::new(false);

    lumina_ui::app("High-Level Overlay Demo")
        .size(800, 600)
        .min_size(400, 300)
        .shortcut(KeyCode::KeyQ, || std::process::exit(0))
        .shortcut(KeyCode::Escape, {
            let show_modal = show_modal.clone();
            move || {
                // Only exit if modal is closed (modal handles its own Escape)
                if !show_modal.get() {
                    std::process::exit(0);
                }
            }
        })
        .shortcut(KeyCode::KeyD, {
            let dark_mode = dark_mode.clone();
            move || dark_mode.update(|d| *d = !*d)
        })
        .build({
            let dark_mode = dark_mode.clone();
            let show_modal = show_modal.clone();

            move |_cx| {
                let dark = dark_mode.get();
                let theme: Box<dyn Theme> = if dark {
                    Box::new(ObsidianTheme::new())
                } else {
                    Box::new(FrostedTheme::new())
                };

                // Set ambient theme so background color and widgets pick it up
                ThemeContext::set_current(if dark {
                    ThemeContext::from_color_scheme(ColorScheme::Dark)
                } else {
                    ThemeContext::from_color_scheme(ColorScheme::Light)
                });

                let colors = theme.colors();
                let text_primary = colors.text;
                let text_secondary = colors.text_secondary;

                // Modal component - wraps trigger button
                // IMPORTANT: Use explicit key so the modal is tracked across rebuilds
                let modal = Modal::new(&show_modal)
                    .key("settings-modal")
                    .trigger(
                        button("Open Modal")
                            .variant(ButtonVariant::Primary)
                            .theme(&*theme)
                            .build(),
                    )
                    .content({
                        let dark_mode = dark_mode.clone();
                        let show_modal = show_modal.clone();
                        move || build_modal_content(dark_mode.get(), show_modal.clone())
                    })
                    .backdrop(ModalBackdrop::Blur {
                        radius: 4.0,
                        tint: Some(Color::BLACK.with_alpha(0.5)),
                    })
                    .dismiss_on_escape(true)
                    .dismiss_on_outside(true)
                    .build();

                // Button with tooltip
                let save_button = Tooltip::new("Save document (Cmd+S)")
                    .key("save-tooltip")
                    .trigger(
                        button("Save")
                            .variant(ButtonVariant::Secondary)
                            .theme(&*theme)
                            .build(),
                    )
                    .placement(Alignment::Top)
                    .build();

                // Another tooltip
                let help_button = Tooltip::new("Get help with this feature")
                    .key("help-tooltip")
                    .trigger(
                        button("Help")
                            .variant(ButtonVariant::Ghost)
                            .theme(&*theme)
                            .build(),
                    )
                    .placement(Alignment::Bottom)
                    .build();

                // Main layout
                vstack([
                    // Title
                    label("High-Level Overlay Demo")
                        .font_size(28.0)
                        .color(text_primary)
                        .build(),
                    label("Zero overlay-specific code in the event loop!")
                        .font_size(14.0)
                        .color(text_secondary)
                        .build(),
                    spacer().min(24.0).into(),
                    // Action buttons
                    hstack([modal, save_button, help_button]).gap(12.0).build(),
                    spacer().min(24.0).into(),
                    // Background content
                    View::new()
                        .style(
                            Style::new()
                                .background(colors.surface)
                                .corner_radius(12.0)
                                .padding(24.0),
                        )
                        .children([vstack([
                            label("Background Content")
                                .font_size(18.0)
                                .color(text_primary)
                                .build(),
                            label("This content will be dimmed when the modal opens.")
                                .font_size(13.0)
                                .color(text_secondary)
                                .build(),
                            label("Hover over buttons to see tooltips.")
                                .font_size(13.0)
                                .color(text_secondary)
                                .build(),
                        ])
                        .build()]),
                    spacer().into(),
                    // Instructions
                    vstack([
                        label("Keyboard Controls:")
                            .font_size(14.0)
                            .color(text_primary)
                            .build(),
                        label("  D: Toggle dark mode")
                            .font_size(12.0)
                            .color(text_secondary)
                            .build(),
                        label("  Escape: Close modal (or quit)")
                            .font_size(12.0)
                            .color(text_secondary)
                            .build(),
                        label("  Q: Quit")
                            .font_size(12.0)
                            .color(text_secondary)
                            .build(),
                    ])
                    .gap(4.0)
                    .build(),
                ])
                .gap(8.0)
                .padding(32.0)
                .build()
            }
        })
        .run();
}
