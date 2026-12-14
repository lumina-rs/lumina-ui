//! Tabbed property panel for the visual inspector.
//!
//! Renders three tabs — **Layout**, **Style**, **State** — each showing collapsible
//! sections of properties extracted from [`InspectorData`].
//!
//! The panel uses lumina-ui widgets (`tabs`, `scroll_view`, `label`, layout helpers)
//! and does not require any direct rendering.

use std::collections::HashSet;

use lumina::tools::{A11yInspectorData, InspectorData, TextInspectorData};
use lumina::{AlignItems, Color, Radius, Signal, Style, StyleOverride, Transition, View};

use super::ToolText;
use crate::icons::WidgetIcons;
use crate::layout::{hstack, label, spacer, vstack};
use crate::theme::{Space, TextTier, Theme};
use crate::widgets::{IconSource, ScrollController, icon, scroll_view, tabs};

// =============================================================================
// PropertyColors
// =============================================================================

/// Theme-derived color palette for the property panel.
///
/// Follows the `from_theme()` snapshot pattern used by other widgets.
pub(crate) struct PropertyColors {
    pub(crate) section_header_bg: Color,
    pub(crate) text_primary: Color,
    pub(crate) text_secondary: Color,
    pub(crate) text_value: Color,
    pub(crate) margin_color: Color,
    pub(crate) padding_color: Color,
    pub(crate) content_color: Color,
    /// Labels and values rendered on top of box model diagram backgrounds.
    pub(crate) box_model_label: Color,
    pub(crate) box_model_value: Color,
    pub(crate) section_text: Color,
    pub(crate) swatch_border: Color,
    pub(crate) placeholder_color: Color,
    pub(crate) empty_color: Color,
}

impl PropertyColors {
    pub(crate) fn from_theme(theme: &dyn Theme) -> Self {
        let c = theme.colors();
        Self {
            section_header_bg: c.surface_elevated,
            text_primary: c.text,
            text_secondary: c.text_secondary,
            text_value: c.primary,
            margin_color: Color::rgba(245, 165, 65, 120),
            padding_color: Color::rgba(100, 200, 120, 120),
            content_color: Color::rgba(80, 140, 255, 130),
            box_model_label: Color::rgba(255, 255, 255, 180),
            box_model_value: Color::rgba(255, 255, 255, 220),
            section_text: c.text_secondary,
            swatch_border: c.border,
            placeholder_color: c.text_secondary,
            empty_color: c.text_secondary,
        }
    }
}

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
pub(crate) fn property_tabs(
    data: &InspectorData,
    active_tab: &Signal<usize>,
    expanded_sections: &Signal<HashSet<&'static str>>,
    scroll: &ScrollController,
    colors: &PropertyColors,
    dark_mode: bool,
) -> View {
    let tab_index = active_tab.get();

    let tab_content = match tab_index {
        0 => layout_tab(data, expanded_sections, colors),
        1 => style_tab(data, expanded_sections, colors),
        2 => state_tab(data, expanded_sections, colors),
        _ => layout_tab(data, expanded_sections, colors),
    };

    let mut tab_builder = tabs(&["Layout", "Style", "State"], active_tab);
    if dark_mode {
        tab_builder = tab_builder.dark();
    }
    let tab_bar = tab_builder.build();

    let content = vstack([tab_content])
        .gap(Space::Xs)
        .padding_edges(Space::Sm, Space::Md, Space::Md, Space::Md)
        .build()
        .with_style(|s| s.width_percent(100.0));

    let mut sv = scroll_view(content).fill().controller(scroll);
    if dark_mode {
        sv = sv.dark();
    }

    View::new()
        .style(
            Style::new()
                .column()
                .gap(Space::Px(0.0))
                .flex_grow(1.0)
                .flex_shrink(1.0)
                .min_height(0.0),
        )
        .children([tab_bar, sv.build()])
}

// =============================================================================
// Layout Tab
// =============================================================================

fn layout_tab(
    data: &InspectorData,
    expanded: &Signal<HashSet<&'static str>>,
    colors: &PropertyColors,
) -> View {
    let mut sections = Vec::new();

    // Box model diagram (always shown)
    sections.push(box_model_diagram(data, colors));

    sections.push(collapsible_section("Dimensions", expanded, colors, {
        let mut rows = vec![
            prop_row("Width", &fmt_px(data.bounds.width), colors),
            prop_row("Height", &fmt_px(data.bounds.height), colors),
            prop_row("X", &fmt_px(data.bounds.x), colors),
            prop_row("Y", &fmt_px(data.bounds.y), colors),
        ];
        if data.position != lumina::Position::default() {
            rows.push(prop_row("Position", &fmt_debug(&data.position), colors));
        }
        rows
    }));

    sections.push(collapsible_section("Spacing", expanded, colors, {
        let mut rows = vec![
            prop_row("Padding", &fmt_edges(&data.padding), colors),
            prop_row("Margin", &fmt_edges(&data.margin), colors),
        ];
        if let Some(gap) = data.gap {
            rows.push(prop_row("Gap", &fmt_px(gap), colors));
        }
        rows
    }));

    sections.push(collapsible_section("Flex Layout", expanded, colors, {
        vec![
            prop_row("Direction", &fmt_debug(&data.flex_direction), colors),
            prop_row("Justify", &fmt_debug(&data.justify_content), colors),
            prop_row("Align", &fmt_debug(&data.align_items), colors),
        ]
    }));

    vstack(sections).gap(Space::Sm).build()
}

// =============================================================================
// Style Tab
// =============================================================================

fn style_tab(
    data: &InspectorData,
    expanded: &Signal<HashSet<&'static str>>,
    colors: &PropertyColors,
) -> View {
    let mut sections = Vec::new();

    sections.push(collapsible_section("Appearance", expanded, colors, {
        let mut rows = Vec::new();
        if let Some(bg) = data.background {
            rows.push(color_row("Background", bg, colors));
        }
        if let Some(radii) = data.corner_radii {
            if radii.iter().all(|r| (*r - radii[0]).abs() < 0.01) {
                rows.push(prop_row("Corner Radius", &fmt_px(radii[0]), colors));
            } else {
                rows.push(prop_row("Corner Radii", &fmt_corners(&radii), colors));
            }
        }
        if let Some(opacity) = data.opacity {
            rows.push(prop_row(
                "Opacity",
                &format!("{:.0}%", opacity * 100.0),
                colors,
            ));
        }
        if !data.shape_name.is_empty() && data.shape_name != "RoundedRect" {
            rows.push(prop_row("Shape", &data.shape_name, colors));
        }
        if rows.is_empty() {
            rows.push(empty_section_label("No appearance properties", colors));
        }
        rows
    }));

    sections.push(collapsible_section("Borders", expanded, colors, {
        let labels = ["Top", "Right", "Bottom", "Left"];
        let mut rows = Vec::new();
        for (i, &side) in labels.iter().enumerate() {
            if let Some((width, color)) = data.borders[i] {
                rows.push(border_row(side, width, color, colors));
            }
        }
        if rows.is_empty() {
            rows.push(empty_section_label("No borders", colors));
        }
        rows
    }));

    sections.push(collapsible_section("Shadow", expanded, colors, {
        let mut rows = Vec::new();
        if let Some(softness) = data.shadow_softness {
            rows.push(prop_row("Softness", &fmt_px(softness), colors));
        }
        if let Some(color) = data.shadow_color {
            rows.push(color_row("Color", color, colors));
        }
        if let Some(offset) = data.shadow_offset {
            rows.push(prop_row(
                "Offset",
                &format!("{}, {}", fmt_num(offset[0]), fmt_num(offset[1])),
                colors,
            ));
        }
        if rows.is_empty() {
            rows.push(empty_section_label("No shadow", colors));
        }
        rows
    }));

    sections.push(collapsible_section("Transform", expanded, colors, {
        let mut rows = Vec::new();
        if let Some(z) = data.z_index {
            rows.push(prop_row("Z-Index", &fmt_num(z), colors));
        }
        if let Some(rot) = data.rotation {
            rows.push(prop_row("Rotation", &format!("{:.1}\u{00B0}", rot), colors));
        }
        if let Some(skew) = data.skew_x {
            rows.push(prop_row("Skew X", &format!("{:.2}", skew), colors));
        }
        if let Some(translation) = data.translation {
            rows.push(prop_row(
                "Translation",
                &format!("{}, {}", fmt_num(translation[0]), fmt_num(translation[1])),
                colors,
            ));
        }
        if rows.is_empty() {
            rows.push(empty_section_label("No transforms", colors));
        }
        rows
    }));

    vstack(sections).gap(Space::Sm).build()
}

// =============================================================================
// State Tab
// =============================================================================

fn state_tab(
    data: &InspectorData,
    expanded: &Signal<HashSet<&'static str>>,
    colors: &PropertyColors,
) -> View {
    let mut sections = Vec::new();

    sections.push(collapsible_section("Accessibility", expanded, colors, {
        match &data.a11y {
            Some(a11y) => a11y_rows(a11y, colors),
            None => vec![empty_section_label("No accessibility attributes", colors)],
        }
    }));

    sections.push(collapsible_section("Text", expanded, colors, {
        match &data.text_info {
            Some(text) => text_rows(text, colors),
            None => vec![empty_section_label("No text content", colors)],
        }
    }));

    sections.push(collapsible_section("Element", expanded, colors, {
        let mut rows = vec![
            prop_row("View ID", &data.view_id.0.to_string(), colors),
            prop_row("Children", &data.children_count.to_string(), colors),
        ];
        if let Some(path) = &data.path {
            rows.push(prop_row("Path", path, colors));
        }
        if data.gradient_enabled {
            rows.push(prop_row("Gradient", "Enabled", colors));
        }
        if let Some(mat_id) = data.material_id {
            rows.push(prop_row("Material", &mat_id.to_string(), colors));
        }
        if let Some(tex_id) = data.texture_id {
            rows.push(prop_row("Texture ID", &tex_id.to_string(), colors));
        }
        if let Some(mix) = data.texture_mix {
            rows.push(prop_row(
                "Texture Mix",
                &format!("{:.0}%", mix * 100.0),
                colors,
            ));
        }
        rows
    }));

    vstack(sections).gap(Space::Sm).build()
}

// =============================================================================
// Accessibility rows
// =============================================================================

fn a11y_rows(a11y: &A11yInspectorData, colors: &PropertyColors) -> Vec<View> {
    let mut rows = vec![prop_row("Role", &a11y.role, colors)];

    if let Some(lbl) = &a11y.label {
        rows.push(prop_row("Label", lbl, colors));
    }
    if let Some(val) = &a11y.value {
        rows.push(prop_row("Value", val, colors));
    }
    if a11y.disabled {
        rows.push(prop_row("Disabled", "true", colors));
    }
    if let Some(expanded) = a11y.expanded {
        rows.push(prop_row("Expanded", &expanded.to_string(), colors));
    }
    if let Some(selected) = a11y.selected {
        rows.push(prop_row("Selected", &selected.to_string(), colors));
    }
    if let Some(checked) = a11y.checked {
        rows.push(prop_row("Checked", &checked.to_string(), colors));
    }
    rows
}

// =============================================================================
// Text rows
// =============================================================================

fn text_rows(text: &TextInspectorData, colors: &PropertyColors) -> Vec<View> {
    let content_display = if text.content.len() > 40 {
        format!(
            "\"{}…\"",
            &text.content[..text.content.floor_char_boundary(40)]
        )
    } else {
        format!("\"{}\"", text.content)
    };

    let mut rows = vec![
        prop_row("Content", &content_display, colors),
        prop_row("Font Size", &fmt_px(text.font_size), colors),
        color_row("Color", text.color, colors),
    ];

    if let Some(family) = &text.font_family {
        rows.push(prop_row("Font Family", family, colors));
    }
    if let Some(weight) = &text.font_weight {
        rows.push(prop_row("Weight", weight, colors));
    }
    if let Some(lh) = text.line_height {
        rows.push(prop_row("Line Height", &fmt_px(lh), colors));
    }
    if text.letter_spacing.abs() > 0.01 {
        rows.push(prop_row(
            "Letter Spacing",
            &fmt_px(text.letter_spacing),
            colors,
        ));
    }
    rows
}

// =============================================================================
// Box model diagram
// =============================================================================
//
// The only type in these panels that names a pixel. The numbers here are
// geometry, not prose: they sit inside nested rings a few pixels tall, the way
// tick labels sit on a chart axis, and they fall below the ramp's legibility
// floor because the diagram is read as a picture rather than as text. A tier
// would size them for reading and burst the rings.

/// Renders a Chrome-style nested box model diagram showing margin, padding,
/// and content dimensions.
fn box_model_diagram(data: &InspectorData, colors: &PropertyColors) -> View {
    let [pt, pr, pb, pl] = data.padding;
    let [mt, mr, mb, ml] = data.margin;
    let w = data.bounds.width;
    let h = data.bounds.height;

    // Content box (innermost)
    let content_box = View::new()
        .style(
            Style::new()
                .background(colors.content_color)
                .corner_radius(Radius::Px(2.0))
                .center()
                .padding(Space::Px(6.0))
                .min_height(24.0),
        )
        .children([label(format!("{} \u{00D7} {}", fmt_num(w), fmt_num(h)))
            .font_size(10.0)
            .color(colors.text_primary)
            .build()]);

    // Padding box (middle)
    let padding_box = box_level(
        "padding",
        colors.padding_color,
        [pt, pr, pb, pl],
        content_box,
        colors,
    );

    // Margin box (outer)
    let margin_box = box_level(
        "margin",
        colors.margin_color,
        [mt, mr, mb, ml],
        padding_box,
        colors,
    );

    View::new()
        .style(Style::new().padding(Space::Px(4.0)).center())
        .children([margin_box])
}

/// Renders one level of the box model: a labeled container with edge values
/// surrounding an inner view.
fn box_level(
    name: &str,
    bg: Color,
    [top, right, bottom, left]: [f32; 4],
    inner: View,
    colors: &PropertyColors,
) -> View {
    View::new()
        .style(
            Style::new()
                .background(bg)
                .corner_radius(Radius::Px(4.0))
                .column()
                .align(AlignItems::Stretch)
                .gap(Space::Px(1.0))
                .padding(Space::Px(4.0)),
        )
        .children([
            // Top row: name label + top value
            hstack([
                label(name)
                    .font_size(9.0)
                    .color(colors.box_model_label)
                    .build(),
                spacer().build(),
                label(fmt_num(top))
                    .font_size(10.0)
                    .color(colors.box_model_value)
                    .build(),
            ])
            .gap(Space::Sm)
            .build(),
            // Middle row: left value | inner | right value
            hstack([
                label(fmt_num(left))
                    .font_size(10.0)
                    .color(colors.box_model_value)
                    .build(),
                View::new()
                    .style(Style::new().flex_grow(1.0))
                    .children([inner]),
                label(fmt_num(right))
                    .font_size(10.0)
                    .color(colors.box_model_value)
                    .build(),
            ])
            .gap(Space::Sm)
            .align(AlignItems::Center)
            .build(),
            // Bottom row: bottom value (centered)
            View::new()
                .style(Style::new().row().justify(lumina::JustifyContent::Center))
                .children([label(fmt_num(bottom))
                    .font_size(10.0)
                    .color(colors.box_model_value)
                    .build()]),
        ])
}

// =============================================================================
// Collapsible section
// =============================================================================

/// A collapsible section with a clickable header and animated body drawer.
fn collapsible_section(
    title: &'static str,
    expanded_set: &Signal<HashSet<&'static str>>,
    colors: &PropertyColors,
    children: Vec<View>,
) -> View {
    let is_expanded = expanded_set.get().contains(title);
    let section_key = format!("__prop_section_{title}");
    let chevron_key = format!("{section_key}::chevron");
    let body_key = format!("{section_key}::body");

    let header = View::new()
        .key(format!("{section_key}::header"))
        .style(
            Style::new()
                .row()
                .align(AlignItems::Center)
                .gap(Space::Px(6.0))
                .padding_edges(
                    Space::Px(4.0),
                    Space::Px(8.0),
                    Space::Px(4.0),
                    Space::Px(4.0),
                )
                .background(colors.section_header_bg)
                .corner_radius(Radius::Px(4.0))
                .min_height(24.0)
                .cursor(lumina::CursorStyle::Pointer),
        )
        .hover_style(
            StyleOverride::new().background(
                colors
                    .section_header_bg
                    .with_alpha((colors.section_header_bg.a + 0.04).min(1.0)),
            ),
        )
        .transition(Transition::SNAPPY)
        .children([
            disclosure_icon_view(&chevron_key, is_expanded, colors.section_text),
            label(title)
                .tool_tier(TextTier::Footnote)
                .color(colors.section_text)
                .build(),
        ])
        .on_click({
            let signal = expanded_set.clone();
            move || {
                let mut set = signal.get();
                if set.contains(title) {
                    set.remove(title);
                } else {
                    set.insert(title);
                }
                signal.set(set);
            }
        });

    let body = View::new()
        .style(
            Style::new()
                .column()
                .gap(Space::Px(2.0))
                .padding_top(Space::Px(2.0))
                .padding_left(Space::Px(12.0)),
        )
        .children(children);

    let drawer = crate::widgets::collapsible(is_expanded, body)
        .key(body_key)
        .build();

    View::new()
        .key(section_key)
        .style(Style::new().column().gap(Space::Px(0.0)))
        .children([header, drawer])
}

// =============================================================================
// Property row helpers
// =============================================================================

/// A single property row: `name: value` with consistent alignment.
fn prop_row(name: &str, value: &str, colors: &PropertyColors) -> View {
    hstack([
        label(name)
            .tool_tier(TextTier::Callout)
            .color(colors.text_secondary)
            .build(),
        spacer().build(),
        label(value)
            .tool_tier(TextTier::Callout)
            .color(colors.text_value)
            .build(),
    ])
    .gap(Space::Md)
    .padding_edges(Space::Xs, Space::Md, Space::Xs, Space::Px(0.0))
    .build()
    .with_style(|s| s.min_height(22.0))
}

/// Builds a rotating disclosure chevron for collapsible sections.
fn disclosure_icon_view(key: &str, expanded: bool, color: Color) -> View {
    let source = match WidgetIcons::current() {
        Some(icons) => icons.disclosure_right,
        None => IconSource::glyph('\u{25B6}'),
    };
    let key_owned = key.to_string();
    crate::register_post_build(move |ctx| {
        ctx.set_selected(key_owned.clone(), expanded);
    });
    icon(source)
        .size(10.0)
        .color(color)
        .build()
        .key(key.to_string())
        .selected_style(StyleOverride::new().rotation_degrees(90.0))
}

/// `color` as people read it: `#RRGGBB` in sRGB.
fn hex(color: Color) -> String {
    let [r, g, b, _] = color.to_rgba8();
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Property row with a color swatch next to the value.
fn color_row(name: &str, color: Color, colors: &PropertyColors) -> View {
    let hex = hex(color);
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
                .gap(Space::Px(8.0))
                .padding_edges(
                    Space::Px(2.0),
                    Space::Px(8.0),
                    Space::Px(2.0),
                    Space::Px(0.0),
                )
                .min_height(22.0),
        )
        .children([
            label(name)
                .tool_tier(TextTier::Callout)
                .color(colors.text_secondary)
                .build(),
            spacer().build(),
            // Color swatch
            View::new().style(
                Style::new()
                    .width(14.0)
                    .height(14.0)
                    .background(color)
                    .corner_radius(Radius::Px(3.0))
                    .border_left(1.0, colors.swatch_border)
                    .border_top(1.0, colors.swatch_border)
                    .border_right(1.0, colors.swatch_border)
                    .border_bottom(1.0, colors.swatch_border),
            ),
            label(format!("{}{}", hex, alpha_suffix))
                .tool_tier(TextTier::Callout)
                .color(colors.text_value)
                .build(),
        ])
}

/// Property row for a border edge: shows width and color.
fn border_row(side: &str, width: f32, color: Color, colors: &PropertyColors) -> View {
    let hex = hex(color);

    View::new()
        .style(
            Style::new()
                .row()
                .align(AlignItems::Center)
                .gap(Space::Px(8.0))
                .padding_edges(
                    Space::Px(2.0),
                    Space::Px(8.0),
                    Space::Px(2.0),
                    Space::Px(0.0),
                )
                .min_height(22.0),
        )
        .children([
            label(side)
                .tool_tier(TextTier::Callout)
                .color(colors.text_secondary)
                .build(),
            spacer().build(),
            View::new().style(
                Style::new()
                    .width(14.0)
                    .height(14.0)
                    .background(color)
                    .corner_radius(Radius::Px(2.0))
                    .border_left(1.0, colors.swatch_border)
                    .border_top(1.0, colors.swatch_border)
                    .border_right(1.0, colors.swatch_border)
                    .border_bottom(1.0, colors.swatch_border),
            ),
            label(format!("{} \u{00B7} {}", fmt_px(width), hex))
                .tool_tier(TextTier::Callout)
                .color(colors.text_value)
                .build(),
        ])
}

/// Shown when a section has no data.
fn empty_section_label(text: &str, colors: &PropertyColors) -> View {
    View::new()
        .style(Style::new().padding_edges(
            Space::Px(4.0),
            Space::Px(8.0),
            Space::Px(4.0),
            Space::Px(0.0),
        ))
        .children([label(text)
            .tool_tier(TextTier::Caption)
            .color(colors.text_secondary)
            .build()])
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_reads_a_colour_as_it_was_written() {
        for value in [0x0066FF, 0x000000, 0xFFFFFF, 0x808080, 0x123456, 0xFF6600] {
            assert_eq!(hex(Color::hex(value)), format!("#{value:06X}"));
        }
    }
}
