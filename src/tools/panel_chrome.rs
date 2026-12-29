//! Shared panel shell, resize handle, collapsible section, and row chrome for
//! developer-tool panels (`InspectorPanel` and `ProfilerPanel`).

use std::collections::HashSet;

use lumina::{
    AlignItems, Color, CursorStyle, Overflow, Position, Radius, Role, Signal, Style, StyleOverride,
    Transition, View,
};

use crate::icons::WidgetIcons;
use crate::layout::{hstack, label, spacer};
use crate::theme::{Space, TextTier};
use crate::widgets::icon;

use super::{DockSide, ToolText};

/// Visual and geometry inputs for a docked developer-tool panel shell.
pub(super) struct DockedShellConfig {
    pub(super) panel_key: &'static str,
    pub(super) resize_handle_key: &'static str,
    pub(super) dock_side: DockSide,
    pub(super) width: Signal<f32>,
    pub(super) viewport_width: Signal<f32>,
    pub(super) min_width: f32,
    pub(super) max_width_fraction: f32,
    pub(super) panel_bg: Color,
    pub(super) text_color: Color,
    pub(super) accent_border: Color,
    pub(super) shadow_color: Color,
    pub(super) resize_handle_color: Color,
    pub(super) resize_hover_color: Color,
}

/// Builds a docked developer-tool panel shell with inner-edge accent border,
/// directional shadow, and drag-to-resize handle.
pub(super) fn build_docked_shell(config: DockedShellConfig, mut children: Vec<View>) -> View {
    let right_docked = config.dock_side == DockSide::Right;
    let resize_handle = build_resize_handle(
        config.resize_handle_key,
        config.dock_side,
        config.width.clone(),
        config.viewport_width,
        config.min_width,
        config.max_width_fraction,
        config.resize_handle_color,
        config.resize_hover_color,
    );
    children.push(resize_handle);

    let shadow_offset = if right_docked {
        [-6.0, 0.0]
    } else {
        [6.0, 0.0]
    };

    let mut panel_style = Style::new()
        .width(config.width.get())
        .height_percent(100.0)
        .column()
        .gap(Space::Px(0.0))
        .background(config.panel_bg)
        .text_color(config.text_color)
        .overflow(Overflow::Hidden)
        .shadow(16.0, config.shadow_color, shadow_offset);

    panel_style = if right_docked {
        panel_style.border_left(1.0, config.accent_border)
    } else {
        panel_style.border_right(1.0, config.accent_border)
    };

    View::new()
        .key(config.panel_key)
        .style(panel_style)
        .children(children)
}

/// Builds the 6px drag-to-resize handle pinned along the inner edge of a
/// docked tool panel.
#[allow(clippy::too_many_arguments)]
pub(super) fn build_resize_handle(
    key: &'static str,
    dock_side: DockSide,
    width: Signal<f32>,
    viewport_width: Signal<f32>,
    min_width: f32,
    max_width_fraction: f32,
    color: Color,
    hover_color: Color,
) -> View {
    let right_docked = dock_side == DockSide::Right;

    // Position the handle on the inner edge (facing the app content).
    let mut handle_style = Style::new()
        .position(Position::Absolute)
        .top(0.0)
        .bottom(0.0)
        .width(6.0)
        .background(color)
        .cursor(CursorStyle::ColResize);

    handle_style = if right_docked {
        handle_style.left(0.0)
    } else {
        handle_style.right(0.0)
    };

    View::new()
        .key(key)
        .style(handle_style)
        .hover_style(StyleOverride::new().background(hover_color))
        .pressed_style(StyleOverride::new().background(hover_color))
        .transition(Transition::SNAPPY)
        .on_pointer_down(|_: &lumina::PointerEvent| lumina::EventResult::ConsumeAndCapture)
        .on_pointer_move(move |e: &lumina::PointerEvent| {
            if e.buttons_down & 1 != 0 {
                // Compute desired width from absolute cursor position.
                // Using local_x deltas creates a feedback loop because
                // each width change moves the handle, shifting local_x.
                let vw = viewport_width.get();
                let max_w = vw * max_width_fraction;
                let desired = if right_docked { vw - e.x } else { e.x };
                width.set(desired.clamp(min_width, max_w));
            }
            lumina::EventResult::Propagate
        })
        .on_pointer_up(|_: &lumina::PointerEvent| lumina::EventResult::Release)
}

/// Visual spacing and color parameters for [`collapsible_section`].
#[derive(Clone, Copy)]
pub(super) struct CollapsibleSectionStyle {
    pub(super) header_bg: Color,
    pub(super) text_color: Color,
    pub(super) header_gap: Space,
    pub(super) header_padding: [Space; 4],
    pub(super) header_min_height: f32,
    pub(super) body_gap: Space,
    pub(super) body_padding_top: Space,
    pub(super) body_padding_left: Space,
}

/// Builds a collapsible tool section with an accessible button header,
/// rotating disclosure chevron, and animated body drawer.
pub(super) fn collapsible_section(
    key_prefix: &str,
    title: &'static str,
    expanded_set: &Signal<HashSet<&'static str>>,
    style: CollapsibleSectionStyle,
    children: Vec<View>,
) -> View {
    let is_expanded = expanded_set.get().contains(title);
    let section_key = format!("{key_prefix}{title}");
    let chevron_key = format!("{section_key}::chevron");
    let body_key = format!("{section_key}::body");

    let [pad_top, pad_right, pad_bottom, pad_left] = style.header_padding;
    let header = View::new()
        .key(format!("{section_key}::header"))
        .style(
            Style::new()
                .row()
                .align(AlignItems::Center)
                .gap(style.header_gap)
                .padding_edges(pad_top, pad_right, pad_bottom, pad_left)
                .background(style.header_bg)
                .corner_radius(Radius::Px(4.0))
                .min_height(style.header_min_height)
                .cursor(CursorStyle::Pointer),
        )
        .hover_style(
            StyleOverride::new().background(
                style
                    .header_bg
                    .with_alpha((style.header_bg.alpha() + 0.04).min(1.0)),
            ),
        )
        .transition(Transition::SNAPPY)
        .role(Role::Button)
        .label(format!("Toggle {title} section"))
        .children([
            disclosure_icon(&chevron_key, is_expanded, style.text_color),
            label(title)
                .tool_tier(TextTier::Footnote)
                .color(style.text_color)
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
                .gap(style.body_gap)
                .padding_top(style.body_padding_top)
                .padding_inline_start(style.body_padding_left),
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

/// Builds a single `name: value` property row with right-aligned value text.
pub(super) fn prop_row(
    name: &str,
    value: &str,
    tier: TextTier,
    label_color: Color,
    value_color: Color,
    padding_right: Space,
    min_height: f32,
) -> View {
    hstack([
        label(name).tool_tier(tier).color(label_color).build(),
        spacer().build(),
        label(value)
            .tool_tier(tier)
            .tabular_nums()
            .color(value_color)
            .build(),
    ])
    .gap(Space::Md)
    .padding_edges(Space::Xs, padding_right, Space::Xs, Space::Px(0.0))
    .build()
    .with_style(|s| s.min_height(min_height))
}

/// Builds a close icon view, preferring the ambient SVG icon when available.
pub(super) fn close_icon(color: Color, margin_bottom: f32) -> View {
    let source = WidgetIcons::pick_or(|i| i.close, '\u{00D7}');
    let view = icon(source).size(12.0).color(color).build();
    if margin_bottom > 0.0 {
        view.with_style(|s| s.pointer_events(false).margin_bottom(margin_bottom))
    } else {
        view
    }
}

/// Builds a rotating disclosure chevron for collapsible sections.
pub(super) fn disclosure_icon(key: &str, expanded: bool, color: Color) -> View {
    let source = WidgetIcons::pick_or(|i| i.disclosure_right, '\u{25B6}');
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collapsible_section_header_sets_button_role_and_label() {
        let expanded = Signal::new(HashSet::from(["Dimensions"]));
        let view = collapsible_section(
            "__prop_section_",
            "Dimensions",
            &expanded,
            CollapsibleSectionStyle {
                header_bg: Color::srgba(0.2, 0.2, 0.2, 1.0),
                text_color: Color::WHITE,
                header_gap: Space::Px(6.0),
                header_padding: [
                    Space::Px(4.0),
                    Space::Px(8.0),
                    Space::Px(4.0),
                    Space::Px(4.0),
                ],
                header_min_height: 24.0,
                body_gap: Space::Px(2.0),
                body_padding_top: Space::Px(2.0),
                body_padding_left: Space::Px(12.0),
            },
            vec![],
        );

        let header = &view.child_views()[0];
        let a11y = header.a11y();
        assert_eq!(a11y.role, Role::Button);
        assert_eq!(a11y.label.as_deref(), Some("Toggle Dimensions section"));
    }
}
