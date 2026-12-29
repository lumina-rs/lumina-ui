//! Visual 5-lens flight-recorder trace inspector (`TraceScopePanel`).
//!
//! Renders a frame-synchronized visual scope over any [`TraceSession`]
//! (either frozen in-app via the `F10` hotkey, loaded from a `.lumina-trace`
//! file, or pulled remotely over Live Connect):
//!
//! 1. **Frame Filmstrip & Anomaly Pins** — vertical bars vs frame budget with
//!    interaction, layout-churn, cache-churn, fallback, and warning pins.
//! 2. **CPU/GPU Flamegraph + Baseline Ghost Diff** — nested microsecond spans,
//!    aligned GPU pass track, span-pinned event lollipops, and median ghost
//!    comparisons.
//! 3. **Spatial Wireframe Heatmap** — projects damage rects, diff-churn
//!    ratios, and render-cost highlights onto the captured wireframe.
//! 4. **State-Machine & Causal Swimlanes** — discrete `Drag`, `Overlays`,
//!    `Menus`, `Back / IME`, and `Transitions` tracks linked to frames.
//! 5. **Aggregated Resource & Batching Strip** — layout reuse ratio, quad
//!    batches vs instances, text pipelines, cache misses, and shelf evictions.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use lumina::{
    AlignItems, Color, CursorStyle, EventResult, JustifyContent, Key, KeyEvent, Overflow,
    OverlayLayer, Radius, Role, Signal, Style, StyleOverride, View, ViewTree, clone,
};
use lumina_devtools::trace::{
    AnomalyKind, DominantPhase, FrameSummary, SwimlaneTrack, TraceAnalyzerConfig, TraceCapture,
    TraceError, TraceRecorderHandle, TraceSession, export_chrome_trace_json,
};

use crate::component;
use crate::icons::WidgetIcons;
use crate::layout::{divider, hstack, label, spacer, vstack};
use crate::overlay::Tooltip;
use crate::theme::{
    ElevationStyle, FocusIndicatorStyle, Space, TextTier, Theme, ThemeContext, accessible_ink,
};
use crate::widgets::focus::focus_on_itself;
use crate::widgets::{
    ButtonVariant, ControlSize, ScrollController, TextFieldState, button, icon_button, split_view,
    with_control_size,
};

use super::ToolText;
use super::trace_scope_sections;

const OVERLAY_KEY: &str = "__trace_scope_panel";

/// Active view mode inside the Flamegraph lens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FlamegraphViewMode {
    /// Hierarchical CPU/GPU flamegraph for the currently selected frame.
    Frame,
    /// Aggregated span hotspots across every frame in the session.
    Hotspots,
}

impl FlamegraphViewMode {
    /// Ordered labels matching [`crate::widgets::segmented_control_controlled`] indices.
    pub const LABELS: [&'static str; 2] = ["Frame", "Hotspots"];

    /// Zero-based index for segmented controls.
    #[must_use]
    pub const fn to_index(self) -> usize {
        match self {
            Self::Frame => 0,
            Self::Hotspots => 1,
        }
    }

    /// Maps a segmented-control index back to [`FlamegraphViewMode`].
    #[must_use]
    pub const fn from_index(idx: usize) -> Self {
        if idx == 1 {
            Self::Hotspots
        } else {
            Self::Frame
        }
    }
}

/// Customization options for [`TraceScopePanel`].
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct TraceScopeConfig {
    /// Whether to display the Spatial Wireframe Heatmap lens (default: `true`).
    pub show_wireframe: bool,
    /// Whether to display the State-Machine & Custom Swimlanes lens (default: `true`).
    pub show_swimlanes: bool,
    /// Whether to display the Resources, Batching & Anomalies lens (default: `true`).
    pub show_counters: bool,
    /// Whether Save/Export defaults to privacy-redacted captures (default: `false`).
    pub redact_on_save: bool,
    /// Custom phase classification and target-FPS rules applied when decoding
    /// or freezing captures.
    pub analyzer: TraceAnalyzerConfig,
}

impl Default for TraceScopeConfig {
    fn default() -> Self {
        Self {
            show_wireframe: true,
            show_swimlanes: true,
            show_counters: true,
            redact_on_save: false,
            analyzer: TraceAnalyzerConfig::default(),
        }
    }
}

impl TraceScopeConfig {
    /// Shows or hides the Spatial Wireframe Heatmap pane.
    #[must_use]
    pub const fn show_wireframe(mut self, show: bool) -> Self {
        self.show_wireframe = show;
        self
    }

    /// Shows or hides the State-Machine Swimlanes pane.
    #[must_use]
    pub const fn show_swimlanes(mut self, show: bool) -> Self {
        self.show_swimlanes = show;
        self
    }

    /// Shows or hides the Resources, Batching & Anomalies pane.
    #[must_use]
    pub const fn show_counters(mut self, show: bool) -> Self {
        self.show_counters = show;
        self
    }

    /// Sets whether Save/Export defaults to scrubbing dynamic user strings.
    #[must_use]
    pub const fn redact_on_save(mut self, redact: bool) -> Self {
        self.redact_on_save = redact;
        self
    }

    /// Sets custom analyzer rules (phase classification + target FPS override).
    #[must_use]
    pub fn analyzer(mut self, analyzer: TraceAnalyzerConfig) -> Self {
        self.analyzer = analyzer;
        self
    }
}

/// Active spatial overlay layer projected onto the wireframe lens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WireframeLayer {
    /// Highlight `DamageTracker::mark_damaged` rectangles.
    Damage,
    /// Highlight layout diff churn (`created`, `style_updated`, `fully_reused`).
    DiffChurn,
    /// Highlight blur/material/upload hotspots and selected `ViewId`.
    RenderCost,
}

impl WireframeLayer {
    /// Ordered variants matching [`crate::widgets::segmented_control_controlled`] indices.
    pub const ALL: [Self; 3] = [Self::Damage, Self::DiffChurn, Self::RenderCost];

    /// Ordered labels matching [`Self::ALL`].
    pub const LABELS: [&'static str; 3] = ["Damage", "Diff Churn", "Render Cost"];

    /// Short toggle button label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Damage => "Damage",
            Self::DiffChurn => "Diff Churn",
            Self::RenderCost => "Render Cost",
        }
    }

    /// Zero-based index for [`crate::widgets::segmented_control_controlled`].
    #[must_use]
    pub const fn to_index(self) -> usize {
        match self {
            Self::Damage => 0,
            Self::DiffChurn => 1,
            Self::RenderCost => 2,
        }
    }

    /// Maps a segmented-control index back to [`WireframeLayer`].
    #[must_use]
    pub const fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::DiffChurn,
            2 => Self::RenderCost,
            _ => Self::Damage,
        }
    }
}

/// Theme-derived color and interaction palette for [`TraceScopePanel`].
pub(super) struct TraceScopeColors {
    pub(super) surface: Color,
    pub(super) surface_elevated: Color,
    pub(super) border: Color,
    pub(super) text: Color,
    pub(super) text_secondary: Color,
    pub(super) text_tertiary: Color,
    pub(super) primary: Color,
    pub(super) selection: Color,
    pub(super) success: Color,
    pub(super) warning: Color,
    pub(super) error: Color,
    pub(super) hover_overlay: Color,
    pub(super) press_overlay: Color,
    pub(super) backdrop: Color,
    pub(super) shadow: Color,
    pub(super) elevation: ElevationStyle,
    pub(super) focus_style: FocusIndicatorStyle,
    pub(super) focus_width: f32,
    pub(super) focus_color: Color,
    pub(super) focus_offset: f32,
    pub(super) phase_input: Color,
    pub(super) phase_diff: Color,
    pub(super) phase_layout: Color,
    pub(super) phase_compositor: Color,
    pub(super) phase_present: Color,
    pub(super) phase_app: Color,
}

impl TraceScopeColors {
    pub(super) fn from_theme(theme: &dyn Theme) -> Self {
        let c = theme.colors();
        let focus = theme.focus_ring();
        let is_dark = c.background.linear_r() * 0.2126
            + c.background.linear_g() * 0.7152
            + c.background.linear_b() * 0.0722
            < 0.5;
        Self {
            surface: c.surface,
            surface_elevated: c.surface_elevated,
            border: c.divider,
            text: c.text,
            text_secondary: c.text_secondary,
            text_tertiary: c.text_tertiary,
            primary: c.primary,
            selection: c.selection,
            success: c.success,
            warning: c.warning,
            error: c.error,
            hover_overlay: c.hover_overlay,
            press_overlay: c.press_overlay,
            backdrop: Color::BLACK.with_alpha(if is_dark { 0.55 } else { 0.32 }),
            shadow: Color::BLACK.with_alpha(if is_dark { 0.42 } else { 0.18 }),
            elevation: theme.elevation_style(),
            focus_style: focus.style,
            focus_width: focus.width,
            focus_color: focus.color,
            focus_offset: focus.offset,
            phase_input: c.secondary,
            phase_diff: c.warning,
            phase_layout: c.primary,
            phase_compositor: c.success,
            phase_present: c.text_secondary,
            phase_app: c.secondary,
        }
    }

    pub(super) fn phase_color(&self, phase: DominantPhase) -> Color {
        match phase {
            DominantPhase::Input => self.phase_input,
            DominantPhase::Diff => self.phase_diff,
            DominantPhase::Layout => self.phase_layout,
            DominantPhase::Compositor => self.phase_compositor,
            DominantPhase::Present => self.phase_present,
            DominantPhase::App => self.phase_app,
            _ => self.phase_app,
        }
    }

    pub(super) fn anomaly_color(&self, kind: AnomalyKind) -> Color {
        match kind {
            AnomalyKind::Interaction => self.phase_input,
            AnomalyKind::LayoutChurn => self.warning,
            AnomalyKind::CacheChurn => self.phase_app,
            AnomalyKind::Fallback => self.warning,
            AnomalyKind::FrameSpike | AnomalyKind::WarningOrError => self.error,
            AnomalyKind::DroppedRecords => self.text_tertiary,
            AnomalyKind::Marker => self.primary,
            AnomalyKind::UserAnomaly => self.warning,
            _ => self.warning,
        }
    }

    /// Resolves high-contrast text ink against an arbitrary backing fill
    /// (such as active swimlane pills or damage badges).
    pub(super) fn ink_on(&self, backing: Color) -> Color {
        accessible_ink(self.text, backing, 4.5)
    }

    /// Applies theme hover/press overlays and keyboard focus ring to a custom
    /// interactive control view.
    pub(super) fn interactive_chrome(&self, view: View) -> View {
        focus_on_itself(
            view.focusable(true)
                .hover_style(StyleOverride::new().background_overlay(self.hover_overlay))
                .pressed_style(StyleOverride::new().background_overlay(self.press_overlay)),
            self.focus_style,
            self.focus_width,
            self.focus_color,
            self.focus_offset,
        )
    }
}

/// Optional host callbacks for saving `.lumina-trace` captures or exporting
/// Perfetto/Chrome Trace JSON (e.g. native file dialogs or browser downloads).
#[derive(Clone, Default)]
#[non_exhaustive]
pub struct TraceScopeCallbacks {
    /// Invoked when the user clicks "Save Trace" with encoded bytes.
    pub on_save_trace: Option<Rc<dyn Fn(&[u8]) -> Result<String, String>>>,
    /// Invoked when the user clicks "Export Perfetto JSON" with JSON text.
    pub on_export_json: Option<Rc<dyn Fn(&str) -> Result<String, String>>>,
    /// Invoked when the user selects a `ViewId` in the trace scope (e.g. to
    /// jump to Live Connect's Inspector).
    pub on_select_view: Option<Rc<dyn Fn(u64)>>,
}

crate::theme::impl_config_builders!(TraceScopeConfig, TraceScopeCallbacks);

/// Shared reactive state backing both the in-app overlay and embedded workspace
/// views of [`TraceScopePanel`].
#[derive(Clone)]
pub(super) struct TraceScopeState {
    pub(super) session: Rc<RefCell<Option<TraceSession>>>,
    pub(super) baseline_session: Rc<RefCell<Option<TraceSession>>>,
    pub(super) session_rev: Signal<u64>,
    pub(super) selected_frame: Signal<usize>,
    pub(super) selected_span: Signal<Option<u64>>,
    pub(super) selected_view_id: Signal<Option<u64>>,
    pub(super) wireframe_layer: Signal<WireframeLayer>,
    pub(super) flamegraph_mode: Signal<FlamegraphViewMode>,
    pub(super) span_filter: TextFieldState,
    pub(super) show_baseline_ghost: Signal<bool>,
    pub(super) redact_on_save: Signal<bool>,
    pub(super) split_vertical: Signal<f32>,
    pub(super) split_top: Signal<f32>,
    pub(super) split_bottom: Signal<f32>,
    pub(super) flamegraph_scroll: ScrollController,
    pub(super) swimlanes_scroll: ScrollController,
    pub(super) counters_scroll: ScrollController,
    pub(super) swimlane_lane_scrolls: [ScrollController; 5],
    pub(super) custom_lane_scrolls: Rc<RefCell<HashMap<String, ScrollController>>>,
    pub(super) status_note: Signal<Option<String>>,
    pub(super) visible: Signal<bool>,
    pub(super) config: Rc<RefCell<TraceScopeConfig>>,
    pub(super) callbacks: Rc<RefCell<TraceScopeCallbacks>>,
}

impl TraceScopeState {
    /// Returns a persistent horizontal [`ScrollController`] for a custom
    /// swimlane track name, creating it on first use.
    pub(super) fn custom_lane_scroll(&self, track_name: &str) -> ScrollController {
        let mut map = self.custom_lane_scrolls.borrow_mut();
        if let Some(ctrl) = map.get(track_name) {
            return ctrl.clone();
        }
        let ctrl =
            ScrollController::horizontal(0.0, 0.0).key_prefix(format!("ts_sl_custom_{track_name}"));
        map.insert(track_name.to_owned(), ctrl.clone());
        ctrl
    }
    /// Selects a frame index (clamped) and auto-picks the heaviest child span
    /// with pinned events so the detail inspector remains populated while
    /// scrubbing frames.
    pub(super) fn select_frame_index(&self, index: usize) {
        let (clamped, best_span) = {
            let guard = self.session.borrow();
            let Some(session) = guard.as_ref() else {
                return;
            };
            let max_idx = session.frames().len().saturating_sub(1);
            let idx = index.min(max_idx);
            let span_id = session.frame(idx).and_then(pick_initial_span);
            (idx, span_id)
        };
        self.selected_frame.set(clamped);
        self.selected_span.set(best_span);
    }
}

/// Reusable 5-lens visual trace inspector panel.
///
/// Can be mounted either:
/// - **In-app as a freeze-first overlay** (`open_frozen` / `close` / `update`)
///   inside any `lumina-ui` application built with `--features trace-viewer`, or
/// - **Embedded inside a desktop/WASM workspace** (`build_embedded_view`) such
///   as `lumina-builder`'s Live Connect **Trace** tab or a standalone viewer.
#[derive(Clone)]
pub struct TraceScopePanel {
    state: TraceScopeState,
    needs_overlay_rebuild: bool,
    was_visible: bool,
    resumed_recorder: Option<TraceRecorderHandle>,
}

impl Default for TraceScopePanel {
    fn default() -> Self {
        Self::new()
    }
}

impl TraceScopePanel {
    /// Creates an empty, initially hidden [`TraceScopePanel`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: TraceScopeState {
                session: Rc::new(RefCell::new(None)),
                baseline_session: Rc::new(RefCell::new(None)),
                session_rev: Signal::new(0),
                selected_frame: Signal::new(0),
                selected_span: Signal::new(None),
                selected_view_id: Signal::new(None),
                wireframe_layer: Signal::new(WireframeLayer::Damage),
                flamegraph_mode: Signal::new(FlamegraphViewMode::Frame),
                span_filter: TextFieldState::new(""),
                show_baseline_ghost: Signal::new(true),
                redact_on_save: Signal::new(false),
                split_vertical: Signal::new(0.60),
                split_top: Signal::new(0.58),
                split_bottom: Signal::new(0.48),
                flamegraph_scroll: ScrollController::new(0.0, 0.0).key_prefix("ts-flamegraph"),
                swimlanes_scroll: ScrollController::new(0.0, 0.0).key_prefix("ts-swimlanes"),
                counters_scroll: ScrollController::new(0.0, 0.0).key_prefix("ts-counters"),
                swimlane_lane_scrolls: std::array::from_fn(|i| {
                    ScrollController::horizontal(0.0, 0.0)
                        .key_prefix(format!("ts_sl_lane_{}", SwimlaneTrack::ALL[i].label()))
                }),
                custom_lane_scrolls: Rc::new(RefCell::new(HashMap::new())),
                status_note: Signal::new(None),
                visible: Signal::new(false),
                config: Rc::new(RefCell::new(TraceScopeConfig::default())),
                callbacks: Rc::new(RefCell::new(TraceScopeCallbacks::default())),
            },
            needs_overlay_rebuild: false,
            was_visible: false,
            resumed_recorder: None,
        }
    }

    /// Configures host save/export/selection callbacks.
    pub fn set_callbacks(&self, callbacks: TraceScopeCallbacks) {
        *self.state.callbacks.borrow_mut() = callbacks;
    }

    /// Configures lens visibility, redaction defaults, and custom analyzer rules.
    pub fn set_config(&mut self, config: TraceScopeConfig) {
        self.state.redact_on_save.set(config.redact_on_save);
        *self.state.config.borrow_mut() = config;
        let next = self.state.session_rev.get().wrapping_add(1);
        self.state.session_rev.set(next);
        self.needs_overlay_rebuild = true;
    }

    /// Loads a baseline [`TraceSession`] for A/B comparison against the active
    /// capture (replaces the Flamegraph ghost rail with the baseline's median
    /// span durations and shows median/p95 deltas in the summary bar).
    pub fn set_baseline_session(&mut self, baseline: TraceSession) {
        *self.state.baseline_session.borrow_mut() = Some(baseline);
        self.state.show_baseline_ghost.set(true);
        let next = self.state.session_rev.get().wrapping_add(1);
        self.state.session_rev.set(next);
        self.needs_overlay_rebuild = true;
    }

    /// Decodes `.lumina-trace` bytes and mounts them as the A/B comparison baseline.
    ///
    /// # Errors
    /// Returns [`TraceError`] if the binary capture cannot be decoded.
    pub fn set_baseline_bytes(&mut self, bytes: &[u8]) -> Result<(), TraceError> {
        let capture = TraceCapture::decode_bytes(bytes)?;
        let analyzer = self.state.config.borrow().analyzer.clone();
        self.set_baseline_session(capture.into_session_with_config(analyzer));
        Ok(())
    }

    /// Clears any loaded A/B comparison baseline and restores intra-session
    /// quiet-frame median ghost comparisons.
    pub fn clear_baseline(&mut self) {
        *self.state.baseline_session.borrow_mut() = None;
        let next = self.state.session_rev.get().wrapping_add(1);
        self.state.session_rev.set(next);
        self.needs_overlay_rebuild = true;
    }

    /// Returns whether an A/B comparison baseline session is currently loaded.
    #[must_use]
    pub fn has_baseline(&self) -> bool {
        self.state.baseline_session.borrow().is_some()
    }

    /// Returns whether the in-app overlay is currently open.
    #[must_use]
    pub fn is_visible(&self) -> bool {
        self.state.visible.get()
    }

    /// Loads an indexed [`TraceSession`] and jumps to the most informative frame
    /// (first frame with a spike/warning/churn anomaly, or the latest frame).
    pub fn load_session(&mut self, session: TraceSession) {
        let initial_frame = pick_initial_frame(&session);
        let initial_span = session.frame(initial_frame).and_then(pick_initial_span);
        *self.state.session.borrow_mut() = Some(session);
        self.state.selected_frame.set(initial_frame);
        self.state.selected_span.set(initial_span);
        self.state.selected_view_id.set(None);
        self.state.status_note.set(None);
        let next = self.state.session_rev.get().wrapping_add(1);
        self.state.session_rev.set(next);
        self.needs_overlay_rebuild = true;
    }

    /// Decodes raw `.lumina-trace` bytes and loads the resulting session.
    ///
    /// # Errors
    /// Returns [`TraceError`] if the binary capture cannot be decoded.
    pub fn load_bytes(&mut self, bytes: &[u8]) -> Result<(), TraceError> {
        let capture = TraceCapture::decode_bytes(bytes)?;
        let analyzer = self.state.config.borrow().analyzer.clone();
        self.load_session(capture.into_session_with_config(analyzer));
        Ok(())
    }

    /// Returns whether a session is currently loaded.
    #[must_use]
    pub fn has_session(&self) -> bool {
        self.state.session.borrow().is_some()
    }

    /// Returns the currently selected frame index.
    #[must_use]
    pub fn selected_frame(&self) -> usize {
        self.state.selected_frame.get()
    }

    /// Selects a specific frame index (clamped to the loaded session).
    pub fn select_frame(&self, index: usize) {
        self.state.select_frame_index(index);
    }

    /// Freezes `recorder` first (preventing observer-effect pollution from
    /// rendering the panel), snapshots the ring buffer, and opens the in-app
    /// overlay.
    pub fn open_frozen(&mut self, recorder: &TraceRecorderHandle) {
        recorder.set_armed(false);
        let analyzer = self.state.config.borrow().analyzer.clone();
        let session = recorder.freeze_capture().into_session_with_config(analyzer);
        self.load_session(session);
        self.resumed_recorder = Some(recorder.clone());
        self.state.visible.set(true);
        self.needs_overlay_rebuild = true;
    }

    /// Closes the in-app overlay and re-arms the recorder that was frozen when
    /// opened (if any).
    pub fn close(&mut self) {
        self.state.visible.set(false);
        if let Some(recorder) = self.resumed_recorder.take() {
            recorder.set_armed(true);
        }
        self.needs_overlay_rebuild = true;
    }

    /// Toggles the in-app frozen overlay against `recorder`.
    pub fn toggle_frozen(&mut self, recorder: &TraceRecorderHandle) {
        if self.is_visible() {
            self.close();
        } else {
            self.open_frozen(recorder);
        }
    }

    /// Synchronizes the in-app overlay tree (`__trace_scope_panel`) with the
    /// host `ViewTree`. Call once per frame from the app runner.
    pub fn update(&mut self, tree: &mut ViewTree) {
        let visible = self.state.visible.get();
        if !visible {
            if self.was_visible {
                tree.remove_overlay(OVERLAY_KEY);
                if let Some(recorder) = self.resumed_recorder.take() {
                    recorder.set_armed(true);
                }
                self.was_visible = false;
            }
            return;
        }

        let overlay_missing = tree.overlay_mut(OVERLAY_KEY).is_none();
        if !self.was_visible || self.needs_overlay_rebuild || overlay_missing {
            let root = self.build_overlay_view();
            if let Ok(overlay_tree) = ViewTree::new(root) {
                tree.set_overlay(OverlayLayer::new(OVERLAY_KEY, overlay_tree).z_index(1050));
            }
            self.was_visible = true;
            self.needs_overlay_rebuild = false;
        }
    }

    /// Builds the 5-lens workspace body for embedding inside `lumina-builder`
    /// Live Connect, a standalone viewer, or a web showcase.
    #[must_use]
    pub fn build_embedded_view(&self) -> View {
        let state = self.state.clone();
        component("trace_scope_workspace", move || {
            with_control_size(ControlSize::Small, || build_scope_body(&state, false))
        })
        .with_style(|s| {
            s.width_percent(100.0)
                .height_percent(100.0)
                .min_width(0.0)
                .min_height(0.0)
        })
    }

    fn build_overlay_view(&self) -> View {
        let state = self.state.clone();
        component("trace_scope_overlay", move || {
            let theme = ThemeContext::current_theme();
            let colors = TraceScopeColors::from_theme(theme.as_ref());
            let inner = with_control_size(ControlSize::Small, || build_scope_body(&state, true));

            let mut card_style = Style::new()
                .flex_grow(1.0)
                .min_width(0.0)
                .min_height(0.0)
                .background(colors.surface)
                .border(1.0, colors.border)
                .corner_radius(Radius::Lg)
                .overflow(Overflow::Hidden);
            if matches!(
                colors.elevation,
                ElevationStyle::Shadow | ElevationStyle::Blur
            ) {
                card_style = card_style.shadow(24.0, colors.shadow, [0.0, 12.0]);
            }

            View::new()
                .key(OVERLAY_KEY)
                .role(Role::Dialog)
                .label("Lumina Trace Scope")
                .style(
                    Style::new()
                        .width_percent(100.0)
                        .height_percent(100.0)
                        .padding(Space::Md)
                        .background(colors.backdrop)
                        .justify(JustifyContent::Center)
                        .align(AlignItems::Stretch),
                )
                .child(View::new().style(card_style).child(inner))
        })
    }
}

fn pick_initial_frame(session: &TraceSession) -> usize {
    let frames = session.frames();
    if frames.is_empty() {
        return 0;
    }
    // Prefer worst frame spike or first frame with layout/cache/warning anomaly.
    if let Some((idx, _)) = frames
        .iter()
        .enumerate()
        .filter(|(_, f)| {
            f.anomalies.iter().any(|a| {
                matches!(
                    a.kind,
                    AnomalyKind::FrameSpike
                        | AnomalyKind::WarningOrError
                        | AnomalyKind::LayoutChurn
                        | AnomalyKind::CacheChurn
                )
            })
        })
        .max_by_key(|(_, f)| f.duration_us)
    {
        return idx;
    }
    frames.len().saturating_sub(1)
}

fn pick_initial_span(frame: &FrameSummary) -> Option<u64> {
    frame
        .spans
        .iter()
        .filter(|s| s.depth > 0 && !s.pinned_events.is_empty())
        .max_by_key(|s| s.duration_us)
        .or_else(|| {
            frame
                .spans
                .iter()
                .filter(|s| s.depth > 0)
                .max_by_key(|s| s.duration_us)
        })
        .map(|s| s.wire_id)
}

fn build_scope_body(state: &TraceScopeState, show_close: bool) -> View {
    let _rev = state.session_rev.get();
    let selected_idx = state.selected_frame.get();
    let selected_span = state.selected_span.get();
    let selected_view_id = state.selected_view_id.get();
    let wf_layer = state.wireframe_layer.get();
    let fg_mode = state.flamegraph_mode.get();
    let span_filter = state.span_filter.get();
    let show_ghost = state.show_baseline_ghost.get();
    let redact_on_save = state.redact_on_save.get();
    let status_note = state.status_note.get();
    let cfg = state.config.borrow().clone();

    let theme = ThemeContext::current_theme();
    let colors = TraceScopeColors::from_theme(theme.as_ref());

    let session_guard = state.session.borrow();
    let Some(session) = session_guard.as_ref() else {
        return build_empty_state(state, &colors, show_close);
    };
    let baseline_guard = state.baseline_session.borrow();
    let baseline_session = baseline_guard.as_ref();

    let total_frames = session.frames().len();
    let header = build_header(
        state,
        session,
        selected_idx,
        show_ghost,
        redact_on_save,
        baseline_session.is_some(),
        &colors,
        show_close,
    );
    let summary_bar = build_summary_bar(state, session, baseline_session, &colors);
    let filmstrip = trace_scope_sections::build_filmstrip(state, session, selected_idx, &colors);

    let flamegraph_pane = trace_scope_sections::build_flamegraph_pane(
        state,
        session,
        baseline_session,
        selected_idx,
        selected_span,
        fg_mode,
        &span_filter,
        show_ghost,
        &colors,
    );
    let top_row = if cfg.show_wireframe {
        let wireframe_pane = trace_scope_sections::build_wireframe_pane(
            state,
            session,
            selected_idx,
            wf_layer,
            selected_view_id,
            &colors,
        );
        split_view(flamegraph_pane, wireframe_pane)
            .key("ts_split_top")
            .ratio(&state.split_top)
            .min_first(260.0)
            .min_second(260.0)
            .build()
            .with_style(|s| {
                s.width_percent(100.0)
                    .height_percent(100.0)
                    .min_width(0.0)
                    .min_height(0.0)
            })
    } else {
        flamegraph_pane
    };

    let bottom_row = match (cfg.show_swimlanes, cfg.show_counters) {
        (true, true) => {
            let swimlanes_pane =
                trace_scope_sections::build_swimlanes_pane(state, session, selected_idx, &colors);
            let counters_pane =
                trace_scope_sections::build_counters_pane(state, session, selected_idx, &colors);
            Some(
                split_view(swimlanes_pane, counters_pane)
                    .key("ts_split_bottom")
                    .ratio(&state.split_bottom)
                    .min_first(220.0)
                    .min_second(240.0)
                    .build()
                    .with_style(|s| {
                        s.width_percent(100.0)
                            .height_percent(100.0)
                            .min_width(0.0)
                            .min_height(0.0)
                    }),
            )
        }
        (true, false) => Some(trace_scope_sections::build_swimlanes_pane(
            state,
            session,
            selected_idx,
            &colors,
        )),
        (false, true) => Some(trace_scope_sections::build_counters_pane(
            state,
            session,
            selected_idx,
            &colors,
        )),
        (false, false) => None,
    };

    let panes = match bottom_row {
        Some(bottom) => split_view(top_row, bottom)
            .key("ts_split_vertical")
            .vertical()
            .ratio(&state.split_vertical)
            .min_first(180.0)
            .min_second(140.0)
            .build()
            .with_style(|s| {
                s.flex_grow(1.0)
                    .width_percent(100.0)
                    .min_width(0.0)
                    .min_height(0.0)
                    .overflow(Overflow::Hidden)
            }),
        None => top_row.with_style(|s| {
            s.flex_grow(1.0)
                .width_percent(100.0)
                .min_width(0.0)
                .min_height(0.0)
                .overflow(Overflow::Hidden)
        }),
    };

    let mut root_children = vec![
        header,
        divider().build(),
        summary_bar,
        filmstrip,
        divider().build(),
    ];
    if let Some(note) = status_note {
        let dismiss = icon_button(
            WidgetIcons::pick_or(|i| i.close, '\u{00D7}'),
            "Dismiss notification",
        )
        .on_click(clone!([state => s], move || s.status_note.set(None)))
        .build();
        root_children.push(
            hstack([
                label(&note)
                    .tool_tier(TextTier::Caption)
                    .color(colors.primary)
                    .truncate()
                    .build()
                    .with_style(|s| s.flex_grow(1.0).min_width(0.0)),
                dismiss,
            ])
            .gap(Space::Sm)
            .build()
            .with_style(|s| {
                s.padding_vh(Space::Xs, Space::Sm)
                    .background(colors.surface_elevated)
                    .align(AlignItems::Center)
                    .flex_shrink(0.0)
            }),
        );
    }
    root_children.push(panes);

    vstack(root_children)
        .gap(Space::Px(0.0))
        .build()
        .key("trace_scope_root")
        .role(Role::Group)
        .label("Trace Scope workspace")
        .focusable(true)
        .with_style(|s| {
            s.width_percent(100.0)
                .height_percent(100.0)
                .min_width(0.0)
                .min_height(0.0)
                .background(colors.surface)
                .text_color(colors.text)
                .overflow(Overflow::Hidden)
        })
        .on_key_down(clone!([state => s], move |e: &KeyEvent| {
            let Some(key) = e.key() else {
                return EventResult::Propagate;
            };
            let max_idx = total_frames.saturating_sub(1);
            let cur = s.selected_frame.get();
            match key {
                Key::Left => {
                    s.select_frame_index(cur.saturating_sub(1));
                    EventResult::Consume
                }
                Key::Right => {
                    s.select_frame_index((cur + 1).min(max_idx));
                    EventResult::Consume
                }
                Key::PageUp => {
                    s.select_frame_index(cur.saturating_sub(10));
                    EventResult::Consume
                }
                Key::PageDown => {
                    s.select_frame_index((cur + 10).min(max_idx));
                    EventResult::Consume
                }
                Key::Home => {
                    s.select_frame_index(0);
                    EventResult::Consume
                }
                Key::End => {
                    s.select_frame_index(max_idx);
                    EventResult::Consume
                }
                Key::Escape if show_close => {
                    s.visible.set(false);
                    EventResult::Consume
                }
                _ => EventResult::Propagate,
            }
        }))
}

fn build_empty_state(state: &TraceScopeState, colors: &TraceScopeColors, show_close: bool) -> View {
    let mut bar = vec![
        label("Trace Scope")
            .tool_tier(TextTier::Subheading)
            .color(colors.text)
            .build(),
        spacer().into(),
    ];
    if show_close {
        bar.push(
            Tooltip::new("Close Trace Scope")
                .shortcut("Esc")
                .trigger(
                    button("Close")
                        .variant(ButtonVariant::Ghost)
                        .on_click(clone!([state => s], move || s.visible.set(false)))
                        .build(),
                )
                .build(),
        );
    }
    vstack([
        hstack(bar).padding(Space::Md).build().with_style(|s| {
            s.background(colors.surface_elevated)
                .align(AlignItems::Center)
                .flex_shrink(0.0)
        }),
        divider().build(),
        vstack([
            label("No trace capture loaded")
                .tool_tier(TextTier::Subheading)
                .color(colors.text)
                .build(),
            label("Capture frames with the flight recorder (F10) or open a saved trace.")
                .tool_tier(TextTier::Caption)
                .color(colors.text_secondary)
                .build(),
        ])
        .gap(Space::Xs)
        .build()
        .with_style(|s| {
            s.flex_grow(1.0)
                .justify(JustifyContent::Center)
                .align(AlignItems::Center)
                .padding(Space::Xl)
        }),
    ])
    .gap(Space::Px(0.0))
    .build()
    .with_style(|s| {
        s.width_percent(100.0)
            .height_percent(100.0)
            .background(colors.surface)
    })
}

fn build_summary_bar(
    state: &TraceScopeState,
    session: &TraceSession,
    baseline_session: Option<&TraceSession>,
    colors: &TraceScopeColors,
) -> View {
    let meta = &session.capture().metadata;
    let total_frames = session.frames().len();
    let baseline = session.baseline();
    let frame_word = if total_frames == 1 { "frame" } else { "frames" };
    let summary_text = format!(
        "{} · {} {frame_word} · med {:.2} ms · p95 {:.2} ms",
        meta.app_name,
        total_frames,
        baseline.median_frame_us as f64 / 1000.0,
        baseline.p95_frame_us as f64 / 1000.0,
    );

    let mut items = vec![
        label(&summary_text)
            .tool_tier(TextTier::Footnote)
            .tabular_nums()
            .color(colors.text_secondary)
            .truncate()
            .build()
            .with_style(|s| s.flex_grow(1.0).min_width(0.0)),
    ];

    if let Some(base) = baseline_session {
        let diff = session.diff_against(base);
        let delta_color = if diff.median_frame_delta_us <= 0 {
            colors.success
        } else {
            colors.error
        };
        let badge_ink = accessible_ink(delta_color, colors.surface_elevated, 4.5);
        let delta_label = format!(
            "vs {}: {} med · {} p95",
            base.capture().metadata.app_name,
            format_signed_us(diff.median_frame_delta_us),
            format_signed_us(diff.p95_frame_delta_us),
        );
        items.push(
            hstack([
                label(delta_label)
                    .tool_tier(TextTier::Footnote)
                    .tabular_nums()
                    .color(badge_ink)
                    .build(),
                icon_button(
                    WidgetIcons::pick_or(|i| i.close, '\u{00D7}'),
                    "Clear A/B baseline",
                )
                .on_click(clone!([state => s], move || {
                    *s.baseline_session.borrow_mut() = None;
                    let next = s.session_rev.get().wrapping_add(1);
                    s.session_rev.set(next);
                }))
                .build(),
            ])
            .gap(Space::Xs)
            .build()
            .with_style(|s| {
                s.padding_vh(Space::Px(1.0), Space::Xs)
                    .border(1.0, delta_color.with_alpha(0.45))
                    .corner_radius(Radius::Sm)
                    .align(AlignItems::Center)
                    .flex_shrink(0.0)
            }),
        );
    }

    if meta.dropped_records > 0 {
        let warn_ink = accessible_ink(colors.warning, colors.surface_elevated, 4.5);
        items.push(
            Tooltip::new("Records overwritten in the fixed-size ring buffer before this snapshot")
                .trigger(
                    label(format!("{} dropped", meta.dropped_records))
                        .tool_tier(TextTier::Footnote)
                        .tabular_nums()
                        .color(warn_ink)
                        .truncate()
                        .build()
                        .with_style(|s| {
                            s.padding_vh(Space::Px(1.0), Space::Xs)
                                .border(1.0, colors.warning.with_alpha(0.5))
                                .corner_radius(Radius::Sm)
                                .flex_shrink(0.0)
                        }),
                )
                .build(),
        );
    }

    hstack(items).gap(Space::Sm).build().with_style(|s| {
        s.padding_vh(Space::Px(4.0), Space::Sm)
            .background(colors.surface_elevated)
            .align(AlignItems::Center)
            .flex_shrink(0.0)
            .min_width(0.0)
    })
}

#[allow(clippy::too_many_arguments)]
fn build_header(
    state: &TraceScopeState,
    session: &TraceSession,
    selected_idx: usize,
    show_ghost: bool,
    redact_on_save: bool,
    has_external_baseline: bool,
    colors: &TraceScopeColors,
    show_close: bool,
) -> View {
    let total_frames = session.frames().len();

    let worst_idx = session
        .frames()
        .iter()
        .enumerate()
        .max_by_key(|(_, f)| f.duration_us)
        .map(|(i, _)| i)
        .unwrap_or(0);
    let worst_ms = session
        .frame(worst_idx)
        .map(|f| format_us(f.duration_us))
        .unwrap_or_default();

    let mut items = vec![
        View::new().style(
            Style::new()
                .width(8.0)
                .height(8.0)
                .corner_radius(Radius::Full)
                .background(colors.primary)
                .flex_shrink(0.0),
        ),
        label("Trace Scope")
            .tool_tier(TextTier::Subheading)
            .color(colors.text)
            .truncate()
            .build()
            .with_style(|s| s.flex_shrink(0.0)),
    ];

    items.push(spacer().into());

    let at_first = selected_idx == 0;
    let at_last = total_frames == 0 || selected_idx + 1 >= total_frames;

    items.push(
        icon_button(
            WidgetIcons::pick_or(|i| i.chevron_left, '\u{25C2}'),
            "Previous frame",
        )
        .tooltip(if at_first {
            "Already at first frame"
        } else {
            "Previous frame"
        })
        .shortcut_hint("←")
        .disabled(at_first)
        .on_click(clone!([state => s], move || {
            s.select_frame_index(s.selected_frame.get().saturating_sub(1));
        }))
        .build(),
    );
    items.push(
        label(format!(
            "{} / {}",
            if total_frames == 0 {
                0
            } else {
                selected_idx + 1
            },
            total_frames
        ))
        .tool_tier(TextTier::Caption)
        .tabular_nums()
        .color(colors.text)
        .truncate()
        .build()
        .with_style(|s| s.padding_vh(Space::Px(0.0), Space::Xs).flex_shrink(0.0)),
    );
    items.push(
        icon_button(
            WidgetIcons::pick_or(|i| i.chevron_right, '\u{25B8}'),
            "Next frame",
        )
        .tooltip(if at_last {
            "Already at last frame"
        } else {
            "Next frame"
        })
        .shortcut_hint("→")
        .disabled(at_last)
        .on_click(clone!([state => s], move || {
            s.select_frame_index(s.selected_frame.get() + 1);
        }))
        .build(),
    );
    items.push(
        Tooltip::new(format!(
            "Jump to slowest frame (#{}, {worst_ms})",
            worst_idx + 1
        ))
        .trigger(
            button("Worst Spike")
                .variant(ButtonVariant::Ghost)
                .on_click(clone!([state => s], move || {
                    s.select_frame_index(worst_idx);
                }))
                .build(),
        )
        .build(),
    );
    items.push(
        Tooltip::new(if has_external_baseline {
            "Show or hide A/B baseline ghost rail on flamegraph spans"
        } else {
            "Show or hide rolling-median baseline ghost rail on flamegraph spans"
        })
        .trigger(
            button(if show_ghost {
                if has_external_baseline {
                    "A/B Ghost: On"
                } else {
                    "Ghost: On"
                }
            } else {
                "Ghost: Off"
            })
            .variant(ButtonVariant::Ghost)
            .active(show_ghost)
            .on_click(clone!([state => s], move || {
                s.show_baseline_ghost.set(!s.show_baseline_ghost.get());
            }))
            .build()
            .a11y_checked(show_ghost),
        )
        .build(),
    );
    items.push(
        Tooltip::new(
            "Scrub dynamic string payloads (file paths, event messages) when saving or exporting",
        )
        .trigger(
            button(if redact_on_save {
                "Redact: On"
            } else {
                "Redact: Off"
            })
            .variant(ButtonVariant::Ghost)
            .active(redact_on_save)
            .on_click(clone!([state => s], move || {
                s.redact_on_save.set(!s.redact_on_save.get());
            }))
            .build()
            .a11y_checked(redact_on_save),
        )
        .build(),
    );
    items.push(
        Tooltip::new("Save this capture as a trace file")
            .trigger(
                button("Save Trace")
                    .variant(ButtonVariant::Ghost)
                    .on_click(clone!([state => s], move || {
                        let redact = s.redact_on_save.get();
                        let bytes = s.session.borrow().as_ref().map(|sess| {
                            if redact {
                                sess.capture().redact_strings().encode_bytes()
                            } else {
                                sess.capture().encode_bytes()
                            }
                        });
                        let Some(bytes) = bytes else {
                            return;
                        };
                        let cb = s.callbacks.borrow().on_save_trace.clone();
                        let outcome = match cb {
                            Some(f) => f(&bytes),
                            None => default_save_file("lumina-trace", "lumina-trace", &bytes),
                        };
                        match outcome {
                            Ok(msg) => s.status_note.set(Some(msg)),
                            Err(err) => s.status_note.set(Some(format!("Save failed: {err}"))),
                        }
                    }))
                    .build(),
            )
            .build(),
    );
    items.push(
        Tooltip::new("Export CPU spans, GPU passes, and counters as Perfetto / Chrome Trace JSON")
            .trigger(
                button("Perfetto JSON")
                    .variant(ButtonVariant::Ghost)
                    .on_click(clone!([state => s], move || {
                        let redact = s.redact_on_save.get();
                        let json = s.session.borrow().as_ref().map(|sess| {
                            if redact {
                                let redacted = sess.capture().redact_strings().into_session();
                                export_chrome_trace_json(&redacted)
                            } else {
                                export_chrome_trace_json(sess)
                            }
                        });
                        let Some(json) = json else {
                            return;
                        };
                        let cb = s.callbacks.borrow().on_export_json.clone();
                        let outcome = match cb {
                            Some(f) => f(&json),
                            None => default_save_file("lumina-trace", "json", json.as_bytes()),
                        };
                        match outcome {
                            Ok(msg) => s.status_note.set(Some(msg)),
                            Err(err) => s.status_note.set(Some(format!("Export failed: {err}"))),
                        }
                    }))
                    .build(),
            )
            .build(),
    );

    if show_close {
        items.push(
            Tooltip::new("Close Trace Scope and resume live flight-recorder capture")
                .shortcut("Esc")
                .trigger(
                    button("Resume")
                        .variant(ButtonVariant::Primary)
                        .on_click(clone!([state => s], move || s.visible.set(false)))
                        .build(),
                )
                .build(),
        );
    }

    hstack(items)
        .gap(Space::Xs)
        .padding(Space::Md)
        .build()
        .with_style(|s| {
            s.background(colors.surface_elevated)
                .align(AlignItems::Center)
                .flex_shrink(0.0)
                .min_width(0.0)
                .cursor(CursorStyle::Default)
        })
        .on_pointer_down(|_| EventResult::Consume)
}

#[cfg(not(target_arch = "wasm32"))]
fn default_save_file(prefix: &str, ext: &str, bytes: &[u8]) -> Result<String, String> {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = format!("{prefix}-{ts}.{ext}");
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(format!("Saved {path} ({} bytes)", bytes.len()))
}

#[cfg(target_arch = "wasm32")]
fn default_save_file(_prefix: &str, _ext: &str, bytes: &[u8]) -> Result<String, String> {
    Ok(format!(
        "Prepared {} bytes (register TraceScopeCallbacks for browser download)",
        bytes.len()
    ))
}

/// Formats microseconds concisely for labels and flamegraph bars.
pub(super) fn format_us(us: u64) -> String {
    if us >= 1_000 {
        format!("{:.2} ms", us as f64 / 1000.0)
    } else {
        format!("{us} µs")
    }
}

/// Formats signed microsecond deltas (`+1.20 ms`, `-450 µs`) for A/B diffs.
pub(super) fn format_signed_us(delta_us: i64) -> String {
    let sign = if delta_us > 0 { "+" } else { "" };
    if delta_us.abs() >= 1_000 {
        format!("{sign}{:.2} ms", delta_us as f64 / 1000.0)
    } else {
        format!("{sign}{delta_us} µs")
    }
}
