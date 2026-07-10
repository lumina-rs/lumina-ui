# Scroll-to-Step for Number Input

Adds wheel/trackpad scrolling as a first-class way to increment and decrement a
`number_input`. Hovering the field and scrolling up raises the value by `step`;
scrolling down lowers it. Modifier keys multiply or divide the step. The feature
is opt-in, but cheap and self-contained.

**Status: implemented on branch `scroll-to-step`.** The doc has been updated
post-implementation to match what shipped; sections that revise the original
plan are marked with **"Correction"** banners so the reasoning is preserved.

This document is the architecture record: assumptions verified against
current code, design decisions with their alternatives, the exact insertion
point, and the test surface. The design rests on several non-obvious facts
about Lumina's event model — getting any of them wrong produces a feature
that *appears* to work but mis-behaves in real layouts (eats parent scrolls,
jitters on trackpads, fires twice during momentum, etc.).

---

## 1. Why this feature exists

Number inputs are weak on trackpads. The user has two paths to change a value:

1. **Direct entry** — click, type, Enter. Best for arbitrary values.
2. **Stepper buttons** — click +/− once per step. Acceptable for small deltas,
   miserable for anything else.

Both require a precise click target. On a trackpad, that means a tap-and-lift
gesture for *every* unit of change. The result is that fine-tuning a number is
unpleasant enough that users avoid it.

Scroll-to-step closes that gap. The cursor is already over the field while the
user is looking at it — letting them rotate the wheel or two-finger scroll
turns the entire widget into a continuous controller without changing focus,
losing typed state, or requiring a click target.

Prior art:

- **Blender** — every number field; the canonical example.
- **Figma / Sketch** — properties panel (X, Y, W, H, opacity, corner radius).
- **After Effects, Resolve, Premiere** — scrubbable number fields.
- **GTK `SpinButton`**, **Qt `QSpinBox`** — default on when focused or hovered.
- **HTML `<input type="number">`** — focused-only (Chrome, Firefox).
- **Dear ImGui** — `DragFloat`/`InputFloat` respond to wheel.

The pattern is established. What varies between toolkits is the activation
condition (hover vs. focus), the modifier conventions, and the trackpad
handling. Each of those is a deliberate decision below.

---

## 2. Verified assumptions

Everything in this section was confirmed by reading current source before
writing the plan. If any of these changes upstream, revisit the relevant
section.

### 2.1 Lumina's scroll event model

`lumina::ScrollEvent` (in `lumina/src/api/events.rs`, lines 286–312) carries:

```rust
pub struct ScrollEvent {
    pub x: f32,                // window-space cursor position
    pub y: f32,
    pub delta_x: f32,          // positive = scroll right
    pub delta_y: f32,          // positive = scroll content *down* (winit convention)
    pub precise: bool,         // true = trackpad pixels, false = mouse wheel lines
    pub phase: ScrollPhase,    // Started, Moved, Ended, Cancelled, Unknown
    pub modifiers: Modifiers,  // shift, ctrl, alt, meta
}
```

`ScrollPhase` (lines 375–390) is `Unknown` for mouse wheels and
`Started`/`Moved`/`Ended`/`Cancelled` for trackpads. We need both pieces of
information to handle the two devices distinctly without writing a
device-specific code path — see §4.4.

### 2.2 The handler API on `View`

`View::on_scroll(F)` (`lumina/src/api/view.rs:1582`) takes
`Fn(&ScrollEvent) -> EventResult`. Returning `EventResult::Consume` stops
propagation up the tree.

### 2.3 Scroll routing is hit-test-based, not focus-based

`ViewTree::dispatch_scroll` (`lumina/src/layout/view_tree_events.rs:91-102`)
uses `scrollable_view_at(x, y)` to find the first ancestor with an `on_scroll`
handler at the cursor position. **This is exactly what we need**: the moment a
number input registers an `on_scroll`, scrolling while hovered over it will go
to *it* first, not to a parent `ScrollView`. No hover-state plumbing is
required to gate activation — the cursor's position does it.

### 2.4 Consumption blocks the parent ScrollView

`ScrollView`'s own handler (`scroll_view.rs:455-486`) always returns `Consume`,
which means it never sees an event a child already consumed. So when our
number input consumes a scroll, a surrounding `ScrollView` is correctly
inert — even with sub-pixel trackpad deltas — without further coordination.

### 2.5 Modifiers are present on `ScrollEvent`

`event.modifiers` has `shift`, `ctrl`, `alt`, `meta`. Existing precedent in
`scroll_view.rs:1626-1636` uses `event_filter` to gate on `meta` for zoom.
We'll use the same field, but inside the handler rather than an event filter,
since the number input owns the entire interpretation.

### 2.6 `NumberInputState::step_value` already does the work

`number_input.rs:158-169` already exposes:

```rust
fn step_value(&self, delta: f32, min: f32, max: f32, precision: usize) -> f32
```

It applies the delta, clamps to `[min, max]`, rounds to precision, writes the
signal, and (if currently editing) re-syncs the text field. We don't need to
duplicate any of that — the scroll handler is a thin shim that turns a wheel
event into a single `step_value` call.

### 2.7 What does NOT exist

- **No reactive `Signal<bool>` for hover.** Hover is only available via
  `hover_style()` or by manually tracking it in `on_mouse_enter` /
  `on_mouse_leave`. We deliberately do **not** introduce hover tracking — see
  §3.2.
- **No View-level scroll filter that can selectively defer to a parent.** The
  closest is `event_filter`, which runs before the handler but cannot read
  "would my handler have consumed this?" So if we want partial bubbling
  (e.g. "let parent scroll when value is saturated"), we have to make the
  handler return `Propagate` for those cases. This is supported and easy.

---

## 3. Design decisions

Each decision below lists the alternatives considered and the reason for the
chosen path. Where a tradeoff is genuinely close, the rejected option is
recoverable later without breaking the API.

### 3.1 Opt-in vs. opt-out

**Decision: opt-in via `.scroll_to_step(true)`. Default: off.**

Alternatives:

- **Default on.** Matches Blender/Figma and the user's stated motivation
  ("touchpad-friendly"). But lumina-ui is used to build *general* desktop
  applications, not just creative tools. Settings pages, long forms, and
  scrolling panes containing number inputs are common — and in those, hover
  activation would eat the user's page scroll the moment their cursor passed
  over a field. That failure mode is silent and infuriating.
- **Default on, with smart guards** (e.g. only consume when value actually
  changes; don't consume at min/max). Plausible but the UX is jittery and
  hard to reason about. Users learn "scroll here changes the value" or they
  don't — fuzzy partial behaviors are worse than either extreme.
- **Opt-in.** Pushes the choice to the widget author who knows their context.
  Property panels and inspectors turn it on; long forms don't. Cheap to add,
  trivial to flip the default later if usage data warrants.

The opt-in form is also closer to the project's stated craft principle that
*"what you leave out is a decision, not an omission."*

### 3.2 Activation: hovered vs. focused

**Decision: hovered.** No focus requirement. Hit-test routing (§2.3) handles
the gating for free.

Alternatives:

- **Focused-only (HTML model).** Safer in dense forms, but defeats the
  purpose. The user wanted to scroll over a field without clicking first.
- **Hovered + small armed delay (e.g. 200ms).** Reduces accidental triggers
  but adds latency on every legitimate use. Not worth the complexity for a
  feature that is itself opt-in.
- **Hovered.** Direct, immediate, and matches the user's mental model.

### 3.3 Direction

**Decision: scroll up → increment, scroll down → decrement.**

Winit's `delta_y` is positive when the user scrolls content downward (the
direction a page would translate). For number inputs, the convention in every
prior-art toolkit is that wheeling *up* raises the value. So the handler
computes:

```
delta = -event.delta_y * sensitivity * step_multiplier
```

The negation is the only direction-related logic; there are no platform
branches.

### 3.4 Step granularity & modifiers

**Decision:**

| Modifier | Multiplier | Effective step |
|----------|------------|----------------|
| (none)   | 1×         | `step`         |
| Shift    | 10×        | `step * 10`    |
| Alt      | 0.1×       | `step * 0.1`   |
| Shift+Alt| 1×         | `step` (no compounding; degenerate combos collapse)|

Matches Figma and Blender. The Alt-divides convention only makes sense when
the input has nonzero precision — at precision 0 (integer field), Alt is a
no-op (the rounded step is still 1). The handler does not need a special
case for this; `round_to_precision` in `step_value` already clamps.

Cmd / Ctrl are reserved. Cmd-scroll is conventionally zoom in macOS apps and
the existing `scroll_view.rs` shows precedent for treating `meta` as a global
zoom gesture. The number input should **not consume** scroll when `meta` is
held — let it bubble for the zoom layer above. Ctrl is reserved similarly for
horizontal-scroll conventions on some platforms.

### 3.5 Trackpad vs. mouse wheel

**Decision: split paths. Wheel events use `signum`; trackpad events accumulate
against `pixels_per_step`.**

**Correction to the original plan.** The first draft of this section
proposed a single unified accumulator with a per-device `pixels_per_step`
constant. That was based on the assumption that mouse-wheel `delta_y`
arrived in "lines" (~1.0 per detent). It doesn't — Lumina's winit bridge
(`view_tree_winit.rs:278-280`) pre-multiplies `MouseScrollDelta::LineDelta`
by a per-platform `line_delta_multiplier` *before* the event reaches a
handler:

| Platform | px per line | Detent magnitude |
|----------|-------------|------------------|
| macOS    | 36          | ~36 px           |
| Linux    | 48          | ~48 px           |
| Windows  | 60          | ~60 px           |
| WASM     | 100         | ~100 px          |

So by the time a `ScrollEvent` reaches the number input, both wheel and
trackpad events are denominated in pixels. The `precise` flag remains the
canonical distinguisher, but the magnitudes are no longer cleanly different
— making a single constant unworkable. A 30 px/step constant would make
Windows wheels emit 2 steps per detent (jarring); a 60 px/step constant
would make macOS wheels emit 0 steps until the user clicked twice (sticky).
No single constant can serve both platforms.

**Implemented behavior:**

```rust
// Mouse wheel: one event = one step. signum() neutralizes platform
// magnitude differences (macOS 36 / Linux 48 / Windows 60 all collapse to
// ±1). High-resolution wheels (Magic Mouse, MX with smooth scroll) report
// precise=true and take the trackpad path.
// Trackpad: accumulate pixels against pixels_per_step.
let raw_steps = if event.precise {
    -event.delta_y / pixels_per_step.max(1.0)
} else {
    -event.delta_y.signum()
};
let scaled = raw_steps * modifier_multiplier(event.modifiers);
accumulator += scaled;
let whole = accumulator.trunc();
accumulator -= whole;
if whole != 0.0 {
    state.step_value(whole * step, min, max, precision);
}
```

The accumulator is **reset on `ScrollPhase::Started`, `Ended`, and
`Cancelled`**. `Started` resets *before* processing the event's own delta so
the gesture's first frame still counts; `Ended`/`Cancelled` reset *and*
return early so a zero-delta tail event doesn't propagate to a parent
ScrollView.

The trackpad constant landed at **50 px/step** rather than the planned 30 —
30 felt twitchy against Figma's apparent sensitivity. The constant is
currently inline (`SCROLL_PIXELS_PER_STEP`); promote to a theme slot when a
theme actually wants to override it.

### 3.6 Where the accumulator lives

**Decision: on `NumberInputState`.**

The state is `Clone` (it's just an aggregate of `Signal`s and `Rc`s), already
owns per-instance ephemeral data (`value_before_edit`, `editing`, `revision`),
and is the natural place for "in-progress gesture state". A new field:

```rust
scroll_accumulator: Rc<Cell<f32>>,
```

is symmetric with `value_before_edit` and adds no allocations beyond the
existing struct's allocation pattern.

Putting it on the builder would lose it across rebuilds. Putting it in a
captured closure variable would lose it when the view is rebuilt for a
revision bump (which is *every keystroke*).

### 3.7 Saturation behavior

**Decision: do not consume when the value would saturate beyond a hard edge.**

If the value is already at `max` and the user scrolls in the increment
direction, the handler returns `EventResult::Propagate` instead of `Consume`.
Net effect: at the edges of the range, scrolling reverts to scrolling the
page, which is the right semantic — the field has nothing more to give. The
moment the cursor moves to a non-saturated field (or the user reverses
direction), normal capture resumes.

This addresses the most common complaint about HTML's wheel-on-number
behavior ("I can't scroll past a min-zero quantity field at the top of a
form"). Cost: a one-line check before consuming.

### 3.8 Visual feedback

**Decision: no cursor change in v1.** The text-I-beam cursor stays.

The original plan was to switch to `CursorStyle::NsResize` while hovered
when scroll-to-step is enabled, mirroring Figma's scrubbable number cursor.
Implementing it surfaced a conflict: a number input is *primarily* a text
input that you click to edit. Replacing the I-beam with a resize cursor
removes the visual cue for "click here to type." Figma can get away with
this because their number fields are scrub-primary and type-secondary; in a
general toolkit we shouldn't impose that ranking on every consumer.

Discoverability comes from trying — once a user scrolls over a number input
and watches it change, they remember. The interaction is forgiving (always
reversible, modifier-scalable, saturation-safe) so accidental discovery is
fine.

Revisit if usage shows the feature is under-discovered. A `.cursor_hint()`
opt-in would be a clean way to layer it on later.

### 3.9 Accessibility

Scroll-to-step is a *secondary* affordance. The primary affordances (direct
entry, Up/Down keys, stepper buttons) already cover screen-reader and
keyboard-only users. No AccessKit changes are needed.

The opt-in builder method does not require a new role, label, or property.
The behavior is invisible to assistive tech, which is correct: it provides
no functionality the keyboard path doesn't already provide.

---

## 4. Insertion point

All changes are inside `src/widgets/number_input.rs`. No other files in
lumina-ui need to change. No changes to lumina are required.

### 4.1 `NumberInputState` (around line 76)

Add the accumulator field:

```rust
pub struct NumberInputState {
    value: Signal<f32>,
    field: TextFieldState,
    editing: Signal<bool>,
    revision: Signal<u64>,
    value_before_edit: Rc<Cell<f32>>,
    scroll_accumulator: Rc<Cell<f32>>, // NEW
}
```

Initialize to `0.0` in `NumberInputState::new`.

### 4.2 `NumberInput` builder (around line 276)

Add one field:

```rust
scroll_to_step: bool,  // default false
```

And one builder method, grouped with the other behavior toggles:

```rust
/// Enables scroll-to-step: scrolling the mouse wheel or trackpad while
/// hovering the widget steps the value up or down. Modifier keys scale
/// the effective step (Shift = ×10, Alt = ×0.1). Hovering shows a
/// vertical-resize cursor as a visual hint.
///
/// Default: `false`. Recommended `true` for property panels and
/// inspectors; leave `false` for number inputs embedded in scrollable
/// forms where users expect their page scroll to pass through.
pub fn scroll_to_step(mut self, enabled: bool) -> Self {
    self.scroll_to_step = enabled;
    self
}
```

### 4.3 The handler

The handler body lives in a new `pub(crate)` method on `NumberInputState`
(`apply_scroll`) so it can be unit-tested directly. The call site in
`build()` is a thin shim that forwards to the method and fires `on_change`
when a whole step was committed:

```rust
if self.scroll_to_step {
    input_view = input_view.on_scroll({
        let state = state.clone();
        let on_change = on_change.clone();
        move |event| {
            let (result, new) = state.apply_scroll(
                event, step, min, max, precision, SCROLL_PIXELS_PER_STEP,
            );
            if let Some(v) = new {
                if let Some(ref cb) = on_change { cb(v); }
            }
            result
        }
    });
}
```

`apply_scroll` returns `(EventResult, Option<f32>)`. The Option carries the
new value only when a whole-step boundary was crossed; sub-step trackpad
events return `(Consume, None)`. See the method's doc comment in
`src/widgets/number_input.rs` for the full state machine.

### 4.4 Sensitivity constant

A module-private `const SCROLL_PIXELS_PER_STEP: f32 = 50.0` lives next to
the other helpers at the bottom of `number_input.rs`. No theme-level slot
in v1 — promote when a theme actually overrides it.

### 4.5 Cursor hint

**Dropped from v1.** See §3.8.

---

## 5. Tests

### 5.1 Unit tests (`number_input.rs` `#[cfg(test)] mod tests`)

18 tests cover the scroll handler. They drive `NumberInputState::apply_scroll`
directly with synthesized `ScrollEvent`s — no View construction, no event
loop. Helpers `wheel(delta_y)` and `trackpad(delta_y)` produce the two
canonical event shapes; `approx(actual, expected)` allows a small epsilon for
f32 step arithmetic.

| # | Name | What it checks |
|---|------|----------------|
|  1 | `scroll_wheel_up_increments` | Negative `delta_y` raises the value by exactly `step`. |
|  2 | `scroll_wheel_down_decrements` | Symmetric. |
|  3 | `scroll_trackpad_accumulates` | Ten trackpad events of `-5.0 px` (with `per_step=50.0`) commit exactly one step on the tenth event, not earlier. |
|  4 | `scroll_accumulator_resets_on_phase_ended` | After partial accumulation, a `ScrollPhase::Ended` wipes the accumulator; the next gesture starts fresh. |
|  5 | `scroll_started_phase_resets_and_processes_delta` | `Started` resets a poisoned accumulator and still processes the event's own delta. |
|  6 | `scroll_shift_multiplies_by_ten` | One detent with Shift raises value by `step * 10`. |
|  7 | `scroll_alt_multiplies_by_one_tenth` | Ten detents with Alt and `step=1.0` raise value by exactly `1.0`. |
|  8 | `scroll_meta_propagates` | With Meta held, handler returns `Propagate` and value is unchanged. |
|  9 | `scroll_ctrl_propagates` | Symmetric for Ctrl. |
| 10 | `scroll_saturates_at_max_then_propagates` | At `max`, scrolling up propagates; reversing direction immediately consumes. |
| 11 | `scroll_saturates_at_min_then_propagates` | Symmetric. |
| 12 | `scroll_clamps_at_range_edges` | Shift × step near `max` clamps to `max`, doesn't overshoot. |
| 13 | `scroll_respects_precision` | With `precision=2` and `step=0.05`, scroll produces values rounded to 2 dp (formats as `"0.05"`). |
| 14 | `scroll_during_editing_syncs_text_field` | Scroll during edit updates `field.get()` to the new formatted value. |
| 15 | `scroll_no_change_returns_none_for_on_change` | Sub-step trackpad delta consumes but reports no new value. |
| 16 | `scroll_to_step_default_off` | Default-built `NumberInput` does not opt in. |
| 17 | `scroll_to_step_builder_sets_flag` | `.scroll_to_step(true)` sets the flag. |
| 18 | `scroll_zero_delta_consumes_without_change` | Zero-delta mid-gesture event consumes (gesture is ours) but doesn't change value. |

### 5.2 Integration test: scroll-in-scrollview consume semantics

**Not landed in v1.** The unit tests on `apply_scroll` pin the consume /
propagate decision matrix at the function boundary, and that is the only
place the decision is made — the View-layer call site is a one-line
forwarder (§4.3). An integration test would re-verify what `EventResult`
contracts already guarantee at the engine level.

Worth adding only if a future change moves logic out of `apply_scroll` and
into the closure, where the integration shape becomes load-bearing again.

### 5.3 Visual / interactive verification (MCP)

Per the project's verification discipline, exercise the built feature
interactively before considering it done:

1. Open `widgets_demo` (or add a small scene that places several number
   inputs inside and outside a `ScrollView`).
2. Use the MCP server's `launch` + `hover` + `scroll` tools to verify the
   feel:
   - Two-finger scroll on a property-panel number input changes the value
     smoothly, ~1 step per natural flick increment.
   - Mouse wheel detents change by exactly one step per detent.
   - Shift gives the expected ×10 feel.
   - Scrolling a non-scroll-enabled number input inside a `ScrollView`
     scrolls the view as before.
   - At `max`, scrolling up scrolls the parent ScrollView instead of
     locking the user out.
3. One screenshot at most, only if anything looks off.

### 5.4 Golden images

**None.** No static visual state changes; goldens don't synthesize scroll
events.

---

## 6. Surface area summary (as built)

- **New public API**: `NumberInput::scroll_to_step(bool)`. One method.
- **New private fields**: `NumberInputState::scroll_accumulator: Rc<Cell<f32>>`,
  `NumberInput::scroll_to_step: bool`.
- **New `pub(crate)` method**: `NumberInputState::apply_scroll` — the
  testable handler core.
- **New private const**: `SCROLL_PIXELS_PER_STEP = 50.0`.
- **Touched files**: `src/widgets/number_input.rs` only.
- **Upstream (lumina) changes**: none.
- **Theme-trait additions**: none.
- **Final LOC**: ~280 in `number_input.rs` (≈90 implementation, ≈190 tests
  with helpers).

---

## 7. Resolved risks and remaining questions

Resolved during implementation:

- **CursorStyle variant naming** — moot; v1 dropped the cursor change
  (§3.8).
- **`per_step` constant value** — landed at 50 px/step for trackpad; one
  detent = one step for wheel (signum). Wheel path doesn't use the
  constant because `line_delta_multiplier` already gives a per-detent
  pixel quantum and we don't want platform-dependent step counts.
- **`Meta`/`Ctrl` propagation** — confirmed: always propagate. Cost of
  being wrong (no value change when user holds Cmd) is much smaller than
  the alternative (silent zoom failure on parent).
- **`ScrollPhase::Started` reset** — yes, added. Reset happens *before*
  processing the event's delta so the first frame of a gesture still
  counts.

Open for follow-up if usage surfaces them:

- **Discoverability.** No cursor hint, no animation. Once users find it
  they remember, but a one-time tooltip or first-touch reveal could help.
  Easy to add without API churn.
- **High-resolution wheels.** Apple Magic Mouse / Logitech smooth-scroll
  wheels report `precise = true` and take the trackpad path. The 50 px/step
  constant is tuned for two-finger trackpad gestures — wheel users on
  these devices may find it slow. Resolution: tune the constant by feel
  on real hardware, or add a per-instance override later.

---

## 8. Out of scope

- **Click-and-drag scrubbing** (Figma/Blender style: click and drag horizontally
  to change value without releasing). Worth doing later but separate feature;
  uses pointer events, not scroll, and interacts differently with focus and
  text selection.
- **Per-instance sensitivity override.** If a single input needs a different
  pixels-per-step than the theme default, add a builder method then. Don't
  pre-build it.
- **Auto-repeat on stepper button hold.** Distinct widget defect; address
  separately.
- **Generalizing to other widgets.** `slider` already has pointer drag and
  doesn't need this; `text_input` doesn't represent numbers. If a future
  widget wants this behavior, lift the handler into a small `scroll_stepper`
  helper at that point — not before.
