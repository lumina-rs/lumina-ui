//! Keyboard, command, IME, pointer hit-test, and bracket-matching helpers for
//! [`code_editor`](super::code_editor).

use lumina::text::{EditDelta, SelectionRange, TextEdit, TextEditAction, match_text_edit_action};
use lumina::{EventResult, ImeEvent, Key, KeyEvent, Modifiers, StandardCommand};

use crate::widgets::text_edit_common::{command_to_edit_action, types_character};
use crate::widgets::touch_selection::{read_clipboard, write_clipboard};

use super::state::{CodeEditorState, bump};

/// Bounded radius (bytes each side) searched for matching `() [] {}` brackets.
const BRACKET_SEARCH_WINDOW: usize = 8 * 1024;

#[derive(Clone, Copy)]
pub(crate) struct EditorInputOptions {
    pub(crate) read_only: bool,
    pub(crate) tab_width: usize,
    pub(crate) insert_spaces: bool,
    pub(crate) viewport_rows: usize,
}

/// Handles a [`KeyEvent`] directed at the focused editor, returning whether the
/// event was consumed plus any [`EditDelta`]s produced.
pub(crate) fn handle_key_event(
    state: &CodeEditorState,
    event: &KeyEvent,
    opts: EditorInputOptions,
) -> (EventResult, Vec<EditDelta>) {
    match event {
        KeyEvent::Char { ch, modifiers } => {
            if modifiers.meta || modifiers.ctrl || ch.is_control() {
                return (EventResult::Propagate, Vec::new());
            }
            if opts.read_only {
                return (EventResult::Consume, Vec::new());
            }
            let mut s = [0u8; 4];
            let txt = ch.encode_utf8(&mut s);
            let deltas = state.edit(|buf| buf.insert(txt));
            (EventResult::Consume, deltas)
        }
        KeyEvent::Down { key, modifiers } => {
            // IDE-specific multi-cursor & navigation chords before standard edit actions.
            if let Some((result, deltas)) = handle_ide_chord(state, *key, modifiers, opts) {
                return (result, deltas);
            }

            if let Some(action) = match_text_edit_action(
                *key,
                modifiers.shift,
                modifiers.ctrl,
                modifiers.alt,
                modifiers.meta,
            ) {
                let (handled, deltas) = apply_editor_action(state, action, opts);
                if handled {
                    return (EventResult::Consume, deltas);
                }
            }

            if types_character(*key, modifiers) {
                (EventResult::Consume, Vec::new())
            } else {
                (EventResult::Propagate, Vec::new())
            }
        }
        _ => (EventResult::Propagate, Vec::new()),
    }
}

/// Handles a responder-chain [`StandardCommand`] (e.g. native macOS Edit menu).
pub(crate) fn handle_standard_command(
    state: &CodeEditorState,
    cmd: StandardCommand,
    opts: EditorInputOptions,
) -> (EventResult, Vec<EditDelta>) {
    let Some(action) = command_to_edit_action(cmd) else {
        return (EventResult::Propagate, Vec::new());
    };
    let (handled, deltas) = apply_editor_action(state, action, opts);
    if handled {
        (EventResult::Consume, deltas)
    } else {
        (EventResult::Propagate, Vec::new())
    }
}

fn handle_ide_chord(
    state: &CodeEditorState,
    key: Key,
    m: &Modifiers,
    opts: EditorInputOptions,
) -> Option<(EventResult, Vec<EditDelta>)> {
    let primary_mod = if cfg!(target_os = "macos") {
        m.meta && !m.ctrl
    } else {
        m.ctrl && !m.meta
    };

    // Escape collapses multiple cursors down to the primary cursor.
    if key == Key::Escape && !m.shift && !m.ctrl && !m.alt && !m.meta {
        let is_multi = state.with_buffer(|b| b.selections().is_multi());
        if is_multi {
            state.edit(|b| {
                b.collapse_selections();
                Vec::new()
            });
            return Some((EventResult::Consume, Vec::new()));
        }
        return None;
    }

    // Cmd/Ctrl+D adds the next occurrence of the current word/selection.
    if primary_mod && !m.shift && !m.alt && matches!(key, Key::D) {
        let added = {
            let mut inner = state.inner.borrow_mut();
            let ok = inner.buffer.add_next_occurrence();
            if ok {
                let sig = inner.cursor_revision.clone();
                drop(inner);
                bump(&sig);
            }
            ok
        };
        if added {
            return Some((EventResult::Consume, Vec::new()));
        }
        return Some((EventResult::Consume, Vec::new()));
    }

    // Alt+Cmd/Ctrl+Up/Down adds a cursor above/below.
    if primary_mod && m.alt && !m.shift && matches!(key, Key::Up | Key::Down) {
        let delta = if key == Key::Up { -1 } else { 1 };
        state.edit(|b| {
            b.add_cursor_vertical(delta);
            Vec::new()
        });
        return Some((EventResult::Consume, Vec::new()));
    }

    // Shift+Tab dedents selected lines.
    if key == Key::Tab && m.shift && !m.ctrl && !m.alt && !m.meta {
        if opts.read_only {
            return Some((EventResult::Consume, Vec::new()));
        }
        let deltas = dedent_selected_lines(state, opts.tab_width);
        return Some((EventResult::Consume, deltas));
    }

    // PageUp / PageDown move by viewport rows.
    if matches!(key, Key::PageUp | Key::PageDown) && !m.ctrl && !m.alt && !m.meta {
        let step = opts.viewport_rows.max(1) as isize;
        let delta = if key == Key::PageUp { -step } else { step };
        state.edit(|b| {
            b.move_vertical_logical(delta, m.shift);
            Vec::new()
        });
        return Some((EventResult::Consume, Vec::new()));
    }

    None
}

/// Applies a [`TextEditAction`] to `state`.
pub(crate) fn apply_editor_action(
    state: &CodeEditorState,
    action: TextEditAction,
    opts: EditorInputOptions,
) -> (bool, Vec<EditDelta>) {
    match action {
        TextEditAction::Left => {
            state.edit(|b| {
                b.move_left(false);
                Vec::new()
            });
            (true, Vec::new())
        }
        TextEditAction::Right => {
            state.edit(|b| {
                b.move_right(false);
                Vec::new()
            });
            (true, Vec::new())
        }
        TextEditAction::Up => {
            state.edit(|b| {
                b.move_vertical_logical(-1, false);
                Vec::new()
            });
            (true, Vec::new())
        }
        TextEditAction::Down => {
            state.edit(|b| {
                b.move_vertical_logical(1, false);
                Vec::new()
            });
            (true, Vec::new())
        }
        TextEditAction::WordLeft => {
            state.edit(|b| {
                b.move_word_left(false);
                Vec::new()
            });
            (true, Vec::new())
        }
        TextEditAction::WordRight => {
            state.edit(|b| {
                b.move_word_right(false);
                Vec::new()
            });
            (true, Vec::new())
        }
        TextEditAction::LineStart => {
            state.edit(|b| {
                b.move_line_start(false);
                Vec::new()
            });
            (true, Vec::new())
        }
        TextEditAction::LineEnd => {
            state.edit(|b| {
                b.move_line_end(false);
                Vec::new()
            });
            (true, Vec::new())
        }
        TextEditAction::DocumentStart => {
            state.edit(|b| {
                b.move_document_start(false);
                Vec::new()
            });
            (true, Vec::new())
        }
        TextEditAction::DocumentEnd => {
            state.edit(|b| {
                b.move_document_end(false);
                Vec::new()
            });
            (true, Vec::new())
        }

        // Selection movement
        TextEditAction::SelectLeft => {
            state.edit(|b| {
                b.move_left(true);
                Vec::new()
            });
            (true, Vec::new())
        }
        TextEditAction::SelectRight => {
            state.edit(|b| {
                b.move_right(true);
                Vec::new()
            });
            (true, Vec::new())
        }
        TextEditAction::SelectUp => {
            state.edit(|b| {
                b.move_vertical_logical(-1, true);
                Vec::new()
            });
            (true, Vec::new())
        }
        TextEditAction::SelectDown => {
            state.edit(|b| {
                b.move_vertical_logical(1, true);
                Vec::new()
            });
            (true, Vec::new())
        }
        TextEditAction::SelectWordLeft => {
            state.edit(|b| {
                b.move_word_left(true);
                Vec::new()
            });
            (true, Vec::new())
        }
        TextEditAction::SelectWordRight => {
            state.edit(|b| {
                b.move_word_right(true);
                Vec::new()
            });
            (true, Vec::new())
        }
        TextEditAction::SelectToLineStart => {
            state.edit(|b| {
                b.move_line_start(true);
                Vec::new()
            });
            (true, Vec::new())
        }
        TextEditAction::SelectToLineEnd => {
            state.edit(|b| {
                b.move_line_end(true);
                Vec::new()
            });
            (true, Vec::new())
        }
        TextEditAction::SelectToDocumentStart => {
            state.edit(|b| {
                b.move_document_start(true);
                Vec::new()
            });
            (true, Vec::new())
        }
        TextEditAction::SelectToDocumentEnd => {
            state.edit(|b| {
                b.move_document_end(true);
                Vec::new()
            });
            (true, Vec::new())
        }
        TextEditAction::SelectAll => {
            state.edit(|b| {
                b.select_all();
                Vec::new()
            });
            (true, Vec::new())
        }

        // Clipboard
        TextEditAction::Copy => {
            let text = state.selected_text();
            if !text.is_empty() {
                write_clipboard(&text);
            }
            (true, Vec::new())
        }
        TextEditAction::Cut => {
            if opts.read_only {
                let text = state.selected_text();
                if !text.is_empty() {
                    write_clipboard(&text);
                }
                return (true, Vec::new());
            }
            let text = state.selected_text();
            if !text.is_empty() {
                write_clipboard(&text);
                let deltas = state.edit(|b| b.delete_backward());
                (true, deltas)
            } else {
                (true, Vec::new())
            }
        }
        TextEditAction::Paste => {
            if opts.read_only {
                return (true, Vec::new());
            }
            if let Some(clip) = read_clipboard() {
                let deltas = state.edit(|b| b.insert(&clip));
                (true, deltas)
            } else {
                (false, Vec::new())
            }
        }

        // Mutation
        TextEditAction::DeleteBackward => {
            if opts.read_only {
                return (true, Vec::new());
            }
            (true, state.edit(|b| b.delete_backward()))
        }
        TextEditAction::DeleteForward => {
            if opts.read_only {
                return (true, Vec::new());
            }
            (true, state.edit(|b| b.delete_forward()))
        }
        TextEditAction::DeleteWordBackward => {
            if opts.read_only {
                return (true, Vec::new());
            }
            (true, state.edit(|b| b.delete_word_backward()))
        }
        TextEditAction::DeleteWordForward => {
            if opts.read_only {
                return (true, Vec::new());
            }
            (true, state.edit(|b| b.delete_word_forward()))
        }
        TextEditAction::DeleteToLineStart => {
            if opts.read_only {
                return (true, Vec::new());
            }
            (true, state.edit(|b| b.delete_to_line_start()))
        }
        TextEditAction::DeleteToLineEnd => {
            if opts.read_only {
                return (true, Vec::new());
            }
            (true, state.edit(|b| b.delete_to_line_end()))
        }
        TextEditAction::Undo => {
            if opts.read_only {
                return (true, Vec::new());
            }
            let deltas = state.undo().unwrap_or_default();
            (true, deltas)
        }
        TextEditAction::Redo => {
            if opts.read_only {
                return (true, Vec::new());
            }
            let deltas = state.redo().unwrap_or_default();
            (true, deltas)
        }
        TextEditAction::InsertNewline => {
            if opts.read_only {
                return (true, Vec::new());
            }
            // Auto-indent: inherit leading whitespace from the primary line when
            // inserting a newline at a single collapsed cursor.
            let indent = state.with_buffer(|b| {
                if b.selections().is_multi() || !b.primary_selection().is_empty() {
                    return String::new();
                }
                let snap = b.snapshot();
                let pos = b.cursor_position();
                let Some(line) = snap.line_to_string(pos.line) else {
                    return String::new();
                };
                let prefix = &line[..pos.col_utf8.min(line.len())];
                prefix
                    .chars()
                    .take_while(|&c| c == ' ' || c == '\t')
                    .collect()
            });
            let deltas = state.edit(|b| {
                let mut text = String::with_capacity(2 + indent.len());
                text.push_str(b.line_ending().as_str());
                text.push_str(&indent);
                b.break_undo_group();
                b.insert(&text)
            });
            (true, deltas)
        }
        TextEditAction::InsertTab => {
            if opts.read_only {
                return (true, Vec::new());
            }
            let tab_str = if opts.insert_spaces {
                " ".repeat(opts.tab_width.max(1))
            } else {
                "\t".to_string()
            };
            let deltas = state.edit(|b| b.insert(&tab_str));
            (true, deltas)
        }
        _ => (false, Vec::new()),
    }
}

fn dedent_selected_lines(state: &CodeEditorState, tab_width: usize) -> Vec<EditDelta> {
    let tab_w = tab_width.max(1);
    state.edit(|buf| {
        let snap = buf.snapshot();
        let mut lines = std::collections::BTreeSet::new();
        for sel in buf.selections().ranges() {
            let start_line = snap.byte_to_line(sel.start());
            let end_line = snap.byte_to_line(sel.end());
            for l in start_line..=end_line {
                lines.insert(l);
            }
        }
        let mut edits = Vec::new();
        for line in lines {
            let Some(range) = snap.line_content_byte_range(line) else {
                continue;
            };
            let text = snap.slice_to_string(range.clone());
            let remove_bytes = if text.starts_with('\t') {
                1
            } else {
                text.bytes().take(tab_w).take_while(|&b| b == b' ').count()
            };
            if remove_bytes > 0 {
                edits.push(TextEdit::new(range.start..(range.start + remove_bytes), ""));
            }
        }
        buf.apply_edits(&edits)
    })
}

/// Handles an [`ImeEvent`] for the focused editor.
pub(crate) fn handle_ime_event(
    state: &CodeEditorState,
    event: &ImeEvent,
    read_only: bool,
) -> (EventResult, Vec<EditDelta>) {
    if read_only {
        return (EventResult::Consume, Vec::new());
    }
    match event {
        ImeEvent::Enabled => {
            state.inner.borrow_mut().ime.enable();
            (EventResult::Consume, Vec::new())
        }
        ImeEvent::Preedit { text, cursor } => {
            let cur_sig = {
                let mut inner = state.inner.borrow_mut();
                if text.is_empty() {
                    inner.ime.clear_preedit();
                } else {
                    inner.ime.set_preedit(text.clone(), *cursor);
                }
                inner.cursor_revision.clone()
            };
            bump(&cur_sig);
            (EventResult::Consume, Vec::new())
        }
        ImeEvent::Commit(text) => {
            {
                let mut inner = state.inner.borrow_mut();
                inner.ime.commit(text);
            }
            let deltas = state.edit(|b| b.insert(text));
            (EventResult::Consume, deltas)
        }
        ImeEvent::Disabled => {
            let cur_sig = {
                let mut inner = state.inner.borrow_mut();
                inner.ime.disable();
                inner.cursor_revision.clone()
            };
            bump(&cur_sig);
            (EventResult::Consume, Vec::new())
        }
        _ => (EventResult::Propagate, Vec::new()),
    }
}

/// Resolves a window-space pointer coordinate `(wx, wy)` to a document UTF-8
/// byte offset using the mounted lines' [`TextHitCache`](lumina::TextHitCache)s.
pub(crate) fn hit_test_document(
    state: &CodeEditorState,
    editor_key: &str,
    wx: f32,
    wy: f32,
) -> Option<usize> {
    let (mounted, snap) = {
        let inner = state.inner.borrow();
        (inner.mounted_lines.clone(), inner.buffer.snapshot())
    };
    if mounted.is_empty() {
        return Some(0);
    }

    let mut best_above: Option<(usize, f32)> = None;
    let mut best_below: Option<(usize, f32)> = None;

    for line_idx in mounted.clone() {
        let line_key = format!("{editor_key}-line-{line_idx}");
        let hit = crate::with_text_geometry(&line_key, |cache| {
            let top = cache.text_origin[1];
            let total_h = if !cache.row_bounds.is_empty() {
                cache
                    .row_bounds
                    .last()
                    .map_or(cache.line_height, |&(rt, rh)| rt + rh)
            } else {
                cache.rows.len().max(1) as f32 * cache.line_height
            };
            let bottom = top + total_h;
            (top, bottom, cache.hit_test(wx, wy))
        });

        let Some((top, bottom, local_byte)) = hit else {
            continue;
        };
        if wy >= top && wy <= bottom {
            let line_start = snap.line_to_byte(line_idx);
            let content_len = snap
                .line_content_byte_range(line_idx)
                .map_or(0, |r| r.len());
            let local = local_byte.unwrap_or(0).min(content_len);
            return Some(snap.floor_char_boundary(line_start + local));
        }
        if wy < top {
            let dist = top - wy;
            if best_below.is_none_or(|(_, d)| dist < d) {
                best_below = Some((line_idx, dist));
            }
        } else {
            let dist = wy - bottom;
            if best_above.is_none_or(|(_, d)| dist < d) {
                best_above = Some((line_idx, dist));
            }
        }
    }

    // Clicked above the top mounted line or below the bottom mounted line.
    if let Some((line_idx, _)) = best_above {
        let line_key = format!("{editor_key}-line-{line_idx}");
        let line_start = snap.line_to_byte(line_idx);
        let content_len = snap
            .line_content_byte_range(line_idx)
            .map_or(0, |r| r.len());
        let local = crate::with_text_geometry(&line_key, |c| c.hit_test(wx, c.text_origin[1]))
            .flatten()
            .unwrap_or(content_len)
            .min(content_len);
        return Some(snap.floor_char_boundary(line_start + local));
    }
    if let Some((line_idx, _)) = best_below {
        let line_start = snap.line_to_byte(line_idx);
        return Some(line_start);
    }

    Some(snap.line_to_byte(mounted.start))
}

/// Finds a matching `() [] {}` bracket pair adjacent to `cursor_byte` within a
/// bounded local window, returning `(first_byte, second_byte)`.
pub(crate) fn find_matching_bracket(
    snap: &lumina::text::RopeSnapshot,
    cursor_byte: usize,
) -> Option<(usize, usize)> {
    let len = snap.len_bytes();
    if len < 2 {
        return None;
    }
    // Check character immediately before cursor, then character at cursor.
    let candidates = [
        cursor_byte.checked_sub(1),
        (cursor_byte < len).then_some(cursor_byte),
    ];
    for pos in candidates.into_iter().flatten() {
        let Some(b) = snap.byte_at(pos) else {
            continue;
        };
        let (open, close, forward) = match b {
            b'(' => (b'(', b')', true),
            b'[' => (b'[', b']', true),
            b'{' => (b'{', b'}', true),
            b')' => (b'(', b')', false),
            b']' => (b'[', b']', false),
            b'}' => (b'{', b'}', false),
            _ => continue,
        };

        if forward {
            let end = (pos + BRACKET_SEARCH_WINDOW).min(len);
            let slice = snap.slice_to_string(pos..end);
            let mut depth = 0i32;
            for (rel, &ch) in slice.as_bytes().iter().enumerate() {
                if ch == open {
                    depth += 1;
                } else if ch == close {
                    depth -= 1;
                    if depth == 0 {
                        return Some((pos, pos + rel));
                    }
                }
            }
        } else {
            let start = pos.saturating_sub(BRACKET_SEARCH_WINDOW);
            let slice = snap.slice_to_string(start..(pos + 1));
            let mut depth = 0i32;
            for (rel, &ch) in slice.as_bytes().iter().enumerate().rev() {
                if ch == close {
                    depth += 1;
                } else if ch == open {
                    depth -= 1;
                    if depth == 0 {
                        return Some((start + rel, pos));
                    }
                }
            }
        }
    }
    None
}

/// Computes `(caret_byte_local, selection_local, spans_line_end)` for a single
/// [`SelectionRange`] intersected with logical line `line_content_range` and
/// `line_full_range` (which includes trailing `\n`).
pub(crate) fn intersect_selection_with_line(
    sel: SelectionRange,
    line_content: &std::ops::Range<usize>,
    line_full: &std::ops::Range<usize>,
) -> (Option<usize>, Option<(usize, usize)>, bool) {
    let caret = (sel.active >= line_content.start && sel.active <= line_content.end)
        .then(|| sel.active - line_content.start);

    if sel.is_empty() {
        return (caret, None, false);
    }

    let s_lo = sel.start();
    let s_hi = sel.end();
    if s_hi <= line_full.start || s_lo >= line_full.end {
        return (caret, None, false);
    }

    let local_start = s_lo
        .saturating_sub(line_content.start)
        .min(line_content.len());
    let local_end = s_hi
        .saturating_sub(line_content.start)
        .min(line_content.len());
    let covers_newline = s_hi > line_content.end && line_full.end > line_content.end;
    let range = (local_start < local_end).then_some((local_start, local_end));
    (caret, range, covers_newline)
}
