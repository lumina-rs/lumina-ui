//! View-based color picker widget.
//!
//! Provides a `color_picker()` function that creates an HSL color picker
//! with a preview swatch, hue/saturation/lightness sliders, and hex input.
//!
//! # Example
//!
//! ```ignore
//! use lumina::Color;
//! use lumina_ui::widgets::color_picker;
//!
//! let view = color_picker(Color::from_hex(0xFF6600))
//!     .build();
//! ```

use lumina::{AlignItems, Color, CursorStyle, EventResult, Overflow, PointerEvent, Signal, Style, View};

#[cfg(feature = "a11y")]
use lumina::Role;

use crate::theme::{FrostedTheme, ObsidianTheme, Theme};

// =============================================================================
// HSL Color Space
// =============================================================================

/// HSL (Hue, Saturation, Lightness) representation of a color.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hsl {
    /// Hue in degrees (0.0 - 360.0).
    pub h: f32,
    /// Saturation (0.0 - 1.0).
    pub s: f32,
    /// Lightness (0.0 - 1.0).
    pub l: f32,
}

impl Hsl {
    /// Creates a new HSL color.
    pub fn new(h: f32, s: f32, l: f32) -> Self {
        Self {
            h: h.rem_euclid(360.0),
            s: s.clamp(0.0, 1.0),
            l: l.clamp(0.0, 1.0),
        }
    }

    /// Converts from RGB Color to HSL.
    pub fn from_color(color: Color) -> Self {
        let r = color.r;
        let g = color.g;
        let b = color.b;

        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;

        let l = (max + min) / 2.0;

        if delta < f32::EPSILON {
            return Self { h: 0.0, s: 0.0, l };
        }

        let s = if l < 0.5 {
            delta / (max + min)
        } else {
            delta / (2.0 - max - min)
        };

        let h = if (max - r).abs() < f32::EPSILON {
            ((g - b) / delta).rem_euclid(6.0) * 60.0
        } else if (max - g).abs() < f32::EPSILON {
            ((b - r) / delta + 2.0) * 60.0
        } else {
            ((r - g) / delta + 4.0) * 60.0
        };

        Self { h, s, l }
    }

    /// Converts HSL to RGB Color.
    pub fn to_color(self) -> Color {
        if self.s < f32::EPSILON {
            return Color::from_rgb(self.l, self.l, self.l);
        }

        let q = if self.l < 0.5 {
            self.l * (1.0 + self.s)
        } else {
            self.l + self.s - self.l * self.s
        };
        let p = 2.0 * self.l - q;
        let h = self.h / 360.0;

        let r = hue_to_rgb(p, q, h + 1.0 / 3.0);
        let g = hue_to_rgb(p, q, h);
        let b = hue_to_rgb(p, q, h - 1.0 / 3.0);

        Color::from_rgb(r, g, b)
    }

    /// Returns the hex string representation (e.g., "#FF6600").
    pub fn to_hex_string(self) -> String {
        let c = self.to_color();
        format!(
            "#{:02X}{:02X}{:02X}",
            (c.r * 255.0).round() as u8,
            (c.g * 255.0).round() as u8,
            (c.b * 255.0).round() as u8,
        )
    }
}

fn hue_to_rgb(p: f32, q: f32, mut t: f32) -> f32 {
    if t < 0.0 { t += 1.0; }
    if t > 1.0 { t -= 1.0; }

    if t < 1.0 / 6.0 {
        p + (q - p) * 6.0 * t
    } else if t < 1.0 / 2.0 {
        q
    } else if t < 2.0 / 3.0 {
        p + (q - p) * (2.0 / 3.0 - t) * 6.0
    } else {
        p
    }
}

/// Which HSL channel a bar controls.
#[derive(Debug, Clone, Copy)]
enum Channel {
    Saturation,
    Lightness,
}

// =============================================================================
// Theme Colors Snapshot
// =============================================================================

#[derive(Debug, Clone)]
struct ColorPickerThemeColors {
    text: Color,
    text_secondary: Color,
    background: Color,
    border: Color,
    swatch_border: Color,

    font_size: f32,
    font_family: String,
    corner_radius: f32,
    spacing: f32,
}

impl ColorPickerThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        let colors = theme.colors();

        Self {
            text: colors.text,
            text_secondary: colors.text_secondary,
            background: colors.surface,
            border: colors.border,
            swatch_border: colors.border,

            font_size: 12.0,
            font_family: theme.font_family().to_string(),
            corner_radius: theme.radii().lg,
            spacing: theme.spacing().md,
        }
    }
}

// =============================================================================
// ColorPicker Builder
// =============================================================================

/// A color picker builder that creates a `View` when finalized.
///
/// Use `color_picker(color)` to create a builder, then configure
/// and call `.build()` to produce the `View`.
pub struct ColorPicker {
    hsl: Hsl,
    hsl_signal: Option<Signal<Hsl>>,
    on_change: Option<Box<dyn Fn(Color) + 'static>>,
    show_hex: bool,
    swatch_size: f32,
    colors: ColorPickerThemeColors,
}

impl ColorPicker {
    fn new(color: Color) -> Self {
        let default_theme = FrostedTheme::new();
        Self {
            hsl: Hsl::from_color(color),
            hsl_signal: None,
            on_change: None,
            show_hex: true,
            swatch_size: 32.0,
            colors: ColorPickerThemeColors::from_theme(&default_theme),
        }
    }

    /// Sets the theme for this color picker.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = ColorPickerThemeColors::from_theme(theme);
        self
    }

    /// Uses the dark (Obsidian) theme.
    pub fn dark(mut self) -> Self {
        self.colors = ColorPickerThemeColors::from_theme(&ObsidianTheme::new());
        self
    }

    /// Sets whether to show the hex value label.
    pub fn show_hex(mut self, show: bool) -> Self {
        self.show_hex = show;
        self
    }

    /// Sets the preview swatch size.
    pub fn swatch_size(mut self, size: f32) -> Self {
        self.swatch_size = size;
        self
    }

    /// Binds the picker to a Signal for interactive updates.
    pub fn signal(mut self, signal: Signal<Hsl>) -> Self {
        self.hsl = signal.get_untracked();
        self.hsl_signal = Some(signal);
        self
    }

    /// Sets a callback for when the color changes.
    pub fn on_change(mut self, handler: impl Fn(Color) + 'static) -> Self {
        self.on_change = Some(Box::new(handler));
        self
    }

    /// Builds the color picker `View`.
    pub fn build(self) -> View {
        let Self { hsl, hsl_signal, on_change, show_hex, swatch_size, colors } = self;
        let tc = &colors;
        let current_color = hsl.to_color();
        let on_change: Option<std::rc::Rc<dyn Fn(Color)>> =
            on_change.map(|f| std::rc::Rc::from(f));

        // Preview swatch
        let swatch = View::new().style(
            Style::new()
                .size(swatch_size, swatch_size)
                .background(current_color)
                .corner_radius(tc.corner_radius)
                .border(1.0, tc.swatch_border),
        );

        // Hue bar: gradient from 0 to 360 degrees
        let hue_bar = build_hue_bar(tc, hsl, &hsl_signal, &on_change);

        // Saturation bar
        let sat_bar = build_channel_bar(
            tc,
            "S",
            hsl.s,
            Hsl::new(hsl.h, 0.0, hsl.l).to_color(),
            Hsl::new(hsl.h, 1.0, hsl.l).to_color(),
            &hsl_signal,
            &on_change,
            Channel::Saturation,
        );

        // Lightness bar
        let light_bar = build_channel_bar(
            tc,
            "L",
            hsl.l,
            Color::BLACK,
            Color::WHITE,
            &hsl_signal,
            &on_change,
            Channel::Lightness,
        );

        let mut children = vec![swatch, hue_bar, sat_bar, light_bar];

        // Hex label
        if show_hex {
            let hex_text = hsl.to_hex_string();
            let hex_view = View::new()
                .text(&hex_text)
                .font_size(tc.font_size)
                .font_family(&tc.font_family)
                .text_color(tc.text);
            children.push(hex_view);
        }

        let picker_style = Style::new()
            .column()
            .width_percent(100.0)
            .gap(tc.spacing)
            .padding(tc.spacing);

        #[cfg(feature = "a11y")]
        let container = View::new()
            .style(picker_style)
            .children(children)
            .role(Role::Group)
            .label(&format!("Color picker: {}", hsl.to_hex_string()));

        #[cfg(not(feature = "a11y"))]
        let container = View::new()
            .style(picker_style)
            .children(children);

        container
    }

}

fn build_hue_bar(
    tc: &ColorPickerThemeColors,
    hsl: Hsl,
    hsl_signal: &Option<Signal<Hsl>>,
    on_change: &Option<std::rc::Rc<dyn Fn(Color)>>,
) -> View {

        // Build hue spectrum using discrete color stops
        let bar_height = 16.0;
        let num_stops = 12;
        let mut stops: Vec<View> = Vec::with_capacity(num_stops);

        for i in 0..num_stops {
            let hue = (i as f32 / num_stops as f32) * 360.0;
            let color = Hsl::new(hue, 1.0, 0.5).to_color();
            stops.push(
                View::new().style(
                    Style::new()
                        .flex_grow(1.0)
                        .height(bar_height)
                        .background(color),
                ),
            );
        }

        let bar = View::new()
            .style(
                Style::new()
                    .row()
                    .width_percent(100.0)
                    .height(bar_height)
                    .corner_radius(bar_height / 2.0)
                    .overflow(Overflow::Hidden),
            )
            .children(stops);

        // Label
        let label = View::new()
            .text("H")
            .font_size(tc.font_size)
            .font_family(&tc.font_family)
            .text_color(tc.text_secondary)
            .style(Style::new().width(16.0));

        let mut bar_with_thumb = View::new()
            .style(Style::new().flex_grow(1.0).cursor(CursorStyle::Pointer))
            .child(bar);

        // Click handler for hue bar
        if let Some(sig) = hsl_signal.clone() {
            let on_change = on_change.clone();
            bar_with_thumb = bar_with_thumb.on_click(move |e: &PointerEvent| {
                if e.view_width > 0.0 {
                    let norm = (e.local_x / e.view_width).clamp(0.0, 1.0);
                    sig.update(|hsl| hsl.h = norm * 360.0);
                    if let Some(ref cb) = on_change {
                        cb(sig.get_untracked().to_color());
                    }
                }
                EventResult::Consume
            });
        }

    let row_style = Style::new().row().width_percent(100.0).align(AlignItems::Center).gap(8.0);

    #[cfg(feature = "a11y")]
    let row = View::new()
        .style(row_style)
        .children(vec![label, bar_with_thumb])
        .role(Role::Slider)
        .label(&format!("Hue: {:.0}\u{00B0}", hsl.h));

    #[cfg(not(feature = "a11y"))]
    let row = View::new()
        .style(row_style)
        .children(vec![label, bar_with_thumb]);

    row
}

#[allow(clippy::too_many_arguments)]
fn build_channel_bar(
    tc: &ColorPickerThemeColors,
    channel_label: &str,
    value: f32,
    start_color: Color,
    end_color: Color,
    hsl_signal: &Option<Signal<Hsl>>,
    on_change: &Option<std::rc::Rc<dyn Fn(Color)>>,
    channel: Channel,
) -> View {
        let bar_height = 16.0;

        // Two-stop gradient bar
        let left = View::new().style(
            Style::new()
                .flex_grow(1.0)
                .height(bar_height)
                .background(start_color),
        );
        let right = View::new().style(
            Style::new()
                .flex_grow(1.0)
                .height(bar_height)
                .background(end_color),
        );

        let bar = View::new()
            .style(
                Style::new()
                    .row()
                    .width_percent(100.0)
                    .height(bar_height)
                    .corner_radius(bar_height / 2.0)
                    .overflow(Overflow::Hidden),
            )
            .children(vec![left, right]);

        // Label
        let label = View::new()
            .text(channel_label)
            .font_size(tc.font_size)
            .font_family(&tc.font_family)
            .text_color(tc.text_secondary)
            .style(Style::new().width(16.0));

        let mut bar_with_thumb = View::new()
            .style(Style::new().flex_grow(1.0).cursor(CursorStyle::Pointer))
            .child(bar);

        // Click handler for channel bar
        if let Some(sig) = hsl_signal.clone() {
            let on_change = on_change.clone();
            bar_with_thumb = bar_with_thumb.on_click(move |e: &PointerEvent| {
                if e.view_width > 0.0 {
                    let norm = (e.local_x / e.view_width).clamp(0.0, 1.0);
                    sig.update(|hsl| match channel {
                        Channel::Saturation => hsl.s = norm,
                        Channel::Lightness => hsl.l = norm,
                    });
                    if let Some(ref cb) = on_change {
                        cb(sig.get_untracked().to_color());
                    }
                }
                EventResult::Consume
            });
        }

        let a11y_label = format!("{}: {:.0}%", channel_label, value * 100.0);
        let row_style = Style::new().row().width_percent(100.0).align(AlignItems::Center).gap(8.0);

        #[cfg(feature = "a11y")]
        let row = View::new()
            .style(row_style)
            .children(vec![label, bar_with_thumb])
            .role(Role::Slider)
            .label(&a11y_label);

        #[cfg(not(feature = "a11y"))]
        let row = View::new()
            .style(row_style)
            .children(vec![label, bar_with_thumb]);

    row
}

impl From<ColorPicker> for View {
    fn from(picker: ColorPicker) -> Self {
        picker.build()
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a color picker initialized with the given color.
///
/// Returns a `ColorPicker` builder that can be configured and converted to a `View`.
///
/// # Example
///
/// ```ignore
/// use lumina::Color;
/// use lumina_ui::widgets::color_picker;
///
/// let view = color_picker(Color::from_hex(0xFF6600))
///     .build();
/// ```
pub fn color_picker(color: Color) -> ColorPicker {
    ColorPicker::new(color)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsl_round_trip() {
        let original = Color::from_rgb(0.8, 0.4, 0.2);
        let hsl = Hsl::from_color(original);
        let back = hsl.to_color();

        assert!((original.r - back.r).abs() < 0.01);
        assert!((original.g - back.g).abs() < 0.01);
        assert!((original.b - back.b).abs() < 0.01);
    }

    #[test]
    fn hsl_pure_red() {
        let hsl = Hsl::from_color(Color::from_rgb(1.0, 0.0, 0.0));
        assert!((hsl.h - 0.0).abs() < 1.0);
        assert!((hsl.s - 1.0).abs() < 0.01);
        assert!((hsl.l - 0.5).abs() < 0.01);
    }

    #[test]
    fn hsl_pure_green() {
        let hsl = Hsl::from_color(Color::from_rgb(0.0, 1.0, 0.0));
        assert!((hsl.h - 120.0).abs() < 1.0);
    }

    #[test]
    fn hsl_pure_blue() {
        let hsl = Hsl::from_color(Color::from_rgb(0.0, 0.0, 1.0));
        assert!((hsl.h - 240.0).abs() < 1.0);
    }

    #[test]
    fn hsl_white() {
        let hsl = Hsl::from_color(Color::WHITE);
        assert!((hsl.l - 1.0).abs() < 0.01);
        assert!(hsl.s < 0.01);
    }

    #[test]
    fn hsl_black() {
        let hsl = Hsl::from_color(Color::BLACK);
        assert!(hsl.l < 0.01);
    }

    #[test]
    fn hsl_gray() {
        let hsl = Hsl::from_color(Color::from_rgb(0.5, 0.5, 0.5));
        assert!(hsl.s < 0.01);
        assert!((hsl.l - 0.5).abs() < 0.01);
    }

    #[test]
    fn hsl_to_hex_string() {
        let hsl = Hsl::from_color(Color::from_rgb(1.0, 0.4, 0.0));
        let hex = hsl.to_hex_string();
        assert!(hex.starts_with('#'));
        assert_eq!(hex.len(), 7);
    }

    #[test]
    fn color_picker_creates_view() {
        let view = color_picker(Color::from_hex(0xFF6600)).build();
        let _ = view.id();
    }

    #[test]
    fn color_picker_no_hex() {
        let view = color_picker(Color::from_hex(0x00FF00))
            .show_hex(false)
            .build();
        let _ = view.id();
    }

    #[test]
    fn color_picker_dark_theme() {
        let view = color_picker(Color::from_hex(0x0066FF))
            .dark()
            .build();
        let _ = view.id();
    }

    #[test]
    fn color_picker_custom_swatch() {
        let view = color_picker(Color::from_hex(0xFF0000))
            .swatch_size(48.0)
            .build();
        let _ = view.id();
    }

    #[test]
    fn color_picker_with_theme() {
        let obsidian = ObsidianTheme::new();
        let view = color_picker(Color::WHITE)
            .theme(&obsidian)
            .build();
        let _ = view.id();
    }

    #[test]
    fn color_picker_converts_to_view() {
        let _view: View = color_picker(Color::BLACK).into();
    }
}
