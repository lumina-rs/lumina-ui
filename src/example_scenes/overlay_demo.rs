//! Scene function for `examples/overlay_demo.rs`.

use lumina::{AlignItems, Color, Key, Modifier, Radius, Shortcut, Signal, View};

use crate::WidgetIcons;
use crate::layout::{hstack, label, page, spacer, vstack};
use crate::overlay::{Modal, Tooltip};
use crate::theme::{Space, ThemeContext};
use crate::widgets::{ButtonVariant, button, dialog_shell, panel};
use crate::{Alignment, ModalBackdrop};

/// Builds modal content using `dialog_shell`.
fn build_modal_content(show_modal: Signal<bool>, status: Signal<String>) -> View {
    let text_secondary = ThemeContext::current_theme().colors().text_secondary;

    let body = label("Are you sure you want to proceed?\nThis action cannot be undone.")
        .body()
        .color(text_secondary)
        .build();

    let show_modal_cancel = show_modal.clone();
    let status_cancel = status.clone();
    let show_modal_delete = show_modal;
    let status_delete = status;

    dialog_shell("Confirm Action", body)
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
            status_delete.set("Item deleted.".to_string());
            show_modal_delete.set(false);
        })
        .build()
}

/// Builds the overlay demo view.
pub fn scene(show_modal: &Signal<bool>, status: &Signal<String>) -> View {
    let theme = ThemeContext::current_theme();
    let text_secondary = theme.colors().text_secondary;
    let dark = theme.colors().background.luminance() < 0.5;

    let modal = Modal::new(show_modal)
        .key("settings-modal")
        .trigger(button("Open Modal").variant(ButtonVariant::Primary).build())
        .content({
            let show_modal = show_modal.clone();
            let status = status.clone();
            move || build_modal_content(show_modal.clone(), status.clone())
        })
        .backdrop(ModalBackdrop::Blur {
            radius: 4.0,
            tint: Some(Color::BLACK.with_alpha(0.5)),
        })
        .dismiss_on_escape(true)
        .dismiss_on_outside(true)
        .build();

    let save_key = Shortcut::save().display();
    let theme_key = Shortcut::new(Modifier::Primary, Key::D).display();
    let quit_key = Shortcut::key_only(Key::Q).display();

    let save_button = Tooltip::new(format!("Save document ({save_key})"))
        .key("save-tooltip")
        .trigger(
            button("Save")
                .variant(ButtonVariant::Secondary)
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

    let theme_button = button(if dark { "Light" } else { "Dark" })
        .variant(ButtonVariant::Secondary)
        .icon(WidgetIcons::pick_or(|i| i.palette, '*'))
        .build()
        .on_click(crate::toggle_color_scheme);

    let header = hstack([
        vstack([
            label("Modals & Tooltips").title().build(),
            label("Declarative modal dialogs, backdrop blur, focus trapping, and tooltips.")
                .body()
                .color(text_secondary)
                .build(),
        ])
        .gap(Space::Xs)
        .build(),
        spacer().build(),
        theme_button,
    ])
    .align(AlignItems::Center)
    .build();

    let body = vstack([
        header,
        hstack([modal, save_button, help_button])
            .gap(Space::Lg)
            .build(),
        panel()
            .padding(Space::Xl)
            .corner_radius(Radius::Xl)
            .gap(Space::Xs)
            .build(vec![
                label("Background Content").heading().build(),
                label("This content dims behind the backdrop when the modal opens.")
                    .caption()
                    .build(),
                label("Hover over Save or Help to inspect tooltip placement.")
                    .caption()
                    .build(),
                label(format!("Status: {}", status.get())).body().build(),
            ]),
        label(format!(
            "{save_key}: Save  ·  {theme_key}: Toggle theme  ·  Esc: Dismiss modal  ·  {quit_key}: Quit"
        ))
        .caption()
        .build(),
    ])
    .gap(Space::Xl)
    .build();

    page(body).max_width(760.0).build()
}
