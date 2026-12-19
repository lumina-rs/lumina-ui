# Ubuntu Launcher — Implementation Plan

**Status:** Plan of record. Proof-of-concept scope.
**Goal:** Recreate the Ubuntu Unity launcher (the vertical left-edge dock) experience
in lumina-ui — its structure, decorations, and animations — as a runnable example,
reusing existing primitives throughout — every animation in §4 maps to a shipped
lumina primitive.

> **Form factor decision.** A **dock is a first-class widget** — `widgets/dock.rs` is a
> planned deliverable (Phase 6), not a maybe. Docks recur far beyond this one screen:
> desktop docks, tool palettes in creative apps, app launchers, media-control bars,
> tab strips that want presence. It earns its place in the toolkit the way a tab bar
> does.
>
> Sequencing is still concrete-first, for sound reasons rather than timidity: we build
> the Unity launcher as an **example scene** (`src/example_scenes/ubuntu_launcher.rs`,
> `pub fn scene(state, dark) -> View`; an interactive `examples/ubuntu_launcher.rs`
> drives it; the headless smoke and visual test harness consumes the same `scene()`). Working
> code teaches the right widget boundary — what's `Dock` vs. what's launcher-specific
> (BFB, pips, fold). Phase 6 then extracts `dock(items)` + `DockTheme`, with the
> launcher as its proving consumer and the second real consumer (a tool palette) sketched
> to validate the API isn't shaped to one caller. So: the widget is the goal; the example
> is how we get the boundary right.

---

## 1. What we are recreating

The Unity launcher is a fixed vertical bar on the left screen edge:

- **BFB** ("Big Friendly Button" — the Ubuntu/dash icon) at the top.
- A column of **app icon tiles** (pinned favorites + running apps), ~48px squares
  centered in a ~64px bar.
- **Trash** and a **workspace switcher** anchored at the bottom.
- Per-tile decorations: **pips** (left edge, 1/2/3+ dots = open window count), a
  **focus arrow** (right edge, points at the active app), an optional **count badge**
  (e.g. unread mail), and an optional **progress bar** (across the tile bottom).

**Non-goal / common mistake:** Unity does **not** magnify on hover (no fisheye dock zoom).
Its signature motion is the **fold** (§4, Phase 4). Building hover
magnification would be the wrong experience.

---

## 2. State model

A `LauncherState` (in the scene module) holding launcher-level signals plus a
`Vec<LauncherItem>`:

```text
LauncherState {
    items:    Vec<LauncherItem>,     // current visual order
    revealed: Signal<bool>,          // auto-hide reveal (Phase 3)
    roll:     Signal<f32>,           // fold scroll position, 0..=overflow (Phase 4)
}

LauncherItem {
    id:       ItemId,                // stable; drives keys + reorder
    name:     String,                // tooltip + a11y label (static)
    icon:     IconSource,            // glyph/image; color-block placeholder for POC
    pinned:   bool,
    running:      Signal<bool>,
    window_count: Signal<u32>,       // pips
    focused:      Signal<bool>,      // focus arrow (exactly one true)
    launching:    Signal<bool>,      // launch pulse
    urgent:       Signal<bool>,      // wiggle
    progress:     Signal<Option<f32>>,
    badge:        Signal<Option<u32>>,
}
```

State lives in the example; the scene reads signals. Use `component(id, ..)` (the
granular-rebuild wrapper used by `component_os_shell.rs`) per tile so a single signal
change rebuilds only that tile. Tile views key off `item.id` for stable identity under
reorder.

---

## 3. Visual structure & theming

Layout (top→bottom), all sizing from `ThemeSpacing`, all color from theme tokens:

```text
launcher_bar  (Position left edge, full height, width ~ icon + 2*sm, dark surface)
├─ bfb                      (circular, top, theme accent)
├─ scroll/fold region       (vstack of tiles, gap sm)   ← Phase 4 wraps this
│   └─ tile × N             (square, radii().md, centered)
│       ├─ icon layer       (the pulsing/desaturating layer)
│       ├─ pips             (Position::Absolute, left edge)         — Phase 1
│       ├─ focus arrow      (Position::Absolute, right edge)        — Phase 1
│       ├─ badge()          (Position::Absolute, top-trailing)      — Phase 1
│       └─ progress_bar()   (Position::Absolute, bottom inset)      — Phase 1
└─ footer
    ├─ workspace switcher
    └─ trash
```

Absolutely-positioned decorations over a flex tile follow the canvas-in-flex pattern in
`docs/reference/LAYOUT_PATTERNS.md` — read it before wiring pips/badge/progress.

**Theming & the brand-color question.** Unity's look is aubergine (`#2C001E`-ish) with
an orange highlight — but the project rule is *all colors flow through the theme, no hex
literals in widgets*. Resolution: the **example** defines a small dark `LauncherPalette`
(aubergine surface, orange accent) and feeds it through theme tokens / a configured
`Theme`; the scene and tiles only ever read semantic tokens (`surface`, `primary`,
`text`). Brand color is a *theme configuration* concern, not hardcoded in the dock view.
This keeps the dock theme-portable (it should look coherent under Obsidian too).

---

## 4. Animation inventory → primitive mapping

Each launcher behavior, the primitive it maps to, and its trigger. Everything except
**wiggle** and **fold** is a direct use of an existing primitive.

| Behavior | Primitive (verified present) | Trigger |
|---|---|---|
| Hover highlight + tooltip | `.hover_style(brightness↑)` + `Tooltip::new(name)` to the right | pointer hover |
| Idle desaturation | `StyleOverride::saturation(~0.6)` default → `1.0` in `hover_style` | always / hover |
| **Launch pulse** | `.animate(ContinuousAnimation::Pulse { frequency: ~2.0, min: ~0.4, max: 1.0 })` on the **icon layer** | `launching == true` |
| Pip dots (window count) | N small circle views, conditional render, fade via `StyleOverride` + transition | `window_count` |
| Focus arrow | triangle view, slide-in via `StyleOverride::translation` + transition | `focused` |
| Count badge | existing `badge()`, absolute top-trailing, pop via `ChildAnimation` scale | `badge.is_some()` |
| Progress | existing `progress_bar()`, thin, absolute bottom | `progress.is_some()` |
| Pin-in spring | `ChildAnimation` scale with `Transition::BOUNCY` | item added |
| Reveal slide (auto-hide) | `animate_style_changes()` or `transform_driver` + `lumina::math::Spring1D` driving bar `translation.x` | pointer at left edge / `revealed` |
| **Urgent wiggle** | `.animate(ContinuousAnimation::Shake { frequency: ~3.0, amplitude: ~6.0, angle: 0.0, phase: 0.0 })` — now a primitive (added to lumina) | `urgent == true` |
| Reorder | `draggable()` / `drop_zone()` / `DragPreview` (in `widgets/drag.rs`); neighbors reflow via layout + spring | drag |
| **Fold overflow** | `Style::perspective` on the tile column (see §6); per-tile `rotate_x` driven by distance from the strip center | overflow + `roll` position |

Notes:
- **Pulse the icon layer, not the whole tile** — otherwise pips/badge/progress pulse too.
- **Wiggle is now a primitive.** `ContinuousAnimation::Shake { frequency, amplitude,
  angle, phase }` was added to lumina (`api/view.rs`, applied in
  `layout/view_tree_render.rs`). `angle: 0` = horizontal attention shake;
  `angle > 0` = rotational icon jiggle; vary `phase` per icon index to desync a row
  so it reads as alive, not robotic. Translation and rotation run a quarter-cycle apart.
  Note: this is the *continuous* shake. A one-shot error shake that decays to rest is a
  different mechanism (kicked `Spring`), not this. **The fold is now the only behavior
  with an unmet dependency.**

---

## 5. Phases

Each phase ends with: a visual test added, MCP visual verification (≤2–3 shots),
a11y roles/labels/keyboard present, no hex literals, no panics on caller input.

### Phase 0 — Scaffold & static dock
- `LauncherState` + `LauncherItem`; seed a handful of items.
- `example_scenes/ubuntu_launcher.rs` with `scene()`; register in `example_scenes/mod.rs`.
- `examples/ubuntu_launcher.rs` interactive main (copy the AppBuilder bootstrap from an
  existing example such as `widgets_demo`); a wallpaper-ish background so the dock reads
  as an overlay against a desktop.
- Render: bar + BFB + static icon column + trash + workspace switcher.
- `LauncherPalette` / theme config (§3).
- A11y: bar `Role::Navigation` (no `Role::Toolbar` exists — confirmed), each tile
  `Role::Button` + `label(name)`.
- **Visual test:** `launcher_static` (light + dark). **Exit:** dock renders, looks coherent.

### Phase 1 — Decorations (all signal-driven)
- Pips, focus arrow, count `badge()`, `progress_bar()`, hover `Tooltip`.
- Verify tooltip positions to the **right** of a left-edge bar (overlay positioning).
- **Visual test:** `launcher_decorated` (varied window counts, a badge, a progress tile).

### Phase 2 — Core animations
- Hover highlight + idle→hover desaturation.
- Launch pulse on the icon layer.
- Urgent wiggle via `ContinuousAnimation::Shake` (no bespoke code needed).
- Pin-in spring.
- Keyboard: Up/Down move focus along the dock; Enter/Space activate; visible focus ring.
  (Optional: Super+1..9 launches the Nth item, matching Unity.)
- **Visual test:** deterministic frames — see §7 on freezing animation phase.

### Phase 3 — Reveal / auto-hide *(toggleable; a fixed dock is also valid)*
- Edge-trigger reveal: pointer at left screen edge slides the bar in (`animate_style_changes()` or `transform_driver` + `Spring1D`),
  slides out on leave. Add the "pressure" feel (resist, then snap).
- **Visual test:** `launcher_hidden`, `launcher_revealing` (frozen mid-slide).

### Phase 4 — Overflow: the fold
- Wrap the tile column in a container with `Style::perspective`; drive each edge tile's
  `rotate_x` by its distance from the strip center; bind the `roll` signal to scroll/drag
  so the belt rolls. Match Unity's resist-at-ends feel. lumina's
  `examples/effects/perspective_fold.rs` is the reference: a Unity-style fold with the
  fit constraint solved by bisection, pinned by a test in lumina's visual suite.
- **Visual test:** `launcher_fold` (frozen at a representative roll position).

### Phase 5 — Reorder *(stretch)*
- `draggable` tile + `drop_zone` slots; neighbors reflow via spring; drop snaps to slot;
  persist new order into `LauncherState.items`.

### Phase 6 — Extract the `dock` widget
- Promote the stabilized tile + bar into `widgets/dock.rs`: a `dock(items)` builder +
  `DockItem` + `DockTheme` on the `Theme` trait. The launcher example becomes a *consumer*
  of the widget rather than the owner of the logic.
- Validate the boundary against a second consumer: sketch a creative-tool **tool palette**
  (vertical icon strip, no pips/BFB) on the same `dock()` so the API isn't contorted to a
  single caller. What's generic (bar, tiles, hover, badges, overflow, reveal) lives in the
  widget; what's launcher-specific (BFB, pips, focus arrow, fold styling) stays in the
  example or becomes opt-in `DockTheme`/slot config.
- Completion criteria (per CLAUDE.md): `Role`/`label`, keyboard activation, focus ring,
  visual tests, docs. No hex literals; colors via `DockTheme`.

---

## 6. Dependencies & risks

- **Perspective (engine) — shipped.** The fold (Phase 4) rides `Style::perspective` /
  `perspective_origin` (`<workspace>/lumina/docs/completed/PERSPECTIVE_TRANSFORM_PLAN.md`,
  with `examples/effects/perspective_fold.rs` as a working fold). No phase has an
  unmet engine dependency.
- **Determinism for continuous animations (§7).** `ContinuousAnimation::Pulse`,
  springs, and the reveal slide are time-driven. A steady state (idle, fully revealed,
  fully folded) is checked by assertion; a frame mid-flight against the engine's own
  sample of the motion (`lumina::math::spring_step`, a transition's `sample`), as the
  transition tests do.
- **Tooltip placement** off a left-edge bar — verify the overlay resolver places it to
  the right and on-screen.
- **Brand color vs. theme rule** — resolved via theme config (§3); don't regress to hex.

---

## 7. Testing & verification

- **Smoke:** the registered `scene()` is exercised by the example smoke-test harness
  (`cargo test --features "testing,example-scenes" --test example_smoke_tests`).
- **Visual test:** one per state listed in the phases, in `tests/visual/`, asserting
  the tree and the frame; `scripts/review_renders.sh` shows what each phase moved.
- **Visual:** MCP `launch` → `list_elements` (structure, cheap) → ≤2–3 `screenshot`s at
  milestones; describe and move on. No screenshot loops.
- **Animation math:** unit-test the wiggle spring and reveal `Spring1D` directly so
  behavior is covered between the frames the visual tests check.

---

## 8. Out of scope (this POC)

Real window management, app launching, live workspace contents, the dash/HUD, drag-off
to undock, multi-monitor. The POC simulates app state via signals the example mutates
(buttons/keys to toggle `launching`, `urgent`, `window_count`, `badge`, `progress`).
