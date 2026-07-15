# Aqua Theme & Gel Button Surfaces

**Status:** Implemented (branch `aqua-theme`; see As Built below)
**Motivating work:** Lumina's gel-button parity proof (`lumina/tests/visual/gel.rs`, merged to main) — stacked box-shadows, layer filters, per-corner radii with the CSS overlap rule, repeating multi-stop gradients, z-banded text.

## As Built

All four parts landed as designed, in the planned order. Deltas and findings:

- **Lumina fix en route (Part A):** `StyleOverride::brightness` only adjusted
  `style.background`, so gradient-filled views ignored hover/press brightness
  entirely. Fixed in lumina `cfad67a` — brightness now reaches the simple
  gradient pair and inline gradient stops (premultiplied lighten targets the
  premultiplied white = alpha).
- **Adjacent fix (Part B):** `ButtonTheme::secondary_background` /
  `secondary_text` were dead fields — set by themes, never read by
  `button.rs`, which derived accent-tinted text instead. The silver gel needs
  dark labels, so Secondary now honors both; the fallbacks reproduce the old
  derivation exactly (goldens unchanged).
- **Focus-glow padding** landed as `SurfaceStacks` in `button.rs`: the resting
  and pressed stacks carry a zero-alpha copy of the focus glow so all stacks
  share a length and the halo animates element-wise.
- **Aqua v1 state deltas** are brightness-only (+0.05 hover, −0.10 pressed);
  `pressed_shadows` exists in the primitive but Aqua doesn't use it yet. The
  label outline was dropped at the 13px font as anticipated; the blue label
  shadow scales with the font em, not the button height.
- **Pinstripes and normalized gradient stops:** stop positions are relative to
  the box, so both the demo wallpaper (fixed 2400px height) and the golden
  scene (canvas-filling box) originally sized their box explicitly to keep the
  bands at exactly 4px. Lumina's px-period gradient tiling
  (`docs/completed/PX_PERIOD_GRADIENT_TILING_PLAN.md`) removed this
  constraint: the `aqua_widgets` golden scene now uses `fill` +
  `period_px(8.0)` with stops spanning one period, rendering pixel-identically
  (the existing goldens passed untouched). The same primitive unlocked the
  signature surface the workaround never could: **striped menus**.
  `MenuTheme.background_gradient` renders as the menu container's inline
  gradient (composing with theme border and shadow, no `material` takeover),
  and Aqua sets a subtler white-over-`SURFACE` pinstripe there — goldened as
  `menu_aqua`. With stripes living on surfaces, the demo's striped wallpaper
  was retired: the Aqua window body is the theme's flat gray, matching where
  the design direction settled. The gel-over-stripes compositing case stays
  covered by the `aqua_widgets` golden.
- **Verification note:** dense 4px pinstripes moiré badly in scaled image
  viewers — a suspected "white veil" over the gel goldens turned out to be a
  viewer artifact. The golden PNGs were verified by per-pixel scans (stripe
  pattern assertions), not by eye. Gamma compositing renders the gel, the
  stripes, and z-banded text correctly together.
- **Post-review fix (found in the user's demo pass):** dark theme window
  backgrounds went pitch black under the gamma default. Render-pass clears
  write raw values — quads encode in the shader, but the surface clear passed
  the theme's linear background straight through, crushing linear ~0.005 to
  byte ~1. Fixed at the root in lumina `45e7800`: `BlendSpace::clear_color()`
  encodes clear values for gamma targets at the two compositor entry points.
  All 271 lumina goldens unchanged (endpoint clears encode to themselves);
  lumina-ui's baselines shifted one step brighter where the harness clear
  shows (0.95 linear → byte 249, previously 242) and were regenerated.
- README has no theme list to update; `THEME_SPECIFICATION.md` gained the
  `ButtonSurface` section instead.
- The perf spot-check and six-theme visual pass moved to manual demo
  verification (no MCP in the implementing session).

## Overview

Lumina can now render the classic Aqua gel button pixel-for-pixel against its CSS
reference: a translucent multi-stop gradient pill, a four-shadow stack (two outer,
two inset, one with spread), a 1px-blurred top shine that washes the glyph tops
from above the label, a 3px-blurred bottom glow, both clipped by the pill's
`overflow: hidden`, and a focus state that is exactly "push a fifth glow shadow."
The fixture builds all of it from the public `View`/`Style` API.

This plan brings that capability into lumina-ui as a seventh theme, **Aqua**,
cycled by ⌘D in `widgets_demo` alongside Default/Frosted/Obsidian/Ember/Solstice/Glass:
pinstripe backdrop, gel buttons, aqua-blue accents throughout.

The blocker is a missing theming primitive. `ButtonTheme` is flat `Option<Color>`
fields plus a scalar `gradient_strength`; `button.rs` builds a single flat view
from it. A gel surface — gradient fill, shadow stack, blurred overlay children —
is not representable. Following the `ThumbVisuals` and `PanelTheme::material`
precedents (a theme hands the widget a complete visual description, the widget
builds it), this plan adds a `ButtonSurface` struct.

- **Part A**: `ButtonSurface` — the theming primitive, consumed by `button.rs`.
- **Part B**: `AquaTheme` — the theme implementation (`src/theme/aqua.rs`).
- **Part C**: `widgets_demo` integration — theme slot + pinstripe wallpaper.
- **Part D**: gamma-sRGB compositing as the lumina-ui default — the app runner
  opts into `css_compat_colors()`, so themes render in the color space their
  values were designed in. Lands first; everything else builds on it.

Parts are designed together because Aqua is the first consumer of `ButtonSurface`
and will surface any API friction before the primitive stabilizes.

### Engine capabilities this relies on (all merged to lumina main)

| Capability | API | Proven by |
|---|---|---|
| Stacked shadows (outer + inset + spread) | `Style::box_shadow(Vec<Shadow>)` | `gel.rs` four-shadow stack |
| Animatable shadow-stack overrides | `StyleOverride::box_shadows` (element-wise when counts match) | `style_override.rs` |
| Blur-then-clip overlays | `Style::filter(Filter::Blur)` + ancestor `Overflow::Hidden` | shine (1px) / glow (3px) |
| Overlay above label text | `Style::z_index` (z-banded text) | shine at `z-index: 2` |
| Multi-stop / repeating gradients | `Style::inline_gradient(Gradient…)` | body gradient, pinstripe |
| Per-corner radii + overlap rule | `Style::corner_radii([f32; 4])` | shine's `2em 2em .5em .5em` |
| Label ink | `text_outline`, `text_blur_shadow`, `letter_spacing` | stroked label + blue shadow |

## Part A: `ButtonSurface`

### Goal

A theme-owned struct that fully describes a decorated button surface — fill,
shadow stack, blurred highlights, state deltas, label ink — so `button.rs` can
build the gel without the theme reaching into widget code. `None` (the default
everywhere) preserves the current flat path byte-for-byte; existing themes
recompile with zero visual change.

### Non-goals

- **Gel surfaces for other widgets** (slider thumb, checkbox, scrollbar).
  `ThumbVisuals` has shadow + glass but no gradient/shine; extending it is a
  follow-up once `ButtonSurface` proves the shape. Aqua v1 uses flat aqua
  accents for those widgets.
- **The pulsing default button.** Classic Aqua throbbed its default button on a
  ~1s cycle. That needs a driven animation timeline, not a state override — defer.

### API surface (`src/theme/mod.rs`)

```rust
/// A decorative blurred layer composited over a button's fill — Aqua's top
/// shine and bottom glow. Blurred first, then clipped by the button's shape
/// (the button gains `Overflow::Hidden` whenever highlights are present).
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceHighlight {
    /// Horizontal inset from each side edge, logical px.
    pub inset_x: f32,
    /// Band height, logical px.
    pub height: f32,
    /// Vertical anchor: offset from the top or bottom edge, logical px.
    pub anchor: HighlightAnchor,
    /// Corner radii [tl, tr, br, bl] — raw values; the engine's border-radius
    /// overlap rule normalizes overflow (so "2em-style" oversized radii are fine).
    pub corner_radii: [f32; 4],
    /// Vertical gradient stops (color, position 0..1), top → bottom.
    pub fill: Vec<(Color, f32)>,
    /// Gaussian blur radius, logical px. `0.0` = sharp.
    pub blur: f32,
    /// Render above the label text (Aqua's shine washes the glyph tops).
    pub above_label: bool,
}

/// Vertical anchor for a [`SurfaceHighlight`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HighlightAnchor {
    /// Offset from the button's top edge.
    Top(f32),
    /// Offset from the button's bottom edge.
    Bottom(f32),
}

/// Label ink treatment for a decorated button surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceLabel {
    /// Outline color and width (grows outward from the glyph edge).
    pub outline: Option<(Color, f32)>,
    /// Blurred text shadow: color, [x, y] offset, blur radius.
    pub shadow: Option<(Color, [f32; 2], f32)>,
    /// Letter spacing, logical px.
    pub letter_spacing: f32,
}

/// A complete decorated button surface — the gel. When a variant's surface is
/// `Some`, the button builds this instead of the flat color path.
#[derive(Debug, Clone, PartialEq)]
pub struct ButtonSurface {
    /// Vertical fill gradient stops (color, position 0..1), top → bottom.
    /// Translucency is intentional — classic Aqua fills are ~62% alpha.
    pub fill: Vec<(Color, f32)>,
    /// Resting shadow stack, in paint order (outer and inset freely mixed).
    pub shadows: Vec<Shadow>,
    /// Blurred decorative layers (shine, glow).
    pub highlights: Vec<SurfaceHighlight>,
    /// Extra glow shadow appended to the stack on keyboard focus.
    /// Replaces the focus ring for this button (Aqua focus is a halo, not a ring).
    pub focus_shadow: Option<Shadow>,
    /// Brightness delta on hover (mapped to `StyleOverride::brightness`).
    pub hover_brightness: f32,
    /// Brightness delta while pressed (typically negative — gel darkens).
    pub pressed_brightness: f32,
    /// Optional pressed-state shadow stack (deepened inset crease). Same length
    /// as `shadows` animates element-wise; different length swaps at midpoint.
    pub pressed_shadows: Option<Vec<Shadow>>,
    /// Label ink treatment.
    pub label: Option<SurfaceLabel>,
}
```

New `ButtonTheme` fields (both `Option`, both defaulting to `None` — themes
constructed with `..Default::default()` are untouched):

```rust
pub struct ButtonTheme {
    // …existing fields…
    /// Decorated surface for the Primary variant (Aqua: the blue gel).
    pub primary_surface: Option<ButtonSurface>,
    /// Decorated surface for the Secondary variant (Aqua: the clear/white gel).
    pub secondary_surface: Option<ButtonSurface>,
}
```

Ghost and Danger keep the flat path in v1 — classic Aqua had exactly two gel
treatments (blue default-action, clear everything-else), and Danger-as-gel is a
recolor question we can answer when a theme actually wants it.

**Units are logical px, not fractions.** The theme owns both the button height
and the surface geometry, so it keeps them consistent (the values below are the
CSS fixture's em lengths scaled to Aqua's button height). `button.rs` multiplies
all of it by the density scale, same as height/padding today.

**Re-exports:** add `Shadow` and `Filter` to the lumina re-export block in
`lib.rs` (`Gradient` is already there) so themes can build surfaces from the
prelude.

### `button.rs` build-path changes

In `Button::build()`, after resolving `ButtonThemeColors` (which snapshots both
surface fields), when the active variant has a surface and the button is enabled:

1. **Base style** — `.inline_gradient()` from `fill` (90°, stops as given),
   `.box_shadow(shadows.clone())`, `.overflow(Overflow::Hidden)` when highlights
   exist. Corner radius comes from the existing `effective_corner_radius()`
   (Aqua sets `ControlShape::Pill` → exact half-height, the pill idiom).
   The flat `background`/`gradient_strength` branches are skipped.
2. **Highlight children** — one absolutely-positioned `View` per
   `SurfaceHighlight`: `left(inset_x)`, `right(inset_x)` (width derives from the
   insets, so highlights track the button's content-driven width),
   top/bottom from `anchor`, `.corner_radii()`, `.inline_gradient()`,
   `.filter(Filter::Blur(blur))` when `blur > 0`, `.z_index(2.0)` when
   `above_label`, and `pointer_events(false)`. Appended after the label content.
3. **State overrides** —
   - hover: `StyleOverride::brightness(hover_brightness)`;
   - pressed: `brightness(pressed_brightness)` plus
     `box_shadows(pressed_shadows)` when present;
   - focused: `box_shadows(shadows + focus_shadow)`. To make the halo *fade in*
     rather than pop, the resting stack is padded with a zero-alpha copy of the
     focus shadow so the counts match and `StyleOverride::box_shadows` animates
     element-wise (its documented behavior).
   The `focused_style` outline ring is not applied when `focus_shadow` is set —
   the halo *is* the focus indicator. The existing spring transition applies
   unchanged.
4. **Label ink** — when `label` is set: `.text_outline()`, `.text_blur_shadow()`,
   `.letter_spacing()` on the label view (both the icon-row and text-only paths).
5. **Disabled** — flat path with the existing disabled colors. A greyed gel
   reads as *broken* gel; flat grey reads as disabled.

**Interaction guard:** the surface path must never call `Style::with_material()`
— an inline material stops the renderer synthesizing from `style` shadows and
gradients (see `feedback_inline_material_clobbers_style`). `ControlShape::Squircle`
currently routes through `with_material(corner_smoothing)`; if a theme sets both
a squircle shape and a surface, the surface wins and corner smoothing is skipped.
Debug-assert and document this on the field.

**Estimated scope:** ~120 lines of new structs in `theme/mod.rs`, ~130 lines in
`button.rs` (a `build_surface_*` branch alongside the flat path), no changes to
other widgets.

## Part B: `AquaTheme` (`src/theme/aqua.rs`)

A light theme at Ember/Solstice scale (~900 lines), following their file
structure: doc-comment palette table, color constants, per-widget sub-themes,
platform abstraction overrides.

### Geometry: scaling the fixture

The fixture renders at `1em = 48px`, button height `1.75em = 84px`. Aqua's
button height is **32px** (density 1.0), so every fixture length scales by
`s = 32/84 ≈ 0.381`. Derived values (rounded to quarter px where it matters):

| Element | Fixture (px @ 84) | Aqua (px @ 32) |
|---|---|---|
| Outer drop shadow | offset 18, blur 24 | offset 6.9, blur 9.1 |
| Tight blue shadow | offset 6, blur 6 | offset 2.3, blur 2.3 |
| Inset crease | offset 12, blur 24 | offset 4.6, blur 9.1 |
| Inset bloom | offset 18, blur 24, spread 12 | offset 6.9, blur 9.1, spread 4.6 |
| Focus halo | blur 24 | blur 9.1 |
| Shine | h 27.7, top 4.2, inset 21, radii [96, 96, 24, 24], blur 1 | h 10.6, top 1.6, inset 8, radii [36.6, 36.6, 9.1, 9.1], blur 0.4 |
| Glow | h 27.7, bottom 8.4, inset 30, radius 36, blur 3 | h 10.6, bottom 3.2, inset 11.4, radius 13.7, blur 1.1 |

Radii stay oversized on purpose — the engine's overlap rule normalizes them,
which is what produces the shine's tangent side-arcs. Sub-pixel blurs (0.4, 1.1)
are valid filter radii. These are starting values; expect one geometry tuning
pass against screenshots. Colors need no tuning — with Part D in place the
fixture's CSS values port verbatim and composite the way the reference does.

### Palette

Ported verbatim from the fixture's CSS (Part D makes them composite as the
reference does; only the clear-gel greys are new design):

- **Fill (primary gel):** `rgba(0,65,184,.625)` → `rgba(45,115,199,.625)` →
  `rgba(33,160,196,.625)` at stops 0 / 0.5 / 1.
- **Shadow stack colors:** black 30%, `rgb(0,78,187)` 50% / 75%, `rgb(0,17,49)` 80%.
- **Focus halo:** `rgba(52,106,227,.5)`.
- **Secondary (clear gel):** same shadow/highlight architecture, white-to-grey
  fill (`rgba(255,255,255,.9)` → `rgba(235,235,235,.7)`), neutral grey shadows.
- **ThemeColors:** background `#F0F0F0` (pinstripe base tone), surfaces white,
  primary/accent `#2D73C7`, text near-black, selection a translucent aqua.

### Sub-themes beyond buttons (flat, aqua-accented — v1)

- `ButtonTheme`: height 32, `ControlShape::Pill`, `primary_surface` +
  `secondary_surface` as above; label: no outline at 13px font (the fixture's
  stroke doesn't survive the scale-down legibly), soft blue text shadow on
  primary only, letter spacing `0.0375em ≈ 0.5px`.
- `SliderTheme`: white round thumb via existing `ThumbVisuals` (border + drop
  shadow), aqua-filled track. Gel thumb is the named v2 follow-up.
- `TextInputTheme`: white field, 1px `#B0B0B0` border; focus via `FocusRingTheme`
  as a wide translucent aqua **ring** (`width ~3`, `offset 0`, color
  `rgba(52,106,227,.5)`) — the closest current approximation of Aqua's halo for
  non-surface widgets.
- Checkbox / tabs / select / menu / scrollbar / toast / progress: existing flat
  fields with the aqua accent; scrollbar thumb as an aqua pill.
- `MotionProfile`: soft spring (Aqua was gentle, not snappy).

## Part C: `widgets_demo` integration

- `THEME_NAMES` → 7 entries (`"Aqua"` appended), `make_theme()` arm 6,
  `AQUA_THEME_INDEX` const alongside `GLASS_THEME_INDEX`.
- **Pinstripe wallpaper**, following the Glass wallpaper hook exactly
  (`widgets_demo.rs` outer-children special case): an absolute, `pointer_events(false)`
  view with the fixture's repeating gradient — `#F0F0F0` / `#FFF` in 4px bands
  via `Gradient::linear(90°)…repeating()`.
- Update the ⌘D help line in `examples/widgets_demo.rs`.
- `theme_verification` example and `widgets_demo_web` pick the theme up through
  the same `make_theme` path / theme list; verify the web demo builds (new
  `ButtonTheme` fields default, so Frosted/Obsidian need no edits this time).

## Part D: gamma-sRGB compositing as the lumina-ui default

### Decision

lumina-ui's app runner opts into `css_compat_colors()` (`RendererConfig` →
`BlendSpace::Srgb`) **by default**. Lumina the engine keeps its linear default —
this is a product decision in the widget layer, exactly the "explicit opt-in"
the engine's color-space plan anticipated (`lumina/docs/completed/PER_OPERATION_COLOR_SPACE_PLAN.md` §1.3:
"browser parity is an explicit opt-in, never a silent default change").

### Rationale

Every mainstream 2D UI stack blends and interpolates on gamma-encoded sRGB
values: UIKit/Core Animation (Apple's Metal docs warn that linear-blending sRGB
pixel formats *won't match* UIKit output), browsers, Skia/Flutter, Windows,
Figma, Photoshop's default. Linear-light compositing is the norm in 3D/game
rendering — lumina's heritage — not in widget toolkits. Every color a designer
picks was calibrated under gamma-space blending; a widget toolkit should render
those colors the way they were designed. The engine plan's own sharp edge makes
the text case: under linear blending, black-on-white glyphs render lighter than
on every mainstream platform (macOS/ClearType stem-darken to compensate).
Gamma compositing makes lumina-ui text weight match the platforms around it.

Verified consequences (numeric, from the engine's blend-space goldens): the gel
body `rgba(0,65,184,.625)` over white composites to `(96,136,211)` — the
browser triple — instead of linear's washed `(168,174,215)`.

### Mechanics

- `finish_init` in `src/app.rs` builds `RendererConfig::default()` (~line 1284
  today); switch to `.css_compat_colors()`. One call flips compositing and
  simple-gradient interpolation together; **filter chains stay linear** under
  the per-operation `BlendSpace` design (gamma-space blur has dark-fringe
  artifacts — the engine's linear filter default remains the right one).
- `AppBuilder` grows an escape hatch: `.blend_space(BlendSpace)` for consumers
  who want the engine's linear pipeline (e.g. game-adjacent apps embedding
  widgets). Re-export `BlendSpace` from the prelude.
- Headless/golden harnesses used by lumina-ui tests follow the same default so
  goldens match what apps render.

### Costs (one-time, bounded)

- **Every lumina-ui golden re-baselines** (~104 files; same process as the
  renderer-drift re-baseline of 2026-07). Regenerate surgically, inspect
  visually — translucent overlays gain saturation, text gains weight; both move
  toward the macOS/browser rendering of the same values.
- **A visual pass over the six existing themes** in `widgets_demo` (desktop +
  wasm). Expected a free upgrade — these palettes were designed in design-tool
  color space — but each theme gets eyeballed before sign-off.

## Testing & verification

- **Unit tests** (`cargo test`): surface presence routes the build path
  (gradient + shadow count + overflow set; flat path untouched when `None`);
  focus stack is padded to matching length; highlight anchor math; disabled
  falls back to flat.
- **Golden tests** (`--features testing`): follow the per-theme golden pattern —
  `aqua_buttons` (rest/hover/pressed/focus of primary + secondary),
  `aqua_widgets` (full demo sweep on pinstripe). Regenerate surgically with
  `--exact` names; visually inspect every new baseline before committing.
- **MCP verification**: `launch` `widgets_demo`, cycle to Aqua, `list_elements`
  for structure, ≤3 screenshots (initial, pressed/focused state).
- **Perf spot-check**: each highlight is a filter-layer blur pass — 2 per gel
  button, ~8 buttons in the demo ≈ 16 small-radius passes/frame. Expected fine
  (radii ≤ 1.1px), but measure frame time with the demo's stats before calling
  it done; if it's not fine, that's a lumina batching conversation, not a
  reason to fake the blur.

## Resolved decisions

1. **Compositing space → gamma-sRGB by default** (Part D). Previously an open
   question ("hand-tune Aqua under linear"); resolved in review — the fixture's
   colors port verbatim and every theme renders in the space its values were
   designed in. Filters stay linear per-operation.

## Open questions

1. **Secondary gel palette.** The fixture only proves the blue gel; the clear
   gel's greys are designed here, not ported. Expect a screenshot-driven tuning
   pass.
2. **Focus halo for non-button widgets.** A `FocusIndicatorStyle::Halo` variant
   (soft outer glow instead of a ring) would let text inputs and checkboxes
   match the button's focus treatment. Deferred — the wide translucent ring is
   close, and the enum change touches every focus consumer.

## Implementation order

1. **Part D** — `css_compat_colors()` default in the app runner + golden
   harness, `AppBuilder::blend_space()` escape hatch, full golden re-baseline,
   visual pass over the six existing themes (desktop + wasm). Independent of
   everything else and Aqua's colors depend on it, so it lands first.
2. **Part A** — structs, `button.rs` surface branch, re-exports, unit tests.
   Lands with every existing theme visually unchanged (goldens prove it).
3. **Part B** — `aqua.rs` with the scaled values; iterate against MCP screenshots.
4. **Part C** — demo slot + pinstripe wallpaper + help text.
5. Goldens, perf spot-check, `THEME_SPECIFICATION.md` entry, README theme list.
