# Popover Pattern Plan

**Status:** Commits 1–4 shipped on `glass-workshop` — `f92e880` (Popover primitive + PopoverTheme), `510f5da` (color_swatch, with `Role::ColorWell` in lumina `86958b9`), `c561c57` (workshop inspector migration), `e8b15d7`/`8ea2ffd` (xy_pad + workshop Lighting tab, inline rather than popover — see rollout item 4). Commit 5 (`property_popover`) remains deferred until the preset library exists. See "Deltas from the shipped implementation" at the end for where the code deliberately departs from this design.

**Motivating consumer:** Glass Workshop inspector (see `docs/completed/GLASS_WORKSHOP_PLAN.md`). The inspector needs three full color pickers (tint, glass_fill, glass_tint), an xy pad for `light_position`, and eventually a gradient editor. Inlining these stacks a ~600px-tall tower of pickers into a 250px-wide pane — not viable. Every mature design tool solves this with compact triggers (swatches, chevrons, icon buttons) that pop open the full control anchored to the trigger. The pattern recurs outside the workshop too — date pickers, rich-text bubble menus, emoji pickers, shortcut recorders, any "detail view of this property."

This plan proposes how Lumina UI should express that pattern idiomatically.

---

## Current state

Lumina UI already has most of the plumbing. What's missing is the last mile — widget-level composition for the specific flavors, and a clearer conceptual boundary between *menu* and *panel* uses.

### What exists

Inside `src/overlay/`:

| Component | Trigger | Dismiss on select | Backdrop | Typical content |
| --- | --- | --- | --- | --- |
| `Modal` | click | — | scrim/blur | full dialogs |
| `Tooltip` | hover | — | none | text, rich hover cards |
| `Dropdown` | click | **yes (default)** | none | menu items |
| `ContextMenu` | right-click | yes | none | menu items |
| `Floating` | signal | no | none | drag previews, marquees |

All register via `View::user_data(OverlayRegistration::...)` and are resolved by `StandardResolver` at layout time. Placement uses `Alignment` + `offset` + `flip`. `Dropdown` already does 95% of what a popover needs — anchored to trigger, dismiss on outside click, click-to-open trigger handling, flip-on-clip.

### Why `Dropdown` alone isn't the answer

Three frictions, smallest first:

1. **Naming.** `Dropdown` suggests a menu of items. A color picker isn't a dropdown of colors. Every consumer that uses `Dropdown` for a non-menu use (color picker, xy pad, gradient editor, shortcut recorder) reads wrong at the call site. Cheap to fix; the cost of leaving it is death by a thousand misleading names.

2. **Default dismissal semantics.** `Dropdown::dismiss_on_select` defaults to `true` — correct for menus (click item → close), wrong for panels (drag inside sv-area → close prematurely). Every non-menu consumer has to remember `.dismiss_on_select(false)`, which is easy to forget and has no visible failure until a user actually drags.

3. **No themed surface.** `Dropdown` hands raw positioning; the caller's content is responsible for its own background, padding, shadow, corner radius, border. Every consumer reinvents those decisions. The workshop's three color pickers end up with different padding from the select menu's dropdown from a future date picker — each looks assembled, not designed. This is the biggest gap.

A fourth, speculative: **no arrow/tick affordance.** Modern design tools (Figma, Sketch, SwiftUI 2024+) mostly omit arrows — the anchor is implied by proximity and a visible offset — so we'd skip this too, but name it here so the decision is explicit.

---

## What "popover" means in this plan

**Popover** — a floating, trigger-anchored panel showing a non-menu control. Visually: a small surface with shadow, corner radius, and padding. Interactively: opens on trigger activation, stays open through arbitrary pointer interaction inside, dismisses on outside-click or Escape.

**Dropdown** — keep as-is. A floating, trigger-anchored menu showing selectable items. Dismisses on item selection.

**Line between them:** dismiss-on-select. If clicking inside the panel dismisses it, it's a dropdown. If the panel hosts a control the user interacts with (drag, type, pick, adjust) before any close intent, it's a popover.

Concrete examples from the workshop:

| Consumer | Popover or Dropdown? | Why |
| --- | --- | --- |
| Shape select (Rect / Ellipse) | Dropdown | Click = commit |
| Displacement shape select (ConvexLens / Ripple / ...) | Dropdown | Click = commit |
| Tint color | Popover | Drag inside sv-area |
| Glass fill color | Popover | Drag inside sv-area |
| Light position (xy) | Popover | Drag the pad |
| Preset library (commit 6+) | Dropdown or Popover? | If a preview grid with hover, popover. If a list of names, dropdown. |
| Algorithm select | Dropdown | Click = commit |

---

## API

### Layer 1: `Popover` primitive

Low-level sibling of `Dropdown`. Same positioning engine (flip, offset, placement), different defaults + themed surface.

```rust
pub struct Popover {
    key: Option<String>,
    visible: Signal<bool>,
    trigger: Option<View>,
    content: Option<Arc<dyn Fn() -> View>>,
    placement: Alignment,            // default: BottomStart
    offset: f32,                     // default: 6.0 (slightly larger than Dropdown's 4.0)
    flip: bool,                      // default: true
    dismiss_on_outside: bool,        // default: true
    dismiss_on_escape: bool,         // default: true
    trap_focus: bool,                // default: false (unlike modal; true = opt-in for complex popovers)
    surface: PopoverSurface,         // default: Themed
    max_width: Option<f32>,          // default: None — intrinsic from content
    max_height: Option<f32>,         // default: None — Lumina handles clip via scroll_view if content overflows
}

pub enum PopoverSurface {
    /// Theme-provided panel (background, shadow, corner radius, padding, border).
    Themed,
    /// Caller wraps the content themselves — popover provides only positioning.
    Bare,
}
```

**Registration:** new variant `OverlayRegistration::Popover(PopoverRegistration)`. Structurally identical to `DropdownRegistration` except:
- Carries `surface: PopoverSurface` so the resolver can wrap content in the themed panel.
- No `dismiss_on_select`. Popovers don't auto-close on child clicks.
- Adds `dismiss_on_escape: bool` (Dropdown lacks this today; menus consume Escape themselves via keyboard handlers).
- Adds `trap_focus: bool` — for popovers with multiple focusable controls inside (a form, a date-picker grid), Tab should cycle inside the popover. Default false to match lightweight uses.

**Why not extend `Dropdown` with more flags?** Because menus and panels diverge behaviorally enough that new consumers would have to learn both sets of flags and remember which applies to which use. Two types, one sentence of doc each ("menu of selectable items" vs. "panel with a control"), beats one type with six correlated flags.

### Layer 2: Themed surface

A `PopoverTheme` on the `Theme` trait:

```rust
pub struct PopoverTheme {
    pub background: Color,                // default: theme.colors().surface_elevated
    pub border: Option<(f32, Color)>,     // default: 1px at theme.colors().border_subtle
    pub corner_radius: f32,               // default: theme.radii().md (6.0)
    pub shadow: Option<ShadowSpec>,       // default: medium elevation
    pub padding: f32,                     // default: spacing.sm (8.0)
    pub min_width: f32,                   // default: 0.0
}
```

The resolver, when it sees `PopoverSurface::Themed`, wraps the content function's output in a `View` with these tokens applied. Callers pass *just* their control; the surrounding panel is theme-consistent. Opt out with `PopoverSurface::Bare` for cases that need edge-to-edge content (image previews, custom shadows).

This is the piece that makes popovers *feel* designed instead of assembled. Every popover in the app shares the same chrome.

### Layer 3: widget helpers

Small, opinionated wrappers for the common cases. Each ~30–50 LOC, each internally a `Popover` with the right defaults and an appropriate trigger.

```rust
// src/widgets/color_swatch.rs
pub fn color_swatch(color: Color) -> ColorSwatch;

pub struct ColorSwatch {
    // ...
    pub fn open_signal(self, open: &Signal<bool>) -> Self;        // required for interactivity
    pub fn size(self, px: f32) -> Self;                           // default: 22px
    pub fn show_alpha(self, show: bool) -> Self;                  // default: true
    pub fn on_change(self, f: impl Fn(Color) + 'static) -> Self;
    pub fn disabled(self, disabled: bool) -> Self;
    pub fn label(self, label: &str) -> Self;                      // a11y, no visible change
    pub fn build(self) -> View;
}
```

Renders as a circular swatch showing the current color (with a checkerboard backdrop when alpha < 1). Click → Popover anchored below-start containing `color_picker(color).show_alpha(show_alpha).on_change(...)`.

```rust
// src/widgets/xy_pad.rs (deferred to commit 4 of the workshop)
pub fn xy_pad(x: &Signal<f32>, y: &Signal<f32>) -> XyPad;
```

Compact 2D draggable region. When exposed via popover, the trigger is a small preview showing the dot position.

```rust
// src/widgets/property_popover.rs
pub fn property_popover(trigger: View, open: &Signal<bool>) -> PropertyPopover {
    // Thin wrapper over Popover with themed surface and a consistent header.
}
```

For the "icon button opens a detail panel" pattern — commit 6 of the workshop will use this for the preset library.

### The signal-ownership contract

Every popover needs a persistent `Signal<bool>` for open state — same rule as Menu/Select today. Popover-in-a-rebuilding-parent is a minefield if the signal lives inside the build closure; every widget helper in Layer 3 takes an `open: &Signal<bool>` explicitly to force callers to store it persistently (e.g. on their app state struct). Widget helpers should *warn at build time* (tracing) if no `open_signal()` was provided, same as `Dropdown::build()` does today for missing trigger/content.

---

## Dismissal rules

```
Popover opens      → click on trigger / set signal to true
Popover stays open → any interaction inside the popover surface
Popover closes     → (1) click outside the surface AND outside the trigger
                     (2) Escape pressed while popover has focus
                     (3) signal set to false programmatically
                     (4) trigger unmounted from the tree
```

Note (1): click *on the trigger* while the popover is open acts as a toggle (close). This matches native behavior on every platform and avoids the annoying "click swatch, popover opens, click swatch again, popover stays open" trap that bites naive implementations.

Note (3): setting the signal from outside must not fight a user-initiated dismiss. Resolver should debounce — if a user dismiss just fired, skip the signal-driven re-open for one frame.

---

## Keyboard and accessibility

| Key | Behavior |
| --- | --- |
| Enter / Space on trigger | Opens popover, moves focus to first focusable control inside |
| Escape | Closes popover, returns focus to trigger |
| Tab (with `trap_focus = true`) | Cycles within popover |
| Tab (with `trap_focus = false`) | Closes popover, continues document tab order |

AccessKit roles:
- Trigger: existing role (Button / ColorPicker / etc.) + `aria-expanded` equivalent.
- Popover surface: `Role::Group` by default; `Role::Dialog` when `trap_focus = true`.

---

## Composition — nested popovers

Popovers containing popovers show up naturally: a color popover with an eyedropper button that opens its own "pick from screen" popover. The resolver must:

- Stack popovers by mount order (newest renders on top).
- Outside-click on the outer popover *when an inner popover is open* closes the inner, not the outer. "Outside" means "outside the union of all currently-open popover surfaces."
- Escape closes the topmost popover only.

The existing `StandardResolver` already has the z-ordering machinery from Dropdown; this is an extension of its outside-click computation, not a new system.

---

## Visual design decisions to lock

1. **No arrow/tick.** Follow Figma / Sketch / SwiftUI 2024+. The anchor is implied by proximity and a visible 6px offset. Arrows add complexity (flip handling, asymmetric shadow) without measurable clarity benefit.

2. **Shadow, not border, as the depth cue.** One themed shadow spec across all popovers. Borders read as "nested panel," shadows read as "floating layer" — and popovers are floating.

3. **Corner radius matches theme's small-panel radius** (`radii().md`), not the control radius. A popover is a small panel, not a control — visually sibling to a tooltip.

4. **Padding is consistent across all popovers** — 8px default. Widget helpers (`color_swatch`) that need edge-to-edge pickers opt into `PopoverSurface::Bare` and add their own padding.

5. **Open/close animation:** scale 0.96 → 1.0 + fade over 120ms from the anchor edge. Cheap to add via existing `Transition::SNAPPY`. Can ship in a polish pass if it complicates the first cut; skipping it first is fine.

---

## Rollout

Five commits, each self-contained:

1. ~~**`Popover` primitive + themed surface.**~~ — landed at `f92e880`. `OverlayRegistration::Popover`, `Popover` builder, `PopoverTheme` on the `Theme` trait (a default method with `Option<Color>` fallbacks to `surface_elevated`/`border`, per the `TooltipTheme` convention — no per-theme impls needed), resolver wrap when `surface = Themed`, dismiss-on-outside/Escape through the merged `dismiss()`/`handle_escape` machinery, scale+fade entry.

2. ~~**`color_swatch` widget.**~~ — landed at `510f5da` (plus lumina `86958b9` adding `Role::ColorWell`). Circular trigger + checkerboard-backed swatch, click/Enter/Space opens `color_picker` inside a themed popover.

3. ~~**Glass Workshop migration to popover colors.**~~ — landed at `c561c57`. The vstacked-picker tower becomes three swatch rows; the Composite tab fits in one viewport. Verified interactively (open, drag-in-SV with live lens update, outside-click dismiss).

4. ~~**`xy_pad` widget + `light_position` popover.**~~ — landed at `e8b15d7` (widget) + `8ea2ffd` (workshop Lighting tab). Delta: the pad sits **inline** in the Lighting tab, not behind a popover — one 120px pad fits the pane fine (the popover exists to collapse towers, and one pad isn't a tower), and it's paired with X/Y number fields for exact entry. The popover trigger form ("small preview showing the dot position") can come back if a denser consumer needs it.

5. **`property_popover` + preset library.** Generic icon-button-opens-panel wrapper, consumed by the workshop's preset drawer in workshop commit 6. Separable from 4.

Commits 1–3 ship together as "popovers work for colors." Commits 4–5 are opportunistic, land when their downstream consumer is ready.

### Test surface per commit

1. Unit tests for `Popover` positioning math (reused from `Dropdown`), surface-wrapping (themed vs bare), dismissal debounce. Golden: an empty popover on a sample trigger, to lock themed chrome.
2. `color_swatch` unit tests: swatch renders current color, alpha-checkerboard visibility, open/close via signal. Golden: swatch closed, swatch open.
3. Inspector visual regression: workshop default scene with Composite tab open — three color swatches replace the stacked pickers, layout collapses to ~200px.
4. `xy_pad` drag → signals. Golden: pad at min/max/center.
5. `property_popover` — trigger button + popover open/close, keyboard cycling.

---

## Deltas from naive designs

A sketch of what this plan *didn't* become, and why:

- **"Just rename `Dropdown` to `Popover`."** Doesn't reconcile the default-dismiss-on-select difference. Menus genuinely want item-click-closes; panels genuinely don't. Merging them means every call site needs a flag.

- **"Fold popovers into `Modal`."** Modal's semantics (backdrop, focus trap, centered) drag too much ceremony into what should be lightweight. A popover next to a swatch does not want a scrim.

- **"Generic `Overlay`-with-variants."** The existing `OverlayRegistration` enum *is* that. The question is what high-level builders sit on top. The answer turned out to be one more variant, not one fewer type.

- **"Single god-widget for all compact inspectors."** Every consumer wants slightly different triggers — a circle for color, a small 2D thumbnail for xy, a chevron for text lists. Layer 3 is deliberately per-consumer thin wrappers, not a unified `inspector_field()` abstraction. Three clear lines beat a premature abstraction.

---

## Deltas from the shipped implementation

Where commits 1–3 deliberately depart from the design above:

1. **`ColorSwatchState` by construction, not `.open_signal()` + warn.** The plan's Layer-3 sketch had `color_swatch(color).open_signal(&open)` with a build-time warning when omitted. Shipped: `color_swatch(&ColorSwatchState)` where the state bundles the open signal *and* the picker's `Signal<Hsv>` — required at the constructor, so the silent-static-mode trap is unrepresentable rather than warned about. The Hsv signal has to live somewhere persistent anyway (the popover content closure rebuilds every frame; a per-build signal snaps the picker's hue mid-drag through gray), and bundling both into one state object mirrors `NumberInputState` / `ScrollController`.

2. **`popover_panel()` is public.** The themed-surface wrapper the resolver applies for `PopoverSurface::Themed` is exported, so golden tests and static previews render the *exact* chrome a live popover gets instead of duplicating it (the drift trap the tooltip goldens fell into).

3. **`max_width` / `max_height` cut from v1.** Content sizes intrinsically; content that can grow tall wraps itself in `scroll_view`. No consumer in commits 1–5 needs the fields, and cutting them removes a style-threading path through the resolver.

4. **No dismissal debounce.** The plan called for debouncing signal-driven re-opens after a user dismiss. Unnecessary: the trigger-click toggle plus the engine's backdrop-click consumption is exactly Dropdown's proven behavior, and signals are levels, not edges — nothing re-opens unless app code sets the signal.

5. **`PopoverTheme` uses `Option<Color>` fallbacks, not per-theme impls.** No theme overrides `tooltip_theme()` either; themes already flow through `colors()` and `shadow_preset()`, which the fallbacks consume.

## Related work

- `src/overlay/components.rs` — existing `Modal` / `Tooltip` / `Dropdown` / `ContextMenu` / `Floating`. This plan extends the set, doesn't replace.
- `src/overlay/resolver.rs` — `StandardResolver`; extensions for popover outside-click union, open-close animations.
- `src/widgets/color_picker.rs` — existing inline color picker. Becomes popover content, unchanged.
- `docs/completed/GLASS_WORKSHOP_PLAN.md` — first consumer driving the requirements.
- `docs/reference/DESIGN_GUIDE.md` — will get a short "Popovers vs Dropdowns" section once Layer 1 lands.
