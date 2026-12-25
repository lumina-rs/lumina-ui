//! Shared editing, styling, validation, and IME helpers for text-entry widgets
//! (`text_input`, `text_area`, and `number_input`).

use lumina::text::{
    TextEditAction, line_end, line_start, next_grapheme, next_word, prev_grapheme, prev_word,
};
use lumina::{Color, EventResult, ImeEvent, Key, Modifiers, Radius, Style};
use unicode_segmentation::UnicodeSegmentation;

use crate::theme::{Gloss, TextFieldVariant};
use crate::widgets::text_input::TextFieldState;
use crate::widgets::validation::ValidationResult;

// =============================================================================
// Edit action dispatch
// =============================================================================

/// How a text-entry widget handles actions whose semantics differ between
/// single-line, multi-line, and numeric fields.
pub(crate) enum EditMode<'a> {
    /// Single-line text input: Enter triggers `on_submit`, Up/Down jump to
    /// document start/end, and Tab propagates for focus navigation.
    SingleLine {
        on_submit: Option<&'a dyn Fn(&str)>,
        text_key: Option<&'a str>,
    },
    /// Multi-line text area: Enter inserts `\n`, Tab inserts four spaces, and
    /// Up/Down move between visual rows of `text_key`.
    MultiLine { text_key: &'a str },
    /// Numeric input: line boundaries collapse to document boundaries;
    /// Newline/Tab/Up/Down are handled by the widget itself and return `false`.
    Numeric,
}

/// Maps a responder-chain [`StandardCommand`](lumina::StandardCommand) to the
/// corresponding [`TextEditAction`], returning `None` for unrecognized future
/// command variants.
pub(crate) fn command_to_edit_action(cmd: lumina::StandardCommand) -> Option<TextEditAction> {
    match cmd {
        lumina::StandardCommand::Undo => Some(TextEditAction::Undo),
        lumina::StandardCommand::Redo => Some(TextEditAction::Redo),
        lumina::StandardCommand::Cut => Some(TextEditAction::Cut),
        lumina::StandardCommand::Copy => Some(TextEditAction::Copy),
        lumina::StandardCommand::Paste => Some(TextEditAction::Paste),
        lumina::StandardCommand::SelectAll => Some(TextEditAction::SelectAll),
        _ => None,
    }
}

/// Applies a [`TextEditAction`] to `state` according to `mode`.
///
/// Returns `true` if the action was handled (text or cursor may have changed).
pub(crate) fn apply_edit_action(
    state: &TextFieldState,
    action: TextEditAction,
    mode: EditMode<'_>,
) -> bool {
    let collapse_lines = matches!(mode, EditMode::Numeric);
    let text_key = match mode {
        EditMode::SingleLine { text_key, .. } => text_key,
        EditMode::MultiLine { text_key } => Some(text_key),
        EditMode::Numeric => None,
    };

    match action {
        // --- Cursor movement ---
        TextEditAction::Left => {
            state.with_field(|f| {
                let pos = f.cursor();
                let new = step_horizontal(f.text(), pos, text_key, false);
                if new != pos || f.has_selection() {
                    f.set_cursor(new);
                }
            });
            true
        }
        TextEditAction::Right => {
            state.with_field(|f| {
                let pos = f.cursor();
                let new = step_horizontal(f.text(), pos, text_key, true);
                if new != pos || f.has_selection() {
                    f.set_cursor(new);
                }
            });
            true
        }
        TextEditAction::WordLeft => {
            state.with_field(|f| {
                let new = step_word_horizontal(f.text(), f.cursor(), text_key, false);
                f.set_cursor(new);
            });
            true
        }
        TextEditAction::WordRight => {
            state.with_field(|f| {
                let new = step_word_horizontal(f.text(), f.cursor(), text_key, true);
                f.set_cursor(new);
            });
            true
        }
        TextEditAction::LineStart => {
            state.with_field(|f| {
                let new = if collapse_lines {
                    0
                } else {
                    line_start(f.text(), f.cursor())
                };
                f.set_cursor(new);
            });
            true
        }
        TextEditAction::LineEnd => {
            state.with_field(|f| {
                let new = if collapse_lines {
                    f.text().len()
                } else {
                    line_end(f.text(), f.cursor())
                };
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
                let new_active = step_horizontal(f.text(), sel.active, text_key, false);
                f.set_selection(sel.anchor, new_active);
            });
            true
        }
        TextEditAction::SelectRight => {
            state.with_field(|f| {
                let sel = f.selection();
                let new_active = step_horizontal(f.text(), sel.active, text_key, true);
                f.set_selection(sel.anchor, new_active);
            });
            true
        }
        TextEditAction::SelectWordLeft => {
            state.with_field(|f| {
                let sel = f.selection();
                let new_active = step_word_horizontal(f.text(), sel.active, text_key, false);
                f.set_selection(sel.anchor, new_active);
            });
            true
        }
        TextEditAction::SelectWordRight => {
            state.with_field(|f| {
                let sel = f.selection();
                let new_active = step_word_horizontal(f.text(), sel.active, text_key, true);
                f.set_selection(sel.anchor, new_active);
            });
            true
        }
        TextEditAction::SelectToLineStart => {
            state.with_field(|f| {
                let sel = f.selection();
                let new_active = if collapse_lines {
                    0
                } else {
                    line_start(f.text(), sel.active)
                };
                f.set_selection(sel.anchor, new_active);
            });
            true
        }
        TextEditAction::SelectToLineEnd => {
            state.with_field(|f| {
                let sel = f.selection();
                let new_active = if collapse_lines {
                    f.text().len()
                } else {
                    line_end(f.text(), sel.active)
                };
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
                    let start = if collapse_lines {
                        0
                    } else {
                        line_start(f.text(), pos)
                    };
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
                    let end = if collapse_lines {
                        f.text().len()
                    } else {
                        line_end(f.text(), pos)
                    };
                    f.set_selection(pos, end);
                    f.delete_selection();
                }
            });
            true
        }

        // --- Clipboard ---
        #[cfg(all(
            feature = "clipboard",
            not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))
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
            not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))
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
            not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))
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
            target_os = "ios",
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

        // --- Mode-specific actions ---
        TextEditAction::InsertNewline => match mode {
            EditMode::SingleLine { on_submit, .. } => {
                if let Some(cb) = on_submit {
                    cb(&state.get_untracked());
                }
                true
            }
            EditMode::MultiLine { .. } => {
                state.with_field(|f| {
                    f.insert_char('\n');
                });
                true
            }
            EditMode::Numeric => false,
        },
        TextEditAction::InsertTab => match mode {
            EditMode::MultiLine { .. } => {
                state.with_field(|f| {
                    f.insert_text("    ");
                });
                true
            }
            EditMode::SingleLine { .. } | EditMode::Numeric => false,
        },
        TextEditAction::Up => match mode {
            // A single line has no line above or below it: Up and Down go to
            // its ends, as single-line fields on macOS do, rather than falling
            // through to a list the field sits in.
            EditMode::SingleLine { .. } => {
                state.with_field(|f| f.set_cursor(0));
                true
            }
            EditMode::MultiLine { text_key } => {
                state.with_field(|f| {
                    let new_pos = cursor_vertical(f.text(), f.cursor(), text_key, Vertical::Up);
                    f.set_cursor(new_pos);
                });
                true
            }
            EditMode::Numeric => false,
        },
        TextEditAction::Down => match mode {
            EditMode::SingleLine { .. } => {
                state.with_field(|f| {
                    let len = f.text().len();
                    f.set_cursor(len);
                });
                true
            }
            EditMode::MultiLine { text_key } => {
                state.with_field(|f| {
                    let new_pos = cursor_vertical(f.text(), f.cursor(), text_key, Vertical::Down);
                    f.set_cursor(new_pos);
                });
                true
            }
            EditMode::Numeric => false,
        },
        TextEditAction::SelectUp => match mode {
            EditMode::SingleLine { .. } => {
                state.with_field(|f| {
                    let sel = f.selection();
                    f.set_selection(sel.anchor, 0);
                });
                true
            }
            EditMode::MultiLine { text_key } => {
                state.with_field(|f| {
                    let sel = f.selection();
                    let new_active = cursor_vertical(f.text(), sel.active, text_key, Vertical::Up);
                    f.set_selection(sel.anchor, new_active);
                });
                true
            }
            EditMode::Numeric => false,
        },
        TextEditAction::SelectDown => match mode {
            EditMode::SingleLine { .. } => {
                state.with_field(|f| {
                    let sel = f.selection();
                    let len = f.text().len();
                    f.set_selection(sel.anchor, len);
                });
                true
            }
            EditMode::MultiLine { text_key } => {
                state.with_field(|f| {
                    let sel = f.selection();
                    let new_active =
                        cursor_vertical(f.text(), sel.active, text_key, Vertical::Down);
                    f.set_selection(sel.anchor, new_active);
                });
                true
            }
            EditMode::Numeric => false,
        },
        _ => false,
    }
}

/// Steps one visual grapheme left or right using the shaped layout cache when
/// available and fresh, falling back to direction-aware grapheme stepping.
fn step_horizontal(text: &str, cursor: usize, text_key: Option<&str>, right: bool) -> usize {
    if let Some(key) = text_key
        && let Some(Some(next)) = crate::with_text_geometry(key, |layout| {
            let laid_out_end = layout
                .rows
                .iter()
                .flat_map(|row| row.iter().map(|&(_, b)| b))
                .max()?;
            if laid_out_end != text.len() {
                return None;
            }
            let stepped = if right {
                layout.visual_step_right(cursor)
            } else {
                layout.visual_step_left(cursor)
            };
            Some(stepped.unwrap_or(cursor))
        })
    {
        return next;
    }
    let rtl = crate::current_direction().is_rtl();
    let forward = if rtl { !right } else { right };
    if forward {
        if cursor < text.len() {
            next_grapheme(text, cursor)
        } else {
            cursor
        }
    } else if cursor > 0 {
        prev_grapheme(text, cursor)
    } else {
        cursor
    }
}

/// Steps one word visually left or right based on the shaped paragraph's
/// direction (or ambient layout direction when no layout cache exists).
fn step_word_horizontal(text: &str, cursor: usize, text_key: Option<&str>, right: bool) -> usize {
    let rtl = text_key
        .and_then(|key| crate::with_text_geometry(key, |layout| layout.rtl))
        .unwrap_or_else(|| crate::current_direction().is_rtl());
    let forward = if rtl { !right } else { right };
    if forward {
        next_word(text, cursor)
    } else {
        prev_word(text, cursor)
    }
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

/// Move cursor up one logical line, preserving grapheme column.
pub(crate) fn cursor_up_logical(text: &str, cursor: usize) -> usize {
    let start = line_start(text, cursor);
    if start == 0 {
        return cursor;
    }
    let prev_line_start = line_start(text, start - 1);
    let prev_line_end = line_end(text, prev_line_start);
    let col = text
        .get(start..cursor.min(text.len()))
        .map_or(0, |s| s.graphemes(true).count());
    advance_graphemes(text, prev_line_start, prev_line_end, col)
}

/// Move cursor down one logical line, preserving grapheme column.
pub(crate) fn cursor_down_logical(text: &str, cursor: usize) -> usize {
    let start = line_start(text, cursor);
    let end = line_end(text, cursor);
    if end >= text.len() {
        return cursor;
    }
    let next_line_start = if text.as_bytes().get(end..end + 2) == Some(b"\r\n") {
        end + 2
    } else {
        (end + 1).min(text.len())
    };
    let next_line_end = line_end(text, next_line_start);
    let col = text
        .get(start..cursor.min(text.len()))
        .map_or(0, |s| s.graphemes(true).count());
    advance_graphemes(text, next_line_start, next_line_end, col)
}

/// Advances `col` extended grapheme clusters from `line_start`, stopping at `line_end`.
fn advance_graphemes(text: &str, line_start: usize, line_end: usize, col: usize) -> usize {
    let Some(slice) = text.get(line_start..line_end) else {
        return line_start;
    };
    let mut offset = line_start;
    for grapheme in slice.graphemes(true).take(col) {
        offset += grapheme.len();
    }
    offset
}

/// Whether a key's `Down` types a character into an editor: a character key
/// without Ctrl or Cmd, whose `Char` event carries the text itself.
pub(crate) fn types_character(key: Key, modifiers: &Modifiers) -> bool {
    key.is_character() && !modifiers.ctrl && !modifiers.meta
}

// =============================================================================
// Validation & variant styling helpers
// =============================================================================

/// Resolves the resting border color from the field's validation state and
/// static focus flag.
pub(crate) fn validation_border_color(
    validation: &ValidationResult,
    static_focused: bool,
    disabled: bool,
    border_color: Color,
    focus_border_color: Color,
    error_color: Color,
    warning_color: Color,
) -> Color {
    match validation {
        ValidationResult::Error(_) => error_color,
        ValidationResult::Warning(_) => warning_color,
        ValidationResult::Valid if static_focused && !disabled => focus_border_color,
        ValidationResult::Valid => border_color,
    }
}

/// Resolves `(focus_ring_color, focus_border_color)` for a focused field given
/// its validation state.
pub(crate) fn validation_focus_colors(
    validation: &ValidationResult,
    focus_ring_color: Color,
    focus_border_color: Color,
    error_color: Color,
    warning_color: Color,
) -> (Color, Color) {
    match validation {
        ValidationResult::Error(_) => (error_color.with_alpha(0.4), error_color),
        ValidationResult::Warning(_) => (warning_color.with_alpha(0.4), warning_color),
        ValidationResult::Valid => (focus_ring_color, focus_border_color),
    }
}

/// Scales and filters a text field's gloss: underlined fields are deliberately
/// bodyless, so only boxed variants (`Outlined`, `Filled`) take gloss.
pub(crate) fn resolve_field_gloss(
    gloss: Option<&Gloss>,
    variant: TextFieldVariant,
    density: f32,
    disabled: bool,
) -> Option<Gloss> {
    gloss
        .filter(|_| !matches!(variant, TextFieldVariant::Underlined))
        .map(|g| {
            let g = g.scaled(density);
            if disabled { g.with_opacity(0.5) } else { g }
        })
}

/// Applies `TextFieldVariant`-specific background, border, gloss, and corner
/// radius styling to a text-entry container.
pub(crate) fn apply_text_field_variant(
    container_style: Style,
    variant: TextFieldVariant,
    bg: Color,
    border_width: f32,
    border_col: Color,
    corner_radius: f32,
    field_gloss: Option<&Gloss>,
) -> Style {
    match variant {
        TextFieldVariant::Outlined => {
            let s = container_style
                .border(border_width, border_col)
                .corner_radius(Radius::Px(corner_radius));
            match field_gloss {
                Some(gloss) => gloss.apply(s),
                None => s.background(bg),
            }
        }
        TextFieldVariant::Underlined => container_style
            .background(Color::TRANSPARENT)
            .border_bottom(border_width, border_col)
            .corner_radius(Radius::Px(0.0)),
        TextFieldVariant::Filled => {
            let mut s = container_style.corner_radius(Radius::Px(corner_radius));
            if border_width > 0.0 {
                s = s.border(border_width, border_col);
            }
            match field_gloss {
                Some(gloss) => gloss.apply(s),
                None => s.background(bg),
            }
        }
    }
}

// =============================================================================
// IME dispatch helper
// =============================================================================

/// Applies an [`ImeEvent`] to `state`, runs `after_ime` with the pre-edit text
/// (e.g. password echo tracking), and fires `on_change` when the committed
/// text changed.
pub(crate) fn handle_text_ime(
    state: &TextFieldState,
    event: &ImeEvent,
    on_change: Option<&dyn Fn(&str)>,
    after_ime: impl FnOnce(&str),
) -> EventResult {
    let before = state.get_untracked();
    state.dismiss_touch_selection();
    state.with_field(|f| {
        f.handle_ime(event);
    });
    after_ime(&before);
    let after = state.get_untracked();
    // Every IME event that changes the committed text is a change the app must
    // hear: a composition's commit, and the ReplaceRange a platform edit or a
    // screen reader's SetValue arrives as. A preedit changes only what is
    // displayed, so it notifies nothing.
    if after != before
        && let Some(cb) = on_change
    {
        cb(&after);
    }
    EventResult::Consume
}

// =============================================================================
// Mouse multi-click & drag selection (shared across text_input, text_area,
// number_input)
// =============================================================================

/// Computes the combined selection range when extending a line-anchored drag
/// (`anchor_line`) to the line under `current_offset`.
pub(crate) fn extend_line_drag(
    text: &str,
    anchor_line: (usize, usize),
    current_offset: usize,
    multiline: bool,
    password: bool,
) -> (usize, usize) {
    if !multiline || password {
        return (0, text.len());
    }
    let (cl_start, cl_end) = lumina::api::line_boundary_at(text, current_offset);
    if cl_start < anchor_line.0 {
        (anchor_line.1, cl_start)
    } else if cl_end > anchor_line.1 {
        (anchor_line.0, cl_end)
    } else {
        anchor_line
    }
}

/// Applies a mouse primary-button press (`click_count`: 1 = caret, 2 = word,
/// 3+ = line in multiline fields or all in single-line/password fields) and
/// latches the matching drag granularity on `state`.
pub(crate) fn apply_mouse_pointer_down(
    state: &TextFieldState,
    byte_idx: usize,
    click_count: u8,
    shift: bool,
    multiline: bool,
    password: bool,
) {
    use crate::widgets::text_input::PointerDragMode;
    use crate::widgets::touch_selection::{extend_word_drag, select_word_range};

    let mut drag_mode = PointerDragMode::Char;
    state.with_field(|f| {
        let text = f.text().to_owned();
        let clamped = byte_idx.min(text.len());
        if shift {
            let old_anchor = f.selection().anchor;
            match click_count {
                2 => {
                    let (anchor, active) =
                        extend_word_drag(&text, (old_anchor, old_anchor), clamped, password);
                    f.set_selection(anchor, active);
                    drag_mode = PointerDragMode::Word {
                        anchor_word: (old_anchor, old_anchor),
                    };
                }
                3.. => {
                    let (anchor, active) = extend_line_drag(
                        &text,
                        (old_anchor, old_anchor),
                        clamped,
                        multiline,
                        password,
                    );
                    f.set_selection(anchor, active);
                    drag_mode = PointerDragMode::Line {
                        anchor_line: (old_anchor, old_anchor),
                    };
                }
                _ => {
                    f.set_selection(old_anchor, clamped);
                    drag_mode = PointerDragMode::Char;
                }
            }
        } else {
            match click_count {
                2 => {
                    let (start, end) = select_word_range(&text, clamped, password);
                    f.set_selection(start, end);
                    drag_mode = PointerDragMode::Word {
                        anchor_word: (start, end),
                    };
                }
                3.. => {
                    let (start, end) = if multiline && !password {
                        lumina::api::line_boundary_at(&text, clamped)
                    } else {
                        (0, text.len())
                    };
                    f.set_selection(start, end);
                    drag_mode = PointerDragMode::Line {
                        anchor_line: (start, end),
                    };
                }
                _ => {
                    f.set_cursor(clamped);
                    drag_mode = PointerDragMode::Char;
                }
            }
        }
    });
    state.set_pointer_drag_mode(drag_mode);
}

/// Extends the active mouse drag according to the granularity latched on
/// pointer-down (character, word, or line).
pub(crate) fn apply_mouse_pointer_move(
    state: &TextFieldState,
    byte_idx: usize,
    multiline: bool,
    password: bool,
) {
    use crate::widgets::text_input::PointerDragMode;
    use crate::widgets::touch_selection::extend_word_drag;

    let mode = state.pointer_drag_mode();
    state.with_field(|f| {
        let text = f.text().to_owned();
        let clamped = byte_idx.min(text.len());
        match mode {
            PointerDragMode::Word { anchor_word } => {
                let (anchor, active) = extend_word_drag(&text, anchor_word, clamped, password);
                f.set_selection(anchor, active);
            }
            PointerDragMode::Line { anchor_line } => {
                let (anchor, active) =
                    extend_line_drag(&text, anchor_line, clamped, multiline, password);
                f.set_selection(anchor, active);
            }
            PointerDragMode::None | PointerDragMode::Char => {
                let anchor = f.selection().anchor;
                f.set_selection(anchor, clamped);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn double_click_selects_word_and_extends_word_by_word() {
        let state = TextFieldState::new("hello world again");
        // Double-click inside "world" (bytes 6..11).
        apply_mouse_pointer_down(&state, 8, 2, false, false, false);
        assert_eq!(state.selection(), (6, 11));

        // 1px micro-jitter inside the same word must NOT chop the word selection.
        apply_mouse_pointer_move(&state, 7, false, false);
        assert_eq!(state.selection(), (6, 11));

        // Dragging right into "again" extends to end of "again".
        apply_mouse_pointer_move(&state, 13, false, false);
        assert_eq!(state.selection(), (6, 17));

        // Dragging left into "hello" extends backward while keeping "world" selected.
        apply_mouse_pointer_move(&state, 2, false, false);
        assert_eq!(state.selection(), (11, 0));

        // Releasing clears drag mode so next single-click places caret.
        state.clear_pointer_drag_mode();
        apply_mouse_pointer_down(&state, 3, 1, false, false, false);
        assert_eq!(state.selection(), (3, 3));
    }

    #[test]
    fn triple_click_selects_all_in_single_line_and_line_in_multiline() {
        let single = TextFieldState::new("hello world");
        apply_mouse_pointer_down(&single, 2, 3, false, false, false);
        assert_eq!(single.selection(), (0, 11));
        // Jitter before mouse-up must preserve select-all.
        apply_mouse_pointer_move(&single, 4, false, false);
        assert_eq!(single.selection(), (0, 11));

        let multi = TextFieldState::new("line one\nline two\nline three");
        // Triple-click on "line two" (bytes 9..17).
        apply_mouse_pointer_down(&multi, 12, 3, false, true, false);
        assert_eq!(multi.selection(), (9, 17));
        // Jitter within the line preserves the full line.
        apply_mouse_pointer_move(&multi, 10, true, false);
        assert_eq!(multi.selection(), (9, 17));
        // Dragging down into line three extends line-by-line.
        apply_mouse_pointer_move(&multi, 22, true, false);
        assert_eq!(multi.selection(), (9, 28));
        // Dragging up into line one extends backward line-by-line.
        apply_mouse_pointer_move(&multi, 3, true, false);
        assert_eq!(multi.selection(), (17, 0));
    }

    #[test]
    fn password_double_click_selects_all_without_leaking_word_boundaries() {
        let state = TextFieldState::new("correct horse battery");
        apply_mouse_pointer_down(&state, 9, 2, false, false, true);
        assert_eq!(state.selection(), (0, 21));
        apply_mouse_pointer_move(&state, 3, false, true);
        assert_eq!(state.selection(), (0, 21));
    }

    #[test]
    fn shift_double_click_extends_existing_anchor_by_word() {
        let state = TextFieldState::new("alpha beta gamma");
        apply_mouse_pointer_down(&state, 2, 1, false, false, false);
        assert_eq!(state.selection(), (2, 2));
        apply_mouse_pointer_down(&state, 12, 2, true, false, false);
        assert_eq!(state.selection(), (2, 16));
    }
}
