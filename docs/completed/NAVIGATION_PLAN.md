# Navigation & Presentation Primitives

Two runtime primitives for multi-screen apps built on lumina-ui:

1. **`NavigationStack<R>`** — a route-driven view container that renders the top
   of a navigation stack, animates push/pop transitions, and owns back behavior.
2. **Presentation** — `.sheet()` / `.drawer()` / `.fullscreen_cover()` view
   modifiers (and the existing `Modal`) that present a *view* over the current
   content with a backdrop, dismiss gesture, and spring in/out animation.

**Status: implemented (lumina-ui slice).** `NavPath`, `EntryScope`,
`NavigationStack`, the Presentation layer, the pop guard, the typed result
channel, route lifecycle hooks, navigation a11y, and backdrop / Escape /
programmatic dismissal all ship in lumina-ui (`src/nav/`, `src/overlay/`).
**Animated screen transitions now ship too:** `SlidePush`, `Fade`, and `Custom`
animate over the live screen via the lumina `ScreenTransition` primitive
(`../../lumina/docs/implementation_plans/SCREEN_TRANSITION_PLAN.md`), collapsing
to an instant swap under reduced motion — see [Animated transitions (as
built)](#animated-transitions-as-built). **Presentation exit animation now ships too:** sheets / drawers / modals
animate out, not just in (reduced motion stays instant both ways). **Still
deferred:** the interactive swipe-back gesture, which still waits on shared
engine plumbing named in that section. This
document remains the architecture record so that both hand-written lumina-ui apps
and the lumina-builder code generator target the *same* navigation runtime
instead of each hand-rolling a stack and overlay scaffolding.

### Implementation notes (decisions made while building)

- **Modal is a Presentation.** `OverlayRegistration::Modal` / `ModalRegistration`
  were removed; the `Modal` builder emits `Presentation::Modal`, so there is one
  resolver code path (§4's end state).
- **`Drawer` takes a logical `DrawerEdge`** (`Leading` / `Trailing` / `Top` /
  `Bottom`), resolved LTR-only today (`Leading → Left`); the inline axis flips
  for RTL once the engine exposes resolved direction (`RTL_SUPPORT.md`). §4's
  `Edge::Leading` sketch is realized as `DrawerEdge::Leading`.
- **`NavPath::top()` returns `Option<R>`**, not `R`, to stay panic-free for the
  degenerate empty stack (`from(vec![])`). `signal()` carries `Vec<NavEntry<R>>`
  (route + stable identity), with `routes()` for the bare route list.
- **Escape dismissal is foolproof.** `StandardResolver::handle_escape` honors
  `dismiss_on_escape` (engine primitive: `OverlayResolver::handle_escape`); the
  app runner skips a global Escape shortcut when an open overlay will consume the
  key, so app-level Escape (back / quit) and overlay dismissal compose with no
  app-side wiring.

### Animated transitions (as built)

`SlidePush` / `Fade` / `Custom` animate via lumina's `ScreenTransition`
primitive. The shipped design differs from a placeholder-and-commit-on-settle
model in one decisive way, chosen because an opaque iOS slide *always covers the
viewport* (the two screens' union spans the whole width at every progress for
parallax ≤ 1.0), so a placeholder would never be visible:

**The live screen is always rendered; the animation is a layer over it.**
`NavigationStack::build` always renders the current top as ordinary main-tree
content — so navigation works with or without a resolver installed (without one
it is simply instant). On a navigating build it *also* attaches a non-generic
`NavTransitionRegistration` carrying two type-erased screen builders (outgoing +
incoming), the mapped `ScreenTransitionStyle`, the `NavDirection`, the spring
preset, and a `completed: Signal<bool>`.
`StandardResolver::resolve_screen_transition` discovers it, builds and lays out
both screen `ViewTree`s, and emits a `lumina::ScreenTransition` that composites
them *over* the live screen for the animation's duration, then drops them.
Because the content underneath is already the destination, the hand-off needs no
placeholder and no key-matching hand-off: the live content is continuous; only
the throwaway snapshots come and go. The snapshots use dedicated component keys
(`nav-transition-in` / `-out`) so they never collide with the live screen's
per-entry component in the global registry.

**Commit semantics fire immediately.** Lifecycle (`on_appear` / `on_disappear`),
focus-on-navigate, and the `committed_top` diff state advance the moment the
navigation is observed — the live tree already shows the new top, so there is
nothing to defer to settle. (`NavTransition::None` and the initial screen take
exactly this path with no transition machinery, the regression anchor for the
old instant behavior.)

**The completion handshake.** The pending transition (`id`, `from`, `to`,
`completed`) lives in `NavPath` so it survives the rebuilds during the ~250 ms
animation. The resolver keys a `begin → keep → clear` state machine on `id`:
begin once (lay out both screens), keep while running, and on settle flip
`completed` and clear the engine slot. Flipping `completed` rebuilds the stack,
which stops emitting the registration and drops the record. A fresh `id` per
navigation gives clean interruption (mash-back / rapid push): a new id ≠ the
in-flight one, so the resolver begins a replacement and the engine drops the old
transition. The app runner ticks `ViewTree::update_screen_transition` beside the
overlay tick and force-requests the frame after a transition is begun (the screen
analog of the pending-overlay-animation check) so the spring starts.

**Reduced motion** (`reduce_motion()`, resolved once from
`lumina::MotionPreference` and overridable via `set_reduce_motion`) maps every
nav style to `None` (hard-skipping the machinery — no registration, no snapshots)
*and* collapses every Presentation entry (sheet slide-up, drawer slide-in, modal
scale/fade) to an instant appearance in `resolve_presentation` — the anchor,
backdrop, and focus trap are kept, only the motion is dropped. So the whole app
honors the setting, not just page transitions.

**Direction** follows the stack shape: if the leaving entry is still on the
stack the user drilled in (`Push`); otherwise it is a back / replace / reset
(`Pop`). `transition_for` overrides the *style* per edge; direction follows the
stack.

**Known limitations (v1):**
- *Pop renders the outgoing screen from a fresh scope.* The leaving entry's
  state scope is pruned by the time the build runs, so the outgoing snapshot on a
  pop is rebuilt from its route (transient state like scroll offset resets for
  the ~250 ms it slides out). Push is unaffected — the leaving screen is still on
  the stack with its scope intact.
- *One transition at a time.* The engine has a single screen-transition slot, so
  two nav stacks (e.g. tabs) cannot animate simultaneously; the most recent wins.
- *Fade composites over the live destination*, so a cross-fade is slightly biased
  toward the destination mid-transition — imperceptible for typical content.

**Presentation exit animation (as built).** Sheet / drawer / modal entry *and*
exit now animate. Route 1 (engine) shipped: lumina generalized its `is_closing`
exit lifecycle to resolver-driven overlays. When a resolver-owned overlay goes
undeclared, the layout reconciliation marks it closing and retains its last-built
tree — frozen, since the content closure can't re-run once dismissed — instead
of dropping it the frame it disappears; `update_overlay_animations` then plays the
layer's `exit_transition` (the entry shape reversed by default) and removes it on
settle. One change exit-animates *every* resolver overlay — sheets, drawers,
modals, dropdowns, context menus — uniformly; `on_dismiss` still fires at dismiss
start. Reduced motion stays instant in *both* directions: `resolve_presentation`
configures the layer spring as `INSTANT` so entry and exit snap (a bare identity
transform would otherwise leave a reduced-motion dismiss fully visible, then
popping out a beat later). Engine design: lumina
`docs/implementation_plans/OVERLAY_EXIT_ANIMATION_PLAN.md`.

**Deferred — Interactive swipe-back** (and sheet / drawer swipe-to-dismiss) drive
the shared progress spring from a drag; both wait on one gesture→spring input
primitive in the engine (`SCREEN_TRANSITION_PLAN.md` Phase 4): an interactive
mode that starts a transition paused at progress 0, sets progress from the drag
delta, and on release hands off to the spring with the drag's velocity to
complete or cancel. **Interaction with commit timing:** a cancellable back-swipe
needs a *tentative* commit. Model B commits immediately — correct for
button / programmatic navigation, but wrong for a gesture that may rebound. The
interactive path will have to commit on release (and roll back on cancel),
coexisting with the instant-commit path for discrete navigation. (This is the one
place Model A's commit-on-settle would have generalized for free; the trade was
deliberate — instant commit keeps the common path simple and fail-safe.)

---

## 1. Why these exist

lumina-ui ships a complete widget set and an overlay system (`Modal`, `Tooltip`,
`Dropdown`, `ContextMenu`, resolved by `StandardResolver`). What it does **not**
ship is any notion of *application navigation*: moving between whole screens,
keeping a back stack, and presenting one screen over another as a sheet or
drawer. Every app that needs more than one screen currently reinvents this:

```rust
// What every multi-screen lumina-ui app writes today.
enum Route { Home, Detail(ItemId), Settings }
struct AppState { route: Route /* …no history, no transitions… */ }
fn view(s: &AppState) -> View {
    match s.route {
        Route::Home => home_view(s),
        Route::Detail(id) => detail_view(s, id),
        Route::Settings => settings_view(s),
    }
}
// update(): Msg::Open(id) => s.route = Route::Detail(id)
```

This works for a flat tab-style app but gives you nothing that makes a screen
*feel* like a screen: no back stack, no slide transition, no modal/sheet
presentation with a dimmed backdrop and swipe-to-dismiss. Those behaviors are
general-purpose — every app needs the same ones — and they are **runtime**
behaviors, not authoring conveniences. They belong in the toolkit.

This is also a hard requirement for lumina-builder. The builder's export
(`docs/implementation_plans/IMPLEMENTATION_PLAN.md` §1.5, §1.14) would otherwise have to *generate* a
bespoke `ZStack` + backdrop + spring-transition + swipe-gesture implementation
inline in every exported `ui.rs`. That is exactly the "workaround instead of
missing primitive" failure the builder's CLAUDE.md warns against: if the builder
must hand-roll navigation in generated code, the hand-coder must hand-roll the
identical thing. Put it in lumina-ui once; the builder emits calls to it.

### Prior art and the universal split

Every framework that has a runtime makes navigation a framework primitive and
treats a "screen" as just a view:

| Framework | Stack primitive | Presentation |
|-----------|-----------------|--------------|
| SwiftUI | `NavigationStack` + `NavigationPath` | `.sheet`, `.fullScreenCover`, `.popover` |
| Flutter | `Navigator` / `Route` | `showModalBottomSheet`, `Drawer`, `showDialog` |
| React Native | `react-navigation` stack | modal / drawer / bottom-sheet navigators |
| UIKit | `UINavigationController` | `present(_:)`, `UISheetPresentationController` |

The "screen/page/scene" is an *authoring* concept; the stack and presentation
are *runtime* primitives; code-generating builders (FlutterFlow, Interface
Builder) emit calls into those primitives rather than synthesizing their own.
lumina follows the same split: **`Screen` stays in the builder; `NavigationStack`
and Presentation live here.** `NavigationStack` is the SwiftUI analog, deliberately.

---

## 2. What already exists to build on

The design reuses existing infrastructure rather than introducing a parallel
system:

- **Overlay system** (`src/overlay/`). `OverlayRegistration` is attached to a
  view via `View::user_data()` and discovered by `StandardResolver` during
  layout. `Modal`/`Dropdown`/`Tooltip` are builders that produce a trigger view
  carrying a registration. Presentation adds **one new variant**,
  `OverlayRegistration::Presentation`, resolved the same way — no new resolver,
  no new lifecycle path.
- **`OverlayLayer`** (`lumina::layout::overlay`) already carries
  `entry_transition` / `exit_transition` (`OverlayTransition`) and an optional
  `Backdrop`. Sheets/drawers slide; modals fade+scale — all expressible as
  overlay-layer transitions that already animate independently of the main tree.
- **`Transition`** (`lumina::api::transition`) — spring presets `INSTANT`,
  `SNAPPY`, `SMOOTH`, `BOUNCY`, backed by `Spring1D`. Navigation and
  presentation animations use these; no new animation machinery.
- **`ModalBackdrop`** (`Scrim` / `Blur` / `None`) and **`Edge`**
  (`Top`/`Bottom`/`Left`/`Right`) already exist and are reused verbatim.
- **`Signal<T>`** — the reactive cell every other overlay binds to. Navigation
  binds a `Signal<Vec<R>>`; presentation binds a `Signal<bool>`, exactly like
  `Modal::new(&visible)`.

---

## 3. `NavigationStack<R>`

### Model

A navigation stack is a reactive list of **entries** where `R` is the app's route
type (`R: Clone + PartialEq + 'static`). The last entry is the visible screen; the
rest are the back history. Each entry has a stable identity and its own state
scope (see *Per-entry state*), so the same route pushed twice is two distinct
entries. We wrap it in a small `NavPath<R>` handle so push/pop are named
operations the stack can observe and animate, rather than opaque `Vec` mutations:

```rust
/// A reactive navigation history. The last entry is the visible route.
#[derive(Clone)]
pub struct NavPath<R> { /* Signal<Vec<NavEntry<R>>>; see Per-entry state */ }

impl<R: Clone + PartialEq + 'static> NavPath<R> {
    pub fn new(root: R) -> Self;            // stack = [root]
    pub fn from(stack: Vec<R>) -> Self;     // non-empty; the deep-link entry point

    // --- stack mutation (each routes through the pop guard; see Back affordance) ---
    pub fn push(&self, route: R);                  // drill in    → push transition
    pub fn pop(&self) -> Option<R>;                // back         → pop transition
    pub fn pop_to_root(&self);                     // unwind to the first entry
    pub fn pop_to(&self, route: &R);               // pop until `route` is top (no-op if absent)
    pub fn pop_to_where(&self, pred: impl Fn(&R) -> bool); // pop until a predicate matches
    pub fn replace_top(&self, route: R);           // swap current, no history growth
    pub fn set_root(&self, route: R);              // reset stack to [route]

    // --- typed result channel (return a value to the pusher; see Per-entry state) ---
    pub fn push_for_result<T: 'static>(&self, route: R, on_result: impl Fn(T) + 'static);
    pub fn pop_with<T: 'static>(&self, result: T) -> Option<R>;

    // --- queries / observation ---
    pub fn top(&self) -> R;
    pub fn depth(&self) -> usize;
    pub fn can_pop(&self) -> bool;          // depth > 1
    pub fn signal(&self) -> &Signal<Vec<R>>; // observe / serialize the route stack
}
```

`replace_top` vs `push` is the load-bearing distinction the flat `route: R` model
can't express: drilling into a detail *pushes* (gains a back button); an in-place
swap *replaces*; resetting the history *sets root*. `pop_to`/`pop_to_where` are the
multi-level unwind (UIKit `popToViewController`, RN `popTo`, Flutter `popUntil`,
Jetpack `popUpTo`). The builder's `NavigateTo` authoring action maps onto exactly
these (see §1.5 rewrite).

> **No magic `navigate`.** We deliberately omit a React-Navigation-style
> `navigate(route)` that pops-to-existing-or-pushes. React Navigation 7 itself
> removed that ambiguity, splitting it into explicit `push` + `popTo` — we start
> there. `pop_to` covers the "go back to an existing screen" case unambiguously.

> **Tabs are N stacks, not `set_root`.** A tab bar with independent per-tab back
> histories is *one `NavPath` per tab*, with the visible stack chosen by the tab
> selection — not `set_root` on a shared path (which would discard the other tabs'
> history). `set_root` is for resetting a *single* flow (e.g. log out → reset to a
> login route). This mirrors go_router's `StatefulShellRoute` and a
> `UITabBarController` of `UINavigationController`s.

### Per-entry state & restoration

Every other toolkit preserves a back-stack screen's transient state — scroll
offset, half-typed input — when you return to it (UIKit retains the controller,
SwiftUI keys `@State` to view identity, Jetpack scopes a `SavedStateHandle` to the
back-stack entry). `NavigationStack` rebuilds the destination from its route on
return, so it needs the same guarantee or that state is silently lost.

Each `NavEntry` therefore owns a **state scope**: a store of the screen's signals,
keyed to the entry's stable identity. While the entry is on the stack the scope
persists across rebuilds; when the entry is popped the scope is dropped (bounded —
no perpetual cost). A screen reads scoped state inside its `destination` closure:

```rust
.destination(|route, scope: &EntryScope| match route {
    Route::Compose => {
        let draft = scope.state("draft", String::new);  // survives back; gone on pop
        compose_view(&draft)
    }
    // …
})
```

This scope is the substrate for two features:

- **Result channel.** `push_for_result(route, on_result)` registers a type-erased
  result callback against the *pushing* entry. The child calls `pop_with(value)`,
  which writes `value` into the previous entry's scope under the result slot and
  fires `on_result` (downcast to `T`; a type mismatch is a debug assertion,
  dropped-with-warning in release — never a panic). This is exactly the Flutter
  `pop(result)` / Jetpack `savedStateHandle["key"] = value` pattern.
- **State restoration.** When `R: Serialize` and the scoped state is serializable,
  the whole `NavPath` (routes + per-entry state) serializes via `signal()`, and
  `from(..)` restores it — surviving process death, like SwiftUI `SceneStorage`
  and Jetpack `SavedStateHandle`. Parsing a deep link into the initial `Vec<R>`
  uses the same `from(..)` entry point; the route↔URL mapping itself stays in the
  app/builder (see Boundary).

The entry-scoped store is the one new lumina-ui state primitive this requires; it
builds on component-local state (`component()`), keyed to the entry identity
rather than the view path.

### View builder

```rust
let nav = NavPath::new(Route::Home);

NavigationStack::new(&nav)
    .destination(|route: &Route| match route {
        Route::Home          => home_view(),
        Route::Detail(id)    => detail_view(*id),
        Route::Settings      => settings_view(),
    })
    .transition(NavTransition::SlidePush)   // default; or Fade / None
    .build()
```

`NavigationStack` renders the **top** route's view as the live main-tree content.
On a push it animates the incoming view in and the outgoing view out per
`NavTransition`; on a pop it reverses. Because only the top is interactive, the
outgoing view is rendered into a transient layer for the duration of the
animation only (reusing the same independent-tree mechanism `OverlayLayer` uses),
then dropped — no perpetual offscreen cost.

```rust
pub struct NavigationStack<R> { /* … */ }

impl<R: Clone + PartialEq + 'static> NavigationStack<R> {
    pub fn new(path: &NavPath<R>) -> Self;
    pub fn destination<F: Fn(&R, &EntryScope) -> View + 'static>(self, f: F) -> Self;

    // transitions
    pub fn transition(self, t: NavTransition) -> Self;   // default SlidePush
    pub fn transition_for<F: Fn(&R, &R) -> NavTransition + 'static>(self, f: F) -> Self;

    // pop guard — catches every pop source (back button, system back, swipe, pop())
    pub fn block_pop(self, blocked: &Signal<bool>) -> Self;
    pub fn on_pop_blocked<F: Fn(PopAttempt) + 'static>(self, f: F) -> Self;

    // route lifecycle
    pub fn on_appear<F: Fn(&R) + 'static>(self, f: F) -> Self;
    pub fn on_disappear<F: Fn(&R) + 'static>(self, f: F) -> Self;

    pub fn build(self) -> View;
}

/// How a screen change animates. Backed by `Transition` springs and the lumina
/// `ScreenTransition` primitive (lumina `docs/implementation_plans/SCREEN_TRANSITION_PLAN.md`),
/// composited over the live screen. Reduced motion collapses every variant to an
/// instant swap.
#[derive(Clone)]
pub enum NavTransition {
    SlidePush,                 // incoming slides from trailing edge, outgoing parallax-out (iOS)
    Fade,                      // cross-fade (lateral / tab-style)
    None,                      // instant swap
    Custom(NavTransitionSpec), // app-defined slide/scale/fade curves per role
}
```

`transition_for(from, to)` lets the app pick per-edge animations (e.g. slide for
drill-down, fade for a lateral move). `NavTransition::Custom` is the escape hatch
for fully app-defined transitions (UIKit/Flutter parity); it maps to the lumina
`ScreenTransition` primitive's parameterized spec.

### Back affordance & pop guard

`NavigationStack` does **not** inject a navigation bar or a back chevron — chrome
is the app's (or the builder's) design decision, and lumina-ui has no opinion
about title bars. Instead it exposes the mechanism:

- A `back()` helper on `NavPath` (`pop`) the app wires to its own button.
- `system_back()` for hardware/system back, popping through the guard when
  `can_pop()`. On desktop this is **automatic**: the runner routes Escape and
  the mouse back button through the central back dispatcher (`dispatch_back`,
  `src/back.rs`) — topmost open overlay first, then registered back scopes
  innermost-first. `NavigationStack` registers its scope as a tree-resident
  `BackHandlerRegistration`, so back reaches the stack with zero app wiring
  and an app Escape shortcut still wins (it runs before the dispatcher).
  Browser back (popstate ↔ history sync) and the Android hardware back
  callback are the remaining platform entry points; each lands as a small
  emitter that calls the same dispatcher.
- The **interactive back gesture** (edge-swipe that tracks the finger) drives the
  same `ScreenTransition` spring directly — shared plumbing with the Presentation
  swipe-to-dismiss (lumina `SCREEN_TRANSITION_PLAN.md`, Phase 4).

**Pop guard.** Every pop — `back()`, programmatic `pop()`, system back, and the
swipe gesture — routes through one guard, so "Discard unsaved changes?" works
uniformly. (The footgun everywhere else: a guard that only catches the back
*button* is silently bypassed by the swipe and by system back.) When
`block_pop(&signal)` is `true`, the pop is **prevented** and `on_pop_blocked`
fires with the attempt's source; the app shows a confirm sheet (Presentation
layer) and, on confirm, calls `attempt.proceed()` (or clears the flag and
re-pops). This is the Flutter `PopScope` (`canPop` + `onPopInvokedWithResult`) /
React Navigation `beforeRemove` model, expressed reactively — no async UI needed.

**Accessibility.** On every committed navigation, focus moves to the incoming
screen's first focusable and a screen-change announcement is emitted; the `back()`
affordance carries `Role::Button` and a localized "Back" label. (Completion
criterion, per the project's a11y rules.)

This mirrors SwiftUI, where `NavigationStack` owns the stack, transitions, and
back behavior, but the visible bar/back button is composed by the caller.

---

## 4. Presentation (`sheet` / `drawer` / `fullscreen_cover` / modal)

Presentation layers a *view* over the current content. It is the same
overlay-layer mechanism as `Modal`, generalized to four presentation styles with
the right backdrop, anchor, entry/exit transition, and dismiss gesture for each.

### The `Presentation` enum

```rust
#[derive(Clone)]
pub enum Presentation {
    /// Centered card with backdrop. (The existing `Modal` is this style.)
    Modal { max_width: Option<f32>, max_height: Option<f32> },

    /// Bottom-anchored card that slides up to a detent height.
    Sheet { detents: Vec<Detent>, initial: usize, grabber: bool },

    /// Edge-anchored panel that slides in from `edge`.
    Drawer { edge: Edge, size: f32 },

    /// Fills the viewport over a translucent backdrop. Explicit dismiss only.
    Fullscreen,
}

/// A rest position for a sheet, as a fraction of viewport height or a pixel height.
#[derive(Clone, Copy)]
pub enum Detent { Fraction(f32), Height(f32), /* Medium = Fraction(0.5), Large = Fraction(0.92) helpers */ }
```

Each style maps to an `OverlayLayer` configuration that already exists:

| Style | Anchor | Default backdrop | Entry transition | Default dismiss gesture |
|-------|--------|------------------|------------------|-------------------------|
| Modal | center | `Scrim(0.5)` | fade + scale (SNAPPY) | backdrop tap, Escape |
| Sheet | bottom | `Scrim(0.4)` | slide-up (SMOOTH) | swipe-down, backdrop tap |
| Drawer | edge | `Scrim(0.4)` | slide-from-edge (SMOOTH) | swipe-to-edge, backdrop tap |
| Fullscreen | fill | `Scrim(0.2)`/`Blur` | fade (SMOOTH) | explicit only (`dismiss`) |

### Builder and modifier sugar

A `Presented` builder parallels `Modal` exactly — binds a `Signal<bool>`, takes a
content closure, carries a `Presentation`:

```rust
let show_filters = Signal::new(false);

Presented::new(&show_filters)
    .presentation(Presentation::Sheet {
        detents: vec![Detent::Fraction(0.5), Detent::Fraction(0.92)],
        initial: 0,
        grabber: true,
    })
    .backdrop(ModalBackdrop::scrim(Color::BLACK.with_alpha(0.4)))
    .dismiss_on_backdrop(true)
    .on_dismiss(|_reason| { /* … */ })
    .content(|| filter_panel())
    .build()   // headless: controlled entirely by the signal
```

For the common cases, `View` gains modifier methods (sugar over `Presented`),
matching SwiftUI's `.sheet`/`.fullScreenCover`:

```rust
content
    .sheet(&show_filters,          |_| filter_panel())
    .drawer(Edge::Leading, &menu_open, |_| nav_menu())
    .fullscreen_cover(&onboarding, |_| onboarding_flow())
    .modal(&show_about,            |_| about_card())   // alias for the centered case
```

Each returns the receiver with an `OverlayRegistration::Presentation` attached
via `user_data` — identical plumbing to `Modal::build`. `Modal` stays as the
ergonomic centered-case builder; internally it becomes
`Presentation::Modal`, so there is one presentation code path, not two.

### Registration & resolver

Add one variant and resolve it alongside the others — no new resolver:

```rust
pub enum OverlayRegistration {
    Modal(ModalRegistration),
    Tooltip(TooltipRegistration),
    Dropdown(DropdownRegistration),
    ContextMenu(ContextMenuRegistration),
    Floating(FloatingRegistration),
    Presentation(PresentationRegistration),   // NEW
}

#[derive(Clone)]
pub struct PresentationRegistration {
    pub visible: Signal<bool>,
    pub content: Arc<dyn Fn() -> View>,
    pub presentation: Presentation,
    pub backdrop: ModalBackdrop,
    pub dismiss_on_backdrop: bool,
    pub trap_focus: bool,
    pub on_dismiss: Option<Arc<dyn Fn(UserDismissReason)>>,
}
```

`StandardResolver` builds the `OverlayLayer` for a presentation: positions the
content per anchor, sets the per-style entry/exit `OverlayTransition`, installs
the backdrop, and (for Sheet/Drawer) attaches the swipe-to-dismiss gesture that
drives the layer's transition spring directly so the panel tracks the finger.
Stacking already works — overlays order by insertion (`z_index`), so a
confirmation modal over a settings sheet is free.

---

## 5. Composing the two

A real app uses both: a `NavigationStack` for page-to-page history, presentations
for modals/sheets/drawers over the current page. They are independent — a sheet
presented over a `Detail` screen stays up while you would (if you let it)
navigate underneath, exactly like iOS. The builder composes them in its exported
`view()` (see §1.5/§1.14 rewrite): the stack renders the page; presentations from
the overlay stack layer on top.

```rust
fn view(state: &AppState) -> View {
    NavigationStack::new(&state.nav)
        .destination(|r| route_view(state, r))
        .build()
        .sheet(&state.show_filters, |_| filter_panel(state))
        .drawer(Edge::Leading, &state.menu_open, |_| nav_menu(state))
}
```

---

## 6. Feature parity

The target is parity with the established navigation runtimes — SwiftUI
`NavigationStack`, UIKit `UINavigationController`, Flutter `go_router`, React
Navigation 7, and Jetpack Navigation Compose. ✅ covered · 🟡 covered with a noted
nuance · ⬜ deliberate non-goal.

| Capability | Competitors | Lumina |
|---|---|---|
| Push / pop / pop-to-root | All | ✅ `push` / `pop` / `pop_to_root` |
| Pop to a specific route | UIKit, RN, Flutter, Jetpack | ✅ `pop_to` / `pop_to_where` |
| Replace top / reset stack | All | ✅ `replace_top` / `set_root` / `from` |
| Type-safe value routes | SwiftUI, Jetpack 2.8 | ✅ `R` enum (data in variants) |
| Pass data into a destination | All | ✅ carried in the route variant |
| Return a result to the previous screen | Flutter, Jetpack, RN | ✅ `push_for_result` / `pop_with` |
| Back-stack screen state retained on return | UIKit, SwiftUI, Jetpack, Flutter, RN | ✅ per-entry state scope |
| State restoration (process death) | SwiftUI, Jetpack, go_router | 🟡 `signal()` / `routes()` expose the stack; route + per-entry-state serialization is app/builder |
| Navigation guard (confirm / block leave) | RN, RR/TanStack, Flutter, Angular | ✅ `block_pop` + `on_pop_blocked`, all sources |
| System / hardware back | Android, SwiftUI, Flutter | 🟢 auto on desktop: Escape / mouse back → back dispatcher → overlay dismiss, then `system_back()` through the guard; browser & Android emitters pending |
| Built-in slide / fade transitions | All | ✅ `SlidePush` / `Fade` animate via `ScreenTransition`; instant under reduced motion |
| Fully custom transitions | UIKit, Flutter | ✅ `NavTransition::Custom` → `ScreenTransitionStyle::Custom` |
| Interactive swipe-back gesture | UIKit, RN, Flutter, SwiftUI | 🟡 `ScreenTransition` Phase 4 (shared gesture→spring primitive) |
| Per-route lifecycle (appear / disappear) | SwiftUI, RN, Flutter | ✅ `on_appear` / `on_disappear` |
| Tabs with independent back stacks | go_router, RN, SwiftUI, UIKit | ✅ one `NavPath` per tab |
| Nested stack within a screen | All | ✅ composes (returns `View`) |
| Deep link → arbitrary stack | All | 🟡 `from(Vec<R>)`; URL↔route mapping is app/builder |
| Focus / announce on navigate | UIKit, SwiftUI, Android | ✅ a11y completion criterion |
| Sheets / drawers / fullscreen / modal | SwiftUI `.sheet`/`.fullScreenCover`, Flutter, RN | ✅ Presentation layer (§4) |
| Modals as back-stack entries | Flutter, RN | ⬜ Presentation is a separate layer (SwiftUI model) |
| Navigation bar / title / back chevron | All provide | ⬜ app/builder chrome |
| `navigate()` pop-to-existing-or-push | RN ≤6, go_router `go` | ⬜ omitted — RN 7 split this into `push` + `popTo` |

The three ⬜ rows are intentional. A separate Presentation layer (rather than
modals-as-routes) matches SwiftUI and keeps the back stack purely about pages;
chrome is a design decision the toolkit shouldn't dictate; and the magic
`navigate()` was a documented footgun that React Navigation 7 itself removed.

---

## 7. Test surface

- **`NavPath`** — push/pop/replace_top/set_root/pop_to_root/pop_to/pop_to_where
  mutate the stack correctly; `pop()` on a depth-1 stack is a no-op returning
  `None`; `can_pop()` tracks depth; `pop_to`/`pop_to_where` no-op when nothing
  matches; `from(vec![])` is rejected (debug assert; falls back to a
  caller-supplied root in release — never an empty stack).
- **Per-entry state** — a screen's scoped state survives a push-then-pop round
  trip; pushing the same route twice yields two independent scopes; a popped
  entry's scope is dropped; with `R: Serialize`, `signal()`→serialize→`from()`
  round-trips routes + state.
- **Result channel** — `push_for_result` + `pop_with(value)` delivers `value` to
  the pusher's callback; a `pop_with` of the wrong type is a debug assert /
  release no-op (never panics); a plain `pop()` delivers no result.
- **Pop guard** — with `block_pop` true, every source (back(), pop(), system
  back, swipe) is prevented and fires `on_pop_blocked`; `attempt.proceed()`
  performs the pop; clearing the flag re-enables popping.
- **`NavigationStack`** — `build()` renders the top route's view; changing the
  bound signal swaps content; `destination` is invoked with the top route +
  scope; `transition_for` receives `(from, to)` on a change; `on_appear` /
  `on_disappear` fire for the entering/leaving routes; focus moves to the
  incoming screen on commit.
- **Presentation** — each `Presentation` style produces the expected
  `OverlayLayer` (anchor, backdrop, transition); `dismiss_on_backdrop` gates the
  backdrop-tap dismiss; `on_dismiss` fires with the right `UserDismissReason`;
  headless (no trigger) presentation shows purely from the signal; swipe past a
  drawer/sheet threshold dismisses, short swipe springs back.
- **Composition** — a presentation over a navigation stack does not interfere
  with stack transitions; stacked presentations order correctly.
- **Graceful degradation** — like the other overlay builders: missing content
  returns the receiver unchanged and logs a warning; never panics.

---

## 8. Boundary: what stays in lumina-builder

To keep the split explicit (it is the whole reason this doc exists):

**lumina-ui owns** — `NavPath`, `NavigationStack`, `NavTransition` (incl.
`Custom`), `pop_to`/`pop_to_where`, the per-entry state scope + typed result
channel, the pop guard, route lifecycle hooks, navigation a11y (focus + announce),
`Presentation`, `Presented`, the `.sheet/.drawer/.fullscreen_cover/.modal`
modifiers, `PresentationRegistration`, and all transition/backdrop/gesture
runtime behavior.

**lumina (engine) provides** — the `ScreenTransition` primitive that powers
`SlidePush`, `Fade`, and `Custom` (merged; lumina
`docs/implementation_plans/SCREEN_TRANSITION_PLAN.md`) and — still proposed — the
interactive back gesture's shared gesture→spring input plus the queryable layout
direction the slide's trailing edge resolves from (`docs/RTL_SUPPORT.md`; LTR
`trailing_sign = +1.0` today). The `OverlayResolver::handle_escape` hook (merged)
powers keyboard dismissal, which `StandardResolver` consumes. `None` needs no
engine change.

**lumina-builder owns** — the `Screen` struct and `Vec<Screen>` description
format, the screen-list UI, start-screen designation, `NavigateTo` /
`PresentOverlay` / `DismissOverlay` as authoring event actions, design-time
canvas compositing, and the codegen that *emits calls* into the primitives above.
The builder generates a `Route`/`Screen` enum and an `AppState` holding a
`NavPath<Screen>` + per-presentation `Signal<bool>`s; it never generates a stack
or overlay implementation. Deep-link URL↔route parsing and the state-persistence
policy (when to serialize/restore the `NavPath`) are likewise app/builder
concerns — lumina-ui provides only the `from(..)` entry point and `signal()` for
serialization.
</content>
</invoke>
