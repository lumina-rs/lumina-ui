//! Touch text-selection handles, floating magnifier loupe, and edit toolbar.
//!
//! Shared across [`text_input`](super::text_input), [`text_area`](super::text_area),
//! and [`number_input`](super::number_input). All touch selection chrome is gated
//! strictly on [`PointerType::Touch`](lumina::PointerType::Touch) — never on
//! `target_os` or `target_arch` — so touchscreens on desktop, keyboardless
//! DRM/KMS kiosks, mobile web, and native mobile share the same behavior.

#![cfg_attr(not(feature = "overlays"), allow(dead_code, unused_imports))]

use std::cell::RefCell;
use std::rc::Rc;

#[cfg(feature = "overlays")]
use lumina::Radius;
#[cfg(feature = "overlays")]
use lumina::{AlignItems, JustifyContent, Material, Role, Shape, Space, Style, StyleOverride};
use lumina::{Color, EventResult, PointerEvent, PointerType, Rect, View};

#[cfg(feature = "overlays")]
use crate::theme::StyledText;
use crate::theme::{
    ControlShape, HandleStyle, HandleTheme, MagnifierStyle, MagnifierTheme, ShadowLevel,
    ShadowPreset, TextMetrics, TextTier, Theme,
};
use crate::widgets::masked_text::MaskedText;
use crate::widgets::text_input::TextFieldState;

/// Z-index band for touch selection handles and the floating edit toolbar:
/// above modals/sheets (`0`) and below the toast stack (`100`) and devtools (`1000`).
#[cfg(feature = "overlays")]
pub(crate) const TOUCH_SELECTION_Z: i32 = 90;

/// Z-index band for the floating magnifier loupe: above selection handles (`90`),
/// below the toast stack (`100`).
#[cfg(feature = "overlays")]
pub(crate) const TOUCH_MAGNIFIER_Z: i32 = 95;

/// Viewport edge margin (logical px) used when clamping floating chrome.
const VIEWPORT_MARGIN: f32 = 8.0;

/// Vertical gap (logical px) between the selection/handles and the edit toolbar.
const MENU_GAP: f32 = 10.0;

/// Proximity radius (logical px) within which tapping an already-focused caret
/// toggles the floating edit toolbar.
const CARET_TAP_PROXIMITY: f32 = 18.0;

// =============================================================================
// Persistent touch-selection state (owned by TextFieldState)
// =============================================================================

/// Active touch-drag interaction for a text field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TouchDragMode {
    /// Long-press caret placement or insertion-handle drag.
    Caret,
    /// Dragging the selection start handle.
    StartHandle,
    /// Dragging the selection end handle.
    EndHandle,
    /// Long-press word drag (extends selection by words).
    WordDrag,
}

/// Snapshot of a text field's touch-selection chrome state.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct TouchSelectionSnapshot {
    /// Whether touch-selection chrome (handles / menu / loupe) is active.
    pub active: bool,
    /// Whether the floating Cut/Copy/Paste/Select All bar should appear when
    /// no drag is currently in flight.
    pub show_menu: bool,
    /// Active drag gesture, if a finger is currently dragging the caret or a handle.
    pub drag: Option<TouchDragMode>,
    /// Current pointer coordinates in logical window space during a drag.
    pub drag_point: Option<(f32, f32)>,
    /// Vertical offset (`line_center_y - grab_y`) captured when grabbing a
    /// selection handle so dragging moves 1:1 across wrapped/multi-line rows
    /// without jumping on press.
    pub drag_y_offset: f32,
    /// Initial word byte range anchored on a teardrop long-press.
    pub word_anchor: Option<(usize, usize)>,
}

/// Which handle is being rendered or dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HandleKind {
    /// Selection start handle (leading edge).
    Start,
    /// Selection end handle (trailing edge).
    End,
    /// Single collapsed-caret handle.
    Insertion,
}

/// Actions offered in the floating touch edit toolbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EditMenuAction {
    /// Cut the active selection to the clipboard.
    Cut,
    /// Copy the active selection to the clipboard.
    Copy,
    /// Paste clipboard text at the caret / over the selection.
    Paste,
    /// Select the entire field contents.
    SelectAll,
}

impl EditMenuAction {
    /// Display label and accessible name for the action button.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Cut => "Cut",
            Self::Copy => "Copy",
            Self::Paste => "Paste",
            Self::SelectAll => "Select All",
        }
    }

    /// Stable key suffix identifying this action independently of list order.
    pub(crate) const fn key_suffix(self) -> &'static str {
        match self {
            Self::Cut => "cut",
            Self::Copy => "copy",
            Self::Paste => "paste",
            Self::SelectAll => "select-all",
        }
    }
}

/// Widget-specific hooks shared by [`text_input`](super::text_input),
/// [`text_area`](super::text_area), and [`number_input`](super::number_input).
#[derive(Clone)]
pub(crate) struct TouchSelectionConfig {
    /// Backing text field state.
    pub state: TextFieldState,
    /// Key of the rendered text view in `TEXT_HIT_CACHE` (e.g. `"{key}-text"`).
    pub text_key: String,
    /// Mask character when the field draws password bullets.
    pub mask: Option<char>,
    /// Whether password isolation applies (suppresses Cut/Copy and word boundaries).
    pub password: bool,
    /// Whether pasted text is filtered to numeric characters (`number_input`).
    pub numeric_filter: bool,
    /// Optional change callback invoked after Cut or Paste mutates text.
    pub on_change: Option<Rc<dyn Fn(&str)>>,
    /// Optional extra bump callback (used by `number_input` to sync edit revision).
    pub on_edit: Option<Rc<dyn Fn()>>,
}

// =============================================================================
// Clipboard bridge (native OS clipboard with kiosk/WASM in-process fallback)
// =============================================================================

thread_local! {
    /// In-process clipboard fallback used on wasm32, builds without the
    /// `clipboard` feature, headless DRM/KMS environments without a desktop
    /// clipboard daemon, and unit tests (`cfg(test)`) so parallel tests stay
    /// isolated and never clobber the host OS clipboard.
    static FALLBACK_CLIPBOARD: RefCell<String> = const { RefCell::new(String::new()) };
}

// macOS `NSPasteboard` is a non-thread-safe process singleton; concurrent
// `arboard::Clipboard` reads/writes from parallel threads race inside
// `-[NSPasteboard _updateTypeCacheIfNeeded]` and SIGSEGV.
#[cfg(all(
    not(test),
    feature = "clipboard",
    not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))
))]
static SYSTEM_CLIPBOARD_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(crate) fn write_clipboard(text: &str) {
    FALLBACK_CLIPBOARD.with(|cell| *cell.borrow_mut() = text.to_string());
    #[cfg(all(
        not(test),
        feature = "clipboard",
        not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))
    ))]
    {
        let _guard = SYSTEM_CLIPBOARD_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Ok(mut clip) = lumina::Clipboard::new() {
            let _ = clip.set_text(text);
        }
    }
    #[cfg(target_arch = "wasm32")]
    if let Ok(clip) = lumina::web::WebClipboard::new() {
        let owned = text.to_string();
        wasm_bindgen_futures::spawn_local(async move {
            let _ = clip.set_text(&owned).await;
        });
    }
}

pub(crate) fn read_clipboard() -> Option<String> {
    #[cfg(all(
        not(test),
        feature = "clipboard",
        not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))
    ))]
    {
        let _guard = SYSTEM_CLIPBOARD_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Ok(mut clip) = lumina::Clipboard::new()
            && let Ok(text) = clip.get_text()
            && !text.is_empty()
        {
            return Some(text);
        }
    }
    FALLBACK_CLIPBOARD.with(|cell| {
        let s = cell.borrow();
        (!s.is_empty()).then(|| s.clone())
    })
}

fn clipboard_has_text() -> bool {
    read_clipboard().is_some()
}

/// Executes an edit menu action against `cfg`, returning `true` if the menu
/// should dismiss afterwards (`SelectAll` keeps the menu visible so the user
/// can immediately tap Cut or Copy).
pub(crate) fn apply_menu_action(cfg: &TouchSelectionConfig, action: EditMenuAction) -> bool {
    match action {
        EditMenuAction::Copy => {
            if cfg.password {
                return true;
            }
            let selected = cfg
                .state
                .with_field_ref(|f| f.selected_text().map(str::to_string));
            if let Some(text) = selected {
                write_clipboard(&text);
            }
            true
        }
        EditMenuAction::Cut => {
            if cfg.password {
                return true;
            }
            let selected = cfg
                .state
                .with_field_ref(|f| f.selected_text().map(str::to_string));
            if let Some(text) = selected {
                write_clipboard(&text);
                cfg.state.with_field(|f| {
                    f.delete_selection();
                });
                notify_text_edited(cfg);
            }
            true
        }
        EditMenuAction::Paste => {
            if let Some(raw) = read_clipboard() {
                let text = if cfg.numeric_filter {
                    raw.chars()
                        .filter(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+'))
                        .collect::<String>()
                } else {
                    raw
                };
                if !text.is_empty() {
                    cfg.state.with_field(|f| {
                        f.insert_text(&text);
                    });
                    notify_text_edited(cfg);
                }
            }
            true
        }
        EditMenuAction::SelectAll => {
            let len = cfg.state.with_field_ref(|f| f.text().len());
            if len > 0 {
                cfg.state.adjust_selection(0, len);
                if let Some(ref bump) = cfg.on_edit {
                    bump();
                }
            }
            false
        }
    }
}

fn notify_text_edited(cfg: &TouchSelectionConfig) {
    if let Some(ref bump) = cfg.on_edit {
        bump();
    }
    if let Some(ref cb) = cfg.on_change {
        cb(&cfg.state.get_untracked());
    }
}

// =============================================================================
// Text offset & word-selection helpers
// =============================================================================

/// Maps a window coordinate to a byte offset in the field's logical text,
/// translating through [`MaskedText`] when the field is masked.
pub(crate) fn hit_text_offset(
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

/// Maps a byte offset in the field's logical text to the window-space caret
/// rect, translating through [`MaskedText`] when the field is masked.
pub(crate) fn caret_rect_for_offset(
    state: &TextFieldState,
    text_key: &str,
    byte_offset: usize,
    mask: Option<char>,
) -> Option<Rect> {
    let shown_offset = match mask {
        Some(mask) => {
            let echo = state.current_echo();
            state.with_field_ref(|f| {
                MaskedText::new(f.display_text(), mask, echo).to_shown(byte_offset)
            })
        }
        None => byte_offset,
    };
    crate::text_caret_rect(text_key, shown_offset)
}

/// Computes the word byte range `(start, end)` containing `byte_offset`.
///
/// Password fields intentionally select the entire text so word boundaries are
/// never leaked through the mask.
pub(crate) fn select_word_range(text: &str, byte_offset: usize, password: bool) -> (usize, usize) {
    if text.is_empty() {
        return (0, 0);
    }
    if password {
        return (0, text.len());
    }
    lumina::api::word_boundary_at(text, byte_offset)
}

/// Computes the combined selection range when extending a word-anchored drag
/// (`anchor_word`) to the word under `current_offset`.
pub(crate) fn extend_word_drag(
    text: &str,
    anchor_word: (usize, usize),
    current_offset: usize,
    password: bool,
) -> (usize, usize) {
    if password {
        return (0, text.len());
    }
    let (cw_start, cw_end) = lumina::api::word_boundary_at(text, current_offset);
    if cw_start < anchor_word.0 {
        (anchor_word.1, cw_start)
    } else if cw_end > anchor_word.1 {
        (anchor_word.0, cw_end)
    } else {
        anchor_word
    }
}

/// Updates selection endpoints when dragging either the start or end handle.
///
/// Returns `(new_anchor, new_active, active_drag_mode)`. If the dragged handle
/// crosses over the stationary handle, the selection remains non-empty/valid
/// and the drag mode flips cleanly so the finger keeps tracking the moved end.
pub(crate) fn update_handle_selection(
    current: (usize, usize),
    drag: TouchDragMode,
    target_offset: usize,
) -> (usize, usize, TouchDragMode) {
    let lo = current.0.min(current.1);
    let hi = current.0.max(current.1);
    match drag {
        TouchDragMode::StartHandle => {
            if target_offset <= hi {
                (hi, target_offset, TouchDragMode::StartHandle)
            } else {
                // Start handle crossed past the end handle: flip to EndHandle.
                (hi, target_offset, TouchDragMode::EndHandle)
            }
        }
        TouchDragMode::EndHandle => {
            if target_offset >= lo {
                (lo, target_offset, TouchDragMode::EndHandle)
            } else {
                // End handle crossed before the start handle: flip to StartHandle.
                (lo, target_offset, TouchDragMode::StartHandle)
            }
        }
        other => (target_offset, target_offset, other),
    }
}

// =============================================================================
// Touch pointer & long-press event handlers (shared across all 3 text widgets)
// =============================================================================

/// Handles a touch `PointerEventKind::Down` on a text field.
///
/// Single taps (`click_count == 1`) defer caret placement until [`handle_touch_click`]
/// fires on lift so touching selected text to swipe-scroll the page never
/// collapses the selection prematurely. Returns `EventResult::Consume` (never
/// `ConsumeAndCapture`) so enclosing scroll containers can still claim drags.
pub(crate) fn handle_touch_down(
    cfg: &TouchSelectionConfig,
    e: &PointerEvent,
    _handle_style: HandleStyle,
    was_focused: bool,
) -> EventResult {
    debug_assert_eq!(e.pointer_type, PointerType::Touch);
    let len = cfg.state.with_field_ref(|f| f.text().len());
    let byte_idx = hit_text_offset(&cfg.state, &cfg.text_key, e.x, e.y, cfg.mask).unwrap_or(len);

    if e.click_count >= 2 {
        cfg.state.clear_pending_touch_tap();
        let (start, end) = cfg
            .state
            .with_field_ref(|f| select_word_range(f.text(), byte_idx, cfg.password));
        if start != end {
            cfg.state.adjust_selection(start, end);
            cfg.state.set_touch_selection(TouchSelectionSnapshot {
                active: true,
                show_menu: true,
                drag: None,
                drag_point: None,
                drag_y_offset: 0.0,
                word_anchor: None,
            });
        } else {
            cfg.state.with_field(|f| f.set_cursor(byte_idx));
            cfg.state.set_touch_selection(TouchSelectionSnapshot {
                active: true,
                show_menu: true,
                drag: None,
                drag_point: None,
                drag_y_offset: 0.0,
                word_anchor: None,
            });
        }
        if let Some(ref bump) = cfg.on_edit {
            bump();
        }
        return EventResult::Consume;
    }

    // Defer single-tap caret placement until `on_click` confirms this touch
    // was a tap rather than a scroll swipe or long-press.
    cfg.state
        .set_pending_touch_tap(Some((e.x, e.y, was_focused)));
    EventResult::Consume
}

/// Commits a deferred single touch tap on click (only fires when the touch
/// lifted without being stolen by a scroll container or a long-press).
pub(crate) fn handle_touch_click(cfg: &TouchSelectionConfig, handle_style: HandleStyle) {
    let Some((x, y, was_focused)) = cfg.state.take_pending_touch_tap() else {
        return;
    };
    let len = cfg.state.with_field_ref(|f| f.text().len());
    let byte_idx = hit_text_offset(&cfg.state, &cfg.text_key, x, y, cfg.mask).unwrap_or(len);

    // Check if the user tapped right on the already-focused caret to toggle
    // the Paste / Select All edit toolbar.
    let tapped_existing_caret = was_focused
        && !cfg.state.has_selection()
        && caret_rect_for_offset(&cfg.state, &cfg.text_key, cfg.state.cursor(), cfg.mask)
            .is_some_and(|r| {
                let dx = (x - r.x).abs();
                let dy = (y - (r.y + r.height * 0.5)).abs();
                dx <= CARET_TAP_PROXIMITY && dy <= (r.height * 0.5 + CARET_TAP_PROXIMITY)
            });

    cfg.state.with_field(|f| f.set_cursor(byte_idx));
    if let Some(ref bump) = cfg.on_edit {
        bump();
    }

    let prev = cfg.state.touch_selection_signal().get_untracked();
    let show_menu = tapped_existing_caret && !prev.show_menu;
    let active = match handle_style {
        HandleStyle::Teardrop => true,
        HandleStyle::Lollipop => show_menu,
    };
    cfg.state.set_touch_selection(TouchSelectionSnapshot {
        active,
        show_menu,
        drag: None,
        drag_point: None,
        drag_y_offset: 0.0,
        word_anchor: None,
    });
}

/// Handles a touch `PointerEventKind::LongPress` on a text field.
///
/// - [`HandleStyle::Lollipop`]: places the caret under the finger,
///   opens the live round magnifier loupe, and captures the pointer so dragging
///   slides the caret smoothly.
/// - [`HandleStyle::Teardrop`]: selects the word under
///   the finger, activates selection handles, and captures so continuing to drag
///   extends selection by word under the bar magnifier loupe.
pub(crate) fn handle_touch_long_press(
    cfg: &TouchSelectionConfig,
    e: &PointerEvent,
    handle_style: HandleStyle,
) -> EventResult {
    cfg.state.clear_pending_touch_tap();
    let len = cfg.state.with_field_ref(|f| f.text().len());
    let byte_idx = hit_text_offset(&cfg.state, &cfg.text_key, e.x, e.y, cfg.mask).unwrap_or(len);

    match handle_style {
        HandleStyle::Lollipop => {
            cfg.state.with_field(|f| f.set_cursor(byte_idx));
            if let Some(ref bump) = cfg.on_edit {
                bump();
            }
            cfg.state.set_touch_selection(TouchSelectionSnapshot {
                active: true,
                show_menu: false,
                drag: Some(TouchDragMode::Caret),
                drag_point: Some((e.x, e.y)),
                drag_y_offset: 0.0,
                word_anchor: None,
            });
            EventResult::ConsumeAndCapture
        }
        HandleStyle::Teardrop => {
            let (ws, we) = cfg
                .state
                .with_field_ref(|f| select_word_range(f.text(), byte_idx, cfg.password));
            if ws != we {
                cfg.state.adjust_selection(ws, we);
                if let Some(ref bump) = cfg.on_edit {
                    bump();
                }
                cfg.state.set_touch_selection(TouchSelectionSnapshot {
                    active: true,
                    show_menu: false,
                    drag: Some(TouchDragMode::WordDrag),
                    drag_point: Some((e.x, e.y)),
                    drag_y_offset: 0.0,
                    word_anchor: Some((ws, we)),
                });
                EventResult::ConsumeAndCapture
            } else {
                // Empty field: show insertion handle and Paste edit menu.
                cfg.state.with_field(|f| f.set_cursor(byte_idx));
                if let Some(ref bump) = cfg.on_edit {
                    bump();
                }
                cfg.state.set_touch_selection(TouchSelectionSnapshot {
                    active: true,
                    show_menu: true,
                    drag: None,
                    drag_point: None,
                    drag_y_offset: 0.0,
                    word_anchor: None,
                });
                EventResult::Consume
            }
        }
    }
}

/// Handles a touch `PointerEventKind::Move` on a text field.
///
/// Within-slop finger jitter during a normal tap is ignored; movement only
/// updates the caret or word selection when a long-press drag is active.
pub(crate) fn handle_touch_move(cfg: &TouchSelectionConfig, e: &PointerEvent) -> EventResult {
    let snap = cfg.state.touch_selection_signal().get_untracked();
    let Some(drag) = snap.drag else {
        return EventResult::Consume;
    };

    let len = cfg.state.with_field_ref(|f| f.text().len());
    let byte_idx = hit_text_offset(&cfg.state, &cfg.text_key, e.x, e.y, cfg.mask).unwrap_or(len);

    match drag {
        TouchDragMode::Caret => {
            cfg.state.with_field(|f| f.set_cursor(byte_idx));
            if let Some(ref bump) = cfg.on_edit {
                bump();
            }
            cfg.state.set_touch_selection(TouchSelectionSnapshot {
                drag_point: Some((e.x, e.y)),
                ..snap
            });
        }
        TouchDragMode::WordDrag => {
            let anchor_word = snap.word_anchor.unwrap_or((byte_idx, byte_idx));
            let (anchor, active) = cfg.state.with_field_ref(|f| {
                extend_word_drag(f.text(), anchor_word, byte_idx, cfg.password)
            });
            cfg.state.adjust_selection(anchor, active);
            if let Some(ref bump) = cfg.on_edit {
                bump();
            }
            cfg.state.set_touch_selection(TouchSelectionSnapshot {
                drag_point: Some((e.x, e.y)),
                ..snap
            });
        }
        TouchDragMode::StartHandle | TouchDragMode::EndHandle => {}
    }

    EventResult::Consume
}

/// Handles a touch `PointerEventKind::Up` (or `Cancel`) on a text field.
pub(crate) fn handle_touch_up(cfg: &TouchSelectionConfig) -> EventResult {
    let snap = cfg.state.touch_selection_signal().get_untracked();
    if snap.drag.is_some() {
        cfg.state.set_touch_selection(TouchSelectionSnapshot {
            active: true,
            show_menu: true,
            drag: None,
            drag_point: None,
            drag_y_offset: 0.0,
            word_anchor: None,
        });
    }
    EventResult::Release
}

// =============================================================================
// Pure geometry & placement functions
// =============================================================================

/// Computed placement for the floating magnifier loupe and its backdrop sample offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MagnifierPlacement {
    /// Loupe top-left X coordinate in logical window pixels.
    pub x: f32,
    /// Loupe top-left Y coordinate in logical window pixels.
    pub y: f32,
    /// Loupe width in logical pixels.
    pub width: f32,
    /// Loupe height in logical pixels.
    pub height: f32,
    /// Backdrop sample offset `[dx, dy]` from loupe center to `sample_point`.
    pub sample_offset: [f32; 2],
}

/// Computes clamped loupe bounds above `sample_point` and the exact backdrop
/// sample offset so the loupe always magnifies `sample_point` even when clamped
/// near a viewport edge.
pub(crate) fn magnifier_placement(
    sample_point: (f32, f32),
    theme: &MagnifierTheme,
    viewport: (f32, f32),
) -> MagnifierPlacement {
    let w = theme
        .width
        .min((viewport.0 - 2.0 * VIEWPORT_MARGIN).max(24.0));
    let h = theme
        .height
        .min((viewport.1 - 2.0 * VIEWPORT_MARGIN).max(24.0));
    let max_x = (viewport.0 - w - VIEWPORT_MARGIN).max(VIEWPORT_MARGIN);
    let max_y = (viewport.1 - h - VIEWPORT_MARGIN).max(VIEWPORT_MARGIN);

    let x = (sample_point.0 - w * 0.5).clamp(VIEWPORT_MARGIN, max_x);
    let desired_y = sample_point.1 - theme.vertical_offset - h * 0.5;
    let y = desired_y.clamp(VIEWPORT_MARGIN, max_y);

    let center_x = x + w * 0.5;
    let center_y = y + h * 0.5;
    let sample_offset = [sample_point.0 - center_x, sample_point.1 - center_y];

    MagnifierPlacement {
        x,
        y,
        width: w,
        height: h,
        sample_offset,
    }
}

/// Computes the touch hit-target bounding box for a selection handle, guaranteed
/// to be at least `theme.target_size.max(min_target)` in both dimensions.
pub(crate) fn handle_hit_box(
    edge_rect: Rect,
    kind: HandleKind,
    theme: &HandleTheme,
    min_target: f32,
    viewport: (f32, f32),
) -> Rect {
    let target = theme.target_size.max(min_target);
    let (cx, cy) = match (theme.style, kind) {
        (HandleStyle::Lollipop, HandleKind::Start) => {
            (edge_rect.x, edge_rect.y - theme.knob_size * 0.5)
        }
        (HandleStyle::Lollipop, HandleKind::End | HandleKind::Insertion) => (
            edge_rect.x,
            edge_rect.y + edge_rect.height + theme.knob_size * 0.5,
        ),
        (HandleStyle::Teardrop, HandleKind::Start) => (
            edge_rect.x - theme.knob_size * 0.45,
            edge_rect.y + edge_rect.height + theme.knob_size * 0.55,
        ),
        (HandleStyle::Teardrop, HandleKind::End) => (
            edge_rect.x + theme.knob_size * 0.45,
            edge_rect.y + edge_rect.height + theme.knob_size * 0.55,
        ),
        (HandleStyle::Teardrop, HandleKind::Insertion) => (
            edge_rect.x,
            edge_rect.y + edge_rect.height + theme.knob_size * 0.6,
        ),
    };

    let max_x = (viewport.0 - target).max(0.0);
    let max_y = (viewport.1 - target).max(0.0);
    let x = (cx - target * 0.5).clamp(0.0, max_x);
    let y = (cy - target * 0.5).clamp(0.0, max_y);
    Rect::new(x, y, target, target)
}

/// Computes the available edit-menu actions for the current selection state.
pub(crate) fn edit_menu_actions(
    has_selection: bool,
    text_len: usize,
    all_selected: bool,
    password: bool,
    has_clipboard: bool,
) -> Vec<EditMenuAction> {
    let mut actions = Vec::with_capacity(4);
    if has_selection && !password {
        actions.push(EditMenuAction::Cut);
        actions.push(EditMenuAction::Copy);
    }
    if has_clipboard {
        actions.push(EditMenuAction::Paste);
    }
    if text_len > 0 && !all_selected {
        actions.push(EditMenuAction::SelectAll);
    }
    actions
}

/// Estimates the floating edit toolbar dimensions and places it centered above
/// `anchor_rect`, flipping below if it would clip the top of the viewport.
pub(crate) fn edit_menu_placement(
    anchor_rect: Rect,
    menu_size: (f32, f32),
    viewport: (f32, f32),
    top_clearance: f32,
    bottom_clearance: f32,
) -> (f32, f32) {
    let (mw, mh) = menu_size;
    let max_x = (viewport.0 - mw - VIEWPORT_MARGIN).max(VIEWPORT_MARGIN);
    let max_y = (viewport.1 - mh - VIEWPORT_MARGIN).max(VIEWPORT_MARGIN);

    let anchor_cx = anchor_rect.x + anchor_rect.width * 0.5;
    let x = (anchor_cx - mw * 0.5).clamp(VIEWPORT_MARGIN, max_x);

    let above_y = anchor_rect.y - top_clearance - MENU_GAP - mh;
    let below_y = anchor_rect.y + anchor_rect.height + bottom_clearance + MENU_GAP;
    let y = if above_y >= VIEWPORT_MARGIN {
        above_y
    } else if below_y + mh <= viewport.1 - VIEWPORT_MARGIN {
        below_y
    } else {
        above_y.clamp(VIEWPORT_MARGIN, max_y)
    };

    (x, y)
}

// =============================================================================
// Overlay builders (compiled when `feature = "overlays"` is enabled)
// =============================================================================

/// Resolved theme tokens for touch selection handles, magnifier loupe, and edit toolbar.
#[derive(Debug, Clone)]
pub(crate) struct TouchChromeTheme {
    pub(crate) handles: HandleTheme,
    #[cfg_attr(not(feature = "overlays"), allow(dead_code))]
    pub(crate) magnifier: MagnifierTheme,
    #[cfg_attr(not(feature = "overlays"), allow(dead_code))]
    accent: Color,
    #[cfg_attr(not(feature = "overlays"), allow(dead_code))]
    surface: Color,
    #[cfg_attr(not(feature = "overlays"), allow(dead_code))]
    border: Color,
    #[cfg_attr(not(feature = "overlays"), allow(dead_code))]
    text: Color,
    #[cfg_attr(not(feature = "overlays"), allow(dead_code))]
    pressed_bg: Color,
    #[cfg_attr(not(feature = "overlays"), allow(dead_code))]
    divider: Color,
    #[cfg_attr(not(feature = "overlays"), allow(dead_code))]
    menu_radius: f32,
    #[cfg_attr(not(feature = "overlays"), allow(dead_code))]
    menu_border_width: f32,
    #[cfg_attr(not(feature = "overlays"), allow(dead_code))]
    menu_shadow: ShadowPreset,
    #[cfg_attr(not(feature = "overlays"), allow(dead_code))]
    magnifier_shadow: ShadowPreset,
    #[cfg_attr(not(feature = "overlays"), allow(dead_code))]
    min_target: f32,
    #[cfg_attr(not(feature = "overlays"), allow(dead_code))]
    font: TextMetrics,
    #[cfg_attr(not(feature = "overlays"), allow(dead_code))]
    background: Color,
}

impl TouchChromeTheme {
    pub(crate) fn from_theme(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        let handles = theme.selection_handles();
        let magnifier = theme.selection_magnifier();
        let popover = theme.popover_theme();
        let min_target = theme.density().min_target_size;
        let menu_radius = match theme.control_shape() {
            ControlShape::Pill => 999.0,
            ControlShape::Sharp => 2.0,
            ControlShape::Rounded { radius } | ControlShape::Squircle { radius } => {
                popover.corner_radius.max(radius).min(16.0)
            }
        };
        let is_dark = colors.background.luminance() < 0.5;
        let pressed_bg = if is_dark {
            Color::WHITE.with_alpha(0.18)
        } else {
            Color::BLACK.with_alpha(0.12)
        };

        Self {
            accent: handles.color.unwrap_or(colors.primary),
            surface: popover.background.unwrap_or(colors.surface_elevated),
            border: popover.border_color.unwrap_or(colors.border),
            text: colors.text,
            pressed_bg,
            divider: colors.border,
            menu_radius,
            menu_border_width: popover.border_width.max(1.0),
            menu_shadow: theme.shadow_preset(ShadowLevel::Md),
            magnifier_shadow: theme.shadow_preset(magnifier.shadow_level),
            handles,
            magnifier,
            min_target,
            font: theme.text_style(TextTier::Control),
            background: colors.background,
        }
    }
}

/// Builds the layout-neutral floating overlay carrier views (selection handles +
/// edit toolbar, plus live magnifier loupe) for an editable text widget.
#[cfg(feature = "overlays")]
pub(crate) fn build_touch_selection_overlays(
    field_key: &str,
    cfg: TouchSelectionConfig,
    chrome_theme: &TouchChromeTheme,
) -> Vec<View> {
    let handles_visible = cfg.state.touch_handles_visible();
    let magnifier_visible = cfg.state.touch_magnifier_visible();

    let handles_overlay = crate::overlay::Floating::new(&handles_visible)
        .key(format!("{field_key}::touch-selection"))
        .hit_test_content(true)
        .z_index(TOUCH_SELECTION_Z)
        .instant(true)
        .content({
            let cfg = cfg.clone();
            let chrome = chrome_theme.clone();
            let field_key = field_key.to_string();
            move || build_handles_and_menu_layer(&field_key, &cfg, &chrome)
        })
        .build();

    let magnifier_overlay = crate::overlay::Floating::new(&magnifier_visible)
        .key(format!("{field_key}::touch-magnifier"))
        .hit_test_content(false)
        .z_index(TOUCH_MAGNIFIER_Z)
        .instant(true)
        .content({
            let cfg = cfg;
            let chrome = chrome_theme.clone();
            let field_key = field_key.to_string();
            move || build_magnifier_layer(&field_key, &cfg, &chrome)
        })
        .build();

    vec![handles_overlay, magnifier_overlay]
}

/// No-op fallback when the `overlays` feature is disabled.
#[cfg(not(feature = "overlays"))]
pub(crate) fn build_touch_selection_overlays(
    _field_key: &str,
    _cfg: TouchSelectionConfig,
    _chrome_theme: &TouchChromeTheme,
) -> Vec<View> {
    Vec::new()
}

#[cfg(feature = "overlays")]
fn build_handles_and_menu_layer(
    field_key: &str,
    cfg: &TouchSelectionConfig,
    chrome: &TouchChromeTheme,
) -> View {
    let vp = crate::viewport().get();
    let viewport = (vp.width, vp.height);
    let snap = cfg.state.touch_selection_signal().get();
    let _rev = cfg.state.revision_signal().get();

    if !snap.active {
        return View::new().style(Style::new().pointer_events(false));
    }

    let (anchor, active) = cfg.state.selection();
    let has_selection = anchor != active;
    let lo = anchor.min(active);
    let hi = anchor.max(active);

    let mut children: Vec<View> = Vec::new();
    let mut menu_anchor: Option<Rect> = None;

    if has_selection {
        let start_rect = caret_rect_for_offset(&cfg.state, &cfg.text_key, lo, cfg.mask);
        let end_rect = caret_rect_for_offset(&cfg.state, &cfg.text_key, hi, cfg.mask);
        if let (Some(sr), Some(er)) = (start_rect, end_rect) {
            children.push(build_handle_view(
                &format!("{field_key}::handle-start"),
                sr,
                HandleKind::Start,
                cfg,
                chrome,
                viewport,
            ));
            children.push(build_handle_view(
                &format!("{field_key}::handle-end"),
                er,
                HandleKind::End,
                cfg,
                chrome,
                viewport,
            ));

            let min_x = sr.x.min(er.x);
            let min_y = sr.y.min(er.y);
            let max_x = (sr.x + sr.width).max(er.x + er.width);
            let max_y = (sr.y + sr.height).max(er.y + er.height);
            menu_anchor = Some(Rect::new(min_x, min_y, max_x - min_x, max_y - min_y));
        }
    } else if let Some(cr) = caret_rect_for_offset(&cfg.state, &cfg.text_key, active, cfg.mask) {
        if chrome.handles.style == HandleStyle::Teardrop {
            children.push(build_handle_view(
                &format!("{field_key}::handle-insertion"),
                cr,
                HandleKind::Insertion,
                cfg,
                chrome,
                viewport,
            ));
        }
        menu_anchor = Some(cr);
    }

    // Floating Cut / Copy / Paste / Select All toolbar (hidden while dragging).
    if snap.show_menu
        && snap.drag.is_none()
        && let Some(anchor_rect) = menu_anchor
        && let Some(menu_view) = build_edit_menu_view(field_key, anchor_rect, cfg, chrome, viewport)
    {
        children.push(menu_view);
    }

    View::new()
        .style(
            Style::new()
                .width(viewport.0)
                .height(viewport.1)
                .pointer_events(false),
        )
        .children(children)
}

#[cfg(feature = "overlays")]
fn build_handle_view(
    key: &str,
    edge_rect: Rect,
    kind: HandleKind,
    cfg: &TouchSelectionConfig,
    chrome: &TouchChromeTheme,
    viewport: (f32, f32),
) -> View {
    let hit = handle_hit_box(
        edge_rect,
        kind,
        &chrome.handles,
        chrome.min_target,
        viewport,
    );
    let knob = chrome.handles.knob_size;
    let stem_w = chrome.handles.stem_width;
    let color = chrome.accent;
    let border_w = chrome.handles.border_width;
    let border_col = chrome.handles.border_color.unwrap_or(chrome.background);

    let drag_mode = match kind {
        HandleKind::Start => TouchDragMode::StartHandle,
        HandleKind::End => TouchDragMode::EndHandle,
        HandleKind::Insertion => TouchDragMode::Caret,
    };
    let a11y_label = match kind {
        HandleKind::Start => "Selection start handle",
        HandleKind::End => "Selection end handle",
        HandleKind::Insertion => "Insertion handle",
    };

    // Position visual handle elements inside the hit box relative to hit.(x, y).
    let local_edge_x = edge_rect.x - hit.x;
    let local_edge_y = edge_rect.y - hit.y;
    let mut visual_children: Vec<View> = Vec::new();

    match chrome.handles.style {
        HandleStyle::Lollipop => {
            // Vertical stem running along the selection edge.
            let stem = View::new()
                .style(
                    Style::new()
                        .absolute()
                        .left(local_edge_x - stem_w * 0.5)
                        .top(local_edge_y)
                        .width(stem_w)
                        .height(edge_rect.height.max(1.0))
                        .background(color)
                        .corner_radius(Radius::Px(stem_w * 0.5))
                        .pointer_events(false),
                )
                .a11y_hidden(true);
            visual_children.push(stem);

            // Circular knob mounted on top (Start) or bottom (End / Insertion).
            let knob_y = match kind {
                HandleKind::Start => local_edge_y - knob,
                HandleKind::End | HandleKind::Insertion => local_edge_y + edge_rect.height,
            };
            let mut knob_style = Style::new()
                .absolute()
                .left(local_edge_x - knob * 0.5)
                .top(knob_y)
                .width(knob)
                .height(knob)
                .shape(Shape::Ellipse)
                .background(color)
                .pointer_events(false);
            if border_w > 0.0 {
                knob_style = knob_style.border(border_w, border_col);
            }
            visual_children.push(View::new().style(knob_style).a11y_hidden(true));
        }
        HandleStyle::Teardrop => {
            let r = knob * 0.5;
            let (drop_left, drop_top, radii, rotate_deg) = match kind {
                HandleKind::Start => (
                    local_edge_x - knob,
                    local_edge_y + edge_rect.height,
                    [Radius::Px(r), Radius::Px(0.0), Radius::Px(r), Radius::Px(r)],
                    0.0,
                ),
                HandleKind::End => (
                    local_edge_x,
                    local_edge_y + edge_rect.height,
                    [Radius::Px(0.0), Radius::Px(r), Radius::Px(r), Radius::Px(r)],
                    0.0,
                ),
                HandleKind::Insertion => (
                    local_edge_x - r,
                    local_edge_y + edge_rect.height + r * 0.25,
                    [Radius::Px(0.0), Radius::Px(r), Radius::Px(r), Radius::Px(r)],
                    45.0,
                ),
            };
            let mut drop_style = Style::new()
                .absolute()
                .left(drop_left)
                .top(drop_top)
                .width(knob)
                .height(knob)
                .corner_radii(radii)
                .background(color)
                .pointer_events(false);
            if rotate_deg != 0.0 {
                drop_style = drop_style.rotate_degrees(rotate_deg);
            }
            if border_w > 0.0 {
                drop_style = drop_style.border(border_w, border_col);
            }
            visual_children.push(View::new().style(drop_style).a11y_hidden(true));
        }
    }

    // Capture the exact vertical offset between the text line center and the
    // initial finger grab point so dragging moves 1:1 across wrapped/multi-line
    // rows without jumping on press or drifting when the handle rebuilds.
    let line_center_y = edge_rect.y + edge_rect.height * 0.5;

    View::new()
        .key(key.to_string())
        .role(Role::Slider)
        .label(a11y_label)
        .style(
            Style::new()
                .absolute()
                .left(hit.x)
                .top(hit.y)
                .width(hit.width)
                .height(hit.height),
        )
        .children(visual_children)
        .on_pointer_down({
            let state = cfg.state.clone();
            move |e: &PointerEvent| {
                state.clear_pending_touch_tap();
                state.set_touch_selection(TouchSelectionSnapshot {
                    active: true,
                    show_menu: false,
                    drag: Some(drag_mode),
                    drag_point: Some((edge_rect.x, line_center_y)),
                    drag_y_offset: line_center_y - e.y,
                    word_anchor: None,
                });
                EventResult::ConsumeAndCapture
            }
        })
        .on_pointer_move({
            let cfg = cfg.clone();
            move |e: &PointerEvent| {
                let snap = cfg.state.touch_selection_signal().get_untracked();
                let Some(active_drag) = snap.drag else {
                    return EventResult::Consume;
                };
                let sample_y = e.y + snap.drag_y_offset;
                let len = cfg.state.with_field_ref(|f| f.text().len());
                let byte_idx = hit_text_offset(&cfg.state, &cfg.text_key, e.x, sample_y, cfg.mask)
                    .unwrap_or(len);

                let next_drag = match active_drag {
                    TouchDragMode::Caret => {
                        cfg.state.with_field(|f| f.set_cursor(byte_idx));
                        TouchDragMode::Caret
                    }
                    TouchDragMode::StartHandle | TouchDragMode::EndHandle => {
                        let current = cfg.state.selection();
                        let (new_anchor, new_active, next_mode) =
                            update_handle_selection(current, active_drag, byte_idx);
                        cfg.state.adjust_selection(new_anchor, new_active);
                        next_mode
                    }
                    other => other,
                };
                if let Some(ref bump) = cfg.on_edit {
                    bump();
                }

                let sample_pt =
                    caret_rect_for_offset(&cfg.state, &cfg.text_key, byte_idx, cfg.mask)
                        .map(|r| (r.x, r.y + r.height * 0.5))
                        .unwrap_or((e.x, sample_y));
                cfg.state.set_touch_selection(TouchSelectionSnapshot {
                    active: true,
                    show_menu: false,
                    drag: Some(next_drag),
                    drag_point: Some(sample_pt),
                    drag_y_offset: snap.drag_y_offset,
                    word_anchor: None,
                });
                EventResult::Consume
            }
        })
        .on_pointer_up({
            let state = cfg.state.clone();
            move |_: &PointerEvent| {
                state.set_touch_selection(TouchSelectionSnapshot {
                    active: true,
                    show_menu: true,
                    drag: None,
                    drag_point: None,
                    drag_y_offset: 0.0,
                    word_anchor: None,
                });
                EventResult::Release
            }
        })
}

#[cfg(feature = "overlays")]
fn build_edit_menu_view(
    field_key: &str,
    anchor_rect: Rect,
    cfg: &TouchSelectionConfig,
    chrome: &TouchChromeTheme,
    viewport: (f32, f32),
) -> Option<View> {
    let (anchor, active) = cfg.state.selection();
    let has_selection = anchor != active;
    let text_len = cfg.state.with_field_ref(|f| f.text().len());
    let all_selected = text_len > 0 && anchor.min(active) == 0 && anchor.max(active) == text_len;
    let actions = edit_menu_actions(
        has_selection,
        text_len,
        all_selected,
        cfg.password,
        clipboard_has_text(),
    );
    if actions.is_empty() {
        return None;
    }

    let btn_height = chrome.min_target.max(36.0);
    let btn_pad_h = 14.0;
    let estimated_w: f32 = actions
        .iter()
        .map(|a| a.label().len() as f32 * chrome.font.size * 0.62 + btn_pad_h * 2.0)
        .sum::<f32>()
        + (actions.len().saturating_sub(1) as f32);

    let (top_clear, bottom_clear) = match chrome.handles.style {
        HandleStyle::Lollipop => (
            chrome.handles.knob_size + 4.0,
            chrome.handles.knob_size + 4.0,
        ),
        HandleStyle::Teardrop => (12.0, chrome.handles.knob_size + 6.0),
    };
    let (mx, my) = edit_menu_placement(
        anchor_rect,
        (estimated_w, btn_height),
        viewport,
        top_clear,
        bottom_clear,
    );

    let mut row_children: Vec<View> = Vec::with_capacity(actions.len() * 2);
    for (idx, action) in actions.iter().copied().enumerate() {
        if idx > 0 {
            row_children.push(
                View::new()
                    .style(
                        Style::new()
                            .width(1.0)
                            .height(btn_height * 0.55)
                            .background(chrome.divider)
                            .pointer_events(false),
                    )
                    .a11y_hidden(true),
            );
        }

        let label_view = View::new()
            .text(action.label())
            .typography(chrome.font)
            .style(Style::new().text_color(chrome.text).pointer_events(false))
            .a11y_hidden(true);

        // Touch-only chrome: omit `hover_style` so synthetic touch moves never
        // leave a sticky hover tint on a button when the bar reappears, and
        // execute on `on_click` (after `handle_pointer_up` clears `pressed`)
        // so dismissing the overlay never strands `pressed` in InteractionContext.
        let btn = View::new()
            .key(format!("{field_key}::edit-menu-{}", action.key_suffix()))
            .role(Role::Button)
            .label(action.label())
            .style(
                Style::new()
                    .row()
                    .align(AlignItems::Center)
                    .justify(JustifyContent::Center)
                    .min_height(btn_height)
                    .min_width(chrome.min_target)
                    .padding_edges(
                        Space::Px(0.0),
                        Space::Px(btn_pad_h),
                        Space::Px(0.0),
                        Space::Px(btn_pad_h),
                    ),
            )
            .pressed_style(StyleOverride::new().background(chrome.pressed_bg))
            .child(label_view)
            .on_click({
                let cfg = cfg.clone();
                move || {
                    let dismiss = apply_menu_action(&cfg, action);
                    if dismiss {
                        cfg.state.dismiss_touch_selection();
                    }
                }
            });
        row_children.push(btn);
    }

    let mut bar_style = Style::new()
        .absolute()
        .left(mx)
        .top(my)
        .row()
        .align(AlignItems::Center)
        .gap(Space::Px(0.0))
        .background(chrome.surface)
        .border(chrome.menu_border_width, chrome.border)
        .corner_radius(Radius::Px(chrome.menu_radius))
        .overflow(lumina::Overflow::Hidden);
    if chrome.menu_shadow.softness > 0.0 {
        bar_style = bar_style.shadow(
            chrome.menu_shadow.softness,
            chrome.menu_shadow.color,
            chrome.menu_shadow.offset,
        );
    }

    Some(
        View::new()
            .key(format!("{field_key}::edit-menu"))
            .role(Role::Toolbar)
            .label("Text editing actions")
            .style(bar_style)
            .children(row_children),
    )
}

#[cfg(feature = "overlays")]
fn build_magnifier_layer(
    field_key: &str,
    cfg: &TouchSelectionConfig,
    chrome: &TouchChromeTheme,
) -> View {
    let vp = crate::viewport().get();
    let viewport = (vp.width, vp.height);
    let snap = cfg.state.touch_selection_signal().get();
    let _rev = cfg.state.revision_signal().get();

    let Some(sample_point) = snap.drag_point else {
        return View::new().style(Style::new().pointer_events(false));
    };

    let placement = magnifier_placement(sample_point, &chrome.magnifier, viewport);
    let border_color = chrome.magnifier.border_color.unwrap_or(chrome.border);

    let mut material = Material::magnifier(chrome.magnifier.zoom, placement.sample_offset);
    if chrome.magnifier.border_width > 0.0 {
        material = material.border(chrome.magnifier.border_width, border_color);
    }
    if chrome.magnifier_shadow.softness > 0.0 {
        material = material.shadow(
            chrome.magnifier_shadow.softness,
            chrome.magnifier_shadow.color,
            chrome.magnifier_shadow.offset,
        );
    }

    let mut loupe_style = Style::new()
        .absolute()
        .left(placement.x)
        .top(placement.y)
        .width(placement.width)
        .height(placement.height)
        .with_material(material)
        .pointer_events(false);

    loupe_style = match chrome.magnifier.style {
        MagnifierStyle::Round => loupe_style.shape(Shape::Ellipse),
        MagnifierStyle::Bar => {
            loupe_style.corner_radius(Radius::Px(chrome.magnifier.corner_radius))
        }
    };

    let loupe = View::new()
        .key(format!("{field_key}::magnifier-loupe"))
        .style(loupe_style)
        .a11y_hidden(true);

    View::new()
        .style(
            Style::new()
                .width(viewport.0)
                .height(viewport.1)
                .pointer_events(false),
        )
        .a11y_hidden(true)
        .child(loupe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handle_hit_box_always_meets_minimum_target_size() {
        let edge = Rect::new(100.0, 50.0, 1.0, 20.0);
        let vp = (800.0, 600.0);
        for theme in [HandleTheme::lollipop(), HandleTheme::teardrop()] {
            for kind in [HandleKind::Start, HandleKind::End, HandleKind::Insertion] {
                let hit = handle_hit_box(edge, kind, &theme, 48.0, vp);
                assert!(
                    hit.width >= 48.0 && hit.height >= 48.0,
                    "handle hit box {hit:?} below 48px floor"
                );
                assert!(hit.x >= 0.0 && hit.y >= 0.0);
                assert!(hit.x + hit.width <= vp.0 && hit.y + hit.height <= vp.1);
            }
        }
    }

    #[test]
    fn teardrop_start_and_end_handles_separate_horizontally() {
        let edge = Rect::new(120.0, 80.0, 1.0, 20.0);
        let theme = HandleTheme::teardrop();
        let start = handle_hit_box(edge, HandleKind::Start, &theme, 24.0, (800.0, 600.0));
        let end = handle_hit_box(edge, HandleKind::End, &theme, 24.0, (800.0, 600.0));
        assert!(
            start.x < end.x,
            "start teardrop ({}) should sit left of end teardrop ({})",
            start.x,
            end.x
        );
    }

    #[test]
    fn lollipop_start_sits_above_and_end_below() {
        let edge = Rect::new(120.0, 80.0, 1.0, 20.0);
        let theme = HandleTheme::lollipop();
        let start = handle_hit_box(edge, HandleKind::Start, &theme, 24.0, (800.0, 600.0));
        let end = handle_hit_box(edge, HandleKind::End, &theme, 24.0, (800.0, 600.0));
        assert!(start.y < end.y);
    }

    #[test]
    fn magnifier_placement_clamps_and_keeps_exact_sample_offset() {
        let theme = MagnifierTheme::round();
        // Sample point near left-top edge where loupe must clamp.
        let sample = (12.0, 30.0);
        let p = magnifier_placement(sample, &theme, (400.0, 300.0));
        assert!(p.x >= VIEWPORT_MARGIN);
        assert!(p.y >= VIEWPORT_MARGIN);
        let center_x = p.x + p.width * 0.5;
        let center_y = p.y + p.height * 0.5;
        assert!((center_x + p.sample_offset[0] - sample.0).abs() < 1e-4);
        assert!((center_y + p.sample_offset[1] - sample.1).abs() < 1e-4);
    }

    #[test]
    fn edit_menu_flips_below_when_near_top_edge() {
        let anchor_top = Rect::new(100.0, 12.0, 80.0, 20.0);
        let (_, y_flipped) =
            edit_menu_placement(anchor_top, (180.0, 40.0), (400.0, 300.0), 8.0, 18.0);
        assert!(
            y_flipped > anchor_top.y + anchor_top.height,
            "menu near top edge should flip below anchor: y={y_flipped}"
        );

        let anchor_mid = Rect::new(100.0, 160.0, 80.0, 20.0);
        let (_, y_above) =
            edit_menu_placement(anchor_mid, (180.0, 40.0), (400.0, 300.0), 8.0, 18.0);
        assert!(
            y_above + 40.0 < anchor_mid.y,
            "menu with headroom should sit above anchor: y={y_above}"
        );
    }

    #[test]
    fn edit_menu_actions_respect_password_and_selection_state() {
        // Password field with selection: never exposes Cut or Copy.
        let pw = edit_menu_actions(true, 8, false, true, true);
        assert_eq!(pw, vec![EditMenuAction::Paste, EditMenuAction::SelectAll]);

        // Normal field with partial selection and clipboard content.
        let sel = edit_menu_actions(true, 10, false, false, true);
        assert_eq!(
            sel,
            vec![
                EditMenuAction::Cut,
                EditMenuAction::Copy,
                EditMenuAction::Paste,
                EditMenuAction::SelectAll,
            ]
        );

        // Full selection hides Select All.
        let all = edit_menu_actions(true, 10, true, false, false);
        assert_eq!(all, vec![EditMenuAction::Cut, EditMenuAction::Copy]);

        // Empty field with clipboard offers Paste only.
        let empty = edit_menu_actions(false, 0, false, false, true);
        assert_eq!(empty, vec![EditMenuAction::Paste]);
    }

    #[test]
    fn handle_drag_crossover_flips_cleanly() {
        // Dragging start handle past end flips to EndHandle anchored at old end.
        let (a, b, mode) = update_handle_selection((2, 6), TouchDragMode::StartHandle, 9);
        assert_eq!((a, b, mode), (6, 9, TouchDragMode::EndHandle));

        // Dragging end handle before start flips to StartHandle anchored at old start.
        let (a, b, mode) = update_handle_selection((4, 8), TouchDragMode::EndHandle, 1);
        assert_eq!((a, b, mode), (4, 1, TouchDragMode::StartHandle));
    }

    #[test]
    fn word_drag_extends_forward_and_backward() {
        let text = "hello world again";
        let anchor = select_word_range(text, 7, false); // "world" = (6, 11)
        assert_eq!(anchor, (6, 11));

        // Dragging forward into "again" extends from 6..17
        assert_eq!(extend_word_drag(text, anchor, 14, false), (6, 17));
        // Dragging backward into "hello" anchors at 11 and moves active to 0
        assert_eq!(extend_word_drag(text, anchor, 2, false), (11, 0));
        // Password field always selects full range
        assert_eq!(select_word_range(text, 7, true), (0, text.len()));
    }

    #[test]
    fn menu_actions_copy_cut_paste_and_numeric_filter() {
        let state = TextFieldState::new("hello 123");
        state.adjust_selection(0, 5);
        let cfg = TouchSelectionConfig {
            state: state.clone(),
            text_key: "t".to_string(),
            mask: None,
            password: false,
            numeric_filter: false,
            on_change: None,
            on_edit: None,
        };
        assert!(apply_menu_action(&cfg, EditMenuAction::Copy));
        assert_eq!(read_clipboard().as_deref(), Some("hello"));

        assert!(apply_menu_action(&cfg, EditMenuAction::Cut));
        assert_eq!(state.get_untracked(), " 123");

        // Select All keeps menu open (returns false).
        assert!(!apply_menu_action(&cfg, EditMenuAction::SelectAll));
        assert_eq!(state.selection(), (0, 4));

        // Numeric filter strips non-numeric characters on Paste.
        write_clipboard("abc-42.5xyz");
        let num_state = TextFieldState::new("");
        let num_cfg = TouchSelectionConfig {
            state: num_state.clone(),
            text_key: "n".to_string(),
            mask: None,
            password: false,
            numeric_filter: true,
            on_change: None,
            on_edit: None,
        };
        assert!(apply_menu_action(&num_cfg, EditMenuAction::Paste));
        assert_eq!(num_state.get_untracked(), "-42.5");
    }
}
