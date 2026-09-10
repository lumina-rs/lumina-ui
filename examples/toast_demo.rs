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

use std::time::Duration;

use lumina::ColorScheme;
use lumina_ui::prelude::*;
use lumina_ui::{IconSource, ToastHost, ToastPosition};

fn main() {
    let dark_mode = Signal::new(ColorScheme::detect().is_dark());
    let toasts = ToastHost::new();
    let deleted_count = Signal::new(0u32);

    lumina_ui::app("Toast Host Demo")
        .size(820, 560)
        .min_size(480, 360)
        .shortcut(Shortcut::key_only(Key::Q), "Quit", || std::process::exit(0))
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            {
                let dark_mode = dark_mode.clone();
                move || dark_mode.update(|d| *d = !*d)
            },
        )
        .build({
            let dark_mode = dark_mode.clone();
            let toasts = toasts.clone();
            let deleted_count = deleted_count.clone();

            move |_cx| scene(dark_mode.get(), &toasts, &deleted_count)
        })
        .run()
        .expect("failed to run app");
}

fn scene(dark: bool, toasts: &ToastHost, deleted_count: &Signal<u32>) -> View {
    ThemeContext::set_current(if dark {
        ThemeContext::from_color_scheme(ColorScheme::Dark)
    } else {
        ThemeContext::from_color_scheme(ColorScheme::Light)
    });

    let save = button("Save file")
        .variant(ButtonVariant::Primary)
        .build()
        .on_click({
            let toasts = toasts.clone();
            move || {
                toasts.show(
                    toast("File saved successfully")
                        .variant(ToastVariant::Success)
                        .icon(IconSource::glyph('✓')),
                    Duration::from_secs(4),
                );
            }
        });

    let delete = button("Delete item").build().on_click({
        let toasts = toasts.clone();
        let deleted_count = deleted_count.clone();
        move || {
            deleted_count.update(|n| *n += 1);
            let n = deleted_count.get();
            toasts.show(
                toast(format!("Deleted \"item-{n}\""))
                    .action("Undo")
                    .on_action({
                        let deleted_count = deleted_count.clone();
                        move || deleted_count.update(|n| *n = n.saturating_sub(1))
                    }),
                Duration::from_secs(5),
            );
        }
    });

    let fail = button("Lose connection").build().on_click({
        let toasts = toasts.clone();
        move || {
            // Duration::ZERO ⇒ sticky: never times out, always dismissible.
            toasts.show(
                toast("Connection lost — changes are not being saved").variant(ToastVariant::Error),
                Duration::ZERO,
            );
        }
    });

    let burst = button("Burst of 7").build().on_click({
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

    let clear = button("Dismiss all").build().on_click({
        let toasts = toasts.clone();
        move || toasts.dismiss_all()
    });

    let flip_position = button("Move to top center").build().on_click({
        let toasts = toasts.clone();
        move || toasts.position(ToastPosition::TopCenter)
    });

    let content = vstack([
        label("Toast Host Demo").title().into(),
        label(format!(
            "Items: {}   |   {}",
            deleted_count.get(),
            if dark { "Dark Mode" } else { "Light Mode" }
        ))
        .caption()
        .into(),
        hstack([save, delete, fail]).gap(Space::Lg).build(),
        hstack([burst, clear, flip_position]).gap(Space::Lg).build(),
        View::new().style(Style::new().flex_grow(1.0)),
        label("⌘D: toggle theme  |  Q: quit").caption().into(),
    ])
    .gap(Space::Lg)
    .padding(Space::Xl)
    .build()
    .with_style(|s| {
        let bg = ThemeContext::current_theme().colors().background;
        s.background(bg)
    });

    // The single root attach — the host renders its stack above everything.
    content.toasts(toasts)
}
