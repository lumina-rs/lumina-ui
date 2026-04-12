# Lens Workshop & `rotatable()` Primitive

**Status:** Proposed — awaiting `clipped-backdrop-blur` merge to main
**Motivating feature:** Per-quad rotation in the backdrop/lens pipeline (commit `342bc14` on main; clipped-path extension in the `clipped-backdrop-blur` worktree)

## Overview

The rotation work in `342bc14` (and its clipped-path counterpart in `c79d1f6`) made every lens parameter in the material composite pipeline — SDF mask, gradient-based refraction, center magnification, displacement — respect per-quad rotation. The feature needs a forcing function: an interactive tool that exercises rotation end-to-end alongside every other lens parameter.

That tool is the **Lens Workshop** — a lumina-ui example where the user manipulates layered glass panels over a patterned backdrop with live property controls. This plan covers:

- **Part A**: A new `rotatable()` primitive in lumina-ui (required dependency; nothing in the widget layer currently supports rotation gestures).
- **Part B**: The Lens Workshop example itself, composing `rotatable`, `draggable`, and existing property widgets.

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

## Part B: Lens Workshop Example (lumina-ui)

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
    corner_radius: Signal<f32>,
    shape: Signal<LensShape>,            // Rect | Ellipse | Polygon(n)
    material: Signal<MaterialParams>,    // flat bag — see below
}

struct MaterialParams {
    displacement_shape: DisplacementShape, // Convex | Concave | Ripple | HeatHaze | Swirl | None
    lens_strength: f32,                    // 0..1
    edge_strength: f32,                    // 0..1
    ior: f32,                              // 1..3
    blur_radius: f32,                      // 0..50 px
    vibrancy: f32,                         // 0..2
    brightness: f32,                       // -1..1
    corner_smoothing: f32,                 // 0..1
    tint: Color,
    glass_fill_color: Color,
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

### Default scene

Mirrors the `clipped_backdrop_nested_two_panels` golden so the workshop opens to the exact layout the fix was validated against:

```
Checkerboard backdrop (400×300)
├── gradient circle at (300, 120) 100×100, blue→red radial
├── red decoration at (50, 40) 300×220
├── lens 1: glass_regular at (30, 20) 340×260 z=1.0
└── lens 2: glass_clear  at (60, 30) 240×200 z=2.0, rotated 15°
```

New users land on a scene where rotation is already visible on the top lens — the primary feature being demonstrated.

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

Tabbed by category for compactness, always scrollable:

- **Transform** — position (`number_input × 2`), size (`number_input × 2`), rotation (`slider` in degrees)
- **Shape** — shape (`select`), corner radius (`slider`)
- **Material** — displacement shape (`select`), all 10 numeric material params (`slider`), tint + glass_fill (`color_picker`)
- **Decoration** only — fill (`select`: Solid / Gradient / Image) with dynamic controls per variant

Preset buttons at the top of the Material tab: **Glass Clear**, **Glass Regular**, **Liquid Glass**, **Custom**. Applying a preset writes the params bag atomically.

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
4. **Material-preset goldens**: applying Glass Clear, Glass Regular, Liquid Glass each produces a distinct stable golden.

### File layout & LOC estimate

```
lumina-ui/
  examples/
    lens_workshop.rs              (~200 LOC — top-level event loop, state wiring)
    lens_workshop/
      state.rs                    (~120 LOC — Element/LensSpec/DecoSpec, scene)
      canvas.rs                   (~150 LOC — renders scene, handles selection/drag)
      inspector.rs                (~200 LOC — tabbed property panel)
      backdrop.rs                 (~80 LOC — backdrop pattern builders)
      presets.rs                  (~40 LOC — material presets)
  tests/
    lens_workshop_golden.rs       (~120 LOC — goldens)
```

Estimated ~910 LOC across 6 source files and one test file.

---

## Sequencing

1. **Merge `clipped-backdrop-blur` into main** (includes rotation fix for the clipped path).
2. **Add `Frame::clipped_groups()` to lumina**'s public Renderer API (or confirm it's already in place post-merge). Small addition (~20 LOC) — the workshop and future consumers both need it.
3. **Implement `rotatable()` in lumina-ui** with its own tests and minimal demo. Lands standalone; workshop doesn't block it.
4. **Build `examples/lens_workshop.rs` in lumina-ui**, composing `rotatable` + `draggable` + existing widgets.
5. **Capture initial golden baselines** for the workshop's default scene and key interactions.

Each step is independently shippable and has clear acceptance criteria (tests pass, primitive is usable in a minimal demo, etc.). The workshop is the last step because it's the forcing function that validates every preceding layer.

---

## Related work

- Commit `342bc14` (lumina main) — auto-path rotation fix, added `rotation` to `BackdropRegion` and `MaterialUniforms`; shader counter-rotates fragment positions before SDF evaluation.
- Commit `c79d1f6` (`clipped-backdrop-blur` worktree) — mirrors the fix for the clipped rendering path.
- `docs/SDF_LENS_DISTORTION.md` — background on how SDF-driven lens displacement works; unchanged by the rotation fix (the rotation additions are orthogonal to the artifact solutions described there).
- `tests/visual/backdrop.rs::golden_glass_clear_rotated` — rotated-square golden on the auto-path.
- `tests/visual/clipped_backdrop_nested.rs::clipped_backdrop_nested_two_panels` — clipped-path regression test, opened as the workshop's default scene.
