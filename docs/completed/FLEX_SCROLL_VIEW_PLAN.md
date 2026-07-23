# Flex Scroll View

**Status: shipped** as `scroll_view(...).fill()` (implies `external_bounds`;
see `src/widgets/scroll_view.rs`). The checklists below predate the
implementation and were never ticked off.

`scroll_view` today requires a fixed pixel `viewport_height` (default 300px) and an explicit `ScrollState` signal. This makes it unusable in flex layouts where the scroll container should fill available space — the most common case (sidebars, inspector panels, chat windows, settings screens).

The engine already has everything needed: `Overflow::Scroll` creates a scroll container whose children don't force the parent to grow, `content_size_by_key()` reads the content extent after layout, and `set_scroll_offset_by_key()` drives scrolling. The widget just doesn't use them.

## Goal

`scroll_view(content).build()` should work in a flex layout with no configuration. It should fill available space, scroll when content overflows, and handle scroll events automatically.

## Design

### Flex mode (new default)

When `viewport_height` is not explicitly set, the scroll view operates in **flex mode**:

1. **Layout**: The outer container uses `flex_grow(1.0)`, `min_height(0.0)`, and `Overflow::Scroll` instead of a fixed `height(viewport_height)` with `Overflow::Hidden`. This lets taffy size it based on the parent's constraints.

2. **Scroll handling**: The `on_scroll` handler reads `view_height` from the event to know the resolved viewport size, then clamps the offset against the content extent. This removes the need to know viewport height at build time.

   - Problem: `ScrollEvent` doesn't carry `view_height` — only `PointerEvent` does.
   - Fix: Add `view_width` and `view_height` to `ScrollEvent` in lumina (same pattern as `PointerEvent`). The compositor already resolves these for the target view.

3. **Content measurement**: After layout, the engine knows the content extent via `content_size_by_key()`. The scroll handler uses this to compute the max scroll offset. No need for an explicit `content_height` parameter.

4. **Auto scroll state**: When no `ScrollState` signal is provided, the widget creates one internally. The signal lives inside the `on_scroll` closure via a captured `Signal::new(ScrollState::new())` created at build time. This means scrolling works out of the box — binding a signal is only needed when external code wants to read or control the scroll position.

### Fixed mode (backwards compatible)

When `viewport_height` is explicitly set, behavior is unchanged. The outer container uses `height(viewport_height)` and `Overflow::Hidden` as today. This preserves the existing API for callers who want a fixed-size scroll region.

## Changes

### lumina (engine)

- [ ] Add `view_width: f32` and `view_height: f32` fields to `ScrollEvent` (mirrors `PointerEvent`)
- [ ] Populate them in the compositor's scroll event dispatch path

### lumina-ui (this crate)

- [ ] `ScrollViewBuilder`: add a `flex_mode: bool` field, default `true`, set to `false` when `viewport_height()` is called
- [ ] `build()` in flex mode:
  - Outer container style: `flex_grow(1.0).min_height(0.0).overflow(Overflow::Scroll)` (no fixed height)
  - If no `scroll` signal was provided, create one: `let scroll = Signal::new(ScrollState::new())`
  - `on_scroll` handler uses `event.view_height` as the viewport height for offset clamping
  - Scrollbar rendering uses `event.view_height` for track sizing (or omit scrollbar in flex mode initially — add in a follow-up)
- [ ] `build()` in fixed mode: unchanged (current behavior)

## Scope

Scrollbar rendering in flex mode can be deferred — the scroll behavior itself is the priority. Momentum physics and overscroll glows work the same way since they only depend on offset and delta, not viewport size.

## Consumers unblocked

- `lumina-builder` inspector panel (immediate)
- `lumina-builder` palette panel (same pattern)
- Any panel or sidebar that wraps content in a scroll view within a flex layout
