//! Numeric input widget with increment/decrement stepper buttons and keyboard entry.
//!
//! Provides a `number_input()` function that returns a builder producing a
//! `lumina::View` with numeric text entry and +/- stepper buttons.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::number_input;
//! use lumina_ui::NumberInputState;
//!
//! let quantity = NumberInputState::new(1.0);
//!
//! let view = number_input(&quantity)
//!     .key("quantity")
//!     .range(0.0, 100.0)
//!     .step(1.0)
//!     .precision(0)
//!     .build();
//!
//! // Read the current value:
//! let current = quantity.get();
//! ```

use std::cell::Cell;
use std::rc::Rc;

use lumina::{
    AlignItems, Color, CursorStyle, EventResult, ImeContentKind, ImeContentType, ImeEvent,
    JustifyContent, KeyEvent, PointerEvent, PointerType, ScrollEvent, ScrollPhase, Signal, Space,
    Style, StyleOverride, TextOverflow, View,
};

use lumina::Role;

use lumina::text::{TextEditAction, match_text_edit_action};

use crate::icons::WidgetIcons;
use crate::theme::{
    ControlShape, FocusIndicatorStyle, Gloss, StyledText, TextFieldVariant, TextMetrics, TextTier,
    Theme, ThemeContext,
};
use crate::theme::{ControlSize, ControlSizeSet, current_control_size};
use crate::widgets::claim_scoped_key;
use crate::widgets::icon::icon;
use crate::widgets::text_edit_common::{
    EditMode, apply_edit_action, apply_text_field_variant, resolve_field_gloss, types_character,
    validation_border_color, validation_focus_colors,
};
use crate::widgets::text_input::TextFieldState;
use crate::widgets::touch_selection::{
    TouchChromeTheme, TouchSelectionConfig, build_touch_selection_overlays, handle_touch_click,
    handle_touch_down, handle_touch_long_press, handle_touch_move, handle_touch_up,
};
use crate::widgets::validation::ValidationResult;

// =============================================================================
// ScrollToStep — wheel/trackpad stepping policy
// =============================================================================

/// Controls when wheel or trackpad scrolling over a [`NumberInput`] steps its
/// value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ScrollToStep {
    /// Wheel and trackpad scrolling never steps the value; events always
    /// propagate to enclosing scroll containers.
    Off,
    /// Scrolling steps the value only while the field has keyboard focus.
    /// Unfocused fields let scroll events pass through to enclosing scroll
    /// containers. This is the default.
    #[default]
    WhenFocused,
    /// Scrolling steps the value whenever the pointer hovers the field,
    /// without requiring focus.
    Always,
}

/// Horizontal drag-to-scrub gesture state stored on [`NumberInputState`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum ScrubPhase {
    #[default]
    Idle,
    /// Pointer pressed while not editing; waiting for horizontal drag past
    /// `SCRUB_THRESHOLD` or release (click-to-edit).
    Pending { origin_x: f32, start_value: f32 },
    /// Actively scrubbing horizontally.
    Active {
        last_x: f32,
        start_value: f32,
        accumulator: f32,
    },
}

// =============================================================================
// NumberInputState — persistent editing state
// =============================================================================

/// Persistent state for a number input widget.
///
/// Wraps a reactive `Signal<f32>` for the numeric value and an internal
/// [`TextFieldState`] for keyboard editing. The editing state (cursor,
/// selection, undo) survives across view rebuilds.
///
/// # Example
///
/// ```ignore
/// let qty = NumberInputState::new(1.0);
///
/// // In your build function:
/// let view = number_input(&qty)
///     .key("qty")
///     .range(0.0, 100.0)
///     .build();
///
/// // Read the current value anywhere:
/// let current = qty.get();
/// ```
#[derive(Clone)]
pub struct NumberInputState {
    value: Signal<f32>,
    field: TextFieldState,
    focused: Signal<bool>,
    editing: Signal<bool>,
    /// Bumped on every edit operation to trigger reactive rebuilds.
    revision: Signal<u64>,
    /// Snapshot of value when editing started, for Escape revert.
    value_before_edit: Rc<Cell<f32>>,
    /// Fractional-step accumulator for scroll-to-step. Trackpads emit many
    /// small pixel deltas per gesture; whole steps are committed when the
    /// accumulator crosses an integer boundary. Reset at gesture boundaries
    /// (ScrollPhase::Started/Ended/Cancelled).
    scroll_accumulator: Rc<Cell<f32>>,
    /// Horizontal drag-to-scrub gesture state.
    scrub: Rc<Cell<ScrubPhase>>,
}

impl NumberInputState {
    /// Creates a new number input state with the given initial value.
    pub fn new(initial: f32) -> Self {
        let value = Signal::new(initial);
        let field = TextFieldState::new("");
        Self {
            value,
            field,
            focused: Signal::new(false),
            editing: Signal::new(false),
            revision: Signal::new(0),
            value_before_edit: Rc::new(Cell::new(initial)),
            scroll_accumulator: Rc::new(Cell::new(0.0)),
            scrub: Rc::new(Cell::new(ScrubPhase::Idle)),
        }
    }

    /// Bumps the revision counter to trigger a rebuild.
    fn bump(&self) {
        self.revision.set(self.revision.get_untracked() + 1);
    }

    /// Returns the current numeric value.
    pub fn get(&self) -> f32 {
        self.value.get()
    }

    /// Returns the current numeric value without establishing reactive tracking.
    pub fn get_untracked(&self) -> f32 {
        self.value.get_untracked()
    }

    /// Sets the numeric value programmatically.
    pub fn set(&self, value: f32) {
        self.value.set(value);
    }

    /// Synchronizes the numeric value with an external source, doing nothing
    /// while the user is actively typing or drag-scrubbing, or when both the
    /// stored value and `value` are finite and differ by at most `1e-4`.
    ///
    /// Uses [`is_editing_untracked`](Self::is_editing_untracked) so calling
    /// `sync` inside a build closure does not subscribe that closure to edit
    /// mode transitions.
    pub fn sync(&self, value: f32) {
        if self.is_editing_untracked() || self.is_scrubbing() {
            return;
        }
        let current = self.get_untracked();
        if current.is_finite() && value.is_finite() && (current - value).abs() <= 1e-4 {
            return;
        }
        self.set(value);
    }

    /// Returns the reactive signal for observing value changes.
    pub fn signal(&self) -> Signal<f32> {
        self.value.clone()
    }

    /// Returns whether the widget currently has keyboard focus.
    pub fn is_focused(&self) -> bool {
        self.focused.get()
    }

    /// Returns whether the widget is currently in edit mode.
    pub fn is_editing(&self) -> bool {
        self.editing.get()
    }

    /// Returns whether the widget is currently in edit mode without
    /// establishing reactive tracking.
    pub fn is_editing_untracked(&self) -> bool {
        self.editing.get_untracked()
    }

    #[cfg(test)]
    pub(crate) fn start_editing_for_test(&self, precision: usize) {
        self.field.focused_signal().set(true);
        self.start_editing(precision);
    }

    #[cfg(test)]
    pub(crate) fn backdate_activity_for_test(&self, age: std::time::Duration) {
        self.field.backdate_activity_for_test(age);
    }

    /// Returns whether a horizontal drag-to-scrub gesture is currently active.
    pub fn is_scrubbing(&self) -> bool {
        matches!(self.scrub.get(), ScrubPhase::Active { .. })
    }

    /// Enters edit mode: populates text field with formatted value, selects all.
    fn start_editing(&self, precision: usize) {
        let current = self.value.get_untracked();
        self.value_before_edit.set(current);
        let text = format_edit_value(current, precision);
        self.field.set(&text);
        // Select all
        let len = text.len();
        self.field.with_field(|f| f.set_selection(0, len));
        self.editing.set(true);
    }

    /// Commits the current edit text: parses, clamps, and updates the value signal.
    /// Returns the committed value, or None if the text couldn't be parsed.
    fn commit_edit(&self, min: f32, max: f32, precision: usize) -> Option<f32> {
        self.editing.set(false);
        let text = self.field.get();
        // A number too long for an f32 parses as infinity. A finite range
        // clamps it to its end; without one there is no number to hand on,
        // and the edit is dropped like any text that is not a number.
        let parsed = parse_edit_value(&text)
            .map(|v| v.clamp(min, max))
            .filter(|v| v.is_finite());
        if let Some(v) = parsed {
            let clamped = round_to_precision(v, precision);
            self.value.set(clamped);
            Some(clamped)
        } else {
            // Invalid text — revert to value before edit
            None
        }
    }

    /// Cancels editing and reverts to the value before edit started.
    fn cancel_edit(&self) {
        self.editing.set(false);
        self.value.set(self.value_before_edit.get());
    }

    /// Applies an increment/decrement to the value. If editing, updates the
    /// text field to reflect the new value.
    fn step_value(&self, delta: f32, min: f32, max: f32, precision: usize) -> f32 {
        let current = self.value.get_untracked();
        let new = round_to_precision((current + delta).clamp(min, max), precision);
        self.value.set(new);
        if self.editing.get_untracked() {
            let text = format_edit_value(new, precision);
            self.field.set(&text);
            let len = text.len();
            self.field.with_field(|f| f.set_selection(0, len));
        }
        new
    }

    /// Interprets a `ScrollEvent` as zero or more integer-step value changes.
    /// Returns `(result, Option<new_value>)` — the result tells the caller
    /// whether to consume or propagate the event, and the new value is
    /// `Some` only when a whole step crossed and the value actually changed.
    ///
    /// Behavior:
    /// - Direction comes from [`ScrollEvent::scroll_up_amount`]: scrolling up
    ///   increments, scrolling down decrements. The OS bakes the natural-scroll
    ///   preference into the sign, so no setting needs to be inspected.
    /// - `meta` or `ctrl` reserve the event for ancestors (e.g. zoom): propagate.
    /// - `Started` resets the accumulator and processes the delta in the same
    ///   call; `Ended`/`Cancelled` reset and consume.
    /// - When the value is saturated against `min`/`max` in the requested
    ///   direction, propagate so a parent scroll view can still receive the
    ///   event.
    /// - Mouse wheel (`precise = false`): one event = one step (signum). High-
    ///   resolution wheels that emit pixel deltas report `precise = true` and
    ///   go through the trackpad path.
    /// - Trackpad (`precise = true`): delta accumulates against
    ///   `pixels_per_step`; whole crossings commit a step.
    /// - Modifiers scale the effective step: Shift = ×10, Alt = ×0.1.
    pub(crate) fn apply_scroll(
        &self,
        event: &ScrollEvent,
        step: f32,
        min: f32,
        max: f32,
        precision: usize,
        pixels_per_step: f32,
    ) -> (EventResult, Option<f32>) {
        if event.modifiers.meta || event.modifiers.ctrl {
            return (EventResult::Propagate, None);
        }

        match event.phase {
            ScrollPhase::Started => {
                self.scroll_accumulator.set(0.0);
            }
            ScrollPhase::Ended | ScrollPhase::Cancelled => {
                self.scroll_accumulator.set(0.0);
                return (EventResult::Consume, None);
            }
            _ => {}
        }

        // `scroll_up_amount()` carries the direction convention: positive =
        // scroll up. For a number field, scrolling up increments
        // (Figma/Blender/browser steppers behave this way). The accessor already
        // resolves the OS natural-scroll preference into its sign, so this stays
        // correct for both natural-on and natural-off without inspecting the
        // setting.
        let scroll_up = event.scroll_up_amount();
        if scroll_up == 0.0 {
            return (EventResult::Consume, None);
        }

        let current = self.value.get_untracked();
        let going_up = scroll_up > 0.0;
        if (going_up && current >= max) || (!going_up && current <= min) {
            return (EventResult::Propagate, None);
        }

        let multiplier = step_modifier_multiplier(event.modifiers);

        let raw_steps = if event.precise {
            scroll_up / pixels_per_step.max(1.0)
        } else {
            scroll_up.signum()
        };
        let scaled = raw_steps * multiplier;

        let mut acc = self.scroll_accumulator.get() + scaled;
        let whole = acc.trunc();
        acc -= whole;
        self.scroll_accumulator.set(acc);

        if whole != 0.0 {
            let new = self.step_value(whole * step, min, max, precision);
            (EventResult::Consume, Some(new))
        } else {
            (EventResult::Consume, None)
        }
    }

    /// Arms a potential horizontal drag-to-scrub gesture on pointer down.
    pub(crate) fn begin_scrub_press(&self, x: f32) {
        self.scrub.set(ScrubPhase::Pending {
            origin_x: x,
            start_value: self.value.get_untracked(),
        });
    }

    /// Advances a pending or active horizontal drag-to-scrub gesture.
    ///
    /// Returns `Some(new_value)` only when at least one whole step was
    /// committed and the value actually changed.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn apply_scrub_move(
        &self,
        x: f32,
        modifiers: lumina::Modifiers,
        step: f32,
        min: f32,
        max: f32,
        precision: usize,
        threshold: f32,
        pixels_per_step: f32,
    ) -> Option<f32> {
        let (dx, start_value, mut accumulator) = match self.scrub.get() {
            ScrubPhase::Idle => return None,
            ScrubPhase::Pending {
                origin_x,
                start_value,
            } => {
                let total_dx = x - origin_x;
                if total_dx.abs() < threshold {
                    return None;
                }
                // Consume the deadzone so crossing the threshold never jumps,
                // while a fast single-frame drag still applies travel past it.
                let excess_dx = total_dx - total_dx.signum() * threshold;
                (excess_dx, start_value, 0.0)
            }
            ScrubPhase::Active {
                last_x,
                start_value,
                accumulator,
            } => (x - last_x, start_value, accumulator),
        };

        let multiplier = step_modifier_multiplier(modifiers);
        accumulator += (dx / pixels_per_step.max(1.0)) * multiplier;
        let whole = accumulator.trunc();
        accumulator -= whole;
        self.scrub.set(ScrubPhase::Active {
            last_x: x,
            start_value,
            accumulator,
        });

        if whole != 0.0 {
            let prev = self.value.get_untracked();
            let new = self.step_value(whole * step, min, max, precision);
            if new != prev && !new.is_nan() {
                Some(new)
            } else {
                None
            }
        } else {
            None
        }
    }

    /// Completes a scrub press on pointer up.
    ///
    /// Returns `true` if the press never crossed the scrub threshold (a plain
    /// click that should enter text-editing mode), or `false` if a scrub was
    /// active or no press was pending.
    pub(crate) fn end_scrub_press(&self) -> bool {
        let was_click = matches!(self.scrub.get(), ScrubPhase::Pending { .. });
        self.scrub.set(ScrubPhase::Idle);
        was_click
    }

    /// Cancels an active or pending scrub (e.g. on Escape), restoring the
    /// pre-scrub value if it changed.
    ///
    /// Returns `(consumed, reverted_value)`.
    pub(crate) fn cancel_scrub(&self) -> (bool, Option<f32>) {
        match self.scrub.get() {
            ScrubPhase::Active { start_value, .. } => {
                self.scrub.set(ScrubPhase::Idle);
                let current = self.value.get_untracked();
                if start_value != current {
                    self.value.set(start_value);
                    (true, Some(start_value))
                } else {
                    (true, None)
                }
            }
            ScrubPhase::Pending { .. } => {
                self.scrub.set(ScrubPhase::Idle);
                (true, None)
            }
            ScrubPhase::Idle => (false, None),
        }
    }
}

// =============================================================================
// Theme data
// =============================================================================

/// Resolved theme values for number input rendering.
#[derive(Debug, Clone)]
struct NumberInputThemeData {
    height: f32,
    padding_h: f32,
    corner_radius: f32,
    border_width: f32,
    background: Color,
    field_gloss: Option<Gloss>,
    border_color: Color,
    focus_border_color: Color,
    text_color: Color,
    placeholder_color: Color,
    sizes: ControlSizeSet,
    focus_ring_width: f32,
    focus_ring_color: Color,
    error_color: Color,
    warning_color: Color,
    error_font: TextMetrics,

    // Cursor
    cursor_color: Color,
    cursor_width: f32,
    cursor_blink_ms: u64,
    selection_color: Color,

    // Stepper button colors
    stepper_color: Color,
    stepper_hover_color: Color,
    stepper_disabled_color: Color,
    stepper_width: f32,
    stepper_gloss: Option<Gloss>,
    stepper_pressed_gloss: Option<Gloss>,

    // Platform abstractions
    text_field_variant: TextFieldVariant,
    control_shape: ControlShape,
    density_scale: f32,
    focus_style: FocusIndicatorStyle,
    touch_chrome: TouchChromeTheme,
}

impl NumberInputThemeData {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.text_input().debug_validate();
        let ti = theme.text_input();
        let colors = theme.colors();
        let fr = theme.focus_ring();
        let density = theme.density();

        Self {
            height: ti.height,
            padding_h: ti.padding_horizontal,
            corner_radius: ti.corner_radius,
            border_width: ti.border_width,
            background: ti.background.unwrap_or(colors.background),
            field_gloss: ti.field_gloss.clone(),
            border_color: ti.border_color.unwrap_or(colors.disabled),
            focus_border_color: ti.focus_border_color.unwrap_or(colors.primary),
            text_color: ti.text_color.unwrap_or(colors.text),
            placeholder_color: ti.placeholder_color.unwrap_or(colors.text_tertiary),
            sizes: ControlSizeSet::from_theme(theme, ti.text),
            focus_ring_width: fr.width,
            focus_ring_color: fr.color,
            error_color: colors.error,
            warning_color: colors.warning,
            error_font: theme.text_style(TextTier::Caption),

            cursor_color: ti.cursor_color.unwrap_or(colors.primary),
            cursor_width: ti.cursor_width,
            cursor_blink_ms: ti.cursor_blink_ms,
            selection_color: ti.selection_color.unwrap_or(colors.selection),

            stepper_color: if ti.stepper_gloss.is_some() {
                colors.text
            } else {
                colors.text_secondary
            },
            stepper_hover_color: colors.primary,
            stepper_disabled_color: colors.text_tertiary,
            stepper_width: ti.stepper_width,
            stepper_gloss: ti.stepper_gloss.clone(),
            stepper_pressed_gloss: ti.stepper_pressed_gloss.clone(),

            text_field_variant: theme.text_field_variant(),
            control_shape: theme.control_shape(),
            density_scale: density.scale,
            focus_style: fr.style,
            touch_chrome: TouchChromeTheme::from_theme(theme),
        }
    }
}

// =============================================================================
// NumberInput builder
// =============================================================================

/// Builder for a number input widget with stepper buttons and keyboard entry.
///
/// Created via [`number_input()`]. Configure with builder methods, then call
/// [`.build()`](NumberInput::build) to produce a [`View`].
pub struct NumberInput {
    state: NumberInputState,
    min: f32,
    max: f32,
    step: f32,
    precision: Option<usize>,
    disabled: bool,
    focused: bool,
    scroll_to_step: ScrollToStep,
    drag_to_scrub: bool,
    width: Option<f32>,
    placeholder: String,
    label: Option<String>,
    on_change: Option<Box<dyn Fn(f32) + 'static>>,
    on_blur: Option<Box<dyn Fn() + 'static>>,
    validation_override: Option<ValidationResult>,
    theme_data: Option<NumberInputThemeData>,
    widget_icons: Option<crate::icons::WidgetIcons>,
    key: Option<String>,
    size: Option<ControlSize>,
}

impl NumberInput {
    /// The most decimal places a number input shows. The smallest positive
    /// `f32` is 1.4 × 10⁻⁴⁵, so 45 places reach the first digit of any `f32`
    /// and further places are noise. (Formatting itself panics past 65,535.)
    pub const MAX_PRECISION: usize = 45;

    fn new(state: &NumberInputState) -> Self {
        let default_theme = ThemeContext::current_theme();
        Self {
            state: state.clone(),
            min: f32::NEG_INFINITY,
            max: f32::INFINITY,
            step: 1.0,
            precision: None,
            disabled: false,
            focused: false,
            scroll_to_step: ScrollToStep::default(),
            drag_to_scrub: true,
            width: None,
            placeholder: String::new(),
            label: None,
            on_change: None,
            on_blur: None,
            validation_override: None,
            theme_data: None,
            widget_icons: default_theme.widget_icons(),
            key: None,
            size: None,
        }
    }

    /// Overrides the ambient [`ControlSize`] for this number input.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = Some(size);
        self
    }

    /// Sets the stable key for this widget.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the accessibility label announced to screen readers for this
    /// numeric input (and contextualizes its stepper buttons to
    /// `"Increase <label>"` / `"Decrease <label>"`).
    ///
    /// Attached directly to the `Role::TextField` view even when validation
    /// wraps the widget with an error drawer.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets the valid range `[min, max]`. Given backwards, the ends are
    /// swapped; a NaN end leaves that side unbounded.
    pub fn range(mut self, min: f32, max: f32) -> Self {
        let min = if min.is_nan() { f32::NEG_INFINITY } else { min };
        let max = if max.is_nan() { f32::INFINITY } else { max };
        (self.min, self.max) = if min <= max { (min, max) } else { (max, min) };
        self
    }

    /// Sets the increment/decrement step size (default: 1.0).
    pub fn step(mut self, step: f32) -> Self {
        self.step = step.abs().max(f32::EPSILON);
        self
    }

    /// Sets the number of decimal places displayed, at most
    /// [`MAX_PRECISION`](Self::MAX_PRECISION).
    ///
    /// When omitted, precision is inferred from [`step`](Self::step) (e.g.,
    /// `1.0` → `0`, `0.5` → `1`, `0.25` → `2`).
    pub fn precision(mut self, precision: usize) -> Self {
        self.precision = Some(precision.min(Self::MAX_PRECISION));
        self
    }

    /// Returns the effective decimal precision, either explicitly configured or
    /// inferred from [`step`](Self::step).
    pub fn effective_precision(&self) -> usize {
        self.precision.unwrap_or_else(|| infer_precision(self.step))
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

    /// Configures when wheel/trackpad scrolling steps the value by
    /// [`step`](Self::step). Modifier keys scale the effective step (Shift =
    /// ×10, Alt = ×0.1). Default: [`ScrollToStep::WhenFocused`].
    ///
    /// With [`ScrollToStep::WhenFocused`], unfocused fields let scroll events
    /// pass through to enclosing scroll containers while focused fields step
    /// on scroll. Use [`ScrollToStep::Always`] for dedicated non-scrolling
    /// palettes that want hover-scroll without clicking, or
    /// [`ScrollToStep::Off`] to disable scroll stepping entirely. When the
    /// value is saturated at [`min`](Self::range) or [`max`](Self::range), the
    /// scroll event propagates so a parent scroll view can still receive it.
    pub fn scroll_to_step(mut self, mode: ScrollToStep) -> Self {
        self.scroll_to_step = mode;
        self
    }

    /// Enables horizontal drag-to-scrub on the value area while the field is
    /// not in text-editing mode (default: `true`).
    ///
    /// Pressing and dragging horizontally past a small threshold scrubs the
    /// value continuously right (+) or left (-). Modifier keys scale the
    /// effective step (Shift = ×10, Alt = ×0.1), and Escape reverts to the
    /// pre-scrub value. Clicking without dragging enters text-editing mode,
    /// where dragging selects text as usual.
    pub fn drag_to_scrub(mut self, enabled: bool) -> Self {
        self.drag_to_scrub = enabled;
        self
    }

    /// Sets the widget width in logical pixels. If not set, uses a compact
    /// default width appropriate for numeric values.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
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

    /// Sets a callback invoked when the number input loses focus.
    pub fn on_blur<F: Fn() + 'static>(mut self, f: F) -> Self {
        self.on_blur = Some(Box::new(f));
        self
    }

    /// Sets the validation state shown on the input border and helper text below.
    pub fn validation(mut self, result: ValidationResult) -> Self {
        self.validation_override = Some(result);
        self
    }

    /// Applies theme styling.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.theme_data = Some(NumberInputThemeData::from_theme(theme));
        self.widget_icons = theme.widget_icons();
        self
    }

    /// Builds the number input into a [`View`].
    pub fn build(mut self) -> View {
        let td = self
            .theme_data
            .take()
            .unwrap_or_else(|| NumberInputThemeData::from_theme(&*ThemeContext::current_theme()));
        let precision = self.effective_precision();
        let state = self.state;
        let min = self.min;
        let max = self.max;
        let step = self.step;
        let disabled = self.disabled;
        let key = self.key.unwrap_or_else(|| {
            claim_scoped_key(&format!("number-input-{:?}", state.value.id()), None)
        });
        let placeholder = self.placeholder;

        let editing = state.editing.get();
        let _state_focused = state.focused.get();
        let _revision = state.revision.get(); // establish reactive tracking for edits
        let drag_to_scrub = self.drag_to_scrub;
        let scroll_mode = self.scroll_to_step;
        let builder_focused = self.focused;

        let current = state.value.get();
        let display_text = format_display_value(current, precision);

        let can_decrement = !disabled && current > min;
        let can_increment = !disabled && current < max;

        // --- Dimensions ---
        let density = td.density_scale;
        let size = self.size.unwrap_or_else(current_control_size);
        let resolved = td.sizes.get(size);
        let font = resolved.font;
        let height = resolved
            .metrics
            .resolve_row_height(td.height, font, density);
        let pad_h = resolved.metrics.resolve_padding(td.padding_h, 8.0, density);
        let stepper_col_w = match size {
            ControlSize::Regular => (td.stepper_width * 0.75 * density).round(),
            ControlSize::Small => (td.stepper_width * 0.65 * density).round(),
            ControlSize::Large => (td.stepper_width * 0.90 * density).round(),
        };
        let chevron_size = font.size;

        // --- Validation ---
        let has_validation = self.validation_override.is_some();
        let validation = self.validation_override.unwrap_or(ValidationResult::Valid);

        // --- Colors ---
        let bg = if disabled {
            td.background.with_alpha(td.background.alpha() * 0.5)
        } else {
            td.background
        };
        let border_color = validation_border_color(
            &validation,
            builder_focused,
            disabled,
            td.border_color,
            td.focus_border_color,
            td.error_color,
            td.warning_color,
        );
        let border_col = if disabled {
            border_color.with_alpha(border_color.alpha() * 0.5)
        } else {
            border_color
        };
        let text_col = if disabled {
            td.text_color.with_alpha(td.text_color.alpha() * 0.5)
        } else {
            td.text_color
        };

        let field_gloss = resolve_field_gloss(
            td.field_gloss.as_ref(),
            td.text_field_variant,
            density,
            disabled,
        );
        let corner_radius = td
            .control_shape
            .control_radius(height, td.corner_radius * density);

        // --- Outer container style ---
        let field_cursor = if disabled {
            CursorStyle::Default
        } else if editing || !drag_to_scrub {
            CursorStyle::Text
        } else {
            CursorStyle::EwResize
        };
        let default_width = stepper_col_w + 80.0 * density;
        let container_style = Style::new()
            .width(self.width.unwrap_or(default_width))
            .height(height)
            .row()
            .gap(Space::Px(0.0))
            .align(AlignItems::Center)
            .overflow(lumina::Overflow::Hidden)
            .cursor(field_cursor);

        let effective_border_width = if validation.is_error() {
            td.border_width.max(1.5)
        } else {
            td.border_width
        };

        let container_style = apply_text_field_variant(
            container_style,
            td.text_field_variant,
            bg,
            effective_border_width,
            border_col,
            corner_radius,
            field_gloss.as_ref(),
        );

        // --- Stepper chevrons (stacked vertically on trailing edge) ---
        let widget_icons = self.widget_icons;

        let inc_color = if can_increment {
            td.stepper_color
        } else {
            td.stepper_disabled_color
        };
        let dec_color = if can_decrement {
            td.stepper_color
        } else {
            td.stepper_disabled_color
        };

        let up_source = WidgetIcons::resolve(widget_icons, |i| i.chevron_up, '\u{25B4}');
        let down_source = WidgetIcons::resolve(widget_icons, |i| i.chevron_down, '\u{25BE}');

        let stepper_gloss = td.stepper_gloss.as_ref().map(|g| g.scaled(density));
        let stepper_pressed_gloss = td.stepper_pressed_gloss.as_ref().map(|g| g.scaled(density));
        let make_btn_style = |enabled: bool| {
            let mut s = Style::new()
                .flex_grow(1.0)
                .width_percent(100.0)
                .justify(JustifyContent::Center)
                .align(AlignItems::Center)
                .cursor(if enabled {
                    CursorStyle::Pointer
                } else {
                    CursorStyle::Default
                });
            if let Some(gloss) = &stepper_gloss {
                let g = if enabled {
                    gloss.clone()
                } else {
                    gloss.with_opacity(0.5)
                };
                s = g.apply(s);
            }
            s
        };

        let a11y_label = self.label.as_deref().filter(|s| !s.is_empty());
        let up_label = match a11y_label {
            Some(lbl) => format!("Increase {lbl}"),
            None => "Increase".to_owned(),
        };
        let down_label = match a11y_label {
            Some(lbl) => format!("Decrease {lbl}"),
            None => "Decrease".to_owned(),
        };

        // Up chevron (increment)
        let up_icon = icon(up_source)
            .size(chevron_size)
            .color(inc_color)
            .build()
            .with_style(|s| s.pointer_events(false));

        let mut up_btn = View::new()
            .child(up_icon)
            .style(make_btn_style(can_increment))
            .role(Role::Button)
            .label(up_label)
            .a11y_disabled(!can_increment);

        if can_increment {
            let hover_override = if stepper_gloss.is_some() {
                StyleOverride::new().brightness(0.06)
            } else {
                StyleOverride::new().background(td.stepper_hover_color.with_alpha(0.08))
            };
            up_btn = up_btn.hover_style(hover_override);
            if let Some(gloss) = &stepper_pressed_gloss {
                up_btn = up_btn.pressed_style(gloss.apply_override(StyleOverride::new()));
            }
        }

        // Down chevron (decrement)
        let down_icon = icon(down_source)
            .size(chevron_size)
            .color(dec_color)
            .build()
            .with_style(|s| s.pointer_events(false));

        let mut down_btn = View::new()
            .child(down_icon)
            .style(make_btn_style(can_decrement))
            .role(Role::Button)
            .label(down_label)
            .a11y_disabled(!can_decrement);

        if can_decrement {
            let hover_override = if stepper_gloss.is_some() {
                StyleOverride::new().brightness(0.06)
            } else {
                StyleOverride::new().background(td.stepper_hover_color.with_alpha(0.08))
            };
            down_btn = down_btn.hover_style(hover_override);
            if let Some(gloss) = &stepper_pressed_gloss {
                down_btn = down_btn.pressed_style(gloss.apply_override(StyleOverride::new()));
            }
        }

        // --- Value display / edit area ---
        // Left-aligned to match TextInput and Select (UX_PATTERNS §5).
        let value_area_style = Style::new()
            .flex_grow(1.0)
            .height_percent(100.0)
            .row()
            .justify(JustifyContent::Start)
            .align(AlignItems::Center)
            .padding_edges(
                Space::Px(0.0),
                Space::Px(4.0 * density),
                Space::Px(0.0),
                Space::Px(pad_h),
            )
            .overflow(lumina::Overflow::Hidden)
            .cursor(field_cursor)
            .pointer_events(false);

        let value_view = if editing {
            // --- Editing mode: declarative caret/selection via TextEditInfo ---
            let (edit_text, cursor_pos) = state
                .field
                .with_field_ref(|f| (f.display_text().to_string(), f.cursor()));
            let text_key = format!("{key}-text");
            let blink_ms = td.cursor_blink_ms;
            let cursor_color = td.cursor_color;
            let cursor_width = td.cursor_width;
            let selection_color = td.selection_color;
            let edit_style = value_area_style.text_color(text_col);
            let build_edit_view = {
                let field = state.field.clone();
                let text_key = text_key.clone();
                move || {
                    let cursor_visible = if !disabled {
                        if blink_ms > 0 {
                            super::text_edit_common::track_caret_blink();
                        }
                        field.cursor_visible(blink_ms)
                    } else {
                        false
                    };
                    let edit_info = if !disabled {
                        let selection = field.with_field_ref(|f| f.selection());
                        let caret_alpha = if cursor_visible { 1.0 } else { 0.0 };

                        Some(lumina::TextEditInfo {
                            caret: Some(lumina::CaretInfo {
                                byte_offset: cursor_pos,
                                color: cursor_color.with_alpha(cursor_color.alpha() * caret_alpha),
                                width: cursor_width,
                                corner_radius: cursor_width / 2.0,
                                height_padding: 2.0,
                            }),
                            selection: if selection.anchor != selection.active {
                                Some(lumina::SelectionInfo {
                                    anchor: selection.anchor,
                                    active: selection.active,
                                    color: selection_color,
                                })
                            } else {
                                None
                            },
                        })
                    } else {
                        None
                    };

                    View::new()
                        .key(text_key.clone())
                        .text(&edit_text)
                        .text_overflow(TextOverflow::Clip)
                        .typography(font)
                        .font_features(lumina::FontFeatures::new().tabular_figures())
                        .text_edit_info(edit_info)
                        .style(edit_style.clone())
                }
            };
            if !disabled && blink_ms > 0 {
                crate::component(text_key, build_edit_view)
            } else {
                build_edit_view()
            }
        } else if display_text.is_empty() || display_text == "NaN" {
            // --- Placeholder ---
            View::new()
                .text(if placeholder.is_empty() {
                    "0"
                } else {
                    &placeholder
                })
                .text_overflow(TextOverflow::Clip)
                .typography(font)
                .font_features(lumina::FontFeatures::new().tabular_figures())
                .style(value_area_style.text_color(td.placeholder_color))
        } else {
            // --- Static display ---
            View::new()
                .text(&display_text)
                .text_overflow(TextOverflow::Clip)
                .typography(font)
                .font_features(lumina::FontFeatures::new().tabular_figures())
                .style(value_area_style.text_color(text_col))
        };

        // --- Wire stepper events ---
        let on_change: Option<Rc<dyn Fn(f32)>> =
            self.on_change.map(|f| Rc::from(f) as Rc<dyn Fn(f32)>);

        if can_increment {
            up_btn = up_btn.on_click({
                let state = state.clone();
                let on_change = on_change.clone();
                move || {
                    let new = state.step_value(step, min, max, precision);
                    if let Some(ref cb) = on_change {
                        cb(new);
                    }
                }
            });
        }

        if can_decrement {
            down_btn = down_btn.on_click({
                let state = state.clone();
                let on_change = on_change.clone();
                move || {
                    let new = state.step_value(-step, min, max, precision);
                    if let Some(ref cb) = on_change {
                        cb(new);
                    }
                }
            });
        }

        // --- Stepper column ---
        let stepper_column = View::new()
            .style(
                Style::new()
                    .width(stepper_col_w)
                    .height_percent(100.0)
                    .flex_shrink(0.0)
                    .column()
                    .gap(Space::Px(0.0))
                    .align(AlignItems::Center)
                    .justify(JustifyContent::Center)
                    .overflow(lumina::Overflow::Hidden),
            )
            .children(vec![up_btn, down_btn]);

        // --- Focus indicator ---
        let (ring_color, focus_border_target) = validation_focus_colors(
            &validation,
            td.focus_ring_color,
            td.focus_border_color,
            td.error_color,
            td.warning_color,
        );
        let mut input_view = View::new()
            .style(container_style)
            .key(key.clone())
            .focusable(!disabled)
            .children(vec![value_view, stepper_column]);

        if !disabled {
            input_view = super::focus::focus_on_itself_with(
                input_view,
                td.focus_style,
                td.focus_ring_width,
                ring_color,
                0.0,
                Some(StyleOverride::new().border_color(focus_border_target)),
                builder_focused,
            );
        }

        // --- Event handlers ---
        if !disabled {
            if drag_to_scrub && !editing {
                input_view =
                    input_view.pressed_style(StyleOverride::new().cursor(CursorStyle::EwResize));
            }

            // Focus: track focus separately from editing so clicking or
            // Tabbing enables focused scroll-to-step and arrow keys without
            // interfering with horizontal drag-to-scrub.
            input_view = input_view.on_focus({
                let state = state.clone();
                move || {
                    state.focused.set(true);
                    state.field.focused_signal().set(true);
                    state.field.mark_focused();
                    EventResult::Propagate
                }
            });

            // Blur: clear focus, end any pending scrub, and commit edit
            let on_blur = self.on_blur;
            input_view = input_view.on_blur({
                let state = state.clone();
                let on_change = on_change.clone();
                move || {
                    state.focused.set(false);
                    state.field.focused_signal().set(false);
                    state.field.clear_pending_touch_tap();
                    state.field.clear_pointer_drag_mode();
                    state.field.dismiss_touch_selection();
                    state.scrub.set(ScrubPhase::Idle);
                    if state.editing.get_untracked()
                        && let Some(new) = state.commit_edit(min, max, precision)
                        && let Some(ref cb) = on_change
                    {
                        cb(new);
                    }
                    if let Some(ref cb) = on_blur {
                        cb();
                    }
                    EventResult::Propagate
                }
            });

            // Keyboard input
            input_view = input_view.on_key_down({
                let state = state.clone();
                let on_change = on_change.clone();
                move |event: &KeyEvent| {
                    match event {
                        KeyEvent::Char { ch, modifiers } => {
                            // Don't insert when Cmd/Ctrl is held (shortcuts)
                            if modifiers.meta || modifiers.ctrl {
                                return EventResult::Propagate;
                            }
                            if ch.is_control() {
                                return EventResult::Propagate;
                            }
                            // Filter to numeric characters
                            if !is_numeric_char(*ch) {
                                return EventResult::Consume;
                            }
                            // Enter edit mode if not already editing
                            if !state.editing.get_untracked() {
                                state.start_editing(precision);
                                // Clear the select-all so the typed char replaces
                                state.field.with_field(|f| {
                                    let len = f.text().len();
                                    f.set_selection(0, len);
                                    f.delete_selection();
                                });
                            }
                            state.field.dismiss_touch_selection();
                            state.field.with_field(|f| {
                                f.insert_char(*ch);
                            });
                            state.bump();
                            EventResult::Consume
                        }
                        KeyEvent::Down { key, modifiers } => {
                            // The coarse adjustment, which no text-editing
                            // action claims. Home and End are deliberately not
                            // here: focusing the field starts an edit, so they
                            // are the caret's for as long as keys reach it.
                            let page = ((max - min) * PAGE_STEP_FRACTION).max(step);
                            let delta = match key {
                                lumina::Key::PageUp => Some(page),
                                lumina::Key::PageDown => Some(-page),
                                _ => None,
                            };
                            if let Some(delta) = delta {
                                let new = state.step_value(delta, min, max, precision);
                                if let Some(ref cb) = on_change {
                                    cb(new);
                                }
                                return EventResult::Consume;
                            }
                            if let Some(action) = match_text_edit_action(
                                *key,
                                modifiers.shift,
                                modifiers.ctrl,
                                modifiers.alt,
                                modifiers.meta,
                            ) {
                                match action {
                                    // Enter commits
                                    TextEditAction::InsertNewline => {
                                        if state.editing.get_untracked()
                                            && let Some(new) =
                                                state.commit_edit(min, max, precision)
                                            && let Some(ref cb) = on_change
                                        {
                                            cb(new);
                                        }
                                        EventResult::Consume
                                    }
                                    // Up/Down: increment/decrement
                                    TextEditAction::Up => {
                                        let new = state.step_value(step, min, max, precision);
                                        if let Some(ref cb) = on_change {
                                            cb(new);
                                        }
                                        EventResult::Consume
                                    }
                                    TextEditAction::Down => {
                                        let new = state.step_value(-step, min, max, precision);
                                        if let Some(ref cb) = on_change {
                                            cb(new);
                                        }
                                        EventResult::Consume
                                    }
                                    // Tab — propagate for focus navigation
                                    TextEditAction::InsertTab => EventResult::Propagate,
                                    // All other text edit actions: forward to text field.
                                    // When focused but not yet editing (e.g. after Tab or
                                    // a scrub), cursor/selection/delete/clipboard actions
                                    // enter edit mode automatically, while Undo/Redo
                                    // propagate so app-level undo still works.
                                    _ => {
                                        if !state.editing.get_untracked()
                                            && should_start_editing_for(action)
                                        {
                                            state.start_editing(precision);
                                        }
                                        if state.editing.get_untracked() {
                                            state.field.dismiss_touch_selection();
                                            let handled = apply_edit_action(
                                                &state.field,
                                                action,
                                                EditMode::Numeric,
                                            );
                                            if handled {
                                                state.bump();
                                                EventResult::Consume
                                            } else {
                                                EventResult::Propagate
                                            }
                                        } else {
                                            EventResult::Propagate
                                        }
                                    }
                                }
                            } else if *key == lumina::Key::Escape {
                                // Escape cancels an active scrub first, then an
                                // in-progress text edit; with neither active it
                                // propagates so an enclosing dialog receives it.
                                let (was_scrub, reverted) = state.cancel_scrub();
                                if was_scrub {
                                    if let Some(val) = reverted
                                        && let Some(ref cb) = on_change
                                    {
                                        cb(val);
                                    }
                                    EventResult::Consume
                                } else if state.editing.get_untracked() {
                                    state.cancel_edit();
                                    EventResult::Consume
                                } else {
                                    EventResult::Propagate
                                }
                            } else if types_character(*key, modifiers) {
                                // Typing is the field's even when the character
                                // itself is filtered out.
                                EventResult::Consume
                            } else {
                                EventResult::Propagate
                            }
                        }
                        _ => EventResult::Propagate,
                    }
                }
            });

            input_view = input_view.on_command({
                let state = state.clone();
                move |cmd| {
                    let Some(action) =
                        crate::widgets::text_edit_common::command_to_edit_action(cmd)
                    else {
                        return EventResult::Propagate;
                    };
                    if !state.editing.get_untracked() && should_start_editing_for(action) {
                        state.start_editing(precision);
                    }
                    if state.editing.get_untracked() {
                        state.field.dismiss_touch_selection();
                        let handled = apply_edit_action(&state.field, action, EditMode::Numeric);
                        if handled {
                            state.bump();
                            EventResult::Consume
                        } else {
                            EventResult::Propagate
                        }
                    } else {
                        EventResult::Propagate
                    }
                }
            });

            // Committed text from platform text input (soft keyboards
            // deliver characters as IME commits, not key events). Filtered
            // through the same numeric gate as typed characters; preedit is
            // ignored — numbers don't compose.
            input_view = input_view.on_ime({
                let state = state.clone();
                let on_change = on_change.clone();
                move |event: &ImeEvent| {
                    match event {
                        ImeEvent::Commit(text) => {
                            let digits: String =
                                text.chars().filter(|ch| is_numeric_char(*ch)).collect();
                            if digits.is_empty() {
                                return EventResult::Consume;
                            }
                            if !state.editing.get_untracked() {
                                state.start_editing(precision);
                                // Replace the selected-all value, like the
                                // first typed character does.
                                state.field.with_field(|f| {
                                    let len = f.text().len();
                                    f.set_selection(0, len);
                                    f.delete_selection();
                                });
                            }
                            state.field.dismiss_touch_selection();
                            state.field.with_field(|f| {
                                for ch in digits.chars() {
                                    f.insert_char(ch);
                                }
                            });
                            state.bump();
                        }
                        // A platform edit, or a screen reader's SetValue,
                        // replaces the field's text outright — and nothing
                        // follows it, no Enter and no blur, so the number is
                        // committed here or never.
                        ImeEvent::ReplaceRange { text, .. } => {
                            let digits: String =
                                text.chars().filter(|ch| is_numeric_char(*ch)).collect();
                            if digits.is_empty() {
                                return EventResult::Consume;
                            }
                            if !state.editing.get_untracked() {
                                state.start_editing(precision);
                            }
                            state.field.set(&digits);
                            if let Some(new) = state.commit_edit(min, max, precision)
                                && let Some(ref cb) = on_change
                            {
                                cb(new);
                            }
                            state.bump();
                        }
                        ImeEvent::SetSelection { .. } => {
                            if !state.editing.get_untracked() {
                                state.start_editing(precision);
                            }
                            state.field.with_field(|f| {
                                f.handle_ime(event);
                            });
                            state.bump();
                        }
                        _ => {}
                    }
                    EventResult::Consume
                }
            });

            // Numeric keypad on platform keyboards.
            input_view = input_view.ime_content(ImeContentType::new(ImeContentKind::Number));

            // Pointer down: when drag-to-scrub is enabled and not yet editing,
            // arm a pending scrub (dragging scrubs; clicking without dragging
            // enters edit mode on release). When editing or drag-to-scrub is
            // disabled, position the caret directly.
            let text_key = format!("{}-text", key);
            let handle_style = td.touch_chrome.handles.style;
            let touch_cfg = TouchSelectionConfig {
                state: state.field.clone(),
                text_key: text_key.clone(),
                mask: None,
                password: false,
                numeric_filter: true,
                on_change: None,
                on_edit: Some({
                    let state = state.clone();
                    Rc::new(move || state.bump())
                }),
            };
            input_view = input_view.on_pointer_down({
                let state = state.clone();
                let text_key = text_key.clone();
                let touch_cfg = touch_cfg.clone();
                move |e: &PointerEvent| {
                    if e.button != 0 {
                        return EventResult::Propagate;
                    }
                    let was_focused = if e.pointer_type == PointerType::Touch {
                        state.field.focused_signal().get_untracked()
                    } else {
                        !state.field.take_just_focused()
                    };
                    if drag_to_scrub && !state.editing.get_untracked() {
                        state.begin_scrub_press(e.x);
                        return EventResult::ConsumeAndCapture;
                    }
                    if !state.editing.get_untracked() {
                        state.start_editing(precision);
                    }
                    if e.pointer_type == PointerType::Touch {
                        return handle_touch_down(&touch_cfg, e, handle_style, was_focused);
                    }
                    state.field.clear_pending_touch_tap();
                    state.field.clear_pointer_drag_mode();
                    state.field.dismiss_touch_selection();
                    let len = state.field.with_field_ref(|f| f.text().len());
                    let byte_idx = crate::text_hit_test(&text_key, e.x, e.y).unwrap_or(len);

                    crate::widgets::text_edit_common::apply_mouse_pointer_down(
                        &state.field,
                        byte_idx,
                        e.click_count,
                        e.modifiers.shift,
                        false,
                        false,
                    );
                    state.bump();
                    EventResult::ConsumeAndCapture
                }
            });

            // Long-press: enter edit mode if needed and engage touch selection
            input_view = input_view.on_long_press({
                let state = state.clone();
                let touch_cfg = touch_cfg.clone();
                move |e: &PointerEvent| {
                    if !state.editing.get_untracked() {
                        state.scrub.set(ScrubPhase::Idle);
                        state.start_editing(precision);
                        state.bump();
                    }
                    handle_touch_long_press(&touch_cfg, e, handle_style)
                }
            });

            // Pointer move: scrub value when dragging a non-editing field, or
            // extend text selection when editing.
            input_view = input_view.on_pointer_move({
                let state = state.clone();
                let text_key = text_key.clone();
                let on_change = on_change.clone();
                let touch_cfg = touch_cfg.clone();
                move |e: &PointerEvent| {
                    if e.pointer_type == PointerType::Touch && state.editing.get_untracked() {
                        return handle_touch_move(&touch_cfg, e);
                    }
                    if e.buttons_down & 1 != 0 {
                        if state.editing.get_untracked() {
                            let len = state.field.with_field_ref(|f| f.text().len());
                            let byte_idx = crate::text_hit_test(&text_key, e.x, e.y).unwrap_or(len);
                            crate::widgets::text_edit_common::apply_mouse_pointer_move(
                                &state.field,
                                byte_idx,
                                false,
                                false,
                            );
                            state.bump();
                        } else if drag_to_scrub
                            && let Some(new) = state.apply_scrub_move(
                                e.x,
                                e.modifiers,
                                step,
                                min,
                                max,
                                precision,
                                SCRUB_THRESHOLD,
                                SCRUB_PIXELS_PER_STEP,
                            )
                            && let Some(ref cb) = on_change
                        {
                            cb(new);
                        }
                    }
                    EventResult::Consume
                }
            });

            // Pointer up: finish scrub or promote a non-drag click to editing,
            // and release capture.
            input_view = input_view.on_pointer_up({
                let state = state.clone();
                let touch_cfg = touch_cfg.clone();
                move |e: &PointerEvent| {
                    if e.pointer_type == PointerType::Touch && state.editing.get_untracked() {
                        return handle_touch_up(&touch_cfg);
                    }
                    state.field.clear_pointer_drag_mode();
                    if state.end_scrub_press() && !state.editing.get_untracked() {
                        state.start_editing(precision);
                        state.bump();
                    }
                    EventResult::Release
                }
            });

            // Deferred single touch tap: commits caret placement only when the
            // touch lifted as a tap rather than a swipe-scroll or long-press.
            input_view = input_view.on_click({
                let touch_cfg = touch_cfg.clone();
                move || handle_touch_click(&touch_cfg, handle_style)
            });

            // Touch selection handles, magnifier loupe, and edit toolbar overlays
            for overlay_carrier in build_touch_selection_overlays(&key, touch_cfg, &td.touch_chrome)
            {
                input_view = input_view.child(overlay_carrier);
            }

            // Scroll-to-step: in `WhenFocused` mode (default), unfocused fields
            // propagate so enclosing scroll views keep scrolling; focused
            // fields step the value. In `Always` mode, hovering alone activates
            // scroll stepping.
            if scroll_mode != ScrollToStep::Off {
                input_view = input_view.on_scroll({
                    let state = state.clone();
                    let on_change = on_change.clone();
                    move |event: &ScrollEvent| {
                        if scroll_mode == ScrollToStep::WhenFocused
                            && !(builder_focused
                                || state.focused.get_untracked()
                                || state.editing.get_untracked())
                        {
                            return EventResult::Propagate;
                        }
                        if state.is_scrubbing() {
                            return EventResult::Consume;
                        }
                        let (result, new_value) = state.apply_scroll(
                            event,
                            step,
                            min,
                            max,
                            precision,
                            SCROLL_PIXELS_PER_STEP,
                        );
                        if let Some(new) = new_value
                            && let Some(ref cb) = on_change
                        {
                            cb(new);
                        }
                        result
                    }
                });
            }
        }

        {
            // A spin button reads twice over: the text it holds, and the
            // number that text means within its range.
            input_view = input_view
                .role(Role::TextField)
                .a11y_value(&display_text)
                .a11y_number(current as f64, self.min as f64..=self.max as f64)
                .a11y_disabled(disabled);
            if let Some(lbl) = a11y_label {
                input_view = input_view.label(lbl);
            }
            if let Some(msg) = validation.message() {
                input_view = input_view.a11y_description(msg);
            }
        }

        if has_validation {
            let drawer = crate::widgets::validation::validation_message_drawer(
                &format!("{key}::validation"),
                &validation,
                td.error_color,
                td.warning_color,
                td.error_font,
            );
            View::new()
                .style(Style::new().column().gap(Space::Px(0.0)))
                .children(vec![input_view, drawer])
        } else {
            input_view
        }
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

/// Pixels of trackpad scroll per integer step. A moderate two-finger flick
/// (~150 px) yields ~3 steps; a deliberate single push (~50 px) yields ~1.
/// Mouse-wheel events bypass this constant (one detent = one step via
/// `signum`).
const SCROLL_PIXELS_PER_STEP: f32 = 50.0;

/// Horizontal drag distance (in logical pixels) required to distinguish a
/// drag-to-scrub gesture from a click-to-edit press.
const SCRUB_THRESHOLD: f32 = 4.0;

/// Horizontal drag distance (in logical pixels) per integer step while
/// scrubbing. At 4 px/step, a comfortable 200 px sweep covers 50 steps.
const SCRUB_PIXELS_PER_STEP: f32 = 4.0;

/// How far the page keys move the value: a tenth of the range, never less
/// than one step.
const PAGE_STEP_FRACTION: f32 = 0.1;

/// Step multiplier from Shift (×10) / Alt (×0.1) modifiers, shared between
/// scroll-to-step and horizontal drag-to-scrub.
fn step_modifier_multiplier(modifiers: lumina::Modifiers) -> f32 {
    match (modifiers.shift, modifiers.alt) {
        (true, false) => 10.0,
        (false, true) => 0.1,
        _ => 1.0,
    }
}

/// Whether a [`TextEditAction`] arriving while focused (but not yet in edit
/// mode) should enter text-editing mode before applying.
///
/// Undo and Redo return `false` so app-level undo still receives Cmd/Ctrl+Z
/// after scrubbing or Tab-focusing a field.
fn should_start_editing_for(action: TextEditAction) -> bool {
    if matches!(
        action,
        TextEditAction::Copy | TextEditAction::Cut | TextEditAction::Paste
    ) {
        return cfg!(all(
            feature = "clipboard",
            not(any(
                target_arch = "wasm32",
                target_os = "android",
                target_os = "ios"
            ))
        ));
    }
    !matches!(
        action,
        TextEditAction::Undo
            | TextEditAction::Redo
            | TextEditAction::InsertNewline
            | TextEditAction::InsertTab
            | TextEditAction::Up
            | TextEditAction::Down
            | TextEditAction::SelectUp
            | TextEditAction::SelectDown
    )
}

/// Infer sensible decimal places from a positive step size (`1.0` → 0,
/// `0.5` → 1, `0.25` → 2, non-terminating steps fall back to 2).
fn infer_precision(step: f32) -> usize {
    if !step.is_finite() || step <= 0.0 {
        return 2;
    }
    for places in 0..=6 {
        let scaled = step * 10_f32.powi(places as i32);
        if (scaled - scaled.round()).abs() <= 1e-4 {
            return places;
        }
    }
    2
}

/// Format a float value with the given decimal precision (plain ASCII).
fn format_value(value: f32, precision: usize) -> String {
    if value.is_nan() {
        return String::new();
    }
    format!("{:.prec$}", value, prec = precision)
}

/// Format a float value for non-editing display. When the `i18n` feature is
/// enabled and an ambient locale is active, formats with locale grouping and
/// decimal separators (subscribing the current reactive scope to locale changes).
fn format_display_value(value: f32, precision: usize) -> String {
    if value.is_nan() {
        return String::new();
    }
    #[cfg(feature = "i18n")]
    if let Some(locale) = crate::i18n::active_locale_opt() {
        let fmt = crate::i18n::formatter_for_locale(&locale);
        return fmt.format_number(
            f64::from(value),
            crate::i18n::NumberOptions::new()
                .fixed_fraction_digits(precision.min(u8::MAX as usize) as u8)
                .grouping(crate::i18n::GroupingStrategy::Auto),
        );
    }
    format_value(value, precision)
}

/// Format a float value for keyboard editing (uses the active locale's decimal
/// separator without grouping separators so caret editing stays clean).
fn format_edit_value(value: f32, precision: usize) -> String {
    if value.is_nan() {
        return String::new();
    }
    #[cfg(feature = "i18n")]
    if let Some(locale) = crate::i18n::active_locale_opt() {
        let fmt = crate::i18n::formatter_for_locale(&locale);
        return fmt.format_number(
            f64::from(value),
            crate::i18n::NumberOptions::new()
                .fixed_fraction_digits(precision.min(u8::MAX as usize) as u8)
                .grouping(crate::i18n::GroupingStrategy::Never),
        );
    }
    format_value(value, precision)
}

/// Parses an edited numeric string, honoring the active locale's decimal and
/// grouping separators when `i18n` is enabled and an ambient locale is active.
fn parse_edit_value(text: &str) -> Option<f32> {
    #[cfg(feature = "i18n")]
    if let Some(locale) = crate::i18n::active_locale_opt() {
        let fmt = crate::i18n::formatter_for_locale(&locale);
        return fmt.parse_number(text).map(|v| v as f32);
    }
    text.trim().parse::<f32>().ok()
}

/// Round a value to a given number of decimal places.
fn round_to_precision(value: f32, precision: usize) -> f32 {
    let scaled = value * 10_f32.powi(precision as i32);
    // Scaled past f32's range, the value has no digit at that place to round.
    if !scaled.is_finite() {
        return value;
    }
    scaled.round() / 10_f32.powi(precision as i32)
}

/// Returns true if the character is valid in a numeric input.
fn is_numeric_char(ch: char) -> bool {
    let basic = ch.is_ascii_digit() || ch == '.' || ch == '-';
    #[cfg(feature = "i18n")]
    {
        basic
            || matches!(
                ch,
                ',' | '+'
                    | '\u{2212}'
                    | '\u{066B}'
                    | '\u{066C}'
                    | '\u{00A0}'
                    | '\u{202F}'
                    | '\''
                    | '\u{0660}'..='\u{0669}'
                    | '\u{06F0}'..='\u{06F9}'
                    | '\u{0966}'..='\u{096F}'
                    | '\u{0E50}'..='\u{0E59}'
                    | '\u{FF10}'..='\u{FF19}'
            )
    }
    #[cfg(not(feature = "i18n"))]
    {
        basic
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a number input widget bound to a [`NumberInputState`].
///
/// The widget displays the current value with +/- stepper buttons and
/// supports full keyboard editing: click or focus to type a value,
/// Up/Down arrows to increment/decrement, Enter to commit, Escape to cancel.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::number_input;
/// use lumina_ui::NumberInputState;
///
/// let count = NumberInputState::new(0.0);
///
/// let view = number_input(&count)
///     .key("count")
///     .range(0.0, 10.0)
///     .step(1.0)
///     .precision(0)
///     .build();
/// ```
pub fn number_input(state: &NumberInputState) -> NumberInput {
    NumberInput::new(state)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    /// The steppers sit inside the field, whose press starts editing and
    /// captures the pointer. A stepper claims its own press first: it steps
    /// the value and editing never starts.
    #[test]
    fn a_stepper_click_steps_without_starting_an_edit() {
        use crate::widgets::pointer_test_support::{click_center, laid_out};

        let state = NumberInputState::new(5.0);
        let view = number_input(&state).key("n").range(0.0, 10.0).build();
        let mut tree = laid_out(view, 240.0, 60.0);
        let mut steppers = Vec::new();
        tree.for_each_view(|v| {
            if v.a11y().role == Role::Button && v.handlers().is_some_and(|h| h.on_click.is_some()) {
                steppers.push(v.id());
            }
        });
        let up = steppers
            .iter()
            .copied()
            .min_by(|a, b| {
                let ay = tree.get_bounds(*a).map_or(f32::MAX, |r| r.y);
                let by = tree.get_bounds(*b).map_or(f32::MAX, |r| r.y);
                ay.total_cmp(&by)
            })
            .expect("an increment stepper");

        click_center(&mut tree, up);

        assert!(state.get_untracked() > 5.0);
        assert!(!state.is_editing());
    }

    #[test]
    fn creates_view() {
        let state = NumberInputState::new(5.0);
        let view = number_input(&state).key("test").build();
        let _ = view.id();
    }

    #[test]
    fn default_values() {
        let state = NumberInputState::new(0.0);
        let ni = number_input(&state);
        assert_eq!(ni.step, 1.0);
        assert_eq!(ni.effective_precision(), 0);
        assert_eq!(ni.min, f32::NEG_INFINITY);
        assert_eq!(ni.max, f32::INFINITY);
    }

    #[test]
    fn precision_inferred_from_step() {
        let state = NumberInputState::new(0.0);
        assert_eq!(number_input(&state).step(1.0).effective_precision(), 0);
        assert_eq!(number_input(&state).step(5.0).effective_precision(), 0);
        assert_eq!(number_input(&state).step(0.5).effective_precision(), 1);
        assert_eq!(number_input(&state).step(0.1).effective_precision(), 1);
        assert_eq!(number_input(&state).step(0.25).effective_precision(), 2);
        assert_eq!(number_input(&state).step(0.05).effective_precision(), 2);
        assert_eq!(number_input(&state).step(0.125).effective_precision(), 3);
        // Explicit precision overrides inference.
        assert_eq!(
            number_input(&state)
                .step(1.0)
                .precision(2)
                .effective_precision(),
            2
        );
    }

    #[test]
    fn range_setting() {
        let state = NumberInputState::new(5.0);
        let ni = number_input(&state).range(0.0, 100.0);
        assert_eq!(ni.min, 0.0);
        assert_eq!(ni.max, 100.0);
    }

    #[test]
    fn step_setting() {
        let state = NumberInputState::new(0.0);
        let ni = number_input(&state).step(0.5);
        assert!((ni.step - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn step_never_zero() {
        let state = NumberInputState::new(0.0);
        let ni = number_input(&state).step(0.0);
        assert!(ni.step > 0.0);
    }

    #[test]
    fn precision_setting() {
        let state = NumberInputState::new(0.0);
        let ni = number_input(&state).precision(3);
        assert_eq!(ni.effective_precision(), 3);
    }

    #[test]
    fn precision_past_the_most_an_f32_has_is_held_to_it() {
        let state = NumberInputState::new(1.5);
        // Past 65,535 places `format!` panics.
        let ni = number_input(&state).precision(70_000);
        assert_eq!(ni.effective_precision(), NumberInput::MAX_PRECISION);
        let _ = ni.build();
    }

    #[test]
    fn rounding_to_more_places_than_an_f32_holds_keeps_the_value() {
        for value in [1.5, -250.25, 1.0e30, 1.0e-40] {
            assert_eq!(round_to_precision(value, NumberInput::MAX_PRECISION), value);
        }
    }

    #[test]
    fn a_range_given_backwards_is_swapped() {
        let state = NumberInputState::new(5.0);
        let ni = number_input(&state).range(100.0, 0.0);
        assert_eq!((ni.min, ni.max), (0.0, 100.0));
        // `f32::clamp` panics on a reversed range.
        state.start_editing(0);
        state.field.set("200");
        assert_eq!(state.commit_edit(ni.min, ni.max, 0), Some(100.0));
    }

    #[test]
    fn a_nan_end_leaves_that_side_of_the_range_unbounded() {
        let state = NumberInputState::new(5.0);
        let ni = number_input(&state).range(f32::NAN, 10.0);
        assert_eq!((ni.min, ni.max), (f32::NEG_INFINITY, 10.0));
    }

    #[test]
    fn a_number_too_long_for_an_f32_clamps_to_a_finite_range() {
        let state = NumberInputState::new(5.0);
        state.start_editing(0);
        state.field.set(&"9".repeat(40));
        assert_eq!(state.commit_edit(0.0, 100.0, 0), Some(100.0));
    }

    #[test]
    fn a_number_too_long_for_an_f32_is_dropped_without_a_range() {
        let state = NumberInputState::new(5.0);
        state.start_editing(0);
        state.field.set(&"9".repeat(40));
        assert_eq!(state.commit_edit(f32::NEG_INFINITY, f32::INFINITY, 0), None);
        assert_eq!(state.get(), 5.0);
    }

    #[test]
    fn format_value_integer() {
        assert_eq!(format_value(5.0, 0), "5");
    }

    #[test]
    fn format_value_decimal() {
        assert_eq!(format_value(1.23456, 2), "1.23");
    }

    #[test]
    fn format_value_nan() {
        assert_eq!(format_value(f32::NAN, 2), "");
    }

    #[test]
    fn round_to_precision_works() {
        let v = round_to_precision(1.23456, 2);
        assert!((v - 1.23).abs() < f32::EPSILON);
    }

    #[test]
    fn round_to_precision_zero() {
        let v = round_to_precision(3.7, 0);
        assert!((v - 4.0).abs() < f32::EPSILON);
    }

    #[test]
    fn disabled_state() {
        let state = NumberInputState::new(5.0);
        let _view = number_input(&state).key("test").disabled(true).build();
    }

    #[test]
    fn dark_theme() {
        let state = NumberInputState::new(5.0);
        let _view = crate::theme::with_dark_theme(|| number_input(&state).key("test").build());
    }

    #[test]
    fn into_view_conversion() {
        let state = NumberInputState::new(5.0);
        let _view: View = number_input(&state).key("test").into();
    }

    #[test]
    fn at_min_boundary() {
        let state = NumberInputState::new(0.0);
        let _view = number_input(&state).key("test").range(0.0, 10.0).build();
    }

    #[test]
    fn at_max_boundary() {
        let state = NumberInputState::new(10.0);
        let _view = number_input(&state).key("test").range(0.0, 10.0).build();
    }

    #[test]
    fn state_get_set() {
        let state = NumberInputState::new(5.0);
        assert!((state.get() - 5.0).abs() < f32::EPSILON);
        state.set(10.0);
        assert!((state.get() - 10.0).abs() < f32::EPSILON);
    }

    #[test]
    fn start_and_commit_edit() {
        let state = NumberInputState::new(5.0);
        state.start_editing(2);
        assert!(state.is_editing());
        // The text field should contain "5.00"
        assert_eq!(state.field.get(), "5.00");
        // Commit
        let result = state.commit_edit(0.0, 100.0, 2);
        assert!(!state.is_editing());
        assert_eq!(result, Some(5.0));
    }

    #[test]
    fn cancel_edit_reverts() {
        let state = NumberInputState::new(5.0);
        state.start_editing(1);
        // Simulate typing a new value
        state.field.set("99.0");
        state.cancel_edit();
        assert!(!state.is_editing());
        assert!((state.get() - 5.0).abs() < f32::EPSILON);
    }

    #[test]
    fn commit_clamps_to_range() {
        let state = NumberInputState::new(5.0);
        state.start_editing(0);
        state.field.set("200");
        let result = state.commit_edit(0.0, 100.0, 0);
        assert_eq!(result, Some(100.0));
        assert!((state.get() - 100.0).abs() < f32::EPSILON);
    }

    #[test]
    fn commit_invalid_text_returns_none() {
        let state = NumberInputState::new(5.0);
        state.start_editing(2);
        state.field.set("abc");
        let result = state.commit_edit(0.0, 100.0, 2);
        assert_eq!(result, None);
    }

    #[test]
    fn step_value_increments() {
        let state = NumberInputState::new(5.0);
        let new = state.step_value(1.0, 0.0, 100.0, 0);
        assert!((new - 6.0).abs() < f32::EPSILON);
        assert!((state.get() - 6.0).abs() < f32::EPSILON);
    }

    #[test]
    fn step_value_clamps() {
        let state = NumberInputState::new(100.0);
        let new = state.step_value(1.0, 0.0, 100.0, 0);
        assert!((new - 100.0).abs() < f32::EPSILON);
    }

    #[test]
    fn step_value_updates_edit_text() {
        let state = NumberInputState::new(5.0);
        state.start_editing(0);
        state.step_value(1.0, 0.0, 100.0, 0);
        assert_eq!(state.field.get(), "6");
    }

    #[test]
    fn is_numeric_char_valid() {
        assert!(is_numeric_char('0'));
        assert!(is_numeric_char('9'));
        assert!(is_numeric_char('.'));
        assert!(is_numeric_char('-'));
        assert!(!is_numeric_char('a'));
        assert!(!is_numeric_char(' '));
    }

    // =========================================================================
    // Scroll-to-step
    // =========================================================================

    use lumina::Modifiers;

    /// Mouse-wheel event: one detent in the given direction (positive delta_y
    /// = scroll up = increment value, per `ScrollEvent::scroll_up_amount`).
    /// Mirrors winit
    /// `LineDelta` after Lumina's pixels-per-line normalization (~36–60 px on
    /// real platforms; magnitude doesn't matter for wheel — only sign).
    fn wheel(delta_y: f32) -> ScrollEvent {
        ScrollEvent::new(0.0, 0.0, 0.0, delta_y)
    }

    /// Trackpad pixel-delta event. `precise = true`, phase Moved by default.
    fn trackpad(delta_y: f32) -> ScrollEvent {
        ScrollEvent::new(0.0, 0.0, 0.0, delta_y)
            .with_precise(true)
            .with_phase(ScrollPhase::Moved)
    }

    /// Asserts a float matches expected within a small epsilon. Step
    /// arithmetic accumulates rounding error, so a strict equality test
    /// would be brittle.
    fn approx(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-4,
            "expected {expected}, got {actual}",
        );
    }

    #[test]
    fn scroll_wheel_up_increments() {
        let state = NumberInputState::new(5.0);
        // Positive delta_y = "scroll up" = increment.
        let (result, new) = state.apply_scroll(&wheel(36.0), 1.0, 0.0, 10.0, 0, 50.0);
        assert_eq!(result, EventResult::Consume);
        approx(new.unwrap(), 6.0);
        approx(state.get(), 6.0);
    }

    #[test]
    fn scroll_wheel_down_decrements() {
        let state = NumberInputState::new(5.0);
        let (result, new) = state.apply_scroll(&wheel(-36.0), 1.0, 0.0, 10.0, 0, 50.0);
        assert_eq!(result, EventResult::Consume);
        approx(new.unwrap(), 4.0);
        approx(state.get(), 4.0);
    }

    #[test]
    fn scroll_trackpad_accumulates() {
        // pixels_per_step = 50, step = 1.0, ten small deltas of +5.0 px each.
        // Total = +50 px = +1 step. The tenth event should commit; earlier
        // events should not.
        let state = NumberInputState::new(0.0);
        for i in 1..=9 {
            let (result, new) = state.apply_scroll(&trackpad(5.0), 1.0, 0.0, 100.0, 0, 50.0);
            assert_eq!(result, EventResult::Consume);
            assert!(new.is_none(), "step fired prematurely at iteration {i}");
            approx(state.get(), 0.0);
        }
        let (_, new) = state.apply_scroll(&trackpad(5.0), 1.0, 0.0, 100.0, 0, 50.0);
        approx(new.unwrap(), 1.0);
        approx(state.get(), 1.0);
    }

    #[test]
    fn scroll_accumulator_resets_on_phase_ended() {
        let state = NumberInputState::new(0.0);
        // Build up 0.5 step of accumulation.
        let _ = state.apply_scroll(&trackpad(25.0), 1.0, 0.0, 100.0, 0, 50.0);
        approx(state.get(), 0.0);
        // Gesture ends — accumulator should reset.
        let ended = trackpad(0.0).with_phase(ScrollPhase::Ended);
        let (result, _) = state.apply_scroll(&ended, 1.0, 0.0, 100.0, 0, 50.0);
        assert_eq!(result, EventResult::Consume);
        // Next gesture starts fresh: a single +25 should NOT step (would have
        // before reset, when combined with the leftover 0.5).
        let (_, new) = state.apply_scroll(&trackpad(25.0), 1.0, 0.0, 100.0, 0, 50.0);
        assert!(new.is_none(), "accumulator leaked across gestures");
        approx(state.get(), 0.0);
    }

    #[test]
    fn scroll_started_phase_resets_and_processes_delta() {
        let state = NumberInputState::new(0.0);
        // Pre-poison the accumulator.
        let _ = state.apply_scroll(&trackpad(40.0), 1.0, 0.0, 100.0, 0, 50.0);
        // A new gesture begins with phase Started carrying a full-step delta.
        // The reset wipes the residual, but the event's own delta is processed
        // in the same call.
        let started = trackpad(50.0).with_phase(ScrollPhase::Started);
        let (_, new) = state.apply_scroll(&started, 1.0, 0.0, 100.0, 0, 50.0);
        approx(new.unwrap(), 1.0);
    }

    #[test]
    fn scroll_shift_multiplies_by_ten() {
        let state = NumberInputState::new(0.0);
        let event = wheel(36.0).with_modifiers(Modifiers::shift());
        let (_, new) = state.apply_scroll(&event, 1.0, 0.0, 100.0, 0, 50.0);
        approx(new.unwrap(), 10.0);
    }

    #[test]
    fn scroll_alt_multiplies_by_one_tenth() {
        // With step=1.0 and Alt active, each detent contributes 0.1 step.
        // After 10 detents, value should rise by exactly 1.0.
        let state = NumberInputState::new(0.0);
        for _ in 0..9 {
            let event = wheel(36.0).with_modifiers(Modifiers::alt());
            let (_, new) = state.apply_scroll(&event, 1.0, 0.0, 100.0, 1, 50.0);
            assert!(new.is_none());
        }
        let event = wheel(36.0).with_modifiers(Modifiers::alt());
        let (_, new) = state.apply_scroll(&event, 1.0, 0.0, 100.0, 1, 50.0);
        approx(new.unwrap(), 1.0);
    }

    #[test]
    fn scroll_meta_propagates() {
        let state = NumberInputState::new(5.0);
        let event = wheel(36.0).with_modifiers(Modifiers::meta());
        let (result, new) = state.apply_scroll(&event, 1.0, 0.0, 10.0, 0, 50.0);
        assert_eq!(result, EventResult::Propagate);
        assert!(new.is_none());
        approx(state.get(), 5.0);
    }

    #[test]
    fn scroll_ctrl_propagates() {
        let state = NumberInputState::new(5.0);
        let event = wheel(36.0).with_modifiers(Modifiers::ctrl());
        let (result, _) = state.apply_scroll(&event, 1.0, 0.0, 10.0, 0, 50.0);
        assert_eq!(result, EventResult::Propagate);
        approx(state.get(), 5.0);
    }

    #[test]
    fn scroll_saturates_at_max_then_propagates() {
        let state = NumberInputState::new(10.0);
        let (result, new) = state.apply_scroll(&wheel(36.0), 1.0, 0.0, 10.0, 0, 50.0);
        assert_eq!(result, EventResult::Propagate);
        assert!(new.is_none());
        approx(state.get(), 10.0);
        // Reverse direction still works.
        let (result, new) = state.apply_scroll(&wheel(-36.0), 1.0, 0.0, 10.0, 0, 50.0);
        assert_eq!(result, EventResult::Consume);
        approx(new.unwrap(), 9.0);
    }

    #[test]
    fn scroll_saturates_at_min_then_propagates() {
        let state = NumberInputState::new(0.0);
        let (result, _) = state.apply_scroll(&wheel(-36.0), 1.0, 0.0, 10.0, 0, 50.0);
        assert_eq!(result, EventResult::Propagate);
        approx(state.get(), 0.0);
    }

    #[test]
    fn scroll_clamps_at_range_edges() {
        let state = NumberInputState::new(9.0);
        // Shift × step = 10 steps in one event, but range only allows +1.
        let event = wheel(36.0).with_modifiers(Modifiers::shift());
        let (_, new) = state.apply_scroll(&event, 1.0, 0.0, 10.0, 0, 50.0);
        approx(new.unwrap(), 10.0);
        approx(state.get(), 10.0);
    }

    #[test]
    fn scroll_respects_precision() {
        let state = NumberInputState::new(0.0);
        // step = 0.05, precision = 2. One detent = one step.
        let (_, new) = state.apply_scroll(&wheel(36.0), 0.05, 0.0, 1.0, 2, 50.0);
        approx(new.unwrap(), 0.05);
        // Verify rounding to 2 decimal places — no f32 long-tail.
        assert_eq!(format_value(state.get(), 2), "0.05");
    }

    #[test]
    fn scroll_during_editing_syncs_text_field() {
        let state = NumberInputState::new(5.0);
        state.start_editing(0);
        assert_eq!(state.field.get(), "5");
        let (_, _) = state.apply_scroll(&wheel(36.0), 1.0, 0.0, 100.0, 0, 50.0);
        assert_eq!(state.field.get(), "6");
        assert!(state.is_editing());
    }

    #[test]
    fn scroll_no_change_returns_none_for_on_change() {
        // Sub-step trackpad event: accumulator builds but no whole step yet.
        // The handler should still consume the event (it's "ours"), but
        // not surface a new value to the caller.
        let state = NumberInputState::new(5.0);
        let (result, new) = state.apply_scroll(&trackpad(10.0), 1.0, 0.0, 100.0, 0, 50.0);
        assert_eq!(result, EventResult::Consume);
        assert!(new.is_none());
        approx(state.get(), 5.0);
    }

    #[test]
    fn scroll_to_step_default_is_when_focused() {
        let state = NumberInputState::new(0.0);
        let ni = number_input(&state);
        assert_eq!(ni.scroll_to_step, ScrollToStep::WhenFocused);
        assert!(ni.drag_to_scrub);
    }

    #[test]
    fn scroll_to_step_builder_sets_mode() {
        let state = NumberInputState::new(0.0);
        assert_eq!(
            number_input(&state)
                .scroll_to_step(ScrollToStep::Always)
                .scroll_to_step,
            ScrollToStep::Always
        );
        assert_eq!(
            number_input(&state)
                .scroll_to_step(ScrollToStep::Off)
                .scroll_to_step,
            ScrollToStep::Off
        );
        assert!(!number_input(&state).drag_to_scrub(false).drag_to_scrub);
    }

    #[test]
    fn scroll_when_focused_propagates_until_focused() {
        use crate::widgets::pointer_test_support::laid_out;

        let state = NumberInputState::new(5.0);
        let view = number_input(&state)
            .key("n")
            .range(0.0, 100.0)
            .step(1.0)
            .build();
        let mut tree = laid_out(view, 240.0, 60.0);
        let mut ctx = lumina::InteractionContext::new();
        let id = tree.find_view_by_key("n").expect("number input view");
        let bounds = tree.get_bounds(id).expect("bounds");
        let (x, y) = (bounds.x + 12.0, bounds.y + bounds.height / 2.0);

        // Unfocused: scroll passes through without stepping.
        let consumed = tree.handle_scroll_event(&mut ctx, ScrollEvent::new(x, y, 0.0, 36.0));
        assert!(!consumed);
        approx(state.get_untracked(), 5.0);

        // Focus via Tab: scroll now steps and consumes.
        tree.handle_key_event(
            &mut ctx,
            KeyEvent::down(lumina::Key::Tab, Modifiers::none()),
        );
        assert!(state.is_focused());
        let consumed = tree.handle_scroll_event(&mut ctx, ScrollEvent::new(x, y, 0.0, 36.0));
        assert!(consumed);
        approx(state.get_untracked(), 6.0);
    }

    #[test]
    fn scroll_always_steps_while_unfocused() {
        use crate::widgets::pointer_test_support::laid_out;

        let state = NumberInputState::new(5.0);
        let view = number_input(&state)
            .key("n")
            .range(0.0, 100.0)
            .step(1.0)
            .scroll_to_step(ScrollToStep::Always)
            .build();
        let mut tree = laid_out(view, 240.0, 60.0);
        let mut ctx = lumina::InteractionContext::new();
        let id = tree.find_view_by_key("n").expect("number input view");
        let bounds = tree.get_bounds(id).expect("bounds");
        let (x, y) = (bounds.x + 12.0, bounds.y + bounds.height / 2.0);

        let consumed = tree.handle_scroll_event(&mut ctx, ScrollEvent::new(x, y, 0.0, 36.0));
        assert!(consumed);
        approx(state.get_untracked(), 6.0);
    }

    #[test]
    fn scroll_off_never_consumes_even_when_focused() {
        use crate::widgets::pointer_test_support::laid_out;

        let state = NumberInputState::new(5.0);
        let view = number_input(&state)
            .key("n")
            .range(0.0, 100.0)
            .step(1.0)
            .scroll_to_step(ScrollToStep::Off)
            .build();
        let mut tree = laid_out(view, 240.0, 60.0);
        let mut ctx = lumina::InteractionContext::new();
        tree.handle_key_event(
            &mut ctx,
            KeyEvent::down(lumina::Key::Tab, Modifiers::none()),
        );
        let id = tree.find_view_by_key("n").expect("number input view");
        let bounds = tree.get_bounds(id).expect("bounds");
        let (x, y) = (bounds.x + 12.0, bounds.y + bounds.height / 2.0);

        let consumed = tree.handle_scroll_event(&mut ctx, ScrollEvent::new(x, y, 0.0, 36.0));
        assert!(!consumed);
        approx(state.get_untracked(), 5.0);
    }

    // =========================================================================
    // Horizontal drag-to-scrub
    // =========================================================================

    #[test]
    fn scrub_click_below_threshold_enters_edit_mode() {
        use crate::widgets::pointer_test_support::{laid_out, press, release};

        let state = NumberInputState::new(10.0);
        let view = number_input(&state)
            .key("n")
            .range(0.0, 100.0)
            .step(1.0)
            .build();
        let mut tree = laid_out(view, 240.0, 60.0);
        let id = tree.find_view_by_key("n").expect("number input view");
        let bounds = tree.get_bounds(id).expect("bounds");
        let (x, y) = (bounds.x + 12.0, bounds.y + bounds.height / 2.0);

        let mut ctx = press(&mut tree, x, y);
        // Tiny sub-threshold jitter must not trigger a scrub.
        let mut move_ev = PointerEvent::new(x + 2.0, y);
        move_ev.buttons_down = 1;
        tree.handle_pointer_event(&mut ctx, move_ev, lumina::PointerEventKind::Move);
        assert!(!state.is_scrubbing());
        assert!(!state.is_editing());

        release(&mut tree, &mut ctx, x + 2.0, y);
        assert!(state.is_editing());
        assert_eq!(state.field.get(), "10");
        approx(state.get_untracked(), 10.0);
    }

    #[test]
    fn scrub_horizontal_drag_steps_without_entering_edit_mode() {
        use crate::widgets::pointer_test_support::{laid_out, press, release};

        let state = NumberInputState::new(10.0);
        let changes = Rc::new(std::cell::RefCell::new(Vec::new()));
        let changes_cb = changes.clone();
        let view = number_input(&state)
            .key("n")
            .range(0.0, 100.0)
            .step(1.0)
            .on_change(move |v| changes_cb.borrow_mut().push(v))
            .build();
        let mut tree = laid_out(view, 240.0, 60.0);
        let id = tree.find_view_by_key("n").expect("number input view");
        let bounds = tree.get_bounds(id).expect("bounds");
        let (x, y) = (bounds.x + 12.0, bounds.y + bounds.height / 2.0);

        let mut ctx = press(&mut tree, x, y);
        // 4 px threshold + 12 px = 3 steps (+3).
        let mut move_right = PointerEvent::new(x + SCRUB_THRESHOLD + 12.0, y);
        move_right.buttons_down = 1;
        tree.handle_pointer_event(&mut ctx, move_right, lumina::PointerEventKind::Move);
        assert!(state.is_scrubbing());
        assert!(!state.is_editing());
        approx(state.get_untracked(), 13.0);

        // Drag left 8 px (-2 steps).
        let mut move_left = PointerEvent::new(x + SCRUB_THRESHOLD + 4.0, y);
        move_left.buttons_down = 1;
        tree.handle_pointer_event(&mut ctx, move_left, lumina::PointerEventKind::Move);
        approx(state.get_untracked(), 11.0);

        release(&mut tree, &mut ctx, x + SCRUB_THRESHOLD + 4.0, y);
        assert!(!state.is_scrubbing());
        assert!(
            !state.is_editing(),
            "releasing a scrub must not enter editing"
        );
        assert!(state.is_focused());
        assert_eq!(*changes.borrow(), vec![13.0, 11.0]);
    }

    #[test]
    fn scrub_modifiers_scale_incrementally_without_jump() {
        let state = NumberInputState::new(50.0);
        state.begin_scrub_press(100.0);
        // Cross threshold by exactly SCRUB_THRESHOLD -> Active, 0 steps.
        let r = state.apply_scrub_move(
            100.0 + SCRUB_THRESHOLD,
            Modifiers::none(),
            1.0,
            0.0,
            500.0,
            0,
            SCRUB_THRESHOLD,
            4.0,
        );
        assert!(r.is_none());
        assert!(state.is_scrubbing());

        // Plain move +8 px -> +2 steps (52).
        let r = state.apply_scrub_move(
            100.0 + SCRUB_THRESHOLD + 8.0,
            Modifiers::none(),
            1.0,
            0.0,
            500.0,
            0,
            SCRUB_THRESHOLD,
            4.0,
        );
        approx(r.unwrap(), 52.0);

        // Hold Shift mid-drag and move +4 px -> +10 steps (62), no jump from origin.
        let r = state.apply_scrub_move(
            100.0 + SCRUB_THRESHOLD + 12.0,
            Modifiers::shift(),
            1.0,
            0.0,
            500.0,
            0,
            SCRUB_THRESHOLD,
            4.0,
        );
        approx(r.unwrap(), 62.0);

        // Switch to Alt mid-drag: 40 px = 1 step (63).
        let r = state.apply_scrub_move(
            100.0 + SCRUB_THRESHOLD + 32.0,
            Modifiers::alt(),
            1.0,
            0.0,
            500.0,
            0,
            SCRUB_THRESHOLD,
            4.0,
        );
        assert!(r.is_none());
        let r = state.apply_scrub_move(
            100.0 + SCRUB_THRESHOLD + 52.0,
            Modifiers::alt(),
            1.0,
            0.0,
            500.0,
            0,
            SCRUB_THRESHOLD,
            4.0,
        );
        approx(r.unwrap(), 63.0);
    }

    #[test]
    fn scrub_escape_reverts_and_notifies_on_change() {
        use crate::widgets::pointer_test_support::{laid_out, press};

        let state = NumberInputState::new(20.0);
        let changes = Rc::new(std::cell::RefCell::new(Vec::new()));
        let changes_cb = changes.clone();
        let view = number_input(&state)
            .key("n")
            .range(0.0, 100.0)
            .step(1.0)
            .on_change(move |v| changes_cb.borrow_mut().push(v))
            .build();
        let mut tree = laid_out(view, 240.0, 60.0);
        let id = tree.find_view_by_key("n").expect("number input view");
        let bounds = tree.get_bounds(id).expect("bounds");
        let (x, y) = (bounds.x + 12.0, bounds.y + bounds.height / 2.0);

        let mut ctx = press(&mut tree, x, y);
        let mut move_ev = PointerEvent::new(x + SCRUB_THRESHOLD + 20.0, y);
        move_ev.buttons_down = 1;
        tree.handle_pointer_event(&mut ctx, move_ev, lumina::PointerEventKind::Move);
        approx(state.get_untracked(), 25.0);

        let consumed = tree.handle_key_event(
            &mut ctx,
            KeyEvent::down(lumina::Key::Escape, Modifiers::none()),
        );
        assert!(consumed);
        assert!(!state.is_scrubbing());
        approx(state.get_untracked(), 20.0);
        assert_eq!(*changes.borrow(), vec![25.0, 20.0]);
    }

    #[test]
    fn scrub_disabled_enters_edit_immediately_on_pointer_down() {
        use crate::widgets::pointer_test_support::{laid_out, press};

        let state = NumberInputState::new(10.0);
        let view = number_input(&state)
            .key("n")
            .range(0.0, 100.0)
            .drag_to_scrub(false)
            .build();
        let mut tree = laid_out(view, 240.0, 60.0);
        let id = tree.find_view_by_key("n").expect("number input view");
        let bounds = tree.get_bounds(id).expect("bounds");
        let (x, y) = (bounds.x + 12.0, bounds.y + bounds.height / 2.0);

        let mut ctx = press(&mut tree, x, y);
        assert!(state.is_editing());
        assert!(!state.is_scrubbing());
        let mut move_ev = PointerEvent::new(x + 40.0, y);
        move_ev.buttons_down = 1;
        tree.handle_pointer_event(&mut ctx, move_ev, lumina::PointerEventKind::Move);
        approx(state.get_untracked(), 10.0);
    }

    #[test]
    fn cursor_is_ew_resize_when_scrubbable_and_text_when_editing() {
        use crate::widgets::pointer_test_support::laid_out;

        let cursor_of = |view: View| {
            let tree = laid_out(view, 240.0, 60.0);
            let id = tree.find_view_by_key("n").expect("number input view");
            tree.get_style(id).expect("style").cursor
        };

        let state = NumberInputState::new(10.0);
        assert_eq!(
            cursor_of(number_input(&state).key("n").build()),
            CursorStyle::EwResize
        );
        assert_eq!(
            cursor_of(number_input(&state).key("n").drag_to_scrub(false).build()),
            CursorStyle::Text
        );

        state.start_editing(0);
        assert_eq!(
            cursor_of(number_input(&state).key("n").build()),
            CursorStyle::Text
        );
    }

    #[test]
    fn undo_propagates_when_focused_but_not_editing() {
        use crate::widgets::pointer_test_support::laid_out;

        let state = NumberInputState::new(10.0);
        let view = number_input(&state).key("n").build();
        let mut tree = laid_out(view, 240.0, 60.0);
        let mut ctx = lumina::InteractionContext::new();
        tree.handle_key_event(
            &mut ctx,
            KeyEvent::down(lumina::Key::Tab, Modifiers::none()),
        );
        assert!(state.is_focused());
        assert!(!state.is_editing());

        let undo_mod = if lumina::platform::mac_keyboard_conventions() {
            Modifiers::meta()
        } else {
            Modifiers::ctrl()
        };
        let consumed = tree.handle_key_event(&mut ctx, KeyEvent::down(lumina::Key::Z, undo_mod));
        assert!(!consumed, "Cmd/Ctrl+Z should propagate when not editing");
        assert!(!state.is_editing());
    }

    #[test]
    fn scroll_zero_delta_consumes_without_change() {
        // A trackpad mid-gesture event can carry zero delta (e.g. finger
        // stationary). The handler should not propagate it (the gesture is
        // ours) but also not change the value.
        let state = NumberInputState::new(5.0);
        let (result, new) = state.apply_scroll(&trackpad(0.0), 1.0, 0.0, 10.0, 0, 50.0);
        assert_eq!(result, EventResult::Consume);
        assert!(new.is_none());
        approx(state.get(), 5.0);
    }

    #[test]
    fn number_input_validation_shows_error_message() {
        let state = NumberInputState::new(150.0);
        let view = number_input(&state)
            .validation(ValidationResult::Error("Must be at most 100".into()))
            .on_blur(|| {})
            .build();
        assert_eq!(view.child_views().len(), 2);
        let drawer = &view.child_views()[1];
        assert!(!drawer.a11y().hidden);
        let msg = drawer.child_views()[0].child_views()[0]
            .text_content()
            .expect("error message text");
        assert_eq!(msg.text, "Must be at most 100");
    }

    #[test]
    fn number_input_state_sync_respects_tolerance_and_finiteness() {
        use std::cell::Cell;
        use std::rc::Rc;

        let state = NumberInputState::new(10.0);
        let runs = Rc::new(Cell::new(0usize));
        let _effect = lumina::Effect::new({
            let state = state.clone();
            let runs = runs.clone();
            move || {
                let _ = state.get();
                runs.set(runs.get() + 1);
            }
        });
        assert_eq!(runs.get(), 1);

        // Within 1e-4 tolerance: no-op.
        state.sync(10.0 + 5e-5);
        assert_eq!(runs.get(), 1);
        approx(state.get_untracked(), 10.0);

        // Outside tolerance: updates and notifies.
        state.sync(10.01);
        assert_eq!(runs.get(), 2);
        approx(state.get_untracked(), 10.01);

        // Non-finite current value recovers when synced with a finite value.
        state.set(f32::NAN);
        state.sync(42.0);
        approx(state.get_untracked(), 42.0);
    }

    #[test]
    fn sync_skips_while_editing_or_scrubbing_without_tracking_edit_state() {
        use std::cell::Cell;
        use std::rc::Rc;

        let state = NumberInputState::new(10.0);

        // Calling `sync` inside an Effect must NOT subscribe the Effect to `editing`.
        let effect_runs = Rc::new(Cell::new(0usize));
        let _effect = lumina::Effect::new({
            let state = state.clone();
            let effect_runs = effect_runs.clone();
            move || {
                state.sync(10.0);
                effect_runs.set(effect_runs.get() + 1);
            }
        });
        assert_eq!(effect_runs.get(), 1);

        // While editing: sync is ignored, and entering/leaving edit mode does not re-run the Effect.
        state.start_editing(1);
        assert_eq!(effect_runs.get(), 1);
        state.sync(99.0);
        approx(state.get_untracked(), 10.0);

        state.cancel_edit();
        assert_eq!(effect_runs.get(), 1);
        state.sync(99.0);
        approx(state.get_untracked(), 99.0);

        // While scrubbing: sync is ignored until scrubbing ends.
        state.scrub.set(ScrubPhase::Active {
            last_x: 0.0,
            start_value: 99.0,
            accumulator: 0.0,
        });
        state.sync(5.0);
        approx(state.get_untracked(), 99.0);

        state.scrub.set(ScrubPhase::Idle);
        state.sync(5.0);
        approx(state.get_untracked(), 5.0);
    }

    #[test]
    fn number_input_label_names_textfield_steppers_and_survives_validation_wrap() {
        fn collect_button_labels(view: &View, out: &mut Vec<String>) {
            if view.a11y().role == Role::Button
                && let Some(lbl) = view.a11y().label.as_deref()
            {
                out.push(lbl.to_owned());
            }
            for child in view.child_views() {
                collect_button_labels(child, out);
            }
        }

        let state = NumberInputState::new(12.0);
        let unnamed = number_input(&state).build();
        assert_eq!(unnamed.a11y().role, Role::TextField);
        assert_eq!(unnamed.a11y().label, None);
        let mut default_btns = Vec::new();
        collect_button_labels(&unnamed, &mut default_btns);
        assert_eq!(default_btns, vec!["Increase", "Decrease"]);

        let named = number_input(&state).label("Outer radius").build();
        assert_eq!(named.a11y().role, Role::TextField);
        assert_eq!(named.a11y().label.as_deref(), Some("Outer radius"));
        let mut named_btns = Vec::new();
        collect_button_labels(&named, &mut named_btns);
        assert_eq!(
            named_btns,
            vec!["Increase Outer radius", "Decrease Outer radius"]
        );

        let validated = number_input(&state)
            .label("Outer radius")
            .validation(ValidationResult::Error("Too small".into()))
            .build();
        let inner_field = &validated.child_views()[0];
        assert_eq!(inner_field.a11y().role, Role::TextField);
        assert_eq!(inner_field.a11y().label.as_deref(), Some("Outer radius"));
    }
}
