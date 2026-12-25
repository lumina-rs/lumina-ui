//! Scene function for `examples/effects_showcase.rs`.

use lumina::{
    AlignItems, Color, Key, Material, Modifier, Radius, Shape, Shortcut, Signal, Style,
    TriangleDirection, View,
};

use crate::WidgetIcons;
use crate::layout::{hstack, label, spacer, vstack};
use crate::theme::Space;
use crate::widgets::{ButtonVariant, button};

// =============================================================================
// Effect Definitions
// =============================================================================

/// A single effect entry in the showcase catalog.
pub struct EffectEntry {
    /// Human-readable name.
    pub name: &'static str,
    /// One-line description.
    pub description: &'static str,
    /// The material to apply to shapes.
    pub material: Material,
    /// Accent color for shape backgrounds.
    pub accent: Color,
    /// True for effects that need to see through the shape (glass, fresnel).
    pub see_through: bool,
}

/// Returns the full catalog of material effects.
pub fn effect_catalog() -> Vec<EffectEntry> {
    vec![
        EffectEntry {
            name: "Holographic",
            description: "Iridescent shimmer with chromatic dispersion and edge glow",
            material: Material::holographic(),
            accent: Color::hex(0x7c5cbf),
            see_through: true,
        },
        EffectEntry {
            name: "Energy Field",
            description: "Animated shimmer, luminous rim glow, and cursor lighting",
            material: Material::energy_field(),
            accent: Color::hex(0x3a8ec4),
            see_through: true,
        },
        EffectEntry {
            name: "Refractive Glass Lens",
            description: "Convex optical refraction paired with glossy specular light",
            material: Material::glass_lens(),
            accent: Color::hex(0x4a7a9e),
            see_through: true,
        },
        EffectEntry {
            name: "Machined Metal",
            description: "Brushed metallic highlight, subtle inset bevel, and cursor reflection",
            material: Material::machined_metal(),
            accent: Color::hex(0x6a7080),
            see_through: false,
        },
        EffectEntry {
            name: "Chrome Bar",
            description: "Frosted backdrop blur layered with crisp specular edge shine",
            material: Material::chrome_bar(),
            accent: Color::hex(0x5a5a70),
            see_through: true,
        },
        EffectEntry {
            name: "Recessed Display",
            description: "Deep inner bevel shadow with subtle surface sheen and border",
            material: Material::recessed_display(),
            accent: Color::hex(0x383848),
            see_through: false,
        },
        EffectEntry {
            name: "Touch Surface",
            description: "Soft inset depth combined with responsive cursor highlight",
            material: Material::touch_surface(),
            accent: Color::hex(0x4a5470),
            see_through: false,
        },
        EffectEntry {
            name: "Modal Panel",
            description: "Wide frosted backdrop blur with soft inner elevation highlight",
            material: Material::modal_panel(),
            accent: Color::hex(0x4a4a60),
            see_through: true,
        },
        EffectEntry {
            name: "Specular",
            description: "Tight glossy surface highlight",
            material: Material::new().specular(0.8, 12.0),
            accent: Color::hex(0x5a5a80),
            see_through: false,
        },
        EffectEntry {
            name: "Fresnel",
            description: "Luminous grazing-angle edge glow",
            material: Material::new().fresnel(0.8),
            accent: Color::hex(0x4a4a70),
            see_through: true,
        },
        EffectEntry {
            name: "Shimmer",
            description: "Continuous sweeping surface shimmer",
            material: Material::new().surface_effect(lumina::SurfaceEffect::Shimmer, 0.3),
            accent: Color::hex(0x4e4e70),
            see_through: false,
        },
        EffectEntry {
            name: "Pulse",
            description: "Gentle breathing surface glow",
            material: Material::new().surface_effect(lumina::SurfaceEffect::Pulse, 0.2),
            accent: Color::hex(0x405060),
            see_through: false,
        },
        EffectEntry {
            name: "Cursor Light",
            description: "Directional spotlight tracking pointer movement",
            material: Material::new().dynamic_lighting(lumina::LightingMode::Cursor, 0.8),
            accent: Color::hex(0x505070),
            see_through: false,
        },
        EffectEntry {
            name: "Animated Light",
            description: "Orbiting highlight across every shape contour",
            material: Material::new().dynamic_lighting(lumina::LightingMode::Animated, 0.6),
            accent: Color::hex(0x4a4a68),
            see_through: false,
        },
        EffectEntry {
            name: "Bevel",
            description: "Directional raised edge shading",
            material: Material::new().bevel(0.7, 20.0),
            accent: Color::hex(0x606080),
            see_through: false,
        },
        EffectEntry {
            name: "Border + Shadow",
            description: "Crisp luminous cyan rim paired with soft ambient drop shadow",
            material: Material::new().border(3.0, Color::hex(0x00CCFF)).shadow(
                30.0,
                Color::hex(0x0066FF).with_alpha(0.8),
                [0.0, 4.0],
            ),
            accent: Color::hex(0x2a3050),
            see_through: true,
        },
        EffectEntry {
            name: "Combined Effects",
            description: "Specular sheen, edge glow, shimmer, cursor light, and subtle bevel",
            material: Material::new()
                .specular(0.6, 16.0)
                .fresnel(0.5)
                .surface_effect(lumina::SurfaceEffect::Shimmer, 0.2)
                .dynamic_lighting(lumina::LightingMode::Cursor, 0.6)
                .bevel(0.3, 8.0),
            accent: Color::hex(0x4a4a6a),
            see_through: false,
        },
    ]
}

// =============================================================================
// Shape grid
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
        Style::new().size(140.0, 140.0).ellipse().background(bg),
        mat,
    );
    let wide_pill = shape_with_material(
        Style::new()
            .width(240.0)
            .height(100.0)
            .corner_radius(Radius::Px(50.0))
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
        .gap(Space::Xl)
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
            .corner_radius(Radius::Px(16.0))
            .background(bg),
        mat,
    );
    let tall_pill = shape_with_material(
        Style::new()
            .width(64.0)
            .height(120.0)
            .corner_radius(Radius::Px(32.0))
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
    let small_circle =
        shape_with_material(Style::new().size(72.0, 72.0).ellipse().background(bg), mat);
    let row2 = hstack([star, rounded_rect, tall_pill, triangle, small_circle])
        .gap(Space::Lg)
        .center()
        .build();

    // Row 3: Small accent shapes
    let squircle = shape_with_material(
        Style::new()
            .size(56.0, 56.0)
            .corner_radius(Radius::Px(14.0))
            .background(bg),
        mat,
    );
    let diamond = shape_with_material(
        Style::new()
            .size(60.0, 60.0)
            .corner_radius(Radius::Px(4.0))
            .rotate_degrees(45.0)
            .background(bg),
        mat,
    );
    let wide_bar = shape_with_material(
        Style::new()
            .width(200.0)
            .height(40.0)
            .corner_radius(Radius::Px(20.0))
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
            .corner_radii([
                Radius::Px(0.0),
                Radius::Px(28.0),
                Radius::Px(0.0),
                Radius::Px(28.0),
            ])
            .background(bg),
        mat,
    );
    let row3 = hstack([squircle, diamond, wide_bar, star_small, sharp_rect])
        .gap(Space::Lg)
        .center()
        .build();

    vstack([row1, row2, row3]).gap(Space::Xl).center().build()
}

// =============================================================================
// Scene
// =============================================================================

/// Builds a single page of the effects showcase with interactive pagination
/// and theme controls bound to `page`.
pub fn scene_interactive(dark: bool, page_sig: &Signal<usize>) -> View {
    let catalog = effect_catalog();
    let total = catalog.len();
    let page = page_sig.get().min(total.saturating_sub(1));
    let entry = &catalog[page];

    let counter = format!("{} of {}", page + 1, total);
    let theme_key = Shortcut::new(Modifier::Primary, Key::D).display();
    let theme_btn_label = if dark { "Light theme" } else { "Dark theme" };

    let prev_btn = button("Previous")
        .variant(ButtonVariant::Secondary)
        .icon(WidgetIcons::pick_or(|i| i.chevron_left, '<'))
        .build()
        .on_click({
            let page_sig = page_sig.clone();
            move || {
                let cur = page_sig.get_untracked();
                page_sig.set(if cur > 0 { cur - 1 } else { total - 1 });
            }
        });

    let next_btn = button("Next")
        .variant(ButtonVariant::Secondary)
        .icon(WidgetIcons::pick_or(|i| i.chevron_right, '>'))
        .build()
        .on_click({
            let page_sig = page_sig.clone();
            move || {
                let cur = page_sig.get_untracked();
                page_sig.set(if cur + 1 < total { cur + 1 } else { 0 });
            }
        });

    let theme_btn = button(theme_btn_label)
        .variant(ButtonVariant::Secondary)
        .icon(WidgetIcons::pick_or(|i| i.palette, '*'))
        .build()
        .on_click(crate::toggle_color_scheme);

    let controls = hstack([
        prev_btn,
        label(counter).caption().build(),
        next_btn,
        spacer().build(),
        theme_btn,
    ])
    .gap(Space::Md)
    .align(AlignItems::Center)
    .build()
    .with_style(|s| s.width_percent(100.0));

    let content = vstack([
        vstack([
            label(entry.name).heading().into(),
            label(entry.description).caption().into(),
        ])
        .gap(Space::Xs)
        .center()
        .build(),
        build_shape_grid(entry, dark),
        controls,
        label(format!(
            "Left/Right: Browse effects  ·  {theme_key}: Toggle theme  ·  Mouse: Hover shapes  ·  Q/Esc: Quit"
        ))
        .caption()
        .into(),
    ])
    .gap(Space::Lg)
    .padding(Space::Xxl)
    .center()
    .build();

    let (c1, c2) = if dark {
        (Color::hex(0x06061a), Color::hex(0x2a1848))
    } else {
        (Color::hex(0xf8f0ff), Color::hex(0xc8d8f0))
    };

    content.with_style(|s| s.gradient(c1, c2).gradient_angle_degrees(135.0))
}

/// Builds a single page of the effects showcase (smoke-test convenience wrapper).
pub fn scene(dark: bool, page: usize) -> View {
    scene_interactive(dark, &Signal::new(page))
}
