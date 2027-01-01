//! View-based text input widget with IME, clipboard, and undo/redo support.
//!
//! Provides a `text_input()` function that returns a builder producing a
//! `lumina::View` with full text editing capabilities.
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::text_input;
//! use lumina_ui::TextFieldState;
//!
//! let name = TextFieldState::new("");
//!
//! let view = text_input(&name)
//!     .key("name-input")
//!     .placeholder("Enter your name")
//!     .build();
//!
//! // Read the current value:
//! let current = name.get();
//! ```

use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;
use web_time::Instant;

#[cfg(test)]
use lumina::Modifiers;
use lumina::{
    AlignItems, Color, CursorStyle, EventResult, ImeAction, ImeContentKind, ImeContentType,
    ImeEvent, JustifyContent, Key, KeyEvent, PointerEvent, PointerType, PreeditStyle, Signal,
    Space, SpanStyle, Style, StyleOverride, StyledSpan, TextOverflow, View,
};

use lumina::Role;

use lumina::text::{TextEditAction, TextField, match_text_edit_action};

use crate::theme::{
    ControlShape, FocusIndicatorStyle, Gloss, StyledText, TextFieldVariant, TextMetrics, TextTier,
    Theme, ThemeContext,
};
use crate::theme::{ControlSize, ControlSizeSet, current_control_size};
use crate::widgets::claim_scoped_key;
use crate::widgets::icon::{IconSource, icon};
use crate::widgets::masked_text::MaskedText;
use crate::widgets::text_edit_common::{
    EditMode, apply_edit_action as apply_common_edit_action, apply_text_field_variant,
    handle_text_ime, resolve_field_gloss, types_character, validation_border_color,
    validation_focus_colors,
};
use crate::widgets::touch_selection::{
    TouchChromeTheme, TouchSelectionConfig, TouchSelectionSnapshot, build_touch_selection_overlays,
    handle_touch_click, handle_touch_down, handle_touch_long_press, handle_touch_move,
    handle_touch_up,
};
use crate::widgets::validation::{ValidationResult, ValidationRule};

// =============================================================================
// TextFieldState — persistent editing state
// =============================================================================

/// Persistent text editing state that survives across view rebuilds.
///
/// Wraps Lumina's [`TextField`] (cursor, selection, IME, undo/redo) and a
/// reactive [`Signal<String>`] so the application can observe text changes.
///
/// # Example
///
/// ```ignore
/// let email = TextFieldState::new("");
///
/// // In your build function:
/// let view = text_input(&email)
///     .key("email")
///     .placeholder("user@example.com")
///     .build();
///
/// // Read the current value anywhere:
/// let current = email.get();
/// ```
#[derive(Clone)]
pub struct TextFieldState {
    inner: Rc<RefCell<TextFieldInner>>,
}

struct TextFieldInner {
    field: TextField,
    value: Signal<String>,
    /// Whether this field currently has focus (updated via on_focus/on_blur).
    focused: Signal<bool>,
    /// Incremented on every mutation (text, cursor, selection).
    /// A reactive Signal so cursor-only changes (arrow keys, click-to-place)
    /// trigger rebuilds without requiring tick-based polling.
    revision: Signal<u64>,
    /// Reset on every mutation so cursor stays solid briefly after typing.
    last_activity: Instant,
    /// Cached blink phase for `needs_redraw()` change detection.
    last_blink_phase: bool,
    /// The grapheme a password field shows in clear just after it is typed.
    echo: Signal<Option<PasswordEcho>>,
    /// Vertical scroll offset (logical px) for multi-line text areas.
    scroll_y: Cell<f32>,
    /// Bumped on wheel/programmatic scroll so `text_area` re-renders cleanly.
    scroll_revision: Signal<u64>,
    /// Last `revision` reconciled with `scroll_y` for caret-following.
    last_caret_follow_rev: Cell<Option<u64>>,
    /// Active touch-selection handles / magnifier / edit-menu state.
    touch_selection: Signal<TouchSelectionSnapshot>,
    /// Persistent overlay visibility signal for selection handles + edit toolbar.
    touch_handles_visible: Signal<bool>,
    /// Persistent overlay visibility signal for the live magnifier loupe.
    touch_magnifier_visible: Signal<bool>,
    /// Set by `on_focus`, consumed by the immediately following `on_pointer_down`
    /// so the focusing tap is not mistaken for a tap on an already-focused caret.
    just_focused: Cell<bool>,
    /// Single touch tap coordinates deferred from `on_pointer_down` to `on_click`
    /// so swipe-scrolling over selected text never collapses the selection.
    pending_touch_tap: Cell<Option<(f32, f32, bool)>>,
    /// Active mouse drag granularity latched on primary-button pointer-down
    /// (single-click char, double-click word, triple-click line/all).
    pointer_drag: Cell<PointerDragMode>,
    /// Memoized spellcheck ranges keyed on committed text + global dictionary epoch.
    spellcheck_cache: RefCell<Option<SpellCheckCache>>,
    /// Right-click spellcheck context menu state (persists across rebuilds).
    #[cfg(feature = "overlays")]
    spell_menu_visible: Signal<bool>,
    #[cfg(feature = "overlays")]
    spell_menu_pos: Signal<(f32, f32)>,
    #[cfg(feature = "overlays")]
    spell_menu_target: Signal<Option<lumina::SpellRange>>,
}

/// Memoized `SpellChecker::check_text` result so idle frames do zero OS calls.
struct SpellCheckCache {
    text: String,
    epoch: u64,
    ranges: Vec<lumina::SpellRange>,
}

thread_local! {
    static SPELLCHECK_EPOCH: Cell<u64> = const { Cell::new(0) };
}

fn current_spellcheck_epoch() -> u64 {
    SPELLCHECK_EPOCH.with(Cell::get)
}

#[cfg_attr(not(feature = "overlays"), allow(dead_code))]
fn bump_spellcheck_epoch() {
    SPELLCHECK_EPOCH.with(|epoch| epoch.set(epoch.get().wrapping_add(1)));
}

/// Active mouse drag granularity for [`TextFieldState`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PointerDragMode {
    #[default]
    None,
    /// Single-click drag: extend selection character-by-character.
    Char,
    /// Double-click drag: extend selection word-by-word around `anchor_word`.
    Word { anchor_word: (usize, usize) },
    /// Triple-click drag: extend selection line-by-line (or whole single-line
    /// field) around `anchor_line`.
    Line { anchor_line: (usize, usize) },
}

/// A just-typed grapheme a password field draws in clear: shown while the
/// field is unchanged since, until `until`.
#[derive(Clone, Debug, PartialEq)]
struct PasswordEcho {
    range: Range<usize>,
    revision: u64,
    until: Instant,
}

impl TextFieldState {
    /// Creates a new text field state with the given initial text.
    pub fn new(initial: impl Into<String>) -> Self {
        let text: String = initial.into();
        let len = text.len();
        let value = Signal::new(text.clone());
        let mut field = TextField::new(&text).with_undo(100);
        field.set_cursor(len);
        Self {
            inner: Rc::new(RefCell::new(TextFieldInner {
                field,
                value,
                focused: Signal::new(false),
                revision: Signal::new(0u64),
                last_activity: Instant::now(),
                last_blink_phase: true,
                echo: Signal::new(None),
                scroll_y: Cell::new(0.0),
                scroll_revision: Signal::new(0u64),
                last_caret_follow_rev: Cell::new(None),
                touch_selection: Signal::new(TouchSelectionSnapshot::default()),
                touch_handles_visible: Signal::new(false),
                touch_magnifier_visible: Signal::new(false),
                just_focused: Cell::new(false),
                pending_touch_tap: Cell::new(None),
                pointer_drag: Cell::new(PointerDragMode::None),
                spellcheck_cache: RefCell::new(None),
                #[cfg(feature = "overlays")]
                spell_menu_visible: Signal::new(false),
                #[cfg(feature = "overlays")]
                spell_menu_pos: Signal::new((0.0, 0.0)),
                #[cfg(feature = "overlays")]
                spell_menu_target: Signal::new(None),
            })),
        }
    }

    /// Returns the stable `SignalId` backing this text field's value.
    pub(crate) fn signal_id(&self) -> lumina::SignalId {
        self.inner.borrow().value.id()
    }

    /// Returns the current text value.
    pub fn get(&self) -> String {
        self.inner.borrow().value.get()
    }

    /// Returns the current text value without establishing reactive tracking.
    pub fn get_untracked(&self) -> String {
        self.inner.borrow().value.get_untracked()
    }

    /// Sets the text value programmatically, resetting cursor to end.
    pub fn set(&self, text: &str) {
        {
            let mut inner = self.inner.borrow_mut();
            inner.field.set_text(text);
            inner.scroll_y.set(0.0);
            inner.last_caret_follow_rev.set(None);
        } // drop borrow_mut before Signal::set() — see with_field() for rationale
        self.inner.borrow().value.set(text.to_string());
    }

    /// Synchronizes the text value with an external source, doing nothing when
    /// the stored text already equals `text` (preserving cursor, selection,
    /// scroll offset, and reactive subscribers).
    pub fn sync(&self, text: &str) {
        if self.get_untracked() == text {
            return;
        }
        self.set(text);
    }

    /// Reconciles the vertical scroll offset for a multi-line text area.
    ///
    /// Tracks `scroll_revision` so wheel scrolling triggers rebuilds, preserves
    /// manual scroll positions across rebuilds, and adjusts scroll only when
    /// the text/caret revision actually changes after mount.
    pub(crate) fn resolve_scroll_y(
        &self,
        caret_top: f32,
        caret_bottom: f32,
        viewport_h: f32,
        max_scroll: f32,
    ) -> f32 {
        let (scroll_rev, rev) = {
            let inner = self.inner.borrow();
            (
                inner.scroll_revision.clone(),
                inner.revision.get_untracked(),
            )
        };
        let _ = scroll_rev.get();

        let inner = self.inner.borrow();
        let mut y = inner.scroll_y.get().clamp(0.0, max_scroll);
        let prev = inner.last_caret_follow_rev.get();
        if prev != Some(rev) {
            inner.last_caret_follow_rev.set(Some(rev));
            if prev.is_some() {
                if caret_top < y {
                    y = caret_top;
                } else if caret_bottom > y + viewport_h {
                    y = caret_bottom - viewport_h;
                }
                y = y.clamp(0.0, max_scroll);
            }
        }
        inner.scroll_y.set(y);
        y
    }

    /// Applies a vertical scroll delta in logical pixels, returning `true` when
    /// the offset actually moved (so boundary events can propagate outward).
    pub(crate) fn scroll_by_y(&self, delta_px: f32, max_scroll: f32) -> bool {
        if max_scroll <= 0.0 || delta_px.abs() < f32::EPSILON {
            return false;
        }
        let scroll_rev = {
            let inner = self.inner.borrow();
            let current = inner.scroll_y.get().clamp(0.0, max_scroll);
            let next = (current + delta_px).clamp(0.0, max_scroll);
            if (next - current).abs() < 0.01 {
                return false;
            }
            inner.scroll_y.set(next);
            inner.scroll_revision.clone()
        };
        scroll_rev.update(|n| *n = n.wrapping_add(1));
        true
    }

    /// Returns the current vertical scroll offset in logical pixels.
    #[cfg(test)]
    pub(crate) fn scroll_y(&self) -> f32 {
        self.inner.borrow().scroll_y.get()
    }

    /// Returns the reactive signal for observing text changes.
    pub fn signal(&self) -> Signal<String> {
        self.inner.borrow().value.clone()
    }

    /// Returns the reactive signal tracking whether this field has focus.
    pub fn focused_signal(&self) -> Signal<bool> {
        self.inner.borrow().focused.clone()
    }

    /// Returns the current cursor byte position.
    pub fn cursor(&self) -> usize {
        self.inner.borrow().field.cursor()
    }

    /// Returns the current selection as `(anchor, active)` byte offsets.
    pub fn selection(&self) -> (usize, usize) {
        let sel = self.inner.borrow().field.selection();
        (sel.anchor, sel.active)
    }

    /// Adjusts selection endpoints `(anchor, active)` without canceling an
    /// active IME composition or breaking undo grouping.
    pub fn adjust_selection(&self, anchor: usize, active: usize) {
        self.with_field(|f| f.adjust_selection(anchor, active));
    }

    /// Returns true if there is an active selection.
    pub fn has_selection(&self) -> bool {
        self.inner.borrow().field.has_selection()
    }

    /// Returns true if the IME is currently composing.
    pub fn is_composing(&self) -> bool {
        self.inner.borrow().field.is_composing()
    }

    /// Returns the current revision count (incremented on every mutation).
    pub fn revision(&self) -> u64 {
        self.inner.borrow().revision.get_untracked()
    }

    /// Returns the reactive revision signal.
    ///
    /// Fires on every mutation — text, cursor, or selection changes.
    /// The text_input widget tracks this internally; consumers don't
    /// need to poll via `on_tick`.
    pub fn revision_signal(&self) -> Signal<u64> {
        self.inner.borrow().revision.clone()
    }

    /// Returns whether the cursor should be visible right now.
    ///
    /// The cursor stays solid for one blink interval after any edit/movement,
    /// then alternates on/off. Pass `blink_ms = 0` to disable blinking.
    pub fn cursor_visible(&self, blink_ms: u64) -> bool {
        if blink_ms == 0 {
            return true;
        }
        let inner = self.inner.borrow();
        let elapsed = inner.last_activity.elapsed().as_millis() as u64;
        // Solid for one full interval after activity, then blink
        if elapsed < blink_ms {
            return true;
        }
        (elapsed / blink_ms).is_multiple_of(2)
    }

    /// Returns `true` if the cursor blink phase changed since the last call.
    ///
    /// Use this in your render loop to trigger rebuilds for cursor blinking.
    pub fn needs_redraw(&self, blink_ms: u64) -> bool {
        let visible = self.cursor_visible(blink_ms);
        let mut inner = self.inner.borrow_mut();
        if visible != inner.last_blink_phase {
            inner.last_blink_phase = visible;
            true
        } else {
            false
        }
    }

    #[cfg(test)]
    pub(crate) fn backdate_activity_for_test(&self, age: std::time::Duration) {
        let mut inner = self.inner.borrow_mut();
        if let Some(earlier) = Instant::now().checked_sub(age) {
            inner.last_activity = earlier;
        }
    }

    /// Applies a mutation to the inner TextField and syncs reactive signals.
    ///
    /// Always fires `revision` so cursor-only changes (arrow keys) trigger
    /// rebuilds. Only fires `value` when text content actually changed.
    pub(crate) fn with_field<R>(&self, f: impl FnOnce(&mut TextField) -> R) -> R {
        // Mutate the field and extract what we need, then DROP the borrow
        // before setting signals. Signal::set() can trigger a synchronous
        // reactive rebuild, which may call borrow() on this same RefCell
        // (e.g. focused_signal().get() during a text_input build). Holding
        // the borrow_mut across the set() would panic.
        let (result, new_rev, pending_text) = {
            let mut inner = self.inner.borrow_mut();
            let result = f(&mut inner.field);
            let new_rev = inner.revision.get_untracked() + 1;
            inner.last_activity = Instant::now();
            let text = inner.field.text().to_string();
            let pending = if text != inner.value.get_untracked() {
                Some(text)
            } else {
                None
            };
            (result, new_rev, pending)
        }; // borrow_mut released here

        // Always fire revision — cursor/selection changes need rebuilds too.
        // This is safe: borrow_mut is released, and the synchronous Effect
        // re-run only calls borrow() (shared ref) via with_field_ref().
        self.inner.borrow().revision.set(new_rev);
        if let Some(text) = pending_text {
            self.inner.borrow().value.set(text);
        }
        result
    }

    /// Reads from the inner TextField without mutation.
    pub(crate) fn with_field_ref<R>(&self, f: impl FnOnce(&TextField) -> R) -> R {
        let inner = self.inner.borrow();
        f(&inner.field)
    }

    /// Shows the grapheme at `range` in clear for `duration`, as a phone's
    /// password field echoes the character just typed. Any later change to
    /// the field ends it sooner. `timer_key` names the field's timer, so a
    /// newer echo replaces the older one's.
    pub(crate) fn echo(&self, range: Range<usize>, duration: Duration, timer_key: String) {
        let (signal, revision) = {
            let inner = self.inner.borrow();
            (inner.echo.clone(), inner.revision.get_untracked())
        };
        signal.set(Some(PasswordEcho {
            range,
            revision,
            until: Instant::now() + duration,
        }));
        if let Some(timer) = crate::current_timer() {
            timer.schedule(timer_key, duration, move || signal.set(None));
        }
    }

    /// The grapheme to draw in clear now: the latest echo, while the field is
    /// focused and unchanged since and its time has not run out. Read in a
    /// build, the build re-runs when the echo ends.
    pub(crate) fn current_echo(&self) -> Option<Range<usize>> {
        let inner = self.inner.borrow();
        let echo = inner.echo.get()?;
        let unchanged = echo.revision == inner.revision.get_untracked();
        let live = Instant::now() < echo.until && inner.focused.get_untracked();
        (unchanged && live).then_some(echo.range)
    }

    /// Returns the reactive touch-selection state signal.
    pub(crate) fn touch_selection_signal(&self) -> Signal<TouchSelectionSnapshot> {
        self.inner.borrow().touch_selection.clone()
    }

    /// Returns the persistent visibility signal for selection handles and edit menu.
    #[cfg(feature = "overlays")]
    pub(crate) fn touch_handles_visible(&self) -> Signal<bool> {
        self.inner.borrow().touch_handles_visible.clone()
    }

    /// Returns the persistent visibility signal for the live magnifier loupe.
    #[cfg(feature = "overlays")]
    pub(crate) fn touch_magnifier_visible(&self) -> Signal<bool> {
        self.inner.borrow().touch_magnifier_visible.clone()
    }

    /// Updates touch-selection state and keeps overlay visibility signals in sync.
    pub(crate) fn set_touch_selection(&self, snap: TouchSelectionSnapshot) {
        let (focused, touch_sig, handles_vis, mag_vis) = {
            let inner = self.inner.borrow();
            (
                inner.focused.get_untracked(),
                inner.touch_selection.clone(),
                inner.touch_handles_visible.clone(),
                inner.touch_magnifier_visible.clone(),
            )
        };
        let show_handles = focused && snap.active;
        let show_mag = show_handles && snap.drag.is_some();
        touch_sig.set(snap);
        if handles_vis.get_untracked() != show_handles {
            handles_vis.set(show_handles);
        }
        if mag_vis.get_untracked() != show_mag {
            mag_vis.set(show_mag);
        }
    }

    /// Dismisses any active touch-selection handles, magnifier, or edit toolbar.
    pub(crate) fn dismiss_touch_selection(&self) {
        let (was_active, touch_sig, handles_vis, mag_vis) = {
            let inner = self.inner.borrow();
            (
                inner.touch_selection.get_untracked().active
                    || inner.touch_handles_visible.get_untracked()
                    || inner.touch_magnifier_visible.get_untracked(),
                inner.touch_selection.clone(),
                inner.touch_handles_visible.clone(),
                inner.touch_magnifier_visible.clone(),
            )
        };
        if was_active {
            touch_sig.set(TouchSelectionSnapshot::default());
            if handles_vis.get_untracked() {
                handles_vis.set(false);
            }
            if mag_vis.get_untracked() {
                mag_vis.set(false);
            }
        }
    }

    /// Marks that focus just arrived on this field and reconciles overlay visibility.
    pub(crate) fn mark_focused(&self) {
        let (snap, handles_vis, mag_vis) = {
            let inner = self.inner.borrow();
            inner.just_focused.set(true);
            (
                inner.touch_selection.get_untracked(),
                inner.touch_handles_visible.clone(),
                inner.touch_magnifier_visible.clone(),
            )
        };
        let show_handles = snap.active;
        let show_mag = show_handles && snap.drag.is_some();
        if handles_vis.get_untracked() != show_handles {
            handles_vis.set(show_handles);
        }
        if mag_vis.get_untracked() != show_mag {
            mag_vis.set(show_mag);
        }
    }

    /// Returns `true` once if `mark_focused` fired since the last pointer press.
    pub(crate) fn take_just_focused(&self) -> bool {
        self.inner.borrow().just_focused.replace(false)
    }

    /// Stores a deferred single touch tap until `on_click` confirms no scroll stole it.
    pub(crate) fn set_pending_touch_tap(&self, tap: Option<(f32, f32, bool)>) {
        self.inner.borrow().pending_touch_tap.set(tap);
    }

    /// Takes any deferred single touch tap for execution in `on_click`.
    pub(crate) fn take_pending_touch_tap(&self) -> Option<(f32, f32, bool)> {
        self.inner.borrow().pending_touch_tap.take()
    }

    /// Clears any pending deferred single touch tap.
    pub(crate) fn clear_pending_touch_tap(&self) {
        self.inner.borrow().pending_touch_tap.set(None);
    }

    /// Returns the active mouse drag granularity.
    pub(crate) fn pointer_drag_mode(&self) -> PointerDragMode {
        self.inner.borrow().pointer_drag.get()
    }

    /// Latches the mouse drag granularity for the current primary-button press.
    pub(crate) fn set_pointer_drag_mode(&self, mode: PointerDragMode) {
        self.inner.borrow().pointer_drag.set(mode);
    }

    /// Clears the active mouse drag granularity (on pointer-up or blur).
    pub(crate) fn clear_pointer_drag_mode(&self) {
        self.inner.borrow().pointer_drag.set(PointerDragMode::None);
    }

    /// Returns memoized misspelled byte ranges for `text`.
    ///
    /// Idle frames with unchanged text and dictionary epoch hit the cache and
    /// make zero OS spell-checker calls.
    pub(crate) fn spellcheck_ranges(&self, text: &str) -> Vec<lumina::SpellRange> {
        if text.is_empty() {
            return Vec::new();
        }
        let epoch = current_spellcheck_epoch();
        let inner = self.inner.borrow();
        if let Some(ref cached) = *inner.spellcheck_cache.borrow()
            && cached.epoch == epoch
            && cached.text == text
        {
            return cached.ranges.clone();
        }
        let ranges = lumina::SpellChecker::check_text(text, None);
        *inner.spellcheck_cache.borrow_mut() = Some(SpellCheckCache {
            text: text.to_string(),
            epoch,
            ranges: ranges.clone(),
        });
        ranges
    }

    /// Replaces the UTF-8 byte range `start..end` with `replacement` through
    /// the underlying `TextField`, preserving undo history, cursor position,
    /// and reactive `Signal<String>` synchronization.
    #[cfg_attr(not(feature = "overlays"), allow(dead_code))]
    pub(crate) fn replace_byte_range(&self, start: usize, end: usize, replacement: &str) -> bool {
        let valid = self.with_field_ref(|f| {
            let text = f.text();
            start < end
                && end <= text.len()
                && text.is_char_boundary(start)
                && text.is_char_boundary(end)
        });
        if !valid {
            return false;
        }
        self.with_field(|f| {
            f.set_selection(start, end);
            f.insert_text(replacement);
        });
        true
    }

    /// Invalidates cached spell-check ranges after `ignore_word` or `learn_word`
    /// and bumps the field revision so views re-check immediately.
    #[cfg_attr(not(feature = "overlays"), allow(dead_code))]
    pub(crate) fn invalidate_spellcheck(&self) {
        bump_spellcheck_epoch();
        let rev = {
            let inner = self.inner.borrow();
            *inner.spellcheck_cache.borrow_mut() = None;
            inner.revision.clone()
        };
        rev.update(|r| *r = r.wrapping_add(1));
    }

    /// Returns the persistent signals driving a spellcheck right-click context menu.
    #[cfg(feature = "overlays")]
    pub(crate) fn spell_menu_signals(
        &self,
    ) -> (
        Signal<bool>,
        Signal<(f32, f32)>,
        Signal<Option<lumina::SpellRange>>,
    ) {
        let inner = self.inner.borrow();
        (
            inner.spell_menu_visible.clone(),
            inner.spell_menu_pos.clone(),
            inner.spell_menu_target.clone(),
        )
    }
}

/// The grapheme an edit typed: `after` is `before` with exactly one grapheme
/// inserted, ending at `cursor`.
fn typed_grapheme(before: &str, after: &str, cursor: usize) -> Option<Range<usize>> {
    use unicode_segmentation::UnicodeSegmentation;
    let (start, _) = after.get(..cursor)?.grapheme_indices(true).next_back()?;
    let inserted = after.get(..start)? == before.get(..start)?
        && after.get(cursor..)? == before.get(start..)?;
    inserted.then_some(start..cursor)
}

/// Echoes what an edit just typed into a masked field, if it typed exactly
/// one grapheme.
fn echo_typed(state: &TextFieldState, before: &str, duration: Duration, timer_key: &str) {
    let (after, cursor) = state.with_field_ref(|f| (f.text().to_string(), f.cursor()));
    if let Some(range) = typed_grapheme(before, &after, cursor) {
        state.echo(range, duration, timer_key.to_string());
    }
}

// =============================================================================
// Theme data
// =============================================================================

/// Resolved theme values for text input rendering.
#[derive(Debug, Clone)]
pub(crate) struct TextInputThemeData {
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
    cursor_color: Color,
    cursor_width: f32,
    cursor_blink_ms: u64,
    selection_color: Color,
    password_mask: char,
    sizes: ControlSizeSet,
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
    monospace_font_family: String,
}

impl TextInputThemeData {
    pub(crate) fn from_theme(theme: &dyn Theme) -> Self {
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
            cursor_color: ti.cursor_color.unwrap_or(colors.primary),
            cursor_width: ti.cursor_width,
            cursor_blink_ms: ti.cursor_blink_ms,
            selection_color: ti.selection_color.unwrap_or(colors.selection),
            password_mask: ti.password_mask,
            sizes: ControlSizeSet::from_theme(theme, ti.text),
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
            monospace_font_family: theme.monospace_font_family().to_string(),
        }
    }
}

// =============================================================================
// TextInput builder
// =============================================================================

#[cfg(feature = "overlays")]
/// Layout of inline token/chip views placed inside a [`TextInput`] before the
/// editable text run (used by [`MultiCombobox`](super::MultiCombobox)).
pub(crate) enum InlineTokensLayout {
    /// Single horizontal row keeping the field's standard height.
    SingleLine(Vec<View>),
    /// Multi-row chip stack that grows vertically with `completed_rows` above
    /// `trailing_row` (which sits inline before the text cursor).
    Wrapped {
        completed_rows: Vec<Vec<View>>,
        trailing_row: Vec<View>,
    },
}

/// Builder for a text input widget.
///
/// Created via [`text_input()`]. Configure with builder methods, then call
/// [`.build()`](TextInput::build) to produce a [`View`].
pub struct TextInput {
    state: TextFieldState,
    placeholder: String,
    label: Option<String>,
    disabled: bool,
    focused: bool,
    request_focus: bool,
    on_change: Option<Box<dyn Fn(&str) + 'static>>,
    on_submit: Option<Box<dyn Fn(&str) + 'static>>,
    on_blur: Option<Box<dyn Fn() + 'static>>,
    theme_data: Option<TextInputThemeData>,
    key: Option<String>,
    rules: Vec<Box<dyn ValidationRule>>,
    validation_override: Option<ValidationResult>,
    invalid: bool,
    width: Option<lumina::Dimension>,
    min_width: Option<f32>,
    leading_icon: Option<IconSource>,
    trailing_icon: Option<IconSource>,
    on_trailing_icon: Option<Rc<dyn Fn() + 'static>>,
    /// What the interactive trailing icon does, as a screen reader announces
    /// it. Required with the handler: an unnamed button is unusable.
    trailing_icon_label: Option<String>,
    content_type: Option<ImeContentType>,
    revealed: bool,
    spans: Vec<StyledSpan>,
    consume_vertical_arrows: bool,
    suppress_validation_drawer: bool,
    trailing_icon_focusable: bool,
    #[cfg(feature = "overlays")]
    inline_tokens: Option<InlineTokensLayout>,
    clear_button: Option<(IconSource, String, Rc<dyn Fn() + 'static>)>,
    clearable: bool,
    #[cfg(feature = "overlays")]
    on_backspace_empty: Option<Rc<dyn Fn() + 'static>>,
    size: Option<ControlSize>,
    use_monospace: bool,
    font_features: Option<lumina::FontFeatures>,
    font_variations: Option<lumina::FontVariations>,
    spellcheck: bool,
}

impl TextInput {
    fn new(state: &TextFieldState) -> Self {
        Self {
            state: state.clone(),
            placeholder: String::new(),
            label: None,
            disabled: false,
            focused: false,
            request_focus: false,
            on_change: None,
            on_submit: None,
            on_blur: None,
            theme_data: None,
            key: None,
            rules: Vec::new(),
            validation_override: None,
            invalid: false,
            width: None,
            min_width: None,
            leading_icon: None,
            trailing_icon: None,
            on_trailing_icon: None,
            trailing_icon_label: None,
            content_type: None,
            revealed: false,
            spans: Vec::new(),
            consume_vertical_arrows: true,
            suppress_validation_drawer: false,
            trailing_icon_focusable: true,
            #[cfg(feature = "overlays")]
            inline_tokens: None,
            clear_button: None,
            clearable: false,
            #[cfg(feature = "overlays")]
            on_backspace_empty: None,
            size: None,
            use_monospace: false,
            font_features: None,
            font_variations: None,
            spellcheck: false,
        }
    }

    /// Uses the theme's [`monospace_font_family`](Theme::monospace_font_family)
    /// for the field's text and placeholder.
    pub fn monospace(mut self) -> Self {
        self.use_monospace = true;
        self
    }

    /// Sets the accessibility label announced to screen readers for this text
    /// input.
    ///
    /// Attached directly to the `Role::TextField` view even when validation
    /// wraps the widget with an error drawer.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets OpenType font features on the field's text (merged tag-by-tag on
    /// top of theme and font-family defaults).
    pub fn font_features(mut self, features: lumina::FontFeatures) -> Self {
        self.font_features = Some(match self.font_features {
            Some(existing) => existing.merged_with(&features),
            None => features,
        });
        self
    }

    /// Sets OpenType variable font axis settings on the field's text (merged
    /// tag-by-tag across chained calls).
    pub fn font_variations(mut self, variations: lumina::FontVariations) -> Self {
        self.font_variations = Some(match self.font_variations {
            Some(existing) => existing.merged_with(&variations),
            None => variations,
        });
        self
    }

    /// Overrides the ambient [`ControlSize`] for this text input.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = Some(size);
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

    /// Declares what the field holds, for platform text input.
    ///
    /// Drives the on-screen keyboard layout (numeric, email, …), assistive
    /// typing (autocorrect, autocapitalize), the enter key's label, and
    /// password isolation: a `Password` field's text never reaches platform
    /// text services or the accessibility tree, is never copied or cut out,
    /// moves the caret across itself as one word, and is drawn as the
    /// theme's [`password_mask`](crate::theme::TextInputTheme::password_mask)
    /// unless [revealed](Self::reveal). Where the platform echoes typing
    /// ([`password_echo`](lumina::platform::password_echo): phones, and the
    /// web on them) the character just typed shows briefly first.
    ///
    /// Defaults to free-form text; when [`on_submit`](Self::on_submit) is
    /// set and no explicit enter action is declared, the keyboard shows
    /// "Done".
    ///
    /// # Example
    ///
    /// ```ignore
    /// use lumina::{ImeContentKind, ImeContentType};
    ///
    /// text_input(&email)
    ///     .content_type(ImeContentType::new(ImeContentKind::Email))
    /// ```
    pub fn content_type(mut self, content_type: ImeContentType) -> Self {
        self.content_type = Some(content_type);
        self
    }

    /// Sets the disabled state.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Draws a [`Password`](ImeContentKind::Password) field's text in clear,
    /// for a show-password toggle.
    ///
    /// Only the drawing changes. The field is still a password field: its
    /// text is not copied or cut out, word motion still crosses it whole, and
    /// it still reaches neither platform text services nor the accessibility
    /// tree.
    ///
    /// ```ignore
    /// let shown = Signal::new(false);
    /// text_input(&password)
    ///     .content_type(ImeContentType::new(ImeContentKind::Password))
    ///     .reveal(shown.get())
    ///     .trailing_icon(IconSource::glyph('👁'))
    ///     .on_trailing_icon("Show password", move || shown.update(|s| *s = !*s))
    /// ```
    pub fn reveal(mut self, revealed: bool) -> Self {
        self.revealed = revealed;
        self
    }

    /// Controls whether unmodified `Up` and `Down` arrow keys move the caret to
    /// the start/end of the field (default: `true`, macOS single-line behavior).
    ///
    /// Pass `false` for search fields inside command palettes, comboboxes, or
    /// filterable lists so `Up` and `Down` propagate to the surrounding list.
    pub fn consume_vertical_arrows(mut self, consume: bool) -> Self {
        self.consume_vertical_arrows = consume;
        self
    }

    /// Sets the focused state.
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Sets a callback invoked when the text value changes.
    pub fn on_change<F: Fn(&str) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    /// Sets a callback invoked when Enter is pressed.
    pub fn on_submit<F: Fn(&str) + 'static>(mut self, f: F) -> Self {
        self.on_submit = Some(Box::new(f));
        self
    }

    /// Sets a callback invoked when the text input loses focus.
    ///
    /// This callback chains **after** the internal blur handler that
    /// updates `focused_signal()` — the signal will already be `false`
    /// when this callback fires. Use this for side effects like
    /// committing an inline rename or hiding a search palette.
    pub fn on_blur<F: Fn() + 'static>(mut self, f: F) -> Self {
        self.on_blur = Some(Box::new(f));
        self
    }

    /// Requests keyboard focus on the next frame.
    ///
    /// Unlike [`focused`](Self::focused) (which only controls the visual
    /// focus ring), this tells the framework to route keyboard events to
    /// this text input after the current build pass completes. Equivalent
    /// to the user clicking the field, but happens programmatically.
    ///
    /// The request is one-shot: it fires once via `register_post_build`
    /// and does not re-request on subsequent rebuilds. This avoids
    /// stealing focus away from the user if the widget is rebuilt while
    /// they've already clicked elsewhere.
    ///
    /// Automatically implies `focused(true)` for the visual ring.
    pub fn request_focus(mut self) -> Self {
        self.request_focus = true;
        self.focused = true;
        self
    }

    /// Applies theme styling.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.theme_data = Some(TextInputThemeData::from_theme(theme));
        self
    }

    /// Takes a theme already captured, as a composite widget passes on the
    /// theme it was given.
    pub(crate) fn theme_data(mut self, data: TextInputThemeData) -> Self {
        self.theme_data = Some(data);
        self
    }

    /// Adds a validation rule. Rules are checked in order; the first error wins.
    ///
    /// Validation runs against the current text value at build time. The
    /// result affects border color and shows an inline message below the input.
    ///
    /// # Example
    ///
    /// ```ignore
    /// use lumina_ui::widgets::validation::{Required, MinLength};
    ///
    /// text_input(&state)
    ///     .key("name")
    ///     .validate(Required)
    ///     .validate(MinLength(3))
    ///     .build();
    /// ```
    pub fn validate(mut self, rule: impl ValidationRule + 'static) -> Self {
        self.rules.push(Box::new(rule));
        self
    }

    /// Overrides the validation result directly, bypassing rules.
    ///
    /// Useful when validation is performed externally (e.g., server-side).
    pub fn validation(mut self, result: ValidationResult) -> Self {
        self.validation_override = Some(result);
        self
    }

    /// Marks the field as invalid, showing an error border even when no
    /// validation rules or error drawer message are attached.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Sets an explicit width on the text input container (default: `100%`).
    pub fn width(mut self, width: impl Into<lumina::Dimension>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// Sets a minimum width in logical pixels on the text input container.
    pub fn min_width(mut self, min_width: f32) -> Self {
        self.min_width = Some(min_width);
        self
    }

    /// Keeps validation border/focus tint and `a11y_description` on the input
    /// while returning the input view directly so a wrapper (such as
    /// [`Combobox`](super::Combobox)) can anchor an overlay to the field and
    /// place the validation drawer beneath the anchor.
    #[cfg(feature = "overlays")]
    pub(crate) fn suppress_validation_drawer(mut self, suppress: bool) -> Self {
        self.suppress_validation_drawer = suppress;
        self
    }

    /// Controls whether an interactive trailing icon participates in Tab
    /// traversal and steals pointer focus from the parent text field
    /// (default: `true`; set to `false` by `Combobox` per ARIA APG).
    #[cfg(feature = "overlays")]
    pub(crate) fn trailing_icon_focusable(mut self, focusable: bool) -> Self {
        self.trailing_icon_focusable = focusable;
        self
    }

    /// Places inline token/chip views ahead of the editable text run inside the
    /// field container (used by [`MultiCombobox`](super::MultiCombobox)).
    #[cfg(feature = "overlays")]
    pub(crate) fn inline_tokens(mut self, layout: InlineTokensLayout) -> Self {
        self.inline_tokens = Some(layout);
        self
    }

    /// Adds a non-focusable inline clear button immediately before the
    /// trailing icon (used by clearable [`Combobox`](super::Combobox) and
    /// [`MultiCombobox`](super::MultiCombobox)).
    #[cfg(feature = "overlays")]
    pub(crate) fn clear_button<F: Fn() + 'static>(
        mut self,
        label: impl Into<String>,
        source: IconSource,
        f: F,
    ) -> Self {
        self.clear_button = Some((source, label.into(), Rc::new(f)));
        self
    }

    /// Invoked when `Key::Backspace` is pressed with no modifiers while the
    /// field's text is empty (used by [`MultiCombobox`](super::MultiCombobox)
    /// to pop the last selected chip).
    #[cfg(feature = "overlays")]
    pub(crate) fn on_backspace_empty<F: Fn() + 'static>(mut self, f: F) -> Self {
        self.on_backspace_empty = Some(Rc::new(f));
        self
    }

    /// Sets a leading (left-side) icon rendered before the text content.
    ///
    /// The icon is decorative and does not receive pointer events. It is
    /// tinted to the placeholder color (or text color when focused).
    ///
    /// # Example
    ///
    /// ```ignore
    /// text_input(&state)
    ///     .key("search")
    ///     .leading_icon(IconSource::glyph('🔍'))
    ///     .placeholder("Search...")
    ///     .build();
    /// ```
    pub fn leading_icon(mut self, source: IconSource) -> Self {
        self.leading_icon = Some(source);
        self
    }

    /// Sets a trailing (right-side) icon rendered after the text content.
    ///
    /// Without [`on_trailing_icon`](Self::on_trailing_icon), the icon is
    /// decorative. With a handler, it becomes an interactive button (e.g.,
    /// clear, or the show-password toggle under [`reveal`](Self::reveal)).
    ///
    /// # Example
    ///
    /// ```ignore
    /// text_input(&state)
    ///     .key("search")
    ///     .trailing_icon(IconSource::glyph('✕'))
    ///     .on_trailing_icon("Clear", move || state.set(""))
    ///     .build();
    /// ```
    pub fn trailing_icon(mut self, source: IconSource) -> Self {
        self.trailing_icon = Some(source);
        self
    }

    /// Makes the trailing icon a button that does something, named by
    /// `label` — "Clear", "Show password".
    ///
    /// The name is not optional: the icon becomes a real button, and a button
    /// a screen reader cannot name is one it cannot offer. Clicks on it invoke
    /// the handler and stop there (the text field does not receive them).
    pub fn on_trailing_icon<F: Fn() + 'static>(mut self, label: impl Into<String>, f: F) -> Self {
        self.trailing_icon_label = Some(label.into());
        self.on_trailing_icon = Some(Rc::new(f));
        self
    }

    /// Applies styled byte-range spans over the field's committed text.
    ///
    /// Ranges are byte offsets into the committed string returned by
    /// [`TextFieldState::get`]. During active IME composition, spans are
    /// automatically shifted around the preedit text and the preedit receives
    /// an underline span. Spans are suppressed on masked password fields.
    pub fn spans(mut self, spans: impl IntoIterator<Item = StyledSpan>) -> Self {
        self.spans = spans.into_iter().collect();
        self
    }

    /// Enables or disables native OS spell checking (default: `false`).
    ///
    /// When enabled (and not a password field), misspelled words are memoized
    /// on committed text (zero OS calls on idle frames), underlined with dotted
    /// red error marks, and right-clicking a misspelled word offers top
    /// spelling suggestions plus `"Ignore Word"` and `"Learn Word"` in the
    /// context menu (requires the `overlays` feature).
    pub fn spellcheck(mut self, enabled: bool) -> Self {
        self.spellcheck = enabled;
        self
    }

    /// Shows an inline clear button whenever the field is non-empty and enabled
    /// (default: `false`).
    ///
    /// Clicking the button clears the [`TextFieldState`] to `""` and fires
    /// [`on_change`](Self::on_change) if registered. Coexists cleanly with
    /// [`leading_icon`](Self::leading_icon) and [`trailing_icon`](Self::trailing_icon).
    pub fn clearable(mut self, enabled: bool) -> Self {
        self.clearable = enabled;
        self
    }

    /// Builds the text input into a [`View`].
    ///
    /// The view includes a styled container with text content and a cursor.
    /// All keyboard, IME, and pointer events are wired up internally.
    pub fn build(mut self) -> View {
        let td = self
            .theme_data
            .take()
            .unwrap_or_else(|| TextInputThemeData::from_theme(&*ThemeContext::current_theme()));
        let state = self.state;
        let disabled = self.disabled;
        let key = self.key.unwrap_or_else(|| {
            claim_scoped_key(&format!("text-input-{:?}", state.signal_id()), None)
        });
        let placeholder = self.placeholder;

        // Track focus and edit revision so all state changes trigger rebuilds.
        // revision fires on every with_field() call (text, cursor, selection).
        let focused = self.focused || state.focused_signal().get();
        let _revision = state.revision_signal().get();

        let (text, is_composing, display_text, preedit_range, preedit_cursor, preedit_style) =
            state.with_field_ref(|f| {
                (
                    f.text().to_string(),
                    f.is_composing(),
                    f.display_text().to_string(),
                    f.preedit_byte_range(),
                    f.preedit_cursor(),
                    f.preedit_style().clone(),
                )
            });

        let show_placeholder = text.is_empty() && !is_composing;
        let password = self
            .content_type
            .is_some_and(|content| content.kind == ImeContentKind::Password);
        let mask = (password && !self.revealed).then_some(td.password_mask);
        let echo = mask.and(lumina::platform::password_echo());

        // --- Validation ---
        let has_validation = self.validation_override.is_some() || !self.rules.is_empty();
        let validation = if let Some(result) = self.validation_override {
            result
        } else if self.rules.is_empty() {
            ValidationResult::Valid
        } else {
            crate::widgets::validation::validate_all(&text, &self.rules)
        };
        let is_invalid = self.invalid || validation.is_error();
        let effective_border_width = if is_invalid {
            td.border_width.max(1.5)
        } else {
            td.border_width
        };

        // --- Container style ---
        // Static `.focused(true)` paints the focused border directly for
        // previews; live focus springs it via `.focused_style(...)` below.
        let static_focused = self.focused;
        let border_color = if self.invalid && matches!(validation, ValidationResult::Valid) {
            td.error_color
        } else {
            validation_border_color(
                &validation,
                static_focused,
                disabled,
                td.border_color,
                td.focus_border_color,
                td.error_color,
                td.warning_color,
            )
        };

        let bg = if disabled {
            td.background.with_alpha(td.background.alpha() * 0.5)
        } else {
            td.background
        };
        let field_gloss = resolve_field_gloss(
            td.field_gloss.as_ref(),
            td.text_field_variant,
            td.density_scale,
            disabled,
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

        // Resolve dimensions and corner radius from ControlSize + ControlShape
        let density = td.density_scale;
        let size = self.size.unwrap_or_else(current_control_size);
        let resolved = td.sizes.get(size);
        let font = resolved.font;
        let height = resolved
            .metrics
            .resolve_row_height(td.height, font, density);
        let pad_h = resolved.metrics.resolve_padding(td.padding_h, 8.0, density);
        let corner_radius = td
            .control_shape
            .control_radius(height, td.corner_radius * density);

        #[cfg(feature = "overlays")]
        let (has_inline_tokens, is_wrapped_tokens) = match &self.inline_tokens {
            Some(InlineTokensLayout::SingleLine(v)) => (!v.is_empty(), false),
            Some(InlineTokensLayout::Wrapped {
                completed_rows,
                trailing_row,
            }) => (!completed_rows.is_empty() || !trailing_row.is_empty(), true),
            None => (false, false),
        };
        #[cfg(not(feature = "overlays"))]
        let (has_inline_tokens, is_wrapped_tokens) = (false, false);

        let pad_start = if has_inline_tokens {
            (pad_h * 0.5).max(5.0 * density).round()
        } else {
            pad_h
        };
        let mut container_style = Style::new();
        container_style.width = if has_validation && !self.suppress_validation_drawer {
            lumina::Dimension::Percent(100.0)
        } else {
            self.width.unwrap_or(lumina::Dimension::Percent(100.0))
        };
        if (!has_validation || self.suppress_validation_drawer)
            && let Some(min_w) = self.min_width
        {
            container_style = container_style.min_width(min_w);
        }
        container_style = container_style
            .row()
            .gap(Space::Px(0.0))
            .align(AlignItems::Center)
            .justify(JustifyContent::Start)
            .cursor(if disabled {
                CursorStyle::Default
            } else {
                CursorStyle::Text
            })
            .overflow(lumina::Overflow::Hidden);
        container_style = if is_wrapped_tokens {
            let pad_v = (4.0 * density).round().max(3.0);
            container_style
                .min_height(height)
                .padding_top(Space::Px(pad_v))
                .padding_bottom(Space::Px(pad_v))
                .padding_inline_start(Space::Px(pad_start))
                .padding_inline_end(Space::Px(pad_h))
        } else {
            container_style
                .height(height)
                .padding_top(Space::Px(0.0))
                .padding_bottom(Space::Px(0.0))
                .padding_inline_start(Space::Px(pad_start))
                .padding_inline_end(Space::Px(pad_h))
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

        // --- Content children ---
        let text_style = Style::new()
            .text_color(text_col)
            .flex_shrink(0.0)
            .pointer_events(false);
        let mono_family = self.use_monospace.then(|| td.monospace_font_family.clone());
        let field_features = self.font_features.clone();
        let field_variations = self.font_variations.clone();
        let decorate_text = |mut view: View,
                             fam: Option<&str>,
                             feats: Option<&lumina::FontFeatures>,
                             vars: Option<&lumina::FontVariations>|
         -> View {
            if let Some(fam) = fam {
                view = view.font_family(fam);
            }
            if let Some(feats) = feats {
                view = view.font_features(feats.clone());
            }
            if let Some(vars) = vars {
                view = view.font_variations(vars.clone());
            }
            view
        };

        // Declarative cursor/selection: the compositor renders them using
        // real text metrics from the shaped buffer — no text splitting needed.
        // While focused with blinking enabled, the `{key}-text` leaf runs in
        // its own `component(...)` subscribed to the scoped caret-blink signal
        // so blink toggles patch only this leaf instead of rebuilding the root.
        let text_key = format!("{key}-text");
        let children = if show_placeholder && !focused {
            // Placeholder text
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
                    .typography(font)
                    .a11y_hidden(true)
                    .style(Style::new().text_color(ph_color).pointer_events(false)),
                mono_family.as_deref(),
                field_features.as_ref(),
                field_variations.as_ref(),
            )]
        } else if show_placeholder && focused {
            // The caret sits on the field's text, which is empty: the edit
            // node is what the platform's text input mirrors and hit-tests,
            // so it must hold the value and not the placeholder. The
            // placeholder is decoration beside it, dimmed, at the same origin.
            let ph_color = td
                .placeholder_color
                .with_alpha(td.placeholder_color.alpha() * 0.5);
            let blink_ms = td.cursor_blink_ms;
            let cursor_color = td.cursor_color;
            let cursor_width = td.cursor_width;
            let build_caret_view = {
                let state = state.clone();
                let text_key = text_key.clone();
                let text_style = text_style.clone();
                let mono_family = mono_family.clone();
                let field_features = field_features.clone();
                let field_variations = field_variations.clone();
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
                            .typography(font)
                            .text_edit_info(edit_info)
                            .style(text_style.clone()),
                        mono_family.as_deref(),
                        field_features.as_ref(),
                        field_variations.as_ref(),
                    )
                }
            };
            let caret_view = if !disabled && blink_ms > 0 {
                crate::component(text_key, build_caret_view)
            } else {
                build_caret_view()
            };
            vec![
                caret_view,
                decorate_text(
                    View::new()
                        .text(&placeholder)
                        .text_overflow(TextOverflow::Clip)
                        .typography(font)
                        .a11y_hidden(true)
                        .style(Style::new().text_color(ph_color).pointer_events(false)),
                    mono_family.as_deref(),
                    field_features.as_ref(),
                    field_variations.as_ref(),
                ),
            ]
        } else {
            // Caller spans are suppressed while masked so token boundaries
            // cannot leak through the mask.
            let mapped_spans = if mask.is_some() {
                Vec::new()
            } else {
                let mut combined_spans = Vec::new();
                if self.spellcheck && !password && !text.is_empty() {
                    let error_style = SpanStyle::new()
                        .underline_dotted()
                        .underline_color(td.error_color);
                    for range in state.spellcheck_ranges(&text) {
                        combined_spans
                            .push(StyledSpan::new(range.byte_range(), error_style.clone()));
                    }
                }
                combined_spans.extend(self.spans.iter().cloned());
                map_spans_for_ime(
                    &combined_spans,
                    preedit_range,
                    preedit_cursor,
                    &preedit_style,
                )
            };
            let blink_ms = td.cursor_blink_ms;
            let cursor_color = td.cursor_color;
            let cursor_width = td.cursor_width;
            let selection_color = td.selection_color;
            let build_text_view = {
                let state = state.clone();
                let text_key = text_key.clone();
                let text_style = text_style.clone();
                let mono_family = mono_family.clone();
                let field_features = field_features.clone();
                let field_variations = field_variations.clone();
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
                    // A masked field's text view holds only the mask, so the
                    // text reaches neither layout nor any cache; the caret and
                    // selection are moved onto it.
                    let masked =
                        mask.map(|mask| MaskedText::new(&display_text, mask, state.current_echo()));
                    let (shown, edit_info) = match &masked {
                        Some(masked) => (masked.shown(), masked.shown_edit_info(edit_info)),
                        None => (display_text.as_str(), edit_info),
                    };
                    let mut text_view = decorate_text(
                        View::new()
                            .key(text_key.clone())
                            .text(shown)
                            .text_overflow(TextOverflow::Clip)
                            .typography(font)
                            .text_edit_info(Some(edit_info))
                            .style(text_style.clone()),
                        mono_family.as_deref(),
                        field_features.as_ref(),
                        field_variations.as_ref(),
                    );
                    if !mapped_spans.is_empty() {
                        text_view = text_view.text_spans(mapped_spans.clone());
                    }
                    text_view
                }
            };
            let text_view = if focused && !disabled && blink_ms > 0 {
                crate::component(text_key, build_text_view)
            } else {
                build_text_view()
            };
            vec![text_view]
        };

        // --- Icon views and text content wrapper ---
        let icon_gap = 6.0 * density;
        let icon_color = if focused && !disabled {
            td.text_color
        } else {
            td.placeholder_color
        };

        // Wrap the text children in a flex-grow container to fill space between icons
        let text_key = format!("{}-text", key);
        let on_change: Option<Rc<dyn Fn(&str)>> =
            self.on_change.map(|f| Rc::from(f) as Rc<dyn Fn(&str)>);
        let handle_style = td.touch_chrome.handles.style;
        let touch_cfg = (!disabled).then(|| TouchSelectionConfig {
            state: state.clone(),
            text_key: text_key.clone(),
            mask,
            password,
            numeric_filter: false,
            on_change: on_change.clone(),
            on_edit: None,
        });
        let mut text_content = View::new()
            .style(
                Style::new()
                    .row()
                    .gap(Space::Px(0.0))
                    .flex_grow(1.0)
                    .flex_basis(0.0)
                    .min_width(0.0)
                    .overflow(lumina::Overflow::Hidden)
                    .align(AlignItems::Center),
            )
            .children(children);
        if let Some(ref cfg) = touch_cfg {
            for overlay_carrier in
                build_touch_selection_overlays(&key, cfg.clone(), &td.touch_chrome)
            {
                text_content = text_content.child(overlay_carrier);
            }
        }

        let mut row_children: Vec<View> = Vec::with_capacity(4);

        if let Some(source) = self.leading_icon {
            let leading = icon(source)
                .size(font.size)
                .color(icon_color)
                .build()
                .with_style(|s| {
                    s.flex_shrink(0.0)
                        .pointer_events(false)
                        .margin_inline_end(icon_gap)
                });
            row_children.push(leading);
        }

        #[cfg(feature = "overlays")]
        if let Some(tokens_layout) = self.inline_tokens.take() {
            let token_gap = (4.0 * density).round().max(3.0);
            match tokens_layout {
                InlineTokensLayout::SingleLine(mut tokens) => {
                    let text_slot = text_content.with_style(move |s| {
                        s.min_width((16.0 * density).round())
                            .height(font.line_height.max(16.0))
                    });
                    tokens.push(text_slot);
                    row_children.push(
                        View::new()
                            .style(
                                Style::new()
                                    .row()
                                    .flex_grow(1.0)
                                    .flex_basis(0.0)
                                    .min_width(0.0)
                                    .overflow(lumina::Overflow::Hidden)
                                    .align(AlignItems::Center)
                                    .gap(Space::Px(token_gap)),
                            )
                            .children(tokens),
                    );
                }
                InlineTokensLayout::Wrapped {
                    completed_rows,
                    mut trailing_row,
                } => {
                    let mut rows_col: Vec<View> = Vec::with_capacity(completed_rows.len() + 1);
                    for row_chips in completed_rows {
                        rows_col.push(
                            View::new()
                                .style(
                                    Style::new()
                                        .row()
                                        .width_percent(100.0)
                                        .align(AlignItems::Center)
                                        .gap(Space::Px(token_gap)),
                                )
                                .children(row_chips),
                        );
                    }
                    let text_slot = text_content.with_style(move |s| {
                        s.min_width((36.0 * density).round())
                            .height(font.line_height.max(18.0))
                    });
                    trailing_row.push(text_slot);
                    rows_col.push(
                        View::new()
                            .style(
                                Style::new()
                                    .row()
                                    .width_percent(100.0)
                                    .align(AlignItems::Center)
                                    .gap(Space::Px(token_gap)),
                            )
                            .children(trailing_row),
                    );
                    row_children.push(
                        View::new()
                            .style(
                                Style::new()
                                    .column()
                                    .flex_grow(1.0)
                                    .flex_basis(0.0)
                                    .min_width(0.0)
                                    .gap(Space::Px(token_gap)),
                            )
                            .children(rows_col),
                    );
                }
            }
        } else {
            row_children.push(text_content);
        }
        #[cfg(not(feature = "overlays"))]
        row_children.push(text_content);

        let clear_button = self.clear_button.take().or_else(|| {
            if !self.clearable || disabled || text.is_empty() {
                return None;
            }
            let clear_state = state.clone();
            let clear_on_change = on_change.clone();
            let clear_label = {
                #[cfg(feature = "i18n")]
                {
                    crate::i18n::try_t("lumina-text-input-clear")
                        .unwrap_or_else(|| "Clear".to_string())
                }
                #[cfg(not(feature = "i18n"))]
                {
                    "Clear".to_string()
                }
            };
            let source = crate::icons::WidgetIcons::pick_or(|i| i.close, '×');
            Some((
                source,
                clear_label,
                Rc::new(move || {
                    clear_state.set("");
                    if let Some(ref cb) = clear_on_change {
                        cb("");
                    }
                }) as Rc<dyn Fn() + 'static>,
            ))
        });
        if let Some((source, clear_label, clear_handler)) = clear_button {
            let btn_size = (font.size + 4.0).round().max(18.0);
            let clear_icon = icon(source)
                .size((font.size * 0.78).round().max(10.0))
                .color(td.placeholder_color)
                .build()
                .with_style(|s| s.pointer_events(false));
            let clear_btn = View::new()
                .key(format!("{key}-clear-icon"))
                .style(
                    Style::new()
                        .width(btn_size)
                        .height(btn_size)
                        .center()
                        .flex_shrink(0.0)
                        .margin_inline_start(icon_gap)
                        .corner_radius(lumina::Radius::Full)
                        .cursor(CursorStyle::Pointer),
                )
                .hover_style(StyleOverride::new().background(td.text_color.with_alpha(0.10)))
                .child(clear_icon)
                .focusable(false)
                .role(Role::Button)
                .label(clear_label)
                .on_pointer_down(|_e: &PointerEvent| EventResult::Consume)
                .on_click(move || {
                    clear_handler();
                });
            row_children.push(clear_btn);
        }

        if let Some(source) = self.trailing_icon {
            let icon_view = icon(source)
                .size(font.size)
                .color(icon_color)
                .build()
                .with_style(|s| s.flex_shrink(0.0).margin_inline_start(icon_gap));

            if let Some(handler) = self.on_trailing_icon {
                // Interactive trailing icon: consume pointer-down so the parent
                // text field does not move the caret or start a selection drag,
                // and fire the discrete action on release (`on_click`) so
                // popovers opened by the icon are not dismissed by the matching
                // PointerUp on the next frame.
                let trailing = View::new()
                    .key(format!("{key}-trailing-icon"))
                    .child(icon_view.with_style(|s| s.pointer_events(false)))
                    .with_style(|s| s.cursor(CursorStyle::Pointer).flex_shrink(0.0))
                    .focusable(self.trailing_icon_focusable)
                    .role(Role::Button)
                    .label(self.trailing_icon_label.unwrap_or_default())
                    .on_pointer_down(|_e: &PointerEvent| EventResult::Consume)
                    .on_click(move || {
                        handler();
                    });
                row_children.push(trailing);
            } else {
                // Decorative trailing icon
                row_children.push(icon_view.with_style(|s| s.pointer_events(false)));
            }
        }

        // --- Focus indicator ---
        let (ring_color, focus_border_target) =
            if self.invalid && matches!(validation, ValidationResult::Valid) {
                (td.error_color.with_alpha(0.4), td.error_color)
            } else {
                validation_focus_colors(
                    &validation,
                    td.focus_ring_color,
                    td.focus_border_color,
                    td.error_color,
                    td.warning_color,
                )
            };
        let mut input_view = View::new()
            .style(container_style)
            .key(key.clone())
            .focusable(!disabled)
            .children(row_children);

        if !disabled {
            input_view = super::focus::focus_on_itself_with(
                input_view,
                td.focus_style,
                td.focus_ring_width,
                ring_color,
                0.0,
                Some(StyleOverride::new().border_color(focus_border_target)),
                static_focused,
            );
        }

        // --- Event handlers ---
        if let Some(touch_cfg) = touch_cfg {
            let on_submit: Option<Rc<dyn Fn(&str)>> =
                self.on_submit.map(|f| Rc::from(f) as Rc<dyn Fn(&str)>);

            let echo_timer = format!("{key}-password-echo");
            let consume_vertical_arrows = self.consume_vertical_arrows;
            #[cfg(feature = "overlays")]
            let on_backspace_empty = self.on_backspace_empty.take();

            // Keyboard input
            input_view = input_view.on_key_down({
                let state = state.clone();
                let on_change = on_change.clone();
                let on_submit = on_submit.clone();
                let echo_timer = echo_timer.clone();
                let text_key_for_keys = (!password).then(|| text_key.clone());
                move |event: &KeyEvent| {
                    match event {
                        KeyEvent::Char { ch, modifiers } => {
                            // Don't insert characters when Cmd/Ctrl is held
                            // (those are shortcuts handled below)
                            if modifiers.meta || modifiers.ctrl {
                                return EventResult::Propagate;
                            }
                            // Don't insert control characters
                            if ch.is_control() {
                                return EventResult::Propagate;
                            }
                            let before = echo.map(|_| state.get_untracked());
                            state.dismiss_touch_selection();
                            state.with_field(|f| {
                                f.insert_char(*ch);
                            });
                            if let (Some(before), Some(duration)) = (before, echo) {
                                echo_typed(&state, &before, duration, &echo_timer);
                            }
                            if let Some(ref cb) = on_change {
                                cb(&state.get_untracked());
                            }
                            EventResult::Consume
                        }
                        KeyEvent::Down { key, modifiers } => {
                            #[cfg(feature = "overlays")]
                            if *key == Key::Backspace
                                && !modifiers.shift
                                && !modifiers.ctrl
                                && !modifiers.alt
                                && !modifiers.meta
                                && state.get_untracked().is_empty()
                                && let Some(ref cb) = on_backspace_empty
                            {
                                cb();
                                return EventResult::Consume;
                            }
                            if !consume_vertical_arrows
                                && matches!(key, Key::Up | Key::Down)
                                && !modifiers.shift
                                && !modifiers.ctrl
                                && !modifiers.alt
                                && !modifiers.meta
                            {
                                return EventResult::Propagate;
                            }
                            if let Some(action) = match_text_edit_action(
                                *key,
                                modifiers.shift,
                                modifiers.ctrl,
                                modifiers.alt,
                                modifiers.meta,
                            ) {
                                let Some(action) = (if password {
                                    password_action(action)
                                } else {
                                    Some(action)
                                }) else {
                                    return EventResult::Consume;
                                };
                                state.dismiss_touch_selection();
                                if apply_edit_action_with_key(
                                    &state,
                                    action,
                                    on_submit.as_deref(),
                                    text_key_for_keys.as_deref(),
                                ) {
                                    if let Some(ref cb) = on_change {
                                        cb(&state.get_untracked());
                                    }
                                    return EventResult::Consume;
                                }
                            }
                            // Keys bubble to the field's ancestors: the key
                            // that types a character is the field's even
                            // though the character arrives on its own.
                            if types_character(*key, modifiers) {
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
                let on_change = on_change.clone();
                let on_submit = on_submit.clone();
                let text_key_for_cmds = text_key.clone();
                move |cmd| {
                    let Some(action) =
                        crate::widgets::text_edit_common::command_to_edit_action(cmd)
                    else {
                        return EventResult::Propagate;
                    };
                    let Some(action) = (if password {
                        password_action(action)
                    } else {
                        Some(action)
                    }) else {
                        return EventResult::Consume;
                    };
                    state.dismiss_touch_selection();
                    if apply_edit_action_with_key(
                        &state,
                        action,
                        on_submit.as_deref(),
                        Some(text_key_for_cmds.as_str()),
                    ) {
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
            input_view = input_view.on_ime({
                let state = state.clone();
                let on_change = on_change.clone();
                move |event: &ImeEvent| {
                    handle_text_ime(&state, event, on_change.as_deref(), |before| {
                        // Soft keyboards deliver typing as commits.
                        if let Some(duration) = echo {
                            echo_typed(&state, before, duration, &echo_timer);
                        }
                        let after = state.get_untracked();
                        if after != before {
                            tracing::debug!(len = after.len(), "text_input: text replaced");
                        }
                    })
                }
            });

            // Declare content for platform text input. Enter submits here,
            // so advertise "Done" on keyboards unless the caller chose an
            // explicit action.
            let mut content_type = self.content_type.unwrap_or_default();
            if content_type.action == ImeAction::None && on_submit.is_some() {
                content_type = content_type.with_action(ImeAction::Done);
            }
            input_view = input_view.ime_content(content_type);

            // Click / touch to position cursor using text hit-test cache
            input_view = input_view.on_pointer_down({
                let state = state.clone();
                let text_key = text_key.clone();
                let touch_cfg = touch_cfg.clone();
                move |e: &PointerEvent| {
                    if e.pointer_type == PointerType::Touch {
                        // Touch focus is deferred until release/long-press, so
                        // `focused_signal()` still reflects pre-touch focus.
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
                    let byte_idx =
                        hit_text_offset(&state, &text_key, e.x, e.y, mask).unwrap_or(len);

                    crate::widgets::text_edit_common::apply_mouse_pointer_down(
                        &state,
                        byte_idx,
                        e.click_count,
                        e.modifiers.shift,
                        false,
                        mask.is_some(),
                    );
                    EventResult::ConsumeAndCapture
                }
            });

            // Long-press: Apple idiom places caret with live loupe; Google
            // idiom selects word with handles and edit toolbar.
            input_view = input_view.on_long_press({
                let touch_cfg = touch_cfg.clone();
                move |e: &PointerEvent| handle_touch_long_press(&touch_cfg, e, handle_style)
            });

            // Drag to extend selection (mouse) or slide caret/word (touch long-press)
            input_view = input_view.on_pointer_move({
                let state = state.clone();
                let text_key = text_key.clone();
                let touch_cfg = touch_cfg.clone();
                move |e: &PointerEvent| {
                    if e.pointer_type == PointerType::Touch {
                        return handle_touch_move(&touch_cfg, e);
                    }
                    if e.buttons_down & 1 != 0 {
                        let len = state.with_field_ref(|f| f.text().len());
                        let byte_idx =
                            hit_text_offset(&state, &text_key, e.x, e.y, mask).unwrap_or(len);
                        crate::widgets::text_edit_common::apply_mouse_pointer_move(
                            &state,
                            byte_idx,
                            false,
                            mask.is_some(),
                        );
                    }
                    EventResult::Consume
                }
            });

            // Pointer up: end drag, release capture, and reveal touch edit toolbar
            input_view = input_view.on_pointer_up({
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
            input_view = input_view.on_click({
                let touch_cfg = touch_cfg.clone();
                move || handle_touch_click(&touch_cfg, handle_style)
            });

            // Right-click spellcheck context menu (never enabled on password fields).
            #[cfg(feature = "overlays")]
            if self.spellcheck && !password {
                input_view = super::text_edit_common::attach_spellcheck_context_menu(
                    input_view,
                    &key,
                    &text_key,
                    &state,
                    on_change.clone(),
                    false,
                );
            }

            // Focus/blur tracking
            input_view = input_view.on_focus({
                let state = state.clone();
                let focused = state.focused_signal();
                move || {
                    focused.set(true);
                    state.mark_focused();
                    EventResult::Propagate
                }
            });
            input_view = input_view.on_blur({
                let state = state.clone();
                let focused = state.focused_signal();
                let user_blur: Option<Rc<dyn Fn()>> =
                    self.on_blur.take().map(|f| Rc::from(f) as Rc<dyn Fn()>);
                move || {
                    focused.set(false);
                    state.clear_pending_touch_tap();
                    state.clear_pointer_drag_mode();
                    state.dismiss_touch_selection();
                    if let Some(ref cb) = user_blur {
                        cb();
                    }
                    EventResult::Propagate
                }
            });
        }

        // Request focus: schedule a post-build callback that tells the
        // InteractionContext to focus this view's key. Runs once per
        // build — if the view is rebuilt but the user has since clicked
        // elsewhere, the next rebuild's request_focus flag being false
        // (the default) means we won't steal focus back.
        if self.request_focus {
            let focus_key: std::borrow::Cow<'static, str> = key.clone().into();
            crate::register_post_build(move |ctx| {
                ctx.set_focused(Some(focus_key.clone()));
            });
        }

        {
            // The text is the field's *value*; its name comes from `.label(...)`,
            // the caption beside it (`field`, `form().field`), or the caller. A
            // field that named itself after its own contents had no name at all.
            input_view = input_view
                .role(Role::TextField)
                .a11y_value(&text)
                .a11y_disabled(disabled);
            if let Some(ref lbl) = self.label
                && !lbl.is_empty()
            {
                input_view = input_view.label(lbl);
            }
            if !placeholder.is_empty() {
                input_view = input_view.a11y_placeholder(&placeholder);
            }
            if let Some(msg) = validation.message() {
                input_view = input_view.a11y_description(msg);
            }
        }

        // --- Validation message ---
        if has_validation && !self.suppress_validation_drawer {
            let drawer = crate::widgets::validation::validation_message_drawer(
                &format!("{key}::validation"),
                &validation,
                td.error_color,
                td.warning_color,
                td.error_font,
            );
            let mut wrapper_style = Style::new().column().gap(Space::Px(0.0));
            wrapper_style.width = self.width.unwrap_or(lumina::Dimension::Percent(100.0));
            if let Some(min_w) = self.min_width {
                wrapper_style = wrapper_style.min_width(min_w);
            }
            View::new()
                .style(wrapper_style)
                .children(vec![input_view, drawer])
        } else {
            input_view
        }
    }
}

// =============================================================================
// Edit action dispatch
// =============================================================================

/// Applies a [`TextEditAction`] to the text field state.
///
/// Returns `true` if the action was handled (text or cursor may have changed).
fn apply_edit_action_with_key(
    state: &TextFieldState,
    action: TextEditAction,
    on_submit: Option<&dyn Fn(&str)>,
    text_key: Option<&str>,
) -> bool {
    apply_common_edit_action(
        state,
        action,
        EditMode::SingleLine {
            on_submit,
            text_key,
        },
    )
}

#[cfg(test)]
fn apply_edit_action(
    state: &TextFieldState,
    action: TextEditAction,
    on_submit: Option<&dyn Fn(&str)>,
) -> bool {
    apply_edit_action_with_key(state, action, on_submit, None)
}

/// Maps caller-provided byte-range spans (indexed against committed text) onto
/// `display_text()` when an IME preedit composition is active, and appends the
/// preedit underline (and active-segment highlight, if configured).
pub(crate) fn map_spans_for_ime(
    spans: &[StyledSpan],
    preedit_range: Option<(usize, usize)>,
    preedit_cursor: Option<(usize, usize)>,
    preedit_style: &PreeditStyle,
) -> Vec<StyledSpan> {
    let Some((start, end)) = preedit_range else {
        return spans.to_vec();
    };
    let preedit_len = end.saturating_sub(start);
    if preedit_len == 0 {
        return spans.to_vec();
    }

    let mut out = Vec::with_capacity(spans.len() + 2);
    for span in spans {
        let r = &span.range;
        if r.start >= r.end {
            continue;
        }
        if r.end <= start {
            out.push(span.clone());
        } else if r.start >= start {
            out.push(StyledSpan::new(
                (r.start + preedit_len)..(r.end + preedit_len),
                span.style.clone(),
            ));
        } else {
            // Span straddles the preedit insertion point: keep committed
            // characters styled on both sides without styling the preedit.
            out.push(StyledSpan::new(r.start..start, span.style.clone()));
            out.push(StyledSpan::new(
                end..(r.end + preedit_len),
                span.style.clone(),
            ));
        }
    }

    if preedit_style.underline {
        let mut style = SpanStyle::new().underline();
        if let Some(color) = preedit_style.underline_color {
            style = style.underline_color(color);
        }
        out.push(StyledSpan::new(start..end, style));
    }
    if let (Some((cs, ce)), Some(bg)) = (preedit_cursor, preedit_style.cursor_background)
        && ce > cs
    {
        let seg_start = (start + cs).min(end);
        let seg_end = (start + ce).min(end);
        if seg_end > seg_start {
            out.push(StyledSpan::new(
                seg_start..seg_end,
                SpanStyle::new().background(bg),
            ));
        }
    }

    out
}

/// What a password field does for `action`, or `None` to swallow it.
///
/// A password is never copied or cut out, and word motion crosses it whole:
/// stopping at its word boundaries would draw them for anyone watching.
fn password_action(action: TextEditAction) -> Option<TextEditAction> {
    match action {
        TextEditAction::Copy | TextEditAction::Cut => None,
        TextEditAction::WordLeft => Some(TextEditAction::DocumentStart),
        TextEditAction::WordRight => Some(TextEditAction::DocumentEnd),
        TextEditAction::SelectWordLeft => Some(TextEditAction::SelectToDocumentStart),
        TextEditAction::SelectWordRight => Some(TextEditAction::SelectToDocumentEnd),
        TextEditAction::DeleteWordBackward => Some(TextEditAction::DeleteToLineStart),
        TextEditAction::DeleteWordForward => Some(TextEditAction::DeleteToLineEnd),
        other => Some(other),
    }
}

/// The offset in the field's text under a window point, read through the
/// mask when the field draws one.
fn hit_text_offset(
    state: &TextFieldState,
    text_key: &str,
    x: f32,
    y: f32,
    mask: Option<char>,
) -> Option<usize> {
    let shown = crate::text_hit_test(text_key, x, y)?;
    Some(match mask {
        Some(mask) => {
            let echo = state.current_echo();
            state.with_field_ref(|f| MaskedText::new(f.display_text(), mask, echo).to_text(shown))
        }
        None => shown,
    })
}

/// How a focused field draws its caret and selection.
pub(crate) struct CaretPaint {
    pub color: Color,
    pub width: f32,
    /// Whether the blink has the caret shown this frame.
    pub visible: bool,
    pub selection: Color,
}

/// The edit state a field's text view carries: its caret and selection
/// while `focused` paints them, and neither otherwise.
///
/// Unfocused text carries edit state all the same: the engine records
/// hit-test rows only for text with edit state, and the click that focuses
/// a field is hit-tested against the frame before it, when the field was
/// not yet focused.
pub(crate) fn field_edit_info(
    state: &TextFieldState,
    focused: Option<CaretPaint>,
) -> lumina::TextEditInfo {
    let Some(paint) = focused else {
        return lumina::TextEditInfo {
            caret: None,
            selection: None,
        };
    };
    let (cursor, selection) = state.with_field_ref(|f| (f.cursor(), f.selection()));
    let alpha = if paint.visible {
        paint.color.alpha()
    } else {
        0.0
    };
    lumina::TextEditInfo {
        caret: Some(lumina::CaretInfo {
            byte_offset: cursor,
            color: paint.color.with_alpha(alpha),
            width: paint.width,
            corner_radius: paint.width / 2.0,
            height_padding: 2.0,
        }),
        selection: (selection.anchor != selection.active).then_some(lumina::SelectionInfo {
            anchor: selection.anchor,
            active: selection.active,
            color: paint.selection,
        }),
    }
}

// =============================================================================
// Public API
// =============================================================================

/// Creates a text input widget bound to the given [`TextFieldState`].
///
/// The state persists cursor position, selection, IME composition, and undo
/// history across view rebuilds.
///
/// # Example
///
/// ```ignore
/// use lumina_ui::{TextFieldState, text_input};
///
/// let email = TextFieldState::new("");
///
/// let view = text_input(&email)
///     .key("email")
///     .placeholder("user@example.com")
///     .build();
/// ```
pub fn text_input(state: &TextFieldState) -> TextInput {
    TextInput::new(state)
}

impl From<TextInput> for View {
    fn from(input: TextInput) -> Self {
        input.build()
    }
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use lumina::{InteractionContext, PointerEventKind, ViewTree};

    /// A field inside a pane that navigates by keys, focused by a press.
    /// Returns the tree, the focus context, the field's state and the keys
    /// the pane received.
    fn field_in_a_keyed_pane() -> (
        ViewTree,
        InteractionContext,
        TextFieldState,
        Rc<RefCell<Vec<KeyEvent>>>,
    ) {
        use crate::widgets::pointer_test_support::{center_of, laid_out};

        let state = TextFieldState::new("hello");
        let seen = Rc::new(RefCell::new(Vec::new()));
        let pane = View::new()
            .key("pane")
            .on_key_down({
                let seen = seen.clone();
                move |e| {
                    seen.borrow_mut().push(e.clone());
                    EventResult::Consume
                }
            })
            .child(text_input(&state).key("field").build());
        let mut tree = laid_out(pane, 300.0, 100.0);
        let (field, _) = tree.view_by_key("field").expect("field");
        let (x, y) = center_of(&tree, field);
        let mut ctx = InteractionContext::new();
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(x, y), PointerEventKind::Down);
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(x, y), PointerEventKind::Up);
        (tree, ctx, state, seen)
    }

    /// Typing belongs to the field: neither the key that types a character
    /// nor the character reaches the pane.
    #[test]
    fn a_typed_key_never_reaches_the_fields_ancestors() {
        let (mut tree, mut ctx, state, seen) = field_in_a_keyed_pane();
        let none = Modifiers::default();

        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::D, none));
        tree.handle_key_event(&mut ctx, KeyEvent::char('d', none));
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Space, none));
        tree.handle_key_event(&mut ctx, KeyEvent::char(' ', none));

        assert!(
            state.get_untracked().contains("d "),
            "typed: {:?}",
            state.get_untracked()
        );
        assert!(seen.borrow().is_empty(), "the pane saw {:?}", seen.borrow());
    }

    /// Up and Down move a single-line field's caret to its ends, as macOS
    /// fields do, instead of reaching a list the field sits in.
    #[test]
    fn up_and_down_move_a_single_line_caret_to_its_ends() {
        let (mut tree, mut ctx, state, seen) = field_in_a_keyed_pane();
        let none = Modifiers::default();

        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Up, none));
        assert_eq!(state.cursor(), 0);
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Down, none));
        assert_eq!(state.cursor(), "hello".len());

        assert!(seen.borrow().is_empty(), "the pane saw {:?}", seen.borrow());
    }

    /// Search fields inside palettes or comboboxes opt out of vertical arrow
    /// consumption so Up and Down reach the surrounding list.
    #[test]
    fn vertical_arrows_propagate_when_opted_out() {
        use crate::widgets::pointer_test_support::{center_of, laid_out};

        let state = TextFieldState::new("hello");
        state.with_field(|f| f.set_cursor(2));
        let seen: Rc<RefCell<Vec<KeyEvent>>> = Rc::new(RefCell::new(Vec::new()));
        let pane = View::new()
            .style(Style::new().width(300.0).height(100.0))
            .on_key_down({
                let seen = seen.clone();
                move |e| {
                    seen.borrow_mut().push(e.clone());
                    EventResult::Consume
                }
            })
            .child(
                text_input(&state)
                    .key("field")
                    .consume_vertical_arrows(false)
                    .build(),
            );
        let mut tree = laid_out(pane, 300.0, 100.0);
        let (field, _) = tree.view_by_key("field").expect("field");
        let (x, y) = center_of(&tree, field);
        let mut ctx = InteractionContext::new();
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(x, y), PointerEventKind::Down);
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(x, y), PointerEventKind::Up);
        state.with_field(|f| f.set_cursor(2));

        let none = Modifiers::default();
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Down, none));
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Up, none));

        assert_eq!(state.cursor(), 2, "caret stayed put");
        assert_eq!(seen.borrow().len(), 2, "pane received both arrow keys");
    }

    /// Escape means nothing to a field, so the pane (a dialog, a rename
    /// row) gets it.
    #[test]
    fn escape_passes_through_a_field() {
        let (mut tree, mut ctx, _, seen) = field_in_a_keyed_pane();

        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Escape, Modifiers::default()));

        assert_eq!(seen.borrow().len(), 1);
    }

    #[test]
    fn creates_view() {
        let state = TextFieldState::new("hello");
        let view = text_input(&state).key("test").build();
        let _ = view.id();
    }

    #[test]
    fn text_field_state_get_set() {
        let state = TextFieldState::new("hello");
        assert_eq!(state.get(), "hello");

        state.set("world");
        assert_eq!(state.get(), "world");
    }

    #[test]
    fn insert_char_updates_signal() {
        let state = TextFieldState::new("");
        state.with_field(|f| {
            f.insert_char('H');
            f.insert_char('i');
        });
        assert_eq!(state.get(), "Hi");
    }

    #[test]
    fn cursor_movement() {
        let state = TextFieldState::new("Hello");
        // Cursor starts at end after set_text
        assert_eq!(state.cursor(), 5);

        // Move left
        apply_edit_action(&state, TextEditAction::Left, None);
        assert_eq!(state.cursor(), 4);

        // Move to start
        apply_edit_action(&state, TextEditAction::DocumentStart, None);
        assert_eq!(state.cursor(), 0);

        // Move right
        apply_edit_action(&state, TextEditAction::Right, None);
        assert_eq!(state.cursor(), 1);

        // Move to end
        apply_edit_action(&state, TextEditAction::DocumentEnd, None);
        assert_eq!(state.cursor(), 5);
    }

    #[test]
    fn delete_backward() {
        let state = TextFieldState::new("Hello");
        apply_edit_action(&state, TextEditAction::DeleteBackward, None);
        assert_eq!(state.get(), "Hell");
    }

    #[test]
    fn delete_forward() {
        let state = TextFieldState::new("Hello");
        apply_edit_action(&state, TextEditAction::DocumentStart, None);
        apply_edit_action(&state, TextEditAction::DeleteForward, None);
        assert_eq!(state.get(), "ello");
    }

    #[test]
    fn select_all_and_delete() {
        let state = TextFieldState::new("Hello World");
        apply_edit_action(&state, TextEditAction::SelectAll, None);
        assert!(state.has_selection());
        apply_edit_action(&state, TextEditAction::DeleteBackward, None);
        assert_eq!(state.get(), "");
    }

    #[test]
    fn undo_redo() {
        let state = TextFieldState::new("Hello");
        state.with_field(|f| f.insert_text(" World"));
        assert_eq!(state.get(), "Hello World");

        apply_edit_action(&state, TextEditAction::Undo, None);
        assert_eq!(state.get(), "Hello");

        apply_edit_action(&state, TextEditAction::Redo, None);
        assert_eq!(state.get(), "Hello World");
    }

    /// Regression test: mutations must not hold borrow_mut across Signal::set().
    ///
    /// In the real app, a reactive Effect (the build function) subscribes to
    /// the TextFieldState's value signal. When a mutation syncs the signal,
    /// the Effect re-runs synchronously. If the Effect reads focused_signal()
    /// (as text_input's build does), it calls borrow() on the same RefCell.
    /// If the mutation still holds borrow_mut, this panics.
    #[test]
    fn with_field_does_not_hold_borrow_across_signal_set() {
        let state = TextFieldState::new("hello");

        // Simulate what the text_input build function does: subscribe to the
        // value signal AND read focused_signal(), inside a reactive Effect.
        let _effect = lumina::Effect::new({
            let state = state.clone();
            move || {
                let _text = state.signal().get();
                let _focused = state.focused_signal().get();
            }
        });

        // with_field: syncs the signal, which re-runs the Effect
        state.with_field(|f| f.insert_char('!'));
        assert_eq!(state.get(), "hello!");
    }

    #[test]
    fn set_does_not_hold_borrow_across_signal_set() {
        let state = TextFieldState::new("hello");

        let _effect = lumina::Effect::new({
            let state = state.clone();
            move || {
                let _text = state.signal().get();
                let _focused = state.focused_signal().get();
            }
        });

        // set(): same pattern — must drop borrow_mut before Signal::set()
        state.set("world");
        assert_eq!(state.get(), "world");
    }

    #[test]
    fn submit_callback() {
        let state = TextFieldState::new("test");
        let submitted = Rc::new(RefCell::new(String::new()));
        let submitted_clone = submitted.clone();
        let cb = move |text: &str| {
            *submitted_clone.borrow_mut() = text.to_string();
        };
        apply_edit_action(&state, TextEditAction::InsertNewline, Some(&cb));
        assert_eq!(*submitted.borrow(), "test");
    }

    #[test]
    fn placeholder_shown_when_empty() {
        let state = TextFieldState::new("");
        let _view = text_input(&state)
            .key("test")
            .placeholder("Type here...")
            .build();
        // Widget builds without panic; placeholder rendering is visual
    }

    #[test]
    fn disabled_state() {
        let state = TextFieldState::new("readonly");
        let _view = text_input(&state).key("test").disabled(true).build();
    }

    #[test]
    fn theme_application() {
        let state = TextFieldState::new("");
        let _view = text_input(&state)
            .key("test")
            .theme(&crate::theme::ObsidianTheme::new())
            .build();
    }

    #[test]
    fn text_input_theme_sets_font_family() {
        let state = TextFieldState::new("hello");

        let frosted = crate::theme::FrostedTheme::new();
        let _view = text_input(&state).key("frosted").theme(&frosted).build();

        let obsidian = crate::theme::ObsidianTheme::new();
        let _view = text_input(&state).key("obsidian").theme(&obsidian).build();
    }

    #[test]
    fn validation_required_empty() {
        use crate::widgets::validation::Required;
        let state = TextFieldState::new("");
        let _view = text_input(&state).key("name").validate(Required).build();
    }

    #[test]
    fn validation_required_filled() {
        use crate::widgets::validation::Required;
        let state = TextFieldState::new("hello");
        let _view = text_input(&state).key("name").validate(Required).build();
    }

    #[test]
    fn validation_multiple_rules() {
        use crate::widgets::validation::{Email, MinLength, Required};
        let state = TextFieldState::new("a");
        let _view = text_input(&state)
            .key("email")
            .validate(Required)
            .validate(MinLength(3))
            .validate(Email)
            .build();
    }

    #[test]
    fn validation_override() {
        let state = TextFieldState::new("test");
        let _view = text_input(&state)
            .key("field")
            .validation(ValidationResult::Error("Server error".into()))
            .build();
    }

    #[test]
    fn validation_warning_builds() {
        let state = TextFieldState::new("test");
        let _view = text_input(&state)
            .key("field")
            .validation(ValidationResult::Warning("Almost full".into()))
            .build();
    }

    #[test]
    fn text_input_with_leading_icon() {
        let state = TextFieldState::new("hello");
        let view = text_input(&state)
            .key("search")
            .leading_icon(IconSource::glyph('🔍'))
            .placeholder("Search...")
            .build();
        // Should have 2 children in the row: leading icon + text content
        assert_eq!(view.child_views().len(), 2);
    }

    #[test]
    fn text_input_with_trailing_icon() {
        let state = TextFieldState::new("hello");
        let view = text_input(&state)
            .key("clear")
            .trailing_icon(IconSource::glyph('✕'))
            .build();
        // Should have 2 children in the row: text content + trailing icon
        assert_eq!(view.child_views().len(), 2);
    }

    #[test]
    fn text_input_with_both_icons() {
        let state = TextFieldState::new("hello");
        let view = text_input(&state)
            .key("both")
            .leading_icon(IconSource::glyph('🔍'))
            .trailing_icon(IconSource::glyph('✕'))
            .on_trailing_icon("Clear", || { /* clear */ })
            .build();
        // Should have 3 children: leading icon + text content + trailing icon wrapper
        assert_eq!(view.child_views().len(), 3);
    }

    fn paint(visible: bool) -> CaretPaint {
        CaretPaint {
            color: Color::WHITE,
            width: 2.0,
            visible,
            selection: Color::BLACK,
        }
    }

    #[test]
    fn a_focused_field_draws_its_caret_and_selection() {
        let state = TextFieldState::new("hello");
        state.with_field(|f| f.set_selection(1, 4));
        let info = field_edit_info(&state, Some(paint(true)));
        let caret = info.caret.expect("a caret");
        assert_eq!((caret.byte_offset, caret.color.alpha()), (4, 1.0));
        let selection = info.selection.expect("a selection");
        assert_eq!((selection.anchor, selection.active), (1, 4));
    }

    #[test]
    fn a_blinked_off_caret_is_transparent_and_still_there() {
        let state = TextFieldState::new("hello");
        let caret = field_edit_info(&state, Some(paint(false))).caret;
        assert_eq!(caret.map(|c| c.color.alpha()), Some(0.0));
    }

    #[test]
    fn an_unfocused_field_keeps_edit_state_so_its_first_click_lands() {
        let state = TextFieldState::new("not focused");
        let view = text_input(&state).key("name").build();
        let edit = find_text(&view, "name-text")
            .and_then(|text| text.edit_info.as_ref())
            .expect("the text view carries edit state");
        assert!(edit.caret.is_none() && edit.selection.is_none());
    }

    fn find_text<'a>(view: &'a View, key: &str) -> Option<&'a lumina::TextContent> {
        if view.get_key() == Some(key) {
            return view.text_content();
        }
        view.child_views()
            .iter()
            .find_map(|child| find_text(child, key))
    }

    fn password(state: &TextFieldState) -> TextInput {
        text_input(state)
            .key("pw")
            .content_type(ImeContentType::new(ImeContentKind::Password))
    }

    fn drawn_text(view: &View) -> String {
        find_text(view, "pw-text")
            .map(|text| text.text.clone())
            .expect("the field's text view")
    }

    #[test]
    fn a_password_field_draws_one_mask_per_character() {
        let state = TextFieldState::new("hunter2");
        for focused in [false, true] {
            let drawn = drawn_text(&password(&state).focused(focused).build());
            assert_eq!(drawn, "\u{2022}".repeat(7));
        }
    }

    #[test]
    fn the_caret_and_selection_are_drawn_on_the_mask() {
        let state = TextFieldState::new("pässword");
        state.with_field(|f| f.set_selection(1, 3));
        let view = password(&state).focused(true).build();
        let edit = find_text(&view, "pw-text")
            .and_then(|text| text.edit_info.clone())
            .expect("edit state");
        let bullet = '\u{2022}'.len_utf8();
        // Bytes 1 and 3 in the text are the second and third characters.
        assert_eq!(edit.caret.map(|c| c.byte_offset), Some(2 * bullet));
        let selection = edit.selection.expect("selection");
        assert_eq!((selection.anchor, selection.active), (bullet, 2 * bullet));
    }

    #[test]
    fn a_revealed_password_draws_its_text() {
        let state = TextFieldState::new("hunter2");
        assert_eq!(
            drawn_text(&password(&state).reveal(true).build()),
            "hunter2"
        );
    }

    #[test]
    fn the_theme_chooses_the_mask() {
        let state = TextFieldState::new("abc");
        let view = password(&state)
            .theme(&crate::theme::VistaTheme::new())
            .build();
        assert_eq!(drawn_text(&view), "\u{25CF}".repeat(3));
    }

    #[test]
    fn a_click_on_the_mask_lands_in_the_text() {
        let mut cache = lumina::TextHitCache::default();
        cache.text_origin = [0.0, 0.0];
        // "pä" masked: boundaries at 0, 3 and 6 drawn bytes.
        cache.rows = vec![vec![(0.0, 0), (8.0, 3), (16.0, 6)]];
        cache.line_height = 20.0;
        crate::set_text_hit_cache(std::collections::HashMap::from([(
            "pw-text".to_string(),
            cache,
        )]));
        let state = TextFieldState::new("pä");
        let at = |x| hit_text_offset(&state, "pw-text", x, 10.0, Some('\u{2022}'));
        assert_eq!(at(1.0), Some(0));
        assert_eq!(at(7.0), Some(1), "after p");
        assert_eq!(at(20.0), Some(3), "after ä, two bytes");
        assert_eq!(
            hit_text_offset(&state, "pw-text", 7.0, 10.0, None),
            Some(3),
            "unmasked, the drawn offset is the text's"
        );
    }

    #[test]
    fn a_password_is_one_word_and_never_leaves() {
        use TextEditAction as A;
        assert_eq!(password_action(A::Copy), None);
        assert_eq!(password_action(A::Cut), None);
        assert_eq!(password_action(A::WordLeft), Some(A::DocumentStart));
        assert_eq!(
            password_action(A::SelectWordRight),
            Some(A::SelectToDocumentEnd)
        );
        assert_eq!(
            password_action(A::DeleteWordBackward),
            Some(A::DeleteToLineStart)
        );
        assert_eq!(password_action(A::Paste), Some(A::Paste));
    }

    #[test]
    fn typed_grapheme_is_one_grapheme_inserted_before_the_caret() {
        assert_eq!(typed_grapheme("abc", "abcd", 4), Some(3..4));
        assert_eq!(typed_grapheme("ac", "abc", 2), Some(1..2));
        assert_eq!(typed_grapheme("a", "aä", 3), Some(1..3));
        assert_eq!(typed_grapheme("a", "a👨\u{200D}👩", 12), Some(1..12));
        assert_eq!(typed_grapheme("a", "axy", 3), None, "a paste of two");
        assert_eq!(typed_grapheme("abc", "ab", 2), None, "a deletion");
        assert_eq!(typed_grapheme("abc", "xc", 1), None, "a selection replaced");
        assert_eq!(typed_grapheme("abc", "abc", 3), None, "no change");
    }

    /// A password field focused in a tree, with the echo forced to `echo`.
    fn focused_password(
        state: &TextFieldState,
        echo: Option<Duration>,
    ) -> (ViewTree, InteractionContext) {
        lumina::platform::set_password_echo(Some(echo));
        let mut tree = ViewTree::new(View::new().child(password(state).build())).expect("tree");
        let mut ctx = InteractionContext::new();
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Tab, Modifiers::default()));
        assert_eq!(ctx.focused(), Some("pw"));
        (tree, ctx)
    }

    fn type_char(tree: &mut ViewTree, ctx: &mut InteractionContext, ch: char) {
        tree.handle_key_event(
            ctx,
            KeyEvent::Char {
                ch,
                modifiers: Modifiers::default(),
            },
        );
    }

    #[test]
    fn a_phone_shows_the_character_just_typed_until_the_caret_moves() {
        let state = TextFieldState::new("abc");
        let (mut tree, mut ctx) = focused_password(&state, Some(Duration::from_millis(1500)));
        type_char(&mut tree, &mut ctx, 'x');
        assert_eq!(drawn_text(&password(&state).build()), "•••x");

        type_char(&mut tree, &mut ctx, 'y');
        assert_eq!(
            drawn_text(&password(&state).build()),
            "••••y",
            "the next one replaces it"
        );

        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Left, Modifiers::default()));
        assert_eq!(drawn_text(&password(&state).build()), "•••••");
        lumina::platform::set_password_echo(None);
    }

    #[test]
    fn the_echo_ends_when_its_time_runs_out() {
        let state = TextFieldState::new("");
        let (mut tree, mut ctx) = focused_password(&state, Some(Duration::from_millis(1500)));
        crate::set_timer(ctx.timer_handle());
        type_char(&mut tree, &mut ctx, 'x');
        ctx.tick_timers(1.0);
        assert_eq!(drawn_text(&password(&state).build()), "x");
        ctx.tick_timers(0.6);
        assert_eq!(drawn_text(&password(&state).build()), "•");
        lumina::platform::set_password_echo(None);
    }

    #[test]
    fn a_desktop_masks_at_once() {
        let state = TextFieldState::new("abc");
        let (mut tree, mut ctx) = focused_password(&state, None);
        type_char(&mut tree, &mut ctx, 'x');
        assert_eq!(drawn_text(&password(&state).build()), "••••");
        lumina::platform::set_password_echo(None);
    }

    #[test]
    fn map_spans_for_ime_shifts_splits_and_underlines_preedit() {
        let red = Color::srgb(1.0, 0.0, 0.0);
        let green = Color::srgb(0.0, 1.0, 0.0);
        let blue = Color::srgb(0.0, 0.0, 1.0);
        let spans = vec![
            StyledSpan::color(0..3, red),   // before preedit
            StyledSpan::color(3..8, green), // straddles insertion at 5
            StyledSpan::color(8..12, blue), // after preedit
        ];
        let mut style = PreeditStyle::default();
        style.underline = true;
        style.underline_color = Some(Color::srgb(0.2, 0.6, 1.0));
        style.cursor_background = Some(Color::srgba(1.0, 1.0, 0.0, 0.3));

        // Preedit of length 4 inserted at byte 5 => display range 5..9.
        let mapped = map_spans_for_ime(&spans, Some((5, 9)), Some((1, 3)), &style);
        assert_eq!(mapped.len(), 6);
        assert_eq!(mapped[0].range, 0..3);
        assert_eq!(mapped[0].style.color, Some(red));
        assert_eq!(mapped[1].range, 3..5);
        assert_eq!(mapped[1].style.color, Some(green));
        assert_eq!(mapped[2].range, 9..12);
        assert_eq!(mapped[2].style.color, Some(green));
        assert_eq!(mapped[3].range, 12..16);
        assert_eq!(mapped[3].style.color, Some(blue));
        assert_eq!(mapped[4].range, 5..9);
        assert!(mapped[4].style.underline);
        assert_eq!(mapped[4].style.underline_color, style.underline_color);
        assert_eq!(mapped[5].range, 6..8);
        assert_eq!(mapped[5].style.background, style.cursor_background);
    }

    #[test]
    fn password_field_suppresses_caller_spans_while_masked() {
        let state = TextFieldState::new("secret");
        let spans = vec![StyledSpan::color(0..6, Color::srgb(1.0, 0.0, 0.0))];

        fn find_text_spans(view: &View) -> Vec<StyledSpan> {
            if let Some(tc) = view.text_content()
                && !tc.spans.is_empty()
            {
                return tc.spans.clone();
            }
            for child in view.child_views() {
                let found = find_text_spans(child);
                if !found.is_empty() {
                    return found;
                }
            }
            Vec::new()
        }

        let masked = text_input(&state)
            .key("pw")
            .content_type(ImeContentType::new(ImeContentKind::Password))
            .spans(spans.clone())
            .build();
        assert!(
            find_text_spans(&masked).is_empty(),
            "masked password field must suppress caller spans"
        );

        let revealed = text_input(&state)
            .key("pw")
            .content_type(ImeContentType::new(ImeContentKind::Password))
            .reveal(true)
            .spans(spans)
            .build();
        assert_eq!(
            find_text_spans(&revealed).len(),
            1,
            "revealed password field should render caller spans"
        );
    }

    #[test]
    fn live_focus_springs_focus_ring_instead_of_snapping() {
        use lumina::{InteractionContext, Key, KeyEvent, Modifiers, Transition, ViewTree};

        let state = TextFieldState::new("Hello");
        let view = text_input(&state).key("name-field").build();
        let focused_ov = view
            .interactive_styles()
            .expect("interactive styles")
            .focused()
            .expect("focused style");
        assert!(
            focused_ov.outline_width.is_some() && focused_ov.border_color.is_some(),
            "focused_style must carry focus ring and border color so focus springs"
        );

        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(300.0, 60.0).expect("layout");
        let mut ctx = InteractionContext::new();
        ctx.init_animations_from_tree(&tree, Transition::SMOOTH);
        ctx.settle_animations();
        assert_eq!(
            ctx.get_animation("name-field")
                .unwrap()
                .focused()
                .position(),
            0.0
        );

        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Tab, Modifiers::default()));
        assert_eq!(ctx.focused(), Some("name-field"));
        ctx.update_animations(1.0 / 60.0);
        let mid = ctx
            .get_animation("name-field")
            .unwrap()
            .focused()
            .position();
        assert!(
            mid > 0.0 && mid < 1.0,
            "focus ring must spring mid-flight on Tab focus, got {mid}"
        );
    }

    #[test]
    fn placeholder_and_content_do_not_inflate_flex_column_width() {
        let measure_columns = |text: &str, focused: bool| -> (f32, f32) {
            let state = TextFieldState::new(text);
            let mut ti = text_input(&state)
                .key("email")
                .placeholder("a-very-long-placeholder-address@example-organization.com");
            if focused {
                ti = ti.focused(true);
            }
            let left = View::new()
                .key("col-left")
                .style(Style::new().column().flex_grow(1.0).min_width(0.0))
                .child(ti.build());
            let right = View::new()
                .key("col-right")
                .style(Style::new().column().flex_grow(1.0).min_width(0.0))
                .child(View::new().style(Style::new().width_percent(100.0).height(40.0)));
            let root = View::new()
                .style(Style::new().row().width(600.0).height(100.0))
                .children(vec![left, right]);
            let mut tree = lumina::ViewTree::new(root).expect("tree");
            let mut measurer = lumina::text::TextRenderer::new();
            tree.compute_layout_with_text(600.0, 100.0, &mut measurer)
                .expect("layout");
            let (_, lb) = tree.view_by_key("col-left").expect("left");
            let (_, rb) = tree.view_by_key("col-right").expect("right");
            (lb.width, rb.width)
        };

        let (empty_l, empty_r) = measure_columns("", false);
        let (focused_l, focused_r) = measure_columns("", true);
        let (short_l, short_r) = measure_columns("a", true);
        let (long_l, long_r) = measure_columns(
            "someone.with.a.very.long.email.address@enterprise-domain.example.com",
            false,
        );

        // Only the input's own horizontal chrome (padding + border) may
        // contribute to its max-content width, never the placeholder or text.
        let td = TextInputThemeData::from_theme(&*ThemeContext::current_theme());
        let chrome_w = 2.0 * td.padding_h * td.density_scale + 2.0 * td.border_width;
        assert!(
            (empty_l - empty_r - chrome_w).abs() <= 1.0,
            "placeholder leaked into column width: left={empty_l}, right={empty_r}, chrome={chrome_w}"
        );

        for (label, l, r) in [
            ("focused placeholder", focused_l, focused_r),
            ("short typed text", short_l, short_r),
            ("long typed text", long_l, long_r),
        ] {
            assert!(
                (l - empty_l).abs() <= 0.5 && (r - empty_r).abs() <= 0.5,
                "{label} changed column widths: ({l}, {r}) vs empty ({empty_l}, {empty_r})"
            );
        }
    }

    #[test]
    fn text_field_state_sync_is_noop_when_equal() {
        use std::cell::Cell;
        use std::rc::Rc;

        let state = TextFieldState::new("hello");
        state.with_field(|f| f.set_cursor(2));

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

        // Matching value leaves cursor and reactive subscribers untouched.
        state.sync("hello");
        assert_eq!(runs.get(), 1);
        assert_eq!(state.with_field(|f| f.cursor()), 2);

        // Different value updates text, resets cursor to end, and notifies.
        state.sync("world!");
        assert_eq!(state.get_untracked(), "world!");
        assert_eq!(state.with_field(|f| f.cursor()), 6);
        assert_eq!(runs.get(), 2);
    }

    #[test]
    fn double_and_triple_click_select_word_and_all_across_rebuilds() {
        use lumina::{InteractionContext, PointerEvent, PointerEventKind, ViewTree};

        let state = TextFieldState::new("hello world again");
        let build = || text_input(&state).key("word-sel").build();

        let mut tree = ViewTree::new(build()).expect("tree");
        tree.compute_layout(300.0, 44.0).expect("layout");
        let (_, text_bounds) = tree.view_by_key("word-sel-text").expect("text node");

        // Monospace 10px/char hit cache anchored at the laid-out text node origin.
        let mut cache = lumina::TextHitCache::default();
        cache.text_origin = [text_bounds.x, text_bounds.y];
        cache.line_height = 20.0;
        let row: Vec<(f32, usize)> = (0..="hello world again".len())
            .map(|i| (i as f32 * 10.0, i))
            .collect();
        cache.rows = vec![row];
        crate::set_text_hit_cache(std::collections::HashMap::from([(
            "word-sel-text".to_string(),
            cache,
        )]));

        let mut ctx = InteractionContext::new();
        let word_x = text_bounds.x + 80.0; // byte 8, inside "world" (6..11)
        let word_y = text_bounds.y + 8.0;

        // Click 1: places caret at byte 8.
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(word_x, word_y),
            PointerEventKind::Down,
        );
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(word_x, word_y),
            PointerEventKind::Up,
        );
        assert_eq!(state.selection(), (8, 8));

        // Rebuild between clicks (just like AppRunner does when revision bumps).
        tree.set_root(build()).expect("rebuild after click 1");
        tree.compute_layout(300.0, 44.0).expect("layout 2");

        // Click 2 (double-click): selects "world" (6..11), survives 1px jitter,
        // and extends word-by-word on drag.
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(word_x, word_y),
            PointerEventKind::Down,
        );
        assert_eq!(state.selection(), (6, 11));

        let mut jitter = PointerEvent::new(word_x - 1.0, word_y);
        jitter.buttons_down = 1;
        tree.handle_pointer_event(&mut ctx, jitter, PointerEventKind::Move);
        assert_eq!(
            state.selection(),
            (6, 11),
            "1px mouse jitter during double-click must not collapse word selection"
        );

        let mut drag_right = PointerEvent::new(text_bounds.x + 130.0, word_y); // inside "again"
        drag_right.buttons_down = 1;
        tree.handle_pointer_event(&mut ctx, drag_right, PointerEventKind::Move);
        assert_eq!(state.selection(), (6, 17));

        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(word_x, word_y),
            PointerEventKind::Up,
        );

        // Rebuild again before Click 3.
        tree.set_root(build()).expect("rebuild after click 2");
        tree.compute_layout(300.0, 44.0).expect("layout 3");

        // Click 3 (triple-click): selects entire single-line input value.
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(word_x, word_y),
            PointerEventKind::Down,
        );
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(word_x, word_y),
            PointerEventKind::Up,
        );
        assert_eq!(state.selection(), (0, "hello world again".len()));
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn text_input_spellcheck_right_click_opens_context_menu_and_password_suppresses_it() {
        use lumina::{
            ImeContentKind, ImeContentType, InteractionContext, PointerEvent, PointerEventKind,
            ViewTree,
        };

        let state = TextFieldState::new("Teh quik fox");
        let view = text_input(&state).key("ti-spell").spellcheck(true).build();

        let mut tree = ViewTree::new(view).expect("tree");
        tree.compute_layout(300.0, 44.0).expect("layout");
        let (_, bounds) = tree.view_by_key("ti-spell").expect("input node");

        let (visible, _pos, _target) = state.spell_menu_signals();
        assert!(!visible.get_untracked());

        let mut ctx = InteractionContext::new();
        let mut right_click = PointerEvent::new(bounds.x + 12.0, bounds.y + 12.0);
        right_click.button = 1;
        tree.handle_pointer_event(&mut ctx, right_click, PointerEventKind::Down);
        tree.handle_pointer_event(&mut ctx, right_click, PointerEventKind::Up);
        assert!(
            visible.get_untracked(),
            "right-clicking a spellcheck-enabled TextInput must open its context menu"
        );

        // Password fields must never attach spellcheck underlines or context menu.
        let pw_state = TextFieldState::new("Teh quik");
        let pw_view = text_input(&pw_state)
            .key("ti-pw-spell")
            .content_type(ImeContentType::new(ImeContentKind::Password))
            .spellcheck(true)
            .build();
        let mut pw_tree = ViewTree::new(pw_view).expect("pw tree");
        pw_tree.compute_layout(300.0, 44.0).expect("pw layout");
        let (_, pw_bounds) = pw_tree.view_by_key("ti-pw-spell").expect("pw node");
        let (pw_visible, _, _) = pw_state.spell_menu_signals();
        let mut pw_right_click = PointerEvent::new(pw_bounds.x + 12.0, pw_bounds.y + 12.0);
        pw_right_click.button = 1;
        pw_tree.handle_pointer_event(&mut ctx, pw_right_click, PointerEventKind::Down);
        pw_tree.handle_pointer_event(&mut ctx, pw_right_click, PointerEventKind::Up);
        assert!(
            !pw_visible.get_untracked(),
            "password TextInput must suppress spellcheck context menu"
        );
    }

    #[test]
    fn font_variations_chain_and_reach_built_text_views() {
        use crate::layout::label;
        use crate::widgets::{rich_label, text_area};
        use lumina::{FontVariations, RichText, View};

        fn find_variations(view: &View) -> Option<FontVariations> {
            if let Some(vars) = view.text_content().and_then(|t| t.font_variations.clone()) {
                return Some(vars);
            }
            view.child_views().iter().find_map(find_variations)
        }

        let lbl = label("Axis")
            .font_variations(FontVariations::new().weight(520.0).width(85.0))
            .font_variations(FontVariations::new().weight(640.0))
            .build();
        let lbl_vars = find_variations(&lbl).expect("label variations");
        assert_eq!(lbl_vars.as_slice().len(), 2);
        assert!(
            lbl_vars
                .as_slice()
                .iter()
                .any(|v| &v.tag == b"wght" && (v.value - 640.0).abs() < 1e-3)
        );
        assert!(
            lbl_vars
                .as_slice()
                .iter()
                .any(|v| &v.tag == b"wdth" && (v.value - 85.0).abs() < 1e-3)
        );

        let rich = rich_label(RichText::new().text("Rich"))
            .font_variations(FontVariations::new().slant(-6.0))
            .build();
        let rich_vars = find_variations(&rich).expect("rich_label variations");
        assert!(
            rich_vars
                .as_slice()
                .iter()
                .any(|v| &v.tag == b"slnt" && (v.value + 6.0).abs() < 1e-3)
        );

        let input_state = TextFieldState::new("Hello");
        let ti = text_input(&input_state)
            .key("var-ti")
            .font_variations(FontVariations::new().grade(40.0))
            .build();
        let ti_vars = find_variations(&ti).expect("text_input variations");
        assert!(
            ti_vars
                .as_slice()
                .iter()
                .any(|v| &v.tag == b"GRAD" && (v.value - 40.0).abs() < 1e-3)
        );

        let area_state = TextFieldState::new("World");
        let ta = text_area(&area_state)
            .key("var-ta")
            .font_variations(FontVariations::new().optical_size(24.0))
            .build();
        let ta_vars = find_variations(&ta).expect("text_area variations");
        assert!(
            ta_vars
                .as_slice()
                .iter()
                .any(|v| &v.tag == b"opsz" && (v.value - 24.0).abs() < 1e-3)
        );
    }

    #[test]
    fn code_editor_gutter_and_color_picker_readouts_use_tabular_figures() {
        use crate::widgets::{CodeEditorState, Hsv, code_editor, color_picker};
        use lumina::{Signal, View};

        fn has_tabular_text(view: &View, target: &str) -> bool {
            if let Some(tc) = view.text_content()
                && tc.text == target
                && tc.font_features.as_ref().is_some_and(|f| {
                    f.as_slice()
                        .iter()
                        .any(|feat| &feat.tag == b"tnum" && feat.value == 1)
                })
            {
                return true;
            }
            view.child_views()
                .iter()
                .any(|c| has_tabular_text(c, target))
        }

        let editor_state = CodeEditorState::new("let a = 1;\nlet b = 2;\n");
        let editor_view = code_editor(&editor_state).key("tnum-ce").build();
        assert!(
            has_tabular_text(&editor_view, "1"),
            "CodeEditor gutter line numbers must enable tabular figures"
        );

        let picker_sig = Signal::new(Hsv::from_color(lumina::Color::rgb(0x12, 0x34, 0x56)));
        let picker_view = color_picker(&picker_sig).show_alpha(true).build();
        assert!(
            has_tabular_text(&picker_view, "#123456"),
            "ColorPicker hex readout must enable tabular figures"
        );
        assert!(
            has_tabular_text(&picker_view, "100%"),
            "ColorPicker opacity readout must enable tabular figures"
        );
    }

    #[test]
    fn clearable_text_input_shows_clear_button_when_non_empty_and_clears_on_click() {
        use crate::widgets::pointer_test_support::{click_center, laid_out};

        let state = TextFieldState::new("");
        let empty_view = text_input(&state).key("clr-empty").clearable(true).build();
        let empty_tree = lumina::ViewTree::new(empty_view).expect("empty tree");
        assert!(
            empty_tree
                .find_view_by_key("clr-empty-clear-icon")
                .is_none(),
            "empty clearable input should not render a clear button"
        );

        let state = TextFieldState::new("hello");
        let changed = Rc::new(RefCell::new(Vec::<String>::new()));
        let changed_cb = Rc::clone(&changed);
        let filled_view = text_input(&state)
            .key("clr-filled")
            .clearable(true)
            .on_change(move |s| changed_cb.borrow_mut().push(s.to_string()))
            .build();
        let mut tree = laid_out(filled_view, 240.0, 40.0);
        let (btn_id, _) = tree
            .view_by_key("clr-filled-clear-icon")
            .expect("non-empty clearable input must render a clear button");
        click_center(&mut tree, btn_id);
        assert_eq!(state.get(), "");
        assert_eq!(changed.borrow().as_slice(), &[""]);
    }

    #[test]
    fn text_input_label_attaches_to_textfield_even_with_validation() {
        let state = TextFieldState::new("");
        let unnamed = text_input(&state).build();
        assert_eq!(unnamed.a11y().role, Role::TextField);
        assert_eq!(unnamed.a11y().label, None);

        let named = text_input(&state).label("Search commands").build();
        assert_eq!(named.a11y().role, Role::TextField);
        assert_eq!(named.a11y().label.as_deref(), Some("Search commands"));

        let validated = text_input(&state)
            .label("Search commands")
            .validation(ValidationResult::Error("Required".into()))
            .build();
        let inner_field = &validated.child_views()[0];
        assert_eq!(inner_field.a11y().role, Role::TextField);
        assert_eq!(inner_field.a11y().label.as_deref(), Some("Search commands"));
    }
}
