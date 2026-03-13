//! Tabbed property panel for the visual inspector.
//!
//! Renders three tabs — **Layout**, **Style**, **State** — each showing collapsible
//! sections of properties extracted from [`InspectorData`].
//!
//! The panel uses lumina-ui widgets (`tabs`, `scroll_view`, `label`, layout helpers)
//! and does not require any direct rendering.

use std::collections::HashSet;

use lumina::tools::{A11yInspectorData, InspectorData, TextInspectorData};
use lumina::{AlignItems, Color, EventResult, Signal, Style, View};

use crate::layout::{hstack, label, spacer, vstack};
use crate::widgets::{tabs, ScrollController};

// =============================================================================
// Colors — matches the inspector theme from the Visual Inspector Plan
// =============================================================================

/// Section header background — slightly lighter than panel.
const SECTION_HEADER_BG: Color = Color::from_srgb_u8(24, 24, 36, 255);
/// Primary text (warm white).
const TEXT_PRIMARY: Color = Color::from_srgb_u8(220, 225, 230, 255);
/// Secondary text (muted blue-grey) for labels and headers.
const TEXT_SECONDARY: Color = Color::from_srgb_u8(130, 140, 155, 255);
/// Value text (number/enum tint).
const TEXT_VALUE: Color = Color::from_srgb_u8(180, 210, 255, 255);
/// Amber for margin visualization.
const MARGIN_COLOR: Color = Color::from_srgb_u8(245, 165, 65, 50);
/// Green for padding visualization.
const PADDING_COLOR: Color = Color::from_srgb_u8(100, 200, 120, 50);
/// Blue for content area visualization.
const CONTENT_COLOR: Color = Color::from_srgb_u8(80, 140, 255, 60);
/// Section header text.
const SECTION_TEXT: Color = Color::from_srgb_u8(160, 165, 175, 255);
/// Color swatch border.
const SWATCH_BORDER: Color = Color::from_srgb_u8(255, 255, 255, 40);

// =============================================================================
// Default expanded sections
// =============================================================================

/// Sections expanded by default in the property panel.
pub(crate) fn default_expanded_sections() -> HashSet<&'static str> {
    ["Dimensions", "Spacing", "Appearance", "Accessibility"]
        .into_iter()
        .collect()
}

// =============================================================================
// Public entry point
// =============================================================================

/// Builds the tabbed property panel for the selected element.
///
/// Returns a `View` containing the tab bar and the active tab's scrollable content.
pub fn property_tabs(
    data: &InspectorData,
    active_tab: &Signal<usize>,
    expanded_sections: &Signal<HashSet<&'static str>>,
    _scroll: &ScrollController,
) -> View {
    let tab_index = active_tab.get();

    let tab_content = match tab_index {
        0 => layout_tab(data, expanded_sections),
        1 => style_tab(data, expanded_sections),
        2 => state_tab(data, expanded_sections),
        _ => layout_tab(data, expanded_sections),
    };

    View::new()
        .style(Style::new().column().flex_grow(1.0))
        .children([
            // Tab bar
            tabs(&["Layout", "Style", "State"], active_tab)
                .dark()
                .build(),
            // Tab content (scrollable)
            View::new()
                .style(
                    Style::new()
                        .column()
                        .flex_grow(1.0)
                        .padding_edges(4.0, 8.0, 8.0, 8.0)
                        .gap(2.0),
                )
                .children([tab_content]),
        ])
}

// =============================================================================
// Layout Tab
// =============================================================================

fn layout_tab(
    data: &InspectorData,
    expanded: &Signal<HashSet<&'static str>>,
) -> View {
    let mut sections = Vec::new();

    // Box model diagram (always shown)
    sections.push(box_model_diagram(data));

    // Dimensions section
    sections.push(collapsible_section("Dimensions", expanded, {
        let mut rows = vec![
            prop_row("Width", &fmt_px(data.bounds.width)),
            prop_row("Height", &fmt_px(data.bounds.height)),
            prop_row("X", &fmt_px(data.bounds.x)),
            prop_row("Y", &fmt_px(data.bounds.y)),
        ];
        if data.position != lumina::Position::default() {
            rows.push(prop_row("Position", &fmt_debug(&data.position)));
        }
        rows
    }));

    // Spacing section
    sections.push(collapsible_section("Spacing", expanded, {
        let mut rows = vec![
            prop_row("Padding", &fmt_edges(&data.padding)),
            prop_row("Margin", &fmt_edges(&data.margin)),
        ];
        if let Some(gap) = data.gap {
            rows.push(prop_row("Gap", &fmt_px(gap)));
        }
        rows
    }));

    // Flex Layout section
    sections.push(collapsible_section("Flex Layout", expanded, {
        vec![
            prop_row("Direction", &fmt_debug(&data.flex_direction)),
            prop_row("Justify", &fmt_debug(&data.justify_content)),
            prop_row("Align", &fmt_debug(&data.align_items)),
        ]
    }));

    vstack(sections).gap(4.0).build()
}

// =============================================================================
// Style Tab
// =============================================================================

fn style_tab(
    data: &InspectorData,
    expanded: &Signal<HashSet<&'static str>>,
) -> View {
    let mut sections = Vec::new();

    // Appearance section
    sections.push(collapsible_section("Appearance", expanded, {
        let mut rows = Vec::new();
        if let Some(bg) = data.background {
            rows.push(color_row("Background", bg));
        }
        if let Some(radii) = data.corner_radii {
            if radii.iter().all(|r| (*r - radii[0]).abs() < 0.01) {
                rows.push(prop_row("Corner Radius", &fmt_px(radii[0])));
            } else {
                rows.push(prop_row("Corner Radii", &fmt_corners(&radii)));
            }
        }
        if let Some(opacity) = data.opacity {
            rows.push(prop_row("Opacity", &format!("{:.0}%", opacity * 100.0)));
        }
        if !data.shape_name.is_empty() && data.shape_name != "RoundedRect" {
            rows.push(prop_row("Shape", &data.shape_name));
        }
        if rows.is_empty() {
            rows.push(empty_section_label("No appearance properties"));
        }
        rows
    }));

    // Borders section
    sections.push(collapsible_section("Borders", expanded, {
        let labels = ["Top", "Right", "Bottom", "Left"];
        let mut rows = Vec::new();
        for (i, &side) in labels.iter().enumerate() {
            if let Some((width, color)) = data.borders[i] {
                rows.push(border_row(side, width, color));
            }
        }
        if rows.is_empty() {
            rows.push(empty_section_label("No borders"));
        }
        rows
    }));

    // Shadow section
    sections.push(collapsible_section("Shadow", expanded, {
        let mut rows = Vec::new();
        if let Some(softness) = data.shadow_softness {
            rows.push(prop_row("Softness", &fmt_px(softness)));
        }
        if let Some(color) = data.shadow_color {
            rows.push(color_row("Color", color));
        }
        if let Some(offset) = data.shadow_offset {
            rows.push(prop_row("Offset", &format!("{}, {}", fmt_num(offset[0]), fmt_num(offset[1]))));
        }
        if rows.is_empty() {
            rows.push(empty_section_label("No shadow"));
        }
        rows
    }));

    // Transform section
    sections.push(collapsible_section("Transform", expanded, {
        let mut rows = Vec::new();
        if let Some(z) = data.z_index {
            rows.push(prop_row("Z-Index", &fmt_num(z)));
        }
        if let Some(rot) = data.rotation {
            rows.push(prop_row("Rotation", &format!("{:.1}°", rot)));
        }
        if let Some(skew) = data.skew_x {
            rows.push(prop_row("Skew X", &format!("{:.2}", skew)));
        }
        if let Some(translation) = data.translation {
            rows.push(prop_row(
                "Translation",
                &format!("{}, {}", fmt_num(translation[0]), fmt_num(translation[1])),
            ));
        }
        if rows.is_empty() {
            rows.push(empty_section_label("No transforms"));
        }
        rows
    }));

    vstack(sections).gap(4.0).build()
}

// =============================================================================
// State Tab
// =============================================================================

fn state_tab(
    data: &InspectorData,
    expanded: &Signal<HashSet<&'static str>>,
) -> View {
    let mut sections = Vec::new();

    // Accessibility section
    sections.push(collapsible_section("Accessibility", expanded, {
        match &data.a11y {
            Some(a11y) => a11y_rows(a11y),
            None => vec![empty_section_label("No accessibility attributes")],
        }
    }));

    // Text section
    sections.push(collapsible_section("Text", expanded, {
        match &data.text_info {
            Some(text) => text_rows(text),
            None => vec![empty_section_label("No text content")],
        }
    }));

    // Element Info section
    sections.push(collapsible_section("Element", expanded, {
        let mut rows = vec![
            prop_row("View ID", &data.view_id.0.to_string()),
            prop_row("Children", &data.children_count.to_string()),
        ];
        if let Some(path) = &data.path {
            rows.push(prop_row("Path", path));
        }
        if data.gradient_enabled {
            rows.push(prop_row("Gradient", "Enabled"));
        }
        if let Some(mat_id) = data.material_id {
            rows.push(prop_row("Material", &mat_id.to_string()));
        }
        if let Some(tex_id) = data.texture_id {
            rows.push(prop_row("Texture ID", &tex_id.to_string()));
        }
        if let Some(mix) = data.texture_mix {
            rows.push(prop_row("Texture Mix", &format!("{:.0}%", mix * 100.0)));
        }
        rows
    }));

    vstack(sections).gap(4.0).build()
}

// =============================================================================
// Accessibility rows
// =============================================================================

fn a11y_rows(a11y: &A11yInspectorData) -> Vec<View> {
    let mut rows = vec![prop_row("Role", &a11y.role)];

    if let Some(lbl) = &a11y.label {
        rows.push(prop_row("Label", lbl));
    }
    if let Some(val) = &a11y.value {
        rows.push(prop_row("Value", val));
    }
    if a11y.disabled {
        rows.push(prop_row("Disabled", "true"));
    }
    if let Some(expanded) = a11y.expanded {
        rows.push(prop_row("Expanded", &expanded.to_string()));
    }
    if let Some(selected) = a11y.selected {
        rows.push(prop_row("Selected", &selected.to_string()));
    }
    if let Some(checked) = a11y.checked {
        rows.push(prop_row("Checked", &checked.to_string()));
    }
    rows
}

// =============================================================================
// Text rows
// =============================================================================

fn text_rows(text: &TextInspectorData) -> Vec<View> {
    let content_display = if text.content.len() > 40 {
        format!("\"{}…\"", &text.content[..40])
    } else {
        format!("\"{}\"", &text.content)
    };

    let mut rows = vec![
        prop_row("Content", &content_display),
        prop_row("Font Size", &fmt_px(text.font_size)),
        color_row("Color", text.color),
    ];

    if let Some(family) = &text.font_family {
        rows.push(prop_row("Font Family", family));
    }
    if let Some(weight) = &text.font_weight {
        rows.push(prop_row("Weight", weight));
    }
    if let Some(lh) = text.line_height {
        rows.push(prop_row("Line Height", &fmt_px(lh)));
    }
    if text.letter_spacing.abs() > 0.01 {
        rows.push(prop_row("Letter Spacing", &fmt_px(text.letter_spacing)));
    }
    rows
}

// =============================================================================
// Box model diagram
// =============================================================================

/// Renders a Chrome-style nested box model diagram showing margin, padding,
/// and content dimensions.
fn box_model_diagram(data: &InspectorData) -> View {
    let [pt, pr, pb, pl] = data.padding;
    let [mt, mr, mb, ml] = data.margin;
    let w = data.bounds.width;
    let h = data.bounds.height;

    // Content box (innermost)
    let content_box = View::new()
        .style(
            Style::new()
                .background(CONTENT_COLOR)
                .corner_radius(2.0)
                .center()
                .padding(6.0)
                .min_height(24.0),
        )
        .children([
            label(&format!("{} × {}", fmt_num(w), fmt_num(h)))
                .font_size(10.0)
                .color(TEXT_PRIMARY)
                .build(),
        ]);

    // Padding box (middle)
    let padding_box = box_level("padding", PADDING_COLOR, [pt, pr, pb, pl], content_box);

    // Margin box (outer)
    let margin_box = box_level("margin", MARGIN_COLOR, [mt, mr, mb, ml], padding_box);

    View::new()
        .style(Style::new().padding(4.0))
        .children([margin_box])
}

/// Renders one level of the box model: a labeled container with edge values
/// surrounding an inner view.
fn box_level(
    name: &str,
    bg: Color,
    [top, right, bottom, left]: [f32; 4],
    inner: View,
) -> View {
    View::new()
        .style(
            Style::new()
                .background(bg)
                .corner_radius(4.0)
                .column()
                .align(AlignItems::Stretch)
                .gap(1.0)
                .padding(4.0),
        )
        .children([
            // Top row: name label + top value
            hstack([
                label(name)
                    .font_size(9.0)
                    .color(TEXT_SECONDARY)
                    .build(),
                spacer().build(),
                label(&fmt_num(top))
                    .font_size(10.0)
                    .color(TEXT_VALUE)
                    .build(),
            ])
            .gap(4.0)
            .build(),
            // Middle row: left value | inner | right value
            hstack([
                label(&fmt_num(left))
                    .font_size(10.0)
                    .color(TEXT_VALUE)
                    .build(),
                View::new()
                    .style(Style::new().flex_grow(1.0))
                    .children([inner]),
                label(&fmt_num(right))
                    .font_size(10.0)
                    .color(TEXT_VALUE)
                    .build(),
            ])
            .gap(4.0)
            .align(AlignItems::Center)
            .build(),
            // Bottom row: bottom value (centered)
            View::new()
                .style(Style::new().row().justify(lumina::JustifyContent::Center))
                .children([
                    label(&fmt_num(bottom))
                        .font_size(10.0)
                        .color(TEXT_VALUE)
                        .build(),
                ]),
        ])
}

// =============================================================================
// Collapsible section
// =============================================================================

/// A collapsible section with a clickable header and optional children.
fn collapsible_section(
    title: &'static str,
    expanded_set: &Signal<HashSet<&'static str>>,
    children: Vec<View>,
) -> View {
    let is_expanded = expanded_set.get().contains(title);
    let arrow = if is_expanded { "\u{25BC}" } else { "\u{25B6}" }; // ▼ / ▶

    let mut items: Vec<View> = vec![
        // Section header (clickable)
        View::new()
            .style(
                Style::new()
                    .row()
                    .align(AlignItems::Center)
                    .gap(6.0)
                    .padding_edges(4.0, 8.0, 4.0, 4.0)
                    .background(SECTION_HEADER_BG)
                    .corner_radius(4.0)
                    .min_height(24.0)
                    .cursor(lumina::CursorStyle::Pointer),
            )
            .children([
                label(arrow)
                    .font_size(8.0)
                    .color(SECTION_TEXT)
                    .build(),
                label(title)
                    .font_size(11.0)
                    .color(SECTION_TEXT)
                    .build(),
            ])
            .on_click({
                let signal = expanded_set.clone();
                move |_| {
                    let mut set = signal.get();
                    if set.contains(title) {
                        set.remove(title);
                    } else {
                        set.insert(title);
                    }
                    signal.set(set);
                    EventResult::Consume
                }
            }),
    ];

    if is_expanded {
        // Wrap children in an indented container
        items.push(
            View::new()
                .style(Style::new().column().gap(1.0).padding_left(12.0))
                .children(children),
        );
    }

    View::new()
        .style(Style::new().column().gap(2.0))
        .children(items)
}

// =============================================================================
// Property row helpers
// =============================================================================

/// A single property row: `name: value` with consistent alignment.
fn prop_row(name: &str, value: &str) -> View {
    View::new()
        .style(
            Style::new()
                .row()
                .align(AlignItems::Center)
                .gap(8.0)
                .padding_edges(2.0, 8.0, 2.0, 0.0)
                .min_height(20.0),
        )
        .children([
            label(name)
                .font_size(12.0)
                .color(TEXT_SECONDARY)
                .build(),
            spacer().build(),
            label(value)
                .font_size(12.0)
                .color(TEXT_VALUE)
                .build(),
        ])
}

/// Property row with a color swatch next to the value.
fn color_row(name: &str, color: Color) -> View {
    let hex = format!(
        "#{:02X}{:02X}{:02X}",
        (color.r * 255.0) as u8,
        (color.g * 255.0) as u8,
        (color.b * 255.0) as u8,
    );
    let alpha_suffix = if color.a < 0.99 {
        format!(" ({:.0}%)", color.a * 100.0)
    } else {
        String::new()
    };

    View::new()
        .style(
            Style::new()
                .row()
                .align(AlignItems::Center)
                .gap(8.0)
                .padding_edges(2.0, 8.0, 2.0, 0.0)
                .min_height(20.0),
        )
        .children([
            label(name)
                .font_size(12.0)
                .color(TEXT_SECONDARY)
                .build(),
            spacer().build(),
            // Color swatch
            View::new().style(
                Style::new()
                    .width(14.0)
                    .height(14.0)
                    .background(color)
                    .corner_radius(3.0)
                    .border_left(1.0, SWATCH_BORDER)
                    .border_top(1.0, SWATCH_BORDER)
                    .border_right(1.0, SWATCH_BORDER)
                    .border_bottom(1.0, SWATCH_BORDER),
            ),
            label(&format!("{}{}", hex, alpha_suffix))
                .font_size(12.0)
                .color(TEXT_VALUE)
                .build(),
        ])
}

/// Property row for a border edge: shows width and color.
fn border_row(side: &str, width: f32, color: Color) -> View {
    let hex = format!(
        "#{:02X}{:02X}{:02X}",
        (color.r * 255.0) as u8,
        (color.g * 255.0) as u8,
        (color.b * 255.0) as u8,
    );

    View::new()
        .style(
            Style::new()
                .row()
                .align(AlignItems::Center)
                .gap(8.0)
                .padding_edges(2.0, 8.0, 2.0, 0.0)
                .min_height(20.0),
        )
        .children([
            label(side)
                .font_size(12.0)
                .color(TEXT_SECONDARY)
                .build(),
            spacer().build(),
            View::new().style(
                Style::new()
                    .width(14.0)
                    .height(14.0)
                    .background(color)
                    .corner_radius(2.0)
                    .border_left(1.0, SWATCH_BORDER)
                    .border_top(1.0, SWATCH_BORDER)
                    .border_right(1.0, SWATCH_BORDER)
                    .border_bottom(1.0, SWATCH_BORDER),
            ),
            label(&format!("{} · {}", fmt_px(width), hex))
                .font_size(12.0)
                .color(TEXT_VALUE)
                .build(),
        ])
}

/// Shown when a section has no data.
fn empty_section_label(text: &str) -> View {
    View::new()
        .style(Style::new().padding_edges(4.0, 8.0, 4.0, 0.0))
        .children([
            label(text)
                .font_size(11.0)
                .color(TEXT_SECONDARY)
                .build(),
        ])
}

// =============================================================================
// Formatting helpers
// =============================================================================

/// Format a pixel value: integer if whole, one decimal otherwise.
fn fmt_px(v: f32) -> String {
    if (v - v.round()).abs() < 0.01 {
        format!("{}px", v as i32)
    } else {
        format!("{:.1}px", v)
    }
}

/// Format a bare number (no unit).
fn fmt_num(v: f32) -> String {
    if (v - v.round()).abs() < 0.01 {
        format!("{}", v as i32)
    } else {
        format!("{:.1}", v)
    }
}

/// Format edge values `[top, right, bottom, left]` compactly.
fn fmt_edges(edges: &[f32; 4]) -> String {
    let [t, r, b, l] = edges;
    if (t - r).abs() < 0.01 && (r - b).abs() < 0.01 && (b - l).abs() < 0.01 {
        // All equal
        fmt_px(*t)
    } else if (t - b).abs() < 0.01 && (r - l).abs() < 0.01 {
        // Vertical / horizontal
        format!("{} {}", fmt_px(*t), fmt_px(*r))
    } else {
        format!(
            "{} {} {} {}",
            fmt_px(*t),
            fmt_px(*r),
            fmt_px(*b),
            fmt_px(*l)
        )
    }
}

/// Format corner radii `[tl, tr, br, bl]` compactly.
fn fmt_corners(radii: &[f32; 4]) -> String {
    format!(
        "{} {} {} {}",
        fmt_px(radii[0]),
        fmt_px(radii[1]),
        fmt_px(radii[2]),
        fmt_px(radii[3])
    )
}

/// Format any Debug type.
fn fmt_debug(val: &impl std::fmt::Debug) -> String {
    format!("{:?}", val)
}
