# Toast Host (`toasts::show` / animated corner stack)

> **Status:** PLANNED (2026-07-03). Downstream reader of lumina's
> [`PER_VIEW_PRESENCE_AND_LAYOUT_ANIMATION_PLAN.md`](../../lumina/docs/implementation_plans/PER_VIEW_PRESENCE_AND_LAYOUT_ANIMATION_PLAN.md)
> — the engine primitive this host conforms to. **Blocked on that branch
> merging:** the presence API is complete on lumina's
> `presence-layout-animation` worktree branch (all phases, GPU-verified,
> golden-gated) but not yet on `main`. Do not point this repo's `Cargo.toml`
> at the worktree; wait for the merge.
>
> **Problem:** lumina-ui has a [`Toast`](../src/widgets/toast.rs) *card*
> builder (variants, action button, dismiss affordance) but nothing that
> *hosts* toasts: no global show/dismiss API, no corner stack, no auto-dismiss
> timing, and no motion. The motion is the hard part — enter slide+fade, exit
> that outlives the toast's removal from the tree, and survivors gliding into
> the gap — and it is now entirely the engine's job.

---

## What the engine provides (contract)

The presence primitive makes the host almost declarative. The host opts in
with `animate_children`; the engine reconciles keyed children across rebuilds
into enter / exit / move / re-enter and springs each toward identity:

```rust
View::new()
    .key("toast-host")
    .style(Style::new().column().gap(8.0).items_end())
    .animate_children(
        ChildAnimation::slide(Edge::Right, 24.0) // slide+fade both ways
            .spring(Transition::SNAPPY)
            .layout(true),                        // survivors FLIP into gaps
    )
    .children(/* one keyed toast card per live ToastId */)
```

Facts the host design leans on (all as-built and tested engine-side):

- **Identity is the key.** A stable `ToastId` string key per card is the
  entire lifecycle contract. A key that disappears from the rebuilt tree exit-
  animates as a frozen "ghost"; a key that returns mid-exit reverses from
  wherever its exit had reached.
- **The resolver flow needs nothing special.** `StandardResolver` rebuilds
  overlay content into a fresh `ViewTree` every resolve; the engine captures
  exits across `set_overlay`'s tree swap and migrates in-flight ghosts, and
  per-key springs live in the shared `InteractionContext`, which already
  survives those rebuilds. The host is not overlay-aware.
- **Reduced motion is not the host's concern.** The app sets
  `ViewTree::set_motion_preference` (propagated to overlay trees); under
  `Reduce` the engine makes enters appear in place, exits snap without
  ghosts, and moves reflow without gliding.
- **One new per-frame call** drives everything (see frame loop below).

## Architecture

Three pieces, smallest-first:

### 1. `ToastCenter` — global queue (`src/toast_center.rs`)

Signal-backed so a mutation triggers the normal rebuild path:

```rust
pub struct ToastId(u64);                      // monotonic; the presence key

toasts::show(toast("Saved").variant(ToastVariant::Success)) -> ToastId;
toasts::show_for(builder, Duration)           // explicit duration
toasts::dismiss(id);                          // early dismissal
toasts::dismiss_all();
```

Thread-local center (same pattern as the overlay registration registry,
`overlay/registration.rs:15`), holding `Signal<Vec<ToastEntry>>` where
`ToastEntry = { id, builder: Arc<dyn Fn() -> View>, deadline: Option<Instant>,
sticky: bool }`. `show` pushes and returns the id; expiry/dismiss remove the
entry — removal *is* the exit animation, via presence.

### 2. Host registration — a `Floating` overlay

The stack lives in an overlay so it renders above modals and main-tree text.
`OverlayRegistration::Floating` is already the right shape: no backdrop, does
not block pointer events, content rendered as-is. The host registers once
(app-level, or implicitly on first `show`) with a content builder that reads
the center's signal and emits the `animate_children` column above, one keyed
`Toast::build()` card per entry, anchored to a corner (default
trailing-bottom, configurable).

Toast cards keep their interactivity for free: presence hit-testing follows
the rendered position (a mid-slide toast is clickable where it is drawn), and
a ghost is never hit — a dismissed toast stops responding the instant its id
leaves the queue.

### 3. Frame-loop wiring (`src/app.rs`)

Two additions, both tiny:

- **Drive presence.** After `renderer.layout_view_tree(tree, w, h)`
  (`app.rs:1663`) — ordering is load-bearing; bounds must be final:

  ```rust
  self.animations_active |= renderer
      .interaction_state_mut()
      .update_presence_animations(tree, dt);
  ```

  Its return joins `update_overlay_animations` / `update_screen_transition`
  in the redraw decision, so the loop keeps drawing while toasts animate and
  idles when the last ghost drops. (`Renderer::layout_view_tree` already
  auto-reconciles, so a rebuild that starts an animation forces the next
  frame even before this tick runs.)

- **Stay awake for auto-dismiss.** Tracked here, not in the engine plan: a
  10-second toast on an otherwise idle app must still expire on time. The
  existing `intervals` / `fire_due_intervals` machinery (`app.rs`) is
  periodic; toast deadlines are one-shot. Add a deadline wake: the center
  exposes `next_deadline() -> Option<Instant>`, and the idle decision arms a
  timer (or `ControlFlow::WaitUntil`) for the earliest one. On firing, the
  center drops expired entries through its signal → rebuild → exit
  animations. Hover-to-pause (deadline suspended while the pointer is over
  the stack) extends deadlines rather than fighting the wake.

## Non-goals

- **No host-side animation state.** No opacity springs, no slide math, no
  ghost bookkeeping — if the host ever needs to know animation progress, the
  design is wrong; use the engine primitive.
- **No stacking-limit collapse** ("+3 more") in v1. The presence primitive
  makes it cheap later (the collapsed summary is just another keyed child).
- **No `ExitMode::Collapse`** (slot shrinking before removal) — reserved
  engine-side, deferred there.

## Known caveats

- **Toast fades are per-quad, not group-opacity, for now.** Text always
  carries its local overflow clip, and the engine's fade flattener routes
  clip-carrying content to the per-quad premultiply path. Rendering is
  correct and the difference is subtle (background bleeds slightly through
  glyphs mid-fade instead of the card fading as one surface); the group
  flatten for text is a named engine follow-up and requires no host changes
  when it lands.
- **Toast cards must stay cacheable** (they are: plain keyed Views). Exit
  ghosts freeze from the scene-fragment cache; a never-rendered or uncacheable
  card would snap out instead of animating (engine logs it).

## Tests plan

- **Unit (no GPU):** center semantics — show/dismiss/expiry ordering, sticky
  entries surviving expiry sweeps, deadline computation with hover-pause.
- **Lifecycle:** host content builder emits stable keys; dismissing the
  middle entry removes exactly one key (the engine's stacked-lifetime
  behavior is engine-tested; here we only verify our keys are stable and
  unique).
- **Goldens:** one enter + one middle-dismiss frame series of the real themed
  toast card through the host, mirroring lumina's quad-only
  `presence_toast_enter` / `presence_middle_dismiss_flip` goldens but with
  real content (this repo's goldens already accept text).
- **Idle correctness:** with one sticky toast settled, `needs_frame` reads
  false; posting a timed toast arms the deadline wake and the loop re-idles
  after its exit completes.
