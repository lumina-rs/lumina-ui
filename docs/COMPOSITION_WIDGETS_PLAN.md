# Page Composition Widgets

Design of record for lumina-ui's page-composition layer — the reusable page
structures that today every app rebuilds by hand from raw `vstack`/`hstack`.
Closes Gap 1 of `docs/GAP_ANALYSIS.md`, and consumes the responsive
primitives (`adaptive()`, `width_class()`, `responsive_grid()`) shipped by
`docs/completed/RESPONSIVE_DESIGN.md`.

## Problem

Every application needs the same handful of page structures — sidebar +
main content, a max-width centered body, a labelled form, a card grid, a
master/detail split. Each is rebuilt from scratch with raw stacks, and most
get the same things wrong: content stretches edge-to-edge on an ultrawide
monitor, spacing drifts off the theme scale, forms misalign, and nothing
adapts when the window narrows. `SidebarLayout` alone is ~200 lines of
careful `split_view` wiring in an app that hand-rolls it.

These are not app-specific — they are general-purpose patterns, and they are
where the responsive work pays off. The `adaptive()` builder and size classes
exist; nothing yet consumes them at the page level.

## Design Goals

1. **Compose primitives, don't reinvent them.** Each widget is a thin,
   opinionated arrangement over existing pieces — `split_view`, `field`,
   `responsive_grid`, `list_view`, `panel`, the stacks — plus the responsive
   layer. No new layout math the engine already does.
2. **Responsive by default.** A composition adapts across size classes with
   no per-app wiring: the sidebar collapses when narrow, the form drops to
   one column, the grid recounts columns. Opt out, don't opt in.
3. **Theme-native.** All spacing from `ThemeSpacing`, all surfaces from
   semantic tokens, density-aware. A composition widget that hardcodes
   `24.0` is broken (see `docs/DESIGN_GUIDE.md`).
4. **State stays the caller's.** Collapsed/expanded, selected item, sidebar
   width — the caller owns the `Signal`, exactly as `split_view` takes
   `&Signal<f32>` and interactive widgets take their state signals. The
   widget is a pure function of that state.
5. **Cut cleanly where a primitive already suffices.** If `responsive_grid`
   already *is* the answer, the plan says so and doesn't ship a second name
   for it.

## Scope

Five widgets, in dependency order:

| Widget | One-line role | Builds on |
|--------|---------------|-----------|
| `PageContainer` | Max-width, centered, density-padded body wrapper | stacks, `Style::max_width`, `safe_area_insets()` |
| `CardGrid` | Auto-column card grid | **`responsive_grid()` — see Decision 1** |
| `FormLayout` | Aligned label/field pairs, responsive columns | `field()`, `adaptive()` |
| `SidebarLayout` | Collapsible sidebar + main, responsive | `split_view()`, `adaptive()`, `width_class()` |
| `MasterDetail` | List/tree + detail, selection-bound | `SidebarLayout` + `list_view` + selection `Signal` |

**Where it lives:** a new `src/layout/composition.rs` submodule. `layout/` is
already a directory module (`layout/mod.rs` is 1142 lines, over the
1000-line limit — so nothing new goes into `mod.rs`), and Gap 1 scopes these
to `layout/`. Re-export the public surface from the crate root and prelude,
as `responsive` does.

---

## Widget designs

API sketches are illustrative, not final — the same latitude
`RESPONSIVE_DESIGN.md` took. Each section fixes the *shape* and the
*responsive behavior*; exact method names settle in implementation.

### `PageContainer` — the body wrapper

The thing that keeps content off the window edges and stops it stretching to
2560 px on an ultrawide. Every other composition sits inside one.

```rust
page(content)
    .max_width(960.0)   // content caps here; the container centers it
    .build()
```

- **Max-width + centering:** `Style::max_width` on an inner column, centered
  by the outer container. Above the cap, margins grow; below it, content
  fills.
- **Density-aware padding:** horizontal padding from `ThemeSpacing` scaled by
  `theme.density()`, not a literal.
- **Safe area:** adds `safe_area_insets()` to its padding so content clears
  the on-screen keyboard / notch on mobile-web and future mobile targets.
- **Default max-width:** a readable-measure default (proposed 960) so the
  common case needs no argument.

### `CardGrid` — see Decision 1

Auto-column grid of equal-width cards. **This is very close to the shipped
`responsive_grid()`.** Resolve the redundancy before writing any code
(Decision 1). If `CardGrid` survives at all, it is a thin semantic wrapper
that adds card *affordances* (uniform card padding, optional click/selection
per card) — never a second column-counting implementation.

### `FormLayout` — aligned label/field pairs

`field()` today is a caption stacked above its content, gap 4 — no
alignment, no columns. `FormLayout` is the grown-up version.

```rust
form([
    field("Name", text_input(&name)),
    field("Email", text_input(&email)),
    field("Notes", text_area(&notes)),
])
.columns_when_wide(2)   // one column Compact, two Regular/Expanded
.build()
```

- **Consistent vertical rhythm** from `ThemeSpacing` between rows, section
  gaps from a `section()`-style divider.
- **Responsive columns:** `adaptive()` internally — one column at Compact,
  the requested count at Regular/Expanded. The caller declares intent
  (`columns_when_wide(2)`), not a per-class match.
- **Label alignment:** the plan's one genuinely new layout decision — do
  labels sit above fields (current `field()`), or left-aligned in a gutter
  column? Left-gutter alignment needs a shared label-column width across
  rows. Decision 4.

### `SidebarLayout` — the flagship

The most common desktop structure, and the one that most needs the
responsive layer. A navigation/sidebar pane beside main content that
*collapses when the window is narrow*.

```rust
sidebar_layout(nav_pane, main_content)
    .collapsed(&collapsed)      // caller-owned Signal<bool>, toggle binding
    .sidebar_width(&width)      // optional caller-owned Signal<f32>
    .build()
```

- **Responsive collapse:** at Compact, the sidebar is hidden by default and
  surfaced on demand (drawer/toggle); at Regular/Expanded it is docked
  beside the content. Driven by `width_class()` — this is the headline
  reason SidebarLayout is a composition widget and not just a `split_view`.
- **Interaction model — Decision 2.** `split_view` gives a *drag-resizable*
  divider; the responsive story wants *collapse*. These are different models
  and the plan must pick how they combine (docked-and-drag-resizable when
  wide, collapse when narrow — or collapse-only).
- **Keyboard toggle + width persistence:** a standard toggle shortcut flips
  `collapsed`; `sidebar_width` is a caller `Signal` the app can persist.

### `MasterDetail` — list + detail, selection-bound

The mail-app / file-browser pattern: a list or tree on the left, a detail
view on the right, bound by a selection `Signal`.

```rust
master_detail(&selection, list_pane, |selected| detail_for(selected))
```

- **Selection binding:** `&Signal<Option<Id>>` (aligns with
  `SelectionState` / the list widgets). The detail closure is called with
  the current selection.
- **Composition, not new mechanism:** wide layouts are a `SidebarLayout`
  (list = sidebar, detail = main); the selection Signal is the only added
  concept.
- **Compact behavior — Decision 3.** On a narrow window the two panes don't
  fit. Either MasterDetail shows list *or* detail based on whether something
  is selected (a self-contained swap via `adaptive()`), or it integrates
  with `NavigationStack` to push the detail as a screen. This is the one
  place composition brushes against the navigation runtime, and the boundary
  must be drawn deliberately.

---

## Decisions

**Decision 1 — `CardGrid` vs. `responsive_grid`.** `responsive_grid()`
already computes auto-fill columns from the container via lumina's CSS Grid
(`repeat(auto-fill, minmax(min, 1fr))`); that *is* a card grid. Shipping a
`CardGrid` that re-counts columns duplicates it. **Recommendation:** do not
build a second grid. Either (a) drop `CardGrid` and let `responsive_grid` be
the answer, documenting it as the card-grid primitive, or (b) make `CardGrid`
a strictly-additive wrapper that only adds card chrome (uniform padding,
per-card click/selection) and delegates all layout to `responsive_grid`.
Recommend (a) unless a concrete card-affordance need appears. This is the
first thing to settle — it may remove a whole widget from the plan.

**Decision 2 — SidebarLayout interaction model.** Options: (i) **collapse
only** — docked at Regular/Expanded, hidden-with-toggle at Compact, fixed
width; simplest, no `split_view`. (ii) **collapse + drag-resize** — docked
pane is a `split_view` (drag divider, `sidebar_width` persists) that collapses
at Compact. (ii) is the richer desktop experience and reuses `split_view`,
but couples two interaction models; (i) ships faster. **Recommendation:**
build (i) first, layer drag-resize as a follow-up — a smaller pane is
useful immediately and the collapse logic is the novel part.

**Decision 3 — MasterDetail on Compact / navigation boundary.** Options:
(i) **self-contained swap** — show list until something is selected, then the
detail, via `adaptive()` + the selection Signal; back = clear selection.
(ii) **NavigationStack integration** — push the detail as a real screen with
transitions. (i) keeps MasterDetail a pure layout widget with no dependency
on the nav runtime; (ii) is the native-feeling mobile pattern but entangles
two subsystems. **Recommendation:** ship (i); document (ii) as the
integration point for apps already using `NavigationStack`, don't build it
into the widget.

**Decision 4 — FormLayout label alignment.** Above-field (today's `field()`)
vs. left-gutter aligned. Left-gutter needs a shared label-column width — a
real layout question (measure widest label, or fixed gutter width?).
**Recommendation:** above-field as the responsive default (it's what works at
Compact anyway), left-gutter as an opt-in for wide forms with a fixed gutter
width — avoid a measurement pass.

**Decision 5 — state ownership.** Every piece of mutable state is a
caller-owned `Signal`, matching `split_view`'s `&Signal<f32>` and the
interactive-widget convention: `collapsed: &Signal<bool>`,
`sidebar_width: &Signal<f32>`, `selection: &Signal<Option<Id>>`. The widgets
are pure functions of that state — no internal `RefCell`, no hidden ambient.
This keeps them testable by writing the signal (the `RESPONSIVE_DESIGN.md`
test pattern) and lets apps persist state.

## Non-goals

- **No new layout engine work.** Everything here composes existing lumina
  layout. If a widget seems to need a measurement pass (e.g. left-gutter
  label alignment by widest label), that's a signal to pick the
  non-measuring option, not to add an engine primitive. Should a genuine
  primitive gap appear, name it and stop — per "Missing Primitives Over
  Workarounds" — rather than approximating.
- **No responsive spacing tokens.** Deferred with Gap 4; compositions use the
  existing density-scaled spacing.
- **No content patterns** (empty states, skeletons) — that's Gap 6, separate.
- **No shared-element / hero transitions** — Gap 3, needs engine support.

## Testing

- **Unit:** each widget is a pure function of its Signals, so drive the
  viewport and state signals and assert structure — the `RESPONSIVE_DESIGN.md`
  pattern (`viewport().set(...)`, then inspect the built tree). Assert the
  responsive pivots: sidebar present at Regular / absent at Compact, form
  one-column vs. two, master/detail swap on selection at Compact.
- **Golden images:** one per widget at a representative size (default
  `Viewport::FALLBACK` → Regular), plus a Compact and Expanded golden for
  SidebarLayout and MasterDetail where the pivot is the whole point.
- **Live resize:** verify each across breakpoints with
  `scripts/interact_and_capture.sh --resize` (or the devtools `resize` MCP
  tool), pixel-scanning the pivot as done for `responsive_demo`.
- **A demo:** extend `responsive_demo`, or a new `composition_demo`, showing
  SidebarLayout + MasterDetail + FormLayout in one app.

## Implementation Plan

Dependency-ordered; each phase ships and is verified before the next.

### Phase 0: Resolve Decision 1
Settle `CardGrid` vs. `responsive_grid` first — it may delete a widget from
the plan. If `CardGrid` is cut, document `responsive_grid` as the card-grid
answer and move on.

### Phase 1: `PageContainer`
Foundational and dependency-free. Max-width + centering + density padding +
safe-area. Golden + unit test.

### Phase 2: `FormLayout` (Decision 4)
Grows `field()` into aligned rows with responsive columns via `adaptive()`.
Above-field default; optional fixed-gutter alignment.

### Phase 3: `SidebarLayout` (Decision 2)
The flagship. Collapse-only first: docked at Regular/Expanded, toggle-hidden
at Compact, caller-owned `collapsed` Signal, keyboard toggle. Compact/
Regular/Expanded goldens + live resize.

### Phase 4: `MasterDetail` (Decision 3)
Composes SidebarLayout + `list_view` + a selection Signal. Self-contained
Compact swap; document the NavigationStack integration point without building
it.

### Phase 5: Demo + docs
`composition_demo` exercising the set; update `GAP_ANALYSIS.md` Gap 1 and
`LAYOUT_PATTERNS.md`. Retire this plan to `docs/completed/` when done.

### Follow-ups (explicitly deferred)
- SidebarLayout drag-resize (Decision 2, option ii).
- MasterDetail ↔ NavigationStack integration (Decision 3, option ii).
- `CardGrid` card affordances, only if a real need appears (Decision 1).
