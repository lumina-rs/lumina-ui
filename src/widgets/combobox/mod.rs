//! Searchable combobox / autocomplete widget combining a [`text_input`] with
//! an anchored, filterable option list [`Popover`](crate::overlay::Popover).
//!
//! Focus stays in the text input while the popup list is open so typing,
//! selection, paste, and IME composition filter options live while `Down` /
//! `Up` navigate the list, `Enter` commits the highlighted option (or custom
//! text when [`Combobox::allow_custom`] is enabled), and `Escape` closes the
//! popup and restores the committed selection.
//!
//! # Examples
//!
//! Simple string options:
//!
//! ```ignore
//! use lumina_ui::prelude::*;
//!
//! let state = ComboboxState::new(Some(0));
//! let view = combobox(&["Rust", "Go", "TypeScript", "Zig"], &state)
//!     .placeholder("Select language...")
//!     .on_change(|idx, value| {
//!         tracing::info!(?idx, value, "language selected");
//!     })
//!     .build();
//! ```
//!
//! Rich options with descriptions, keywords, and freeform custom entry:
//!
//! ```ignore
//! use lumina_ui::prelude::*;
//!
//! let state = ComboboxState::new(None);
//! let options = [
//!     combobox_option("United States")
//!         .value("US")
//!         .description("North America")
//!         .keywords(["USA", "America"]),
//!     combobox_option("Japan")
//!         .value("JP")
//!         .description("East Asia")
//!         .keywords(["Nippon", "Tokyo"]),
//! ];
//! let view = combobox_items(&options, &state)
//!     .placeholder("Search country...")
//!     .clearable(true)
//!     .build();
//! ```

mod multi;
mod popup;

pub use multi::{
    MultiCombobox, MultiComboboxChipMode, MultiComboboxEntry, MultiComboboxState, multi_combobox,
    multi_combobox_items, multi_combobox_static,
};

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use lumina::a11y::HasPopup;
use lumina::{EventResult, Key, KeyEvent, Role, Signal, Space, Style, View};

use crate::overlay::{Alignment, OverlayRegistration, PopoverRegistration, PopoverSurface};
use crate::theme::{ControlSize, Theme, ThemeContext, current_control_size};
use crate::widgets::claim_scoped_key;
use crate::widgets::icon::IconSource;
use crate::widgets::scroll_controller::ScrollController;
use crate::widgets::text_input::{TextFieldState, text_input};
use crate::widgets::validation::{ValidationResult, validation_message_drawer};

use popup::{ComboboxThemeData, PopupBuildSpec, PopupRuntime, build_popup, option_row_height};

/// Default logical width of a [`Combobox`] before `ControlSize` / `Density`
/// scaling.
pub(crate) const DEFAULT_COMBOBOX_WIDTH: f32 = 220.0;

/// Default maximum logical height of the scrollable option popup.
pub(crate) const DEFAULT_MAX_DROPDOWN_HEIGHT: f32 = 260.0;

/// Filtering strategy used by [`Combobox`] to match options against the live
/// input query.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ComboboxFilter {
    /// Case-insensitive fuzzy subsequence matching ranked by exactness,
    /// prefix, word-boundary, and consecutive character runs (default).
    #[default]
    Fuzzy,
    /// Case-insensitive substring matching preserving option declaration order.
    Contains,
    /// Case-insensitive prefix matching preserving option declaration order.
    StartsWith,
    /// No built-in filtering; every option is shown as supplied. Pair with
    /// [`Combobox::on_query_change`] for async or external search backends.
    None,
}

/// Which row in the combobox popup currently holds the keyboard/hover highlight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HighlightTarget {
    /// Option at its index in the original options slice.
    Option(usize),
    /// Trailing "Use `<query>`" custom-entry row when `allow_custom` is enabled.
    CreateCustom,
}

/// A single filtered option entry along with its match score and UTF-8 byte
/// highlight ranges on `option.label`.
#[derive(Debug, Clone)]
pub(crate) struct FilteredEntry {
    pub(crate) index: usize,
    pub(crate) score: i32,
    pub(crate) match_ranges: Vec<Range<usize>>,
}

/// A single option in a [`Combobox`].
///
/// Created via [`combobox_option`] or [`ComboboxOption::new`]. Supports
/// optional canonical values, secondary descriptions, leading icons, hidden
/// search keywords, disabled state, and per-option action callbacks.
#[derive(Clone)]
pub struct ComboboxOption {
    pub(crate) label: String,
    pub(crate) value: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) icon: Option<IconSource>,
    pub(crate) keywords: Vec<String>,
    pub(crate) disabled: bool,
    pub(crate) on_select: Option<Rc<dyn Fn()>>,
}

/// Creates a combobox option with the given display label.
pub fn combobox_option(label: impl Into<String>) -> ComboboxOption {
    ComboboxOption::new(label)
}

impl ComboboxOption {
    /// Creates a new combobox option with the given display label.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: None,
            description: None,
            icon: None,
            keywords: Vec::new(),
            disabled: false,
            on_select: None,
        }
    }

    /// Sets a canonical value distinct from the display label (e.g. `"US"` for
    /// `"United States"`).
    ///
    /// When omitted, [`ComboboxState::value`] and [`Combobox::on_change`]
    /// receive the option's display label.
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// Sets a secondary caption rendered beneath the option label.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Sets a leading icon displayed before the option label.
    pub fn icon(mut self, source: IconSource) -> Self {
        self.icon = Some(source);
        self
    }

    /// Adds extra search keywords matched against the query without appearing
    /// in the visible label.
    pub fn keywords<I, S>(mut self, keywords: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.keywords.extend(keywords.into_iter().map(Into::into));
        self
    }

    /// Marks this option as disabled (grayed out and skipped during keyboard
    /// navigation).
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets a callback fired when this specific option is selected, in
    /// addition to [`Combobox::on_change`].
    pub fn on_select(mut self, f: impl Fn() + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Returns the option's display label.
    pub fn label_str(&self) -> &str {
        &self.label
    }

    /// Returns the option's canonical value, falling back to its display label.
    pub fn value_str(&self) -> &str {
        self.value.as_deref().unwrap_or(&self.label)
    }
}

#[derive(Debug, Clone, Default)]
struct ComboboxSyncTracker {
    synced_once: bool,
    last_selected: Option<usize>,
    last_value: String,
    /// Snapshot of the last input text observed by `on_change` or written by
    /// combobox commits/syncs so non-mutating `TextInput::on_change` calls
    /// (Enter submit, arrow cursor moves) never re-enter filtering or re-open
    /// the popup.
    last_input_text: String,
}

/// Persistent reactive state for [`combobox`] and [`combobox_items`].
///
/// Bundles the selected option index, committed string value, live
/// [`TextFieldState`], popup open flag, active-filtering flag, highlighted row,
/// and popup scroll position so all survive reactive view rebuilds. Store on
/// app state or inside [`StateStore`](crate::StateStore) /
/// [`component_state`](crate::component_state).
#[derive(Clone)]
pub struct ComboboxState {
    pub(crate) selected: Signal<Option<usize>>,
    pub(crate) value: Signal<String>,
    pub(crate) input: TextFieldState,
    pub(crate) open: Signal<bool>,
    pub(crate) filtering: Signal<bool>,
    pub(crate) highlighted: Signal<Option<HighlightTarget>>,
    pub(crate) popup_scroll: ScrollController,
    sync_tracker: Rc<RefCell<ComboboxSyncTracker>>,
}

impl ComboboxState {
    /// Creates combobox state with an optional initial selected option index
    /// and a closed popup.
    pub fn new(initial: Option<usize>) -> Self {
        Self {
            selected: Signal::new(initial),
            value: Signal::new(String::new()),
            input: TextFieldState::new(""),
            open: Signal::new(false),
            filtering: Signal::new(false),
            highlighted: Signal::new(initial.map(HighlightTarget::Option)),
            popup_scroll: ScrollController::new(DEFAULT_MAX_DROPDOWN_HEIGHT, 0.0),
            sync_tracker: Rc::new(RefCell::new(ComboboxSyncTracker {
                synced_once: false,
                last_selected: initial,
                last_value: String::new(),
                last_input_text: String::new(),
            })),
        }
    }

    /// Creates combobox state seeded with an explicit string value (useful
    /// with [`Combobox::allow_custom`] or value-driven models).
    pub fn with_value(initial: impl Into<String>) -> Self {
        let initial_str = initial.into();
        Self {
            selected: Signal::new(None),
            value: Signal::new(initial_str.clone()),
            input: TextFieldState::new(initial_str.clone()),
            open: Signal::new(false),
            filtering: Signal::new(false),
            highlighted: Signal::new(None),
            popup_scroll: ScrollController::new(DEFAULT_MAX_DROPDOWN_HEIGHT, 0.0),
            sync_tracker: Rc::new(RefCell::new(ComboboxSyncTracker {
                synced_once: true,
                last_selected: None,
                last_value: initial_str.clone(),
                last_input_text: initial_str,
            })),
        }
    }

    /// Returns the currently selected option index, tracking this read
    /// reactively.
    pub fn selected(&self) -> Option<usize> {
        self.selected.get()
    }

    /// Returns the currently selected option index without reactive tracking.
    pub fn selected_untracked(&self) -> Option<usize> {
        self.selected.get_untracked()
    }

    /// Returns a clone of the reactive selected-index signal.
    pub fn selected_signal(&self) -> Signal<Option<usize>> {
        self.selected.clone()
    }

    /// Returns the committed value (selected option's value/label, custom
    /// text, or empty string), tracking this read reactively.
    pub fn value(&self) -> String {
        self.value.get()
    }

    /// Returns the committed value without reactive tracking.
    pub fn value_untracked(&self) -> String {
        self.value.get_untracked()
    }

    /// Returns a clone of the reactive committed-value signal.
    pub fn value_signal(&self) -> Signal<String> {
        self.value.clone()
    }

    /// Returns the live text currently inside the search input, tracking this
    /// read reactively.
    pub fn query(&self) -> String {
        self.input.get()
    }

    /// Returns the live search input text without reactive tracking.
    pub fn query_untracked(&self) -> String {
        self.input.get_untracked()
    }

    /// Returns a reference to the underlying [`TextFieldState`].
    pub fn text_state(&self) -> &TextFieldState {
        &self.input
    }

    /// Returns a clone of the reactive popup-open signal.
    pub fn open_signal(&self) -> Signal<bool> {
        self.open.clone()
    }

    /// Returns whether the option popup is currently open, tracking this read
    /// reactively.
    pub fn is_open(&self) -> bool {
        self.open.get()
    }

    /// Sets whether the option popup is open.
    ///
    /// Opening programmatically resets active filtering so all options remain
    /// browseable until the user types.
    pub fn set_open(&self, open: bool) {
        self.filtering.set(false);
        self.open.set(open);
    }

    /// Closes the option popup.
    pub fn close(&self) {
        self.filtering.set(false);
        self.open.set(false);
    }

    /// Sets the selected option index, scheduling input-text synchronization
    /// on the next build.
    pub fn set_selected(&self, index: Option<usize>) {
        self.selected.set(index);
        self.highlighted.set(index.map(HighlightTarget::Option));
        self.filtering.set(false);
        let mut tracker = self.sync_tracker.borrow_mut();
        tracker.synced_once = false;
        tracker.last_selected = index;
    }

    /// Synchronizes the selected option index with an external model, doing
    /// nothing if the stored selection already equals `index`.
    pub fn sync_selected(&self, index: Option<usize>) {
        if self.selected.get_untracked() == index {
            return;
        }
        self.set_selected(index);
    }

    /// Sets an explicit committed value (clearing any indexed selection).
    pub fn set_value(&self, value: impl Into<String>) {
        let val = value.into();
        self.selected.set(None);
        self.value.set(val.clone());
        self.input.sync(&val);
        self.filtering.set(false);
        let mut tracker = self.sync_tracker.borrow_mut();
        tracker.synced_once = true;
        tracker.last_selected = None;
        tracker.last_value = val.clone();
        tracker.last_input_text = val;
    }

    /// Synchronizes an explicit committed value with an external model, doing
    /// nothing when the stored value already matches.
    pub fn sync_value(&self, value: &str) {
        if self.value.get_untracked() == value {
            return;
        }
        self.set_value(value);
    }

    /// Clears the current selection, value, and input text.
    pub fn clear(&self) {
        self.selected.set(None);
        self.value.set(String::new());
        self.input.sync("");
        self.filtering.set(false);
        self.highlighted.set(None);
        self.open.set(false);
        let mut tracker = self.sync_tracker.borrow_mut();
        tracker.synced_once = true;
        tracker.last_selected = None;
        tracker.last_value.clear();
        tracker.last_input_text.clear();
    }

    fn record_synced(&self, selected: Option<usize>, value: &str, input_text: &str) {
        let mut tracker = self.sync_tracker.borrow_mut();
        tracker.synced_once = true;
        tracker.last_selected = selected;
        tracker.last_value.clear();
        tracker.last_value.push_str(value);
        tracker.last_input_text.clear();
        tracker.last_input_text.push_str(input_text);
    }

    fn record_input_text(&self, input_text: &str) {
        let mut tracker = self.sync_tracker.borrow_mut();
        tracker.last_input_text.clear();
        tracker.last_input_text.push_str(input_text);
    }

    fn input_text_changed(&self, raw: &str) -> bool {
        let mut tracker = self.sync_tracker.borrow_mut();
        if tracker.last_input_text == raw {
            return false;
        }
        tracker.last_input_text.clear();
        tracker.last_input_text.push_str(raw);
        true
    }
}

/// Creates a searchable combobox from string slice labels bound to persistent
/// [`ComboboxState`].
pub fn combobox(options: &[&str], state: &ComboboxState) -> Combobox {
    let items: Vec<ComboboxOption> = options.iter().map(|s| ComboboxOption::new(*s)).collect();
    Combobox::new(items, state.clone(), false)
}

/// Creates a searchable combobox from rich [`ComboboxOption`] items bound to
/// persistent [`ComboboxState`].
pub fn combobox_items(options: &[ComboboxOption], state: &ComboboxState) -> Combobox {
    Combobox::new(options.to_vec(), state.clone(), false)
}

/// Creates a non-interactive static combobox preview showing the selected
/// option (for thumbnails, visual tests, and canvas previews).
pub fn combobox_static(options: &[&str], selected: Option<usize>) -> Combobox {
    let items: Vec<ComboboxOption> = options.iter().map(|s| ComboboxOption::new(*s)).collect();
    let state = ComboboxState::new(selected);
    if let Some(opt) = selected.and_then(|i| items.get(i)) {
        state.input.sync(&opt.label);
        state.value.set(opt.value_str().to_string());
        state.record_synced(selected, opt.value_str(), &opt.label);
    }
    Combobox::new(items, state, true)
}

/// Builder for a searchable [`combobox`] / [`combobox_items`] widget.
pub struct Combobox {
    options: Vec<ComboboxOption>,
    state: ComboboxState,
    static_mode: bool,
    key: Option<String>,
    placeholder: String,
    label: Option<String>,
    width: Option<f32>,
    max_dropdown_height: Option<f32>,
    size: Option<ControlSize>,
    theme_data: Option<[ComboboxThemeData; 3]>,
    filter: ComboboxFilter,
    highlight_matches: bool,
    allow_custom: bool,
    clearable: bool,
    open_on_focus: bool,
    empty_message: String,
    placement: Alignment,
    disabled: bool,
    validation: ValidationResult,
    on_change: Option<Rc<dyn Fn(Option<usize>, &str)>>,
    on_query_change: Option<Rc<dyn Fn(&str)>>,
    on_blur: Option<Rc<dyn Fn()>>,
}

impl Combobox {
    fn new(options: Vec<ComboboxOption>, state: ComboboxState, static_mode: bool) -> Self {
        Self {
            options,
            state,
            static_mode,
            key: None,
            placeholder: String::new(),
            label: None,
            width: None,
            max_dropdown_height: None,
            size: None,
            theme_data: None,
            filter: ComboboxFilter::Fuzzy,
            highlight_matches: true,
            allow_custom: false,
            clearable: false,
            open_on_focus: false,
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
            placement: Alignment::BottomStart,
            disabled: false,
            validation: ValidationResult::Valid,
            on_change: None,
            on_query_change: None,
            on_blur: None,
        }
    }

    /// Sets a stable key for this combobox (used to scope input, overlay, and
    /// option keys).
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets placeholder text displayed when no option is selected and the
    /// search field is empty.
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = text.into();
        self
    }

    /// Sets the accessible name announced by screen readers.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets an explicit logical width for the combobox input (defaults to a
    /// density-scaled `220.0` px).
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Sets the maximum logical height of the scrollable option popup
    /// (default: `260.0` px scaled by density).
    pub fn max_dropdown_height(mut self, height: f32) -> Self {
        self.max_dropdown_height = Some(height);
        self
    }

    /// Overrides the ambient [`ControlSize`] for both the input and option
    /// rows.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = Some(size);
        self
    }

    /// Applies an explicit theme instead of the ambient theme context.
    ///
    /// Both the input field and the anchored popup adopt the supplied theme.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.theme_data = Some([
            ComboboxThemeData::from_theme(theme, ControlSize::Small),
            ComboboxThemeData::from_theme(theme, ControlSize::Regular),
            ComboboxThemeData::from_theme(theme, ControlSize::Large),
        ]);
        self
    }

    /// Sets the filtering mode used when matching options against the input
    /// query (default: [`ComboboxFilter::Fuzzy`]).
    pub fn filter(mut self, filter: ComboboxFilter) -> Self {
        self.filter = filter;
        self
    }

    /// Controls whether matched characters in option labels are highlighted
    /// bold/accented via `RichText` (default: `true`).
    pub fn highlight_matches(mut self, highlight: bool) -> Self {
        self.highlight_matches = highlight;
        self
    }

    /// Allows committing freeform text that does not match an option in the
    /// list (default: `false`).
    ///
    /// When enabled and the query has no exact option match, the popup shows a
    /// trailing `Use "<query>"` row and pressing `Enter` or blurring commits
    /// the typed string with a `None` option index.
    pub fn allow_custom(mut self, allow: bool) -> Self {
        self.allow_custom = allow;
        self
    }

    /// Allows clearing the current selection back to empty via an empty submit,
    /// empty blur, or the popup's `"Clear selection"` action (default: `false`).
    pub fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }

    /// Opens the option popup immediately when the input receives focus
    /// (default: `false`; typing, pressing `Down`/`Up`, or clicking the
    /// trailing chevron always opens the popup).
    pub fn open_on_focus(mut self, open: bool) -> Self {
        self.open_on_focus = open;
        self
    }

    /// Sets the message displayed inside the popup when no options match the
    /// active query (default: `"No matching options"`).
    pub fn empty_message(mut self, message: impl Into<String>) -> Self {
        self.empty_message = message.into();
        self
    }

    /// Sets the preferred popup placement relative to the input (default:
    /// [`Alignment::BottomStart`]).
    pub fn placement(mut self, placement: Alignment) -> Self {
        self.placement = placement;
        self
    }

    /// Sets whether the combobox is disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets a pre-evaluated validation result (error/warning border and
    /// message drawer rendered beneath the combobox anchor).
    pub fn validation(mut self, result: ValidationResult) -> Self {
        self.validation = result;
        self
    }

    /// Sets a callback fired whenever the committed selection or custom value
    /// changes.
    ///
    /// Receives `(Some(index), value)` when an option is selected, or
    /// `(None, value)` when a custom value is committed or the selection is
    /// cleared (`""`).
    pub fn on_change<F: Fn(Option<usize>, &str) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Sets a callback fired whenever the live search text changes.
    ///
    /// Useful with [`ComboboxFilter::None`] to trigger async or external
    /// search queries.
    pub fn on_query_change<F: Fn(&str) + 'static>(mut self, f: F) -> Self {
        self.on_query_change = Some(Rc::new(f));
        self
    }

    /// Sets a callback fired when the combobox input loses focus.
    pub fn on_blur<F: Fn() + 'static>(mut self, f: F) -> Self {
        self.on_blur = Some(Rc::new(f));
        self
    }

    /// Builds the combobox [`View`].
    pub fn build(mut self) -> View {
        let control_size = self.size.unwrap_or_else(current_control_size);
        let explicit_theme = self.theme_data.is_some();
        let td = match self.theme_data.take() {
            Some([small, regular, large]) => match control_size {
                ControlSize::Small => small,
                ControlSize::Regular => regular,
                ControlSize::Large => large,
            },
            None => ComboboxThemeData::from_theme(&*ThemeContext::current_theme(), control_size),
        };
        let density = td.density;
        let cs_metrics = td.sizes.get(control_size).metrics;
        let width = self.width.unwrap_or_else(|| {
            cs_metrics
                .resolve_dimension(DEFAULT_COMBOBOX_WIDTH, density)
                .round()
        });
        let max_height = self
            .max_dropdown_height
            .unwrap_or_else(|| (DEFAULT_MAX_DROPDOWN_HEIGHT * density).round());

        let options: Rc<[ComboboxOption]> = Rc::from(self.options);
        let selected = self.state.selected.get();
        let open = self.state.open.get();

        // Synchronize `input` and `value` from `selected` on first mount or
        // external selection updates without clobbering active typing.
        if !self.state.filtering.get_untracked() {
            let needs_sync = {
                let tracker = self.state.sync_tracker.borrow();
                !tracker.synced_once || tracker.last_selected != selected
            };
            if needs_sync {
                if let Some(opt) = selected.and_then(|i| options.get(i)) {
                    if self.state.input.get_untracked() != opt.label {
                        self.state.input.sync(&opt.label);
                    }
                    if self.state.value.get_untracked() != opt.value_str() {
                        self.state.value.set(opt.value_str().to_string());
                    }
                    self.state
                        .record_synced(selected, opt.value_str(), &opt.label);
                } else {
                    let current_val = self.state.value.get_untracked();
                    if selected.is_none() && !self.allow_custom && !current_val.is_empty() {
                        self.state.value.set(String::new());
                        self.state.input.sync("");
                        self.state.record_synced(None, "", "");
                    } else {
                        let cur_input = self.state.input.get_untracked();
                        self.state.record_synced(selected, &current_val, &cur_input);
                    }
                }
            }
        }

        let base_key = self.key.take().unwrap_or_else(|| {
            claim_scoped_key(&format!("combobox-{:?}", self.state.selected.id()), None)
        });
        let input_key = format!("{base_key}-input");
        let is_disabled = self.disabled || self.static_mode;
        let validation = std::mem::replace(&mut self.validation, ValidationResult::Valid);
        let has_validation = !validation.is_valid();

        // Shared commit / clear / restore closures so mouse click, Enter,
        // Escape, and blur all route through the exact same state machine.
        let commit_option: Rc<dyn Fn(usize)> = {
            let state = self.state.clone();
            let options = Rc::clone(&options);
            let on_change = self.on_change.clone();
            Rc::new(move |idx: usize| {
                let Some(opt) = options.get(idx) else {
                    return;
                };
                if opt.disabled {
                    return;
                }
                let val_str = opt.value_str();
                let changed = state.selected.get_untracked() != Some(idx)
                    || state.value.get_untracked() != val_str;
                state.selected.set(Some(idx));
                state.value.set(val_str.to_string());
                state.input.sync(&opt.label);
                state.highlighted.set(Some(HighlightTarget::Option(idx)));
                state.filtering.set(false);
                state.open.set(false);
                state.record_synced(Some(idx), val_str, &opt.label);
                if let Some(ref action) = opt.on_select {
                    action();
                }
                if changed && let Some(ref cb) = on_change {
                    cb(Some(idx), val_str);
                }
            })
        };

        let commit_custom: Rc<dyn Fn(String)> = {
            let state = self.state.clone();
            let options = Rc::clone(&options);
            let on_change = self.on_change.clone();
            let commit_option = Rc::clone(&commit_option);
            Rc::new(move |raw: String| {
                let trimmed = raw.trim();
                if let Some((idx, _)) = options
                    .iter()
                    .enumerate()
                    .find(|(_, o)| !o.disabled && o.label.eq_ignore_ascii_case(trimmed))
                {
                    commit_option(idx);
                    return;
                }
                let changed = state.selected.get_untracked().is_some()
                    || state.value.get_untracked() != trimmed;
                state.selected.set(None);
                state.value.set(trimmed.to_string());
                state.input.sync(trimmed);
                state.highlighted.set(None);
                state.filtering.set(false);
                state.open.set(false);
                state.record_synced(None, trimmed, trimmed);
                if changed && let Some(ref cb) = on_change {
                    cb(None, trimmed);
                }
            })
        };

        let clear_selection: Rc<dyn Fn()> = {
            let state = self.state.clone();
            let on_change = self.on_change.clone();
            Rc::new(move || {
                let changed = state.selected.get_untracked().is_some()
                    || !state.value.get_untracked().is_empty();
                state.clear();
                if changed && let Some(ref cb) = on_change {
                    cb(None, "");
                }
            })
        };

        let restore_committed: Rc<dyn Fn()> = {
            let state = self.state.clone();
            let options = Rc::clone(&options);
            let allow_custom = self.allow_custom;
            Rc::new(move || {
                let target_text = match state.selected.get_untracked() {
                    Some(idx) => options
                        .get(idx)
                        .map(|o| o.label.clone())
                        .unwrap_or_default(),
                    None if allow_custom => state.value.get_untracked(),
                    None => String::new(),
                };
                if state.input.get_untracked() != target_text {
                    state.input.sync(&target_text);
                }
                state.record_input_text(&target_text);
                state.filtering.set(false);
                state.open.set(false);
            })
        };

        let chevron_icon = if open && !is_disabled {
            td.icons.chevron_up
        } else {
            td.icons.chevron_down
        };

        let has_committed =
            self.state.selected.get().is_some() || !self.state.value.get().is_empty();

        let mut field = text_input(&self.state.input)
            .key(input_key)
            .theme_data(td.input_theme.clone())
            .size(control_size)
            .placeholder(&self.placeholder)
            .disabled(is_disabled)
            .consume_vertical_arrows(false)
            .trailing_icon(chevron_icon)
            .trailing_icon_focusable(false)
            .validation(validation.clone())
            .suppress_validation_drawer(true);

        if self.clearable && !is_disabled && has_committed {
            let clear_cb = Rc::clone(&clear_selection);
            field = field.clear_button("Clear selection", td.icons.close, move || clear_cb());
        }

        if !is_disabled {
            // Live text edit: enter filtering mode, open popup, and auto-highlight
            // the first enabled match (or the create-custom row). Ignore
            // non-mutating notifications from Enter submit or caret moves.
            let state_change = self.state.clone();
            let options_change = Rc::clone(&options);
            let filter_change = self.filter;
            let allow_custom_change = self.allow_custom;
            let on_query_change = self.on_query_change.clone();
            field = field.on_change(move |raw| {
                if !state_change.input_text_changed(raw) {
                    return;
                }
                state_change.filtering.set(true);
                if !state_change.open.get_untracked() {
                    state_change.open.set(true);
                }
                let next_hl = first_highlight_for_query(
                    &options_change,
                    raw,
                    filter_change,
                    allow_custom_change,
                );
                state_change.highlighted.set(next_hl);
                let mut sc = state_change.popup_scroll.clone();
                sc.set_offset(0.0);
                if let Some(ref cb) = on_query_change {
                    cb(raw);
                }
            });

            // Enter submission: commit highlighted option, custom value, or clear.
            let state_submit = self.state.clone();
            let options_submit = Rc::clone(&options);
            let filter_submit = self.filter;
            let allow_custom_submit = self.allow_custom;
            let clearable_submit = self.clearable;
            let commit_opt_submit = Rc::clone(&commit_option);
            let commit_custom_submit = Rc::clone(&commit_custom);
            let clear_submit = Rc::clone(&clear_selection);
            field = field.on_submit(move |raw| {
                if !state_submit.open.get_untracked() {
                    let trimmed = raw.trim();
                    if trimmed.is_empty() && clearable_submit {
                        clear_submit();
                    } else if allow_custom_submit && !trimmed.is_empty() {
                        commit_custom_submit(trimmed.to_string());
                    } else {
                        open_browse_popup(&state_submit, &options_submit);
                    }
                    return;
                }

                let query = if state_submit.filtering.get_untracked() {
                    raw
                } else {
                    ""
                };
                let entries = filter_options(&options_submit, query, filter_submit);
                let trimmed = raw.trim();

                match state_submit.highlighted.get_untracked() {
                    Some(HighlightTarget::Option(idx))
                        if entries.iter().any(|e| e.index == idx)
                            && options_submit.get(idx).is_some_and(|o| !o.disabled) =>
                    {
                        commit_opt_submit(idx);
                    }
                    Some(HighlightTarget::CreateCustom)
                        if allow_custom_submit && !trimmed.is_empty() =>
                    {
                        commit_custom_submit(trimmed.to_string());
                    }
                    _ => {
                        if let Some(first) = entries
                            .iter()
                            .find(|e| options_submit.get(e.index).is_some_and(|o| !o.disabled))
                        {
                            commit_opt_submit(first.index);
                        } else if allow_custom_submit && !trimmed.is_empty() {
                            commit_custom_submit(trimmed.to_string());
                        } else if clearable_submit && trimmed.is_empty() {
                            clear_submit();
                        } else {
                            state_submit.close();
                        }
                    }
                }
            });

            // Blur: close popup and reconcile any uncommitted query text.
            let state_blur = self.state.clone();
            let allow_custom_blur = self.allow_custom;
            let clearable_blur = self.clearable;
            let commit_custom_blur = Rc::clone(&commit_custom);
            let clear_blur = Rc::clone(&clear_selection);
            let restore_blur = Rc::clone(&restore_committed);
            let on_blur = self.on_blur.clone();
            field = field.on_blur(move || {
                let raw = state_blur.input.get_untracked();
                let trimmed = raw.trim();
                if state_blur.filtering.get_untracked() {
                    if trimmed.is_empty() && clearable_blur {
                        clear_blur();
                    } else if allow_custom_blur && !trimmed.is_empty() {
                        commit_custom_blur(trimmed.to_string());
                    } else {
                        restore_blur();
                    }
                } else if state_blur.open.get_untracked() {
                    state_blur.close();
                }
                if let Some(ref cb) = on_blur {
                    cb();
                }
            });

            // Trailing chevron toggles the popup cleanly in browse mode.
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
                    open_browse_popup(&state_toggle, &options_toggle);
                }
            });
        }

        let a11y_label = self
            .label
            .clone()
            .or_else(|| (!self.placeholder.is_empty()).then(|| self.placeholder.clone()))
            .unwrap_or_else(|| "Combobox".to_string());

        let mut input_view = field
            .build()
            .role(Role::ComboBox)
            .label(&a11y_label)
            .a11y_expanded(open)
            .a11y_has_popup(HasPopup::Listbox)
            .with_style(|s| s.width_percent(100.0));

        if !is_disabled && self.open_on_focus {
            let state_focus = self.state.clone();
            let options_focus = Rc::clone(&options);
            input_view = input_view.on_focus(move || {
                if !state_focus.open.get_untracked() {
                    open_browse_popup(&state_focus, &options_focus);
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
                on_commit_option: Rc::clone(&commit_option),
                on_commit_custom: Rc::clone(&commit_custom),
            };
            let state_popup = self.state.clone();
            let popup_content: Rc<dyn Fn() -> View> = Rc::new(move || {
                let query = if state_popup.filtering.get() {
                    state_popup.input.get()
                } else {
                    String::new()
                };
                let selected = state_popup.selected.get();
                let highlighted = state_popup.highlighted.get();
                let rt = PopupRuntime {
                    query,
                    highlighted,
                    highlighted_signal: state_popup.highlighted.clone(),
                    popup_scroll: state_popup.popup_scroll.clone(),
                    is_selected: Rc::new(move |idx| selected == Some(idx)),
                    is_multi: false,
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
                // Non-blocking overlay preserves focus on `text_input` while
                // options are clicked or scrolled; `on_blur` closes on outside
                // clicks without double-toggling the chevron.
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
            let restore_esc = Rc::clone(&restore_committed);

            anchor = anchor
                .user_data(registration)
                .on_key_down(move |event: &KeyEvent| {
                    let KeyEvent::Down { key, modifiers } = event else {
                        return EventResult::Propagate;
                    };
                    match *key {
                        Key::Down => {
                            if !state_keys.open.get_untracked() {
                                open_browse_popup(&state_keys, &options_keys);
                                ensure_highlight_visible(
                                    &state_keys,
                                    &options_keys,
                                    filter_keys,
                                    allow_custom_keys,
                                    max_height,
                                    &td_keys,
                                );
                            } else {
                                step_highlight(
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
                                restore_esc();
                                return EventResult::Consume;
                            }
                            if !state_keys.open.get_untracked() {
                                open_browse_popup_from_end(&state_keys, &options_keys);
                                ensure_highlight_visible(
                                    &state_keys,
                                    &options_keys,
                                    filter_keys,
                                    allow_custom_keys,
                                    max_height,
                                    &td_keys,
                                );
                            } else {
                                step_highlight(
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
                            restore_esc();
                            EventResult::Consume
                        }
                        _ => EventResult::Propagate,
                    }
                });
        }

        if has_validation {
            let val_key = claim_scoped_key(&format!("__combobox_validation_{base_key}"), None);
            let drawer = validation_message_drawer(
                &val_key,
                &validation,
                td.error,
                td.warning,
                td.error_font,
            );
            View::new()
                .style(Style::new().column().width(width).gap(Space::Px(0.0)))
                .children(vec![anchor, drawer])
        } else {
            anchor
        }
    }
}

impl From<Combobox> for View {
    fn from(cb: Combobox) -> Self {
        cb.build()
    }
}

// =============================================================================
// Filtering & Highlighting Helpers
// =============================================================================

/// Filters and ranks `options` against `query` according to `mode`.
pub(crate) fn filter_options(
    options: &[ComboboxOption],
    query: &str,
    mode: ComboboxFilter,
) -> Vec<FilteredEntry> {
    let trimmed = query.trim();
    if trimmed.is_empty() || mode == ComboboxFilter::None {
        return options
            .iter()
            .enumerate()
            .map(|(index, _)| FilteredEntry {
                index,
                score: 0,
                match_ranges: Vec::new(),
            })
            .collect();
    }

    let query_lower: Vec<char> = trimmed.chars().flat_map(char::to_lowercase).collect();
    let mut matches: Vec<FilteredEntry> = Vec::new();

    for (index, opt) in options.iter().enumerate() {
        let matched = match mode {
            ComboboxFilter::Fuzzy => match_fuzzy(&opt.label, &query_lower).or_else(|| {
                match_secondary_fuzzy(opt, &query_lower).map(|score| (score, Vec::new()))
            }),
            ComboboxFilter::Contains => match_contains(&opt.label, &query_lower)
                .or_else(|| match_secondary_contains(opt, &query_lower).then_some((0, Vec::new()))),
            ComboboxFilter::StartsWith => match_starts_with(&opt.label, &query_lower),
            ComboboxFilter::None => Some((0, Vec::new())),
        };
        if let Some((score, match_ranges)) = matched {
            matches.push(FilteredEntry {
                index,
                score,
                match_ranges,
            });
        }
    }

    if mode == ComboboxFilter::Fuzzy {
        matches.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.index.cmp(&b.index)));
    }

    matches
}

/// Expands a UTF-8 string into lowercase characters alongside the original
/// character's UTF-8 byte range, keeping slice boundaries valid even for
/// multi-char case foldings (e.g. `İ` or `ß`).
fn lowercase_with_byte_spans(text: &str) -> Vec<(char, usize, usize, bool)> {
    let mut out = Vec::with_capacity(text.len());
    let mut prev_char: Option<char> = None;
    for (byte_start, ch) in text.char_indices() {
        let byte_end = byte_start + ch.len_utf8();
        let is_boundary = match prev_char {
            None => true,
            Some(p) => {
                matches!(p, ' ' | '-' | '_' | '/' | '.' | ':' | '(' | '[')
                    || (p.is_lowercase() && ch.is_uppercase())
            }
        };
        for lower in ch.to_lowercase() {
            out.push((lower, byte_start, byte_end, is_boundary));
        }
        prev_char = Some(ch);
    }
    out
}

fn coalesce_ranges(spans: &[(usize, usize)]) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    for &(start, end) in spans {
        if let Some(last) = out.last_mut()
            && start <= last.end
        {
            if end > last.end {
                last.end = end;
            }
            continue;
        }
        out.push(start..end);
    }
    out
}

fn match_starts_with(label: &str, query_lower: &[char]) -> Option<(i32, Vec<Range<usize>>)> {
    let folded = lowercase_with_byte_spans(label);
    if folded.len() < query_lower.len() {
        return None;
    }
    let mut spans = Vec::with_capacity(query_lower.len());
    for (i, &qc) in query_lower.iter().enumerate() {
        let (fc, start, end, _) = *folded.get(i)?;
        if fc != qc {
            return None;
        }
        spans.push((start, end));
    }
    Some((100, coalesce_ranges(&spans)))
}

fn match_contains(label: &str, query_lower: &[char]) -> Option<(i32, Vec<Range<usize>>)> {
    let folded = lowercase_with_byte_spans(label);
    let qlen = query_lower.len();
    if qlen == 0 || folded.len() < qlen {
        return None;
    }
    for start_idx in 0..=(folded.len() - qlen) {
        let mut matched = true;
        for (j, &qc) in query_lower.iter().enumerate() {
            if folded.get(start_idx + j).map(|t| t.0) != Some(qc) {
                matched = false;
                break;
            }
        }
        if matched {
            let spans: Vec<(usize, usize)> = (start_idx..start_idx + qlen)
                .filter_map(|k| folded.get(k).map(|t| (t.1, t.2)))
                .collect();
            return Some((50, coalesce_ranges(&spans)));
        }
    }
    None
}

fn match_fuzzy(label: &str, query_lower: &[char]) -> Option<(i32, Vec<Range<usize>>)> {
    let folded = lowercase_with_byte_spans(label);
    let qlen = query_lower.len();
    if qlen == 0 || folded.len() < qlen {
        return None;
    }

    // Prefer an exact substring match first so ranges stay contiguous and
    // score cleanly above scattered subsequences.
    if let Some((_, ranges)) = match_contains(label, query_lower) {
        let exact_match = folded.len() == qlen;
        let is_prefix = ranges.first().is_some_and(|r| r.start == 0);
        let base = if exact_match {
            10_000
        } else if is_prefix {
            4_000
        } else {
            2_000
        };
        let len_penalty = (folded.len().saturating_sub(qlen) as i32).min(500);
        return Some((base - len_penalty, ranges));
    }

    // Subsequence scan preferring word boundaries when a query char matches
    // multiple positions ahead.
    let mut spans = Vec::with_capacity(qlen);
    let mut score: i32 = 100;
    let mut scan = 0usize;
    let mut prev_match_idx: Option<usize> = None;

    for &qc in query_lower {
        let mut chosen: Option<usize> = None;
        for (idx, &(fc, _, _, is_boundary)) in folded.iter().enumerate().skip(scan) {
            if fc == qc {
                if chosen.is_none() {
                    chosen = Some(idx);
                }
                if is_boundary || prev_match_idx.is_some_and(|p| idx == p + 1) {
                    chosen = Some(idx);
                    break;
                }
            }
        }
        let idx = chosen?;
        let &(_, start, end, is_boundary) = folded.get(idx)?;
        spans.push((start, end));
        if idx == 0 {
            score += 45;
        } else if is_boundary {
            score += 35;
        }
        if let Some(prev) = prev_match_idx {
            if idx == prev + 1 {
                score += 30;
            } else {
                score -= ((idx - prev - 1) as i32).min(15);
            }
        }
        prev_match_idx = Some(idx);
        scan = idx + 1;
    }

    score -= (folded.len().saturating_sub(qlen) as i32).min(200);
    Some((score, coalesce_ranges(&spans)))
}

fn match_secondary_fuzzy(opt: &ComboboxOption, query_lower: &[char]) -> Option<i32> {
    let mut best: Option<i32> = None;
    for kw in &opt.keywords {
        if let Some((s, _)) = match_fuzzy(kw, query_lower) {
            let scaled = s / 2;
            best = Some(best.map_or(scaled, |b| b.max(scaled)));
        }
    }
    if let Some(ref desc) = opt.description
        && let Some((s, _)) = match_fuzzy(desc, query_lower)
    {
        let scaled = s / 4;
        best = Some(best.map_or(scaled, |b| b.max(scaled)));
    }
    best
}

fn match_secondary_contains(opt: &ComboboxOption, query_lower: &[char]) -> bool {
    opt.keywords
        .iter()
        .any(|kw| match_contains(kw, query_lower).is_some())
        || opt
            .description
            .as_deref()
            .is_some_and(|d| match_contains(d, query_lower).is_some())
}

fn first_highlight_for_query(
    options: &[ComboboxOption],
    query: &str,
    filter: ComboboxFilter,
    allow_custom: bool,
) -> Option<HighlightTarget> {
    let entries = filter_options(options, query, filter);
    if let Some(first) = entries
        .iter()
        .find(|e| options.get(e.index).is_some_and(|o| !o.disabled))
    {
        return Some(HighlightTarget::Option(first.index));
    }
    if allow_custom && !query.trim().is_empty() {
        return Some(HighlightTarget::CreateCustom);
    }
    None
}

fn open_browse_popup(state: &ComboboxState, options: &[ComboboxOption]) {
    state.filtering.set(false);
    let initial = state
        .selected
        .get_untracked()
        .filter(|&i| options.get(i).is_some_and(|o| !o.disabled))
        .or_else(|| options.iter().position(|o| !o.disabled))
        .map(HighlightTarget::Option);
    state.highlighted.set(initial);
    state.open.set(true);
}

fn open_browse_popup_from_end(state: &ComboboxState, options: &[ComboboxOption]) {
    state.filtering.set(false);
    let initial = state
        .selected
        .get_untracked()
        .filter(|&i| options.get(i).is_some_and(|o| !o.disabled))
        .or_else(|| options.iter().rposition(|o| !o.disabled))
        .map(HighlightTarget::Option);
    state.highlighted.set(initial);
    state.open.set(true);
}

pub(crate) fn navigable_targets(
    options: &[ComboboxOption],
    query: &str,
    filter: ComboboxFilter,
    allow_custom: bool,
) -> Vec<HighlightTarget> {
    let entries = filter_options(options, query, filter);
    let trimmed = query.trim();
    let has_exact = !trimmed.is_empty()
        && options
            .iter()
            .any(|o| !o.disabled && o.label.eq_ignore_ascii_case(trimmed));
    let show_create = allow_custom && !trimmed.is_empty() && !has_exact;

    let mut targets: Vec<HighlightTarget> = entries
        .iter()
        .filter(|e| options.get(e.index).is_some_and(|o| !o.disabled))
        .map(|e| HighlightTarget::Option(e.index))
        .collect();
    if show_create {
        targets.push(HighlightTarget::CreateCustom);
    }
    targets
}

fn step_highlight(
    state: &ComboboxState,
    options: &[ComboboxOption],
    filter: ComboboxFilter,
    allow_custom: bool,
    delta: isize,
    max_height: f32,
    td: &ComboboxThemeData,
) {
    let query = if state.filtering.get_untracked() {
        state.input.get_untracked()
    } else {
        String::new()
    };
    let targets = navigable_targets(options, &query, filter, allow_custom);

    if targets.is_empty() {
        state.highlighted.set(None);
        return;
    }

    let current = state.highlighted.get_untracked();
    let next_pos = match current.and_then(|c| targets.iter().position(|&t| t == c)) {
        Some(pos) => {
            let len = targets.len() as isize;
            ((pos as isize + delta).rem_euclid(len)) as usize
        }
        None => {
            if delta >= 0 {
                0
            } else {
                targets.len() - 1
            }
        }
    };

    if let Some(&target) = targets.get(next_pos) {
        state.highlighted.set(Some(target));
        ensure_highlight_visible(state, options, filter, allow_custom, max_height, td);
    }
}

fn ensure_highlight_visible(
    state: &ComboboxState,
    options: &[ComboboxOption],
    filter: ComboboxFilter,
    allow_custom: bool,
    max_height: f32,
    td: &ComboboxThemeData,
) {
    let Some(target) = state.highlighted.get_untracked() else {
        return;
    };
    let query = if state.filtering.get_untracked() {
        state.input.get_untracked()
    } else {
        String::new()
    };
    let entries = filter_options(options, &query, filter);
    let trimmed = query.trim();
    let has_exact = !trimmed.is_empty()
        && options
            .iter()
            .any(|o| !o.disabled && o.label.eq_ignore_ascii_case(trimmed));
    let show_create = allow_custom && !trimmed.is_empty() && !has_exact;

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
    if show_create {
        let h = td.item_height;
        if target == HighlightTarget::CreateCustom {
            target_span = Some((y, y + h));
        }
        y += h;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_ranks_exact_and_prefix_above_subsequence() {
        let opts = vec![
            ComboboxOption::new("Australia"),
            ComboboxOption::new("United States"),
            ComboboxOption::new("US"),
            ComboboxOption::new("Use Case"),
        ];
        let results = filter_options(&opts, "us", ComboboxFilter::Fuzzy);
        let labels: Vec<&str> = results
            .iter()
            .map(|e| opts[e.index].label.as_str())
            .collect();
        assert_eq!(labels[0], "US", "exact match must rank first");
        assert_eq!(labels[1], "Use Case", "prefix match must rank second");
        assert!(labels.contains(&"Australia"));
        assert!(labels.contains(&"United States"));
    }

    #[test]
    fn keyword_matching_surfaces_hidden_aliases() {
        let opts = vec![
            ComboboxOption::new("United States").keywords(["USA", "America"]),
            ComboboxOption::new("Japan").keywords(["Nippon"]),
        ];
        let results = filter_options(&opts, "nippon", ComboboxFilter::Fuzzy);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].index, 1);
        assert!(results[0].match_ranges.is_empty());
    }

    #[test]
    fn unicode_case_folding_produces_valid_char_boundaries() {
        let opts = vec![
            ComboboxOption::new("İstanbul"),
            ComboboxOption::new("Straße"),
            ComboboxOption::new("العربية"),
        ];
        for (query, expected_idx) in [("is", 0), ("str", 1), ("عرب", 2)] {
            let results = filter_options(&opts, query, ComboboxFilter::Fuzzy);
            assert!(
                results.iter().any(|e| e.index == expected_idx),
                "expected query `{query}` to match index {expected_idx}"
            );
            for entry in &results {
                let label = &opts[entry.index].label;
                for r in &entry.match_ranges {
                    assert!(label.is_char_boundary(r.start));
                    assert!(label.is_char_boundary(r.end));
                }
            }
        }
    }

    #[test]
    fn contains_and_starts_with_preserve_order() {
        let opts = vec![
            ComboboxOption::new("TypeScript"),
            ComboboxOption::new("JavaScript"),
            ComboboxOption::new("Rust"),
        ];
        let contains = filter_options(&opts, "script", ComboboxFilter::Contains);
        assert_eq!(
            contains.iter().map(|e| e.index).collect::<Vec<_>>(),
            vec![0, 1]
        );
        let starts = filter_options(&opts, "ja", ComboboxFilter::StartsWith);
        assert_eq!(starts.iter().map(|e| e.index).collect::<Vec<_>>(), vec![1]);
    }

    #[test]
    fn none_filter_returns_all_options_unchanged() {
        let opts = vec![ComboboxOption::new("Alpha"), ComboboxOption::new("Beta")];
        let results = filter_options(&opts, "zzz", ComboboxFilter::None);
        assert_eq!(results.len(), 2);
    }

    #[test]
    fn state_sync_and_clear_update_signals_cleanly() {
        let state = ComboboxState::new(Some(1));
        assert_eq!(state.selected(), Some(1));
        state.sync_selected(Some(1));
        assert_eq!(state.selected(), Some(1));
        state.sync_selected(Some(2));
        assert_eq!(state.selected(), Some(2));
        state.set_value("Custom");
        assert_eq!(state.selected(), None);
        assert_eq!(state.value(), "Custom");
        state.clear();
        assert_eq!(state.selected(), None);
        assert_eq!(state.value(), "");
        assert_eq!(state.query(), "");
        assert!(!state.is_open());
    }
}
