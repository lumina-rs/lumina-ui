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
//! let bar = progress_bar(0.42)
//!     .label("Uploading...")
//!     .dark()
//!     .build();
//! ```

use lumina::{Color, Position, Shape, Style, View};

#[cfg(feature = "a11y")]
use lumina::Role;

use crate::theme::{SpinnerStyle, Theme, ThemeContext};

// =============================================================================
// Theme Colors Snapshot
// =============================================================================

/// Snapshot of theme data extracted for progress widget rendering.
#[derive(Debug, Clone)]
struct ProgressThemeColors {
    // Bar
    track_color: Color,
    fill_color: Color,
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

        Self {
            track_color: p.track_color.unwrap_or(colors.border),
            fill_color: p.fill_color.unwrap_or(colors.primary),
            bar_height: p.bar_height,
            bar_radius: p.bar_radius,
            spinner_color: p.spinner_color.unwrap_or(colors.primary),
            spinner_size: p.spinner_size,
            spinner_stroke_width: p.spinner_stroke_width,
            spinner_style: p.spinner_style,
            density_scale: theme.density().scale,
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
    label: Option<String>,
    colors: Option<ProgressThemeColors>,
}

impl ProgressBar {
    fn new(value: f32) -> Self {
        Self {
            value,
            label: None,
            colors: None,
        }
    }

    /// Sets the theme for this progress bar.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(ProgressThemeColors::from_theme(theme));
        self
    }

    /// Uses the dark (Obsidian) theme.
    pub fn dark(mut self) -> Self {
        self.colors = Some(ProgressThemeColors::from_theme(&*ThemeContext::current_dark()));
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
        let colors = self.colors.take().unwrap_or_else(||
            ProgressThemeColors::from_theme(&*ThemeContext::current_theme())
        );
        let tc = &colors;
        let value = self.value.clamp(0.0, 1.0);
        let density = tc.density_scale;
        let bar_height = tc.bar_height * density;
        let bar_radius = tc.bar_radius * density;

        // Fill bar (percentage-based width)
        let fill = View::new().style(
            Style::new()
                .width_percent(value * 100.0)
                .height_percent(100.0)
                .background(tc.fill_color)
                .corner_radius(bar_radius)
                .pointer_events(false),
        );

        // Track (container)
        let track = View::new()
            .style(
                Style::new()
                    .width_percent(100.0)
                    .height(bar_height)
                    .background(tc.track_color)
                    .corner_radius(bar_radius),
            )
            .child(fill);

        // Accessibility
        let label_text = self
            .label
            .unwrap_or_else(|| format!("{}%", (value * 100.0).round() as u32));

        #[cfg(feature = "a11y")]
        let container = track.role(Role::ProgressBar).label(&label_text);

        #[cfg(not(feature = "a11y"))]
        let container = {
            let _ = &label_text;
            track
        };

        container
    }
}

impl From<ProgressBar> for View {
    fn from(bar: ProgressBar) -> Self {
        bar.build()
    }
}

// =============================================================================
// Spinner Builder
// =============================================================================

/// A spinner builder that creates a `View` when finalized.
///
/// Use `spinner()` to create a builder, then configure
/// and call `.build()` to produce the `View`.
pub struct Spinner {
    size: Option<f32>,
    label: Option<String>,
    time: f32,
    colors: Option<ProgressThemeColors>,
}

impl Spinner {
    fn new() -> Self {
        Self {
            size: None,
            label: None,
            time: 0.0,
            colors: None,
        }
    }

    /// Sets the theme for this spinner.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(ProgressThemeColors::from_theme(theme));
        self
    }

    /// Uses the dark (Obsidian) theme.
    pub fn dark(mut self) -> Self {
        self.colors = Some(ProgressThemeColors::from_theme(&*ThemeContext::current_dark()));
        self
    }

    /// Overrides the spinner diameter.
    ///
    /// If not set, uses the theme's `spinner_size` (default 24.0).
    pub fn size(mut self, size: f32) -> Self {
        self.size = Some(size);
        self
    }

    /// Sets the animation time in seconds.
    ///
    /// Pass the elapsed time (e.g. from `Instant::elapsed().as_secs_f32()`)
    /// to animate the spinner rotation. The spinner completes one full
    /// rotation per second. Without this, the spinner is static.
    pub fn time(mut self, time: f32) -> Self {
        self.time = time;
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
        let colors = self.colors.take().unwrap_or_else(||
            ProgressThemeColors::from_theme(&*ThemeContext::current_theme())
        );
        let tc = &colors;
        let size = self.size.unwrap_or(tc.spinner_size);
        let stroke = tc.spinner_stroke_width;

        let children = match tc.spinner_style {
            SpinnerStyle::Dots { count } => {
                build_dots_spinner(size, stroke, count, self.time, tc.spinner_color)
            }
            SpinnerStyle::Arc { sweep, gradient } => {
                build_arc_spinner(size, stroke, sweep, gradient, self.time, tc.spinner_color)
            }
        };

        // Container
        let container = View::new()
            .style(Style::new().size(size, size))
            .children(children);

        let label_text = self.label.unwrap_or_else(|| "Loading".to_string());

        #[cfg(feature = "a11y")]
        let result = container.role(Role::Image).label(&label_text);

        #[cfg(not(feature = "a11y"))]
        let result = {
            let _ = &label_text;
            container
        };

        result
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

/// Build discrete dots in a circle with a fading trail (macOS/iOS style).
fn build_dots_spinner(size: f32, dot_diameter: f32, count: usize, time: f32, color: Color) -> Vec<View> {
    let mut children = Vec::with_capacity(count);
    let step_offset = ((time * count as f32) as usize) % count;

    for i in 0..count {
        let angle = (i as f32) * std::f32::consts::TAU / count as f32;
        let radius = (size - dot_diameter) / 2.0;
        let cx = size / 2.0 + angle.cos() * radius - dot_diameter / 2.0;
        let cy = size / 2.0 + angle.sin() * radius - dot_diameter / 2.0;

        let trail_pos = (i + count - step_offset) % count;
        let opacity = 0.15 + 0.85 * ((count - trail_pos) as f32 / count as f32);

        children.push(View::new().style(
            Style::new()
                .position(Position::Absolute)
                .left(cx)
                .top(cy)
                .size(dot_diameter, dot_diameter)
                .corner_radius(dot_diameter / 2.0)
                .background(color.with_alpha(opacity))
                .pointer_events(false),
        ));
    }
    children
}

/// Build a continuous arc that rotates (Material/Windows style).
///
/// Uses Lumina's `Shape::arc` SDF for crisp, anti-aliased rendering.
/// When `gradient` is true, the arc fades from full opacity at the leading
/// edge to transparent at the trailing edge.
fn build_arc_spinner(size: f32, stroke: f32, sweep: f32, gradient: bool, time: f32, color: Color) -> Vec<View> {
    let sweep = sweep.clamp(0.1, 1.0);
    let tau = std::f32::consts::TAU;

    // Rotation: 1 revolution per second, clockwise from top.
    let start_angle = time * tau;
    let sweep_angle = sweep * tau;

    // Ring thickness as normalized radii: outer = 1.0, inner sized for stroke.
    let inner = (1.0 - stroke / (size / 2.0)).max(0.0);

    let mut style = Style::new()
        .size(size, size)
        .shape(Shape::arc(start_angle, sweep_angle, inner, 1.0))
        .pointer_events(false);

    if gradient {
        // Conic gradient: transparent at trailing edge → full color at leading edge.
        // Start angle offsets the gradient to align with the arc's rotation.
        style = style.conic_gradient(color.with_alpha(0.0), color)
            .gradient_angle(start_angle);
    } else {
        style = style.background(color);
    }

    vec![View::new().style(style)]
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
/// Returns a `Spinner` builder that can be configured and converted to a `View`.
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
        let _ = view.id();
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
    fn progress_theme_colors_differ() {
        let frosted = crate::theme::FrostedTheme::new();
        let obsidian = ObsidianTheme::new();
        let light = ProgressThemeColors::from_theme(&frosted);
        let dark = ProgressThemeColors::from_theme(&obsidian);

        // Light track should differ from dark track (frosted uses black@8%, obsidian uses white@10%)
        let light_lum = 0.2126 * light.track_color.r
            + 0.7152 * light.track_color.g
            + 0.0722 * light.track_color.b;
        let dark_lum = 0.2126 * dark.track_color.r
            + 0.7152 * dark.track_color.g
            + 0.0722 * dark.track_color.b;
        assert!(
            (light_lum - dark_lum).abs() > 0.001,
            "Light and dark track colors should differ"
        );
    }
}
