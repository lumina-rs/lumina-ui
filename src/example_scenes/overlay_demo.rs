//! Scene function for `examples/overlay_demo.rs`.

use lumina::{Color, ColorScheme, Signal, Style, View};

use crate::layout::{hstack, label, spacer, vstack};
use crate::overlay::{Modal, Tooltip};
use crate::theme::{FrostedTheme, ObsidianTheme, Space, Theme, ThemeContext};
use crate::widgets::{ButtonVariant, button};
use crate::{Alignment, ModalBackdrop};

/// Builds modal content as a free function.
fn build_modal_content(dark_mode: bool, show_modal: Signal<bool>) -> View {
    let theme: Box<dyn Theme> = if dark_mode {
        Box::new(ObsidianTheme::new())
    } else {
        Box::new(FrostedTheme::new())
    };
    let colors = theme.colors();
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
        label("Confirm Action").title().build(),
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
        .gap(Space::Lg)
        .build(),
    ])
    .gap(Space::Sm)
    .build()
    .with_style(|s| {
        s.background(card_bg)
            .corner_radius(theme.radii().xl)
            .padding(24.0)
            .width(340.0)
            .shadow(16.0, Color::BLACK.with_alpha(0.3), [0.0, 8.0])
    })
}

/// Builds the overlay demo view.
pub fn scene(dark: bool, show_modal: &Signal<bool>) -> View {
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
            move || build_modal_content(dark, show_modal.clone())
        })
        .backdrop(ModalBackdrop::Blur {
            radius: 4.0,
            tint: Some(Color::BLACK.with_alpha(0.5)),
        })
        .dismiss_on_escape(true)
        .dismiss_on_outside(true)
        .build();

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

    vstack([
        label("High-Level Overlay Demo").title().build(),
        label("Zero overlay-specific code in the event loop!")
            .font_size(14.0)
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
                    .corner_radius(theme.radii().xl)
                    .padding(24.0),
            )
            .children([vstack([
                label("Background Content").heading().build(),
                label("This content will be dimmed when the modal opens.")
                    .caption()
                    .build(),
                label("Hover over buttons to see tooltips.")
                    .caption()
                    .build(),
            ])
            .build()]),
        spacer().into(),
        vstack([
            label("Keyboard Controls:").body().build(),
            label("  \u{2318}D: Toggle dark mode").caption().build(),
            label("  Escape: Close modal (or quit)").caption().build(),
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
