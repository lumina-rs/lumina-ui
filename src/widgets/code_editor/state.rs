//! Reactive state handle for the virtualized [`code_editor`](super::code_editor) widget.

use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;

use lumina::text::{
    DocumentBuffer, EditDelta, LineEnding, RopeSnapshot, SelectionSet, TextEdit, TextPosition,
};
use lumina::{ImeState, PreeditStyle, Signal, SignalId};
use web_time::Instant;

use crate::layout::Viewport;
use crate::widgets::text_input::PointerDragMode;

use super::highlight::{EditorDiagnostic, GutterMarker, HighlightCache, SyntaxHighlighter};
use super::wrap::LineHeightMap;

/// Extra lines mounted above and below the visible viewport to absorb small
/// scroll deltas without rebuilding every frame.
pub(crate) const OVERSCAN_LINES: usize = 8;

/// Alignment hint for [`CodeEditorState::scroll_to_line`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum ScrollAlign {
    /// Scroll the minimum distance needed to bring the line into view.
    #[default]
    Nearest,
    /// Place the line at the top edge of the viewport.
    Top,
    /// Center the line vertically inside the viewport.
    Center,
    /// Place the line at the bottom edge of the viewport.
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PendingScrollTarget {
    pub(crate) line: usize,
    pub(crate) align: ScrollAlign,
}

/// Reactive hover and drag visual state for the editor's scrollbars.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ScrollbarInteraction {
    pub(crate) v_hovered: bool,
    pub(crate) v_dragging: bool,
    pub(crate) h_hovered: bool,
    pub(crate) h_dragging: bool,
}

pub(crate) struct CodeEditorInner {
    pub(crate) buffer: DocumentBuffer,
    pub(crate) version: Signal<u64>,
    pub(crate) cursor_revision: Signal<u64>,
    pub(crate) focused: Signal<bool>,
    pub(crate) scroll_revision: Signal<u64>,
    pub(crate) highlight_revision: Signal<u64>,
    pub(crate) viewport_size: Signal<Viewport>,

    /// Authoritative `f64` vertical scroll offset (logical px from line 0).
    pub(crate) scroll_y: f64,
    /// Authoritative `f64` horizontal scroll offset (logical px from content start).
    pub(crate) scroll_x: f64,
    /// Last quantized mounted window (`first_line..last_line`).
    pub(crate) mounted_lines: Range<usize>,
    /// Document Y (`f64`) of `mounted_lines.start` during the last build.
    pub(crate) window_origin_y: f64,
    /// Last `cursor_revision` reconciled with `scroll_y`/`scroll_x`.
    pub(crate) last_caret_follow_rev: Option<u64>,
    /// Programmatic scroll request settled on the next build.
    pub(crate) pending_scroll: Option<PendingScrollTarget>,

    /// Variable line-height / soft-wrap tracker.
    pub(crate) heights: LineHeightMap,

    /// Active IME preedit state (spliced onto the primary caret's line only).
    pub(crate) ime: ImeState,
    pub(crate) preedit_style: PreeditStyle,

    /// Blink cadence state.
    pub(crate) last_activity: Instant,
    pub(crate) last_blink_phase: Cell<bool>,

    /// Pointer drag & multi-click state.
    pub(crate) dragging: bool,
    pub(crate) drag_mode: PointerDragMode,
    pub(crate) last_click_time: Option<Instant>,
    pub(crate) last_click_pos: Option<(f32, f32)>,
    pub(crate) click_count: u8,

    /// Interactive scrollbar hover/drag visual state and drag anchors.
    pub(crate) bar_interaction: Signal<ScrollbarInteraction>,
    pub(crate) vbar_drag_anchor: Option<(f32, f64)>,
    pub(crate) hbar_drag_anchor: Option<(f32, f64)>,

    /// Optional syntax highlighter and per-line span cache.
    pub(crate) highlighter: Option<Box<dyn SyntaxHighlighter>>,
    pub(crate) highlight_cache: HighlightCache,

    /// External overlay layers (diagnostics, search matches, gutter markers).
    pub(crate) diagnostics: Vec<EditorDiagnostic>,
    pub(crate) search_matches: Vec<Range<usize>>,
    pub(crate) active_search_match: Option<usize>,
    pub(crate) gutter_markers: Vec<GutterMarker>,
}

/// Persistent reactive state for [`code_editor`](super::code_editor).
///
/// Backed by [`DocumentBuffer`] (`TextRope` + multi-cursor `SelectionSet` +
/// grouped transaction undo/redo) and `f64` window-relative scroll offsets so
/// multi-megabyte files edit in $O(\log n)$ time and scroll past millions of
/// lines without `f32` spacer precision loss.
#[derive(Clone)]
pub struct CodeEditorState {
    pub(crate) inner: Rc<RefCell<CodeEditorInner>>,
}

impl std::fmt::Debug for CodeEditorState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let inner = self.inner.borrow();
        f.debug_struct("CodeEditorState")
            .field("lines", &inner.buffer.line_count())
            .field("bytes", &inner.buffer.len_bytes())
            .field("version", &inner.buffer.version())
            .field("cursors", &inner.buffer.selections().len())
            .field("scroll_y", &inner.scroll_y)
            .field("scroll_x", &inner.scroll_x)
            .finish()
    }
}

impl Default for CodeEditorState {
    fn default() -> Self {
        Self::new("")
    }
}

impl CodeEditorState {
    /// Creates editor state initialized with `initial`.
    pub fn new(initial: &str) -> Self {
        Self::from_buffer(DocumentBuffer::new(initial))
    }

    /// Creates editor state wrapping an existing [`DocumentBuffer`].
    pub fn from_buffer(buffer: DocumentBuffer) -> Self {
        let lines = buffer.line_count();
        let version = Signal::new(buffer.version());
        Self {
            inner: Rc::new(RefCell::new(CodeEditorInner {
                buffer,
                version,
                cursor_revision: Signal::new(0),
                focused: Signal::new(false),
                scroll_revision: Signal::new(0),
                highlight_revision: Signal::new(0),
                viewport_size: Signal::new(Viewport {
                    width: 640.0,
                    height: 400.0,
                }),
                scroll_y: 0.0,
                scroll_x: 0.0,
                mounted_lines: 0..lines.min(64),
                window_origin_y: 0.0,
                last_caret_follow_rev: Some(0),
                pending_scroll: None,
                heights: LineHeightMap::new(lines, 20.0, false),
                ime: ImeState::new(),
                preedit_style: PreeditStyle::default(),
                last_activity: Instant::now(),
                last_blink_phase: Cell::new(true),
                dragging: false,
                drag_mode: PointerDragMode::None,
                last_click_time: None,
                last_click_pos: None,
                click_count: 0,
                bar_interaction: Signal::new(ScrollbarInteraction::default()),
                vbar_drag_anchor: None,
                hbar_drag_anchor: None,
                highlighter: None,
                highlight_cache: HighlightCache::default(),
                diagnostics: Vec::new(),
                search_matches: Vec::new(),
                active_search_match: None,
                gutter_markers: Vec::new(),
            })),
        }
    }

    /// Stable signal identity used to anchor default structural widget keys.
    pub(crate) fn signal_id(&self) -> SignalId {
        self.inner.borrow().version.id()
    }

    /// Returns an immutable, `Send + Sync` [`RopeSnapshot`] in $O(1)$ time.
    ///
    /// Safe to send to background threads for Tree-sitter parsing, async
    /// search, LSP synchronization, or disk saving while the UI thread keeps
    /// editing.
    pub fn snapshot(&self) -> RopeSnapshot {
        self.inner.borrow().buffer.snapshot()
    }

    /// Reactive document version counter (increments on every text edit).
    pub fn version(&self) -> u64 {
        self.inner.borrow().version.get()
    }

    /// Non-reactive document version counter.
    pub fn version_untracked(&self) -> u64 {
        self.inner.borrow().buffer.version()
    }

    /// Reactive primary cursor position (`line`, `col_utf8`, `col_utf16`).
    pub fn cursor_position(&self) -> TextPosition {
        let _ = self.inner.borrow().cursor_revision.get();
        let _ = self.inner.borrow().version.get();
        self.inner.borrow().buffer.cursor_position()
    }

    /// Reactive snapshot of all active cursors/selections.
    pub fn selections(&self) -> SelectionSet {
        let _ = self.inner.borrow().cursor_revision.get();
        self.inner.borrow().buffer.selections().clone()
    }

    /// Reactive logical line count (`>= 1`).
    pub fn line_count(&self) -> usize {
        let _ = self.inner.borrow().version.get();
        self.inner.borrow().buffer.line_count()
    }

    /// Reactive UTF-8 byte length.
    pub fn len_bytes(&self) -> usize {
        let _ = self.inner.borrow().version.get();
        self.inner.borrow().buffer.len_bytes()
    }

    /// Returns `true` when the document is empty.
    pub fn is_empty(&self) -> bool {
        self.len_bytes() == 0
    }

    /// Returns the active line-ending convention.
    pub fn line_ending(&self) -> LineEnding {
        self.inner.borrow().buffer.line_ending()
    }

    /// Returns the concatenated text of all active selections.
    pub fn selected_text(&self) -> String {
        self.inner.borrow().buffer.selected_text()
    }

    /// Replaces the entire buffer contents, resetting scroll and undo history.
    pub fn set_text(&self, text: &str) {
        let (ver_sig, cur_sig, scr_sig, hl_sig, bar_sig, new_ver) = {
            let mut inner = self.inner.borrow_mut();
            inner.buffer.reset(text);
            inner.ime.disable();
            inner.scroll_y = 0.0;
            inner.scroll_x = 0.0;
            inner.window_origin_y = 0.0;
            inner.pending_scroll = None;
            inner.vbar_drag_anchor = None;
            inner.hbar_drag_anchor = None;
            inner.highlight_cache.clear();
            let snap = inner.buffer.snapshot();
            let lh = inner.heights.line_height();
            inner.heights = LineHeightMap::new(snap.line_count(), lh, false);
            if let Some(ref mut hl) = inner.highlighter {
                hl.on_edits(&snap, &[]);
            }
            inner.last_activity = Instant::now();
            (
                inner.version.clone(),
                inner.cursor_revision.clone(),
                inner.scroll_revision.clone(),
                inner.highlight_revision.clone(),
                inner.bar_interaction.clone(),
                inner.buffer.version(),
            )
        };
        let bar_cur = bar_sig.get_untracked();
        if bar_cur.v_dragging || bar_cur.h_dragging {
            bar_sig.set(ScrollbarInteraction {
                v_dragging: false,
                h_dragging: false,
                ..bar_cur
            });
        }
        ver_sig.set(new_ver);
        bump(&cur_sig);
        bump(&scr_sig);
        bump(&hl_sig);
    }

    /// Reads the underlying [`DocumentBuffer`] without mutating it.
    pub fn with_buffer<R>(&self, f: impl FnOnce(&DocumentBuffer) -> R) -> R {
        f(&self.inner.borrow().buffer)
    }

    /// Mutates the underlying [`DocumentBuffer`], propagating any resulting
    /// [`EditDelta`]s to the syntax highlighter, wrap height map, and reactive
    /// signals.
    pub fn edit(&self, f: impl FnOnce(&mut DocumentBuffer) -> Vec<EditDelta>) -> Vec<EditDelta> {
        let (deltas, ver_sig, cur_sig, new_ver, text_changed) = {
            let mut inner = self.inner.borrow_mut();
            let old_ver = inner.buffer.version();
            let deltas = f(&mut inner.buffer);
            let new_ver = inner.buffer.version();
            let text_changed = new_ver != old_ver || !deltas.is_empty();
            if text_changed {
                let snap = inner.buffer.snapshot();
                inner.heights.apply_deltas(&snap, &deltas);
                inner.highlight_cache.on_deltas(&deltas);
                if let Some(ref mut hl) = inner.highlighter {
                    hl.on_edits(&snap, &deltas);
                }
            }
            inner.last_activity = Instant::now();
            (
                deltas,
                inner.version.clone(),
                inner.cursor_revision.clone(),
                new_ver,
                text_changed,
            )
        };
        if text_changed {
            ver_sig.set(new_ver);
        }
        bump(&cur_sig);
        deltas
    }

    /// Applies a batch of programmatic [`TextEdit`]s as one undo transaction.
    pub fn apply_edits(&self, edits: &[TextEdit]) -> Vec<EditDelta> {
        self.edit(|buf| buf.apply_edits(edits))
    }

    /// Returns `true` when undo history is non-empty.
    pub fn can_undo(&self) -> bool {
        let _ = self.inner.borrow().version.get();
        self.inner.borrow().buffer.can_undo()
    }

    /// Returns `true` when redo history is non-empty.
    pub fn can_redo(&self) -> bool {
        let _ = self.inner.borrow().version.get();
        self.inner.borrow().buffer.can_redo()
    }

    /// Undoes the most recent edit transaction.
    pub fn undo(&self) -> Option<Vec<EditDelta>> {
        let mut out = None;
        self.edit(|buf| {
            let res = buf.undo();
            let deltas = res.clone().unwrap_or_default();
            out = res;
            deltas
        });
        out
    }

    /// Redoes the most recently undone edit transaction.
    pub fn redo(&self) -> Option<Vec<EditDelta>> {
        let mut out = None;
        self.edit(|buf| {
            let res = buf.redo();
            let deltas = res.clone().unwrap_or_default();
            out = res;
            deltas
        });
        out
    }

    /// Installs a [`SyntaxHighlighter`], clearing any cached line spans.
    pub fn set_highlighter(&self, highlighter: impl SyntaxHighlighter) {
        let hl_sig = {
            let mut inner = self.inner.borrow_mut();
            inner.highlighter = Some(Box::new(highlighter));
            inner.highlight_cache.clear();
            inner.highlight_revision.clone()
        };
        bump(&hl_sig);
    }

    /// Invalidates cached syntax highlights (all lines when `None`, or a
    /// specific line range) and triggers a repaint — call after an async
    /// background highlighter finishes updating its parse tree.
    pub fn invalidate_highlights(&self, line_range: Option<Range<usize>>) {
        let hl_sig = {
            let mut inner = self.inner.borrow_mut();
            inner.highlight_cache.invalidate_range(line_range);
            inner.highlight_revision.clone()
        };
        bump(&hl_sig);
    }

    /// Replaces the active inline diagnostic layer.
    pub fn set_diagnostics(&self, diagnostics: Vec<EditorDiagnostic>) {
        let hl_sig = {
            let mut inner = self.inner.borrow_mut();
            inner.diagnostics = diagnostics;
            inner.highlight_revision.clone()
        };
        bump(&hl_sig);
    }

    /// Replaces the highlighted search-match ranges and optional active match index.
    pub fn set_search_matches(&self, matches: Vec<Range<usize>>, active: Option<usize>) {
        let hl_sig = {
            let mut inner = self.inner.borrow_mut();
            inner.search_matches = matches;
            inner.active_search_match = active;
            inner.highlight_revision.clone()
        };
        bump(&hl_sig);
    }

    /// Replaces the gutter markers (breakpoints, git diff indicators, etc.).
    pub fn set_gutter_markers(&self, markers: Vec<GutterMarker>) {
        let hl_sig = {
            let mut inner = self.inner.borrow_mut();
            inner.gutter_markers = markers;
            inner.highlight_revision.clone()
        };
        bump(&hl_sig);
    }

    /// Scrolls the viewport so `line` is positioned according to `align`.
    pub fn scroll_to_line(&self, line: usize, align: ScrollAlign) {
        let scr_sig = {
            let mut inner = self.inner.borrow_mut();
            let clamped = line.min(inner.buffer.line_count().saturating_sub(1));
            inner.pending_scroll = Some(PendingScrollTarget {
                line: clamped,
                align,
            });
            inner.scroll_revision.clone()
        };
        bump(&scr_sig);
    }

    /// Scrolls the viewport to ensure the primary cursor is visible.
    pub fn scroll_to_cursor(&self) {
        let line = self.inner.borrow().buffer.cursor_position().line;
        self.scroll_to_line(line, ScrollAlign::Nearest);
    }

    /// Current vertical scroll offset in `f64` logical pixels.
    pub fn scroll_offset_y(&self) -> f64 {
        let _ = self.inner.borrow().scroll_revision.get();
        self.inner.borrow().scroll_y
    }

    /// Current horizontal scroll offset in `f64` logical pixels.
    pub fn scroll_offset_x(&self) -> f64 {
        let _ = self.inner.borrow().scroll_revision.get();
        self.inner.borrow().scroll_x
    }

    pub(crate) fn scroll_offset_y_untracked(&self) -> f64 {
        self.inner.borrow().scroll_y
    }

    pub(crate) fn scroll_offset_x_untracked(&self) -> f64 {
        self.inner.borrow().scroll_x
    }

    pub(crate) fn set_vbar_hovered(&self, hovered: bool) {
        let sig = self.inner.borrow().bar_interaction.clone();
        let cur = sig.get_untracked();
        if cur.v_hovered != hovered {
            sig.set(ScrollbarInteraction {
                v_hovered: hovered,
                ..cur
            });
        }
    }

    pub(crate) fn set_hbar_hovered(&self, hovered: bool) {
        let sig = self.inner.borrow().bar_interaction.clone();
        let cur = sig.get_untracked();
        if cur.h_hovered != hovered {
            sig.set(ScrollbarInteraction {
                h_hovered: hovered,
                ..cur
            });
        }
    }

    pub(crate) fn start_vbar_drag(&self, local_y: f32, start_scroll_y: f64) {
        let sig = {
            let mut inner = self.inner.borrow_mut();
            inner.vbar_drag_anchor = Some((local_y, start_scroll_y));
            inner.bar_interaction.clone()
        };
        let cur = sig.get_untracked();
        if !cur.v_dragging || !cur.v_hovered {
            sig.set(ScrollbarInteraction {
                v_hovered: true,
                v_dragging: true,
                ..cur
            });
        }
    }

    pub(crate) fn start_hbar_drag(&self, local_x: f32, start_scroll_x: f64) {
        let sig = {
            let mut inner = self.inner.borrow_mut();
            inner.hbar_drag_anchor = Some((local_x, start_scroll_x));
            inner.bar_interaction.clone()
        };
        let cur = sig.get_untracked();
        if !cur.h_dragging || !cur.h_hovered {
            sig.set(ScrollbarInteraction {
                h_hovered: true,
                h_dragging: true,
                ..cur
            });
        }
    }

    pub(crate) fn update_vbar_drag(&self, local_y: f32, travel: f32, max_scroll_y: f64) -> bool {
        let anchor = self.inner.borrow().vbar_drag_anchor;
        let Some((start_local_y, start_scroll_y)) = anchor else {
            return false;
        };
        let delta_px = f64::from(local_y - start_local_y);
        let scroll_delta = if travel > 0.0 {
            delta_px / f64::from(travel) * max_scroll_y
        } else {
            0.0
        };
        self.scroll_to_y_clamped(start_scroll_y + scroll_delta, max_scroll_y);
        true
    }

    pub(crate) fn update_hbar_drag(&self, local_x: f32, travel: f32, max_scroll_x: f64) -> bool {
        let anchor = self.inner.borrow().hbar_drag_anchor;
        let Some((start_local_x, start_scroll_x)) = anchor else {
            return false;
        };
        let delta_px = f64::from(local_x - start_local_x);
        let scroll_delta = if travel > 0.0 {
            delta_px / f64::from(travel) * max_scroll_x
        } else {
            0.0
        };
        self.scroll_to_x_clamped(start_scroll_x + scroll_delta, max_scroll_x);
        true
    }

    pub(crate) fn end_vbar_drag(&self, still_hovered: bool) -> bool {
        let (was_dragging, sig) = {
            let mut inner = self.inner.borrow_mut();
            let had = inner.vbar_drag_anchor.take().is_some();
            (had, inner.bar_interaction.clone())
        };
        let cur = sig.get_untracked();
        if was_dragging || cur.v_dragging {
            sig.set(ScrollbarInteraction {
                v_hovered: still_hovered,
                v_dragging: false,
                ..cur
            });
            true
        } else {
            false
        }
    }

    pub(crate) fn end_hbar_drag(&self, still_hovered: bool) -> bool {
        let (was_dragging, sig) = {
            let mut inner = self.inner.borrow_mut();
            let had = inner.hbar_drag_anchor.take().is_some();
            (had, inner.bar_interaction.clone())
        };
        let cur = sig.get_untracked();
        if was_dragging || cur.h_dragging {
            sig.set(ScrollbarInteraction {
                h_hovered: still_hovered,
                h_dragging: false,
                ..cur
            });
            true
        } else {
            false
        }
    }

    pub(crate) fn scroll_to_y_clamped(&self, target_y: f64, max_scroll_y: f64) {
        let scr_sig = {
            let mut inner = self.inner.borrow_mut();
            let next_y = if target_y.is_finite() {
                target_y.clamp(0.0, max_scroll_y.max(0.0))
            } else {
                0.0
            };
            if (next_y - inner.scroll_y).abs() < 0.05 {
                return;
            }
            inner.scroll_y = next_y;
            inner.pending_scroll = None;
            inner.scroll_revision.clone()
        };
        bump(&scr_sig);
    }

    pub(crate) fn scroll_to_x_clamped(&self, target_x: f64, max_scroll_x: f64) {
        let scr_sig = {
            let mut inner = self.inner.borrow_mut();
            let next_x = if target_x.is_finite() {
                target_x.clamp(0.0, max_scroll_x.max(0.0))
            } else {
                0.0
            };
            if (next_x - inner.scroll_x).abs() < 0.05 {
                return;
            }
            inner.scroll_x = next_x;
            inner.pending_scroll = None;
            inner.scroll_revision.clone()
        };
        bump(&scr_sig);
    }

    /// Sets vertical and horizontal scroll offsets directly (clamped to bounds).
    pub fn set_scroll_offset(&self, scroll_x: f64, scroll_y: f64) {
        let scr_sig = {
            let mut inner = self.inner.borrow_mut();
            let next_x = if scroll_x.is_finite() {
                scroll_x.max(0.0)
            } else {
                0.0
            };
            let next_y = if scroll_y.is_finite() {
                scroll_y.max(0.0)
            } else {
                0.0
            };
            if (next_x - inner.scroll_x).abs() < 0.05 && (next_y - inner.scroll_y).abs() < 0.05 {
                return;
            }
            inner.scroll_x = next_x;
            inner.scroll_y = next_y;
            inner.pending_scroll = None;
            inner.scroll_revision.clone()
        };
        bump(&scr_sig);
    }

    /// Returns whether the editor currently has keyboard focus.
    pub fn is_focused(&self) -> bool {
        self.inner.borrow().focused.get()
    }

    /// Returns `true` if the caret blink phase flipped since the last frame
    /// (for apps driving custom redraw loops).
    pub fn needs_redraw(&self, blink_ms: u64) -> bool {
        let inner = self.inner.borrow();
        if !inner.focused.get_untracked() || blink_ms == 0 {
            return false;
        }
        let phase = Self::compute_blink_phase(inner.last_activity, blink_ms);
        let prev = inner.last_blink_phase.get();
        if phase != prev {
            inner.last_blink_phase.set(phase);
            true
        } else {
            false
        }
    }

    pub(crate) fn cursor_visible(&self, blink_ms: u64) -> bool {
        let inner = self.inner.borrow();
        let phase = Self::compute_blink_phase(inner.last_activity, blink_ms);
        inner.last_blink_phase.set(phase);
        phase
    }

    #[cfg(test)]
    pub(crate) fn backdate_activity_for_test(&self, age: std::time::Duration) {
        let mut inner = self.inner.borrow_mut();
        if let Some(earlier) = Instant::now().checked_sub(age) {
            inner.last_activity = earlier;
        }
    }

    fn compute_blink_phase(last_activity: Instant, blink_ms: u64) -> bool {
        if blink_ms == 0 {
            return true;
        }
        let elapsed_ms = last_activity.elapsed().as_millis() as u64;
        if elapsed_ms < blink_ms {
            return true;
        }
        ((elapsed_ms - blink_ms) / blink_ms).is_multiple_of(2)
    }

    pub(crate) fn scroll_by(&self, dx: f64, dy: f64, max_x: f64, max_y: f64) -> bool {
        let scr_sig = {
            let mut inner = self.inner.borrow_mut();
            let next_x = (inner.scroll_x + dx).clamp(0.0, max_x.max(0.0));
            let next_y = (inner.scroll_y + dy).clamp(0.0, max_y.max(0.0));
            let moved =
                (next_x - inner.scroll_x).abs() > 0.05 || (next_y - inner.scroll_y).abs() > 0.05;
            if !moved {
                return false;
            }
            inner.scroll_x = next_x;
            inner.scroll_y = next_y;
            inner.pending_scroll = None;
            inner.scroll_revision.clone()
        };
        bump(&scr_sig);
        true
    }

    pub(crate) fn set_focused(&self, focused: bool) {
        let (focus_sig, cur_sig) = {
            let mut inner = self.inner.borrow_mut();
            inner.last_activity = Instant::now();
            if !focused {
                inner.dragging = false;
                inner.ime.disable();
            }
            (inner.focused.clone(), inner.cursor_revision.clone())
        };
        if focus_sig.get_untracked() != focused {
            focus_sig.set(focused);
        }
        bump(&cur_sig);
    }

    pub(crate) fn set_primary_cursor_preserve_multi(
        &self,
        byte_offset: usize,
        add_cursor: bool,
        extend: bool,
    ) {
        let cur_sig = {
            let mut inner = self.inner.borrow_mut();
            let snap = inner.buffer.snapshot();
            let pos = snap.floor_char_boundary(byte_offset);
            if add_cursor {
                inner.buffer.add_cursor(pos);
            } else if extend {
                let anchor = inner.buffer.primary_selection().anchor;
                inner.buffer.set_selection(anchor, pos);
            } else {
                inner.buffer.set_cursor(pos);
            }
            inner.last_activity = Instant::now();
            inner.cursor_revision.clone()
        };
        bump(&cur_sig);
    }

    pub(crate) fn update_drag_active(&self, byte_offset: usize, mode: PointerDragMode) {
        let cur_sig = {
            let mut inner = self.inner.borrow_mut();
            let snap = inner.buffer.snapshot();
            let pos = snap.floor_char_boundary(byte_offset);
            match mode {
                PointerDragMode::Word { anchor_word } => {
                    let (w_lo, w_hi) = snap.word_boundaries_at(pos);
                    let (a, b) = if pos < anchor_word.0 {
                        (anchor_word.1, w_lo)
                    } else {
                        (anchor_word.0, w_hi)
                    };
                    inner.buffer.set_selection(a, b);
                }
                PointerDragMode::Line { anchor_line } => {
                    let line = snap.byte_to_line(pos);
                    let r = snap.line_byte_range(line).unwrap_or(pos..pos);
                    let (a, b) = if r.start < anchor_line.0 {
                        (anchor_line.1, r.start)
                    } else {
                        (anchor_line.0, r.end)
                    };
                    inner.buffer.set_selection(a, b);
                }
                _ => {
                    let anchor = inner.buffer.primary_selection().anchor;
                    inner.buffer.set_selection(anchor, pos);
                }
            }
            inner.last_activity = Instant::now();
            inner.cursor_revision.clone()
        };
        bump(&cur_sig);
    }
}

pub(crate) fn bump(signal: &Signal<u64>) {
    signal.set(signal.get_untracked().wrapping_add(1));
}
