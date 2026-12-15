//! component_clock — a minimal demonstration of `lumina_ui::component`.
//!
//! A `Signal<f32>` ticks forward every 100 ms via `on_interval`, inside
//! a `component("clock", ...)` wrapper. The parent build closure reads
//! no ticking signals and runs only at startup (and on resize); signal
//! changes trigger partial subtree patches via `patch_subtree` rather
//! than re-running the entire parent build.
//!
//! The left panel describes the demo. The right panel is the component:
//! it displays the current time and two build counters.
//!
//! ```text
//! parent builds: 1       ← stays at 1 in the steady state
//! clock builds:  N       ← increments every 100 ms
//! ```
//!
//! If the clock component were *not* wrapped in `component()`, the
//! clock's signal read would register on the parent build Effect and
//! every tick would rebuild the entire tree — `parent builds` would
//! match `clock builds`.
//!
//! # Why `on_interval` rather than `on_tick`
//!
//! `on_tick` only fires while the event loop is *already* awake for
//! some other reason (input, animation, signal dirty, continuous
//! marker). It is not a wall-clock primitive and a clock built on it
//! would freeze as soon as no other activity is keeping the loop
//! alive. `on_interval` schedules a `ControlFlow::WaitUntil` from
//! `about_to_wait` so the runner sleeps exactly long enough for the
//! next deadline and wakes itself to fire the callback. The clock
//! advances on schedule even with no input and no animated views.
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
use std::time::Duration;

use lumina::{ColorScheme, Key, Shortcut, Signal};
use lumina_ui::layout::{hstack, label, spacer, vstack};
use lumina_ui::theme::{Space, ThemeContext};
use lumina_ui::{Radius, component};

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
        .global_shortcut(
            Shortcut::key_only(Key::Escape),
            "Quit",
            lumina_ui::request_close,
        )
        .on_interval(Duration::from_millis(100), {
            // Advance the clock signal every 100 ms. `on_interval`
            // schedules a `ControlFlow::WaitUntil` so the runner
            // sleeps until the next deadline rather than burning
            // frames; the callback fires regardless of whether
            // anything else is keeping the loop alive.
            let time = time.clone();
            move || {
                time.update(|t| *t += 0.1);
            }
        })
        .build({
            let parent_builds = parent_builds.clone();
            let clock_builds = clock_builds.clone();
            let time = time.clone();

            move |_cx| {
                parent_builds.set(parent_builds.get() + 1);
                let colors = ThemeContext::current_theme().colors().clone();

                // Static left panel — describes the demo. Reads no
                // reactive state, so it doesn't pull the parent build
                // into any signal dependency graph.
                let left = vstack([
                    label("component_clock").title().build(),
                    label(
                        "Demonstrates the component() primitive.\n\n\
                         A Signal<f32> advances by 0.1 every 100 ms via\n\
                         on_interval. The clock display on the right is\n\
                         wrapped in component(\"clock\", ...), so signal\n\
                         changes only rebuild that subtree — the parent\n\
                         build closure runs once at startup and on\n\
                         resize.\n\n\
                         Watch the counters: the parent's number stays\n\
                         at 1 while the clock's number advances once\n\
                         every 100 ms. Over ten seconds the gap should\n\
                         be roughly 1 vs 100.\n\n\
                         on_interval keeps the loop alive on its own\n\
                         via ControlFlow::WaitUntil, so the clock\n\
                         advances even with no input or animations.\n\n\
                         Esc: Quit",
                    )
                    .caption()
                    .build(),
                ])
                .gap(Space::Lg)
                .padding(Space::Xl)
                .build()
                .with_style({
                    let surface = colors.surface;
                    move |s| s.width(320.0).background(surface).corner_radius(Radius::Lg)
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
                    let surface_elevated = colors.surface_elevated;
                    move || {
                        clock_builds.set(clock_builds.get() + 1);

                        let now = time.get();
                        vstack([
                            label("clock").caption().build(),
                            label(format!("{:.1} s", now)).title().build(),
                            spacer().min(16.0).into(),
                            label(format!("parent builds: {}", parent_builds.get()))
                                .caption()
                                .build(),
                            label(format!("clock builds:  {}", clock_builds.get()))
                                .caption()
                                .build(),
                        ])
                        .padding(Space::Xl)
                        .build()
                        .with_style(move |s| {
                            s.flex_grow(1.0)
                                .background(surface_elevated)
                                .corner_radius(Radius::Lg)
                        })
                    }
                });

                hstack([left, clock_panel])
                    .gap(Space::Lg)
                    .padding(Space::Xl)
                    .build()
                    .with_style(move |s| s.background(colors.background))
            }
        })
        .run()
        .expect("failed to run app");
}
