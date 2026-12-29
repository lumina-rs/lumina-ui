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
// Scoped caret blink tick
// =============================================================================

/// Subscribes the current reactive scope (a focused text widget's caret
/// component) to caret blink phase updates.
pub(crate) fn track_caret_blink() {
    crate::window_scope::with_ambient(|ambient| {
        let _ = ambient.caret_blink_tick.get();
    });
}

/// Advances the caret blink tick, waking only the focused text widget's scoped
/// caret component.
#[cfg(any(feature = "app-runner", test))]
pub(crate) fn advance_caret_blink() {
    crate::window_scope::with_ambient(|ambient| {
        ambient.caret_blink_tick.update(|t| *t = t.wrapping_add(1));
    });
}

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

// =============================================================================
// Shared right-click spellcheck context menu (`text_input` & `text_area`)
// =============================================================================

/// Attaches the native spellcheck right-click context menu (top suggestions,
/// `"Ignore Word"`, `"Learn Word"`, plus standard Cut/Copy/Paste/Select All
/// actions) to a text-entry view.
#[cfg(feature = "overlays")]
pub(crate) fn attach_spellcheck_context_menu(
    view: lumina::View,
    key: &str,
    text_key: &str,
    state: &TextFieldState,
    on_change: Option<std::rc::Rc<dyn Fn(&str)>>,
    multiline: bool,
) -> lumina::View {
    use std::rc::Rc;

    use crate::overlay::{ContextMenuRegistration, OverlayRegistration};
    use crate::theme::ThemeContext;
    use crate::widgets::{MenuEntry, menu, menu_item, menu_separator};

    let (menu_visible, menu_pos, menu_target) = state.spell_menu_signals();
    let ctx_theme = ThemeContext::current_theme().context_menu();
    let menu_id = format!("{key}::spellcheck-menu");
    let text_key_owned = text_key.to_string();

    let menu_content = {
        let state = state.clone();
        let on_change = on_change.clone();
        let text_key = text_key_owned.clone();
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
                            let mode = if multiline {
                                EditMode::MultiLine {
                                    text_key: &text_key,
                                }
                            } else {
                                EditMode::SingleLine {
                                    on_submit: None,
                                    text_key: Some(&text_key),
                                }
                            };
                            if apply_edit_action(&state, action, mode)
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

    view.user_data(registration).on_context_menu({
        let state = state.clone();
        let text_key = text_key_owned;
        move |e: &lumina::PointerEvent| {
            let current_text = state.get_untracked();
            let ranges = state.spellcheck_ranges(&current_text);
            let byte_idx =
                crate::text_hit_test(&text_key, e.x, e.y).unwrap_or_else(|| state.cursor());
            let hit = ranges.into_iter().find(|r| r.contains_offset(byte_idx));
            menu_target.set(hit);
            menu_pos.set((e.x, e.y));
            menu_visible.set(true);
            EventResult::Consume
        }
    })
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

    fn caret_alpha_for_key(tree: &lumina::ViewTree, key: &str) -> f32 {
        let id = tree
            .id_for_key(key)
            .unwrap_or_else(|| panic!("missing key {key}"));
        tree.view_at(id)
            .and_then(|v| v.text_content())
            .and_then(|tc| tc.edit_info.as_ref())
            .and_then(|ei| ei.caret.as_ref())
            .map_or_else(|| panic!("missing CaretInfo on {key}"), |c| c.color.alpha())
    }

    #[test]
    fn scoped_blink_toggles_text_input_caret_with_zero_root_rebuilds() {
        use std::cell::{Cell, RefCell};
        use std::rc::Rc;
        use std::time::Duration;

        use crate::widgets::{TextFieldState, text_input};
        use lumina::{Effect, View, ViewTree};

        let focused_state = TextFieldState::new("hello");
        focused_state.focused_signal().set(true);
        let empty_focused_state = TextFieldState::new("");
        empty_focused_state.focused_signal().set(true);
        let unfocused_state = TextFieldState::new("idle");

        let root_builds = Rc::new(Cell::new(0usize));
        let built: Rc<RefCell<Option<View>>> = Rc::new(RefCell::new(None));

        let _root_effect = Effect::new({
            let focused_state = focused_state.clone();
            let empty_focused_state = empty_focused_state.clone();
            let unfocused_state = unfocused_state.clone();
            let root_builds = Rc::clone(&root_builds);
            let built = Rc::clone(&built);
            move || {
                root_builds.set(root_builds.get() + 1);
                let root = View::new()
                    .style(Style::new().column().width(320.0).height(200.0))
                    .children(vec![
                        text_input(&focused_state).key("ti-focused").build(),
                        text_input(&empty_focused_state)
                            .key("ti-empty")
                            .placeholder("Type here")
                            .build(),
                        text_input(&unfocused_state).key("ti-idle").build(),
                    ]);
                *built.borrow_mut() = Some(root);
            }
        });

        let mut tree =
            ViewTree::new(built.borrow_mut().take().expect("initial root")).expect("tree");
        crate::component::sync_components(&tree);
        assert_eq!(root_builds.get(), 1);
        assert!(caret_alpha_for_key(&tree, "ti-focused-text") > 0.0);
        assert!(caret_alpha_for_key(&tree, "ti-empty-text") > 0.0);

        // Move past the first 530 ms blink interval (off phase) and advance blink tick.
        focused_state.backdate_activity_for_test(Duration::from_millis(600));
        empty_focused_state.backdate_activity_for_test(Duration::from_millis(600));
        advance_caret_blink();
        let patched = crate::component::process_partial_updates(&mut tree, |k, e| {
            panic!("patch_subtree({k}) failed: {e}")
        });
        assert_eq!(root_builds.get(), 1, "caret blink must not rebuild root");
        assert_eq!(patched, 2, "only focused text leaves should patch");
        assert_eq!(caret_alpha_for_key(&tree, "ti-focused-text"), 0.0);
        assert_eq!(caret_alpha_for_key(&tree, "ti-empty-text"), 0.0);

        // Move into the next on-phase (2 * 530 ms = 1060 ms) and advance blink tick.
        focused_state.backdate_activity_for_test(Duration::from_millis(1100));
        empty_focused_state.backdate_activity_for_test(Duration::from_millis(1100));
        advance_caret_blink();
        let patched = crate::component::process_partial_updates(&mut tree, |k, e| {
            panic!("patch_subtree({k}) failed: {e}")
        });
        assert_eq!(root_builds.get(), 1, "caret blink must not rebuild root");
        assert_eq!(patched, 2);
        assert!(caret_alpha_for_key(&tree, "ti-focused-text") > 0.0);
        assert!(caret_alpha_for_key(&tree, "ti-empty-text") > 0.0);
    }

    #[test]
    fn scoped_blink_toggles_text_area_caret_with_zero_root_rebuilds() {
        use std::cell::{Cell, RefCell};
        use std::rc::Rc;
        use std::time::Duration;

        use crate::widgets::{TextFieldState, text_area};
        use lumina::{Effect, View, ViewTree};

        let filled_state = TextFieldState::new("line 1\nline 2");
        filled_state.focused_signal().set(true);
        let empty_state = TextFieldState::new("");
        empty_state.focused_signal().set(true);

        let root_builds = Rc::new(Cell::new(0usize));
        let built: Rc<RefCell<Option<View>>> = Rc::new(RefCell::new(None));

        let _root_effect = Effect::new({
            let filled_state = filled_state.clone();
            let empty_state = empty_state.clone();
            let root_builds = Rc::clone(&root_builds);
            let built = Rc::clone(&built);
            move || {
                root_builds.set(root_builds.get() + 1);
                let root = View::new()
                    .style(Style::new().column().width(320.0).height(240.0))
                    .children(vec![
                        text_area(&filled_state).key("ta-filled").build(),
                        text_area(&empty_state)
                            .key("ta-empty")
                            .placeholder("Notes")
                            .build(),
                    ]);
                *built.borrow_mut() = Some(root);
            }
        });

        let mut tree =
            ViewTree::new(built.borrow_mut().take().expect("initial root")).expect("tree");
        crate::component::sync_components(&tree);
        assert_eq!(root_builds.get(), 1);
        assert!(caret_alpha_for_key(&tree, "ta-filled-text") > 0.0);
        assert!(caret_alpha_for_key(&tree, "ta-empty-text") > 0.0);

        filled_state.backdate_activity_for_test(Duration::from_millis(600));
        empty_state.backdate_activity_for_test(Duration::from_millis(600));
        advance_caret_blink();
        let patched = crate::component::process_partial_updates(&mut tree, |k, e| {
            panic!("patch_subtree({k}) failed: {e}")
        });
        assert_eq!(root_builds.get(), 1, "TextArea blink must not rebuild root");
        assert_eq!(patched, 2);
        assert_eq!(caret_alpha_for_key(&tree, "ta-filled-text"), 0.0);
        assert_eq!(caret_alpha_for_key(&tree, "ta-empty-text"), 0.0);

        filled_state.backdate_activity_for_test(Duration::from_millis(1100));
        empty_state.backdate_activity_for_test(Duration::from_millis(1100));
        advance_caret_blink();
        let patched = crate::component::process_partial_updates(&mut tree, |k, e| {
            panic!("patch_subtree({k}) failed: {e}")
        });
        assert_eq!(root_builds.get(), 1);
        assert_eq!(patched, 2);
        assert!(caret_alpha_for_key(&tree, "ta-filled-text") > 0.0);
        assert!(caret_alpha_for_key(&tree, "ta-empty-text") > 0.0);
    }

    #[test]
    fn scoped_blink_toggles_number_input_caret_with_zero_root_rebuilds() {
        use std::cell::{Cell, RefCell};
        use std::rc::Rc;
        use std::time::Duration;

        use crate::widgets::{NumberInputState, number_input};
        use lumina::{Effect, View, ViewTree};

        let state = NumberInputState::new(42.0);
        state.start_editing_for_test(0);

        let root_builds = Rc::new(Cell::new(0usize));
        let built: Rc<RefCell<Option<View>>> = Rc::new(RefCell::new(None));

        let _root_effect = Effect::new({
            let state = state.clone();
            let root_builds = Rc::clone(&root_builds);
            let built = Rc::clone(&built);
            move || {
                root_builds.set(root_builds.get() + 1);
                let root = View::new()
                    .style(Style::new().column().width(240.0).height(80.0))
                    .child(number_input(&state).key("ni-edit").build());
                *built.borrow_mut() = Some(root);
            }
        });

        let mut tree =
            ViewTree::new(built.borrow_mut().take().expect("initial root")).expect("tree");
        crate::component::sync_components(&tree);
        assert_eq!(root_builds.get(), 1);
        assert!(caret_alpha_for_key(&tree, "ni-edit-text") > 0.0);

        state.backdate_activity_for_test(Duration::from_millis(600));
        advance_caret_blink();
        let patched = crate::component::process_partial_updates(&mut tree, |k, e| {
            panic!("patch_subtree({k}) failed: {e}")
        });
        assert_eq!(
            root_builds.get(),
            1,
            "NumberInput blink must not rebuild root"
        );
        assert_eq!(patched, 1);
        assert_eq!(caret_alpha_for_key(&tree, "ni-edit-text"), 0.0);

        state.backdate_activity_for_test(Duration::from_millis(1100));
        advance_caret_blink();
        let patched = crate::component::process_partial_updates(&mut tree, |k, e| {
            panic!("patch_subtree({k}) failed: {e}")
        });
        assert_eq!(root_builds.get(), 1);
        assert_eq!(patched, 1);
        assert!(caret_alpha_for_key(&tree, "ni-edit-text") > 0.0);
    }

    #[test]
    fn scoped_blink_toggles_code_editor_caret_with_zero_root_rebuilds() {
        use std::cell::{Cell, RefCell};
        use std::rc::Rc;
        use std::time::Duration;

        use crate::widgets::{CodeEditorState, code_editor};
        use lumina::{Effect, View, ViewTree};

        let state = CodeEditorState::new("fn main() {}\n");
        state.set_focused(true);

        let root_builds = Rc::new(Cell::new(0usize));
        let built: Rc<RefCell<Option<View>>> = Rc::new(RefCell::new(None));

        let _root_effect = Effect::new({
            let state = state.clone();
            let root_builds = Rc::clone(&root_builds);
            let built = Rc::clone(&built);
            move || {
                root_builds.set(root_builds.get() + 1);
                let root = View::new()
                    .style(Style::new().column().width(480.0).height(240.0))
                    .child(code_editor(&state).key("ce-blink").height(200.0).build());
                *built.borrow_mut() = Some(root);
            }
        });

        let mut tree =
            ViewTree::new(built.borrow_mut().take().expect("initial root")).expect("tree");
        crate::component::sync_components(&tree);
        assert_eq!(root_builds.get(), 1);
        assert!(caret_alpha_for_key(&tree, "ce-blink-line-0") > 0.0);

        // CodeEditor stays solid for 2 * blink_ms (1060 ms), then toggles off in [1060, 1590).
        state.backdate_activity_for_test(Duration::from_millis(1200));
        advance_caret_blink();
        let patched = crate::component::process_partial_updates(&mut tree, |k, e| {
            panic!("patch_subtree({k}) failed: {e}")
        });
        assert_eq!(
            root_builds.get(),
            1,
            "CodeEditor blink must not rebuild root"
        );
        assert_eq!(patched, 1);
        assert_eq!(caret_alpha_for_key(&tree, "ce-blink-line-0"), 0.0);

        // Next on-phase in [1590, 2120).
        state.backdate_activity_for_test(Duration::from_millis(1700));
        advance_caret_blink();
        let patched = crate::component::process_partial_updates(&mut tree, |k, e| {
            panic!("patch_subtree({k}) failed: {e}")
        });
        assert_eq!(root_builds.get(), 1);
        assert_eq!(patched, 1);
        assert!(caret_alpha_for_key(&tree, "ce-blink-line-0") > 0.0);
    }
}
