# Responsive Design

Design proposal for adaptive layouts in Lumina UI.

## Problem

Today, widgets build against a fixed layout. The app runner handles `WindowEvent::Resized` by recreating the build effect, but widgets have no way to *know* the viewport size or adapt their structure. The comment in `app.rs:932` captures it:

> "Window size isn't a signal, so the Effect won't catch it."

This means:
- An app can't show a sidebar on wide screens and collapse it on narrow ones
- A grid can't switch from 3 columns to 1 column on mobile
- Widgets can't conditionally show/hide elements based on available space

Flexbox handles *stretching*, but not *restructuring*.

## Design Goals

1. **Reactive** — viewport changes propagate through the signal system like any other state
2. **Idiomatic** — follows existing patterns (ambient thread-local, Signal, builder API)
3. **Layered** — raw signal for power users, size classes for common cases, layout helpers for convenience
4. **Zero cost when unused** — apps that don't query the viewport pay nothing

## Architecture

Three layers, each built on the one below:

```
┌─────────────────────────────────────────────┐
│  Layer 3: Adaptive Layout Helpers           │
│  adaptive(), responsive_grid()              │
├─────────────────────────────────────────────┤
│  Layer 2: Size Classes                      │
│  SizeClass enum, width_class(), Breakpoints │
├─────────────────────────────────────────────┤
│  Layer 1: Viewport Signal                   │
│  Signal<Viewport>, ambient context          │
└─────────────────────────────────────────────┘
```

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

Following the `ThemeContext` / `set_timer()` pattern — a thread-local signal that the app runner owns and widgets can read:

```rust
thread_local! {
    static AMBIENT_VIEWPORT: RefCell<Option<Signal<Viewport>>> = const { RefCell::new(None) };
}

/// Returns the ambient viewport signal.
///
/// Widgets call this during `build()` to reactively adapt to window size.
/// Returns `None` if no viewport has been set (e.g., in tests or golden image rendering).
pub fn viewport() -> Option<Signal<Viewport>> {
    AMBIENT_VIEWPORT.with(|cell| cell.borrow().clone())
}

/// Sets the ambient viewport signal. Called by the app runner.
pub(crate) fn set_viewport_signal(signal: Signal<Viewport>) {
    AMBIENT_VIEWPORT.with(|cell| {
        *cell.borrow_mut() = Some(signal);
    });
}
```

### App runner integration

In `AppBuilder::run()`, the runner creates the viewport signal and updates it on resize:

```rust
// In RunnerState initialization:
let viewport_signal = Signal::new(Viewport {
    width: self.width as f32,
    height: self.height as f32,
});
set_viewport_signal(viewport_signal.clone());

// In WindowEvent::Resized handler:
WindowEvent::Resized(size) => {
    let scale = renderer.scale_factor();
    viewport_signal.set(Viewport {
        width: size.width as f32 / scale,
        height: size.height as f32 / scale,
    });
    // The Effect system now catches this automatically —
    // no need for the manual create_build_effect() workaround.
}
```

This fixes the `app.rs:932` gap: once viewport is a signal, the build effect's dependency tracking picks it up automatically when any widget calls `viewport().get()`.

### Usage

```rust
fn my_widget() -> View {
    let vp = viewport().unwrap().get(); // reactive — triggers rebuild on resize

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
    /// Medium viewport (tablet, half-screen). 600–1024px default.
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
/// Returns `None` if no viewport signal is set.
pub fn width_class() -> Option<SizeClass> {
    let vp = viewport()?.get();
    let bp = AMBIENT_BREAKPOINTS.with(|cell| cell.get());
    Some(bp.classify(vp.width))
}

/// Configures the breakpoint thresholds for size class computation.
///
/// Call once at app startup if the defaults (600/1024) don't fit your app.
pub fn set_breakpoints(breakpoints: Breakpoints) {
    AMBIENT_BREAKPOINTS.with(|cell| cell.set(breakpoints));
}
```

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
    match width_class().unwrap_or(SizeClass::Regular) {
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
/// Unspecified arms fall back: expanded → regular → compact.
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
        let class = width_class().unwrap_or(SizeClass::Regular);
        // Try exact match, then fall back up the chain
        match class {
            SizeClass::Compact => self.compact,
            SizeClass::Regular => self.regular.or(self.compact),
            SizeClass::Expanded => self.expanded.or(self.regular).or(self.compact),
        }
        .map(|f| f())
        .unwrap_or_else(View::new)
    }
}
```

The fallback chain means you only need to specify the variants that differ.

### `responsive_grid()` — auto-column grid

```rust
/// A grid that adapts its column count to the available width.
///
/// # Example
///
/// ```ignore
/// responsive_grid(cards)
///     .min_column_width(280.0)
///     .gap(16.0)
///     .build()
/// ```
pub struct ResponsiveGrid { ... }

pub fn responsive_grid(items: impl IntoIterator<Item = View>) -> ResponsiveGrid { ... }

impl ResponsiveGrid {
    pub fn min_column_width(mut self, width: f32) -> Self { ... }
    pub fn gap(mut self, gap: f32) -> Self { ... }
    pub fn padding(mut self, padding: f32) -> Self { ... }

    pub fn build(self) -> View {
        let available = viewport()
            .map(|vp| vp.get().width)
            .unwrap_or(800.0)
            - self.padding * 2.0;

        let cols = ((available + self.gap) / (self.min_column_width + self.gap))
            .floor()
            .max(1.0) as usize;

        // Chunk items into rows of `cols` width
        let rows: Vec<View> = self.items
            .chunks(cols)
            .map(|chunk| hstack(chunk.to_vec()).gap(self.gap).into())
            .collect();

        vstack(rows).gap(self.gap).padding(self.padding).into()
    }
}
```

> **Note:** A proper CSS Grid-style layout (intrinsic column sizing, span, named areas) would be a Lumina engine primitive. `responsive_grid` is a flexbox approximation that handles the common case of equal-width cards/tiles.

---

## What About Container Queries?

Container queries (adapting a widget based on its *own* available space rather than the viewport) are more powerful but require fundamentally different infrastructure:

1. **Layout chicken-and-egg** — a widget's available space is only known *after* layout, but the widget tree is built *before* layout. This requires either a two-pass build or deferred view construction.
2. **Lumina's layout engine** is single-pass flexbox. Adding measure → decide → re-layout is a Lumina engine change, not something lumina-ui can bolt on.

**Not in scope.** Viewport-level adaptation covers the vast majority of responsive use cases (navigation patterns, column counts, show/hide panels). Container queries can be designed later as a Lumina layout primitive if real demand emerges.

---

## Decisions

**Breakpoint defaults: 600/1024.** These are Material Design 3's compact/expanded thresholds. They work well for desktop-first apps where "compact" means "narrow window or split-screen" rather than "phone." Configurable via `set_breakpoints()`, so the defaults just need to be reasonable.

**No hysteresis.** CSS media queries don't have it. SwiftUI size classes don't have it. The build effect already coalesces to once per frame, so there's no multi-rebuild storm during a resize drag. The worst case — flickering when the edge sits exactly at 600px — is a niche scenario where the "correct" answer is ambiguous anyway. If it becomes a real problem, hysteresis can be added inside `Breakpoints::classify()` by tracking the last-emitted class, with zero API changes.

**No `height_class()`.** Vertical adaptation is extremely rare. The raw `viewport().get().height` is right there if someone needs it. If demand appears, it's a 5-line addition.

**No debouncing.** `Signal::set()` skips notification when the value is equal (`PartialEq`). The build effect runs at most once per frame. Smooth resize is desirable — apps should visually adapt as you drag, not jump after you release. Debouncing would make resize feel laggy.

---

## Testing

### Golden image tests

Golden tests run at fixed sizes and never set the viewport signal, so they're unaffected. Responsive behavior can be tested by setting the signal before building:

```rust
#[test]
fn sidebar_collapses_on_narrow() {
    let vp = Signal::new(Viewport { width: 500.0, height: 800.0 });
    set_viewport_signal(vp.clone());

    let view = my_app_layout();
    // Assert sidebar is absent...

    vp.set(Viewport { width: 1200.0, height: 800.0 });
    let view = my_app_layout();
    // Assert sidebar is present...
}
```

### MCP visual testing

Use the MCP server to test responsive behavior. A `resize` MCP tool would be a minor addition to lumina-devtools.

---

## Implementation Plan

### Phase 1: Viewport Signal (foundation)
- Add `Viewport` struct to `src/layout/mod.rs`
- Add ambient viewport signal (`set_viewport_signal`, `viewport()`) to `src/lib.rs`
- Update `AppBuilder::run()` to create and update the signal on resize
- Remove the `create_build_effect()` workaround in the `Resized` handler
- Export `Viewport`, `viewport` from the crate

### Phase 2: Size Classes
- Add `SizeClass`, `Breakpoints` to `src/layout/mod.rs`
- Add `width_class()`, `set_breakpoints()` to `src/lib.rs`
- Add `AppBuilder::breakpoints()` method
- Export from crate

### Phase 3: Adaptive Helpers
- Add `adaptive()` builder to `src/layout/mod.rs`
- Add `responsive_grid()` to `src/layout/mod.rs`
- Export from crate
- Build a responsive example (`examples/responsive_demo.rs`)
