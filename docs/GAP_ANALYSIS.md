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

## Gap 2: Typography Scale

**Problem**: The theme provides `font_size()` (14), `heading_size()` (20), and `small_size()` (12) — three sizes. Real applications need a type ramp: display, headline, title, body-large, body, label, caption, overline. Without this, developers pick arbitrary font sizes and the result has no typographic rhythm.

**What's needed** (in lumina-ui):

- **Semantic type scale** with 8-10 named sizes, each carrying size + weight + line-height + letter-spacing. Not just "14px" but "14px / 400 weight / 1.5 line-height" as a unit.
- **Theme integration** so each theme can define its own ramp (a humanist theme might have larger body text and tighter heading spacing than a geometric theme).
- **Label integration** so `Label::new("Section").title()` pulls from the ramp rather than a single hardcoded size.
- **Density scaling** so the type ramp respects `theme.density()` — compact density might reduce body from 14 to 13, not uniformly scale everything.

**Where it lives**: lumina-ui's theme system (`TypeScale` expansion) and `Label` widget.

## Gap 3: Motion Choreography

**Problem**: Individual widgets animate smoothly (spring-based hover, press, focus transitions). But page-level motion — staggered list entry, coordinated section reveals, shared-element transitions between views — doesn't exist. Applications feel static at the macro level even though micro-interactions are polished.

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

## Gap 5: Elevation & Depth System

**Problem**: `ElevationStyle` exists as a theme enum (Shadow/Tonal/Blur/Flat) but there's no structured elevation scale. Widgets apply shadows ad-hoc. A `ShadowLevel` enum exists but isn't consistently used across all widgets. The result: some panels float, some don't, with no clear hierarchy.

**What's needed** (in lumina-ui):

- **Elevation scale** (0-5) where each level maps to concrete shadow/tonal/blur values depending on the theme's `ElevationStyle`. Level 0 = flush, level 1 = subtle lift, level 3 = modal overlay, level 5 = drag preview.
- **Widget defaults** — panels at level 1, dropdowns at level 2, modals at level 3, toasts at level 4. Encoded in themes, not hardcoded per widget.
- **Consistent API** — `View::elevation(2)` or equivalent, resolved through theme.

**Where it lives**: lumina-ui's theme system.

## Gap 6: Content Patterns

**Problem**: Common content patterns — empty states, loading skeletons, error boundaries, placeholder content — appear in every application but have no standard implementation. Each developer invents their own "No items found" layout with inconsistent styling.

**What's needed** (in lumina-ui):

- **`EmptyState`** — icon + title + description + optional action button, centered in available space. Used when a list/table/view has no content.
- **`LoadingSkeleton`** — animated placeholder shapes that match the layout of the content they replace. Pulse or shimmer animation.
- **`ErrorBoundary`** — catches widget errors and displays a recoverable error state rather than crashing the UI. Icon + message + retry button.

**Where it lives**: lumina-ui's `widgets/` module. These are standard widget-tier components, not page compositions.

## Gap 7: Example Applications

**Problem**: The 11 example scenes demonstrate individual widgets and features. None demonstrates a complete, well-composed application. Developers have no reference for "this is what a good lumina-ui app looks like end-to-end."

**What's needed**:

- **2-3 complete application examples** that showcase page composition, typography hierarchy, responsive behavior, and motion choreography working together. Not widget catalogs — actual application UIs (settings app, mail client, dashboard) where the layout and information architecture are as polished as the individual widgets.
- These examples serve as templates developers copy and modify, which is how most real development starts.

**Where it lives**: lumina-ui's `examples/` directory. lumina-builder's sample project partially fills this role but isn't accessible to developers who aren't using the builder.

## Priority Order

| Priority | Gap | Impact | Effort |
|----------|-----|--------|--------|
| 1 | **Typography Scale** | High — affects every screen, foundational for hierarchy | Low — theme expansion + Label updates |
| ~~2~~ | **Page Composition** — ✅ Resolved (`layout/composition.rs`) | High — most direct path from "widgets" to "app" | Medium — 4-5 layout helpers |
| 3 | **Elevation System** | Medium — visual depth consistency | Low — formalize existing ShadowLevel |
| 4 | **Content Patterns** | Medium — eliminates boilerplate, raises quality floor | Low — 3 standard widgets |
| 5 | **Responsive Layout** | High for cross-platform — lower for desktop-only apps | Medium — design doc exists, needs implementation |
| 6 | **Example Applications** | High — reference implementations teach more than docs | Medium — requires gaps 1-3 first |
| 7 | **Motion Choreography** | Medium — polish tier, not structural | High — may need engine support |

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
