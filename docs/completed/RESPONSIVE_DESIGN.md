# Responsive Design

Design proposal for adaptive layouts in Lumina UI.

## Problem

Today, widgets build against a fixed layout. Window size is not part of the
reactive system, so the app runner compensates with a blunt instrument: when a
resize lands (the `pending_resize` branch of `RedrawRequested` in `app.rs`),
it recreates the entire build effect, forcing a full rebuild of every app on
every resize — whether or not anything in the app depends on window size.
Meanwhile, widgets still have no way to *know* the viewport size or adapt
their structure to it.

This means:
- An app can't show a sidebar on wide screens and collapse it on narrow ones
- Widgets can't conditionally show/hide elements based on available space

Flexbox handles *stretching*, but not *restructuring*. (Column-count
adaptation — 3 columns on desktop, 1 on mobile — used to be on this list,
but lumina's CSS Grid solved it at the layout level; see
`responsive_grid()` below.)

## Design Goals

1. **Reactive** — viewport changes propagate through the signal system like any other state
2. **Idiomatic** — follows existing patterns (ambient thread-local, Signal, builder API)
3. **Layered** — raw signal for power users, size classes for common cases, layout helpers for convenience
4. **Zero cost when unused** — apps that don't query the viewport pay nothing
5. **Infallible** — no panicking paths; widgets work unchanged in golden tests and headless rendering

## Architecture

Three layers, each built on the one below:

```
┌─────────────────────────────────────────────┐
│  Layer 3: Adaptive Layout Helpers           │
│  adaptive()                                 │
├─────────────────────────────────────────────┤
│  Layer 2: Size Classes                      │
│  SizeClass enum, width_class(), Breakpoints │
├─────────────────────────────────────────────┤
│  Layer 1: Viewport Signal                   │
│  Signal<Viewport>, ambient context          │
└─────────────────────────────────────────────┘
```

`responsive_grid()` (already implemented) lives alongside these helpers in
`src/layout/mod.rs` but sits on none of the layers: it delegates column
computation to lumina's CSS Grid, which sizes from the container, not the
viewport.

---

## Layer 1: Viewport Signal

### The primitive

```rust
/// The current viewport dimensions in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub width: f32,
    pub height: f32,
}

impl Viewport {
    /// The value `viewport()` holds before the app runner publishes the real
    /// window size — and permanently, in golden tests and headless rendering.
    /// 800×600 matches the AppBuilder default and classifies as `Regular`.
    pub const FALLBACK: Viewport = Viewport { width: 800.0, height: 600.0 };

    pub fn aspect_ratio(&self) -> f32 {
        self.width / self.height
    }

    pub fn is_landscape(&self) -> bool {
        self.width > self.height
    }

    pub fn is_portrait(&self) -> bool {
        self.height > self.width
    }
}
```

### Ambient context

Following the `set_timer()` / `safe_area_insets()` pattern — a thread-local
the app runner writes and widgets read. Unlike the earlier draft of this
design, the ambient *owns* the signal and creates it lazily on first access.
This makes `viewport()` infallible — no `Option`, no `unwrap()` in widget
code (see `feedback_no_panics`) — and removes the need for a separate
installer function. The runner, tests, and widgets all reach the same signal
through the same public call:

```rust
use std::cell::OnceCell;

thread_local! {
    static AMBIENT_VIEWPORT: OnceCell<Signal<Viewport>> = const { OnceCell::new() };
}

/// Returns the ambient viewport signal.
///
/// Reading it inside a build closure creates a reactive dependency: the
/// build re-runs when the window resizes. Outside an app runner (golden
/// tests, headless rendering) the signal holds [`Viewport::FALLBACK`]
/// until someone writes to it — tests set real values with
/// `viewport().set(...)`.
pub fn viewport() -> Signal<Viewport> {
    AMBIENT_VIEWPORT.with(|cell| {
        cell.get_or_init(|| Signal::new(Viewport::FALLBACK)).clone()
    })
}
```

### App runner integration

Two touch points, both writing through the public `viewport()` accessor.

**Initial sync** — after window creation, from the *actual* window size, not
the configured one. With `.maximized(true)` the configured width/height and
the real size differ until the first resize event; and logical size requires
dividing by the scale factor:

```rust
// After window + renderer creation:
let size = window.inner_size();
let scale = window.scale_factor() as f32;
viewport().set(Viewport {
    width: size.width as f32 / scale,
    height: size.height as f32 / scale,
});
```

**Resize** — in `RedrawRequested`, where `pending_resize` is consumed. NOT in
the raw `WindowEvent::Resized` handler: macOS can fire re-entrant `Resized`
events mid-render (see the re-entrancy notes in `app.rs`), and `Signal::set`
runs subscribed effects synchronously — setting the signal there would run
the build closure during an in-flight render. The `pending_resize` deferral
already exists to absorb exactly this; the signal write joins it:

```rust
if let Some((w, h)) = self.pending_resize.take() {
    let scale = renderer.scale_factor();
    viewport().set(Viewport {
        width: w as f32 / scale,
        height: h as f32 / scale,
    });
    // No create_build_effect() recreation. If the build read viewport(),
    // the set() above just re-ran it through normal dependency tracking
    // (Effects re-track dependencies on every run, so no stale
    // subscriptions accumulate). If it didn't, nothing rebuilds — see
    // the behavior change note below.
    self.apply_pending_view();
    self.needs_rebuild.set(false);
}
```

> **Behavior change.** Today every app rebuilds on every resize. After this
> change, apps that never read `viewport()` stop rebuilding on resize
> entirely. Layout still recomputes every frame from `renderer.size()`, so
> pure flexbox layouts adapt exactly as before — the only code affected is
> anything that bakes window-size-dependent values into views at *build*
> time through a side channel (e.g. reading `window.inner_size()` inside a
> build closure). An audit of the in-tree examples found no such case, but
> Phase 0 adds a `resize` tool to lumina-devtools so the removal can be
> verified against the examples, not just reasoned about.

### Usage

```rust
fn my_widget() -> View {
    let vp = viewport().get(); // reactive — triggers rebuild on resize

    if vp.width > 800.0 {
        hstack([sidebar(), content()]).into()
    } else {
        vstack([content()]).into() // hide sidebar on narrow windows
    }
}
```

---

## Layer 2: Size Classes

Raw pixel queries get repetitive and inconsistent across an app. Size classes provide named breakpoints.

### Types

```rust
/// Horizontal size class, following the compact/regular/expanded convention.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SizeClass {
    /// Narrow viewport (phone portrait, narrow window). < 600px default.
    Compact,
    /// Medium viewport (tablet, half-screen, small desktop window). 600–1024px default.
    Regular,
    /// Wide viewport (full desktop). > 1024px default.
    Expanded,
}

/// Breakpoint thresholds in logical pixels.
#[derive(Clone, Copy, Debug)]
pub struct Breakpoints {
    /// Width below which layout is `Compact`. Default: 600.
    pub compact: f32,
    /// Width above which layout is `Expanded`. Default: 1024.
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
```

### Ambient breakpoints

```rust
thread_local! {
    static AMBIENT_BREAKPOINTS: Cell<Breakpoints> = const { Cell::new(Breakpoints {
        compact: 600.0,
        expanded: 1024.0,
    }) };
}

/// Returns the current horizontal size class based on viewport width.
///
/// Convenience wrapper around `viewport()` + `Breakpoints::classify()`.
/// Reading it inside a build closure creates a reactive dependency on the
/// viewport signal. Outside an app runner it classifies
/// `Viewport::FALLBACK` (→ `Regular`).
pub fn width_class() -> SizeClass {
    let vp = viewport().get();
    let bp = AMBIENT_BREAKPOINTS.with(|cell| cell.get());
    bp.classify(vp.width)
}

/// Configures the breakpoint thresholds for size class computation.
///
/// Call once at app startup if the defaults (600/1024) don't fit your app.
pub fn set_breakpoints(breakpoints: Breakpoints) {
    AMBIENT_BREAKPOINTS.with(|cell| cell.set(breakpoints));
}
```

### Rebuild granularity

`width_class()` as sketched above reads the raw viewport signal, so a build
that calls it would re-run on every resize event even when the class doesn't
change. Lumina now has the primitive that fixes this: `Computed<T>` is a
lazy, change-only derived signal (memo semantics merged 2026-07-18 as
c8b44aa, rebuilt the same day on the glitch-free push-pull core) — it
computes on first read, recomputes at most once per transaction and only
when pulled, and re-runs readers only when the recomputed value differs per
`PartialEq`. The core is glitch-free: a build closure may read both
`viewport()` and `width_class()` in the same pass (a diamond) and still runs
exactly once per resize, always seeing the two values consistent.

The implementation (in `src/responsive.rs`) therefore backs `width_class()`
with a `Computed<SizeClass>` over the viewport signal, created lazily on
first call in a thread-local `OnceCell` — the same ambient pattern as the
viewport signal itself, needing no app-runner wiring:

```rust
let class = Computed::new(move || {
    let bp = AMBIENT_BREAKPOINTS.with(|cell| cell.get());
    bp.classify(viewport_signal.get().width)
});
```

Builds that read `width_class()` then subscribe to the *class*, not the raw
width: a resize drag from 700 → 900 px recomputes the (cheap) classification
once per event (pulled by the subscribed build effect) but never re-runs
builds, because the value stays `Regular` until the 1024 px boundary is
crossed. If nothing subscribes, resizes cost one dirty-flag write and zero
recomputes. One wrinkle: `set_breakpoints()` mutates a
non-reactive `thread_local`, so a breakpoint change after startup won't
recompute the class until the next resize — acceptable since breakpoints are
documented as set-once-at-startup.

### AppBuilder integration

```rust
impl AppBuilder {
    /// Sets custom breakpoint thresholds for responsive size classes.
    pub fn breakpoints(self, compact_below: f32, expanded_above: f32) -> Self {
        set_breakpoints(Breakpoints {
            compact: compact_below,
            expanded: expanded_above,
        });
        self
    }
}
```

### Usage

```rust
fn navigation() -> View {
    match width_class() {
        SizeClass::Compact => bottom_tab_bar(&tabs),
        SizeClass::Regular => rail(&tabs),           // narrow sidebar, icons only
        SizeClass::Expanded => full_sidebar(&tabs),  // labels + icons
    }
}
```

---

## Layer 3: Adaptive Layout Helpers

### `adaptive()` — branch on size class

```rust
/// Builds different views based on the current size class.
///
/// Each arm is only evaluated when its size class is active.
/// Unspecified arms fall back to the nearest specified one, preferring
/// smaller: exact match, then the nearest smaller arm, then the nearest
/// larger. A smaller layout always fits a larger window; the reverse is
/// not true. As long as any arm is specified, `build()` never renders an
/// empty view.
///
/// # Example
///
/// ```ignore
/// adaptive()
///     .compact(|| vstack([card_a(), card_b()]).into())
///     .regular(|| hstack([card_a(), card_b()]).into())
///     .expanded(|| hstack([card_a(), card_b(), card_c()]).into())
///     .build()
/// ```
pub struct Adaptive {
    compact: Option<Box<dyn FnOnce() -> View>>,
    regular: Option<Box<dyn FnOnce() -> View>>,
    expanded: Option<Box<dyn FnOnce() -> View>>,
}

pub fn adaptive() -> Adaptive { ... }

impl Adaptive {
    pub fn compact(mut self, f: impl FnOnce() -> View + 'static) -> Self { ... }
    pub fn regular(mut self, f: impl FnOnce() -> View + 'static) -> Self { ... }
    pub fn expanded(mut self, f: impl FnOnce() -> View + 'static) -> Self { ... }

    pub fn build(self) -> View {
        // Preference order per class: exact, nearest smaller, nearest larger.
        let (first, second, third) = match width_class() {
            SizeClass::Compact => (self.compact, self.regular, self.expanded),
            SizeClass::Regular => (self.regular, self.compact, self.expanded),
            SizeClass::Expanded => (self.expanded, self.regular, self.compact),
        };
        first.or(second).or(third)
            .map(|f| f())
            .unwrap_or_else(View::new) // only reachable with zero arms specified
    }
}
```

The fallback chain means you only need to specify the variants that differ.

### `responsive_grid()` — auto-column grid

**Implemented** (`src/layout/mod.rs`) — and no longer part of the viewport
machinery. Lumina exposes CSS Grid on `Style`, and the engine computes the
column count from the container's laid-out width at layout time.
`responsive_grid()` is thin sugar over that primitive:

```rust
/// # Example
///
/// ```ignore
/// responsive_grid(cards)
///     .min_column_width(280.0)
///     .gap(16.0)
///     .build()
/// ```
impl ResponsiveGrid {
    pub fn min_column_width(mut self, width: f32) -> Self { ... }
    pub fn gap(mut self, gap: f32) -> Self { ... }
    pub fn padding(mut self, padding: f32) -> Self { ... }

    pub fn build(self) -> View {
        let style = Style::new()
            .grid_columns([GridTrack::repeat(
                RepeatCount::AutoFill,
                vec![GridTrack::minmax(
                    TrackBound::Px(self.min_column_width),
                    TrackBound::Fr(1.0),
                )],
            )])
            .gap(self.gap)
            .padding(self.padding);

        View::new().style(style).children(self.items)
    }
}
```

Because the column count derives from the container rather than the
viewport, a grid next to a sidebar or inside a split pane is correct by
construction — no `available_width` override, no viewport read, no rebuild
on resize (the engine re-runs layout every frame anyway). An earlier draft
approximated this with flexbox: viewport-width column math, row chunking,
and phantom cells padding the last row. All of that dissolved when the
engine grew real grid — items are flat children of one grid container, and
partial last rows keep their column width natively.

---

## What About Container Queries?

Container queries (adapting a widget based on its *own* available space rather than the viewport) are more powerful but require fundamentally different infrastructure:

1. **Layout chicken-and-egg** — a widget's available space is only known *after* layout, but the widget tree is built *before* layout. This requires either a two-pass build or deferred view construction.
2. **Lumina's layout engine** runs one flexbox pass (plus a post-layout
   wrapped-text re-measure); there is no general measure → rebuild →
   re-layout loop. Adding one is a Lumina engine change, not something
   lumina-ui can bolt on.

**Not in scope.** Viewport-level adaptation covers the vast majority of responsive use cases (navigation patterns, show/hide panels). Container queries can be designed later as a Lumina layout primitive if real demand emerges. The case that used to bite — `responsive_grid` inside a constrained pane — dissolved when grids moved to the engine: auto-fill column counts are computed from the container's laid-out width, which is exactly the container-query answer for grids. What remains out of scope is container-driven *restructuring* — swapping widget trees based on a widget's own measured size.

---

## Decisions

**Breakpoint defaults: 600/1024.** The 600 boundary matches Material Design
3's compact threshold. The upper boundary is deliberately *not* MD3's (840):
lumina apps are desktop-first, and an 840–1024px window — half of a 1440p
display, a comfortable laptop window — still reads as "medium," where a rail
serves better than a full sidebar. 1024 draws the line where desktop apps
conventionally go full-chrome. Configurable via `set_breakpoints()`, so the
defaults just need to be reasonable.

**No hysteresis.** CSS media queries don't have it. SwiftUI size classes don't have it. In practice a resize produces at most one rebuild per frame: winit delivers roughly one `Resized` per frame, the runner writes the signal once per consumed resize, and `Signal::set` skips notification entirely when the value is unchanged. The worst case — flickering when the edge sits exactly at 600px — is a niche scenario where the "correct" answer is ambiguous anyway. If it becomes a real problem, hysteresis can be added inside `Breakpoints::classify()` by tracking the last-emitted class, with zero API changes.

**No `height_class()`.** Vertical adaptation is extremely rare. The raw `viewport().get().height` is right there if someone needs it. If demand appears, it's a 5-line addition.

**No debouncing.** `Signal::set()` skips notification when the value is equal (`PartialEq`). Smooth resize is desirable — apps should visually adapt as you drag, not jump after you release. Debouncing would make resize feel laggy.

**No installer function.** An earlier draft had a `pub(crate) set_viewport_signal()` the runner used to install its own signal. That visibility couldn't work — the testing story requires setting the viewport from integration tests (`tests/`), which live outside the crate — and a public installer invites two sources of truth. The lazily-initialized ambient signal serves runner, widgets, and tests through one infallible accessor.

---

## Testing

### Unit and integration tests

`viewport()` is public and infallible, so responsive behavior is testable
from anywhere — including integration tests — by writing to the signal
before building:

```rust
#[test]
fn sidebar_collapses_on_narrow() {
    viewport().set(Viewport { width: 500.0, height: 800.0 });
    let view = my_app_layout();
    // Assert sidebar is absent...

    viewport().set(Viewport { width: 1200.0, height: 800.0 });
    let view = my_app_layout();
    // Assert sidebar is present...
}
```

The ambient is thread-local and each Rust test runs on its own thread, so
tests can't leak viewport state into each other.

### Golden image tests

Golden tests never write the viewport signal, so they render against
`Viewport::FALLBACK` (800×600 → `Regular`) — deterministic, and matching the
size most goldens actually render at. Responsive goldens set the signal
explicitly, as above.

### MCP visual testing

Phase 0 adds a `resize` tool to lumina-devtools so responsive behavior can be
exercised against the real runner: `launch` → `resize` → `list_elements` /
`screenshot` at each breakpoint.

---

## Implementation Plan

### Phase 0: Devtools `resize` tool (verification prerequisite)

**Done** (merged 2026-07-18, e313cd5 in lumina-devtools; companion
`Resize` command + `Renderer::request_inner_size` in lumina, cfed8b3).

- ~~Add a `resize` MCP tool to lumina-devtools~~ — resizes through the
  inspector protocol (not OS-level input), so `WindowEvent::Resized`
  exercises the app's real resize path; reports the actual settled
  logical size, treating window-manager clamping as a normal outcome
- Needed before Phase 1 removes the rebuild-on-resize workaround: the
  removal's safety claim ("layout alone adapts flex-based UIs") gets
  verified against the in-tree examples, not just reasoned about

### Phase 1: Viewport Signal (foundation) — **Done**
- ~~Add `Viewport` (with `FALLBACK`) to `src/layout/mod.rs`~~
- ~~Add the lazily-initialized ambient signal and public `viewport()` to `src/lib.rs`~~
- ~~App runner: initial sync from the real `window.inner_size()` / scale factor
  after creation (covers `.maximized(true)`); on resize, write the signal at
  `pending_resize` consumption in `RedrawRequested`~~
- ~~Remove the `create_build_effect()` recreation from the `pending_resize` branch~~
- ~~Resize-test in-tree examples~~ — verified live via
  `scripts/interact_and_capture.sh --resize`: `responsive_demo` (reads the
  signal) restructures across the 800 px threshold in both directions, and
  `form_demo` (never reads it) resizes with correct per-frame layout and a
  freshly rendered surface despite no longer rebuilding
- ~~Export `Viewport`, `viewport` from the crate~~ (crate root + prelude)
- `examples/responsive_demo.rs` was pulled forward from Phase 3 in minimal
  form — it is the live test bed for the signal wiring; Phase 3 grows it
  with `adaptive()` and size classes

### Phase 2: Size Classes — **Done**
- ~~Add `SizeClass`, `Breakpoints`~~ — landed in a new `src/responsive.rs`
  rather than `src/layout/mod.rs` (which is past the module-size limit),
  together with the ambient breakpoints and the `Computed<SizeClass>` memo
  from "Rebuild granularity"
- ~~Add `width_class()`, `set_breakpoints()`~~ (in `src/responsive.rs`,
  re-exported from the crate root)
- ~~Add `AppBuilder::breakpoints()` method~~
- ~~Export from crate~~ (crate root + prelude)
- Unit tests cover the rebuild-granularity contract: class-only readers see
  zero re-runs for non-crossing resizes, and a build reading both
  `viewport()` and `width_class()` (the diamond) runs exactly once per
  resize with the pair consistent

### Phase 3: Adaptive Helpers — **Done**
- ~~Add `adaptive()` builder~~ — landed in `src/responsive.rs` next to
  `width_class()` (not `src/layout/mod.rs`, which is over the module-size
  limit — same placement call as Phase 2). Implements the smaller-preferring
  fallback exactly as specified: active class, then nearest smaller, then
  nearest larger; only the winning arm's closure is evaluated; an all-empty
  builder returns an empty `View` rather than panicking. `impl From<Adaptive>
  for View` matches the layout-builder idiom.
- ~~Add `responsive_grid()` to `src/layout/mod.rs`~~ **Done**, and
  independently of this plan: it's sugar over lumina's CSS Grid
  (`grid_columns` + auto-fill `minmax`), needs neither the viewport signal
  nor `available_width`, and is already exported and tested (layout unit
  tests + `layout_responsive_grid` golden)
- ~~Export from crate~~ (`adaptive`, `Adaptive` from crate root + prelude)
- ~~Build a responsive example~~ — `examples/responsive_demo.rs` grew from
  the Phase 1 two-way boolean into a three-class progressive-disclosure
  layout (content → +navigation → +details) via `adaptive()`. Verified live
  across all three breakpoints with `scripts/interact_and_capture.sh
  --resize`: Compact renders one full-width content panel, Regular adds the
  220 px navigation rail, Expanded adds the 240 px details aside — fixed
  widths landing exactly, content flexing to fill.

The rebuild-granularity contract carries through: because `adaptive()` reads
`width_class()`, a build using it re-runs only when a breakpoint is crossed,
unit-tested alongside the builder.
