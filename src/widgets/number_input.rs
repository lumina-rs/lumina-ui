//! Numeric input widget with increment/decrement stepper buttons.
//!
//! Provides a `number_input()` function that returns a builder producing a
//! `lumina::View` with numeric text entry and +/- stepper buttons.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::number_input;
//! use lumina::Signal;
//!
//! let quantity = Signal::new(1.0_f32);
//!
//! let view = number_input(&quantity)
//!     .key("quantity")
//!     .range(0.0, 100.0)
//!     .step(1.0)
//!     .precision(0)
//!     .build();
//! ```

use std::rc::Rc;

use lumina::{
    AlignItems, Color, CursorStyle, EventResult, JustifyContent, KeyEvent,
    Signal, Style, StyleOverride, Transition, View,
};

#[cfg(feature = "a11y")]
use lumina::Role;

use lumina::text::{match_text_edit_action, TextEditAction};

use crate::theme::{ControlShape, FocusIndicatorStyle, FrostedTheme, TextFieldVariant, Theme};

// =============================================================================
// Theme data
// =============================================================================

/// Resolved theme values for number input rendering.
#[derive(Debug, Clone)]
struct NumberInputThemeData {
    height: f32,
    border_width: f32,
    background: Color,
    border_color: Color,
    focus_border_color: Color,
    text_color: Color,
    placeholder_color: Color,
    font_size: f32,
    focus_ring_width: f32,
    focus_ring_color: Color,
    font_family: String,

    // Stepper button colors
    stepper_color: Color,
    stepper_hover_color: Color,
    stepper_disabled_color: Color,
    stepper_width: f32,
    separator_color: Color,

    // Platform abstractions
    text_field_variant: TextFieldVariant,
    control_shape: ControlShape,
    density_scale: f32,
    spring_response: f32,
    spring_damping: f32,
    focus_style: FocusIndicatorStyle,
}

impl NumberInputThemeData {
    fn from_theme(theme: &dyn Theme) -> Self {
        let ti = theme.text_input();
        let colors = theme.colors();
        let fr = theme.focus_ring();
        let motion = theme.motion_profile();
        let density = theme.density();

        Self {
            height: ti.height,
            border_width: ti.border_width,
            background: ti.background.unwrap_or(colors.background),
            border_color: ti.border_color.unwrap_or(colors.disabled),
            focus_border_color: ti.focus_border_color.unwrap_or(colors.primary),
            text_color: ti.text_color.unwrap_or(colors.text),
            placeholder_color: ti.placeholder_color.unwrap_or(colors.text_tertiary),
            font_size: ti.font_size,
            focus_ring_width: fr.width,
            focus_ring_color: fr.color,
            font_family: theme.font_family().to_string(),

            stepper_color: colors.text_secondary,
            stepper_hover_color: colors.primary,
            stepper_disabled_color: colors.disabled,
            stepper_width: ti.stepper_width,
            separator_color: ti.border_color.unwrap_or(colors.disabled),

            text_field_variant: theme.text_field_variant(),
            control_shape: theme.control_shape(),
            density_scale: density.scale,
            spring_response: motion.spring_response,
            spring_damping: motion.spring_damping,
            focus_style: fr.style,
        }
    }
}

// =============================================================================
// NumberInput builder
// =============================================================================

/// Builder for a number input widget with stepper buttons.
///
/// Created via [`number_input()`]. Configure with builder methods, then call
/// [`.build()`](NumberInput::build) to produce a [`View`].
pub struct NumberInput {
    value: Signal<f32>,
    min: f32,
    max: f32,
    step: f32,
    precision: usize,
    disabled: bool,
    focused: bool,
    placeholder: String,
    on_change: Option<Box<dyn Fn(f32) + 'static>>,
    theme_data: NumberInputThemeData,
    key: String,
}

impl NumberInput {
    fn new(value: &Signal<f32>) -> Self {
        Self {
            value: value.clone(),
            min: f32::NEG_INFINITY,
            max: f32::INFINITY,
            step: 1.0,
            precision: 2,
            disabled: false,
            focused: false,
            placeholder: String::new(),
            on_change: None,
            theme_data: NumberInputThemeData::from_theme(&FrostedTheme::new()),
            key: "number-input".into(),
        }
    }

    /// Sets the stable key for this widget.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = key.into();
        self
    }

    /// Sets the valid range `[min, max]`.
    pub fn range(mut self, min: f32, max: f32) -> Self {
        self.min = min;
        self.max = max;
        self
    }

    /// Sets the increment/decrement step size (default: 1.0).
    pub fn step(mut self, step: f32) -> Self {
        self.step = step.abs().max(f32::EPSILON);
        self
    }

    /// Sets the number of decimal places displayed (default: 2).
    pub fn precision(mut self, precision: usize) -> Self {
        self.precision = precision;
        self
    }

    /// Sets the disabled state.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the focused state.
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Sets placeholder text shown when the value is NaN or empty.
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = text.into();
        self
    }

    /// Sets a callback invoked when the value changes.
    pub fn on_change<F: Fn(f32) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    /// Applies theme styling.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.theme_data = NumberInputThemeData::from_theme(theme);
        self
    }

    /// Applies the dark (Obsidian) theme.
    pub fn dark(self) -> Self {
        self.theme(&crate::theme::ObsidianTheme::new())
    }

    /// Builds the number input into a [`View`].
    pub fn build(self) -> View {
        let td = self.theme_data;
        let value = self.value;
        let min = self.min;
        let max = self.max;
        let step = self.step;
        let precision = self.precision;
        let disabled = self.disabled;
        let key = self.key;
        let placeholder = self.placeholder;

        let focused = self.focused;

        let current = value.get();
        let display_text = format_value(current, precision);

        let can_decrement = !disabled && current > min;
        let can_increment = !disabled && current < max;

        // --- Dimensions ---
        let density = td.density_scale;
        let height = td.height * density;
        let stepper_w = td.stepper_width * density;

        // --- Colors ---
        let bg = if disabled {
            td.background.with_alpha(td.background.a * 0.5)
        } else {
            td.background
        };
        let border_color = if focused && !disabled {
            td.focus_border_color
        } else {
            td.border_color
        };
        let border_col = if disabled {
            border_color.with_alpha(border_color.a * 0.5)
        } else {
            border_color
        };
        let text_col = if disabled {
            td.text_color.with_alpha(td.text_color.a * 0.5)
        } else {
            td.text_color
        };

        let corner_radius = match td.control_shape {
            ControlShape::Rounded { radius } => radius,
            ControlShape::Pill => height / 2.0,
            ControlShape::Sharp => 0.0,
            ControlShape::Squircle { radius } => radius,
        };

        // --- Outer container style ---
        let mut container_style = Style::new()
            .width_percent(100.0)
            .height(height)
            .row()
            .align(AlignItems::Center)
            .overflow(lumina::Overflow::Hidden);

        match td.text_field_variant {
            TextFieldVariant::Outlined => {
                container_style = container_style
                    .background(bg)
                    .border(td.border_width, border_col)
                    .corner_radius(corner_radius);
            }
            TextFieldVariant::Underlined => {
                container_style = container_style
                    .background(Color::TRANSPARENT)
                    .border_bottom(td.border_width, border_col)
                    .corner_radius(0.0);
            }
            TextFieldVariant::Filled => {
                container_style = container_style
                    .background(bg)
                    .corner_radius(corner_radius);
            }
        }

        // --- Decrement button ---
        let dec_color = if can_decrement {
            td.stepper_color
        } else {
            td.stepper_disabled_color
        };

        let mut dec_btn = View::new()
            .text("\u{2212}") // minus sign
            .font_size(td.font_size * 1.2)
            .text_centered()
            .style(
                Style::new()
                    .width(stepper_w)
                    .height_percent(100.0)
                    .text_color(dec_color)
                    .justify(JustifyContent::Center)
                    .align(AlignItems::Center)
                    .cursor(if can_decrement {
                        CursorStyle::Pointer
                    } else {
                        CursorStyle::Default
                    }),
            );

        if can_decrement {
            dec_btn = dec_btn.hover_style(
                StyleOverride::new()
                    .text_color(td.stepper_hover_color)
                    .background(td.stepper_hover_color.with_alpha(0.08)),
            );
        }

        // --- Separator ---
        let sep_style = Style::new()
            .width(td.border_width)
            .height_percent(60.0)
            .background(td.separator_color)
            .pointer_events(false);

        // --- Value display ---
        let value_view = if display_text.is_empty() || display_text == "NaN" {
            View::new()
                .text(if placeholder.is_empty() {
                    "0"
                } else {
                    &placeholder
                })
                .font_size(td.font_size)
                .font_family(&td.font_family)
                .text_centered()
                .style(
                    Style::new()
                        .flex_grow(1.0)
                        .height_percent(100.0)
                        .text_color(td.placeholder_color)
                        .justify(JustifyContent::Center)
                        .align(AlignItems::Center)
                        .pointer_events(false),
                )
        } else {
            View::new()
                .text(&display_text)
                .font_size(td.font_size)
                .font_family(&td.font_family)
                .text_centered()
                .style(
                    Style::new()
                        .flex_grow(1.0)
                        .height_percent(100.0)
                        .text_color(text_col)
                        .justify(JustifyContent::Center)
                        .align(AlignItems::Center)
                        .pointer_events(false),
                )
        };

        // --- Increment button ---
        let inc_color = if can_increment {
            td.stepper_color
        } else {
            td.stepper_disabled_color
        };

        let mut inc_btn = View::new()
            .text("+")
            .font_size(td.font_size * 1.2)
            .text_centered()
            .style(
                Style::new()
                    .width(stepper_w)
                    .height_percent(100.0)
                    .text_color(inc_color)
                    .justify(JustifyContent::Center)
                    .align(AlignItems::Center)
                    .cursor(if can_increment {
                        CursorStyle::Pointer
                    } else {
                        CursorStyle::Default
                    }),
            );

        if can_increment {
            inc_btn = inc_btn.hover_style(
                StyleOverride::new()
                    .text_color(td.stepper_hover_color)
                    .background(td.stepper_hover_color.with_alpha(0.08)),
            );
        }

        // --- Wire events ---
        let on_change: Option<Rc<dyn Fn(f32)>> =
            self.on_change.map(|f| Rc::from(f) as Rc<dyn Fn(f32)>);

        if can_decrement {
            dec_btn = dec_btn.on_click({
                let value = value.clone();
                let on_change = on_change.clone();
                move |_| {
                    let new = (value.get() - step).max(min);
                    let new = round_to_precision(new, precision);
                    value.set(new);
                    if let Some(ref cb) = on_change {
                        cb(new);
                    }
                    EventResult::Consume
                }
            });
        }

        if can_increment {
            inc_btn = inc_btn.on_click({
                let value = value.clone();
                let on_change = on_change.clone();
                move |_| {
                    let new = (value.get() + step).min(max);
                    let new = round_to_precision(new, precision);
                    value.set(new);
                    if let Some(ref cb) = on_change {
                        cb(new);
                    }
                    EventResult::Consume
                }
            });
        }

        // --- Focus indicator ---
        let mut final_style = container_style;
        if focused && !disabled {
            match td.focus_style {
                FocusIndicatorStyle::Ring => {
                    final_style = final_style.outline(td.focus_ring_width, td.focus_ring_color);
                }
                FocusIndicatorStyle::Underline => {
                    final_style = final_style.border_bottom(td.focus_ring_width, td.focus_ring_color);
                }
            }
        }

        let mut input_view = View::new()
            .style(final_style)
            .key(key.clone())
            .focusable(!disabled)
            .focused_style(StyleOverride::new())
            .transition(Transition::response(td.spring_response, td.spring_damping))
            .children(vec![
                dec_btn,
                View::new().style(sep_style.clone()),
                value_view,
                View::new().style(sep_style),
                inc_btn,
            ]);

        // Keyboard: Up/Down arrows for increment/decrement
        if !disabled {
            input_view = input_view.on_key_down({
                let value = value.clone();
                move |event: &KeyEvent| {
                    if let KeyEvent::Down { key, modifiers } = event {
                        if let Some(action) = match_text_edit_action(
                            *key,
                            modifiers.shift,
                            modifiers.ctrl,
                            modifiers.alt,
                            modifiers.meta,
                        ) {
                            match action {
                                TextEditAction::Up => {
                                    let new = (value.get() + step).min(max);
                                    let new = round_to_precision(new, precision);
                                    value.set(new);
                                    if let Some(ref cb) = on_change {
                                        cb(new);
                                    }
                                    return EventResult::Consume;
                                }
                                TextEditAction::Down => {
                                    let new = (value.get() - step).max(min);
                                    let new = round_to_precision(new, precision);
                                    value.set(new);
                                    if let Some(ref cb) = on_change {
                                        cb(new);
                                    }
                                    return EventResult::Consume;
                                }
                                _ => {}
                            }
                        }
                    }
                    EventResult::Propagate
                }
            });
        }

        #[cfg(feature = "a11y")]
        {
            input_view = input_view
                .role(Role::TextField)
                .label(&format!("{}", display_text))
                .a11y_disabled(disabled);
        }

        input_view
    }
}

impl From<NumberInput> for View {
    fn from(ni: NumberInput) -> View {
        ni.build()
    }
}

// =============================================================================
// Helpers
// =============================================================================

/// Format a float value with the given decimal precision.
fn format_value(value: f32, precision: usize) -> String {
    if value.is_nan() {
        return String::new();
    }
    format!("{:.prec$}", value, prec = precision)
}

/// Round a value to a given number of decimal places.
fn round_to_precision(value: f32, precision: usize) -> f32 {
    let factor = 10_f32.powi(precision as i32);
    (value * factor).round() / factor
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a number input widget bound to a reactive `Signal<f32>`.
///
/// The widget displays the current value with +/- stepper buttons and
/// supports keyboard increment/decrement via Up/Down arrow keys.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::number_input;
/// use lumina::Signal;
///
/// let count = Signal::new(0.0_f32);
///
/// let view = number_input(&count)
///     .key("count")
///     .range(0.0, 10.0)
///     .step(1.0)
///     .precision(0)
///     .build();
/// ```
pub fn number_input(value: &Signal<f32>) -> NumberInput {
    NumberInput::new(value)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_view() {
        let val = Signal::new(5.0_f32);
        let view = number_input(&val).key("test").build();
        let _ = view.id();
    }

    #[test]
    fn default_values() {
        let val = Signal::new(0.0_f32);
        let ni = number_input(&val);
        assert_eq!(ni.step, 1.0);
        assert_eq!(ni.precision, 2);
        assert_eq!(ni.min, f32::NEG_INFINITY);
        assert_eq!(ni.max, f32::INFINITY);
    }

    #[test]
    fn range_setting() {
        let val = Signal::new(5.0_f32);
        let ni = number_input(&val).range(0.0, 100.0);
        assert_eq!(ni.min, 0.0);
        assert_eq!(ni.max, 100.0);
    }

    #[test]
    fn step_setting() {
        let val = Signal::new(0.0_f32);
        let ni = number_input(&val).step(0.5);
        assert!((ni.step - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn step_never_zero() {
        let val = Signal::new(0.0_f32);
        let ni = number_input(&val).step(0.0);
        assert!(ni.step > 0.0);
    }

    #[test]
    fn precision_setting() {
        let val = Signal::new(0.0_f32);
        let ni = number_input(&val).precision(3);
        assert_eq!(ni.precision, 3);
    }

    #[test]
    fn format_value_integer() {
        assert_eq!(format_value(5.0, 0), "5");
    }

    #[test]
    fn format_value_decimal() {
        assert_eq!(format_value(3.14159, 2), "3.14");
    }

    #[test]
    fn format_value_nan() {
        assert_eq!(format_value(f32::NAN, 2), "");
    }

    #[test]
    fn round_to_precision_works() {
        let v = round_to_precision(3.14159, 2);
        assert!((v - 3.14).abs() < f32::EPSILON);
    }

    #[test]
    fn round_to_precision_zero() {
        let v = round_to_precision(3.7, 0);
        assert!((v - 4.0).abs() < f32::EPSILON);
    }

    #[test]
    fn disabled_state() {
        let val = Signal::new(5.0_f32);
        let _view = number_input(&val).key("test").disabled(true).build();
    }

    #[test]
    fn dark_theme() {
        let val = Signal::new(5.0_f32);
        let _view = number_input(&val).key("test").dark().build();
    }

    #[test]
    fn into_view_conversion() {
        let val = Signal::new(5.0_f32);
        let _view: View = number_input(&val).key("test").into();
    }

    #[test]
    fn at_min_boundary() {
        let val = Signal::new(0.0_f32);
        let _view = number_input(&val)
            .key("test")
            .range(0.0, 10.0)
            .build();
    }

    #[test]
    fn at_max_boundary() {
        let val = Signal::new(10.0_f32);
        let _view = number_input(&val)
            .key("test")
            .range(0.0, 10.0)
            .build();
    }
}
