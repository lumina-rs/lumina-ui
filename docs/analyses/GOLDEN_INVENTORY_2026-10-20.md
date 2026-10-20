# Golden inventory — what each reference image actually checks (2026-10-20)

## Question

lumina-ui keeps 189 reference images in `golden/`, and a test compares every one of them. The code
was read at lumina-ui `c56f555` and lumina `d417baa4`. All 189 pass on the RTX 5090 that rendered
them (driver 615.78.08, the one `golden/BASELINE.toml` records), so none is stale. They still run
on that one GPU only. lumina has stopped storing reference images (lumina
`docs/analyses/GOLDEN_INVENTORY_2026-10-16.md`). This inventory asks the same question of
lumina-ui's: what oracle does each golden actually need, and does its image show what its test
claims?

## Method

The method is lumina's. Each golden was traced to the test that renders it. The reviewer read the
test, its scene and the widget code, and decoded the baseline's pixels where the code left the
purpose unclear. It then put the golden in one primary category:

- **R — reftest.** Two routes to one picture should agree, or a setting at its identity value
  should change nothing. Two renders on the same GPU replace the stored image.
- **A — assertion.** The purpose is a property of the pixels or of the data before rendering:
  layout rects, quad colours, theme tokens at named points, a focus band present, text inside its
  box.
- **H — human eye.** How something looks, with no simpler reference.
- **D — redundant.** Another golden or an existing test guards the same path with the same
  oracle.
- **X — broken.** The baseline doesn't show what the test says it checks.

Four reviewers worked in parallel by family. Nothing was rendered: every pixel claim comes from
decoding the stored PNGs. Findings marked *verified* were checked against those pixels or against
the cited code. The per-golden table (test, the regression it guards, the concrete replacement,
existing assertions) is `GOLDEN_INVENTORY_2026-10-20.tsv` beside this file. A frame series that
shares one verdict is one row.

## Results

| Family | Goldens | A | R | H | D | X |
|---|--:|--:|--:|--:|--:|--:|
| controls (buttons, checkboxes, toggles, disclosure, select, tabs, colour picker, fields, badges, shortcuts, breadcrumbs, XY pad) | 48 | 30 | 2 | 0 | 10 | 6 |
| layout and collections (compositions, list, tree, table, split, virtual list, drag and drop, icons, content states, images, toolbars, status bar) | 48 | 33 | 1 | 0 | 1 | 13 |
| overlays and motion (menus, tooltips, popover, dialogs, toasts, inspector, profiler, transitions, navigation, starter) | 56 | 36 | 4 | 1 | 3 | 12 |
| themes, typography, glass workshop | 37 | 32 | 1 | 0 | 3 | 1 |
| **all** | **189** | **131** | **8** | **1** | **17** | **32** |

**Almost nothing here needs a stored image.** 139 of 189 are assertions or reftests, and most of
the assertions are about data the laid-out `ViewTree` already holds: rects, quads, token colours.
Those run without a GPU. Pixels are needed only for focus bands, exact opaque fills and
frame-filling backgrounds. No test in the set asserts anything besides the golden compare.

- **57 of the A and R rows have H as a secondary.** These are the gel and gloss themes, the
  typography specimens, the icon catalogs, the inspector and profiler, and the two mid-flight
  morphs. Their images are worth a person's eye on the review page, but the assertions would catch
  what each test was written for.
- **Only `starter_screen` has no oracle short of a picture**, the same verdict as lumina's
  `starter/screen`.

**32 baselines (17%) record wrong output, and nothing caught it.** By cause (`list_dark`,
`list_striped` and `menu_dark` have two each):
- 12 come from the harness rendering a frame no app renders (next section).
- 9 pin lumina bugs: the scroll clip (5), the ghost text clip (3) and the shortcut order (1).
- 10 pin lumina-ui bugs.
- 4 are fixtures that never create the state they are named for: `drag_dark`, `drop_zones`,
  `inspector_search`, `menu_dark`.

## The harness doesn't render what an app renders

The harness's own comment says it picks the runner's blend space "so goldens match what apps
render". It doesn't match the runner in three other ways. *Verified* in code
(`src/app.rs:1182-1191`, `:2060-2070`) and pixels.

1. **No root fill.** The runner fills every `Auto` root axis to the window (`fill_auto_root_axes`
   `:2406`, or `fill_auto_scroll_root` `:2439` under the scroll wrapper). `view_to_tree` doesn't,
   so an unsized root shrinks to its content:
   - Toolbars are 223, 178 and 434 px wide in 500 px frames, and the status bar is 276.
   - Spacers get zero width, and `center_in_frame` (`tests/golden/scenes.rs:3305`) centres nothing
     in any family.
   - The colour picker, which takes its parent's width, is 92 px wide.
   - Every dark scene whose wrapper has a background but no size draws over the light clear:
     `tabs_dark`, `list_dark`, `icons_dark`, `menu_dark`, `menu_bar_dark` and
     `menu_bar_vertical_icons_dark`.
2. **No root text colour.** The runner seeds the theme's text colour on the root
   (`seed_root_text_color` `:2421`). The harness leaves the engine's black fallback.
3. **The wrong page.** The runner clears to the theme's background (Frosted `E4E4E7`, Obsidian
   `121214`). The harness clears to `(0.95, 0.95, 0.97)`. That value is taken as linear (lumina
   `src/backend/blend_space.rs:92-101`), so it stores as (249, 249, 252).
   - No light golden shows a widget on the page an app shows it on. The default chip reads darker
     than the page here and lighter in an app, and white fields nearly vanish.
   - `toast_dismissible_dark` has no wrapper at all, so 60% of it is the light clear.
   - Six `hc_*` scenes show the clear behind their transparent faces where the theme promises
     white.
   - Three Aqua scenes leave an L of clear around the window grey.

`ef5c5ba` and `c56f555` fixed this one scene at a time. Fixing it once in the harness makes every
scene match the app. It accounts for 12 of the 32 X rows; `list_dark` and `menu_dark` keep their
second cause.

## Engine bugs the baselines pinned (lumina)

1. **Cached scroll content draws past its viewport on the inline path.** *Verified.* Pinned by
   `list_basic`, `list_striped`, `list_with_selection`, `list_dark` and
   `virtual_list_variable_extents`.
   - The mechanism:
     - `render_clipped_view_tree` takes the uncached path, which strips every scroll key
       (`src/backend/frame_scene.rs:626`).
     - The walk has already clipped a `cache_scroll_content` container's children to its overscan
       coverage window, not its viewport (`src/layout/view_tree_scene.rs:1430-1440`).
     - Only the blit (`ScrollContainerInfo::clip`, `src/compositor/compositor.rs:3646-3656`)
       would cut them back, and the inline path has none.
   - In a 200 px list the text reaches y=237.
   - The window path blits, so apps are unaffected. Any headless or inline render isn't.
   - Introduced by `386e1bab` (2026-09-07). `list_basic` has never had a right baseline: before
     that commit its text was missing.
2. **Exit ghosts cut a truncated label at its old position.** *Verified.*
   `toast_host_middle_dismiss_00`–`02`: the ghost's "Undo" ink stops at x=342 while its glyphs
   slide +17, +22 and +24 px, so frame 01 shows only "U".
   - `.truncate()` (`src/widgets/toast.rs:411`) makes the label's own box its text clip. lumina
     freezes every ghost text clip, assuming it comes from a live ancestor that doesn't move
     (`src/layout/view_tree_scene.rs:263-272`).
   - lumina's presence tests are quad-only, so nothing there catches it.
3. **A per-edge border paints over its box's children.** *Verified in code*
   (`EDGE_BORDER_Z_LIFT`, `src/api/quad.rs:58`, `view_tree_scene.rs:1118`). CSS paints a box's
   border under its children.
   - In all four tab baselines, the bar's divider covers the active indicator's lower row.
   - *Unverified:* why the indicator reaches the border row at all.
4. **macOS shortcut modifiers come out in declaration order.** *Verified.*
   - `Shortcut::display` (`src/api/shortcuts.rs:592`) joins a `Vec` as given. The baselines read
     ⌘⇧Z and ⌘⌥T, where macOS writes ⇧⌘Z and ⌥⌘T (and lumina-ui's own doc says ⇧⌘Z,
     `shortcut_label.rs:16`).
   - lumina's display tests check `contains()`, not order. Pinned by `shortcut_labels` (X), and
     incidentally by `shortcut_overlay_panel`.
5. **The linear-gradient angle gap is already logged.** `vista_glass`'s 160° desktop paints its
   first stop over 59% of the frame. Its baseline moves when lumina fixes it.

Also reported, not rechecked: the slide transition's "dim" is an opacity fade
(`src/layout/screen_transition.rs:155-160`). Over a light tree beneath, it lightens the outgoing
screen instead of dimming it.

## lumina-ui bugs the baselines pinned

1. **Checkbox and toggle focus rings sit 3 px high.** *Verified.* `checkbox.rs:339` and
   `toggle.rs:389` place the ring in the 24 px minimum-target row, at its top-left. The 18 px box
   or track is centred in that row.
   - On the toggle the ring's bottom band crosses the knob.
   - Started at `97bc88d` (2026-09-10), which re-baselined both images.
2. **Static focus indicators draw inward.** *Verified.* `FocusRingTheme.offset` is documented as
   outward. The checkbox, toggle and disclosure indicators grow the rect by it and then draw the
   3 px band inside, so it overlaps the control by 2 px. The button gets it right.
   - The disclosure group's static `.focused(true)` indicator and its live `focused_style`
     disagree by 3 px (`disclosure_group.rs:233-238`, `:273-285`). `disclosure_focused` pins a
     ring real focus never draws.
3. **A disabled, off toggle is darker than an enabled one.** *Verified.* `toggle.rs:235` calls
   `off_color.with_alpha(0.5)`. `Color::with_alpha` sets alpha rather than scaling it, so Frosted's
   black@0.06 track becomes black@0.5: (125,125,126) against (234,234,237). Aqua, Glass and
   Obsidian do the same. Since `6dcc194`.
4. **`striped(true)` does nothing under Frosted and Obsidian.** *Verified.*
   - Neither theme sets `ListTheme::stripe_color`, and `ListView` paints odd rows
     `unwrap_or(TRANSPARENT)` (`list.rs:431-432`). The table falls back to black@0.02.
   - `ListView` also never reads `ListTheme::striped`.
   - This is why `list_basic` and `list_striped` decode byte-identical.
5. **High contrast's dialog has a 16 px shadow and a 1 px border.** *Verified.*
   `HighContrastTheme` has no `dialog()` override, so it gets `DialogTheme::default`
   (`theme/mod.rs:2659-2667`).
   - That breaks the theme's "no shadows, borders 2 px or more".
   - Its token tests never look at a rendered widget.
6. **The light inspector's element tree is unreadable.** *Verified.* `render_element_node`
   (`tools/element_tree.rs:129-161`) ignores `dark_mode` and uses dark-palette constants: labels
   draw (220,225,230) on (228,228,231).
7. **The inspector prints colours in linear light.** *Verified.* `property_panel.rs:643-649`,
   `:696-701` print lumina's linear channels as sRGB hex, so 0x0066FF reads "#0021FF". lumina
   exposes no encoder; lumina-ui has a private one in `color_picker.rs:48`.
8. **`divider()` ignores the theme.** *Verified.* `Divider::default` (`layout/mod.rs:437-445`)
   hard-codes black@0.10. It is invisible on a dark page, (16,16,18) on (18,18,20), and in light
   it is 10% where Frosted's `DIVIDER` is 12%.
9. **`Dialog::theme` colours only the panel.** *Verified.* `dialog_dark`'s Cancel draws (29,29,31)
   on (44,44,46), about 1.2:1.
   - The scene keeps Frosted current (`scenes.rs:1446`), and the ghost button takes Frosted's
     text.
   - The fixture is wrong, but so is the API: `.theme(&dark)` in a light app draws the same
     dialog.
10. **The breadcrumb's "…" is link blue but isn't a link.** *Verified* (`breadcrumb.rs:142`).
    Grey, or an expand control, is a design call.

Also reported, *unverified* by render:
- **No keyboard focus ring.** Checkboxes, toggles and the select set no `focused_style`, so under
  keyboard focus they probably draw no ring.
- **List rows have no inset.** They ignore `ListTheme::item_padding`, so labels sit at the row's
  top-left.
- **Table headers are wider than the rows.** The header spans the table's width while the rows
  stop at the column sum.
- **Breeze light's default button label reads 1.8:1 on its face.** `breeze.rs:321-335` calls it
  deliberate.

## Tests that don't exercise their subject

- **Drag and drop.** No fixture sets drag state. `drop_zones` claims a themed highlight it never
  shows, and `drag_dark`'s `.dark()` changes only override colours that apply mid-drag.
  `InteractionState::set_drag_over` exists for a real fixture.
- **Inspector and menus.**
  - `inspector_search` sets no query: it is `inspector_empty` 100 px taller, byte-identical in
    rows 0–239.
  - `menu_dark`'s `.selected(Some(2))` points at the separator (`menu.rs:1245` counts entries), so
    no row is selected.
- **Tooltips.** All six tooltip goldens render test-side copies (`scenes.rs:2399`, `:2477`) of the
  private builder `create_tooltip_text_view` (`src/overlay/resolver.rs:1423`). A regression in the
  real builder passes them all, and the arrow clamp `tooltip_arrow_offset` simulates is never run.
- **Selection rows.** `vista_list_selection` and `breeze_list_selection` paint their rows with test
  helpers. `list_view`'s selection path is never rendered.
- **Static focus only.** Every focused control uses `.focused(true)`, which is not what keyboard focus
  draws (lumina-ui bug 2, and the missing `focused_style` above). No `hc_*` scene renders focus at all.
- **Screen transitions.** Both mid-flight scenes have a 0×0 tree beneath. The dimmed screen fades
  toward the light clear, so it reads lighter than its page.
- **Toast frame series.** These are front-loaded. SNAPPY at 20 fps leaves 38%, 8% and 1.4% of the
  motion after three ticks, so the enter's motion is all in frames 00–02 and the dismiss glide is
  done by 01. Neither series captures its starting state.
- **Compact form.** It is rendered nowhere, though `layout/composition.rs:889` says the goldens
  cover it. Both form goldens build at `Viewport::FALLBACK`.
- **Weaker fixtures:**
  - All four colour pickers use fully saturated colours, so the thumb sits in the clipped corner.
  - `select_open` and `color_swatch_open` build their open state by hand, not through the overlay
    host.
  - `table_sorted` shows "Age ascending" over unsorted ages (`.sort()` sets only the indicator).
  - The menus at (0,0) have their shadows cut by the frame.

## Machine dependence

`content_empty_state`'s ✉ (U+2709) isn't in the bundled Inter, so it comes from whatever system
font has it. On a machine without one the glyph is missing. Several fixtures also use colours that
land on half a level: `srgba(0.1, 0.1, 0.12)` in the dark wrappers, 0.3/0.7/0.9 in the transition
fixtures. Exact assertions need `Color::rgb` bytes.

## Reftests already hiding in the set

Byte-identical baselines:
- **`glass_workshop_preset_glass_clear` = `glass_workshop_default`, by design.** The default
  scene's top lens is already Clear Light (`example_scenes/glass_workshop/state.rs:483-496`).
- **`toast_host_middle_dismiss_04` = `_05`.** The series has settled. Frame 05 should also equal a
  fresh two-toast host.
- **`list_basic` = `list_striped`, not by design.** That's lumina-ui bug 4.

Pairs that differ only where the subject is (a reftest outside a mask, an assertion inside it):
- the tree and table selection variants against their base renders
- `menu_highlighted` against `menu_basic` (row 1)
- the four other workshop presets and `glass_workshop_selected` against the default, outside the
  top lens
- `screen_transition_hero_midflight` against `screen_transition_midflight`, outside rows 66–245

Two routes that should agree:
- **Focused buttons.** `button_focused` and `button_danger_focused`: the static outline and the
  live `focused_style` set the same thing. This is the check that would have caught bug 2 in the
  disclosure group.
- **Settled transition.** `shared_transition_settled` should equal the plain detail route, as its
  own doc says.

## Redundancies

- **Covered by multi-control scenes.** The four single buttons, two single checkboxes and two
  single toggles are cells of `button_variants`, `checkbox_states` and `toggle_states`.
- **Covered by unit tests.**
  - `password_fields` by `text_input.rs` (`:1998`–`:2031`).
  - `text_area_wrapping` by `text_area.rs` (`:1421`–`:1472`).
  - `menu_highlighted` by `menu_highlighted_paints_the_highlighted_row`.
- **Repeated resting states.** `drag_and_drop_full` repeats `drag_sources` and `drop_zones` at
  rest. `toast_host_enter_03`/`_04` are the settle of `_05`.
- **Three workshop presets.** Regular Dark, holographic and the liquid glass lens take the same
  lumina-ui path as Regular. But holographic and `liquid_glass_lens` are the only renders of those
  presets over a backdrop anywhere: lumina's `optical/preset_holographic` uses the plain path, and
  lumina never renders `liquid_glass_lens`. Their appearance belongs in lumina as captured scenes
  with assertions, not deleted.

Most existing widget unit tests only check that a view builds (`let _ = view.id()`). No existing
test asserts any layout rect these goldens show.
