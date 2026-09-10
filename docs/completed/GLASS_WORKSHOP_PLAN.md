# Glass Workshop & `rotatable()` Primitive

**Status:**
- **Part A (`rotatable()`)** — landed on branch `glass-workshop` at commit `7ffc7ea`.
- **Part B (Glass Workshop example)** — **complete** (commits 1–8 landed; see "Commit sequencing"). Architecture audit settled on a View-based scene (not `Frame::clipped_groups`); see "Rendering" below. Deferred beyond v1: persistence (v2 section), image backdrop, per-pattern backdrop parameter editing, drag-to-position golden.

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
| `blur_radius` | 0..50 | Gaussian-equivalent σ in logical px; every algorithm lands on it. |
| `capture_scale` | 0.125..1.0 | Slot texels per logical pixel for the region's capture. Perf vs. quality. |
| `algorithm` | Gaussian \| Kawase \| DualFilter | Blur algorithm. |
| `vibrancy` | 0..2 | Selective saturation; `1.0` = neutral. |
| `brightness` | -1..1 | Multiplicative (`color *= 1 + brightness`). |
| `effect_strength` | 0..1 | How much of the vibrancy/brightness/noise processing reaches the output. |
| `glass_fill_color` | Color | Semi-opaque base blended *before* processing. |
| `tint` | Color | Colour overlaid *after* all processing; alpha is its opacity — Apple's `.tint(.blue)` maps here. |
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

Mirrors the `clipped_backdrop_nested_two_panels` golden (`lumina/tests/visual/clipped_backdrop_nested.rs`) exactly, so the workshop opens to the layout the rotation fix was validated against:

```
Checkerboard backdrop (400×300, 20px cells)
├── gradient circle at (300, 120) 100×100, blue→red radial, r=50, z=0.5
├── red decoration at  (50,  40) 150×110,                               z=1.5
├── lens 1: Material::glass_clear() at (30, 20) 340×260 r=24,           z=1.0
└── lens 2: Material::glass_clear() at (60, 30) 240×200 r=24, 25°,      z=2.0
```

Both lenses use `Material::glass_clear()` — matching the golden's canary construction. A workshop regression against this scene means either the preset drifted, the material composite pipeline changed, or rotation stopped threading through. New users also land on a scene where rotation is already visible on the top lens — the primary feature being demonstrated.

**Placement inside the workshop canvas.** Positions in the scene above are relative to a 400×300 scene frame. The scene frame is centered within the workshop canvas and **zoom-scaled to fill it** (post-plan refinement, lumina-ui `3e33510`): `Zoom::Fit` (default) fits the measured pane minus breathing room and the bottom chrome strip; a Zoom dropdown next to Backdrop offers fixed 50–200% steps. Scaling rides `subtree_scale` — paint-phase only, so element coordinates, inspector values, and goldens stay in scene units (goldens render `scene_frame` at 1:1, 400×300, ignoring canvas chrome). Move-gesture deltas divide by the zoom factor; rotation angle math is zoom-correct because lumina `7fe0d9a` folds `subtree_scale` into pointer-event local coordinates (`ViewTree::get_rendered_bounds`).

(Earlier plan drafts called for `glass_regular` + `glass_clear` at 15°. The golden is the regression canary; matching the golden is the point.)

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
| Tab / Shift+Tab | Move focus (engine traversal); focusing an element selects it. |
| Esc | Clear selection. |
| `Shift+D` | Duplicate selected. |
| `Delete` / `Backspace` | Delete selected. |
| `[` / `]` | Move selected down/up in z-order. |

### Inspector panel

Tabbed by category for compactness, always scrollable. Group labels match Lumina's own field groupings so a reader moves smoothly between the inspector UI and the engine source:

- **Transform** — position (`number_input × 2`), size (`number_input × 2`), rotation (`slider` in degrees), shape (`select`).
- **Composite** (nested `BackdropConfig`, color + blur subset) — `blur_radius`, `algorithm`, `capture_scale`, `vibrancy`, `brightness`, `effect_strength`, `glass_fill_color`, `tint`. Two color swatches, fill (under the processing) and tint (over the finished blur), with tooltips naming the pipeline stage each one acts on.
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

The backdrop is a fixed-size `View` composited as the canvas's z=0 layer (child absolutely positioned at `(0,0)`, sized to the canvas). Solid is a single background-colored View; checkerboard is a grid of absolute-positioned cell Views; gradients and text use `Style::background_gradient(...)` / `View::text(...)` respectively.

### Rendering

The workshop is a View tree, not a custom Frame consumer. Every canvas element is a `View` with `Style::with_material(Material)` applied — the same hook used by `panel.rs` and `effects_showcase` in this crate. The ViewTree's standard scene builder walks the tree, emits one `ClippedQuadGroup` with material-carrying quads, and the existing clipped-path rendering code exercises the same per-quad rotation that `Frame::clipped_groups()` would. In other words: per-quad rotation through the material composite pipeline is exercised regardless of which path assembles the group.

```rust
// Scene construction (library side — src/example_scenes/glass_workshop/)
const SCENE_W: f32 = 400.0;
const SCENE_H: f32 = 300.0;

fn canvas(state: &WorkshopState) -> View {
    // The outer canvas fills the split pane and centers the 400×300 scene frame.
    let mut scene_children = vec![backdrop_view(state.backdrop.get())];
    for element in state.elements.get() {
        scene_children.push(element_view(&element, state));
    }
    let scene_frame = View::new()
        .style(Style::new().size(SCENE_W, SCENE_H).relative())
        .children(scene_children);
    View::new()
        .style(Style::new().fill().center())    // centers the scene frame
        .children(vec![scene_frame])
}

fn element_view(el: &Element, state: &WorkshopState) -> View {
    let base = View::new().style(
        Style::new()
            .absolute()
            .left(el.position().get().x)
            .top(el.position().get().y)
            .size(el.size().get().x, el.size().get().y)
            .rounded(el.corner_radius())
            .with_material(el.material().get()),     // lens case
    );
    rotatable(draggable(base, DragData::new(el.id())).build(), el.angle().clone())
        .build()
}

// Workshop scene returns View (split_view of canvas + inspector):
fn scene(state: &WorkshopState) -> View {
    split_view(canvas(state), inspector(state))
        .ratio(0.70)
        .build()
}

// examples/glass_workshop.rs — thin binary, follows drag_demo shape
fn main() {
    let state = WorkshopState::default_scene();
    lumina_ui::app("Glass Workshop")
        .size(1100, 720)
        .build(move |_cx| example_scenes::glass_workshop::scene(&state))
        .run();
}
```

`Frame::clipped_groups()` on lumina main (commit `1c0e2f3`) was landed as a sequencing dependency before it was clear whether the workshop would need app-owned rendering. It turned out unnecessary for *this* consumer — the View path threads rotation through the same pipeline — but it stays landed on lumina as a public API for any future consumer that wants to bypass the ViewTree (external renderers, custom scene graphs).

### Persistence (v2, post-MVP)

- **Save scene** → JSON with position/rotation/material for every element.
- **Load scene** → reconstruct signals from JSON.
- **Preset library** → shareable named scenes (e.g. "Stacked Glass", "Refraction Test", "Corner Pinch Regression").

Not part of MVP — shippable without this.

### Tests

The workshop is an example, not a library, so golden-test coverage is the primary safety net:

1. ~~**Default-scene golden**~~ — shipped (`glass_workshop_default`). One caveat discovered while landing it: pixel-exact equality with lumina's `two_panels.png` baseline is impossible by construction, because lumina's visual harness composites in linear space (`Rgba8UnormSrgb` default) while lumina-ui goldens use the app runner's gamma-sRGB default (`Rgba8Unorm`). The scenes are parameter-identical and non-blended pixels (checkerboard cell interiors) are byte-equal — verified numerically; every difference sits on AA edges and glass-composited pixels. The workshop golden is the canary for what apps actually render; lumina's golden guards the linear engine path.
2. **Drag-to-position golden** — deferred: still requires live-event-loop pointer simulation lumina doesn't have; the move gesture was verified interactively (commit 2b).
3. ~~**Rotation golden**~~ — shipped as `glass_workshop_rotated` (top lens set to 45° via the same `angle` signal keyboard rotation writes; the key-dispatch path itself needs the live event loop, verified interactively in commit 6).
4. ~~**Preset fidelity goldens**~~ — shipped, one per preset. The `glass_clear` golden is intentionally identical to the default scene — the preset *is* the default construction, and the golden locks that equivalence.
5. ~~**Shape-dependent label test**~~ — shipped in commit 3 as `shape_labels` unit tests (7 tests over the label/enabled table).
6. ~~**Round-trip test**~~ — shipped (`inspector::tests::preset_round_trip_through_inspector_helpers`), strengthened to all five presets: identity edits through `update_backdrop` + `update_material` must preserve the built `QuadMaterial`, the reconstructed `BackdropConfig`, and the box-shadow list (lumina `1775796` added the `PartialEq` derives). Caught the `update_backdrop` shadow-stripping bug on first run.

### File layout & LOC estimate

Scene modules live under `src/example_scenes/` by convention (shared between the `examples/*.rs` binary and `tests/example_smoke_tests.rs`). Because the workshop is larger than any existing scene, it splits into a subdirectory — the first in `example_scenes/`, but a clean fit for the <1000-LOC-per-module rule:

```
lumina-ui/
  src/example_scenes/
    glass_workshop/
      mod.rs                      (~40 LOC  — `pub fn scene(&WorkshopState) -> View`, re-exports)
      state.rs                    (~120 LOC — ElementId, Element, LensSpec, DecoSpec, Fill, WorkshopState::default_scene())
      canvas.rs                   (~180 LOC — backdrop + absolutely-positioned children, rotatable+draggable wrap, selection click handling)
      inspector.rs                (~450 LOC — tabbed property panel across all Material + BackdropConfig + AdaptiveVibrancy fields)
      shape_labels.rs             (~50 LOC  — shape-dependent label/enabled tables for displacement widgets)
      backdrop.rs                 (~90 LOC  — backdrop pattern View builders)
    mod.rs                        (+1 entry — register glass_workshop plus zero-param smoke wrapper)
  examples/
    glass_workshop.rs             (~50 LOC  — thin main, mirrors drag_demo.rs shape)
  tests/
    golden_tests.rs               (+ glass_workshop_default, _rotated, + 5 preset goldens, + round-trip)
```

Estimated ~1,180 LOC across 6 scene files + thin binary + golden test entries. No separate `presets.rs` — presets are `Material::*` constructors called from button handlers.

### Commit sequencing

The workshop is built across multiple commits to keep each reviewable and to de-risk architectural assumptions before the inspector's ~450 LOC compounds:

1. ~~**Scaffold + default scene rendering**~~ — landed at `0066783`. `state.rs`, `canvas.rs`, `backdrop.rs` (checkerboard only), `mod.rs`, stub inspector, thin binary, smoke test registration. 525 lines added; default scene matches the `clipped_backdrop_nested_two_panels` golden visually (verified with `scripts/capture_example.sh`). Architecture proved: `split_view(canvas, inspector)` with absolutely-positioned canvas children wrapped in `rotatable(draggable(...))` and `Style::with_material(signal.get())` composes end-to-end, per-quad rotation threads through the standard ViewTree pipeline.
2. ~~**Selection + Transform tab**~~ — landed at `0070476`, select/icon fix at `0ab5851`. Click-to-select, 2px focus-ring border on selected, Transform tab (position, size, corner radius, rotation in degrees, shape). Editable scalars migrated from `Signal<f32>` to `NumberInputState` so canvas reads and inspector writes share one signal. ~350 LOC net (incl. state refactor).
2a. ~~**Drag-to-move**~~ — landed at `bf16cd3` (with rotatable handler-chaining at `01f60e6` on the `glass-workshop` branch and `View::handlers_mut()` at `6f293ab` on lumina main). Plain primary-button drag moves canvas elements; Alt+drag still rotates. Rotatable now composes with prior pointer handlers instead of replacing them, so a plain-drag gesture and Alt+drag-rotate can coexist on one view. Move gesture lives inline in `canvas.rs`; extract to `src/widgets/movable.rs` when a second consumer motivates it.
2b. ~~**Drag/click bug fixes**~~ — gesture state persistence + z_index + Lumina pointer_up fix. Three issues found during interactive testing: (1) `MoveGesture` was created inside the build closure, so canvas rebuilds (triggered by signal writes on every pointer_move) reset it mid-drag — moved to `WorkshopState.drag` as `Rc<Cell<MoveGesture>>`. (2) Element z-values from state weren't applied to `Style::z_index()`, so all quads had z=0 and the compositor's stratum builder couldn't separate the glass panels — backdrop for the upper glass didn't include the red rect between the panels. (3) Lumina's `handle_pointer_up` fired on_click before on_pointer_up; if on_click consumed (its default), on_pointer_up never ran, leaving pointer capture and gesture state stranded — fixed in lumina at `c3055ac` by firing on_pointer_up first (matching web DOM mouseup→click ordering).
3. ~~**Composite + Displacement tabs**~~ — landed at `64dce3b` (plus lumina-side `250bd6f` for the algorithm + downsample round-trip through `QuadMaterial::from_material`). Tab switcher (Transform / Composite / Displacement) bound to `state.active_tab`. Composite edits blur_radius, downsample_factor, algorithm select, vibrancy, brightness, plus three full inline color pickers (tint, glass_fill, glass_tint) via persistent `Signal<Hsv>` state on `WorkshopState`. Displacement edits shape + corner_smoothing + shape-dependent strength/ior/edge with labels and ranges that change per shape via the new `shape_labels` module (7 unit tests). Editing flows through an `update_backdrop` helper that round-trips `BackdropConfig` via `from_material` + `.backdrop_blur(cfg)` so specular/inset/shadow/border are preserved. Lens focus indicator goes via `Material::border` instead of `Style::border` (the latter is clobbered by `with_material`). Inspector pane gets a `ScrollController` with `scroll_view(...).fill().controller(...)` plus `on_tick` / `after_layout` / `after_tick` binary callbacks. Several ergonomic fixes shipped inline: required `step` parameter on numeric fields (default `1.0` clamped normalized ranges on a single button press), `.wrap(None)` on body text labels (prevented horizontal bleed in the constrained pane), color picker `.signal()` activation (was missed on first pass — see new `docs/implementation_plans/INTERACTIVE_WIDGET_ACTIVATION_PLAN.md` for the recurring widget-trap this exposed), split ratio 0.70 → 0.62 so three tab labels fit. ~850 LOC net (state +65, inspector +583, canvas +21, mod +1, examples +34, plus new shape_labels +150).
4. ~~**Lighting + Surface Effect + Shape Styling + Noise tabs.**~~ — Lighting landed at `8ea2ffd` (specular, fresnel, light position via the new `xy_pad` widget `e8b15d7`, lighting mode + dynamic strength, bevel — the engine's current name for this plan's "inset"; reads via built `QuadMaterial`, writes via `Material` builder methods; split ratio 0.62 → 0.58 for the fourth tab label). Surface Effect + Shape Styling + Noise landed at `93d50dc` as collapsed-by-default groups inside the Lighting / Transform / Composite tabs (the tab bar is full at four labels; the "collapsed groups" rule from the Inspector section covers them).
5. ~~**Adaptive Vibrancy + Advanced tabs**~~ — landed at `93d50dc` (same commit, Composite-tab groups). Required lumina `665ec13`: `BackdropConfig::from_material` now round-trips noise flags, layer, fallback color, and the adaptive config through `QuadMaterial` (480 → 528 bytes; before that, every material-path write silently dropped them and the adaptive toggle un-ticked itself). The plan's `linear_space` field no longer exists in `BackdropConfig`.
6. ~~**Presets + keyboard shortcuts**~~ — landed at `b999aca`. Five preset buttons via the engine's real constructors (the "Custom" no-op button is cut — without preset detection it does nothing); Shift+D / Delete / Backspace / [ / ] / Esc scoped to the focused element. Deltas: Tab cycling is selection-follows-focus rather than a custom Tab handler (the engine consumes Tab for focus traversal before view handlers see it), and the example's Escape-quit binding moved to Cmd/Ctrl+Q. `rotatable` now chains prior focus/key handlers like it chains pointer handlers.
7. ~~**Remaining backdrops**~~ — landed at `baf79d9`. Linear gradient (vertical blue→red via the simple 2-color Style gradient), radial gradient (white→blue through an inline `Gradient` definition — the simple path is linear/conic only), and lorem-ipsum text block (dark-on-white body text; fine glyph strokes expose blur/displacement artifacts flat fields hide), plus a backdrop dropdown pinned to the canvas's bottom-left (chrome outside the scene frame, invisible to goldens; open signal on `WorkshopState` like the inspector selects). Delta: pattern parameters (colors, cell size, font size) are fixed defaults carried by the enum, not yet editable — the plan's per-pattern pickers can bind to them later without touching the selector. Image pattern remains v2.
8. ~~**Golden baselines + round-trip test**~~ — landed at `74b77e0` (with lumina `1775796` deriving `PartialEq` for `QuadMaterial`/`BackdropConfig`). Seven goldens at scene-frame size via the new `scene_frame()` export: default, 45°-rotated, and one per preset (the glass_clear golden is intentionally identical to the default — the preset *is* the default construction). The round-trip unit test (`inspector::tests`) passes every preset through the inspector's read/write helpers with identity edits and asserts quad + config + shadows survive field-for-field. It caught a real bug fixed in the same commit: `update_backdrop` built its read copy without stripping box-shadows, so editing any Composite/Displacement field on a shadowed preset (`glass_regular`, `liquid_glass_lens`) tripped `Material::build()`'s debug assert.

---

## Sequencing

1. ~~**Merge `clipped-backdrop-blur` into main**~~ — done (`d6acaa3` on lumina main; rotation fix for the clipped path is at `c79d1f6`).
2. ~~**Add `Frame::clipped_groups()` to lumina**'s public Renderer API~~ — landed at `1c0e2f3` on lumina main. Turned out unused by the workshop itself (see Rendering section above) but stays as a public API for future app-owned-scene consumers.
3. ~~**Implement `rotatable()` in lumina-ui**~~ — landed at `7ffc7ea` on `glass-workshop`. Standalone unit tests cover the pure math; integration tests deferred to step 4.
4. ~~**Build the glass workshop scene as a View tree**~~ — done; all 8 commits in "Commit sequencing" landed.
5. ~~**Capture golden baselines**~~ — done (commit 8, `74b77e0`).

The original framing — "each step is independently shippable" — held: step 3 shipped before step 2 because `rotatable` has no dependency on the clipped-groups API. Step 4 was expected to be the first consumer of step 2's Frame API, but an architecture audit during step 4 showed the View path threads rotation through the same material pipeline without bypassing the ViewTree; the Frame API stays landed but unused for this consumer.

---

## Known limitations

- **Selected lenses hide their material border.** The canvas focus ring rides on `Material::border` (the only border channel a material-carrying view has — `Style::border` is skipped once `with_material` is set), so it replaces the lens's own border while selected. Shape Styling border edits apply immediately but read back visually after deselecting; the inspector's helper text says so. The proper fix is an engine primitive: a selection outline that composes with materials instead of overwriting a material channel.

## Related work

- Commit `342bc14` (lumina main) — auto-path rotation fix, added `rotation` to `BackdropRegion` and `MaterialUniforms`; shader counter-rotates fragment positions before SDF evaluation.
- Commit `c79d1f6` (`clipped-backdrop-blur` worktree) — mirrors the fix for the clipped rendering path.
- `docs/SDF_LENS_DISTORTION.md` — background on how SDF-driven lens displacement works; unchanged by the rotation fix (the rotation additions are orthogonal to the artifact solutions described there).
- `tests/visual/backdrop.rs::golden_glass_clear_rotated` — rotated-square golden on the auto-path.
- `tests/visual/clipped_backdrop_nested.rs::clipped_backdrop_nested_two_panels` — clipped-path regression test, opened as the workshop's default scene.
- `lumina/src/backend/materials.rs:713` — `Material` definition (top-level, surface/lighting); `:1303–1411` — shipped glass presets that the workshop must reproduce exactly.
- `lumina/src/compositor/config.rs:248` — `BackdropConfig` definition (the composite + displacement subset of a material).
