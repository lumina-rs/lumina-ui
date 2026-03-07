//! View-based color picker widget.
//!
//! Provides a `color_picker()` function that creates an HSV color picker
//! with a 2D saturation-value area, hue bar, preview swatch, and hex label.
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

use std::rc::Rc;

use lumina::{
    AlignItems, Color, CursorStyle, EventResult, Overflow, PointerEvent, Position, Signal, Style,
    View,
};

#[cfg(feature = "a11y")]
use lumina::Role;

use crate::theme::{FrostedTheme, ObsidianTheme, Theme};

// =============================================================================
// Constants
// =============================================================================

const SV_AREA_HEIGHT: f32 = 180.0;
const HUE_BAR_HEIGHT: f32 = 14.0;
const HUE_STOPS: usize = 6;
const INDICATOR_DIAMETER: f32 = 14.0;
const INDICATOR_RADIUS: f32 = INDICATOR_DIAMETER / 2.0;
const INDICATOR_BORDER: f32 = 2.0;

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

    /// Converts HSL to HSV.
    pub fn to_hsv(self) -> Hsv {
        Hsv::from_color(self.to_color())
    }
}

fn hue_to_rgb(p: f32, q: f32, mut t: f32) -> f32 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }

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

// =============================================================================
// HSV Color Space
// =============================================================================

/// HSV (Hue, Saturation, Value) representation of a color.
///
/// HSV is the standard model for 2D color pickers because the saturation-value
/// plane maps naturally to a rectangle: hue selects the base color, saturation
/// controls vividness (x-axis), and value controls brightness (y-axis).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hsv {
    /// Hue in degrees (0.0 - 360.0).
    pub h: f32,
    /// Saturation (0.0 - 1.0).
    pub s: f32,
    /// Value/Brightness (0.0 - 1.0).
    pub v: f32,
}

impl Hsv {
    /// Creates a new HSV color.
    pub fn new(h: f32, s: f32, v: f32) -> Self {
        Self {
            h: h.rem_euclid(360.0),
            s: s.clamp(0.0, 1.0),
            v: v.clamp(0.0, 1.0),
        }
    }

    /// Converts from RGB Color to HSV.
    pub fn from_color(color: Color) -> Self {
        let r = color.r;
        let g = color.g;
        let b = color.b;

        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;

        let v = max;

        if delta < f32::EPSILON {
            return Self { h: 0.0, s: 0.0, v };
        }

        let s = delta / max;

        let h = if (max - r).abs() < f32::EPSILON {
            ((g - b) / delta).rem_euclid(6.0) * 60.0
        } else if (max - g).abs() < f32::EPSILON {
            ((b - r) / delta + 2.0) * 60.0
        } else {
            ((r - g) / delta + 4.0) * 60.0
        };

        Self { h, s, v }
    }

    /// Converts HSV to RGB Color.
    pub fn to_color(self) -> Color {
        if self.s < f32::EPSILON {
            return Color::from_rgb(self.v, self.v, self.v);
        }

        let h = self.h / 60.0;
        let i = h.floor() as i32;
        let f = h - i as f32;
        let p = self.v * (1.0 - self.s);
        let q = self.v * (1.0 - self.s * f);
        let t = self.v * (1.0 - self.s * (1.0 - f));

        let (r, g, b) = match i % 6 {
            0 => (self.v, t, p),
            1 => (q, self.v, p),
            2 => (p, self.v, t),
            3 => (p, q, self.v),
            4 => (t, p, self.v),
            _ => (self.v, p, q),
        };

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

    /// Converts HSV to HSL.
    pub fn to_hsl(self) -> Hsl {
        Hsl::from_color(self.to_color())
    }
}

// =============================================================================
// Theme Colors Snapshot
// =============================================================================

#[derive(Debug, Clone)]
struct ColorPickerThemeColors {
    text: Color,
    border: Color,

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
            border: colors.border,

            font_size: 12.0,
            font_family: theme.font_family().to_string(),
            corner_radius: theme.radii().md,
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
    hsv: Hsv,
    hsv_signal: Option<Signal<Hsv>>,
    on_change: Option<Box<dyn Fn(Color) + 'static>>,
    show_hex: bool,
    swatch_size: f32,
    colors: ColorPickerThemeColors,
}

impl ColorPicker {
    fn new(color: Color) -> Self {
        let default_theme = FrostedTheme::new();
        Self {
            hsv: Hsv::from_color(color),
            hsv_signal: None,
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
    pub fn signal(mut self, signal: Signal<Hsv>) -> Self {
        self.hsv = signal.get_untracked();
        self.hsv_signal = Some(signal);
        self
    }

    /// Sets a callback for when the color changes.
    pub fn on_change(mut self, handler: impl Fn(Color) + 'static) -> Self {
        self.on_change = Some(Box::new(handler));
        self
    }

    /// Builds the color picker `View`.
    pub fn build(self) -> View {
        let Self {
            hsv,
            hsv_signal,
            on_change,
            show_hex,
            swatch_size,
            colors,
        } = self;
        let tc = &colors;
        let on_change: Option<Rc<dyn Fn(Color)>> = on_change.map(|f| Rc::from(f));

        // 2D Saturation-Value area
        let sv_area = build_sv_area(tc, hsv, &hsv_signal, &on_change);

        // Hue bar
        let hue_bar = build_hue_bar(tc, hsv, &hsv_signal, &on_change);

        // Bottom row: swatch + hex
        let current_color = hsv.to_color();
        let swatch = View::new().style(
            Style::new()
                .size(swatch_size, swatch_size)
                .background(current_color)
                .corner_radius(tc.corner_radius)
                .border(1.0, tc.border),
        );

        let mut bottom_children = vec![swatch];

        if show_hex {
            let hex_text = hsv.to_hex_string();
            let hex_view = View::new()
                .text(&hex_text)
                .font_size(tc.font_size)
                .font_family(&tc.font_family)
                .text_color(tc.text);
            bottom_children.push(hex_view);
        }

        let bottom_row = View::new()
            .style(
                Style::new()
                    .row()
                    .align(AlignItems::Center)
                    .gap(tc.spacing),
            )
            .children(bottom_children);

        let picker_style = Style::new()
            .column()
            .width_percent(100.0)
            .gap(tc.spacing)
            .padding(tc.spacing);

        let children = vec![sv_area, hue_bar, bottom_row];

        #[cfg(feature = "a11y")]
        let container = View::new()
            .style(picker_style)
            .children(children)
            .role(Role::Group)
            .label(&format!("Color picker: {}", hsv.to_hex_string()));

        #[cfg(not(feature = "a11y"))]
        let container = View::new().style(picker_style).children(children);

        container
    }
}

// =============================================================================
// SV Area (2D Saturation x Value)
// =============================================================================

fn build_sv_area(
    tc: &ColorPickerThemeColors,
    hsv: Hsv,
    hsv_signal: &Option<Signal<Hsv>>,
    on_change: &Option<Rc<dyn Fn(Color)>>,
) -> View {
    let hue_color = Hsv::new(hsv.h, 1.0, 1.0).to_color();
    let radius = tc.corner_radius;

    let fill = Style::new()
        .position(Position::Absolute)
        .inset(0.0, 0.0, 0.0, 0.0);

    // Layer 1: horizontal gradient — white to fully saturated hue
    let hue_layer = View::new().style(
        fill.clone()
            .gradient(Color::WHITE, hue_color)
            .gradient_angle_degrees(0.0)
            .corner_radius(radius)
            .pointer_events(false),
    );

    // Layer 2: vertical gradient — transparent to black
    let black_layer = View::new().style(
        fill.clone()
            .gradient(Color::TRANSPARENT, Color::BLACK)
            .gradient_angle_degrees(90.0)
            .corner_radius(radius)
            .pointer_events(false),
    );

    // Event capture layer (transparent, handles drag)
    let mut event_layer = View::new().style(
        fill.clone().cursor(CursorStyle::Crosshair),
    );

    if let Some(sig) = hsv_signal.clone() {
        let on_change_down = on_change.clone();
        let sig_down = sig.clone();
        event_layer = event_layer.on_pointer_down(move |e: &PointerEvent| {
            update_sv(&sig_down, &on_change_down, e);
            EventResult::ConsumeAndCapture
        });

        let on_change_move = on_change.clone();
        let sig_move = sig.clone();
        event_layer = event_layer.on_pointer_move(move |e: &PointerEvent| {
            // Check left button held — survives view tree rebuilds where capture is lost
            if e.buttons_down & 1 != 0 {
                update_sv(&sig_move, &on_change_move, e);
            }
            EventResult::Propagate
        });

        event_layer = event_layer.on_pointer_up(|_| EventResult::Release);
    }

    // Crosshair indicator
    let cross_y = (1.0 - hsv.v) * SV_AREA_HEIGHT;
    let crosshair = View::new()
        .style(fill.pointer_events(false))
        .child(build_crosshair(hsv.s, cross_y));

    // Container
    let container_style = Style::new()
        .width_percent(100.0)
        .height(SV_AREA_HEIGHT)
        .position(Position::Relative)
        .corner_radius(radius)
        .overflow(Overflow::Hidden);

    #[cfg(feature = "a11y")]
    let container = View::new()
        .style(container_style)
        .children(vec![hue_layer, black_layer, event_layer, crosshair])
        .role(Role::Slider)
        .label(&format!(
            "Saturation: {:.0}%, Brightness: {:.0}%",
            hsv.s * 100.0,
            hsv.v * 100.0
        ));

    #[cfg(not(feature = "a11y"))]
    let container = View::new()
        .style(container_style)
        .children(vec![hue_layer, black_layer, event_layer, crosshair]);

    container
}

fn build_crosshair(s_norm: f32, y_px: f32) -> View {
    // Row positioned at the correct Y, using a spacer for X positioning.
    // The dot uses `position: relative; left: -radius` to center itself.
    View::new()
        .style(
            Style::new()
                .position(Position::Absolute)
                .top(y_px - INDICATOR_RADIUS)
                .left(0.0)
                .right(0.0)
                .row()
                .align(AlignItems::Center)
                .pointer_events(false),
        )
        .children(vec![
            // Spacer to push dot to the correct X
            View::new().style(
                Style::new()
                    .width_percent(s_norm * 100.0)
                    .height(0.0)
                    .flex_shrink(0.0),
            ),
            // Crosshair dot, shifted left by its radius to center on the point
            View::new().style(
                Style::new()
                    .size(INDICATOR_DIAMETER, INDICATOR_DIAMETER)
                    .corner_radius(INDICATOR_RADIUS)
                    .border(INDICATOR_BORDER, Color::WHITE)
                    .shadow(2.0, Color::new(0.0, 0.0, 0.0, 0.4), [0.0, 1.0])
                    .position(Position::Relative)
                    .left(-INDICATOR_RADIUS)
                    .pointer_events(false),
            ),
        ])
}

fn update_sv(sig: &Signal<Hsv>, on_change: &Option<Rc<dyn Fn(Color)>>, e: &PointerEvent) {
    if e.view_width > 0.0 && e.view_height > 0.0 {
        let s = (e.local_x / e.view_width).clamp(0.0, 1.0);
        let v = 1.0 - (e.local_y / e.view_height).clamp(0.0, 1.0);
        sig.update(|hsv| {
            hsv.s = s;
            hsv.v = v;
        });
        if let Some(cb) = on_change {
            cb(sig.get_untracked().to_color());
        }
    }
}

// =============================================================================
// Hue Bar
// =============================================================================

fn build_hue_bar(
    _tc: &ColorPickerThemeColors,
    hsv: Hsv,
    hsv_signal: &Option<Signal<Hsv>>,
    on_change: &Option<Rc<dyn Fn(Color)>>,
) -> View {
    let radius = HUE_BAR_HEIGHT / 2.0;

    // Build smooth hue spectrum using gradient segments
    // 6 absolutely positioned gradient segments (60° each), with slight
    // overlap to prevent sub-pixel gaps. Overflow::Hidden clips the excess.
    let segment_width = 100.0 / HUE_STOPS as f32 + 0.5;
    let mut segments: Vec<View> = Vec::with_capacity(HUE_STOPS);
    for i in 0..HUE_STOPS {
        let start_hue = (i as f32 / HUE_STOPS as f32) * 360.0;
        let end_hue = ((i + 1) as f32 / HUE_STOPS as f32) * 360.0;
        let start_color = Hsv::new(start_hue, 1.0, 1.0).to_color();
        let end_color = Hsv::new(end_hue, 1.0, 1.0).to_color();
        let left_pct = (i as f32 / HUE_STOPS as f32) * 100.0;

        segments.push(View::new().style(
            Style::new()
                .position(Position::Absolute)
                .top(0.0)
                .left_percent(left_pct)
                .width_percent(segment_width)
                .height(HUE_BAR_HEIGHT)
                .gradient(start_color, end_color)
                .gradient_angle_degrees(0.0)
                .pointer_events(false),
        ));
    }

    let fill = Style::new()
        .position(Position::Absolute)
        .inset(0.0, 0.0, 0.0, 0.0);

    let gradient_bar = View::new()
        .style(
            fill.clone()
                .corner_radius(radius)
                .overflow(Overflow::Hidden)
                .pointer_events(false),
        )
        .children(segments);

    // Event capture layer
    let mut event_layer = View::new().style(
        fill.cursor(CursorStyle::Pointer),
    );

    if let Some(sig) = hsv_signal.clone() {
        let on_change_down = on_change.clone();
        let sig_down = sig.clone();
        event_layer = event_layer.on_pointer_down(move |e: &PointerEvent| {
            update_hue(&sig_down, &on_change_down, e);
            EventResult::ConsumeAndCapture
        });

        let on_change_move = on_change.clone();
        let sig_move = sig.clone();
        event_layer = event_layer.on_pointer_move(move |e: &PointerEvent| {
            if e.buttons_down & 1 != 0 {
                update_hue(&sig_move, &on_change_move, e);
            }
            EventResult::Propagate
        });

        event_layer = event_layer.on_pointer_up(|_| EventResult::Release);
    }

    // Hue thumb indicator
    let hue_norm = hsv.h / 360.0;
    let thumb = build_hue_thumb(hue_norm);

    // Container
    let container_style = Style::new()
        .width_percent(100.0)
        .height(HUE_BAR_HEIGHT)
        .position(Position::Relative);

    #[cfg(feature = "a11y")]
    let container = View::new()
        .style(container_style)
        .children(vec![gradient_bar, event_layer, thumb])
        .role(Role::Slider)
        .label(&format!("Hue: {:.0}\u{00B0}", hsv.h));

    #[cfg(not(feature = "a11y"))]
    let container = View::new()
        .style(container_style)
        .children(vec![gradient_bar, event_layer, thumb]);

    container
}

fn build_hue_thumb(hue_norm: f32) -> View {
    let thumb_size = HUE_BAR_HEIGHT + 4.0;
    let thumb_r = thumb_size / 2.0;
    let overhang = (thumb_size - HUE_BAR_HEIGHT) / 2.0;

    View::new()
        .style(
            Style::new()
                .position(Position::Absolute)
                .top(-overhang)
                .left(0.0)
                .right(0.0)
                .row()
                .align(AlignItems::Center)
                .pointer_events(false),
        )
        .children(vec![
            // Spacer for horizontal positioning
            View::new().style(
                Style::new()
                    .width_percent(hue_norm * 100.0)
                    .height(0.0)
                    .flex_shrink(0.0),
            ),
            // Thumb dot, shifted left by its radius to center
            View::new().style(
                Style::new()
                    .size(thumb_size, thumb_size)
                    .corner_radius(thumb_r)
                    .background(Color::WHITE)
                    .border(INDICATOR_BORDER, Color::WHITE)
                    .shadow(2.0, Color::new(0.0, 0.0, 0.0, 0.4), [0.0, 1.0])
                    .position(Position::Relative)
                    .left(-thumb_r)
                    .pointer_events(false),
            ),
        ])
}

fn update_hue(sig: &Signal<Hsv>, on_change: &Option<Rc<dyn Fn(Color)>>, e: &PointerEvent) {
    if e.view_width > 0.0 {
        let norm = (e.local_x / e.view_width).clamp(0.0, 1.0);
        sig.update(|hsv| hsv.h = norm * 360.0);
        if let Some(cb) = on_change {
            cb(sig.get_untracked().to_color());
        }
    }
}

// =============================================================================
// From impl
// =============================================================================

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

    // --- HSL tests ---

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

    // --- HSV tests ---

    #[test]
    fn hsv_round_trip() {
        let original = Color::from_rgb(0.8, 0.4, 0.2);
        let hsv = Hsv::from_color(original);
        let back = hsv.to_color();

        assert!((original.r - back.r).abs() < 0.01);
        assert!((original.g - back.g).abs() < 0.01);
        assert!((original.b - back.b).abs() < 0.01);
    }

    #[test]
    fn hsv_pure_red() {
        let hsv = Hsv::from_color(Color::from_rgb(1.0, 0.0, 0.0));
        assert!((hsv.h - 0.0).abs() < 1.0);
        assert!((hsv.s - 1.0).abs() < 0.01);
        assert!((hsv.v - 1.0).abs() < 0.01);
    }

    #[test]
    fn hsv_pure_green() {
        let hsv = Hsv::from_color(Color::from_rgb(0.0, 1.0, 0.0));
        assert!((hsv.h - 120.0).abs() < 1.0);
        assert!((hsv.s - 1.0).abs() < 0.01);
        assert!((hsv.v - 1.0).abs() < 0.01);
    }

    #[test]
    fn hsv_white() {
        let hsv = Hsv::from_color(Color::WHITE);
        assert!(hsv.s < 0.01);
        assert!((hsv.v - 1.0).abs() < 0.01);
    }

    #[test]
    fn hsv_black() {
        let hsv = Hsv::from_color(Color::BLACK);
        assert!(hsv.v < 0.01);
    }

    #[test]
    fn hsv_gray() {
        let hsv = Hsv::from_color(Color::from_rgb(0.5, 0.5, 0.5));
        assert!(hsv.s < 0.01);
        assert!((hsv.v - 0.5).abs() < 0.01);
    }

    #[test]
    fn hsv_to_hex_string() {
        let hsv = Hsv::from_color(Color::from_rgb(1.0, 0.4, 0.0));
        let hex = hsv.to_hex_string();
        assert!(hex.starts_with('#'));
        assert_eq!(hex.len(), 7);
    }

    #[test]
    fn hsv_hsl_round_trip() {
        let original = Hsv::new(200.0, 0.8, 0.6);
        let hsl = original.to_hsl();
        let back = hsl.to_hsv();
        assert!((original.h - back.h).abs() < 1.0);
        assert!((original.s - back.s).abs() < 0.05);
        assert!((original.v - back.v).abs() < 0.05);
    }

    // --- Color picker builder tests ---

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
        let view = color_picker(Color::from_hex(0x0066FF)).dark().build();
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
        let view = color_picker(Color::WHITE).theme(&obsidian).build();
        let _ = view.id();
    }

    #[test]
    fn color_picker_converts_to_view() {
        let _view: View = color_picker(Color::BLACK).into();
    }
}
