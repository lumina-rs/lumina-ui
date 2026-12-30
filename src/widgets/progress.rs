//! Progress bar and spinner widgets for loading and completion states.
//!
//! Provides a `progress_bar()` function for determinate progress and a
//! `spinner()` function for indeterminate loading indicators. Both return
//! builder structs that produce `View`s.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::{progress_bar, spinner};
//!
//! // Determinate progress bar at 60%
//! let bar = progress_bar(0.6).build();
//!
//! // Indeterminate spinner
//! let loading = spinner().build();
//!
//! // With custom label and dark theme
//! let bar = with_dark_theme(|| {
//!     progress_bar(0.42)
//!         .label("Uploading...")
//!         .build()
//! });
//! ```

use lumina::{
    CapStyle, Color, ContinuousAnimation, Gradient, Overflow, Position, Radius, Shape, Style, View,
};

use lumina::Role;

use crate::theme::{Gloss, SpinnerStyle, Theme, ThemeContext};

// =============================================================================
// Theme Colors Snapshot
// =============================================================================

/// Snapshot of theme data extracted for progress widget rendering.
#[derive(Debug, Clone)]
struct ProgressThemeColors {
    // Bar
    track_color: Color,
    fill_color: Color,
    track_gloss: Option<Gloss>,
    fill_gloss: Option<Gloss>,
    fill_overlay: Option<lumina::GradientDefinition>,
    track_border: (f32, Color),
    bar_height: f32,
    bar_radius: f32,

    // Spinner
    spinner_color: Color,
    spinner_size: f32,
    spinner_stroke_width: f32,
    spinner_style: SpinnerStyle,

    // Platform
    density_scale: f32,
}

impl ProgressThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.progress().debug_validate();
        let colors = theme.colors();
        let p = theme.progress();
        let density = theme.density().scale;

        Self {
            track_color: p.track_color.unwrap_or(colors.border),
            fill_color: p.fill_color.unwrap_or(colors.primary),
            track_gloss: p.track_gloss.as_ref().map(|g| g.scaled(density)),
            fill_gloss: p.fill_gloss.as_ref().map(|g| g.scaled(density)),
            fill_overlay: p.fill_overlay.clone(),
            track_border: p.track_border,
            bar_height: p.bar_height,
            bar_radius: p.bar_radius,
            spinner_color: p.spinner_color.unwrap_or(colors.primary),
            spinner_size: p.spinner_size,
            spinner_stroke_width: p.spinner_stroke_width,
            spinner_style: p.spinner_style,
            density_scale: density,
        }
    }
}

// =============================================================================
// ProgressBar Builder
// =============================================================================

/// A progress bar builder that creates a `View` when finalized.
///
/// Use `progress_bar(value)` to create a builder, then configure
/// and call `.build()` to produce the `View`.
pub struct ProgressBar {
    value: f32,
    indeterminate: bool,
    label: Option<String>,
    colors: Option<ProgressThemeColors>,
    key: Option<String>,
}

impl ProgressBar {
    fn new(value: f32) -> Self {
        Self {
            value,
            indeterminate: false,
            label: None,
            colors: None,
            key: None,
        }
    }

    /// Switches the bar between determinate progress (`false`, default) and a
    /// continuous indeterminate sweep (`true`).
    ///
    /// Indeterminate bars animate on the GPU via [`ContinuousAnimation::Shake`]
    /// (honoring `prefers-reduced-motion` by resting centered) and omit the
    /// numeric accessibility value so screen readers announce an indeterminate
    /// progress indicator.
    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self
    }

    /// Sets the theme for this progress bar.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(ProgressThemeColors::from_theme(theme));
        self
    }

    /// Keys the fill, so its motion to a new value carries through a
    /// rebuild that moves the bar in the tree.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets a custom accessibility label.
    ///
    /// If not set, the label defaults to the percentage value (e.g. "60%").
    pub fn label(mut self, text: impl Into<String>) -> Self {
        self.label = Some(text.into());
        self
    }

    /// Builds the progress bar `View`.
    pub fn build(mut self) -> View {
        let colors = self
            .colors
            .take()
            .unwrap_or_else(|| ProgressThemeColors::from_theme(&*ThemeContext::current_theme()));
        let tc = &colors;
        let value = self.value.clamp(0.0, 1.0);
        let density = tc.density_scale;
        let bar_height = tc.bar_height * density;
        let bar_radius = tc.bar_radius * density;

        // Fill bar
        let mut fill = if self.indeterminate {
            let mut bar = View::new().style(fill_style(tc, 38.0, bar_radius)).animate(
                ContinuousAnimation::Shake {
                    frequency: 0.65,
                    amplitude: 56.0,
                    angle: 0.0,
                    phase: 0.0,
                },
            );
            if let Some(overlay) = &tc.fill_overlay {
                let pattern = View::new()
                    .style(
                        Style::new()
                            .width_percent(100.0)
                            .height_percent(100.0)
                            .inline_gradient(overlay.clone())
                            .pointer_events(false),
                    )
                    .a11y_hidden(true);
                bar = bar.child(pattern);
            }
            bar
        } else {
            // A new value moves the fill to its width rather than jumping there.
            let mut bar = View::new()
                .style(fill_style(tc, value * 100.0, bar_radius))
                .animate_size();
            if let Some(overlay) = &tc.fill_overlay {
                let pattern = View::new()
                    .style(
                        Style::new()
                            .width_percent(100.0)
                            .height_percent(100.0)
                            .inline_gradient(overlay.clone())
                            .pointer_events(false),
                    )
                    .a11y_hidden(true);
                bar = bar.child(pattern);
            }
            bar
        };
        if let Some(key) = self.key {
            fill = fill.key(key);
        }

        // Track (container) — clip overflow so a fill bar mid-shrink never
        // protrudes past the rounded track when its parent narrows.
        let mut track_style = Style::new()
            .row()
            .width_percent(100.0)
            .height(bar_height)
            .corner_radius(Radius::Px(bar_radius))
            .overflow(Overflow::Hidden);
        if self.indeterminate {
            track_style = track_style.justify(lumina::JustifyContent::Center);
        }
        track_style = match &tc.track_gloss {
            Some(gloss) => gloss.apply(track_style),
            None => track_style.background(tc.track_color),
        };
        let (border_width, border_color) = tc.track_border;
        if border_width > 0.0 {
            track_style = track_style.border(border_width * density, border_color);
        }

        let track = View::new().style(track_style).child(fill);

        // A progress bar with no value of its own is announced as
        // indeterminate, so the fraction travels as the number it is when
        // determinate and is omitted when indeterminate; a caller's label
        // names the bar, and nothing synthesizes one from the percentage the
        // platform already reads.
        let mut track = track.role(Role::ProgressBar);
        if self.indeterminate {
            let label_text = self.label.unwrap_or_else(|| "Loading".to_string());
            track = track.label(label_text);
        } else {
            track = track.a11y_number(value as f64, 0.0..=1.0);
            if let Some(label) = self.label {
                track = track.label(label);
            }
        }
        track
    }
}

impl From<ProgressBar> for View {
    fn from(bar: ProgressBar) -> Self {
        bar.build()
    }
}

/// The filled portion's style at a given width percentage.
fn fill_style(tc: &ProgressThemeColors, width_percent: f32, radius: f32) -> Style {
    let mut style = Style::new()
        .width_percent(width_percent)
        .height_percent(100.0)
        .corner_radius(Radius::Px(radius))
        .pointer_events(false);
    if tc.fill_overlay.is_some() {
        style = style.overflow(Overflow::Hidden);
    }
    match &tc.fill_gloss {
        Some(gloss) => gloss.apply(style),
        None => style.background(tc.fill_color),
    }
}

// =============================================================================
// Spinner Builder
// =============================================================================

/// A spinner builder that creates a `View` when finalized.
///
/// Use `spinner()` to create a builder, then configure and call `.build()`
/// to produce the `View`. The spinner animates automatically via
/// [`ContinuousAnimation::Rotate`] — no elapsed time parameter is needed.
pub struct Spinner {
    size: Option<f32>,
    label: Option<String>,
    colors: Option<ProgressThemeColors>,
}

impl Spinner {
    fn new() -> Self {
        Self {
            size: None,
            label: None,
            colors: None,
        }
    }

    /// Sets the theme for this spinner.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(ProgressThemeColors::from_theme(theme));
        self
    }

    /// Overrides the spinner diameter.
    ///
    /// If not set, uses the theme's `spinner_size` (default 24.0).
    pub fn size(mut self, size: f32) -> Self {
        self.size = Some(size);
        self
    }

    /// Sets a custom accessibility label.
    ///
    /// If not set, the label defaults to "Loading".
    pub fn label(mut self, text: impl Into<String>) -> Self {
        self.label = Some(text.into());
        self
    }

    /// Builds the spinner `View`.
    pub fn build(mut self) -> View {
        let colors = self
            .colors
            .take()
            .unwrap_or_else(|| ProgressThemeColors::from_theme(&*ThemeContext::current_theme()));
        let tc = &colors;
        let size = self.size.unwrap_or(tc.spinner_size);
        let stroke = tc.spinner_stroke_width;

        let children = match tc.spinner_style {
            SpinnerStyle::Dots { count } => {
                build_dots_spinner(size, stroke, count, tc.spinner_color)
            }
            SpinnerStyle::Arc { sweep, gradient } => {
                build_arc_spinner(size, stroke, sweep, gradient, tc.spinner_color)
            }
        };

        // Container (animation is on each child view, not here — Lumina
        // applies rotation per-quad so container rotation doesn't propagate)
        let container = View::new()
            .style(Style::new().size(size, size))
            .children(children);

        let label_text = self.label.unwrap_or_else(|| "Loading".to_string());

        // A progress indicator with no numeric value is announced as
        // indeterminate, which is exactly what a spinner reports.
        container.role(Role::ProgressBar).label(&label_text)
    }
}

impl From<Spinner> for View {
    fn from(spinner: Spinner) -> Self {
        spinner.build()
    }
}

// =============================================================================
// Spinner Style Implementations
// =============================================================================

/// Build discrete dots in a circle with a fading trail.
///
/// Each dot carries its own [`ContinuousAnimation::Rotate`] with a
/// `transform_origin` set to the container center. This makes each dot
/// orbit around the center rather than spinning in place.
fn build_dots_spinner(size: f32, dot_diameter: f32, count: usize, color: Color) -> Vec<View> {
    if count == 0 {
        return Vec::new();
    }
    let mut children = Vec::with_capacity(count);
    let center = size / 2.0;

    for i in 0..count {
        let angle = (i as f32) * std::f32::consts::TAU / count as f32;
        let radius = (size - dot_diameter) / 2.0;
        let cx = center + angle.cos() * radius - dot_diameter / 2.0;
        let cy = center + angle.sin() * radius - dot_diameter / 2.0;

        // Opacity ramps up clockwise so the brightest dot leads under positive
        // (clockwise) Rotate animation and the fading trail follows behind it.
        let opacity = 0.15 + 0.85 * ((i + 1) as f32 / count as f32);

        // transform_origin in normalized [0-1] coords, pointing at container center
        let origin_x = (center - cx) / dot_diameter;
        let origin_y = (center - cy) / dot_diameter;

        children.push(
            View::new()
                .style(
                    Style::new()
                        .position(Position::Absolute)
                        .left(cx)
                        .top(cy)
                        .size(dot_diameter, dot_diameter)
                        .corner_radius(Radius::Px(dot_diameter / 2.0))
                        .background(color.with_alpha(opacity))
                        .transform_origin(origin_x, origin_y)
                        .pointer_events(false),
                )
                .animate(ContinuousAnimation::Rotate(1.0)),
        );
    }
    children
}

/// Build a continuous arc (Material/Windows style).
///
/// Uses Lumina's `Shape::arc` SDF for crisp, anti-aliased rendering.
/// The arc carries [`ContinuousAnimation::Rotate`] directly for smooth rotation.
///
/// When `gradient` is true, the arc fades from full opacity at the leading
/// edge to transparent at the trailing edge.
fn build_arc_spinner(
    size: f32,
    stroke: f32,
    sweep: f32,
    gradient: bool,
    color: Color,
) -> Vec<View> {
    let sweep = sweep.clamp(0.1, 1.0);
    let sweep_angle = sweep * std::f32::consts::TAU;

    // Ring thickness as normalized radii: outer = 1.0, inner sized for stroke.
    let inner = if size > 0.0 {
        (1.0 - stroke / (size / 2.0)).max(0.0)
    } else {
        0.0
    };

    let mut style = Style::new()
        .size(size, size)
        .shape(Shape::arc(0.0, sweep_angle, inner, 1.0).cap(CapStyle::Round))
        .pointer_events(false);

    if gradient {
        // Align start at 12 o'clock (-90° in +x-origin conic space) to match
        // Shape::arc(0.0, ...) and ramp from 0% at the trailing tail to 100%
        // at the leading edge (`sweep`).
        let mut grad = Gradient::conic()
            .start_angle(-90.0)
            .stop(color.with_alpha(0.0), 0.0)
            .stop(color, sweep);

        let gap = 1.0 - sweep;
        if gap > 0.02 {
            // Keep the leading rounded cap at full opacity and place the
            // 1.0 → 0.0 wrap transition in the middle of the empty gap so
            // neither end can bleed across the seam.
            let mid_gap = sweep + gap * 0.5;
            grad = grad
                .stop(color, mid_gap)
                .stop(color.with_alpha(0.0), mid_gap)
                .stop(color.with_alpha(0.0), 1.0);
        }

        style = style.inline_gradient(grad.build());
    } else {
        style = style.background(color);
    }

    vec![
        View::new()
            .style(style)
            .animate(ContinuousAnimation::Rotate(1.0)),
    ]
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a progress bar at the given value (0.0 to 1.0).
///
/// Returns a `ProgressBar` builder that can be configured and converted to a `View`.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::progress_bar;
///
/// let view = progress_bar(0.75).build();
///
/// let labeled = progress_bar(0.5)
///     .label("Downloading...")
///     .build();
/// ```
pub fn progress_bar(value: f32) -> ProgressBar {
    ProgressBar::new(value)
}

/// Creates an indeterminate loading spinner.
///
/// The spinner animates automatically via [`ContinuousAnimation::Rotate`] —
/// no elapsed time parameter is needed. Returns a `Spinner` builder.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::widgets::spinner;
///
/// let view = spinner().build();
///
/// let large = spinner()
///     .size(48.0)
///     .label("Processing...")
///     .build();
/// ```
pub fn spinner() -> Spinner {
    Spinner::new()
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ObsidianTheme;

    #[test]
    fn progress_bar_creates_view() {
        let view = progress_bar(0.5).build();
        let id = view.id();
        let tree = lumina::ViewTree::new(view).expect("tree");
        assert_eq!(
            tree.get_style(id).expect("style").overflow,
            Overflow::Hidden
        );
    }

    #[test]
    fn progress_bar_zero() {
        let view = progress_bar(0.0).build();
        let _ = view.id();
    }

    #[test]
    fn progress_bar_full() {
        let view = progress_bar(1.0).build();
        let _ = view.id();
    }

    #[test]
    fn progress_bar_clamped() {
        // Values outside 0..1 should clamp without panic
        let over = progress_bar(1.5).build();
        let _ = over.id();
        let under = progress_bar(-0.3).build();
        let _ = under.id();
    }

    #[test]
    fn progress_bar_dark_theme() {
        let dark = ObsidianTheme::new();
        let view = progress_bar(0.7).theme(&dark).build();
        let _ = view.id();
    }

    #[test]
    fn progress_bar_with_label() {
        let view = progress_bar(0.42).label("Uploading...").build();
        let _ = view.id();
    }

    #[test]
    fn progress_bar_converts_to_view() {
        let _view: View = progress_bar(0.25).into();
    }

    #[test]
    fn spinner_creates_view() {
        let view = spinner().build();
        let _ = view.id();
    }

    #[test]
    fn spinner_custom_size() {
        let view = spinner().size(48.0).build();
        let _ = view.id();
    }

    #[test]
    fn spinner_dark_theme() {
        let dark = ObsidianTheme::new();
        let view = spinner().theme(&dark).build();
        let _ = view.id();
    }

    #[test]
    fn spinner_with_label() {
        let view = spinner().label("Processing...").build();
        let _ = view.id();
    }

    #[test]
    fn spinner_converts_to_view() {
        let _view: View = spinner().into();
    }

    #[test]
    fn arc_spinner_uses_round_caps_and_sweep_aligned_gradient() {
        let dark = ObsidianTheme::new();
        let view = spinner().theme(&dark).build();
        let tree = lumina::ViewTree::new(view).expect("tree");
        let arc_id = tree.root().child_views()[0].id();
        let style = tree.get_style(arc_id).expect("arc style");

        assert!(
            matches!(
                style.shape_ref(),
                Shape::Arc {
                    cap: CapStyle::Round,
                    ..
                }
            ),
            "arc spinner should use rounded caps, got {:?}",
            style.shape_ref()
        );

        let grad = style
            .inline_gradient_ref()
            .expect("gradient arc spinner should use an inline conic gradient");
        // Starts at 12 o'clock (-PI/2 in +x-origin conic space).
        assert!((grad.params0[2] - (-std::f32::consts::FRAC_PI_2)).abs() < 1e-4);
        assert_eq!(grad.stops[0].position, 0.0);
        assert_eq!(grad.stops[0].color.alpha(), 0.0);
        // Leading edge reaches full opacity at the arc's sweep (0.75).
        assert!((grad.stops[1].position - 0.75).abs() < 1e-4);
        assert!((grad.stops[1].color.alpha() - 1.0).abs() < 1e-4);
        // Trailing wrap point at 1.0 is transparent so no seam bleeds at 12 o'clock.
        let last = grad.stops.last().expect("stops");
        assert_eq!(last.position, 1.0);
        assert_eq!(last.color.alpha(), 0.0);
    }

    #[test]
    fn dots_spinner_trails_behind_clockwise_rotation() {
        let aqua = crate::theme::AquaTheme::new();
        let view = spinner().theme(&aqua).build();
        let tree = lumina::ViewTree::new(view).expect("tree");
        let dots: Vec<_> = tree.root().child_views().iter().map(|c| c.id()).collect();
        assert_eq!(dots.len(), 12);

        let alphas: Vec<f32> = dots
            .iter()
            .map(|&id| tree.get_style(id).expect("dot style").background.alpha())
            .collect();
        // Opacity must increase clockwise so the brightest dot leads under
        // positive (clockwise) ContinuousAnimation::Rotate.
        for pair in alphas.windows(2) {
            assert!(
                pair[1] > pair[0],
                "dots should brighten clockwise, got {alphas:?}"
            );
        }
        assert!((alphas[11] - 1.0).abs() < 1e-4);
    }

    #[test]
    fn spinner_zero_size_and_empty_dots_do_not_panic() {
        let view = spinner().size(0.0).build();
        let _ = lumina::ViewTree::new(view).expect("tree");
        assert!(build_dots_spinner(24.0, 3.0, 0, Color::WHITE).is_empty());
    }

    #[test]
    fn progress_theme_colors_differ() {
        let frosted = crate::theme::FrostedTheme::new();
        let obsidian = ObsidianTheme::new();
        let light = ProgressThemeColors::from_theme(&frosted);
        let dark = ProgressThemeColors::from_theme(&obsidian);

        // Light track should differ from dark track (frosted uses black@8%, obsidian uses white@10%)
        let light_lum = 0.2126 * light.track_color.linear_r()
            + 0.7152 * light.track_color.linear_g()
            + 0.0722 * light.track_color.linear_b();
        let dark_lum = 0.2126 * dark.track_color.linear_r()
            + 0.7152 * dark.track_color.linear_g()
            + 0.0722 * dark.track_color.linear_b();
        assert!(
            (light_lum - dark_lum).abs() > 0.001,
            "Light and dark track colors should differ"
        );
    }

    /// Lays out text-free trees: a progress bar has none.
    struct NoText;

    impl lumina::TextMeasurer for NoText {
        fn measure_text(
            &mut self,
            _text: &str,
            _font_size: f32,
            _line_height: f32,
            _max_width: Option<f32>,
            _font_weight: Option<u16>,
            _font_family: Option<&str>,
        ) -> (f32, f32) {
            (0.0, 0.0)
        }
    }

    fn bar(value: f32) -> View {
        View::new()
            .style(Style::new().width(200.0).height(40.0))
            .child(progress_bar(value).key("upload").build())
    }

    #[test]
    fn indeterminate_progress_bar_omits_numeric_a11y_value_and_animates() {
        let view = progress_bar(0.4)
            .indeterminate(true)
            .label("Syncing")
            .key("indet-fill")
            .build();

        let tree = lumina::ViewTree::new(view).expect("tree");
        let root_a11y = tree.root().a11y();
        assert_eq!(root_a11y.role, Role::ProgressBar);
        assert_eq!(root_a11y.label.as_deref(), Some("Syncing"));
        assert!(
            root_a11y.numeric_value.is_none(),
            "indeterminate progress bar must omit numeric a11y value"
        );
        assert!(
            tree.has_continuous_animations(),
            "indeterminate fill should carry continuous horizontal sweep"
        );
    }

    #[test]
    fn a_new_value_moves_the_fill_on_a_spring() {
        let mut ctx = lumina::InteractionContext::new();
        let mut tree = lumina::ViewTree::new(bar(0.2)).expect("tree");
        let frame = |ctx: &mut lumina::InteractionContext, tree: &mut lumina::ViewTree| {
            ctx.layout_frame(tree, 200.0, 40.0, 1.0 / 120.0, &mut NoText)
                .expect("layout");
            let fill = tree.find_view_by_key("upload").expect("fill");
            tree.get_bounds(fill).expect("bounds").width
        };
        assert_eq!(frame(&mut ctx, &mut tree), 40.0);

        tree.set_root(bar(0.8)).expect("rebuild");
        let mut widths = vec![frame(&mut ctx, &mut tree)];
        while tree.has_animating_sizes() {
            widths.push(frame(&mut ctx, &mut tree));
            assert!(widths.len() < 600, "the fill never landed");
        }
        assert!(widths[0] > 40.0 && widths[0] < 60.0, "{widths:?}");
        assert!(widths.windows(2).all(|w| w[1] >= w[0]), "{widths:?}");
        assert_eq!(widths.last(), Some(&160.0));
    }

    #[test]
    fn progress_bar_in_flex_grow_row_does_not_reflow_siblings_on_value_change() {
        let build = |v2: f32| {
            let card = |key: &'static str, title_w: f32, val: f32| {
                View::new()
                    .key(key)
                    .style(Style::new().column().flex_grow(1.0).min_width(0.0))
                    .children(vec![
                        View::new().style(Style::new().width(title_w).height(16.0)),
                        progress_bar(val).key(format!("{key}-fill")).build(),
                    ])
            };
            View::new()
                .style(Style::new().row().width(800.0).height(100.0))
                .children(vec![
                    card("c1", 110.0, 0.67),
                    card("c2", 99.0, v2),
                    card("c3", 63.0, 0.83),
                ])
        };

        let mut ctx = lumina::InteractionContext::new();
        let mut tree = lumina::ViewTree::new(build(0.73)).expect("tree");
        ctx.layout_frame(&mut tree, 800.0, 100.0, 1.0 / 120.0, &mut NoText)
            .expect("layout");
        let card_widths = |tree: &lumina::ViewTree| {
            ["c1", "c2", "c3"].map(|k| {
                let id = tree.find_view_by_key(k).expect("card");
                tree.get_bounds(id).expect("bounds").width
            })
        };
        let baseline = card_widths(&tree);

        tree.set_root(build(0.35)).expect("rebuild");
        ctx.layout_frame(&mut tree, 800.0, 100.0, 1.0 / 120.0, &mut NoText)
            .expect("layout");
        assert!(tree.has_animating_sizes(), "progress fill must animate");

        let mut steps = 0;
        while tree.has_animating_sizes() {
            assert_eq!(
                card_widths(&tree),
                baseline,
                "sibling flex cards must not reflow while a progress bar animates"
            );
            ctx.layout_frame(&mut tree, 800.0, 100.0, 1.0 / 120.0, &mut NoText)
                .expect("layout");
            steps += 1;
            assert!(steps < 600, "progress fill never settled");
        }
        assert_eq!(card_widths(&tree), baseline);
    }
}
