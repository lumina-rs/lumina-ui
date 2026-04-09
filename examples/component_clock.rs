//! component_clock — a minimal demonstration of `lumina_ui::component`.
//!
//! A clock ticks every 100 ms inside a `component("clock", ...)` wrapper.
//! The parent build closure reads no ticking signals and so runs only
//! at startup (and on resize); signal-driven updates to the clock's
//! `Signal<f32>` trigger partial subtree patches via `patch_subtree`
//! rather than re-running the entire parent build.
//!
//! The left panel describes the demo. The right panel is the component:
//! it displays the current time and two build counters.
//!
//! ```text
//! parent builds: 1      ← stays at 1 in the steady state
//! clock builds:  N      ← increments every 100 ms
//! ```
//!
//! If the clock component were *not* wrapped in `component()`, the
//! clock's signal read would register on the parent build Effect and
//! every tick would rebuild the entire tree — `parent builds` would
//! match `clock builds`.
//!
//! # Running
//!
//! ```bash
//! cargo run --example component_clock
//! ```
//!
//! Press `Esc` to quit.

use std::cell::Cell;
use std::rc::Rc;

use lumina::{ColorScheme, Key, Shortcut, Signal};
use lumina_ui::component;
use lumina_ui::layout::{hstack, label, spacer, vstack};
use lumina_ui::theme::{frosted_palette, ThemeContext};

fn main() {
    // Ambient theme. Set once before the app runs — the parent build
    // closure does not touch the theme signal, so it doesn't register
    // a dependency that would force a rebuild.
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Light));

    // Build counters. Plain `Cell<u32>` rather than `Signal<u32>` so
    // reads and writes inside a build closure don't participate in
    // reactive tracking. They exist purely for on-screen display.
    let parent_builds = Rc::new(Cell::new(0u32));
    let clock_builds = Rc::new(Cell::new(0u32));

    // The ticking signal. Only the clock component reads it.
    let time = Signal::new(0.0f32);

    lumina_ui::app("component_clock")
        .size(720, 420)
        .min_size(520, 300)
        .global_shortcut(Shortcut::key_only(Key::Escape), "Quit", || {
            std::process::exit(0)
        })
        .on_tick({
            // `on_tick` fires at a fixed 240 Hz; accumulate `dt` and
            // advance `time` once every 100 ms so the display updates
            // at a human-readable rate.
            let time = time.clone();
            let mut accum = 0.0f32;
            move |dt| {
                accum += dt;
                while accum >= 0.1 {
                    accum -= 0.1;
                    time.update(|t| *t += 0.1);
                }
            }
        })
        .build({
            let parent_builds = parent_builds.clone();
            let clock_builds = clock_builds.clone();
            let time = time.clone();

            move |_cx| {
                parent_builds.set(parent_builds.get() + 1);

                // Static left panel — describes the demo. Reads no
                // reactive state, so it doesn't pull the parent build
                // into any signal dependency graph.
                let left = vstack([
                    label("component_clock").title().build(),
                    label(
                        "Demonstrates the component() primitive.\n\n\
                         A Signal<f32> ticks every 100 ms. The clock\n\
                         display on the right is wrapped in\n\
                         component(\"clock\", ...), so ticks only\n\
                         rebuild that subtree — the parent build\n\
                         closure runs once at startup (and on resize).\n\n\
                         Watch the counters: the parent's number stays\n\
                         at 1 while the clock's number increments every\n\
                         100 ms.\n\n\
                         Esc: Quit",
                    )
                    .caption()
                    .build(),
                ])
                .gap(12.0)
                .padding(24.0)
                .build()
                .with_style(|s| {
                    s.width(320.0)
                        .background(frosted_palette::SURFACE)
                        .corner_radius(12.0)
                });

                // Clock panel. The `component("clock", ...)` wrapper
                // creates an isolated rebuild scope: the closure reads
                // `time`, which registers a dependency on the inner
                // effect only (parent's Effect is not tracked during
                // the nested Effect::new call). When `time` fires, only
                // this subtree is patched into the ViewTree.
                let clock_panel = component("clock", {
                    let time = time.clone();
                    let parent_builds = parent_builds.clone();
                    let clock_builds = clock_builds.clone();
                    move || {
                        clock_builds.set(clock_builds.get() + 1);

                        let now = time.get();
                        vstack([
                            label("clock").caption().build(),
                            label(&format!("{:.1} s", now)).title().build(),
                            spacer().min(16.0).into(),
                            label(&format!("parent builds: {}", parent_builds.get()))
                                .caption()
                                .build(),
                            label(&format!("clock builds:  {}", clock_builds.get()))
                                .caption()
                                .build(),
                        ])
                        .gap(8.0)
                        .padding(24.0)
                        .build()
                        .with_style(|s| {
                            s.flex_grow(1.0)
                                .background(frosted_palette::SURFACE_ELEVATED)
                                .corner_radius(12.0)
                        })
                    }
                });

                hstack([left, clock_panel])
                    .gap(16.0)
                    .padding(24.0)
                    .build()
                    .with_style(|s| {
                        s.background(frosted_palette::BACKGROUND)
                            .width_percent(100.0)
                            .height_percent(100.0)
                    })
            }
        })
        .run();
}
