//! error_boundary_demo — panic containment with `lumina_ui::error_boundary`.
//!
//! The right panel counts button clicks and deliberately indexes past the
//! end of a 3-element array on the third click — the classic latent bug
//! that survives the initial build and detonates on a *rebuild*. The
//! boundary catches the panic, shows an `error_state` fallback carrying the
//! panic message, source location, and catch count, and offers two ways
//! out: "Try again" (re-arms and re-panics, proving quarantine + honest
//! retry) and "Reset data & retry" (fixes the counter first, recovering).
//!
//! Watch the sibling clock in the left panel while the right panel is
//! crashed: it keeps ticking, because a caught panic leaves every other
//! reactive scope untouched.
//!
//! Requires `panic = "unwind"` (the default dev profile). In a
//! `panic = "abort"` build the boundary is a documented pass-through and
//! the third click ends the process.
//!
//! ```bash
//! cargo run --example error_boundary_demo
//! ```
//!
//! Press `Esc` to quit.

use std::time::Duration;

use lumina::{ColorScheme, Key, Shortcut, Signal};
use lumina_ui::theme::{Space, ThemeContext, frosted_palette};
use lumina_ui::{
    ButtonVariant, Radius, button, component, error_boundary, error_state, hstack, label, vstack,
};

const CLICK_LABELS: [&str; 3] = ["zero clicks", "one click", "two clicks"];

fn main() {
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Light));

    let clicks = Signal::new(0_usize);
    let ticks = Signal::new(0_u32);

    lumina_ui::app("error_boundary_demo")
        .size(860, 500)
        .min_size(640, 380)
        .global_shortcut(Shortcut::key_only(Key::Escape), "Quit", || {
            std::process::exit(0)
        })
        .on_interval(Duration::from_millis(500), {
            let ticks = ticks.clone();
            move || ticks.update(|t| *t += 1)
        })
        .build({
            let clicks = clicks.clone();
            let ticks = ticks.clone();
            move |_cx| {
                let left = vstack([
                    label("error_boundary_demo").title().build(),
                    label(
                        "The panel on the right indexes a 3-element array\n\
                         with the click count — a latent out-of-bounds bug\n\
                         that panics on the 3rd click, during a reactive\n\
                         rebuild.\n\n\
                         The error_boundary catches it and swaps in an\n\
                         error_state fallback with the panic message and\n\
                         source location. \"Try again\" re-arms without\n\
                         fixing anything (it re-panics; the catch count\n\
                         climbs). \"Reset data & retry\" zeroes the counter\n\
                         first and recovers.\n\n\
                         The clock below is a sibling component — it keeps\n\
                         ticking while the panel is crashed, because the\n\
                         catch never lets the panic reach the reactive\n\
                         core or the event loop.\n\n\
                         Esc: Quit",
                    )
                    .caption()
                    .build(),
                    component("clock", {
                        let ticks = ticks.clone();
                        move || {
                            label(format!("sibling clock: {:.1} s", ticks.get() as f32 * 0.5))
                                .build()
                        }
                    }),
                ])
                .gap(Space::Lg)
                .padding(Space::Xl)
                .build()
                .with_style(|s| {
                    s.width(360.0)
                        .background(frosted_palette::SURFACE)
                        .corner_radius(Radius::Px(12.0))
                });

                let boundary = error_boundary("click-panel", {
                    let clicks = clicks.clone();
                    move || {
                        let count = clicks.get();
                        // The bug: no bounds check. Fine for count 0..=2,
                        // panics on the rebuild triggered by the 3rd click.
                        let caption = CLICK_LABELS[count];
                        vstack([
                            label("buggy widget").caption().build(),
                            label(caption).title().build(),
                            button("Click me").build().on_click({
                                let clicks = clicks.clone();
                                move || clicks.update(|c| *c += 1)
                            }),
                        ])
                        .gap(Space::Lg)
                        .padding(Space::Xl)
                        .build()
                    }
                })
                .fallback({
                    let clicks = clicks.clone();
                    move |caught, reset| {
                        let location = caught
                            .location
                            .as_deref()
                            .unwrap_or("<location unavailable>")
                            .to_owned();
                        let retry_reset = reset.clone();
                        let fix_clicks = clicks.clone();
                        vstack([
                            error_state("This widget crashed")
                                .description(format!(
                                    "{}\nat {location}\ncaught {} time(s)",
                                    caught.message, caught.count
                                ))
                                .retry("Try again", move || retry_reset.reset())
                                .build(),
                            button("Reset data & retry")
                                .variant(ButtonVariant::Secondary)
                                .build()
                                .on_click(move || {
                                    fix_clicks.set(0);
                                    reset.reset();
                                }),
                        ])
                        .gap(Space::Md)
                        .padding(Space::Lg)
                        .build()
                    }
                })
                .build();

                // The styled container wraps the boundary rather than styling
                // its root: partial updates replace the boundary's root view
                // (content or fallback), so styles applied there would vanish
                // on the first patch.
                let panel = vstack([boundary]).build().with_style(|s| {
                    s.flex_grow(1.0)
                        .background(frosted_palette::SURFACE_ELEVATED)
                        .corner_radius(Radius::Px(12.0))
                });

                hstack([left, panel])
                    .gap(Space::Lg)
                    .padding(Space::Xl)
                    .build()
                    .with_style(|s| s.background(frosted_palette::BACKGROUND))
            }
        })
        .run()
        .expect("failed to run app");
}
