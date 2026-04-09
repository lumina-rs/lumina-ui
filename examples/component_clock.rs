//! component_clock — a minimal demonstration of `lumina_ui::component`.
//!
//! A `Signal<f32>` ticks forward on every frame (~240 Hz) inside a
//! `component("clock", ...)` wrapper. The parent build closure reads
//! no ticking signals and runs only at startup (and on resize);
//! signal-driven updates to the clock's signal trigger partial
//! subtree patches via `patch_subtree` rather than re-running the
//! entire parent build.
//!
//! The left panel describes the demo. The right panel is the component:
//! it displays the current time and two build counters.
//!
//! ```text
//! parent builds: 1          ← stays at 1 in the steady state
//! clock builds:  14 000+    ← increments once per frame
//! ```
//!
//! If the clock component were *not* wrapped in `component()`, the
//! clock's signal read would register on the parent build Effect and
//! every tick would rebuild the entire tree — `parent builds` would
//! match `clock builds`.
//!
//! # A note on idle gating
//!
//! The app runner's `ActivityState` only schedules another frame when
//! one of these is true: input was received, an animation is ticking,
//! a view declared continuous animations, or a `Signal` was dirtied
//! since the last check (`mark_signals_dirty` is called from
//! `Signal::set`/`Signal::update`). This demo updates `time` by the
//! fixed-timestep `dt` on every `on_tick` invocation — every frame
//! dirties the signal, which keeps the loop alive without any user
//! input or animated views. An earlier version that accumulated `dt`
//! locally and only called `time.update()` once per 100 ms went
//! permanently idle before the accumulator ever crossed the threshold.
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
            // Advance `time` by the fixed-timestep `dt` every tick.
            // `Signal::update` calls `mark_signals_dirty`, which is
            // what keeps `ActivityState::needs_frame` returning true
            // at the end of each frame — without that the loop would
            // idle within a few frames and the clock would stop.
            // The display rounds to 1 decimal (see `{:.1} s` below),
            // so visually the time ticks at ~10 Hz even though the
            // underlying signal fires once per frame.
            let time = time.clone();
            move |dt| {
                time.update(|t| *t += dt);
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
                         A Signal<f32> advances by dt on every frame\n\
                         (~240 Hz). The clock display on the right is\n\
                         wrapped in component(\"clock\", ...), so signal\n\
                         changes only rebuild that subtree — the parent\n\
                         build closure runs once at startup and on\n\
                         resize.\n\n\
                         Watch the counters: the parent's number stays\n\
                         at 1 while the clock's number advances once\n\
                         per frame. Over ten seconds the gap should be\n\
                         roughly 1 vs 2400+.\n\n\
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
