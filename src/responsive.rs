//! Responsive size classes over the ambient viewport (Layer 2 of
//! `docs/completed/RESPONSIVE_DESIGN.md`).
//!
//! [`width_class()`] names the viewport width — [`Compact`](SizeClass::Compact),
//! [`Regular`](SizeClass::Regular), or [`Expanded`](SizeClass::Expanded) —
//! so an app switches layouts at shared breakpoints instead of scattering
//! raw pixel comparisons. It is backed by a `Computed` over
//! [`viewport()`](crate::viewport): builds that read it subscribe to the
//! *class*, not the raw width, so a resize drag only re-runs them when it
//! actually crosses a breakpoint.

use std::cell::{Cell, OnceCell};

use lumina::{Computed, View};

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

/// Selects a view to build based on the current [`SizeClass`].
///
/// Created by [`adaptive()`]. Set one closure per size class you want to
/// handle; [`build`](Adaptive::build) evaluates only the one that wins for
/// the current [`width_class()`] and returns its `View`. Because it reads
/// `width_class()`, a build that uses `adaptive()` re-runs when — and only
/// when — the viewport crosses a breakpoint.
///
/// # Fallback
///
/// Unspecified arms fall back to the nearest specified one, **preferring
/// smaller**: the active class first, then the nearest smaller arm, then
/// the nearest larger. A smaller layout always fits a larger window, so a
/// window wider than any layout you designed for still gets your widest;
/// the reverse — forcing a wide layout into a narrow window — is what the
/// preference avoids. Specify only the classes that actually differ:
///
/// ```ignore
/// // A two-layout app: stacked when narrow, side-by-side otherwise.
/// // Expanded is unspecified, so it falls back to the Regular arm.
/// adaptive()
///     .compact(|| vstack([nav(), content()]).into())
///     .regular(|| hstack([nav(), content()]).into())
///     .build()
/// ```
///
/// With no arm specified for any reachable class, `build()` returns an
/// empty [`View`] — harmless, but it means you forgot to describe a layout.
pub struct Adaptive {
    compact: Option<Box<dyn FnOnce() -> View>>,
    regular: Option<Box<dyn FnOnce() -> View>>,
    expanded: Option<Box<dyn FnOnce() -> View>>,
}

/// Starts an [`Adaptive`] builder that picks a layout by [`SizeClass`].
///
/// See [`Adaptive`] for the fallback rules and an example.
pub fn adaptive() -> Adaptive {
    Adaptive {
        compact: None,
        regular: None,
        expanded: None,
    }
}

impl Adaptive {
    /// Sets the view built when the viewport is [`SizeClass::Compact`].
    pub fn compact(mut self, f: impl FnOnce() -> View + 'static) -> Self {
        self.compact = Some(Box::new(f));
        self
    }

    /// Sets the view built when the viewport is [`SizeClass::Regular`].
    pub fn regular(mut self, f: impl FnOnce() -> View + 'static) -> Self {
        self.regular = Some(Box::new(f));
        self
    }

    /// Sets the view built when the viewport is [`SizeClass::Expanded`].
    pub fn expanded(mut self, f: impl FnOnce() -> View + 'static) -> Self {
        self.expanded = Some(Box::new(f));
        self
    }

    /// Evaluates the arm that wins for the current [`width_class()`] and
    /// returns its view, applying the smaller-preferring fallback described
    /// on [`Adaptive`]. Returns an empty [`View`] only when no arm covers a
    /// reachable class.
    pub fn build(self) -> View {
        // Preference per active class: exact, then nearest smaller, then
        // nearest larger. A smaller layout fits a larger window; not vice
        // versa — so we only ever fall *up* as a last resort.
        let (first, second, third) = match width_class() {
            SizeClass::Compact => (self.compact, self.regular, self.expanded),
            SizeClass::Regular => (self.regular, self.compact, self.expanded),
            SizeClass::Expanded => (self.expanded, self.regular, self.compact),
        };
        first
            .or(second)
            .or(third)
            .map(|f| f())
            .unwrap_or_else(View::new)
    }
}

impl From<Adaptive> for View {
    fn from(adaptive: Adaptive) -> Self {
        adaptive.build()
    }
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

    // --- adaptive() ---------------------------------------------------------

    /// Builds an `adaptive()` whose arms record which one ran, into `log`,
    /// and how many arms were evaluated, into `runs`. Only the arms named in
    /// `arms` are specified, so fallback behavior is observable by omission.
    fn probe(
        arms: &[SizeClass],
        log: &Rc<Cell<&'static str>>,
        runs: &Rc<Cell<usize>>,
    ) -> super::Adaptive {
        let arm = |a: &mut super::Adaptive, class: SizeClass, name: &'static str| {
            let log = log.clone();
            let runs = runs.clone();
            let f = move || {
                log.set(name);
                runs.set(runs.get() + 1);
                View::new()
            };
            match class {
                SizeClass::Compact => a.compact = Some(Box::new(f)),
                SizeClass::Regular => a.regular = Some(Box::new(f)),
                SizeClass::Expanded => a.expanded = Some(Box::new(f)),
            }
        };
        let mut a = adaptive();
        for &class in arms {
            let name = match class {
                SizeClass::Compact => "compact",
                SizeClass::Regular => "regular",
                SizeClass::Expanded => "expanded",
            };
            arm(&mut a, class, name);
        }
        a
    }

    fn chose(width: f32, arms: &[SizeClass]) -> (&'static str, usize) {
        set_width(width);
        let log = Rc::new(Cell::new("<none>"));
        let runs = Rc::new(Cell::new(0));
        let _ = probe(arms, &log, &runs).build();
        (log.get(), runs.get())
    }

    #[test]
    fn adaptive_picks_the_exact_arm() {
        let all = &[SizeClass::Compact, SizeClass::Regular, SizeClass::Expanded];
        assert_eq!(chose(320.0, all), ("compact", 1));
        assert_eq!(chose(800.0, all), ("regular", 1));
        assert_eq!(chose(1600.0, all), ("expanded", 1));
    }

    #[test]
    fn adaptive_evaluates_only_the_winning_arm() {
        // Three arms specified, but exactly one closure must run — the other
        // two are never evaluated, so their side effects never happen.
        let all = &[SizeClass::Compact, SizeClass::Regular, SizeClass::Expanded];
        let (_, runs) = chose(800.0, all);
        assert_eq!(runs, 1);
    }

    #[test]
    fn adaptive_falls_back_to_nearest_smaller() {
        // Regular active, only compact specified → falls down to compact.
        assert_eq!(chose(800.0, &[SizeClass::Compact]).0, "compact");
        // Expanded active, compact + regular specified → nearest smaller is
        // regular, not compact.
        assert_eq!(
            chose(1600.0, &[SizeClass::Compact, SizeClass::Regular]).0,
            "regular"
        );
    }

    #[test]
    fn adaptive_falls_up_only_when_no_smaller_exists() {
        // Compact active, only regular specified → nothing smaller, so it
        // falls up to regular.
        assert_eq!(chose(320.0, &[SizeClass::Regular]).0, "regular");
        // Compact active, only expanded specified → falls all the way up.
        assert_eq!(chose(320.0, &[SizeClass::Expanded]).0, "expanded");
    }

    #[test]
    fn adaptive_with_no_arms_builds_empty_without_panicking() {
        set_width(800.0);
        // No arm covers any class: returns an empty View rather than
        // panicking or looping.
        let _: View = adaptive().build();
    }

    #[test]
    fn adaptive_rebuilds_only_on_breakpoint_crossings() {
        // adaptive() reads width_class(), so it inherits the class-only
        // rebuild granularity: a build using it re-runs on crossings, not on
        // every resize pixel.
        set_width(700.0);
        let runs = Rc::new(Cell::new(0));
        let _effect = lumina::Effect::new({
            let runs = runs.clone();
            move || {
                let _: View = adaptive()
                    .compact(View::new)
                    .regular(View::new)
                    .expanded(View::new)
                    .into();
                runs.set(runs.get() + 1);
            }
        });
        assert_eq!(runs.get(), 1);

        set_width(900.0); // still Regular
        assert_eq!(runs.get(), 1, "non-crossing resize must not rebuild");

        set_width(1400.0); // crosses into Expanded
        assert_eq!(runs.get(), 2);
    }
}
