# Virtual List Plan

Design of record for item 4 of `docs/analyses/FLOEM_FOLLOWUPS.md`: a `virtual_list`
widget whose rows rebuild only when the visible window crosses a row-block
boundary, with `list_view` rebased onto it. Written before implementation so the
direction could be vetted cheaply; the staging section was the work order. The
*Outcome* section at the end records where the built thing differs.

## Problem

`list_view` (`src/widgets/list.rs`) windows its rows but bakes
`top = i * h - offset` into each row's style and reads the scroll signal with a
tracking `get()` at build. Every scrolled pixel is therefore a signal change and
a full app rebuild (five O(tree) walks in `set_root`). `scroll_view` has the
same shape: its content moves at render time through the tree's scroll-offset
map, but its build reads the signal (tracked) to place the scrollbar thumb, so it
too rebuilds the whole app per scrolled pixel. The ScrollController's
`detect_changes` documents this as intended for manual loops; under the app
runner it is pure waste.

## Verified constraints

Facts this design rests on, checked against current code (lumina `4dc6960`,
lumina-ui `72aeda0`):

- **Change-only `Computed` is on lumina main.** `Computed::recompute` bumps its
  version only when the value differs; an `Effect` in `Check` state skips its
  callback when no source version changed (`src/api/state/{computed,effect}.rs`).
  The glitch-free core merged in `a81ff05`; FLOEM_FOLLOWUPS' "record correction"
  is stale.
- **A `SourceEdge` holds a strong `Rc` to its source** (`node.rs:89`). A
  `Computed` created inside a build closure stays alive as long as the effect
  tracks it, so the window can be a per-build `Computed` capturing that build's
  item slice and extents. No persistent Computed with mutable inputs is needed.
- **`component(key, build_fn)` is the scoped rebuild boundary**
  (`src/component.rs`, since `7323c6e`). Signals read inside re-run only that
  closure; the runner patches the subtree with `ViewTree::patch_subtree`. The
  "scoped rebuild boundary" gap named in FLOEM_FOLLOWUPS is already closed.
- **The scroll-offset map is a generic render-time translate.** Scene
  generation applies a view's offset to its *children* whenever an entry exists,
  independent of `Overflow` (`view_tree_scene.rs:1297`); hit-testing reads the
  same map (`view_tree_render.rs:254`). Both `set_root` and `patch_subtree`
  restore entries by key (`view_tree.rs:702,761`). A keyed holder around the
  scrollbar thumb can therefore be driven per frame with
  `set_scroll_offset_current_by_key`, exactly like scroll content, with zero
  engine changes.
- **Clicks target the nearest interactive ancestor** and do not bubble
  (`view_tree_events.rs:1427`, `call_handler`). A row's `on_click` fires for
  clicks on its passive content and never for clicks on a button inside the
  row. This is floem#873's fix for free.
- **Frame order** (`app.rs:1760–1970`): events → partial-update drain →
  full-rebuild check → tick loop → `after_tick` → `frame` → layout →
  `after_layout` → render. A window shift produced by a physics tick is stashed
  during the tick and patched on the *next* frame's drain.
- **`scroll_view`'s content node lays out as a row** (`chrome.rs:107`); a
  virtual list's content must be an explicit column.
- **Fill-mode height discovery exists**: `register_measured_viewport` pushes a
  keyed viewport's laid-out height into a signal after every layout
  (`lib.rs:455`, `app.rs:1967`).
- **`ListView::pool` and `ScrollController::needs_rebuild` have no consumer
  outside `list.rs`.** Manual loops are not a live use case.

## Design

Five pieces. The first three make `scroll_view` itself stop rebuilding on
scroll and are what `virtual_list` composes; they are worth shipping on their own.

### 1. Runner-driven scroll containers

`register_scroll_container` (`lib.rs:426`) today records `viewport_key →
Signal<Scroller>` for focus reveal only. It grows into the single registry of
scroll containers the runner drives each frame:

```rust
pub struct ScrollContainer {
    pub viewport_key: String,
    pub content_key: String,
    pub signal: Signal<Scroller>,
    /// Where the scrollable extent comes from after layout.
    pub extent: ExtentSource,
    /// Keyed holders translated per frame to place scrollbar thumbs.
    pub thumbs: Vec<ThumbDrive>,
}
pub enum ExtentSource {
    /// Taffy's content size of the viewport node (`scroll_view` in fill mode).
    Measured,
    /// Known analytically (`virtual_list`: sum of row extents) or set
    /// explicitly by the caller (`scroll_view` fixed mode) — width, height.
    Fixed(f32, f32),
}
pub struct ThumbDrive { pub holder_key: String, pub axis: ScrollAxis, pub travel: f32 }
```

The runner, for every registered container whose keys are in the tree:

- **after tick**: `set_scroll_offset_current_by_key(content_key, -x, -y)`, then
  for each thumb `set_scroll_offset_current_by_key(holder, 0, ratio * travel)`
  with `ratio = offset / max_scroll` on its axis. Missing keys are skipped, so a
  stale registration is inert (same contract as `apply_measured_viewports`).
- **after layout**: read the viewport rect (and content size when
  `Measured`) and push bounds into the Scroller with `set_quiet` when they
  differ by more than 0.5px. This is `ScrollController::update_bounds`
  generalized; that method stays as a thin wrapper for existing callers.

`scroll_view` and the app root register through this path; the root's private
`after_tick`/`after_layout` closures and its `Rc<Cell<f32>>` bounds plumbing
(`app.rs:840–900`) go away. The `apply_scroll_offset*` helpers become
redundant and are deleted along with their four example call sites
(pre-1.0). Consumers who still call `update_bounds` in `after_layout` set the
same values twice; harmless.

Physics stays where it is: `ScrollController::tick` in the app's `on_tick`.
Moving physics into the registry is a follow-up (see *Follow-ups*), because
any consumer wiring both would double-integrate.

### 2. Render-time scrollbar thumb

`scrollbar_view` (`list.rs:264`) and `scrollbar_view_horizontal`
(`scroll_view.rs:816`) stop baking `thumb_y`/`thumb_left` into style. The
thumb sits at track origin inside a keyed holder
(`{prefix}-scrollbar-thumb`, `{prefix}-scrollbar-h-thumb`) and the function
returns the `ThumbDrive` for the registry. The unified-controller hit math
already recomputes thumb position from the signal in its handlers, so drag and
track-click are unaffected. Callers (`scroll_view`, `table`, `tree_view`,
`list_view`) drop the `scroll_offset` argument; `table` and `tree_view` keep
their style-baked rows and register their thumb the same way.

### 3. `scroll_view` stops tracking the scroll signal

With content and thumb both render-time, the only build-time reads of the
Scroller are the overscroll-mode sync (becomes `get_untracked` + `set`) and the
Glow-mode edge intensities. Glow reads go through a per-build
`Computed<[u8; 4]>` that quantizes intensities to 1/32 steps, so a Glow-mode
view rebuilds only while an edge is actually lit and never during plain
scrolling. `ScrollViewBuilder::controller` reads bounds with `get_untracked`
(the `ScrollController` getters are tracking and would otherwise re-subscribe
the build).

`ScrollController::offset()` and friends remain tracking on purpose: a build
that displays the offset opts into per-pixel rebuilds explicitly.

### 4. `virtual_list`

New module `src/widgets/virtual_list.rs`. The windowing primitive: rows from a
shared slice, a quantized window, honest spacers, keyed rows, composed on
`scroll_view`. No selection, no keyboard model — that is `list_view`'s layer.

```rust
/// Persistent state — construct once, hold across rebuilds.
#[derive(Clone)]
pub struct VirtualListState {
    scroll: ScrollController,            // Scroller + scrollbar signals, tick()
    viewport_height: Signal<f32>,        // fed by register_measured_viewport
    layout: Rc<RefCell<Option<RowLayout>>>, // extents cache, for scroll_to_index
}
impl VirtualListState {
    pub fn new() -> Self;
    pub fn tick(&mut self, dt: f32);                     // forwards to the controller
    pub fn scroll_to_index(&self, index: usize, animated: bool) -> bool;
    pub fn scroll_signal(&self) -> &Signal<Scroller>;
    pub fn offset(&self) -> f32;                         // untracked
}

pub enum RowExtent<T> {
    Fixed(f32),
    PerItem(Rc<dyn Fn(&ListItem<T>) -> f32>),
}

pub fn virtual_list<T, F>(
    state: &VirtualListState,
    items: impl Into<Rc<[ListItem<T>]>>,
    row: F,
) -> VirtualList<T, F>
where
    T: 'static,
    F: Fn(usize, &ListItem<T>) -> View + Clone + 'static;

impl VirtualList {
    pub fn key(self, key: impl Into<String>) -> Self;   // default: generate_widget_key("virtual-list")
    pub fn extent(self, extent: RowExtent<T>) -> Self;  // default Fixed(44.0)
    pub fn overscan(self, rows: usize) -> Self;         // default 8; also the window quantum
    pub fn viewport_height(self, px: f32) -> Self;      // opts out of fill
    pub fn show_scrollbar(self, bool) -> Self;
    pub fn theme(self, &dyn Theme) -> Self;
    pub fn overscroll(self, ScrollOverscroll) -> Self;
    pub fn build(self) -> View;
}
```

**State by construction.** The window cannot exist without a scroll signal, so
the state is a required argument (`WIDGET_AUTHORING.md` §1). Goldens build a
fresh `VirtualListState::new()` in the scene; there is no `_static` variant to
forget. Momentum and animated `scroll_to_index` need `state.tick(dt)` from the
app's `on_tick`, the same one-liner every scroll container needs today; wheel
and keyboard scrolling work without it.

**Items** are `Rc<[ListItem<T>]>`. `component` requires a `'static` build
closure, so the widget must share ownership; `Vec` and `&[T]` convert (the
latter clones), and holding an `Rc` outside the build makes the per-rebuild
cost O(1). `ListItem::id` is the row identity — keys are
`{list_key}-row-{id}` — so interaction state (hover, press) and presence follow
the datum across window shifts and insertions, never the index (floem#867).

**Extents.** `RowLayout` holds `total` and, for `PerItem`, f64 prefix sums
(`tops[i]`) computed once per `Rc` identity + length and cached in the state;
`Fixed` is arithmetic. `row_at(y)` is a division or a binary search. f64 keeps
a million-row sum exact; taffy positions are f32 regardless (see *Precision*).

**Window.** Inside `build`, a per-build `Computed<Range<usize>>`:

```rust
let window = Computed::new(move || {
    let offset = scroll.get().offset().max(0.0);       // tracked
    let vh = viewport_height.get().max(1.0);           // tracked
    let first = layout.row_at(offset);
    let last = layout.row_at(offset + vh);
    let q = overscan.max(1);
    let start = (first / q).saturating_sub(1) * q;
    let end = (((last / q) + 2) * q).min(len);
    start..end
});
let range = window.get();                              // the only tracked read in the build
```

The Scroller signal fires on every physics tick; the Computed recomputes
(O(log n)) and, when the range is unchanged, the component effect is skipped at
zero rebuilds. Crossing a block boundary (every `overscan` rows) rebuilds the
list's subtree only.

**Structure.** `component(list_key, build)` wraps everything so the window
shift patches only this subtree:

```
component(list_key)
└─ scroll_view(content).key_prefix(list_key).external_bounds().fill()|.viewport_height()
   └─ scroll-content (row)
      └─ vstack (column, width 100%)  [key {list_key}-rows]
         ├─ lead spacer   height = top(start)          [key {list_key}-lead]
         ├─ row(start) … row(end-1)  each height = extent(i), keyed by id
         └─ trail spacer  height = total - top(end)    [key {list_key}-trail]
```

The two spacers keep the content node's laid-out height equal to the full
extent, so taffy's content size, the scrollbar ratio, focus reveal, and nested
scroll arbitration all see the true extent. Rows are flow-positioned; their
own styles never carry a large `top`. Bounds are registered as
`ExtentSource::Fixed(0, total)` and the viewport height comes from
`register_measured_viewport` on `{list_key}-scroll-viewport`, seeded from the
ambient viewport on the first frame as `list_view` does now. `scroll_view` is
built in `external_bounds` mode; the registry sets bounds after layout.

**Runner change.** So that a window shift produced by a physics tick lands in
the same frame, the partial-update drain moves from before the tick loop to
after `after_tick` (before layout). Event-driven partial updates are drained
there too, one step later in the same frame than today. The full-rebuild check
stays where it is. Without this, fast momentum scrolling shows the previous
window for one frame; `overscan` hides it at typical speeds, but the drain
position is the honest fix and is a ten-line move in `app.rs`.

### 5. `list_view` rebased

`list_view` becomes the selection/keyboard layer over `virtual_list`, in a
`list.rs` that is now short:

```rust
#[derive(Clone)]
pub struct ListState {
    pub rows: VirtualListState,
    pub selection: Signal<SelectionState>,
}
pub fn list_view<T, F>(state: &ListState, items: impl Into<Rc<[ListItem<T>]>>, render: F)
    -> ListView<T, F>
where F: Fn(&T, bool) -> View + Clone + 'static;
// builder: .key .item_height .row_extent .viewport_height .striped .show_scrollbar
//          .theme .overscroll .on_activate .build
```

- The row closure adds selection/stripe background, hover and selected
  `StyleOverride`s, `Role::ListItem` with position label, `on_click_event`
  (plain → single, Cmd/Ctrl → toggle, Shift → range) and `on_double_click`
  → `on_activate`. Modifier handling is documented today and not implemented;
  the rebase implements it.
- A focusable wrapper around the `virtual_list` carries `on_key_down`:
  arrows, Page Up/Down (page = viewport / mean extent), Home/End, Cmd/Ctrl+A,
  Escape, Enter → activate. Navigation calls `rows.scroll_to_index(i, false)`.
  The wrapper is an ancestor of `scroll_view`'s viewport, so it sees keys first
  and `scroll_view`'s line/page handler never competes.
- `SelectionState` gains index-based `select_range_between(anchor_idx,
  target_idx, id_at)` and `select_all_by(len, id_at)` so a Shift-click or
  Cmd+A on a million rows does not allocate an id `Vec` per keypress; the
  slice-based methods stay for small callers. Index lookups by id are O(n) on
  key events only, never at build.
- Dropped: `.selection()`, `.scroll()`, `.scrollbar()`, `.controller()`,
  `.fill()`, `.pool()`, `.dark()`, `.light()`, `.glow_color()`. State comes by
  construction; fill is the default with `viewport_height` opting out; the view
  pool has no consumer and rebuilds are now rare; theme comes from
  `.theme()` or the ambient context.

Consumers updated: `examples/list_demo.rs` + `example_scenes/list_demo.rs`,
`list_view_fill_demo.rs`, `list_activate_demo.rs`, `composition_demo.rs`,
`layout/composition.rs` (doc example + test), `widgets_demo/data.rs`,
`example_scenes/mod.rs`, `tests/golden/scenes.rs`, and lumina-builder
`src/canvas.rs` (one site). Each is a state construction plus `Rc` items.

## Precision

With honest spacers, taffy positions row `i` at `top(i)` in f32 and the
compositor subtracts the offset in f32. Integer pixel positions stay exact up
to 2²⁴ px (≈380k rows of 44px); beyond that positions snap to 2px, then 4px
near 1.5M rows. FLOEM_FOLLOWUPS' claim that window-relative *row* positions
sidestep floem#531 is not quite right: the row's own `top` is small, but the
spacer above it is not, and taffy sums them. The real sidestep is
window-relative *content* (content node the size of the window, translate
`window_top - offset`, bounds analytic), which trades layout honesty for exact
positions at any count and couples the translate to the patch frame. Not
built now; named under *Follow-ups* with its trigger.

## Staging

Each step compiles, passes tests, and stands alone.

1. **Split `list.rs`** mechanically: `widgets/scrollbar.rs` (`ScrollbarState`,
   `ScrollbarConfig`, both `scrollbar_view` fns), `widgets/scroll_controller.rs`
   (`ScrollAxis`, `ScrollController`, Scroller re-exports). `widgets::` paths
   unchanged. No behavior change.
2. **Registry + thumb + untracked `scroll_view`** (§1–3). Root scroll goes
   through the registry; `apply_scroll_offset*` deleted with its example call
   sites; `table`/`tree_view` pass through the new `scrollbar_view` shape.
   Goldens: no thumb sits anywhere but the origin in a golden scene, so no
   pixel change is expected; verify.
3. **`virtual_list`** (§4) with the drain move, unit tests, and a
   `virtual_list_demo` example (100k rows, mixed extents, jump keys) verified
   through the MCP server with frame stats showing zero rebuilds during a
   steady scroll.
4. **`list_view` rebase** (§5), consumers, goldens re-recorded and inspected,
   `LAYOUT_PATTERNS.md` and `IMPLEMENTATION_PLAN.md` §3.8 updated, lumina-builder
   call site.
5. **Retire** this plan to `docs/completed/` and mark item 4 done in the
   Floem analysis pointer.

## Tests

- Window quantization: boundaries, empty list, viewport taller than content,
  negative (bounce) offsets clamp to row 0, `overscan` = 1 degenerates to
  per-row.
- Extents: `PerItem` prefix sums and `row_at` binary search at edges;
  `scroll_to_index` minimal-reveal for variable heights; cache invalidation on
  `Rc` identity change.
- Reactive: a `Computed` window created in a build survives across ticks and
  suppresses the effect when unchanged (asserted with an effect run counter).
- Registry driver: content offset and thumb translate applied by key; bounds
  pushed after layout; stale keys inert.
- Selection: modifier clicks; index-based range/all; child button click does
  not select its row (tree-level test through `handle_pointer_*`).
- Goldens: `list_basic`, `list_with_selection`, `list_striped`, `list_dark`
  re-recorded and inspected; a new `virtual_list_variable_extents` scene.

## Open decisions

- **Two names or one.** Recommendation: keep both. `virtual_list` is the
  windowing primitive (rows only); `list_view` is the selection-aware control
  on top. `table` and `tree_view` can rebase on the primitive later without
  inheriting list semantics.
- **Drain position.** Recommendation: move the partial-update drain after the
  tick loop (§4). The alternative, a second drain, is the same cost and leaves
  two sites to reason about.
- **Default `overscan`.** Recommendation: 8 rows. Rebuild every ~350px at
  44px rows; 8–16 extra rows rendered per side, invisible cost.
- **Plan location.** lumina-ui owns every touched piece (runner, registry,
  widgets); no lumina change is required. The plan lives here.

## Follow-ups (not in this plan)

- **Physics in the registry.** The runner ticking every registered Scroller
  would remove the `on_tick(controller.tick)` line from every app, but
  `ScrollController::tick` must then stop integrating or consumers wiring both
  double-step. Do it as its own change with the controller split into
  physics/fade halves.
- **Window-relative content** for lists past ~400k rows (see *Precision*).
  Trigger: a real consumer with that many rows.
- **`table` and `tree_view` rebase** onto `virtual_list`; both still bake row
  positions and track the Scroller at build.
- **Measured (content-sized) row heights.** Out of scope; extents are
  model-driven by design, as in every production virtual list.

## Outcome

Shipped on the `virtual-list` branch (2026-09-07), in the five staged commits.
Where the code differs from the design above:

- **Window quantization** is per edge: the window changes when *either* the
  leading or the trailing visible row crosses a block boundary, so at the
  default `overscan` of 8 a list rebuilds roughly every four rows scrolled,
  not every eight. The tests in `virtual_list.rs` state the exact ranges.
- **Scrollbar fade** is read through a 1/16-step Computed in `scroll_view`;
  without it a fade re-ran the list's build once per tick. A fade still costs
  a few subtree patches; a render-time opacity channel would remove them.
- **Hit-testing ignores `z_index`**, so `scroll_view` had to order its
  viewport before its scrollbars; the bars painted over the viewport but never
  received the pointer. The engine gap stands: paint order honors z-index,
  hit order does not.
- **A wheel step now marks scrollbar activity.** A discrete wheel never feeds
  the velocity estimator, so the fade timer slept through mouse-wheel input.
- **Headless rendering of cached scroll content** was blank, so no scroll view
  had ever been golden-testable; lumina `77c5faf` (branch
  `headless-scroll-content`) strips scroll keys on the headless path. The list
  goldens and the inspector/profiler goldens depend on it.
- **Rows own their highlight.** Interactive styles make a view a hit target, so
  the row's handlers and its highlight must be one view; the theme's inset is a
  margin, not a wrapper.
- **`ListState::with_selection`** exists for a list whose selection another
  widget shares (the composition demo's nav).
- **`external_bounds()`** on `scroll_view` stays as the "measure even though I
  gave you sizes" switch, because lumina-builder calls it; `fill()` no longer
  implies it.
- **lumina-builder** has one `list_view` call (`src/canvas.rs`) to move to the
  new shape at merge time.
