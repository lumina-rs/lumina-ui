//! Effects Showcase — Material Effect Test Bench
//!
//! Each page shows one material effect applied to a variety of shapes:
//! circles, pills, hexagons, stars, rounded rects, and more.
//!
//! # Controls
//!
//! - **Left/Right** — Page through effects
//! - **D** — Toggle dark/light theme
//! - **Mouse** — Move over shapes for cursor-tracking effects
//! - **Q/Escape** — Quit

use lumina::{ColorScheme, Shape, TriangleDirection};
use lumina_ui::prelude::*;

use winit::keyboard::KeyCode;

// =============================================================================
// Effect Definitions
// =============================================================================

struct EffectEntry {
    name: &'static str,
    description: &'static str,
    material: Material,
    accent: Color,
    /// True for glass/displacement/fresnel effects that need to see through
    /// the shape to the backdrop content behind it.
    see_through: bool,
}

fn effect_catalog() -> Vec<EffectEntry> {
    vec![
        // --- Presets ---
        EffectEntry {
            name: "Holographic",
            description: "shimmer + chromatic aberration + fresnel",
            material: Material::holographic(),
            accent: Color::hex(0x7c5cbf),
            see_through: true,
        },
        EffectEntry {
            name: "Energy Field",
            description: "shimmer + fresnel + dynamic lighting",
            material: Material::energy_field(),
            accent: Color::hex(0x3a8ec4),
            see_through: true,
        },
        EffectEntry {
            name: "Liquid Glass Lens",
            description: "displacement (convex lens) + specular + cursor light",
            material: Material::liquid_glass_lens(),
            accent: Color::hex(0x4a7a9e),
            see_through: true,
        },
        EffectEntry {
            name: "Machined Metal",
            description: "specular(0.25,32) + inset(0.3,6) + cursor light(0.15)",
            material: Material::machined_metal(),
            accent: Color::hex(0x6a7080),
            see_through: false,
        },
        EffectEntry {
            name: "Chrome Bar",
            description: "backdrop blur(20) + specular(0.2,28) + inset(0.08,3)",
            material: Material::chrome_bar(),
            accent: Color::hex(0x5a5a70),
            see_through: true,
        },
        EffectEntry {
            name: "Recessed Display",
            description: "specular(0.15,24) + deep inset(0.4,12) + border",
            material: Material::recessed_display(),
            accent: Color::hex(0x383848),
            see_through: false,
        },
        EffectEntry {
            name: "Touch Surface",
            description: "specular(0.2,20) + inset(0.15,10) + cursor light(0.4)",
            material: Material::touch_surface(),
            accent: Color::hex(0x4a5470),
            see_through: false,
        },
        EffectEntry {
            name: "Modal Panel",
            description: "backdrop blur(40) + specular(0.15,24) + inset(0.2,16)",
            material: Material::modal_panel(),
            accent: Color::hex(0x4a4a60),
            see_through: true,
        },
        // --- Individual effects ---
        EffectEntry {
            name: "Specular",
            description: "specular(0.8, 12.0) — glossy highlight",
            material: Material::new().specular(0.8, 12.0),
            accent: Color::hex(0x5a5a80),
            see_through: false,
        },
        EffectEntry {
            name: "Fresnel",
            description: "fresnel(0.8) — bright edge glow",
            material: Material::new().fresnel(0.8),
            accent: Color::hex(0x4a4a70),
            see_through: true,
        },
        EffectEntry {
            name: "Shimmer",
            description: "surface_effect(Shimmer, 0.3) — animated",
            material: Material::new().surface_effect(SurfaceEffect::Shimmer, 0.3),
            accent: Color::hex(0x4e4e70),
            see_through: false,
        },
        EffectEntry {
            name: "Pulse",
            description: "surface_effect(Pulse, 0.2) — animated",
            material: Material::new().surface_effect(SurfaceEffect::Pulse, 0.2),
            accent: Color::hex(0x405060),
            see_through: false,
        },
        EffectEntry {
            name: "Cursor Light",
            description: "dynamic_lighting(Cursor, 0.8) — hover over shapes",
            material: Material::new().dynamic_lighting(LightingMode::Cursor, 0.8),
            accent: Color::hex(0x505070),
            see_through: false,
        },
        EffectEntry {
            name: "Animated Light",
            description: "dynamic_lighting(Animated, 0.6) — auto light",
            material: Material::new().dynamic_lighting(LightingMode::Animated, 0.6),
            accent: Color::hex(0x4a4a68),
            see_through: false,
        },
        EffectEntry {
            name: "Inset Shadow",
            description: "inset(0.7, 20.0) — deep inner shadow",
            material: Material::new().inset(0.7, 20.0),
            accent: Color::hex(0x606080),
            see_through: false,
        },
        EffectEntry {
            name: "Border + Shadow",
            description: "border(3, cyan) + shadow(30, blue)",
            material: Material::new()
                .border(3.0, Color::hex(0x00CCFF))
                .shadow(30.0, Color::hex(0x0066FF).with_alpha(0.8), [0.0, 4.0]),
            accent: Color::hex(0x2a3050),
            see_through: true,
        },
        EffectEntry {
            name: "Kitchen Sink",
            description: "specular + fresnel + shimmer + cursor light + inset",
            material: Material::new()
                .specular(0.6, 16.0)
                .fresnel(0.5)
                .surface_effect(SurfaceEffect::Shimmer, 0.2)
                .dynamic_lighting(LightingMode::Cursor, 0.6)
                .inset(0.3, 8.0),
            accent: Color::hex(0x4a4a6a),
            see_through: false,
        },
    ]
}

// =============================================================================
// Shape specimens — each gets the same material applied
// =============================================================================

fn shape_with_material(style: Style, material: &Material) -> View {
    View::new().style(style.with_material(material.clone()))
}

fn build_shape_grid(entry: &EffectEntry, dark: bool) -> View {
    let alpha = if entry.see_through { 0.15 } else { 0.55 };
    let bg = if dark {
        entry.accent.with_alpha(alpha)
    } else {
        entry.accent.lerp(Color::WHITE, 0.6).with_alpha(alpha)
    };

    let mat = &entry.material;

    // Row 1: Large hero shapes
    let circle = shape_with_material(
        Style::new()
            .size(140.0, 140.0)
            .ellipse()
            .background(bg),
        mat,
    );

    let wide_pill = shape_with_material(
        Style::new()
            .width(240.0)
            .height(100.0)
            .corner_radius(50.0)
            .background(bg),
        mat,
    );

    let hexagon = shape_with_material(
        Style::new()
            .size(130.0, 130.0)
            .shape(Shape::hexagon())
            .background(bg),
        mat,
    );

    let row1 = hstack([circle, wide_pill, hexagon])
        .gap(20.0)
        .center()
        .build();

    // Row 2: Smaller varied shapes
    let star = shape_with_material(
        Style::new()
            .size(100.0, 100.0)
            .shape(Shape::star(5, 0.42))
            .background(bg),
        mat,
    );

    let rounded_rect = shape_with_material(
        Style::new()
            .width(160.0)
            .height(100.0)
            .corner_radius(16.0)
            .background(bg),
        mat,
    );

    let tall_pill = shape_with_material(
        Style::new()
            .width(64.0)
            .height(120.0)
            .corner_radius(32.0)
            .background(bg),
        mat,
    );

    let triangle = shape_with_material(
        Style::new()
            .size(110.0, 100.0)
            .shape(Shape::triangle(TriangleDirection::Up))
            .background(bg),
        mat,
    );

    let small_circle = shape_with_material(
        Style::new()
            .size(72.0, 72.0)
            .ellipse()
            .background(bg),
        mat,
    );

    let row2 = hstack([star, rounded_rect, tall_pill, triangle, small_circle])
        .gap(16.0)
        .center()
        .build();

    // Row 3: Small accent shapes
    let squircle = shape_with_material(
        Style::new()
            .size(56.0, 56.0)
            .corner_radius(14.0)
            .background(bg),
        mat,
    );

    let diamond = shape_with_material(
        Style::new()
            .size(60.0, 60.0)
            .corner_radius(4.0)
            .rotate_degrees(45.0)
            .background(bg),
        mat,
    );

    let wide_bar = shape_with_material(
        Style::new()
            .width(200.0)
            .height(40.0)
            .corner_radius(20.0)
            .background(bg),
        mat,
    );

    let star_small = shape_with_material(
        Style::new()
            .size(56.0, 56.0)
            .shape(Shape::star(6, 0.55))
            .background(bg),
        mat,
    );

    let sharp_rect = shape_with_material(
        Style::new()
            .width(80.0)
            .height(56.0)
            .corner_radii([0.0, 28.0, 0.0, 28.0])
            .background(bg),
        mat,
    );

    let row3 = hstack([squircle, diamond, wide_bar, star_small, sharp_rect])
        .gap(16.0)
        .center()
        .build();

    vstack([row1, row2, row3])
        .gap(20.0)
        .center()
        .build()
}

// =============================================================================
// Page layout
// =============================================================================

fn build_effect_page(page: usize, total: usize, entry: &EffectEntry, dark: bool) -> View {
    let text_primary = if dark {
        obsidian_palette::TEXT_PRIMARY
    } else {
        frosted_palette::TEXT_PRIMARY
    };
    let text_secondary = if dark {
        obsidian_palette::TEXT_SECONDARY
    } else {
        frosted_palette::TEXT_SECONDARY
    };

    let counter = format!("{} / {}", page + 1, total);

    let content = vstack([
        // Title
        label(&format!("{}  —  {}", entry.name, entry.description))
            .font_size(18.0)
            .color(text_primary)
            .build(),
        spacer().min(12.0).into(),
        // Shape grid
        build_shape_grid(entry, dark),
        spacer().min(12.0).into(),
        // Navigation hint
        label(&format!(
            "← →  {}   |   D: Theme   |   Mouse: Hover shapes",
            counter
        ))
        .font_size(12.0)
        .color(text_secondary)
        .build(),
    ])
    .gap(0.0)
    .padding(28.0)
    .center()
    .build();

    content
}

// =============================================================================
// Main
// =============================================================================

fn main() {
    let catalog = effect_catalog();
    let total = catalog.len();

    let dark_mode = Signal::new(true);
    let page = Signal::new(0usize);

    lumina_ui::app("Effects Showcase — Lumina UI")
        .size(900, 700)
        .min_size(700, 550)
        .shortcut(KeyCode::Escape, || std::process::exit(0))
        .shortcut(KeyCode::KeyQ, || std::process::exit(0))
        .shortcut(KeyCode::KeyD, {
            let dark_mode = dark_mode.clone();
            move || dark_mode.update(|d| *d = !*d)
        })
        .shortcut(KeyCode::ArrowRight, {
            let page = page.clone();
            move || {
                let cur = page.get();
                page.set(if cur + 1 < total { cur + 1 } else { 0 });
            }
        })
        .shortcut(KeyCode::ArrowLeft, {
            let page = page.clone();
            move || {
                let cur = page.get();
                page.set(if cur > 0 { cur - 1 } else { total - 1 });
            }
        })
        .build({
            let dark_mode = dark_mode.clone();
            let page = page.clone();

            move |_cx| {
                let dark = dark_mode.get();
                let cur_page = page.get();

                ThemeContext::set_current(if dark {
                    ThemeContext::from_color_scheme(ColorScheme::Dark)
                } else {
                    ThemeContext::from_color_scheme(ColorScheme::Light)
                });

                let entry = &catalog[cur_page];

                let (c1, c2) = if dark {
                    (Color::hex(0x06061a), Color::hex(0x2a1848))
                } else {
                    (Color::hex(0xf8f0ff), Color::hex(0xc8d8f0))
                };

                build_effect_page(cur_page, total, entry, dark)
                    .with_style(|s| s.fill().gradient(c1, c2).gradient_angle_degrees(135.0))
            }
        })
        .run();
}
