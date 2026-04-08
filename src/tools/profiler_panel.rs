//! Performance profiler panel for lumina-ui applications.
//!
//! `ProfilerPanel` wraps lumina's [`Profiler`](lumina::compositor::Profiler)
//! (Stage 1) with a rich visualization overlay showing frame timing, CPU/GPU
//! breakdown, and resource statistics.
//!
//! # Usage
//!
//! ```ignore
//! use lumina_ui::tools::ProfilerPanel;
//!
//! let mut panel = ProfilerPanel::new();
//!
//! // In your event handler:
//! if f9_pressed { panel.toggle(); }
//!
//! // Once per frame:
//! panel.update(&mut view_tree, compositor.profiler());
//! ```

use std::collections::HashSet;

use lumina::compositor::{
    CpuSpan, DeltaUploadStats, FrameProfile, GpuFrameTiming, ProfileSummary, Profiler,
};
use lumina::{
    AlignItems, Color, CursorStyle, OverlayLayer, Overflow, Position, Signal, Style,
    StyleOverride, Transition, View, ViewTree,
};

use crate::icons::WidgetIcons;
use crate::layout::{hstack, label, spacer};
use crate::theme::{Theme, ThemeContext};
use crate::widgets::{icon, IconSource, ScrollController};

use super::profiler_sections;

// =============================================================================
// Configuration
// =============================================================================

const DEFAULT_WIDTH: f32 = 320.0;
const MIN_WIDTH: f32 = 240.0;
const MAX_WIDTH_FRACTION: f32 = 0.5;
const OVERLAY_KEY: &str = "__profiler_panel";

// =============================================================================
// DockSide (local to profiler)
// =============================================================================

/// Which edge of the screen the profiler panel is docked to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
enum DockSide {
    Right,
    Left,
}

// =============================================================================
// ProfilerColors
// =============================================================================

/// Theme-derived color palette for the profiler panel.
pub(super) struct ProfilerColors {
    pub(super) panel_bg: Color,
    pub(super) header_bg: Color,
    pub(super) badge_bg: Color,
    pub(super) badge_text: Color,
    pub(super) divider: Color,
    pub(super) close_color: Color,
    pub(super) text_primary: Color,
    pub(super) text_secondary: Color,
    pub(super) text_value: Color,
    pub(super) shadow_color: Color,
    pub(super) accent_border: Color,
    pub(super) resize_handle: Color,
    pub(super) resize_hover: Color,

    // Timeline colors
    pub(super) bar_green: Color,
    pub(super) bar_yellow: Color,
    pub(super) bar_red: Color,
    pub(super) budget_line: Color,
    pub(super) bar_selected: Color,
    pub(super) timeline_bg: Color,

    // Section colors
    pub(super) section_header_bg: Color,
    pub(super) section_text: Color,
    pub(super) gauge_bg: Color,
    pub(super) gauge_fill: Color,
}

impl ProfilerColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        let c = theme.colors();
        Self {
            panel_bg: c.surface,
            header_bg: c.surface_elevated,
            badge_bg: c.primary,
            badge_text: Color::WHITE,
            divider: c.divider,
            close_color: c.text_secondary,
            text_primary: c.text,
            text_secondary: c.text_secondary,
            text_value: c.primary,
            shadow_color: Color::BLACK.with_alpha(0.24),
            accent_border: c.primary.with_alpha(0.15),
            resize_handle: c.divider,
            resize_hover: c.primary.with_alpha(0.25),

            bar_green: Color::rgba(60, 180, 80, 220),
            bar_yellow: Color::rgba(220, 180, 40, 220),
            bar_red: Color::rgba(220, 60, 60, 220),
            budget_line: Color::rgba(255, 255, 255, 100),
            bar_selected: c.primary.with_alpha(0.6),
            timeline_bg: c.background.with_alpha(0.5),

            section_header_bg: c.surface_elevated,
            section_text: c.text_secondary,
            gauge_bg: c.divider.with_alpha(0.3),
            gauge_fill: c.primary,
        }
    }
}

// =============================================================================
// Data snapshot types
// =============================================================================

/// Lightweight per-frame data captured from the Profiler.
///
/// This avoids holding references to the Profiler across the view build phase.
/// Public for golden test construction; not part of the stable API.
pub struct ProfileSnapshot {
    pub(super) summary: ProfileSummary,
    pub(super) timeline: Vec<TimelineBar>,
    pub(super) selected_detail: Option<FrameDetail>,
}

/// One bar in the frame timeline.
///
/// Public for golden test construction; not part of the stable API.
#[derive(Debug, Clone, Copy)]
pub struct TimelineBar {
    pub(super) wall_time_us: f64,
}

/// Detailed data for a single selected frame.
///
/// Public for golden test construction; not part of the stable API.
pub struct FrameDetail {
    pub(super) frame_number: u64,
    pub(super) wall_time_us: f64,
    pub(super) cpu_phases: Vec<CpuSpan>,
    pub(super) quad_count: u32,
    pub(super) text_region_count: u32,
    pub(super) draw_call_count: u32,
    pub(super) render_target_count: u32,
    pub(super) delta_upload: DeltaUploadStats,
    pub(super) damage_region_count: u32,
    pub(super) damage_area_fraction: f32,
    pub(super) gpu_timing: Option<GpuFrameTiming>,
    pub(super) text_cache: Option<lumina::text::TextInstanceCacheStats>,
}

impl FrameDetail {
    fn from_profile(profile: &FrameProfile) -> Self {
        Self {
            frame_number: profile.frame_number,
            wall_time_us: profile.wall_time_us,
            cpu_phases: profile.cpu_phases.clone(),
            quad_count: profile.quad_count,
            text_region_count: profile.text_region_count,
            draw_call_count: profile.draw_call_count,
            render_target_count: profile.render_target_count,
            delta_upload: profile.delta_upload,
            damage_region_count: profile.damage_region_count,
            damage_area_fraction: profile.damage_area_fraction,
            gpu_timing: profile.gpu_timing.clone(),
            text_cache: profile.text_cache.clone(),
        }
    }
}

// =============================================================================
// ProfilerPanel
// =============================================================================

/// Performance profiler panel for debugging lumina-ui applications.
///
/// The panel manages its own [`ViewTree`] as an overlay on the application tree.
/// Call [`update`](Self::update) once per frame — it reads profiler data, builds
/// the visualization, and manages the overlay automatically.
pub struct ProfilerPanel {
    // ── Visibility & Layout ─────────────────────────────────────────────
    visible: bool,
    visible_signal: Signal<bool>,
    width: Signal<f32>,
    dock_side: DockSide,
    dark_mode: bool,
    viewport_width: Signal<f32>,

    // ── Configuration ───────────────────────────────────────────────────
    target_fps: f32,

    // ── Widget State ────────────────────────────────────────────────────
    selected_frame: Signal<Option<usize>>,
    expanded_sections: Signal<HashSet<&'static str>>,
    content_scroll: ScrollController,

    // ── Profiler Data (refreshed each frame) ────────────────────────────
    snapshot: Option<ProfileSnapshot>,
}

impl ProfilerPanel {
    /// Creates a new profiler panel.
    ///
    /// The panel starts hidden — call [`toggle`](Self::toggle) to show it.
    /// Defaults to dark mode and left-docked (so it can coexist with the
    /// inspector panel on the right).
    pub fn new() -> Self {
        Self {
            visible: false,
            visible_signal: Signal::new(false),
            width: Signal::new(DEFAULT_WIDTH),
            dock_side: DockSide::Left,
            dark_mode: true,
            viewport_width: Signal::new(900.0),

            target_fps: 60.0,

            selected_frame: Signal::new(None),
            expanded_sections: Signal::new(default_expanded_sections()),
            content_scroll: ScrollController::new(400.0, 800.0).key_prefix("profiler"),

            snapshot: None,
        }
    }

    // ── Primary API ─────────────────────────────────────────────────────

    /// Update the profiler panel for the current frame.
    ///
    /// Reads profiling data from `profiler`, builds the visualization, and
    /// manages the overlay on `tree`. Call this once per frame, typically
    /// right before rendering.
    pub fn update(&mut self, tree: &mut ViewTree, profiler: &Profiler) {
        // Sync visibility from signal (close button sets it)
        if !self.visible_signal.get() && self.visible {
            self.visible = false;
        }

        if !self.visible {
            tree.remove_overlay(OVERLAY_KEY);
            return;
        }

        // Capture lightweight snapshot from profiler
        self.capture_snapshot(profiler);

        // Compute viewport width for resize handle
        let viewport_w = tree
            .cached_bounds()
            .map(|b| b.width)
            .unwrap_or(900.0);
        self.viewport_width.set(viewport_w);

        // Build the panel view
        let Some(overlay_view) = self.build_overlay_view() else {
            return;
        };

        // Position panel at the docked edge
        let panel_w = self.width.get();
        let offset_x = match self.dock_side {
            DockSide::Right => viewport_w - panel_w,
            DockSide::Left => 0.0,
        };

        // Update or create the overlay
        if let Some(overlay_tree) = tree.overlay_mut(OVERLAY_KEY) {
            self.content_scroll.update_bounds(overlay_tree);
            let _ = overlay_tree.set_root(overlay_view);
            let offset = self.content_scroll.offset();
            overlay_tree.set_scroll_offset_by_key(
                "profiler-scroll-content", 0.0, -offset,
            );
            overlay_tree.set_transform(lumina::RenderTransform {
                offset: (offset_x, 0.0),
                scale: 1.0,
                opacity: 1.0,
                pivot: None,
                force_rtt: false,
            });
        } else if let Ok(mut overlay_tree) = ViewTree::new(overlay_view) {
            overlay_tree.set_transform(lumina::RenderTransform {
                offset: (offset_x, 0.0),
                scale: 1.0,
                opacity: 1.0,
                pivot: None,
                force_rtt: false,
            });
            tree.set_overlay(
                OverlayLayer::new(OVERLAY_KEY, overlay_tree).z_index(1000),
            );
        }
    }

    // ── Visibility ──────────────────────────────────────────────────────

    /// Toggle panel visibility.
    pub fn toggle(&mut self) {
        self.visible = !self.visible;
        self.visible_signal.set(self.visible);
    }

    /// Whether the panel is currently visible.
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    // ── Configuration ────────────────────────────────────────────────────

    /// Sets the target FPS for budget calculations and the timeline budget line.
    ///
    /// Common values: `60.0` (default), `120.0` (ProMotion), `30.0` (power saving).
    pub fn set_target_fps(&mut self, fps: f32) {
        self.target_fps = fps.max(1.0);
    }

    /// Returns the current target FPS.
    pub fn target_fps(&self) -> f32 {
        self.target_fps
    }

    // ── Data Capture ────────────────────────────────────────────────────

    fn capture_snapshot(&mut self, profiler: &Profiler) {
        let Some(summary) = profiler.summary() else {
            self.snapshot = None;
            return;
        };

        // Build timeline data from history
        let timeline: Vec<TimelineBar> = profiler
            .history()
            .iter()
            .map(|f| TimelineBar {
                wall_time_us: f.wall_time_us,
            })
            .collect();

        // Get detail for selected frame or latest
        let selected_detail = if let Some(idx) = self.selected_frame.get() {
            profiler
                .history()
                .iter()
                .nth(idx)
                .map(FrameDetail::from_profile)
        } else {
            profiler.latest().map(FrameDetail::from_profile)
        };

        self.snapshot = Some(ProfileSnapshot {
            summary,
            timeline,
            selected_detail,
        });
    }

    // ── View Building ───────────────────────────────────────────────────

    fn resolve_colors(&self) -> ProfilerColors {
        let theme = if self.dark_mode {
            ThemeContext::current_dark()
        } else {
            ThemeContext::current_light()
        };
        ProfilerColors::from_theme(&*theme)
    }

    fn build_overlay_view(&self) -> Option<View> {
        let snapshot = self.snapshot.as_ref()?;
        let colors = self.resolve_colors();
        let left_docked = self.dock_side == DockSide::Left;

        let mut panel_children: Vec<View> = vec![
            self.build_header(&snapshot.summary, &colors),
            build_divider(&colors),
            profiler_sections::build_summary(
                &snapshot.summary,
                self.target_fps,
                &colors,
            ),
            build_divider(&colors),
            profiler_sections::build_timeline(
                &snapshot.timeline,
                &self.selected_frame,
                self.target_fps,
                &colors,
            ),
            build_divider(&colors),
        ];

        // Scrollable detail content
        let detail_content = self.build_detail_content(snapshot, &colors);
        let mut sv = crate::widgets::scroll_view(detail_content)
            .fill()
            .controller(&self.content_scroll);
        if self.dark_mode {
            sv = sv.dark();
        }
        panel_children.push(sv.build());

        // Resize handle
        panel_children.push(self.build_resize_handle(&colors));

        // Panel shadow offset depends on dock side
        let shadow_offset = if left_docked {
            [6.0, 0.0]
        } else {
            [-6.0, 0.0]
        };

        // Accent border on inner edge
        let mut panel_style = Style::new()
            .width(self.width.get())
            .height_percent(100.0)
            .column()
            .background(colors.panel_bg)
            .overflow(Overflow::Hidden)
            .shadow(16.0, colors.shadow_color, shadow_offset);

        panel_style = if left_docked {
            panel_style.border_right(1.0, colors.accent_border)
        } else {
            panel_style.border_left(1.0, colors.accent_border)
        };

        Some(
            View::new()
                .key("__profiler_panel")
                .style(panel_style)
                .children(panel_children),
        )
    }

    fn build_header(&self, summary: &ProfileSummary, colors: &ProfilerColors) -> View {
        let visible = self.visible_signal.clone();

        // FPS badge color
        let fps = summary.fps;
        let fps_color = if fps >= 55.0 {
            colors.bar_green
        } else if fps >= 30.0 {
            colors.bar_yellow
        } else {
            colors.bar_red
        };

        View::new()
            .style(
                Style::new()
                    .row()
                    .align(AlignItems::Center)
                    .gap(8.0) // md
                    .padding_edges(8.0, 8.0, 8.0, 8.0) // md uniform
                    .background(colors.header_bg)
                    .min_height(36.0)
                    .pointer_events(false),
            )
            .children([
                // "PROFILER" badge
                View::new()
                    .text("PROFILER")
                    .font_size(10.0)
                    .text_color(colors.badge_text)
                    .style(
                        Style::new()
                            .background(colors.badge_bg)
                            .corner_radius(4.0)
                            .padding_edges(2.0, 8.0, 2.0, 8.0) // md horizontal
                            .pointer_events(false),
                    ),
                // FPS indicator
                View::new()
                    .text(&format!("{:.0} fps", fps))
                    .font_size(11.0)
                    .text_color(fps_color)
                    .style(Style::new().pointer_events(false)),
                spacer().build(),
                // Close button
                View::new()
                    .style(
                        Style::new()
                            .width(24.0)
                            .height(24.0)
                            .center()
                            .corner_radius(4.0)
                            .cursor(CursorStyle::Pointer)
                            .pointer_events(true),
                    )
                    .hover_style(
                        StyleOverride::new()
                            .background(Color::rgba(255, 60, 60, 30)),
                    )
                    .pressed_style(
                        StyleOverride::new()
                            .background(Color::rgba(255, 60, 60, 50)),
                    )
                    .transition(Transition::SNAPPY)
                    .role(lumina::Role::Button)
                    .label("Close profiler")
                    .children([close_icon(colors.close_color)])
                    .on_click(move || {
                        visible.set(false);
                    }),
            ])
    }

    fn build_detail_content(
        &self,
        snapshot: &ProfileSnapshot,
        colors: &ProfilerColors,
    ) -> View {
        let mut sections: Vec<View> = Vec::new();

        if let Some(detail) = &snapshot.selected_detail {
            // Frame info header
            sections.push(
                hstack([
                    label(&format!("Frame #{}", detail.frame_number))
                        .font_size(11.0)
                        .color(colors.text_secondary)
                        .build(),
                    spacer().build(),
                    label(&format_time(detail.wall_time_us))
                        .font_size(11.0)
                        .color(colors.text_value)
                        .build(),
                ])
                .build(),
            );

            // CPU phases
            sections.push(profiler_sections::build_cpu_breakdown(
                detail,
                &self.expanded_sections,
                colors,
            ));

            // GPU passes (only shown when GPU timing is available)
            if let Some(gpu) = profiler_sections::build_gpu_breakdown(
                detail,
                &self.expanded_sections,
                colors,
            ) {
                sections.push(gpu);
            }

            // Resources
            sections.push(profiler_sections::build_resources(
                detail,
                &self.expanded_sections,
                colors,
            ));
        } else {
            sections.push(
                label("No profiling data")
                    .font_size(12.0)
                    .color(colors.text_secondary)
                    .build(),
            );
        }

        View::new()
            .style(
                Style::new()
                    .column()
                    .width_percent(100.0)
                    .padding_edges(8.0, 8.0, 16.0, 8.0) // md sides, lg bottom
                    .gap(8.0), // md between sections
            )
            .children(sections)
    }

    fn build_resize_handle(&self, colors: &ProfilerColors) -> View {
        let width = self.width.clone();
        let viewport_width = self.viewport_width.clone();
        let left_docked = self.dock_side == DockSide::Left;

        // Position the handle on the inner edge (facing the app content)
        let mut handle_style = Style::new()
            .position(Position::Absolute)
            .top(0.0)
            .bottom(0.0)
            .width(6.0)
            .background(colors.resize_handle)
            .cursor(CursorStyle::ColResize);

        handle_style = if left_docked {
            handle_style.right(0.0)
        } else {
            handle_style.left(0.0)
        };

        View::new()
            .key("__profiler_resize_handle")
            .style(handle_style)
            .hover_style(StyleOverride::new().background(colors.resize_hover))
            .pressed_style(StyleOverride::new().background(colors.resize_hover))
            .transition(Transition::SNAPPY)
            .on_pointer_down(|_: &lumina::PointerEvent| lumina::EventResult::ConsumeAndCapture)
            .on_pointer_move({
                let width = width.clone();
                let viewport_width = viewport_width.clone();
                move |e: &lumina::PointerEvent| {
                    if e.buttons_down & 1 != 0 {
                        let vw = viewport_width.get();
                        let max_w = vw * MAX_WIDTH_FRACTION;
                        let desired = if left_docked {
                            e.x
                        } else {
                            vw - e.x
                        };
                        width.set(desired.clamp(MIN_WIDTH, max_w));
                    }
                    lumina::EventResult::Propagate
                }
            })
            .on_pointer_up(|_: &lumina::PointerEvent| lumina::EventResult::Release)
    }
}

impl Default for ProfilerPanel {
    fn default() -> Self {
        Self::new()
    }
}

// =============================================================================
// Helpers
// =============================================================================

fn default_expanded_sections() -> HashSet<&'static str> {
    ["CPU Phases", "GPU Passes", "Resources"].into_iter().collect()
}

fn build_divider(colors: &ProfilerColors) -> View {
    View::new().style(
        Style::new()
            .height(1.0)
            .background(colors.divider)
            .pointer_events(false),
    )
}

/// Builds a close icon view, preferring the SVG texture if ambient icons are loaded.
fn close_icon(color: Color) -> View {
    let source = match WidgetIcons::current() {
        Some(icons) => IconSource::Texture(icons.close),
        None => IconSource::glyph('\u{00D7}'), // × fallback
    };
    // The SVG rasterizes with slight visual weight below center at small
    // sizes due to anti-aliasing. margin_bottom nudges it up to look centered.
    icon(source)
        .size(12.0)
        .color(color)
        .build()
        .with_style(|s| s.pointer_events(false).margin_bottom(1.0))
}

/// Builds a disclosure icon (▶ or ▼) for collapsible sections.
pub(super) fn disclosure_icon(expanded: bool, color: Color) -> View {
    let source = match WidgetIcons::current() {
        Some(icons) => {
            if expanded {
                IconSource::Texture(icons.disclosure_down)
            } else {
                IconSource::Texture(icons.disclosure_right)
            }
        }
        None => {
            if expanded {
                IconSource::glyph('\u{25BC}') // ▼
            } else {
                IconSource::glyph('\u{25B6}') // ▶
            }
        }
    };
    icon(source).size(10.0).color(color).build()
}

/// Formats microseconds as a human-readable time string.
/// Quantize a microsecond timing value to reduce unique formatted strings.
///
/// Without quantization, sub-microsecond jitter produces a different string
/// every frame (e.g. "2.46ms" → "2.47ms"), each of which misses the text
/// measurement cache. Snapping to discrete steps keeps strings stable across
/// frames while preserving meaningful precision.
fn quantize_us(us: f64) -> f64 {
    if us >= 10_000.0 {
        // >= 10ms: nearest 100μs (0.1ms)
        (us / 100.0).round() * 100.0
    } else if us >= 1000.0 {
        // 1ms–10ms: nearest 50μs (0.05ms)
        (us / 50.0).round() * 50.0
    } else if us >= 100.0 {
        // 100μs–1ms: nearest 10μs
        (us / 10.0).round() * 10.0
    } else {
        // < 100μs: nearest 5μs
        (us / 5.0).round() * 5.0
    }
}

pub(super) fn format_time(us: f64) -> String {
    let us = quantize_us(us);
    if us >= 1000.0 {
        format!("{:.2}ms", us / 1000.0)
    } else {
        format!("{:.0}\u{00B5}s", us)
    }
}

// =============================================================================
// Golden test helpers
// =============================================================================

#[cfg(feature = "golden-tests")]
impl ProfilerPanel {
    /// Sets a mock snapshot for golden image testing.
    pub fn set_mock_snapshot(&mut self, snapshot: ProfileSnapshot) {
        self.snapshot = Some(snapshot);
    }

    /// Selects a specific frame index for detail display.
    pub fn set_selected_frame(&self, index: Option<usize>) {
        self.selected_frame.set(index);
    }

    /// Builds the panel view for golden image testing.
    pub fn build_test_view(&self) -> Option<View> {
        self.build_overlay_view()
    }
}

#[cfg(feature = "golden-tests")]
impl ProfileSnapshot {
    /// Creates a mock snapshot for golden image testing.
    pub fn new(
        summary: ProfileSummary,
        timeline: Vec<TimelineBar>,
        selected_detail: Option<FrameDetail>,
    ) -> Self {
        Self {
            summary,
            timeline,
            selected_detail,
        }
    }
}

#[cfg(feature = "golden-tests")]
impl TimelineBar {
    /// Creates a mock timeline bar for golden image testing.
    pub fn new(wall_time_us: f64) -> Self {
        Self { wall_time_us }
    }
}

#[cfg(feature = "golden-tests")]
impl FrameDetail {
    /// Creates a mock frame detail for golden image testing.
    pub fn mock(
        frame_number: u64,
        wall_time_us: f64,
        cpu_phases: Vec<CpuSpan>,
    ) -> Self {
        Self {
            frame_number,
            wall_time_us,
            cpu_phases,
            quad_count: 150,
            text_region_count: 5,
            draw_call_count: 3,
            render_target_count: 2,
            delta_upload: DeltaUploadStats {
                total_instances: 800,
                dirty_instances: 40,
                bytes_uploaded: 3200,
                full_upload: false,
            },
            damage_region_count: 2,
            damage_area_fraction: 0.15,
            gpu_timing: Some(GpuFrameTiming {
                passes: vec![
                    lumina::compositor::GpuPassTiming {
                        label: "sdf_render".into(),
                        gpu_us: 800.0,
                    },
                    lumina::compositor::GpuPassTiming {
                        label: "blur_down".into(),
                        gpu_us: 200.0,
                    },
                    lumina::compositor::GpuPassTiming {
                        label: "composite".into(),
                        gpu_us: 150.0,
                    },
                ],
                gpu_total_us: 1150.0,
            }),
            text_cache: Some(lumina::text::TextInstanceCacheStats {
                hits: 94,
                misses: 6,
                stale_misses: 0,
                entries: 48,
            }),
        }
    }
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_panel_starts_hidden() {
        let panel = ProfilerPanel::new();
        assert!(!panel.is_visible());
    }

    #[test]
    fn toggle_visibility() {
        let mut panel = ProfilerPanel::new();
        panel.toggle();
        assert!(panel.is_visible());
        panel.toggle();
        assert!(!panel.is_visible());
    }

    #[test]
    fn format_time_microseconds() {
        assert_eq!(format_time(500.0), "500\u{00B5}s");
    }

    #[test]
    fn format_time_milliseconds() {
        assert_eq!(format_time(8000.0), "8.00ms");
    }

    #[test]
    fn format_time_boundary() {
        assert_eq!(format_time(1000.0), "1.00ms");
    }

    #[test]
    fn quantize_snaps_to_discrete_steps() {
        // < 100μs: nearest 5μs
        assert_eq!(quantize_us(57.3), 55.0);
        assert_eq!(quantize_us(58.0), 60.0);
        // 100μs–1ms: nearest 10μs
        assert_eq!(quantize_us(376.0), 380.0);
        // 1ms–10ms: nearest 50μs
        assert_eq!(quantize_us(2460.0), 2450.0);
        assert_eq!(quantize_us(2480.0), 2500.0);
        // >= 10ms: nearest 100μs
        assert_eq!(quantize_us(10_340.0), 10_300.0);
    }

    #[test]
    fn quantize_stabilizes_format_output() {
        // Jittering values that would produce different strings without quantization
        // now produce the same string.
        assert_eq!(format_time(2460.0), format_time(2470.0)); // both snap to 2450 or 2500
    }

    #[test]
    fn default_sections_expanded() {
        let sections = default_expanded_sections();
        assert!(sections.contains("CPU Phases"));
        assert!(sections.contains("Resources"));
    }
}
