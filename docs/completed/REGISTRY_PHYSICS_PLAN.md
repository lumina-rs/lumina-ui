# Registry Physics Plan

The follow-up named in `docs/completed/VIRTUAL_LIST_PLAN.md`: the app runner
ticks scroll physics and scrollbar fades for every registered scroll container,
so no app wires `on_tick(|dt| controller.tick(dt))` and no widget state exposes a
`tick`. Written before implementation; small enough that the sections below are
the whole design.

## Problem

Every scroll container is already runner-driven for offsets, thumbs, and bounds
(`src/scroll_registry.rs`), but its physics still needs a caller: each example
registers `on_tick(controller.tick)`, `VirtualListState` and `ListState` carry a
`tick` to forward, the runner's root scroll has a private tick closure, and
lumina-builder runs its own loop over five raw signals with ten `Rc<Cell<f32>>`
bounds cells that the registry made redundant. The devtools panels' controllers
are never ticked at all, so their scroll views have no momentum and their bars
never fade. Each of these is a line someone has to remember, and any app that
wires it *and* is driven by the registry double-integrates.

## Design

1. **`ScrollContainer` carries a `ScrollController`.** The controller already
   owns the Scroller signal, both scrollbar signals, the axis, and the fade knobs
   (`auto_hide`, `hide_delay`, `fade_duration`); it is the complete physics unit.
   `ScrollContainer::new(viewport_key, &controller)` replaces the signal-taking
   constructor. A container built from a bare signal (`scroll_view(..).scroll(&s)`,
   the root scroll) wraps it with `ScrollController::from_signals(scroll,
   scrollbar, scrollbar_h, axis)`, which reuses the caller's scrollbar signals when
   bound and makes fresh ones otherwise.
2. **`drive_physics(dt)`** in the registry calls `controller.tick(dt)` on every
   entry. The runner calls it inside the fixed-rate tick loop, before the app's
   own `on_tick` callbacks. Entries whose container is gone tick an idle Scroller
   at no observable cost.
3. **`ScrollController::tick` takes `&self`.** Its rebuild-detection state
   (`prev_*`, `needs_rebuild`, `request_rebuild`, `detect_changes`) and the
   unused `friction` field are deleted — nothing reads them since manual render
   loops went away. Everything the tick touches lives in signals, so clones
   need no mutable state.
4. **Nothing else ticks.** `VirtualListState::tick` and `ListState::tick` are
   removed; the root scroll's private tick closure is removed; every example's
   `on_tick(controller.tick)` goes (tree_demo keeps its `on_tick` for the content
   height it computes there); lumina-builder's physics loop, after-layout
   bounds block, and the ten workspace cells go. Headless tests tick a controller
   directly, as they do today.

`ScrollController::tick` stays public for a headless or custom loop. Under the
runner, calling it yourself double-integrates; its doc says so, and no in-tree
caller does.

## Files

lumina-ui: `scroll_registry.rs`, `scroll_controller.rs`, `scroll_view.rs`,
`app.rs`, `virtual_list.rs`, `list.rs`, `table.rs`, `tree_view.rs`, the scroll
and list examples, `widgets_demo`, `glass_workshop`, `tree_demo`, and the two
module docs that show the wiring. lumina-builder: `main.rs`, `workspace.rs`.

## Tests

- Registry: `drive_physics` advances an animated `scroll_to` target on a
  registered container and fades its bar; an unregistered controller is
  untouched.
- The existing `ScrollController` fade tests keep passing with `&self`.
- Virtual list and list tests tick through `state.controller().tick(dt)`.
- The full golden and smoke suites; builder's own suite.
- MCP: momentum after a wheel flick in `scroll_demo` and `virtual_list_demo`
  with no `on_tick` wired; the inspector panel's scroll view now fades its bar.

## Outcome

Shipped on the `registry-physics` branch (2026-09-07). One addition beyond the
design: a wake-for-work loop needs to know a Scroller still has motion pending.
After an idle period the runner resets its tick accumulator, so the frame that
carries a lone input event consumes zero ticks, and nothing then asked for the
next frame — a bounce back from an edge, an animated `scroll_to`, or a scrollbar
fade stalled until the next input arrived. Real input masked it (pointer moves
keep frames coming); injected input exposed it, and it predates this change.
lumina gains `Scroller::is_at_rest`, the controller `is_animating` (rest, or a
visible bar due to fade), and the registry `any_animating`, which the runner
ORs into its animations-active flag after the tick loop.
