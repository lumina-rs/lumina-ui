//! Inspector pane.
//!
//! Tabbed property editor for the selected element. Four tabs: Transform
//! (position/size/rotation/shape, plus the Shape Styling group for
//! lenses), Composite (backdrop blur + color composition, plus the Noise
//! / Adaptive Vibrancy / Advanced groups), Displacement (UV refraction),
//! and Lighting (specular/fresnel/light position/bevel, plus the Surface
//! Effect group). The five late-plan categories ship as
//! collapsed-by-default [`disclosure_group`]s inside these tabs rather
//! than as five more tabs — the tab bar is full at four labels, and the
//! plan's own rule is "collapsed groups keep the default inspector short
//! while leaving every knob one click away."
//!
//! # Data flow
//!
//! `LensSpec::material` is `Signal<Material>` — authoritative for what the
//! canvas renders. Inspector widgets read backdrop fields via
//! [`BackdropConfig::from_material`] each rebuild and write back via
//! [`update_backdrop`], which rehydrates the config, mutates one field,
//! and re-applies it through `Material::backdrop_blur`. Non-backdrop
//! fields (specular, inset, shadow, border) are preserved because
//! `backdrop_blur` only touches its own subset of the underlying
//! `QuadMaterial`.
//!
//! # NumberInputState lifecycle
//!
//! Transform's X/Y/W/H/corner-radius fields bind directly to persistent
//! [`NumberInputState`]s on [`Transform`]. Derived numeric fields (rotation
//! in degrees, Composite/Displacement `BackdropConfig` fields, and Lighting
//! `Material` fields) look up persistent [`NumberInputState`]s in
//! [`WorkshopState::inspector_numbers`] keyed by field ID, syncing from the
//! underlying signal only when not actively editing. Switching elements or
//! clicking a preset clears the map so stale edit state never leaks across
//! elements.

use std::f32::consts::PI;

use lumina::{
    AdaptiveVibrancyConfig, BackdropConfig, BlurAlgorithm, Color, DisplacementShape, LightingMode,
    Radius, Signal, Style, SurfaceEffect, VibrancyBlendMode, View, backend::materials::Material,
};
use lumina::{ColorScheme, GlassVariant};

use crate::layout::{hstack, label, section, spacer, vstack};
use crate::theme::{Space, TextTier, ThemeContext};
use crate::widgets::{
    ColorSwatchState, IconSource, NumberInputState, color_swatch, disclosure_group, icon_button,
    number_input, scroll_view, select, tabs,
};

use super::shape_labels;
use super::state::{Element, ElementId, LensShape, LensSpec, Transform, WorkshopState};

/// Builds the inspector pane. Widgets pick up SVG chrome icons from the
/// ambient [`ThemeContext`] — the app installs them via
/// `ThemeContext::set_current(...)` in `on_setup` — so no icons parameter
/// is threaded here.
pub fn inspector(state: &WorkshopState) -> View {
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();

    let selected = state.selected.get();
    let elements = state.elements.get();
    let selected_element = selected.and_then(|id| find_element(&elements, id));

    // Reseed the persistent picker HSV signals when the selected element
    // changes. Reseeding every rebuild would round-trip the just-written
    // color through `Hsv::from_color` mid-drag, which is lossy at `s=0`
    // (gray, hue undefined) and would snap the picker indicator. Once per
    // selection is enough — within a single element, the user's hue choice
    // survives drags because the picker writes Hsv → Color, never Color
    // → Hsv during the gesture.
    if let Some(element) = selected_element.as_ref() {
        reseed_color_pickers_if_changed(state, element);
    }

    let body = match selected_element {
        Some(element) => element_inspector(&element, state),
        None => empty_inspector(state),
    };

    // The outer View owns the pane's surface paint + padding; `scroll_view`
    // fills the pane height automatically because `inspector_scroll` has no
    // fixed viewport height.
    let scrollable = scroll_view(body)
        .controller(&state.inspector_scroll)
        .build();

    View::new()
        .style(
            Style::new()
                .fill()
                .column()
                .background(colors.surface)
                .padding(Space::Lg),
        )
        .child(scrollable)
}

fn empty_inspector(state: &WorkshopState) -> View {
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();
    vstack([
        header_row(
            label("Inspector").heading().color(colors.text).build(),
            state,
        ),
        label("Select an element to edit its properties.")
            .caption()
            .build(),
    ])
    .gap(Space::Sm)
    .build()
}

/// Header line shared by both inspector states: the title on the left, the
/// minify button pushed to the pane's right edge.
fn header_row(title: View, state: &WorkshopState) -> View {
    let minified = state.inspector_minified.clone();
    let minify = icon_button(IconSource::glyph('»'), "Minify inspector")
        .size(14.0)
        .build()
        .on_click(move || minified.set(true));
    hstack([title, spacer().build(), minify]).build()
}

fn element_inspector(element: &Element, state: &WorkshopState) -> View {
    let theme = ThemeContext::current_theme();

    let mut header_block = vec![header_row(
        label(element_header(element))
            .heading()
            .color(theme.colors().text)
            .build(),
        state,
    )];
    if let Element::Lens(lens) = element {
        header_block.push(preset_rows(lens, state));
    }
    let header = vstack(header_block).gap(Space::Md).build();

    let tab_bar = tabs(
        &["Transform", "Composite", "Displacement", "Lighting"],
        &state.active_tab,
    )
    .build();

    let body = match state.active_tab.get() {
        1 => match element {
            Element::Lens(lens) => composite_tab(lens, state),
            Element::Decoration(_) => decorations_no_glass("Composite"),
        },
        2 => match element {
            Element::Lens(lens) => displacement_tab(lens, state),
            Element::Decoration(_) => decorations_no_glass("Displacement"),
        },
        3 => match element {
            Element::Lens(lens) => lighting_tab(lens, state),
            Element::Decoration(_) => decorations_no_glass("Lighting"),
        },
        _ => match element {
            // Lenses get the Shape Styling group (mask smoothing, border,
            // shadow — Material chrome) under the shared transform fields.
            Element::Lens(lens) => vstack([
                transform_tab(element.transform(), state),
                shape_styling_group(lens, state),
            ])
            .gap(Space::Lg)
            .build(),
            Element::Decoration(_) => transform_tab(element.transform(), state),
        },
    };

    vstack([header, tab_bar, body]).gap(Space::Lg).build()
}

fn element_header(element: &Element) -> String {
    let id = element.id().0;
    match element {
        Element::Lens(_) => format!("Lens #{id}"),
        Element::Decoration(_) => format!("Decoration #{id}"),
    }
}

/// Floating pill shown instead of the inspector while it is minified:
/// names the current selection and hosts the expand button. Absolutely
/// positioned in the window's top-right corner, over the full-width
/// canvas; selection state keeps updating underneath, so the name tracks
/// clicks even while minified.
pub(super) fn minified_pill(state: &WorkshopState) -> View {
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();
    let spacing = theme.spacing();

    let name = state
        .selected
        .get()
        .and_then(|id| find_element(&state.elements.get(), id))
        .map(|el| element_header(&el))
        .unwrap_or_else(|| "No selection".to_string());

    let minified = state.inspector_minified.clone();
    let expand = icon_button(IconSource::glyph('«'), "Expand inspector")
        .size(14.0)
        .build()
        .on_click(move || minified.set(false));

    View::new()
        .style(
            Style::new()
                .absolute()
                .right(spacing.md)
                .top(spacing.md)
                .row()
                .center()
                .gap(Space::Sm)
                .background(colors.surface)
                .border(1.0, colors.border)
                .corner_radius(Radius::Md)
                .padding(Space::Sm),
        )
        .child(
            label(name)
                .tier(TextTier::Callout)
                .color(colors.text)
                .build(),
        )
        .child(expand)
}

fn decorations_no_glass(tab_name: &str) -> View {
    label(format!(
        "{tab_name} applies to lens elements only. Decorations render as solid or gradient fills."
    ))
    .caption()
    .build()
}

// =============================================================================
// Transform tab
// =============================================================================

/// Transform section: position, size, corner radius, rotation (in degrees),
/// and shape.
fn transform_tab(transform: &Transform, state: &WorkshopState) -> View {
    let position_row = number_row("Position", [("X", &transform.x), ("Y", &transform.y)]);
    let size_row = number_row("Size", [("W", &transform.w), ("H", &transform.h)]);
    let radius_row = vstack([
        caption("Corner radius"),
        scalar_number_input(&transform.corner_radius, "corner-radius", 0.0, 500.0, 1),
    ])
    .gap(Space::Xs)
    .build();
    let rotation_row = vstack([
        caption("Rotation (deg)"),
        rotation_input(state, &transform.angle),
    ])
    .gap(Space::Xs)
    .build();
    let shape_row = vstack([
        caption("Shape"),
        shape_select(&transform.shape, &state.inspector_shape_open),
    ])
    .gap(Space::Xs)
    .build();

    vstack([
        section("Transform").build(),
        position_row,
        size_row,
        radius_row,
        rotation_row,
        shape_row,
    ])
    .gap(Space::Md)
    .build()
}

/// Two number inputs side by side, each with its own caption — the standard
/// shape for (x, y) / (w, h) pairs.
fn number_row(section_label: &str, fields: [(&str, &NumberInputState); 2]) -> View {
    let [(a_label, a_state), (b_label, b_state)] = fields;
    let a = vstack([
        caption(a_label),
        scalar_number_input(a_state, a_label, f32::NEG_INFINITY, f32::INFINITY, 1),
    ])
    .gap(Space::Xs)
    .build();
    let b = vstack([
        caption(b_label),
        scalar_number_input(b_state, b_label, f32::NEG_INFINITY, f32::INFINITY, 1),
    ])
    .gap(Space::Xs)
    .build();

    vstack([
        caption(section_label),
        hstack([a, b]).gap(Space::Sm).build(),
    ])
    .gap(Space::Xs)
    .build()
}

/// Shared configuration for Transform number inputs: compact width,
/// configurable precision. Stepper chevrons pick up SVG icons from the
/// ambient theme. Key is stable across rebuilds so pointer capture on the
/// steppers persists mid-click.
fn scalar_number_input(
    state: &NumberInputState,
    label: &str,
    min: f32,
    max: f32,
    precision: usize,
) -> View {
    number_input(state)
        .key(format!("tx-{}-{:p}", label, state))
        .range(min, max)
        .precision(precision)
        .width(FIELD_WIDTH)
        .scroll_to_step(true)
        .build()
}

/// Rotation input shown in degrees with radian storage underneath.
///
/// Uses a persistent [`NumberInputState`] in [`WorkshopState::inspector_numbers`]
/// so keyboard typing survives the rebuilds triggered by entering edit mode.
fn rotation_input(state: &WorkshopState, angle_rad: &Signal<f32>) -> View {
    let degrees_state = state.inspector_number("tx-rot", rad_to_deg(angle_rad.get()));
    let angle = angle_rad.clone();
    number_input(&degrees_state)
        .key("tx-rot")
        .range(-360.0, 360.0)
        .precision(1)
        .width(FIELD_WIDTH)
        .scroll_to_step(true)
        .on_change(move |deg| angle.set(deg_to_rad(deg)))
        .build()
}

/// Select between Rect and Ellipse. Written as a small wrapper so it can
/// grow (Polygon, etc.) without churning the Transform layout.
fn shape_select(shape: &Signal<LensShape>, open: &Signal<bool>) -> View {
    const OPTIONS: &[&str] = &["Rect", "Ellipse"];
    let current_idx = match shape.get() {
        LensShape::Rect => 0,
        LensShape::Ellipse => 1,
    };
    let selected_idx = Signal::new(Some(current_idx));

    let shape_write = shape.clone();
    select(OPTIONS, &selected_idx, open)
        .on_change(move |idx, _label| {
            let new_shape = if idx == 1 {
                LensShape::Ellipse
            } else {
                LensShape::Rect
            };
            if shape_write.get_untracked() != new_shape {
                shape_write.set(new_shape);
            }
        })
        .build()
}

// =============================================================================
// Composite tab
// =============================================================================

/// Backdrop blur + color composition controls. All fields mutate the
/// shared `Signal<Material>` via [`update_backdrop`], which round-trips
/// the BackdropConfig through `from_material` + `backdrop_blur`.
fn composite_tab(lens: &LensSpec, state: &WorkshopState) -> View {
    let cfg = read_backdrop(&lens.material);
    let mat = &lens.material;

    // Each field's `step` sized to cover its range in ~20–50 stepper clicks.
    // A default step of 1.0 clamps normalized fields (capture scale,
    // vibrancy, brightness, effect strength) to an endpoint on a single
    // button press.
    let blur = backdrop_f32_field(
        state,
        "Blur radius",
        &cfg,
        mat,
        0.0,
        100.0,
        1.0,
        1,
        |c| c.blur_radius,
        |c, v| c.blur_radius = v,
    );
    let capture_scale = backdrop_f32_field(
        state,
        "Capture scale",
        &cfg,
        mat,
        0.125,
        1.0,
        0.125,
        3,
        |c| c.capture_scale,
        |c, v| c.capture_scale = v,
    );
    let algorithm_row = vstack([
        caption("Blur algorithm"),
        algorithm_select(&cfg, mat, &state.inspector_algorithm_open),
    ])
    .gap(Space::Xs)
    .build();
    let vibrancy = backdrop_f32_field(
        state,
        "Vibrancy",
        &cfg,
        mat,
        0.0,
        2.0,
        0.05,
        2,
        |c| c.vibrancy,
        |c, v| c.vibrancy = v,
    );
    let brightness = backdrop_f32_field(
        state,
        "Brightness",
        &cfg,
        mat,
        -1.0,
        1.0,
        0.05,
        2,
        |c| c.brightness,
        |c, v| c.brightness = v,
    );

    let effect_strength = backdrop_f32_field(
        state,
        "Effect strength",
        &cfg,
        mat,
        0.0,
        1.0,
        0.05,
        2,
        |c| c.effect_strength,
        |c, v| c.effect_strength = v,
    );
    let glass_fill = backdrop_color_field(
        "Glass fill",
        "Semi-opaque base blended over blur before processing.",
        "composite-glass-fill-swatch",
        mat,
        &state.inspector_glass_fill,
        |c, v| c.glass_fill_color = v,
    );
    let tint = backdrop_color_field(
        "Tint (overlay)",
        "Colour laid over the finished blur. Its alpha is the overlay's opacity.",
        "composite-tint-swatch",
        mat,
        &state.inspector_tint,
        |c, v| c.tint = v,
    );

    vstack([
        section("Composite").build(),
        blur,
        capture_scale,
        algorithm_row,
        vibrancy,
        brightness,
        effect_strength,
        glass_fill,
        tint,
        rim_group(lens, state),
        noise_group(lens, state),
        adaptive_vibrancy_group(lens, state),
        advanced_group(lens, state),
    ])
    .gap(Space::Md)
    .build()
}

/// Dropdown for the three `BlurAlgorithm` variants. Kawase = 0, Gaussian = 1,
/// DualFilter = 2 — the `#[repr(u32)]` discriminants pin the order so the
/// index here is the same as the one encoded into QuadMaterial.
fn algorithm_select(cfg: &BackdropConfig, sig: &Signal<Material>, open: &Signal<bool>) -> View {
    const LABELS: &[&str] = &["Kawase (fast)", "Gaussian (quality)", "Dual-filter (wide)"];
    let current = match cfg.algorithm {
        BlurAlgorithm::Kawase => 0,
        BlurAlgorithm::Gaussian => 1,
        BlurAlgorithm::DualFilter => 2,
    };
    let selected_idx = Signal::new(Some(current));

    let sig = sig.clone();
    select(LABELS, &selected_idx, open)
        .on_change(move |idx, _label| {
            let algo = match idx {
                1 => BlurAlgorithm::Gaussian,
                2 => BlurAlgorithm::DualFilter,
                _ => BlurAlgorithm::Kawase,
            };
            update_backdrop(&sig, |c| c.algorithm = algo);
        })
        .build()
}

// =============================================================================
// Displacement tab
// =============================================================================

/// UV displacement — the lens refraction knobs. Shape chooses which
/// displacement math the shader runs; strength / edge / ior take on
/// shape-dependent meanings per the table in `shape_labels.rs`.
fn displacement_tab(lens: &LensSpec, state: &WorkshopState) -> View {
    let cfg = read_backdrop(&lens.material);
    let mat = &lens.material;
    let shape = shape_labels::from_index(cfg.displacement_shape as usize);

    let shape_row = vstack([
        caption("Shape"),
        displacement_shape_select(shape, mat, &state.inspector_displacement_shape_open),
    ])
    .gap(Space::Xs)
    .build();

    let corner_smoothing_row = backdrop_f32_field(
        state,
        "Corner smoothing (SDF)",
        &cfg,
        mat,
        0.0,
        1.0,
        0.05,
        2,
        |c| c.corner_smoothing,
        |c, v| c.corner_smoothing = v,
    );

    let shape_specific = if shape_labels::is_edge_band(shape) {
        let pull = backdrop_f32_field(
            state,
            "Pull at edge (px)",
            &cfg,
            mat,
            0.0,
            100.0,
            1.0,
            1,
            |c| c.displacement_edge_pull,
            |c, v| c.displacement_edge_pull = v,
        );
        let width = backdrop_f32_field(
            state,
            "Band width (px)",
            &cfg,
            mat,
            0.5,
            30.0,
            0.25,
            2,
            |c| c.displacement_edge_width,
            |c, v| c.displacement_edge_width = v,
        );
        vstack([pull, width]).gap(Space::Md).build()
    } else if shape_labels::displacement_visible(shape) {
        let strength = backdrop_f32_field(
            state,
            shape_labels::strength_label(shape),
            &cfg,
            mat,
            strength_min(shape),
            strength_max(shape),
            strength_step(shape),
            3,
            |c| c.displacement_strength,
            |c, v| c.displacement_strength = v,
        );
        let ior = backdrop_f32_field(
            state,
            shape_labels::ior_label(shape),
            &cfg,
            mat,
            ior_min(shape),
            ior_max(shape),
            ior_step(shape),
            3,
            |c| c.displacement_ior,
            |c, v| c.displacement_ior = v,
        );
        let edge = if shape_labels::edge_enabled(shape) {
            backdrop_f32_field(
                state,
                "Edge refraction",
                &cfg,
                mat,
                0.0,
                1.0,
                0.02,
                3,
                |c| c.displacement_edge_strength,
                |c, v| c.displacement_edge_strength = v,
            )
        } else {
            disabled_note("Edge refraction", "Only applies to lens shapes.")
        };
        vstack([strength, ior, edge]).gap(Space::Md).build()
    } else {
        label("No displacement — pick a shape above to enable refraction.")
            .caption()
            .build()
    };

    vstack([
        section("Displacement").build(),
        shape_row,
        corner_smoothing_row,
        shape_specific,
    ])
    .gap(Space::Md)
    .build()
}

fn displacement_shape_select(
    current: DisplacementShape,
    sig: &Signal<Material>,
    open: &Signal<bool>,
) -> View {
    let current_idx = shape_labels::to_index(current);
    let selected_idx = Signal::new(Some(current_idx));

    let sig = sig.clone();
    select(&shape_labels::ALL_LABELS, &selected_idx, open)
        .on_change(move |idx, _label| {
            let new_shape = shape_labels::from_index(idx);
            update_backdrop(&sig, |c| c.displacement_shape = new_shape as u32);
        })
        .build()
}

/// Rendered in place of the edge-refraction field when the active shape
/// ignores it (Ripple / HeatHaze / Swirl). Keeps the layout stable so
/// switching shapes doesn't shuffle the tab height.
fn disabled_note(title: &str, body: &str) -> View {
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();
    vstack([
        caption(title),
        label(body)
            .tier(TextTier::Caption)
            .color(colors.text_tertiary)
            .build(),
    ])
    .gap(Space::Xs)
    .build()
}

// Field ranges. Pulled out of the builder so the ranges are specified
// once per shape in one place — lookup-table style instead of inline
// magic numbers scattered through the builder.

fn strength_min(_shape: DisplacementShape) -> f32 {
    0.0
}

fn strength_max(shape: DisplacementShape) -> f32 {
    match shape {
        DisplacementShape::Swirl => 2.0,    // radians
        DisplacementShape::Ripple => 0.3,   // wave amplitude
        DisplacementShape::HeatHaze => 0.2, // distortion
        _ => 1.0,                           // lenses: 0..=1 magnification
    }
}

fn strength_step(shape: DisplacementShape) -> f32 {
    match shape {
        DisplacementShape::Swirl => 0.05,     // 40 clicks over 0..2
        DisplacementShape::Ripple => 0.01,    // 30 clicks over 0..0.3
        DisplacementShape::HeatHaze => 0.005, // 40 clicks over 0..0.2
        _ => 0.02,                            // 50 clicks over 0..1
    }
}

fn ior_min(shape: DisplacementShape) -> f32 {
    match shape {
        DisplacementShape::ConvexLens | DisplacementShape::ConcaveLens => 1.0,
        _ => 0.0,
    }
}

fn ior_max(shape: DisplacementShape) -> f32 {
    match shape {
        DisplacementShape::ConvexLens | DisplacementShape::ConcaveLens => 3.0,
        DisplacementShape::Ripple => 20.0,   // frequency
        DisplacementShape::HeatHaze => 10.0, // noise scale
        DisplacementShape::Swirl => 8.0,     // falloff exponent
        DisplacementShape::None | DisplacementShape::EdgeBand => 3.0,
    }
}

fn ior_step(shape: DisplacementShape) -> f32 {
    match shape {
        DisplacementShape::ConvexLens | DisplacementShape::ConcaveLens => 0.05, // 40 clicks over 1..3
        DisplacementShape::Ripple => 0.5,    // 40 clicks over 0..20
        DisplacementShape::HeatHaze => 0.25, // 40 clicks over 0..10
        DisplacementShape::Swirl => 0.2,     // 40 clicks over 0..8
        DisplacementShape::None | DisplacementShape::EdgeBand => 0.05,
    }
}

// =============================================================================
// Lighting tab
// =============================================================================

/// Surface lighting — the top-level `Material` knobs outside the backdrop
/// composite: specular highlight, fresnel rim, light position, dynamic
/// lighting mode, and the bevel edge shading. Unlike the Composite /
/// Displacement tabs these don't round-trip through `BackdropConfig`;
/// reads come from the built [`QuadMaterial`] and writes go through
/// `Material`'s own builder methods (see [`update_material`]).
fn lighting_tab(lens: &LensSpec, state: &WorkshopState) -> View {
    let quad = read_quad(&lens.material);
    let mat = &lens.material;

    let spec_intensity = lighting_f32_field(
        state,
        "Specular intensity",
        quad.specular_intensity,
        0.0,
        1.0,
        0.05,
        2,
        {
            let sig = mat.clone();
            move |v| {
                let power = read_quad(&sig).specular_power;
                update_material(&sig, |m| m.specular(v, power));
            }
        },
    );
    let spec_power = lighting_f32_field(
        state,
        "Specular power",
        quad.specular_power,
        1.0,
        64.0,
        1.0,
        0,
        {
            let sig = mat.clone();
            move |v| {
                let intensity = read_quad(&sig).specular_intensity;
                update_material(&sig, |m| m.specular(intensity, v));
            }
        },
    );
    let fresnel = lighting_f32_field(
        state,
        "Fresnel",
        quad.fresnel_intensity,
        0.0,
        2.0,
        0.05,
        2,
        {
            let sig = mat.clone();
            move |v| update_material(&sig, |m| m.fresnel(v))
        },
    );

    let light_position = light_position_field(state, &quad, mat);

    let mode_row = vstack([
        caption("Lighting mode"),
        lighting_mode_select(quad.lighting_mode, mat, &state.inspector_lighting_mode_open),
    ])
    .gap(Space::Xs)
    .build();

    let strength = if quad.lighting_mode == 0 {
        disabled_note(
            "Dynamic strength",
            "Only applies when the mode is Cursor-tracking or Animated.",
        )
    } else {
        lighting_f32_field(
            state,
            "Dynamic strength",
            quad.lighting_strength,
            0.0,
            1.0,
            0.05,
            2,
            {
                let sig = mat.clone();
                move |v| {
                    let mode = lighting_mode_from_u32(read_quad(&sig).lighting_mode);
                    update_material(&sig, |m| m.dynamic_lighting(mode, v));
                }
            },
        )
    };

    // `Material::bevel` resets the bevel colour to black on every call —
    // fine while the workshop doesn't expose bevel_color; revisit when it
    // does.
    let bevel_intensity = lighting_f32_field(
        state,
        "Bevel intensity",
        quad.bevel_intensity,
        0.0,
        1.0,
        0.05,
        2,
        {
            let sig = mat.clone();
            move |v| {
                let spread = read_quad(&sig).bevel_spread;
                update_material(&sig, |m| m.bevel(v, spread));
            }
        },
    );
    let bevel_spread = lighting_f32_field(
        state,
        "Bevel spread (px)",
        quad.bevel_spread,
        0.0,
        64.0,
        2.0,
        0,
        {
            let sig = mat.clone();
            move |v| {
                let intensity = read_quad(&sig).bevel_intensity;
                update_material(&sig, |m| m.bevel(intensity, v));
            }
        },
    );

    vstack([
        section("Lighting").build(),
        spec_intensity,
        spec_power,
        fresnel,
        light_position,
        mode_row,
        strength,
        bevel_intensity,
        bevel_spread,
        surface_effect_group(lens, state),
    ])
    .gap(Space::Md)
    .build()
}

/// Light position: an [`xy_pad`] for direct manipulation, with X/Y number
/// fields beside it for exact entry (the 1-to-99 rule — a pad alone can't
/// type 0.25). The pad's y range extends to −1 because the shipped glass
/// presets place the light *above* the panel (`light_position(0.5, -0.3)`).
///
/// The pad's signals are recreated each rebuild, seeded from the material
/// — safe because the pad writes absolute positions (no accumulated
/// state) and its pointer capture survives rebuilds via the stable key.
fn light_position_field(
    state: &WorkshopState,
    quad: &lumina::QuadMaterial,
    sig: &Signal<Material>,
) -> View {
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();

    let x = Signal::new(quad.light_position_x);
    let y = Signal::new(quad.light_position_y);

    let pad = crate::widgets::xy_pad(&x, &y)
        .key("lighting-light-pos")
        .range_x(0.0, 1.0)
        .range_y(-1.0, 1.0)
        .label("Light position")
        .on_change({
            let sig = sig.clone();
            move |px, py| update_material(&sig, |m| m.light_position(px, py))
        })
        .build();

    let x_field = lighting_f32_field(state, "X", quad.light_position_x, 0.0, 1.0, 0.05, 2, {
        let sig = sig.clone();
        move |v| {
            let cy = read_quad(&sig).light_position_y;
            update_material(&sig, |m| m.light_position(v, cy));
        }
    });
    let y_field = lighting_f32_field(state, "Y", quad.light_position_y, -1.0, 1.0, 0.05, 2, {
        let sig = sig.clone();
        move |v| {
            let cx = read_quad(&sig).light_position_x;
            update_material(&sig, |m| m.light_position(cx, v));
        }
    });

    vstack([
        caption("Light position"),
        label("Drives specular and fresnel. Y below 0 places the light above the panel.")
            .tier(TextTier::Caption)
            .color(colors.text_tertiary)
            .build(),
        hstack([pad, vstack([x_field, y_field]).gap(Space::Sm).build()])
            .gap(Space::Md)
            .build(),
    ])
    .gap(Space::Xs)
    .build()
}

/// Dropdown for the three `LightingMode` variants. Static = 0, Cursor = 1,
/// Animated = 2 — the `as u32` discriminants pin the order.
fn lighting_mode_select(mode: u32, sig: &Signal<Material>, open: &Signal<bool>) -> View {
    const LABELS: &[&str] = &["Static", "Cursor-tracking", "Animated"];
    let current = (mode as usize).min(LABELS.len() - 1);
    let selected_idx = Signal::new(Some(current));

    let sig = sig.clone();
    select(LABELS, &selected_idx, open)
        .on_change(move |idx, _label| {
            let mode = lighting_mode_from_u32(idx as u32);
            let strength = read_quad(&sig).lighting_strength;
            update_material(&sig, |m| m.dynamic_lighting(mode, strength));
        })
        .build()
}

fn lighting_mode_from_u32(mode: u32) -> LightingMode {
    match mode {
        1 => LightingMode::Cursor,
        2 => LightingMode::Animated,
        _ => LightingMode::Static,
    }
}

/// Single-row f32 field bound to a top-level `Material` lighting knob.
/// The sibling of [`backdrop_f32_field`] for fields outside the backdrop
/// composite: the writer is a closure (not a `BackdropConfig` setter)
/// because most lighting setters write paired values (`specular` takes
/// intensity *and* power) and must read the partner at write time.
#[allow(clippy::too_many_arguments)]
fn lighting_f32_field(
    workshop: &WorkshopState,
    label_text: &str,
    current: f32,
    min: f32,
    max: f32,
    step: f32,
    precision: usize,
    write: impl Fn(f32) + 'static,
) -> View {
    let key = format!("lit-{label_text}");
    let state = workshop.inspector_number(&key, current);
    let input = number_input(&state)
        .key(key)
        .range(min, max)
        .step(step)
        .precision(precision)
        .width(FIELD_WIDTH)
        .scroll_to_step(true)
        .on_change(write)
        .build();

    vstack([caption(label_text), input]).gap(Space::Xs).build()
}

// =============================================================================
// Material presets
// =============================================================================

/// The shipped glass presets, by the engine's real constructors — never
/// local copies, so preset fidelity tracks upstream by construction.
const PRESETS: &[(&str, fn() -> Material)] = &[
    ("Clear", || {
        Material::glass(GlassVariant::Clear, ColorScheme::Light)
    }),
    ("Clear Dark", || {
        Material::glass(GlassVariant::Clear, ColorScheme::Dark)
    }),
    ("Regular", || {
        Material::glass(GlassVariant::Regular, ColorScheme::Light)
    }),
    ("Regular Dark", || {
        Material::glass(GlassVariant::Regular, ColorScheme::Dark)
    }),
    ("Menu", || {
        Material::glass(GlassVariant::Menu, ColorScheme::Light)
    }),
    ("Menu Dark", || {
        Material::glass(GlassVariant::Menu, ColorScheme::Dark)
    }),
    ("Liquid Lens", Material::liquid_glass_lens),
    ("Holographic", Material::holographic),
];

/// Preset buttons under the header: each writes the full `Material`
/// atomically. Whatever tab is open re-reads the new material on the
/// rebuild, and clearing `inspector_seeded_for` forces the color swatches
/// to reseed too (they otherwise reseed only on selection change).
///
/// The plan's "Custom" no-op button is cut: without preset-detection
/// logic it's a button that does nothing — the moment any field is
/// edited, the material simply *is* custom.
fn preset_rows(lens: &LensSpec, state: &WorkshopState) -> View {
    let make_button = |label_text: &str, ctor: fn() -> Material| {
        let sig = lens.material.clone();
        let seeded = state.inspector_seeded_for.clone();
        crate::widgets::button(label_text)
            .variant(crate::widgets::ButtonVariant::Secondary)
            // A deliberate size override, not a tier: the button resolves it
            // through the control tier so the label keeps that tier's rhythm.
            .font_size(12.0)
            .build()
            .on_click(move || {
                sig.set_unchecked(ctor());
                seeded.set(None);
            })
    };

    let buttons: Vec<View> = PRESETS
        .iter()
        .map(|(label_text, ctor)| make_button(label_text, *ctor))
        .collect();
    let mut iter = buttons.into_iter();
    // The measured glass pair per appearance on the first row, the
    // showcase materials on the second.
    let first_row: Vec<View> = iter.by_ref().take(4).collect();
    let second_row: Vec<View> = iter.collect();

    vstack([
        caption("Material preset"),
        hstack(first_row).gap(Space::Sm).build(),
        hstack(second_row).gap(Space::Sm).build(),
    ])
    .gap(Space::Sm)
    .build()
}

// =============================================================================
// Surface Effect group (Lighting tab)
// =============================================================================

/// Procedural animated overlays — shimmer / pulse / ripple. Collapsed by
/// default (the common case is `Static`, i.e. off).
fn surface_effect_group(lens: &LensSpec, state: &WorkshopState) -> View {
    let quad = read_quad(&lens.material);
    let mat = lens.material.clone();
    let open = state.inspector_surface_effect_mode_open.clone();
    let workshop = state.clone();

    disclosure_group(
        "Surface Effect",
        &state.inspector_surface_effect_expanded,
        move || {
            const LABELS: &[&str] = &["Static (off)", "Shimmer", "Pulse", "Ripple"];
            let current = (quad.surface_effect as usize).min(LABELS.len() - 1);
            let selected_idx = Signal::new(Some(current));
            let effect_select = {
                let sig = mat.clone();
                select(LABELS, &selected_idx, &open)
                    .on_change(move |idx, _label| {
                        let effect = surface_effect_from_u32(idx as u32);
                        let intensity = read_quad(&sig).surface_effect_intensity;
                        update_material(&sig, |m| m.surface_effect(effect, intensity));
                    })
                    .build()
            };
            let effect_row = vstack([caption("Effect"), effect_select])
                .gap(Space::Xs)
                .build();

            let is_static = quad.surface_effect == 0;
            let animated_fields = if is_static {
                disabled_note(
                    "Intensity / chromatic / speed",
                    "Pick an effect above to enable.",
                )
            } else {
                let intensity = lighting_f32_field(
                    &workshop,
                    "Intensity",
                    quad.surface_effect_intensity,
                    0.0,
                    1.0,
                    0.05,
                    2,
                    {
                        let sig = mat.clone();
                        move |v| {
                            let effect = surface_effect_from_u32(read_quad(&sig).surface_effect);
                            update_material(&sig, |m| m.surface_effect(effect, v));
                        }
                    },
                );
                let chromatic = lighting_f32_field(
                    &workshop,
                    "Chromatic dispersion",
                    quad.surface_effect_chromatic,
                    1.0,
                    2.0,
                    0.05,
                    2,
                    {
                        let sig = mat.clone();
                        move |v| update_material(&sig, |m| m.surface_effect_chromatic(v))
                    },
                );
                let speed = lighting_f32_field(
                    &workshop,
                    "Speed",
                    quad.surface_effect_speed,
                    0.0,
                    5.0,
                    0.1,
                    1,
                    {
                        let sig = mat.clone();
                        move |v| update_material(&sig, |m| m.surface_effect_speed(v))
                    },
                );
                vstack([intensity, chromatic, speed]).gap(Space::Md).build()
            };

            vstack([effect_row, animated_fields]).gap(Space::Md).build()
        },
    )
    .build()
}

fn surface_effect_from_u32(effect: u32) -> SurfaceEffect {
    match effect {
        1 => SurfaceEffect::Shimmer,
        2 => SurfaceEffect::Pulse,
        3 => SurfaceEffect::Ripple,
        _ => SurfaceEffect::Static,
    }
}

// =============================================================================
// Shape Styling group (Transform tab, lens only)
// =============================================================================

/// Mask smoothing, border, and drop shadow — the `Material` chrome outside
/// both the backdrop composite and the lighting model.
fn shape_styling_group(lens: &LensSpec, state: &WorkshopState) -> View {
    let quad = read_quad(&lens.material);
    let shadow = first_shadow(&lens.material);
    let mat = lens.material.clone();
    let border_swatch = state.inspector_border_color.clone();
    let shadow_swatch = state.inspector_shadow_color.clone();
    let workshop = state.clone();

    disclosure_group(
        "Shape Styling",
        &state.inspector_shape_styling_expanded,
        move || {
            let smoothing = lighting_f32_field(
                &workshop,
                "Corner smoothing (mask)",
                quad.corner_smoothing,
                0.0,
                1.0,
                0.05,
                2,
                {
                    let sig = mat.clone();
                    move |v| update_material(&sig, |m| m.corner_smoothing(v))
                },
            );

            let border_width = lighting_f32_field(
                &workshop,
                "Border width",
                quad.border_widths[0],
                0.0,
                8.0,
                0.5,
                1,
                {
                    let sig = mat.clone();
                    move |v| {
                        let c = color_from_array(read_quad(&sig).border_color_top);
                        update_material(&sig, |m| m.border(v, c));
                    }
                },
            );
            let border_color = {
                let sig = mat.clone();
                let swatch_view = color_swatch(&border_swatch)
                    .key("shape-border-swatch")
                    .label("Border color")
                    .on_change(move |c| {
                        let w = read_quad(&sig).border_widths[0];
                        update_material(&sig, |m| m.border(w, c));
                    })
                    .build();
                hstack([swatch_view, caption("Border color")])
                    .gap(Space::Sm)
                    .align(lumina::AlignItems::Center)
                    .build()
            };
            let shadow_softness = lighting_f32_field(
                &workshop,
                "Shadow softness",
                shadow.blur,
                0.0,
                40.0,
                1.0,
                0,
                {
                    let sig = mat.clone();
                    move |v| {
                        let s = first_shadow(&sig);
                        update_material(&sig, |m| m.shadow(v, s.color, s.offset));
                    }
                },
            );
            let shadow_x = lighting_f32_field(
                &workshop,
                "Shadow offset X",
                shadow.offset[0],
                -40.0,
                40.0,
                1.0,
                0,
                {
                    let sig = mat.clone();
                    move |v| {
                        let s = first_shadow(&sig);
                        update_material(&sig, |m| m.shadow(s.blur, s.color, [v, s.offset[1]]));
                    }
                },
            );
            let shadow_y = lighting_f32_field(
                &workshop,
                "Shadow offset Y",
                shadow.offset[1],
                -40.0,
                40.0,
                1.0,
                0,
                {
                    let sig = mat.clone();
                    move |v| {
                        let s = first_shadow(&sig);
                        update_material(&sig, |m| m.shadow(s.blur, s.color, [s.offset[0], v]));
                    }
                },
            );
            let shadow_color = {
                let sig = mat.clone();
                let swatch_view = color_swatch(&shadow_swatch)
                    .key("shape-shadow-swatch")
                    .label("Shadow color")
                    .on_change(move |c| {
                        let s = first_shadow(&sig);
                        update_material(&sig, |m| m.shadow(s.blur, c, s.offset));
                    })
                    .build();
                hstack([swatch_view, caption("Shadow color")])
                    .gap(Space::Sm)
                    .align(lumina::AlignItems::Center)
                    .build()
            };

            vstack([
                smoothing,
                border_width,
                border_color,
                shadow_softness,
                shadow_x,
                shadow_y,
                shadow_color,
            ])
            .gap(Space::Md)
            .build()
        },
    )
    .build()
}

/// The material's first box-shadow, or a zeroed transparent one when none
/// is set (so editing softness/offset on a shadowless material starts
/// from a sane baseline instead of garbage).
fn first_shadow(sig: &Signal<Material>) -> lumina::Shadow {
    sig.get()
        .shadows()
        .first()
        .copied()
        .unwrap_or(lumina::Shadow {
            offset: [0.0, 4.0],
            blur: 0.0,
            spread: 0.0,
            color: Color::BLACK.with_alpha(0.25),
            inset: false,
        })
}

fn color_from_array(rgba: [f32; 4]) -> Color {
    Color::linear(rgba[0], rgba[1], rgba[2], rgba[3])
}

// =============================================================================
// Noise / Adaptive Vibrancy / Advanced groups (Composite tab)
// =============================================================================

/// Anti-banding dither controls.
/// The colour stage's rim band: the same fill / vibrancy / brightness
/// stage run with its own fill and brightness inside a width at the edge
/// (`BackdropConfig::rim`). Width 0 is no rim.
fn rim_group(lens: &LensSpec, state: &WorkshopState) -> View {
    let cfg = read_backdrop(&lens.material);
    let mat = lens.material.clone();
    let swatch = state.inspector_rim_fill.clone();
    let workshop = state.clone();

    disclosure_group("Rim band", &state.inspector_rim_expanded, move || {
        let width = backdrop_f32_field(
            &workshop,
            "Width (px)",
            &cfg,
            &mat,
            0.0,
            4.0,
            0.05,
            2,
            |c| c.rim_width,
            |c, v| c.rim_width = v,
        );
        let fill = backdrop_color_field(
            "Rim fill",
            "Mixed over the blur inside the band in place of the glass fill; alpha is its strength.",
            "composite-rim-fill-swatch",
            &mat,
            &swatch,
            |c, v| c.rim_fill_color = v,
        );
        let brightness = backdrop_f32_field(
            &workshop,
            "Rim brightness",
            &cfg,
            &mat,
            -1.0,
            3.0,
            0.05,
            2,
            |c| c.rim_brightness,
            |c, v| c.rim_brightness = v,
        );
        vstack([width, fill, brightness]).gap(Space::Md).build()
    })
    .build()
}

fn noise_group(lens: &LensSpec, state: &WorkshopState) -> View {
    let cfg = read_backdrop(&lens.material);
    let mat = lens.material.clone();
    let workshop = state.clone();

    disclosure_group("Noise", &state.inspector_noise_expanded, move || {
        let intensity = backdrop_f32_field(
            &workshop,
            "Noise intensity",
            &cfg,
            &mat,
            0.0,
            0.15,
            0.005,
            3,
            |c| c.noise_intensity,
            |c, v| c.noise_intensity = v,
        );
        let stable = checkbox_row("Temporally stable (non-flickering)", cfg.noise_stable, {
            let sig = mat.clone();
            move || update_backdrop(&sig, |c| c.noise_stable = !c.noise_stable)
        });
        let blue = checkbox_row("Blue-noise distribution", cfg.blue_noise, {
            let sig = mat.clone();
            move || update_backdrop(&sig, |c| c.blue_noise = !c.blue_noise)
        });

        vstack([intensity, stable, blue]).gap(Space::Md).build()
    })
    .build()
}

/// Multi-scale + temporal vibrancy. A single enable checkbox drives the
/// `Option<AdaptiveVibrancyConfig>`; the tuning fields appear when on.
fn adaptive_vibrancy_group(lens: &LensSpec, state: &WorkshopState) -> View {
    let cfg = read_backdrop(&lens.material);
    let mat = lens.material.clone();
    let blend_open = state.inspector_blend_mode_open.clone();
    let workshop = state.clone();

    disclosure_group(
        "Adaptive Vibrancy",
        &state.inspector_adaptive_expanded,
        move || {
            let enabled = cfg.adaptive.is_some();
            let enable = checkbox_row("Enable adaptive vibrancy", enabled, {
                let sig = mat.clone();
                move || {
                    update_backdrop(&sig, |c| {
                        c.adaptive = if c.adaptive.is_some() {
                            None
                        } else {
                            Some(AdaptiveVibrancyConfig::default())
                        };
                    })
                }
            });

            let Some(adaptive) = cfg.adaptive.as_ref() else {
                return vstack([enable]).gap(Space::Md).build();
            };

            let sample_radius = backdrop_f32_field(
                &workshop,
                "Sample radius",
                &cfg,
                &mat,
                1.0,
                2.0,
                0.1,
                1,
                |c| c.adaptive.as_ref().map_or(1.0, |a| a.sample_radius),
                |c, v| {
                    if let Some(a) = c.adaptive.as_mut() {
                        a.sample_radius = v;
                    }
                },
            );
            let boost = backdrop_f32_field(
                &workshop,
                "Vibrancy boost",
                &cfg,
                &mat,
                0.0,
                1.0,
                0.05,
                2,
                |c| c.adaptive.as_ref().map_or(0.0, |a| a.vibrancy_boost),
                |c, v| {
                    if let Some(a) = c.adaptive.as_mut() {
                        a.vibrancy_boost = v;
                    }
                },
            );
            let border_blend = backdrop_f32_field(
                &workshop,
                "Border blend",
                &cfg,
                &mat,
                0.0,
                1.0,
                0.05,
                2,
                |c| c.adaptive.as_ref().map_or(0.0, |a| a.border_blend),
                |c, v| {
                    if let Some(a) = c.adaptive.as_mut() {
                        a.border_blend = v;
                    }
                },
            );
            let temporal = backdrop_f32_field(
                &workshop,
                "Temporal blend",
                &cfg,
                &mat,
                0.0,
                0.5,
                0.02,
                2,
                |c| c.adaptive.as_ref().map_or(0.0, |a| a.temporal_blend),
                |c, v| {
                    if let Some(a) = c.adaptive.as_mut() {
                        a.temporal_blend = v;
                    }
                },
            );

            const BLEND_LABELS: &[&str] = &["Auto", "Lighten", "Darken", "Overlay", "Soft light"];
            let current = blend_mode_index(adaptive.blend_mode);
            let selected_idx = Signal::new(Some(current));
            let blend_select = {
                let sig = mat.clone();
                select(BLEND_LABELS, &selected_idx, &blend_open)
                    .on_change(move |idx, _label| {
                        let mode = blend_mode_from_index(idx);
                        update_backdrop(&sig, |c| {
                            if let Some(a) = c.adaptive.as_mut() {
                                a.blend_mode = mode;
                            }
                        });
                    })
                    .build()
            };
            let blend_row = vstack([caption("Blend mode"), blend_select])
                .gap(Space::Xs)
                .build();

            vstack([
                enable,
                sample_radius,
                boost,
                border_blend,
                temporal,
                blend_row,
            ])
            .gap(Space::Md)
            .build()
        },
    )
    .build()
}

fn blend_mode_index(mode: VibrancyBlendMode) -> usize {
    match mode {
        VibrancyBlendMode::Auto => 0,
        VibrancyBlendMode::Lighten => 1,
        VibrancyBlendMode::Darken => 2,
        VibrancyBlendMode::Overlay => 3,
        VibrancyBlendMode::SoftLight => 4,
    }
}

fn blend_mode_from_index(idx: usize) -> VibrancyBlendMode {
    match idx {
        1 => VibrancyBlendMode::Lighten,
        2 => VibrancyBlendMode::Darken,
        3 => VibrancyBlendMode::Overlay,
        4 => VibrancyBlendMode::SoftLight,
        _ => VibrancyBlendMode::Auto,
    }
}

/// Backdrop stacking layer and the reduced-transparency accessibility
/// fallback.
fn advanced_group(lens: &LensSpec, state: &WorkshopState) -> View {
    let cfg = read_backdrop(&lens.material);
    let mat = lens.material.clone();
    let fallback_swatch = state.inspector_fallback_color.clone();
    let workshop = state.clone();

    disclosure_group("Advanced", &state.inspector_advanced_expanded, move || {
        let theme = ThemeContext::current_theme();
        let colors = theme.colors();

        let layer = backdrop_f32_field(
            &workshop,
            "Backdrop layer",
            &cfg,
            &mat,
            0.0,
            8.0,
            1.0,
            0,
            |c| c.layer as f32,
            |c, v| c.layer = v.max(0.0) as u32,
        );
        let reduced = checkbox_row("Reduced transparency (a11y)", cfg.reduced_transparency, {
            let sig = mat.clone();
            move || update_backdrop(&sig, |c| c.reduced_transparency = !c.reduced_transparency)
        });
        let fallback = {
            let sig = mat.clone();
            let swatch_view = color_swatch(&fallback_swatch)
                .key("advanced-fallback-swatch")
                .label("Fallback color")
                .on_change(move |c| {
                    update_backdrop(&sig, move |cfg| cfg.solid_fallback_color = Some(c))
                })
                .build();
            vstack([
                hstack([swatch_view, caption("Fallback color")])
                    .gap(Space::Sm)
                    .align(lumina::AlignItems::Center)
                    .build(),
                label("Replaces the blur when reduced transparency is on.")
                    .tier(TextTier::Caption)
                    .color(colors.text_tertiary)
                    .build(),
            ])
            .gap(Space::Xs)
            .build()
        };

        vstack([layer, reduced, fallback]).gap(Space::Md).build()
    })
    .build()
}

// =============================================================================
// Material read / write helpers (top-level fields)
// =============================================================================

/// Reads the [`QuadMaterial`] out of a `Signal<Material>` for the top-level
/// lighting fields that `BackdropConfig` doesn't carry. Shadows are read
/// separately via [`Material::shadows`].
fn read_quad(sig: &Signal<Material>) -> lumina::QuadMaterial {
    *sig.get().quad()
}

/// Rewrites a `Signal<Material>` through one of `Material`'s own builder
/// methods. Same `set_unchecked` rationale as [`update_backdrop`]: every
/// write is explicit user input, so skipping the (unavailable) equality
/// gate costs nothing.
fn update_material(sig: &Signal<Material>, f: impl FnOnce(Material) -> Material) {
    sig.set_unchecked(f(sig.get()));
}

// =============================================================================
// BackdropConfig read / write helpers
// =============================================================================

/// Reads the current `BackdropConfig` out of a `Signal<Material>` by
/// reconstructing it from the material's quad via
/// [`BackdropConfig::from_material`], which round-trips every field the
/// workshop edits.
fn read_backdrop(sig: &Signal<Material>) -> BackdropConfig {
    BackdropConfig::from_material(sig.get().quad())
}

/// Mutates one field of the `BackdropConfig` inside a `Signal<Material>`.
/// Reads the current material, derives its BackdropConfig, applies `f`,
/// then re-writes the material via `.backdrop_blur(cfg)`. Non-backdrop
/// fields (specular, inset, shadow, border) are preserved because
/// `Material::backdrop_blur` only touches its own subset of the inner
/// `QuadMaterial`.
fn update_backdrop<F: FnOnce(&mut BackdropConfig)>(sig: &Signal<Material>, f: F) {
    let current = sig.get();
    let mut cfg = BackdropConfig::from_material(current.quad());
    f(&mut cfg);
    // `Material` doesn't implement `PartialEq`, so `Signal::set` can't
    // dedupe the write. `set_unchecked` skips the equality gate and
    // notifies observers unconditionally — which is what we want here:
    // every inspector write is the result of explicit user input, so
    // "same value, no redraw" would only save work in pathological cases.
    sig.set_unchecked(current.backdrop_blur(cfg));
}

// =============================================================================
// Backdrop field builders
// =============================================================================

/// Single-row f32 field bound to a BackdropConfig getter/setter pair.
/// Captions sit above the number_input; key pins NumberInputState state
/// so steppers don't reset mid-click.
///
/// `step` is required (not defaulted to `1.0`) because most backdrop
/// fields are normalized (0..1) or small-range (-1..1, 0..2) where a
/// one-unit stepper click either clamps or skips past all interesting
/// values. Callers pick a step that covers the range in ~20–50 clicks.
#[allow(clippy::too_many_arguments)]
fn backdrop_f32_field(
    workshop: &WorkshopState,
    label_text: &str,
    cfg: &BackdropConfig,
    sig: &Signal<Material>,
    min: f32,
    max: f32,
    step: f32,
    precision: usize,
    get: fn(&BackdropConfig) -> f32,
    set: fn(&mut BackdropConfig, f32),
) -> View {
    let key = format!("cpx-{label_text}");
    let state = workshop.inspector_number(&key, get(cfg));
    let sig = sig.clone();
    let input = number_input(&state)
        .key(key)
        .range(min, max)
        .step(step)
        .precision(precision)
        .width(FIELD_WIDTH)
        .scroll_to_step(true)
        .on_change(move |v| update_backdrop(&sig, move |c| set(c, v)))
        .build();

    vstack([caption(label_text), input]).gap(Space::Xs).build()
}

/// Compact color field bound to a BackdropConfig color setter: swatch +
/// caption on one row, helper text below. The swatch opens the full color
/// picker in a popover, so the three color fields cost one row each
/// instead of a stacked tower of pickers. The helper text explains the
/// pipeline stage — glass fill sits under the processing, tint lies over
/// the finished blur.
///
/// `swatch` is a persistent [`ColorSwatchState`] on `WorkshopState` — it
/// owns the popover's open signal and the picker's `Signal<Hsv>`, both of
/// which must survive inspector rebuilds. `key` pins the popover's
/// overlay identity so it stays open across rebuilds regardless of build
/// order.
fn backdrop_color_field(
    title: &str,
    helper: &str,
    key: &str,
    sig: &Signal<Material>,
    swatch: &ColorSwatchState,
    set: fn(&mut BackdropConfig, Color),
) -> View {
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();

    let sig = sig.clone();
    let swatch_view = color_swatch(swatch)
        .key(key)
        .label(title)
        .on_change(move |c| update_backdrop(&sig, move |cfg| set(cfg, c)))
        .build();

    vstack([
        hstack([swatch_view, caption(title)])
            .gap(Space::Sm)
            .align(lumina::AlignItems::Center)
            .build(),
        label(helper)
            .tier(TextTier::Caption)
            .color(colors.text_tertiary)
            .build(),
    ])
    .gap(Space::Xs)
    .build()
}

// =============================================================================
// Misc helpers
// =============================================================================

fn caption(text: &str) -> View {
    label(text).caption().build()
}

/// Checkbox row bound to a material read/write: displays `checked`, and
/// `on_toggle` flips the underlying field (checkbox draws current state;
/// the material write triggers the rebuild that re-reads it).
fn checkbox_row(label_text: &str, checked: bool, on_toggle: impl Fn() + 'static) -> View {
    crate::widgets::checkbox(checked, label_text)
        .build()
        .on_click(on_toggle)
}

fn find_element(elements: &[Element], id: ElementId) -> Option<Element> {
    elements.iter().find(|e| e.id() == id).cloned()
}

/// Reseed the three Composite-tab swatch states from the selected
/// element's material — but only when the selected element changed since
/// the last seed. Reseeding every rebuild would defeat the picker (round-
/// trip through `Hsv::from_color` loses hue at `s=0`/`v=0` — see
/// [`ColorSwatchState::seed`]). Switching elements also closes any open
/// picker popover: it edits the previous element's color, and leaving it
/// open would silently retarget the drag to the new selection.
///
/// `state.inspector_seeded_for` holds the last-seeded element ID. We
/// compare and short-circuit when it matches. Decoration elements have no
/// material → we leave the states as-is (composite tab is hidden anyway).
fn reseed_color_pickers_if_changed(state: &WorkshopState, element: &Element) {
    let id = element.id();
    if state.inspector_seeded_for.get() == Some(id) {
        return;
    }
    // Clear cached inspector NumberInputStates so mid-edit text from the
    // previous element or preset never leaks into the new one.
    state.inspector_numbers.borrow_mut().clear();
    if let Element::Lens(lens) = element {
        let cfg = read_backdrop(&lens.material);
        let quad = read_quad(&lens.material);
        state.inspector_tint.seed(cfg.tint);
        state.inspector_glass_fill.seed(cfg.glass_fill_color);
        state.inspector_rim_fill.seed(cfg.rim_fill_color);
        state
            .inspector_border_color
            .seed(color_from_array(quad.border_color_top));
        state
            .inspector_shadow_color
            .seed(first_shadow(&lens.material).color);
        state
            .inspector_fallback_color
            .seed(cfg.solid_fallback(ColorScheme::Light));
        for swatch in [
            &state.inspector_tint,
            &state.inspector_glass_fill,
            &state.inspector_rim_fill,
            &state.inspector_border_color,
            &state.inspector_shadow_color,
            &state.inspector_fallback_color,
        ] {
            swatch.open.set(false);
        }
    }
    state.inspector_seeded_for.set(Some(id));
}

fn rad_to_deg(rad: f32) -> f32 {
    rad * 180.0 / PI
}

fn deg_to_rad(deg: f32) -> f32 {
    deg * PI / 180.0
}

/// Compact column width for inspector number fields. Tuned so an (X, Y)
/// pair fits on one line in a typical inspector pane without wrapping.
const FIELD_WIDTH: f32 = 72.0;

#[cfg(test)]
mod tests {
    use super::*;

    /// The shipped presets the workshop's buttons apply — the materials
    /// the round-trip below must preserve exactly.
    fn presets() -> [(&'static str, Material); 8] {
        [
            (
                "glass_clear",
                Material::glass(GlassVariant::Clear, ColorScheme::Light),
            ),
            (
                "glass_clear_dark",
                Material::glass(GlassVariant::Clear, ColorScheme::Dark),
            ),
            (
                "glass_regular",
                Material::glass(GlassVariant::Regular, ColorScheme::Light),
            ),
            (
                "glass_regular_dark",
                Material::glass(GlassVariant::Regular, ColorScheme::Dark),
            ),
            (
                "glass_menu",
                Material::glass(GlassVariant::Menu, ColorScheme::Light),
            ),
            (
                "glass_menu_dark",
                Material::glass(GlassVariant::Menu, ColorScheme::Dark),
            ),
            ("liquid_glass_lens", Material::liquid_glass_lens()),
            ("holographic", Material::holographic()),
        ]
    }

    /// The workshop's proof that "any glass material is reachable": pass
    /// every preset through the inspector's read/write helpers with
    /// identity edits and assert nothing drifts. `update_backdrop` is the
    /// path every Composite / Displacement / Noise / Adaptive field takes
    /// (round-trips the full BackdropConfig through `from_material` +
    /// `.backdrop_blur`); the specular write mirrors the Lighting tab's
    /// paired setters, which read the partner field at write time. A field
    /// dropped anywhere in that translation shows up here as a diff on the
    /// built QuadMaterial.
    #[test]
    fn preset_round_trip_through_inspector_helpers() {
        for (name, preset) in presets() {
            let sig = Signal::new(preset);

            let quad_before = read_quad(&sig);
            let cfg_before = read_backdrop(&sig);
            let shadows_before = sig.get_untracked().shadows().to_vec();

            // Identity edit through the backdrop write path. Also guards
            // the shadow-stripping fix: `glass_regular` and
            // `liquid_glass_lens` carry a box-shadow, and an unstripped
            // `build()` inside the helper would debug-assert right here.
            update_backdrop(&sig, |_| {});
            // Identity edit through the material write path, shaped like
            // the Lighting tab's paired specular setter.
            update_material(&sig, |m| {
                m.specular(quad_before.specular_intensity, quad_before.specular_power)
            });

            assert_eq!(
                read_quad(&sig),
                quad_before,
                "{name}: QuadMaterial drifted through identity writes"
            );
            assert_eq!(
                read_backdrop(&sig),
                cfg_before,
                "{name}: BackdropConfig drifted through identity writes"
            );
            assert_eq!(
                sig.get_untracked().shadows(),
                &shadows_before[..],
                "{name}: box-shadows dropped by a write"
            );
        }
    }
}
