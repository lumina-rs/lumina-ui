# Compositor Bridge: Full Material & Effects Access from lumina-ui

**Status:** Implementation Plan
**Goal:** Make Lumina's compositor-level features (materials, advanced gradients, optical effects, custom quads) fully discoverable and ergonomic for lumina-ui application developers — without breaking the clean layered architecture.

---

## Problem Statement

Lumina has a powerful orthogonal material system: specular highlights, displacement, surface effects (shimmer, pulse, ripple), dynamic lighting, fresnel, inset shadows, multi-stop Oklab gradients, conic/radial gradients, UV displacement, and refractive glass. These are all available through the `Material` builder and compositor APIs.

lumina-ui widgets use `View` + `Style`, which covers standard UI needs. But an application developer who wants to mix rich visual effects with standard widgets hits several friction points:

1. **Import fragmentation** — `Material`, `SurfaceEffect`, `LightingMode`, `DisplacementShape`, `BackdropConfig` aren't re-exported from lumina-ui. Apps need `use lumina::{Material, ...}` alongside `use lumina_ui::prelude::*`.

2. **Missing convenience on Quad** — `Quad` has shortcuts for `backdrop()`, `gradient()`, `shadow()`, but no `with_material()` to match `Style::with_material()`.

3. **No hybrid example** — lumina has `material_gallery.rs` (pure Quad, no widgets) and lumina-ui has `demo_app.rs` (pure widgets, no effects). No example shows both together.

4. **Advanced gradient registration is opaque** — multi-stop gradients require `renderer.compositor_mut().gradients_mut().add(...)` which returns an ID. This pattern isn't documented anywhere in lumina-ui.

5. **Material presets document exists but isn't code** — `docs/implementation_plans/MATERIAL_PRESETS.md` defines presets as code snippets but they aren't shipped as actual functions.

---

## Architecture Principle

lumina-ui is a widget layer on top of lumina. It should **not** wrap or abstract the compositor — that's lumina's job. The bridge is purely about **re-exports, convenience methods, and examples** that make the two layers compose naturally.

```
┌───────────────────────────────────────────────────┐
│  Application                                      │
│  ┌─────────────────┐  ┌────────────────────────┐  │
│  │ lumina-ui        │  │ lumina (direct)        │  │
│  │ widgets, themes  │  │ Material, Compositor   │  │
│  │ prelude::*       │  │ advanced gradients     │  │
│  └────────┬─────────┘  └──────────┬─────────────┘  │
│           │     both compose via  │                │
│           └───────────┬───────────┘                │
│                       ▼                            │
│              Frame builder                         │
│   .add_animated_view_tree(&mut tree)               │
│   .quads(&effects_quads)                           │
│   .present()                                       │
└───────────────────────────────────────────────────┘
```

---

## Implementation Tasks

### Task 1: Re-export Material Types in Prelude

**Files:** `src/lib.rs`
**Effort:** Small

Add compositor-bridge types to the lumina-ui prelude so `use lumina_ui::prelude::*` gives access to the full Material builder without separate lumina imports.

**Re-export list:**
```rust
// In prelude module, add:
pub use lumina::{
    // Existing re-exports...
    View, ViewTree, Style, Color, Signal, Effect, Computed,
    Quad, EventResult, PointerEvent, KeyEvent, CursorStyle,
    Transition,

    // Compositor bridge — Material system
    Material, QuadMaterial,
    SurfaceEffect, LightingMode, DisplacementShape,

    // Compositor bridge — Renderer access
    Renderer, Frame, RenderLayer,

    // Compositor bridge — Advanced gradients (optional, if used frequently)
    // These require compositor_mut() so they're power-user territory.
    // Re-export the types but not the buffer management.
};
```

Also re-export `BackdropConfig` from the compositor module:
```rust
pub use lumina::BackdropConfig;  // or lumina::compositor::BackdropConfig
```

**Rationale:** An app developer writing `Style::new().with_material(Material::energy_field())` shouldn't need a separate `use lumina::Material` line. The types should be available from the crate they're already using.

**What NOT to re-export:** `Compositor`, `MaterialBuffer`, `MaterialCache`, `GradientBuffer` — these are internal plumbing. Apps access them via `renderer.compositor_mut()` which is already well-documented on `Renderer`.

### Task 2: Add `Quad::with_material()` Convenience

**Files:** `lumina/src/api/quad.rs` (in the lumina crate)
**Effort:** Trivial (3 lines)

```rust
/// Sets an inline material for advanced optical effects.
///
/// Delegates to [`Style::with_material()`]. The material is auto-registered
/// with the compositor during quad conversion.
#[inline]
pub fn with_material(mut self, material: crate::Material) -> Self {
    self.style = self.style.with_material(material);
    self
}
```

This matches the pattern of every other Quad method (delegates to Style). Currently missing despite `Style::with_material()` existing since the inline material feature was added.

### Task 3: Hybrid Example — Widgets + Effects

**Files:** `examples/effects_showcase.rs` (new)
**Effort:** Medium

An example that demonstrates mixing lumina-ui widgets with compositor-level visual effects. This is the primary discoverability vehicle.

**What it shows:**

1. **Material-enhanced Views** — standard widgets with `Style::with_material()`:
   ```rust
   // A button with shimmer effect
   button("Submit")
       .variant(ButtonVariant::Primary)
       .build()
       .style(Style::new().with_material(
           Material::new()
               .surface_effect(SurfaceEffect::Shimmer, 0.08)
               .specular(0.3, 16.0)
       ))
   ```

2. **Glass panel with optical effects** — a Panel using backdrop blur + specular:
   ```rust
   panel()
       .glass(12.0)
       .build()
       .style(Style::new().with_material(
           Material::glass_regular()
               .specular(0.2, 24.0)
               .dynamic_lighting(LightingMode::Cursor, 0.5)
       ))
   ```

3. **Custom Quad background behind widget tree** — animated gradient background rendered as Quads, widget UI as ViewTree on top:
   ```rust
   // In render loop:
   let bg_quad = Quad::new()
       .size(w, h)
       .with_material(Material::new()
           .advanced_gradient(gradient_id)
           .surface_effect(SurfaceEffect::Pulse, 0.03)
       );

   renderer.frame(clear, time)?
       .quads(&[bg_quad])
       .add_animated_view_tree(&mut ui_tree)
       .present()?;
   ```

4. **Pre-registered shared materials** — demonstrates the `compositor_mut().materials_mut()` pattern for materials shared across many quads:
   ```rust
   // At init time:
   let glow_id = renderer.compositor_mut()
       .materials_mut().expect("init")
       .get_or_insert(
           Material::new()
               .shadow(20.0, Color::from_hex(0x00AAFF).with_alpha(0.6), [0.0, 0.0])
               .border(1.0, Color::from_hex(0x00AAFF).with_alpha(0.4))
               .build()
       );

   // In render loop — use by ID (no per-frame registration):
   let card = Quad::new().at(x, y).size(200.0, 120.0).material(glow_id);
   ```

5. **Multi-stop gradient registration** — Oklab gradient behind a form:
   ```rust
   let gradient_id = renderer.compositor_mut()
       .gradients_mut().expect("init")
       .add(Gradient::linear(135.0)
           .stop(Color::from_hex(0x1a1a2e), 0.0)
           .stop(Color::from_hex(0x16213e), 0.5)
           .stop(Color::from_hex(0x0f3460), 1.0)
           .oklab()
           .build()
       );
   ```

**Controls:** Theme toggle (D key), animation pause (Space), mouse for cursor-tracking lighting.

### Task 4: Document the Escape Hatches

**Files:** `docs/reference/COMPOSITOR_BRIDGE.md` (new — this section becomes the final reference doc, replacing the plan sections)
**Effort:** Medium

A reference document covering the three tiers of visual capability and when to use each:

#### Section 1: View + Style (default path)
- All widget visual properties: background, border, shadow, corner radius, gradient, backdrop blur
- `Style::with_material(Material)` for inline optical effects — auto-registered, no compositor access needed
- When to use: standard UI, themed widgets, any effect that applies to a single view

#### Section 2: Quad API (positioned shapes)
- `Quad::new().at(x, y).size(w, h).with_material(Material::...)` for custom shapes outside the layout system
- Mixing with ViewTree: `frame.add_animated_view_tree(&mut tree).quads(&custom).present()`
- Z-ordering: quads and view tree quads are z-sorted together when using the accumulation API
- `RenderLayer::Background` vs `Foreground` vs `Overlay` for compositor ordering
- When to use: background effects, particle systems, custom visualizations, game engine overlays

#### Section 3: Compositor Direct (full power)
- `renderer.compositor_mut().materials_mut()` — pre-register materials for sharing across quads
- `renderer.compositor_mut().gradients_mut()` — multi-stop Oklab/radial/conic gradients
- `Material::build()` returns `QuadMaterial` for registration; `Material` (without `.build()`) for inline use
- Per-frame material updates via `materials_mut().update(id, new_material)` for animations
- When to use: shared materials across many elements, animated material properties, advanced gradient types

#### Section 4: Material Builder Quick Reference

Table of all Material builder methods with one-line descriptions:

| Method | Effect | Example |
|--------|--------|---------|
| `.specular(intensity, power)` | Glossy highlight | `.specular(0.4, 16.0)` |
| `.fresnel(intensity)` | Edge glow | `.fresnel(0.3)` |
| `.surface_effect(effect, intensity)` | Animated surface | `.surface_effect(SurfaceEffect::Shimmer, 0.1)` |
| `.dynamic_lighting(mode, strength)` | Reactive lighting | `.dynamic_lighting(LightingMode::Cursor, 0.5)` |
| `.displacement(shape, strength, ior)` | UV distortion | `.displacement(DisplacementShape::ConvexLens, 0.3, 1.5)` |
| `.inset(intensity, spread)` | Inner shadow | `.inset(0.3, 2.0)` |
| `.backdrop_blur(config)` | Background blur | `.backdrop_blur(BackdropConfig::frosted_glass())` |
| `.corner_smoothing(s)` | Squircle corners | `.corner_smoothing(0.6)` |
| `.interaction_ripples(ripples)` | Touch ripple | `.interaction_ripples(&view_ripples)` |

Preset materials:

| Preset | Description |
|--------|-------------|
| `Material::refractive_glass()` | Thick refractive glass (displacement + specular) |
| `Material::glass_regular()` | Standard frosted glass (backdrop blur + border) |
| `Material::glass_regular_dark()` | Dark frosted glass |
| `Material::glass_clear()` | Clear glass (minimal blur, high specular) |
| `Material::holographic()` | Iridescent shimmer with chromatic aberration |
| `Material::energy_field()` | Sci-fi force field (shimmer + fresnel + dynamic lighting) |
| `Material::machined_metal()` | Brushed metal with anisotropic specular |
| `Material::recessed_display()` | Inset screen (inset shadow + subtle specular) |
| `Material::touch_surface()` | Haptic surface (subtle static effect) |
| `Material::chrome_bar()` | High-gloss chrome (strong specular + gradient) |
| `Material::modal_panel()` | Standard modal (blur + border + shadow) |

#### Section 5: Common Patterns

Pattern: animated background behind widgets
```rust
// Register gradient at init
let bg = renderer.compositor_mut().gradients_mut().unwrap()
    .add(Gradient::conic(0.5, 0.5).stop(c1, 0.0).stop(c2, 0.5).stop(c1, 1.0).build());

// Each frame
let bg_quad = Quad::new().size(w, h).material(bg_material_id);
renderer.frame(clear, time)?
    .quads(&[bg_quad])
    .add_animated_view_tree(&mut ui_tree)
    .present()?;
```

Pattern: widget with cursor-tracking light
```rust
button("Hover me").build()
    .style(Style::new().with_material(
        Material::new().dynamic_lighting(LightingMode::Cursor, 0.6)
    ))
```

Pattern: glass card with specular highlight
```rust
panel().glass(16.0).build()
    .style(Style::new().with_material(
        Material::glass_regular().specular(0.3, 20.0)
    ))
```

### Task 5: Add Material Types to `cargo doc` Landing Page

**Files:** `src/lib.rs` (doc comment at top)
**Effort:** Small

Update the crate-level doc comment to mention the compositor bridge:

```rust
//! ## Advanced Effects
//!
//! For rich visual effects beyond standard widget styling, use Lumina's
//! Material system directly via `Style::with_material()`:
//!
//! ```ignore
//! use lumina_ui::prelude::*;
//!
//! // Shimmer button
//! button("Submit").build()
//!     .style(Style::new().with_material(
//!         Material::new().surface_effect(SurfaceEffect::Shimmer, 0.08)
//!     ));
//!
//! // Cursor-tracking glass panel
//! panel().glass(12.0).build()
//!     .style(Style::new().with_material(
//!         Material::glass_regular()
//!             .dynamic_lighting(LightingMode::Cursor, 0.4)
//!     ));
//! ```
//!
//! See the `effects_showcase` example and [`Material`] docs for the full
//! effects catalog.
```

---

## Sequencing

| Order | Task | Depends On | Crate |
|-------|------|------------|-------|
| 1 | `Quad::with_material()` | — | lumina |
| 2 | Re-export Material types in prelude | — | lumina-ui |
| 3 | Hybrid example | Tasks 1–2 | lumina-ui |
| 4 | Reference doc | Task 3 (validates patterns) | lumina-ui |
| 5 | Crate doc update | Task 4 (links to doc) | lumina-ui |

Tasks 1 and 2 are independent and can be done in parallel. Task 3 validates that the ergonomics actually work end-to-end. Task 4 documents the patterns that emerge from building the example. Task 5 is a small follow-up.

---

## What This Does NOT Include

- **No new abstractions** — no `EffectsPanel` widget or `MaterialTheme` trait. The Material builder is already ergonomic.
- **No compositor wrapper** — apps that need `compositor_mut()` use it directly from `Renderer`. lumina-ui doesn't wrap this.
- **No material presets in lumina-ui** — the presets live in lumina's `Material::refractive_glass()` etc. lumina-ui re-exports the type, not the presets (they come for free with the type).
- **No changes to existing widgets** — widgets continue using `Style` and `Theme`. The bridge is for application-level custom effects, not widget internals.

---

## Success Criteria

After implementation, a lumina-ui app developer can:

1. Use `lumina_ui::prelude::*` as their only import and access `Material`, `SurfaceEffect`, `LightingMode`, etc.
2. Add optical effects to any widget with `.style(Style::new().with_material(...))` — zero compositor knowledge needed.
3. Mix custom Quad backgrounds/overlays with widget ViewTrees using the Frame builder chain.
4. Find a working example (`effects_showcase`) demonstrating all three tiers.
5. Reference a single doc (`COMPOSITOR_BRIDGE.md`) for the full Material API surface.
