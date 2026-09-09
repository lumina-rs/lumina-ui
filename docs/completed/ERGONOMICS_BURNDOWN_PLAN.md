# Ergonomics Burndown Plan

**Status:** Proposed 2026-09-08; all three decisions (1.4, 3.1, 3.2) approved by fenwyk the same day. Every item but 2.5 landed 2026-09-08 (lumina `78fd062`…`2c64bcc`, lumina-ui branch `ergonomics-burndown`); 2.5 landed 2026-09-09 under its own plan (lumina `docs/completed/SELECTION_OUTLINE_PLAN.md`). Complete.
**Scope:** lumina-ui, with engine items in lumina where the failure originates.

## Why this plan exists

The assistant's memory for this repo keeps a running list of API gotchas. On 2026-09-08 that
list was consolidated and read as a whole, and about a third of the entries were not
"things to know" but failures of the API to behave as a reasonable user expects. They cluster
into three shapes:

1. **Silent collapse instead of a loud failure.** The symptom looks like a render bug; the
   cause is a layout or theming rule nobody stated, and nothing warns.
2. **Two paths that should agree and don't.** A contract holds on one path and not the other.
3. **Defaults tuned for one use.** The default is right for the case it was written for and
   wrong for the next one.

lumina's `CLAUDE.md` states the test: *if examples need boilerplate, the API is wrong.*
`width_percent(100.0)` appears in three separate gotchas and `.text_wrap(None)` is required
on every paragraph. By that standard these are API bugs.

**Principle.** Every item below is one of three kinds of fix: a **lint** (make the failure
loud), a **default** (make the common case need no boilerplate), or a **primitive** (build
what was missing). Workarounds are not options; where the right fix is an engine primitive,
the item says so and stops.

**Definition of done for the plan.** Each item names the gotcha line it retires. The plan is
complete when every named line has been deleted from the memory because the behaviour no
longer needs knowing. Fixes ship with tests that would have caught the original failure
(a behavioural test first, a golden where the change is visual).

Sizes: **S** under ~40 lines, **M** a file's worth, **L** a design in its own right.

---

## Shape 1: Silent collapse → make it loud, then make it unnecessary

### 1.1 Layout-collapse lint (engine) — M — DONE (lumina `78fd062`, `5d0640f`)

**Failure.** A filling child (`flex_grow`, percent height, `list_view`, `scroll_view.fill()`,
`empty_state`) inside a content-sized parent lays out to zero or minimum height. A CSS-Grid
form whose `Fr` columns have no definite container width resolves those columns to zero.
Nothing is reported; the pane is simply empty or narrower than its backing panel.

**Root cause.** Taffy's definite-size seam. The rule is documented in
`docs/reference/LAYOUT_PATTERNS.md` ("Filling children need a bounded parent") but a rule in a
doc does not fire when violated.

**Fix (lint, lumina).** A debug-build pass after `compute_layout` in `ViewTree`: for each node
whose style asks to fill (positive `flex_grow` on the main axis, percent size, or `Fr` grid
tracks) and whose resolved size on that axis is zero while its content is not, emit one
`tracing::warn!` per distinct node path naming the node key, the axis, and the parent that
failed to bound it. Dedup with the same shape as lumina-ui's `warn_once!`
(`src/diagnostics.rs`). Compiled out in release.

**Test.** A `ViewTree` unit test building the four known shapes (fill-in-vstack, grid-Fr
without width, `list_view` in a bare vstack, `scroll_view.fill()` unbounded) and asserting the
warning fires exactly once each; a fifth asserting silence for the bounded versions.

**Retires.** "Filling children need a height-bounded parent"; "Grid forms must own their
width" (the lint half; see 3.3 for the default half).

**As landed.** `lumina/src/layout/layout_lint.rs`, run after every layout in debug builds,
once per node path per tree. Two of the four shapes differ from the description above:
grid `Fr` columns collapse only when the grid is content-sized on width (inside a row, or
under `align_items: Start`); under a stretching column they resolve fine. A filling
scroll container in a bare column does not collapse to zero: it grows to its whole content
and never scrolls, so that shape is a third finding (`Unfilled`) keyed on
`Overflow::Scroll`. Empty leaves that paint nothing (spacers) are exempt; painted leaves
(a divider) are not. A `min_*(0)` item compressed below its content with overflow visible
is the 3.2 lint. The lumina-ui golden harness installs a `RUST_LOG` subscriber so the
warnings reach the terminal; a sweep of all 148 scenes found one real hit, the
`navigation_screen` divider, which is 0 px wide because the scene's root is content-sized
(the runner fills roots; the harness does not) — left as is.

### 1.2 Scroll content stretches its child (default) — S — DONE (lumina-ui `fix(scroll_view)`)

**Failure.** `scroll_view`'s inner content node (`src/widgets/scroll_view.rs` ~446) sets
`width_percent(100.0)` on itself but leaves the default flex direction, which is row. In a row
the child sizes to its own content, so a short section (a lone caption, a tab bar) collapses
the pane narrower than its panel. Every consumer learns to add `width_percent(100.0)` to the
child.

**Fix (default, lumina-ui).** Make the inner node a column so the single child stretches on
the cross axis by default. Confirm horizontal scrolling still overflows (the node keeps
`flex_shrink(0.0)`; for `ScrollAxis::Horizontal` the child must remain content-sized on the
scroll axis, so the direction follows the axis).

**Test.** Layout unit test: a scroll_view whose child sets no width fills the viewport width
on the vertical axis and overflows on the horizontal. Golden sweep expected to be a no-op;
any scene that changes was relying on the collapse.

**Retires.** "`scroll_view`'s `-scroll-content` node is a row".

### 1.3 Text colour never falls to black (default + lint) — S — DONE (lumina `78fd062`; lumina-ui `fix(app)`)

**Failure.** `View::new().text(..)` with no ancestor `text_color` renders `Color::BLACK`
(`lumina/src/layout/view_tree_text.rs:48`, mirrored at `view_tree_scene.rs:1099`), invisible
on every dark theme. `Label::build` defaults to the theme text colour, so only raw views hit
it, which makes it rarer and therefore slower to diagnose.

**Fix (default, lumina-ui).** The app runner seeds the theme's text colour on the root view it
builds (`src/app.rs`, where the root scroll container is assembled), so every descendant
inherits a themed colour. The root-seed was discussed before and not done; this is it.

**Fix (lint, lumina).** When the fallback at `view_tree_text.rs:48` is reached in a debug
build, `warn!` once per view path: "text has no colour; falling back to black". Headless and
engine-only users keep the fallback, they just hear about it.

**Test.** lumina-ui: build a raw `View::new().text("x")` under the runner's root and assert the
resolved colour equals `theme.colors().text`. lumina: unit test that the fallback warns.

**Retires.** "Raw text falls to black".

### 1.4 Backdrop budget: expose it, and stop spending it on base surfaces — S + decision — DONE (lumina-ui `feat(panel)`)

**Failure.** Eight blur regions per frame by default. `panel()` registers one on any theme
whose `panel().glass_blur > 0` (Frosted and Obsidian both set 12.0), so a grid of nine panels
silently loses frosting on the ninth. The engine now warns once and degrades gracefully; the
limit is settable through `RendererConfig::with_max_backdrop_regions()` but **not** through
lumina-ui's `AppBuilder`, whose surface (`size`, `blend_space`, `glyph_atlas_size`, …) is
where a lumina-ui author looks.

**Fix (S, lumina-ui).** `AppBuilder::max_backdrop_regions(n)` forwarding to the
`RendererConfig` built at `src/app.rs` ~1377.

**Decided (fenwyk, 2026-09-08): option (b).** `panel()` reads `theme.elevation_style()` and
applies `glass_blur` only for raised tiers, so a base-layer card grid costs zero regions and no
second name is needed. (Rejected: (a) keep `panel()` as is and document the workaround; (c) a
separate `glass_panel()`.)

**Retires.** "Backdrop budget" (the lumina-ui half).

**As landed.** `Panel::elevation(ShadowLevel)`, default `Sm` (a base-layer card, flat);
`Md` and above take the theme's `glass_blur` or the `ElevationStyle::Blur` vibrancy; an
explicit `.glass(..)` applies at any tier. No golden changed: no scene had a glass panel.

### 1.5 Icon channels unify (default) — S — DONE (lumina-ui `fix(theme)`)

**Failure.** `theme.widget_icons()` and `WidgetIcons::current()` are two channels. Widgets on
the theme channel (select, number_input, tree_view) get `None` unless `with_widget_icons` is
wired, even when the global set is loaded.

**Fix (default, lumina-ui).** The theme accessor falls back to `WidgetIcons::current()` when
the theme has none (`src/icons/mod.rs` ~638 documents the ambient set; make the theme path use
it). One channel, one source of truth.

**Test.** Load a global set, build a `select` under a theme with no icons, assert the chevron
resolves.

**Retires.** "Two icon channels".

### 1.6 Slider thumb in static renders — investigate, then S or M — DONE, no widget defect (lumina-ui `test(slider)`)

**Failure.** In a static golden a slider's thumb sits at 0 regardless of the signal value;
position resolves during interaction or layout, not at build (`src/widgets/slider.rs`, the
"Slider defers thumb visual resolution to `build()` time" block at ~45).

**Fix.** Resolve the thumb's fractional position from the value signal at build so a first
frame is correct. Size depends on whether the track width is known at build (percent offset
solves it) or only after layout (needs the post-layout hook the runner already has).

**Test.** Golden of a slider at 0.75 rendered once, no interaction.

**Retires.** "Sliders in static golden renders show thumb at 0".

**Finding.** The thumb sits at the value from the build alone (a layout test pins it at
0.75). The three scenes that appeared to show it at zero passed `0.6` to a slider on its
default `0..100` range, so it *was* at 0.6%. The scenes now pass `60`; their baselines
show the thumb at 60%.

---

## Shape 2: Two paths that should agree

### 2.1 Hit order follows paint order (engine) — S, verify first — VERIFIED TRUE, FIXED (lumina `8020a2a`)

**Claim (memory, "verified 2026-09-07").** `node_at_recursive`
(`lumina/src/layout/view_tree_hit_test.rs:69`) walks siblings back-to-front and ignores
`z_index`, so a later sibling shadows an earlier one for input even when the earlier paints on
top. Consumers put overlays (scrollbars) last in children to compensate.

**Verify.** Read the function; if it already sorts by `z_index`, delete the gotcha and this
item. If not:

**Fix (engine).** Visit siblings in the same order the scene generator paints them (stable
sort by `z_index`, then reverse), so what you see is what you hit. Keep `pointer_events(false)`
and `is_interactive()` semantics unchanged.

**Test.** Two overlapping siblings, earlier with higher `z_index`; a hit inside the overlap
resolves to the earlier.

**Retires.** "`node_at_recursive` walks siblings back-to-front and ignores `z_index`".

### 2.2 Shadow stacks interpolate across count changes (engine) — S — DONE (lumina `bf0ca71`)

**Failure.** `lerp_shadows` (`lumina/src/api/style/style.rs:3156`) snaps at `t = 0.5` when the
two stacks differ in length, so a focus halo added on selection pops in rather than fading.
Consumers pad the resting stack with a zero-alpha shadow by hand.

**Fix (engine).** When lengths differ, pad the shorter list with transparent copies of the
longer list's extra entries (same offset/blur/spread, alpha 0), then interpolate element-wise.
The pairing rule is positional, which is what the manual workaround already assumed.

**Test.** `lerp_shadows(&[a], &[a, b], 0.5)` yields two shadows, the second at half `b`'s
alpha; `t = 0` and `t = 1` reproduce the inputs exactly.

**Retires.** "`StyleOverride::box_shadows` lerps element-wise only when the counts match".

### 2.3 Material readback round-trips (engine) — verify first — CLAIM FALSE AS SPELLED; accessor added (lumina `6d7479d`)

**Claim (memory).** `Material::build()` debug-asserts that the shadow list is empty because
the `MaterialCache` path interns shadows and `build()` drops them; `read_quad`,
`read_backdrop`, and `update_backdrop` each learned to strip `box_shadows` first.

**Verify.** `git grep` in lumina found no such `debug_assert` today. Either it was removed
(delete the gotcha) or it lives under a different spelling. If it exists: a value you can read
from a quad must be a value you can build, so `build()` should intern or carry shadows the same
way the cache does, not assert them away.

**Retires.** "`Material::build()` `debug_assert!`s that the shadow list is empty".

**Finding.** There is no `debug_assert`: `build()` returns
`Err(MaterialError::ShadowsRequireCache)` for a shadowed material, deliberately (a test
guards against dropping shadows silently). What the readers needed was to *read* a
material's quad fields, not to build it: `Material::quad()` now returns the accumulated
`QuadMaterial` in place, and the glass-workshop inspector no longer strips shadows.

### 2.4 Clears and blits under gamma blending (engine) — verify, then S — AUDITED, ONE PATH FIXED (lumina `199065e`)

**Failure.** With `BlendSpace::Srgb` (lumina-ui's runner default), anything that bypasses the
shader must gamma-encode explicitly via `BlendSpace::clear_color()`
(`lumina/src/backend/blend_space.rs:101`) or dark backgrounds go black.

**Fix.** Route every render-pass clear and blit colour in the compositor through the blend
space, and add a debug assertion at the single place `wgpu::Color` clears are issued that the
value came from `clear_color()`. If an audit shows all sites already do, this is a doc line,
not a fix.

**Retires.** "Blend space" (the clear/blit half).

**Finding.** `render_to_view` and `render_clipped_quads` already encoded; the
request/planner path (`render_with_instances`, behind `Compositor::render` and
`render_with_auto_backdrop`) did not — a linear 0.005 clear stored as byte 1 instead of 16
under `Rgba8Unorm`. Encoded once at the planner entry. Blits copy same-format textures and
need no encoding; `TRANSPARENT` clears encode to themselves. A readback test in
`tests/visual/blend_space.rs` pins both paths in both blend spaces; a newtype assertion at
the clear sites was not added — the test is the guard.

### 2.5 Selection outline follows the element's shape (engine) — M — DONE 2026-09-09 (lumina `docs/implementation_plans/SELECTION_OUTLINE_PLAN.md`; lumina-ui `selection-outline`)

The focus ring rode `Material::border`, hiding the user's own border while selected. The
engine outline (`Style::outline`) existed and is what every other lumina-ui focus ring uses,
but its quad was an upright rounded rectangle that ignored the element's shape, rotation and
corner smoothing, so the glass workshop's rotated, elliptical, squircle-smoothed lens could not
use it. The outline is now a band on the element's own SDF: a clone of the element's quad
with an outline-only flag, so every shape and transform is followed by construction. The API
did not change; the workshop canvas, the inspector's helper note and `Button::build_focus_ring`'s
ring child became plain `Style::outline` calls. `glass_workshop_selected` pins the ring over
glass.

**Retired.** "Focus ring rides `Material::border`".

---

## Shape 3: Defaults tuned for one use

### 3.1 Label wrapping: one primitive, wrap by default, truncate on request — M — DONE (lumina `97b2fcd`, `b8bfd9d`, `2c64bcc`; lumina-ui `feat(label)`)

**Failure.** `Label`'s overflow defaults to `TextOverflow::Clip` (`src/layout/mod.rs:514`): a
single line that silently drops whatever does not fit. Any sentence inside a bounded pane runs
past the edge and clips, which reads as a render bug. The fix, `.text_wrap(None)`, means "wrap
with no line cap" but reads as "no wrap".

**Why the default matters more than it looks.** Two classes of user never see the English demo:
- *Localization.* German and Finnish strings run 30–50% longer. A label that fits in English
  clips in translation, and nothing reports it.
- *Accessibility.* Text scaled to 200% must not lose content (WCAG 1.4.4 resize, 1.4.10 reflow;
  lumina's `CLAUDE.md` makes accessibility non-negotiable). Wrap passes outright. An ellipsis
  passes only if the full text is reachable another way, which a low-vision sighted user often
  lacks. Clip fails. Order of merit: wrap > ellipsis > clip.

**Peers.** Every framework has **one** text primitive; the label/paragraph distinction exists
only as typography (a style or role), never as a different wrapping behaviour. CSS, Flutter
`Text`, SwiftUI `Text`, Compose `Text`, iced, and egui all wrap by default with a single-line
opt-in. UIKit `UILabel` is single-line by default but truncates with an ellipsis. WinUI, GTK,
and Slint do not wrap and clip; lumina-ui currently sits with them, the outlier among the
frameworks the parity north star names.

**Why wrap-by-default is safe for chrome.** Buttons, tabs, menu items, badges hug their
content, so a wrapping default triggers only when a parent constrains the width, which is
exactly when the alternative is losing text. Of the 33 widgets that embed `label()`
(`git grep -l "label(" src/widgets`), most are unaffected; the ones that live in constrained
rows (table cells, tabs, list items, breadcrumbs, status bar) set single-line explicitly.
`button` already truncates with an ellipsis.

**Why it is the better developer default.** It turns an invisible failure (text cut off at a
pane edge, shipped) into a visible one (a label breaking onto two lines in a tight container,
fixed with one call). One primitive means no "which one do I use" decision and no migration
when a caption grows into a sentence. The cost lands on widget authors, once, which is the
right place.

**Decided (fenwyk, 2026-09-08): option (a) + (d), no type split.**
- `label()` **wraps by default** when its width is bounded; unlimited lines.
- The single-line mode **truncates with an ellipsis, never clips.** `TextOverflow::Clip` stops
  being any default.
- **`.truncate()`** is the one-call opt-in for single-line + ellipsis (the lesson Tailwind drew
  from CSS needing three properties for it). `.max_lines(n)` caps a wrapped label and
  truncates the last line.
- Constrained chrome widgets call `.truncate()` internally: table cell, tab, menu item,
  breadcrumb, badge, chip, status bar, and any others the golden sweep reveals.
- **No `paragraph()`.** Rejected: (b) split the type (adds a name to learn and a migration
  when text grows); (c) name-only fix.

**Naming (engine).** Replace `text_wrap(Option<u32>)` with `.wrap()`, `.max_lines(n)`, and
`.truncate()`, which say what they do. Pre-1.0, breaking changes are free.

**Performance check (part of the sweep).** Single-line text measures once; wrapped text is
width-dependent and can be measured several times per relayout (the reason the shape-once /
relayout-per-width work exists). Count layout probes on a text-heavy scene before and after
the flip. Expected flat, because hugging text still resolves in one pass; measure, do not
assume.

**Test.** Unit: a bounded 200 px label with a 400 px sentence lays out to two lines; the same
with `.truncate()` lays out to one line ending in an ellipsis, never a clipped glyph; a
hugging label in an unconstrained row stays one line. Goldens: full lumina-ui sweep; every
scene that changes is either an overflow bug this exposes (fix the scene) or a chrome widget
that needs `.truncate()` (fix the widget). No scene may change for any other reason.

**Retires.** "Paragraph text in a bounded pane needs `.text_wrap(None)`".

**As landed.** `label()` and `rich_label()` wrap by default; `.truncate()` is one line with
an ellipsis, `.max_lines(n)` caps a wrapped label and ellipsizes the last line (cosmic-text's
`Ellipsize::End(Lines(n))`, and the measured height stops at `n` lines — before, `max_lines`
was stored and ignored). The engine builders are `wrap()`, `max_lines(n)`, `truncate()`;
`text_wrap` is gone. `TextOverflow::default()` is `Wrap` at the engine too (fenwyk,
2026-09-09: the primitive wraps in CSS, Flutter, Compose, SwiftUI, egui, and iced; only
`UILabel` truncates by default, and Apple reversed that in SwiftUI), so a raw
`View::new().text()` and a `label()` are one primitive with one default. The editors
(`text_input`, `text_area`, `number_input`) ask for `Clip` explicitly: they scroll their own
text. `button` defaults to `Ellipsis`. The chrome widgets that build raw text in a
constrained row — tab, table header and cell, menu item and shortcut, menu-bar entry, badge,
breadcrumb, select trigger, toolbar label, shortcut label, toast action, dialog title, colour
picker readouts — call `.truncate()` internally, as this section foresaw. A wrapping run's
longest word is measured in the pre-pass alongside its intrinsic size and cached by key, so
taffy's min-content probes never reach the measurer on a rebuild; a changed wrapping run
therefore measures twice. One behaviour the old single-line path had is gone on purpose: a
text view with an explicit smaller size no longer grows to its text height (the CSS rule —
an explicit height wins; content overflows).

Wrapping more text surfaced four engine defects, all fixed with tests:
- cosmic-text's default wrap breaks words at glyphs, so a shrinkable run's min-content was
  one glyph wide ("Submi/t" in the inspector tree). Runs wrap at words only.
- The measure closure ignored a width taffy had already settled on: a wrapped run flexed
  inside a row got one line of height and painted two (the typography ramp).
- The render walk shaped runs at the *measured* text width, not the box: a re-measured
  wrapped run reported its widest line and re-wrapping at that width cascaded into extra
  lines ("No / messages" over its caption); ellipsizing a run at exactly its own width tripped
  cosmic-text's fit check ("A" drew as "…", and the shared-element goldens had carried a
  notdef box where "Detail" should be — a "…" the test font lacks). Shaping and the wrapped
  re-measurement now share one fit decision, within the pixel layout rounding takes off a box.
- A wrapped run's height and min-content came from the measure closure alone, so every
  wrapped label cost taffy's full probe set. A run that fits answers from the pre-pass
  intrinsic size and memoizes its min-content.

**Performance check.** Text-measure calls per layout, counting measurer invocations on the
example scenes at 1200×800 then a relayout at 1000×800:

| scene | before (first / relayout) | flip only | with the fast path |
|---|---|---|---|
| widgets_demo | 1249 / 234 | 1866 / 353 | 559 / 178 |
| form_demo | 43 / 0 | 779 / 254 | 81 / 2 |
| glass_workshop | 7 / 0 | 97 / 20 | 11 / 0 |
| list_demo | 30 / 0 | 774 / 0 | 60 / 0 |

With the engine default flipped to `Wrap` as well (raw text included, min-content measured
in the pre-pass): widgets_demo 563 / 178, form_demo 81 / 0, glass_workshop 14 / 0,
list_demo 60 / 0.

Not flat without the fast path (a wrapped leaf answers every taffy probe), flat-to-better
with it: the extra call on a hugging label is its one min-content measure.

**Golden sweep.** lumina-ui: nine scenes changed. `content_empty_state` /
`content_error_state` (a title that wrapped by rounding now sits on one line, centred);
the six `typography_*` scenes (a few dozen sub-pixel edge changes on the longest rows);
`virtual_list_variable_extents` (the scene's rows declared a 24 px extent but carried 28 px
of content, which the old min-size floor let win — the scene now fits its extent); after the
engine flip, eleven more scenes by a handful of sub-pixel edges, and the empty state sits
five pixels higher (its glyph icon keeps its declared 48 px box). lumina: the shared-element
goldens (an early-wrapped paragraph with a ghost word; a scattering of frames under the
raw-text flip). One pre-existing artefact stays: at the first frame of a shared-element
push, the incoming hero's text draws as a single notdef box where "Detail" should read.
It predates this plan (the original baselines carry it) and is the morph's scaled-fragment
text, not an overflow mode. Handover: lumina
`docs/investigations/SHARED_ELEMENT_PUSH_TEXT.md`.

### 3.2 `page()` and content taller than the viewport — decision, then S — DONE (lumina-ui `feat(page)`)

**Failure.** `page()`'s inner is `flex_grow(1.0) + min_height(0.0)`
(`src/layout/composition.rs` ~80), so a body taller than the page is *compressed*, text line
boxes overlapping, rather than overflowing. The pattern is "nest `scroll_view(body).fill()`
inside `page()`", which every author discovers by seeing overlapping text once.

**Decided (fenwyk, 2026-09-08): option (a) plus the lint.** `page()` scrolls by default when
content overflows; `page().fixed()` opts out for layouts that manage their own scrolling (a
`ListDetail` pane). Nested scroll_views inside a page keep working because the outer scrolls
only when the inner is not consuming. The 1.1 lint additionally warns when a fixed page's
content min-height exceeds the page. (Rejected: (b) keep `page()` fixed and only lint. A page
that compresses text is never what anyone wanted.)

**Retires.** "`page()` caps at one viewport".

### 3.3 Grid forms own their width (default) — S — ALREADY IN PLACE; test pinned (lumina-ui `feat(page)`)

Complement to 1.1. The form helpers that build `[Auto, Fr]` grids set `width_percent(100.0)`
on the grid container themselves, so a bare form (outside `page()`) lays out the same as one
inside it.

**Retires.** "Grid forms must own their width" (the default half).

### 3.4 Golden harness: viewport guard — S — DONE (lumina-ui `test(golden)`)

`viewport()` / `width_class()` are thread-local and golden tests share OS threads; a scene that
forces a size class and forgets to restore `Viewport::FALLBACK` pollutes its siblings. Add a
`ViewportGuard` (RAII, restores on drop) to the golden harness and use it in every scene that
sets a viewport. Not an API failure, but the same shape: a silent cross-test leak.

**Retires.** "`viewport()` / `width_class()` are thread-local".

---

## Not failures (do not "fix")

Listed so the burndown does not sand off decisions that were made on purpose. Each has its
reason in the reference docs or the memory:

- Key dispatch never bubbles; focus-independent shortcuts belong to `global_shortcut`.
- The engine consumes Tab for focus traversal.
- `get_bounds` is layout-space (FLIP reads it); `get_rendered_bounds` folds transforms.
- `is_interactive()` children take the hit from their parent: same as CSS; keep handler and
  highlight on one view.
- Nav transition snapshots use their own component keys; the toast layer is declared even
  when empty; sparse overlays opt into `hit_test_content(true)`.
- Drawer open-state is caller-owned. This one already has the lint pattern the rest of this
  plan copies: `warn_once!` in `src/overlay/components.rs`.
- Two harnesses composite in two blend spaces; scenes are not pixel-equal across them.

## Sequencing

1. **Lints first** (1.1, 1.3 engine half, 2.4 audit): they make every later failure visible
   while the fixes land, and they are the cheapest.
2. **Verify-first items** (2.1, 2.3): a grep and a read each; either a gotcha dies or a small
   fix is confirmed.
3. **S defaults** (1.2, 1.3 runner half, 1.4 S, 1.5, 2.2, 3.3, 3.4).
4. **Decided defaults** 1.4 (b), 3.2 (a), and 3.1 (a)+(d). Do 3.1 last of the three: it is the
   widest sweep, and the 1.1 lint plus the earlier defaults make its golden diff easier to read.
5. **1.6** after a look at the slider's build/layout split.
6. **2.5** is its own plan.

Each landed item deletes its gotcha line from the memory in the same session, per the
memory rule adopted 2026-09-08.
