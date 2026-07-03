# Toast Host (`ToastHost` / `.toasts(&host)`)

> **Status:** DESIGN — awaiting approval before implementation (the flow the
> navigation/overlay work used). Supersedes the 2026-07-03 engine-integration
> brief at this path.
>
> **Problem:** lumina-ui has a toast *card* —
> [`toast()` / `Toast` / `ToastVariant`](../src/widgets/toast.rs) with
> variants, action button, dismiss affordance, theming — but no toast
> *system*. To show a transient toast today an app hand-rolls a
> `Signal<Option<Toast>>`, wires `.on_dismiss` manually, and positions the
> card itself. Missing: a host that owns active toasts, renders them in a
> corner overlay layer, animates them in/out, and auto-dismisses on timers.
>
> **Consumers:** every lumina app, hand-written first. The concrete first
> consumer is lumina-builder's reaction codegen
> (`../lumina-builder/docs/export-reactions-codegen.md` §11, §4.6), whose
> requirements this design satisfies — with one deliberate deviation from its
> assumed call shape, noted in [Builder conformance](#builder-conformance).
>
> **Motion dependency:** enter/exit/reflow animation rides lumina's per-view
> presence primitive
> ([`PER_VIEW_PRESENCE_AND_LAYOUT_ANIMATION_PLAN.md`](../../lumina/docs/implementation_plans/PER_VIEW_PRESENCE_AND_LAYOUT_ANIMATION_PLAN.md)),
> complete on lumina's `presence-layout-animation` branch but not yet on
> `main`. Everything else here (queue, timers, render site, a11y) is
> implementable against today's lumina; do not point this repo at the
> worktree — the motion lights up when the branch merges.

---

## Decisions (the three forks, resolved)

### 1. Ownership: explicit cheap-clone handle

```rust
#[derive(Clone)]
pub struct ToastHost { inner: Rc<RefCell<ToastHostState>> }

impl ToastHost {
    pub fn new() -> Self;
    /// Enqueue a toast. Auto-dismisses after `duration`;
    /// `Duration::ZERO` ⇒ sticky (never times out; rendered dismissible).
    pub fn show(&self, toast: Toast, duration: Duration) -> ToastId;
    /// Dismiss early (no-op if already gone). All dismiss paths converge here.
    pub fn dismiss(&self, id: ToastId);
    pub fn dismiss_all(&self);
    pub fn position(&self, position: ToastPosition);  // default BottomTrailing
}
```

The handle lives in the app's state struct and clones into closures — the
same "struct of signal handles" idiom `navigation_demo` established, and
exactly what the builder's generated `UiState` wants
(`state.ui.toasts.show(..)` from inside a `fire_<event>` wrapper). Internally
`Rc<RefCell<..>>` wrapping a `Signal<Vec<ActiveToast>>` so a `show` triggers
the normal Signal-driven rebuild.

**Rejected: ambient/context-provided (fork B).** A thread-local
`toasts::show(..)` is more magic, harder for codegen to capture, and
inconsistent with how every other lumina-ui capability is reached. If ambient
ergonomics prove wanted, a `toasts::default_host()` convenience can layer on
the handle later without breaking anything — not in v1.

### 2. `show` takes the `Toast` builder, not a built `View`

The host must own the dismiss lifecycle: it forces `dismissible(true)` on
sticky toasts, routes the ✕ button and the action button into
`self.dismiss(id)`, and still fires the user's own `.on_dismiss` /
`.on_action` callbacks. That wiring happens at `build()` time, so `show`
needs the unbuilt `Toast`. One small inline addition to `toast.rs` (adjacent
gap, fixed with this work, not logged as a blocker): a `pub(crate)`
`build_hosted(on_leave: impl Fn())` that chains the host's dismissal in
front of the user callbacks — the public `build()` keeps today's manual
semantics for standalone use.

`show` returns a `ToastId` (monotonic `u64` newtype; also the presence key
string) for programmatic early dismissal — the builder ignores the return
value, hand-written apps get `host.dismiss(id)` for "replace the pending
toast" flows.

### 3. Render site: explicit `.toasts(&host)` attach, once at the root

```rust
pub trait ToastLayerExt { fn toasts(self, host: &ToastHost) -> View; }
```

PresentExt-style (`.modal` / `.sheet` / `.drawer` are the precedent), and the
single-attach shape the builder generates. Internally it registers a new
**`OverlayRegistration::ToastStack`** each build, carrying the host handle.
Not `Floating`: semantically a toast stack is not a generic drag-preview
indicator — it has a corner anchor, a z-band above presentations (a toast
must be visible over a modal), and self-managed content; a dedicated
registration variant is ~40 lines beside `Floating` and keeps
`StandardResolver`'s match exhaustive and honest (semantic placement over
physical convenience).

**Rejected: implicit render (resolver always draws the ambient host).** Ties
to fork 1's rejection; also breaks "the app chooses where" (an OS-shell style
app may want toasts inside a particular region).

## Behavior

### Stacking & positioning

- `ToastPosition`: `{Top, Bottom} × {Leading, Center, Trailing}`, default
  **BottomTrailing**. Bottom positions stack newest-at-bottom (nearest the
  edge), top positions newest-at-top — the newest toast always appears at
  the screen edge and pushes older ones inward.
- Column layout, themed spacing (`gap(8.0)` via theme token if one exists;
  no hardcoded colors anywhere — the card already themes itself).
- **Max visible 5; overflow queues.** A sixth `show` waits until a slot
  frees. Queue over drop-oldest (dropping a "file deleted — Undo" toast to
  make room for "saved" is data loss); collapse ("+3 more") is deferred —
  with keyed presence children it is cheap to add later as just another
  keyed child, and cutting it now is a whole capability cut cleanly.

### Dismiss paths (all converge on `ToastHost::dismiss`)

| Path | Wiring |
|---|---|
| Auto (timer) | per-toast `TimerHandle::schedule(key = id, duration, ‖ dismiss(id))` |
| ✕ button | `build_hosted` chains `dismiss(id)` before the user's `.on_dismiss` |
| Action button | fires the user's `.on_action`, then `dismiss(id)` (an acted-on toast is done) |
| Programmatic | `host.dismiss(id)` / `dismiss_all()` |

Early dismissal cancels the pending timer (`TimerHandle::cancel(key)`), so
timers never fire into a dead toast and never leak past the host: keys are
unique per id, and `dismiss_all` cancels the set. Mirrors how
`StandardResolver::handle_backdrop_click`/`handle_escape` converge modal
dismissal on one signal.

Deferred, cut cleanly (not stubbed): swipe-to-dismiss (wants the gesture
primitive), pause-on-hover (deadline suspension; additive later).

### Timers & idle correctness

Per-toast auto-dismiss uses the **ambient timer** — `current_timer()`, which
the app runner already wires at startup (`app.rs:1184`,
`set_timer(interaction_state().timer_handle())`), the same mechanism `Menu`
uses for hover delays. No new timing machinery. Idle correctness falls out:
`InteractionContext::tick_timers` reports pending timers as active, which
flows through `Engine::tick_animations` into `animations_active`, so the loop
keeps frames coming until the toast expires and re-idles after its exit
settles. (That holds the loop at full frame rate for the toast's lifetime; a
deadline-based `ControlFlow::WaitUntil` wake is a possible future
optimization of the *timer system*, not toast-host scope.)

Apps without the runner pass a handle explicitly:
`ToastHost::with_timer(handle)`; `show` with no timer available renders the
toast sticky and logs (graceful, never silent).

### Animation (the engine primitive; nothing host-side)

The host's stack container is one `animate_children` opt-in:

```rust
View::new()
    .key("toast-host")
    .style(Style::new().column().gap(8.0).items_end())
    .animate_children(
        ChildAnimation::slide(edge_for(position), 24.0)  // slide+fade both ways
            .spring(Transition::SNAPPY)
            .layout(true),                                // survivors FLIP into gaps
    )
    .children(/* one keyed card per active toast, key = ToastId */)
```

Everything else is engine-provided and engine-tested: a removed id
exit-animates as a ghost that outlives the rebuild (captured across the
resolver's per-frame tree swap), a re-shown id reverses mid-exit, survivors
glide into gaps, a mid-slide toast is clickable where it is drawn, a ghost is
never hittable, and reduced motion (the app sets
`ViewTree::set_motion_preference`; lumina-ui's ambient reduced-motion
preference should feed it) snaps everything. The host holds **zero**
animation state — if it ever needs animation progress, the design is wrong.

Frame-loop wiring (one line in `app.rs`, after `layout_view_tree` — ordering
is load-bearing, bounds must be final):

```rust
self.animations_active |= renderer
    .interaction_state_mut()
    .update_presence_animations(tree, dt);
```

Known nuance: text carries its local overflow clip, so toast fades take the
engine's per-quad premultiply path rather than the group-opacity flatten —
correct rendering, subtly non-CSS group semantics mid-fade; a named engine
follow-up, no host change when it lands.

### Accessibility (non-negotiable)

- The stack container gets `role(Role::Alert)`-family semantics with a
  **polite** live region; `ToastVariant::Error` announces **assertive**.
  lumina's a11y layer already models `Live::{Off, Polite, Assertive}` for
  AccessKit and `aria-live`; if `View` lacks a `live()` passthrough to the
  a11y node attributes, add it inline (small adjacent gap, same rule as
  `build_hosted`).
- Each card carries `.label(message)`; the ✕ and action buttons are the
  existing focusable `Button` widgets, so keyboard dismissal works wherever
  focus can reach the stack. Sticky toasts are always dismissible.
- Auto-dismiss duration is the app's choice; the docs recommend ≥5 s for
  toasts with actions (WCAG timing).

### Threading

`show()` is **main-thread-only** (`Signal` and `Rc` are not `Send`), stated
loudly in docs. Background work routes through the existing
`AppContext::main_thread_sender` and calls `show` from the delivered
closure — no `Send` wrapper in v1.

### Feature flag

Lives with the card: the existing `toast` feature (already in `full`), plus
the overlay module it registers into. No new flag.

## Worked example (hand-written app first)

```rust
#[derive(Clone)]
struct App {
    items: Signal<Vec<Item>>,
    toasts: ToastHost,
}

// in a handler:
.on_click({
    let app = app.clone();
    move || {
        let removed = delete_selected(&app);
        app.toasts.show(
            toast(format!("Deleted \"{}\"", removed.name))
                .variant(ToastVariant::Info)
                .action("Undo")
                .on_action({ let app = app.clone(); move || restore(&app) }),
            Duration::from_secs(5),
        );
    }
})

// once, at the root:
fn build(app: &App) -> View {
    main_content(app).toasts(&app.toasts)
}
```

### Builder conformance

The builder's §4.6 call shape is met with **one deviation**: `show` takes the
`Toast` builder, not `.build()`'s `View` (the host must own dismiss wiring;
see fork 2). The generated call drops one `.build()` — lumina-builder's
`export-reactions-codegen.md` §4.6/§11 should be updated to the landed API
(that doc explicitly defers naming/shape to lumina-ui). Everything else it
requires holds: cheap-clone handle storable in `UiState`, imperative `show`
from event closures, `Duration::ZERO` ⇒ sticky, stacking, action button
preserved (and now auto-dismissing), single root attach.

## Tests plan

- **Unit:** queue semantics (show/dismiss/dismiss_all, overflow queueing,
  sticky never expiring, timer cancel on early dismiss — assert via the
  timer's pending-request count); id/key stability and uniqueness.
- **Lifecycle:** the registration emits one keyed card per active toast;
  dismissing the middle entry removes exactly that key (stacked-lifetime
  motion itself is engine-tested; here we verify our keys and wiring).
- **Goldens:** enter and middle-dismiss frame series of the real themed card
  through the host — the with-text counterpart of lumina's quad-only
  `presence_toast_enter` / `presence_middle_dismiss_flip` goldens.
- **Idle:** sticky toast settled ⇒ `needs_frame` false; timed toast ⇒ loop
  stays awake, expires on time, re-idles after the exit completes.
- **Visual verification** via the lumina-devtools MCP server on a
  `toast_demo` example: stacking, overflow queueing, animation, auto-dismiss.

---

*Stop point: this design awaits approval before any implementation. When
implemented: tests required, fmt clean, clippy green, no
unwrap/expect/panic outside tests.*
