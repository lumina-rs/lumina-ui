# Lumina-UI Material Presets

**Status:** Design Document. Field names follow lumina's `BackdropConfig` as of 2026-09-10 (`docs/reference/BACKDROP.md` there): `tint` is a colour laid over the finished blur, `effect_strength` is the processing scalar, `capture_scale` replaces `downsample_factor`; the `config.tint = …` lines below are overlays.
**Purpose:** Showcase the full range of visual effects possible with Lumina's orthogonal material system

This document defines preset materials that ship with lumina-ui. Each preset demonstrates combinations that traditional UI frameworks cannot achieve without multiple nested layers, custom shaders, or complex workarounds.

---

## Design Philosophy

Lumina's material system uses **flat orthogonal effects** modeled on composited GPU layers. Every effect is an independent property that can be freely combined:

| Effect | Properties |
|--------|------------|
| Border | width, color |
| Shadow | softness, color, offset |
| Gradient | 2-color or multi-stop (any number of stops), linear/radial/conic, Oklab interpolation |
| Backdrop Blur | radius, vibrancy, brightness, tint, noise |
| Texture | id, blend, scale (requires texture loading) |
| Transform | skew, distortion (wobbly edges) |
| 3D Transforms | rotation (X/Y/Z axis, quaternion), scale_3d, perspective |

### What Lumina Enables

| Lumina Capability | Traditional Approach | Problem |
|-------------------|---------------------|---------|
| Gradient + backdrop blur | 3+ nested layers | Complex hierarchy, z-fighting |
| Radial gradient + glow | SVG filters or Canvas 2D | Performance, no GPU acceleration |
| Per-material vibrancy | System-wide only (macOS) | No per-element control |
| 3D rotation + blur | Custom WebGL/Metal | Significant shader code |
| Animated conic gradient | CSS `@property` hack | Limited browser support |
| Multi-stop Oklab gradients | Manual color math | Error-prone, no perceptual uniformity |

---

## Category Overview

1. [Glass & Transparency](#glass--transparency) - Frosted, tinted, layered glass
2. [Radial & Spotlight](#radial--spotlight) - Radial gradients, vignettes, spotlights
3. [Conic & Angular](#conic--angular) - Color wheels, gauges, sweeps
4. [Glow & Neon](#glow--neon) - Cyberpunk, gaming UI, neon signs
5. [Gradient Mesh](#gradient-mesh) - Multi-stop, complex color transitions
6. [Metal & Industrial](#metal--industrial) - Brushed metal, carbon fiber
7. [Premium & Luxury](#premium--luxury) - Crystal, obsidian, pearl
8. [Organic & Natural](#organic--natural) - Wood, marble, leather (texture-based)
9. [3D Transformed](#3d-transformed) - Perspective cards, flips, parallax
10. [Interactive States](#interactive-states) - Hover, focus, pressed
11. [Environmental Effects](#environmental-effects) - Underwater, heat shimmer, ice
12. [Gaming & Sci-Fi](#gaming--sci-fi) - HUD, hologram, energy shields
13. [Cards & Containers](#cards--containers) - Elevation, neumorphism

---

## Glass & Transparency

### Frosted Glass (Classic)
Translucent frosted blur with enhanced vibrancy.

```rust
pub fn frosted_glass() -> QuadMaterial {
    Material::new()
        .backdrop_blur(BackdropConfig::frosted_glass())
        .border(0.5, Color::WHITE.with_alpha(0.35))
        .shadow(16.0, Color::BLACK.with_alpha(0.2), [0.0, 6.0])
        .build()
}
```

### Vibrant Dark Glass
Dark mode sidebar material with color pass-through.

```rust
pub fn vibrant_dark() -> QuadMaterial {
    Material::new()
        .backdrop_blur(BackdropConfig::vibrant_dark())
        .border(0.5, Color::WHITE.with_alpha(0.12))
        .build()
}
```

### Black Glass
Luxury dark material with subtle depth.

```rust
pub fn black_glass() -> QuadMaterial {
    let mut config = BackdropConfig::default();
    config.blur_radius = 16.0;
    config.vibrancy = 1.2;
    config.brightness = -0.25;
    config.tint = Color::new(0.05, 0.05, 0.08, 0.92);
    config.noise_intensity = 0.03;

    Material::new()
        .backdrop_blur(config)
        .gradient(
            Color::WHITE.with_alpha(0.08),
            Color::TRANSPARENT,
            90.0,
        )
        .border(0.5, Color::WHITE.with_alpha(0.12))
        .shadow(20.0, Color::BLACK.with_alpha(0.5), [0.0, 10.0])
        .build()
}
```

### Smoked Glass
Warm tinted glass with depth gradient.

```rust
pub fn smoked_glass() -> QuadMaterial {
    let mut config = BackdropConfig::default();
    config.blur_radius = 22.0;
    config.vibrancy = 1.1;
    config.brightness = -0.1;
    config.tint = Color::new(0.12, 0.1, 0.08, 0.85);
    config.noise_intensity = 0.025;

    Material::new()
        .backdrop_blur(config)
        .gradient(
            Color::new(1.0, 0.95, 0.9, 0.1),
            Color::TRANSPARENT,
            90.0,
        )
        .border(0.5, Color::new(0.8, 0.7, 0.6, 0.25))
        .build()
}
```

### Ultra Thin
Nearly invisible translucent overlay for floating bars.

```rust
pub fn ultra_thin() -> QuadMaterial {
    Material::new()
        .backdrop_blur(BackdropConfig::ultra_thin())
        .border(0.5, Color::WHITE.with_alpha(0.2))
        .shadow(8.0, Color::BLACK.with_alpha(0.1), [0.0, 2.0])
        .build()
}
```

### Layered Glass
Stacked blur for modal-over-sidebar effects.

```rust
pub fn layered_glass(layer: u32) -> QuadMaterial {
    Material::new()
        .backdrop_blur(BackdropConfig::layered(BackdropConfig::frosted_glass(), layer))
        .border(1.0, Color::WHITE.with_alpha(0.3))
        .build()
}
```

---

## Radial & Spotlight

### Radial Vignette
Subtle darkening from center to edges.

```rust
pub fn vignette(gradient_id: u32) -> QuadMaterial {
    // Gradient created with:
    // Gradient::radial()
    //     .center(0.5, 0.5)
    //     .radius(0.7, 0.7)
    //     .stop(Color::TRANSPARENT, 0.0)
    //     .stop(Color::BLACK.with_alpha(0.6), 1.0)
    //     .build()

    Material::new()
        .advanced_gradient(gradient_id)
        .build()
}
```

### Spotlight
Radial light effect for highlighting areas.

```rust
pub fn spotlight(gradient_id: u32) -> QuadMaterial {
    // Gradient created with:
    // Gradient::radial()
    //     .center(0.5, 0.3)  // Offset upward
    //     .radius(0.6, 0.8)  // Elliptical
    //     .stop(Color::WHITE.with_alpha(0.4), 0.0)
    //     .stop(Color::WHITE.with_alpha(0.1), 0.5)
    //     .stop(Color::TRANSPARENT, 1.0)
    //     .oklab()
    //     .build()

    Material::new()
        .advanced_gradient(gradient_id)
        .build()
}
```

### Radial Glow Button
Button with soft radial glow emanating from center.

```rust
pub fn radial_glow_button(gradient_id: u32, glow_color: Color) -> QuadMaterial {
    // Gradient:
    // Gradient::radial()
    //     .center(0.5, 0.5)
    //     .radius(0.5, 0.5)
    //     .stop(glow_color.with_alpha(0.8), 0.0)
    //     .stop(glow_color.with_alpha(0.3), 0.6)
    //     .stop(Color::TRANSPARENT, 1.0)
    //     .build()

    Material::new()
        .advanced_gradient(gradient_id)
        .shadow(20.0, glow_color.with_alpha(0.5), [0.0, 0.0])  // Centered glow
        .border(1.5, glow_color.with_alpha(0.7))
        .build()
}
```

### Elliptical Highlight
Product photography style highlight.

```rust
pub fn elliptical_highlight(gradient_id: u32) -> QuadMaterial {
    // Gradient:
    // Gradient::radial()
    //     .center(0.3, 0.2)  // Upper-left
    //     .radius(0.8, 0.4)  // Wide ellipse
    //     .stop(Color::WHITE.with_alpha(0.25), 0.0)
    //     .stop(Color::TRANSPARENT, 1.0)
    //     .build()

    Material::new()
        .advanced_gradient(gradient_id)
        .build()
}
```

---

## Conic & Angular

### Color Wheel
Full hue spectrum sweep.

```rust
pub fn color_wheel(gradient_id: u32) -> QuadMaterial {
    // Gradient:
    // Gradient::conic()
    //     .center(0.5, 0.5)
    //     .stop(Color::from_hsl(0.0, 1.0, 0.5), 0.0)      // Red
    //     .stop(Color::from_hsl(60.0, 1.0, 0.5), 0.166)   // Yellow
    //     .stop(Color::from_hsl(120.0, 1.0, 0.5), 0.333)  // Green
    //     .stop(Color::from_hsl(180.0, 1.0, 0.5), 0.5)    // Cyan
    //     .stop(Color::from_hsl(240.0, 1.0, 0.5), 0.666)  // Blue
    //     .stop(Color::from_hsl(300.0, 1.0, 0.5), 0.833)  // Magenta
    //     .stop(Color::from_hsl(360.0, 1.0, 0.5), 1.0)    // Red again
    //     .oklab()  // Smooth perceptual transitions
    //     .build()

    Material::new()
        .advanced_gradient(gradient_id)
        .build()
}
```

### Progress Ring / Gauge
Conic gradient for circular progress indicators.

```rust
pub fn progress_ring(progress: f32, gradient_id: u32) -> QuadMaterial {
    // Gradient created dynamically:
    // Gradient::conic()
    //     .center(0.5, 0.5)
    //     .start_angle(-90.0)  // Start from top
    //     .stop(Color::from_hex(0x4ECDC4), 0.0)
    //     .stop(Color::from_hex(0x556270), progress)
    //     .stop(Color::new(0.2, 0.2, 0.2, 0.3), progress + 0.01)
    //     .stop(Color::new(0.2, 0.2, 0.2, 0.3), 1.0)
    //     .build()

    Material::new()
        .advanced_gradient(gradient_id)
        .build()
}
```

### Radar Sweep
Animated conic gradient for radar/scanning effects.

```rust
pub fn radar_sweep(angle: f32) -> QuadMaterial {
    // Gradient updated each frame:
    // Gradient::conic()
    //     .center(0.5, 0.5)
    //     .start_angle(angle)
    //     .stop(Color::new(0.0, 1.0, 0.5, 0.8), 0.0)
    //     .stop(Color::new(0.0, 1.0, 0.5, 0.0), 0.25)
    //     .stop(Color::TRANSPARENT, 0.3)
    //     .stop(Color::TRANSPARENT, 1.0)
    //     .build()

    todo!("Requires dynamic gradient update per frame")
}
```

---

## Glow & Neon

### Neon Panel
Cyberpunk glowing panel with colored edge.

```rust
pub fn neon_panel(glow_color: Color) -> QuadMaterial {
    let mut config = BackdropConfig::default();
    config.blur_radius = 16.0;
    config.brightness = -0.3;
    config.tint = Color::new(0.02, 0.02, 0.05, 0.9);

    Material::new()
        .backdrop_blur(config)
        .gradient(
            glow_color.with_alpha(0.2),
            glow_color.with_alpha(0.05),
            90.0,
        )
        .border(1.5, glow_color.with_alpha(0.8))
        .shadow(20.0, glow_color.with_alpha(0.4), [0.0, 0.0])  // Glow effect
        .build()
}

pub const NEON_CYAN: QuadMaterial = neon_panel(Color::new(0.0, 0.9, 1.0, 1.0));
pub const NEON_MAGENTA: QuadMaterial = neon_panel(Color::new(1.0, 0.0, 0.8, 1.0));
pub const NEON_GREEN: QuadMaterial = neon_panel(Color::new(0.2, 1.0, 0.3, 1.0));
```

### Double Glow
Layered glow with two colors for depth.

```rust
pub fn double_glow(inner_color: Color, outer_color: Color) -> QuadMaterial {
    // The inner quad has inner_color glow, wrapped in outer quad with outer_color
    // For single-quad approximation:
    Material::new()
        .gradient(inner_color, outer_color.with_alpha(0.3), 90.0)
        .border(2.0, inner_color.with_alpha(0.9))
        .shadow(30.0, outer_color.with_alpha(0.5), [0.0, 0.0])
        .build()
}
```

### Pulsing Glow
For animated attention-grabbing effects.

```rust
pub fn pulsing_glow(intensity: f32, color: Color) -> QuadMaterial {
    let alpha = 0.3 + (intensity * 0.4); // 0.3 - 0.7 range
    let shadow_alpha = 0.2 + (intensity * 0.4);

    Material::new()
        .border(2.0, color.with_alpha(alpha))
        .shadow(16.0 + (intensity * 8.0), color.with_alpha(shadow_alpha), [0.0, 0.0])
        .build()
}
```

### Neon Text Backdrop
For glowing text over dark backgrounds.

```rust
pub fn neon_text_backdrop(text_color: Color) -> QuadMaterial {
    Material::new()
        .gradient(
            Color::BLACK.with_alpha(0.8),
            Color::BLACK.with_alpha(0.6),
            90.0,
        )
        .shadow(12.0, text_color.with_alpha(0.3), [0.0, 0.0])
        .border(1.0, text_color.with_alpha(0.4))
        .build()
}
```

---

## Gradient Mesh (Multi-Stop)

### Sunset
Rich sunset gradient with smooth Oklab transitions.

```rust
pub fn sunset(gradient_id: u32) -> QuadMaterial {
    // Gradient:
    // Gradient::linear(90.0)  // Top to bottom
    //     .stop(Color::from_hex(0xFF6B6B), 0.0)   // Coral
    //     .stop(Color::from_hex(0xFFA07A), 0.25)  // Light salmon
    //     .stop(Color::from_hex(0xFFE66D), 0.5)   // Yellow
    //     .stop(Color::from_hex(0x845EC2), 0.75)  // Purple
    //     .stop(Color::from_hex(0x2C3E50), 1.0)   // Dark blue
    //     .oklab()
    //     .build()

    Material::new()
        .advanced_gradient(gradient_id)
        .build()
}
```

### Aurora Borealis
Northern lights flowing colors.

```rust
pub fn aurora(gradient_id: u32) -> QuadMaterial {
    // Gradient:
    // Gradient::linear(135.0)  // Diagonal
    //     .stop(Color::from_hex(0x1A1A2E), 0.0)   // Deep purple
    //     .stop(Color::from_hex(0x16213E), 0.2)   // Navy
    //     .stop(Color::from_hex(0x0F3460), 0.4)   // Blue
    //     .stop(Color::from_hex(0x00FFA3), 0.6)   // Bright green
    //     .stop(Color::from_hex(0x00D9FF), 0.8)   // Cyan
    //     .stop(Color::from_hex(0xB388FF), 1.0)   // Lavender
    //     .oklab()
    //     .build()

    Material::new()
        .advanced_gradient(gradient_id)
        .shadow(24.0, Color::new(0.0, 0.8, 0.6, 0.3), [0.0, 0.0])
        .build()
}
```

### Holo Foil
Credit card hologram effect with repeating rainbow.

```rust
pub fn holo_foil(gradient_id: u32) -> QuadMaterial {
    // Gradient:
    // Gradient::linear(45.0)
    //     .stop(Color::from_hex(0xFF6B6B), 0.0)
    //     .stop(Color::from_hex(0xFFE66D), 0.2)
    //     .stop(Color::from_hex(0x4ECDC4), 0.4)
    //     .stop(Color::from_hex(0x556270), 0.6)
    //     .stop(Color::from_hex(0xFF6B6B), 0.8)  // Repeat start
    //     .repeating()
    //     .build()

    Material::new()
        .advanced_gradient(gradient_id)
        .border(0.5, Color::WHITE.with_alpha(0.3))
        .build()
}
```

### Ocean Depths
Deep blue to turquoise transition.

```rust
pub fn ocean_depths(gradient_id: u32) -> QuadMaterial {
    // Gradient:
    // Gradient::linear(180.0)  // Bottom to top
    //     .stop(Color::from_hex(0x0C1445), 0.0)   // Deep ocean
    //     .stop(Color::from_hex(0x1A3A5C), 0.3)   // Mid blue
    //     .stop(Color::from_hex(0x2E8B8B), 0.6)   // Teal
    //     .stop(Color::from_hex(0x48D1CC), 0.85)  // Turquoise
    //     .stop(Color::from_hex(0x7FFFD4), 1.0)   // Aquamarine
    //     .oklab()
    //     .build()

    Material::new()
        .advanced_gradient(gradient_id)
        .build()
}
```

### Fire
Animated fire effect gradient.

```rust
pub fn fire(gradient_id: u32) -> QuadMaterial {
    // Gradient:
    // Gradient::radial()
    //     .center(0.5, 1.0)  // Bottom center
    //     .radius(0.8, 1.2)
    //     .stop(Color::from_hex(0xFFFFFF), 0.0)   // White hot core
    //     .stop(Color::from_hex(0xFFFF00), 0.15)  // Yellow
    //     .stop(Color::from_hex(0xFFA500), 0.35)  // Orange
    //     .stop(Color::from_hex(0xFF4500), 0.55)  // Red-orange
    //     .stop(Color::from_hex(0x8B0000), 0.75)  // Dark red
    //     .stop(Color::TRANSPARENT, 1.0)
    //     .build()

    Material::new()
        .advanced_gradient(gradient_id)
        .shadow(16.0, Color::from_hex(0xFF4500).with_alpha(0.4), [0.0, -4.0])
        .build()
}
```

---

## Metal & Industrial

### Brushed Aluminum
Satin brushed metal finish.

```rust
pub fn brushed_aluminum() -> QuadMaterial {
    Material::new()
        .gradient(
            Color::new(0.85, 0.87, 0.9, 1.0),
            Color::new(0.7, 0.72, 0.75, 1.0),
            90.0,
        )
        .border(0.5, Color::new(0.4, 0.4, 0.4, 0.5))
        .shadow(8.0, Color::BLACK.with_alpha(0.15), [0.0, 4.0])
        .build()
}
```

### Brushed Steel
Darker, more industrial variant.

```rust
pub fn brushed_steel() -> QuadMaterial {
    Material::new()
        .gradient(
            Color::new(0.55, 0.58, 0.62, 1.0),
            Color::new(0.4, 0.42, 0.45, 1.0),
            90.0,
        )
        .border(0.5, Color::new(0.2, 0.2, 0.2, 0.6))
        .shadow(10.0, Color::BLACK.with_alpha(0.25), [0.0, 4.0])
        .build()
}
```

### Chrome Reflection
Multi-stop gradient mimicking chrome reflections.

```rust
pub fn chrome(gradient_id: u32) -> QuadMaterial {
    // Gradient:
    // Gradient::linear(90.0)
    //     .stop(Color::from_linear_rgb(0.9, 0.9, 0.95), 0.0)
    //     .stop(Color::from_linear_rgb(0.3, 0.3, 0.35), 0.3)
    //     .stop(Color::from_linear_rgb(0.95, 0.95, 1.0), 0.5)
    //     .stop(Color::from_linear_rgb(0.4, 0.4, 0.45), 0.7)
    //     .stop(Color::from_linear_rgb(0.85, 0.85, 0.9), 1.0)
    //     .build()

    Material::new()
        .advanced_gradient(gradient_id)
        .border(0.5, Color::new(0.6, 0.6, 0.65, 0.8))
        .build()
}
```

### Rose Gold
Warm metallic pink-gold.

```rust
pub fn rose_gold() -> QuadMaterial {
    Material::new()
        .gradient(
            Color::new(0.95, 0.82, 0.78, 1.0),
            Color::new(0.78, 0.62, 0.58, 1.0),
            90.0,
        )
        .border(0.5, Color::new(0.6, 0.45, 0.4, 0.4))
        .shadow(10.0, Color::new(0.4, 0.2, 0.15, 0.3), [0.0, 4.0])
        .build()
}
```

### Champagne Gold
Subtle warm gold metallic.

```rust
pub fn champagne_gold() -> QuadMaterial {
    Material::new()
        .gradient(
            Color::new(0.95, 0.92, 0.85, 1.0),
            Color::new(0.82, 0.78, 0.68, 1.0),
            90.0,
        )
        .border(0.5, Color::new(0.7, 0.65, 0.5, 0.4))
        .build()
}
```

### Titanium
Subtle warm-gray metal.

```rust
pub fn titanium() -> QuadMaterial {
    Material::new()
        .gradient(
            Color::new(0.68, 0.66, 0.64, 1.0),
            Color::new(0.52, 0.50, 0.48, 1.0),
            100.0,  // Slight angle
        )
        .shadow(8.0, Color::BLACK.with_alpha(0.2), [0.0, 4.0])
        .build()
}
```

### Carbon Fiber (Gradient Only)
Simulated carbon fiber without texture.

```rust
pub fn carbon_fiber_gradient(gradient_id: u32) -> QuadMaterial {
    // Using repeating gradient to simulate weave pattern:
    // Gradient::linear(45.0)
    //     .stop(Color::from_linear_rgb(0.08, 0.08, 0.1), 0.0)
    //     .stop(Color::from_linear_rgb(0.15, 0.15, 0.18), 0.5)
    //     .stop(Color::from_linear_rgb(0.08, 0.08, 0.1), 1.0)
    //     .repeating()  // Creates stripe pattern
    //     .build()

    Material::new()
        .advanced_gradient(gradient_id)
        .gradient(
            Color::WHITE.with_alpha(0.1),  // Clear coat highlight
            Color::TRANSPARENT,
            120.0,
        )
        .build()
}
```

---

## Premium & Luxury

### Obsidian
Deep black with subtle reflections.

```rust
pub fn obsidian() -> QuadMaterial {
    Material::new()
        .gradient(
            Color::new(0.15, 0.15, 0.18, 1.0),
            Color::new(0.04, 0.04, 0.05, 1.0),
            90.0,
        )
        .border(0.5, Color::new(0.3, 0.3, 0.35, 0.4))
        .shadow(20.0, Color::BLACK.with_alpha(0.6), [0.0, 10.0])
        .build()
}
```

### Frosted Crystal
High-end frosted glass with prismatic edge highlights.

```rust
pub fn frosted_crystal() -> QuadMaterial {
    let mut config = BackdropConfig::frosted_glass();
    config.blur_radius = 28.0;
    config.noise_intensity = 0.04;

    Material::new()
        .backdrop_blur(config)
        .gradient(
            Color::new(1.0, 1.0, 1.0, 0.25),
            Color::new(0.9, 0.95, 1.0, 0.1),
            135.0,
        )
        .border(1.0, Color::WHITE.with_alpha(0.5))
        .shadow(24.0, Color::new(0.0, 0.0, 0.1, 0.2), [0.0, 10.0])
        .build()
}
```

### Pearl
Iridescent white with subtle color shift simulation.

```rust
pub fn pearl(gradient_id: u32) -> QuadMaterial {
    // Gradient simulating iridescence:
    // Gradient::linear(135.0)
    //     .stop(Color::from_linear_rgb(0.98, 0.96, 0.94), 0.0)
    //     .stop(Color::from_linear_rgb(0.95, 0.92, 0.96), 0.3)
    //     .stop(Color::from_linear_rgb(0.92, 0.95, 0.98), 0.6)
    //     .stop(Color::from_linear_rgb(0.96, 0.94, 0.92), 1.0)
    //     .oklab()
    //     .build()

    Material::new()
        .advanced_gradient(gradient_id)
        .border(0.5, Color::WHITE.with_alpha(0.6))
        .shadow(12.0, Color::new(0.9, 0.85, 0.9, 0.2), [0.0, 4.0])
        .build()
}
```

### Onyx
Pure black with glossy reflection.

```rust
pub fn onyx() -> QuadMaterial {
    Material::new()
        .gradient(
            Color::new(0.2, 0.2, 0.22, 1.0),  // Highlight at top
            Color::new(0.02, 0.02, 0.03, 1.0),
            90.0,
        )
        .border(0.5, Color::new(0.3, 0.3, 0.35, 0.3))
        .shadow(16.0, Color::BLACK.with_alpha(0.7), [0.0, 8.0])
        .build()
}
```

### Sapphire
Deep blue gemstone effect.

```rust
pub fn sapphire(gradient_id: u32) -> QuadMaterial {
    // Gradient:
    // Gradient::radial()
    //     .center(0.3, 0.3)  // Off-center highlight
    //     .radius(0.8, 0.8)
    //     .stop(Color::from_hex(0x4169E1), 0.0)   // Royal blue
    //     .stop(Color::from_hex(0x1E3A8A), 0.5)   // Deep blue
    //     .stop(Color::from_hex(0x0F172A), 1.0)   // Near black
    //     .oklab()
    //     .build()

    Material::new()
        .advanced_gradient(gradient_id)
        .border(0.5, Color::new(0.5, 0.6, 0.9, 0.5))
        .shadow(12.0, Color::new(0.2, 0.3, 0.6, 0.3), [0.0, 4.0])
        .build()
}
```

---

## Organic & Natural

> **Note:** These materials require texture loading. Use with `TextureManager` and actual image assets.

### Leather
Textured leather with subtle grain.

```rust
pub fn leather_brown(texture_id: TextureId) -> QuadMaterial {
    Material::new()
        .texture(texture_id, 0.7)
        .gradient(
            Color::new(0.45, 0.32, 0.22, 1.0),
            Color::new(0.35, 0.24, 0.16, 1.0),
            90.0,
        )
        .build()
}
```

### Wood Grain
Natural wood with visible grain pattern.

```rust
pub fn walnut(texture_id: TextureId) -> QuadMaterial {
    Material::new()
        .texture_scaled(texture_id, 0.85, [1.0, 2.0])  // Stretch vertically for grain
        .gradient(
            Color::new(0.42, 0.28, 0.18, 1.0),
            Color::new(0.32, 0.2, 0.12, 1.0),
            90.0,
        )
        .build()
}
```

### Marble
Polished stone with veining.

```rust
pub fn carrara_marble(texture_id: TextureId) -> QuadMaterial {
    Material::new()
        .texture(texture_id, 0.4)
        .gradient(
            Color::new(0.96, 0.96, 0.97, 1.0),
            Color::new(0.88, 0.88, 0.9, 1.0),
            45.0,
        )
        .border(0.5, Color::new(0.7, 0.7, 0.7, 0.3))
        .build()
}
```

---

## 3D Transformed

### Perspective Card
Card with subtle 3D tilt effect.

```rust
// Style configuration (not material, applied via Style::rotation_3d)
pub fn perspective_card_style() -> Style {
    Style::new()
        .rotation_3d(Rotation3D::euler(5.0, -8.0, 0.0))
        .transform_origin(0.5, 0.5)
        .shadow(20.0, Color::BLACK.with_alpha(0.25), [8.0, 12.0])
}

pub fn perspective_card_material() -> QuadMaterial {
    Material::new()
        .gradient(
            Color::WHITE,
            Color::new(0.95, 0.95, 0.97, 1.0),
            90.0,
        )
        .border(0.5, Color::new(0.0, 0.0, 0.0, 0.08))
        .build()
}
```

### Flip Card (Front/Back)
3D card flip with distinct materials.

```rust
pub fn flip_card_front() -> QuadMaterial {
    Material::new()
        .gradient(
            Color::WHITE,
            Color::new(0.98, 0.98, 0.99, 1.0),
            90.0,
        )
        .shadow(16.0, Color::BLACK.with_alpha(0.2), [0.0, 8.0])
        .border(0.5, Color::new(0.0, 0.0, 0.0, 0.1))
        .build()
}

pub fn flip_card_back() -> QuadMaterial {
    Material::new()
        .gradient(
            Color::new(0.15, 0.15, 0.2, 1.0),
            Color::new(0.08, 0.08, 0.1, 1.0),
            90.0,
        )
        .shadow(16.0, Color::BLACK.with_alpha(0.4), [0.0, 8.0])
        .border(0.5, Color::WHITE.with_alpha(0.1))
        .build()
}

// Style for flipping (animate rotation_y from 0 to 180)
pub fn flip_card_style(flip_progress: f32) -> Style {
    Style::new()
        .rotation_3d(Rotation3D::rotate_y(flip_progress * 180.0))
        .transform_origin(0.5, 0.5)
}
```

### Tilted Panel
Floating panel with parallax-ready tilt.

```rust
pub fn tilted_panel_style(tilt_x: f32, tilt_y: f32) -> Style {
    Style::new()
        .rotation_3d(Rotation3D::euler(tilt_x, tilt_y, 0.0))
        .transform_origin_3d(0.5, 0.5, 0.0)
        .scale_3d(1.0, 1.0, 1.0)
}

pub fn tilted_panel_material() -> QuadMaterial {
    Material::new()
        .backdrop_blur(BackdropConfig::frosted_glass())
        .border(1.0, Color::WHITE.with_alpha(0.3))
        .shadow(24.0, Color::BLACK.with_alpha(0.3), [0.0, 12.0])
        .build()
}
```

### Carousel Item
3D carousel card with depth scaling.

```rust
pub fn carousel_item_style(position: f32, max_rotation: f32) -> Style {
    // position: -1.0 (left) to 1.0 (right), 0.0 = center
    let rotation = position * max_rotation;
    let scale = 1.0 - (position.abs() * 0.2);  // Shrink as moves away
    let z_offset = -position.abs() * 50.0;  // Push back

    Style::new()
        .rotation_3d(Rotation3D::rotate_y(rotation))
        .scale_uniform(scale)
        .z_index(100.0 - position.abs() * 50.0)
}
```

### Skewed Action Button
Slanted button for gaming/action UIs.

```rust
pub fn skewed_action_button(accent_color: Color) -> QuadMaterial {
    Material::new()
        .gradient(accent_color, accent_color.darken(0.3), 90.0)
        .skew(0.15, 0.0)  // Horizontal skew
        .border(2.0, accent_color.lighten(0.2).with_alpha(0.8))
        .shadow(12.0, accent_color.with_alpha(0.4), [4.0, 4.0])
        .build()
}
```

---

## Interactive States

### Button Default
Standard elevated button.

```rust
pub fn button_default() -> QuadMaterial {
    Material::new()
        .gradient(
            Color::WHITE,
            Color::new(0.95, 0.95, 0.96, 1.0),
            90.0,
        )
        .border(0.5, Color::new(0.0, 0.0, 0.0, 0.1))
        .shadow(4.0, Color::BLACK.with_alpha(0.1), [0.0, 2.0])
        .build()
}
```

### Button Hover
Elevated with enhanced shadow.

```rust
pub fn button_hover() -> QuadMaterial {
    Material::new()
        .gradient(
            Color::WHITE,
            Color::new(0.97, 0.97, 0.98, 1.0),
            90.0,
        )
        .border(0.5, Color::new(0.0, 0.0, 0.0, 0.08))
        .shadow(8.0, Color::BLACK.with_alpha(0.15), [0.0, 4.0])
        .build()
}
```

### Button Pressed
Inset appearance with inverted gradient.

```rust
pub fn button_pressed() -> QuadMaterial {
    Material::new()
        .gradient(
            Color::new(0.94, 0.94, 0.95, 1.0),  // Darker at top
            Color::new(0.97, 0.97, 0.98, 1.0),  // Lighter at bottom
            90.0,
        )
        .border(0.5, Color::new(0.0, 0.0, 0.0, 0.12))
        .shadow(2.0, Color::BLACK.with_alpha(0.08), [0.0, 1.0])
        .build()
}
```

### Focus Ring
Accessibility focus indicator with glow.

```rust
pub fn focus_ring(accent_color: Color) -> QuadMaterial {
    Material::new()
        .border(2.5, accent_color)
        .shadow(8.0, accent_color.with_alpha(0.4), [0.0, 0.0])
        .build()
}
```

### Glass Button Hover
Enhanced vibrancy on hover.

```rust
pub fn glass_button_hover() -> QuadMaterial {
    let mut config = BackdropConfig::frosted_glass();
    config.blur_radius = 28.0;  // Increased blur
    config.vibrancy = 2.0;  // More vibrant

    Material::new()
        .backdrop_blur(config)
        .gradient(
            Color::WHITE.with_alpha(0.15),
            Color::TRANSPARENT,
            90.0,
        )
        .border(0.5, Color::WHITE.with_alpha(0.5))
        .build()
}
```

### Toggle On/Off
Toggle switch states.

```rust
pub fn toggle_on(accent_color: Color) -> QuadMaterial {
    Material::new()
        .gradient(accent_color, accent_color.darken(0.15), 90.0)
        .shadow(4.0, accent_color.with_alpha(0.3), [0.0, 2.0])
        .build()
}

pub fn toggle_off() -> QuadMaterial {
    Material::new()
        .gradient(
            Color::new(0.85, 0.85, 0.87, 1.0),
            Color::new(0.75, 0.75, 0.77, 1.0),
            90.0,
        )
        .build()
}
```

---

## Environmental Effects

### Underwater
View through water with caustic hints.

```rust
pub fn underwater() -> QuadMaterial {
    let mut config = BackdropConfig::default();
    config.blur_radius = 12.0;
    config.vibrancy = 1.2;
    config.tint = Color::new(0.1, 0.3, 0.5, 0.5);

    Material::new()
        .backdrop_blur(config)
        .gradient(
            Color::new(0.2, 0.5, 0.7, 0.15),
            Color::new(0.1, 0.3, 0.5, 0.25),
            90.0,
        )
        .distortion(0.03)  // Subtle water distortion
        .build()
}
```

### Frosted Ice
Frozen window effect.

```rust
pub fn frosted_ice() -> QuadMaterial {
    let mut config = BackdropConfig::default();
    config.blur_radius = 30.0;
    config.vibrancy = 0.9;  // Slightly desaturated
    config.tint = Color::new(0.85, 0.92, 0.98, 0.7);
    config.noise_intensity = 0.04;

    Material::new()
        .backdrop_blur(config)
        .gradient(
            Color::new(0.9, 0.95, 1.0, 0.25),
            Color::new(0.8, 0.9, 0.95, 0.15),
            45.0,
        )
        .border(1.0, Color::WHITE.with_alpha(0.5))
        .build()
}
```

### Fog
Atmospheric depth effect.

```rust
pub fn fog(density: f32) -> QuadMaterial {
    let mut config = BackdropConfig::default();
    config.blur_radius = 20.0 * density;
    config.vibrancy = 0.8;
    config.tint = Color::new(0.8, 0.82, 0.85, 0.4 * density);

    Material::new()
        .backdrop_blur(config)
        .build()
}
```

### Heat Shimmer
Desert/hot surface distortion.

```rust
pub fn heat_shimmer(intensity: f32) -> QuadMaterial {
    let mut config = BackdropConfig::default();
    config.blur_radius = 4.0;
    config.vibrancy = 1.1;
    config.tint = Color::TRANSPARENT;

    Material::new()
        .backdrop_blur(config)
        .distortion(0.04 * intensity)
        .build()
}
```

---

## Gaming & Sci-Fi

### Hologram Display
Translucent sci-fi display panel.

```rust
pub fn hologram_display() -> QuadMaterial {
    let mut config = BackdropConfig::default();
    config.blur_radius = 8.0;
    config.vibrancy = 1.3;
    config.tint = Color::new(0.0, 0.3, 0.4, 0.35);

    Material::new()
        .backdrop_blur(config)
        .gradient(
            Color::new(0.0, 0.8, 1.0, 0.2),
            Color::new(0.0, 0.4, 0.6, 0.1),
            90.0,
        )
        .border(1.0, Color::new(0.0, 0.8, 1.0, 0.5))
        .shadow(12.0, Color::new(0.0, 0.5, 0.7, 0.3), [0.0, 0.0])
        .build()
}
```

### Force Field
Energy shield effect.

```rust
pub fn force_field(intensity: f32) -> QuadMaterial {
    let mut config = BackdropConfig::default();
    config.blur_radius = 6.0;
    config.vibrancy = 1.0 + (intensity * 0.3);
    config.tint = Color::TRANSPARENT;

    Material::new()
        .backdrop_blur(config)
        .gradient(
            Color::new(0.2, 0.6, 1.0, 0.15 * intensity),
            Color::new(0.6, 0.2, 1.0, 0.08 * intensity),
            45.0,
        )
        .border(2.0, Color::new(0.4, 0.7, 1.0, 0.5 * intensity))
        .distortion(0.015 * intensity)
        .build()
}
```

### Game HUD Panel
Designed for dynamic game backgrounds.

```rust
pub fn game_hud_panel() -> QuadMaterial {
    Material::new()
        .backdrop_blur(BackdropConfig::game_hud())  // Temporal smoothing
        .gradient(
            Color::BLACK.with_alpha(0.6),
            Color::BLACK.with_alpha(0.4),
            90.0,
        )
        .border(1.0, Color::WHITE.with_alpha(0.2))
        .build()
}
```

### Health Bar Background
Gaming health/mana bar container.

```rust
pub fn health_bar_bg() -> QuadMaterial {
    Material::new()
        .gradient(
            Color::new(0.1, 0.1, 0.12, 0.9),
            Color::new(0.05, 0.05, 0.06, 0.95),
            90.0,
        )
        .border(1.0, Color::new(0.3, 0.3, 0.35, 0.6))
        .build()
}
```

### Health Bar Fill
Gradient health indicator.

```rust
pub fn health_bar_fill(health_percent: f32, gradient_id: u32) -> QuadMaterial {
    // Gradient from green to red based on health:
    // At 100%: mostly green
    // At 50%: yellow
    // At 0%: red
    // Use dynamic gradient based on health_percent

    Material::new()
        .advanced_gradient(gradient_id)
        .shadow(4.0, Color::new(0.0, 0.8, 0.3, 0.3), [0.0, 0.0])
        .build()
}
```

---

## Cards & Containers

### Elevated Card
Standard shadow card with subtle material.

```rust
pub fn elevated_card() -> QuadMaterial {
    Material::new()
        .gradient(
            Color::WHITE,
            Color::new(0.98, 0.98, 0.99, 1.0),
            90.0,
        )
        .border(0.5, Color::new(0.0, 0.0, 0.0, 0.08))
        .shadow(8.0, Color::BLACK.with_alpha(0.12), [0.0, 4.0])
        .build()
}

pub fn elevated_card_dark() -> QuadMaterial {
    Material::new()
        .gradient(
            Color::new(0.18, 0.18, 0.2, 1.0),
            Color::new(0.14, 0.14, 0.16, 1.0),
            90.0,
        )
        .border(0.5, Color::WHITE.with_alpha(0.08))
        .shadow(8.0, Color::BLACK.with_alpha(0.4), [0.0, 4.0])
        .build()
}
```

### Floating Card
Higher elevation with deeper shadow.

```rust
pub fn floating_card() -> QuadMaterial {
    Material::new()
        .gradient(
            Color::WHITE,
            Color::new(0.98, 0.98, 0.99, 1.0),
            90.0,
        )
        .border(0.5, Color::new(0.0, 0.0, 0.0, 0.06))
        .shadow(24.0, Color::BLACK.with_alpha(0.18), [0.0, 12.0])
        .build()
}
```

### Glass Card
Frosted glass container.

```rust
pub fn glass_card() -> QuadMaterial {
    let mut config = BackdropConfig::frosted_glass();
    config.blur_radius = 24.0;

    Material::new()
        .backdrop_blur(config)
        .border(0.5, Color::WHITE.with_alpha(0.4))
        .shadow(16.0, Color::BLACK.with_alpha(0.15), [0.0, 8.0])
        .build()
}

pub fn glass_card_dark() -> QuadMaterial {
    let mut config = BackdropConfig::vibrant_dark();
    config.blur_radius = 24.0;

    Material::new()
        .backdrop_blur(config)
        .border(0.5, Color::WHITE.with_alpha(0.15))
        .shadow(16.0, Color::BLACK.with_alpha(0.4), [0.0, 8.0])
        .build()
}
```

### Neumorphic Raised
Soft UI raised element.

```rust
pub fn neumorphic_raised() -> QuadMaterial {
    Material::new()
        .gradient(
            Color::new(0.93, 0.93, 0.95, 1.0),
            Color::new(0.90, 0.90, 0.92, 1.0),
            135.0,
        )
        // Note: True neumorphism needs two shadows (light + dark)
        // This approximates with a single offset shadow
        .shadow(8.0, Color::BLACK.with_alpha(0.12), [4.0, 4.0])
        .build()
}
```

### Neumorphic Inset
Soft UI pressed/inset element.

```rust
pub fn neumorphic_inset() -> QuadMaterial {
    Material::new()
        .gradient(
            Color::new(0.88, 0.88, 0.9, 1.0),  // Darker at top
            Color::new(0.93, 0.93, 0.95, 1.0),
            135.0,
        )
        .border(1.0, Color::new(0.0, 0.0, 0.0, 0.05))
        .build()
}
```

---

## Wobbly & Hand-Drawn

### Sketchy Border
Hand-drawn appearance with distorted edges.

```rust
pub fn sketchy_card() -> QuadMaterial {
    Material::new()
        .gradient(
            Color::new(0.98, 0.97, 0.95, 1.0),  // Warm paper color
            Color::new(0.95, 0.94, 0.92, 1.0),
            90.0,
        )
        .border(2.0, Color::new(0.2, 0.2, 0.2, 0.8))
        .distortion(1.5)  // Wobbly edges
        .build()
}
```

### Organic Button
Button with natural, imperfect edges.

```rust
pub fn organic_button(accent_color: Color) -> QuadMaterial {
    Material::new()
        .gradient(accent_color, accent_color.darken(0.2), 90.0)
        .border(1.5, accent_color.darken(0.3).with_alpha(0.6))
        .distortion(0.8)
        .shadow(8.0, accent_color.with_alpha(0.3), [0.0, 4.0])
        .build()
}
```

### Watercolor Effect
Soft, blurred edges like watercolor.

```rust
pub fn watercolor(color: Color) -> QuadMaterial {
    Material::new()
        .gradient(
            color.with_alpha(0.6),
            color.with_alpha(0.3),
            90.0,
        )
        .distortion(2.5)  // Strong edge distortion
        .build()
}
```

---

## Usage Examples

### Creating Materials with the Compositor

```rust
use lumina::{Compositor, Material, Gradient, Color};
use lumina::compositor::BackdropConfig;

fn setup_materials(compositor: &mut Compositor) -> (u32, u32, u32) {
    // Simple material (no advanced gradient needed)
    let frosted_id = compositor.materials_mut()
        .expect("compositor initialized")
        .get_or_insert(
            Material::new()
                .backdrop_blur(BackdropConfig::frosted_glass())
                .border(0.5, Color::WHITE.with_alpha(0.3))
                .build()
        );

    // Material with advanced gradient
    let sunset_gradient = Gradient::linear(135.0)
        .stop(Color::from_hex(0xFF6B6B), 0.0)
        .stop(Color::from_hex(0xFFE66D), 0.5)
        .stop(Color::from_hex(0x845EC2), 1.0)
        .oklab()
        .build();

    let sunset_gradient_id = compositor.gradients_mut()
        .expect("compositor initialized")
        .add(sunset_gradient);

    let sunset_card_id = compositor.materials_mut()
        .expect("compositor initialized")
        .get_or_insert(
            Material::new()
                .advanced_gradient(sunset_gradient_id)
                .shadow(12.0, Color::BLACK.with_alpha(0.2), [0.0, 6.0])
                .build()
        );

    // Radial glow button
    let glow_gradient = Gradient::radial()
        .center(0.5, 0.5)
        .radius(0.6, 0.6)
        .stop(Color::from_hex(0x00D9FF).with_alpha(0.6), 0.0)
        .stop(Color::from_hex(0x00D9FF).with_alpha(0.0), 1.0)
        .build();

    let glow_gradient_id = compositor.gradients_mut()
        .expect("compositor initialized")
        .add(glow_gradient);

    let glow_button_id = compositor.materials_mut()
        .expect("compositor initialized")
        .get_or_insert(
            Material::new()
                .advanced_gradient(glow_gradient_id)
                .border(1.5, Color::from_hex(0x00D9FF).with_alpha(0.8))
                .shadow(16.0, Color::from_hex(0x00D9FF).with_alpha(0.4), [0.0, 0.0])
                .build()
        );

    (frosted_id, sunset_card_id, glow_button_id)
}
```

### Applying 3D Transforms with Materials

```rust
use lumina::{View, Style, Rotation3D};

fn perspective_card(material_id: u32) -> View {
    View::new()
        .style(Style::new()
            .size(300.0, 200.0)
            .corner_radius(12.0)
            .rotation_3d(Rotation3D::euler(8.0, -12.0, 0.0))
            .transform_origin(0.5, 0.5)
            .material(material_id))
}

fn animated_flip_card(flip_progress: f32, front_id: u32, back_id: u32) -> View {
    let is_front = flip_progress < 0.5;
    let rotation = flip_progress * 180.0;
    let material = if is_front { front_id } else { back_id };

    View::new()
        .style(Style::new()
            .size(200.0, 280.0)
            .corner_radius(16.0)
            .rotation_3d(Rotation3D::rotate_y(rotation))
            .transform_origin(0.5, 0.5)
            .material(material))
}
```

### Interactive Button with State Materials

```rust
fn interactive_button(
    label: &str,
    default_id: u32,
    hover_id: u32,
    pressed_id: u32,
) -> impl View {
    let hover = Signal::new(false);
    let pressed = Signal::new(false);

    let material_id = if pressed.get() {
        pressed_id
    } else if hover.get() {
        hover_id
    } else {
        default_id
    };

    View::new()
        .style(Style::new()
            .padding_vh(12.0, 24.0)
            .corner_radius(8.0)
            .material(material_id))
        .on_hover(move |h| hover.set(h))
        .on_pointer_down(move |_| pressed.set(true))
        .on_pointer_up(move |_| pressed.set(false))
        .child(Text::new(label))
}
```

---

## Feature Compatibility Matrix

| Material Category | Requires | Notes |
|-------------------|----------|-------|
| Glass | `PipelineSet::rich()` | Backdrop blur pipelines |
| Gradients (simple) | `PipelineSet::standard()` | 2-color built into Material |
| Gradients (advanced) | `PipelineSet::standard()` + GradientBuffer | Multi-stop, radial, conic |
| Shadows | `PipelineSet::minimal()` | Always available |
| Borders | `PipelineSet::minimal()` | Always available |
| 3D Transforms | Style system | Not material, applied via Style |
| Textures | TextureManager | Requires loading actual images |
| Distortion | `PipelineSet::standard()` | SDF edge wobble |

---

## Why This Matters

Every preset in this document combines effects in ways that would require:

- **Apple UIKit/SwiftUI**: 2-5 nested views with careful layer management
- **CSS**: Multiple pseudo-elements, `backdrop-filter` (limited support), SVG filters
- **Qt**: Custom `QGraphicsEffect` subclasses or OpenGL shaders
- **Flutter**: `CustomPainter` with manual shader code

With Lumina, it's a single `Material::new()` chain.

This is the promise: **professional-grade visual effects as a composition of primitives**, not a wall of shader code or a tower of nested layers.
