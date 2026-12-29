//! View-based color picker widget.
//!
//! Provides a `color_picker()` function that creates an HSV color picker
//! with a 2D saturation-value area, hue bar, optional alpha bar, preview
//! swatch, and hex label.
//!
//! Interaction is state-by-construction: [`color_picker`] takes a
//! `&Signal<Hsv>` and is the only way to build an interactive picker, so
//! forgetting to activate it is a compile error rather than a silently inert
//! widget. [`color_picker_static`] renders a display-only picker from a plain
//! `Color` for visual tests and previews.
//!
//! # Example
//!
//! ```ignore
//! use lumina::{Color, Signal};
//! use lumina_ui::widgets::{color_picker, color_picker_static};
//! use lumina_ui::widgets::color_picker::Hsv;
//!
//! // Interactive: the signal is the picker's source of truth.
//! let hsv = Signal::new(Hsv::from_color(Color::hex(0xFF6600)));
//! let view = color_picker(&hsv)
//!     .on_change(|c| println!("{c:?}"))
//!     .build();
//!
//! // Display-only, with alpha channel support:
//! let view = color_picker_static(Color::hex(0xFF6600).with_alpha(0.5))
//!     .show_alpha(true)
//!     .build();
//! ```

use std::rc::Rc;

use lumina::{
    AlignItems, Color, CursorStyle, EventResult, Gradient, Overflow, PointerEvent, Position,
    Radius, Shape, Signal, Space, Style, View,
};

use lumina::Role;

use crate::theme::{FocusIndicatorStyle, StyledText, TextMetrics, TextTier, Theme, ThemeContext};

use super::claim_scoped_key;

// =============================================================================
// Constants
// =============================================================================

const DEFAULT_PICKER_WIDTH: f32 = 216.0;
const SV_AREA_HEIGHT: f32 = 180.0;
const HUE_BAR_HEIGHT: f32 = 14.0;
const ALPHA_BAR_HEIGHT: f32 = 14.0;
const INDICATOR_DIAMETER: f32 = 14.0;
const INDICATOR_BORDER: f32 = 2.0;
pub(crate) const CHECKER_SIZE: f32 = 7.0;
const CHECKER_LIGHT: Color = Color::WHITE;
const CHECKER_DARK: Color = Color::linear(0.75, 0.75, 0.75, 1.0);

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
    /// Alpha (0.0 - 1.0). Defaults to 1.0 (fully opaque).
    pub a: f32,
}

impl Hsl {
    /// Creates a new fully opaque HSL color.
    pub fn new(h: f32, s: f32, l: f32) -> Self {
        Self {
            h: h.rem_euclid(360.0),
            s: s.clamp(0.0, 1.0),
            l: l.clamp(0.0, 1.0),
            a: 1.0,
        }
    }

    /// Returns a copy with the given alpha value.
    pub fn with_alpha(mut self, a: f32) -> Self {
        self.a = a.clamp(0.0, 1.0);
        self
    }

    /// Converts from RGB Color to HSL, preserving alpha.
    pub fn from_color(color: Color) -> Self {
        let [r, g, b, _] = color.to_srgba();

        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;

        let l = (max + min) / 2.0;

        if delta < f32::EPSILON {
            return Self {
                h: 0.0,
                s: 0.0,
                l,
                a: color.alpha(),
            };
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

        Self {
            h,
            s,
            l,
            a: color.alpha(),
        }
    }

    /// Converts HSL to RGB Color, preserving alpha.
    pub fn to_color(self) -> Color {
        if self.s < f32::EPSILON {
            return Color::srgba(self.l, self.l, self.l, self.a);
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

        Color::srgba(r, g, b, self.a)
    }

    /// Returns the hex string representation.
    ///
    /// Opaque colors return 6-char hex (e.g., `"#FF6600"`).
    /// Translucent colors return 8-char hex (e.g., `"#FF660080"`).
    pub fn to_hex_string(self) -> String {
        let [r, g, b, _] = self.to_color().to_rgba8();
        if (self.a - 1.0).abs() < 0.002 {
            format!("#{r:02X}{g:02X}{b:02X}")
        } else {
            let a = (self.a * 255.0).round() as u8;
            format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
        }
    }

    /// Converts HSL to HSV, preserving alpha.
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
    /// Alpha (0.0 - 1.0). Defaults to 1.0 (fully opaque).
    pub a: f32,
}

impl Hsv {
    /// Creates a new fully opaque HSV color.
    pub fn new(h: f32, s: f32, v: f32) -> Self {
        Self {
            h: h.rem_euclid(360.0),
            s: s.clamp(0.0, 1.0),
            v: v.clamp(0.0, 1.0),
            a: 1.0,
        }
    }

    /// Returns a copy with the given alpha value.
    pub fn with_alpha(mut self, a: f32) -> Self {
        self.a = a.clamp(0.0, 1.0);
        self
    }

    /// Converts from RGB Color to HSV, preserving alpha.
    pub fn from_color(color: Color) -> Self {
        let [r, g, b, _] = color.to_srgba();

        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;

        let v = max;

        if delta < f32::EPSILON {
            return Self {
                h: 0.0,
                s: 0.0,
                v,
                a: color.alpha(),
            };
        }

        let s = delta / max;

        let h = if (max - r).abs() < f32::EPSILON {
            ((g - b) / delta).rem_euclid(6.0) * 60.0
        } else if (max - g).abs() < f32::EPSILON {
            ((b - r) / delta + 2.0) * 60.0
        } else {
            ((r - g) / delta + 4.0) * 60.0
        };

        Self {
            h,
            s,
            v,
            a: color.alpha(),
        }
    }

    /// Converts HSV to RGB Color, preserving alpha.
    pub fn to_color(self) -> Color {
        if self.s < f32::EPSILON {
            return Color::srgba(self.v, self.v, self.v, self.a);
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

        Color::srgba(r, g, b, self.a)
    }

    /// Returns the hex string representation.
    ///
    /// Opaque colors return 6-char hex (e.g., `"#FF6600"`).
    /// Translucent colors return 8-char hex (e.g., `"#FF660080"`).
    pub fn to_hex_string(self) -> String {
        let [r, g, b, _] = self.to_color().to_rgba8();
        if (self.a - 1.0).abs() < 0.002 {
            format!("#{r:02X}{g:02X}{b:02X}")
        } else {
            let a = (self.a * 255.0).round() as u8;
            format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
        }
    }

    /// Converts HSV to HSL, preserving alpha.
    pub fn to_hsl(self) -> Hsl {
        Hsl::from_color(self.to_color())
    }
}

// =============================================================================
// Checkerboard Helper
// =============================================================================

/// Builds a checkerboard pattern as a grid of alternating colored views.
///
/// Used behind translucent swatches and the alpha bar to communicate
/// transparency visually (the universal convention from Photoshop/Figma/etc.).
///
/// Clamped strictly to `width × height` with exact remainder edge cells so the
/// grid never overhangs its rounded clip container inside cached scroll RTTs.
pub(crate) fn build_checkerboard(width: f32, height: f32, cell: f32) -> View {
    if width <= 0.0 || height <= 0.0 || cell <= 0.0 {
        return View::new();
    }
    let cols = (width / cell).ceil() as usize;
    let rows = (height / cell).ceil() as usize;

    let mut row_views = Vec::with_capacity(rows);
    for row in 0..rows {
        let row_h = (height - row as f32 * cell).min(cell).max(0.0);
        if row_h <= 0.0 {
            break;
        }
        let mut cells = Vec::with_capacity(cols);
        for col in 0..cols {
            let col_w = (width - col as f32 * cell).min(cell).max(0.0);
            if col_w <= 0.0 {
                break;
            }
            let is_light = (row + col) % 2 == 0;
            let color = if is_light {
                CHECKER_LIGHT
            } else {
                CHECKER_DARK
            };
            cells.push(
                View::new().style(
                    Style::new()
                        .size(col_w, row_h)
                        .flex_shrink(0.0)
                        .background(color)
                        .pointer_events(false),
                ),
            );
        }
        row_views.push(
            View::new()
                .style(
                    Style::new()
                        .row()
                        .gap(Space::Px(0.0))
                        .width(width)
                        .height(row_h)
                        .pointer_events(false),
                )
                .children(cells),
        );
    }

    View::new()
        .style(
            Style::new()
                .position(Position::Absolute)
                .inset(0.0, 0.0, 0.0, 0.0)
                .column()
                .gap(Space::Px(0.0))
                .overflow(Overflow::Hidden)
                .pointer_events(false),
        )
        .children(row_views)
}

// =============================================================================
// Theme Colors Snapshot
// =============================================================================

#[derive(Debug, Clone)]
struct ColorPickerThemeColors {
    text: Color,
    text_secondary: Color,
    border: Color,

    font: TextMetrics,
    corner_radius: f32,
    spacing: f32,
    focus_style: FocusIndicatorStyle,
    focus_width: f32,
    focus_color: Color,
    focus_offset: f32,
}

impl ColorPickerThemeColors {
    fn from_theme(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        let focus = theme.focus_ring();

        Self {
            text: colors.text,
            text_secondary: colors.text_secondary,
            border: colors.border,

            font: theme.text_style(TextTier::Caption),
            corner_radius: theme.radii().md,
            spacing: theme.spacing().md,
            focus_style: focus.style,
            focus_width: focus.width,
            focus_color: focus.color,
            focus_offset: focus.offset,
        }
    }
}

// =============================================================================
// ColorPicker Builder
// =============================================================================

/// A color picker builder that creates a `View` when finalized.
///
/// Use [`color_picker`] (interactive, signal-backed) or
/// [`color_picker_static`] (display-only) to create a builder, then configure
/// and call `.build()` to produce the `View`.
pub struct ColorPicker {
    hsv: Hsv,
    hsv_signal: Option<Signal<Hsv>>,
    on_change: Option<Box<dyn Fn(Color) + 'static>>,
    show_hex: bool,
    show_alpha: bool,
    swatch_size: f32,
    width: Option<f32>,
    colors: Option<ColorPickerThemeColors>,
    key: Option<String>,
}

impl ColorPicker {
    fn with_state(hsv: Hsv, hsv_signal: Option<Signal<Hsv>>) -> Self {
        Self {
            hsv,
            hsv_signal,
            on_change: None,
            show_hex: true,
            show_alpha: false,
            swatch_size: 32.0,
            width: None,
            colors: None,
            key: None,
        }
    }

    /// Sets a stable key for this color picker so pointer capture on the SV
    /// area, hue bar, and alpha bar survives view tree rebuilds during drag.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the theme for this color picker.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.colors = Some(ColorPickerThemeColors::from_theme(theme));
        self
    }

    /// Sets whether to show the hex value label.
    pub fn show_hex(mut self, show: bool) -> Self {
        self.show_hex = show;
        self
    }

    /// Enables or disables the alpha channel slider.
    ///
    /// When enabled, an alpha bar appears below the hue bar, the preview swatch
    /// renders over a checkerboard to communicate transparency, and the hex label
    /// shows 8-character RGBA values for non-opaque colors.
    ///
    /// Disabled by default (like macOS `NSColorPanel` and Qt `QColorDialog`).
    pub fn show_alpha(mut self, show: bool) -> Self {
        self.show_alpha = show;
        self
    }

    /// Sets the preview swatch size.
    pub fn swatch_size(mut self, size: f32) -> Self {
        self.swatch_size = size;
        self
    }

    /// Sets an explicit outer width for the color picker in logical pixels.
    ///
    /// When omitted, the picker fills `100%` of its parent width with an
    /// intrinsic minimum width of `216 px` so it stays comfortably proportioned
    /// inside shrink-to-fit containers such as [`Popover`](crate::overlay::Popover)
    /// and [`color_swatch`](super::color_swatch).
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Sets a callback for when the color changes.
    ///
    /// Fires on the interactive [`color_picker`] path. On a
    /// [`color_picker_static`] picker there is no signal to drive changes, so
    /// the handler never fires.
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
            show_alpha,
            swatch_size,
            width,
            colors,
            key,
        } = self;
        let key = key.unwrap_or_else(|| match &hsv_signal {
            Some(sig) => claim_scoped_key(&format!("color-picker-{:?}", sig.id()), None),
            None => claim_scoped_key("color-picker", None),
        });
        if on_change.is_some() && hsv_signal.is_none() {
            crate::diagnostics::warn_once!(
                "color_picker_static(...).on_change(...) — a static picker renders \
                 in display mode and the handler will never fire. Build an \
                 interactive picker with color_picker(&hsv) instead."
            );
        }
        let colors = colors
            .unwrap_or_else(|| ColorPickerThemeColors::from_theme(&*ThemeContext::current_theme()));
        let tc = &colors;
        let on_change: Option<Rc<dyn Fn(Color)>> = on_change.map(Rc::from);

        // 2D Saturation-Value area
        let sv_area = build_sv_area(tc, hsv, &hsv_signal, &on_change, &key);

        let hue_bar = build_hue_bar(tc, hsv, &hsv_signal, &on_change, &key);

        let mut children = vec![sv_area, hue_bar];

        // Alpha bar (opt-in)
        if show_alpha {
            let alpha_bar = build_alpha_bar(tc, hsv, &hsv_signal, &on_change, &key);
            children.push(alpha_bar);
        }

        // Bottom row: swatch + hex + optional opacity
        let current_color = hsv.to_color();

        let swatch = if show_alpha && hsv.a < 1.0 - 0.002 {
            // Checkerboard behind translucent swatch
            View::new()
                .style(
                    Style::new()
                        .size(swatch_size, swatch_size)
                        .flex_shrink(0.0)
                        .position(Position::Relative)
                        .corner_radius(Radius::Px(tc.corner_radius))
                        .clip_shape(Shape::RoundedRect)
                        .overflow(Overflow::Hidden)
                        .border(1.0, tc.border),
                )
                .children(vec![
                    build_checkerboard(
                        (swatch_size - 2.0).max(0.0),
                        (swatch_size - 2.0).max(0.0),
                        CHECKER_SIZE,
                    ),
                    View::new().style(
                        Style::new()
                            .position(Position::Absolute)
                            .inset(0.0, 0.0, 0.0, 0.0)
                            .background(current_color)
                            .pointer_events(false),
                    ),
                ])
        } else {
            View::new().style(
                Style::new()
                    .size(swatch_size, swatch_size)
                    .flex_shrink(0.0)
                    .background(current_color)
                    .corner_radius(Radius::Px(tc.corner_radius))
                    .border(1.0, tc.border),
            )
        };

        let mut bottom_children = vec![swatch];

        if show_hex {
            let hex_text = hsv.to_hex_string();
            let hex_view = View::new()
                .text(&hex_text)
                .truncate()
                .typography(tc.font)
                .font_features(lumina::FontFeatures::new().tabular_figures())
                .text_color(tc.text);
            bottom_children.push(hex_view);
        }

        if show_alpha && show_hex {
            let pct = format!("{}%", (hsv.a * 100.0).round() as u32);
            let opacity_view = View::new()
                .text(&pct)
                .truncate()
                .typography(tc.font)
                .font_features(lumina::FontFeatures::new().tabular_figures())
                .text_color(tc.text_secondary);
            bottom_children.push(opacity_view);
        }

        let bottom_row = View::new()
            .style(
                Style::new()
                    .row()
                    .align(AlignItems::Center)
                    .gap(Space::Px(tc.spacing)),
            )
            .children(bottom_children);

        children.push(bottom_row);

        let mut picker_style = Style::new()
            .column()
            .gap(Space::Px(tc.spacing))
            .padding(Space::Px(tc.spacing));
        if let Some(w) = width {
            picker_style = picker_style.width(w);
        } else {
            picker_style = picker_style
                .width_percent(100.0)
                .min_width(DEFAULT_PICKER_WIDTH);
        }

        View::new()
            .style(picker_style)
            .children(children)
            .role(Role::Group)
            .label(format!("Color picker: {}", hsv.to_hex_string()))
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
    key: &str,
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
            .corner_radius(Radius::Px(radius))
            .pointer_events(false),
    );

    // Layer 2: vertical gradient — transparent to black
    let black_layer = View::new().style(
        fill.clone()
            .gradient(Color::TRANSPARENT, Color::BLACK)
            .gradient_angle_degrees(90.0)
            .corner_radius(Radius::Px(radius))
            .pointer_events(false),
    );

    // Event capture layer (transparent, keyed so pointer capture survives rebuilds).
    // Focus lives on the outer `Role::Slider` container so Tab lands once on the
    // named slider and clicking the hit layer focuses that container cleanly.
    let mut event_layer = View::new()
        .key(format!("{key}__sv"))
        .style(fill.clone().cursor(CursorStyle::Crosshair))
        .focusable(false);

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

    // Crosshair indicator — 0x0 anchor at the exact point, dot offset by -radius
    let crosshair = build_indicator(
        hsv.s * 100.0,
        (1.0 - hsv.v) * 100.0,
        INDICATOR_DIAMETER,
        false,
    );

    let container_style = Style::new()
        .width_percent(100.0)
        .height(SV_AREA_HEIGHT)
        .position(Position::Relative)
        .corner_radius(Radius::Px(radius))
        .overflow(Overflow::Hidden);

    super::focus::focus_on_itself(
        View::new()
            .style(container_style)
            .children(vec![hue_layer, black_layer, event_layer, crosshair])
            .focusable(true)
            .tab_index(0)
            .role(Role::Slider)
            .label(format!(
                "Saturation: {:.0}%, Brightness: {:.0}%",
                hsv.s * 100.0,
                hsv.v * 100.0
            ))
            // Two axes on one control: brightness is the one a platform can
            // announce as a proportion, and saturation stays in the label.
            .a11y_number(hsv.v as f64, 0.0..=1.0),
        tc.focus_style,
        tc.focus_width,
        tc.focus_color,
        tc.focus_offset,
    )
}

/// Builds an indicator dot (crosshair or thumb) using a 0x0 anchor positioned
/// with `left_percent`/`top_percent`. The visible dot is offset by -radius so
/// it's centered on the anchor point. Parent `overflow:hidden` clips at edges.
fn build_indicator(left_pct: f32, top_pct: f32, size: f32, filled: bool) -> View {
    let r = size / 2.0;
    let mut dot_style = Style::new()
        .position(Position::Absolute)
        .left(-r)
        .top(-r)
        .size(size, size)
        .corner_radius(Radius::Px(r))
        .border(INDICATOR_BORDER, Color::WHITE)
        .shadow(2.0, Color::srgba(0.0, 0.0, 0.0, 0.4), [0.0, 1.0])
        .pointer_events(false);

    if filled {
        dot_style = dot_style.background(Color::WHITE);
    }

    View::new()
        .style(
            Style::new()
                .position(Position::Absolute)
                .left_percent(left_pct)
                .top_percent(top_pct)
                .size(0.0, 0.0)
                .pointer_events(false),
        )
        .child(View::new().style(dot_style))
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
    tc: &ColorPickerThemeColors,
    hsv: Hsv,
    hsv_signal: &Option<Signal<Hsv>>,
    on_change: &Option<Rc<dyn Fn(Color)>>,
    key: &str,
) -> View {
    let radius = HUE_BAR_HEIGHT / 2.0;
    let thumb_size = HUE_BAR_HEIGHT + 4.0;
    let thumb_pad_x = thumb_size / 2.0;
    let thumb_pad_y = (thumb_size - HUE_BAR_HEIGHT) / 2.0;

    // Full hue spectrum as a single multi-stop linear gradient
    let hue_gradient = Gradient::linear(0.0)
        .stop(Color::srgb(1.0, 0.0, 0.0), 0.0)
        .stop(Color::srgb(1.0, 1.0, 0.0), 0.166)
        .stop(Color::srgb(0.0, 1.0, 0.0), 0.333)
        .stop(Color::srgb(0.0, 1.0, 1.0), 0.5)
        .stop(Color::srgb(0.0, 0.0, 1.0), 0.666)
        .stop(Color::srgb(1.0, 0.0, 1.0), 0.833)
        .stop(Color::srgb(1.0, 0.0, 0.0), 1.0)
        .build();

    let fill = Style::new()
        .position(Position::Absolute)
        .inset(0.0, 0.0, 0.0, 0.0);

    let gradient_bar = View::new().style(
        fill.corner_radius(Radius::Px(radius))
            .inline_gradient(hue_gradient)
            .pointer_events(false),
    );

    // Event capture layer — expanded over the thumb's overhang so grabbing
    // either edge of the thumb at 0° or 360° hits cleanly, and keyed so
    // pointer capture survives rebuilds while dragging.
    let hit_style = Style::new()
        .position(Position::Absolute)
        .inset(-thumb_pad_y, -thumb_pad_x, -thumb_pad_y, -thumb_pad_x)
        .cursor(CursorStyle::Pointer);
    let mut event_layer = View::new()
        .key(format!("{key}__hue"))
        .style(hit_style)
        .focusable(false);

    if let Some(sig) = hsv_signal.clone() {
        let on_change_down = on_change.clone();
        let sig_down = sig.clone();
        event_layer = event_layer.on_pointer_down(move |e: &PointerEvent| {
            update_hue(&sig_down, &on_change_down, e, thumb_pad_x);
            EventResult::ConsumeAndCapture
        });

        let on_change_move = on_change.clone();
        let sig_move = sig.clone();
        event_layer = event_layer.on_pointer_move(move |e: &PointerEvent| {
            if e.buttons_down & 1 != 0 {
                update_hue(&sig_move, &on_change_move, e, thumb_pad_x);
            }
            EventResult::Propagate
        });

        event_layer = event_layer.on_pointer_up(|_| EventResult::Release);
    }

    // Hue thumb indicator — centered vertically on the bar
    let hue_norm = hsv.h / 360.0;
    let thumb = build_indicator(hue_norm * 100.0, 50.0, thumb_size, true);

    let container_style = Style::new()
        .width_percent(100.0)
        .height(HUE_BAR_HEIGHT)
        .position(Position::Relative);

    super::focus::focus_on_itself(
        View::new()
            .style(container_style)
            .children(vec![gradient_bar, event_layer, thumb])
            .focusable(true)
            .tab_index(0)
            .role(Role::Slider)
            .label(format!("Hue: {:.0}\u{00B0}", hsv.h))
            .a11y_number(hsv.h as f64, 0.0..=360.0),
        tc.focus_style,
        tc.focus_width,
        tc.focus_color,
        tc.focus_offset,
    )
}

fn update_hue(
    sig: &Signal<Hsv>,
    on_change: &Option<Rc<dyn Fn(Color)>>,
    e: &PointerEvent,
    pad_x: f32,
) {
    let bar_width = e.view_width - 2.0 * pad_x;
    if bar_width > 0.0 {
        let norm = ((e.local_x - pad_x) / bar_width).clamp(0.0, 1.0);
        sig.update(|hsv| hsv.h = norm * 360.0);
        if let Some(cb) = on_change {
            cb(sig.get_untracked().to_color());
        }
    }
}

// =============================================================================
// Alpha Bar
// =============================================================================

fn build_alpha_bar(
    tc: &ColorPickerThemeColors,
    hsv: Hsv,
    hsv_signal: &Option<Signal<Hsv>>,
    on_change: &Option<Rc<dyn Fn(Color)>>,
    key: &str,
) -> View {
    let radius = ALPHA_BAR_HEIGHT / 2.0;
    let thumb_size = ALPHA_BAR_HEIGHT + 4.0;
    let thumb_pad_x = thumb_size / 2.0;
    let thumb_pad_y = (thumb_size - ALPHA_BAR_HEIGHT) / 2.0;
    let opaque_color = Hsv::new(hsv.h, hsv.s, hsv.v).to_color();

    let checker = build_checkerboard(500.0, ALPHA_BAR_HEIGHT, CHECKER_SIZE);

    let alpha_gradient = Gradient::linear(0.0)
        .stop(Color::TRANSPARENT, 0.0)
        .stop(opaque_color, 1.0)
        .build();

    let fill = Style::new()
        .position(Position::Absolute)
        .inset(0.0, 0.0, 0.0, 0.0);

    let gradient_layer = View::new().style(
        fill.clone()
            .inline_gradient(alpha_gradient)
            .pointer_events(false),
    );

    // Pill container — clips checker + gradient to rounded shape
    let pill = View::new()
        .style(
            fill.corner_radius(Radius::Px(radius))
                .overflow(Overflow::Hidden)
                .pointer_events(false),
        )
        .children(vec![checker, gradient_layer]);

    // Event capture layer — expanded over the thumb's overhang so grabbing
    // the thumb at 0% or 100% hits cleanly, and keyed so pointer capture
    // survives rebuilds while dragging.
    let hit_style = Style::new()
        .position(Position::Absolute)
        .inset(-thumb_pad_y, -thumb_pad_x, -thumb_pad_y, -thumb_pad_x)
        .cursor(CursorStyle::Pointer);
    let mut event_layer = View::new()
        .key(format!("{key}__alpha"))
        .style(hit_style)
        .focusable(false);

    if let Some(sig) = hsv_signal.clone() {
        let on_change_down = on_change.clone();
        let sig_down = sig.clone();
        event_layer = event_layer.on_pointer_down(move |e: &PointerEvent| {
            update_alpha(&sig_down, &on_change_down, e, thumb_pad_x);
            EventResult::ConsumeAndCapture
        });

        let on_change_move = on_change.clone();
        let sig_move = sig.clone();
        event_layer = event_layer.on_pointer_move(move |e: &PointerEvent| {
            if e.buttons_down & 1 != 0 {
                update_alpha(&sig_move, &on_change_move, e, thumb_pad_x);
            }
            EventResult::Propagate
        });

        event_layer = event_layer.on_pointer_up(|_| EventResult::Release);
    }

    // Thumb — outside the pill so it isn't clipped
    let alpha_norm = hsv.a;
    let thumb = build_indicator(alpha_norm * 100.0, 50.0, thumb_size, true);

    let container_style = Style::new()
        .width_percent(100.0)
        .height(ALPHA_BAR_HEIGHT)
        .position(Position::Relative);

    super::focus::focus_on_itself(
        View::new()
            .style(container_style)
            .children(vec![pill, event_layer, thumb])
            .focusable(true)
            .tab_index(0)
            .role(Role::Slider)
            .label(format!("Opacity: {:.0}%", hsv.a * 100.0))
            .a11y_number(hsv.a as f64, 0.0..=1.0),
        tc.focus_style,
        tc.focus_width,
        tc.focus_color,
        tc.focus_offset,
    )
}

fn update_alpha(
    sig: &Signal<Hsv>,
    on_change: &Option<Rc<dyn Fn(Color)>>,
    e: &PointerEvent,
    pad_x: f32,
) {
    let bar_width = e.view_width - 2.0 * pad_x;
    if bar_width > 0.0 {
        let norm = ((e.local_x - pad_x) / bar_width).clamp(0.0, 1.0);
        sig.update(|hsv| hsv.a = norm);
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

/// Creates an interactive color picker backed by a `Signal<Hsv>`.
///
/// The signal is the picker's source of truth: pointer drags on the SV area,
/// hue bar, and alpha bar write to it, and the picker seeds its initial value
/// from `hsv.get_untracked()`. Because the signal is required at construction,
/// an inert picker (a handler that never fires) is a compile error rather than
/// a runtime surprise. For a display-only picker, use [`color_picker_static`].
///
/// # Example
///
/// ```ignore
/// use lumina::{Color, Signal};
/// use lumina_ui::widgets::color_picker;
/// use lumina_ui::widgets::color_picker::Hsv;
///
/// let hsv = Signal::new(Hsv::from_color(Color::hex(0xFF6600)));
/// let view = color_picker(&hsv)
///     .on_change(|c| println!("{c:?}"))
///     .build();
/// ```
pub fn color_picker(hsv: &Signal<Hsv>) -> ColorPicker {
    ColorPicker::with_state(hsv.get_untracked(), Some(hsv.clone()))
}

/// Creates a display-only color picker seeded from a fixed color.
///
/// The picker renders identically to [`color_picker`] but has no signal, so it
/// never fires [`on_change`](ColorPicker::on_change) — use it for visual tests,
/// previews, and other non-interactive contexts.
///
/// # Example
///
/// ```ignore
/// use lumina::Color;
/// use lumina_ui::widgets::color_picker_static;
///
/// let view = color_picker_static(Color::hex(0xFF6600).with_alpha(0.5))
///     .show_alpha(true)
///     .build();
/// ```
pub fn color_picker_static(color: Color) -> ColorPicker {
    ColorPicker::with_state(Hsv::from_color(color), None)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ObsidianTheme;

    // --- HSL tests ---

    #[test]
    fn hsl_round_trip() {
        let original = Color::srgb(0.8, 0.4, 0.2);
        let hsl = Hsl::from_color(original);
        let back = hsl.to_color();

        assert!((original.linear_r() - back.linear_r()).abs() < 0.01);
        assert!((original.linear_g() - back.linear_g()).abs() < 0.01);
        assert!((original.linear_b() - back.linear_b()).abs() < 0.01);
    }

    #[test]
    fn hsl_pure_red() {
        let hsl = Hsl::from_color(Color::srgb(1.0, 0.0, 0.0));
        assert!((hsl.h - 0.0).abs() < 1.0);
        assert!((hsl.s - 1.0).abs() < 0.01);
        assert!((hsl.l - 0.5).abs() < 0.01);
    }

    #[test]
    fn hsl_pure_green() {
        let hsl = Hsl::from_color(Color::srgb(0.0, 1.0, 0.0));
        assert!((hsl.h - 120.0).abs() < 1.0);
    }

    #[test]
    fn hsl_pure_blue() {
        let hsl = Hsl::from_color(Color::srgb(0.0, 0.0, 1.0));
        assert!((hsl.h - 240.0).abs() < 1.0);
    }

    #[test]
    fn hsl_preserves_alpha() {
        let color = Color::srgba(0.8, 0.4, 0.2, 0.6);
        let hsl = Hsl::from_color(color);
        assert!((hsl.a - 0.6).abs() < 0.01);

        let back = hsl.to_color();
        assert!((back.alpha() - 0.6).abs() < 0.01);
    }

    #[test]
    fn hsl_with_alpha() {
        let hsl = Hsl::new(180.0, 0.5, 0.5).with_alpha(0.3);
        assert!((hsl.a - 0.3).abs() < 0.01);

        let c = hsl.to_color();
        assert!((c.alpha() - 0.3).abs() < 0.01);
    }

    #[test]
    fn hsl_default_alpha_is_opaque() {
        let hsl = Hsl::new(0.0, 1.0, 0.5);
        assert!((hsl.a - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn hsl_hex_string_with_alpha() {
        let hsl = Hsl::new(0.0, 1.0, 0.5).with_alpha(0.5);
        let hex = hsl.to_hex_string();
        assert_eq!(hex.len(), 9); // #RRGGBBAA
        assert!(hex.starts_with('#'));
    }

    #[test]
    fn hsl_hex_string_opaque() {
        let hsl = Hsl::new(0.0, 1.0, 0.5);
        let hex = hsl.to_hex_string();
        assert_eq!(hex.len(), 7); // #RRGGBB
    }

    // --- HSV tests ---

    #[test]
    fn hsv_round_trip() {
        let original = Color::srgb(0.8, 0.4, 0.2);
        let hsv = Hsv::from_color(original);
        let back = hsv.to_color();

        assert!((original.linear_r() - back.linear_r()).abs() < 0.01);
        assert!((original.linear_g() - back.linear_g()).abs() < 0.01);
        assert!((original.linear_b() - back.linear_b()).abs() < 0.01);
    }

    #[test]
    fn hsv_pure_red() {
        let hsv = Hsv::from_color(Color::srgb(1.0, 0.0, 0.0));
        assert!((hsv.h - 0.0).abs() < 1.0);
        assert!((hsv.s - 1.0).abs() < 0.01);
        assert!((hsv.v - 1.0).abs() < 0.01);
    }

    #[test]
    fn hsv_pure_green() {
        let hsv = Hsv::from_color(Color::srgb(0.0, 1.0, 0.0));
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
        let hsv = Hsv::from_color(Color::srgb(0.5, 0.5, 0.5));
        assert!(hsv.s < 0.01);
        assert!((hsv.v - 0.5).abs() < 0.01);
    }

    #[test]
    fn hsv_to_hex_string() {
        let hsv = Hsv::from_color(Color::srgb(1.0, 0.4, 0.0));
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

    #[test]
    fn hsv_preserves_alpha() {
        let color = Color::srgba(0.8, 0.4, 0.2, 0.7);
        let hsv = Hsv::from_color(color);
        assert!((hsv.a - 0.7).abs() < 0.01);

        let back = hsv.to_color();
        assert!((back.alpha() - 0.7).abs() < 0.01);
    }

    #[test]
    fn hsv_with_alpha() {
        let hsv = Hsv::new(120.0, 1.0, 1.0).with_alpha(0.25);
        assert!((hsv.a - 0.25).abs() < 0.01);

        let c = hsv.to_color();
        assert!((c.alpha() - 0.25).abs() < 0.01);
    }

    #[test]
    fn hsv_default_alpha_is_opaque() {
        let hsv = Hsv::new(0.0, 1.0, 1.0);
        assert!((hsv.a - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn hsv_hex_string_with_alpha() {
        let hsv = Hsv::new(0.0, 1.0, 1.0).with_alpha(0.502);
        let hex = hsv.to_hex_string();
        assert_eq!(hex.len(), 9); // #RRGGBBAA
        assert!(hex.ends_with("80")); // 0.502 * 255 ≈ 128 = 0x80
    }

    #[test]
    fn hsv_hex_string_opaque() {
        let hsv = Hsv::new(0.0, 1.0, 1.0);
        let hex = hsv.to_hex_string();
        assert_eq!(hex.len(), 7); // #RRGGBB
    }

    #[test]
    fn hsv_alpha_round_trip_through_hsl() {
        let original = Hsv::new(200.0, 0.8, 0.6).with_alpha(0.4);
        let hsl = original.to_hsl();
        assert!((hsl.a - 0.4).abs() < 0.01);
        let back = hsl.to_hsv();
        assert!((back.a - 0.4).abs() < 0.01);
    }

    #[test]
    fn hsv_with_alpha_clamps() {
        let hsv = Hsv::new(0.0, 1.0, 1.0).with_alpha(1.5);
        assert!((hsv.a - 1.0).abs() < f32::EPSILON);

        let hsv = Hsv::new(0.0, 1.0, 1.0).with_alpha(-0.5);
        assert!(hsv.a.abs() < f32::EPSILON);
    }

    // --- Color picker builder tests ---

    #[test]
    fn color_picker_static_creates_view() {
        let view = color_picker_static(Color::hex(0xFF6600)).build();
        let _ = view.id();
    }

    #[test]
    fn color_picker_signal_activates_interactive_build() {
        let sig = Signal::new(Hsv::from_color(Color::hex(0xFF6600)));
        let view = color_picker(&sig).on_change(|_c| {}).build();
        let _ = view.id();
    }

    #[test]
    fn color_picker_no_hex() {
        let view = color_picker_static(Color::hex(0x00FF00))
            .show_hex(false)
            .build();
        let _ = view.id();
    }

    #[test]
    fn color_picker_dark_theme() {
        let view =
            crate::theme::with_dark_theme(|| color_picker_static(Color::hex(0x0066FF)).build());
        let _ = view.id();
    }

    #[test]
    fn color_picker_custom_swatch() {
        let view = color_picker_static(Color::hex(0xFF0000))
            .swatch_size(48.0)
            .build();
        let _ = view.id();
    }

    #[test]
    fn color_picker_with_theme() {
        let obsidian = ObsidianTheme::new();
        let view = color_picker_static(Color::WHITE).theme(&obsidian).build();
        let _ = view.id();
    }

    #[test]
    fn color_picker_converts_to_view() {
        let _view: View = color_picker_static(Color::BLACK).into();
    }

    #[test]
    fn color_picker_with_alpha_creates_view() {
        let view = color_picker_static(Color::hex(0xFF6600).with_alpha(0.5))
            .show_alpha(true)
            .build();
        let _ = view.id();
    }

    #[test]
    fn color_picker_with_alpha_dark() {
        let view = crate::theme::with_dark_theme(|| {
            color_picker_static(Color::hex(0x0066FF).with_alpha(0.75))
                .show_alpha(true)
                .build()
        });
        let _ = view.id();
    }

    #[test]
    fn color_picker_show_alpha_default_is_false() {
        // Default picker should not include alpha bar — same child count as before
        let view = color_picker_static(Color::hex(0xFF0000)).build();
        let _ = view.id();
    }

    #[test]
    fn alpha_bar_click_and_thumb_edge_drag_survives_rebuild() {
        use lumina::{InteractionContext, PointerEventKind, ViewTree};
        use std::cell::Cell;

        let hsv = Signal::new(Hsv::from_color(Color::hex(0x336699)));
        let last_alpha = Rc::new(Cell::new(1.0f32));

        let build = || {
            let last_alpha = last_alpha.clone();
            View::new()
                .style(Style::new().width(240.0).height(320.0))
                .child(
                    color_picker(&hsv)
                        .show_alpha(true)
                        .key("cp")
                        .on_change(move |c| last_alpha.set(c.alpha()))
                        .build(),
                )
        };

        let mut tree = ViewTree::new(build()).expect("tree");
        tree.compute_layout(240.0, 320.0).expect("layout");

        let find_bar = |t: &ViewTree, prefix: &str| {
            let id = t
                .view_node_pairs()
                .map(|(id, _)| *id)
                .find(|&id| {
                    t.get_a11y(id).is_some_and(|a| {
                        a.role == Role::Slider
                            && a.label.as_deref().is_some_and(|l| l.starts_with(prefix))
                    })
                })
                .expect(prefix);
            t.get_bounds(id).expect("bar bounds")
        };

        let bar = find_bar(&tree, "Opacity:");
        let mut ctx = InteractionContext::new();

        // 1. Clicking at 25% along the alpha bar updates alpha accurately.
        let click_25 = PointerEvent::new(bar.x + bar.width * 0.25, bar.y + bar.height * 0.5);
        tree.handle_pointer_event(&mut ctx, click_25, PointerEventKind::Down);
        tree.handle_pointer_event(&mut ctx, click_25, PointerEventKind::Up);
        assert!(
            (hsv.get_untracked().a - 0.25).abs() < 0.02,
            "click at 25% should set alpha ~0.25, got {}",
            hsv.get_untracked().a
        );
        assert!((last_alpha.get() - 0.25).abs() < 0.02);

        // 2. Reset to opaque (100%), grab the right overhang of the thumb
        //    (outside the bar's right edge), rebuild the view tree, and drag
        //    horizontally while drifting vertically off the 14px bar.
        hsv.update(|h| h.a = 1.0);
        tree.set_root(build()).expect("rebuild");
        tree.compute_layout(240.0, 320.0).expect("layout");

        let mut grab_thumb_right =
            PointerEvent::new(bar.x + bar.width + 5.0, bar.y + bar.height * 0.5);
        grab_thumb_right.buttons_down = 1;
        tree.handle_pointer_event(&mut ctx, grab_thumb_right, PointerEventKind::Down);
        assert!(
            tree.captured().is_some(),
            "grabbing the thumb's right overhang at 100% must capture the pointer"
        );

        // Rebuild mid-drag: stable key preserves pointer capture.
        tree.set_root(build()).expect("mid-drag rebuild");
        tree.compute_layout(240.0, 320.0).expect("layout");
        assert!(
            tree.captured().is_some(),
            "alpha bar pointer capture must survive view tree rebuilds"
        );

        let mut drag_off_bar = PointerEvent::new(bar.x + bar.width * 0.5, bar.y + 40.0);
        drag_off_bar.buttons_down = 1;
        tree.handle_pointer_event(&mut ctx, drag_off_bar, PointerEventKind::Move);
        tree.handle_pointer_event(&mut ctx, drag_off_bar, PointerEventKind::Up);
        assert!(
            (hsv.get_untracked().a - 0.5).abs() < 0.02,
            "dragging off-bar under capture should set alpha ~0.5, got {}",
            hsv.get_untracked().a
        );
        assert!((last_alpha.get() - 0.5).abs() < 0.02);
    }

    #[test]
    fn hue_bar_thumb_edge_grab_at_zero_and_drag_survives_rebuild() {
        use lumina::{InteractionContext, PointerEventKind, ViewTree};

        let hsv = Signal::new(Hsv::new(0.0, 1.0, 1.0));
        let build = || {
            View::new()
                .style(Style::new().width(240.0).height(320.0))
                .child(color_picker(&hsv).key("cp-hue").build())
        };

        let mut tree = ViewTree::new(build()).expect("tree");
        tree.compute_layout(240.0, 320.0).expect("layout");

        let bar_id = tree
            .view_node_pairs()
            .map(|(id, _)| *id)
            .find(|&id| {
                tree.get_a11y(id).is_some_and(|a| {
                    a.role == Role::Slider
                        && a.label.as_deref().is_some_and(|l| l.starts_with("Hue:"))
                })
            })
            .expect("hue bar");
        let bar = tree.get_bounds(bar_id).expect("bounds");
        let mut ctx = InteractionContext::new();

        // Grab the left overhang of the thumb at 0°.
        let mut grab_left = PointerEvent::new(bar.x - 5.0, bar.y + bar.height * 0.5);
        grab_left.buttons_down = 1;
        tree.handle_pointer_event(&mut ctx, grab_left, PointerEventKind::Down);
        assert!(tree.captured().is_some());

        tree.set_root(build()).expect("rebuild");
        tree.compute_layout(240.0, 320.0).expect("layout");
        assert!(tree.captured().is_some());

        let mut drag_mid = PointerEvent::new(bar.x + bar.width * 0.5, bar.y - 30.0);
        drag_mid.buttons_down = 1;
        tree.handle_pointer_event(&mut ctx, drag_mid, PointerEventKind::Move);
        tree.handle_pointer_event(&mut ctx, drag_mid, PointerEventKind::Up);
        assert!(
            (hsv.get_untracked().h - 180.0).abs() < 5.0,
            "expected hue ~180°, got {}",
            hsv.get_untracked().h
        );
    }

    #[test]
    fn color_picker_holds_usable_width_in_shrink_to_fit_parent() {
        use lumina::ViewTree;

        for show_hex in [true, false] {
            let hsv = Signal::new(Hsv::from_color(Color::hex(0x38C6D4)));
            // Shrink-to-fit row wrapper simulates an unconstrained Popover or centered slot.
            let root = View::new()
                .style(Style::new().row().align(AlignItems::Start))
                .child(
                    color_picker(&hsv)
                        .show_hex(show_hex)
                        .key("cp-shrink")
                        .build(),
                );
            let mut tree = ViewTree::new(root).expect("tree");
            tree.compute_layout(600.0, 400.0).expect("layout");

            let group_id = tree
                .view_node_pairs()
                .map(|(id, _)| *id)
                .find(|&id| tree.get_a11y(id).is_some_and(|a| a.role == Role::Group))
                .expect("picker group");
            let group_b = tree.get_bounds(group_id).expect("group bounds");
            assert!(
                group_b.width >= DEFAULT_PICKER_WIDTH - 0.5,
                "picker collapsed in shrink-to-fit parent (show_hex={show_hex}): {group_b:?}"
            );

            let sv_id = tree
                .view_node_pairs()
                .map(|(id, _)| *id)
                .find(|&id| {
                    tree.get_a11y(id).is_some_and(|a| {
                        a.role == Role::Slider
                            && a.label
                                .as_deref()
                                .is_some_and(|l| l.starts_with("Saturation:"))
                    })
                })
                .expect("sv slider");
            let sv_b = tree.get_bounds(sv_id).expect("sv bounds");
            assert!(
                sv_b.width >= 180.0,
                "SV area collapsed (show_hex={show_hex}): {sv_b:?}"
            );
        }
    }

    #[test]
    fn color_picker_explicit_width_overrides_default_min_width() {
        use lumina::ViewTree;

        let hsv = Signal::new(Hsv::from_color(Color::hex(0x38C6D4)));
        let root = View::new()
            .style(Style::new().row().align(AlignItems::Start))
            .child(color_picker(&hsv).width(160.0).build());
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(400.0, 400.0).expect("layout");

        let group_id = tree
            .view_node_pairs()
            .map(|(id, _)| *id)
            .find(|&id| tree.get_a11y(id).is_some_and(|a| a.role == Role::Group))
            .expect("picker group");
        let group_b = tree.get_bounds(group_id).expect("group bounds");
        assert!(
            (group_b.width - 160.0).abs() <= 0.5,
            "explicit .width(160.0) should not be overridden by default min_width: {group_b:?}"
        );
    }
}
