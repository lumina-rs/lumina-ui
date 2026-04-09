# Periodic Callbacks Plan

> **Status:** Not started. Discovered while building `examples/component_clock` for Phase 5a of the granular rebuild adoption work (see `../../lumina/docs/implementation_plans/AUTOMATIC_SCENE_CACHING_AND_GRANULAR_REBUILD_PLAN.md`).
>
> **Goal:** Give applications a way to schedule recurring work at a fixed interval that keeps working while the event loop is otherwise idle.

---

## Problem

lumina-ui aggressively idles the event loop to avoid per-frame CPU/GPU/battery cost when nothing is happening on screen. `AppRunner::about_to_wait` drops to `ControlFlow::Wait` as soon as all of these are false:

- User input was received since the last frame (`ActivityState::mark_input`)
- An animation is still ticking (`animations_active`)
- A view declared continuous animations (`has_continuous_animations`)
- A `Signal` was dirtied since the last check (`mark_signals_dirty`, called from `Signal::set`/`Signal::update`)
- A one-shot frame was requested (`ActivityState::request_frame`)

This is correct for the common case: a static screen with no animations should cost zero CPU when the user isn't interacting. It also interacts well with the component primitive — a component signal change calls `mark_signals_dirty` via `Signal::update`, which wakes the loop through the existing activity path, and the new frame drains `ComponentRegistry::take_dirty` and patches the subtree.

**The gap:** any application that wants to fire a callback at a fixed wall-clock interval — to advance a clock, poll a data source, animate something procedurally, blink a cursor not tied to a focused text field, update a "N seconds ago" label, etc. — has no primitive that works. The existing options:

- **`on_tick(FnMut(f32))`** fires once per fixed-timestep tick (~4 ms at 240 Hz) inside the `RedrawRequested` handler. The frame loop has to already be running for `on_tick` to fire. If the callback itself doesn't cause a signal dirty / animation tick / frame request, the loop idles on the very next `about_to_wait` and the callback never fires again until the next user input.
- **`TimerHandle::schedule(key, delay, FnOnce)`** is one-shot by construction and ticked from `tick_animations`, which is inside the `RedrawRequested` handler. Same idle-gating problem, plus it can't be reused for a recurring callback.
- **Continuous animation markers on a view** (`ContinuousAnimation::Rotate` etc.) will keep the loop alive via `has_continuous_animations`, but they exist to animate *that view* — abusing them as a wake-up mechanism is a workaround, not a primitive.
- **A background thread plus `MainThreadSender`** works but is heavy for the common case and adds threading concerns to applications that shouldn't need them.

The `examples/component_clock` example hit this directly. An early version accumulated `dt` in a local `f32` inside `on_tick` and called `time.update()` only once per 100 ms. The loop went idle within two frames of startup (no signal was ever dirtied in the accumulation window) and the clock only advanced when the user moved the mouse enough to wake the loop via `mark_input`. The shipped workaround calls `time.update(|t| *t += dt)` every tick, so `Signal::update`'s call to `mark_signals_dirty` keeps the loop alive as a side effect — but that only works because the example *already has* a signal to dirty. An application that wants a periodic callback without a reactive side effect has nowhere to go.

## Precedent in the codebase

The tooltip delay mechanism solves a narrower version of this problem correctly and should be the model for the fix. From `src/app.rs` in `about_to_wait`:

```rust
// Tooltip delay: when a tooltip is waiting for its delay to elapse,
// schedule a wake-up so it appears even with a stationary cursor.
if let Some(tree) = &self.view_tree {
    if let Some(resolver) = tree.overlay_resolver() {
        if let Some(wake_at) = resolver.next_wake() {
            let now = std::time::Instant::now();
            if wake_at <= now {
                self.activity.request_frame();
                window.request_redraw();
            } else {
                event_loop.set_control_flow(ControlFlow::WaitUntil(wake_at));
            }
            return;
        }
    }
}
```

The overlay resolver tracks the next wall-clock deadline at which something needs to happen. `about_to_wait` reads that deadline and either triggers a frame immediately (if the deadline has passed) or asks winit to wake the loop at exactly that time via `ControlFlow::WaitUntil`. When the deadline fires, `RedrawRequested` runs and the resolver processes its pending delays. This is exactly the right shape for periodic callbacks — we just need to generalize it.

## Proposed API

A new builder method on `AppBuilder`:

```rust
impl AppBuilder {
    /// Registers a callback to fire every `interval`.
    ///
    /// Unlike [`on_tick`](Self::on_tick), `on_interval` keeps the event
    /// loop alive across idle periods by scheduling a wake-up via
    /// `ControlFlow::WaitUntil`. The callback fires even if no user
    /// input has arrived and no signals have changed since the last
    /// frame.
    ///
    /// Use this for clocks, polling, procedural animation, "time ago"
    /// labels, and other recurring work whose cadence is independent
    /// of user interaction. For per-frame work tied to the render
    /// loop (e.g. physics simulation) use [`on_tick`] instead.
    ///
    /// The first fire happens `interval` after startup. If a fire is
    /// delayed (frame was busy, system was suspended), the next fire
    /// is rescheduled from the current time rather than catching up —
    /// missed intervals are dropped, not replayed. This matches
    /// browser `setInterval` semantics and is appropriate for
    /// recurring periodic tasks that care about the *current* state,
    /// not every intermediate state.
    pub fn on_interval<F>(mut self, interval: Duration, f: F) -> Self
    where
        F: FnMut() + 'static,
    {
        // ...
    }
}
```

Example usage (the clock example from Phase 5a, reframed around this API):

```rust
let time = Signal::new(0.0f32);

lumina_ui::app("component_clock")
    .on_interval(Duration::from_millis(100), {
        let time = time.clone();
        move || time.update(|t| *t += 0.1)
    })
    .build(move |_cx| {
        component("clock", {
            let time = time.clone();
            move || label(&format!("{:.1} s", time.get())).build()
        })
    })
    .run();
```

The example *reads* naturally: "every 100 ms, advance the clock signal." No coupling to `on_tick`'s fixed-timestep behavior, no accumulation boilerplate, no reliance on the signal's own dirty-marking side effect to keep the loop alive.

## Implementation sketch

### Data model

```rust
struct IntervalCallback {
    interval: Duration,
    next_wake: Instant,
    f: Box<dyn FnMut()>,
}

// On AppBuilder:
intervals: Vec<IntervalCallback>,

// On RunnerState:
intervals: Vec<IntervalCallback>,
```

Transferred from builder to runner in `AppBuilder::run` alongside the existing `tick_fns` / `after_tick_fns` transfer. Initial `next_wake` is set to `Instant::now() + interval` at runner startup (not at `on_interval` call time, so the first fire is relative to the app actually starting).

### Firing the callbacks

Fire inside `RedrawRequested`, near the existing `while self.engine.consume_tick()` block that runs `tick_fns`:

```rust
let now = Instant::now();
for interval in &mut self.intervals {
    if interval.next_wake <= now {
        (interval.f)();
        // Reschedule from now rather than from the original deadline.
        // This drops missed intervals instead of catching up, matching
        // setInterval semantics and avoiding bursts after system suspend.
        interval.next_wake = now + interval.interval;
    }
}
```

This placement means callbacks run before layout/render in the same frame that they were scheduled to fire. Signal writes from inside the callbacks will be picked up by the component/build Effects as normal — no special machinery needed.

### Scheduling the wake-up

In `about_to_wait`, after the existing blink and tooltip sections and before the final `ControlFlow::Wait`:

```rust
// Periodic callbacks: sleep only until the next interval is due.
if !self.intervals.is_empty() {
    let now = Instant::now();
    let next_wake = self.intervals
        .iter()
        .map(|i| i.next_wake)
        .min()
        .expect("non-empty vec");

    if next_wake <= now {
        // At least one interval is already due. Wake immediately.
        self.activity.request_frame();
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    } else {
        event_loop.set_control_flow(ControlFlow::WaitUntil(next_wake));
    }
    return;
}
```

This mirrors the tooltip delay pattern exactly. When the deadline fires (or expires mid-frame), the next `RedrawRequested` processes the due intervals.

### Interaction with existing wake-up paths

`on_interval` must not regress `ControlFlow::Wait` for apps that don't use it. The check on `self.intervals.is_empty()` gates the entire section: if no intervals are registered, the behavior is identical to today.

For apps that register both intervals and other wake-up sources (animation, input, tooltips, cursor blink), `about_to_wait` already handles those sources earlier in the function and returns before reaching the intervals section when they apply. The interval section only runs when all other wake-up reasons are absent. The earliest `WaitUntil` among the blink / tooltip / interval deadlines is not unified — the earlier branches always win. This is a minor suboptimality (a 50 ms-from-now interval might be preempted by a 200 ms-from-now cursor blink because the blink section runs first) but not a correctness issue. If it matters in practice we can unify them later.

### Edge cases

- **`Duration::ZERO`**: reject at the builder level with a `debug_assert!` and a warning log, then clamp to a minimum (e.g. 1 ms) to avoid a hot spin. Alternative: return `Self` unchanged and log. Prefer the clamp so the user's intent survives.
- **Very long intervals (hours)**: `WaitUntil` handles this correctly; no special action needed. On system suspend/wake, `Instant::now()` may jump forward and trigger one immediate fire, which is correct behavior (the "setInterval catch-up is dropped" rule already handles it).
- **Panics inside the callback**: propagate normally, same as `on_tick` and event handlers. Not the runtime's job to catch.
- **Callback that takes longer than the interval**: the next `next_wake = now + interval` line reschedules from the callback's return time, not from when it should have fired. This naturally degrades to "fire as fast as the callback completes" rather than falling further behind. Matches setInterval semantics.
- **Callback that schedules new intervals**: not supported in the initial version. `on_interval` only accepts closures at app-build time. A follow-up could expose a `context.on_interval(...)` handle for runtime registration if there's demand.
- **Cancellation**: no cancel API in the initial version. Callbacks live for the app's lifetime. If a use case requires cancellation (e.g. stop polling after a login succeeds), the idiomatic fix is to check a flag inside the callback and no-op when the flag is set. A proper cancel API can come later, and probably requires a handle returned from `on_interval` — keeping it out of the initial API avoids a bad lock-in.

## Alternatives considered

### Extend `TimerHandle` to support recurring callbacks

`TimerHandle` already exists in lumina and is used by menus for hover delays. Adding a `schedule_recurring(key, interval, FnMut)` method and having `TimerManager::tick` reset the entry's `remaining` to `interval` on fire (instead of removing it) would give us a recurring timer.

**Rejected as the primary mechanism** because it doesn't solve the idle gating — `TimerManager::tick` is called from `Engine::tick_animations` inside the `RedrawRequested` handler, which only runs while the loop is active. Extending `TimerHandle` without *also* adding a "next wake deadline" surface that `about_to_wait` can poll just gives us a fancier `on_tick` with the same idle problem.

If we wanted to go this route properly, the work would be:

1. Add `schedule_recurring(key, interval, FnMut)` to `TimerHandle`
2. Track `next_wake: Instant` per timer entry (in addition to `remaining: f32`)
3. Expose `TimerManager::next_wake()` returning the earliest deadline
4. Plumb that up through `InteractionContext` to the `AppRunner`, which polls it in `about_to_wait` and schedules `WaitUntil` the same way it handles the tooltip resolver

This is more code, touches more files, and spans two repos (lumina + lumina-ui). The user-facing API is also slightly worse because `TimerHandle` is an event-handler-oriented mechanism (`FnOnce`, keyed for replace-semantics) whereas periodic callbacks are a build-time app-level concern.

The initial proposal keeps periodic callbacks as a self-contained lumina-ui concern. If we later find that menu hover delays and periodic callbacks should share machinery — e.g. because an application needs to cancel a periodic callback from an event handler — we can unify them then, with real use cases to guide the shape.

### Expose `mark_signals_dirty` as a public API

Let applications call `mark_signals_dirty()` directly from `on_tick` to force the loop to stay alive. Trivial to add.

**Rejected** because it leaks an internal implementation detail into user code and still doesn't solve the "I want to fire a callback every 100 ms" use case — it just prevents the loop from idling, which would cost full frame time continuously. It's a workaround, not a fix.

### Spawn a background thread that sends via `MainThreadSender`

Already supported; any application can do this today. **Rejected as a default recommendation** because it adds threading to applications that don't need it, and the thread still has to know how to talk to signals from another thread (there isn't a safe way to do that without a main-thread trampoline — which `MainThreadSender` provides, but the ergonomics are bad for a clock).

### Use `ContinuousAnimation` markers on a view to keep the loop alive

Attach `ContinuousAnimation::Rotate(0.0)` or similar to an invisible view so `has_continuous_animations` returns true and the loop stays alive, then drive the signal from `on_tick`.

**Rejected** as a user recommendation because it's a workaround that requires understanding the internal gating logic and abuses a primitive meant for visual animation. It would also keep the loop running at full frame rate rather than waking at the interval cadence.

## Test plan

Unit tests against a `RunnerState`-shaped harness (hand-built, not requiring a real `winit` event loop):

- Interval fires after exactly `interval` elapses
- Interval reschedules from *now*, not from the original deadline, after a delayed fire (simulate by advancing `Instant` by `2*interval`, assert callback fires once, assert next deadline is `now + interval`)
- Multiple intervals with different periods fire independently
- Multiple intervals with the same period fire on the same frame
- `about_to_wait` returns `WaitUntil(earliest_next_wake)` when only intervals are pending
- `about_to_wait` returns `WaitUntil(min(blink, tooltip, interval))` when multiple sources are pending *(deferred — current plan preserves the earlier-branch-wins behavior)*
- `Duration::ZERO` is clamped and logs a warning
- Empty intervals vec leaves `about_to_wait` behavior byte-identical to today

Integration test in `tests/` or as a new example:

- A modified `component_clock` that uses `on_interval` instead of `on_tick` + signal-dirty side effect
- Launch the app in a headless test harness, let it run for 500 ms of wall-clock time, assert the clock advanced by roughly 5 ticks without any simulated input events

## Relation to the granular rebuild plan

This plan exists because Phase 5a of the granular rebuild adoption (`examples/component_clock`) surfaced the gap. The clock example currently works around the gap by advancing its signal every `on_tick` invocation, which keeps the loop alive through `Signal::update`'s `mark_signals_dirty` side effect. That workaround ships — it's an acceptable demo — but any future example, dogfood site (§5b in the granular rebuild plan), or builder-exported app that wants "fire every N milliseconds" without a per-frame signal update cannot use the same trick.

**5b in particular** may hit this. The profiler timeline updates every frame while active, which is fine for `on_tick`. But the inspector's property panel may want to refresh "N ms since last selection change" style labels without a per-frame tick — that's the periodic callback use case.

**Phase 5e (builder benchmark)** will certainly hit it. A builder-exported app with a "time of day" indicator or a "connected / reconnecting" status badge is exactly the shape this primitive enables.

**Not blocking any of the above.** The clock example's workaround proves the component primitive works; dogfood sites can use `on_tick` + signal-dirty-side-effect or just manual `request_redraw` if needed; the builder exporter itself never generates `on_interval` calls. This plan closes a gap rather than unblocking a release.

## Success criteria

- [ ] `AppBuilder::on_interval(Duration, FnMut())` ships and is documented
- [ ] `about_to_wait` schedules `ControlFlow::WaitUntil` for pending intervals, matching the tooltip delay pattern
- [ ] `examples/component_clock` is rewritten to use `on_interval` and no longer depends on `Signal::update`'s `mark_signals_dirty` side effect to keep the loop alive
- [ ] Unit tests cover firing, rescheduling, multiple intervals, and empty-vec no-op
- [ ] No regression on apps that don't use `on_interval` — verified by running the existing example suite and confirming `ControlFlow::Wait` is still reached when all other wake-up sources are absent
- [ ] The plan's implementation fits in lumina-ui entirely — no changes required to lumina
