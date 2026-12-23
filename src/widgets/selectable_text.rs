//! Shared read-only text selection and clipboard copy primitive.
//!
//! Powers `.selectable(true)` on [`Label`](crate::layout::Label),
//! [`RichLabel`](crate::widgets::RichLabel), and
//! [`Markdown`](crate::widgets::Markdown) without requiring callers to allocate
//! or plumb state objects, while offering [`SelectableTextState`] and
//! `on_selection_change` for controlled or observable workflows.

use std::cell::RefCell;
use std::rc::Rc;

#[cfg(feature = "markdown")]
use lumina::TextHitCache;
use lumina::text::{
    TextEditAction, line_end, line_start, match_text_edit_action, next_grapheme, next_word,
    prev_grapheme, prev_word,
};
use lumina::{
    AlignItems, Color, CursorStyle, EventResult, Key, KeyEvent, PointerEvent, PointerType,
    SelectionInfo, Signal, Style, TextEditInfo, View,
};

use crate::component::{component, component_state};
use crate::layout::Label;
use crate::theme::{FocusRingTheme, ThemeContext};
use crate::widgets::RichLabel;
use crate::widgets::focus::focus_on_itself;
use crate::widgets::text_edit_common::{cursor_down_logical, cursor_up_logical, extend_line_drag};
use crate::widgets::text_input::PointerDragMode;
use crate::widgets::touch_selection::{extend_word_drag, select_word_range, write_clipboard};

/// Minimum pointer travel (logical pixels) before a press-and-move counts as a
/// drag gesture that suppresses link activation in Markdown runs.
const LINK_DRAG_THRESHOLD_PX: f32 = 3.0;

// =============================================================================
// Persistent selection state
// =============================================================================

#[derive(Debug, Default)]
struct SelectableTextInner {
    anchor: usize,
    active: usize,
    focused: bool,
    dragging: bool,
    touch_selecting: bool,
    drag_mode: PointerDragMode,
    press_origin: Option<(f32, f32)>,
    press_click_count: u8,
    dragged: bool,
    last_text: Option<Rc<str>>,
}

impl SelectableTextInner {
    fn normalized_range(&self, text_len: Option<usize>) -> Option<(usize, usize)> {
        let (a, b) = match text_len {
            Some(len) => (self.anchor.min(len), self.active.min(len)),
            None => (self.anchor, self.active),
        };
        let lo = a.min(b);
        let hi = a.max(b);
        (lo < hi).then_some((lo, hi))
    }
}

/// Optional reactive state handle for selectable static text widgets
/// ([`Label`](crate::layout::Label), [`RichLabel`](crate::widgets::RichLabel)).
///
/// Most callers only need `.selectable(true)` and never have to create a
/// `SelectableTextState` — selectable text widgets automatically manage
/// scoped state that survives parent rebuilds and cleans up on unmount.
///
/// Create a `SelectableTextState` (or obtain one from
/// [`StateStore::selectable_text`](crate::StateStore::selectable_text)) when
/// you want to read the active selection reactively, copy or clear it
/// programmatically, or share selection state with external chrome.
#[derive(Clone)]
pub struct SelectableTextState {
    inner: Rc<RefCell<SelectableTextInner>>,
    revision: Signal<u64>,
}

impl std::fmt::Debug for SelectableTextState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let inner = self.inner.borrow();
        f.debug_struct("SelectableTextState")
            .field("anchor", &inner.anchor)
            .field("active", &inner.active)
            .field("focused", &inner.focused)
            .finish()
    }
}

impl Default for SelectableTextState {
    fn default() -> Self {
        Self::new()
    }
}

impl SelectableTextState {
    /// Creates a new empty selection state.
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(SelectableTextInner::default())),
            revision: Signal::new(0),
        }
    }

    /// Returns the normalized byte range `(start, end)` with `start < end`, or
    /// `None` when nothing is selected.
    ///
    /// Tracks reactive changes when read inside a build closure or effect.
    pub fn selection(&self) -> Option<(usize, usize)> {
        let _ = self.revision.get();
        self.selection_untracked()
    }

    /// Non-reactive version of [`selection`](Self::selection).
    pub fn selection_untracked(&self) -> Option<(usize, usize)> {
        self.inner.borrow().normalized_range(None)
    }

    /// Returns the currently selected slice of `text`, clamped safely to UTF-8
    /// character boundaries, or `None` when no non-empty range is selected.
    ///
    /// Tracks reactive changes when read inside a build closure or effect.
    pub fn selected_text<'a>(&self, text: &'a str) -> Option<&'a str> {
        let _ = self.revision.get();
        self.selected_text_untracked(text)
    }

    /// Non-reactive version of [`selected_text`](Self::selected_text).
    pub fn selected_text_untracked<'a>(&self, text: &'a str) -> Option<&'a str> {
        let (lo, hi) = self.clamped_range(text)?;
        text.get(lo..hi)
    }

    /// Returns `true` when a non-empty range is selected.
    ///
    /// Tracks reactive changes when read inside a build closure or effect.
    pub fn has_selection(&self) -> bool {
        self.selection().is_some()
    }

    /// Non-reactive version of [`has_selection`](Self::has_selection).
    pub fn has_selection_untracked(&self) -> bool {
        self.selection_untracked().is_some()
    }

    /// Returns `true` while the associated selectable text view holds focus.
    ///
    /// Tracks reactive changes when read inside a build closure or effect.
    pub fn focused(&self) -> bool {
        let _ = self.revision.get();
        self.inner.borrow().focused
    }

    /// Sets the selection endpoints `(anchor, active)` in UTF-8 byte offsets.
    pub fn set_selection(&self, anchor: usize, active: usize) {
        let changed = {
            let mut inner = self.inner.borrow_mut();
            let prev = inner.normalized_range(None);
            inner.anchor = anchor;
            inner.active = active;
            inner.normalized_range(None) != prev
        };
        if changed {
            self.bump();
        }
    }

    /// Selects the entire byte range `0..text_len`.
    pub fn select_all(&self, text_len: usize) {
        self.set_selection(0, text_len);
    }

    /// Clears the selection highlight and resets the anchor to `0`.
    pub fn clear(&self) {
        let changed = {
            let mut inner = self.inner.borrow_mut();
            let prev = inner.normalized_range(None);
            inner.anchor = 0;
            inner.active = 0;
            inner.dragging = false;
            inner.touch_selecting = false;
            inner.drag_mode = PointerDragMode::None;
            prev.is_some()
        };
        if changed {
            self.bump();
        }
    }

    /// Copies the currently selected substring of `text` to the clipboard.
    ///
    /// Returns `true` if non-empty selected text was copied.
    pub fn copy_selection(&self, text: &str) -> bool {
        let Some(selected) = self.selected_text_untracked(text) else {
            return false;
        };
        if selected.is_empty() {
            return false;
        }
        copy_text_to_clipboard(selected);
        true
    }

    fn bump(&self) {
        self.revision.update(|r| *r = r.wrapping_add(1));
    }

    fn clamped_range(&self, text: &str) -> Option<(usize, usize)> {
        let inner = self.inner.borrow();
        let len = text.len();
        let a = text.floor_char_boundary(inner.anchor.min(len));
        let b = text.floor_char_boundary(inner.active.min(len));
        let lo = a.min(b);
        let hi = a.max(b);
        (lo < hi).then_some((lo, hi))
    }

    fn selection_info(&self, text: &str, color: Color) -> Option<SelectionInfo> {
        let inner = self.inner.borrow();
        let len = text.len();
        let anchor = text.floor_char_boundary(inner.anchor.min(len));
        let active = text.floor_char_boundary(inner.active.min(len));
        (anchor != active).then_some(SelectionInfo {
            anchor,
            active,
            color,
        })
    }

    /// Synchronizes state with the current text on rebuild.
    ///
    /// Preserves the active selection when the text is unchanged across parent
    /// rebuilds; clears stale selection if the underlying static text content
    /// was replaced with a different string.
    fn sync_text(&self, text: &Rc<str>) {
        let mut inner = self.inner.borrow_mut();
        match &inner.last_text {
            Some(prev) if prev.as_ref() == text.as_ref() => {}
            Some(_) => {
                inner.anchor = 0;
                inner.active = 0;
                inner.dragging = false;
                inner.touch_selecting = false;
                inner.drag_mode = PointerDragMode::None;
                inner.last_text = Some(Rc::clone(text));
            }
            None => {
                // Clamp any programmatically pre-seeded selection without clearing it.
                let len = text.len();
                inner.anchor = text.floor_char_boundary(inner.anchor.min(len));
                inner.active = text.floor_char_boundary(inner.active.min(len));
                inner.last_text = Some(Rc::clone(text));
            }
        }
    }

    fn mutate_selection(
        &self,
        text: &str,
        on_selection_change: Option<&Rc<dyn Fn(Option<&str>)>>,
        f: impl FnOnce(&mut SelectableTextInner),
    ) {
        let (changed, next_range) = {
            let mut inner = self.inner.borrow_mut();
            let prev = inner.normalized_range(Some(text.len()));
            f(&mut inner);
            let len = text.len();
            inner.anchor = text.floor_char_boundary(inner.anchor.min(len));
            inner.active = text.floor_char_boundary(inner.active.min(len));
            let next = inner.normalized_range(Some(len));
            (prev != next, next)
        };
        if changed {
            self.bump();
            if let Some(cb) = on_selection_change {
                let slice = next_range.and_then(|(lo, hi)| text.get(lo..hi));
                cb(slice);
            }
        }
    }
}

// =============================================================================
// SelectableText<B> wrapper (keeps Label and RichLabel pure-data / Send + Sync)
// =============================================================================

/// Builder wrapper produced by [`Label::selection_state`],
/// [`Label::on_selection_change`], [`RichLabel::selection_state`], and
/// [`RichLabel::on_selection_change`].
///
/// Holding the non-`Send` reactive [`SelectableTextState`] and selection-change
/// callback on this wrapper keeps [`Label`] and [`RichLabel`] pure-data
/// (`Send + Sync + UnwindSafe + RefUnwindSafe`) builders for the common
/// zero-boilerplate `.selectable(true)` case.
pub struct SelectableText<B> {
    builder: B,
    selection_state: Option<SelectableTextState>,
    on_selection_change: Option<Rc<dyn Fn(Option<&str>)>>,
    selectable_override: Option<bool>,
}

impl<B> SelectableText<B> {
    pub(crate) fn with_state(builder: B, state: SelectableTextState) -> Self {
        Self {
            builder,
            selection_state: Some(state),
            on_selection_change: None,
            selectable_override: None,
        }
    }

    pub(crate) fn with_callback(builder: B, callback: Rc<dyn Fn(Option<&str>)>) -> Self {
        Self {
            builder,
            selection_state: None,
            on_selection_change: Some(callback),
            selectable_override: None,
        }
    }

    /// Binds an explicit [`SelectableTextState`] handle for programmatic
    /// selection reads and updates.
    pub fn selection_state(mut self, state: &SelectableTextState) -> Self {
        self.selection_state = Some(state.clone());
        self
    }

    /// Registers a callback invoked whenever the selected text changes
    /// (`Some(slice)` when non-empty, `None` when cleared).
    pub fn on_selection_change(mut self, f: impl Fn(Option<&str>) + 'static) -> Self {
        self.on_selection_change = Some(Rc::new(f));
        self
    }

    /// Explicitly enables or disables text selection (defaults to `true` when
    /// constructed via `selection_state` or `on_selection_change`).
    pub fn selectable(mut self, selectable: bool) -> Self {
        self.selectable_override = Some(selectable);
        self
    }
}

impl SelectableText<Label> {
    /// Assigns an explicit stable key to the underlying [`Label`].
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.builder = self.builder.key(key);
        self
    }

    /// Builds the wrapped selectable [`Label`] into a [`View`].
    pub fn build(self) -> View {
        let builder = match self.selectable_override {
            Some(sel) => self.builder.selectable(sel),
            None => self.builder.selectable(true),
        };
        builder.build_with_selection(self.selection_state, self.on_selection_change)
    }
}

impl From<SelectableText<Label>> for View {
    fn from(wrapped: SelectableText<Label>) -> Self {
        wrapped.build()
    }
}

impl SelectableText<RichLabel> {
    /// Assigns an explicit stable key to the underlying [`RichLabel`].
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.builder = self.builder.key(key);
        self
    }

    /// Builds the wrapped selectable [`RichLabel`] into a [`View`].
    pub fn build(self) -> View {
        let builder = match self.selectable_override {
            Some(sel) => self.builder.selectable(sel),
            None => self.builder.selectable(true),
        };
        builder.build_with_selection(self.selection_state, self.on_selection_change)
    }
}

impl From<SelectableText<RichLabel>> for View {
    fn from(wrapped: SelectableText<RichLabel>) -> Self {
        wrapped.build()
    }
}

// =============================================================================
// Clipboard bridge
// =============================================================================

/// Copies `text` to the platform clipboard (native desktop via `arboard`,
/// browser via `WebClipboard`, plus the in-process fallback used by tests and
/// headless/no-clipboard builds).
pub(crate) fn copy_text_to_clipboard(text: &str) {
    write_clipboard(text);
}

// =============================================================================
// Shared selectable text view builder
// =============================================================================

/// Optional Markdown link integration hooks for a selectable text run.
#[cfg(feature = "markdown")]
pub(crate) struct SelectableLinkHooks {
    /// True when the entire text run is a single link span.
    pub whole_run_is_link: bool,
    /// Returns `Some(link_index)` when `(window_x, window_y)` hits a link span.
    pub hit_test_link: Rc<dyn Fn(&TextHitCache, f32, f32) -> Option<usize>>,
    /// Handles a non-dragged primary click on the run.
    pub on_click_link: Rc<dyn Fn(&PointerEvent) -> EventResult>,
    /// Handles keyboard events not consumed by text selection (e.g. Enter/Space/Left/Right).
    pub on_key_link: Rc<dyn Fn(&KeyEvent) -> EventResult>,
}

/// Configuration for [`build_selectable_text_view`].
pub(crate) struct SelectableTextConfig {
    /// Stable component + `TextHitCache` key for the text view.
    pub key: String,
    /// Plain text matching the view's `TextContent::text`.
    pub plain_text: Rc<str>,
    /// Optional caller-owned selection state; `None` uses scoped `component_state()`.
    pub external_state: Option<SelectableTextState>,
    /// Explicit selection highlight color (from `.theme(&t)`); `None` tracks ambient theme.
    pub selection_color: Option<Color>,
    /// Explicit focus ring parameters (from `.theme(&t)`); `None` tracks ambient theme.
    pub focus_ring: Option<(FocusRingTheme, Color)>,
    /// Optional selection change observer.
    pub on_selection_change: Option<Rc<dyn Fn(Option<&str>)>>,
    /// Wraps the scoped `component` in a transparent flex container so caller
    /// `.with_style(...)` / `.key(...)` calls after `.build()` survive partial
    /// `patch_subtree` updates.
    pub wrap_outer: bool,
    /// Optional Markdown link hooks.
    #[cfg(feature = "markdown")]
    pub link_hooks: Option<SelectableLinkHooks>,
}

/// Builds a read-only selectable and copyable static text [`View`] backed by
/// an isolated [`component`] so drag-selection only patches this text leaf.
pub(crate) fn build_selectable_text_view(
    config: SelectableTextConfig,
    build_base_view: impl Fn() -> View + 'static,
) -> View {
    let SelectableTextConfig {
        key,
        plain_text,
        external_state,
        selection_color,
        focus_ring,
        on_selection_change,
        wrap_outer,
        #[cfg(feature = "markdown")]
        link_hooks,
    } = config;

    let comp_key = key.clone();
    let comp_view = component(comp_key, move || {
        let state = external_state
            .clone()
            .unwrap_or_else(|| component_state().selectable_text("sel"));
        state.sync_text(&plain_text);

        // Subscribe this isolated component to selection updates.
        let _rev = state.revision.get();

        let (resolved_sel_color, resolved_ring, resolved_ring_color) =
            match (selection_color, &focus_ring) {
                (Some(sc), Some((ring, rc))) => (sc, ring.clone(), *rc),
                (sc_opt, ring_opt) => {
                    let theme = ThemeContext::current_theme();
                    let sc = sc_opt.unwrap_or_else(|| {
                        theme
                            .text_input()
                            .selection_color
                            .unwrap_or(theme.colors().selection)
                    });
                    let (ring, rc) = match ring_opt {
                        Some((r, c)) => (r.clone(), *c),
                        None => (theme.focus_ring().clone(), theme.colors().focus_ring),
                    };
                    (sc, ring, rc)
                }
            };

        #[cfg(feature = "markdown")]
        let hovering_link_sig = link_hooks
            .as_ref()
            .filter(|h| !h.whole_run_is_link)
            .map(|_| component_state().bool("hover-link", false));

        #[cfg(feature = "markdown")]
        let cursor = match (&link_hooks, &hovering_link_sig) {
            (Some(hooks), _) if hooks.whole_run_is_link => CursorStyle::Pointer,
            (Some(_), Some(sig)) if sig.get() => CursorStyle::Pointer,
            _ => CursorStyle::Text,
        };
        #[cfg(not(feature = "markdown"))]
        let cursor = CursorStyle::Text;

        let edit_info = TextEditInfo {
            caret: None,
            selection: state.selection_info(&plain_text, resolved_sel_color),
        };

        let mut view = build_base_view()
            .with_style(move |s| s.pointer_events(true).cursor(cursor))
            .text_edit_info(Some(edit_info))
            .focusable(true);

        // Mouse & touch pointer down
        view = view.on_pointer_down({
            let state = state.clone();
            let text_key = key.clone();
            let plain_text = Rc::clone(&plain_text);
            let on_selection_change = on_selection_change.clone();
            move |e: &PointerEvent| {
                if e.pointer_type == PointerType::Touch {
                    // Never capture on touch-down so enclosing scroll views can
                    // still steal swipes and link taps still fire cleanly.
                    let mut inner = state.inner.borrow_mut();
                    inner.press_origin = Some((e.x, e.y));
                    inner.press_click_count = e.click_count;
                    inner.dragged = false;
                    return EventResult::Propagate;
                }
                if e.button != 0 {
                    return EventResult::Propagate;
                }

                let byte_idx = crate::text_hit_test(&text_key, e.x, e.y);
                state.mutate_selection(&plain_text, on_selection_change.as_ref(), |inner| {
                    inner.press_origin = Some((e.x, e.y));
                    inner.press_click_count = e.click_count;
                    inner.dragged = false;
                    inner.dragging = true;
                    inner.touch_selecting = false;

                    let Some(raw_idx) = byte_idx else {
                        // Without geometry yet (e.g. headless layout before first frame),
                        // preserve existing anchor and fall back cleanly.
                        if e.click_count >= 3 {
                            inner.anchor = 0;
                            inner.active = plain_text.len();
                            inner.drag_mode = PointerDragMode::Line {
                                anchor_line: (0, plain_text.len()),
                            };
                        } else if !e.modifiers.shift {
                            inner.anchor = 0;
                            inner.active = 0;
                            inner.drag_mode = PointerDragMode::Char;
                        }
                        return;
                    };

                    let clamped = plain_text.floor_char_boundary(raw_idx.min(plain_text.len()));
                    let multiline = plain_text.contains('\n');
                    if e.modifiers.shift {
                        let old_anchor = inner.anchor.min(plain_text.len());
                        match e.click_count {
                            2 => {
                                let (a, b) = extend_word_drag(
                                    &plain_text,
                                    (old_anchor, old_anchor),
                                    clamped,
                                    false,
                                );
                                inner.anchor = a;
                                inner.active = b;
                                inner.drag_mode = PointerDragMode::Word {
                                    anchor_word: (old_anchor, old_anchor),
                                };
                            }
                            3 => {
                                let (a, b) = extend_line_drag(
                                    &plain_text,
                                    (old_anchor, old_anchor),
                                    clamped,
                                    multiline,
                                    false,
                                );
                                inner.anchor = a;
                                inner.active = b;
                                inner.drag_mode = PointerDragMode::Line {
                                    anchor_line: (old_anchor, old_anchor),
                                };
                            }
                            4.. => {
                                inner.anchor = 0;
                                inner.active = plain_text.len();
                                inner.drag_mode = PointerDragMode::Line {
                                    anchor_line: (0, plain_text.len()),
                                };
                            }
                            _ => {
                                inner.anchor = old_anchor;
                                inner.active = clamped;
                                inner.drag_mode = PointerDragMode::Char;
                            }
                        }
                    } else {
                        match e.click_count {
                            2 => {
                                let (start, end) = select_word_range(&plain_text, clamped, false);
                                inner.anchor = start;
                                inner.active = end;
                                inner.drag_mode = PointerDragMode::Word {
                                    anchor_word: (start, end),
                                };
                            }
                            3 => {
                                let (start, end) = if multiline {
                                    lumina::api::line_boundary_at(&plain_text, clamped)
                                } else {
                                    (0, plain_text.len())
                                };
                                inner.anchor = start;
                                inner.active = end;
                                inner.drag_mode = PointerDragMode::Line {
                                    anchor_line: (start, end),
                                };
                            }
                            4.. => {
                                inner.anchor = 0;
                                inner.active = plain_text.len();
                                inner.drag_mode = PointerDragMode::Line {
                                    anchor_line: (0, plain_text.len()),
                                };
                            }
                            _ => {
                                inner.anchor = clamped;
                                inner.active = clamped;
                                inner.drag_mode = PointerDragMode::Char;
                            }
                        }
                    }
                });

                EventResult::ConsumeAndCapture
            }
        });

        // Touch long-press: select word and begin word-level touch drag without
        // interfering with normal single-tap link clicks or touch scrolling.
        view = view.on_long_press({
            let state = state.clone();
            let text_key = key.clone();
            let plain_text = Rc::clone(&plain_text);
            let on_selection_change = on_selection_change.clone();
            move |e: &PointerEvent| {
                if e.pointer_type != PointerType::Touch {
                    return EventResult::Propagate;
                }
                let Some(raw_idx) = crate::text_hit_test(&text_key, e.x, e.y) else {
                    return EventResult::Propagate;
                };
                let clamped = plain_text.floor_char_boundary(raw_idx.min(plain_text.len()));
                state.mutate_selection(&plain_text, on_selection_change.as_ref(), |inner| {
                    let (start, end) = select_word_range(&plain_text, clamped, false);
                    inner.anchor = start;
                    inner.active = end;
                    inner.dragging = false;
                    inner.touch_selecting = true;
                    inner.dragged = true;
                    inner.drag_mode = PointerDragMode::Word {
                        anchor_word: (start, end),
                    };
                });
                EventResult::ConsumeAndCapture
            }
        });

        // Pointer move: extend drag selection (mouse or active touch long-press)
        // and dynamically toggle Pointer vs I-beam cursor over mixed Markdown links.
        #[cfg(feature = "markdown")]
        let hit_test_link_for_move = link_hooks.as_ref().map(|h| Rc::clone(&h.hit_test_link));
        #[cfg(feature = "markdown")]
        let hover_sig_for_move = hovering_link_sig.clone();

        view = view.on_pointer_move({
            let state = state.clone();
            let text_key = key.clone();
            let plain_text = Rc::clone(&plain_text);
            let on_selection_change = on_selection_change.clone();
            move |e: &PointerEvent| {
                let (is_mouse_drag, is_touch_drag) = {
                    let inner = state.inner.borrow();
                    (
                        inner.dragging && e.pointer_type != PointerType::Touch,
                        inner.touch_selecting && e.pointer_type == PointerType::Touch,
                    )
                };

                if is_mouse_drag {
                    if e.buttons_down & 1 == 0 {
                        let mut inner = state.inner.borrow_mut();
                        inner.dragging = false;
                        inner.drag_mode = PointerDragMode::None;
                        return EventResult::Propagate;
                    }
                    if let Some(raw_idx) = crate::text_hit_test(&text_key, e.x, e.y) {
                        let clamped = plain_text.floor_char_boundary(raw_idx.min(plain_text.len()));
                        let multiline = plain_text.contains('\n');
                        state.mutate_selection(
                            &plain_text,
                            on_selection_change.as_ref(),
                            |inner| {
                                if let Some((ox, oy)) = inner.press_origin {
                                    let dx = e.x - ox;
                                    let dy = e.y - oy;
                                    if dx * dx + dy * dy
                                        >= LINK_DRAG_THRESHOLD_PX * LINK_DRAG_THRESHOLD_PX
                                    {
                                        inner.dragged = true;
                                    }
                                }
                                match inner.drag_mode {
                                    PointerDragMode::Word { anchor_word } => {
                                        let (a, b) = extend_word_drag(
                                            &plain_text,
                                            anchor_word,
                                            clamped,
                                            false,
                                        );
                                        inner.anchor = a;
                                        inner.active = b;
                                    }
                                    PointerDragMode::Line { anchor_line } => {
                                        let (a, b) = extend_line_drag(
                                            &plain_text,
                                            anchor_line,
                                            clamped,
                                            multiline,
                                            false,
                                        );
                                        inner.anchor = a;
                                        inner.active = b;
                                    }
                                    PointerDragMode::None | PointerDragMode::Char => {
                                        inner.active = clamped;
                                    }
                                }
                                if inner.anchor != inner.active {
                                    inner.dragged = true;
                                }
                            },
                        );
                    }
                    return EventResult::Consume;
                }

                if is_touch_drag {
                    if let Some(raw_idx) = crate::text_hit_test(&text_key, e.x, e.y) {
                        let clamped = plain_text.floor_char_boundary(raw_idx.min(plain_text.len()));
                        state.mutate_selection(
                            &plain_text,
                            on_selection_change.as_ref(),
                            |inner| {
                                if let PointerDragMode::Word { anchor_word } = inner.drag_mode {
                                    let (a, b) =
                                        extend_word_drag(&plain_text, anchor_word, clamped, false);
                                    inner.anchor = a;
                                    inner.active = b;
                                } else {
                                    inner.active = clamped;
                                }
                            },
                        );
                    }
                    return EventResult::Consume;
                }

                #[cfg(feature = "markdown")]
                if let (Some(hit_fn), Some(sig)) = (&hit_test_link_for_move, &hover_sig_for_move) {
                    let over_link = crate::read_text_geometry(&text_key, |cache| {
                        hit_fn(cache, e.x, e.y).is_some()
                    })
                    .unwrap_or(false);
                    if sig.get_untracked() != over_link {
                        sig.set(over_link);
                    }
                }

                EventResult::Propagate
            }
        });

        #[cfg(feature = "markdown")]
        if let Some(sig) = hovering_link_sig {
            view = view.on_mouse_leave(move |_| {
                if sig.get_untracked() {
                    sig.set(false);
                }
                EventResult::Propagate
            });
        }

        // Pointer up: end active drag and release capture.
        view = view.on_pointer_up({
            let state = state.clone();
            move |e: &PointerEvent| {
                let mut inner = state.inner.borrow_mut();
                let was_active = inner.dragging || inner.touch_selecting;
                inner.dragging = false;
                inner.touch_selecting = false;
                inner.drag_mode = PointerDragMode::None;
                if e.pointer_type == PointerType::Touch && !was_active {
                    return EventResult::Propagate;
                }
                if was_active {
                    EventResult::Release
                } else {
                    EventResult::Propagate
                }
            }
        });

        // Markdown link activation: fires only on clean single click without dragging.
        #[cfg(feature = "markdown")]
        if let Some(hooks) = &link_hooks {
            let on_click_link = Rc::clone(&hooks.on_click_link);
            let state = state.clone();
            view = view.on_click_event(move |event| {
                let allow_link = {
                    let inner = state.inner.borrow();
                    !inner.dragged
                        && inner.press_click_count <= 1
                        && inner.normalized_range(None).is_none()
                };
                if allow_link {
                    on_click_link(event)
                } else {
                    EventResult::Consume
                }
            });
        }

        // Keyboard: Copy, Select All, Escape to clear, Shift+navigation to adjust selection.
        #[cfg(feature = "markdown")]
        let on_key_link = link_hooks.as_ref().map(|h| Rc::clone(&h.on_key_link));

        view = view.on_key_down({
            let state = state.clone();
            let text_key = key.clone();
            let plain_text = Rc::clone(&plain_text);
            let on_selection_change = on_selection_change.clone();
            move |event: &KeyEvent| {
                if let KeyEvent::Down { key, modifiers } = event {
                    if *key == Key::Escape
                        && !modifiers.shift
                        && !modifiers.ctrl
                        && !modifiers.alt
                        && !modifiers.meta
                    {
                        if state.has_selection_untracked() {
                            state.mutate_selection(
                                &plain_text,
                                on_selection_change.as_ref(),
                                |inner| {
                                    inner.anchor = 0;
                                    inner.active = 0;
                                },
                            );
                            return EventResult::Consume;
                        }
                        return EventResult::Propagate;
                    }

                    if let Some(action) = match_text_edit_action(
                        *key,
                        modifiers.shift,
                        modifiers.ctrl,
                        modifiers.alt,
                        modifiers.meta,
                    ) {
                        let handled = apply_readonly_action(
                            &state,
                            &plain_text,
                            &text_key,
                            action,
                            on_selection_change.as_ref(),
                        );
                        if handled {
                            return EventResult::Consume;
                        }
                    }
                }

                #[cfg(feature = "markdown")]
                if let Some(ref link_key_handler) = on_key_link {
                    return link_key_handler(event);
                }

                EventResult::Propagate
            }
        });

        view = view.on_command({
            let state = state.clone();
            let text_key = key.clone();
            let plain_text = Rc::clone(&plain_text);
            let on_selection_change = on_selection_change.clone();
            move |cmd| {
                let action = match cmd {
                    lumina::StandardCommand::Copy => TextEditAction::Copy,
                    lumina::StandardCommand::SelectAll => TextEditAction::SelectAll,
                    _ => return EventResult::Propagate,
                };
                if apply_readonly_action(
                    &state,
                    &plain_text,
                    &text_key,
                    action,
                    on_selection_change.as_ref(),
                ) {
                    EventResult::Consume
                } else {
                    EventResult::Propagate
                }
            }
        });

        // Focus & blur: losing focus clears the selection highlight cleanly.
        view = view.on_focus({
            let state = state.clone();
            move || {
                state.inner.borrow_mut().focused = true;
                EventResult::Propagate
            }
        });
        view = view.on_blur({
            let state = state.clone();
            let plain_text = Rc::clone(&plain_text);
            let on_selection_change = on_selection_change.clone();
            move || {
                state.mutate_selection(&plain_text, on_selection_change.as_ref(), |inner| {
                    inner.focused = false;
                    inner.dragging = false;
                    inner.touch_selecting = false;
                    inner.drag_mode = PointerDragMode::None;
                    inner.anchor = 0;
                    inner.active = 0;
                });
                EventResult::Propagate
            }
        });

        focus_on_itself(
            view,
            resolved_ring.style,
            resolved_ring.width,
            resolved_ring_color,
            resolved_ring.offset,
        )
    });

    if wrap_outer {
        View::new()
            .style(Style::new().column().align(AlignItems::Stretch))
            .child(comp_view)
    } else {
        comp_view
    }
}

/// Applies read-only selection and copy keyboard actions.
///
/// Returns `true` when the action was handled and should be consumed.
fn apply_readonly_action(
    state: &SelectableTextState,
    text: &str,
    text_key: &str,
    action: TextEditAction,
    on_selection_change: Option<&Rc<dyn Fn(Option<&str>)>>,
) -> bool {
    match action {
        TextEditAction::Copy => state.copy_selection(text),
        TextEditAction::SelectAll => {
            if text.is_empty() {
                return false;
            }
            state.mutate_selection(text, on_selection_change, |inner| {
                inner.anchor = 0;
                inner.active = text.len();
            });
            true
        }
        TextEditAction::SelectLeft => {
            state.mutate_selection(text, on_selection_change, |inner| {
                inner.active = step_horizontal_readonly(text, inner.active, text_key, false);
            });
            true
        }
        TextEditAction::SelectRight => {
            state.mutate_selection(text, on_selection_change, |inner| {
                inner.active = step_horizontal_readonly(text, inner.active, text_key, true);
            });
            true
        }
        TextEditAction::SelectWordLeft => {
            state.mutate_selection(text, on_selection_change, |inner| {
                inner.active = step_word_horizontal_readonly(text, inner.active, text_key, false);
            });
            true
        }
        TextEditAction::SelectWordRight => {
            state.mutate_selection(text, on_selection_change, |inner| {
                inner.active = step_word_horizontal_readonly(text, inner.active, text_key, true);
            });
            true
        }
        TextEditAction::SelectToLineStart => {
            state.mutate_selection(text, on_selection_change, |inner| {
                inner.active = line_start(text, inner.active);
            });
            true
        }
        TextEditAction::SelectToLineEnd => {
            state.mutate_selection(text, on_selection_change, |inner| {
                inner.active = line_end(text, inner.active);
            });
            true
        }
        TextEditAction::SelectToDocumentStart => {
            state.mutate_selection(text, on_selection_change, |inner| {
                inner.active = 0;
            });
            true
        }
        TextEditAction::SelectToDocumentEnd => {
            state.mutate_selection(text, on_selection_change, |inner| {
                inner.active = text.len();
            });
            true
        }
        TextEditAction::SelectUp => {
            state.mutate_selection(text, on_selection_change, |inner| {
                inner.active = step_vertical_readonly(text, inner.active, text_key, false);
            });
            true
        }
        TextEditAction::SelectDown => {
            state.mutate_selection(text, on_selection_change, |inner| {
                inner.active = step_vertical_readonly(text, inner.active, text_key, true);
            });
            true
        }
        _ => false,
    }
}

fn step_horizontal_readonly(text: &str, cursor: usize, text_key: &str, right: bool) -> usize {
    if let Some(Some(next)) = crate::read_text_geometry(text_key, |layout| {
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
    }) {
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

fn step_word_horizontal_readonly(text: &str, cursor: usize, text_key: &str, right: bool) -> usize {
    let rtl = crate::read_text_geometry(text_key, |layout| layout.rtl)
        .unwrap_or_else(|| crate::current_direction().is_rtl());
    let forward = if rtl { !right } else { right };
    if forward {
        next_word(text, cursor)
    } else {
        prev_word(text, cursor)
    }
}

fn step_vertical_readonly(text: &str, cursor: usize, text_key: &str, down: bool) -> usize {
    let visual = crate::read_text_geometry(text_key, |layout| {
        let laid_out_end = layout.rows.last()?.iter().map(|&(_, byte)| byte).max()?;
        if laid_out_end != text.len() {
            return None;
        }
        let (row, x) = layout.caret_position(cursor)?;
        let target = if down {
            Some(row + 1)
        } else {
            row.checked_sub(1)
        };
        Some(
            target
                .and_then(|r| layout.offset_in_row(r, x))
                .unwrap_or(cursor),
        )
    });
    visual.flatten().unwrap_or_else(|| {
        if down {
            cursor_down_logical(text, cursor)
        } else {
            cursor_up_logical(text, cursor)
        }
    })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    use lumina::layout::TextMeasurer;
    use lumina::{
        CursorStyle, InteractionContext, Key, KeyEvent, Modifiers, PointerEvent, PointerEventKind,
        PointerType, RichText, Role, Space, Style, TextHitCache, View, ViewTree,
    };

    use super::*;
    use crate::component::{
        clear_for_test, live_count, live_store_count, process_partial_updates, sync_components,
    };
    use crate::layout::{hstack, label};
    use crate::widgets::rich_label;
    use crate::widgets::touch_selection::read_clipboard;

    struct MockMeasurer;
    impl TextMeasurer for MockMeasurer {
        fn measure_text(
            &mut self,
            text: &str,
            font_size: f32,
            line_height: f32,
            _max_width: Option<f32>,
            _font_weight: Option<u16>,
            _font_family: Option<&str>,
        ) -> (f32, f32) {
            let lines = text.split('\n').count().max(1);
            let max_chars = text.split('\n').map(str::len).max().unwrap_or(0);
            (
                (max_chars as f32 * font_size * 0.6).max(10.0),
                lines as f32 * line_height.max(20.0),
            )
        }
    }

    fn primary_mod() -> Modifiers {
        if cfg!(target_os = "macos") {
            Modifiers {
                meta: true,
                ..Modifiers::default()
            }
        } else {
            Modifiers {
                ctrl: true,
                ..Modifiers::default()
            }
        }
    }

    fn install_mono_cache(key: &str, text: &str, origin_x: f32, origin_y: f32, line_h: f32) {
        let mut rows = Vec::new();
        let mut row_bounds = Vec::new();
        let mut byte_offset = 0usize;
        for (row_idx, line) in text.split('\n').enumerate() {
            let mut boundaries = Vec::with_capacity(line.len() + 1);
            for (i, _) in line.char_indices() {
                boundaries.push((i as f32 * 10.0, byte_offset + i));
            }
            boundaries.push((line.len() as f32 * 10.0, byte_offset + line.len()));
            rows.push(boundaries);
            row_bounds.push((row_idx as f32 * line_h, line_h));
            byte_offset += line.len() + 1;
        }
        let mut cache = TextHitCache::default();
        cache.text_origin = [origin_x, origin_y];
        cache.rows = rows;
        cache.row_bounds = row_bounds;
        cache.line_height = line_h;
        crate::set_text_hit_cache(HashMap::from([(key.to_string(), cache)]));
    }

    fn clear_cache() {
        crate::set_text_hit_cache(HashMap::new());
    }

    #[test]
    fn label_drag_select_cursor_and_copy_through_view_tree() {
        clear_for_test();
        let observed: Rc<RefCell<Vec<Option<String>>>> = Rc::new(RefCell::new(Vec::new()));
        let observed_cb = Rc::clone(&observed);

        let text = "Hello selectable world";
        let root = View::new()
            .style(Style::new().width(400.0).height(200.0).column())
            .child(
                label(text)
                    .selectable(true)
                    .key("lbl")
                    .on_selection_change(move |s| {
                        observed_cb.borrow_mut().push(s.map(str::to_owned));
                    })
                    .build(),
            );

        let mut tree = ViewTree::new(root).expect("tree");
        sync_components(&tree);
        tree.compute_layout_with_text(400.0, 200.0, &mut MockMeasurer)
            .expect("layout");

        let (lbl_id, b) = tree.view_by_key("lbl").expect("lbl view");
        install_mono_cache("lbl", text, b.x, b.y, 20.0);

        let mut ctx = InteractionContext::new();
        let y = b.y + 8.0;

        // Hover over selectable label -> I-beam cursor.
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(b.x + 20.0, y),
            PointerEventKind::Move,
        );
        assert_eq!(tree.hovered_cursor(&ctx), CursorStyle::Text);

        // Press at byte 6 ("s" of "selectable") and drag to byte 16 (end of "selectable").
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(b.x + 60.0, y),
            PointerEventKind::Down,
        );
        let mut drag_move = PointerEvent::new(b.x + 160.0, y);
        drag_move.buttons_down = 1;
        tree.handle_pointer_event(&mut ctx, drag_move, PointerEventKind::Move);
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(b.x + 160.0, y),
            PointerEventKind::Up,
        );

        assert!(
            process_partial_updates(&mut tree, |_, _| {}) > 0,
            "drag selection should trigger scoped component patch"
        );
        tree.compute_layout_with_text(400.0, 200.0, &mut MockMeasurer)
            .expect("relayout");

        let (patched_id, _) = tree.view_by_key("lbl").expect("lbl after patch");
        {
            let view = tree.view_at(patched_id).expect("view");
            let edit = view
                .text_content()
                .and_then(|tc| tc.edit_info.as_ref())
                .expect("edit_info");
            assert!(edit.caret.is_none(), "static text must never draw a caret");
            let sel = edit.selection.as_ref().expect("selection highlight");
            assert_eq!((sel.anchor, sel.active), (6, 16));
            assert_eq!(view.a11y().role, Role::StaticText);
            assert_eq!(view.a11y().label.as_deref(), Some(text));
        }
        assert_eq!(
            observed.borrow().last().and_then(|o| o.as_deref()),
            Some("selectable")
        );

        // Cmd/Ctrl+C copies the selected substring.
        let consumed = tree.handle_key_event(&mut ctx, KeyEvent::down(Key::C, primary_mod()));
        assert!(
            consumed,
            "Cmd/Ctrl+C should be consumed when selection is non-empty"
        );
        assert_eq!(read_clipboard().as_deref(), Some("selectable"));

        // Verify IME is never summoned.
        assert!(
            tree.focused_ime(&ctx).is_none(),
            "selectable static text must never activate IME / soft keyboard"
        );
        let _ = lbl_id;
        clear_cache();
    }

    #[test]
    fn double_click_triple_click_and_shift_click_through_view_tree() {
        clear_for_test();
        let text = "line one\nline two here\nline three";
        let state = SelectableTextState::new();
        let root = View::new()
            .style(Style::new().width(400.0).height(200.0).column())
            .child(label(text).key("multi").selection_state(&state).build());

        let mut tree = ViewTree::new(root).expect("tree");
        sync_components(&tree);
        tree.compute_layout_with_text(400.0, 200.0, &mut MockMeasurer)
            .expect("layout");
        let (_, b) = tree.view_by_key("multi").expect("multi");
        install_mono_cache("multi", text, b.x, b.y, 20.0);

        let mut ctx = InteractionContext::new();
        let line2_y = b.y + 28.0;
        let word_x = b.x + 65.0; // inside "two" (line 2 offset 5..8 -> bytes 14..17)

        // Double-click inside "two" -> selects "two".
        for _ in 0..2 {
            tree.handle_pointer_event(
                &mut ctx,
                PointerEvent::new(word_x, line2_y),
                PointerEventKind::Down,
            );
            tree.handle_pointer_event(
                &mut ctx,
                PointerEvent::new(word_x, line2_y),
                PointerEventKind::Up,
            );
        }
        assert_eq!(state.selected_text_untracked(text), Some("two"));

        // Third click at same spot -> selects entire second line ("line two here").
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(word_x, line2_y),
            PointerEventKind::Down,
        );
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(word_x, line2_y),
            PointerEventKind::Up,
        );
        assert_eq!(state.selected_text_untracked(text), Some("line two here"));

        // Single click on line 1 offset 5 (far from previous click so click_count resets to 1),
        // then Shift+Click at offset 8 -> selects "one".
        let line1_y = b.y + 8.0;
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(b.x + 50.0, line1_y),
            PointerEventKind::Down,
        );
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(b.x + 50.0, line1_y),
            PointerEventKind::Up,
        );
        assert_eq!(state.selection_untracked(), None);

        let shift_down = PointerEvent::new(b.x + 80.0, line1_y).with_modifiers(Modifiers {
            shift: true,
            ..Modifiers::default()
        });
        tree.handle_pointer_event(&mut ctx, shift_down, PointerEventKind::Down);
        tree.handle_pointer_event(&mut ctx, shift_down, PointerEventKind::Up);
        assert_eq!(state.selected_text_untracked(text), Some("one"));

        clear_cache();
    }

    #[test]
    fn keyboard_select_all_shift_navigation_escape_and_blur_clear() {
        clear_for_test();
        let text = "Alpha Beta";
        let state = SelectableTextState::new();
        let root = View::new()
            .style(Style::new().width(400.0).height(200.0).column())
            .child(label(text).key("kbd").selection_state(&state).build())
            .child(
                View::new()
                    .key("bg")
                    .style(Style::new().width(400.0).height(100.0)),
            );

        let mut tree = ViewTree::new(root).expect("tree");
        sync_components(&tree);
        tree.compute_layout_with_text(400.0, 200.0, &mut MockMeasurer)
            .expect("layout");
        let (_, b) = tree.view_by_key("kbd").expect("kbd");
        let (_, bg_b) = tree.view_by_key("bg").expect("bg");
        install_mono_cache("kbd", text, b.x, b.y, 20.0);

        let mut ctx = InteractionContext::new();
        ctx.set_focused(Some("kbd".to_string()));

        // Shift+Right twice from offset 0 -> "Al"
        let shift = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        assert!(tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Right, shift)));
        assert!(tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Right, shift)));
        assert_eq!(state.selected_text_untracked(text), Some("Al"));

        // Cmd/Ctrl+A selects all.
        assert!(tree.handle_key_event(&mut ctx, KeyEvent::down(Key::A, primary_mod())));
        assert_eq!(state.selected_text_untracked(text), Some("Alpha Beta"));

        // First Escape clears selection and consumes; second propagates.
        assert!(tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Escape, Modifiers::default())));
        assert_eq!(state.selection_untracked(), None);
        assert!(
            !tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Escape, Modifiers::default()))
        );

        // Re-select all, then click non-focusable background -> blurs and clears selection.
        assert!(tree.handle_key_event(&mut ctx, KeyEvent::down(Key::A, primary_mod())));
        assert_eq!(state.selected_text_untracked(text), Some("Alpha Beta"));
        let bg_x = bg_b.x + 20.0;
        let bg_y = bg_b.y + 20.0;
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(bg_x, bg_y),
            PointerEventKind::Down,
        );
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(bg_x, bg_y),
            PointerEventKind::Up,
        );
        assert_eq!(state.selection_untracked(), None);

        process_partial_updates(&mut tree, |_, _| {});
        let (kbd_id, _) = tree.view_by_key("kbd").expect("kbd");
        let edit = tree
            .view_at(kbd_id)
            .and_then(|v| v.text_content())
            .and_then(|tc| tc.edit_info.as_ref())
            .expect("edit_info");
        assert!(edit.selection.is_none());

        clear_cache();
    }

    #[test]
    fn rich_label_selectable_preserves_spans_and_copies_plain_text() {
        clear_for_test();
        let content = RichText::new()
            .text("Token: ")
            .bold("xyz-987")
            .text(" active");
        let state = SelectableTextState::new();
        let root = View::new()
            .style(Style::new().width(400.0).height(120.0).column())
            .child(
                rich_label(content)
                    .key("rich")
                    .selection_state(&state)
                    .build(),
            );

        let mut tree = ViewTree::new(root).expect("tree");
        sync_components(&tree);
        tree.compute_layout_with_text(400.0, 120.0, &mut MockMeasurer)
            .expect("layout");
        let (rich_id, b) = tree.view_by_key("rich").expect("rich");
        let plain = "Token: xyz-987 active";
        install_mono_cache("rich", plain, b.x, b.y, 20.0);

        let mut ctx = InteractionContext::new();
        let y = b.y + 8.0;
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(b.x + 70.0, y),
            PointerEventKind::Down,
        );
        let mut drag_move = PointerEvent::new(b.x + 140.0, y);
        drag_move.buttons_down = 1;
        tree.handle_pointer_event(&mut ctx, drag_move, PointerEventKind::Move);
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(b.x + 140.0, y),
            PointerEventKind::Up,
        );

        assert_eq!(state.selected_text_untracked(plain), Some("xyz-987"));
        assert!(tree.handle_key_event(&mut ctx, KeyEvent::down(Key::C, primary_mod())));
        assert_eq!(read_clipboard().as_deref(), Some("xyz-987"));

        process_partial_updates(&mut tree, |_, _| {});
        let view = tree.view_at(rich_id).expect("rich view");
        let tc = view.text_content().expect("tc");
        assert_eq!(tc.spans.len(), 1, "bold span must be preserved");
        assert_eq!(view.a11y().role, Role::StaticText);
        assert!(tree.focused_ime(&ctx).is_none());

        clear_cache();
    }

    #[test]
    fn selection_survives_parent_rebuild_and_cleans_up_on_unmount_churn() {
        clear_for_test();
        let build_scene = |text: &str, key: &str| {
            View::new()
                .style(Style::new().width(400.0).height(120.0).column())
                .child(label(text).selectable(true).key(key).build())
        };

        let mut tree = ViewTree::new(build_scene("Persistent text", "keep")).expect("tree");
        sync_components(&tree);
        tree.compute_layout_with_text(400.0, 120.0, &mut MockMeasurer)
            .expect("layout");
        let (_, b) = tree.view_by_key("keep").expect("keep");
        install_mono_cache("keep", "Persistent text", b.x, b.y, 20.0);

        let mut ctx = InteractionContext::new();
        ctx.set_focused(Some("keep".to_string()));
        assert!(tree.handle_key_event(&mut ctx, KeyEvent::down(Key::A, primary_mod())));
        process_partial_updates(&mut tree, |_, _| {});

        // Parent rebuild with identical text must preserve selection highlight.
        tree.set_root(build_scene("Persistent text", "keep"))
            .expect("rebuild");
        sync_components(&tree);
        let (keep_id, _) = tree.view_by_key("keep").expect("keep after rebuild");
        let sel = tree
            .view_at(keep_id)
            .and_then(|v| v.text_content())
            .and_then(|tc| tc.edit_info.as_ref())
            .and_then(|ei| ei.selection.as_ref());
        assert!(
            sel.is_some(),
            "selection must survive parent rebuild with same text"
        );

        // Parent rebuild with different text clears stale selection cleanly.
        tree.set_root(build_scene("Changed", "keep"))
            .expect("rebuild 2");
        sync_components(&tree);
        let (keep_id2, _) = tree.view_by_key("keep").expect("keep after change");
        let sel2 = tree
            .view_at(keep_id2)
            .and_then(|v| v.text_content())
            .and_then(|tc| tc.edit_info.as_ref())
            .and_then(|ei| ei.selection.as_ref());
        assert!(
            sel2.is_none(),
            "stale selection must clear when text changes"
        );

        // Mount/unmount churn of 120 dynamically keyed selectable labels leaks 0 entries.
        for i in 0..120 {
            let key = format!("churn-{i}");
            tree.set_root(build_scene("Ephemeral", &key))
                .expect("mount");
            sync_components(&tree);
        }
        tree.set_root(View::new()).expect("unmount all");
        sync_components(&tree);
        assert_eq!(
            live_count(),
            0,
            "all unmounted selectable components must be evicted"
        );
        assert_eq!(
            live_store_count(),
            0,
            "all unmounted selectable state stores must be evicted"
        );

        clear_cache();
    }

    #[test]
    fn post_build_style_and_key_survive_partial_update_and_hstack_sizes_intrinsically() {
        clear_for_test();
        let styled_lbl = label("Compact")
            .selectable(true)
            .key("inner-compact")
            .build()
            .with_style(|s| s.margin_top(12.0))
            .key("outer-compact");
        let sibling = View::new()
            .key("sib")
            .style(Style::new().width(40.0).height(20.0));
        let root = hstack([styled_lbl, sibling])
            .gap(Space::Sm)
            .build()
            .with_style(|s| s.width(400.0).height(80.0));

        let mut tree = ViewTree::new(root).expect("tree");
        sync_components(&tree);
        tree.compute_layout_with_text(400.0, 80.0, &mut MockMeasurer)
            .expect("layout");

        let (outer_id, outer_b) = tree.view_by_key("outer-compact").expect("outer");
        let (_, sib_b) = tree.view_by_key("sib").expect("sib");
        assert!(
            outer_b.width < 200.0 && sib_b.x >= outer_b.right(),
            "selectable label in hstack should keep intrinsic width: outer={outer_b:?}, sib={sib_b:?}"
        );

        let mut ctx = InteractionContext::new();
        ctx.set_focused(Some("inner-compact".to_string()));
        assert!(tree.handle_key_event(&mut ctx, KeyEvent::down(Key::A, primary_mod())));
        assert!(process_partial_updates(&mut tree, |_, _| {}) > 0);

        tree.compute_layout_with_text(400.0, 80.0, &mut MockMeasurer)
            .expect("relayout");
        let (outer_after, outer_b_after) = tree
            .view_by_key("outer-compact")
            .expect("outer survives patch");
        assert_eq!(outer_after, outer_id);
        assert!(
            (outer_b_after.y - outer_b.y).abs() < 0.5
                && (outer_b_after.width - outer_b.width).abs() < 0.5,
            "outer layout bounds must survive partial patch unchanged: before={outer_b:?}, after={outer_b_after:?}"
        );
    }

    #[test]
    fn touch_tap_does_not_capture_and_long_press_selects_word() {
        clear_for_test();
        let text = "Touch friendly words";
        let state = SelectableTextState::new();
        let root = View::new()
            .style(Style::new().width(400.0).height(120.0).column())
            .child(label(text).key("touch-lbl").selection_state(&state).build());

        let mut tree = ViewTree::new(root).expect("tree");
        sync_components(&tree);
        tree.compute_layout_with_text(400.0, 120.0, &mut MockMeasurer)
            .expect("layout");
        let (_, b) = tree.view_by_key("touch-lbl").expect("touch-lbl");
        install_mono_cache("touch-lbl", text, b.x, b.y, 20.0);

        let mut ctx = InteractionContext::new();
        let y = b.y + 8.0;
        let touch_down = PointerEvent::new(b.x + 80.0, y).with_pointer_type(PointerType::Touch);
        // Touch-down must not consume/capture so scroll views can steal drags.
        assert!(!tree.handle_pointer_event(&mut ctx, touch_down, PointerEventKind::Down));
        assert_eq!(state.selection_untracked(), None);

        // Full real touch sequence: press, hold past long-press threshold, drag word-by-word, lift.
        tree.handle_touch(
            &mut ctx,
            1,
            winit::event::TouchPhase::Started,
            b.x + 80.0,
            y,
        );
        ctx.tick_timers(0.6);
        assert!(
            tree.poll_touch_long_press(&mut ctx),
            "long-press timer should fire"
        );
        assert_eq!(state.selected_text_untracked(text), Some("friendly"));

        tree.handle_touch(&mut ctx, 1, winit::event::TouchPhase::Moved, b.x + 170.0, y);
        assert_eq!(state.selected_text_untracked(text), Some("friendly words"));

        tree.handle_touch(&mut ctx, 1, winit::event::TouchPhase::Ended, b.x + 170.0, y);
        assert_eq!(state.selected_text_untracked(text), Some("friendly words"));

        clear_cache();
    }

    #[test]
    fn label_and_rich_label_preserve_auto_traits() {
        fn assert_auto_traits<
            T: Send + Sync + std::panic::UnwindSafe + std::panic::RefUnwindSafe,
        >() {
        }
        assert_auto_traits::<crate::layout::Label>();
        assert_auto_traits::<crate::widgets::RichLabel>();
    }
}
