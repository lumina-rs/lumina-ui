# Image Viewer Plan

> **Status:** PROPOSED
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

**Measured layout gives back height only.** `register_measured_viewport` (`src/lib.rs:421`) pushes a keyed view's laid-out *height* into a `Signal<f32>` after each layout pass. The ambient `viewport()` (`src/lib.rs:393`) is the whole window. Neither tells a pane flanked by a sidebar how wide it is, which is exactly what a column count needs. See *Missing primitives*.

**No public intrinsic size.** `TextureManager` keeps `raster_intrinsics` (lumina `src/backend/textures.rs:232`) and exposes only `dimensions(TextureId)` (`:1187`), which reports the decoded ladder step, not the file's own pixels, and needs a `TextureId` a byte-backed image never surfaces. lumina-ui has no `image` dependency. See *Missing primitives*.

**Transforms without rebuilds.** `NodeTransform` (lumina `src/layout/types.rs:681`) carries offset, scale, and opacity; `ViewTree::set_node_transform_by_key` (lumina `src/layout/view_tree.rs:2109`) applies one to a keyed node with no rebuild. `AppBuilder::after_tick(&mut ViewTree)` (`src/app.rs:736`) is the sanctioned per-frame hook, and `scroll_registry::drive_offsets` is the precedent. lumina's `docs/completed/NODE_TRANSFORM_PLAN.md` names image viewers as the motivating case.

**Gestures.** `on_magnify` (pinch), `on_pan`, `on_scroll`, and `on_double_click` are all on `View` (lumina `src/api/view.rs:2276`, `:3017`, `:2251`, `:2091`).

**Files.** `FileDialog::open_file`, `open_files`, and `open_directory` (lumina `src/platform/desktop/dialogs.rs:194`, `:228`, `:260`) block on the main thread; `AppBuilder::on_file_drop` (`src/app.rs:570`) delivers one path per event. All are desktop-only. `glass_workshop` already uses both routes, gated on the `file-dialogs` feature which forwards `lumina/desktop`; `IMAGE_EXTENSIONS` there (`src/example_scenes/glass_workshop/state.rs:65`) is the single source of truth for the dialog filter and the extension check, and this app should share it rather than grow a second list.

**Absolute layout inside a flex parent** is documented as a four-requirement recipe in `docs/reference/LAYOUT_PATTERNS.md`; the fourth, `AlignItems::Stretch` on the parent hstack, is the sharp edge.

**Test images are synthetic today.** `tests/golden/scenes.rs:3009` writes a BMP header by hand to make `gradient_bmp`, and the one binary fixture in the tree is 2.7 KB. Nothing bundles a photograph.

---

## Missing primitives

Two things this app needs do not exist. Both are small, both are general, and neither should be worked around in example code.

### 1. `lumina::image_dimensions(bytes) -> Result<(u32, u32), TextureError>`

The size of an image before it is decoded, with EXIF orientation applied — so a portrait photo reports portrait.

Needed by the info panel ("4032 × 3024"), by any aspect-aware tile, and by masonry. The app cannot get it: the engine keeps intrinsics privately and only after a decode, and reaching for the `image` crate in example code would re-implement the orientation swap that `decode_rgba` already gets right, in a place where nobody would maintain it.

It is roughly twenty lines beside `decode_rgba` (lumina `src/backend/raster_decode.rs:42`) — the same `ImageReader` → `into_decoder()` path, reading `decoder.dimensions()` and `decoder.orientation()` from the header without decoding pixels, transposing the pair when the orientation transposes. It returns the decode error rather than an `Option`: a directory scan meets files that are not images, and *why* is worth more than *no*. Three tests: a JPEG with orientation 6 reports the transposed size and agrees with what `decode_rgba` produces, a file with no EXIF chunk reports its own, bytes that are not an image report a decode failure. The existing `jpeg_with_orientation_6` fixture in that file's tests covers the first.

**Scope note:** a header probe is microseconds but it is per-file and synchronous, so enumerating a large folder must happen off the main thread and return through `AppContext::main_thread_sender` (`src/app.rs:203`).

### 2. A measured size, not a measured height

`MEASURED_VIEWPORTS` maps a view key to a `Signal<f32>` of its laid-out height. A grid pane needs its width by the same mechanism and for the same reason: the column count is a function of a width that layout resolves one step after the build that wants it.

The honest fix is to widen the registry rather than add a parallel one — one `HashMap<String, Signal<Viewport>>`, `register_measured_size` and `apply_measured_sizes`, with `Viewport` (`src/layout/mod.rs`) as the payload since it already means "width and height in logical pixels" and the ambient `viewport()` already carries it. Pre-1.0 there is no reason to keep a height-only shim beside it, and `measured_viewport_signal` goes with it: nothing in or downstream of the tree ever called it, because the one consumer holds its signal in a state object, which is what the registry's documentation should tell the next one to do.

The blast radius is smaller than it looks: `virtual_list` is the only registrant, `list::page_rows` the only other reader, and the runner the only applier. The subtlety is not the rename — it is that a build must *seed* the signal rather than re-pin it. If a build forced its pinned height back every time, a parent that granted less than the pin would have the measurement and the rebuild overwrite each other once a frame, forever.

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

`sidebar_layout` (`src/layout/composition.rs:382`) holds the album sidebar; the main pane swaps between library and detail. The info panel is a second, collapsible sidebar on the trailing edge — `sidebar_layout` nested, not a new primitive.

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

- Column count = `floor((measured_width + gap) / (min_tile + gap))`, clamped to at least one, from the new measured-size signal. `min_tile` comes from the theme's spacing scale and the target-size floor, not a literal.
- Tile width = `(measured_width - gap * (cols - 1)) / cols`; tile height = tile width (square crop, `ImageFit::Cover`). Row extent is `RowExtent::Fixed(tile_height + gap)`.
- Each tile is `image_bytes(photo.bytes.clone())` with `corner_radius` from `theme.radii()`, the theme's selected-state ring on the selection, and hover feedback through `interaction_feedback()`.
- Undecoded tiles show the tile-shaped `skeleton_block`, not an empty rectangle.

**Why square crops and not aspect-fit tiles:** a uniform grid is what a photo library is for — scanning many images at a glance, where a ragged edge costs more than it gains. Masonry is the Pinterest idiom and belongs to a different task; it is a follow-up below, not a variant here.

Empty library → `empty_state` with "Open a folder" as its action.

### Detail pane

One photo, `ImageFit::Contain`, filling the main pane over the theme's deepest surface.

Pan and zoom drive `Signal<PanZoom>` and are applied by `after_tick` through `set_node_transform_by_key` on the photo's key. **No rebuild runs during a gesture.** The alternative — `Style::left/top` + `subtree_scale` read in the build, as `glass_workshop`'s canvas does — rebuilds the subtree every pointer move, and `View::raster_image` re-hashes its bytes on every rebuild (0.15 ms for a 1.2 MB JPEG, more for a large one). That is affordable for a workshop canvas at rest and not for continuous panning of an 8 MB photograph. This is also the case `NODE_TRANSFORM_PLAN` was written for, so the example earns a second keep: it shows the primitive in the app it was designed for.

- Pinch (`on_magnify`) and Ctrl+wheel (`on_scroll`) zoom about the pointer.
- Drag (`on_pan`) pans, clamped so the photo cannot be thrown off-screen: at fit scale it is pinned centred; above it, the pan range is the overflow.
- Double-click toggles Fit ↔ 100%, the two zoom levels anyone actually wants.
- `‹` / `›` and Left/Right move through the library in its current sort order; the transform resets to Fit on every change.

### Motion

Opening a photo runs the swap inside `transition_group(shared_transition(), ..)` with the tile and the detail image sharing a `transition_id`, so the tile grows into place and shrinks back on Escape. This is the piece that makes the example read as designed rather than assembled, and it is the only motion in the app: everything else is the theme's own timing.

### Chrome

- **Toolbar** (`Role::Toolbar`): Open…, Folder…, a sort `select`, a grid-density toggle, and an info toggle. The two open actions are gated on `file-dialogs` and `#[cfg(not(target_arch = "wasm32"))]`, exactly as the workshop gates its Image… button; on web the toolbar carries the samples and the drop target instead.
- **Drop**: `on_file_drop` accepts any path whose extension is in `IMAGE_EXTENSIONS`, appends it, and selects it. Hovered sets a drop-target affordance on the library pane; Cancelled clears it.
- **Info panel**: name, dimensions, byte size, and path, as a definition list on the typography ramp's secondary tier. Dimensions come from the probe, which is why it is a primitive and not a nicety.

### Sample library

The app ships with its own content so it is not empty on first run and so goldens are deterministic: **procedurally generated plates**, written as encoded bytes at build time by `samples.rs`, in the spirit of `gradient_bmp` but composed rather than diagnostic — soft duotone gradients, offset colour fields, a few geometric plates — at a dozen photo-like aspect ratios and sizes from 800 px to 3000 px on the long edge. Named, so the grid has real captions.

No bundled photographs: licensing, repository weight, and the rule against personal data in example content all point the same way, and a generated plate is reproducible in a way a JPEG is not. The plates must look composed rather than like a test pattern — this is a small piece of real design work, not a `for` loop over a hue ramp, and if they end up looking like a test pattern the example has failed at the thing it exists to demonstrate.

### Accessibility

`Role::List` on the grid, `Role::ListItem` on each tile with the photo's name as its label, `Role::Image` on the image inside it (which `image_bytes` sets from `alt`). The detail pane is `Role::Image` with the name and dimensions in its label. There is no grid or listbox role in lumina's `Role`, and list/listitem is the honest mapping for a single-select gallery rather than the closest-sounding one.

### Keyboard

| Key | Library | Detail |
|---|---|---|
| Arrows | move selection by 1 / by column count | pan when zoomed, else prev/next |
| Enter / Space | open | — |
| Escape | clear selection | back to library |
| `+` `-` `0` | — | zoom in / out / fit |
| `1` | — | 100% |
| Home / End | first / last | first / last |
| `i` | toggle info | toggle info |

Arrow movement in the library is index arithmetic against the live column count, and it scrolls the selection into view through `VirtualListState::scroll_to_index`.

### Web

Everything but the file dialogs works on wasm32. The samples are compiled in, decode runs inline (no waker on a platform that cannot spawn), and the gestures are the same. The toolbar's open actions are absent rather than disabled: a disabled control that can never become enabled is a lie about the platform.

---

## Staging

Each stage compiles, runs, and is worth looking at.

1. **`image_dimensions` in lumina.** Twenty lines plus three tests, on lumina's `main`. Nothing else can start honestly without it.
2. **Measured size registry.** Widen `MEASURED_VIEWPORTS` to `Signal<Viewport>`, update the four call sites, keep the existing virtual-list tests green.
3. **Samples + state + library pane.** The grid, its column maths, selection, keyboard, a11y. Runs with the built-in plates only.
4. **Detail pane.** The swap, the node-transform pan/zoom, prev/next, the zoom keys.
5. **Chrome.** Toolbar, dialogs, drop, info panel, sort, empty state.
6. **Motion.** The shared transition between tile and detail.
7. **Tests and docs.** Goldens, the smoke test, `visual_preview` registration, `GAP_ANALYSIS.md` updated, a `LAYOUT_PATTERNS.md` note if the grid maths turns out to be reusable.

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
