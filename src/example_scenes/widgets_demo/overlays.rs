//! The Overlays section — everything that layers over the page and takes
//! focus with it.

use lumina::{Key, Modifier, Shortcut, Signal, View};

use super::WidgetsDemoState;
use super::chrome::{actions, cell, colors, note, spacing, specimen, specimens};
use crate::layout::{hstack, label, vstack};
use crate::widgets::{ButtonVariant, alert_dialog, button, confirm_dialog, input_dialog};
use crate::{Alignment, Modal, Popover, PresentExt, Tooltip};

/// Dialogs, popovers, tooltips, and the sheet.
pub(super) fn overlays(state: &WidgetsDemoState) -> View {
    specimens([
        dialogs(state),
        popover_specimen(state),
        tooltip_specimen(),
        sheet_specimen(state),
    ])
}

fn dialogs(state: &WidgetsDemoState) -> View {
    let sp = spacing();

    let confirm = Modal::new(&state.show_confirm)
        .trigger(trigger("Confirm", ButtonVariant::Secondary))
        .content({
            let show = state.show_confirm.clone();
            move || {
                confirm_dialog(
                    "Publish these changes?",
                    "The gallery will rebuild and anyone with the link will see the update.",
                )
                .on_confirm(close(&show))
                .on_cancel(close(&show))
                .build()
            }
        })
        .build();

    let danger = Modal::new(&state.show_danger)
        .trigger(trigger("Delete", ButtonVariant::Danger))
        .content({
            let show = state.show_danger.clone();
            move || {
                confirm_dialog(
                    "Delete this workspace?",
                    "This cannot be undone. Every document inside it is removed with it.",
                )
                .danger(true)
                .confirm_label("Delete")
                .on_confirm(close(&show))
                .on_cancel(close(&show))
                .build()
            }
        })
        .build();

    let alert = Modal::new(&state.show_alert)
        .trigger(trigger("Alert", ButtonVariant::Secondary))
        .content({
            let show = state.show_alert.clone();
            move || {
                alert_dialog("Saved", "Your changes have been written to disk.")
                    .on_confirm(close(&show))
                    .build()
            }
        })
        .build();

    let input = Modal::new(&state.show_input)
        .trigger(trigger("Input", ButtonVariant::Secondary))
        .content({
            let show = state.show_input.clone();
            let field = state.dialog_input_state.clone();
            move || {
                input_dialog("Rename file", "Enter the new filename:", &field)
                    .confirm_label("Rename")
                    .on_confirm(close(&show))
                    .on_cancel(close(&show))
                    .build()
            }
        })
        .build();

    specimen(
        "Dialog",
        "Modal by definition: the backdrop blocks the page, focus is trapped, \
         and Escape cancels. Reserve them for decisions that cannot wait.",
        vstack([
            hstack([confirm, danger, alert, input]).gap(sp.md).build(),
            note("The destructive one puts the danger on the confirm button, never on cancel."),
        ])
        .gap(sp.md)
        .build(),
    )
}

fn popover_specimen(state: &WidgetsDemoState) -> View {
    let sp = spacing();

    let popover = Popover::new(&state.show_popover)
        .trigger(
            button("Show details")
                .variant(ButtonVariant::Secondary)
                .build()
                .on_click({
                    let show = state.show_popover.clone();
                    move || show.set(!show.get())
                }),
        )
        .placement(Alignment::BottomStart)
        .content(|| {
            vstack([
                label("Anchored surface").subheading().build(),
                label(
                    "A popover keeps its anchor visible and stays interactive. \
                     It flips when it would overflow the window.",
                )
                .caption()
                .wrap(None)
                .build(),
            ])
            .gap(spacing().sm)
            .build()
            .with_style(|s| s.max_width(260.0))
        })
        .build();

    specimen(
        "Popover",
        "Non-modal and anchored — the page keeps working underneath. Escape \
         or an outside click dismisses it.",
        vstack([
            actions([popover]),
            note("The theme owns the panel chrome: background, radius, shadow."),
        ])
        .gap(sp.md)
        .build(),
    )
}

fn tooltip_specimen() -> View {
    let sp = spacing();

    let plain = Tooltip::new("Saves without closing the document")
        .trigger(button("Hover me").variant(ButtonVariant::Secondary).build())
        .build();

    let rich = Tooltip::rich(|| {
        vstack([
            label("Keyboard shortcut").subheading().build(),
            label(format!(
                "{} — save · {} — save as",
                Shortcut::save().display(),
                Shortcut::with_modifiers([Modifier::Primary, Modifier::Shift], Key::S).display()
            ))
            .caption()
            .build(),
        ])
        .gap(spacing().xs)
        .build()
    })
    .trigger(button("Rich content").variant(ButtonVariant::Ghost).build())
    .placement(Alignment::Top)
    .build();

    specimen(
        "Tooltip",
        "Hover-delayed, pointer-only help. It names a control — it never \
         carries information the user needs to complete a task.",
        hstack([cell("Text", plain), cell("Custom view", rich)])
            .gap(sp.xl)
            .build(),
    )
}

fn sheet_specimen(state: &WidgetsDemoState) -> View {
    let sp = spacing();

    let open = button("Open sheet")
        .variant(ButtonVariant::Secondary)
        .build()
        .on_click({
            let show = state.show_sheet.clone();
            move || show.set(true)
        });

    let body = vstack([
        actions([open]),
        note(
            "The drawer is this gallery's own chrome — open it from the menu button on the \
             index, or swipe in from the leading edge.",
        ),
    ])
    .gap(sp.md)
    .build();

    specimen(
        "Sheet & drawer",
        "Presentations, not navigation: they layer over the current screen and \
         hand it back. Both dismiss by swipe as well as by tap.",
        body,
    )
    .sheet(&state.show_sheet, {
        let show = state.show_sheet.clone();
        move || sheet_content(&show)
    })
}

/// The sheet's contents — a settings pane, the shape sheets are usually used for.
fn sheet_content(show: &Signal<bool>) -> View {
    let colors = colors();
    let sp = spacing();

    let done = button("Done")
        .variant(ButtonVariant::Primary)
        .build()
        .on_click(close(show));

    vstack([
        label("Export options").title().build(),
        label(
            "A sheet rises from the bottom edge and rests at a detent. Drag the \
             grabber to move between detents, or down to dismiss.",
        )
        .body()
        .color(colors.text_secondary)
        .wrap(None)
        .build(),
        done,
    ])
    .gap(sp.lg)
    .build()
    .with_style(move |s| {
        s.width_percent(100.0)
            .height_percent(100.0)
            .background(colors.surface)
            .padding(sp.xl)
    })
}

/// A dialog trigger button — all four are the same shape.
fn trigger(text: &str, variant: ButtonVariant) -> View {
    button(text).variant(variant).build()
}

/// The handler every dialog's confirm and cancel share: close it.
fn close(show: &Signal<bool>) -> impl Fn() + 'static {
    let show = show.clone();
    move || show.set(false)
}
