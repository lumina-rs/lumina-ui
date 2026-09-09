# Floem Prior-Art Follow-ups

Ranked action list from the Floem deep-dive (2026-07-19). Four analyses compared
Floem's virtual list, style transitions, reactivity granularity, and 2026 style-perf
work against the current Lumina/lumina-ui architecture. The structural conclusion:
Floem's cache identity is the view object, so it needs fine-grained update machinery
to avoid rebuilds; Lumina's cache identity is the stable key string, so rebuilds are
cheap and most of Floem's machinery is not worth importing. What *is* worth acting on
is below, ordered by leverage.

Explicitly rejected (do not revisit without new evidence):

- **Value-or-closure widget APIs** (Floem's `label("x")` vs `label(|| sig.get())`).
  Lumina widgets execute inside a tracking Effect, so the distinction doesn't exist
  here; `&Signal<T>` parameters are two-way bindings, which closures can't express.
- **Per-property style transitions.** Requires rebuilding `Style` as a `dyn Any`
  prop map. Floem's spring is an easing-curve-over-duration that drops velocity on
  retarget; Lumina's integrator-based springs are strictly better. The one real gap
  is covered by item 5.
- **Style-cascade result caching** (their "Faster style v2"). Lumina has no runtime
  cascade; theme resolution bakes into `View` at build time.

---

## 1. Size classes must be a `Computed<SizeClass>` (Phase 2 design constraint) — **done**

Shipped: `src/responsive.rs` holds the ambient change-only `Computed<SizeClass>`
(`docs/completed/RESPONSIVE_DESIGN.md`, Phase 2).

**Problem.** Any build closure that reads `viewport()` raw re-runs the entire app
build on every resize event — during a live drag that is per-frame, and each rebuild
costs ~5 O(tree) walks (`set_root`: keyed snapshot, presence capture, taffy diff,
key collection, visual hashing). The granular-rebuild plan explicitly assumed
resizes are rare; the ambient viewport signal (lumina-ui `307de99`) made them
continuous. This is the same failure Floem fixed in `2b8d8fd1` ("improve style
performance while resizing") by only restyling views subscribed to responsive
selectors.

**Action.** Ship Phase 2 size classes as a change-only `Computed<SizeClass>` derived
from `viewport()` — it fires only on class *transitions*, so a 400-event drag causes
1–2 rebuilds instead of 400. Document raw `viewport()` reads as continuous and
expensive; the blessed responsive API is the class signal.

**Where.** lumina-ui `src/lib.rs:366` (viewport signal), the Phase 2 plan in
`docs/completed/`-adjacent CSS grid plan (lumina `CSS_GRID_EXPOSURE_PLAN.md`).

## 2. Wrapped-text shaping cache keyed by (text, font, width) — **done**

Shipped in lumina 2026-09-08 (`3047857`); design and outcome in lumina
`docs/completed/SHAPE_ONCE_RELAYOUT_PER_WIDTH_PLAN.md`. The cache now keys
on the run without width and holds one shaped buffer that is re-laid-out
per width; measurement reads it in place through a small width → size memo.
On the fixture below a drag frame went from 3.0 ms to 0.17 ms, cold misses
from 120 to one per run, and LRU churn during a drag to zero, with every
lumina-ui golden unchanged.

**Measured 2026-09-08** (headless, lumina main after item 3, release build, real
`TextRenderer`; 40 cards, each a title plus a ~200-character wrapped body,
`compute_layout_with_text` at 800 px then a 60-frame drag 800→1390 in 10 px steps):

| Frame | Layout | Of which shaping | Buffer-cache misses |
|---|---|---|---|
| Steady (same width) | 0.10 ms | 0.09 ms | 0 |
| Drag (new width) | 3.4 ms mean | 98 % | 40 — one per wrapped run |
| Rebuild storm, fixed width (`set_root` per frame) | 0.6 ms | 0.5 ms | 0 |

A width change costs six times a full rebuild, and the cost is entirely shaping.
The ranking in the original audit holds: after item 3, this is the dominant
per-resize-frame CPU item.

**Finding.** The LRU in `TextRenderer` (`BufferCacheKey`, 512 entries) does cover
width-constrained measurement, but its key includes `max_width_bits`, so during a
drag every frame is a miss for every wrapped run and each miss builds a fresh
`Buffer` — re-shaping glyphs whose shaping does not depend on width. The one-off
width entries also churn the LRU (a 25 % eviction every couple of frames), which
is why returning to an earlier width still misses. Taffy asks each wrapped run for
its size ~5 times per layout and the refresh asks once more; those repeats hit the
cache, but every hit deep-clones the `Buffer` (~2 µs per run), about 14 % of a
drag frame.

**Missing primitive.** cosmic-text shapes once and lays out per width:
`Buffer::set_size` only sets `RELAYOUT` and `reset_layout()` clears `layout_opt`,
never `shape_opt`. The cache should key on (text, font params, scale) and hold one
shaped buffer that is re-laid-out at the requested width — line breaking over
already-shaped glyphs — instead of keying on width and shaping from scratch. That
serves the render path too, which fetches buffers through the same cache at the
same widths and pays the same per-frame shaping during a drag. Expected: drag
frames fall from ~3.4 ms toward the rebuild-storm figure, and the LRU stops
churning on transient widths. Secondary: measure from the cached entry in place
rather than cloning the buffer for a size query.

Repro fixture: `View` column of `card-{i}` panels, each with a 16 px title and a
14 px / 20 px-line-height `.text_wrap(None)` body; wrap `TextRenderer::new()` in a
counting `TextMeasurer` and read `buffer_cache_stats()` around each
`compute_layout_with_text` call.

**Original problem.** `TextRenderer::measure_text` with `max_width` created a
temporary buffer, shaped it, and discarded it; during a drag-resize every wrapping
run was shaped twice per frame (taffy's measure closure and
`refresh_wrapped_text_measurements`). Floem's analog: the 100 ms glyph-cache TTL
(`79a6166e`) — don't discard shaping work mid-storm.

## 3. Gate the per-frame layout-tree diff on tree generation — **done**

Shipped in lumina (`layout-diff-gate`): `ViewTree::layout_synced_at` records the
`rebuild_counter` the taffy tree's text-measured styles reflect. A text layout
whose counter matches skips the sizing pre-pass and the keyed diff and runs only
the taffy relayout; `set_root`/`patch_subtree` bump the counter and release the
gate, and the shared-element scratch reflow (which edits the root style in place)
clears it explicitly. The pre-pass and the wrapped-text refresh walk the tree
borrowing `&str` — no per-run `String` clones, no path-key `format!`, and the
cache prunes by moving live entries between maps instead of a cloned key set.
Wrapped-width results live in their own map so a relayout judges wrapping
against the intrinsic width, not the previous frame's wrapped one.

**Problem.** `rebuild_layout_tree_with_text` ran on every `RedrawRequested`:
cleared and rebuilt `view_to_node`/`key_to_id`, computed `layout_hash` per node,
and did two orphan scans — O(tree) per frame even at steady state with one
animation running. On pure-resize/animation frames (no `set_root`/`patch_subtree`)
the taffy tree is structurally identical and only the relayout is needed. The text
collector also cloned every text node's `String` and `format!`ed a path key every
frame.

## 4. `virtual_list` widget; rebase `list_view` onto it — **done**

Shipped 2026-09-07; design and outcome in `docs/completed/VIRTUAL_LIST_PLAN.md`.

**Problem.** The existing `list_view` (lumina-ui `src/widgets/list.rs`,
`visible_range()` at ~1612) already windows rows but bakes `top = i*h - offset`
into style, so every scrolled pixel is a signal change and a full app rebuild.
Floem's design avoids exactly this; ours can too, with less machinery than theirs.

**Design (from the analysis; needs a short design doc per the large-refactor
convention before building):**

- **Window** = quantized `Computed<Range<usize>>` derived from the scroll signal —
  emits only when the first/last visible index changes. Pixel scrolling stays
  render-time (`apply_scroll_offset`, no rebuild); crossing a row boundary rebuilds
  one row.
- **Layout honesty** via two spacer views (before/after extents) inside the
  `scroll_view` content vstack — replaces Floem's taffy space-nodes, and
  window-relative row positions sidestep their float-precision bug at millions of
  items (floem#531).
- **Identity** via `View::key("…-vrow-{data_key}")` — ViewTree key matching replaces
  Floem's entire `Diff`/`apply_diff`/`Scope`-disposal machinery.
- **Extents**: `Fixed(f32)` (O(1)) and `PerItem(fn)` (prefix-sum, cached; rebuild
  only on length change). Implement `scroll_to_index` for variable heights — Floem
  never did (silently no-ops).
- **Viewport discovery** via `ScrollController::update_bounds` in `after_layout`
  (the explicit wiring avoids Floem's fragile clip-rect self-discovery, floem#223).
- **Selection/keyboard** port from `list_view`; selection stays in *data* space
  (u64 ids). Floem's #784/#866/#867/#871 regression cluster came from referencing
  view identity from a virtual list — never do that. Their #873: the list's
  selection handler must not consume clicks meant for item-content controls.

**Named gaps** (not blockers): self-service viewport bounds inside a widget
(external controller wiring covers it; a per-node visible-rect signal would make the
widget self-contained) and a scoped rebuild boundary so a window shift rebuilds only
the list subtree (optimization; quantization already makes rebuilds rare).

## 5. Cross-rebuild style transitions (missing animation primitive)

**Problem.** When a signal-driven rebuild changes a keyed view's *base* style — a
status color, an elevation that isn't one of the interaction states — the change
snaps. Widgets currently dodge this by expressing everything as interaction-state
overrides or the single `value` channel. This is the one case Floem's
transition-as-style-property covers that Lumina doesn't.

**Action.** Engine-side, opt-in per keyed view: `View::animate_style_changes(Transition)`.
At rebuild reconciliation (where presence/FLIP already compares old/new keyed
views), diff the interpolable fields of old vs new base `Style` into a
`StyleOverride` holding the *old* values, store it transiently in
`InteractionContext`, and blend it out 1→0 with a `Spring1D` in
`compute_effective_style` (lumina `view_tree.rs:~3303`). Reuses `StyleOverride`,
`Style::apply_override`, and the spring driver unchanged — no `Style`
restructuring. Velocity-preserving interruption comes free from the integrators.

Smaller sibling: generalize the single `value` spring to named value channels —
several widgets already strain against having exactly one.

## 6. `MotionProfile` as the ambient spring default — **done**

Shipped 2026-09-09. `Renderer::set_default_transition` is the ambient spring;
the app runner feeds it `motion_profile().transition()` before each layout, and
`init_animations_from_tree` resolves every view through
`InteractiveStyles::state_transitions` (per-state override → the view's own
`.transition()` → ambient) and retunes already-tracked springs in place, so a
theme switch changes motion without restarting anything mid-flight. The
twenty hand-threaded `.transition(Transition::response(tc.spring_response,
tc.spring_damping))` calls and the `spring_response`/`spring_damping` fields on
every widget theme struct are gone.

**Finding.** Those calls never worked. `View::transition` wrote the bare
`InteractiveStyles::transition` field, and the renderer's init path only read
the per-state `Option`s, falling back to a hardcoded `Transition::SMOOTH` —
so every theme animated at 250 ms critically damped, including Ember's
underdamped 0.35/0.85 and Solstice's 0.20. The field is now
`Option<Transition>` so "unset" and "explicitly SMOOTH" are distinct, and the
explicit `Transition::SNAPPY` on the split-view divider and XY pad, also
silently ignored before, now applies.

**Problem.** Every widget hand-threaded theme motion into each
`.transition(Transition::response(tc.spring_response, tc.spring_damping))` call.
Floem got this right structurally: motion should be settable centrally by the
design language, not repeated at every callsite.

## 7. Delete the unused explicit-animation exports

`Animated<T>`, `AnimationGroup`, `Spring2D`, `Tween` in lumina-ui
`src/animation.rs` are exported (`lib.rs:80`) with **zero consumers** — no widget or
example uses them, and nothing ticks their `update(dt)` from the app loop. The
engine's declarative channels won. Delete them, or keep only what a named upcoming
consumer needs. Dead exports are API surface someone will build on by accident.

---

## Record correction

The glitch-free reactive core is **not** on lumina main — it lives unmerged on the
`reactive-core` branch (worktree `<workspace>/lumina-reactive-core`, at `4f3cbfc`:
push-pull mark-and-sweep, lazy `Computed`, randomized-DAG proptest). Main carries
only the change-only `Computed` half (`adb3e2a`/`c8b44aa`). Items 1 and 4 depend
only on change-only `Computed`, which is merged; neither blocks on the branch.
