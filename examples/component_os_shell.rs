//! component_os_shell — the §4d benchmark's visual test subject.
//!
//! Builds a synthetic OS shell with 23 `component()` callsites and
//! ~1000 views (16 windows + 4 taskbar items + 3 sidebar panels). The
//! topology mirrors the OS shell described in §2.2 of
//! `lumina/docs/implementation_plans/AUTOMATIC_SCENE_CACHING_AND_GRANULAR_REBUILD_PLAN.md`.
//!
//! The example serves two purposes:
//!
//! 1. **Visual sanity check** — confirms the topology actually renders
//!    and lays out under the real app runner. The topology is shared
//!    with `benches/component_os_shell.rs` via `example_scenes`, so a
//!    bug here is also a bug in the benchmark.
//! 2. **Live demonstration of granular rebuild** — drives the clock
//!    signal via `on_interval` and (optionally) per-window position
//!    drift via a second interval. The parent build closure runs once
//!    at startup and once per resize; per-second clock ticks and
//!    per-window animation patches its corresponding subtree without
//!    re-running the parent build.
//!
//! The example does *not* contain the benchmark harness — that lives
//! in `benches/component_os_shell.rs` so it can run headlessly under
//! `cargo bench`. This file is purely for eyeballing the test subject.
//!
//! # Running
//!
//! ```bash
//! cargo ex component_os_shell --release
//! ```
//!
//! Press `Esc` to quit.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::Duration;

use lumina::{ColorScheme, Key, Shortcut};
use lumina_ui::example_scenes::component_os_shell::{OsShellState, scene};
use lumina_ui::theme::ThemeContext;

/// Number of windows in the visual example. Matches the §4d target
/// (~1000 views, 23 components). Override at the call site if you want
/// to eyeball a different size.
const WINDOW_COUNT: usize = 16;

fn main() {
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Light));
    // The state owns every signal in the shell. It must outlive the
    // build closure (the components hold cloned signal handles), so it
    // is constructed once before `.build()` is called.
    let state = OsShellState::new(WINDOW_COUNT);

    lumina_ui::app("component_os_shell")
        .size(1100, 720)
        .min_size(900, 560)
        .global_shortcut(
            Shortcut::key_only(Key::Escape),
            "Quit",
            lumina_ui::request_close,
        )
        // Clock tick — fires the `taskbar.clock` component's signal
        // once per second. Only that subtree is patched into the tree;
        // the parent build closure does not re-run.
        .on_interval(Duration::from_millis(1000), {
            let time = state.time.clone();
            move || {
                time.update(|t| *t += 1.0);
            }
        })
        // Window drift — animates the first window's position so a
        // viewer can see the partial-update path in action without
        // having to instrument the renderer. The drift only patches
        // `window.0`; all other windows stay cache-hit.
        .on_interval(Duration::from_millis(33), {
            let pos = state.windows[0].position.clone();
            // Capture the original position for the cosine sweep so
            // the window orbits its starting point rather than drifting.
            let (origin_x, origin_y) = pos.get();
            // Plain mutable accumulator — not a Signal, so reads do
            // not participate in tracking.
            let mut t: f32 = 0.0;
            move || {
                t += 0.033;
                let dx = (t * 1.5).cos() * 12.0;
                let dy = (t * 1.5).sin() * 8.0;
                pos.set((origin_x + dx, origin_y + dy));
            }
        })
        .build(move |_cx| {
            // The build closure reads no ticking signals — every
            // `signal.get()` happens inside a `component()` build_fn.
            // The §2.2 invariant: parent runs once at startup and on
            // resize, never on a clock tick or window drift.
            scene(&state)
        })
        .run()
        .expect("failed to run app");
}
