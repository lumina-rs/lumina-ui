//! Shared editing, styling, validation, and IME helpers for text-entry widgets
//! (`text_input`, `text_area`, and `number_input`).

use lumina::text::{
    TextEditAction, line_end, line_start, next_grapheme, next_word, prev_grapheme, prev_word,
};
use lumina::{Color, EventResult, ImeEvent, Key, Modifiers, Radius, Style};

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
    SingleLine { on_submit: Option<&'a dyn Fn(&str)> },
    /// Multi-line text area: Enter inserts `\n`, Tab inserts four spaces, and
    /// Up/Down move between visual rows of `text_key`.
    MultiLine { text_key: &'a str },
    /// Numeric input: line boundaries collapse to document boundaries;
    /// Newline/Tab/Up/Down are handled by the widget itself and return `false`.
    Numeric,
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

    match action {
        // --- Cursor movement ---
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

        // --- Mode-specific actions ---
        TextEditAction::InsertNewline => match mode {
            EditMode::SingleLine { on_submit } => {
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
pub(crate) fn cursor_up_logical(text: &str, cursor: usize) -> usize {
    let start = line_start(text, cursor);
    if start == 0 {
        return cursor;
    }
    let prev_line_end = start - 1;
    let prev_line_start = line_start(text, prev_line_end);
    let col = cursor - start;
    let prev_line_len = prev_line_end - prev_line_start;
    prev_line_start + col.min(prev_line_len)
}

/// Move cursor down one logical line, preserving column.
pub(crate) fn cursor_down_logical(text: &str, cursor: usize) -> usize {
    let start = line_start(text, cursor);
    let end = line_end(text, cursor);
    if end >= text.len() {
        return cursor;
    }
    let next_line_start = end + 1;
    let next_line_end = line_end(text, next_line_start);
    let col = cursor - start;
    let next_line_len = next_line_end - next_line_start;
    next_line_start + col.min(next_line_len)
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
            let s = container_style.corner_radius(Radius::Px(corner_radius));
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
