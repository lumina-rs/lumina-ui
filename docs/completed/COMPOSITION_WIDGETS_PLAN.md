# Page Composition Widgets

Design of record for lumina-ui's page-composition layer — the reusable page
structures that today every app rebuilds by hand from raw `vstack`/`hstack`.
Closes Gap 1 of `docs/analyses/GAP_ANALYSIS.md`, and consumes the responsive
primitives (`adaptive()`, `width_class()`, `responsive_grid()`) shipped by
`docs/completed/RESPONSIVE_DESIGN.md`.

**Status:** IMPLEMENTED and shipped in `src/layout/composition.rs`, exported
from the crate root and prelude; retired here. `examples/composition_demo.rs`
exercises all four widgets as one app shell across breakpoints. What changed
between this design and the shipped code is recorded in *Implementation notes*
at the end.

## Problem

Every application needs the same handful of page structures — sidebar +
main content, a max-width centered body, a labelled form, a list-detail
split. Each is rebuilt from scratch with raw stacks, and most get the same
things wrong: content stretches edge-to-edge on an ultrawide monitor, spacing
drifts off the theme scale, forms misalign, and nothing adapts when the window
narrows. `SidebarLayout` alone is ~200 lines of careful `split_view` wiring in
an app that hand-rolls it.

These are not app-specific — they are general-purpose patterns, and they are
where the responsive work pays off. The `adaptive()` builder and size classes
exist; nothing yet consumes them at the page level.

## Design Goals

1. **Compose primitives, don't reinvent them.** Each widget is a thin,
   opinionated arrangement over existing pieces — `split_view`, `field`,
   `responsive_grid`, `list_view`, `panel`, the stacks, CSS Grid — plus the
   responsive layer. No new layout math the engine already does.
2. **Responsive by default.** A composition adapts across size classes with
   no per-app wiring: the sidebar collapses when narrow, the form drops to
   one column, the grid recounts columns. Opt out, don't opt in.
3. **Theme-native.** All spacing from `ThemeSpacing`, all surfaces from
   semantic tokens, density-aware. A composition widget that hardcodes
   `24.0` is broken (see `docs/reference/DESIGN_GUIDE.md`).
4. **State stays the caller's — with a simple default.** Mutable state is a
   caller-owned `Signal` when the app wants to drive or persist it, and a
   plain initial value otherwise, mirroring `split_view`'s
   `.ratio()`/`.initial_ratio()` (Decision 5).

## Scope

Four widgets, in dependency order. (`CardGrid` was considered and cut —
`responsive_grid()` already is it; Decision 1.)

| Widget | One-line role | Builds on |
|--------|---------------|-----------|
| `PageContainer` | Max-width, centered, density-padded body wrapper | stacks, `Style::max_width`, `safe_area_insets()` |
| `FormLayout` | Grid-aligned label/field pairs, responsive columns | CSS Grid `Auto`/`Fr` tracks, `field()`, `width_class()` |
| `SidebarLayout` | Collapsible + drag-resizable sidebar + main | `split_view()`, `adaptive()`, `width_class()` |
| `ListDetail` | List/tree + detail, selection-bound, nav-pushing on mobile | `SidebarLayout` + `list_view` + `NavigationStack` |

**Where it lives:** a new `src/layout/composition.rs` submodule. `layout/` is
already a directory module (`layout/mod.rs` is over the 1000-line limit, so
nothing new goes into `mod.rs`), and Gap 1 scopes these to `layout/`.
Re-export the public surface from the crate root and prelude, as `responsive`
does.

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

### `FormLayout` — grid-aligned label/field pairs

`field()` today is a caption stacked above its content, gap 4 — no alignment,
no columns. `FormLayout` is the grown-up version, built on **CSS Grid** so
the layout engine does all the sizing:

```rust
form([
    field("Name", text_input(&name)),
    field("Email", text_input(&email)),
    field("Notes", text_area(&notes)),
])
.columns_when_wide(2)   // one pair-column Compact, two Regular/Expanded
.build()
```

- **Aligned gutter comes free from the grid.** A `[GridTrack::Auto,
  GridTrack::Fr(1.0)]` template puts labels in an `Auto` column that the
  engine sizes to the widest label at layout time, and fields in the `Fr`
  column that fills. No build-time text measurement, no app-level measure
  pass — the `Auto` track *is* the measurement.
- **Multi-column pairs are the same mechanism.** `columns_when_wide(2)` is a
  `[Auto, Fr, Auto, Fr]` template — two label/field pairs per row — not a
  separate code path.
- **Compact collapses to stacked.** At Compact the template becomes a single
  `[Fr(1.0)]` column with labels above fields (today's `field()` shape),
  selected by `width_class()`. This is the responsive default and what a
  narrow screen needs anyway.
- **Section grouping** uses a `section()`-style header row spanning all
  columns, with `ThemeSpacing` gaps for rhythm.

### `SidebarLayout` — the flagship

The most common desktop structure, and the one that most needs the responsive
layer: a navigation/sidebar pane beside main content that is **drag-resizable
when docked and collapses when the window is narrow** (Decision 2).

```rust
sidebar_layout(nav_pane, main_content)
    .sidebar_width(&width)      // controlled: persistable Signal<f32>
    // ...or .initial_width(240.0) for the uncontrolled case
    .collapsed(&collapsed)      // controlled Signal<bool>, toggle binding
    .build()
```

- **Docked, drag-resizable at Regular/Expanded.** The docked layout is a
  `split_view` — drag divider, min/max widths — with the divider position
  bound to `sidebar_width` so the app can persist it across sessions.
- **Collapses at Compact.** `width_class()` drives it: at Compact the sidebar
  is hidden by default and surfaced on demand as a drawer via a toggle; the
  toggle flips `collapsed`. This responsive collapse is why SidebarLayout is a
  composition widget and not just a bare `split_view`.
- **Keyboard toggle** flips `collapsed` through a standard shortcut.

### `ListDetail` — list + detail, selection-bound

The mail-app / file-browser pattern: a list or tree on the left, a detail view
on the right, bound by a selection `Signal`. Its two form factors share that
Signal as the single source of truth.

```rust
list_detail(&selection, list_pane, |selected| detail_for(selected))
```

- **Expanded/Regular: side-by-side.** A `SidebarLayout` (list = sidebar,
  detail = main). No navigation runtime involved — a desktop-only app that
  never renders at Compact never touches nav.
- **Compact: push a detail screen (Decision 3).** Selecting an item pushes the
  detail as a real screen on the ambient `NavigationStack`, with the slide
  transition and a working system/hardware back. This is the native mobile
  pattern and it makes the OS back button meaningful — which the discarded
  "clear-selection-is-back" swap never did.
- **Requires nav lazily (Decision 3b).** The Compact push needs a
  `NavigationStack` in scope; a widget rendered only at Regular/Expanded never
  requires one. Rendering at Compact without a nav stack is a
  misconfiguration, handled without panicking (log + degrade, not crash).
- **Selection binding:** `&Signal<Option<Id>>` (aligns with `SelectionState`
  and the list widgets), or the uncontrolled initial-value form.

> **External dependency — mobile back, honestly.** The navigation runtime
> now has a central back dispatcher (`src/back.rs`, per
> `NAVIGATION_PLAN.md`): desktop back sources (Escape, mouse back) reach
> overlays and `NavPath::system_back()` automatically, and ListDetail's
> compact detail pane can register its own tree-resident
> `BackHandlerRegistration` — its position in the tree gives it correct
> precedence (inside the screen, so it closes before the stack pops) with
> zero per-app wiring. Still external: the browser and Android back
> *emitters* into that dispatcher, and the interactive finger-tracking
> **swipe-back gesture**, deferred to lumina's `ScreenTransition` Phase 4.
> Named here rather than worked around.

---

## Decisions (resolved)

**Decision 1 — `CardGrid`: cut.** `responsive_grid()` already computes
auto-fill columns from the container via lumina's CSS Grid
(`repeat(auto-fill, minmax(min, 1fr))`); that *is* a card grid. A second
widget would duplicate it. `responsive_grid` is documented as the card-grid
answer; card "affordances" (per-card padding/click) are just properties of the
Views passed in. *Rejected:* a thin card-chrome wrapper, and a rename — both
add surface for no capability.

**Decision 2 — SidebarLayout: collapse + drag-resize.** The docked pane is a
`split_view` (drag divider, persistent `sidebar_width`) that collapses to a
toggle-drawer at Compact. *Rejected:* collapse-only with a fixed width — it
shipped faster but left the standard desktop drag-resize on the table, and
reusing `split_view` makes the richer version cheap.

**Decision 3 — ListDetail on Compact: NavigationStack push.** Selecting
pushes the detail as a real screen with slide + working system back.
*Rejected:* the self-contained "clear selection = back" swap — it has no mobile
back affordance (the OS back button does nothing) and is a desktop-only story.
*Revisit before Phase 3 (ListDetail):* the back dispatcher removes the
rejection's premise — a self-contained swap can now register a
`BackHandlerRegistration` and the OS back button clears the selection with
correct precedence, no ambient nav stack required. That would also dissolve
Decision 3b's lazy-nav requirement. Weigh push-with-transition against the
now-viable self-contained swap when ListDetail is built.

**Decision 3b — nav dependency: required lazily.** ListDetail uses the
ambient `NavigationStack` for its Compact push only; Expanded/Regular is a pure
split needing no nav. *Rejected:* "nav if present, else swap" — it reintroduces
the weak swap path and doubles the Compact code.

**Decision 4 — FormLayout: grid-based aligned form.** A CSS Grid with an
`Auto` label track and `Fr` field track; `[Auto, Fr, Auto, Fr]` for
multi-column; stacked `[Fr]` at Compact. The engine's `Auto` track sizes the
gutter to the widest label at layout time, so the "measurement pass" this plan
originally flagged as a non-goal **does not exist** — it was reasoned from
flexbox before connecting to the shipped CSS Grid work. *Rejected:*
stacked-only (leaves the dense desktop form unbuilt though it's now cheap) and
a fixed-width gutter (worse than the free auto-sized one).

**Decision 5 — state: mirror `split_view` (controlled + uncontrolled).** Each
stateful widget accepts either a caller-owned `&Signal` (persist/drive it) or a
plain initial value (widget owns an internal Signal), exactly as `split_view`
does with `.ratio()`/`.initial_ratio()`. *Rejected:* controlled-only — more
uniform, but adds a `Signal::new()` line to trivial uses and diverges from the
established precedent.

## Non-goals

- **No new layout-engine work.** Everything composes existing lumina layout,
  including CSS Grid's content-sized tracks. Should a genuine primitive gap
  appear, name it and stop — per "Missing Primitives Over Workarounds" —
  rather than approximating.
- **No responsive spacing tokens.** Deferred with Gap 4; compositions use the
  existing density-scaled spacing.
- **No content patterns** (empty states, skeletons) — that's Gap 6, separate.
- **No navigation-runtime work.** ListDetail consumes `NavigationStack` as
  it stands; the OS-back auto-hook and interactive swipe-back are the nav
  runtime's / lumina engine's to deliver (noted above), not this plan's.

## Testing

- **Unit:** each widget is a function of its Signals and the viewport, so
  drive `viewport().set(...)` and the state signals and assert structure — the
  `RESPONSIVE_DESIGN.md` pattern. Assert the responsive pivots: sidebar docked
  at Regular / drawer at Compact, form one-column vs. two, ListDetail
  side-by-side at Expanded vs. push at Compact.
- **Golden images:** one per widget at `Viewport::FALLBACK` (Regular), plus
  Compact and Expanded goldens for SidebarLayout and ListDetail where the
  pivot is the whole point.
- **Live resize:** verify each across breakpoints with
  `scripts/interact_and_capture.sh --resize` (or the devtools `resize` MCP
  tool), pixel-scanning the pivot as done for `responsive_demo`. ListDetail
  on Compact additionally exercises a real nav push/pop.

## Implementation Plan

Dependency-ordered; each phase ships and is verified before the next.

### Phase 1: `PageContainer`
Foundational and dependency-free. Max-width + centering + density padding +
safe-area. Golden + unit test.

### Phase 2: `FormLayout`
CSS-Grid form: `[Auto, Fr]` aligned gutter, `[Auto, Fr, Auto, Fr]` multi-column
via `columns_when_wide`, stacked `[Fr]` at Compact through `width_class()`.
Section headers span the grid. Golden at each column mode + unit tests.

### Phase 3: `SidebarLayout`
The flagship. `split_view`-backed docked pane with persistent `sidebar_width`
(controlled or `initial_width`), collapsing to a toggle-drawer at Compact,
keyboard toggle on `collapsed`. Compact/Regular/Expanded goldens + live resize.

### Phase 4: `ListDetail`
Composes SidebarLayout + `list_view` + selection Signal for Expanded; pushes
the detail on the ambient `NavigationStack` at Compact (required lazily,
degrade-not-crash when absent). Verify the desktop split and a real mobile
push/pop. Document the app-side `system_back()` wiring the OS back needs until
the engine auto-hook lands.

### Phase 5: Demo + docs
`composition_demo` exercising the set across breakpoints; update
`GAP_ANALYSIS.md` Gap 1 and `LAYOUT_PATTERNS.md`. Retire this plan to
`docs/completed/` when done.

### External dependencies (tracked, not built here)
- Browser and Android back emitters (the desktop back dispatcher exists —
  ListDetail registers a `BackHandlerRegistration` and both platforms light
  up when their emitters land) and interactive swipe-back — navigation
  runtime / lumina `ScreenTransition` Phase 4.

---

## Implementation notes (as shipped)

Where the shipped code diverges from the design above, and why:

- **`SidebarLayout` uses `open` polarity, not `collapsed`.** The Compact drawer
  is a `PresentExt` drawer whose `visible` `Signal` is written on
  backdrop-dismiss and must read `true` = shown; the caller `Signal` drives it
  directly, so one `open` `Signal` governs both docked visibility and the drawer
  with no inversion or build-created state.
- **The keyboard toggle is app-level, not widget-owned.** Key events dispatch
  only to the focused view, never bubbling to an ancestor layout, so a
  focus-independent ⌘/Ctrl-B belongs to an app `global_shortcut`. The Compact
  toggle button is focusable, so Enter/Space still work.
- **`split_view` gained a fixed-pixel mode (`first_size`).** A docked sidebar
  wants a pixel width that holds as the window resizes; `split_view` was
  ratio-only, which would scale the sidebar with the window. `SidebarLayout`
  (and `ListDetail`'s wide split) build on the new mode.
- **Decision 3's "ambient NavigationStack" does not exist — ListDetail pivoted
  to the back dispatcher.** Navigation is explicitly wired and `NavPath<R>` is
  generic over the app's route enum, unreachable from a generic widget. Instead
  the Compact detail registers a `BackHandlerRegistration`, so a platform back /
  Escape clears the selection and returns to the list — no ambient nav, correct
  precedence against overlays. ListDetail composes `split_view` directly (not
  `SidebarLayout`, whose only extra is a Compact drawer ListDetail replaces).
- **Two adjacent fixes the widgets depend on.** `list_view` now **fills its
  container by default** (a measured-viewport primitive feeds its laid-out
  height back after layout) rather than needing a magic `viewport_height`; and
  `page()` **fills its height** so a filling child stretches to it. Both are
  documented in `docs/reference/LAYOUT_PATTERNS.md` ("Filling children need a bounded
  parent").
