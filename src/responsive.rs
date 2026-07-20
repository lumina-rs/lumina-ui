//! Responsive size classes over the ambient viewport (Layer 2 of
//! `docs/RESPONSIVE_DESIGN.md`).
//!
//! [`width_class()`] names the viewport width — [`Compact`](SizeClass::Compact),
//! [`Regular`](SizeClass::Regular), or [`Expanded`](SizeClass::Expanded) —
//! so an app switches layouts at shared breakpoints instead of scattering
//! raw pixel comparisons. It is backed by a `Computed` over
//! [`viewport()`](crate::viewport): builds that read it subscribe to the
//! *class*, not the raw width, so a resize drag only re-runs them when it
//! actually crosses a breakpoint.

use std::cell::{Cell, OnceCell};

use lumina::Computed;

/// Horizontal size class, following the compact/regular/expanded convention.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SizeClass {
    /// Narrow viewport (phone portrait, narrow window). Below 600 px by
    /// default.
    Compact,
    /// Medium viewport (tablet, half-screen, small desktop window).
    /// 600–1024 px by default.
    Regular,
    /// Wide viewport (full desktop). 1024 px and up by default.
    Expanded,
}

/// Breakpoint thresholds in logical pixels.
#[derive(Clone, Copy, Debug)]
pub struct Breakpoints {
    /// Width below which layout is [`SizeClass::Compact`]. Default: 600.
    pub compact: f32,
    /// Width at or above which layout is [`SizeClass::Expanded`].
    /// Default: 1024.
    pub expanded: f32,
}

impl Default for Breakpoints {
    fn default() -> Self {
        Self {
            compact: 600.0,
            expanded: 1024.0,
        }
    }
}

impl Breakpoints {
    /// Maps a viewport width to its size class: below `compact` is
    /// `Compact`, at or above `expanded` is `Expanded`, between is
    /// `Regular`.
    pub fn classify(&self, width: f32) -> SizeClass {
        if width < self.compact {
            SizeClass::Compact
        } else if width >= self.expanded {
            SizeClass::Expanded
        } else {
            SizeClass::Regular
        }
    }
}

thread_local! {
    /// Thresholds consulted by the class computation. Deliberately
    /// non-reactive: breakpoints are set once at startup (see
    /// [`set_breakpoints`] for the recompute caveat).
    static AMBIENT_BREAKPOINTS: Cell<Breakpoints> = const {
        Cell::new(Breakpoints {
            compact: 600.0,
            expanded: 1024.0,
        })
    };
    /// Lazily-created derived signal over the ambient viewport — same
    /// once-per-thread pattern as `AMBIENT_VIEWPORT` in `lib.rs`.
    static AMBIENT_WIDTH_CLASS: OnceCell<Computed<SizeClass>> = const { OnceCell::new() };
}

/// Returns the current horizontal size class of the viewport.
///
/// Reading it inside a build closure subscribes the build to the *class*,
/// not the raw width: the backing `Computed` re-runs its readers only when
/// the classification changes, so resize events that stay between
/// breakpoints never rebuild. Mixing [`viewport()`](crate::viewport) and
/// `width_class()` in one build is safe — the reactive core is glitch-free,
/// so a resize runs the build exactly once, with the width and the class
/// consistent.
///
/// Outside an app runner (golden tests, headless rendering) it classifies
/// [`Viewport::FALLBACK`](crate::Viewport::FALLBACK), 800 px → `Regular`
/// under the default breakpoints; tests drive it by writing
/// `viewport().set(...)`.
///
/// # Example
///
/// ```ignore
/// fn navigation() -> View {
///     match width_class() {
///         SizeClass::Compact => bottom_tab_bar(),
///         SizeClass::Regular => icon_rail(),
///         SizeClass::Expanded => full_sidebar(),
///     }
/// }
/// ```
pub fn width_class() -> SizeClass {
    AMBIENT_WIDTH_CLASS.with(|cell| {
        cell.get_or_init(|| {
            let vp = crate::viewport();
            Computed::new(move || {
                let breakpoints = AMBIENT_BREAKPOINTS.with(Cell::get);
                breakpoints.classify(vp.get().width)
            })
        })
        .get()
    })
}

/// Configures the thresholds [`width_class()`] classifies against.
///
/// Call once at app startup — most conveniently via
/// [`AppBuilder::breakpoints`](crate::AppBuilder::breakpoints) — if the
/// defaults (600/1024) don't fit your app.
///
/// Breakpoints are a non-reactive ambient: changing them after startup
/// does not recompute the class until the next viewport change, so a
/// mid-session change can leave [`width_class()`] classifying the current
/// width against the *old* thresholds until the window next resizes.
pub fn set_breakpoints(breakpoints: Breakpoints) {
    AMBIENT_BREAKPOINTS.with(|cell| cell.set(breakpoints));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Viewport, viewport};
    use std::rc::Rc;

    // Each #[test] runs on its own thread, so the ambient viewport,
    // breakpoints, and class memo are fresh per test — set whatever state
    // the test needs; nothing leaks between tests.

    fn set_width(width: f32) {
        viewport().set(Viewport {
            width,
            height: 600.0,
        });
    }

    #[test]
    fn classify_maps_widths_to_classes() {
        let bp = Breakpoints::default();
        assert_eq!(bp.classify(0.0), SizeClass::Compact);
        assert_eq!(bp.classify(599.9), SizeClass::Compact);
        assert_eq!(bp.classify(600.0), SizeClass::Regular); // boundary is inclusive
        assert_eq!(bp.classify(1023.9), SizeClass::Regular);
        assert_eq!(bp.classify(1024.0), SizeClass::Expanded); // boundary is inclusive
        assert_eq!(bp.classify(2560.0), SizeClass::Expanded);
    }

    #[test]
    fn fallback_viewport_is_regular() {
        // 800 px (Viewport::FALLBACK) sits between the default breakpoints.
        assert_eq!(width_class(), SizeClass::Regular);
    }

    #[test]
    fn class_follows_viewport_writes() {
        set_width(320.0);
        assert_eq!(width_class(), SizeClass::Compact);
        set_width(700.0);
        assert_eq!(width_class(), SizeClass::Regular);
        set_width(1920.0);
        assert_eq!(width_class(), SizeClass::Expanded);
    }

    #[test]
    fn class_only_readers_skip_non_crossing_resizes() {
        set_width(700.0);

        let runs = Rc::new(Cell::new(0));
        let seen = Rc::new(Cell::new(SizeClass::Compact));
        let _effect = lumina::Effect::new({
            let runs = runs.clone();
            let seen = seen.clone();
            move || {
                seen.set(width_class());
                runs.set(runs.get() + 1);
            }
        });
        assert_eq!(runs.get(), 1);
        assert_eq!(seen.get(), SizeClass::Regular);

        // A resize drag inside the Regular band: the memo recomputes to an
        // equal value, so the equality cut stops the wave before the build.
        set_width(800.0);
        set_width(1000.0);
        assert_eq!(runs.get(), 1, "non-crossing resizes must not rebuild");

        // Crossing 1024 changes the class: exactly one re-run.
        set_width(1200.0);
        assert_eq!(runs.get(), 2);
        assert_eq!(seen.get(), SizeClass::Expanded);
    }

    #[test]
    fn viewport_and_class_diamond_runs_once_and_consistent() {
        // viewport → width_class memo → effect, and viewport → effect
        // directly: the classic diamond. The glitch-free core runs the
        // effect exactly once per set(), and the width/class pair it reads
        // is always consistent — never a new width with a stale class.
        set_width(700.0);

        let runs = Rc::new(Cell::new(0));
        let consistent = Rc::new(Cell::new(true));
        let _effect = lumina::Effect::new({
            let runs = runs.clone();
            let consistent = consistent.clone();
            move || {
                let width = viewport().get().width;
                let class = width_class();
                if class != Breakpoints::default().classify(width) {
                    consistent.set(false);
                }
                runs.set(runs.get() + 1);
            }
        });
        assert_eq!(runs.get(), 1);

        // Crossing a breakpoint: both diamond arms change, one run.
        set_width(500.0);
        assert_eq!(runs.get(), 2, "diamond must coalesce to a single run");

        // Not crossing: only the raw-width arm changes — still one run.
        set_width(550.0);
        assert_eq!(runs.get(), 3);

        // Crossing upward through both breakpoints' worth of distance.
        set_width(1400.0);
        assert_eq!(runs.get(), 4);

        assert!(
            consistent.get(),
            "effect observed a width/class pair that disagrees"
        );
    }

    #[test]
    fn custom_breakpoints_reclassify() {
        set_breakpoints(Breakpoints {
            compact: 400.0,
            expanded: 800.0,
        });
        set_width(500.0);
        assert_eq!(width_class(), SizeClass::Regular);
        set_width(800.0);
        assert_eq!(width_class(), SizeClass::Expanded);
        set_width(399.0);
        assert_eq!(width_class(), SizeClass::Compact);
    }

    #[test]
    fn breakpoint_change_applies_on_next_viewport_write() {
        // The documented caveat: breakpoints are a non-reactive ambient, so
        // changing them does not recompute the class by itself.
        set_width(700.0);
        assert_eq!(width_class(), SizeClass::Regular);

        set_breakpoints(Breakpoints {
            compact: 750.0,
            expanded: 1024.0,
        });
        // 700 px is now Compact under the new thresholds, but the memo has
        // no reason to recompute until its reactive source changes.
        assert_eq!(width_class(), SizeClass::Regular);

        set_width(710.0);
        assert_eq!(width_class(), SizeClass::Compact);
    }
}
