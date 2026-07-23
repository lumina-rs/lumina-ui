# Gap Analysis: From Polished Widgets to Polished Applications

## The Problem

Lumina-ui solves the widget-level aesthetics problem convincingly. Five complete themes encode 100+ coordinated design decisions each. Platform abstractions (InteractionFeedback, ElevationStyle, ControlShape) let a single enum choice reshape every widget's behavior. Accent color cascade propagates one value to ~20 dependents. Individual buttons, sliders, menus, and dialogs look and feel polished out of the box.

But polished components don't automatically produce polished applications.

A developer using lumina-ui today gets beautiful parts and no help assembling them. Page layout, information hierarchy, visual grouping, responsive adaptation, entrance choreography, and typographic rhythm are entirely manual. This is the same class of problem that makes Iced applications look like terminal UIs — not because the widgets are ugly, but because composition is left to developers who aren't designers.

The goal is to raise the floor from "beautiful widgets, DIY layout" to "beautiful applications by default" — the SwiftUI standard where even a beginner's first app looks like it belongs.

## Current State

### What Works (Widget Tier)

- **Theme system**: 5 themes, 29 widget-specific sub-themes, semantic color tokens, spacing/radii scales, animation parameters
- **Platform abstractions**: InteractionFeedback, ElevationStyle, ControlShape, Density, MotionProfile, etc.
- **Widget library**: 34 widgets with full theme integration, accessibility, keyboard support
- **Layout primitives**: VStack, HStack, ZStack, Spacer, Divider, Label with typography presets
- **Animation**: Spring physics, Animated\<T\>, AnimationGroup with parallel/sequential/staggered modes

### What's Missing (Application Tier)

No infrastructure exists between "arrange widgets in stacks" and "ship a polished app." A developer who follows the Design Guide and uses theme tokens consistently can build something good — but the toolkit doesn't make that the path of least resistance.

## Gap 1: Page Composition — **Resolved**

The page-composition layer ships in `src/layout/composition.rs`, exported from
the crate root and prelude, and the design doc has moved to
`docs/completed/COMPOSITION_WIDGETS_PLAN.md`. Four widgets, each a thin
arrangement over the responsive primitives (Gap 4) and existing pieces —
`split_view`, `field()`, `list_view`, `panel`, the stacks, CSS Grid:

- **`page(content).max_width(px)`** — caps content to a readable measure,
  centers it, density-scaled padding plus the platform safe-area. Fills its
  height, so a filling child (a `list_view`, a scroll view) stretches to it.
- **`form().field(l, c).section(t).columns_when_wide(n)`** — CSS-Grid form
  whose `[Auto, Fr]` gutter aligns labels to the widest at layout time; two
  pairs per row (`[Auto, Fr, Auto, Fr]`) when wide, stacked when Compact.
- **`sidebar_layout(nav, main).sidebar_width(&w).open(&o)`** — a drag-resizable
  fixed-pixel sidebar (via `split_view`'s new `first_size` mode) that collapses
  to a leading drawer at Compact.
- **`list_detail(&sel, list, |id| detail(id))`** — side-by-side when wide;
  drills the detail in over the list at Compact, with back routed through the
  central back dispatcher so the OS back button returns to the list.

**`CardGrid` was cut** — `responsive_grid()` (Gap 4) already computes auto-fill
columns from the container; a second widget would duplicate it.

`examples/composition_demo.rs` composes all four as one app shell across
breakpoints. The interaction-model decisions and the pivots forced during
implementation (SidebarLayout's `open` polarity, ListDetail's back-dispatcher
approach in place of an ambient nav stack that does not exist) are recorded in
the retired plan.

## Gap 2: Typography Scale — **Partial**

Themes carry a `TypeScale`, but today it encodes **weights** only
(`heading_weight`, `label_weight`, `body_weight`) — the `Label` size presets
(`title` 22, `heading` 16, `body` 14, `caption` 12) are hardcoded in
`layout/mod.rs`, not pulled from a per-theme size ramp. So the named tiers exist
and read from the theme's weights, but their sizes and line-heights are fixed and
do not scale with density. The remaining work is a real size+leading ramp on
`TypeScale` that each theme can shape and `Label` reads from — the next
deliberate pass.

**What's needed** (in lumina-ui):

- **Semantic type scale** with 8-10 named sizes, each carrying size + weight + line-height + letter-spacing. Not just "14px" but "14px / 400 weight / 1.5 line-height" as a unit.
- **Theme integration** so each theme can define its own ramp (a humanist theme might have larger body text and tighter heading spacing than a geometric theme).
- **Label integration** so `Label::new("Section").title()` pulls from the ramp rather than a single hardcoded size.
- **Density scaling** so the type ramp respects `theme.density()` — compact density might reduce body from 14 to 13, not uniformly scale everything.

**Where it lives**: lumina-ui's theme system (`TypeScale` expansion) and `Label` widget.

## Gap 3: Motion Choreography — **Partial**

Page-level motion is mostly in place. `View::animate_children(ChildAnimation)`
wires staggered/coordinated child entrance to composition (lumina), and
`ScreenTransition` / `ScreenTransitionStyle` drive animated view swaps — used by
the navigation stack and by `ListDetail`'s Compact drill-down. What remains is
**shared-element transitions** (an element in view A morphing into its
counterpart in view B), which need engine-level element identity across view
trees (IMPLEMENTATION_PLAN.md Phase 5.4).

**What's needed**:

- **Staggered entrance** — a one-liner to make a list of children animate in with cascading delay. `AnimationGroup::Staggered` exists in `animation.rs` but isn't wired to View composition.
- **View transitions** — when swapping page content, animate the outgoing view out and incoming view in with coordinated timing. Not just "replace children" but "cross-fade" or "slide."
- **Shared element transitions** — an element in view A morphs into its counterpart in view B (hero animation). This likely requires Lumina-level support for element identity across view trees.

**Where it lives**: Staggered entrance and basic view transitions belong in lumina-ui. Shared element transitions require Lumina engine work first (noted in IMPLEMENTATION_PLAN.md Phase 5.4).

## Gap 4: Responsive Layout — **Resolved**

The layered responsive architecture is implemented and the design doc has
moved to `docs/completed/RESPONSIVE_DESIGN.md`. The ambient `viewport()`
signal, `SizeClass`/`Breakpoints`/`width_class()` (backed by a change-only
`Computed` memo), and the `adaptive()` builder all ship; `responsive_grid()`
derives its column count from the container via lumina's CSS Grid. "Show
sidebar above 800px, hide below" is now a plain `adaptive()` or
`width_class()` match — no manual signal wiring.

Two items from the original scope were **deliberately not built**, pending
real demand rather than speculative generality:

- **Responsive spacing** — theme spacing tokens that scale with viewport
  class. No consumer has needed it; the raw class is available if one does.
- **Composition integration** — auto-collapsing SidebarLayout etc. These are
  page-composition widgets that don't exist yet; they'll consume `adaptive()`
  when they're built.

## Gap 5: Elevation & Depth System — **Resolved**

Themes expose a structured elevation scale as `ShadowLevel`
(`None`/`Xs`/`Sm`/`Md`/`Lg`/`Xl`), resolved per theme through
`shadow_preset(level) -> ShadowPreset` so the same level maps to the concrete
shadow the theme's `ElevationStyle` calls for. Widgets draw their depth from
this scale rather than ad-hoc shadows, giving a consistent floating hierarchy
across panels, overlays, and drag previews.

## Gap 6: Content Patterns — **Resolved**

The three content patterns ship in `src/widgets/`, exported from the crate root
and prelude. Each is a theme-native `View` builder — semantic color tokens,
`ThemeSpacing`, theme radii, icon textures with glyph fallbacks — and each is
verified by a golden and by the live `examples/content_patterns_demo`.

- **`empty_state(title).description(..).icon(src).action(label, cb)`** — a hero
  icon over a prominent title, a wrapped muted description, and a primary
  action, filled and centered on both axes. `ListDetail` renders one as its
  default placeholder, so an unselected detail pane is a designed empty state
  rather than a blank rectangle.
- **`skeleton_line()` / `skeleton_block(w, h)` / `skeleton_circle(d)`**, and
  **`skeleton().lines(n)`** for a paragraph placeholder — animated loading
  shapes that preview the content they stand in for. They pulse via the engine's
  `ContinuousAnimation::Pulse` (no per-frame stepping; a still capture renders at
  the pulse's resting mid-opacity, so they are deterministic under test).
- **`error_state(title).description(..).retry(label, cb)`** — the recoverable
  error screen: an error-tinted icon, a headline, a description, and a retry
  action.

**`ErrorBoundary` is a presentational error state, not a catching boundary.** A
true boundary — one that catches a panic raised while a subtree *builds* and
substitutes a fallback — cannot be built at the widget tier: a `View` is a
value, not a running computation lumina-ui can wrap in a recovery scope.
Catching mid-build, unwinding the partial tree, and keeping the reactive graph
consistent would require an **engine** primitive that runs view closures inside
a recovery scope and surfaces the failure to a handler. That primitive does not
exist, and faking it would be a workaround. `error_state` is the honest,
useful half — rendered when the app *holds* an error (a `Signal<Option<E>>`) —
and a catching `error_boundary(|| subtree)` combinator can layer on the same
presentation once the engine grows the recovery scope.

All three fill and center within their parent, so they need a height-bounded
parent to center in — the same flexbox definite-height requirement the
composition widgets satisfy (see `docs/reference/LAYOUT_PATTERNS.md`).

## Gap 7: Example Applications

**Problem**: The 11 example scenes demonstrate individual widgets and features. None demonstrates a complete, well-composed application. Developers have no reference for "this is what a good lumina-ui app looks like end-to-end."

**What's needed**:

- **2-3 complete application examples** that showcase page composition, typography hierarchy, responsive behavior, and motion choreography working together. Not widget catalogs — actual application UIs (settings app, mail client, dashboard) where the layout and information architecture are as polished as the individual widgets.
- These examples serve as templates developers copy and modify, which is how most real development starts.

**Where it lives**: lumina-ui's `examples/` directory. lumina-builder's sample project partially fills this role but isn't accessible to developers who aren't using the builder.

## Priority Order

Status legend: ✅ resolved · ◐ partial · ☐ not started.

| Gap | Status | Impact | What remains |
|-----|--------|--------|--------------|
| **Page Composition** (`layout/composition.rs`) | ✅ | High — most direct path from "widgets" to "app" | — |
| **Responsive Layout** (`viewport`, `width_class`, `adaptive`) | ✅ | High for cross-platform | — |
| **Elevation System** (`ShadowLevel` + `shadow_preset`) | ✅ | Medium — depth consistency | — |
| **Content Patterns** (`empty_state`, `skeleton`, `error_state`) | ✅ | Medium — raises the quality floor | — |
| **Typography Scale** (`TypeScale`) | ◐ | High — foundational for hierarchy | Size + line-height ramp per theme; `Label` sizes still hardcoded |
| **Motion Choreography** (`animate_children`, `ScreenTransition`) | ◐ | Medium — polish tier | Shared-element transitions (needs engine element identity) |
| **Example Applications** | ☐ | High — references teach more than docs | A complete app end-to-end; wants Typography + Motion finished first |

**Next:** a deliberate Typography ramp pass (Gap 2), then a real end-to-end
example application (Gap 7).

## What Belongs Where

| Concept | lumina-ui | lumina-builder | Lumina engine |
|---------|-----------|----------------|---------------|
| Page compositions (SidebarLayout, FormLayout, etc.) | **Yes** — general-purpose | Consumes them | — |
| Typography scale | **Yes** — theme system | Consumes via Label | — |
| Elevation scale | **Yes** — theme system | Consumes automatically | — |
| Content patterns (EmptyState, etc.) | **Yes** — standard widgets | Available in palette | — |
| Responsive breakpoints | **Yes** — layout helpers | Canvas preview at sizes | Viewport signal (exists) |
| Staggered entrance | **Yes** — View extension | — | — |
| View transitions | **Yes** — layout system | Screen transitions | — |
| Shared element transitions | — | — | **Yes** — element identity |
| Component templates | — | **Yes** — design-time | — |
| Page/screen routing | — | **Yes** — navigation system | — |

## Success Criteria

The gaps are closed when a developer can:

1. Pick a theme and get a complete design language — not just widget colors, but typography, spacing, elevation, and motion all coordinated.
2. Compose a standard page layout (sidebar app, form, dashboard) in under 10 lines, and have it look intentional.
3. Add responsive behavior with a single wrapper, not manual signal wiring.
4. Show an empty state, loading state, or error state that matches the theme without custom styling.
5. Look at example applications and say "I want my app to look like that" — then copy the structure and get 80% of the way there.

The standard isn't "does it compile." The standard is "does a non-designer produce something that looks designed."
