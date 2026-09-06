# Interactive Widget Activation Plan

**Status:** Shipped. Layer 1 (`warn_once!` at `build()`) landed in `447527b`. Layer 2's
renames (`.bind` / `.bind_open`) shipped and were then superseded by required constructor
arguments (`WIDGET_ACTIVATION_CONSTRUCTOR_MIGRATION_PLAN.md`). Layer 3 is the standing
convention in `docs/reference/WIDGET_AUTHORING.md`. The audit candidates below were
audited safe during the migration.

**Trigger:** Found during Glass Workshop commit 3 (May 2026). The `color_picker(c).on_change(...).build()` call site compiled, rendered, and accepted the callback, but pointer events did nothing — the picker silently ran in static mode because `.signal(Signal<Hsv>)` wasn't called. A patient consumer would never have spotted it without clicking. Same root cause hit earlier in commit 2 (`select.open_signal` missing) and is latent in `scroll_view` (`controller` / `scroll` missing).

This doc names the pattern, inventories the affected widgets, proposes the fix, and lays out the rollout.

---

## The trap

Several builder widgets in lumina-ui follow this shape:

```rust
pub fn widget(...) -> Widget {
    // returns a builder
}

impl Widget {
    pub fn on_change(self, f: impl Fn(T) + 'static) -> Self { ... }
    pub fn theme(self, theme: &dyn Theme) -> Self { ... }
    // ... appearance / configuration methods ...

    /// Looks optional. Is load-bearing.
    pub fn signal(self, sig: Signal<U>) -> Self { ... }

    pub fn build(self) -> View {
        // If `signal` was NOT called, return a static-mode View:
        // - No pointer handlers installed.
        // - No interactive gestures.
        // - `on_change` callback is captured but never invoked.
        // No warning. No type-level signal. Just a quietly inert widget.
    }
}
```

The user writes:

```rust
let view = widget(value)
    .on_change(|v| state.set(v))
    .build();
```

…which **looks complete, compiles, renders, and passes golden tests** — but never fires `on_change`. The failure mode is invisible until someone clicks.

### Inventory (confirmed)

| Widget | Activate method | Static-mode behavior without it |
| --- | --- | --- |
| `select(options, &selected)` | `.open_signal(&Signal<bool>)` | Dropdown never opens; trigger click is a no-op. Selected idx is stuck. |
| `color_picker(color)` | `.signal(Signal<Hsv>)` | Targeting circle never appears; SV/hue/alpha bars don't respond to clicks. |
| `scroll_view(content)` | `.controller(&ctrl)` or `.scroll(&Signal<ScrollState>)` | Mouse wheel does nothing; content is clipped to default viewport. |

### Inventory (audit candidates — verify before acting)

These widgets accept handlers like `on_change` and have at least one optional builder method that might be load-bearing. A future agent should `grep` each `build()` for `if let Some(...) = self.<field>` gates that wrap pointer handler installation, and add to the table above if found:

- `menu` / `MenuBar` — uses `close_signal` and `selected_signal`; check whether keyboard nav works in their absence.
- `tabs` — takes `&Signal<usize>` in `tabs()` (required), and `tabs_static(...)` for goldens. Looks safe but verify.
- `list_view` — takes a `ScrollController`. Check whether scroll works without it.
- `table` — column resize, sort, selection might gate on state signals.
- `tree_view` — expand/collapse likely gates on a signal.
- `toast` — auto-dismiss timer probably requires a state signal.
- ~~Future `Popover` (see `POPOVER_PATTERN_PLAN.md`)~~ — shipped (`f92e880`/`510f5da`) following a stronger convention than this plan's warn-at-build: `color_swatch` takes a `ColorSwatchState` (open signal + picker `Signal<Hsv>`) as a **constructor argument**, so the inert static mode is unrepresentable. New widgets whose interactivity needs persistent state should prefer that shape — state-by-construction beats warn-on-omission where it fits.

---

## Why the current shape fails

The trap violates three things a developer-ergonomics-first framework should enforce:

1. **Errors of omission are silent.** Dropdown / Modal `build()` already use `tracing::warn!("Dropdown::build() called without .trigger() — dropdown will not appear")` for missing required slots. Widgets in the table above don't. A consumer who forgets the activate-method gets no signal, anywhere, until interaction fails.

2. **The default isn't the safe default.** Static-mode rendering exists for goldens, previews, and offline screenshots — the *advanced* case. Yet it's what you get when you write the natural-looking call (`widget(x).on_change(y).build()`). The default should be "interactive widget that calls the handler you just passed it." Static mode should be the one you have to *ask* for, by name.

3. **Code review can't catch it.** A reviewer sees `color_picker(c).on_change(handler).build()`, recognizes it as a legitimate-looking call to a builder, and approves. They have no way to know `.signal(...)` is missing without already having been bitten by the same trap.

The naming compounds the problem. `.open_signal()`, `.signal()`, `.controller()` all read as "I'd like to also bind a signal" — optional-sounding. Nothing in the method name says "this activates the widget."

---

## Proposed fix

Three layers, increasing in cost and durability. Recommendation: do layers 1 and 2 together; consider 3 only for the next major redesign.

### Layer 1 — `tracing::warn!` at `build()` (mandatory)

For every widget in the table, emit a warning at `build()` when an interactive intent is detected but the activate method wasn't called. The detection rule is uniform:

> If `on_change` (or another callback that requires interactivity) is `Some` AND the activate-signal is `None`, the consumer almost certainly meant to interact. Warn.

Example, for `color_picker`:

```rust
pub fn build(self) -> View {
    if self.on_change.is_some() && self.hsv_signal.is_none() {
        warn_once!(
            "color_picker::build() called with .on_change but no .signal(...) — \
             the picker will render in static mode and the handler will never fire. \
             Pass a persistent Signal<Hsv> via .signal(&hsv) to activate it."
        );
    }
    // ... rest unchanged ...
}
```

**`build()` runs on every reactive rebuild, so the warning must be deduped.** A mis-wired widget inside an animating view rebuilds many times a second; a naked `tracing::warn!` would emit the same line per frame and drown the terminal. Guard it behind a warn-once mechanism keyed per call site — a `std::sync::Once`, or a shared thread-local set of already-warned message keys — so the diagnostic fires exactly once per process regardless of rebuild cadence. Ship this as a small `warn_once!` macro in a shared module and route every widget's activation warning through it; `Dropdown` / `Modal` should migrate to the same macro (they carry the same latent per-frame spam, merely triggered rarely enough that no one has hit it yet).

This is the **single highest-leverage change** in this whole plan. It surfaces the bug in `cargo run` output on the first frame, costs almost nothing to add, breaks no APIs, and matches the convention `Dropdown` / `Modal` / `Tooltip::trigger` already follow.

**Acceptance criteria:** running `cargo run --example glass_workshop` *with the old broken color_picker call* should print a warning in the terminal. Same for select without `.open_signal()`, scroll_view without `.controller()`.

### Layer 2 — Rename the activate methods (recommended)

The method name should telegraph that this is the activation, not an optional binding. Concrete proposals:

| Current | Proposed |
| --- | --- |
| `select.open_signal(&Signal<bool>)` | `select.bind_open(&Signal<bool>)` |
| `color_picker.signal(Signal<Hsv>)` | `color_picker.bind(&Signal<Hsv>)` |
| `scroll_view.controller(&ctrl)` | (no change — `controller` already telegraphs control flow) |

The `bind` / `bind_open` naming follows SwiftUI / Compose convention: "this is the data binding that activates the widget." It reads as required at the call site, the way `.signal()` doesn't.

The rename also corrects a real signature inconsistency, so make it deliberate rather than incidental: `select.open_signal` and `scroll_view.controller` take the signal **by reference** (`&Signal<bool>`, `&ScrollController`) and clone internally, but `color_picker.signal` takes `Signal<Hsv>` **by value** — the lone outlier. The proposed `color_picker.bind(&Signal<Hsv>)` moves it to by-reference in line with the rest. Signals are `Rc`-backed and cheap to clone, so by-reference-then-clone is the house convention; the doc calls this out so the reviewer reads the changed ownership as intended, not a typo.

Rename outright — no deprecated aliases. This codebase doesn't carry deprecated code; pre-1.0 breaking changes are free, and a leftover `#[deprecated]` alias is exactly the kind of "almost right" cruft the rename exists to remove. Migrate every first-party callsite in the same change, and update downstream consumers (`lumina-builder`) as a fast follow.

### Layer 3 — State-by-construction for the inert-proof tier (the durable fix)

Layers 1 and 2 make the trap *loud* and *self-documenting*, but the builder is still shaped so the inert state exists and is the default. For widgets where interactivity is inseparable from persistent state, the durable fix is to make the inert state **unrepresentable** — and the codebase already has the pattern for it. The Popover work (`f92e880` / `510f5da`) shipped `color_swatch(state: ColorSwatchState)` taking its state (open signal + picker `Signal<Hsv>`) as a **constructor argument**. There is no builder path that omits it; static mode simply isn't a value the type can hold.

New interactive widgets whose behavior depends on persistent state should follow that shape:

```rust
// State is a required constructor argument, not an optional builder method.
pub fn color_picker(state: &ColorPickerState) -> ColorPicker { ... }

// Golden/preview variant is a SEPARATE constructor — never the same builder
// with the activate method dropped.
pub fn color_picker_static(color: Color) -> ColorPickerStatic { ... }
```

`color_picker_static` returns a distinct builder that has no `on_change` and no activate method, so there is nothing to forget. The interactive `color_picker` cannot be built inert. This subsumes authoring guideline #3 below — static mode is its own constructor — and it deletes internal optionality as a bonus: `color_picker` today threads `&Option<Signal<Hsv>>` through six helpers (`build_sv_area`, `build_hue_bar`, `build_alpha_bar`, `update_sv`, `update_hue`, `update_alpha`), each carrying a `None` case that becomes structurally impossible once the signal is a constructor argument.

**Why not a type-state builder.** An earlier draft proposed lifting the mode into a type parameter (`ColorPicker<Static>` / `ColorPicker<Interactive>`), so `on_change` wouldn't exist on the static type. It is rejected, for reasons that outweigh the compile-time guarantee:

- **The invariant is a single bit.** Type-state earns its complexity when it enforces *ordering* or *accumulation* — several required steps that must all happen, in sequence. Activation is one boolean gate; a phantom-parameterized two-impl-block machine is disproportionate machinery for one bit of state.
- **It breaks runtime-conditional binding.** `let mut b = color_picker(c); if editable { b = b.bind(&sig); } b.build()` stops compiling, because the branches have different types — forcing every callsite that decides interactivity at runtime (disabled states, read-only previews, permission-gated editors) to duplicate the whole chain across an `if`/`else`. For a UI toolkit that is a common case, not an edge one.
- **It fragments the API.** A partially-built `ColorPicker<M>` can't be stored in a struct field or a `Vec`, or returned from a helper, without naming the mode. And applying it piecemeal leaves the toolkit with two widget idioms — the consistency cost the constructor-arg pattern avoids entirely.
- **The compile-time win is marginal here.** The project mandates visual verification: a widget cannot land without being run, so Layer 1's warn-once is *always* seen during development. Compile-error-versus-loud-first-frame-warning buys a few seconds of feedback loop in exchange for the permanent ergonomic regressions above.

Type-state stays on the table only for a hypothetical future widget with a genuine multi-step required protocol (several methods that must all be called, in order). No widget in the current inventory is that shape, so it remains a note, not a plan.

**Cost of the constructor-arg fix:** it's a breaking signature change per widget (state moves from builder method to constructor argument) plus a separate `_static` constructor. Pre-1.0, breaking changes are free; do it per widget as each is touched, or as one sweep — either composes with Layers 1 and 2 rather than replacing them.

---

## Recommendation

Ship **Layer 1 + Layer 2 together** as a single PR, as a sibling to the Workshop work.

- Layer 1 alone catches the bug at first run, which is the most important property — with warn-once dedup so a per-frame rebuild doesn't flood the terminal.
- Layer 2 makes the code self-documenting at the call site, so the warning becomes redundant for new authors who read the API and pick the obvious-named method, and folds in the `color_picker` by-value → by-reference signature fix.

Adopt **Layer 3 (state-by-construction) as the standing convention for new interactive widgets** — it's the shape the Popover work already set, and it makes the inert state unrepresentable rather than merely loud. Retrofit existing widgets to it opportunistically as each is next touched, not as a blocking sweep. Type-state is explicitly **not** pursued: a single activation bit doesn't justify the machinery, and it breaks runtime-conditional binding.

---

## Rollout

Single PR, branch `widget-activation-warnings` or similar. Roughly:

1. **Audit pass** — `grep` every `widgets/*.rs` for the shape `if let Some(...) = self.<field> { ... pointer handler ... }` inside `build()`. Update the inventory table above. Estimated 30 min, returns the canonical list.

2. **Shared `warn_once!` macro** — add a small dedup macro (backed by a `Once` or a thread-local set of already-warned keys) in a shared module, so a per-frame rebuild emits each activation warning at most once per process. Route `Dropdown` / `Modal` / `Tooltip` through it too.

3. **Per-widget warn** — in `build()` for each affected widget, add the guard. Pattern:
   ```rust
   if self.on_change.is_some() && self.<activate_signal>.is_none() {
       warn_once!("<widget>::build() called with .on_change but no .<activate_method>(...) — \
                   <widget> will render in static mode. Pass <signal type> via .<activate_method>(...) \
                   to activate it.");
   }
   ```
   ~5 LOC per widget, ~30 LOC total for 3–6 widgets.

4. **Rename activate methods** — rename outright (no alias), and move `color_picker` to by-reference. Migrate every first-party callsite in the same change (`example_scenes/widgets_demo.rs`, `select_demo.rs`, the glass workshop inspector/canvas, `color_swatch`). ~50 LOC of churn. Downstream (`lumina-builder`) updated as a fast follow.

5. **Author-time doc** — add a short "Authoring an Interactive Widget" section to `docs/reference/DESIGN_GUIDE.md` or a new `docs/WIDGET_AUTHORING.md` codifying: (a) prefer state-by-construction (state as a constructor argument) so the inert state is unrepresentable, with a separate `_static` constructor for goldens; (b) where a builder method is used instead, interactive activation goes through one well-named method (`.bind(...)` or domain-specific equivalent); (c) `build()` warns (once) when `on_change` is set but the activate method isn't.

6. **Tests** — none required for the warnings themselves, but each affected widget should have a smoke test verifying that *with* the activate method called, the handler does fire. Most likely already exist (widgets_demo path); just confirm.

Total estimated cost: ~150 LOC + one PR review cycle. Lowest-cost win in the codebase that I know of for ergonomics-per-byte.

---

## Authoring guideline (post-fix)

Once the sweep lands, this becomes the contract for new interactive widgets:

1. **Prefer state-by-construction.** If a widget's interactivity depends on persistent state, take that state as a *constructor argument* (`widget(state)`), the way `color_swatch(ColorSwatchState)` does. The inert state then can't be constructed, so there's nothing to forget and no warning to need. This is the default shape for new interactive widgets.

2. **Static mode is a separate constructor.** Provide the static / golden-only variant as its own constructor (`widget_static(...)`) with no `on_change` and no activation gate. Never let one builder type be either-or — that's the trap this plan closes.

3. **If a builder method is unavoidable, use one well-named activation method.** For widgets that genuinely can't take state at construction, expose exactly one method that turns interactivity on. Name it `.bind(...)` for a single source-of-truth signal, or a domain-specific name (`.controller(...)`, `.state(...)`) for a richer object. Avoid neutral-sounding names like `.signal()`.

4. **Warn once at `build()`.** For the builder-method style, if the widget accepts handlers (`on_change`, `on_select`, `on_dismiss`, etc.) and they're set without the activate method, emit a deduped `warn_once!` describing the missed activation. Reference `Dropdown::build()` for the convention.

5. **Document the contract.** In the widget's module doc, name the activation shape — the state argument or the activate method — in the first paragraph. Future readers should see the contract before they see the API.

---

## Related work

- `docs/implementation_plans/POPOVER_PATTERN_PLAN.md` — `color_swatch` (shipped `f92e880` / `510f5da`) already takes its state as a constructor argument; it's the reference implementation of the state-by-construction shape Layer 3 generalizes.
- `docs/completed/ERGONOMICS_PLAN.md` — broader app-ergonomics plan; this doc is a single-issue sibling, not a section.
- `feedback_widget_interactive_gate_methods.md` (auto-memory) — the field-level rule encoding the same lesson for future Claude sessions.
- `Dropdown::build()` / `Modal::build()` / `Tooltip::build()` in `src/overlay/components.rs` — the warn-on-misuse pattern this plan generalizes.
