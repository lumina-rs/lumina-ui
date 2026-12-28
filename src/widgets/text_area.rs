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
    Space, SpanStyle, Style, StyleOverride, StyledSpan, TextOverflow, View,
};

use lumina::Role;

use lumina::text::{TextEditAction, match_text_edit_action};

use crate::theme::{
    ControlShape, FocusIndicatorStyle, StyledText, TextFieldVariant, TextMetrics, TextTier, Theme,
    ThemeContext,
};
use crate::widgets::claim_scoped_key;
use crate::widgets::text_edit_common::{
    EditMode, apply_edit_action, apply_text_field_variant, handle_text_ime, types_character,
    validation_border_color, validation_focus_colors,
};
#[cfg(test)]
use crate::widgets::text_edit_common::{cursor_down_logical, cursor_up_logical};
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
    font: TextMetrics,
    line_height: f32,
    monospace_font_family: String,
    focus_ring_width: f32,
    focus_ring_color: Color,
    error_color: Color,
    warning_color: Color,
    error_font: TextMetrics,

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
            font: theme.text_style(ti.text),
            line_height: theme.text_style(ti.text).size
                * ti.line_height_multiplier
                    .unwrap_or(theme.type_scale().ramp[TextTier::Body].line_height),
            monospace_font_family: theme.monospace_font_family().to_string(),
            focus_ring_width: fr.width,
            focus_ring_color: fr.color,
            error_color: colors.error,
            warning_color: colors.warning,
            error_font: theme.text_style(TextTier::Caption),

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
    let is_rtl = crate::current_direction().is_rtl();

    // A hairline centred at `(c, c)` (mirrored horizontally in RTL so the
    // diagonal runs down toward the bottom-inline-end corner).
    let line = |center: f32, length: f32| {
        let x_center = if is_rtl { size - center } else { center };
        View::new()
            .style(
                Style::new()
                    .position(Position::Absolute)
                    .left(x_center - length / 2.0)
                    .top(center - thickness / 2.0)
                    .size(length, thickness)
                    .background(color)
                    .rotate_degrees(if is_rtl { 45.0 } else { -45.0 })
                    .pointer_events(false),
            )
            .a11y_hidden(true)
    };

    View::new()
        .key(format!("{}-grip", key))
        .style(
            Style::new()
                .position(Position::Absolute)
                .inset_inline_end(0.0)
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
    key: Option<String>,
    spans: Vec<StyledSpan>,
    use_monospace: bool,
    font_features: Option<lumina::FontFeatures>,
    spellcheck: bool,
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
            key: None,
            spans: Vec::new(),
            use_monospace: false,
            font_features: None,
            spellcheck: false,
        }
    }

    /// Uses the theme's [`monospace_font_family`](Theme::monospace_font_family)
    /// for the text area's content and placeholder.
    pub fn monospace(mut self) -> Self {
        self.use_monospace = true;
        self
    }

    /// Sets OpenType font features on the text area's content (merged
    /// tag-by-tag on top of theme and font-family defaults).
    pub fn font_features(mut self, features: lumina::FontFeatures) -> Self {
        self.font_features = Some(match self.font_features {
            Some(existing) => existing.merged_with(&features),
            None => features,
        });
        self
    }

    /// Sets the stable key for this widget (required for focus/animation tracking).
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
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

    /// Enables or disables native OS spell checking (default: `false`).
    ///
    /// When enabled, misspelled words are memoized on committed text (zero OS
    /// calls on idle frames), underlined with dotted red error marks, and
    /// right-clicking a misspelled word offers top spelling suggestions plus
    /// `"Ignore Word"` and `"Learn Word"` in the context menu (requires the
    /// `overlays` feature).
    pub fn spellcheck(mut self, enabled: bool) -> Self {
        self.spellcheck = enabled;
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
        let key = self.key.unwrap_or_else(|| {
            claim_scoped_key(&format!("text-area-{:?}", state.signal_id()), None)
        });
        let placeholder = self.placeholder;
        let rows = self.rows;
        let max_rows = self.max_rows;
        let user_height = self.user_height;

        // Track focus and edit revision so all state changes trigger rebuilds.
        let focused = self.focused || state.focused_signal().get();
        let _revision = state.revision_signal().get();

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

        let spellcheck_enabled = self.spellcheck;
        let spell_ranges = if spellcheck_enabled && !text.is_empty() {
            state.spellcheck_ranges(&text)
        } else {
            Vec::new()
        };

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
            td.background.with_alpha(td.background.alpha() * 0.5)
        } else {
            td.background
        };
        let border_color = validation_border_color(
            &validation,
            static_focused,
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

        let corner_radius = td.control_shape.container_radius(12.0);

        let container_style = Style::new().width_percent(100.0);
        let container_style = match (dragged_height, max_rows) {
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

        let container_style = apply_text_field_variant(
            container_style,
            td.text_field_variant,
            bg,
            td.border_width,
            border_col,
            corner_radius,
            None,
        );

        // --- Content children ---
        let area_font = td.font.with(|f| f.line_height = td.line_height);
        let mono_family = self.use_monospace.then(|| td.monospace_font_family.clone());
        let area_features = self.font_features.clone();
        let decorate_text = move |mut view: View,
                                  fam: Option<&str>,
                                  feats: Option<&lumina::FontFeatures>|
              -> View {
            view = view.typography(area_font);
            if let Some(fam) = fam {
                view = view.font_family(fam);
            }
            if let Some(feats) = feats {
                view = view.font_features(feats.clone());
            }
            view
        };

        let mut children = if show_placeholder && !focused {
            let ph_color = if disabled {
                td.placeholder_color
                    .with_alpha(td.placeholder_color.alpha() * 0.5)
            } else {
                td.placeholder_color
            };
            vec![decorate_text(
                View::new()
                    .text(&placeholder)
                    .text_overflow(TextOverflow::Clip)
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
                mono_family.as_deref(),
                area_features.as_ref(),
            )]
        } else if show_placeholder && focused {
            // The caret sits on the area's text, which is empty: the edit
            // node is what the platform's text input mirrors and hit-tests,
            // so it must hold the value and not the placeholder. The
            // placeholder is decoration beside it, dimmed, on the same line.
            let ph_color = td
                .placeholder_color
                .with_alpha(td.placeholder_color.alpha() * 0.5);
            let blink_ms = td.cursor_blink_ms;
            let cursor_color = td.cursor_color;
            let cursor_width = td.cursor_width;
            let build_caret_view = {
                let state = state.clone();
                let text_key = text_key.clone();
                let mono_family = mono_family.clone();
                let area_features = area_features.clone();
                move || {
                    let cursor_visible = if !disabled {
                        if blink_ms > 0 {
                            super::text_edit_common::track_caret_blink();
                        }
                        state.cursor_visible(blink_ms)
                    } else {
                        false
                    };
                    let edit_info = if !disabled {
                        let caret_alpha = if cursor_visible { 1.0 } else { 0.0 };
                        Some(lumina::TextEditInfo {
                            caret: Some(lumina::CaretInfo {
                                byte_offset: 0,
                                color: cursor_color.with_alpha(cursor_color.alpha() * caret_alpha),
                                width: cursor_width,
                                corner_radius: cursor_width / 2.0,
                                height_padding: 2.0,
                            }),
                            selection: None,
                        })
                    } else {
                        None
                    };
                    decorate_text(
                        View::new()
                            .key(text_key.clone())
                            .text("")
                            .text_edit_info(edit_info)
                            .style(Style::new().text_color(text_col).pointer_events(false)),
                        mono_family.as_deref(),
                        area_features.as_ref(),
                    )
                }
            };
            let caret_view = if !disabled && blink_ms > 0 {
                crate::component(text_key.clone(), build_caret_view)
            } else {
                build_caret_view()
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
                    .child(caret_view)
                    .child(decorate_text(
                        View::new()
                            .text(&placeholder)
                            .text_overflow(TextOverflow::Clip)
                            .a11y_hidden(true)
                            .style(
                                Style::new()
                                    .text_color(ph_color)
                                    .pointer_events(false)
                                    .flex_grow(1.0)
                                    .flex_basis(0.0)
                                    .min_width(0.0),
                            ),
                        mono_family.as_deref(),
                        area_features.as_ref(),
                    )),
            ]
        } else {
            // Declarative caret/selection: render full text as a single view,
            // scroll by translating the content up, container clips via Overflow::Hidden.
            let mut combined_spans = Vec::new();
            if !spell_ranges.is_empty() {
                let error_style = SpanStyle::new()
                    .underline_dotted()
                    .underline_color(td.error_color);
                for range in &spell_ranges {
                    combined_spans.push(StyledSpan::new(range.byte_range(), error_style.clone()));
                }
            }
            combined_spans.extend(self.spans.iter().cloned());
            let display_spans = map_spans_for_ime(
                &combined_spans,
                preedit_range,
                preedit_cursor,
                &preedit_style,
            );
            let blink_ms = td.cursor_blink_ms;
            let cursor_color = td.cursor_color;
            let cursor_width = td.cursor_width;
            let selection_color = td.selection_color;
            let build_text_view = {
                let state = state.clone();
                let text_key = text_key.clone();
                let mono_family = mono_family.clone();
                let area_features = area_features.clone();
                move || {
                    let cursor_visible = if focused && !disabled {
                        if blink_ms > 0 {
                            super::text_edit_common::track_caret_blink();
                        }
                        state.cursor_visible(blink_ms)
                    } else {
                        false
                    };
                    let edit_info = field_edit_info(
                        &state,
                        (focused && !disabled).then_some(CaretPaint {
                            color: cursor_color,
                            width: cursor_width,
                            visible: cursor_visible,
                            selection: selection_color,
                        }),
                    );
                    // Wraps at the area's width, as a textarea does; the rows
                    // past the viewport scroll. Zero flex basis keeps the
                    // field's content (and placeholder) from inflating a flex
                    // ancestor's max-content width, while `align(Start)` on the
                    // row container preserves the full wrapped height for
                    // scrolling and `max_rows` growth.
                    let mut text_view = decorate_text(
                        View::new()
                            .key(text_key.clone())
                            .text(&display_text)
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
                            ),
                        mono_family.as_deref(),
                        area_features.as_ref(),
                    );
                    if !display_spans.is_empty() {
                        text_view = text_view.text_spans(display_spans.clone());
                    }
                    text_view
                }
            };
            let text_view = if focused && !disabled && blink_ms > 0 {
                crate::component(text_key.clone(), build_text_view)
            } else {
                build_text_view()
            };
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
                            .inset_inline_end(3.0)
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
        let (ring_color, focus_border_target) = validation_focus_colors(
            &validation,
            td.focus_ring_color,
            td.focus_border_color,
            td.error_color,
            td.warning_color,
        );
        let mut area_view = View::new()
            .style(container_style)
            .key(key.clone())
            .focusable(!disabled)
            .children(children);

        if !disabled {
            area_view = super::focus::focus_on_itself_with(
                area_view,
                td.focus_style,
                td.focus_ring_width,
                ring_color,
                0.0,
                Some(StyleOverride::new().border_color(focus_border_target)),
                static_focused,
            );
        }

        area_view = area_view.on_scroll({
            let state = state.clone();
            move |event: &ScrollEvent| {
                if max_scroll <= 0.0 {
                    return EventResult::Propagate;
                }
                let dy = event.scroll_up_amount();
                // `ScrollEvent` deltas are already normalized to logical pixels
                // (discrete wheel `LineDelta` is pre-scaled by `ViewTree::line_delta_multiplier`).
                let px_delta = -dy;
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
                        if types_character(*key, modifiers) {
                            EventResult::Consume
                        } else {
                            EventResult::Propagate
                        }
                    }
                    _ => EventResult::Propagate,
                }
            });

            area_view = area_view.on_command({
                let state = state.clone();
                let on_change = on_change.clone();
                let text_key = text_key.clone();
                move |cmd| {
                    let Some(action) =
                        crate::widgets::text_edit_common::command_to_edit_action(cmd)
                    else {
                        return EventResult::Propagate;
                    };
                    state.dismiss_touch_selection();
                    if apply_multiline_edit_action(&state, action, &text_key) {
                        if let Some(ref cb) = on_change {
                            cb(&state.get_untracked());
                        }
                        EventResult::Consume
                    } else {
                        EventResult::Propagate
                    }
                }
            });

            // IME composition
            area_view = area_view.on_ime({
                let state = state.clone();
                let on_change = on_change.clone();
                move |event: &ImeEvent| handle_text_ime(&state, event, on_change.as_deref(), |_| {})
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
                    if e.pointer_type == PointerType::Touch {
                        let was_focused = state.focused_signal().get_untracked();
                        return handle_touch_down(&touch_cfg, e, handle_style, was_focused);
                    }
                    let _ = state.take_just_focused();
                    if e.button != 0 {
                        return EventResult::Propagate;
                    }
                    state.clear_pending_touch_tap();
                    state.dismiss_touch_selection();
                    let len = state.with_field_ref(|f| f.text().len());
                    let byte_idx = crate::text_hit_test(&text_key, e.x, e.y).unwrap_or(len);

                    crate::widgets::text_edit_common::apply_mouse_pointer_down(
                        &state,
                        byte_idx,
                        e.click_count,
                        e.modifiers.shift,
                        true,
                        false,
                    );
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
                        crate::widgets::text_edit_common::apply_mouse_pointer_move(
                            &state, byte_idx, true, false,
                        );
                    }
                    EventResult::Consume
                }
            });

            // Pointer up: end drag, release capture, and reveal touch edit toolbar
            area_view = area_view.on_pointer_up({
                let state = state.clone();
                let touch_cfg = touch_cfg.clone();
                move |e: &PointerEvent| {
                    if e.pointer_type == PointerType::Touch {
                        return handle_touch_up(&touch_cfg);
                    }
                    state.clear_pointer_drag_mode();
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

            // Right-click spellcheck context menu (top suggestions + Ignore/Learn + standard edit actions).
            #[cfg(feature = "overlays")]
            if spellcheck_enabled {
                use crate::overlay::{ContextMenuRegistration, OverlayRegistration};
                use crate::widgets::{MenuEntry, menu, menu_item, menu_separator};

                let (menu_visible, menu_pos, menu_target) = state.spell_menu_signals();
                let ctx_theme = ThemeContext::current_theme().context_menu();
                let menu_id = format!("{key}::spellcheck-menu");
                let menu_content = {
                    let state = state.clone();
                    let on_change = on_change.clone();
                    let text_key = text_key.clone();
                    let menu_visible = menu_visible.clone();
                    let menu_target = menu_target.clone();
                    Rc::new(move || {
                        let current_text = state.get_untracked();
                        let mut entries: Vec<MenuEntry> = Vec::new();
                        if let Some(range) = menu_target.get()
                            && range.start < range.end
                            && range.end <= current_text.len()
                            && current_text.is_char_boundary(range.start)
                            && current_text.is_char_boundary(range.end)
                        {
                            let misspelled = current_text[range.start..range.end].to_string();
                            let guesses = lumina::SpellChecker::guesses(&current_text, range, None);
                            if guesses.is_empty() {
                                entries.push(menu_item("No Suggestions").disabled(true).into());
                            } else {
                                for guess in guesses.into_iter().take(5) {
                                    let state = state.clone();
                                    let on_change = on_change.clone();
                                    let replacement = guess.clone();
                                    entries.push(
                                        menu_item(guess)
                                            .action(move || {
                                                if state.replace_byte_range(
                                                    range.start,
                                                    range.end,
                                                    &replacement,
                                                ) && let Some(ref cb) = on_change
                                                {
                                                    cb(&state.get_untracked());
                                                }
                                            })
                                            .into(),
                                    );
                                }
                            }
                            entries.push(menu_separator());
                            {
                                let state = state.clone();
                                let word = misspelled.clone();
                                entries.push(
                                    menu_item("Ignore Word")
                                        .action(move || {
                                            if lumina::SpellChecker::ignore_word(&word) {
                                                state.invalidate_spellcheck();
                                            }
                                        })
                                        .into(),
                                );
                            }
                            {
                                let state = state.clone();
                                let word = misspelled;
                                entries.push(
                                    menu_item("Learn Word")
                                        .action(move || {
                                            if lumina::SpellChecker::learn_word(&word) {
                                                state.invalidate_spellcheck();
                                            }
                                        })
                                        .into(),
                                );
                            }
                            entries.push(menu_separator());
                        }

                        for (label, action) in [
                            ("Cut", TextEditAction::Cut),
                            ("Copy", TextEditAction::Copy),
                            ("Paste", TextEditAction::Paste),
                            ("Select All", TextEditAction::SelectAll),
                        ] {
                            let state = state.clone();
                            let on_change = on_change.clone();
                            let text_key = text_key.clone();
                            entries.push(
                                menu_item(label)
                                    .action(move || {
                                        if apply_multiline_edit_action(&state, action, &text_key)
                                            && let Some(ref cb) = on_change
                                        {
                                            cb(&state.get_untracked());
                                        }
                                    })
                                    .into(),
                            );
                        }

                        let mut m = menu(entries);
                        m.id = menu_id.clone();
                        m.close_signal(&menu_visible).build()
                    })
                };

                let registration = OverlayRegistration::ContextMenu(ContextMenuRegistration {
                    visible: menu_visible.clone(),
                    position: menu_pos.clone(),
                    content: menu_content,
                    placement: ctx_theme.placement,
                    offset: ctx_theme.offset,
                    flip: ctx_theme.flip,
                    dismiss_on_outside: true,
                    theme_scope: crate::theme::current_scoped_theme(),
                });

                area_view = area_view.user_data(registration).on_context_menu({
                    let state = state.clone();
                    let text_key = text_key.clone();
                    let menu_visible = menu_visible;
                    let menu_pos = menu_pos;
                    let menu_target = menu_target;
                    move |e: &PointerEvent| {
                        let current_text = state.get_untracked();
                        let ranges = state.spellcheck_ranges(&current_text);
                        let byte_idx = crate::text_hit_test(&text_key, e.x, e.y)
                            .unwrap_or_else(|| state.cursor());
                        let hit = ranges.into_iter().find(|r| r.contains_offset(byte_idx));
                        menu_target.set(hit);
                        menu_pos.set((e.x, e.y));
                        menu_visible.set(true);
                        EventResult::Consume
                    }
                });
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
                    state.clear_pointer_drag_mode();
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
            if let Some(msg) = validation.message() {
                area_view = area_view.a11y_description(msg);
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
    apply_edit_action(state, action, EditMode::MultiLine { text_key })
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
    fn cursor_up_down_respects_multibyte_graphemes_and_crlf() {
        // ZWJ family emoji is 25 UTF-8 bytes but 1 grapheme cluster.
        let text = "Initial\nS👨‍👩‍👧‍👦\ncond line";
        let end_of_last = text.len();
        let up = cursor_up_logical(text, end_of_last);
        assert!(text.is_char_boundary(up));
        assert_eq!(&text[8..up], "S👨‍👩‍👧‍👦");

        // Column 1 ("c" on line 3) moves up to after "S" (before the emoji).
        let line3_col1 = text.rfind('\n').unwrap() + 2;
        let up1 = cursor_up_logical(text, line3_col1);
        assert!(text.is_char_boundary(up1));
        assert_eq!(&text[8..up1], "S");

        // CRLF lines never split `\r\n` on Up/Down.
        let crlf = "line1\r\nline2\r\nline3";
        let down = cursor_down_logical(crlf, 5);
        assert_eq!(down, 12);
        let up_crlf = cursor_up_logical(crlf, 12);
        assert_eq!(up_crlf, 5);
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
        let _view = crate::theme::with_dark_theme(|| text_area(&state).key("test").build());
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
        let mut cache = lumina::TextHitCache::default();
        cache.text_origin = [0.0, 0.0];
        cache.rows = vec![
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
        ];
        cache.line_height = 20.0;
        crate::set_text_hit_cache(std::collections::HashMap::from([(key.to_string(), cache)]));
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
            !tree.handle_scroll_event(&mut ctx, ScrollEvent::new(cx, cy, 0.0, 48.0)),
            "scroll up at top edge should propagate"
        );

        // Scroll down (negative scroll_up_amount, discrete wheel pre-scaled to 48px)
        // -> consumes and advances scroll_y by 48px (no double multiplication).
        assert!(
            tree.handle_scroll_event(&mut ctx, ScrollEvent::new(cx, cy, 0.0, -48.0)),
            "scroll down with overflow should consume"
        );
        let after_down = state.scroll_y();
        assert!(
            (after_down - 48.0).abs() < 0.5,
            "expected scroll_y ≈ 48.0 after -48px wheel delta, got {after_down}"
        );

        // Scroll back up -> consumes and returns to 0.
        assert!(
            tree.handle_scroll_event(&mut ctx, ScrollEvent::new(cx, cy, 0.0, 48.0)),
            "scroll up after scrolling down should consume"
        );
        assert!(state.scroll_y() < 0.5);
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

    #[test]
    fn double_and_triple_click_select_word_and_line_in_text_area() {
        use lumina::{InteractionContext, PointerEvent, PointerEventKind, ViewTree};

        let text = "first line\nsecond word here\nthird line";
        let state = TextFieldState::new(text);
        let build = || text_area(&state).key("area-sel").rows(3).build();

        let mut tree = ViewTree::new(build()).expect("tree");
        tree.compute_layout(320.0, 120.0).expect("layout");
        let (_, text_bounds) = tree.view_by_key("area-sel-text").expect("text node");

        let mut cache = lumina::TextHitCache::default();
        cache.text_origin = [text_bounds.x, text_bounds.y];
        cache.line_height = 20.0;
        let line0: Vec<(f32, usize)> = (0..=10).map(|i| (i as f32 * 10.0, i)).collect();
        let line1: Vec<(f32, usize)> = (0..=16).map(|i| (i as f32 * 10.0, 11 + i)).collect();
        let line2: Vec<(f32, usize)> = (0..=10).map(|i| (i as f32 * 10.0, 28 + i)).collect();
        cache.rows = vec![line0, line1, line2];
        crate::set_text_hit_cache(std::collections::HashMap::from([(
            "area-sel-text".to_string(),
            cache,
        )]));

        let mut ctx = InteractionContext::new();
        // Inside "word" on line 1 (bytes 18..22 -> col 7..11 on line 1).
        let x = text_bounds.x + 90.0;
        let y = text_bounds.y + 30.0;

        // Click 1: caret at byte 20.
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(x, y), PointerEventKind::Down);
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(x, y), PointerEventKind::Up);
        assert_eq!(state.selection(), (20, 20));

        // Click 2: double-click selects "word" (18..22).
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(x, y), PointerEventKind::Down);
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(x, y), PointerEventKind::Up);
        assert_eq!(state.selection(), (18, 22));

        // Click 3: triple-click selects line 1 ("second word here", 11..27).
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(x, y), PointerEventKind::Down);
        assert_eq!(state.selection(), (11, 27));

        // Dragging down onto line 2 extends line-by-line to end of line 2 (38).
        let mut drag_down = PointerEvent::new(text_bounds.x + 30.0, text_bounds.y + 50.0);
        drag_down.buttons_down = 1;
        tree.handle_pointer_event(&mut ctx, drag_down, PointerEventKind::Move);
        assert_eq!(state.selection(), (11, 38));

        tree.handle_pointer_event(&mut ctx, PointerEvent::new(x, y), PointerEventKind::Up);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn text_area_forwards_theme_letter_spacing_monospace_and_font_features() {
        let custom = crate::theme::CustomTheme::from_toml(
            r#"
base = "frosted"
monospace_font_family = "JetBrains Mono"

[type_scale.ramp.control]
size = 14.0
weight = "label"
line_height = 1.2
letter_spacing = 0.75
density_step = 1.0
"#,
        )
        .expect("custom theme");

        let state = TextFieldState::new("let x = 0;");
        let view = text_area(&state)
            .key("code-area")
            .theme(&custom)
            .monospace()
            .font_features(lumina::FontFeatures::new().disable_ligatures())
            .build();

        fn find_by_key<'a>(view: &'a lumina::View, key: &str) -> Option<&'a lumina::View> {
            if view.get_key() == Some(key) {
                return Some(view);
            }
            view.child_views().iter().find_map(|c| find_by_key(c, key))
        }
        let tc = find_by_key(&view, "code-area-text")
            .and_then(|v| v.text_content())
            .expect("text content");
        assert!((tc.letter_spacing - 0.75).abs() < 1e-4);
        assert_eq!(tc.font_family.as_deref(), Some("JetBrains Mono"));
        assert_eq!(
            tc.font_features,
            Some(lumina::FontFeatures::new().disable_ligatures())
        );
    }

    #[test]
    fn spellcheck_disabled_by_default_emits_no_error_spans() {
        let state = TextFieldState::new("Teh quik brwn fox");
        let view = text_area(&state).key("no-spell").build();
        let tc = view
            .child_views()
            .iter()
            .find(|c| c.get_key() == Some("no-spell-text"))
            .and_then(View::text_content)
            .expect("text content");
        assert!(tc.spans.is_empty());
    }

    #[test]
    fn spellcheck_replaces_misspelled_range_cleanly_in_state() {
        let state = TextFieldState::new("Teh quik fox");
        assert!(state.replace_byte_range(4, 8, "quick"));
        assert_eq!(state.get(), "Teh quick fox");
        assert_eq!(state.cursor(), 9);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn spellcheck_enabled_flags_misspelled_words_and_applies_macos_suggestion() {
        let state = TextFieldState::new("Teh quik brwn fox");
        let view = text_area(&state).key("spell-area").spellcheck(true).build();
        let tc = view
            .child_views()
            .iter()
            .find(|c| c.get_key() == Some("spell-area-text"))
            .and_then(View::text_content)
            .expect("text content");

        // On macOS with live AppleSpell XPC access, misspellings produce dotted
        // error underlines; if running under an XPC-restricted sandbox, ranges
        // may be empty without panicking.
        let ranges = state.spellcheck_ranges("Teh quik brwn fox");
        assert_eq!(tc.spans.len(), ranges.len());
        for span in &tc.spans {
            assert!(span.style.underline);
            assert_eq!(span.style.underline_style, lumina::UnderlineStyle::Dotted);
            assert!(span.style.underline_color.is_some());
        }

        if let Some(quik) = ranges
            .iter()
            .find(|r| &"Teh quik brwn fox"[r.start..r.end] == "quik")
            .copied()
        {
            let guesses = lumina::SpellChecker::guesses("Teh quik brwn fox", quik, Some("en_US"));
            let replacement = guesses
                .into_iter()
                .find(|g| g.eq_ignore_ascii_case("quick"))
                .expect("macOS NSSpellChecker should suggest 'quick' for 'quik'");
            assert!(state.replace_byte_range(quik.start, quik.end, &replacement));
            assert_eq!(state.get(), format!("Teh {replacement} brwn fox"));
        }
    }
}
