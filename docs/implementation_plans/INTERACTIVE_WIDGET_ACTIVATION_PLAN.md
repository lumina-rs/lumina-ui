# Interactive Widget Activation Plan

**Status:** Design — no code yet. Pickup whenever the next ergonomics pass lands.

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
        tracing::warn!(
            "color_picker::build() called with .on_change but no .signal(...) — \
             the picker will render in static mode and the handler will never fire. \
             Pass a persistent Signal<Hsv> via .signal(&hsv) to activate it."
        );
    }
    // ... rest unchanged ...
}
```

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

Keep the old method names as deprecated aliases for one minor version, then drop them. Pre-1.0 — breaking changes are free, but a deprecation cycle gives in-flight branches one merge window to catch up.

### Layer 3 — Type-state builder (optional, for next redesign)

If we ever want compile-time enforcement, lift the activation into the type:

```rust
pub struct ColorPicker<Mode> { /* ... */ }

pub struct Static;
pub struct Interactive { hsv: Signal<Hsv> }

impl<M> ColorPicker<M> {
    pub fn theme(self, theme: &dyn Theme) -> Self { ... }
    // appearance methods on both
}

impl ColorPicker<Static> {
    // on_change does not exist on Static — type error if called.
    pub fn bind(self, sig: &Signal<Hsv>) -> ColorPicker<Interactive> { ... }
    pub fn build(self) -> View { /* static-mode render */ }
}

impl ColorPicker<Interactive> {
    pub fn on_change(self, f: impl Fn(Color) + 'static) -> Self { ... }
    pub fn build(self) -> View { /* interactive render */ }
}
```

`color_picker(color).on_change(handler).build()` now fails to compile — `on_change` doesn't exist on `ColorPicker<Static>`. The reader is *forced* to write `.bind(&signal)` before they can register a handler.

**Cost:** every widget in the table grows two PhantomData-parameterized impl blocks. Slightly heavier type errors. Slightly more code to author when introducing a new widget. Not catastrophic, but enough that I'd only take it on as part of a deliberate widget-API redesign — not piecemeal.

---

## Recommendation

Ship **Layer 1 + Layer 2 together** as a single PR, as a sibling to the Workshop work.

- Layer 1 alone catches the bug at first run, which is the most important property.
- Layer 2 makes the code self-documenting at the call site, so the warning becomes redundant for new authors who read the API and pick the obvious-named method.

Defer Layer 3 unless and until a wider widget-API redesign happens. The type-state approach has compounding benefits if it's the dominant pattern, but mixing it with the current builder style is friction without payoff.

---

## Rollout

Single PR, branch `widget-activation-warnings` or similar. Roughly:

1. **Audit pass** — `grep` every `widgets/*.rs` for the shape `if let Some(...) = self.<field> { ... pointer handler ... }` inside `build()`. Update the inventory table above. Estimated 30 min, returns the canonical list.

2. **Per-widget warn** — in `build()` for each affected widget, add the `tracing::warn!` block. Pattern:
   ```rust
   if self.on_change.is_some() && self.<activate_signal>.is_none() {
       tracing::warn!("<widget>::build() called with .on_change but no .<activate_method>(...) — \
                       <widget> will render in static mode. Pass <signal type> via .<activate_method>(...) \
                       to activate it.");
   }
   ```
   ~5 LOC per widget, ~30 LOC total for 3–6 widgets.

3. **Rename activate methods** — add the new name, keep the old as `#[deprecated]` alias. ~10 LOC per widget. Update one demo each (`example_scenes/widgets_demo.rs`, any tools/* consumers, the workshop's inspector). ~50 LOC of churn.

4. **Author-time doc** — add a short "Authoring an Interactive Widget" section to `docs/reference/DESIGN_GUIDE.md` or a new `docs/WIDGET_AUTHORING.md` codifying: (a) interactive activation goes through one well-named method (`.bind(...)` or domain-specific equivalent), (b) `build()` warns when `on_change` is set but the activate method isn't, (c) golden-test consumers explicitly call a separate static constructor (e.g. `color_picker_static(color)`) rather than dropping the activate method on an interactive builder.

5. **Tests** — none required for the warnings themselves, but each affected widget should have a smoke test verifying that *with* the activate method called, the handler does fire. Most likely already exist (widgets_demo path); just confirm.

Total estimated cost: ~150 LOC + one PR review cycle. Lowest-cost win in the codebase that I know of for ergonomics-per-byte.

---

## Authoring guideline (post-fix)

Once the sweep lands, this becomes the contract for new interactive widgets:

1. **One activation method.** A widget that has an interactive mode exposes exactly one method that toggles it on. Name it `.bind(...)` if it takes a single source-of-truth signal, or a domain-specific name (`.controller(...)`, `.state(...)`) if a richer object is required. Avoid neutral-sounding names like `.signal()`.

2. **Warn at `build()`.** If the widget accepts handlers (`on_change`, `on_select`, `on_dismiss`, etc.) and they're set without the activate method, emit a `tracing::warn!` describing the missed activation. Reference `Dropdown::build()` for the convention.

3. **Static mode is opt-in.** If you want a static / golden-only variant, provide a *separate constructor* (`widget_static(...)`) that returns a builder without `on_change` and without the activate-method gate. Don't let the same builder type be either-or — that's the trap we're closing.

4. **Document the contract.** In the widget's module doc, name the activate method by name in the first paragraph. Future readers should see the contract before they see the API.

---

## Related work

- `docs/implementation_plans/POPOVER_PATTERN_PLAN.md` — `Popover` will have this exact shape; the new convention applies the day Popover lands.
- `docs/completed/ERGONOMICS_PLAN.md` — broader app-ergonomics plan; this doc is a single-issue sibling, not a section.
- `feedback_widget_interactive_gate_methods.md` (auto-memory) — the field-level rule encoding the same lesson for future Claude sessions.
- `Dropdown::build()` / `Modal::build()` / `Tooltip::build()` in `src/overlay/components.rs` — the warn-on-misuse pattern this plan generalizes.
