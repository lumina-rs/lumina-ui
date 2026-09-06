# Widget Activation: Constructor Migration Plan

**Status:** Complete. lumina-ui merged in `7a1000d`; lumina-builder's seven callsites
migrated in its `e73f757` and the builder builds green against current lumina-ui.

**Implementation note — `select_items`:** the plan scoped the `select` change to
`select(...)`, but `select_items(...)` shares the same interactive Select and the
same trap. Requiring `open` on only one of the two would leave the plan's central
claim false ("the missing-activation condition is now reachable only through the
`_static` constructor"), so `select_items` took the required `open` argument too.
It has no first-party interactive callsites, so this added no callsite churn.

**Depends on:** `INTERACTIVE_WIDGET_ACTIVATION_PLAN.md` (the activate-or-warn work,
shipped `447527b`) and the "Activation under AI-authored callers" section of
`docs/reference/WIDGET_AUTHORING.md`.

## Why

The shipped fix gave `select` and `color_picker` a legible activation method
(`bind_open` / `bind`) plus a `warn_once!` when a handler is set without it. That
warning fires at **runtime**. A coding agent closes its loop at `cargo check` and
never sees it: `color_picker(c).on_change(h).build()` compiles clean, so the
mis-wire ships. The durable guard is to move the activation signal from an
optional builder method into a **required constructor argument**, so the inert
state is a *compile error* — inside the agent's loop, with none of a type-state
builder's cost.

This plan migrates the two widgets that currently guard with `warn_once!` to
state-by-construction. It does not introduce type-state (rejected in the parent
plan) and does not touch the widgets already verified safe (`tabs`, `table`,
`tree_view`, and the value+`on_change` controls).

## Goal

- `color_picker` and `select` take their activation signal(s) at construction;
  omitting them is a **compile error** — this closes the primary trap (forgetting
  activation on the interactive path), the one that has bitten three times.
- A separate `_static` constructor covers goldens/previews, omitting the signal.
- The `warn_once!` checks for these two widgets are **narrowed**, not deleted:
  with the interactive constructor requiring the signal, the missing-activation
  condition is now reachable only through the `_static` constructor (a handler on
  an explicitly-static preview — a rare, low-stakes mistake).
- The `warn_once!` macro itself stays: it guards the overlay builders and remains
  the backstop for any widget whose state can't be a constructor argument.

## The shape, per widget

Two required-signal shapes exist in the codebase already, and they set the rule:

### Separate constructors, one type — not separate types

The activation signal moves into a **required argument of the interactive
constructor**, and the `_static` constructor omits it. Both keep the same builder
type per widget, with the signal held internally as `Option<Signal<T>>` — the
static render path needs the `None` case, so the option does not disappear. What
changes is the *public entry points*: you cannot call the interactive constructor
without the signal, so the **primary** trap (forgetting activation) becomes a
compile error, in the agent's `cargo check` loop.

This deliberately does **not** split each widget into a `Static` / `Interactive`
type pair. That would be the only way to also compile-close the *secondary* trap —
calling `.on_change` on the static builder — but the code and the risk don't
justify it (see "Why not two types" below). The secondary case stays a
**narrowed** `warn_once!`, now reachable only through the `_static` constructor.

Shape rule, for choosing how required signals are passed:

- **One signal → pass it directly** (`color_picker(&signal)`). No wrapper struct
  for a single value; that is ceremony.
- **Two cohesive owned signals → a `State` struct** (`color_swatch` already does
  this with `ColorSwatchState { open, hsv }`).
- **Signals of mixed lifetime → required positional args.** `select`'s `selected`
  is frequently a *throwaway* signal — the glass-workshop `*_select` helpers do
  `let selected_idx = Signal::new(Some(current_idx))` every build as an index
  adapter over a domain signal (`Signal<LensShape>`, `Signal<Material>`) — while
  `open` is persistent. A `SelectState` would force reconstructing it around the
  disposable adapter each frame and misrepresent `selected` as owned state. So
  `select` takes both positionally.

### color_picker

Current: `color_picker(color: Color)` + optional `.bind(&Signal<Hsv>)`; no static
constructor exists.

```rust
pub fn color_picker(hsv: &Signal<Hsv>) -> ColorPicker         // signal required; has .on_change
pub fn color_picker_static(color: Color) -> ColorPicker       // omits the signal (internal None)
```

- Same `ColorPicker` type from both. `color_picker` sets `hsv_signal = Some(sig)`
  and takes the initial value from `sig.get_untracked()`; the `color: Color`
  parameter disappears from the interactive path (redundant with the signal).
  `color_picker_static` sets `hsv_signal = None` and seeds from `color`.
- The `&Option<Signal<Hsv>>` threaded through `build_sv_area`, `build_hue_bar`,
  `build_alpha_bar`, `update_sv`, `update_hue`, `update_alpha` stays as-is — the
  static path still renders bars with `None`. `.bind` is removed.
- The `warn_once!` in `build()` is narrowed: with the interactive constructor
  requiring the signal, the only way to reach `on_change.is_some() &&
  hsv_signal.is_none()` is `color_picker_static(c).on_change(h)`.

### select

Current: `select(options, &selected: &Signal<Option<usize>>)` + optional
`.bind_open(&Signal<bool>)`; `select_static(options, Option<usize>)` already exists
and returns `Select`.

```rust
pub fn select(options, selected: &Signal<Option<usize>>, open: &Signal<bool>) -> Select
pub fn select_static(options, selected: Option<usize>) -> Select   // unchanged signature
```

- `open` becomes a required third argument; `.bind_open` is removed. Internally
  `open_signal: Option<Signal<bool>>` stays — `select` sets `Some(open)`,
  `select_static` leaves `None`, and `build()`'s existing `if let Some(open_sig)`
  branch (interactive) vs. the `if open && !disabled` inline-menu branch (static)
  is unchanged.
- The `warn_once!` narrows the same way: only `select_static(...).on_change(...)`
  can now reach the missing-activation condition.

### Why not two types

Fully compile-closing the secondary trap needs a `SelectStatic` / `ColorPickerStatic`
type with no `on_change`. Rejected:

- **`select`'s static render isn't cleanly separable.** The `trigger` is built
  inline in `build()` (~60 lines reading a dozen fields) and shared by the
  interactive branch, the static branch, and the fallthrough. A separate type
  means extracting all of it into a shared helper with a wide signature — real
  refactoring, plus a shared-appearance trait to avoid duplicating
  `placeholder`/`disabled`/`focused`/`theme`/`dark`/`icons`/`leading_icon`.
- **The trap it closes is nearly empty.** `select`'s static branch only renders a
  menu when `open == true`; otherwise `build()` returns the bare `trigger` with no
  handler wired. So the secondary trap is "a handler on a widget rendered in its
  collapsed, non-interactive preview" — where dropping the handler is arguably
  correct. And `_static` constructors are used almost entirely by our own goldens,
  not by app authors.
- The narrowed `warn_once!` covers this residual at zero structural cost.

This keeps the migration to constructor-signature changes plus callsite churn —
no new types, no render extraction, no shared-appearance trait.

## Callsite migration

All first-party, all in this repo unless noted.

**color_picker (interactive → `color_picker(&signal)`):**
- `src/example_scenes/widgets_demo.rs:488` — `color_picker(current_color).bind(picker_hsv)` → `color_picker(picker_hsv)`; drop the now-unused `current_color`.
- `src/widgets/color_swatch.rs:253` — `color_picker(hsv.get_untracked().to_color()).bind(&hsv_signal)` → `color_picker(&hsv_signal)`.

**color_picker (static → `color_picker_static(color)`):**
- `tests/golden/scenes.rs` lines 818, 831, 838, 854, 2341 (audit each: any that
  `.bind(...)` is interactive and takes a signal instead).
- `src/widgets/color_picker.rs` unit tests (the `color_picker_creates_view`
  family) → `color_picker_static(...)`, except the interactive-build test which
  moves to `color_picker(&sig)`.

**select (interactive → `select(opts, &selected, &open)`):**
- `src/example_scenes/widgets_demo.rs:273, 278` (two selects).
- `src/example_scenes/select_demo.rs:252`.
- `src/example_scenes/glass_workshop/inspector.rs` — the `*_select` helpers at
  ~367, 506, 621, 887, 1014, and callers passing `open` (already threaded as a
  param today, so this is mechanical: fold `open` from `.bind_open(open)` into the
  constructor call).
- `src/example_scenes/glass_workshop/canvas.rs` (backdrop/zoom selects).

**select (static):** `src/example_scenes/widgets_demo.rs:284` already uses
`select_static(...)` — unchanged signature and return type, no migration needed.

**Downstream — `lumina-builder`:** the 7 sites migrated to `.bind_open` in
`7e5b00b` (`inspector.rs` ×3, `preferences_dialog.rs` ×3, `workspace.rs` ×1) break
again and move `open` into the `select(...)` call. This is a second breaking change
to the same callsites; sequence it as an immediate fast-follow, same as last time.

## Goldens

Rendering is unchanged — the static widgets draw identically; only the
constructor names change. Regenerate with `GOLDEN_UPDATE=1 cargo test --features
testing` and confirm the diffs are empty (byte-identical) before committing. Any
non-empty diff means a static callsite was accidentally repointed to the
interactive form and should be fixed, not baked. Curate surgically with `--exact`
per the golden-curation rule.

## Sequencing

1. `color_picker` first — the smaller widget: add `color_picker(&Signal<Hsv>)` and
   `color_picker_static(Color)`, remove `.bind`, narrow the `warn_once!`, migrate
   its two interactive callsites.
2. `select` second, same pattern: add the required `open` argument, remove
   `.bind_open`, narrow the `warn_once!`.
3. Regenerate goldens, confirm empty diffs.
4. **`lumina-builder` is the terminal step — the migration is not done until it
   compiles.** Requiring `open` in `select(...)` is a breaking change to the same 7
   downstream callsites migrated in `7e5b00b`, so lumina-builder will not build
   against the new lumina-ui until this lands. Do it in its own worktree/branch,
   matching the last migration's shape, and treat green `cargo build` there as the
   definition of done for the whole migration — not the lumina-ui merge.

## Tests

- Replace the two interactive-build smoke tests with ones that exercise the new
  constructors (`color_picker(&sig)`, `select(opts, &sel, &open)`).
- Add a compile-fail expectation is **not** worth a `trybuild` harness for two
  widgets; the type change is self-evidently a compile error and the smoke tests
  cover the happy path.
- Keep the `warn_once!` dedup test in `diagnostics.rs` — the macro is still live.
- Example smoke tests (`--features "testing,example-scenes"`) must stay green;
  they exercise `widgets_demo`, `select_demo`, and `glass_workshop`.

## Non-goals

- No type-state builders (parent plan, "Why not a type-state builder").
- No change to `tabs` / `table` / `tree_view` / `slider` / `xy_pad` /
  `number_input` / `checkbox` / `toggle` / `radio` — audited safe; their handlers
  fire without a separate activation signal.
- No change to `scroll_view` / `list_view` — no callback to guard; `controller`
  already telegraphs.
- `color_swatch` stays on `ColorSwatchState` — it is already inert-proof by
  construction and is the precedent this plan generalizes.
