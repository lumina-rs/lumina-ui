# Authoring an Interactive Widget

This is the contract for widgets that respond to pointer or keyboard input. It
exists to close one specific trap: a widget that compiles, renders, passes
its visual tests, and silently does nothing when clicked because its interactivity
was never activated.

The trap looks like this:

```rust
let view = color_picker(color)
    .on_change(|c| state.set(c))   // handler captured…
    .build();                       // …but never wired, because .bind() is missing
```

Nothing warns. The picker renders in static mode, the callback is dropped, and
the failure is invisible until someone drags on the control. A reviewer reading
the call site can't catch it either — the code looks complete.

The contract below makes that state either impossible to express or loud when it
happens.

## 1. Prefer state-by-construction

If a widget's interactivity depends on persistent state — an open/closed flag, a
value signal, a selection set — take that state as a **constructor argument**,
not an optional builder method. The inert state then can't be constructed, so
there is nothing to forget.

`color_swatch` is the reference implementation:

```rust
// The state (open signal + picker Signal<Hsv>) is required to construct the widget.
pub fn color_swatch(state: &ColorSwatchState) -> ColorSwatch { … }

let swatch = color_swatch(&state).on_change(|c| …).build();
```

There is no `color_swatch` call that lacks its state, so there is no misuse to
warn about. This is the default shape for new interactive widgets.

## 2. Static mode is a separate constructor

Static rendering — for visual tests, previews, offline screenshots — is a real need,
but it is the *advanced* case, not the default. Provide it as its own
constructor with no handler methods and no activation gate:

```rust
tabs(&["One", "Two"], &active_signal)   // interactive: signal is required
tabs_static(&["One", "Two"], 0)          // static: no signal, no handlers
```

Never let a single builder be either-or, where dropping one method silently
degrades it from interactive to inert. That is the trap this contract closes.

**Exception for migrated widgets.** `select_static` / `color_picker_static` return
the *same* builder type as their interactive constructors, which still exposes
`.on_change` — so this rule holds only for the *primary* trap (their interactive
constructors require the activation signal, so forgetting it is a compile error).
The residual — `.on_change` on the static builder — is caught by a narrowed
`warn_once!`, not the type system. This is a deliberate, documented concession:
these widgets share a large render path between static and interactive modes, and
splitting them into separate types to compile-close a rare mistake (a handler on
an explicitly-static preview) isn't worth the extraction. New widgets, which pay
no such extraction cost, follow the strict form above. See
`docs/completed/WIDGET_ACTIVATION_CONSTRUCTOR_MIGRATION_PLAN.md`.

## 3. If a builder method is unavoidable, name it to telegraph activation

Some widgets genuinely can't take their state at construction — the state is
optional, or the widget is usable both as a live control and as a bound one. For
those, expose **exactly one** method that turns interactivity on, and name it so
the call site reads as required:

| Good | Avoid |
| --- | --- |
| `.bind(&signal)` | `.signal(signal)` |
| `.bind_open(&signal)` | `.open_signal(&signal)` |

Note: widgets whose state is purely ephemeral presentation state (such as
`scroll_view` and `.selectable(true)` on static text) self-manage scoped state
by default so the bare call works interactively out of the box, offering
opt-in `.controller(&ctrl)` / `.selection_state(&state)` for programmatic
control and `scroll_view_static(...)` when a non-interactive preview is wanted.

`bind` / `bind_open` follow the SwiftUI / Compose reading — "this is the data
binding that activates the widget." Neutral names like `.signal()` read as an
optional extra, which is exactly the misconception that produces the trap.

Take the signal **by reference** (`&Signal<T>`) and clone internally. Signals are
`Rc`-backed and cheap to clone, and by-reference is the house convention across
`select`, `scroll_view`, and the rest — an outlier that takes the signal by value
reads as a mistake at every call site.

## 4. Warn once at `build()`

For the builder-method style, detect the misuse at construction and warn. The
rule is uniform:

> If a handler (`on_change`, `on_select`, `on_dismiss`, …) is `Some` **and** the
> activation signal is `None`, the caller almost certainly meant to interact.

Route the warning through [`warn_once!`](../../src/diagnostics.rs), never a bare
`tracing::warn!`:

```rust
pub fn build(self) -> View {
    if self.on_change.is_some() && self.hsv_signal.is_none() {
        crate::diagnostics::warn_once!(
            "color_picker::build() called with .on_change but no .bind(...) — \
             the picker renders in static mode and the handler will never fire. \
             Pass a persistent Signal<Hsv> via .bind(&hsv) to activate it."
        );
    }
    // …
}
```

`build()` runs on every reactive rebuild — a mis-wired widget inside an animating
view is reconstructed many times a second. A bare `tracing::warn!` would repeat
the same line every frame and bury the terminal. `warn_once!` guards the warning
behind a per-call-site `AtomicBool`, so each diagnostic surfaces exactly once per
process no matter how often the widget rebuilds. The dedup is per source
location, so two distinct mis-wired call sites each warn once.

A good activation warning names three things: the method the caller used
(`.on_change`), the method they forgot (`.bind`), and the consequence (static
mode, handler never fires). Match the wording of the existing overlay warnings in
`overlay/components.rs`.

## 5. Document the activation shape first

In the widget's module doc, name the activation — the state argument or the
activate method — in the first paragraph. A reader should learn the contract
before they learn the API surface, so they never reach for a handler without
knowing what turns it on.

## Where each mechanism fits

| Situation | Mechanism |
| --- | --- |
| Interactivity needs persistent state | Constructor argument (§1), with a `_static` sibling (§2) |
| State is optional, or the widget is dual-use | One `bind`-named activation method (§3) + `warn_once!` (§4) |
| Multi-step required protocol (several ordered calls) | Consider a type-state builder — but no current widget is this shape |

Type-state builders (`Widget<Static>` / `Widget<Interactive>`) are deliberately
not used for single activation gates: a phantom type parameter is disproportionate
machinery for one boolean, and it breaks runtime-conditional binding
(`if editable { b = b.bind(&sig) }` stops compiling when the branches have
different types). See `docs/completed/INTERACTIVE_WIDGET_ACTIVATION_PLAN.md`
for the full reasoning.

## Activation under AI-authored callers

A growing share of the code that calls these widgets is written by coding agents,
and that changes which guard actually catches the trap. An agent closes one loop:
generate → `cargo check` → read the diagnostic → fix. A **type error is inside
that loop; a runtime `warn_once!` is not.** A mis-wired `widget(x).on_change(h).build()`
compiles clean, the agent marks the task done, and the warning never fires in the
agent's view — it surfaces at runtime, in a frame the agent may never render, on a
`tracing` sink the harness may not surface. So for machine-written callers, the
builder-method + warn path (§3/§4) is a backstop that mostly reaches humans who
run the app, not the agents authoring the calls.

This does **not** argue for a type-state builder. It argues for putting the
invariant where `cargo check` can see it — which **state-by-construction (§1)
already does**, at a fraction of type-state's cost. `widget(state)` with a
required state argument makes the inert case a compile error, in the agent's loop,
with no generics, no `PhantomData`, and no broken conditional binding. That is the
whole point of preferring it.

Consequences for how you weigh the mechanisms:

- **State-by-construction (§1) is the target, not just the greenfield default.**
  When an existing interactive widget is next touched, prefer migrating its
  activation signal from an optional builder method into a required constructor
  argument. See
  `docs/completed/WIDGET_ACTIVATION_CONSTRUCTOR_MIGRATION_PLAN.md`.
- **`warn_once!` (§4) is an out-of-compiler-loop backstop.** Keep it for the
  dual-use case where state genuinely can't be a constructor argument, but treat
  it as the weaker guard it is — it does not participate in the feedback channel
  a coding agent reads. Do not reach for it when construction can carry the state.

## See also

- `docs/reference/UX_PATTERNS.md` — interaction models, save semantics, keyboard
  navigation, accessibility.
- `docs/reference/DESIGN_GUIDE.md` — aesthetic principles and theme usage.
- `docs/completed/INTERACTIVE_WIDGET_ACTIVATION_PLAN.md` — the design
  of record for this contract.
