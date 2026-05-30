# Navigation & Presentation Primitives

Two runtime primitives for multi-screen apps built on lumina-ui:

1. **`NavigationStack<R>`** — a route-driven view container that renders the top
   of a navigation stack, animates push/pop transitions, and owns back behavior.
2. **Presentation** — `.sheet()` / `.drawer()` / `.fullscreen_cover()` view
   modifiers (and the existing `Modal`) that present a *view* over the current
   content with a backdrop, dismiss gesture, and spring in/out animation.

**Status: design.** Nothing here is implemented yet. This document is the
architecture record so that both hand-written lumina-ui apps and the
lumina-builder code generator target the *same* navigation runtime instead of
each hand-rolling a stack and overlay scaffolding.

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
(`docs/IMPLEMENTATION_PLAN.md` §1.5, §1.14) would otherwise have to *generate* a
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

A navigation stack is a `Signal<Vec<R>>` where `R` is the app's route type
(`R: Clone + PartialEq + 'static`). The last element is the visible screen; the
rest are the back history. We wrap the signal in a small `NavPath<R>` handle so
push/pop are named operations that the stack can observe and animate, rather than
opaque `Vec` mutations:

```rust
/// A reactive navigation history. The last entry is the visible route.
#[derive(Clone)]
pub struct NavPath<R> { stack: Signal<Vec<R>> }

impl<R: Clone + PartialEq + 'static> NavPath<R> {
    pub fn new(root: R) -> Self;            // stack = [root]
    pub fn from(stack: Vec<R>) -> Self;     // must be non-empty

    pub fn push(&self, route: R);           // drill in   → push transition
    pub fn pop(&self) -> Option<R>;         // back        → pop transition
    pub fn pop_to_root(&self);              // unwind to the first entry
    pub fn replace_top(&self, route: R);    // swap current, no history growth
    pub fn set_root(&self, route: R);       // reset stack to [route] (tab switch)

    pub fn top(&self) -> R;
    pub fn depth(&self) -> usize;
    pub fn can_pop(&self) -> bool;          // depth > 1
    pub fn signal(&self) -> &Signal<Vec<R>>;
}
```

`replace_top` vs `push` is the load-bearing distinction the flat `route: R` model
can't express: drilling into a detail *pushes* (gains a back button); switching a
tab *sets root* (no back); an in-place swap *replaces*. The builder's
`NavigateTo` authoring action maps onto exactly these (see §1.5 rewrite).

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
    pub fn destination<F: Fn(&R) -> View + 'static>(self, f: F) -> Self;
    pub fn transition(self, t: NavTransition) -> Self;   // default SlidePush
    pub fn transition_for<F: Fn(&R, &R) -> NavTransition + 'static>(self, f: F) -> Self;
    pub fn build(self) -> View;
}

/// How a screen change animates. Backed by `Transition` springs.
#[derive(Clone, Copy)]
pub enum NavTransition {
    SlidePush,   // incoming slides from trailing edge, outgoing parallax-out (iOS)
    Fade,        // cross-fade (tab-style)
    None,        // instant swap
}
```

`transition_for(from, to)` lets the app pick per-edge animations (e.g. slide for
drill-down, fade for a tab switch) — this is what the builder uses to honor
push vs. replace semantics.

### Back affordance

`NavigationStack` does **not** inject a navigation bar or a back chevron — chrome
is the app's (or the builder's) design decision, and lumina-ui has no opinion
about title bars. Instead it exposes the mechanism:

- A `back()` helper on `NavPath` (`pop`) the app wires to its own button.
- Hardware/system back (Escape on desktop, platform back gesture/button on
  mobile via lumina's input layer) calls `pop()` when `can_pop()`, automatically,
  unless the app opts out with `.intercept_system_back(handler)`.

This mirrors SwiftUI, where `NavigationStack` owns the stack and transitions but
the visible bar/back button is composed by the caller.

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

## 6. Test surface

- **`NavPath`** — push/pop/replace_top/set_root/pop_to_root mutate the stack
  correctly; `pop()` on a depth-1 stack is a no-op and returns `None`;
  `can_pop()` tracks depth; `from(vec![])` is rejected (panic in debug, falls
  back to a caller-supplied root in release — never an empty stack).
- **`NavigationStack`** — `build()` renders the top route's view; changing the
  bound signal swaps content; `destination` is invoked with the top route;
  `transition_for` receives `(from, to)` on a change.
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

## 7. Boundary: what stays in lumina-builder

To keep the split explicit (it is the whole reason this doc exists):

**lumina-ui owns** — `NavPath`, `NavigationStack`, `NavTransition`,
`Presentation`, `Presented`, the `.sheet/.drawer/.fullscreen_cover/.modal`
modifiers, `PresentationRegistration`, and all transition/backdrop/gesture
runtime behavior.

**lumina-builder owns** — the `Screen` struct and `Vec<Screen>` description
format, the screen-list UI, start-screen designation, `NavigateTo` /
`PresentOverlay` / `DismissOverlay` as authoring event actions, design-time
canvas compositing, and the codegen that *emits calls* into the primitives above.
The builder generates a `Route`/`Screen` enum and an `AppState` holding a
`NavPath<Screen>` + per-presentation `Signal<bool>`s; it never generates a stack
or overlay implementation.
</content>
</invoke>
