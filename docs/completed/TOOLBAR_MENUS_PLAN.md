# Toolbar Menus and Overflow

> **Status:** COMPLETE 2026-09-17. L1 and L2 landed in lumina; steps 1–6 in lumina-ui.
> **Goal:** a toolbar holds any number of controls at any window width. An icon can open a menu,
> a picker takes one icon's width, and what does not fit folds into a trailing ⋯ menu instead of
> overlapping.

## Problem

The image viewer's library bar exactly fills the window's 420px minimum. Adding a theme picker
(`label("Theme")` + `select(..).in_toolbar()`, about 150px) makes the bar's items draw over each
other. A picker cannot get narrower today: nothing in the crate is an icon that opens a menu. And
a bar cannot give way: the toolbar has no overflow. Every new control in a toolbar has this
problem. The viewer is just the first bar with no room left.

## Verified constraints

- **No button in the crate opens a menu.** The only menu triggers are the `select` trigger
  (`widgets/select.rs:674`) and menu bar titles (`widgets/menu.rs:2112`, a hand-built
  `DropdownRegistration`). The gallery's `menu_button` opens a drawer, not a menu.
- **A view carries one overlay registration and one key.** `Tooltip::build` and `Dropdown::build`
  both call `trigger.key(..).user_data(OverlayRegistration::..)` (`overlay/components.rs:393`,
  `:527`). `user_data` replaces the value of the same type, and `key` replaces the key. So a
  tooltip and a dropdown on the same view erase each other, and so does an `.on_click` set before
  `Dropdown::build`.
- **A tooltip takes clicks from the view it sits inside.** A pointer event goes only to the
  *nearest interactive* view under the pointer (`interactive_view_at`,
  `lumina/src/layout/view_tree_hit_test.rs:564`). User data alone makes a view interactive
  (`View::is_interactive`, `lumina/src/api/view.rs:1349`), so a tooltip-wrapped word inside a
  clickable row becomes the click target. The word has no `on_click`, and the click goes no
  further. This was reproduced headlessly: a row with `on_click` whose word carries
  `Tooltip::new(..)` fires on a click in its whitespace and never on a click on the word. It is
  the lumina-builder palette bug (`lumina-builder/src/palette.rs:380-408`): an item is clickable
  only after its name. It is the same single-target dispatch as the engine focusing the clicked
  view rather than a focusable ancestor. In every comparable toolkit a tooltip is a passive
  property that never claims a click: DOM `title` / bubbling, GTK `tooltip-text`, AppKit
  `toolTip`, SwiftUI `.help`, and Flutter's `Tooltip`, which by default responds to hover and
  long-press rather than taps.
- **`select(..).icon(..)` adds a leading icon but cannot replace the text.** The label and chevron
  are always pushed (`select.rs:556`).
- **Menus already draw checkmarks.** `MenuItem::checked(bool)` adds a check column, but only on
  that row (`menu.rs:1202`). Every row of a picker has to set it, or the labels misalign. A
  select's current value is shown with the highlight fill instead, not a checkmark.
- **Accessibility gaps in what exists:** menu items do not report `checked` (`menu.rs:1476`).
  Triggers do not set `a11y_expanded`. The toolbar row reports `Role::Navigation` although
  `Role::Toolbar` exists (`toolbar.rs:468`). The engine has no `has_popup` attribute and no
  `MenuItemRadio` role (`lumina/src/a11y/node.rs`).
- **Nothing measures a toolbar.** No width, overflow or priority concept anywhere in
  `toolbar.rs`. `ToolbarItem::Custom` is pushed as-is, with the default `flex_shrink` of 1.
  Truncating text ellipsizes, and everything else overlaps.
- **Widths are known only after layout.** There is no build-time text measurement (only the
  heuristic `estimate_text_width`) and no min/max-content query. The sanctioned channel is
  `register_measured_size(key, &Signal<Viewport>)` + `apply_measured_sizes`, which settles one
  frame later. The signal must live in widget state, or the value oscillates (`lib.rs:406-463`).
- **The golden harness never feeds measured sizes back.** A measured bar needs two passes: build,
  `apply_measured_sizes`, rebuild, render (the pattern in `tests/image_viewer_hero.rs:41`).
- **The icon set is Feather-derived:** 24×24 viewBox, `stroke-width="2"`, round caps and joins,
  `currentColor`, 70 icons (`src/icons/`). Feather has no palette. Where the set came from is
  recorded nowhere.

## Design

Three primitives, each usable on its own, stacked so the next one needs the previous.

### 1. `palette` icon

`src/icons/palette.svg`, drawn for this set rather than copied from another one. Where the
existing set came from is unrecorded, and a new icon should not add a second unrecorded source.
It follows the set's conventions: an artist's palette outline with a thumb hole and three paint
wells as `r="1.5"` circles. It is registered in the usual eight places (const, `WidgetIcons`
field, `builtin()`, `ALL_SVGS`, count test 70→71, the module-doc table under **View**, the
`icons_nav_status_view` golden scene, a regenerated baseline).

### 2. `menu_button`: an icon that opens a menu

```rust
menu_button(icons.palette, "Theme")        // icon + accessible label (and default tooltip)
    .entries(vec![
        menu_item("Frosted").checked(current == 1).action(..).into(),
        menu_item("Obsidian").checked(current == 2).action(..).into(),
        ..
    ])
    .in_toolbar()                           // the bar's dress, as select(..).in_toolbar()
    .build()
```

- **Structure:** an outer view carries the tooltip, and the inner trigger carries the dropdown.
  Same size, so the dropdown anchors to the button and hovering the button shows the tooltip.
  Nesting is how two registrations coexist (decision 1).
- **Open state lives with the menu.** It uses the same stable menu id and thread-local cache
  that `cached_highlight` already uses, so a rebuild while the menu is open does not shut it,
  and the caller passes no signal.
- **Keyboard** follows `select`: focusable, and Enter, Space or Down opens it. While it is open
  the trigger's `NavState` drives arrows, type-ahead, Enter and Escape.
- **The tooltip is suppressed while the menu is open**, the way native menu buttons behave.
- **Accessibility:** the trigger is `Role::Button`, labelled, with `a11y_expanded(open)` and
  `has_popup(Menu)` (decision 6). Menu
  items gain `checked` in their attributes. That fix is in `menu.rs` and also benefits every
  existing checked menu item.
- **Checkmarks, not highlight fill, mark the current choice** in a menu button. A picker whose
  current row looked hovered would read as the pointer's position.
- **`ToolbarItem::menu(source, label, entries)`** is the first-class toolbar form, built from
  `menu_button(..).in_toolbar()`, so overflow (§3) can see it as a menu rather than an opaque
  `Custom`.

### 3. Toolbar overflow

```rust
toolbar(items)
    .overflow(&state.bar_overflow)          // ToolbarOverflow: opt-in, lives in app state
    .content_inset(pad)
    .build()
```

- **`ToolbarOverflow`** holds the bar's key, its measured width, and one measured width per item
  slot, all as stable signals. A bar without it keeps today's behaviour.
- **Every item keeps its intrinsic width** (`flex_shrink(0)`), except a `Spacer` and a
  deliberately flexible `Custom` (the detail bar's title).
- **Fit:** at build, walk the items in fold order and keep what fits in the measured bar width,
  less the ⋯ button's width if anything folds. The rest fold.
- **Folded items are still laid out** in an inert fold row: absolute, `opacity(0)`,
  `pointer_events(false)`, `a11y_hidden`, clipped by the bar. So every item is measured exactly
  on every frame, whatever the theme, font or scale, with no width cache to go stale. Each item
  is built once: in the bar if it fits, in the fold row if not. Its menu form goes in ⋯. See
  decision 2.
- **No oscillation:** an item's measured width does not depend on whether it folded, and the
  bar's width comes from its parent, not its contents.
- **Menu forms:**

  | Item | In the ⋯ menu |
  |---|---|
  | `Icon` / `Text` | an item with the same label, action, disabled and toggled (as `checked`) |
  | `menu` | a submenu under its label |
  | `select` (§4) | a submenu of options, current one checked, under the axis name ("Sort ▸") |
  | `Label` | nothing: a readout folds away (decision 3) |
  | `Separator` | a menu separator, collapsed at the edges and when doubled |
  | `Custom` | never folds |

- **Fold order:** `.priority(Low | Normal | High)` on an item. Lowest folds first, and within a
  priority the item nearest the end folds first. That is decision 4.
- **The ⋯ button** is `ToolbarItem::menu(icons.more_horizontal, "More")`. It sits at the bar's
  trailing end, and appears only when something folds.
- **First frame:** nothing is measured yet, so everything shows, and the next frame is correct.
  That is the same one-frame seed the image grid already accepts.

### 4. `ToolbarItem::select`: the axis and its value as one item

`ToolbarItem::label("Sort")` + `ToolbarItem::Custom(select(..).in_toolbar())` becomes
`ToolbarItem::select("Sort", &options, current, on_change)`. The pair has to fold as one unit
into "Sort ▸", and a `Custom` cannot fold. It also builds the UX_PATTERNS rule ("Dropdown
triggers name their axis") into the item, instead of leaving it to each bar. The existing
`toolbar_text_and_select` golden should come out pixel-identical.

### The viewer

The library bar's labelled Theme select becomes `ToolbarItem::menu(icons.palette, "Theme", ..)`,
checked on the current theme. The count readout is `Low` and Info is `High`. At 420px the count
folds away and everything else fits, with no ⋯ at all. The detail bar carries the same palette
beside Info (decision 5): theme and info are app-wide, so both sit in one place on both bars.

### Adjacent fixes this change needs

- The toolbar row reports `Role::Toolbar` (one line).
- Menu items report `checked` (§2).

## Staging

Each commit leaves the tree green. Two engine changes in lumina come first, because the widgets
rest on them.

- **L1. Clicks bubble** (decision 0). **Done 2026-09-17**, together with scroll chaining, the hover
  path and key bubbling: lumina `docs/completed/POINTER_BUBBLING_PLAN.md`, written before any code;
  the rules as built are lumina `docs/reference/EVENT_DISPATCH.md`. That plan
  settles how pressed state, pointer capture, double-click and context-menu synthesis and
  focus-on-press walk the ancestor chain. It includes a regression test for the palette case (a
  tooltip-wrapped word inside a clickable row), and ends with the lumina-builder palette clickable
  on its names.
- **L2. `has_popup`** (decision 6): the attribute, the AccessKit mapping, and `aria-haspopup` on
  web.

Then lumina-ui:

1. `palette` icon, registration, golden.
2. Menu items report `checked`. The toolbar row becomes `Role::Toolbar`.
3. `menu_button` + `.in_toolbar()` + `ToolbarItem::menu`, with tooltip/dropdown nesting.
4. `ToolbarItem::select`. The `toolbar_text_and_select` scene is re-expressed with it, and the
   baseline is unchanged.
5. `ToolbarOverflow`: fit, fold row, ⋯ menu, priorities.
6. The viewer adopts it (palette menu, priorities, overflow state). The shared theme catalogue
   (`example_scenes/themes.rs`, already written) lands with it.

## Tests

- **Unit, `menu_button`:** the trigger's role, label and `expanded`; a tooltip and a dropdown
  both resolve on one button; open state survives a rebuild; Enter, Space and Down open it,
  Escape closes it.
- **Unit, menu:** an item built `.checked(true)` reports checked.
- **Unit, overflow (geometry, with a text measurer):**
  - at a width that fits, nothing folds and there is no ⋯
  - one pixel narrower, the lowest-priority trailing item folds and ⋯ appears
  - folded items keep their measured width, and a widen of their width brings them back in one
    frame
  - separators collapse at the edges
  - `Custom` never folds
  - a laid-out bar never has an item past its trailing edge, at every width from 200 to 1200px in
    steps of 20
- **Unit, viewer:** at 420px, every library-bar control is inside the bar, the palette included
  (the library-bar twin of `the_name_gives_way_before_the_controls_do`).
- **Goldens:**
  - `palette` in the icon gallery
  - `toolbar_menu_button` (closed, toolbar dress)
  - `toolbar_overflow_folded` (two passes, ⋯ visible)
  - the open menu rendered statically with checkmarks, as `select_static(..).open(true)` does
    today

  No golden opens a `Dropdown` through the resolver, and this plan adds none.

## Decisions

All settled 2026-09-16, each asked separately.

0. **A click the target does not handle continues to its ancestors (lumina).** **Decided
   2026-09-16: yes, DOM-style.** A pointer click, and the focus a press gives, walks from the hit view to the
   nearest ancestor that handles it. A view that only has hover data (a tooltip) stops claiming
   clicks. This fixes the builder palette. It also makes the nesting in decision 1 safe in both
   orientations: tooltip outside the trigger, and a tooltip inside something clickable. The
   narrower alternative, where user-data-only views are hover targets but never click targets,
   fixes tooltips alone and leaves a `hover_style`-only child inside a clickable card eating
   clicks. Pressed state and capture semantics need checking before this is settled, so it gets
   its own short lumina plan.
1. **Tooltip and dropdown on one button: nest views, or let a view hold several registrations.**
   **Decided 2026-09-16: nest, inside `menu_button`.** It is local, and callers never see it. Allowing
   several registrations means `user_data` holding a list, changing every resolver reader. That
   is worth doing only if a third case appears, and it would not fix the palette bug in
   decision 0: there the tooltip and the click are on different views by design.
2. **Measuring folded items: inert fold row, or remembered widths.** **Decided 2026-09-16: fold
   row.**
   Exact every frame, and a theme or font change cannot leave a stale width. Its cost is hidden
   views in the tree, which must stay inert. Remembering widths (measure while visible, hide
   with the last known width) keeps the tree clean. Its weakness is a theme switch: a folded
   item's width is stale until it shows again, and the demos reinstall the theme on every build,
   so there is no cheap signal for "the theme changed".
3. **What a folded `Label` becomes.** **Decided 2026-09-16: nothing.** A readout in a menu is a
   disabled row that reads as a broken command. What this costs: at a narrow width the viewer's
   photograph count is shown nowhere but by the grid itself.
4. **Fold order: priorities, or trailing-first only.** **Decided 2026-09-16: three priorities.**
   Trailing-first alone folds Info before the photograph count.
5. **The palette on the detail bar too.** **Decided 2026-09-16: yes, at the trailing end beside
   Info.** Theme and Info are app-wide, so they sit in the same place on both bars. The title
   already gives way, so the detail bar keeps every control at 420px. At that width the name
   loses about 34px ("Escarpment" truncates to about "Escarp…", measured on a headless render).
6. **`has_popup` on the trigger.** **Decided 2026-09-16: add it to lumina's
   `AccessibilityAttrs`, and set it on menu buttons and select triggers.** Mirror AccessKit's
   enum, not a bool: `accesskit::HasPopup` (0.24.1) is `Menu | Listbox | Tree | Grid | Dialog`,
   and ARIA's `aria-haspopup` takes the same values. Both triggers set `Menu`, because both open a
   `Menu`. Without it a screen reader announces a menu button as a plain button.

## Deltas from the shipped implementation

Four things the build decided that the plan did not.

- **The ⋯ appears only when something folded *into it*.** The plan said "the ⋯ button appears
  only when something folds", and a `Label` folds to nothing — so the viewer's narrow bar grew a
  ⋯ that opened on an empty menu. The fit counts what has a menu form (`Slot::in_menu`), which
  also means the ⋯'s own width is not charged against a bar that is only dropping readouts.
- **`ToolbarItem::select` carries an `on_change` beside its signal**, like `Select` itself. An
  app's axis is usually its own type — the viewer's is a `Sort` — and a picker that could only
  write an index would have made every app keep a second source of truth for the same choice.
- **The ⋯ and the palette come from the crate's own icons**, not from the theme's set, falling
  back to `MORE_HORIZONTAL_SVG` / `PALETTE_SVG` rather than to a glyph. A glyph fallback drew a
  notdef box in a theme with no icons installed, which is how the first ⋯ golden came out.
- **A bar's measurement key comes from a process-wide counter**, not from the build-key counter:
  the key has to be stable for as long as the app's state lives, and build counters restart every
  frame.

## What this did not do

- `ToolbarOverflow` measures one bar. Two bars share nothing, by construction — the viewer holds
  one for each, since the same slot index means different items in each.
- A folded `Custom` is still impossible, as decided. The detail bar's title and zoom readout are
  `Custom`, so they never fold; the title gives way by truncating, which is its own mechanism.
- Nothing measures a bar in the golden harness by itself: a golden of a folded bar renders a
  settled tree (build, feed the sizes back, rebuild, resolve images), which is what
  `tests/toolbar_overflow.rs` and `tests/image_viewer_bar.rs` do.
