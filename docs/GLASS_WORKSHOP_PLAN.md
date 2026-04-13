# Glass Workshop & `rotatable()` Primitive

**Status:** Proposed — awaiting `clipped-backdrop-blur` merge to main
**Motivating feature:** Per-quad rotation in the backdrop/lens pipeline (commit `342bc14` on main; clipped-path extension in the `clipped-backdrop-blur` worktree)

## Overview

The rotation work in `342bc14` (and its clipped-path counterpart in `c79d1f6`) made every lens parameter in the material composite pipeline — SDF mask, gradient-based refraction, center magnification, displacement — respect per-quad rotation. The feature needs a forcing function: an interactive tool that exercises rotation end-to-end alongside every other lens parameter.

That tool is the **Glass Workshop** — a lumina-ui example where the user manipulates layered glass panels over a patterned backdrop with live property controls. ("Lens" was the working title; the scope expanded during design to cover the full glass material surface, not just the lens/refraction subset, and the name followed.) The tool's guiding requirement is that **any glass material expressible in Lumina must be reachable from the workshop UI** — not just optical properties (displacement, IOR, edge refraction), but also composition (tint, glass fill, blur radius, noise, adaptive vibrancy) and surface lighting (specular, fresnel, light position, inset, surface effect). If a shipped preset (`Material::glass_clear`, `glass_regular`, `liquid_glass_lens`, `holographic`) can't be reconstructed parameter-for-parameter in the workshop, the workshop is incomplete.

This plan covers:

- **Part A**: A new `rotatable()` primitive in lumina-ui (required dependency; nothing in the widget layer currently supports rotation gestures).
- **Part B**: The Glass Workshop example itself, composing `rotatable`, `draggable`, and existing property widgets.

The two are designed together because the workshop is the first consumer of `rotatable` and will surface any API friction before the primitive stabilizes.

---

## Part A: `rotatable()` Primitive (lumina-ui)

### Goal

A reusable view wrapper in lumina-ui that adds rotation gestures to any View, mirroring the shape of the existing `draggable()` primitive. The caller owns a `Signal<f32>` holding the current angle (in radians, matching `Style::rotate`) and the primitive writes to it in response to gesture input.

### Non-goals

- Skew, scale, or 3D rotation — out of scope; separate primitives if needed later.
- Multi-touch pinch-rotate — desktop-first; touch via pointer emulation.
- Rotation about an arbitrary pivot — v1 rotates around the view's geometric center. Custom pivots can be a v2 escape hatch.

### API surface

```rust
// Builder, mirrors the shape of draggable()
pub fn rotatable(view: View, angle: Signal<f32>) -> Rotatable;

impl Rotatable {
    /// Rotation increment for Left/Right arrow keys. Default: 1° (converted to radians).
    pub fn key_step_degrees(self, degrees: f32) -> Self;

    /// Multiplier for Shift+Left/Right. Default: 15×.
    pub fn key_shift_multiplier(self, mult: f32) -> Self;

    /// Show a visible handle above the view when focused. Default: true.
    pub fn show_handle(self, show: bool) -> Self;

    /// Alt-drag anywhere inside the view rotates (no handle needed). Default: true.
    pub fn alt_drag(self, enabled: bool) -> Self;

    /// Lifecycle callbacks — optional side effects (undo history, analytics, etc).
    pub fn on_rotate_start(self, f: impl Fn(f32) + 'static) -> Self;
    pub fn on_rotate_change(self, f: impl Fn(f32) + 'static) -> Self;
    pub fn on_rotate_end(self, f: impl Fn(f32) + 'static) -> Self;

    pub fn build(self) -> View;
}
```

Composes cleanly with `draggable`:

```rust
let position = Signal::new(Vec2::new(100.0, 100.0));
let angle    = Signal::new(0.0);

draggable(
    rotatable(shape_view, angle).build(),
    DragData::new(lens_id),
)
.on_move(move |p| position.set(p))
.build()
```

### Gesture semantics

Three input paths write to the same `Signal<f32>`:

1. **Rotation handle** (visible when focused, `show_handle(true)`)
   - Small 10×10 circle anchored at the top of the view at distance `height/2 + 16px` from center, rotated with the view.
   - On pointer-down: record `(start_pointer_angle, start_rotation)` where `start_pointer_angle = atan2(pointer - center)`.
   - On pointer-move: `angle = start_rotation + (atan2(current_pointer - center) - start_pointer_angle)`, normalized to shortest-path through wraparound.
   - Cursor: custom rotation glyph on hover.

2. **Alt+drag** (anywhere in the view body, when `alt_drag(true)`)
   - Same math as the handle.
   - Activated by the Alt modifier at pointer-down.
   - Does not conflict with plain drag — un-modified drags pass through to `draggable`.

3. **Keyboard** (when view has focus)
   - `ArrowLeft` / `ArrowRight`: `angle ± key_step_degrees.to_radians()`.
   - `Shift + Arrow*`: step multiplied by `key_shift_multiplier`.
   - `0`: reset to `0.0`.

### Interaction with `draggable`

`draggable` and `rotatable` must not fight for the same pointer stream. Resolution rule, evaluated at pointer-down:

- Event hits the rotation handle → `rotatable` claims.
- Event hits view body AND Alt is held AND `alt_drag(true)` → `rotatable` claims.
- Otherwise → event passes through to `draggable` or whatever lower handler exists.

Implementation: `rotatable` wraps the view in a pointer-intercept layer that sets `pointer_events_pass_through` when neither claim condition matches.

### Visual affordance

The rotation handle is a child `View` injected into the layout tree only when:
- `show_handle(true)` (default), and
- the parent view has focus (via `FocusManager` observation).

It inherits the theme's focus-ring color for consistency. A short radial line connects the view's top edge to the handle so the rotation pivot is visually obvious.

### State layout

```rust
struct RotatableState {
    angle: Signal<f32>,              // caller-owned, authoritative
    active: Option<GestureSource>,   // None | Handle | AltDrag
    start_rotation: f32,             // captured at pointer-down
    start_pointer_angle: f32,        // captured at pointer-down
    focused: Signal<bool>,           // drives handle visibility
}

enum GestureSource { Handle, AltDrag }
```

No internal animation. The `Signal<f32>` change triggers re-render; if smoothing is desired, the caller wraps the signal with a spring.

### Edge cases

- **Wraparound at ±π**: compute the *shortest-path* delta so a drag across the wrap doesn't register as a –358° rotation.
- **Sub-pixel jitter**: only write the signal when `|new - current| > ε` (ε ≈ 0.0005 rad ≈ 0.03°) to avoid re-render spam.
- **Loss of focus mid-gesture**: continue the gesture until pointer-up; don't cancel.
- **Nested `rotatable`**: inner claims first. Outer only fires if inner passes through.

### Tests

1. **Unit — angle math**: `atan2` at cardinal directions (0°, 90°, 180°, 270°) returns expected values; shortest-path logic handles the ±π discontinuity.
2. **Unit — epsilon gate**: sub-ε deltas don't trigger signal writes.
3. **Integration (headless harness)**: simulate pointer-down on handle, drag 90°, pointer-up — assert signal equals π/2.
4. **Golden**: focused view renders handle; unfocused does not; `show_handle(false)` hides it regardless of focus.
5. **Keyboard**: `ArrowRight`, `Shift+ArrowRight`, and `0` produce the configured deltas and reset respectively.
6. **Composition**: `draggable(rotatable(view, angle), ...)` — verify drag and rotation don't interfere; Alt+drag rotates, plain drag translates.

### File layout & LOC estimate

```
lumina-ui/
  src/
    gestures/
      rotatable.rs            (~200 LOC — builder, state, pointer/key handlers)
      mod.rs                  (re-export)
    lib.rs                    (pub use gestures::rotatable)
  tests/
    rotatable.rs              (~100 LOC)
  examples/
    rotatable_demo.rs         (~80 LOC — minimal standalone demo, not the workshop)
```

Estimated ~380 LOC, one new test file, one minimal demo, no new dependencies.

### Open question (to resolve before implementing)

**Should `rotatable` own the handle's rendering, or expose a slot?** Owning it makes every consumer consistent. Exposing a slot lets themes/apps substitute custom handles.

**Recommended default**: owned + themed via focus-ring color, with a `.with_handle(view)` escape hatch for v2.

---

## Part B: Glass Workshop Example (lumina-ui)

### Goal

An interactive tool that lets the user:
- Compose a scene of layered glass panels with non-lens decorations (solid quads, gradient shapes).
- Drag any element, rotate any focused element, resize by drag handles.
- Edit every property of the selected element live via a side panel.
- Swap backdrop patterns to see how the lens responds.

The workshop doubles as a diagnostic tool (regressions in the lens pipeline are immediately visible and interactive) and a creative tool (designers discover non-obvious parameter combinations).

### Scene model

The workshop canvas holds an ordered list of **elements**. Two kinds:

```rust
enum Element {
    Lens(LensSpec),       // glass panel; renders via ClippedQuadGroup
    Decoration(DecoSpec), // solid quad or gradient; composited behind/between lenses
}

struct LensSpec {
    id: ElementId,
    z: Signal<f32>,
    position: Signal<Vec2>,
    size: Signal<Vec2>,
    angle: Signal<f32>,                  // radians
    shape: Signal<LensShape>,            // Rect | Ellipse | Polygon(n)
    material: Signal<Material>,          // lumina::Material — the authoritative schema
}

struct DecoSpec {
    id: ElementId,
    z: Signal<f32>,
    position: Signal<Vec2>,
    size: Signal<Vec2>,
    angle: Signal<f32>,
    shape: Signal<LensShape>,
    fill: Signal<Fill>,                   // Solid(Color) | Gradient(a, b) | Image(handle)
}
```

All fields are `Signal` so widgets bind once and updates re-render.

**Why `Signal<Material>` instead of a reduced `MaterialParams` bag.** An earlier draft of this plan defined a flat ten-field `MaterialParams` struct. Auditing it against `lumina::backend::materials::Material` (`/Users/you/Dev/lumina/src/backend/materials.rs:713`) and its inner `BackdropConfig` (`/Users/you/Dev/lumina/src/compositor/config.rs:248`) revealed ~20 fields the reduced schema silently dropped — including parameters the shipped presets rely on (specular, fresnel, light position, glass_tint_color, noise, adaptive vibrancy). Binding directly to `Material` means (a) every shipped preset is reproducible by construction, (b) new fields Lumina adds appear in the inspector the day they land, without a translation layer going stale, and (c) saved scenes serialize the exact struct the renderer consumes. The workshop's whole point is to be a *general* material generator — a subset schema defeats the purpose.

### Parameter coverage

Every knob the inspector must expose, grouped by where it lives in Lumina's type hierarchy. This is the canonical list — if a knob isn't here, it isn't a glass material parameter.

**Top-level `Material` (surface/lighting, outside the backdrop composite):**

| Field | Range | Notes |
| --- | --- | --- |
| `corner_smoothing` | 0..1 | Squircle blend for the mask; `0.0` = rounded rect, `0.6` = Apple squircle. Distinct from the backdrop's own `corner_smoothing` which governs SDF clipping. |
| `specular_intensity` | 0..1 (typ) | Highlight brightness. `glass_clear` = 0.15, `glass_regular` = 0.25. |
| `specular_power` | 1..64 | Highlight tightness. Higher = sharper. |
| `fresnel` | 0..1 | Rim-lighting strength. `glass_clear` = 0.5, `glass_regular` = 0.3. |
| `light_position` | (0..1, 0..1) | Normalized xy for the specular/fresnel light source. |
| `lighting_mode` | Static \| Cursor \| Animated | Drives whether light_position follows cursor or animates. |
| `dynamic_lighting_strength` | 0..1 | Intensity of the dynamic component when `lighting_mode != Static`. |
| `inset_intensity` + `inset_spread` | 0..1, 0..∞px | Inner-shadow "depth" effect. |
| `surface_effect` | Static \| Shimmer \| Pulse \| Ripple | Procedural surface overlay (orthogonal to UV displacement below). |
| `surface_effect_intensity` | 0..1 | |
| `surface_effect_chromatic` | 0..∞ | Chromatic dispersion on the overlay. |
| `surface_effect_speed` | 0..∞ | Animation rate. |
| `shadow` | (softness, color, [x,y]) | Drop shadow behind the quad. |
| `border` | (width, color) | Stroke around the quad. |

**Nested `BackdropConfig` (the blur composite + displacement pipeline):**

| Field | Range | Notes |
| --- | --- | --- |
| `blur_radius` | 0..50 | Blur amount; interpretation depends on `algorithm`. |
| `downsample_factor` | 0.125..1.0 | Blur resolution scaling. Perf vs. quality. |
| `algorithm` | Gaussian \| Kawase \| DualFilter | Blur algorithm. |
| `vibrancy` | 0..2 | Selective saturation; `1.0` = neutral. |
| `brightness` | -1..1 | Multiplicative (`color *= 1 + brightness`). |
| `tint` | Color | Effect-intensity tint applied *during* composite. |
| `glass_fill_color` | Color | Semi-opaque base blended *before* processing. |
| `glass_tint_color` | Color | User-facing tint overlaid *after* all processing. This is distinct from `tint` — Apple's `.tint(.blue)` maps here. |
| `noise_intensity` | 0..0.15 | Anti-banding dither. |
| `noise_stable` | bool | Temporally stable (non-flickering) noise. |
| `blue_noise` | bool | Blue-noise vs. white-noise distribution. |
| `displacement_shape` | None \| ConvexLens \| ConcaveLens \| Ripple \| HeatHaze \| Swirl | Enum `0..=5`. |
| `displacement_strength` | 0..1 (shape-dependent) | Lens magnification / ripple amplitude / heat distortion / swirl rotation. |
| `displacement_edge_strength` | 0..1 | **Lens shapes only.** For Ripple/HeatHaze/Swirl this field is ignored — the inspector must grey it out based on the shape. |
| `displacement_ior` | 1..3 (shape-dependent) | Index of refraction for lenses; re-purposed as frequency / noise-scale / falloff-exponent for other shapes. The inspector's label should change with the shape. |
| `corner_smoothing` | 0..1 | SDF mask corner smoothing (for clipping the backdrop region). |
| `layer` | u32 | Backdrop stacking for modal-over-sidebar effects. |
| `linear_space` | bool | Process in linear color space (default true). |
| `reduced_transparency` | bool | Accessibility flag; replaces blur with solid color. |
| `solid_fallback_color` | Color | Used when `reduced_transparency = true`. |
| `adaptive` | `Option<AdaptiveVibrancyConfig>` | `None` = standard single-sample vibrancy; `Some` enables multi-scale + temporal. |

**Nested `AdaptiveVibrancyConfig` (only when `adaptive = Some`):**

| Field | Range | Notes |
| --- | --- | --- |
| `sample_radius` | 1.0..2.0 | `1.0` = 3×3 kernel, `2.0` = 5×5. |
| `vibrancy_boost` | 0..1 | Additive to base `vibrancy`. |
| `border_blend` | 0..1 | `0` = soft 2px feather, `1.0` = hard cutoff. |
| `temporal_blend` | 0..0.5 | Blend weight with previous frame. |
| `blend_mode` | Auto \| Lighten \| Darken \| Overlay \| SoftLight | |

### Shape-dependent parameter semantics

Several displacement fields change meaning across shapes. The inspector must reflect this rather than showing a static label:

| Shape | `displacement_strength` label | `displacement_ior` label | `displacement_edge_strength` |
| --- | --- | --- | --- |
| ConvexLens | "Magnification" | "IOR" | enabled |
| ConcaveLens | "Magnification" | "IOR" | enabled |
| Ripple | "Wave amplitude" | "Wave frequency" | **disabled** |
| HeatHaze | "Distortion" | "Noise scale" | **disabled** |
| Swirl | "Rotation (rad)" | "Falloff exponent" | **disabled** |
| None | (hidden) | (hidden) | (hidden) |

### Default scene

Mirrors the `clipped_backdrop_nested_two_panels` golden so the workshop opens to the exact layout the fix was validated against:

```
Checkerboard backdrop (400×300)
├── gradient circle at (300, 120) 100×100, blue→red radial
├── red decoration at (50, 40) 300×220
├── lens 1: Material::glass_regular() at (30, 20) 340×260 z=1.0
└── lens 2: Material::glass_clear()   at (60, 30) 240×200 z=2.0, rotated 15°
```

Both lenses are constructed from the shipped presets — not hand-tuned knob values — so the default scene is a visual contract between Lumina's preset output and the workshop's renderer. A regression in either surfaces here first. New users also land on a scene where rotation is already visible on the top lens — the primary feature being demonstrated.

### Layout

```
┌──────────────────────────────────────┬───────────────────┐
│                                      │ Inspector         │
│                                      │                   │
│       canvas                         │ [Transform]       │
│                                      │   x, y            │
│                                      │   width, height   │
│   ┌──────────────────────┐           │   rotation (°)    │
│   │  lens 1 (glass_reg.) │           │                   │
│   │                      │           │ [Shape]           │
│   │  ┌────────────┐      │           │   corner_radius   │
│   │  │  lens 2    │      │           │   shape: ▾        │
│   │  │ rotated    │      │           │                   │
│   │  └────────────┘      │           │ [Material]        │
│   │   red deco           │           │   displacement: ▾ │
│   │   ● gradient         │           │   lens_strength   │
│   └──────────────────────┘           │   edge_strength   │
│                                      │   ior             │
│   [Backdrop: Checkerboard ▾]         │   blur_radius     │
│                                      │   vibrancy        │
│                                      │   brightness      │
│                                      │   tint            │
│                                      │   glass_fill      │
│                                      │                   │
│                                      │ [+ Add Lens]      │
│                                      │ [+ Add Decoration]│
│                                      │ [Duplicate]       │
│                                      │ [Delete]          │
└──────────────────────────────────────┴───────────────────┘
```

Composition with existing lumina-ui widgets:

```rust
split_view(
    canvas_view(...),
    scroll_view(inspector_panel(selected))
).ratio(0.70)
```

### Interactions

| Gesture | Effect |
| --- | --- |
| Click an element | Set selected; show handles; panel binds to its signals. |
| Click empty canvas | Clear selection. |
| Drag element | Updates `position`. Shift+Drag constrains to axis. |
| Drag rotation handle (visible when focused) | Updates `angle`. |
| Alt+Drag inside element | Updates `angle` (same as handle). |
| Left/Right | Rotate focused element by 1°. |
| Shift+Left/Right | Rotate focused element by 15°. |
| `0` | Reset focused element's rotation. |
| Tab / Shift+Tab | Cycle selection through elements by z-order. |
| Esc | Clear selection. |
| `D` | Duplicate selected. |
| `Delete` / `Backspace` | Delete selected. |
| `[` / `]` | Move selected down/up in z-order. |

### Inspector panel

Tabbed by category for compactness, always scrollable. Group labels match Lumina's own field groupings so a reader moves smoothly between the inspector UI and the engine source:

- **Transform** — position (`number_input × 2`), size (`number_input × 2`), rotation (`slider` in degrees), shape (`select`).
- **Composite** (nested `BackdropConfig`, color + blur subset) — `blur_radius`, `algorithm`, `downsample_factor`, `vibrancy`, `brightness`, `tint`, `glass_fill_color`, `glass_tint_color`. Two distinct color swatches for tint vs. glass_tint with tooltips explaining the pipeline stage each one acts on.
- **Displacement** (nested `BackdropConfig`, refraction subset) — `displacement_shape` (`select`), `displacement_strength`, `displacement_edge_strength`, `displacement_ior`, `corner_smoothing` (the backdrop SDF one). Labels and enabled-state follow the shape-dependent table above.
- **Lighting** (top-level `Material`) — `specular_intensity`, `specular_power`, `fresnel`, `light_position` (`xy_pad` widget ideal; fall back to two sliders), `lighting_mode` (`select`), `dynamic_lighting_strength`, `inset_intensity`, `inset_spread`.
- **Surface Effect** (top-level `Material`) — `surface_effect` (`select`), `surface_effect_intensity`, `surface_effect_chromatic`, `surface_effect_speed`. Collapsed by default when `surface_effect == Static`.
- **Shape Styling** (top-level `Material`) — `corner_smoothing` (the Material one, for the mask), `border` (width + color), `shadow` (softness + color + offset).
- **Noise** — `noise_intensity`, `noise_stable`, `blue_noise`.
- **Adaptive Vibrancy** — a single toggle to enable/disable (`adaptive: Option<...>`). When on, reveals `sample_radius`, `vibrancy_boost`, `border_blend`, `temporal_blend`, `blend_mode`.
- **Advanced** — `layer`, `linear_space`, `reduced_transparency`, `solid_fallback_color`.
- **Decoration** only — fill (`select`: Solid / Gradient / Image) with dynamic controls per variant.

Collapsed-by-default groups: Surface Effect (when Static), Adaptive Vibrancy (when None), Advanced, Noise. This keeps the default inspector short while leaving every knob one click away.

Preset buttons at the top of the panel, each writing the full `Material` atomically: **Glass Clear** (`Material::glass_clear`), **Glass Regular** (`Material::glass_regular`), **Glass Regular (Dark)** (`Material::glass_regular_dark`), **Liquid Glass Lens** (`Material::liquid_glass_lens`), **Holographic** (`Material::holographic`), **Custom** (no-op, preserves current state). Using the engine's real constructors — not redefined local copies — guarantees preset fidelity tracks upstream.

### Backdrop patterns

A global backdrop selector drives what renders behind all glass. Options:

- Solid color (`color_picker`)
- Checkerboard (matches test fixtures; configurable cell size)
- Linear gradient (two `color_picker`s)
- Radial gradient
- Text block (Lorem ipsum, configurable font size)
- Image (file picker, v2)

The backdrop is a `ClippedQuadGroup` rendered at z=0.

### Rendering

The workshop uses the clipped backdrop path exclusively — it's the fit-for-purpose path when an app owns its own groups, and it exercises both the auto-path and clipped-path rotation fixes that this plan's feature depends on.

```rust
let groups = vec![
    ClippedQuadGroup {
        clip_rect: None,
        clip_shapes: vec![],
        alpha_mask: None,
        quads: workshop_state.build_quads(),   // honors z, rotation, material
        overlay_index: None,
        scroll_container_key: None,
    }
];

renderer.frame(clear_color, time)?
    .clipped_groups(&groups)   // assumes Renderer adds this before workshop lands
    .present()?;
```

This assumes the Path A API extension from the scouting phase (a `.clipped_groups()` method on `Frame`). If that API isn't in place when the workshop is built, fall back to driving `compositor.render_clipped_quads(...)` directly — see `tests/visual/clipped_backdrop_nested.rs` for the reference pattern.

### Persistence (v2, post-MVP)

- **Save scene** → JSON with position/rotation/material for every element.
- **Load scene** → reconstruct signals from JSON.
- **Preset library** → shareable named scenes (e.g. "Stacked Glass", "Refraction Test", "Corner Pinch Regression").

Not part of MVP — shippable without this.

### Tests

The workshop is an example, not a library, so golden-test coverage is the primary safety net:

1. **Default-scene golden**: fresh workshop at startup matches the nested-two-panels baseline exactly. Canary for the underlying fix.
2. **Drag-to-position golden**: programmatically drag lens 2 to a fixed offset; golden captures result.
3. **Rotation-via-keyboard golden**: press Right 45 times on selected lens; golden matches 45° rotation baseline.
4. **Preset fidelity goldens**: applying each preset (`glass_clear`, `glass_regular`, `glass_regular_dark`, `liquid_glass_lens`, `holographic`) produces a distinct stable golden. These double as contract tests — if Lumina changes a preset, the workshop's golden shifts and the change is reviewed deliberately rather than discovered in production.
5. **Shape-dependent label test**: switch `displacement_shape` across all six values; assert the inspector labels + disabled-state for `displacement_strength` / `displacement_ior` / `displacement_edge_strength` follow the shape-dependent table.
6. **Round-trip test**: construct `Material::glass_regular()`, feed it into the inspector's reverse-binding, read every widget's value, and assert it matches the preset's field values field-for-field. This is the workshop's proof that "any glass material is reachable."

### File layout & LOC estimate

```
lumina-ui/
  examples/
    glass_workshop.rs              (~200 LOC — top-level event loop, state wiring)
    glass_workshop/
      state.rs                    (~100 LOC — Element/LensSpec/DecoSpec; Material comes from lumina)
      canvas.rs                   (~150 LOC — renders scene, handles selection/drag)
      inspector.rs                (~400 LOC — tabbed property panel across all Material + BackdropConfig + AdaptiveVibrancy fields)
      shape_labels.rs             (~40 LOC — shape-dependent label/enabled tables for displacement widgets)
      backdrop.rs                 (~80 LOC — backdrop pattern builders)
  tests/
    glass_workshop_golden.rs       (~180 LOC — goldens + preset round-trip)
```

Estimated ~1,150 LOC across 6 source files and one test file. The inspector grew vs. the earlier estimate because it now covers the full parameter surface; there is no separate `presets.rs` because presets are just `Material::*` constructors called from a button handler.

---

## Sequencing

1. **Merge `clipped-backdrop-blur` into main** (includes rotation fix for the clipped path).
2. **Add `Frame::clipped_groups()` to lumina**'s public Renderer API (or confirm it's already in place post-merge). Small addition (~20 LOC) — the workshop and future consumers both need it.
3. **Implement `rotatable()` in lumina-ui** with its own tests and minimal demo. Lands standalone; workshop doesn't block it.
4. **Build `examples/glass_workshop.rs` in lumina-ui**, composing `rotatable` + `draggable` + existing widgets.
5. **Capture initial golden baselines** for the workshop's default scene and key interactions.

Each step is independently shippable and has clear acceptance criteria (tests pass, primitive is usable in a minimal demo, etc.). The workshop is the last step because it's the forcing function that validates every preceding layer.

---

## Related work

- Commit `342bc14` (lumina main) — auto-path rotation fix, added `rotation` to `BackdropRegion` and `MaterialUniforms`; shader counter-rotates fragment positions before SDF evaluation.
- Commit `c79d1f6` (`clipped-backdrop-blur` worktree) — mirrors the fix for the clipped rendering path.
- `docs/SDF_LENS_DISTORTION.md` — background on how SDF-driven lens displacement works; unchanged by the rotation fix (the rotation additions are orthogonal to the artifact solutions described there).
- `tests/visual/backdrop.rs::golden_glass_clear_rotated` — rotated-square golden on the auto-path.
- `tests/visual/clipped_backdrop_nested.rs::clipped_backdrop_nested_two_panels` — clipped-path regression test, opened as the workshop's default scene.
- `lumina/src/backend/materials.rs:713` — `Material` definition (top-level, surface/lighting); `:1303–1411` — shipped glass presets that the workshop must reproduce exactly.
- `lumina/src/compositor/config.rs:248` — `BackdropConfig` definition (the composite + displacement subset of a material).
