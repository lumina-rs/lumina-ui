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
    AlignItems, Color, CursorStyle, EventResult, ImeEvent, JustifyContent, KeyEvent,
    PointerEvent, Style, StyleOverride, Transition, View,
};

#[cfg(feature = "a11y")]
use lumina::Role;

use lumina::text::{
    match_text_edit_action, next_grapheme, next_word, prev_grapheme, prev_word,
    line_start, line_end, TextEditAction,
};

use crate::theme::{ControlShape, FocusIndicatorStyle, TextFieldVariant, Theme, ThemeContext};
use crate::widgets::generate_widget_key;
use crate::widgets::text_input::TextFieldState;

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
    selection_text_color: Color,
    font_size: f32,
    line_height: f32,
    focus_ring_width: f32,
    focus_ring_color: Color,
    font_family: String,

    // Platform abstractions
    text_field_variant: TextFieldVariant,
    control_shape: ControlShape,
    density_scale: f32,
    spring_response: f32,
    spring_damping: f32,
    focus_style: FocusIndicatorStyle,
}

impl TextAreaThemeData {
    fn from_theme(theme: &dyn Theme) -> Self {
        theme.text_input().debug_validate();
        let ti = theme.text_input();
        let colors = theme.colors();
        let fr = theme.focus_ring();
        let motion = theme.motion_profile();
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
            selection_text_color: ti.text_color.unwrap_or(colors.text),
            font_size: ti.font_size,
            line_height: ti.font_size * ti.line_height_multiplier.unwrap_or(theme.type_scale().line_height),
            focus_ring_width: fr.width,
            focus_ring_color: fr.color,
            font_family: theme.font_family().to_string(),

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
// Multi-line cursor helpers
// =============================================================================

/// Find the line number and column for a byte offset in text.
fn cursor_line_col(text: &str, cursor: usize) -> (usize, usize) {
    let safe = cursor.min(text.len());
    let before = &text[..safe];
    let line = before.matches('\n').count();
    let last_nl = before.rfind('\n').map(|p| p + 1).unwrap_or(0);
    let col = safe - last_nl;
    (line, col)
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
    on_change: Option<Box<dyn Fn(&str) + 'static>>,
    theme_data: Option<TextAreaThemeData>,
    key: String,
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
            on_change: None,
            theme_data: None,
            key: generate_widget_key("text-area"),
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

    /// Sets a callback invoked when the text value changes.
    pub fn on_change<F: Fn(&str) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Box::new(f));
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

    /// Builds the text area into a [`View`].
    pub fn build(mut self) -> View {
        let td = self.theme_data.take().unwrap_or_else(||
            TextAreaThemeData::from_theme(&*ThemeContext::current_theme())
        );
        let state = self.state;
        let disabled = self.disabled;
        let key = self.key;
        let placeholder = self.placeholder;
        let rows = self.rows;
        let max_rows = self.max_rows;

        let focused = self.focused || state.focused_signal().get();
        let cursor_visible = focused && !disabled && state.cursor_visible(td.cursor_blink_ms);

        // Read current text and cursor position
        let (text, cursor_pos, is_composing, display_text) = state.with_field_ref(|f| {
            (
                f.text().to_string(),
                f.cursor(),
                f.is_composing(),
                f.display_text().to_string(),
            )
        });

        let show_placeholder = text.is_empty() && !is_composing;

        // --- Dimensions ---
        let density = td.density_scale;
        let line_h = td.line_height * density;
        let pad_v = td.padding_v * density;
        let pad_h = td.padding_h * density;

        // Compute height: fixed rows, or auto-grow up to max_rows
        let content_lines = display_text.matches('\n').count() + 1;
        let visible_rows = if let Some(max) = max_rows {
            content_lines.max(rows).min(max)
        } else {
            rows
        };
        let container_height = (visible_rows as f32 * line_h) + (pad_v * 2.0);

        // Scroll offset: ensure cursor line is visible
        let (cursor_line, _cursor_col) = cursor_line_col(&display_text, cursor_pos.min(display_text.len()));
        let viewport_lines = visible_rows;
        // Simple scroll: track which line offset shows at top
        // We compute scroll_top_line so cursor_line is in view
        let scroll_top_line = {
            // Default: try to keep existing scroll position (stateless here, so
            // compute from cursor position)
            if cursor_line >= viewport_lines {
                cursor_line - viewport_lines + 1
            } else {
                0
            }
        };

        // --- Container style ---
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
            ControlShape::Pill => 12.0, // text areas shouldn't be pill-shaped
            ControlShape::Sharp => 0.0,
            ControlShape::Squircle { radius } => radius,
        };

        let mut container_style = Style::new()
            .width_percent(100.0)
            .height(container_height)
            .padding_edges(pad_v, pad_h, pad_v, pad_h)
            .column()
            .align(AlignItems::Stretch)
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

        // --- Content children ---
        let text_style = Style::new()
            .text_color(text_col)
            .pointer_events(false);

        let children = if show_placeholder && !focused {
            let ph_color = if disabled {
                td.placeholder_color.with_alpha(td.placeholder_color.a * 0.5)
            } else {
                td.placeholder_color
            };
            vec![View::new()
                .text(&placeholder)
                .font_size(td.font_size)
                .font_family(&td.font_family)
                .style(
                    Style::new()
                        .text_color(ph_color)
                        .pointer_events(false)
                        .height(line_h),
                )]
        } else {
            // Split text by newlines and render each line
            let lines: Vec<&str> = display_text.split('\n').collect();
            let selection = state.with_field_ref(|f| f.selection());
            let has_selection = selection.anchor != selection.active;

            // Only render visible lines (scroll window)
            let end_line = (scroll_top_line + viewport_lines).min(lines.len());
            let visible_lines = &lines[scroll_top_line..end_line];

            let mut line_views: Vec<View> = Vec::with_capacity(visible_lines.len());

            // Compute byte offset for each visible line
            let mut byte_offset = 0usize;
            for i in 0..scroll_top_line {
                byte_offset += lines[i].len() + 1; // +1 for '\n'
            }

            for (rel_idx, line_text) in visible_lines.iter().enumerate() {
                let abs_line = scroll_top_line + rel_idx;
                let line_byte_start = byte_offset;
                let line_byte_end = line_byte_start + line_text.len();

                let is_cursor_line = cursor_pos >= line_byte_start
                    && cursor_pos <= line_byte_end
                    && abs_line == cursor_line;

                let line_view = if is_cursor_line && focused && !disabled {
                    // This line has the cursor — use split-text approach
                    let cursor_in_line = cursor_pos - line_byte_start;
                    build_cursor_line(
                        line_text,
                        cursor_in_line,
                        cursor_visible,
                        has_selection,
                        &selection,
                        line_byte_start,
                        &td,
                        &text_style,
                        line_h,
                    )
                } else if has_selection && focused && !disabled {
                    // Check if this line has selection
                    let sel_start = selection.anchor.min(selection.active);
                    let sel_end = selection.anchor.max(selection.active);

                    if sel_end > line_byte_start && sel_start < line_byte_end {
                        // Partial or full selection on this line
                        let local_sel_start = sel_start.saturating_sub(line_byte_start).min(line_text.len());
                        let local_sel_end = sel_end.saturating_sub(line_byte_start).min(line_text.len());
                        build_selected_line(
                            line_text,
                            local_sel_start,
                            local_sel_end,
                            &td,
                            &text_style,
                            line_h,
                        )
                    } else {
                        build_plain_line(line_text, &td, &text_style, line_h)
                    }
                } else {
                    build_plain_line(line_text, &td, &text_style, line_h)
                };

                line_views.push(line_view);
                byte_offset = line_byte_end + 1; // +1 for '\n'
            }

            // If empty but focused, show cursor on empty first line
            if line_views.is_empty() && focused && !disabled {
                let mut parts = Vec::new();
                if cursor_visible {
                    parts.push(View::new().style(
                        Style::new()
                            .width(td.cursor_width)
                            .height(td.font_size)
                            .background(td.cursor_color)
                            .flex_shrink(0.0)
                            .pointer_events(false),
                    ));
                }
                line_views.push(
                    View::new()
                        .style(Style::new().row().align(AlignItems::Center).height(line_h))
                        .children(parts),
                );
            }

            line_views
        };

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

        let mut area_view = View::new()
            .style(final_style)
            .key(key.clone())
            .focusable(!disabled)
            .focused_style(StyleOverride::new())
            .transition(Transition::response(td.spring_response, td.spring_damping))
            .children(children);

        // --- Event handlers ---
        if !disabled {
            let on_change: Option<Rc<dyn Fn(&str)>> =
                self.on_change.map(|f| Rc::from(f) as Rc<dyn Fn(&str)>);

            // Keyboard input
            area_view = area_view.on_key_down({
                let state = state.clone();
                let on_change = on_change.clone();
                move |event: &KeyEvent| {
                    match event {
                        KeyEvent::Char { ch, modifiers } => {
                            if modifiers.meta || modifiers.ctrl {
                                return EventResult::Propagate;
                            }
                            if ch.is_control() {
                                return EventResult::Propagate;
                            }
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
                            ) {
                                let handled = apply_multiline_edit_action(&state, action);
                                if handled {
                                    if let Some(ref cb) = on_change {
                                        cb(&state.get_untracked());
                                    }
                                    EventResult::Consume
                                } else {
                                    EventResult::Propagate
                                }
                            } else {
                                EventResult::Propagate
                            }
                        }
                        _ => EventResult::Propagate,
                    }
                }
            });

            // IME composition
            area_view = area_view.on_ime({
                let state = state.clone();
                let on_change = on_change.clone();
                move |event: &ImeEvent| {
                    state.with_field(|f| {
                        f.handle_ime(event);
                    });
                    if matches!(event, ImeEvent::Commit(_)) {
                        if let Some(ref cb) = on_change {
                            cb(&state.get_untracked());
                        }
                    }
                    EventResult::Consume
                }
            });

            // Click to focus
            area_view = area_view.on_pointer_down({
                let state = state.clone();
                move |_e: &PointerEvent| {
                    let len = state.with_field_ref(|f| f.text().len());
                    state.with_field(|f| f.set_cursor(len));
                    EventResult::Consume
                }
            });

            // Focus/blur tracking
            area_view = area_view.on_focus({
                let focused = state.focused_signal();
                move || {
                    focused.set(true);
                    EventResult::Propagate
                }
            });
            area_view = area_view.on_blur({
                let focused = state.focused_signal();
                move || {
                    focused.set(false);
                    EventResult::Propagate
                }
            });
        }

        #[cfg(feature = "a11y")]
        {
            area_view = area_view
                .role(Role::TextField)
                .label(if text.is_empty() { &placeholder } else { &text })
                .a11y_disabled(disabled);
        }

        area_view
    }
}

impl From<TextArea> for View {
    fn from(ta: TextArea) -> View {
        ta.build()
    }
}

// =============================================================================
// Line rendering helpers
// =============================================================================

fn build_plain_line(
    line_text: &str,
    td: &TextAreaThemeData,
    text_style: &Style,
    line_h: f32,
) -> View {
    if line_text.is_empty() {
        // Empty line still takes up vertical space
        View::new().style(Style::new().height(line_h))
    } else {
        View::new()
            .style(Style::new().row().align(AlignItems::Center).height(line_h))
            .children(vec![
                View::new()
                    .text(line_text)
                    .font_size(td.font_size)
                    .font_family(&td.font_family)
                    .style(text_style.clone()),
            ])
    }
}

fn build_cursor_line(
    line_text: &str,
    cursor_in_line: usize,
    cursor_visible: bool,
    has_selection: bool,
    selection: &lumina::text::TextSelection,
    line_byte_start: usize,
    td: &TextAreaThemeData,
    text_style: &Style,
    line_h: f32,
) -> View {
    let safe_cursor = cursor_in_line.min(line_text.len());
    let mut parts: Vec<View> = Vec::with_capacity(5);

    if has_selection {
        let sel_start = selection.anchor.min(selection.active);
        let sel_end = selection.anchor.max(selection.active);
        let local_sel_start = sel_start.saturating_sub(line_byte_start).min(line_text.len());
        let local_sel_end = sel_end.saturating_sub(line_byte_start).min(line_text.len());

        let pre_sel = &line_text[..local_sel_start];
        let selected = &line_text[local_sel_start..local_sel_end];
        let post_sel = &line_text[local_sel_end..];

        if !pre_sel.is_empty() {
            parts.push(
                View::new()
                    .text(pre_sel)
                    .font_size(td.font_size)
                    .font_family(&td.font_family)
                    .style(text_style.clone()),
            );
        }
        if !selected.is_empty() {
            parts.push(
                View::new()
                    .text(selected)
                    .font_size(td.font_size)
                    .font_family(&td.font_family)
                    .style(
                        text_style
                            .clone()
                            .background(td.selection_color)
                            .text_color(td.selection_text_color),
                    ),
            );
        }
        if cursor_visible {
            parts.push(View::new().style(
                Style::new()
                    .width(td.cursor_width)
                    .height(td.font_size)
                    .background(td.cursor_color)
                    .flex_shrink(0.0)
                    .pointer_events(false),
            ));
        }
        if !post_sel.is_empty() {
            parts.push(
                View::new()
                    .text(post_sel)
                    .font_size(td.font_size)
                    .font_family(&td.font_family)
                    .style(text_style.clone()),
            );
        }
    } else {
        let (before, after) = line_text.split_at(safe_cursor);

        if !before.is_empty() {
            parts.push(
                View::new()
                    .text(before)
                    .font_size(td.font_size)
                    .font_family(&td.font_family)
                    .style(text_style.clone()),
            );
        }
        if cursor_visible {
            parts.push(View::new().style(
                Style::new()
                    .width(td.cursor_width)
                    .height(td.font_size)
                    .background(td.cursor_color)
                    .flex_shrink(0.0)
                    .pointer_events(false),
            ));
        }
        if !after.is_empty() {
            parts.push(
                View::new()
                    .text(after)
                    .font_size(td.font_size)
                    .font_family(&td.font_family)
                    .style(text_style.clone()),
            );
        }
    }

    View::new()
        .style(Style::new().row().align(AlignItems::Center).height(line_h))
        .children(parts)
}

fn build_selected_line(
    line_text: &str,
    local_sel_start: usize,
    local_sel_end: usize,
    td: &TextAreaThemeData,
    text_style: &Style,
    line_h: f32,
) -> View {
    let pre = &line_text[..local_sel_start];
    let selected = &line_text[local_sel_start..local_sel_end];
    let post = &line_text[local_sel_end..];

    let mut parts: Vec<View> = Vec::with_capacity(3);
    if !pre.is_empty() {
        parts.push(
            View::new()
                .text(pre)
                .font_size(td.font_size)
                .font_family(&td.font_family)
                .style(text_style.clone()),
        );
    }
    if !selected.is_empty() {
        parts.push(
            View::new()
                .text(selected)
                .font_size(td.font_size)
                .font_family(&td.font_family)
                .style(
                    text_style
                        .clone()
                        .background(td.selection_color)
                        .text_color(td.selection_text_color),
                ),
        );
    }
    if !post.is_empty() {
        parts.push(
            View::new()
                .text(post)
                .font_size(td.font_size)
                .font_family(&td.font_family)
                .style(text_style.clone()),
        );
    }

    View::new()
        .style(Style::new().row().align(AlignItems::Center).height(line_h))
        .children(parts)
}

// =============================================================================
// Multi-line edit action dispatch
// =============================================================================

/// Applies a [`TextEditAction`] to the text field state for multi-line editing.
///
/// Unlike the single-line version, this handles Enter (inserts newline),
/// Up/Down (moves between logical lines), and Tab (inserts spaces).
fn apply_multiline_edit_action(
    state: &TextFieldState,
    action: TextEditAction,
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
                let new_pos = cursor_up_logical(f.text(), f.cursor());
                f.set_cursor(new_pos);
            });
            true
        }
        TextEditAction::Down => {
            state.with_field(|f| {
                let new_pos = cursor_down_logical(f.text(), f.cursor());
                f.set_cursor(new_pos);
            });
            true
        }
        TextEditAction::SelectUp => {
            state.with_field(|f| {
                let sel = f.selection();
                let new_active = cursor_up_logical(f.text(), sel.active);
                f.set_selection(sel.anchor, new_active);
            });
            true
        }
        TextEditAction::SelectDown => {
            state.with_field(|f| {
                let sel = f.selection();
                let new_active = cursor_down_logical(f.text(), sel.active);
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
        #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
        TextEditAction::Copy => {
            state.with_field(|f| {
                if let Ok(mut clip) = lumina::Clipboard::new() {
                    let _ = f.copy(&mut clip);
                }
            });
            true
        }
        #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
        TextEditAction::Cut => {
            state.with_field(|f| {
                if let Ok(mut clip) = lumina::Clipboard::new() {
                    let _ = f.cut(&mut clip);
                }
            });
            true
        }
        #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
        TextEditAction::Paste => {
            state.with_field(|f| {
                if let Ok(mut clip) = lumina::Clipboard::new() {
                    let _ = f.paste(&mut clip);
                }
            });
            true
        }
        #[cfg(not(all(feature = "desktop", not(target_arch = "wasm32"))))]
        TextEditAction::Copy | TextEditAction::Cut | TextEditAction::Paste => false,

        // --- Undo/Redo ---
        TextEditAction::Undo => {
            state.with_field(|f| { f.undo(); });
            true
        }
        TextEditAction::Redo => {
            state.with_field(|f| { f.redo(); });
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
    fn cursor_line_col_first_line() {
        let (line, col) = cursor_line_col("hello\nworld", 3);
        assert_eq!(line, 0);
        assert_eq!(col, 3);
    }

    #[test]
    fn cursor_line_col_second_line() {
        let (line, col) = cursor_line_col("hello\nworld", 8);
        assert_eq!(line, 1);
        assert_eq!(col, 2);
    }

    #[test]
    fn cursor_line_col_at_newline() {
        let (line, col) = cursor_line_col("hello\nworld", 5);
        assert_eq!(line, 0);
        assert_eq!(col, 5);
    }

    #[test]
    fn cursor_line_col_start_of_second_line() {
        let (line, col) = cursor_line_col("hello\nworld", 6);
        assert_eq!(line, 1);
        assert_eq!(col, 0);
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
        apply_multiline_edit_action(&state, TextEditAction::InsertNewline);
        assert_eq!(state.get(), "hello\n");
    }

    #[test]
    fn insert_tab_action() {
        let state = TextFieldState::new("hello");
        state.with_field(|f| f.set_cursor(5));
        apply_multiline_edit_action(&state, TextEditAction::InsertTab);
        assert_eq!(state.get(), "hello    ");
    }

    #[test]
    fn up_down_movement() {
        let state = TextFieldState::new("line 1\nline 2\nline 3");
        // Cursor starts at end (pos 20)
        apply_multiline_edit_action(&state, TextEditAction::Up);
        // Should move from line 3 to line 2, preserving column
        let pos = state.cursor();
        let (line, _) = cursor_line_col("line 1\nline 2\nline 3", pos);
        assert_eq!(line, 1);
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
}
