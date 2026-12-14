//! Section builders for the performance profiler panel.
//!
//! Each function constructs a `View` for a specific panel section:
//! summary strip, frame timeline, CPU/GPU breakdown, and resource gauges.

use std::collections::HashSet;

use lumina::{
    Color, CursorStyle, GridTrack, Overflow, Position, Radius, Role, Signal, Style, StyleOverride,
    Transition, View,
};

use crate::layout::{hstack, label, spacer, vstack};

use super::ToolText;
use super::profiler_panel::{
    FrameDetail, ProfilerColors, TimelineBar, disclosure_icon, format_time,
};
use crate::theme::{Space, TextTier};
use lumina::compositor::ProfileSummary;

// =============================================================================
// Summary strip
// =============================================================================

/// Builds a compact 2x2 metric grid: FPS beside Budget, over Frame beside
/// Frames.
pub(super) fn build_summary(
    summary: &ProfileSummary,
    target_fps: f32,
    colors: &ProfilerColors,
) -> View {
    let budget_us = 1_000_000.0 / target_fps as f64;
    let avg_us = summary.frame_time.avg;
    let budget_pct = (avg_us / budget_us).min(2.0);

    let budget_color = if budget_pct < 0.75 {
        colors.bar_green
    } else if budget_pct < 1.0 {
        colors.bar_yellow
    } else {
        colors.bar_red
    };

    let (fps_value, fps_color) = if summary.fps < 0.5 && summary.frame_count >= 2 {
        ("Idle".to_string(), colors.text_secondary)
    } else {
        (format!("{:.0}", summary.fps), colors.text_value)
    };

    // Row by row, so each row's cells stretch to the taller of the two: the
    // budget cell's bar makes its row taller than the frame row.
    View::new()
        .style(
            Style::new()
                .grid_columns([GridTrack::Fr(1.0), GridTrack::Fr(1.0)])
                .gap(Space::Sm)
                .padding(Space::Md),
        )
        .children([
            metric_cell("FPS", &fps_value, fps_color, colors),
            budget_cell(budget_pct, budget_color, colors),
            metric_cell("Frame", &format_time(avg_us), colors.text_value, colors),
            metric_cell(
                "Frames",
                &format!("{}", summary.frame_count),
                colors.text_secondary,
                colors,
            ),
        ])
}

/// A single metric: small label on top, value below.
fn metric_cell(name: &str, value: &str, value_color: Color, colors: &ProfilerColors) -> View {
    vstack([
        label(name)
            .tool_tier(TextTier::Footnote)
            .color(colors.text_secondary)
            .build(),
        label(value)
            .tool_tier(TextTier::Subheading)
            .color(value_color)
            .build(),
    ])
    .gap(Space::Xs)
    // A 6px bottom: the cell's value sits optically high without it, and the
    // scale has no step between sm and md.
    .padding_edges(Space::Sm, Space::Md, Space::Px(6.0), Space::Md)
    .build()
    .with_style(|s| {
        s.background(colors.timeline_bg)
            .corner_radius(Radius::Px(4.0))
    })
}

/// Budget usage cell: label on top, percentage value, thin bar beneath.
/// Matches the metric_cell layout pattern for visual consistency.
fn budget_cell(pct: f64, bar_color: Color, colors: &ProfilerColors) -> View {
    let bar_width_pct = (pct * 100.0).min(100.0) as f32;

    vstack([
        label("Budget")
            .tool_tier(TextTier::Footnote)
            .color(colors.text_secondary)
            .build(),
        label(format!("{:.0}%", pct * 100.0))
            .tool_tier(TextTier::Subheading)
            .color(bar_color)
            .build(),
        // Thin bar
        View::new()
            .style(
                Style::new()
                    .height(3.0)
                    .background(colors.gauge_bg)
                    .corner_radius(Radius::Px(1.5)),
            )
            .children([View::new().style(
                Style::new()
                    .height(3.0)
                    .width_percent(bar_width_pct)
                    .background(bar_color)
                    .corner_radius(Radius::Px(1.5)),
            )]),
    ])
    .gap(Space::Xs)
    .padding_edges(Space::Sm, Space::Md, Space::Px(6.0), Space::Md)
    .build()
    .with_style(|s| {
        s.background(colors.timeline_bg)
            .corner_radius(Radius::Px(4.0))
    })
}

// =============================================================================
// Frame timeline
// =============================================================================

/// Builds the frame timeline, inset as the summary insets its cells.
pub(super) fn build_timeline(
    timeline: &[TimelineBar],
    selected_frame: &Signal<Option<usize>>,
    paused: &Signal<bool>,
    target_fps: f32,
    colors: &ProfilerColors,
) -> View {
    View::new()
        .style(Style::new().column().padding(Space::Md))
        .children([timeline_chart(
            timeline,
            selected_frame,
            paused,
            target_fps,
            colors,
        )])
}

/// The timeline's chart: vertical bars showing frame times.
///
/// Each bar represents one frame from the history ring buffer. Bar height
/// is proportional to wall time, scaled so the budget (1/target_fps) sits
/// at ~50% of the timeline height. Color: green (<75% budget), yellow
/// (75-100%), red (>100%).
fn timeline_chart(
    timeline: &[TimelineBar],
    selected_frame: &Signal<Option<usize>>,
    paused: &Signal<bool>,
    target_fps: f32,
    colors: &ProfilerColors,
) -> View {
    let timeline_height: f32 = 80.0;
    let budget_us = 1_000_000.0 / target_fps as f64;

    // Scale: budget = 50% of height
    let scale = (timeline_height as f64 * 0.5) / budget_us;

    let bar_count = timeline.len();
    if bar_count == 0 {
        return View::new()
            .style(
                Style::new()
                    .height(timeline_height)
                    .background(colors.timeline_bg)
                    .center()
                    .corner_radius(Radius::Px(4.0)),
            )
            .children([label("Waiting for frames...")
                .tool_tier(TextTier::Caption)
                .color(colors.text_secondary)
                .build()]);
    }

    // Build bar views
    let mut bars: Vec<View> = Vec::with_capacity(bar_count + 2);

    let selected_idx = selected_frame.get();

    for (i, bar) in timeline.iter().enumerate() {
        let bar_h = (bar.wall_time_us * scale).clamp(1.0, (timeline_height - 4.0) as f64) as f32;
        let pct = bar.wall_time_us / budget_us;

        let bar_color = if pct < 0.75 {
            colors.bar_green
        } else if pct < 1.0 {
            colors.bar_yellow
        } else {
            colors.bar_red
        };

        let is_selected = selected_idx == Some(i);
        let final_color = if is_selected {
            colors.bar_selected
        } else {
            bar_color
        };

        bars.push(
            View::new().style(
                Style::new()
                    .flex_grow(1.0)
                    .height(bar_h)
                    .background(final_color)
                    .pointer_events(false),
            ),
        );
    }

    // Budget line
    let budget_y = (budget_us * scale).min((timeline_height - 2.0) as f64) as f32;
    bars.push(
        View::new().style(
            Style::new()
                .position(Position::Absolute)
                .left(0.0)
                .right(0.0)
                .bottom(budget_y)
                .height(1.0)
                .background(colors.budget_line)
                .pointer_events(false),
        ),
    );

    // Click overlay for frame selection — auto-pauses so the clicked frame
    // stays pinned instead of drifting every 16 ms.
    let sel = selected_frame.clone();
    let pause_on_click = paused.clone();
    let count = bar_count;
    bars.push(
        View::new()
            .key("__profiler_timeline_click")
            .style(
                Style::new()
                    .position(Position::Absolute)
                    .top(0.0)
                    .left(0.0)
                    .right(0.0)
                    .bottom(0.0)
                    .cursor(CursorStyle::Pointer),
            )
            .role(Role::Slider)
            .label("Frame timeline — click to select a frame")
            .on_pointer_up(move |e: &lumina::PointerEvent| {
                let frac = (e.local_x / e.view_width).clamp(0.0, 1.0);
                let idx = (frac * count as f32) as usize;
                let idx = idx.min(count.saturating_sub(1));
                pause_on_click.set(true);
                sel.set(Some(idx));
                lumina::EventResult::Consume
            }),
    );

    View::new()
        .style(
            Style::new()
                .row()
                .gap(Space::Px(0.0))
                .align(lumina::AlignItems::End)
                .height(timeline_height)
                .background(colors.timeline_bg)
                .corner_radius(Radius::Px(4.0))
                .overflow(Overflow::Hidden),
        )
        .children(bars)
}

// =============================================================================
// CPU phase breakdown
// =============================================================================

/// Builds a collapsible section showing CPU phase timings as horizontal bars.
pub(super) fn build_cpu_breakdown(
    detail: &FrameDetail,
    expanded: &Signal<HashSet<&'static str>>,
    colors: &ProfilerColors,
) -> View {
    let phases = &detail.cpu_phases;
    if phases.is_empty() {
        return collapsible_section(
            "CPU Phases",
            expanded,
            colors,
            vec![
                label("No CPU spans recorded")
                    .tool_tier(TextTier::Caption)
                    .color(colors.text_secondary)
                    .build(),
            ],
        );
    }

    let max_duration = phases.iter().map(|s| s.duration_us).fold(0.0_f64, f64::max);

    let children: Vec<View> = phases
        .iter()
        .map(|span| phase_bar(span.label, span.duration_us, max_duration, colors))
        .collect();

    collapsible_section("CPU Phases", expanded, colors, children)
}

/// Builds a collapsible section showing GPU pass timings.
///
/// Returns `None` when GPU timing is unavailable (e.g. macOS Metal doesn't
/// support `TIMESTAMP_QUERY`), so the caller can skip the section entirely.
pub(super) fn build_gpu_breakdown(
    detail: &FrameDetail,
    expanded: &Signal<HashSet<&'static str>>,
    colors: &ProfilerColors,
) -> Option<View> {
    let timing = detail.gpu_timing.as_ref()?;

    if timing.passes.is_empty() {
        return None;
    }

    let max_duration = timing
        .passes
        .iter()
        .map(|p| p.gpu_us)
        .fold(0.0_f64, f64::max);

    let mut children: Vec<View> = timing
        .passes
        .iter()
        .map(|pass| phase_bar(&pass.label, pass.gpu_us, max_duration, colors))
        .collect();

    // Total GPU time
    children.push(
        hstack([
            label("Total")
                .tool_tier(TextTier::Caption)
                .color(colors.text_primary)
                .build(),
            spacer().build(),
            label(format_time(timing.gpu_total_us))
                .tool_tier(TextTier::Caption)
                .color(colors.text_value)
                .build(),
        ])
        .build(),
    );

    Some(collapsible_section(
        "GPU Passes",
        expanded,
        colors,
        children,
    ))
}

/// A single phase/pass row: label + time + proportional bar.
fn phase_bar(name: &str, duration_us: f64, max_us: f64, colors: &ProfilerColors) -> View {
    let bar_pct = if max_us > 0.0 {
        ((duration_us / max_us) * 100.0).clamp(0.0, 100.0) as f32
    } else {
        0.0
    };

    // Sub-percent widths round to 0 px and trigger layout_lint; render a 2 px
    // sliver for tiny nonzero spans and an empty track for 0 µs spans.
    let fill = if duration_us <= 0.0 {
        Vec::new()
    } else if bar_pct < 1.0 {
        vec![
            View::new().style(
                Style::new()
                    .height(4.0)
                    .width(2.0)
                    .background(colors.gauge_fill)
                    .corner_radius(Radius::Px(2.0)),
            ),
        ]
    } else {
        vec![
            View::new().style(
                Style::new()
                    .height(4.0)
                    .width_percent(bar_pct)
                    .background(colors.gauge_fill)
                    .corner_radius(Radius::Px(2.0)),
            ),
        ]
    };

    View::new()
        .style(Style::new().column().gap(Space::Px(2.0)))
        .children([
            // Label row: name + time
            hstack([
                label(name)
                    .tool_tier(TextTier::Caption)
                    .color(colors.text_secondary)
                    .build(),
                spacer().build(),
                label(format_time(duration_us))
                    .tool_tier(TextTier::Caption)
                    .color(colors.text_value)
                    .build(),
            ])
            .build(),
            // Proportional bar
            View::new()
                .style(
                    Style::new()
                        .height(4.0)
                        .background(colors.gauge_bg)
                        .corner_radius(Radius::Px(2.0)),
                )
                .children(fill),
        ])
}

// =============================================================================
// Resource gauges
// =============================================================================

/// Builds a collapsible section showing resource usage metrics.
pub(super) fn build_resources(
    detail: &FrameDetail,
    expanded: &Signal<HashSet<&'static str>>,
    colors: &ProfilerColors,
) -> View {
    let mut children: Vec<View> = Vec::new();

    // Text cache hit rate (higher is better)
    if let Some(cache) = &detail.text_cache {
        let total = cache.hits + cache.misses;
        let hit_rate = if total > 0 {
            cache.hits as f64 / total as f64
        } else {
            1.0
        };
        children.push(gauge_row(
            "Text cache",
            &format!("{:.0}% ({} entries)", hit_rate * 100.0, cache.entries),
            hit_rate as f32,
            colors.gauge_fill,
            colors,
        ));
    }

    // Delta upload savings (higher is better)
    if detail.delta_upload.total_instances > 0 {
        let savings = 1.0
            - detail.delta_upload.dirty_instances as f64
                / detail.delta_upload.total_instances as f64;
        children.push(gauge_row(
            "Buffer reuse",
            &format!(
                "{:.0}% ({}/{})",
                savings * 100.0,
                detail.delta_upload.total_instances - detail.delta_upload.dirty_instances,
                detail.delta_upload.total_instances,
            ),
            savings as f32,
            colors.gauge_fill,
            colors,
        ));
    }

    // Damage area (lower is better — use neutral color, not accent)
    children.push(gauge_row(
        "Damage area",
        &format!(
            "{:.0}% ({} regions)",
            detail.damage_area_fraction * 100.0,
            detail.damage_region_count,
        ),
        detail.damage_area_fraction,
        colors.text_secondary,
        colors,
    ));

    // Render workload (simple property rows)
    children.push(prop_row("Quads", &detail.quad_count.to_string(), colors));
    children.push(prop_row(
        "Text regions",
        &detail.text_region_count.to_string(),
        colors,
    ));
    children.push(prop_row(
        "Draw calls",
        &detail.draw_call_count.to_string(),
        colors,
    ));
    children.push(prop_row(
        "Render targets",
        &detail.render_target_count.to_string(),
        colors,
    ));

    collapsible_section("Resources", expanded, colors, children)
}

/// A gauge row: label + value text + progress bar.
///
/// `fill_color` allows callers to choose semantically appropriate bar colors
/// (accent for "higher is better" metrics, neutral for "lower is better").
fn gauge_row(
    name: &str,
    value_text: &str,
    fraction: f32,
    fill_color: Color,
    colors: &ProfilerColors,
) -> View {
    let bar_pct = (fraction * 100.0).clamp(0.0, 100.0);

    View::new()
        .style(Style::new().column().gap(Space::Px(2.0)))
        .children([
            hstack([
                label(name)
                    .tool_tier(TextTier::Caption)
                    .color(colors.text_secondary)
                    .build(),
                spacer().build(),
                label(value_text)
                    .tool_tier(TextTier::Caption)
                    .color(colors.text_value)
                    .build(),
            ])
            .build(),
            // Progress bar
            View::new()
                .style(
                    Style::new()
                        .height(4.0)
                        .background(colors.gauge_bg)
                        .corner_radius(Radius::Px(2.0)),
                )
                .children([View::new().style(
                    Style::new()
                        .height(4.0)
                        .width_percent(bar_pct)
                        .background(fill_color)
                        .corner_radius(Radius::Px(2.0)),
                )]),
        ])
}

/// A simple property row: `name: value`.
fn prop_row(name: &str, value: &str, colors: &ProfilerColors) -> View {
    hstack([
        label(name)
            .tool_tier(TextTier::Caption)
            .color(colors.text_secondary)
            .build(),
        spacer().build(),
        label(value)
            .tool_tier(TextTier::Caption)
            .color(colors.text_value)
            .build(),
    ])
    .gap(Space::Md)
    .padding_edges(Space::Xs, Space::Px(0.0), Space::Xs, Space::Px(0.0))
    .build()
    .with_style(|s| s.min_height(20.0))
}

// =============================================================================
// Collapsible section (shared pattern)
// =============================================================================

/// A collapsible section with a clickable header and animated body drawer.
fn collapsible_section(
    title: &'static str,
    expanded_set: &Signal<HashSet<&'static str>>,
    colors: &ProfilerColors,
    children: Vec<View>,
) -> View {
    let is_expanded = expanded_set.get().contains(title);
    let section_key = format!("__profiler_section_{title}");
    let chevron_key = format!("{section_key}::chevron");
    let body_key = format!("{section_key}::body");

    let header = hstack([
        disclosure_icon(&chevron_key, is_expanded, colors.section_text),
        label(title)
            .tool_tier(TextTier::Footnote)
            .color(colors.section_text)
            .build(),
    ])
    .gap(Space::Md)
    .padding_edges(Space::Sm, Space::Md, Space::Sm, Space::Md)
    .build()
    .key(format!("{section_key}::header"))
    .with_style(|s| {
        s.background(colors.section_header_bg)
            .corner_radius(Radius::Px(4.0))
            .min_height(28.0)
            .cursor(CursorStyle::Pointer)
    })
    .hover_style(
        StyleOverride::new().background(
            colors
                .section_header_bg
                .with_alpha((colors.section_header_bg.a + 0.04).min(1.0)),
        ),
    )
    .transition(Transition::SNAPPY)
    .role(Role::Button)
    .label(format!("Toggle {title} section"))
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

    let body = vstack(children)
        .gap(Space::Sm)
        .build()
        .with_style(|s| s.padding_top(Space::Sm).padding_left(Space::Lg));
    let drawer = crate::widgets::collapsible(is_expanded, body)
        .key(body_key)
        .build();

    View::new()
        .key(section_key)
        .style(Style::new().column().gap(Space::Px(0.0)))
        .children([header, drawer])
}
