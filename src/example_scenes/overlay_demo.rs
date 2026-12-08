//! Scene function for `examples/overlay_demo.rs`.

use lumina::{Color, ColorScheme, Radius, Signal, Style, View};

use crate::layout::{hstack, label, spacer, vstack};
use crate::overlay::{Modal, Tooltip};
use crate::theme::{FrostedTheme, ObsidianTheme, Space, Theme, ThemeContext};
use crate::widgets::{ButtonVariant, button, dialog_shell};
use crate::{Alignment, ModalBackdrop};

/// Builds modal content using `dialog_shell`.
fn build_modal_content(dark_mode: bool, show_modal: Signal<bool>, status: Signal<String>) -> View {
    let theme: Box<dyn Theme> = if dark_mode {
        Box::new(ObsidianTheme::new())
    } else {
        Box::new(FrostedTheme::new())
    };
    let text_secondary = theme.colors().text_secondary;

    let body = label("Are you sure you want to proceed?\nThis action cannot be undone.")
        .body()
        .color(text_secondary)
        .build();

    let show_modal_cancel = show_modal.clone();
    let status_cancel = status.clone();
    let show_modal_delete = show_modal;
    let status_delete = status;

    dialog_shell("Confirm Action", body)
        .theme(&*theme)
        .width(360.0)
        .body_padding(Space::Lg)
        .danger(true)
        .cancel_label("Cancel")
        .on_cancel(move || {
            status_cancel.set("Delete cancelled.".to_string());
            show_modal_cancel.set(false);
        })
        .confirm_label("Delete")
        .on_confirm(move || {
            println!("Delete action confirmed!");
            status_delete.set("Item deleted.".to_string());
            show_modal_delete.set(false);
        })
        .build()
}

/// Builds the overlay demo view.
pub fn scene(dark: bool, show_modal: &Signal<bool>, status: &Signal<String>) -> View {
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
    let text_secondary = colors.text_secondary;

    let modal = Modal::new(show_modal)
        .key("settings-modal")
        .trigger(
            button("Open Modal")
                .variant(ButtonVariant::Primary)
                .theme(&*theme)
                .build(),
        )
        .content({
            let show_modal = show_modal.clone();
            let status = status.clone();
            move || build_modal_content(dark, show_modal.clone(), status.clone())
        })
        .backdrop(ModalBackdrop::Blur {
            radius: 4.0,
            tint: Some(Color::BLACK.with_alpha(0.5)),
        })
        .dismiss_on_escape(true)
        .dismiss_on_outside(true)
        .build();

    let save_button = Tooltip::new("Save document (Cmd/Ctrl+S)")
        .key("save-tooltip")
        .trigger(
            button("Save")
                .variant(ButtonVariant::Secondary)
                .theme(&*theme)
                .build()
                .on_click({
                    let status = status.clone();
                    move || status.set("Document saved.".to_string())
                }),
        )
        .placement(Alignment::Top)
        .build();

    let help_button = Tooltip::new("Get help with this feature")
        .key("help-tooltip")
        .trigger(
            button("Help")
                .variant(ButtonVariant::Ghost)
                .theme(&*theme)
                .build()
                .on_click({
                    let status = status.clone();
                    move || {
                        status.set(
                            "Help: Open Modal launches a dialog; hover Save/Help for tooltips."
                                .to_string(),
                        );
                    }
                }),
        )
        .placement(Alignment::Bottom)
        .build();

    vstack([
        label("High-Level Overlay Demo").title().build(),
        label("Zero overlay-specific code in the event loop!")
            .body()
            .color(text_secondary)
            .build(),
        spacer().min(24.0).into(),
        hstack([modal, save_button, help_button])
            .gap(Space::Lg)
            .build(),
        spacer().min(24.0).into(),
        View::new()
            .style(
                Style::new()
                    .background(colors.surface)
                    .corner_radius(Radius::Xl)
                    .padding(Space::Px(24.0)),
            )
            .children([vstack([
                label("Background Content").heading().build(),
                label("This content will be dimmed when the modal opens.")
                    .caption()
                    .build(),
                label("Hover over buttons to see tooltips.")
                    .caption()
                    .build(),
                label(format!("Status: {}", status.get()))
                    .body()
                    .color(colors.text)
                    .build(),
            ])
            .gap(Space::Xs)
            .build()]),
        spacer().into(),
        vstack([
            label("Keyboard Controls:").body().build(),
            label("  \u{2318}S: Save document").caption().build(),
            label("  \u{2318}D: Toggle dark mode").caption().build(),
            label("  Escape: Close modal").caption().build(),
            label("  Q: Quit").caption().build(),
        ])
        .gap(Space::Sm)
        .build(),
    ])
    .gap(Space::Md)
    .padding(Space::Xxl)
    .build()
    .with_style(|s| {
        s.width_percent(100.0)
            .height_percent(100.0)
            .background(colors.background)
    })
}
