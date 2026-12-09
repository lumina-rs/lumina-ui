# Compositor Bridge: Using Material Effects with lumina-ui

This document covers the three tiers of visual capability available to lumina-ui applications and when to use each.

All types mentioned below are available from `lumina_ui::prelude::*`.

---

## Tier 1: View + Style (default path)

All widget visual properties — background, border, shadow, corner radius, gradient, backdrop blur — are set via `Style`. For optical effects beyond standard styling, attach a `Material` inline:

```rust
use lumina_ui::prelude::*;

// Shimmer button — no compositor knowledge needed
button("Submit").build()
    .style(Style::new().with_material(
        Material::new().surface_effect(SurfaceEffect::Shimmer, 0.08)
    ));

// Glass panel with cursor-tracking light
panel().glass(12.0).build()
    .style(Style::new().with_material(
        Material::glass_regular()
            .specular(0.2, 24.0)
            .dynamic_lighting(LightingMode::Cursor, 0.4)
    ));
```

**When to use:** Standard UI, themed widgets, any effect that applies to a single view.

---

## Tier 2: Quad API (positioned shapes)

`Quad` renders styled shapes directly, bypassing the layout system. Mix them with widget `ViewTree`s using the `Frame` builder chain:

```rust
// Gradient background quad
let bg = Quad::new()
    .size(w, h)
    .gradient(color_a, color_b)
    .with_material(Material::new()
        .surface_effect(SurfaceEffect::Pulse, 0.03)
    );

// Render: quads first, widget tree on top
renderer.frame(clear, time)?
    .quads(&[bg])
    .animated_view_tree(&mut ui_tree)
    .present()?;
```

Z-ordering: quads and view tree quads are z-sorted together. Use `RenderLayer::Background`, `Foreground`, or `Overlay` for compositor ordering.

**When to use:** Background effects, particle systems, custom visualizations, game engine overlays.

---

## Tier 3: Compositor Direct (full power)

For shared materials and advanced gradients, access the compositor through the renderer:

### Pre-registered shared materials

```rust
// At init — register once, use by ID everywhere
let glow_id = renderer.compositor_mut()
    .materials_mut().expect("init")
    .get_or_insert(
        Material::new()
            .shadow(20.0, Color::from_hex(0x00AAFF).with_alpha(0.6), [0.0, 0.0])
            .border(1.0, Color::from_hex(0x00AAFF).with_alpha(0.4))
            .build()
    );

// In render loop — no per-frame registration cost
let card = Quad::new().at(x, y).size(200.0, 120.0).material(glow_id);
```

### Multi-stop gradient registration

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

### Per-frame material updates

```rust
// Animate material properties over time
if let Some(cache) = renderer.compositor_mut().materials_mut() {
    cache.update(material_id, updated_material);
}
```

**When to use:** Shared materials across many elements, animated material properties, advanced gradient types (multi-stop, radial, conic, Oklab interpolation).

---

## Material Builder Quick Reference

### Effect methods

| Method | Effect | Example |
|--------|--------|---------|
| `.specular(intensity, power)` | Glossy highlight | `.specular(0.4, 16.0)` |
| `.fresnel(intensity)` | Edge glow | `.fresnel(0.3)` |
| `.surface_effect(effect, intensity)` | Animated surface | `.surface_effect(SurfaceEffect::Shimmer, 0.1)` |
| `.dynamic_lighting(mode, strength)` | Reactive lighting | `.dynamic_lighting(LightingMode::Cursor, 0.5)` |
| `.displacement(shape, strength, edge, ior)` | UV distortion | `.displacement(DisplacementShape::ConvexLens, 0.3, 0.2, 1.5)` |
| `.inset(intensity, spread)` | Inner shadow | `.inset(0.3, 2.0)` |
| `.backdrop_blur(config)` | Background blur | `.backdrop_blur(BackdropConfig::frosted_glass())` |
| `.corner_smoothing(s)` | Squircle corners | `.corner_smoothing(0.6)` |
| `.interaction_ripples(ripples)` | Touch ripple | `.interaction_ripples(&view_ripples)` |

### Presets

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

---

## Common Patterns

### Animated background behind widgets

```rust
let bg_quad = Quad::new()
    .size(w, h)
    .gradient(c1, c2)
    .with_material(Material::new()
        .surface_effect(SurfaceEffect::Pulse, 0.03));

renderer.frame(clear, time)?
    .quads(&[bg_quad])
    .animated_view_tree(&mut ui_tree)
    .present()?;
```

### Widget with cursor-tracking light

```rust
button("Hover me").build()
    .style(Style::new().with_material(
        Material::new().dynamic_lighting(LightingMode::Cursor, 0.6)
    ))
```

### Glass card with specular highlight

```rust
panel().glass(16.0).build()
    .style(Style::new().with_material(
        Material::glass_regular().specular(0.3, 20.0)
    ))
```

---

## Implementation Status

All three tiers are implemented and re-exported from `lumina_ui::prelude::*`.

### Verified working effects (via `effects_showcase` example)

| Effect | Status | Notes |
|--------|--------|-------|
| Specular | Working | Glossy highlight renders correctly |
| Fresnel | Working | Edge glow visible standalone (shader gate fix) |
| Shimmer | Working | Animated surface effect |
| Pulse | Working | Animated pulse effect |
| Cursor Light | Working | Tracks mouse position (shader gate fix) |
| Animated Light | Working | Auto-moving light source (shader gate fix) |
| Inset Shadow | Working | Deep inner shadow |
| Border + Shadow | Working | Compositor material border/shadow |
| Holographic preset | Working | Shimmer + chromatic aberration + fresnel |
| Energy Field preset | Working | Shimmer + fresnel + dynamic lighting |
| Refractive Glass preset | Working | Displacement + blur + specular |
| Machined Metal preset | Working | Specular + inset + cursor light |
| Chrome Bar preset | Working | Backdrop blur + specular + inset |
| Recessed Display preset | Working | Specular + deep inset + border |
| Touch Surface preset | Working | Specular + inset + cursor light |
| Modal Panel preset | Working | Backdrop blur + specular + inset + border |
| Displacement (standalone) | Partial | Requires backdrop blur to be visible; works in presets that include blur |

### Lumina fixes made during implementation

- **sdf.wgsl**: Widened shader gates so fresnel, cursor light, and animated light work without specular
- **quad.rs**: Set `FLAG_NEEDS_BACKDROP` when material has displacement
- **materials.rs**: Added `has_displacement()`, `update()` (non-panicking), `get()` to `MaterialCache`
- **compositor/render/mod.rs**: Use `BackdropConfig::from_material()` for all materials (not just backdrop-blur ones)
- **renderer.rs**: Fixed `Frame::animated_view_tree()` to merge previously set `.quads()` instead of dropping them
