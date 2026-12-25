//! Toast Host Demo
//!
//! Exercises the toast *system* — [`ToastHost`] + `.toasts(&host)` — as
//! opposed to the bare card widget:
//!
//! - timed toasts that auto-dismiss (success, info-with-Undo)
//! - a sticky error (never times out, always dismissible)
//! - stacking, overflow queueing (a burst of 7 shows 5 and queues 2)
//! - enter/exit slide+fade and FLIP reflow on middle dismissal
//! - programmatic `dismiss_all`, runtime position change
//!
//! ```bash
//! cargo run --example toast_demo
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::Duration;

use lumina::AlignItems;
use lumina_ui::prelude::*;
use lumina_ui::{ToastHost, ToastPosition};

fn main() {
    let toasts = ToastHost::new();
    let deleted_count = Signal::new(0u32);
    let position = Signal::new(ToastPosition::BottomTrailing);

    lumina_ui::app("Notifications & Toasts")
        .size(820, 560)
        .min_size(480, 360)
        .shortcut(Shortcut::key_only(Key::Q), "Quit", lumina_ui::request_close)
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            lumina_ui::toggle_color_scheme,
        )
        .build({
            let toasts = toasts.clone();
            let deleted_count = deleted_count.clone();
            let position = position.clone();

            move |_cx| {
                scene(
                    lumina_ui::preferences().color_scheme.is_dark(),
                    &toasts,
                    &deleted_count,
                    &position,
                )
            }
        })
        .run()
        .expect("failed to run app");
}

fn scene(
    dark: bool,
    toasts: &ToastHost,
    deleted_count: &Signal<u32>,
    position: &Signal<ToastPosition>,
) -> View {
    let save = button("Save file")
        .variant(ButtonVariant::Primary)
        .build()
        .on_click({
            let toasts = toasts.clone();
            move || {
                toasts.show(
                    toast("File saved successfully")
                        .variant(ToastVariant::Success)
                        .icon(WidgetIcons::pick_or(|i| i.checkmark, '\u{2713}')),
                    Duration::from_secs(4),
                );
            }
        });

    let delete = button("Delete note")
        .variant(ButtonVariant::Danger)
        .build()
        .on_click({
            let toasts = toasts.clone();
            let deleted_count = deleted_count.clone();
            move || {
                deleted_count.update(|n| *n += 1);
                let n = deleted_count.get();
                toasts.show(
                    toast(format!("Deleted \"Draft note {n}\""))
                        .action("Undo")
                        .on_action({
                            let deleted_count = deleted_count.clone();
                            move || deleted_count.update(|n| *n = n.saturating_sub(1))
                        }),
                    Duration::from_secs(5),
                );
            }
        });

    let fail = button("Lose connection")
        .variant(ButtonVariant::Secondary)
        .build()
        .on_click({
            let toasts = toasts.clone();
            move || {
                // Duration::ZERO ⇒ sticky: never times out, always dismissible.
                toasts.show(
                    toast("Connection lost — changes are not being saved")
                        .variant(ToastVariant::Error),
                    Duration::ZERO,
                );
            }
        });

    let burst = button("Burst of 7")
        .variant(ButtonVariant::Secondary)
        .build()
        .on_click({
            let toasts = toasts.clone();
            move || {
                // Five show immediately; two queue and promote as slots free.
                for i in 1..=7 {
                    toasts.show(
                        toast(format!("Background job {i} finished")).variant(ToastVariant::Info),
                        Duration::from_secs(3 + i),
                    );
                }
            }
        });

    let clear = button("Dismiss all")
        .variant(ButtonVariant::Secondary)
        .build()
        .on_click({
            let toasts = toasts.clone();
            move || toasts.dismiss_all()
        });

    let current_pos = position.get();
    let flip_label = if current_pos == ToastPosition::BottomTrailing {
        "Move to top center"
    } else {
        "Move to bottom right"
    };
    let flip_position = button(flip_label)
        .variant(ButtonVariant::Secondary)
        .build()
        .on_click({
            let toasts = toasts.clone();
            let position = position.clone();
            move || {
                let next = if position.get_untracked() == ToastPosition::BottomTrailing {
                    ToastPosition::TopCenter
                } else {
                    ToastPosition::BottomTrailing
                };
                position.set(next);
                toasts.position(next);
            }
        });

    let theme_btn = button(if dark { "Light" } else { "Dark" })
        .variant(ButtonVariant::Secondary)
        .icon(WidgetIcons::pick_or(|i| i.palette, '*'))
        .build()
        .on_click(lumina_ui::toggle_color_scheme);

    let header = hstack([
        vstack([
            label("Notifications & Toasts").title().into(),
            label(format!(
                "Deleted: {}  ·  {}",
                deleted_count.get(),
                if dark { "Dark Mode" } else { "Light Mode" }
            ))
            .caption()
            .into(),
        ])
        .gap(Space::Xs)
        .build(),
        spacer().into(),
        theme_btn,
    ])
    .align(AlignItems::Center)
    .build();

    let theme_hint = Shortcut::new(Modifier::Primary, Key::D).display();
    let quit_hint = Shortcut::key_only(Key::Q).display();

    let content = vstack([
        header,
        hstack([save, delete, fail]).gap(Space::Lg).build(),
        hstack([burst, clear, flip_position]).gap(Space::Lg).build(),
        spacer().into(),
        label(format!("{theme_hint}: Toggle theme  ·  {quit_hint}: Quit"))
            .caption()
            .into(),
    ])
    .gap(Space::Lg)
    .padding(Space::Xl)
    .build();

    // The single root attach — the host renders its stack above everything.
    content.toasts(toasts)
}
