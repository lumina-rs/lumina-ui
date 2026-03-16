//! Effects Showcase — Material Effect Test Bench
//!
//! One large card at a time, arrow keys to page through each material preset
//! and compositor effect. Effects are cranked up for visibility so we can
//! verify each one actually renders.
//!
//! # Controls
//!
//! - **Left/Right** — Page through effects
//! - **D** — Toggle dark/light theme
//! - **Mouse** — Move over card for cursor-tracking effects
//! - **Q/Escape** — Quit

use lumina::ColorScheme;
use lumina_ui::prelude::*;

use winit::keyboard::KeyCode;

// =============================================================================
// Effect Definitions — cranked up for visibility
// =============================================================================

struct EffectEntry {
    name: &'static str,
    description: &'static str,
    material: Material,
    bg_dark: Color,
    bg_light: Color,
}

fn effect_catalog() -> Vec<EffectEntry> {
    vec![
        // --- Presets (original values from lumina) ---
        EffectEntry {
            name: "Holographic",
            description: "Preset: shimmer + chromatic aberration + fresnel",
            material: Material::holographic(),
            bg_dark: Color::hex(0x2e1a4a),
            bg_light: Color::hex(0xd8d0e8),
        },
        EffectEntry {
            name: "Energy Field",
            description: "Preset: shimmer + fresnel + dynamic lighting",
            material: Material::energy_field(),
            bg_dark: Color::hex(0x1a2e3a),
            bg_light: Color::hex(0xd0dce8),
        },
        EffectEntry {
            name: "Liquid Glass",
            description: "Preset: displacement (convex lens) + specular",
            material: Material::liquid_glass(),
            bg_dark: Color::hex(0x2a3a4e),
            bg_light: Color::hex(0xd0d8e0),
        },
        EffectEntry {
            name: "Machined Metal",
            description: "Preset: specular(0.25,32) + inset(0.3,6) + cursor light(0.15)",
            material: Material::machined_metal(),
            bg_dark: Color::hex(0x404858),
            bg_light: Color::hex(0xc8ccd4),
        },
        EffectEntry {
            name: "Chrome Bar",
            description: "Preset: backdrop blur(20) + specular(0.2,28) + inset(0.08,3)",
            material: Material::chrome_bar(),
            bg_dark: Color::hex(0x383848),
            bg_light: Color::hex(0xd4d4dc),
        },
        EffectEntry {
            name: "Recessed Display",
            description: "Preset: specular(0.15,24) + deep inset(0.4,12) + border",
            material: Material::recessed_display(),
            bg_dark: Color::hex(0x181820),
            bg_light: Color::hex(0xb8bcc4),
        },
        EffectEntry {
            name: "Touch Surface",
            description: "Preset: specular(0.2,20) + inset(0.15,10) + cursor light(0.4)",
            material: Material::touch_surface(),
            bg_dark: Color::hex(0x30384a),
            bg_light: Color::hex(0xc4ccd8),
        },
        EffectEntry {
            name: "Modal Panel",
            description: "Preset: backdrop blur(40) + specular(0.15,24) + inset(0.2,16) + border",
            material: Material::modal_panel(),
            bg_dark: Color::hex(0x282838),
            bg_light: Color::hex(0xc8c8d4),
        },
        // --- Individual effects cranked up ---
        EffectEntry {
            name: "Specular Only",
            description: "specular(0.8, 12.0) — big glossy highlight",
            material: Material::new().specular(0.8, 12.0),
            bg_dark: Color::hex(0x3a3a5a),
            bg_light: Color::hex(0xc0c0d8),
        },
        EffectEntry {
            name: "Fresnel Only",
            description: "fresnel(0.8) — bright edge glow",
            material: Material::new().fresnel(0.8),
            bg_dark: Color::hex(0x2a2a4a),
            bg_light: Color::hex(0xc8c8e0),
        },
        EffectEntry {
            name: "Shimmer",
            description: "surface_effect(Shimmer, 0.3) — animated shimmer",
            material: Material::new().surface_effect(SurfaceEffect::Shimmer, 0.3),
            bg_dark: Color::hex(0x2e2e4e),
            bg_light: Color::hex(0xd0d0e4),
        },
        EffectEntry {
            name: "Pulse",
            description: "surface_effect(Pulse, 0.2) — animated pulse",
            material: Material::new().surface_effect(SurfaceEffect::Pulse, 0.2),
            bg_dark: Color::hex(0x2a3040),
            bg_light: Color::hex(0xd0d4dc),
        },
        EffectEntry {
            name: "Cursor Light",
            description: "dynamic_lighting(Cursor, 0.8) — move mouse over card",
            material: Material::new().dynamic_lighting(LightingMode::Cursor, 0.8),
            bg_dark: Color::hex(0x303050),
            bg_light: Color::hex(0xc8c8e0),
        },
        EffectEntry {
            name: "Animated Light",
            description: "dynamic_lighting(Animated, 0.6) — auto-moving light",
            material: Material::new().dynamic_lighting(LightingMode::Animated, 0.6),
            bg_dark: Color::hex(0x2a2a48),
            bg_light: Color::hex(0xccccdc),
        },
        EffectEntry {
            name: "Inset Shadow",
            description: "inset(0.7, 20.0) — deep inner shadow",
            material: Material::new().inset(0.7, 20.0),
            bg_dark: Color::hex(0x404060),
            bg_light: Color::hex(0xc0c0d4),
        },
        EffectEntry {
            name: "Displacement (Lens)",
            description: "displacement(ConvexLens, 0.5, 1.5) — UV distortion",
            material: Material::new().displacement(DisplacementShape::ConvexLens, 0.5, 0.3, 1.5),
            bg_dark: Color::hex(0x2e3848),
            bg_light: Color::hex(0xd0d8e0),
        },
        EffectEntry {
            name: "Border + Shadow",
            description: "border(3, cyan) + shadow(30, blue, offset) — basic compositor",
            material: Material::new()
                .border(3.0, Color::hex(0x00CCFF))
                .shadow(30.0, Color::hex(0x0066FF).with_alpha(0.8), [0.0, 4.0]),
            bg_dark: Color::hex(0x1a1a30),
            bg_light: Color::hex(0xe0e0f0),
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
            bg_dark: Color::hex(0x2a2a4a),
            bg_light: Color::hex(0xc8c8e0),
        },
    ]
}

// =============================================================================
// UI Construction
// =============================================================================

fn build_effect_page(page: usize, total: usize, entry: &EffectEntry, dark_mode: bool) -> View {
    let text_primary = if dark_mode {
        obsidian_palette::TEXT_PRIMARY
    } else {
        frosted_palette::TEXT_PRIMARY
    };
    let text_secondary = if dark_mode {
        obsidian_palette::TEXT_SECONDARY
    } else {
        frosted_palette::TEXT_SECONDARY
    };

    let bg = if dark_mode { entry.bg_dark } else { entry.bg_light };
    let card_text = if dark_mode { Color::WHITE } else { text_primary };

    let card = View::new()
        .style(
            Style::new()
                .width(700.0)
                .height(400.0)
                .corner_radius(20.0)
                .background(bg)
                .center()
                .with_material(entry.material.clone()),
        )
        .text(entry.name)
        .font_size(28.0)
        .text_color(card_text)
        .text_centered();

    let counter = format!("{} / {}", page + 1, total);

    vstack([
        // Title
        label(&format!("Effect: {}", entry.name))
            .font_size(24.0)
            .color(text_primary)
            .build(),
        // Description
        label(entry.description)
            .font_size(14.0)
            .color(text_secondary)
            .build(),
        spacer().min(16.0).into(),
        // The big card
        card,
        spacer().min(16.0).into(),
        // Navigation
        label(&format!(
            "← →  Page {}   |   D: Theme   |   Mouse: Hover card",
            counter
        ))
        .font_size(12.0)
        .color(text_secondary)
        .build(),
    ])
    .gap(4.0)
    .padding(32.0)
    .build()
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
        .min_size(600, 400)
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

                // Background gradient
                let (c1, c2) = if dark {
                    (Color::hex(0x0a0a1a), Color::hex(0x1a1a3e))
                } else {
                    (Color::hex(0xf0f0ff), Color::hex(0xe0e0f8))
                };

                build_effect_page(cur_page, total, entry, dark)
                    .with_style(|s| s.gradient(c1, c2).gradient_angle_degrees(135.0))
            }
        })
        .run();
}
