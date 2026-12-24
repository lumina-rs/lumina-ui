//! Multi-select token/chip combobox widget ([`MultiCombobox`]).
//!
//! Shares [`ComboboxOption`](super::ComboboxOption),
//! [`ComboboxFilter`](super::ComboboxFilter), fuzzy/contains/prefix matching,
//! and the anchored non-blocking popup renderer with single-select
//! [`Combobox`](super::Combobox), while rendering selected items as inline
//! removable chips inside the input field (with optional `+N` overflow collapse
//! or multi-line chip wrapping).

use std::cell::RefCell;
use std::rc::Rc;

use lumina::a11y::HasPopup;
use lumina::{
    AlignItems, CursorStyle, EventResult, Key, KeyEvent, Overflow, PointerEvent, Radius, Role,
    Signal, Space, Style, TextOverflow, View,
};

use crate::overlay::{Alignment, OverlayRegistration, PopoverRegistration, PopoverSurface};
use crate::theme::{ControlSize, StyledText, Theme, ThemeContext, current_control_size};
use crate::widgets::claim_scoped_key;
use crate::widgets::icon::icon;
use crate::widgets::scroll_controller::ScrollController;
use crate::widgets::text_input::{InlineTokensLayout, TextFieldState, text_input};
use crate::widgets::validation::{ValidationResult, validation_message_drawer};

use super::popup::{
    ComboboxThemeData, PopupBuildSpec, PopupRuntime, build_popup, option_row_height,
};
use super::{
    ComboboxFilter, ComboboxOption, DEFAULT_COMBOBOX_WIDTH, DEFAULT_MAX_DROPDOWN_HEIGHT,
    HighlightTarget, filter_options, navigable_targets,
};

/// An item selected in a [`MultiCombobox`]: either an index into the supplied
/// options slice or a free-form custom entry (when `allow_custom(true)`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MultiComboboxEntry {
    /// Option at `index` in the supplied options slice.
    Option(usize),
    /// Custom value entered when `allow_custom(true)` is enabled.
    Custom(String),
}

/// How selected chips are laid out inside a [`MultiCombobox`] field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum MultiComboboxChipMode {
    /// Single-line field; chips beyond `max_visible_chips` (or that would
    /// exceed the available inline width budget) collapse into a `+N` counter
    /// badge.
    #[default]
    SingleLineOverflow,
    /// Multi-line field that expands vertically as selected chips wrap across
    /// rows.
    Wrap,
}

/// Internal deduplication tracker preventing repeated text-change syncs and
/// re-resolving initial string values once options arrive.
#[derive(Default)]
struct MultiSyncTracker {
    pending_initial_values: Option<Vec<String>>,
    last_input_text: Option<String>,
}

/// Reactive state for a [`MultiCombobox`] widget.
///
/// Tracks the ordered selection of options/custom entries, resolved string
/// values, popup visibility, keyboard highlight, and live filter query.
/// Cheap to clone (`Rc`-backed signals).
#[derive(Clone)]
pub struct MultiComboboxState {
    pub(crate) entries: Signal<Vec<MultiComboboxEntry>>,
    pub(crate) values: Signal<Vec<String>>,
    pub(crate) open: Signal<bool>,
    pub(crate) highlighted: Signal<Option<HighlightTarget>>,
    pub(crate) input: TextFieldState,
    pub(crate) popup_scroll: ScrollController,
    sync_tracker: Rc<RefCell<MultiSyncTracker>>,
}

impl MultiComboboxState {
    /// Creates a new multi-select combobox state with the given initial option
    /// indices (deduplicated while preserving order).
    pub fn new(initial: impl IntoIterator<Item = usize>) -> Self {
        let mut entries = Vec::new();
        for idx in initial {
            let entry = MultiComboboxEntry::Option(idx);
            if !entries.contains(&entry) {
                entries.push(entry);
            }
        }
        Self {
            entries: Signal::new(entries),
            values: Signal::new(Vec::new()),
            open: Signal::new(false),
            highlighted: Signal::new(None),
            input: TextFieldState::new(""),
            popup_scroll: ScrollController::new(DEFAULT_MAX_DROPDOWN_HEIGHT, 0.0),
            sync_tracker: Rc::new(RefCell::new(MultiSyncTracker::default())),
        }
    }

    /// Creates a new multi-select combobox state initialized from canonical
    /// values or labels.
    ///
    /// On first build against an option list, each string matching an option's
    /// canonical value or label binds to [`MultiComboboxEntry::Option`]; any
    /// remaining strings stay as [`MultiComboboxEntry::Custom`].
    pub fn with_values(values: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let mut raw = Vec::new();
        for v in values {
            let s = v.into();
            if !s.is_empty() && !raw.contains(&s) {
                raw.push(s);
            }
        }
        let entries = raw
            .iter()
            .cloned()
            .map(MultiComboboxEntry::Custom)
            .collect();
        Self {
            entries: Signal::new(entries),
            values: Signal::new(raw.clone()),
            open: Signal::new(false),
            highlighted: Signal::new(None),
            input: TextFieldState::new(""),
            popup_scroll: ScrollController::new(DEFAULT_MAX_DROPDOWN_HEIGHT, 0.0),
            sync_tracker: Rc::new(RefCell::new(MultiSyncTracker {
                pending_initial_values: Some(raw),
                last_input_text: None,
            })),
        }
    }

    /// Returns the selected option indices in selection order (reactive).
    pub fn selected(&self) -> Vec<usize> {
        self.entries
            .get()
            .into_iter()
            .filter_map(|e| match e {
                MultiComboboxEntry::Option(i) => Some(i),
                MultiComboboxEntry::Custom(_) => None,
            })
            .collect()
    }

    /// Returns the selected option indices without registering a reactive
    /// dependency.
    pub fn selected_untracked(&self) -> Vec<usize> {
        self.entries
            .get_untracked()
            .into_iter()
            .filter_map(|e| match e {
                MultiComboboxEntry::Option(i) => Some(i),
                MultiComboboxEntry::Custom(_) => None,
            })
            .collect()
    }

    /// Returns all selected entries (both options and custom tags) in order
    /// (reactive).
    pub fn entries(&self) -> Vec<MultiComboboxEntry> {
        self.entries.get()
    }

    /// Returns the canonical selected values in order (reactive).
    pub fn values(&self) -> Vec<String> {
        self.values.get()
    }

    /// Returns the canonical selected values without tracking.
    pub fn values_untracked(&self) -> Vec<String> {
        self.values.get_untracked()
    }

    /// Returns whether option `index` is currently selected (reactive).
    pub fn contains_option(&self, index: usize) -> bool {
        self.entries
            .get()
            .contains(&MultiComboboxEntry::Option(index))
    }

    /// Returns whether zero items are selected (reactive).
    pub fn is_empty(&self) -> bool {
        self.entries.get().is_empty()
    }

    /// Returns the number of selected items (reactive).
    pub fn len(&self) -> usize {
        self.entries.get().len()
    }

    /// Returns the live filter query text (reactive).
    pub fn query(&self) -> String {
        self.input.get()
    }

    /// Returns the live filter query text without tracking.
    pub fn query_untracked(&self) -> String {
        self.input.get_untracked()
    }

    /// Returns whether the option popup is currently open (reactive).
    pub fn is_open(&self) -> bool {
        self.open.get()
    }

    /// Opens or closes the option popup programmatically.
    pub fn set_open(&self, open: bool) {
        self.open.set(open);
        if !open {
            self.highlighted.set(None);
        }
    }

    /// Closes the option popup and clears the keyboard highlight.
    pub fn close(&self) {
        self.set_open(false);
    }

    /// Replaces the selected option indices programmatically.
    pub fn set_selected(&self, indices: impl IntoIterator<Item = usize>) {
        let mut next = Vec::new();
        for idx in indices {
            let entry = MultiComboboxEntry::Option(idx);
            if !next.contains(&entry) {
                next.push(entry);
            }
        }
        self.sync_tracker.borrow_mut().pending_initial_values = None;
        self.entries.set(next);
    }

    /// Replaces the selection from canonical values/labels programmatically.
    pub fn set_values(&self, values: impl IntoIterator<Item = impl Into<String>>) {
        let mut raw = Vec::new();
        for v in values {
            let s = v.into();
            if !s.is_empty() && !raw.contains(&s) {
                raw.push(s);
            }
        }
        let entries = raw
            .iter()
            .cloned()
            .map(MultiComboboxEntry::Custom)
            .collect();
        self.sync_tracker.borrow_mut().pending_initial_values = Some(raw.clone());
        self.entries.set(entries);
        self.values.set(raw);
    }

    /// Toggles option `index` in the selection.
    pub fn toggle_option(&self, index: usize) {
        let mut next = self.entries.get_untracked();
        let target = MultiComboboxEntry::Option(index);
        if let Some(pos) = next.iter().position(|e| e == &target) {
            next.remove(pos);
        } else {
            next.push(target);
        }
        self.sync_tracker.borrow_mut().pending_initial_values = None;
        self.entries.set(next);
    }

    /// Removes option `index` if present.
    pub fn remove_option(&self, index: usize) {
        let mut next = self.entries.get_untracked();
        let target = MultiComboboxEntry::Option(index);
        if let Some(pos) = next.iter().position(|e| e == &target) {
            next.remove(pos);
            self.sync_tracker.borrow_mut().pending_initial_values = None;
            self.entries.set(next);
        }
    }

    /// Removes the chip at display position `position` if in bounds.
    pub fn remove_at(&self, position: usize) -> bool {
        let mut next = self.entries.get_untracked();
        if position < next.len() {
            next.remove(position);
            self.sync_tracker.borrow_mut().pending_initial_values = None;
            self.entries.set(next);
            true
        } else {
            false
        }
    }

    /// Removes the last selected chip, returning `true` if one was removed.
    pub fn remove_last(&self) -> bool {
        let mut next = self.entries.get_untracked();
        if next.pop().is_some() {
            self.sync_tracker.borrow_mut().pending_initial_values = None;
            self.entries.set(next);
            true
        } else {
            false
        }
    }

    /// Clears all selected entries and the live query text.
    pub fn clear(&self) {
        self.sync_tracker.borrow_mut().pending_initial_values = None;
        self.entries.set(Vec::new());
        self.values.set(Vec::new());
        self.set_input_text_silently("");
    }

    fn set_input_text_silently(&self, text: &str) {
        self.sync_tracker.borrow_mut().last_input_text = Some(text.to_string());
        if self.input.get_untracked() != text {
            self.input.set(text);
        }
    }

    /// Resolves any pending string-initialized values against `options` and
    /// keeps `self.values` synchronized with `self.entries`.
    fn sync_with_options(&self, options: &[ComboboxOption]) {
        let pending = self.sync_tracker.borrow_mut().pending_initial_values.take();
        if let Some(raw_values) = pending {
            let mut resolved = Vec::with_capacity(raw_values.len());
            for raw in raw_values {
                if let Some((idx, _)) = options
                    .iter()
                    .enumerate()
                    .find(|(_, o)| o.value_str() == raw || o.label == raw)
                {
                    let entry = MultiComboboxEntry::Option(idx);
                    if !resolved.contains(&entry) {
                        resolved.push(entry);
                    }
                } else {
                    let entry = MultiComboboxEntry::Custom(raw);
                    if !resolved.contains(&entry) {
                        resolved.push(entry);
                    }
                }
            }
            if self.entries.get_untracked() != resolved {
                self.entries.set(resolved);
            }
        }

        let current_entries = self.entries.get_untracked();
        let resolved_vals = resolve_entry_values(&current_entries, options);
        if self.values.get_untracked() != resolved_vals {
            self.values.set(resolved_vals);
        }
    }
}

impl Default for MultiComboboxState {
    fn default() -> Self {
        Self::new(std::iter::empty())
    }
}

fn resolve_entry_values(entries: &[MultiComboboxEntry], options: &[ComboboxOption]) -> Vec<String> {
    entries
        .iter()
        .filter_map(|e| match e {
            MultiComboboxEntry::Option(idx) => options.get(*idx).map(|o| o.value_str().to_string()),
            MultiComboboxEntry::Custom(s) => Some(s.clone()),
        })
        .collect()
}

fn resolve_entry_label(entry: &MultiComboboxEntry, options: &[ComboboxOption]) -> Option<String> {
    match entry {
        MultiComboboxEntry::Option(idx) => options.get(*idx).map(|o| o.label.clone()),
        MultiComboboxEntry::Custom(s) => Some(s.clone()),
    }
}

fn collect_selected_indices(entries: &[MultiComboboxEntry]) -> Vec<usize> {
    entries
        .iter()
        .filter_map(|e| match e {
            MultiComboboxEntry::Option(i) => Some(*i),
            MultiComboboxEntry::Custom(_) => None,
        })
        .collect()
}

/// Builder for a searchable multi-select token/chip combobox widget.
///
/// Created via [`multi_combobox`] (string labels) or [`multi_combobox_items`]
/// (rich [`ComboboxOption`] items).
pub struct MultiCombobox {
    options: Vec<ComboboxOption>,
    state: MultiComboboxState,
    key: Option<String>,
    label: Option<String>,
    placeholder: String,
    empty_message: String,
    filter: ComboboxFilter,
    highlight_matches: bool,
    allow_custom: bool,
    clearable: bool,
    open_on_focus: bool,
    close_on_select: bool,
    chip_mode: MultiComboboxChipMode,
    max_visible_chips: Option<usize>,
    width: Option<f32>,
    max_height: f32,
    placement: Alignment,
    size: Option<ControlSize>,
    disabled: bool,
    validation: ValidationResult,
    explicit_theme: Option<[ComboboxThemeData; 3]>,
    on_change: Option<Rc<dyn Fn(&[usize], &[String])>>,
    on_query_change: Option<Rc<dyn Fn(&str)>>,
    on_blur: Option<Rc<dyn Fn()>>,
}

impl MultiCombobox {
    /// Creates a new multi-select combobox bound to `state`.
    pub fn new(options: Vec<ComboboxOption>, state: &MultiComboboxState) -> Self {
        Self {
            options,
            state: state.clone(),
            key: None,
            label: None,
            placeholder: {
                #[cfg(feature = "i18n")]
                {
                    crate::i18n::try_t("lumina-combobox-search-placeholder")
                        .unwrap_or_else(|| "Search\u{2026}".to_string())
                }
                #[cfg(not(feature = "i18n"))]
                {
                    "Search\u{2026}".to_string()
                }
            },
            empty_message: {
                #[cfg(feature = "i18n")]
                {
                    crate::i18n::try_t("lumina-combobox-empty")
                        .unwrap_or_else(|| "No matching options".to_string())
                }
                #[cfg(not(feature = "i18n"))]
                {
                    "No matching options".to_string()
                }
            },
            filter: ComboboxFilter::default(),
            highlight_matches: true,
            allow_custom: false,
            clearable: true,
            open_on_focus: false,
            close_on_select: false,
            chip_mode: MultiComboboxChipMode::default(),
            max_visible_chips: None,
            width: None,
            max_height: DEFAULT_MAX_DROPDOWN_HEIGHT,
            placement: Alignment::BottomStart,
            size: None,
            disabled: false,
            validation: ValidationResult::Valid,
            explicit_theme: None,
            on_change: None,
            on_query_change: None,
            on_blur: None,
        }
    }

    /// Sets an explicit key for overlay identity and focus preservation.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the accessible label for screen readers.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets the placeholder text shown when no chips are selected and the
    /// query is empty.
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Sets the message shown inside the popup when no options match.
    pub fn empty_message(mut self, message: impl Into<String>) -> Self {
        self.empty_message = message.into();
        self
    }

    /// Sets the built-in filtering strategy (default: [`ComboboxFilter::Fuzzy`]).
    pub fn filter(mut self, filter: ComboboxFilter) -> Self {
        self.filter = filter;
        self
    }

    /// Enables or disables bold/accent match highlighting in option labels
    /// (default: `true`).
    pub fn highlight_matches(mut self, highlight: bool) -> Self {
        self.highlight_matches = highlight;
        self
    }

    /// Allows adding free-form custom chips not present in the option list
    /// (default: `false`).
    pub fn allow_custom(mut self, allow: bool) -> Self {
        self.allow_custom = allow;
        self
    }

    /// Shows an inline `×` clear-all button beside the chevron whenever at
    /// least one item is selected (default: `true`).
    pub fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }

    /// Automatically opens the popup when the input receives focus
    /// (default: `false`).
    pub fn open_on_focus(mut self, open: bool) -> Self {
        self.open_on_focus = open;
        self
    }

    /// Closes the popup after each selection toggle (default: `false` so
    /// multiple items can be picked in one pass).
    pub fn close_on_select(mut self, close: bool) -> Self {
        self.close_on_select = close;
        self
    }

    /// Controls whether chips stay on one line with `+N` overflow collapse or
    /// wrap across multiple rows (default: [`MultiComboboxChipMode::SingleLineOverflow`]).
    pub fn chip_mode(mut self, mode: MultiComboboxChipMode) -> Self {
        self.chip_mode = mode;
        self
    }

    /// Caps the maximum number of chips shown before collapsing the remainder
    /// into a `+N` counter badge (only applies in
    /// [`MultiComboboxChipMode::SingleLineOverflow`]). When `None` (default),
    /// chips collapse automatically based on the field's width budget.
    pub fn max_visible_chips(mut self, max: Option<usize>) -> Self {
        self.max_visible_chips = max;
        self
    }

    /// Sets the combobox width in logical pixels (default: 220px scaled).
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Sets the maximum popup height in logical pixels before scrolling
    /// (default: 260px).
    pub fn max_height(mut self, max_height: f32) -> Self {
        self.max_height = max_height;
        self
    }

    /// Sets the preferred popup placement (default: [`Alignment::BottomStart`]).
    pub fn placement(mut self, placement: Alignment) -> Self {
        self.placement = placement;
        self
    }

    /// Overrides the ambient [`ControlSize`] for this combobox.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = Some(size);
        self
    }

    /// Disables editing, chip removal, and opening the popup.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets a form validation result (border tint + message drawer beneath the
    /// field).
    pub fn validation(mut self, result: ValidationResult) -> Self {
        self.validation = result;
        self
    }

    /// Applies an explicit theme instead of the ambient [`ThemeContext`].
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.explicit_theme = Some([
            ComboboxThemeData::from_theme(theme, ControlSize::Small),
            ComboboxThemeData::from_theme(theme, ControlSize::Regular),
            ComboboxThemeData::from_theme(theme, ControlSize::Large),
        ]);
        self
    }

    /// Called whenever the selection changes (option toggled, custom tag
    /// added, chip removed, Backspace pop, or clear-all).
    pub fn on_change<F: Fn(&[usize], &[String]) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Called whenever the user edits the filter query text.
    pub fn on_query_change<F: Fn(&str) + 'static>(mut self, f: F) -> Self {
        self.on_query_change = Some(Rc::new(f));
        self
    }

    /// Called when the input loses focus.
    pub fn on_blur<F: Fn() + 'static>(mut self, f: F) -> Self {
        self.on_blur = Some(Rc::new(f));
        self
    }

    /// Builds the multi-select combobox into a [`View`].
    pub fn build(self) -> View {
        let control_size = self.size.unwrap_or_else(current_control_size);
        let explicit_theme = self.explicit_theme.is_some();
        let td = match self.explicit_theme {
            Some(snaps) => match control_size {
                ControlSize::Small => snaps[0].clone(),
                ControlSize::Regular => snaps[1].clone(),
                ControlSize::Large => snaps[2].clone(),
            },
            None => {
                let theme = ThemeContext::current_theme();
                ComboboxThemeData::from_theme(&*theme, control_size)
            }
        };

        let base_key = self.key.unwrap_or_else(|| {
            claim_scoped_key(
                &format!("multi-combobox-{:?}", self.state.entries.id()),
                None,
            )
        });

        let options: Rc<[ComboboxOption]> = Rc::from(self.options);
        self.state.sync_with_options(&options);

        let open = self.state.open.get();
        let current_entries = self.state.entries.get();
        let is_disabled = self.disabled;
        let width = self
            .width
            .unwrap_or_else(|| (DEFAULT_COMBOBOX_WIDTH * td.density).round());
        let max_height = (self.max_height * td.density).round();

        // --- Shared mutation closures ---
        let notify_change: Rc<dyn Fn(&[MultiComboboxEntry])> = {
            let state = self.state.clone();
            let options = Rc::clone(&options);
            let on_change = self.on_change.clone();
            Rc::new(move |entries: &[MultiComboboxEntry]| {
                let vals = resolve_entry_values(entries, &options);
                state.values.set(vals.clone());
                if let Some(ref cb) = on_change {
                    let indices = collect_selected_indices(entries);
                    cb(&indices, &vals);
                }
            })
        };

        let toggle_option: Rc<dyn Fn(usize)> = {
            let state = self.state.clone();
            let options = Rc::clone(&options);
            let notify = Rc::clone(&notify_change);
            let close_on_select = self.close_on_select;
            Rc::new(move |idx: usize| {
                let Some(opt) = options.get(idx) else {
                    return;
                };
                if opt.disabled {
                    return;
                }
                let mut next = state.entries.get_untracked();
                let target = MultiComboboxEntry::Option(idx);
                let added = if let Some(pos) = next.iter().position(|e| e == &target) {
                    next.remove(pos);
                    false
                } else {
                    next.push(target);
                    true
                };
                state.sync_tracker.borrow_mut().pending_initial_values = None;
                state.entries.set(next.clone());
                state.set_input_text_silently("");
                if close_on_select {
                    state.close();
                } else {
                    state.highlighted.set(Some(HighlightTarget::Option(idx)));
                }
                notify(&next);
                if added && let Some(ref on_sel) = opt.on_select {
                    on_sel();
                }
            })
        };

        let add_custom: Rc<dyn Fn(String)> = {
            let state = self.state.clone();
            let options = Rc::clone(&options);
            let notify = Rc::clone(&notify_change);
            let close_on_select = self.close_on_select;
            Rc::new(move |raw: String| {
                let trimmed = raw.trim();
                if trimmed.is_empty() {
                    return;
                }
                // Bind to an existing enabled option if exact label match.
                if let Some((idx, _)) = options
                    .iter()
                    .enumerate()
                    .find(|(_, o)| !o.disabled && o.label.eq_ignore_ascii_case(trimmed))
                {
                    let mut next = state.entries.get_untracked();
                    let target = MultiComboboxEntry::Option(idx);
                    if !next.contains(&target) {
                        next.push(target);
                        state.entries.set(next.clone());
                        notify(&next);
                    }
                    state.set_input_text_silently("");
                    if close_on_select {
                        state.close();
                    }
                    return;
                }

                let mut next = state.entries.get_untracked();
                let entry = MultiComboboxEntry::Custom(trimmed.to_string());
                if !next.contains(&entry) {
                    next.push(entry);
                    state.sync_tracker.borrow_mut().pending_initial_values = None;
                    state.entries.set(next.clone());
                    notify(&next);
                }
                state.set_input_text_silently("");
                if close_on_select {
                    state.close();
                } else {
                    state.highlighted.set(first_enabled_highlight(&options));
                }
            })
        };

        let remove_at_pos: Rc<dyn Fn(usize)> = {
            let state = self.state.clone();
            let notify = Rc::clone(&notify_change);
            Rc::new(move |pos: usize| {
                let mut next = state.entries.get_untracked();
                if pos < next.len() {
                    next.remove(pos);
                    state.sync_tracker.borrow_mut().pending_initial_values = None;
                    state.entries.set(next.clone());
                    notify(&next);
                }
            })
        };

        let remove_last: Rc<dyn Fn()> = {
            let state = self.state.clone();
            let notify = Rc::clone(&notify_change);
            Rc::new(move || {
                let mut next = state.entries.get_untracked();
                if next.pop().is_some() {
                    state.sync_tracker.borrow_mut().pending_initial_values = None;
                    state.entries.set(next.clone());
                    notify(&next);
                }
            })
        };

        let clear_all: Rc<dyn Fn()> = {
            let state = self.state.clone();
            let notify = Rc::clone(&notify_change);
            Rc::new(move || {
                state.sync_tracker.borrow_mut().pending_initial_values = None;
                state.entries.set(Vec::new());
                state.set_input_text_silently("");
                notify(&[]);
            })
        };

        // --- Build inline chips layout ---
        let chip_labels: Vec<(usize, String)> = current_entries
            .iter()
            .enumerate()
            .filter_map(|(pos, entry)| {
                resolve_entry_label(entry, &options).map(|label| (pos, label))
            })
            .collect();

        let show_clear = self.clearable && !is_disabled && !chip_labels.is_empty();
        let tokens_layout = if chip_labels.is_empty() {
            None
        } else {
            let chrome_w = compute_field_chrome_width(&td, show_clear);
            let avail_w = (width - chrome_w).max(60.0);
            Some(build_inline_chips_layout(
                &base_key,
                &chip_labels,
                self.chip_mode,
                self.max_visible_chips,
                avail_w,
                is_disabled,
                &td,
                Some(Rc::clone(&remove_at_pos)),
            ))
        };

        // --- TextInput trigger ---
        let chevron_icon = if open {
            td.icons.chevron_up
        } else {
            td.icons.chevron_down
        };
        let input_key = format!("{base_key}-input");
        let placeholder = if chip_labels.is_empty() {
            self.placeholder.as_str()
        } else {
            ""
        };

        let mut field = text_input(&self.state.input)
            .key(input_key)
            .placeholder(placeholder)
            .size(control_size)
            .disabled(is_disabled)
            .validation(self.validation.clone())
            .suppress_validation_drawer(true)
            .consume_vertical_arrows(false)
            .trailing_icon_focusable(false)
            .trailing_icon(chevron_icon)
            .theme_data(td.input_theme.clone());

        if let Some(layout) = tokens_layout {
            field = field.inline_tokens(layout);
        }

        if show_clear {
            let clear_cb = Rc::clone(&clear_all);
            field = field.clear_button("Clear all selections", td.icons.close, move || clear_cb());
        }

        if !is_disabled {
            // Backspace on empty query removes the last chip.
            let pop_cb = Rc::clone(&remove_last);
            field = field.on_backspace_empty(move || pop_cb());

            // Live query editing opens popup and resets highlight to first match.
            let state_change = self.state.clone();
            let options_change = Rc::clone(&options);
            let filter_change = self.filter;
            let allow_custom_change = self.allow_custom;
            let on_query_change = self.on_query_change.clone();
            field = field.on_change(move |text| {
                {
                    let mut tracker = state_change.sync_tracker.borrow_mut();
                    if tracker.last_input_text.as_deref() == Some(text) {
                        return;
                    }
                    tracker.last_input_text = Some(text.to_string());
                }
                if !state_change.open.get_untracked() {
                    state_change.open.set(true);
                }
                let entries = filter_options(&options_change, text, filter_change);
                let first =
                    first_navigable_target(&entries, &options_change, text, allow_custom_change);
                state_change.highlighted.set(first);
                let mut sc = state_change.popup_scroll.clone();
                sc.scroll_to(0.0, false);
                if let Some(ref cb) = on_query_change {
                    cb(text);
                }
            });

            // Enter toggles highlighted option or creates custom chip.
            let state_submit = self.state.clone();
            let options_submit = Rc::clone(&options);
            let filter_submit = self.filter;
            let allow_custom_submit = self.allow_custom;
            let toggle_submit = Rc::clone(&toggle_option);
            let custom_submit = Rc::clone(&add_custom);
            field = field.on_submit(move |raw| {
                let trimmed = raw.trim();
                if !state_submit.open.get_untracked() {
                    if allow_custom_submit && !trimmed.is_empty() {
                        custom_submit(trimmed.to_string());
                    } else {
                        open_multi_popup(&state_submit, &options_submit);
                    }
                    return;
                }

                let entries = filter_options(&options_submit, raw, filter_submit);
                match state_submit.highlighted.get_untracked() {
                    Some(HighlightTarget::Option(idx))
                        if entries.iter().any(|e| e.index == idx)
                            && options_submit.get(idx).is_some_and(|o| !o.disabled) =>
                    {
                        toggle_submit(idx);
                    }
                    Some(HighlightTarget::CreateCustom)
                        if allow_custom_submit && !trimmed.is_empty() =>
                    {
                        custom_submit(trimmed.to_string());
                    }
                    _ => {
                        if let Some(first) = entries
                            .iter()
                            .find(|e| options_submit.get(e.index).is_some_and(|o| !o.disabled))
                        {
                            toggle_submit(first.index);
                        } else if allow_custom_submit && !trimmed.is_empty() {
                            custom_submit(trimmed.to_string());
                        } else {
                            state_submit.close();
                        }
                    }
                }
            });

            // Blur closes popup and clears any uncommitted query text.
            let state_blur = self.state.clone();
            let on_blur = self.on_blur.clone();
            field = field.on_blur(move || {
                if state_blur.open.get_untracked() {
                    state_blur.close();
                }
                if !state_blur.input.get_untracked().is_empty() {
                    state_blur.set_input_text_silently("");
                }
                if let Some(ref cb) = on_blur {
                    cb();
                }
            });

            // Trailing chevron toggles the popup cleanly.
            let state_toggle = self.state.clone();
            let options_toggle = Rc::clone(&options);
            let toggle_label = if open {
                "Close options"
            } else {
                "Open options"
            };
            field = field.on_trailing_icon(toggle_label, move || {
                if state_toggle.open.get_untracked() {
                    state_toggle.close();
                } else {
                    open_multi_popup(&state_toggle, &options_toggle);
                }
            });
        }

        let a11y_label = self
            .label
            .clone()
            .or_else(|| (!self.placeholder.is_empty()).then(|| self.placeholder.clone()))
            .unwrap_or_else(|| "Multi-select combobox".to_string());

        let mut input_view = field
            .build()
            .role(Role::ComboBox)
            .label(&a11y_label)
            .a11y_expanded(open)
            .a11y_has_popup(HasPopup::Listbox)
            .with_style(|s| s.width_percent(100.0));

        if !chip_labels.is_empty() && self.state.input.get_untracked().is_empty() {
            let summary: Vec<&str> = chip_labels.iter().map(|(_, s)| s.as_str()).collect();
            input_view = input_view.a11y_value(summary.join(", "));
        }

        if !is_disabled && self.open_on_focus {
            let state_focus = self.state.clone();
            let options_focus = Rc::clone(&options);
            input_view = input_view.on_focus(move || {
                if !state_focus.open.get_untracked() {
                    open_multi_popup(&state_focus, &options_focus);
                }
                EventResult::Propagate
            });
        }

        let mut anchor = View::new()
            .key(base_key.clone())
            .style(Style::new().column().width(width).flex_shrink(0.0))
            .child(input_view);

        if !is_disabled {
            let popup_spec = PopupBuildSpec {
                base_key: base_key.clone(),
                options: Rc::clone(&options),
                filter: self.filter,
                highlight_matches: self.highlight_matches,
                allow_custom: self.allow_custom,
                empty_message: self.empty_message.clone(),
                max_height,
                explicit_surface: explicit_theme,
                td: td.clone(),
                on_commit_option: Rc::clone(&toggle_option),
                on_commit_custom: Rc::clone(&add_custom),
            };
            let state_popup = self.state.clone();
            let popup_content: Rc<dyn Fn() -> View> = Rc::new(move || {
                let query = state_popup.input.get();
                let entries_snapshot = state_popup.entries.get();
                let highlighted = state_popup.highlighted.get();
                let rt = PopupRuntime {
                    query,
                    highlighted,
                    highlighted_signal: state_popup.highlighted.clone(),
                    popup_scroll: state_popup.popup_scroll.clone(),
                    is_selected: Rc::new(move |idx| {
                        entries_snapshot.contains(&MultiComboboxEntry::Option(idx))
                    }),
                    is_multi: true,
                };
                build_popup(&rt, &popup_spec)
            });

            let popover_surface = if explicit_theme {
                PopoverSurface::Bare
            } else {
                PopoverSurface::Themed
            };
            let registration = OverlayRegistration::Popover(PopoverRegistration {
                visible: self.state.open.clone(),
                content: popup_content,
                placement: self.placement,
                offset: 4.0,
                flip: true,
                dismiss_on_outside: false,
                dismiss_on_escape: true,
                trap_focus: false,
                blocks_pointer: false,
                match_anchor_width: true,
                surface: popover_surface,
                control_size,
                theme_scope: crate::theme::current_scoped_theme(),
            });

            let state_keys = self.state.clone();
            let options_keys = Rc::clone(&options);
            let filter_keys = self.filter;
            let allow_custom_keys = self.allow_custom;
            let td_keys = td.clone();

            anchor = anchor
                .user_data(registration)
                .on_key_down(move |event: &KeyEvent| {
                    let KeyEvent::Down { key, modifiers } = event else {
                        return EventResult::Propagate;
                    };
                    match *key {
                        Key::Down => {
                            if !state_keys.open.get_untracked() {
                                open_multi_popup(&state_keys, &options_keys);
                                ensure_multi_highlight_visible(
                                    &state_keys,
                                    &options_keys,
                                    filter_keys,
                                    allow_custom_keys,
                                    max_height,
                                    &td_keys,
                                );
                            } else {
                                step_multi_highlight(
                                    &state_keys,
                                    &options_keys,
                                    filter_keys,
                                    allow_custom_keys,
                                    1,
                                    max_height,
                                    &td_keys,
                                );
                            }
                            EventResult::Consume
                        }
                        Key::Up => {
                            if modifiers.alt && state_keys.open.get_untracked() {
                                state_keys.close();
                                state_keys.set_input_text_silently("");
                                return EventResult::Consume;
                            }
                            if !state_keys.open.get_untracked() {
                                open_multi_popup_from_end(&state_keys, &options_keys);
                                ensure_multi_highlight_visible(
                                    &state_keys,
                                    &options_keys,
                                    filter_keys,
                                    allow_custom_keys,
                                    max_height,
                                    &td_keys,
                                );
                            } else {
                                step_multi_highlight(
                                    &state_keys,
                                    &options_keys,
                                    filter_keys,
                                    allow_custom_keys,
                                    -1,
                                    max_height,
                                    &td_keys,
                                );
                            }
                            EventResult::Consume
                        }
                        Key::Escape if state_keys.open.get_untracked() => {
                            state_keys.close();
                            state_keys.set_input_text_silently("");
                            EventResult::Consume
                        }
                        Key::Home if state_keys.open.get_untracked() => {
                            jump_multi_highlight(
                                &state_keys,
                                &options_keys,
                                filter_keys,
                                allow_custom_keys,
                                true,
                                max_height,
                                &td_keys,
                            );
                            EventResult::Consume
                        }
                        Key::End if state_keys.open.get_untracked() => {
                            jump_multi_highlight(
                                &state_keys,
                                &options_keys,
                                filter_keys,
                                allow_custom_keys,
                                false,
                                max_height,
                                &td_keys,
                            );
                            EventResult::Consume
                        }
                        Key::PageDown if state_keys.open.get_untracked() => {
                            step_multi_highlight(
                                &state_keys,
                                &options_keys,
                                filter_keys,
                                allow_custom_keys,
                                5,
                                max_height,
                                &td_keys,
                            );
                            EventResult::Consume
                        }
                        Key::PageUp if state_keys.open.get_untracked() => {
                            step_multi_highlight(
                                &state_keys,
                                &options_keys,
                                filter_keys,
                                allow_custom_keys,
                                -5,
                                max_height,
                                &td_keys,
                            );
                            EventResult::Consume
                        }
                        _ => EventResult::Propagate,
                    }
                });
        }

        if self.validation.message().is_some() {
            let val_key =
                claim_scoped_key(&format!("__multi_combobox_validation_{base_key}"), None);
            let drawer = validation_message_drawer(
                &val_key,
                &self.validation,
                td.error,
                td.warning,
                td.error_font,
            );
            View::new()
                .style(
                    Style::new()
                        .column()
                        .width(width)
                        .flex_shrink(0.0)
                        .gap(Space::Px(0.0)),
                )
                .children(vec![anchor, drawer])
        } else {
            anchor
        }
    }
}

impl From<MultiCombobox> for View {
    fn from(cb: MultiCombobox) -> Self {
        cb.build()
    }
}

/// Creates a searchable multi-select combobox from string-like option labels.
pub fn multi_combobox<S: AsRef<str>>(options: &[S], state: &MultiComboboxState) -> MultiCombobox {
    let items = options
        .iter()
        .map(|s| ComboboxOption::new(s.as_ref()))
        .collect();
    MultiCombobox::new(items, state)
}

/// Creates a searchable multi-select combobox from rich [`ComboboxOption`] items.
pub fn multi_combobox_items(
    options: Vec<ComboboxOption>,
    state: &MultiComboboxState,
) -> MultiCombobox {
    MultiCombobox::new(options, state)
}

/// Renders a non-interactive static preview of a [`MultiCombobox`] showing
/// selected chips (with `+N` overflow collapse or wrapping) and a trailing
/// chevron.
///
/// Used by design surfaces such as `lumina-builder`'s canvas so the widget
/// matches its live appearance without owning interactive focus or overlays.
#[allow(clippy::too_many_arguments)]
pub fn multi_combobox_static<S: AsRef<str>>(
    selected_labels: &[S],
    placeholder: impl Into<String>,
    chip_mode: MultiComboboxChipMode,
    max_visible_chips: Option<usize>,
    clearable: bool,
    width: f32,
    theme: &dyn Theme,
) -> View {
    let control_size = current_control_size();
    let td = ComboboxThemeData::from_theme(theme, control_size);
    let placeholder_str = placeholder.into();
    let labels: Vec<(usize, String)> = selected_labels
        .iter()
        .enumerate()
        .map(|(i, s)| (i, s.as_ref().to_string()))
        .collect();

    let show_clear = clearable && !labels.is_empty();
    let chrome_w = compute_field_chrome_width(&td, show_clear);
    let avail_w = (width - chrome_w).max(60.0);

    let state = TextFieldState::new("");
    let mut field = text_input(&state)
        .placeholder(if labels.is_empty() {
            placeholder_str.as_str()
        } else {
            ""
        })
        .size(control_size)
        .disabled(false)
        .trailing_icon(td.icons.chevron_down)
        .theme_data(td.input_theme.clone());

    if !labels.is_empty() {
        let layout = build_inline_chips_layout(
            "static-multi-cb",
            &labels,
            chip_mode,
            max_visible_chips,
            avail_w,
            true,
            &td,
            None,
        );
        field = field.inline_tokens(layout);
    }

    if show_clear {
        field = field.clear_button("Clear all selections", td.icons.close, || {});
    }

    View::new()
        .style(
            Style::new()
                .column()
                .width(width)
                .flex_shrink(0.0)
                .pointer_events(false),
        )
        .child(field.build().with_style(|s| s.width_percent(100.0)))
}

// =============================================================================
// Chip rendering & overflow/wrap layout helpers
// =============================================================================

fn compute_field_chrome_width(td: &ComboboxThemeData, show_clear: bool) -> f32 {
    let pad_start = (td.field_pad_h * 0.5).max(5.0 * td.density).round();
    let pad_end = td.field_pad_h;
    let icon_gap = 6.0 * td.density;
    let chevron_w = td.item_font.size + icon_gap;
    let clear_w = if show_clear {
        (td.item_font.size + 4.0).round().max(18.0) + icon_gap
    } else {
        0.0
    };
    pad_start + pad_end + chevron_w + clear_w + 4.0
}

/// Estimates the logical width of a single chip so `SingleLineOverflow` (`+N`
/// collapse) and `Wrap` (row packing) stay deterministic across themes.
pub(crate) fn estimate_chip_width(label: &str, removable: bool, td: &ComboboxThemeData) -> f32 {
    let char_count = label.chars().count().min(22) as f32;
    let avg_char_w = td.chip_font.size * 0.58;
    let pad_h = (7.0 * td.density).round();
    let remove_w = if removable {
        (td.chip_font.size + 4.0).round()
    } else {
        0.0
    };
    let max_chip_w = (150.0 * td.density).round();
    (char_count * avg_char_w + pad_h * 2.0 + remove_w)
        .ceil()
        .clamp(28.0, max_chip_w)
}

fn estimate_overflow_badge_width(count: usize, td: &ComboboxThemeData) -> f32 {
    let digits = if count >= 100 {
        3.0
    } else if count >= 10 {
        2.0
    } else {
        1.0
    };
    let pad_h = (6.0 * td.density).round();
    ((digits + 1.0) * (td.chip_font.size * 0.62) + pad_h * 2.0).ceil()
}

#[allow(clippy::too_many_arguments)]
fn build_inline_chips_layout(
    base_key: &str,
    chips: &[(usize, String)],
    mode: MultiComboboxChipMode,
    max_visible_chips: Option<usize>,
    available_width: f32,
    disabled: bool,
    td: &ComboboxThemeData,
    on_remove: Option<Rc<dyn Fn(usize)>>,
) -> InlineTokensLayout {
    let removable = !disabled && on_remove.is_some();
    let gap = (4.0 * td.density).round().max(3.0);

    match mode {
        MultiComboboxChipMode::SingleLineOverflow => {
            let visible_count = compute_single_line_visible_count(
                chips,
                max_visible_chips,
                available_width,
                removable,
                gap,
                td,
            );
            let hidden_count = chips.len().saturating_sub(visible_count);
            let mut views = Vec::with_capacity(visible_count + usize::from(hidden_count > 0));
            for (pos, label) in chips.iter().take(visible_count) {
                views.push(build_chip_view(
                    base_key,
                    *pos,
                    label,
                    removable,
                    td,
                    on_remove.as_ref().map(Rc::clone),
                ));
            }
            if hidden_count > 0 {
                views.push(build_overflow_badge(base_key, hidden_count, td));
            }
            InlineTokensLayout::SingleLine(views)
        }
        MultiComboboxChipMode::Wrap => {
            let mut completed_rows: Vec<Vec<View>> = Vec::new();
            let mut current_row: Vec<View> = Vec::new();
            let mut row_w = 0.0_f32;

            for (pos, label) in chips {
                let chip_w = estimate_chip_width(label, removable, td);
                let needed = if current_row.is_empty() {
                    chip_w
                } else {
                    row_w + gap + chip_w
                };
                if !current_row.is_empty() && needed > available_width {
                    completed_rows.push(std::mem::take(&mut current_row));
                    row_w = 0.0;
                }
                current_row.push(build_chip_view(
                    base_key,
                    *pos,
                    label,
                    removable,
                    td,
                    on_remove.as_ref().map(Rc::clone),
                ));
                row_w = if row_w == 0.0 {
                    chip_w
                } else {
                    row_w + gap + chip_w
                };
            }

            // If less than ~44px remains for the inline cursor, start the
            // editable run cleanly on a fresh row below the chips.
            let min_cursor_space = (44.0 * td.density).round();
            if !current_row.is_empty() && available_width - row_w < min_cursor_space {
                completed_rows.push(std::mem::take(&mut current_row));
            }

            InlineTokensLayout::Wrapped {
                completed_rows,
                trailing_row: current_row,
            }
        }
    }
}

/// Computes how many chips fit on one line while leaving room for the `+N`
/// overflow badge (when `visible < chips.len()`) and the inline typing cursor.
pub(crate) fn compute_single_line_visible_count(
    chips: &[(usize, String)],
    max_visible_chips: Option<usize>,
    available_width: f32,
    removable: bool,
    gap: f32,
    td: &ComboboxThemeData,
) -> usize {
    if chips.is_empty() {
        return 0;
    }
    let hard_cap = max_visible_chips.unwrap_or(chips.len()).min(chips.len());
    if hard_cap == 0 {
        return 0;
    }

    let cursor_reserve = (20.0 * td.density).round();
    let budget = (available_width - cursor_reserve).max(40.0);

    // Try fitting as many chips as possible up to `hard_cap`, reserving space
    // for `+N` whenever `k < chips.len()`.
    let mut best = 1usize;
    let mut used = 0.0_f32;
    for (idx, (_, label)) in chips.iter().take(hard_cap).enumerate() {
        let chip_w = estimate_chip_width(label, removable, td);
        let next_used = if idx == 0 {
            chip_w
        } else {
            used + gap + chip_w
        };
        let remaining = chips.len() - (idx + 1);
        let badge_w = if remaining > 0 {
            gap + estimate_overflow_badge_width(remaining, td)
        } else {
            0.0
        };
        if next_used + badge_w <= budget {
            used = next_used;
            best = idx + 1;
        } else {
            break;
        }
    }
    best
}

fn build_chip_view(
    base_key: &str,
    pos: usize,
    label: &str,
    removable: bool,
    td: &ComboboxThemeData,
    on_remove: Option<Rc<dyn Fn(usize)>>,
) -> View {
    let pad_h = (7.0 * td.density).round();
    let max_chip_w = (150.0 * td.density).round();
    let mut chip_style = Style::new()
        .row()
        .align(AlignItems::Center)
        .height(td.chip_height)
        .max_width(max_chip_w)
        .flex_shrink(0.0)
        .padding_inline_start(Space::Px(pad_h))
        .padding_inline_end(Space::Px(if removable {
            (pad_h * 0.65).round().max(4.0)
        } else {
            pad_h
        }))
        .gap(Space::Px((3.0 * td.density).round()))
        .background(td.chip_bg)
        .corner_radius(Radius::Px(td.chip_radius));

    if td.chip_border_width > 0.0 {
        chip_style = chip_style.border(td.chip_border_width, td.chip_border);
    }

    let label_view = View::new()
        .text(label)
        .typography(td.chip_font)
        .text_color(td.chip_text)
        .text_overflow(TextOverflow::Ellipsis)
        .style(
            Style::new()
                .min_width(0.0)
                .overflow(Overflow::Hidden)
                .pointer_events(false),
        )
        .a11y_hidden(true);

    let mut children = vec![label_view];

    if removable && let Some(remove_cb) = on_remove {
        let btn_size = (td.chip_font.size + 2.0).round().max(13.0);
        let close_icon = icon(td.icons.close)
            .size((td.chip_font.size * 0.72).round().max(8.0))
            .color(td.chip_text.with_alpha(0.72))
            .build()
            .with_style(|s| s.pointer_events(false));
        let remove_btn = View::new()
            .key(format!("{base_key}-chip-remove-{pos}"))
            .style(
                Style::new()
                    .width(btn_size)
                    .height(btn_size)
                    .center()
                    .flex_shrink(0.0)
                    .corner_radius(Radius::Full)
                    .cursor(CursorStyle::Pointer),
            )
            .hover_style(lumina::StyleOverride::new().background(td.chip_text.with_alpha(0.14)))
            .child(close_icon)
            .focusable(false)
            .role(Role::Button)
            .label(format!("Remove {label}"))
            .on_pointer_down(|_e: &PointerEvent| EventResult::Consume)
            .on_click(move || remove_cb(pos));
        children.push(remove_btn);
    }

    View::new()
        .key(format!("{base_key}-chip-{pos}"))
        .style(chip_style)
        .children(children)
}

fn build_overflow_badge(base_key: &str, count: usize, td: &ComboboxThemeData) -> View {
    let pad_h = (6.0 * td.density).round();
    let mut style = Style::new()
        .row()
        .center()
        .height(td.chip_height)
        .flex_shrink(0.0)
        .padding_inline_start(Space::Px(pad_h))
        .padding_inline_end(Space::Px(pad_h))
        .background(td.chip_bg)
        .corner_radius(Radius::Px(td.chip_radius))
        .pointer_events(false);
    if td.chip_border_width > 0.0 {
        style = style.border(td.chip_border_width, td.chip_border);
    }

    View::new()
        .key(format!("{base_key}-overflow-badge"))
        .style(style)
        .child(
            View::new()
                .text(format!("+{count}"))
                .typography(td.chip_font)
                .text_color(td.chip_text)
                .style(Style::new().pointer_events(false))
                .a11y_hidden(true),
        )
}

// =============================================================================
// Popup navigation helpers
// =============================================================================

fn first_enabled_highlight(options: &[ComboboxOption]) -> Option<HighlightTarget> {
    options
        .iter()
        .enumerate()
        .find(|(_, o)| !o.disabled)
        .map(|(i, _)| HighlightTarget::Option(i))
}

fn first_navigable_target(
    entries: &[super::FilteredEntry],
    options: &[ComboboxOption],
    query: &str,
    allow_custom: bool,
) -> Option<HighlightTarget> {
    if let Some(first) = entries
        .iter()
        .find(|e| options.get(e.index).is_some_and(|o| !o.disabled))
    {
        return Some(HighlightTarget::Option(first.index));
    }
    let trimmed = query.trim();
    if allow_custom && !trimmed.is_empty() {
        Some(HighlightTarget::CreateCustom)
    } else {
        None
    }
}

fn open_multi_popup(state: &MultiComboboxState, options: &[ComboboxOption]) {
    let initial = first_enabled_highlight(options);
    state.highlighted.set(initial);
    state.open.set(true);
}

fn open_multi_popup_from_end(state: &MultiComboboxState, options: &[ComboboxOption]) {
    let initial = options
        .iter()
        .enumerate()
        .rev()
        .find(|(_, o)| !o.disabled)
        .map(|(i, _)| HighlightTarget::Option(i));
    state.highlighted.set(initial);
    state.open.set(true);
}

fn step_multi_highlight(
    state: &MultiComboboxState,
    options: &[ComboboxOption],
    filter: ComboboxFilter,
    allow_custom: bool,
    delta: isize,
    max_height: f32,
    td: &ComboboxThemeData,
) {
    let query = state.input.get_untracked();
    let targets = navigable_targets(options, &query, filter, allow_custom);
    if targets.is_empty() {
        state.highlighted.set(None);
        return;
    }
    let current = state.highlighted.get_untracked();
    let next_idx = match current.and_then(|c| targets.iter().position(|t| *t == c)) {
        Some(pos) => {
            let len = targets.len() as isize;
            if delta.abs() == 1 {
                (pos as isize + delta).rem_euclid(len) as usize
            } else {
                (pos as isize + delta).clamp(0, len - 1) as usize
            }
        }
        None => {
            if delta >= 0 {
                0
            } else {
                targets.len() - 1
            }
        }
    };
    state.highlighted.set(Some(targets[next_idx]));
    ensure_multi_highlight_visible(state, options, filter, allow_custom, max_height, td);
}

fn jump_multi_highlight(
    state: &MultiComboboxState,
    options: &[ComboboxOption],
    filter: ComboboxFilter,
    allow_custom: bool,
    to_start: bool,
    max_height: f32,
    td: &ComboboxThemeData,
) {
    let query = state.input.get_untracked();
    let targets = navigable_targets(options, &query, filter, allow_custom);
    let target = if to_start {
        targets.first().copied()
    } else {
        targets.last().copied()
    };
    state.highlighted.set(target);
    ensure_multi_highlight_visible(state, options, filter, allow_custom, max_height, td);
}

fn ensure_multi_highlight_visible(
    state: &MultiComboboxState,
    options: &[ComboboxOption],
    filter: ComboboxFilter,
    allow_custom: bool,
    max_height: f32,
    td: &ComboboxThemeData,
) {
    let Some(target) = state.highlighted.get_untracked() else {
        return;
    };
    let query = state.input.get_untracked();
    let entries = filter_options(options, &query, filter);
    let mut y = 0.0_f32;
    let mut target_span: Option<(f32, f32)> = None;

    for entry in &entries {
        if let Some(opt) = options.get(entry.index) {
            let h = option_row_height(opt, td);
            if target == HighlightTarget::Option(entry.index) {
                target_span = Some((y, y + h));
            }
            y += h;
        }
    }
    if target == HighlightTarget::CreateCustom && allow_custom {
        target_span = Some((y, y + td.item_height));
        y += td.item_height;
    }

    let viewport_h = max_height.max(td.item_height);
    if y <= viewport_h + 0.5 {
        return;
    }
    let Some((row_top, row_bottom)) = target_span else {
        return;
    };

    let mut sc = state.popup_scroll.clone();
    sc.set_viewport_height(viewport_h);
    sc.set_content_height(y);
    let current_offset = sc.offset();
    if row_top < current_offset {
        sc.scroll_to(row_top, false);
    } else if row_bottom > current_offset + viewport_h {
        sc.scroll_to((row_bottom - viewport_h).max(0.0), false);
    }
}
