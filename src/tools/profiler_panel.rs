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
use std::time::Duration;

use web_time::Instant;

use lumina::compositor::{
    CpuSpan, DeltaUploadStats, FrameProfile, GpuFrameTiming, ProfileSummary, Profiler,
};
use lumina::{
    Color, CursorStyle, Overflow, OverlayLayer, Position, Radius, Signal, Style, StyleOverride,
    Transition, View, ViewTree,
};

use crate::icons::WidgetIcons;
use crate::layout::{hstack, label, spacer, vstack};
use crate::theme::{Space, TextTier, Theme, ThemeContext};
use crate::widgets::{IconSource, ScrollController, icon};

use super::profiler_sections;
use super::{DockSide, ToolText};

// =============================================================================
// Configuration
// =============================================================================

const DEFAULT_WIDTH: f32 = 320.0;
const MIN_WIDTH: f32 = 240.0;
const MAX_WIDTH_FRACTION: f32 = 0.5;
const OVERLAY_KEY: &str = "__profiler_panel";
/// Minimum interval between live panel view-tree rebuilds (10 Hz).
/// Keeps numbers readable and avoids rebuilding ~330 views at 60–120 Hz.
const REFRESH_INTERVAL: Duration = Duration::from_millis(100);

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
/// Public for building visual test scenes; not part of the stable API.
pub struct ProfileSnapshot {
    pub(super) summary: ProfileSummary,
    pub(super) timeline: Vec<TimelineBar>,
    /// Full captured frame history aligned 1:1 with `timeline`, allowing
    /// scrubbing across every bar while the panel is paused.
    pub(super) captured_frames: Vec<FrameDetail>,
    pub(super) selected_detail: Option<FrameDetail>,
}

/// One bar in the frame timeline.
///
/// Public for building visual test scenes; not part of the stable API.
#[derive(Debug, Clone, Copy)]
pub struct TimelineBar {
    pub(super) wall_time_us: f64,
}

/// Detailed data for a single selected frame.
///
/// Public for building visual test scenes; not part of the stable API.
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

/// Interactive state signature used to detect when the panel must rebuild
/// immediately (outside the 10 Hz data-refresh cadence).
#[derive(Debug, Clone, PartialEq)]
struct PanelUiSignature {
    paused: bool,
    selected_frame: Option<usize>,
    expanded_count: usize,
    expanded_mask: u8,
    width_bits: u32,
    viewport_bits: u32,
    dock_side: DockSide,
    dark_mode: bool,
    target_fps_bits: u32,
}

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
    paused: Signal<bool>,
    selected_frame: Signal<Option<usize>>,
    expanded_sections: Signal<HashSet<&'static str>>,
    content_scroll: ScrollController,

    // ── Profiler Data & Refresh Cadence ─────────────────────────────────
    snapshot: Option<ProfileSnapshot>,
    last_refresh: Option<Instant>,
    last_captured_frame: Option<u64>,
    pending_refresh: bool,
    last_ui_signature: Option<PanelUiSignature>,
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

            paused: Signal::new(false),
            selected_frame: Signal::new(None),
            expanded_sections: Signal::new(default_expanded_sections()),
            content_scroll: ScrollController::new(400.0, 800.0).key_prefix("profiler"),

            snapshot: None,
            last_refresh: None,
            last_captured_frame: None,
            pending_refresh: false,
            last_ui_signature: None,
        }
    }

    // ── Primary API ─────────────────────────────────────────────────────

    /// Update the profiler panel for the current frame.
    ///
    /// Reads profiling data from `profiler`, builds the visualization, and
    /// manages the overlay on `tree`. Call this once per frame, typically
    /// right before rendering.
    ///
    /// Live data refreshes are throttled to 10 Hz so the panel stays readable
    /// without rebuilding its view tree on every 60–120 Hz frame. Interactive
    /// changes (pause/resume, scrubbing a bar, toggling sections, resizing)
    /// rebuild immediately.
    pub fn update(&mut self, tree: &mut ViewTree, profiler: &Profiler) {
        // Sync visibility from signal (close button sets it)
        if !self.visible_signal.get() && self.visible {
            self.visible = false;
        }

        if !self.visible {
            tree.remove_overlay(OVERLAY_KEY);
            self.pending_refresh = false;
            self.last_ui_signature = None;
            return;
        }

        // Compute viewport width for resize handle
        let viewport_w = tree.cached_bounds().map(|b| b.width).unwrap_or(900.0);
        self.viewport_width.set(viewport_w);

        let paused = self.paused.get();
        let ui_sig = self.current_ui_signature(viewport_w);
        let ui_changed = self.last_ui_signature.as_ref() != Some(&ui_sig);
        let overlay_exists = tree.overlay_mut(OVERLAY_KEY).is_some();

        let now = Instant::now();
        let latest_frame = profiler.latest().map(|f| f.frame_number);
        let has_new_frame = latest_frame.is_some() && latest_frame != self.last_captured_frame;
        let interval_elapsed = self
            .last_refresh
            .is_none_or(|t| now.duration_since(t) >= REFRESH_INTERVAL);

        let should_capture = if paused {
            // While paused, keep the frozen snapshot so timeline bars and
            // selected frame stay locked. Capture once if we have nothing yet.
            self.snapshot.is_none()
        } else {
            self.snapshot.is_none() || (has_new_frame && interval_elapsed)
        };

        if should_capture {
            self.capture_snapshot(profiler);
            self.last_refresh = Some(now);
            self.last_captured_frame = latest_frame;
            self.pending_refresh = false;
        } else if !paused && has_new_frame {
            // A newer frame arrived inside the 100 ms throttle window; arm a
            // trailing deadline so the panel shows it once the window ends.
            self.pending_refresh = true;
        }

        let needs_rebuild = !overlay_exists || should_capture || ui_changed;

        // Position panel at the docked edge
        let panel_w = self.width.get();
        let offset_x = match self.dock_side {
            DockSide::Right => viewport_w - panel_w,
            DockSide::Left => 0.0,
        };

        if !needs_rebuild {
            // Keep scroll physics / fade responsive even between 10 Hz data refreshes.
            if let Some(overlay_tree) = tree.overlay_mut(OVERLAY_KEY) {
                crate::scroll_registry::drive_bounds(overlay_tree);
                crate::scroll_registry::snap_offsets(overlay_tree);
                crate::scroll_registry::drive_fades(overlay_tree);
            }
            return;
        }

        // Build the panel view
        let Some(overlay_view) = self.build_overlay_view() else {
            return;
        };
        self.last_ui_signature = Some(ui_sig);

        // Update or create the overlay
        if let Some(overlay_tree) = tree.overlay_mut(OVERLAY_KEY) {
            // The panel's scroll view registered itself during build; drive
            // it against the overlay tree, which the runner never sees.
            crate::scroll_registry::drive_bounds(overlay_tree);
            let _ = overlay_tree.set_root(overlay_view);
            crate::scroll_registry::snap_offsets(overlay_tree);
            crate::scroll_registry::drive_fades(overlay_tree);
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
            tree.set_overlay(OverlayLayer::new(OVERLAY_KEY, overlay_tree).z_index(1000));
        }
    }

    /// Returns the next wall-clock deadline at which the panel wants a trailing
    /// refresh frame, or `None` when idle or paused.
    ///
    /// Outer runners merge this into `about_to_wait`'s `ControlFlow::WaitUntil`
    /// so an idle app stays asleep instead of spinning at 60 fps while the
    /// profiler is open, yet still flushes the last frame of a burst.
    pub fn next_refresh_deadline(&self) -> Option<Instant> {
        if !self.visible || self.paused.get() || !self.pending_refresh {
            return None;
        }
        self.last_refresh.map(|t| t + REFRESH_INTERVAL)
    }

    // ── Visibility ──────────────────────────────────────────────────────

    /// Toggle panel visibility.
    pub fn toggle(&mut self) {
        self.visible = !self.visible;
        self.visible_signal.set(self.visible);
    }

    /// Sets panel visibility explicitly.
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
        self.visible_signal.set(visible);
    }

    /// Whether the panel is currently visible.
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Whether live capture is currently paused for frame inspection.
    pub fn is_paused(&self) -> bool {
        self.paused.get()
    }

    /// Pauses or resumes live capture. Resuming clears any pinned timeline
    /// selection and returns to following the latest frame.
    pub fn set_paused(&mut self, paused: bool) {
        self.paused.set(paused);
        if !paused {
            self.selected_frame.set(None);
        }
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

    /// Sets which edge of the viewport the profiler panel docks to.
    pub fn set_dock_side(&mut self, side: DockSide) {
        self.dock_side = side;
    }

    /// Returns which edge the profiler panel docks to.
    pub fn dock_side(&self) -> DockSide {
        self.dock_side
    }

    /// Sets whether the profiler panel renders with the dark palette (default `true`).
    pub fn set_dark_mode(&mut self, dark: bool) {
        self.dark_mode = dark;
    }

    /// Returns whether the profiler panel uses the dark palette.
    pub fn is_dark_mode(&self) -> bool {
        self.dark_mode
    }

    fn current_ui_signature(&self, viewport_w: f32) -> PanelUiSignature {
        let expanded = self.expanded_sections.get();
        let mut mask = 0u8;
        if expanded.contains("CPU Phases") {
            mask |= 1;
        }
        if expanded.contains("GPU Passes") {
            mask |= 2;
        }
        if expanded.contains("Resources") {
            mask |= 4;
        }
        PanelUiSignature {
            paused: self.paused.get(),
            selected_frame: self.selected_frame.get(),
            expanded_count: expanded.len(),
            expanded_mask: mask,
            width_bits: self.width.get().to_bits(),
            viewport_bits: viewport_w.to_bits(),
            dock_side: self.dock_side,
            dark_mode: self.dark_mode,
            target_fps_bits: self.target_fps.to_bits(),
        }
    }

    // ── Data Capture ────────────────────────────────────────────────────

    fn capture_snapshot(&mut self, profiler: &Profiler) {
        let Some(summary) = profiler.summary() else {
            self.snapshot = None;
            return;
        };

        // Capture full timeline and per-frame detail together so pausing or
        // clicking any bar inspects that exact frozen frame.
        let history = profiler.history();
        let mut timeline = Vec::with_capacity(history.len());
        let mut captured_frames = Vec::with_capacity(history.len());
        for frame in history.iter() {
            timeline.push(TimelineBar {
                wall_time_us: frame.wall_time_us,
            });
            captured_frames.push(FrameDetail::from_profile(frame));
        }

        let selected_detail = None;

        self.snapshot = Some(ProfileSnapshot {
            summary,
            timeline,
            captured_frames,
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
        // Do NOT prefix with `__`: the engine reserves `__` for positional auto-keys.
        let _scope =
            crate::widgets::enter_component_scope(std::borrow::Cow::Borrowed("profiler_panel"));

        let snapshot = self.snapshot.as_ref()?;
        let panel_theme = if self.dark_mode {
            ThemeContext::current_dark()
        } else {
            ThemeContext::current_light()
        };

        let view = crate::theme::with_theme(panel_theme, || {
            let colors = self.resolve_colors();
            let left_docked = self.dock_side == DockSide::Left;

            let mut panel_children: Vec<View> = vec![
                self.build_header(&snapshot.summary, &colors),
                build_divider(&colors),
                profiler_sections::build_summary(&snapshot.summary, self.target_fps, &colors),
                build_divider(&colors),
                profiler_sections::build_timeline(
                    &snapshot.timeline,
                    &self.selected_frame,
                    &self.paused,
                    self.target_fps,
                    &colors,
                ),
                build_divider(&colors),
            ];

            // Scrollable detail content
            let detail_content = self.build_detail_content(snapshot, &colors);
            let sv = crate::widgets::scroll_view(detail_content)
                .fill()
                .controller(&self.content_scroll);
            panel_children.push(sv.build());

            // Resize handle
            panel_children.push(self.build_resize_handle(&colors));

            // Panel shadow offset depends on dock side
            let shadow_offset = if left_docked { [6.0, 0.0] } else { [-6.0, 0.0] };

            // Accent border on inner edge
            let mut panel_style = Style::new()
                .width(self.width.get())
                .height_percent(100.0)
                .column()
                .gap(Space::Px(0.0))
                .background(colors.panel_bg)
                .text_color(colors.text_primary)
                .overflow(Overflow::Hidden)
                .shadow(16.0, colors.shadow_color, shadow_offset);

            panel_style = if left_docked {
                panel_style.border_right(1.0, colors.accent_border)
            } else {
                panel_style.border_left(1.0, colors.accent_border)
            };

            View::new()
                .key("__profiler_panel")
                .style(panel_style)
                .children(panel_children)
        });

        Some(view)
    }

    fn build_header(&self, summary: &ProfileSummary, colors: &ProfilerColors) -> View {
        let visible = self.visible_signal.clone();
        let paused_signal = self.paused.clone();
        let selected_signal = self.selected_frame.clone();
        let is_paused = self.paused.get();

        // FPS readout: demand-driven apps report fps == 0.0 when sleeping
        // between bursts; display neutral "Idle" instead of red "0 fps".
        let fps = summary.fps;
        let is_idle = fps < 0.5 && summary.frame_count >= 2;
        let (fps_text, fps_color) = if is_idle {
            ("Idle".to_string(), colors.text_secondary)
        } else {
            let color = if fps >= f64::from(self.target_fps) * 0.9 {
                colors.bar_green
            } else if fps >= f64::from(self.target_fps) * 0.5 {
                colors.bar_yellow
            } else {
                colors.bar_red
            };
            (format!("{:.0} fps", fps), color)
        };

        let pause_label = if is_paused { "Resume" } else { "Pause" };
        let pause_bg = if is_paused {
            colors.badge_bg.with_alpha(0.22)
        } else {
            colors.timeline_bg
        };
        let pause_text_color = if is_paused {
            colors.text_value
        } else {
            colors.text_secondary
        };

        hstack([
            // "PROFILER" badge
            View::new()
                .text("PROFILER")
                .tool_tier(TextTier::Footnote)
                .text_color(colors.badge_text)
                .style(
                    Style::new()
                        .background(colors.badge_bg)
                        .corner_radius(Radius::Px(4.0))
                        .padding_edges(
                            Space::Px(2.0),
                            Space::Px(8.0),
                            Space::Px(2.0),
                            Space::Px(8.0),
                        ) // md horizontal
                        .pointer_events(false),
                ),
            // FPS indicator
            View::new()
                .text(fps_text)
                .tool_tier(TextTier::Caption)
                .text_color(fps_color)
                .style(Style::new().pointer_events(false)),
            spacer().build(),
            // Pause / Resume toggle
            View::new()
                .text(pause_label)
                .tool_tier(TextTier::Footnote)
                .text_color(pause_text_color)
                .style(
                    Style::new()
                        .height(22.0)
                        .center()
                        .padding_edges(
                            Space::Px(0.0),
                            Space::Px(8.0),
                            Space::Px(0.0),
                            Space::Px(8.0),
                        )
                        .background(pause_bg)
                        .corner_radius(Radius::Px(4.0))
                        .cursor(CursorStyle::Pointer)
                        .pointer_events(true),
                )
                .hover_style(StyleOverride::new().background(colors.badge_bg.with_alpha(0.3)))
                .transition(Transition::SNAPPY)
                .role(lumina::Role::Button)
                .label(if is_paused {
                    "Resume live profiling"
                } else {
                    "Pause profiler"
                })
                .on_click(move || {
                    let next = !paused_signal.get();
                    paused_signal.set(next);
                    if !next {
                        selected_signal.set(None);
                    }
                }),
            // Close button
            View::new()
                .style(
                    Style::new()
                        .width(24.0)
                        .height(24.0)
                        .center()
                        .corner_radius(Radius::Px(4.0))
                        .cursor(CursorStyle::Pointer)
                        .pointer_events(true),
                )
                .hover_style(StyleOverride::new().background(Color::rgba(255, 60, 60, 30)))
                .pressed_style(StyleOverride::new().background(Color::rgba(255, 60, 60, 50)))
                .transition(Transition::SNAPPY)
                .role(lumina::Role::Button)
                .label("Close profiler")
                .children([close_icon(colors.close_color)])
                .on_click(move || {
                    visible.set(false);
                }),
        ])
        .gap(Space::Md)
        .padding(Space::Md)
        .build()
        .with_style(|s| {
            s.background(colors.header_bg)
                .min_height(36.0)
                .pointer_events(false)
        })
    }

    fn build_detail_content(&self, snapshot: &ProfileSnapshot, colors: &ProfilerColors) -> View {
        let mut sections: Vec<View> = Vec::new();

        // Live snapshots store every captured frame so clicking any bar while
        // paused inspects that exact frame; mock snapshots supply `selected_detail`.
        let active_detail = if !snapshot.captured_frames.is_empty() {
            match self.selected_frame.get() {
                Some(idx) => snapshot
                    .captured_frames
                    .get(idx)
                    .or_else(|| snapshot.captured_frames.last()),
                None => snapshot.captured_frames.last(),
            }
        } else {
            snapshot.selected_detail.as_ref()
        };

        if let Some(detail) = active_detail {
            // Frame info header
            sections.push(
                hstack([
                    label(format!("Frame #{}", detail.frame_number))
                        .tool_tier(TextTier::Caption)
                        .color(colors.text_secondary)
                        .build(),
                    spacer().build(),
                    label(format_time(detail.wall_time_us))
                        .tool_tier(TextTier::Caption)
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
            if let Some(gpu) =
                profiler_sections::build_gpu_breakdown(detail, &self.expanded_sections, colors)
            {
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
                    .tool_tier(TextTier::Caption)
                    .color(colors.text_secondary)
                    .build(),
            );
        }

        // Extra right padding keeps right-aligned metric values clear of both
        // the scroll view's vertical scrollbar and the 6px dock resize handle.
        vstack(sections)
            .gap(Space::Md)
            .padding_edges(Space::Md, Space::Px(18.0), Space::Lg, Space::Md)
            .build()
            .with_style(|s| s.width_percent(100.0))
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
                        let desired = if left_docked { e.x } else { vw - e.x };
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
    ["CPU Phases", "GPU Passes", "Resources"]
        .into_iter()
        .collect()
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
        Some(icons) => icons.close,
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

/// Builds a rotating disclosure chevron for collapsible sections.
pub(super) fn disclosure_icon(key: &str, expanded: bool, color: Color) -> View {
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

/// Formats microseconds as a human-readable time string.
pub(super) fn format_time(us: f64) -> String {
    let us = quantize_us(us);
    if us >= 1000.0 {
        format!("{:.2}ms", us / 1000.0)
    } else {
        format!("{:.0}\u{00B5}s", us)
    }
}

// =============================================================================
// Visual test helpers
// =============================================================================

#[cfg(feature = "testing")]
impl ProfilerPanel {
    /// Sets a mock snapshot for visual tests.
    pub fn set_mock_snapshot(&mut self, snapshot: ProfileSnapshot) {
        self.snapshot = Some(snapshot);
    }

    /// Selects a specific frame index for detail display.
    pub fn set_selected_frame(&self, index: Option<usize>) {
        self.selected_frame.set(index);
    }

    /// Builds the panel view for visual tests.
    pub fn build_test_view(&self) -> Option<View> {
        self.build_overlay_view()
    }
}

#[cfg(feature = "testing")]
impl ProfileSnapshot {
    /// Creates a mock snapshot for visual tests.
    pub fn new(
        summary: ProfileSummary,
        timeline: Vec<TimelineBar>,
        selected_detail: Option<FrameDetail>,
    ) -> Self {
        Self {
            summary,
            timeline,
            captured_frames: Vec::new(),
            selected_detail,
        }
    }
}

#[cfg(feature = "testing")]
impl TimelineBar {
    /// Creates a mock timeline bar for visual tests.
    pub fn new(wall_time_us: f64) -> Self {
        Self { wall_time_us }
    }
}

#[cfg(feature = "testing")]
impl FrameDetail {
    /// Creates a mock frame detail for visual tests.
    pub fn mock(frame_number: u64, wall_time_us: f64, cpu_phases: Vec<CpuSpan>) -> Self {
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

    #[test]
    fn pause_and_resume_clears_selected_frame() {
        let mut panel = ProfilerPanel::new();
        assert!(!panel.is_paused());
        panel.selected_frame.set(Some(12));
        panel.set_paused(true);
        assert!(panel.is_paused());
        assert_eq!(panel.selected_frame.get(), Some(12));

        panel.set_paused(false);
        assert!(!panel.is_paused());
        assert_eq!(panel.selected_frame.get(), None);
    }

    #[test]
    fn dock_side_and_dark_mode_accessors() {
        let mut panel = ProfilerPanel::new();
        assert_eq!(panel.dock_side(), DockSide::Left);
        assert!(panel.is_dark_mode());

        panel.set_dock_side(DockSide::Right);
        panel.set_dark_mode(false);
        assert_eq!(panel.dock_side(), DockSide::Right);
        assert!(!panel.is_dark_mode());
    }
}
