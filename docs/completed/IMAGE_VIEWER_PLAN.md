# Image Viewer Plan

> **Status:** COMPLETE 2026-09-23. The library, the detail pane, the info panel and its navigator are in `src/example_scenes/image_viewer/`.
>
> **Goal:** close Gap 7 with a complete application — a photo library that browses a folder of images as a grid, opens one full-screen with pan and zoom, and shows what it knows about the file. Not a widget catalogue with a photo in it: an app whose information architecture, keyboard model, and motion are as finished as its individual controls, and which a developer can copy as the starting shape of their own.

---

## Problem

`docs/analyses/GAP_ANALYSIS.md` has one row left open: **Example Applications**. The eleven example scenes each demonstrate a slice — a widget, an overlay, a scroll behaviour — and `glass_workshop` is the only one composed like an application, but it is an inspector for one engine feature rather than a shape anyone would copy. A developer arriving at lumina-ui can see how to make a button and cannot see what a lumina-ui app looks like.

The gap analysis suggests a settings app, a mail client, or a dashboard. An image viewer is the better first one, for three reasons that are specific rather than aesthetic:

1. **The engine work was done for it.** lumina's `docs/implementation_plans/RASTER_IMAGE_PIPELINE_PLAN.md` sized decodes to their box, moved decode off the main thread, and honoured EXIF orientation; its closing section, *What stays with the application*, names this app as the consumer that needs nothing further from the engine and lists the pieces it would use. The expensive half is shipped and unexercised by anything but two goldens.
2. **It has real content.** A settings app or a dashboard is laid out around invented data, and invented data is where examples quietly stop being honest — the numbers are chosen to make the layout look good. A photo library's content is whatever folder the user points it at, in whatever aspect ratios and quantities they actually have.
3. **It exercises the composition work end to end.** `sidebar_layout`, the typography ramp, `shared_transition`, `empty_state`, `skeleton`, responsive reflow, and `virtual_list` all have a natural place in it, and none of them is bolted on to be demonstrated.

---

## Verified constraints

Read before designing around any of these; each was checked in the tree rather than remembered.

**Images.** `lumina_ui::widgets::image_bytes` (`src/widgets/image.rs:115`) takes `Arc<[u8]>`, carries `alt` and `Role::Image`, and hands the bytes to the engine, which decodes them sized to the box they land in and caches on a content hash. Cloning bytes into a rebuilt view is free. A view whose decode has not finished renders as its background, so every tile needs a deliberate empty appearance.

**Decode timing is conditional on the waker.** `TextureManager::set_redraw_waker` selects the off-thread path; with no waker installed every decode runs inline (lumina `src/backend/raster_decode.rs:1-14`). The golden harness installs none, so image goldens are single-pass and deterministic. Nothing in this plan may depend on a decode arriving in a later frame under test.

**Virtualization is one-dimensional.** `virtual_list` (`src/widgets/virtual_list.rs:326`) windows rows by prefix sum and binary search over `RowLayout` (`:106`), holds the extent outside the window in a lead and a trail spacer, and keys each row by `ListItem::id`. It composes `scroll_view`, which registers the container so the runner ticks its physics. A grid is expressible as a virtual list of row hstacks; there is no 2-D windowing.

**Grid tracks exist but do not virtualize.** `Style::grid_columns` with `GridTrack::repeat(RepeatCount::AutoFit, ..)` (lumina `src/api/style/grid.rs`) lays out a wrapping gallery in one line and builds every child. That is the right call for a fixed set of tiles and the wrong one for a folder of ten thousand.

**Measured layout hands back a size.** `register_measured_size` (`src/lib.rs`) pushes a keyed view's laid-out `Viewport` into a signal after each layout pass, and the ambient `viewport()` (`src/lib.rs:393`) is the whole window. A pane flanked by a sidebar has to use the former; see *The primitives it rests on*.

**Intrinsic size comes from a probe, not a decode.** `TextureManager` keeps `raster_intrinsics` privately and exposes only `dimensions(TextureId)`, which reports the decoded ladder step rather than the file's own pixels. `lumina::image_dimensions` reads the header instead; lumina-ui has no `image` dependency and needs none.

**Transforms without rebuilds.** `NodeTransform` (lumina `src/layout/types.rs:681`) carries offset, scale, and opacity; `ViewTree::set_node_transform_by_key` (lumina `src/layout/view_tree.rs:2109`) applies one to a keyed node with no rebuild. `AppBuilder::after_tick(&mut ViewTree)` (`src/app.rs:736`) is the sanctioned per-frame hook, and `scroll_registry::drive_offsets` is the precedent. lumina's `docs/completed/NODE_TRANSFORM_PLAN.md` names image viewers as the motivating case.

**Gestures.** `on_magnify` (pinch), `on_pan`, `on_scroll`, and `on_double_click` are all on `View` (lumina `src/api/view.rs:2276`, `:3017`, `:2251`, `:2091`).

**Files.** `FileDialog::open_file`, `open_files`, and `open_directory` (lumina `src/platform/desktop/dialogs.rs:194`, `:228`, `:260`) block on the main thread; `AppBuilder::on_file_drop` (`src/app.rs:570`) delivers one path per event. All are desktop-only. `glass_workshop` already uses both routes, gated on the `file-dialogs` feature which forwards `lumina/desktop`; `IMAGE_EXTENSIONS` there (`src/example_scenes/glass_workshop/state.rs:65`) is the single source of truth for the dialog filter and the extension check, and this app should share it rather than grow a second list.

**Absolute layout inside a flex parent** is documented as a four-requirement recipe in `docs/reference/LAYOUT_PATTERNS.md`; the fourth, `AlignItems::Stretch` on the parent hstack, is the sharp edge.

**Test images are synthetic today.** `tests/golden/scenes.rs:3009` writes a BMP header by hand to make `gradient_bmp`, and the one binary fixture in the tree is 2.7 KB. Nothing bundles a photograph.

---

## The primitives it rests on

Two things this app reaches for are general primitives rather than anything an example should improvise: the size of an image before it is decoded, and the size layout granted a pane. Both live in the engine and the toolkit, not here.

### `lumina::image_dimensions(bytes) -> Result<(u32, u32), TextureError>`

The size of an image before it is decoded, with EXIF orientation applied — so a portrait photo reports portrait. It reads the header alone: microseconds where the decode costs milliseconds, which is what makes it usable on every file in a folder before the first tile is placed (lumina `src/backend/raster_decode.rs`).

The info panel needs it ("4032 × 3024"), so does any aspect-aware tile, and so does masonry. It returns the decode error rather than an `Option`: a directory scan meets files that are not images, and *why* is worth more than *no*.

**Scope note:** the probe is per-file and synchronous, so enumerating a large folder happens off the main thread and returns through `AppContext::main_thread_sender` (`src/app.rs:203`).

### A measured size, not a measured height

`register_measured_size` / `apply_measured_sizes` (`src/lib.rs`) push a keyed view's laid-out `Viewport` into a signal after every layout pass. A virtualized list learns its height that way to decide which rows to build; the library grid learns its width to decide how many columns fit, which the ambient `viewport()` cannot answer for a pane with a sidebar beside it.

The part to know before touching it: a build **seeds** that signal and does not re-pin it. `virtual_list` seeds from its pinned height only while nothing has been measured, and the measurement owns both axes from then on. A build that forced its pin back every time would set the measurement and the rebuild against each other once a frame, forever, whenever a parent granted less than the pin — `a_measured_height_survives_the_next_build` is the test that holds this.

---

## Design

### Shape

```
┌──────────────────────────────────────────────────────────┐
│  toolbar: [Open…] [Folder…]      title      [⊞ ⊟] [ⓘ]    │
├────────────┬──────────────────────────────┬──────────────┤
│  sidebar   │  library (grid)              │  info        │
│  · All     │   ▦ ▦ ▦ ▦                   │  name        │
│  · Recents │   ▦ ▦ ▦ ▦                   │  2400 × 1600 │
│  · Folders │   ▦ ▦ ▦ ▦                   │  1.4 MB      │
│            │                              │  path        │
└────────────┴──────────────────────────────┴──────────────┘
                          │  Enter / click
                          ▼
┌──────────────────────────────────────────────────────────┐
│  ‹        one photo, fit to the pane, pan and zoom     ›  │
└──────────────────────────────────────────────────────────┘
```

A toolbar across the top, the main pane below it, and the info panel as a fixed column on the trailing edge. There is no album sidebar: the only honest thing to put in one is the folders opened this session, which is thinner than the width it would cost, and a sidebar of invented albums is exactly the failure this app exists to avoid. `sidebar_layout` is leading-edge only, so the info panel is a plain column rather than a nested one — and there is nothing left for `sidebar_layout` to hold.

Files:

```
src/example_scenes/image_viewer/
    mod.rs       scene function, app wiring, the library ↔ detail swap
    state.rs     Library, Photo, selection, zoom, sort; the enumerate/probe path
    library.rs   the grid pane
    detail.rs    the single-photo pane and its pan/zoom
    chrome.rs    toolbar, album sidebar, info panel
    samples.rs   the built-in plates
examples/image_viewer.rs   thin wrapper, controls documented in the module doc
```

`glass_workshop` is the precedent for a multi-file scene, down to the `//! # Controls` block the wrapper carries.

### State

```rust
pub struct Photo {
    id: u64,                  // stable across sorts; ListItem::id
    name: String,
    source: PhotoSource,      // File(PathBuf) | Sample(&'static str)
    bytes: Arc<[u8]>,
    size: (u32, u32),         // from image_dimensions, EXIF-corrected
    byte_len: u64,
}

pub struct ViewerState {
    photos: Signal<Rc<[ListItem<Photo>]>>,
    selected: Signal<Option<u64>>,
    open: Signal<Option<u64>>,       // Some = detail pane
    zoom: Signal<PanZoom>,           // read only by after_tick
    info_open: Signal<bool>,
    sort: Signal<Sort>,
    grid: VirtualListState,
}
```

`bytes` is held rather than re-read per frame because `image_bytes` wants `Arc<[u8]>` and the engine caches on content hash; a photo the user has scrolled past keeps its bytes and loses only its texture, which is the eviction the engine already runs. A folder of ten thousand JPEGs is then bounded by the encoded bytes, not the decoded ones — worth stating in the module doc, because it is the thing a developer copying this would get wrong.

### Library pane

A virtual list of row hstacks, not a CSS grid. The grid track form is one line and builds every tile; this app must survive a real photo folder, and fifteen extra lines buy that. The decision is worth writing down at the call site, because the one-liner is otherwise the obvious choice.

- Column count = `floor((content_width + gap) / (min_tile + gap))`, clamped to at least one. `min_tile` comes from the theme's spacing scale, floored at the target size because a tile is a click target.
- Tile width = `(content_width - gap * (cols - 1)) / cols`; tile height = tile width (square crop, `ImageFit::Cover`). Row extent is `RowExtent::Fixed(tile_height + caption + gap)`, where `caption` is the caption tier's line height plus a step of space.
- **Each cell is a plate with the photograph's name under it.** The name is not decoration: the library sorts by it, and a grid of untitled square crops gives the reader no way to see what that control did — it is also how someone finds the photograph they came for without opening three of them. The caption truncates rather than wrapping, because every cell in the grid has to be the same height. The key and the `transition_id` sit on the plate, not on the cell: the plate is what flies into the detail pane, and the detail pane has no caption for a name to land on.
- **The pane registers its own key with the measured-size registry** and seeds from the window. Reading the list's viewport signal instead looks equivalent and is not: the list seeds that signal inside its own build, which runs after the column count has already been decided, so the first build lays out one column of one-pixel tiles and only a second frame corrects it. A single-pass headless render never gets that second frame.
- Each tile is `image_bytes(photo.bytes.clone())` with `corner_radius` from `theme.radii()` and the theme's accent ring on the selection. Hover lifts the tile with a small `subtree_scale`: the theme's `interaction_feedback` tints a surface, and a photograph covers the surface it would tint.
- Undecoded tiles show a placeholder tone, not a pulsing `skeleton_block`. The wait is a frame or two of a worker thread, and a pulse that starts and stops that fast reads as a flicker.

**Why square crops and not aspect-fit tiles:** a uniform grid is what a photo library is for — scanning many images at a glance, where a ragged edge costs more than it gains. Masonry is the Pinterest idiom and belongs to a different task; it is a follow-up below, not a variant here.

There is no empty state: the samples are compiled in, so the library is never empty, and a branch that cannot be reached is a stub rather than a feature. `content_patterns_demo` already demonstrates `empty_state`. It becomes real the day the viewer can remove photographs or filter to one folder.

### Detail pane

One photo, `ImageFit::Contain`, filling the main pane over the theme's deepest surface.

**Pan and zoom are driven by two different mechanisms, deliberately.**

*Zoom rebuilds.* It changes the size of the box the photograph is laid out in, and the box is what the engine sizes the decode to, so a zoomed photograph is resampled while the file has pixels left to give. A zoom that scaled the drawn quad instead would go soft the moment it passed the size it was decoded at.

*Pan does not.* It writes a signal no build reads, and an `after_tick` hook pushes it into a `NodeTransform` on the photograph's key. Dragging is the gesture that runs continuously for seconds, and rebuilding for it would re-hash the file's bytes on every pointer move (0.15 ms for a 1.2 MB JPEG, more for a large one). lumina-builder's canvas takes the other road — `.left(pan_x).top(pan_y).subtree_scale(zoom)` read from tracked signals — and pays a full tree rebuild per move; this is the case `NODE_TRANSFORM_PLAN` was written for.

The hook compares against what the tree holds rather than remembering what it last wrote: `set_node_transform_by_key` invalidates the key's cached scene fragment, so re-writing an unchanged transform every frame would quietly cost the subtree its cache, and reading back also survives the rebuild that drops it.

- Pinch (`on_magnify`) and Ctrl+wheel (`on_scroll`) zoom about the pointer; plain wheel pans.
- Drag pans, through `on_pointer_down`/`move`/`up` with capture. Not `on_pan`: `PanAxis` is `Horizontal` or `Vertical` and the recognizer *rejects* a gesture whose cross-axis motion crosses the threshold first, so it cannot express a free 2-D drag — and a recognizer threshold would make the photograph lag the cursor at the start of every drag. (`PanAxis::Free` would be a small, general addition to the engine: the arming test becomes distance from the press point, with no cross axis to lose the race to. Nothing here needs it.)
- The pan is clamped to the overflow, halved because it is measured from centred. An axis the photograph does not overflow has a limit of zero, which pins it — the same rule at fit as at four times it, with no special case. A design canvas wants the opposite: lumina-builder lets the artboard edge reach the viewport centre, because there has to be somewhere to put a widget.
- Fit enlarges a photograph smaller than the pane rather than stranding it as a stamp in a dark field — this is a library's full-bleed detail view, not a document window. So 100% is a zoom *out* for a small photograph and a zoom *in* for a large one; both are the same request, and the zoom floor is whichever of the two shows more.
- Double-click toggles Fit ↔ 100%. `‹` / `›` and Left/Right move through the library; zoom and pan reset on every change.

### Motion

Opening a photo runs the swap inside `transition_group(shared_transition(), ..)` with the tile and the detail image sharing a `transition_id`, so the tile grows into place and shrinks back on Escape. This is the piece that makes the example read as designed rather than assembled, and it is the only motion in the app: everything else is the theme's own timing.

### Chrome

- **Toolbar** (`Role::Toolbar`): one bar per state, not one bar for the app. A library count and a sort order describe nothing the reader of a single photograph can act on, and a sort control left standing over an open photograph is the loudest thing on screen in service of a pane that is not there — while the one fact that matters, which photograph this is, appears nowhere.

  | | leading | centre | trailing |
  |---|---|---|---|
  | **library** | Open…, Folder…, sort `select` | — | count, Info |
  | **detail** | back, photograph's name | — | prev, next, zoom out, percentage, zoom in, Fit, Info |

  The two open actions are gated on `file-dialogs` and `#[cfg(not(target_arch = "wasm32"))]`, exactly as the workshop gates its Image… button. Absent rather than disabled where they cannot work: a disabled control says "not now", and these can never become enabled on the web. The detail bar's controls *are* disabled at their limits — first and last photograph, the ends of the zoom range, a photograph already fitted — because each of those can become enabled again.

  Back is `arrow_left` and the steppers are `chevron_left`/`chevron_right`: a back control and a step control must not share a glyph family. The zoom pair is bare `minus`/`plus` rather than the two magnifier icons, which are the same shape at 18px next to a readout that already says the percentage. The percentage is the photograph's share of its own pixels (`detail::zoom_percent`), not `zoom`, which is the multiplier on fitting.

- **Reach.** Every capability the viewer has is reachable with the pointer alone and with the keyboard alone:

  | capability | pointer | keyboard |
  |---|---|---|
  | open a photograph | double-click a tile | Enter / Space |
  | leave a photograph | back button | Escape |
  | previous / next | chevrons | Left / Right, Home / End |
  | zoom | −, +, Fit, double-click, Ctrl+wheel, pinch | `+` `-` `0` `1` |
  | pan | drag, wheel | arrows while zoomed |
  | info panel | Info toggle | `i` |
  | order the library | sort `select` | — (reachable by Tab) |

- **`Escape` and `i` are app shortcuts, not pane keys.** A pane's key handler runs only while that pane holds the keyboard, and clicking a toolbar button moves the keyboard to it — a tooltip keys its trigger, and lumina focuses the keyed view it hits. Bound to a pane, the one key that leaves a photograph died the moment anyone used the chrome. The runner suppresses an app-level `Escape` the tree already consumed, so the library keeps its own meaning for it.
- **Sort** is by name or by pixel count, both of which the viewer can answer for every photograph it holds, and both of which the grid shows — a control that orders the library by something the library does not display is a control nobody can read the result of. Not by date: a generated plate has none, and a sort that is empty for most of the library is a control that lies.

  The options are "Name" and "Pixels". Not "Size": the info panel distinguishes a photograph's pixel count from its size on disk, and this orders by the first. The select is preceded by the word **Sort**, because a trigger shows the current *value* — on its own it is a box in a toolbar reading "Name", which says nothing about what changing it would do. The icon set has no sort glyph (`sort_asc`/`sort_desc` are column-header direction arrows, and a chevron beside the trigger's own chevron reads as two controls), so the axis is named in words.
- `IMAGE_EXTENSIONS` lives in `lumina_ui::widgets` beside `image_bytes`, which is what decodes those bytes. It answers "what can this open?" for every application that opens image files, which is not something an example scene should own.
- **Drop**: `on_file_drop` accepts any path whose extension is in `IMAGE_EXTENSIONS`, appends it, and selects it. Hovered sets a drop-target affordance on the library pane; Cancelled clears it.
- **Info panel**: name, dimensions, byte size, and path, as a definition list on the typography ramp's secondary tier. Dimensions come from the probe, which is why it is a primitive and not a nicety.

### Sample library

The app ships with its own content so it is not empty on first run and so goldens are deterministic: **procedurally generated plates**, written as encoded bytes at build time by `samples.rs`, in the spirit of `gradient_bmp` but composed rather than diagnostic — soft duotone gradients, offset colour fields, a few geometric plates — at a dozen photo-like aspect ratios and sizes from 800 px to 3000 px on the long edge. Named, so the grid has real captions.

No bundled photographs: licensing, repository weight, and the rule against personal data in example content all point the same way, and a generated plate is reproducible in a way a JPEG is not. The plates must look composed rather than like a test pattern — this is a small piece of real design work, not a `for` loop over a hue ramp, and if they end up looking like a test pattern the example has failed at the thing it exists to demonstrate.

### Accessibility

`Role::List` on the grid, `Role::ListItem` on each tile with the photo's name as its label, `Role::Image` on the image inside it (which `image_bytes` sets from `alt`). The detail pane is `Role::Image` with the name and dimensions in its label. There is no grid or listbox role in lumina's `Role`, and list/listitem is the honest mapping for a single-select gallery rather than the closest-sounding one.

### Keyboard

| Key | Library | Detail | Bound on |
|---|---|---|---|
| Arrows | move selection by 1 / by column count | pan when zoomed, else prev/next | pane |
| Enter / Space | open | — | pane |
| Escape | clear selection | back to library | pane, then the app |
| `+` `-` `0` | — | zoom in / out / fit | pane |
| `1` | — | 100% | pane |
| Home / End | first / last | first / last | pane |
| `i` | toggle info | toggle info | app |

Arrow movement in the library is index arithmetic against the live column count, and it scrolls the selection into view through `VirtualListState::scroll_to_index`.

### Web

Everything but the file dialogs works on wasm32. The samples are compiled in, decode runs inline (no waker on a platform that cannot spawn), and the gestures are the same. The toolbar's open actions are absent rather than disabled: a disabled control that can never become enabled is a lie about the platform.

---

## Staging

Each stage compiles, runs, and is worth looking at.

1. **Chrome.** Toolbar, dialogs, drop, info panel, sort, empty state.
2. **Motion.** The shared transition between tile and detail.
3. **Goldens and docs.** The library at two widths and the detail pane at two zooms, `GAP_ANALYSIS.md` updated, and a `LAYOUT_PATTERNS.md` note if the grid arithmetic turns out to be reusable.

---

## Tests

**Unit** — the pure parts, which is most of the interesting parts:

- Column count from pane width: exact fits, one pixel under, a pane narrower than one tile (clamps to 1), a zero pane.
- Tile geometry: widths sum to the pane less gaps, within a rounding epsilon.
- Arrow-key movement: wraps at row ends, clamps at the first and last item, survives a column-count change between presses.
- Pan clamping: at fit scale the offset is pinned to centre; at 4× the range equals the overflow; a pan past the edge saturates rather than rubber-bands off.
- Zoom about the pointer keeps the pointed-at image point stationary.
- `image_dimensions` (in lumina): EXIF 6 transposes, no EXIF chunk, malformed bytes.

**Golden** — deterministic because the samples are generated and decode is inline under the harness:

- `image_viewer_library` at 1200 px and at 640 px — the reflow is the responsive claim, and one width cannot prove it.
- `image_viewer_detail_fit` and `image_viewer_detail_zoomed`.
- `image_viewer_info_panel`.
- `image_viewer_empty`.
- One dark-theme pass over the library, since the tiles sit on a surface tier that changes.

**Smoke** — `image_viewer` joins `tests/example_smoke_tests.rs`.

**Goldens of this app need two passes.** A pane learns its width from the layout after the build that wanted it, so a single-pass render captures the seed — the whole window — and lays the grid out at a column count that ignores the info panel beside it. Build, lay out, `apply_measured_sizes`, then build and render again: that is the app's second frame, and it is the one worth comparing.

**By hand, through the MCP server** — launch, `list_elements` to confirm the tree, one screenshot of the library, one of a zoomed photo. The pan/zoom path cannot be golden-tested end to end because it runs in `after_tick` against a live tree.

---

## Open decisions

- **Sidebar content.** "All / Recents / Folders" is the smallest honest set, but recents implies persistence, and persistence implies `dirs`, which is desktop-only. Either the sidebar lists only opened folders for the session, or the app grows a config file. The session-only version is smaller and does not lie on the web; taking it means the sidebar is thin, and a thin sidebar may be worth dropping entirely in favour of a wider grid.
- **Thumbnail memory at scale.** The engine's raster cache is a soft budget that cannot evict what is drawn this frame, which is correct and means a library scrolled fast holds every tile it has drawn recently. Whether that needs anything beyond the existing LRU should be measured against a real folder before anything is built.

---

## Follow-up: masonry

Not part of this plan. Recorded here with its real cost, because the raster pipeline plan raised it and the answer should not have to be re-derived.

**Masonry is a different layout, not a flag on this one.** Tiles keep their aspect ratios and pack into columns shortest-first, so the grid has a ragged bottom edge and every tile is a different height. It suits a browsing surface where the images are the content and their shapes carry information (Unsplash, Pinterest); it is the wrong default for a photo library, where the uniform grid's scannability is the point and both Apple Photos and Google Photos choose it.

### What it requires

**1. Intrinsic aspect ratios before layout.** The blocker, and the same missing primitive as above: packing decides geometry from the file's own dimensions, and the engine does not report them. `image_dimensions` closes it. Note the direction this runs: because geometry comes from a header probe rather than from the decode, a masonry grid built this way never reflows when an image finishes decoding — the layout is settled before any pixels exist. That is a genuine advantage over the naive approach and worth keeping.

**2. A packing pass.** Shortest-column-first over the items in order, producing one `Rect` per tile and a total height. Thirty lines and a `Vec`; recomputed when the column count or the item list changes, which is a resize, not a frame.

**3. Absolute placement.** The column-of-vstacks shortcut works today with no new primitive, and it breaks two things: reading and focus order run down each column instead of across the grid, and virtualization becomes N independent windows over one scroll offset. The right form is the canvas pattern from `LAYOUT_PATTERNS.md` — a `Position::Relative` container of the packed total height with absolutely positioned tiles — which keeps source order and gives one window. It would be the second real use of that pattern in the tree, which is the trigger the doc names for introducing the `canvas()` helper it proposes.

**4. 2-D windowing.** `RowLayout`'s prefix sums and binary search are strictly one-dimensional and do not generalise; masonry needs an item-to-rect map plus an interval query. A band index — bucket tiles into fixed-height bands, query the bands a viewport spans — is O(1), obviously correct, and about sixty lines; a sorted-by-top index with a lookback of one maximum tile height is smaller and fussier. Take the band index. The lead/trail spacers disappear, replaced by the container's explicit height.

**5. Geometric keyboard navigation.** Arrow keys across a ragged grid cannot be index arithmetic. Nearest-rect-in-direction, scored by centre distance projected on the axis of travel, is the standard answer and is roughly forty lines — but it is the part that feels wrong if it is approximated, so it needs its own tests.

**6. Scroll plumbing.** None. It composes `scroll_view` and registers with the scroll registry exactly as `virtual_list` does.

### Effort

| Piece | Size | Risk |
|---|---|---|
| `image_dimensions` (lumina) | ~20 lines, 3 tests | None — shared with this plan |
| Packing + band index (pure) | ~150 lines, ~10 tests | Low; all of it unit-testable without a GPU |
| `masonry` widget | ~200 lines | Medium — absolute placement inside a scrolled container is the unproven seam |
| Geometric arrow navigation | ~80 lines, ~8 tests | Medium — correctness is judged by feel |
| Goldens | 4 scenes, two column counts | Low |
| `canvas()` helper + `LAYOUT_PATTERNS` update | ~40 lines | Low |

Call it two to three focused days for a widget that stands on its own, of which the engine share is an hour. The honest sequencing is to ship the viewer on the uniform grid, use it, and add masonry when a surface actually wants ragged tiles — at which point it is a new widget beside `virtual_list` rather than a parameter on it, and this app can adopt it as a density option in ten lines.
