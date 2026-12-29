//! Section builders for the 5 linked visual lenses of [`TraceScopePanel`].

use lumina::{
    AlignItems, Color, CursorStyle, JustifyContent, Overflow, Position, Radius, Role, Style, View,
    clone,
};
use lumina_devtools::trace::{
    FrameSummary, IndexedSpan, SpanHotspot, StateSwimlaneEvent, SwimlaneTrack, TraceLevel,
    TraceSession, WireframeNode,
};

use crate::icons::WidgetIcons;
use crate::layout::{divider, hstack, label, spacer, vstack};
use crate::overlay::Tooltip;
use crate::theme::{Space, TextTier, accessible_ink};
use crate::widgets::{
    ScrollAxis, ScrollbarGutter, icon_button, panel, scroll_view, segmented_control_controlled,
    text_input,
};

use super::ToolText;
use super::trace_scope_panel::{
    FlamegraphViewMode, TraceScopeColors, TraceScopeState, WireframeLayer, format_signed_us,
    format_us,
};

const MAX_FILMSTRIP_BARS: usize = 160;
const FILMSTRIP_HEIGHT: f32 = 64.0;
const MAX_WIREFRAME_BOXES: usize = 300;
const MAX_SWIMLANE_PILLS_PER_TRACK: usize = 40;

// =============================================================================
// Lens 1: Frame Filmstrip & Anomaly Pins
// =============================================================================

pub(super) fn build_filmstrip(
    state: &TraceScopeState,
    session: &TraceSession,
    selected_idx: usize,
    colors: &TraceScopeColors,
) -> View {
    let frames = session.frames();
    let budget_us = session.budget_us().max(1);
    let max_us = frames
        .iter()
        .map(|f| f.duration_us)
        .max()
        .unwrap_or(budget_us)
        .max(budget_us.saturating_mul(12) / 10);

    // Window around selected_idx when captures exceed MAX_FILMSTRIP_BARS.
    let total = frames.len();
    let (start, end) = if total <= MAX_FILMSTRIP_BARS {
        (0, total)
    } else {
        let half = MAX_FILMSTRIP_BARS / 2;
        let s = selected_idx
            .saturating_sub(half)
            .min(total - MAX_FILMSTRIP_BARS);
        (s, s + MAX_FILMSTRIP_BARS)
    };

    let mut bars = Vec::with_capacity(end.saturating_sub(start));
    for (offset, frame) in frames[start..end].iter().enumerate() {
        let idx = start + offset;
        let is_selected = idx == selected_idx;
        let ratio = (frame.duration_us as f32 / max_us as f32).clamp(0.08, 1.0);
        let bar_h = (ratio * FILMSTRIP_HEIGHT).max(3.0);
        let bar_color = if is_selected {
            colors.text
        } else if frame.duration_us > budget_us {
            colors.error
        } else {
            colors.phase_color(frame.dominant_phase)
        };

        let pin_color = frame
            .anomalies
            .first()
            .map(|a| colors.anomaly_color(a.kind));

        let pin = if let Some(c) = pin_color {
            View::new().style(
                Style::new()
                    .width(5.0)
                    .height(5.0)
                    .corner_radius(Radius::Full)
                    .background(c)
                    .flex_shrink(0.0),
            )
        } else {
            View::new().style(Style::new().width(5.0).height(5.0).flex_shrink(0.0))
        };

        let bar = View::new().style(
            Style::new()
                .width(8.0)
                .height(bar_h)
                .corner_radius(Radius::Px(2.0))
                .background(bar_color)
                .flex_shrink(0.0),
        );

        let bar_label = format!(
            "Frame #{} ({})",
            frame.frame_number,
            format_us(frame.duration_us)
        );
        let tip_text = if let Some(first) = frame.anomalies.first() {
            format!("{bar_label} · {}", first.label)
        } else {
            bar_label.clone()
        };

        let col = colors.interactive_chrome(
            vstack([pin, spacer().into(), bar])
                .gap(Space::Px(2.0))
                .build()
                .key(format!("ts_bar_{idx}"))
                .role(Role::Button)
                .label(bar_label)
                .a11y_selected(is_selected)
                .with_style(|s| {
                    let mut st = s
                        .width(10.0)
                        .height(FILMSTRIP_HEIGHT + 12.0)
                        .align(AlignItems::Center)
                        .justify(JustifyContent::End)
                        .cursor(CursorStyle::Pointer)
                        .corner_radius(Radius::Px(2.0))
                        .flex_shrink(0.0);
                    if is_selected {
                        st = st.background(colors.selection);
                    }
                    st
                })
                .on_click(clone!([state => s], move || {
                    s.select_frame_index(idx);
                })),
        );
        bars.push(Tooltip::new(tip_text).trigger(col).build());
    }

    let budget_y =
        ((1.0 - (budget_us as f32 / max_us as f32).clamp(0.0, 1.0)) * FILMSTRIP_HEIGHT) + 10.0;
    let budget_line = View::new().style(
        Style::new()
            .position(Position::Absolute)
            .top(budget_y)
            .left(0.0)
            .right(0.0)
            .height(1.0)
            .background(colors.warning.with_alpha(0.55)),
    );
    let budget_ink = accessible_ink(colors.warning, colors.surface_elevated, 4.5);
    let budget_tag = label(format!("{} budget", format_us(budget_us)))
        .tool_tier(TextTier::Footnote)
        .tabular_nums()
        .color(budget_ink)
        .build()
        .with_style(|s| {
            s.position(Position::Absolute)
                .top((budget_y - 14.0).max(2.0))
                .right(8.0)
                .padding_vh(Space::Px(1.0), Space::Xs)
                .background(colors.surface_elevated)
                .corner_radius(Radius::Px(3.0))
        });

    let strip_row = hstack(bars)
        .gap(Space::Px(3.0))
        .build()
        .with_style(|s| s.align(AlignItems::End));

    let strip_h = FILMSTRIP_HEIGHT + 20.0;
    View::new()
        .role(Role::Group)
        .label("Frame filmstrip")
        .style(
            Style::new()
                .position(Position::Relative)
                .width_percent(100.0)
                .height(strip_h)
                .flex_shrink(0.0)
                .padding_vh(Space::Px(4.0), Space::Sm)
                .background(colors.surface_elevated)
                .overflow(Overflow::Hidden),
        )
        .children([strip_row, budget_line, budget_tag])
}

// =============================================================================
// Lens 2: CPU/GPU Flamegraph + Span-Pinned Events + Baseline Ghost Diff
// =============================================================================

#[allow(clippy::too_many_arguments)]
pub(super) fn build_flamegraph_pane(
    state: &TraceScopeState,
    session: &TraceSession,
    baseline_session: Option<&TraceSession>,
    selected_idx: usize,
    selected_span: Option<u64>,
    mode: FlamegraphViewMode,
    span_filter: &str,
    show_ghost: bool,
    colors: &TraceScopeColors,
) -> View {
    let Some(frame) = session.frame(selected_idx) else {
        return pane_card(
            "CPU / GPU Flamegraph",
            label("No frame selected")
                .tool_tier(TextTier::Caption)
                .color(colors.text_secondary)
                .build(),
            colors,
        );
    };

    let baseline = baseline_session
        .map(TraceSession::baseline)
        .unwrap_or_else(|| session.baseline());
    let filter_spec = parse_span_filter(span_filter);

    let mode_picker = segmented_control_controlled(
        &FlamegraphViewMode::LABELS,
        Some(mode.to_index()),
        clone!([state => s], move |idx| {
            s.flamegraph_mode.set(FlamegraphViewMode::from_index(idx));
        }),
    )
    .key("ts_fg_mode")
    .build();

    let filter_box = text_input(&state.span_filter)
        .key("ts_fg_filter")
        .placeholder("Filter spans…")
        .build()
        .with_style(|s| s.width(150.0).flex_shrink(0.0));

    let header_controls = hstack([filter_box, mode_picker])
        .gap(Space::Xs)
        .build()
        .with_style(|s| s.align(AlignItems::Center).flex_shrink(0.0));

    let mut rows: Vec<View> = Vec::new();
    let header = match mode {
        FlamegraphViewMode::Frame => {
            let frame_us = frame.duration_us.max(1);
            for span in &frame.spans {
                if !span_matches_filter(span, &filter_spec) {
                    continue;
                }
                rows.push(build_span_row(
                    state,
                    span,
                    frame_us,
                    selected_span == Some(span.wire_id),
                    show_ghost
                        .then(|| baseline.median_span_us.get(&span.name).copied())
                        .flatten(),
                    colors,
                ));
            }
            if rows.is_empty() && !span_filter.trim().is_empty() {
                rows.push(
                    label(format!("No spans match \"{}\"", span_filter.trim()))
                        .tool_tier(TextTier::Footnote)
                        .color(colors.text_tertiary)
                        .build()
                        .with_style(|s| s.padding(Space::Sm)),
                );
            }

            // Aligned GPU pass track
            if !frame.gpu_passes.is_empty() {
                rows.push(divider().build());
                let pass_count = frame.gpu_passes.len();
                let pass_word = if pass_count == 1 { "pass" } else { "passes" };
                let gpu_header = format!(
                    "GPU Track ({pass_count} {pass_word} · {})",
                    format_us(frame.gpu_total_us.unwrap_or(0.0).round().max(0.0) as u64)
                );
                rows.push(
                    label(&gpu_header)
                        .tool_tier(TextTier::Footnote)
                        .tabular_nums()
                        .color(colors.text_secondary)
                        .build()
                        .with_style(|s| s.padding_top(Space::Px(2.0))),
                );
                let gpu_total = frame.gpu_total_us.unwrap_or(1.0).max(1.0);
                for pass in &frame.gpu_passes {
                    let pct = ((pass.gpu_us / gpu_total) as f32).clamp(0.04, 1.0) * 100.0;
                    let pass_dur = format_us(pass.gpu_us.round().max(0.0) as u64);
                    rows.push(
                        hstack([
                            label(&pass.label)
                                .tool_tier(TextTier::Footnote)
                                .color(colors.text)
                                .build()
                                .with_style(|s| s.width(120.0).flex_shrink(0.0)),
                            View::new()
                                .style(
                                    Style::new()
                                        .flex_grow(1.0)
                                        .height(10.0)
                                        .background(colors.surface)
                                        .corner_radius(Radius::Px(2.0))
                                        .overflow(Overflow::Hidden),
                                )
                                .child(
                                    View::new().style(
                                        Style::new()
                                            .width_percent(pct)
                                            .height_percent(100.0)
                                            .background(colors.phase_compositor),
                                    ),
                                ),
                            hstack([
                                spacer().into(),
                                label(pass_dur)
                                    .tool_tier(TextTier::Footnote)
                                    .tabular_nums()
                                    .color(colors.text_secondary)
                                    .build(),
                            ])
                            .build()
                            .with_style(|s| s.width(64.0).flex_shrink(0.0)),
                        ])
                        .gap(Space::Sm)
                        .build()
                        .with_style(|s| s.align(AlignItems::Center)),
                    );
                }
            }

            // Selected span detail & pinned event chips
            if let Some(sid) = selected_span
                && let Some(span) = frame.spans.iter().find(|s| s.wire_id == sid)
            {
                rows.push(divider().build());
                rows.push(build_span_detail(span, colors));
            }

            format!(
                "Flamegraph · Frame #{} ({})",
                frame.frame_number,
                format_us(frame.duration_us)
            )
        }
        FlamegraphViewMode::Hotspots => {
            let hotspots = session.hotspots();
            let max_self = hotspots
                .iter()
                .map(|h| h.self_us.max(h.total_us))
                .max()
                .unwrap_or(1)
                .max(1);
            for h in hotspots.iter().take(60) {
                if !hotspot_matches_filter(h, &filter_spec) {
                    continue;
                }
                let base_med = baseline_session
                    .and_then(|b| b.baseline().median_span_us.get(&h.name).copied());
                rows.push(build_hotspot_row(h, max_self, base_med, colors));
            }
            if rows.is_empty() {
                rows.push(
                    label("No span hotspots match this filter")
                        .tool_tier(TextTier::Footnote)
                        .color(colors.text_tertiary)
                        .build()
                        .with_style(|s| s.padding(Space::Sm)),
                );
            }
            format!("Hotspots · All {} frames", session.frames().len())
        }
    };

    pane_card_with_trailing(
        &header,
        Some(header_controls),
        scroll_view(vstack(rows).gap(Space::Px(3.0)).padding(Space::Sm).build())
            .controller(&state.flamegraph_scroll)
            .fill()
            .build()
            .with_style(|s| {
                s.flex_grow(1.0)
                    .min_height(0.0)
                    .min_width(0.0)
                    .overflow(Overflow::Hidden)
            }),
        colors,
    )
}

struct SpanFilterSpec {
    min_us: Option<u64>,
    needle: String,
}

fn parse_span_filter(raw: &str) -> SpanFilterSpec {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix('>') {
        let r = rest.trim().to_lowercase();
        if let Some(ms_str) = r.strip_suffix("ms")
            && let Ok(ms) = ms_str.trim().parse::<f64>()
        {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            return SpanFilterSpec {
                min_us: Some((ms.max(0.0) * 1000.0) as u64),
                needle: String::new(),
            };
        }
        if let Some(us_str) = r.strip_suffix("us").or_else(|| r.strip_suffix("µs"))
            && let Ok(us) = us_str.trim().parse::<u64>()
        {
            return SpanFilterSpec {
                min_us: Some(us),
                needle: String::new(),
            };
        }
    }
    SpanFilterSpec {
        min_us: None,
        needle: trimmed.to_lowercase(),
    }
}

fn span_matches_filter(span: &IndexedSpan, spec: &SpanFilterSpec) -> bool {
    if let Some(min_us) = spec.min_us {
        return span.duration_us >= min_us;
    }
    if spec.needle.is_empty() {
        return true;
    }
    span.name.to_lowercase().contains(&spec.needle)
        || span.target.to_lowercase().contains(&spec.needle)
        || span
            .pinned_events
            .iter()
            .any(|e| e.message.to_lowercase().contains(&spec.needle))
}

fn hotspot_matches_filter(h: &SpanHotspot, spec: &SpanFilterSpec) -> bool {
    if let Some(min_us) = spec.min_us {
        return h.max_us >= min_us || h.self_us >= min_us;
    }
    if spec.needle.is_empty() {
        return true;
    }
    h.name.to_lowercase().contains(&spec.needle) || h.target.to_lowercase().contains(&spec.needle)
}

fn build_hotspot_row(
    h: &SpanHotspot,
    max_us: u64,
    baseline_med_us: Option<u64>,
    colors: &TraceScopeColors,
) -> View {
    let pct = ((h.self_us as f32 / max_us as f32) * 100.0).clamp(2.0, 100.0);
    let bar_color = colors.phase_color(h.phase);
    let delta_tag = baseline_med_us
        .filter(|&m| m > 0)
        .map(|m| {
            let d = i64::try_from(h.median_us)
                .unwrap_or(i64::MAX)
                .saturating_sub(i64::try_from(m).unwrap_or(i64::MAX));
            format!(" · Δ{}", format_signed_us(d))
        })
        .unwrap_or_default();
    let summary = format!(
        "self {} · total {} · ×{} · p95 {}{delta_tag}",
        format_us(h.self_us),
        format_us(h.total_us),
        h.calls,
        format_us(h.p95_us),
    );
    View::new()
        .style(
            Style::new()
                .position(Position::Relative)
                .width_percent(100.0)
                .min_height(22.0)
                .border(1.0, colors.border.with_alpha(0.35))
                .corner_radius(Radius::Px(3.0))
                .overflow(Overflow::Hidden)
                .flex_shrink(0.0),
        )
        .children([
            View::new().style(
                Style::new()
                    .position(Position::Absolute)
                    .left(0.0)
                    .top(0.0)
                    .height_percent(100.0)
                    .width_percent(pct)
                    .background(bar_color.with_alpha(0.24)),
            ),
            hstack([
                label(&h.name)
                    .tool_tier(TextTier::Footnote)
                    .color(colors.text)
                    .truncate()
                    .build()
                    .with_style(|s| s.flex_grow(1.0).min_width(0.0)),
                label(summary)
                    .tool_tier(TextTier::Footnote)
                    .tabular_nums()
                    .color(colors.text_secondary)
                    .build()
                    .with_style(|s| s.flex_shrink(0.0)),
            ])
            .gap(Space::Sm)
            .build()
            .with_style(|s| {
                s.width_percent(100.0)
                    .padding_vh(Space::Px(2.0), Space::Xs)
                    .align(AlignItems::Center)
            }),
        ])
}

fn build_span_row(
    state: &TraceScopeState,
    span: &IndexedSpan,
    frame_us: u64,
    is_selected: bool,
    baseline_median_us: Option<u64>,
    colors: &TraceScopeColors,
) -> View {
    let indent_px = f32::from(span.depth.min(8)) * 12.0;
    let left_pct = ((span.start_offset_us as f32 / frame_us as f32) * 100.0).clamp(0.0, 96.0);
    let width_pct =
        ((span.duration_us as f32 / frame_us as f32) * 100.0).clamp(2.5, 100.0 - left_pct);
    let bar_color = colors.phase_color(span.phase);

    let delta_tag = baseline_median_us
        .filter(|&med| med > 0 && span.duration_us.abs_diff(med) > 100)
        .map(|med| {
            let d = i64::try_from(span.duration_us)
                .unwrap_or(i64::MAX)
                .saturating_sub(i64::try_from(med).unwrap_or(i64::MAX));
            format!(" ({})", format_signed_us(d))
        });

    let pin_tag = if span.pinned_events.is_empty() {
        String::new()
    } else {
        format!(" · {} ev", span.pinned_events.len())
    };

    let title = format!(
        "{} — {}{}{}",
        span.name,
        format_us(span.duration_us),
        delta_tag.as_deref().unwrap_or(""),
        pin_tag
    );

    let mut bar_children = vec![
        View::new().style(
            Style::new()
                .position(Position::Absolute)
                .left_percent(left_pct)
                .top(0.0)
                .height_percent(100.0)
                .width_percent(width_pct)
                .background(bar_color.with_alpha(if is_selected { 0.42 } else { 0.26 }))
                .corner_radius(Radius::Px(2.0)),
        ),
    ];

    // Median baseline ghost rail along the bottom edge (never slices through label text)
    if let Some(med) = baseline_median_us
        && med > 0
    {
        let med_pct = ((med as f32 / frame_us as f32) * 100.0).clamp(1.5, 100.0 - left_pct);
        bar_children.push(
            View::new().style(
                Style::new()
                    .position(Position::Absolute)
                    .left_percent(left_pct)
                    .bottom(0.0)
                    .height(2.5)
                    .width_percent(med_pct)
                    .background(colors.text.with_alpha(0.75)),
            ),
        );
    }

    bar_children.push(
        label(&title)
            .tool_tier(TextTier::Footnote)
            .tabular_nums()
            .color(colors.text)
            .build()
            .with_style(|s| s.padding_vh(Space::Px(2.0), Space::Xs).min_width(0.0)),
    );

    let wire_id = span.wire_id;
    colors.interactive_chrome(
        View::new()
            .key(format!("ts_span_{wire_id}"))
            .role(Role::Button)
            .label(title)
            .a11y_selected(is_selected)
            .style(
                Style::new()
                    .position(Position::Relative)
                    .width_percent(100.0)
                    .min_height(21.0)
                    .padding_left(Space::Px(indent_px))
                    .cursor(CursorStyle::Pointer)
                    .border(
                        1.0,
                        if is_selected {
                            colors.primary
                        } else {
                            colors.border.with_alpha(0.35)
                        },
                    )
                    .corner_radius(Radius::Px(3.0))
                    .overflow(Overflow::Hidden)
                    .flex_shrink(0.0),
            )
            .children(bar_children)
            .on_click(clone!([state => s], move || {
                s.selected_span.set(Some(wire_id));
            })),
    )
}

fn build_span_detail(span: &IndexedSpan, colors: &TraceScopeColors) -> View {
    let mut lines = vec![
        label(format!("{} · {}", span.name, span.target))
            .tool_tier(TextTier::Caption)
            .color(colors.primary)
            .build(),
    ];
    if !span.fields.is_empty() {
        let joined = span
            .fields
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("  ");
        lines.push(
            label(&joined)
                .tool_tier(TextTier::Footnote)
                .tabular_nums()
                .color(colors.text_secondary)
                .build(),
        );
    }
    for ev in span.pinned_events.iter().take(12) {
        let fields_str = ev
            .fields
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(", ");
        let level_color = match ev.level {
            TraceLevel::Error => colors.error,
            TraceLevel::Warn => colors.warning,
            TraceLevel::Info => colors.text,
            TraceLevel::Debug | TraceLevel::Trace => colors.text_secondary,
        };
        let line = if fields_str.is_empty() {
            format!(
                "+{} [{}] {}",
                format_us(ev.offset_us),
                ev.level.as_str(),
                ev.message
            )
        } else {
            format!(
                "+{} [{}] {} ({fields_str})",
                format_us(ev.offset_us),
                ev.level.as_str(),
                ev.message
            )
        };
        lines.push(
            label(&line)
                .tool_tier(TextTier::Footnote)
                .tabular_nums()
                .color(level_color)
                .build(),
        );
    }
    vstack(lines)
        .gap(Space::Px(2.0))
        .padding(Space::Sm)
        .build()
        .with_style(|s| {
            s.background(colors.surface_elevated)
                .border(1.0, colors.border.with_alpha(0.5))
                .corner_radius(Radius::Sm)
        })
}

// =============================================================================
// Lens 3: Spatial Wireframe Heatmap
// =============================================================================

pub(super) fn build_wireframe_pane(
    state: &TraceScopeState,
    session: &TraceSession,
    selected_idx: usize,
    layer: WireframeLayer,
    selected_view_id: Option<u64>,
    colors: &TraceScopeColors,
) -> View {
    let Some(frame) = session.frame(selected_idx) else {
        return pane_card(
            "Spatial Wireframe Heatmap",
            label("No frame selected")
                .tool_tier(TextTier::Caption)
                .color(colors.text_secondary)
                .build(),
            colors,
        );
    };

    let wf_nodes = session.wireframe_for_frame(selected_idx);

    let layer_picker = segmented_control_controlled(
        &WireframeLayer::LABELS,
        Some(layer.to_index()),
        clone!([state => s], move |idx| {
            s.wireframe_layer.set(WireframeLayer::from_index(idx));
        }),
    )
    .key("ts_wf_layer")
    .build();

    let damage_count = frame.damage_rects.len();
    let damage_word = if damage_count == 1 { "rect" } else { "rects" };

    let mut bar_items = vec![layer_picker, spacer().into()];

    if let Some(vid) = selected_view_id {
        let key_name = wf_nodes
            .and_then(|nodes| nodes.iter().find(|n| n.view_id == vid))
            .and_then(|n| n.key)
            .map(|k| session.capture().str_at(k))
            .filter(|s| !s.is_empty());
        let sel_text = match key_name {
            Some(name) => format!("View #{vid} ({name})"),
            None => format!("View #{vid}"),
        };
        bar_items.push(
            label(sel_text)
                .tool_tier(TextTier::Footnote)
                .tabular_nums()
                .color(colors.primary)
                .truncate()
                .build()
                .with_style(|s| s.min_width(0.0)),
        );
        bar_items.push(
            icon_button(
                WidgetIcons::pick_or(|i| i.close, '\u{00D7}'),
                "Clear selected view",
            )
            .on_click(clone!([state => s], move || s.selected_view_id.set(None)))
            .build(),
        );
    }

    let toggles = hstack(bar_items)
        .gap(Space::Sm)
        .build()
        .with_style(|s| s.align(AlignItems::Center).flex_shrink(0.0).min_width(0.0));

    let canvas = build_wireframe_canvas(
        state,
        session,
        frame,
        wf_nodes,
        layer,
        selected_view_id,
        colors,
    );

    let header_meta = label(format!(
        "{}×{} · {damage_count} damage {damage_word}",
        frame.viewport.0, frame.viewport.1,
    ))
    .tool_tier(TextTier::Footnote)
    .tabular_nums()
    .color(colors.text_secondary)
    .truncate()
    .build()
    .with_style(|s| s.flex_shrink(0.0));

    pane_card_with_trailing(
        "Spatial Wireframe Heatmap",
        Some(header_meta),
        vstack([toggles, canvas])
            .gap(Space::Sm)
            .padding(Space::Sm)
            .build()
            .with_style(|s| {
                s.flex_grow(1.0)
                    .min_height(0.0)
                    .min_width(0.0)
                    .overflow(Overflow::Hidden)
            }),
        colors,
    )
}

fn build_wireframe_canvas(
    state: &TraceScopeState,
    session: &TraceSession,
    frame: &FrameSummary,
    nodes: Option<&[WireframeNode]>,
    layer: WireframeLayer,
    selected_view_id: Option<u64>,
    colors: &TraceScopeColors,
) -> View {
    let vp_w = (frame.viewport.0 as f32).max(1.0);
    let vp_h = (frame.viewport.1 as f32).max(1.0);
    let mut children: Vec<View> = Vec::new();

    if let Some(wf) = nodes {
        let parents: std::collections::HashSet<u64> =
            wf.iter().filter_map(|n| n.parent_id).collect();
        for node in wf.iter().take(MAX_WIREFRAME_BOXES) {
            let [x, y, w, h] = node.bounds;
            if w <= 0.0 || h <= 0.0 {
                continue;
            }
            let is_leaf = !parents.contains(&node.view_id);
            let is_sel = selected_view_id == Some(node.view_id);
            let border_color = if is_sel {
                colors.primary
            } else if layer == WireframeLayer::DiffChurn {
                match frame.diff_stats {
                    Some(d) if d.created > 0 => colors.warning.with_alpha(0.70),
                    _ => colors.text_tertiary.with_alpha(0.50),
                }
            } else {
                colors.text_tertiary.with_alpha(0.45)
            };
            let bg = if is_sel {
                colors.selection
            } else {
                Color::TRANSPARENT
            };
            let vid = node.view_id;
            let key_str = node
                .key
                .map(|k| session.capture().str_at(k))
                .filter(|s| !s.is_empty());
            let node_a11y_label = match key_str {
                Some(k) => format!("Wireframe view {k} ({w:.0}×{h:.0})"),
                None => format!("Wireframe view #{vid} ({w:.0}×{h:.0})"),
            };

            let mut box_view = colors.interactive_chrome(
                View::new()
                    .key(format!("ts_wf_{vid}"))
                    .role(Role::Button)
                    .label(node_a11y_label)
                    .a11y_selected(is_sel)
                    .style(
                        Style::new()
                            .position(Position::Absolute)
                            .left_percent((x / vp_w * 100.0).clamp(0.0, 100.0))
                            .top_percent((y / vp_h * 100.0).clamp(0.0, 100.0))
                            .width_percent((w / vp_w * 100.0).clamp(0.5, 100.0))
                            .height_percent((h / vp_h * 100.0).clamp(0.5, 100.0))
                            .border(if is_sel { 1.5 } else { 1.0 }, border_color)
                            .background(bg)
                            .align(AlignItems::Start)
                            .justify(JustifyContent::Start)
                            .overflow(Overflow::Hidden)
                            .cursor(CursorStyle::Pointer),
                    )
                    .on_click(clone!([state => s], move || {
                        s.selected_view_id.set(Some(vid));
                        if let Some(cb) = s.callbacks.borrow().on_select_view.clone() {
                            cb(vid);
                        }
                    })),
            );
            if is_leaf
                && let Some(k) = key_str
                && (w / vp_w) >= 0.16
                && (h / vp_h) >= 0.08
            {
                box_view = box_view.child(
                    label(k)
                        .tool_tier(TextTier::Footnote)
                        .color(colors.text_secondary)
                        .truncate()
                        .build()
                        .with_style(|s| {
                            s.width_percent(100.0)
                                .padding_vh(Space::Px(3.0), Space::Px(5.0))
                        }),
                );
            }
            children.push(box_view);
        }
    }

    if layer == WireframeLayer::Damage {
        let badge_bg = colors.surface_elevated.with_alpha(0.88);
        let badge_ink = colors.ink_on(badge_bg);
        for (i, &[x, y, w, h]) in frame.damage_rects.iter().enumerate() {
            if w <= 0.0 || h <= 0.0 {
                continue;
            }
            let mut dmg_box = View::new().key(format!("ts_dmg_{i}")).style(
                Style::new()
                    .position(Position::Absolute)
                    .left_percent((x / vp_w * 100.0).clamp(0.0, 100.0))
                    .top_percent((y / vp_h * 100.0).clamp(0.0, 100.0))
                    .width_percent((w / vp_w * 100.0).clamp(1.0, 100.0))
                    .height_percent((h / vp_h * 100.0).clamp(1.0, 100.0))
                    .background(colors.error.with_alpha(0.18))
                    .border(1.5, colors.error.with_alpha(0.85))
                    .overflow(Overflow::Hidden),
            );
            if w >= 120.0 && h >= 28.0 {
                dmg_box = dmg_box.child(
                    label(format!("{w:.0}×{h:.0}"))
                        .tool_tier(TextTier::Footnote)
                        .tabular_nums()
                        .color(badge_ink)
                        .build()
                        .with_style(|s| {
                            s.position(Position::Absolute)
                                .bottom(3.0)
                                .right(4.0)
                                .padding_vh(Space::Px(1.0), Space::Xs)
                                .background(badge_bg)
                                .corner_radius(Radius::Px(3.0))
                        }),
                );
            }
            children.push(dmg_box);
        }
    } else if layer == WireframeLayer::RenderCost && frame.quad_uploads.iter().any(|q| q.has_blur) {
        children.push(
            label("Backdrop blur active in this frame")
                .tool_tier(TextTier::Footnote)
                .color(colors.warning)
                .build()
                .with_style(|s| {
                    s.position(Position::Absolute)
                        .bottom(6.0)
                        .left(6.0)
                        .padding_vh(Space::Px(2.0), Space::Xs)
                        .background(colors.surface_elevated)
                        .border(1.0, colors.warning.with_alpha(0.45))
                        .corner_radius(Radius::Sm)
                }),
        );
    }

    if children.is_empty() {
        children.push(
            label("No wireframe or damage rects captured for this frame")
                .tool_tier(TextTier::Footnote)
                .color(colors.text_tertiary)
                .build(),
        );
    }

    View::new()
        .style(
            Style::new()
                .position(Position::Relative)
                .flex_grow(1.0)
                .min_width(0.0)
                .min_height(120.0)
                .background(colors.surface)
                .border(1.0, colors.border)
                .corner_radius(Radius::Sm)
                .overflow(Overflow::Hidden)
                .justify(JustifyContent::Center)
                .align(AlignItems::Center),
        )
        .children(children)
}

// =============================================================================
// Lens 4: State-Machine & Causal Swimlanes
// =============================================================================

pub(super) fn build_swimlanes_pane(
    state: &TraceScopeState,
    session: &TraceSession,
    selected_idx: usize,
    colors: &TraceScopeColors,
) -> View {
    let custom_tracks = session.custom_swimlane_tracks();
    let mut rows = Vec::with_capacity(SwimlaneTrack::ALL.len() + custom_tracks.len());
    for (track_idx, track) in SwimlaneTrack::ALL.into_iter().enumerate() {
        let events: Vec<&StateSwimlaneEvent> = session
            .swimlanes()
            .iter()
            .filter(|e| e.track == track)
            .take(MAX_SWIMLANE_PILLS_PER_TRACK)
            .collect();
        rows.push(build_swimlane_row(
            state,
            track.label(),
            &events,
            &state.swimlane_lane_scrolls[track_idx],
            selected_idx,
            colors,
        ));
    }
    for custom_name in &custom_tracks {
        let events: Vec<&StateSwimlaneEvent> = session
            .swimlanes()
            .iter()
            .filter(|e| e.track == SwimlaneTrack::Custom && e.track_name() == custom_name)
            .take(MAX_SWIMLANE_PILLS_PER_TRACK)
            .collect();
        let ctrl = state.custom_lane_scroll(custom_name);
        rows.push(build_swimlane_row(
            state,
            custom_name,
            &events,
            &ctrl,
            selected_idx,
            colors,
        ));
    }

    let ev_count = session.swimlanes().len();
    let ev_word = if ev_count == 1 { "event" } else { "events" };
    pane_card(
        &format!("State-Machine Swimlanes ({ev_count} {ev_word})"),
        scroll_view(vstack(rows).gap(Space::Px(4.0)).padding(Space::Sm).build())
            .controller(&state.swimlanes_scroll)
            .fill()
            .build()
            .with_style(|s| {
                s.flex_grow(1.0)
                    .min_height(0.0)
                    .min_width(0.0)
                    .overflow(Overflow::Hidden)
            }),
        colors,
    )
}

fn build_swimlane_row(
    state: &TraceScopeState,
    track_label: &str,
    events: &[&StateSwimlaneEvent],
    scroll_ctrl: &crate::widgets::ScrollController,
    selected_idx: usize,
    colors: &TraceScopeColors,
) -> View {
    let mut pills: Vec<View> = Vec::with_capacity(events.len());
    for (ev_i, ev) in events.iter().enumerate() {
        let active = ev.frame_index == selected_idx;
        let f_idx = ev.frame_index;
        let vid = ev.view_id;
        let sid = ev.span_id;
        let pill_bg = if active {
            colors.primary
        } else {
            colors.surface_elevated
        };
        let pill_text = if active {
            colors.ink_on(pill_bg)
        } else {
            colors.text
        };
        let pill_border = if active {
            colors.primary
        } else {
            colors.border
        };
        let pill_label = format!("#{} {}", f_idx + 1, compact_swimlane_label(&ev.label));
        let pill = colors.interactive_chrome(
            View::new()
                .key(format!("ts_sl_{track_label}_{ev_i}"))
                .role(Role::Button)
                .label(pill_label.clone())
                .a11y_selected(active)
                .style(
                    Style::new()
                        .padding_vh(Space::Px(3.0), Space::Sm)
                        .background(pill_bg)
                        .border(1.0, pill_border)
                        .corner_radius(Radius::Sm)
                        .cursor(CursorStyle::Pointer)
                        .flex_shrink(0.0),
                )
                .child(
                    label(pill_label)
                        .tool_tier(TextTier::Footnote)
                        .tabular_nums()
                        .color(pill_text)
                        .build(),
                )
                .on_click(clone!([state => s], move || {
                    s.select_frame_index(f_idx);
                    if sid.is_some() {
                        s.selected_span.set(sid);
                    }
                    s.selected_view_id.set(vid);
                })),
        );
        pills.push(
            Tooltip::new(format!("Jump to frame #{} — {}", f_idx + 1, ev.label))
                .trigger(pill)
                .build(),
        );
    }

    let lane_content = if pills.is_empty() {
        hstack([label("—")
            .tool_tier(TextTier::Footnote)
            .color(colors.text_tertiary)
            .build()])
        .build()
        .with_style(|s| s.height(30.0).align(AlignItems::Center))
    } else {
        hstack(pills)
            .gap(Space::Sm)
            .build()
            .with_style(|s| s.height(30.0).align(AlignItems::Center))
    };

    hstack([
        label(track_label)
            .tool_tier(TextTier::Footnote)
            .color(colors.text_secondary)
            .truncate()
            .build()
            .with_style(|s| s.width(78.0).flex_shrink(0.0)),
        scroll_view(lane_content)
            .controller(scroll_ctrl)
            .axis(ScrollAxis::Horizontal)
            .scrollbar_gutter(ScrollbarGutter::Overlay)
            .external_bounds()
            .viewport_height(30.0)
            .build()
            .with_style(|s| {
                s.flex_grow(1.0)
                    .min_width(0.0)
                    .height(30.0)
                    .flex_shrink(0.0)
            }),
    ])
    .gap(Space::Sm)
    .build()
    .with_style(|s| {
        s.min_height(30.0)
            .align(AlignItems::Center)
            .flex_shrink(0.0)
    })
}

fn compact_swimlane_label(raw: &str) -> &str {
    raw.strip_prefix("DragInteraction::new — ")
        .or_else(|| raw.strip_prefix("DragInteraction — "))
        .or_else(|| raw.strip_prefix("menu: "))
        .unwrap_or(raw)
}

// =============================================================================
// Lens 5: Aggregated Resource & Batching Strip
// =============================================================================

pub(super) fn build_counters_pane(
    state: &TraceScopeState,
    session: &TraceSession,
    selected_idx: usize,
    colors: &TraceScopeColors,
) -> View {
    let Some(frame) = session.frame(selected_idx) else {
        return pane_card(
            "Resources, Batching & Anomalies",
            label("No frame selected")
                .tool_tier(TextTier::Caption)
                .color(colors.text_secondary)
                .build(),
            colors,
        );
    };

    let mut rows: Vec<View> = Vec::new();

    // Layout reuse ratio
    if let Some(diff) = frame.diff_stats {
        let ratio = diff.reuse_ratio();
        let reuse_color = if ratio >= 0.90 {
            colors.success
        } else if ratio >= 0.60 {
            colors.warning
        } else {
            colors.error
        };
        rows.push(counter_bar_row(
            "Layout Reuse",
            &format!(
                "{:.0}% (+{} new / {} style / {} reused)",
                ratio * 100.0,
                diff.created,
                diff.style_updated,
                diff.fully_reused
            ),
            ratio,
            reuse_color,
            colors,
        ));
    }

    // Quad buffer uploads (instances vs batches)
    let total_instances: u32 = frame
        .quad_uploads
        .iter()
        .fold(0, |acc, q| acc.saturating_add(q.instances));
    let total_batches: u32 = frame
        .quad_uploads
        .iter()
        .fold(0, |acc, q| acc.saturating_add(q.batches));
    let batch_health = if total_instances == 0 || total_batches == 0 {
        1.0
    } else {
        (1.0 - (total_batches as f32 / total_instances as f32)).clamp(0.1, 1.0)
    };
    let buf_count = frame.quad_uploads.len();
    let buf_word = if buf_count == 1 { "buffer" } else { "buffers" };
    rows.push(counter_bar_row(
        "Quad Uploads",
        &format!("{total_instances} instances · {total_batches} batches ({buf_count} {buf_word})"),
        batch_health,
        if total_batches > 0 && total_instances / total_batches.max(1) < 4 {
            colors.warning
        } else {
            colors.primary
        },
        colors,
    ));

    // Text uploads & cache stats
    let total_glyphs: u32 = frame
        .text_uploads
        .iter()
        .fold(0, |acc, t| acc.saturating_add(t.glyphs));
    let miss_word = if frame.text_cache_misses == 1 {
        "cache miss"
    } else {
        "cache misses"
    };
    let evict_word = if frame.shelf_evictions == 1 {
        "shelf eviction"
    } else {
        "shelf evictions"
    };
    let text_alert = frame.shelf_evictions > 0 || frame.text_cache_misses >= 8;
    let text_ink = if text_alert {
        accessible_ink(colors.warning, colors.surface, 4.5)
    } else {
        colors.text_secondary
    };
    rows.push(
        hstack([
            label("Text & Atlas")
                .tool_tier(TextTier::Footnote)
                .color(colors.text)
                .build(),
            spacer().into(),
            label(format!(
                "{total_glyphs} glyphs · {} {miss_word} · {} {evict_word}",
                frame.text_cache_misses, frame.shelf_evictions
            ))
            .tool_tier(TextTier::Footnote)
            .tabular_nums()
            .color(text_ink)
            .build(),
        ])
        .build()
        .with_style(|s| s.padding_top(Space::Px(2.0)).align(AlignItems::Center)),
    );

    // Custom application counters (`lumina.counter = "..."`)
    for c in &frame.custom_counters {
        let formatted_val = match &c.unit {
            Some(u) if !u.is_empty() => format!("{:.2} {u}", c.value),
            _ => format!("{:.2}", c.value),
        };
        if let Some(max_val) = c.max.filter(|&m| m > 0.0) {
            let frac = (c.value / max_val) as f32;
            let bar_color = if frac >= 0.90 {
                colors.warning
            } else {
                colors.phase_app
            };
            let summary = match &c.unit {
                Some(u) if !u.is_empty() => format!("{formatted_val} / {max_val:.0} {u}"),
                _ => format!("{formatted_val} / {max_val:.0}"),
            };
            rows.push(counter_bar_row(&c.name, &summary, frac, bar_color, colors));
        } else {
            rows.push(
                hstack([
                    label(&c.name)
                        .tool_tier(TextTier::Footnote)
                        .color(colors.text)
                        .build(),
                    spacer().into(),
                    label(formatted_val)
                        .tool_tier(TextTier::Footnote)
                        .tabular_nums()
                        .color(colors.text_secondary)
                        .build(),
                ])
                .build()
                .with_style(|s| s.padding_top(Space::Px(2.0)).align(AlignItems::Center)),
            );
        }
    }

    if !frame.anomalies.is_empty() {
        rows.push(divider().build());
        rows.push(
            label(format!("Anomalies ({})", frame.anomalies.len()))
                .tool_tier(TextTier::Footnote)
                .tabular_nums()
                .color(colors.text_secondary)
                .build(),
        );
        for anom in frame.anomalies.iter().take(6) {
            rows.push(
                hstack([
                    View::new().style(
                        Style::new()
                            .width(6.0)
                            .height(6.0)
                            .corner_radius(Radius::Full)
                            .background(colors.anomaly_color(anom.kind))
                            .flex_shrink(0.0),
                    ),
                    label(&anom.label)
                        .tool_tier(TextTier::Footnote)
                        .color(colors.text)
                        .build(),
                ])
                .gap(Space::Sm)
                .build()
                .with_style(|s| s.align(AlignItems::Center)),
            );
        }
    }

    pane_card(
        "Resources, Batching & Anomalies",
        scroll_view(
            vstack(rows)
                .gap(Space::Sm)
                .padding_edges(Space::Sm, Space::Sm, Space::Md, Space::Sm)
                .build(),
        )
        .controller(&state.counters_scroll)
        .fill()
        .build()
        .with_style(|s| {
            s.flex_grow(1.0)
                .min_height(0.0)
                .min_width(0.0)
                .overflow(Overflow::Hidden)
        }),
        colors,
    )
}

fn counter_bar_row(
    title: &str,
    summary: &str,
    fraction: f32,
    fill_color: Color,
    colors: &TraceScopeColors,
) -> View {
    let pct = (fraction.clamp(0.0, 1.0) * 100.0).max(2.0);
    vstack([
        hstack([
            label(title)
                .tool_tier(TextTier::Footnote)
                .color(colors.text)
                .build(),
            spacer().into(),
            label(summary)
                .tool_tier(TextTier::Footnote)
                .tabular_nums()
                .color(colors.text_secondary)
                .build(),
        ])
        .build(),
        View::new()
            .style(
                Style::new()
                    .width_percent(100.0)
                    .height(6.0)
                    .background(colors.surface)
                    .corner_radius(Radius::Full)
                    .overflow(Overflow::Hidden),
            )
            .child(
                View::new().style(
                    Style::new()
                        .width_percent(pct)
                        .height_percent(100.0)
                        .background(fill_color),
                ),
            ),
    ])
    .gap(Space::Px(3.0))
    .build()
}

fn pane_card(title: &str, body: View, colors: &TraceScopeColors) -> View {
    pane_card_with_trailing(title, None, body, colors)
}

fn pane_card_with_trailing(
    title: &str,
    trailing: Option<View>,
    body: View,
    colors: &TraceScopeColors,
) -> View {
    let mut header_items = vec![
        label(title)
            .tool_tier(TextTier::Caption)
            .tabular_nums()
            .color(colors.text)
            .truncate()
            .build()
            .with_style(|s| s.min_width(0.0)),
        spacer().into(),
    ];
    if let Some(t) = trailing {
        header_items.push(t);
    }
    panel()
        .corner_radius(Radius::None)
        .border(0.0, Color::TRANSPARENT)
        .flush()
        .build(vec![
            vstack([
                hstack(header_items).gap(Space::Sm).build().with_style(|s| {
                    s.padding_vh(Space::Xs, Space::Sm)
                        .background(colors.surface_elevated)
                        .align(AlignItems::Center)
                        .flex_shrink(0.0)
                        .min_width(0.0)
                }),
                divider().build(),
                body,
            ])
            .gap(Space::Px(0.0))
            .build()
            .with_style(|s| {
                s.width_percent(100.0)
                    .height_percent(100.0)
                    .min_width(0.0)
                    .min_height(0.0)
                    .overflow(Overflow::Hidden)
            }),
        ])
        .with_style(|s| {
            s.width_percent(100.0)
                .height_percent(100.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .min_height(0.0)
                .overflow(Overflow::Hidden)
        })
}
