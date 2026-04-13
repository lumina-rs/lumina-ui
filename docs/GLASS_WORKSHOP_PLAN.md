# Glass Workshop & `rotatable()` Primitive

**Status:**
- **Part A (`rotatable()`)** — landed on branch `glass-workshop` at commit `7ffc7ea`.
- **Part B (Glass Workshop example)** — not started. `clipped-backdrop-blur` is now merged to main (`d6acaa3`); the remaining prerequisite is adding a public `Frame::clipped_groups()` API to lumina's renderer (~20 LOC), which the workshop needs for direct-driven scene rendering.

**Motivating feature:** Per-quad rotation in the backdrop/lens pipeline (commit `342bc14` on main; clipped-path extension in the `clipped-backdrop-blur` worktree)

## Overview

The rotation work in `342bc14` (and its clipped-path counterpart in `c79d1f6`) made every lens parameter in the material composite pipeline — SDF mask, gradient-based refraction, center magnification, displacement — respect per-quad rotation. The feature needs a forcing function: an interactive tool that exercises rotation end-to-end alongside every other lens parameter.

That tool is the **Glass Workshop** — a lumina-ui example where the user manipulates layered glass panels over a patterned backdrop with live property controls. ("Lens" was the working title; the scope expanded during design to cover the full glass material surface, not just the lens/refraction subset, and the name followed.) The tool's guiding requirement is that **any glass material expressible in Lumina must be reachable from the workshop UI** — not just optical properties (displacement, IOR, edge refraction), but also composition (tint, glass fill, blur radius, noise, adaptive vibrancy) and surface lighting (specular, fresnel, light position, inset, surface effect). If a shipped preset (`Material::glass_clear`, `glass_regular`, `liquid_glass_lens`, `holographic`) can't be reconstructed parameter-for-parameter in the workshop, the workshop is incomplete.

This plan covers:

- **Part A**: A new `rotatable()` primitive in lumina-ui (required dependency; nothing in the widget layer currently supports rotation gestures).
- **Part B**: The Glass Workshop example itself, composing `rotatable`, `draggable`, and existing property widgets.

The two are designed together because the workshop is the first consumer of `rotatable` and will surface any API friction before the primitive stabilizes.

---

## Part A: `rotatable()` Primitive (lumina-ui) — **Landed**

Shipped at `7ffc7ea` on branch `glass-workshop`. File: `src/widgets/rotatable.rs` (830 LOC including 20 unit tests). This section documents what landed; prior design drafts of this section are preserved in git history on the plan doc (see commits `69beb8c`, `f093efe`).

### Goal (as shipped)

A reusable view wrapper in lumina-ui that adds rotation gestures to any `View`, mirroring `draggable()`. The caller owns a `Signal<f32>` holding the current angle (radians, matching `Style::rotate`). `rotatable` writes to it in response to three input paths: a focus-gated handle, Alt+drag in the view body, and arrow-key/0 shortcuts. Rotation is applied internally via `.rotate(angle.get())` — the `.get()` subscribes the reactive scope so the wrapped view re-renders as the angle changes.

### Non-goals (unchanged)

- Skew, scale, or 3D rotation.
- Multi-touch pinch-rotate (desktop-first).
- Rotation about an arbitrary pivot (v1 rotates around geometric center).

### API surface (as shipped)

```rust
pub fn rotatable(content: View, angle: Signal<f32>) -> Rotatable;

impl Rotatable {
    // Keyboard
    pub fn key_step_degrees(self, degrees: f32) -> Self;          // default 1°
    pub fn key_shift_multiplier(self, mult: f32) -> Self;         // default 15×

    // Drag gates
    pub fn alt_drag(self, enabled: bool) -> Self;                 // default true
    pub fn show_handle(self, show: bool) -> Self;                 // default true

    // Snap (drag-only; keyboard is already discrete)
    pub fn snap_degrees(self, degrees: f32) -> Self;              // 0 or negative disables
    pub fn snap_on_shift(self) -> Self;                           // default policy
    pub fn snap_always(self) -> Self;                             // ignore Shift

    // Theming
    pub fn theme(self, theme: &dyn Theme) -> Self;                // handle color override

    // Lifecycle callbacks
    pub fn on_rotate_start(self, f: impl Fn(f32) + 'static) -> Self;
    pub fn on_rotate_change(self, f: impl Fn(f32) + 'static) -> Self;
    pub fn on_rotate_end(self, f: impl Fn(f32) + 'static) -> Self;

    pub fn build(self) -> View;
}
```

### Gesture semantics (as shipped)

1. **Handle drag** (visible when focused, `show_handle(true)`) — themed circle (`HANDLE_SIZE = 12px`) positioned `HANDLE_OFFSET = 20px` above the content's top edge. Primary-button down claims rotation, no modifier required.
2. **Alt+drag** anywhere in the view body (`alt_drag(true)`) — claims rotation on Alt-held primary-button down; plain drags propagate so outer `draggable()` wrappers still see them.
3. **Keyboard** — `ArrowLeft`/`ArrowRight` by `key_step_degrees` (default 1°), `Shift+Arrow` by `key_step_degrees × key_shift_multiplier` (default 15°), `0` resets. Lumina's key dispatch routes `on_key_down` only to the focused view, so keyboard rotation implicitly requires focus.

Both drag paths share `begin_gesture` / `update_gesture` / `end_gesture`, which capture `(start_rotation, start_pointer_angle)` on pointer-down, compute shortest-path delta on each move, and write through `write_angle` (epsilon-gated).

**Snap.** Drag path supports `snap_to_step(angle, step_rad)` via `SnapConfig::apply(angle, shift_held)`. Default policy: snap engages only while Shift is held (matching Figma / Sketch / Keynote / PowerPoint). `snap_always()` flips to unconditional. Keyboard is untouched — it's already discrete.

### Visual affordance

Owned + themed via focus-ring color (`theme.focus_ring().color`). Handle is a child `View` appended only when `show_handle && focused.get()` — toggling `focused` via Lumina's `on_focus`/`on_blur` handlers re-enters `build()` and the handle appears/disappears. The radial leader line from the plan's original draft isn't shipped in v1; the handle itself is enough of a marker given its position directly above center.

### State layout (as shipped)

- `angle: Signal<f32>` — caller-owned, authoritative. Both read (subscribes rebuild) and written (from gestures/keys).
- `focused: Signal<bool>` — persistent on the `Rotatable` builder struct (per the `widgets/menu.rs:SubmenuState` pattern — signals created inside `build()` would reset on every reactive rebuild and lose state mid-gesture). `.get()` in `build()` subscribes, so toggling it re-enters `build()`.
- `state: Rc<RefCell<GestureState>>` — non-reactive capture used by pointer handlers; holds `{ active, start_rotation, start_pointer_angle }`. Shared between body-drag and handle-drag closures.
- `SnapConfig { step_rad: Option<f32>, always: bool }` — zero-sized when disabled; Copy, threaded into both drag paths.

The plan's original draft had a single `RotatableState` struct with a `GestureSource` enum tracking Handle vs. AltDrag; the shipped code collapses this — both sources run identical math, so a shared state suffices.

### Edge cases covered in tests

- **Wraparound at ±π** — `shortest_path_delta` returns `[-π, π]`; crossing the seam forward or backward produces a small delta, not ~-2π.
- **Sub-pixel jitter** — `write_angle` gates on `|new - prev| > EPSILON_RAD` (5×10⁻⁴ rad ≈ 0.03°).
- **Lost pointer-up** — `update_gesture` double-guards on `buttons_down & 1` so a stale `active` flag can't strand the gesture.
- **Snap idempotence** — `snap_to_step(snap_to_step(a, s), s) == snap_to_step(a, s)`.

### Deltas from the original design

1. **Module path**: shipped as `src/widgets/rotatable.rs`, not `src/gestures/rotatable.rs`. The existing `drag` gesture primitive lives in `src/widgets/drag.rs` and there is no `gestures/` module today; matching convention over introducing a new module tree.
2. **Snap**: added `snap_degrees` / `snap_always` / `snap_on_shift`. Not in the original spec, but essential for the workshop's rotation interactions (same expectation as every design tool).
3. **`.theme()` method**: explicit accessor that captures `HandleColors` from a theme at build time, rather than only reading `ThemeContext::current_theme()` implicitly. Matches the `Draggable::theme()` shape.
4. **Contract clarification**: `rotatable` applies rotation internally via `content.rotate(angle.get())`. An earlier design draft had the caller apply rotation themselves; folding it in makes the primitive a complete black box for rotation (content rotates, handle follows, gestures work) rather than a gesture recognizer the caller wires up separately.
5. **Leader line**: dropped from v1. The handle's position above center is a clear-enough pivot indicator; adding a leader line would have cluttered the thin affordance without adding information.
6. **Nested-rotatable resolution**: plan called for "inner claims first" conflict resolution; not implemented because no scenario in the workshop needs it. If nested rotatables land in a future consumer, revisit.
7. **Pointer-events-pass-through interception**: plan called for a wrapping intercept layer. Not needed — chaining handlers directly on `content` with `Propagate` returns for non-claimed events gives the same effect with less structure.

### Open question — resolved

*Should `rotatable` own the handle's rendering, or expose a slot?* **Owned + themed via `theme.focus_ring().color`**, with `.theme(&dyn Theme)` for per-instance override. No `.with_handle(view)` escape hatch in v1 — if a consumer eventually needs a custom handle we can add it, but over-generalizing now would mean defending a slot API we can't predict the shape of.

### Tests (shipped vs. deferred)

**Shipped** (20 passing unit tests in `rotatable::tests`):
- Angle math: shortest-path at cardinals and across ±π (forward and backward), identity, opposite-sides arc direction.
- Pointer-angle math at four cardinal directions on a 200×100 view.
- Epsilon gate (`write_angle` ignores sub-threshold writes).
- Snap math: rounds to nearest, idempotent, Shift-gated, `always` ignores Shift, disabled passthrough.
- Builder defaults and overrides for every builder method including snap policies.

**Deferred to the workshop**:
- Integration (pointer-down → drag → pointer-up simulation hitting the signal).
- Keyboard integration (ArrowRight, Shift+ArrowRight, `0`).
- Focus-gated handle visibility golden.
- `draggable(rotatable(...))` composition — verify Alt+drag rotates, plain drag translates.

These all require a live event loop (Lumina has no headless pointer/key simulation harness for widget-level handlers). The glass workshop example will be the first consumer that can exercise them; golden-image and programmatic-event coverage land there.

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

1. ~~**Merge `clipped-backdrop-blur` into main**~~ — done (`d6acaa3` on lumina main; rotation fix for the clipped path is at `c79d1f6`).
2. **Add `Frame::clipped_groups()` to lumina**'s public Renderer API. *Outstanding.* Small addition (~20 LOC); the workshop drives its scene directly rather than through `ViewTree`, so it needs a public entry point on `Frame` to submit groups.
3. ~~**Implement `rotatable()` in lumina-ui**~~ — landed at `7ffc7ea` on `glass-workshop`. Standalone unit tests cover the pure math; integration tests deferred to step 4.
4. **Build `examples/glass_workshop.rs` in lumina-ui**, composing `rotatable` + `draggable` + existing widgets. First consumer of step 2's API, and the forcing function for integration coverage deferred from step 3.
5. **Capture initial golden baselines** for the workshop's default scene and key interactions.

The original framing — "each step is independently shippable" — held: step 3 shipped before step 2 because `rotatable` has no dependency on the clipped-groups API. The workshop example (step 4) is the first place the two come together.

---

## Related work

- Commit `342bc14` (lumina main) — auto-path rotation fix, added `rotation` to `BackdropRegion` and `MaterialUniforms`; shader counter-rotates fragment positions before SDF evaluation.
- Commit `c79d1f6` (`clipped-backdrop-blur` worktree) — mirrors the fix for the clipped rendering path.
- `docs/SDF_LENS_DISTORTION.md` — background on how SDF-driven lens displacement works; unchanged by the rotation fix (the rotation additions are orthogonal to the artifact solutions described there).
- `tests/visual/backdrop.rs::golden_glass_clear_rotated` — rotated-square golden on the auto-path.
- `tests/visual/clipped_backdrop_nested.rs::clipped_backdrop_nested_two_panels` — clipped-path regression test, opened as the workshop's default scene.
- `lumina/src/backend/materials.rs:713` — `Material` definition (top-level, surface/lighting); `:1303–1411` — shipped glass presets that the workshop must reproduce exactly.
- `lumina/src/compositor/config.rs:248` — `BackdropConfig` definition (the composite + displacement subset of a material).
