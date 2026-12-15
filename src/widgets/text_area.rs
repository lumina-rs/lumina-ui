//! Multi-line text area widget with IME, clipboard, and undo/redo support.
//!
//! Provides a `text_area()` function that returns a builder producing a
//! `lumina::View` with full multi-line text editing capabilities.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::text_area;
//! use lumina_ui::TextFieldState;
//!
//! let notes = TextFieldState::new("");
//!
//! let view = text_area(&notes)
//!     .key("notes")
//!     .rows(5)
//!     .placeholder("Enter notes...")
//!     .build();
//! ```

use std::rc::Rc;

use lumina::{
    AlignItems, Color, CursorStyle, EventResult, ImeContentKind, ImeContentType, ImeEvent,
    JustifyContent, KeyEvent, PointerEvent, PointerType, Position, Radius, ScrollEvent, Signal,
    Space, Style, StyleOverride, StyledSpan, TextOverflow, View,
};

use lumina::Role;

use lumina::text::{
    TextEditAction, line_end, line_start, match_text_edit_action, next_grapheme, next_word,
    prev_grapheme, prev_word,
};

use crate::theme::{
    ControlShape, FocusIndicatorStyle, TextFieldVariant, TextMetrics, TextTier, Theme, ThemeContext,
};
use crate::widgets::generate_widget_key;
use crate::widgets::text_input::{CaretPaint, TextFieldState, field_edit_info, map_spans_for_ime};
use crate::widgets::touch_selection::{
    TouchChromeTheme, TouchSelectionConfig, build_touch_selection_overlays, handle_touch_click,
    handle_touch_down, handle_touch_long_press, handle_touch_move, handle_touch_up,
};
use crate::widgets::validation::{ValidationResult, ValidationRule};

// =============================================================================
// Theme data
// =============================================================================

/// Resolved theme values for text area rendering.
#[derive(Debug, Clone)]
struct TextAreaThemeData {
    padding_h: f32,
    padding_v: f32,
    border_width: f32,
    background: Color,
    border_color: Color,
    focus_border_color: Color,
    text_color: Color,
    placeholder_color: Color,
    cursor_color: Color,
    cursor_width: f32,
    cursor_blink_ms: u64,
    selection_color: Color,
    grip_color: Color,
    font_size: f32,
    line_height: f32,
    focus_ring_width: f32,
    focus_ring_color: Color,
    error_color: Color,
    warning_color: Color,
    error_font: TextMetrics,
    font_family: String,

    // Platform abstractions
    text_field_variant: TextFieldVariant,
    control_shape: ControlShape,
    density_scale: f32,
    focus_style: FocusIndicatorStyle,
    touch_chrome: TouchChromeTheme,
}

impl TextAreaThemeData {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.text_input().debug_validate();
        let ti = theme.text_input();
        let colors = theme.colors();
        let fr = theme.focus_ring();
        let density = theme.density();

        Self {
            padding_h: ti.padding_horizontal,
            padding_v: ti.padding_vertical,
            border_width: ti.border_width,
            background: ti.background.unwrap_or(colors.background),
            border_color: ti.border_color.unwrap_or(colors.disabled),
            focus_border_color: ti.focus_border_color.unwrap_or(colors.primary),
            text_color: ti.text_color.unwrap_or(colors.text),
            placeholder_color: ti.placeholder_color.unwrap_or(colors.text_tertiary),
            cursor_color: ti.cursor_color.unwrap_or(colors.primary),
            cursor_width: ti.cursor_width,
            cursor_blink_ms: ti.cursor_blink_ms,
            selection_color: ti.selection_color.unwrap_or(colors.selection),
            grip_color: colors.text_tertiary,
            font_size: theme.text_style(ti.text).size,
            line_height: theme.text_style(ti.text).size
                * ti.line_height_multiplier
                    .unwrap_or(theme.type_scale().ramp[TextTier::Body].line_height),
            focus_ring_width: fr.width,
            focus_ring_color: fr.color,
            error_color: colors.error,
            warning_color: colors.warning,
            error_font: theme.text_style(TextTier::Caption),
            font_family: theme.font_family().to_string(),

            text_field_variant: theme.text_field_variant(),
            control_shape: theme.control_shape(),
            density_scale: density.scale,
            focus_style: fr.style,
            touch_chrome: TouchChromeTheme::from_theme(theme),
        }
    }
}

// =============================================================================
// Multi-line cursor helpers
// =============================================================================

/// The logical line a byte offset falls on.
fn cursor_line(text: &str, cursor: usize) -> usize {
    let safe = text.floor_char_boundary(cursor.min(text.len()));
    text[..safe].matches('\n').count()
}

/// Which way an Up or Down key moves the caret.
#[derive(Clone, Copy)]
enum Vertical {
    Up,
    Down,
}

/// The offset one visual row above or below `cursor`, at the caret's x, in
/// the rows the text keyed `text_key` was last laid out in. A caret on the
/// first or last row stays put. Without a layout of this text — none yet, or
/// one of a text since edited — it moves by logical line.
fn cursor_vertical(text: &str, cursor: usize, text_key: &str, direction: Vertical) -> usize {
    let visual = crate::with_text_geometry(text_key, |layout| {
        let laid_out_end = layout.rows.last()?.iter().map(|&(_, byte)| byte).max()?;
        if laid_out_end != text.len() {
            return None;
        }
        let (row, x) = layout.caret_position(cursor)?;
        let target = match direction {
            Vertical::Up => row.checked_sub(1),
            Vertical::Down => Some(row + 1),
        };
        Some(
            target
                .and_then(|row| layout.offset_in_row(row, x))
                .unwrap_or(cursor),
        )
    });
    visual.flatten().unwrap_or_else(|| match direction {
        Vertical::Up => cursor_up_logical(text, cursor),
        Vertical::Down => cursor_down_logical(text, cursor),
    })
}

/// Move cursor up one logical line, preserving column.
fn cursor_up_logical(text: &str, cursor: usize) -> usize {
    let start = line_start(text, cursor);
    if start == 0 {
        return cursor; // already on first line
    }
    let prev_line_end = start - 1; // the '\n' before current line
    let prev_line_start = line_start(text, prev_line_end);
    let col = cursor - start;
    let prev_line_len = prev_line_end - prev_line_start;
    prev_line_start + col.min(prev_line_len)
}

/// Move cursor down one logical line, preserving column.
fn cursor_down_logical(text: &str, cursor: usize) -> usize {
    let start = line_start(text, cursor);
    let end = line_end(text, cursor);
    if end >= text.len() {
        return cursor; // already on last line
    }
    let next_line_start = end + 1; // skip the '\n'
    let next_line_end = line_end(text, next_line_start);
    let col = cursor - start;
    let next_line_len = next_line_end - next_line_start;
    next_line_start + col.min(next_line_len)
}

// =============================================================================
// Height helpers
// =============================================================================

/// Total vertical border thickness the field variant adds to its container.
fn vertical_border(variant: TextFieldVariant, border_width: f32) -> f32 {
    match variant {
        TextFieldVariant::Outlined => border_width * 2.0,
        TextFieldVariant::Underlined => border_width,
        TextFieldVariant::Filled => 0.0,
    }
}

/// Container border-box height that shows exactly `rows` lines inside padding
/// and vertical borders.
fn rows_height(rows: usize, line_h: f32, pad_v: f32, border_v: f32) -> f32 {
    rows as f32 * line_h + pad_v * 2.0 + border_v
}

/// Whole lines that fit inside a container of `height`; never fewer than one.
fn rows_that_fit(height: f32, line_h: f32, pad_v: f32, border_v: f32) -> usize {
    (((height - pad_v * 2.0 - border_v) / line_h).floor() as usize).max(1)
}

// =============================================================================
// Resize grip
// =============================================================================

/// Side of the square drag target in the bottom-right corner, in logical
/// pixels before density scaling. Matches the grip browsers draw on textareas.
const GRIP_SIZE: f32 = 12.0;

/// Builds the corner grip: two diagonal hairlines that drag the height in
/// `height`. Rendered at the container's bottom-right inside the border,
/// hidden from assistive technology (the value is the text, not the size).
fn resize_grip(
    key: &str,
    height: Signal<Option<f32>>,
    natural_height: f32,
    min_height: f32,
    density: f32,
    color: Color,
) -> View {
    let size = GRIP_SIZE * density;
    let thickness = 1.0 * density;

    // A hairline centred at `(c, c)`, rotated to run bottom-left → top-right.
    let line = |center: f32, length: f32| {
        View::new()
            .style(
                Style::new()
                    .position(Position::Absolute)
                    .left(center - length / 2.0)
                    .top(center - thickness / 2.0)
                    .size(length, thickness)
                    .background(color)
                    .rotate_degrees(-45.0)
                    .pointer_events(false),
            )
            .a11y_hidden(true)
    };

    View::new()
        .key(format!("{}-grip", key))
        .style(
            Style::new()
                .position(Position::Absolute)
                .right(0.0)
                .bottom(0.0)
                .size(size, size)
                .cursor(CursorStyle::NsResize),
        )
        .children(vec![
            line(size * 0.5, size * 0.8),
            line(size * 0.72, size * 0.4),
        ])
        .a11y_hidden(true)
        .on_pointer_down(|_: &PointerEvent| EventResult::ConsumeAndCapture)
        // Re-centres the grip under the pointer each move. The height signal
        // rebuilds the view between events, so the offset from centre is the
        // pointer's travel since the last layout.
        .on_pointer_move(move |e: &PointerEvent| {
            if e.buttons_down & 1 != 0 {
                let travel = e.local_y - e.view_height / 2.0;
                height.update(|h| {
                    *h = Some((h.unwrap_or(natural_height) + travel).max(min_height));
                });
            }
            EventResult::Consume
        })
        .on_pointer_up(|_: &PointerEvent| EventResult::Release)
}

// =============================================================================
// TextArea builder
// =============================================================================

/// Builder for a multi-line text area widget.
///
/// Created via [`text_area()`]. Configure with builder methods, then call
/// [`.build()`](TextArea::build) to produce a [`View`].
pub struct TextArea {
    state: TextFieldState,
    placeholder: String,
    disabled: bool,
    focused: bool,
    rows: usize,
    max_rows: Option<usize>,
    user_height: Option<Signal<Option<f32>>>,
    on_change: Option<Box<dyn Fn(&str) + 'static>>,
    on_blur: Option<Box<dyn Fn() + 'static>>,
    rules: Vec<Box<dyn ValidationRule>>,
    validation_override: Option<ValidationResult>,
    theme_data: Option<TextAreaThemeData>,
    key: String,
    spans: Vec<StyledSpan>,
}

impl TextArea {
    fn new(state: &TextFieldState) -> Self {
        Self {
            state: state.clone(),
            placeholder: String::new(),
            disabled: false,
            focused: false,
            rows: 4,
            max_rows: None,
            user_height: None,
            on_change: None,
            on_blur: None,
            rules: Vec::new(),
            validation_override: None,
            theme_data: None,
            key: generate_widget_key("text-area"),
            spans: Vec::new(),
        }
    }

    /// Sets the stable key for this widget (required for focus/animation tracking).
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = key.into();
        self
    }

    /// Sets placeholder text shown when the field is empty.
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = text.into();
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

    /// Sets the visible number of rows (default: 4).
    ///
    /// This is the resting height. With [`.max_rows()`](Self::max_rows) the
    /// area grows past it as content arrives; with
    /// [`.resizable()`](Self::resizable) the user can drag it taller or
    /// shorter.
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows.max(1);
        self
    }

    /// Sets the maximum number of rows before scrolling begins.
    ///
    /// If `None` (default), the text area has a fixed height based on `rows`.
    /// If set, the area grows with content up to `max_rows`, then scrolls.
    pub fn max_rows(mut self, max: usize) -> Self {
        self.max_rows = Some(max.max(1));
        self
    }

    /// Lets the user drag a grip in the bottom-right corner to set the height.
    ///
    /// `height` holds the chosen height in logical pixels and persists it
    /// across rebuilds. `None` means the area follows `rows`/`max_rows`; once
    /// the user drags, the chosen height takes over until the signal is set
    /// back to `None`. The area cannot be dragged shorter than one row.
    ///
    /// ```ignore
    /// let notes_height = Signal::new(None);
    /// text_area(&notes).key("notes").rows(4).resizable(&notes_height)
    /// ```
    pub fn resizable(mut self, height: &Signal<Option<f32>>) -> Self {
        self.user_height = Some(height.clone());
        self
    }

    /// Sets a callback invoked when the text value changes.
    pub fn on_change<F: Fn(&str) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    /// Sets a callback invoked when the text area loses focus.
    pub fn on_blur<F: Fn() + 'static>(mut self, f: F) -> Self {
        self.on_blur = Some(Box::new(f));
        self
    }

    /// Adds a validation rule checked against the current text value.
    pub fn validate(mut self, rule: impl ValidationRule + 'static) -> Self {
        self.rules.push(Box::new(rule));
        self
    }

    /// Overrides the validation result directly, bypassing rules.
    pub fn validation(mut self, result: ValidationResult) -> Self {
        self.validation_override = Some(result);
        self
    }

    /// Applies theme styling.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.theme_data = Some(TextAreaThemeData::from_theme(theme));
        self
    }

    /// Applies the dark (Obsidian) theme.
    pub fn dark(self) -> Self {
        self.theme(&*ThemeContext::current_dark())
    }

    /// Applies styled byte-range spans over the area's committed text.
    ///
    /// Ranges are byte offsets into the committed string returned by
    /// [`TextFieldState::get`]. During active IME composition, spans are
    /// automatically shifted around the preedit text and the preedit receives
    /// an underline span.
    pub fn spans(mut self, spans: impl IntoIterator<Item = StyledSpan>) -> Self {
        self.spans = spans.into_iter().collect();
        self
    }

    /// Builds the text area into a [`View`].
    pub fn build(mut self) -> View {
        let td = self
            .theme_data
            .take()
            .unwrap_or_else(|| TextAreaThemeData::from_theme(&*ThemeContext::current_theme()));
        let state = self.state;
        let disabled = self.disabled;
        let key = self.key;
        let placeholder = self.placeholder;
        let rows = self.rows;
        let max_rows = self.max_rows;
        let user_height = self.user_height;

        // Track focus and edit revision so all state changes trigger rebuilds.
        let focused = self.focused || state.focused_signal().get();
        let _revision = state.revision_signal().get();
        let cursor_visible = focused && !disabled && state.cursor_visible(td.cursor_blink_ms);

        // Read current text and cursor position
        let (
            text,
            cursor_pos,
            is_composing,
            display_text,
            preedit_range,
            preedit_cursor,
            preedit_style,
        ) = state.with_field_ref(|f| {
            (
                f.text().to_string(),
                f.cursor(),
                f.is_composing(),
                f.display_text().to_string(),
                f.preedit_byte_range(),
                f.preedit_cursor(),
                f.preedit_style().clone(),
            )
        });

        let show_placeholder = text.is_empty() && !is_composing;

        // --- Dimensions ---
        // A row is one line of the text, so its pitch is the text's line
        // height; density scales the padding around the rows.
        let density = td.density_scale;
        let line_h = td.line_height;
        let pad_v = td.padding_v * density;
        let pad_h = td.padding_h * density;

        // Rows are visual: a line that wraps takes several. They come from
        // the last frame's layout, and before the first, from the line breaks.
        let text_key = format!("{}-text", key);
        let laid_out = crate::with_text_geometry(&text_key, |layout| {
            let caret_row = layout.caret_position(cursor_pos).map(|(row, _)| row);
            (layout.rows.len(), caret_row)
        });
        let content_rows =
            laid_out.map_or_else(|| display_text.matches('\n').count() + 1, |(rows, _)| rows);
        let caret_row = laid_out
            .and_then(|(_, row)| row)
            .unwrap_or_else(|| cursor_line(&display_text, cursor_pos));

        // Height: the user's dragged height wins; otherwise `rows`, or with
        // `max_rows` the height of the wrapped text clamped between them.
        // That one is layout's to settle; `natural_rows` is the same clamp
        // over the rows counted above, for scrolling and the grip.
        let border_v = vertical_border(td.text_field_variant, td.border_width);
        let floor_rows = max_rows.map_or(rows, |max| rows.min(max));
        let natural_rows = max_rows.map_or(rows, |max| content_rows.clamp(floor_rows, max));
        let natural_height = rows_height(natural_rows, line_h, pad_v, border_v);
        let min_height = rows_height(1, line_h, pad_v, border_v);
        let dragged_height = user_height
            .as_ref()
            .and_then(|h| h.get())
            .map(|h| h.max(min_height));
        let viewport_rows =
            dragged_height.map_or(natural_rows, |h| rows_that_fit(h, line_h, pad_v, border_v));

        let viewport_h = viewport_rows as f32 * line_h;
        let content_h = content_rows as f32 * line_h;
        let max_scroll = (content_h - viewport_h).max(0.0);
        let scroll_offset_y = state.resolve_scroll_y(
            caret_row as f32 * line_h,
            (caret_row + 1) as f32 * line_h,
            viewport_h,
            max_scroll,
        );

        // --- Validation ---
        let has_validation = self.validation_override.is_some() || !self.rules.is_empty();
        let validation = if let Some(result) = self.validation_override {
            result
        } else if self.rules.is_empty() {
            ValidationResult::Valid
        } else {
            crate::widgets::validation::validate_all(&text, &self.rules)
        };

        // --- Container style ---
        let static_focused = self.focused;
        let bg = if disabled {
            td.background.with_alpha(td.background.a * 0.5)
        } else {
            td.background
        };
        let border_color = match &validation {
            ValidationResult::Error(_) => td.error_color,
            ValidationResult::Warning(_) => td.warning_color,
            ValidationResult::Valid if static_focused && !disabled => td.focus_border_color,
            ValidationResult::Valid => td.border_color,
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
            ControlShape::Pill => 12.0, // text areas shouldn't be pill-shaped
            ControlShape::Sharp => 0.0,
            ControlShape::Squircle { radius } => radius,
        };

        let container_style = Style::new().width_percent(100.0);
        let mut container_style = match (dragged_height, max_rows) {
            (Some(height), _) => container_style.height(height),
            (None, Some(max)) => container_style
                .min_height(rows_height(floor_rows, line_h, pad_v, border_v))
                .max_height(rows_height(max, line_h, pad_v, border_v)),
            (None, None) => container_style.height(natural_height),
        }
        .padding_edges(
            Space::Px(pad_v),
            Space::Px(pad_h),
            Space::Px(pad_v),
            Space::Px(pad_h),
        )
        .position(Position::Relative)
        .row()
        .align(AlignItems::Start)
        .justify(JustifyContent::Start)
        .cursor(if disabled {
            CursorStyle::Default
        } else {
            CursorStyle::Text
        })
        .overflow(lumina::Overflow::Hidden);

        // Apply TextFieldVariant-specific styling
        match td.text_field_variant {
            TextFieldVariant::Outlined => {
                container_style = container_style
                    .background(bg)
                    .border(td.border_width, border_col)
                    .corner_radius(Radius::Px(corner_radius));
            }
            TextFieldVariant::Underlined => {
                container_style = container_style
                    .background(Color::TRANSPARENT)
                    .border_bottom(td.border_width, border_col)
                    .corner_radius(Radius::Px(0.0));
            }
            TextFieldVariant::Filled => {
                container_style = container_style
                    .background(bg)
                    .corner_radius(Radius::Px(corner_radius));
            }
        }

        // --- Content children ---
        let mut children = if show_placeholder && !focused {
            let ph_color = if disabled {
                td.placeholder_color
                    .with_alpha(td.placeholder_color.a * 0.5)
            } else {
                td.placeholder_color
            };
            vec![
                View::new()
                    .text(&placeholder)
                    .text_overflow(TextOverflow::Clip)
                    .font_size(td.font_size)
                    .font_family(&td.font_family)
                    .a11y_hidden(true)
                    .style(
                        Style::new()
                            .text_color(ph_color)
                            .pointer_events(false)
                            .flex_grow(1.0)
                            .flex_basis(0.0)
                            .min_width(0.0)
                            .overflow(lumina::Overflow::Hidden)
                            .height(line_h),
                    ),
            ]
        } else if show_placeholder && focused {
            // The caret sits on the area's text, which is empty: the edit
            // node is what the platform's text input mirrors and hit-tests,
            // so it must hold the value and not the placeholder. The
            // placeholder is decoration beside it, dimmed, on the same line.
            let ph_color = td
                .placeholder_color
                .with_alpha(td.placeholder_color.a * 0.5);
            let edit_info = if !disabled {
                let caret_alpha = if cursor_visible { 1.0 } else { 0.0 };
                Some(lumina::TextEditInfo {
                    caret: Some(lumina::CaretInfo {
                        byte_offset: 0,
                        color: td.cursor_color.with_alpha(td.cursor_color.a * caret_alpha),
                        width: td.cursor_width,
                        corner_radius: td.cursor_width / 2.0,
                        height_padding: 2.0,
                    }),
                    selection: None,
                })
            } else {
                None
            };
            vec![
                View::new()
                    .style(
                        Style::new()
                            .row()
                            .gap(Space::Px(0.0))
                            .flex_grow(1.0)
                            .flex_basis(0.0)
                            .min_width(0.0)
                            .overflow(lumina::Overflow::Hidden)
                            .height(line_h),
                    )
                    .child(
                        View::new()
                            .key(format!("{}-text", key))
                            .text("")
                            .font_size(td.font_size)
                            .font_family(&td.font_family)
                            .line_height(td.line_height)
                            .text_edit_info(edit_info)
                            .style(Style::new().text_color(text_col).pointer_events(false)),
                    )
                    .child(
                        View::new()
                            .text(&placeholder)
                            .text_overflow(TextOverflow::Clip)
                            .font_size(td.font_size)
                            .font_family(&td.font_family)
                            .a11y_hidden(true)
                            .style(
                                Style::new()
                                    .text_color(ph_color)
                                    .pointer_events(false)
                                    .flex_grow(1.0)
                                    .flex_basis(0.0)
                                    .min_width(0.0),
                            ),
                    ),
            ]
        } else {
            // Declarative caret/selection: render full text as a single view,
            // scroll by translating the content up, container clips via Overflow::Hidden.
            let edit_info = field_edit_info(
                &state,
                (focused && !disabled).then_some(CaretPaint {
                    color: td.cursor_color,
                    width: td.cursor_width,
                    visible: cursor_visible,
                    selection: td.selection_color,
                }),
            );

            let display_spans =
                map_spans_for_ime(&self.spans, preedit_range, preedit_cursor, &preedit_style);

            // Wraps at the area's width, as a textarea does; the rows past
            // the viewport scroll. Zero flex basis keeps the field's content
            // (and placeholder) from inflating a flex ancestor's max-content
            // width, while `align(Start)` on the row container preserves the
            // full wrapped height for scrolling and `max_rows` growth.
            let mut text_view = View::new()
                .key(text_key.clone())
                .text(&display_text)
                .font_size(td.font_size)
                .font_family(&td.font_family)
                .line_height(td.line_height)
                .text_edit_info(Some(edit_info))
                .style(
                    Style::new()
                        .text_color(text_col)
                        .pointer_events(false)
                        .flex_grow(1.0)
                        .flex_basis(0.0)
                        .min_width(0.0)
                        .overflow(lumina::Overflow::Hidden)
                        .translation(0.0, -scroll_offset_y),
                );
            if !display_spans.is_empty() {
                text_view = text_view.text_spans(display_spans);
            }
            vec![text_view]
        };

        if max_scroll > 0.0 && !show_placeholder {
            let track_h = (viewport_h - 4.0).max(12.0);
            let min_thumb = 16.0_f32.min(track_h);
            let thumb_h = ((viewport_h / content_h) * track_h).clamp(min_thumb, track_h);
            let thumb_travel = (track_h - thumb_h).max(0.0);
            let thumb_top =
                pad_v + 2.0 + (scroll_offset_y / max_scroll).clamp(0.0, 1.0) * thumb_travel;
            children.push(
                View::new()
                    .key(format!("{key}-scrollbar"))
                    .a11y_hidden(true)
                    .style(
                        Style::new()
                            .position(Position::Absolute)
                            .right(3.0)
                            .top(thumb_top)
                            .width(4.0)
                            .height(thumb_h)
                            .corner_radius(Radius::Full)
                            .background(td.placeholder_color.with_alpha(0.45))
                            .pointer_events(false),
                    ),
            );
        }

        if let Some(height) = user_height.filter(|_| !disabled) {
            children.push(resize_grip(
                &key,
                height,
                natural_height,
                min_height,
                density,
                td.grip_color,
            ));
        }

        // --- Focus indicator ---
        let ring_color = match &validation {
            ValidationResult::Error(_) => td.error_color.with_alpha(0.4),
            ValidationResult::Warning(_) => td.warning_color.with_alpha(0.4),
            ValidationResult::Valid => td.focus_ring_color,
        };
        let focus_border_target = match &validation {
            ValidationResult::Error(_) => td.error_color,
            ValidationResult::Warning(_) => td.warning_color,
            ValidationResult::Valid => td.focus_border_color,
        };
        let mut final_style = container_style;
        if static_focused && !disabled {
            match td.focus_style {
                FocusIndicatorStyle::Ring => {
                    final_style = final_style.outline(td.focus_ring_width, ring_color);
                }
                FocusIndicatorStyle::Underline => {
                    final_style = final_style.border_bottom(td.focus_ring_width, ring_color);
                }
            }
        }

        let mut area_view = View::new()
            .style(final_style)
            .key(key.clone())
            .focusable(!disabled)
            .children(children);

        if !disabled {
            let mut focused_override = StyleOverride::new().border_color(focus_border_target);
            match td.focus_style {
                FocusIndicatorStyle::Ring => {
                    focused_override = focused_override.outline(td.focus_ring_width, ring_color);
                    area_view = area_view.focused_style(focused_override);
                }
                FocusIndicatorStyle::Underline => {
                    area_view = area_view.focused_style(focused_override);
                    if !static_focused {
                        area_view = area_view.interaction_group().child(
                            View::new()
                                .style(
                                    Style::new()
                                        .position(Position::Absolute)
                                        .left(0.0)
                                        .right(0.0)
                                        .bottom(0.0)
                                        .height(td.focus_ring_width)
                                        .background(ring_color.with_alpha(0.0))
                                        .pointer_events(false),
                                )
                                .focused_style(StyleOverride::new().background(ring_color))
                                .follow_group(lumina::InteractionState::Focused)
                                .a11y_hidden(true),
                        );
                    }
                }
            }
        }

        area_view = area_view.on_scroll({
            let state = state.clone();
            move |event: &ScrollEvent| {
                if max_scroll <= 0.0 {
                    return EventResult::Propagate;
                }
                let dy = event.scroll_up_amount();
                // Precise events (trackpad) arrive in logical pixels;
                // discrete mouse wheel steps arrive in lines.
                let px_delta = if event.precise {
                    -dy
                } else {
                    -dy * line_h * 2.0
                };
                if state.scroll_by_y(px_delta, max_scroll) {
                    EventResult::Consume
                } else {
                    EventResult::Propagate
                }
            }
        });

        // --- Event handlers ---
        if !disabled {
            let on_change: Option<Rc<dyn Fn(&str)>> =
                self.on_change.map(|f| Rc::from(f) as Rc<dyn Fn(&str)>);

            // Keyboard input
            area_view = area_view.on_key_down({
                let state = state.clone();
                let on_change = on_change.clone();
                let text_key = text_key.clone();
                move |event: &KeyEvent| match event {
                    KeyEvent::Char { ch, modifiers } => {
                        if modifiers.meta || modifiers.ctrl {
                            return EventResult::Propagate;
                        }
                        if ch.is_control() {
                            return EventResult::Propagate;
                        }
                        state.dismiss_touch_selection();
                        state.with_field(|f| {
                            f.insert_char(*ch);
                        });
                        if let Some(ref cb) = on_change {
                            cb(&state.get_untracked());
                        }
                        EventResult::Consume
                    }
                    KeyEvent::Down { key, modifiers } => {
                        if let Some(action) = match_text_edit_action(
                            *key,
                            modifiers.shift,
                            modifiers.ctrl,
                            modifiers.alt,
                            modifiers.meta,
                        ) && {
                            state.dismiss_touch_selection();
                            apply_multiline_edit_action(&state, action, &text_key)
                        } {
                            if let Some(ref cb) = on_change {
                                cb(&state.get_untracked());
                            }
                            return EventResult::Consume;
                        }
                        // The key that types a character is the area's even
                        // though the character arrives on its own.
                        if crate::widgets::text_input::types_character(*key, modifiers) {
                            EventResult::Consume
                        } else {
                            EventResult::Propagate
                        }
                    }
                    _ => EventResult::Propagate,
                }
            });

            // IME composition
            area_view = area_view.on_ime({
                let state = state.clone();
                let on_change = on_change.clone();
                move |event: &ImeEvent| {
                    let before = state.get_untracked();
                    state.dismiss_touch_selection();
                    state.with_field(|f| {
                        f.handle_ime(event);
                    });
                    let after = state.get_untracked();
                    // As in `text_input`: a commit and a ReplaceRange both
                    // change the text the app holds; a preedit does not.
                    if after != before
                        && let Some(ref cb) = on_change
                    {
                        cb(&after);
                    }
                    EventResult::Consume
                }
            });

            // Multiline free-form text: keyboards label the enter key
            // "return" and assistive typing stays on.
            area_view =
                area_view.ime_content(ImeContentType::new(ImeContentKind::Text).multiline());

            // Click / touch to position cursor using text hit-test cache
            let handle_style = td.touch_chrome.handles.style;
            let touch_cfg = TouchSelectionConfig {
                state: state.clone(),
                text_key: text_key.clone(),
                mask: None,
                password: false,
                numeric_filter: false,
                on_change: on_change.clone(),
                on_edit: None,
            };
            area_view = area_view.on_pointer_down({
                let state = state.clone();
                let text_key = text_key.clone();
                let touch_cfg = touch_cfg.clone();
                move |e: &PointerEvent| {
                    let was_focused = !state.take_just_focused();
                    if e.pointer_type == PointerType::Touch {
                        return handle_touch_down(&touch_cfg, e, handle_style, was_focused);
                    }
                    state.clear_pending_touch_tap();
                    state.dismiss_touch_selection();
                    let len = state.with_field_ref(|f| f.text().len());
                    let byte_idx = crate::text_hit_test(&text_key, e.x, e.y).unwrap_or(len);

                    if e.modifiers.shift {
                        state.with_field(|f| {
                            let anchor = f.selection().anchor;
                            f.set_selection(anchor, byte_idx);
                        });
                    } else {
                        state.with_field(|f| f.set_cursor(byte_idx));
                    }
                    EventResult::ConsumeAndCapture
                }
            });

            // Long-press: Apple idiom places caret with loupe; Google idiom selects word
            area_view = area_view.on_long_press({
                let touch_cfg = touch_cfg.clone();
                move |e: &PointerEvent| handle_touch_long_press(&touch_cfg, e, handle_style)
            });

            // Drag to extend selection (mouse) or slide caret/word (touch long-press)
            area_view = area_view.on_pointer_move({
                let state = state.clone();
                let text_key = text_key.clone();
                let touch_cfg = touch_cfg.clone();
                move |e: &PointerEvent| {
                    if e.pointer_type == PointerType::Touch {
                        return handle_touch_move(&touch_cfg, e);
                    }
                    if e.buttons_down & 1 != 0 {
                        let len = state.with_field_ref(|f| f.text().len());
                        let byte_idx = crate::text_hit_test(&text_key, e.x, e.y).unwrap_or(len);
                        state.with_field(|f| {
                            let anchor = f.selection().anchor;
                            f.set_selection(anchor, byte_idx);
                        });
                    }
                    EventResult::Consume
                }
            });

            // Pointer up: end drag, release capture, and reveal touch edit toolbar
            area_view = area_view.on_pointer_up({
                let touch_cfg = touch_cfg.clone();
                move |e: &PointerEvent| {
                    if e.pointer_type == PointerType::Touch {
                        return handle_touch_up(&touch_cfg);
                    }
                    EventResult::Release
                }
            });

            // Deferred single touch tap: commits caret placement only when the
            // touch lifted as a tap rather than a swipe-scroll or long-press.
            area_view = area_view.on_click({
                let touch_cfg = touch_cfg.clone();
                move || handle_touch_click(&touch_cfg, handle_style)
            });

            // Touch selection handles, magnifier loupe, and edit toolbar overlays
            for overlay_carrier in build_touch_selection_overlays(&key, touch_cfg, &td.touch_chrome)
            {
                area_view = area_view.child(overlay_carrier);
            }

            // Focus/blur tracking
            area_view = area_view.on_focus({
                let state = state.clone();
                let focused = state.focused_signal();
                move || {
                    focused.set(true);
                    state.mark_focused();
                    EventResult::Propagate
                }
            });
            let on_blur = self.on_blur;
            area_view = area_view.on_blur({
                let state = state.clone();
                let focused = state.focused_signal();
                move || {
                    focused.set(false);
                    state.clear_pending_touch_tap();
                    state.dismiss_touch_selection();
                    if let Some(ref cb) = on_blur {
                        cb();
                    }
                    EventResult::Propagate
                }
            });
        }

        {
            // As in `text_input`: the text is the value, not the name. The
            // multiline flag is stated here rather than left to the IME
            // declaration above, which a disabled area does not make.
            area_view = area_view
                .role(Role::TextField)
                .a11y_value(&text)
                .a11y_multiline(true)
                .a11y_disabled(disabled);
            if !placeholder.is_empty() {
                area_view = area_view.a11y_placeholder(&placeholder);
            }
        }

        if has_validation {
            let drawer = crate::widgets::validation::validation_message_drawer(
                &format!("{key}::validation"),
                &validation,
                td.error_color,
                td.warning_color,
                td.error_font,
                &td.font_family,
            );
            View::new()
                .style(
                    Style::new()
                        .column()
                        .gap(Space::Px(0.0))
                        .width_percent(100.0),
                )
                .children(vec![area_view, drawer])
        } else {
            area_view
        }
    }
}

impl From<TextArea> for View {
    fn from(ta: TextArea) -> View {
        ta.build()
    }
}

// =============================================================================
// Multi-line edit action dispatch
// =============================================================================

/// Applies a [`TextEditAction`] to the text field state for multi-line editing.
///
/// Unlike the single-line version, this handles Enter (inserts newline),
/// Up/Down (moves between visual rows of the text keyed `text_key`), and Tab
/// (inserts spaces).
fn apply_multiline_edit_action(
    state: &TextFieldState,
    action: TextEditAction,
    text_key: &str,
) -> bool {
    match action {
        // --- Newline insertion ---
        TextEditAction::InsertNewline => {
            state.with_field(|f| {
                f.insert_char('\n');
            });
            true
        }

        // Tab inserts spaces in a text area
        TextEditAction::InsertTab => {
            state.with_field(|f| {
                f.insert_text("    ");
            });
            true
        }

        // --- Vertical cursor movement ---
        TextEditAction::Up => {
            state.with_field(|f| {
                let new_pos = cursor_vertical(f.text(), f.cursor(), text_key, Vertical::Up);
                f.set_cursor(new_pos);
            });
            true
        }
        TextEditAction::Down => {
            state.with_field(|f| {
                let new_pos = cursor_vertical(f.text(), f.cursor(), text_key, Vertical::Down);
                f.set_cursor(new_pos);
            });
            true
        }
        TextEditAction::SelectUp => {
            state.with_field(|f| {
                let sel = f.selection();
                let new_active = cursor_vertical(f.text(), sel.active, text_key, Vertical::Up);
                f.set_selection(sel.anchor, new_active);
            });
            true
        }
        TextEditAction::SelectDown => {
            state.with_field(|f| {
                let sel = f.selection();
                let new_active = cursor_vertical(f.text(), sel.active, text_key, Vertical::Down);
                f.set_selection(sel.anchor, new_active);
            });
            true
        }

        // --- Horizontal movement (same as single-line) ---
        TextEditAction::Left => {
            state.with_field(|f| {
                let pos = f.cursor();
                if pos > 0 {
                    let new = prev_grapheme(f.text(), pos);
                    f.set_cursor(new);
                }
            });
            true
        }
        TextEditAction::Right => {
            state.with_field(|f| {
                let pos = f.cursor();
                let len = f.text().len();
                if pos < len {
                    let new = next_grapheme(f.text(), pos);
                    f.set_cursor(new);
                }
            });
            true
        }
        TextEditAction::WordLeft => {
            state.with_field(|f| {
                let new = prev_word(f.text(), f.cursor());
                f.set_cursor(new);
            });
            true
        }
        TextEditAction::WordRight => {
            state.with_field(|f| {
                let new = next_word(f.text(), f.cursor());
                f.set_cursor(new);
            });
            true
        }
        TextEditAction::LineStart => {
            state.with_field(|f| {
                let new = line_start(f.text(), f.cursor());
                f.set_cursor(new);
            });
            true
        }
        TextEditAction::LineEnd => {
            state.with_field(|f| {
                let new = line_end(f.text(), f.cursor());
                f.set_cursor(new);
            });
            true
        }
        TextEditAction::DocumentStart => {
            state.with_field(|f| f.set_cursor(0));
            true
        }
        TextEditAction::DocumentEnd => {
            state.with_field(|f| {
                let len = f.text().len();
                f.set_cursor(len);
            });
            true
        }

        // --- Selection ---
        TextEditAction::SelectLeft => {
            state.with_field(|f| {
                let sel = f.selection();
                let new_active = prev_grapheme(f.text(), sel.active);
                f.set_selection(sel.anchor, new_active);
            });
            true
        }
        TextEditAction::SelectRight => {
            state.with_field(|f| {
                let sel = f.selection();
                let new_active = next_grapheme(f.text(), sel.active);
                f.set_selection(sel.anchor, new_active);
            });
            true
        }
        TextEditAction::SelectWordLeft => {
            state.with_field(|f| {
                let sel = f.selection();
                let new_active = prev_word(f.text(), sel.active);
                f.set_selection(sel.anchor, new_active);
            });
            true
        }
        TextEditAction::SelectWordRight => {
            state.with_field(|f| {
                let sel = f.selection();
                let new_active = next_word(f.text(), sel.active);
                f.set_selection(sel.anchor, new_active);
            });
            true
        }
        TextEditAction::SelectToLineStart => {
            state.with_field(|f| {
                let sel = f.selection();
                let new_active = line_start(f.text(), sel.active);
                f.set_selection(sel.anchor, new_active);
            });
            true
        }
        TextEditAction::SelectToLineEnd => {
            state.with_field(|f| {
                let sel = f.selection();
                let new_active = line_end(f.text(), sel.active);
                f.set_selection(sel.anchor, new_active);
            });
            true
        }
        TextEditAction::SelectToDocumentStart => {
            state.with_field(|f| {
                let sel = f.selection();
                f.set_selection(sel.anchor, 0);
            });
            true
        }
        TextEditAction::SelectToDocumentEnd => {
            state.with_field(|f| {
                let sel = f.selection();
                let len = f.text().len();
                f.set_selection(sel.anchor, len);
            });
            true
        }
        TextEditAction::SelectAll => {
            state.with_field(|f| {
                let len = f.text().len();
                f.set_selection(0, len);
            });
            true
        }

        // --- Deletion ---
        TextEditAction::DeleteBackward => {
            state.with_field(|f| f.delete_backward());
            true
        }
        TextEditAction::DeleteForward => {
            state.with_field(|f| f.delete_forward());
            true
        }
        TextEditAction::DeleteWordBackward => {
            state.with_field(|f| {
                if f.has_selection() {
                    f.delete_selection();
                } else {
                    let pos = f.cursor();
                    let word_start = prev_word(f.text(), pos);
                    f.set_selection(pos, word_start);
                    f.delete_selection();
                }
            });
            true
        }
        TextEditAction::DeleteWordForward => {
            state.with_field(|f| {
                if f.has_selection() {
                    f.delete_selection();
                } else {
                    let pos = f.cursor();
                    let word_end = next_word(f.text(), pos);
                    f.set_selection(pos, word_end);
                    f.delete_selection();
                }
            });
            true
        }
        TextEditAction::DeleteToLineStart => {
            state.with_field(|f| {
                if f.has_selection() {
                    f.delete_selection();
                } else {
                    let pos = f.cursor();
                    let start = line_start(f.text(), pos);
                    f.set_selection(pos, start);
                    f.delete_selection();
                }
            });
            true
        }
        TextEditAction::DeleteToLineEnd => {
            state.with_field(|f| {
                if f.has_selection() {
                    f.delete_selection();
                } else {
                    let pos = f.cursor();
                    let end = line_end(f.text(), pos);
                    f.set_selection(pos, end);
                    f.delete_selection();
                }
            });
            true
        }

        // --- Clipboard ---
        #[cfg(all(
            feature = "clipboard",
            not(any(target_arch = "wasm32", target_os = "android"))
        ))]
        TextEditAction::Copy => {
            state.with_field(|f| {
                if let Ok(mut clip) = lumina::Clipboard::new() {
                    let _ = f.copy(&mut clip);
                }
            });
            true
        }
        #[cfg(all(
            feature = "clipboard",
            not(any(target_arch = "wasm32", target_os = "android"))
        ))]
        TextEditAction::Cut => {
            state.with_field(|f| {
                if let Ok(mut clip) = lumina::Clipboard::new() {
                    let _ = f.cut(&mut clip);
                }
            });
            true
        }
        #[cfg(all(
            feature = "clipboard",
            not(any(target_arch = "wasm32", target_os = "android"))
        ))]
        TextEditAction::Paste => {
            state.with_field(|f| {
                if let Ok(mut clip) = lumina::Clipboard::new() {
                    let _ = f.paste(&mut clip);
                }
            });
            true
        }
        // On the web the browser performs copy/cut/paste against the hidden
        // input's mirrored selection; the resulting edits return through
        // `beforeinput`. Declining here keeps the chord on its default path.
        // Without the `clipboard` feature (or on Android, where arboard is not
        // available) there is no desktop system clipboard to talk to, so the
        // chords decline the same way.
        #[cfg(any(
            target_arch = "wasm32",
            target_os = "android",
            not(feature = "clipboard")
        ))]
        TextEditAction::Copy | TextEditAction::Cut | TextEditAction::Paste => false,

        // --- Undo/Redo ---
        TextEditAction::Undo => {
            state.with_field(|f| {
                f.undo();
            });
            true
        }
        TextEditAction::Redo => {
            state.with_field(|f| {
                f.redo();
            });
            true
        }
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a multi-line text area widget bound to the given [`TextFieldState`].
///
/// The state persists cursor position, selection, IME composition, and undo
/// history across view rebuilds. Reuses the same [`TextFieldState`] as
/// [`text_input()`](crate::widgets::text_input::text_input).
///
/// # Example
///
/// ```ignore
/// use lumina_ui::{TextFieldState, text_area};
///
/// let notes = TextFieldState::new("");
///
/// let view = text_area(&notes)
///     .key("notes")
///     .rows(6)
///     .placeholder("Write your notes here...")
///     .build();
/// ```
pub fn text_area(state: &TextFieldState) -> TextArea {
    TextArea::new(state)
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_view() {
        let state = TextFieldState::new("line 1\nline 2\nline 3");
        let view = text_area(&state).key("test").build();
        let _ = view.id();
    }

    #[test]
    fn default_rows() {
        let state = TextFieldState::new("");
        let ta = text_area(&state);
        assert_eq!(ta.rows, 4);
    }

    #[test]
    fn custom_rows() {
        let state = TextFieldState::new("");
        let ta = text_area(&state).rows(10);
        assert_eq!(ta.rows, 10);
    }

    #[test]
    fn rows_minimum_one() {
        let state = TextFieldState::new("");
        let ta = text_area(&state).rows(0);
        assert_eq!(ta.rows, 1);
    }

    #[test]
    fn max_rows() {
        let state = TextFieldState::new("");
        let ta = text_area(&state).max_rows(20);
        assert_eq!(ta.max_rows, Some(20));
    }

    #[test]
    fn resizable_binds_height_signal() {
        let state = TextFieldState::new("");
        let height = Signal::new(Some(160.0));
        let ta = text_area(&state).resizable(&height);
        assert_eq!(ta.user_height.as_ref().map(|h| h.get()), Some(Some(160.0)));
    }

    #[test]
    fn resizable_builds_with_and_without_dragged_height() {
        let state = TextFieldState::new("a\nb\nc");
        for initial in [None, Some(200.0), Some(1.0)] {
            let height = Signal::new(initial);
            let _ = text_area(&state).key("t").resizable(&height).build().id();
        }
    }

    #[test]
    fn rows_that_fit_floors_partial_rows_and_keeps_one() {
        assert_eq!(
            rows_that_fit(rows_height(3, 20.0, 8.0, 2.0), 20.0, 8.0, 2.0),
            3
        );
        assert_eq!(
            rows_that_fit(rows_height(3, 20.0, 8.0, 2.0) + 19.0, 20.0, 8.0, 2.0),
            3
        );
        assert_eq!(
            rows_that_fit(rows_height(3, 20.0, 8.0, 2.0) + 20.0, 20.0, 8.0, 2.0),
            4
        );
        assert_eq!(rows_that_fit(0.0, 20.0, 8.0, 2.0), 1);
    }

    #[test]
    fn cursor_line_counts_line_breaks_before_the_offset() {
        assert_eq!(cursor_line("hello\nworld", 3), 0);
        assert_eq!(cursor_line("hello\nworld", 5), 0);
        assert_eq!(cursor_line("hello\nworld", 6), 1);
        assert_eq!(cursor_line("hello\nworld", 99), 1);
    }

    #[test]
    fn cursor_up_from_second_line() {
        let text = "hello\nworld";
        let pos = cursor_up_logical(text, 8); // 'r' in "world"
        assert_eq!(pos, 2); // 'l' in "hello"
    }

    #[test]
    fn cursor_up_from_first_line_stays() {
        let text = "hello\nworld";
        let pos = cursor_up_logical(text, 3);
        assert_eq!(pos, 3); // stays on first line
    }

    #[test]
    fn cursor_down_from_first_line() {
        let text = "hello\nworld";
        let pos = cursor_down_logical(text, 3); // 'l' in "hello"
        assert_eq!(pos, 9); // 'l' in "world"
    }

    #[test]
    fn cursor_down_from_last_line_stays() {
        let text = "hello\nworld";
        let pos = cursor_down_logical(text, 8);
        assert_eq!(pos, 8); // stays on last line
    }

    #[test]
    fn cursor_down_clamps_column() {
        let text = "long line here\nhi";
        let pos = cursor_down_logical(text, 12); // col 12 in first line
        assert_eq!(pos, 17); // clamped to end of "hi"
    }

    #[test]
    fn insert_newline_action() {
        let state = TextFieldState::new("hello");
        state.with_field(|f| f.set_cursor(5));
        apply_multiline_edit_action(&state, TextEditAction::InsertNewline, "t-text");
        assert_eq!(state.get(), "hello\n");
    }

    #[test]
    fn insert_tab_action() {
        let state = TextFieldState::new("hello");
        state.with_field(|f| f.set_cursor(5));
        apply_multiline_edit_action(&state, TextEditAction::InsertTab, "t-text");
        assert_eq!(state.get(), "hello    ");
    }

    #[test]
    fn up_down_movement() {
        let state = TextFieldState::new("line 1\nline 2\nline 3");
        // Cursor starts at end (pos 20)
        apply_multiline_edit_action(&state, TextEditAction::Up, "t-text");
        // Should move from line 3 to line 2, preserving column
        assert_eq!(cursor_line("line 1\nline 2\nline 3", state.cursor()), 1);
    }

    #[test]
    fn dark_theme() {
        let state = TextFieldState::new("test");
        let _view = text_area(&state).key("test").dark().build();
    }

    #[test]
    fn disabled_state() {
        let state = TextFieldState::new("read only");
        let _view = text_area(&state).key("test").disabled(true).build();
    }

    #[test]
    fn placeholder_shown_when_empty() {
        let state = TextFieldState::new("");
        let _view = text_area(&state)
            .key("test")
            .placeholder("Enter text...")
            .build();
    }

    #[test]
    fn multiline_content() {
        let state = TextFieldState::new("line 1\nline 2\nline 3\nline 4\nline 5");
        let _view = text_area(&state).key("test").rows(3).build();
    }

    #[test]
    fn into_view_conversion() {
        let state = TextFieldState::new("hello");
        let _view: View = text_area(&state).key("test").into();
    }

    /// "one two" over two visual rows, then "three" on a line of its own:
    /// 0..3 "one", 4..7 "two", 8..13 "three".
    fn publish_wrapped_rows(key: &str) {
        crate::set_text_hit_cache(std::collections::HashMap::from([(
            key.to_string(),
            lumina::TextHitCache {
                text_origin: [0.0, 0.0],
                row_bounds: Vec::new(),
                rows: vec![
                    vec![(0.0, 0), (10.0, 1), (20.0, 2), (30.0, 3)],
                    vec![(0.0, 4), (10.0, 5), (20.0, 6), (30.0, 7)],
                    vec![
                        (0.0, 8),
                        (10.0, 9),
                        (20.0, 10),
                        (30.0, 11),
                        (40.0, 12),
                        (50.0, 13),
                    ],
                ],
                line_height: 20.0,
            },
        )]));
    }

    #[test]
    fn up_and_down_move_by_visual_row() {
        publish_wrapped_rows("t-text");
        let state = TextFieldState::new("one two\nthree");
        state.with_field(|f| f.set_cursor(1));

        apply_multiline_edit_action(&state, TextEditAction::Down, "t-text");
        assert_eq!(state.cursor(), 5, "into the wrapped half of the same line");
        apply_multiline_edit_action(&state, TextEditAction::Down, "t-text");
        assert_eq!(state.cursor(), 9);
        apply_multiline_edit_action(&state, TextEditAction::Down, "t-text");
        assert_eq!(state.cursor(), 9, "the last row stays put");
        apply_multiline_edit_action(&state, TextEditAction::Up, "t-text");
        apply_multiline_edit_action(&state, TextEditAction::Up, "t-text");
        apply_multiline_edit_action(&state, TextEditAction::Up, "t-text");
        assert_eq!(state.cursor(), 1, "the first row stays put");
    }

    #[test]
    fn select_down_extends_by_visual_row() {
        publish_wrapped_rows("t-text");
        let state = TextFieldState::new("one two\nthree");
        state.with_field(|f| f.set_cursor(2));
        apply_multiline_edit_action(&state, TextEditAction::SelectDown, "t-text");
        let selection = state.with_field_ref(|f| f.selection());
        assert_eq!((selection.anchor, selection.active), (2, 6));
    }

    #[test]
    fn a_layout_of_other_text_falls_back_to_logical_lines() {
        publish_wrapped_rows("t-text");
        // Edited since the frame: the rows end at 13, the text at 15.
        let state = TextFieldState::new("one two\nthree!!");
        state.with_field(|f| f.set_cursor(1));
        apply_multiline_edit_action(&state, TextEditAction::Down, "t-text");
        assert_eq!(state.cursor(), 9, "logical: the next line, same column");
    }

    /// Lays `area` out in a column `width` wide, measuring its text for real.
    fn laid_out(area: View, width: f32) -> lumina::ViewTree {
        let root = View::new()
            .style(Style::new().width(width).column())
            .child(area);
        let mut tree = lumina::ViewTree::new(root).expect("tree");
        let mut measurer = lumina::text::TextRenderer::new();
        tree.compute_layout_with_text(width, 600.0, &mut measurer)
            .expect("layout");
        tree
    }

    /// Layout lands boxes on whole pixels.
    #[track_caller]
    fn assert_px(laid_out: f32, expected: f32) {
        assert!(
            (laid_out - expected).abs() <= 0.5,
            "{laid_out} laid out, {expected} expected"
        );
    }

    const LONG_LINE: &str = "A prompt long enough that it has to wrap onto several rows";

    #[test]
    fn a_long_line_wraps_inside_the_area() {
        let td = TextAreaThemeData::from_theme(&*ThemeContext::current_theme());
        let state = TextFieldState::new(LONG_LINE);
        let tree = laid_out(text_area(&state).key("a").rows(8).build(), 200.0);

        let (_, area) = tree.view_by_key("a").expect("area");
        let (_, text) = tree.view_by_key("a-text").expect("text");
        assert!(
            text.width <= area.width,
            "{} wide in {}",
            text.width,
            area.width
        );
        assert!(
            text.height >= td.line_height * 3.0,
            "{} tall: one row is {}",
            text.height,
            td.line_height
        );
    }

    #[test]
    fn max_rows_grows_with_the_wrapped_text() {
        let td = TextAreaThemeData::from_theme(&*ThemeContext::current_theme());
        let pad = td.padding_v * td.density_scale;
        let border_v = vertical_border(td.text_field_variant, td.border_width);
        let one = rows_height(1, td.line_height, pad, border_v);
        let six = rows_height(6, td.line_height, pad, border_v);

        let short = TextFieldState::new("short");
        let tree = laid_out(
            text_area(&short).key("a").rows(1).max_rows(6).build(),
            200.0,
        );
        assert_px(tree.view_by_key("a").expect("area").1.height, one);

        let long = TextFieldState::new(LONG_LINE);
        let tree = laid_out(text_area(&long).key("a").rows(1).max_rows(6).build(), 200.0);
        let height = tree.view_by_key("a").expect("area").1.height;
        assert!(
            height > one + 1.0 && height <= six + 0.5,
            "{height} outside ({one}, {six}]"
        );

        let tree = laid_out(text_area(&long).key("a").rows(1).max_rows(2).build(), 120.0);
        assert_px(
            tree.view_by_key("a").expect("area").1.height,
            rows_height(2, td.line_height, pad, border_v),
        );
    }

    #[test]
    fn fixed_rows_keep_their_height_when_text_wraps() {
        let td = TextAreaThemeData::from_theme(&*ThemeContext::current_theme());
        let pad = td.padding_v * td.density_scale;
        let border_v = vertical_border(td.text_field_variant, td.border_width);
        let state = TextFieldState::new(LONG_LINE);
        let tree = laid_out(text_area(&state).key("a").rows(2).build(), 120.0);
        assert_px(
            tree.view_by_key("a").expect("area").1.height,
            rows_height(2, td.line_height, pad, border_v),
        );
    }

    #[test]
    fn an_unfocused_area_still_records_its_rows() {
        let state = TextFieldState::new("not focused");
        let view = text_area(&state).key("a").build();
        let text = view
            .child_views()
            .iter()
            .find(|child| child.get_key() == Some("a-text"))
            .and_then(View::text_content)
            .expect("the text view");
        let edit = text.edit_info.as_ref().expect("edit state");
        assert!(edit.caret.is_none() && edit.selection.is_none());
    }

    #[test]
    fn text_area_validation_shows_error_message() {
        let state = TextFieldState::new("");
        let view = text_area(&state)
            .key("bio")
            .validation(ValidationResult::Error("Bio is required".into()))
            .build();
        assert_eq!(view.child_views().len(), 2);
        let drawer = &view.child_views()[1];
        assert!(!drawer.a11y().hidden);
        let msg = drawer.child_views()[0].child_views()[0]
            .text_content()
            .expect("error message text");
        assert_eq!(msg.text, "Bio is required");
    }

    #[test]
    fn text_area_validate_rule_and_on_blur_wire() {
        use crate::widgets::validation::Required;
        let state = TextFieldState::new("");
        let view = text_area(&state).validate(Required).on_blur(|| {}).build();
        assert_eq!(view.child_views().len(), 2);
    }

    #[test]
    fn text_area_scrolls_on_wheel_and_propagates_at_edges() {
        let lines = (1..=12)
            .map(|i| format!("Line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let state = TextFieldState::new(lines);

        let view = text_area(&state).key("json").rows(4).build();
        assert_eq!(
            state.scroll_y(),
            0.0,
            "initial mount should start at top of text"
        );
        assert!(
            view.child_views()
                .iter()
                .any(|c| c.get_key() == Some("json-scrollbar")),
            "overflowing text_area should render scrollbar thumb"
        );

        let mut tree = laid_out(view, 240.0);
        let mut ctx = lumina::InteractionContext::new();
        let (_, bounds) = tree.view_by_key("json").expect("area");
        let cx = bounds.x + bounds.width * 0.5;
        let cy = bounds.y + bounds.height * 0.5;

        // Scroll up while already at top -> propagates outward.
        assert!(
            !tree.handle_scroll_event(&mut ctx, ScrollEvent::new(cx, cy, 0.0, 2.0)),
            "scroll up at top edge should propagate"
        );

        // Scroll down (negative scroll_up_amount) -> consumes and advances scroll_y.
        assert!(
            tree.handle_scroll_event(&mut ctx, ScrollEvent::new(cx, cy, 0.0, -2.0)),
            "scroll down with overflow should consume"
        );
        let after_down = state.scroll_y();
        assert!(after_down > 0.0, "expected scroll_y > 0, got {after_down}");

        // Scroll back up -> consumes and returns to 0.
        assert!(
            tree.handle_scroll_event(&mut ctx, ScrollEvent::new(cx, cy, 0.0, 2.0)),
            "scroll up after scrolling down should consume"
        );
        assert!(state.scroll_y() < after_down);
    }

    #[test]
    fn placeholder_and_content_do_not_inflate_flex_column_width() {
        let measure_columns = |text: &str, focused: bool| -> (f32, f32) {
            let state = TextFieldState::new(text);
            let mut ta = text_area(&state)
                .key("bio")
                .placeholder("Tell your team what you focus on across the whole organization...")
                .rows(3);
            if focused {
                ta = ta.focused(true);
            }
            let left = View::new()
                .key("col-left")
                .style(Style::new().column().flex_grow(1.0).min_width(0.0))
                .child(ta.build());
            let right = View::new()
                .key("col-right")
                .style(Style::new().column().flex_grow(1.0).min_width(0.0))
                .child(View::new().style(Style::new().width_percent(100.0).height(40.0)));
            let root = View::new()
                .style(Style::new().row().width(600.0).height(200.0))
                .children(vec![left, right]);
            let mut tree = lumina::ViewTree::new(root).expect("tree");
            let mut measurer = lumina::text::TextRenderer::new();
            tree.compute_layout_with_text(600.0, 200.0, &mut measurer)
                .expect("layout");
            let (_, lb) = tree.view_by_key("col-left").expect("left");
            let (_, rb) = tree.view_by_key("col-right").expect("right");
            (lb.width, rb.width)
        };

        let (empty_l, empty_r) = measure_columns("", false);
        let (focused_l, focused_r) = measure_columns("", true);
        let (typed_l, typed_r) = measure_columns("a", true);
        let (long_l, long_r) = measure_columns(LONG_LINE, false);

        // Only the input's own horizontal chrome (padding + border) may
        // contribute to its max-content width, never the placeholder or text.
        let td = TextAreaThemeData::from_theme(&*ThemeContext::current_theme());
        let chrome_w = 2.0 * td.padding_h * td.density_scale + 2.0 * td.border_width;
        assert!(
            (empty_l - empty_r - chrome_w).abs() <= 1.0,
            "placeholder leaked into column width: left={empty_l}, right={empty_r}, chrome={chrome_w}"
        );

        for (label, l, r) in [
            ("focused placeholder", focused_l, focused_r),
            ("short typed text", typed_l, typed_r),
            ("long typed line", long_l, long_r),
        ] {
            assert!(
                (l - empty_l).abs() <= 0.5 && (r - empty_r).abs() <= 0.5,
                "{label} changed column widths: ({l}, {r}) vs empty ({empty_l}, {empty_r})"
            );
        }
    }
}
