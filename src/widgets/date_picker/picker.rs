//! Compact date picker widget combining direct text entry (or a trigger button)
//! with an anchored [`Popover`](crate::overlay::Popover) hosting [`calendar`].

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use lumina::a11y::HasPopup;
use lumina::{
    AlignItems, Color, CursorStyle, EventResult, JustifyContent, Key, KeyEvent, Overflow, Radius,
    Role, Signal, Space, Style, StyleOverride, TextOverflow, View,
};

use crate::icons::WidgetIcons;
use crate::overlay::{
    Alignment, OverlayRegistration, Popover, PopoverRegistration, PopoverSurface,
};
use crate::theme::{
    ControlSize, ControlSizeSet, FocusIndicatorStyle, Gloss, ShadowPreset, StyledText, TextMetrics,
    TextTier, Theme, ThemeContext, current_control_size,
};
use crate::widgets::claim_scoped_key;
use crate::widgets::focus::focus_on_itself_with;
use crate::widgets::icon::icon;
use crate::widgets::text_input::{TextFieldState, TextInputThemeData, text_input};
use crate::widgets::validation::{ValidationResult, validation_message_drawer};

use super::calendar::{CalendarState, CalendarStyle, CalendarView, DateConstraints, calendar};
use super::{CalendarLocale, CivilDate, Weekday};

/// Default logical width of a [`DatePicker`] field before `ControlSize` /
/// `Density` scaling — sized for `YYYY-MM-DD` plus the trailing calendar icon.
const DEFAULT_PICKER_WIDTH: f32 = 184.0;

type FormatFn = Rc<dyn Fn(CivilDate) -> String>;
type ParseFn = Rc<dyn Fn(&str) -> Option<CivilDate>>;

/// Persistent reactive state for [`date_picker`].
///
/// Bundles the underlying [`CalendarState`], popover open signal, direct-entry
/// [`TextFieldState`], and typed-input parse error so all four survive reactive
/// rebuilds. Store on app state or inside [`StateStore`](crate::StateStore) /
/// [`component_state`](crate::component_state).
#[derive(Clone)]
pub struct DatePickerState {
    calendar: CalendarState,
    open: Signal<bool>,
    input: TextFieldState,
    parse_error: Signal<Option<String>>,
    /// Text snapshot that produced `parse_error`, so non-mutating `on_change`
    /// notifications (Enter submit, arrow cursor moves) do not clear the error
    /// until the user actually edits the string.
    error_source: Rc<RefCell<Option<String>>>,
    /// Tracks `(formatted_once, last_synced_date)` so custom formatters format
    /// the initial value once and external `selected` updates sync into `input`
    /// without clobbering in-progress edits.
    sync_tracker: Rc<Cell<(bool, Option<CivilDate>)>>,
    /// Last text written by formatter sync so runtime locale/calendar switches
    /// can re-format unchanged display text without clobbering user edits.
    last_formatted_text: Rc<RefCell<Option<String>>>,
}

impl DatePickerState {
    /// Creates date-picker state with an optional initial date and a closed popover.
    pub fn new(initial: Option<CivilDate>) -> Self {
        let initial_text = initial.map(CivilDate::format_iso).unwrap_or_default();
        Self {
            calendar: CalendarState::new(initial),
            open: Signal::new(false),
            input: TextFieldState::new(initial_text.clone()),
            parse_error: Signal::new(None),
            error_source: Rc::new(RefCell::new(None)),
            sync_tracker: Rc::new(Cell::new((false, initial))),
            last_formatted_text: Rc::new(RefCell::new(Some(initial_text))),
        }
    }

    /// Returns the currently selected date, subscribing the current reactive scope.
    pub fn get(&self) -> Option<CivilDate> {
        self.calendar.selected()
    }

    /// Returns the currently selected date without reactive tracking.
    pub fn get_untracked(&self) -> Option<CivilDate> {
        self.calendar.selected_untracked()
    }

    /// Returns the reactive selected-date signal.
    pub fn selected_signal(&self) -> Signal<Option<CivilDate>> {
        self.calendar.selected_signal()
    }

    /// Returns the reactive popover open signal.
    pub fn open_signal(&self) -> Signal<bool> {
        self.open.clone()
    }

    /// Sets the selected date, updating the calendar view and text field and
    /// clearing any pending parse error.
    pub fn set(&self, date: Option<CivilDate>) {
        self.calendar.set_selected(date);
        let text = date.map(CivilDate::format_iso).unwrap_or_default();
        self.input.set(&text);
        self.clear_error();
        self.sync_tracker.set((false, date));
        *self.last_formatted_text.borrow_mut() = Some(text);
    }

    fn set_error(&self, source_text: &str, message: impl Into<String>) {
        *self.error_source.borrow_mut() = Some(source_text.to_string());
        self.parse_error.set(Some(message.into()));
    }

    fn clear_error(&self) {
        *self.error_source.borrow_mut() = None;
        if self.parse_error.get_untracked().is_some() {
            self.parse_error.set(None);
        }
    }

    /// Synchronizes the selected date with an external model, doing nothing if
    /// the stored value already equals `date`.
    pub fn sync(&self, date: Option<CivilDate>) {
        if self.calendar.selected_untracked() == date {
            return;
        }
        self.set(date);
    }

    /// Returns whether the calendar popover is currently open, subscribing the
    /// current reactive scope.
    pub fn is_open(&self) -> bool {
        self.open.get()
    }

    /// Sets whether the calendar popover is open.
    pub fn set_open(&self, open: bool) {
        if open {
            self.calendar.set_view(CalendarView::Days);
        }
        self.open.set(open);
    }

    /// Closes the calendar popover.
    pub fn close(&self) {
        self.open.set(false);
    }

    /// Returns a reference to the underlying [`CalendarState`].
    pub fn calendar(&self) -> &CalendarState {
        &self.calendar
    }

    /// Returns a reference to the direct-entry [`TextFieldState`].
    pub fn text_state(&self) -> &TextFieldState {
        &self.input
    }

    /// Returns the current typed-input parse/range error message, if any.
    pub fn parse_error(&self) -> Option<String> {
        self.parse_error.get()
    }
}

/// Creates a compact date picker bound to persistent [`DatePickerState`].
pub fn date_picker(state: &DatePickerState) -> DatePicker {
    DatePicker::new(state)
}

/// Resolved theme snapshot for [`DatePicker`] when `.theme(...)` is explicitly supplied.
#[derive(Clone)]
struct DatePickerThemeData {
    input_theme: TextInputThemeData,
    calendar_styles: [CalendarStyle; 3],
    density: f32,
    icons: WidgetIcons,
    sizes: ControlSizeSet,
    input_height: f32,
    padding_horizontal: f32,
    border_width: f32,
    corner_radius: f32,
    spacing_sm: f32,
    background: Color,
    border_color: Color,
    text: Color,
    text_secondary: Color,
    text_tertiary: Color,
    primary: Color,
    error: Color,
    warning: Color,
    hover_overlay: Color,
    trigger_gloss: Option<Gloss>,
    focus_style: FocusIndicatorStyle,
    focus_width: f32,
    focus_offset: f32,
    focus_color: Color,
    error_font: TextMetrics,
    popover_shadow: ShadowPreset,
}

impl DatePickerThemeData {
    fn from_theme(theme: &dyn Theme) -> Self {
        let colors = theme.colors();
        let input_theme_cfg = theme.text_input();
        let select_theme = theme.select();
        let focus = theme.focus_ring();
        Self {
            input_theme: TextInputThemeData::from_theme(theme),
            calendar_styles: [
                CalendarStyle::from_theme(theme, ControlSize::Small),
                CalendarStyle::from_theme(theme, ControlSize::Regular),
                CalendarStyle::from_theme(theme, ControlSize::Large),
            ],
            density: theme.density().scale,
            icons: theme.widget_icons().unwrap_or_else(WidgetIcons::glyphs),
            sizes: ControlSizeSet::from_theme(theme, input_theme_cfg.text),
            input_height: input_theme_cfg.height,
            padding_horizontal: input_theme_cfg.padding_horizontal,
            border_width: input_theme_cfg.border_width,
            corner_radius: input_theme_cfg.corner_radius,
            spacing_sm: theme.spacing().sm,
            background: input_theme_cfg.background.unwrap_or(colors.surface),
            border_color: input_theme_cfg.border_color.unwrap_or(colors.border),
            text: colors.text,
            text_secondary: colors.text_secondary,
            text_tertiary: colors.text_tertiary,
            primary: colors.primary,
            error: colors.error,
            warning: colors.warning,
            hover_overlay: colors.hover_overlay,
            trigger_gloss: select_theme.trigger_gloss.clone(),
            focus_style: focus.style,
            focus_width: focus.width,
            focus_offset: focus.offset,
            focus_color: focus.color,
            error_font: theme.text_style(TextTier::Caption),
            popover_shadow: theme.shadow_preset(theme.popover_theme().shadow_level),
        }
    }

    fn calendar_style(&self, size: ControlSize) -> CalendarStyle {
        match size {
            ControlSize::Small => self.calendar_styles[0].clone(),
            ControlSize::Regular => self.calendar_styles[1].clone(),
            ControlSize::Large => self.calendar_styles[2].clone(),
        }
    }
}

/// Builder for [`date_picker`].
pub struct DatePicker {
    state: DatePickerState,
    key: Option<String>,
    placeholder: String,
    size: Option<ControlSize>,
    width: Option<f32>,
    constraints: DateConstraints,
    today: Option<CivilDate>,
    locale: CalendarLocale,
    locale_explicit: bool,
    #[cfg(feature = "i18n")]
    calendar_system: Option<crate::i18n::CalendarSystem>,
    format_fn: Option<FormatFn>,
    parse_fn: Option<ParseFn>,
    editable: bool,
    clearable: bool,
    show_today: bool,
    disabled: bool,
    label: Option<String>,
    validation: ValidationResult,
    on_change: Option<Rc<dyn Fn(Option<CivilDate>)>>,
    on_blur: Option<Rc<dyn Fn()>>,
    placement: Alignment,
    theme_data: Option<DatePickerThemeData>,
}

impl DatePicker {
    fn new(state: &DatePickerState) -> Self {
        Self {
            state: state.clone(),
            key: None,
            placeholder: "YYYY-MM-DD".into(),
            size: None,
            width: None,
            constraints: DateConstraints {
                min_date: None,
                max_date: None,
                disabled_date: None,
            },
            today: None,
            locale: CalendarLocale::default(),
            locale_explicit: false,
            #[cfg(feature = "i18n")]
            calendar_system: None,
            format_fn: None,
            parse_fn: None,
            editable: true,
            clearable: false,
            show_today: true,
            disabled: false,
            label: None,
            validation: ValidationResult::Valid,
            on_change: None,
            on_blur: None,
            placement: Alignment::BottomStart,
            theme_data: None,
        }
    }

    /// Sets a stable key prefix for the picker trigger and popover registration.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets placeholder text shown when no date is selected (default: `"YYYY-MM-DD"`).
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = text.into();
        self
    }

    /// Overrides the ambient [`ControlSize`].
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = Some(size);
        self
    }

    /// Sets an explicit field width in logical pixels (defaults to a
    /// content-sized width scaled by `ControlSize` and `Density`).
    pub fn width(mut self, px: f32) -> Self {
        self.width = Some(px);
        self
    }

    /// Sets the earliest selectable date (inclusive).
    pub fn min_date(mut self, date: CivilDate) -> Self {
        self.constraints.min_date = Some(date);
        self
    }

    /// Sets the latest selectable date (inclusive).
    pub fn max_date(mut self, date: CivilDate) -> Self {
        self.constraints.max_date = Some(date);
        self
    }

    /// Sets a predicate returning `true` for dates that cannot be selected.
    pub fn disabled_date<F: Fn(CivilDate) -> bool + 'static>(mut self, f: F) -> Self {
        self.constraints.disabled_date = Some(Rc::new(f));
        self
    }

    /// Overrides the date highlighted as "today" inside the popover calendar.
    pub fn today(mut self, date: CivilDate) -> Self {
        self.today = Some(date);
        self
    }

    /// Sets custom calendar month/weekday labels and week start.
    pub fn locale(mut self, locale: CalendarLocale) -> Self {
        self.locale = locale;
        self.locale_explicit = true;
        self
    }

    /// Sets which weekday appears in the first column of the popover calendar.
    pub fn week_start(mut self, weekday: Weekday) -> Self {
        self.locale.week_start = weekday;
        self
    }

    /// Sets the [`CalendarSystem`](crate::i18n::CalendarSystem) rendered by
    /// this date picker and its popover calendar (for example Japanese, Hebrew,
    /// Persian, Hijri, Buddhist, Chinese, or Ethiopian).
    ///
    /// The underlying selected value remains [`CivilDate`], so switching
    /// calendar systems preserves the exact day without data loss.
    #[cfg(feature = "i18n")]
    pub fn calendar_system(mut self, calendar: crate::i18n::CalendarSystem) -> Self {
        self.calendar_system = Some(calendar);
        self
    }

    /// Sets a custom date display formatter (default: ISO 8601 `YYYY-MM-DD`).
    pub fn format<F: Fn(CivilDate) -> String + 'static>(mut self, f: F) -> Self {
        self.format_fn = Some(Rc::new(f));
        self
    }

    /// Sets a custom typed-input parser (default: [`CivilDate::parse_flexible`]).
    pub fn parse<F: Fn(&str) -> Option<CivilDate> + 'static>(mut self, f: F) -> Self {
        self.parse_fn = Some(Rc::new(f));
        self
    }

    /// Controls whether the trigger supports direct keyboard text entry
    /// (default: `true`). Pass `false` for a read-only button trigger styled
    /// like [`select`](crate::select).
    pub fn editable(mut self, editable: bool) -> Self {
        self.editable = editable;
        self
    }

    /// Allows clearing the selected date back to `None` via empty text submission,
    /// `Backspace`/`Delete` in button mode, and a "Clear" footer button in the
    /// calendar popover (default: `false`).
    pub fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }

    /// Shows or hides the "Today" footer action inside the popover calendar
    /// (default: `true`).
    pub fn show_today(mut self, show: bool) -> Self {
        self.show_today = show;
        self
    }

    /// Disables the date picker: input is read-only and the popover never opens.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the accessible label (default: `"Date"`).
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets external validation state (merged with any internal typed-date
    /// parse or range error).
    pub fn validation(mut self, result: ValidationResult) -> Self {
        self.validation = result;
        self
    }

    /// Sets preferred popover placement relative to the trigger (default:
    /// [`Alignment::BottomStart`]).
    pub fn placement(mut self, placement: Alignment) -> Self {
        self.placement = placement;
        self
    }

    /// Applies an explicit theme instead of the ambient theme context.
    ///
    /// Both the trigger (direct-entry text input or button) and the popover
    /// calendar adopt the supplied theme.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.theme_data = Some(DatePickerThemeData::from_theme(theme));
        self
    }

    /// Sets a callback fired whenever the selected date changes (or is cleared).
    pub fn on_change<F: Fn(Option<CivilDate>) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Sets a callback invoked when the date picker trigger loses focus.
    pub fn on_blur<F: Fn() + 'static>(mut self, f: F) -> Self {
        self.on_blur = Some(Rc::new(f));
        self
    }

    /// Builds the date picker [`View`].
    pub fn build(mut self) -> View {
        let control_size = self.size.unwrap_or_else(current_control_size);
        let explicit_theme = self.theme_data.is_some();
        let td = self
            .theme_data
            .take()
            .unwrap_or_else(|| DatePickerThemeData::from_theme(&*ThemeContext::current_theme()));
        let density = td.density;
        let cs_metrics = td.sizes.get(control_size).metrics;
        let width = self.width.unwrap_or_else(|| {
            cs_metrics
                .resolve_dimension(DEFAULT_PICKER_WIDTH, density)
                .round()
        });
        let icons = td.icons;

        #[cfg(feature = "i18n")]
        {
            if !self.locale_explicit {
                if let Some(amb) = crate::i18n::active_locale_opt() {
                    self.locale = crate::i18n::calendar_ops::build_calendar_locale(
                        &amb,
                        self.calendar_system,
                    );
                } else if let Some(cal_sys) = self.calendar_system {
                    let loc = crate::i18n::current_locale();
                    self.locale =
                        crate::i18n::calendar_ops::build_calendar_locale(&loc, Some(cal_sys));
                }
            } else if let Some(cal_sys) = self.calendar_system {
                self.locale = self.locale.with_calendar(cal_sys);
            }
        }

        let format_fn: FormatFn = self.format_fn.take().unwrap_or_else(|| {
            #[cfg(feature = "i18n")]
            if let Some(ref loc) = self.locale.i18n_locale {
                let loc = loc.clone();
                let cal = self.locale.calendar_system;
                return Rc::new(move |d: CivilDate| {
                    crate::i18n::formatter_for_locale(&loc).format_date_in_calendar(
                        d,
                        cal,
                        crate::i18n::DateStyle::Medium,
                    )
                });
            }
            Rc::new(CivilDate::format_iso)
        });
        let parse_fn: ParseFn = self.parse_fn.take().unwrap_or_else(|| {
            #[cfg(feature = "i18n")]
            if let Some(ref loc) = self.locale.i18n_locale {
                let loc = loc.clone();
                let cal = self.locale.calendar_system;
                return Rc::new(move |raw: &str| crate::i18n::parse_localized_date(raw, &loc, cal));
            }
            Rc::new(CivilDate::parse_flexible)
        });

        let selected = self.state.calendar.selected();
        let open = self.state.open.get();
        let parse_err = self.state.parse_error.get();

        // Sync formatted text into `input` on initial mount, external `selected`
        // updates, or runtime locale/calendar switches (only when the text box
        // still matches the previously synced formatted string so user edits
        // are never clobbered).
        if self.editable {
            let (formatted_once, last_synced) = self.state.sync_tracker.get();
            let expected = selected.map(|d| format_fn(d)).unwrap_or_default();
            let current_text = self.state.input.get_untracked();
            let matches_last_synced_text =
                self.state.last_formatted_text.borrow().as_deref() == Some(current_text.as_str());
            let needs_sync = (!formatted_once
                && current_text == selected.map(CivilDate::format_iso).unwrap_or_default())
                || last_synced != selected
                || (matches_last_synced_text && current_text != expected);
            if needs_sync {
                if current_text != expected {
                    self.state.input.sync(&expected);
                }
                self.state.sync_tracker.set((true, selected));
                *self.state.last_formatted_text.borrow_mut() = Some(expected);
            } else if !formatted_once {
                self.state.sync_tracker.set((true, selected));
            }
        }

        let effective_validation = match parse_err {
            Some(msg) => ValidationResult::Error(msg),
            None => std::mem::replace(&mut self.validation, ValidationResult::Valid),
        };

        let base_key = self.key.take().unwrap_or_else(|| {
            claim_scoped_key(&format!("date-picker-{:?}", self.state.open.id()), None)
        });
        let explicit_cal_style = explicit_theme.then(|| td.calendar_style(control_size));
        let explicit_popover_shadow =
            (explicit_theme && td.popover_shadow.softness > 0.0).then_some(td.popover_shadow);
        let popover_surface = if explicit_theme {
            PopoverSurface::Bare
        } else {
            PopoverSurface::Themed
        };
        let popover_content = {
            let state = self.state.clone();
            let constraints = self.constraints.clone();
            let today = self.today;
            let locale = self.locale.clone();
            let show_today = self.show_today;
            let clearable = self.clearable;
            let on_change = self.on_change.clone();
            let format_fn = format_fn.clone();
            let cal_key = format!("{base_key}-calendar");
            let comp_key = format!("{base_key}-popover-cal");
            Rc::new(move || {
                let state = state.clone();
                let constraints = constraints.clone();
                let locale = locale.clone();
                let on_change = on_change.clone();
                let format_fn = format_fn.clone();
                let cal_key = cal_key.clone();
                let cal_style = explicit_cal_style.clone();
                crate::component(comp_key.clone(), move || {
                    let state_for_change = state.clone();
                    let on_change_cb = on_change.clone();
                    let format_cb = format_fn.clone();
                    let mut cal = calendar(state.calendar())
                        .key(cal_key.clone())
                        .size(control_size)
                        .constraints_shared(constraints.clone())
                        .locale(locale.clone())
                        .show_today(show_today)
                        .show_clear(clearable)
                        .framed(cal_style.is_some())
                        .on_change(move |picked| {
                            let text = picked.map(|d| format_cb(d)).unwrap_or_default();
                            state_for_change.input.set(&text);
                            state_for_change.clear_error();
                            state_for_change.sync_tracker.set((true, picked));
                            *state_for_change.last_formatted_text.borrow_mut() = Some(text);
                            state_for_change.open.set(false);
                            if let Some(ref cb) = on_change_cb {
                                cb(picked);
                            }
                        });
                    if let Some(ref style) = cal_style {
                        cal = cal.with_style_override(style.clone());
                    }
                    if let Some(t) = today {
                        cal = cal.today(t);
                    }
                    let view = cal.build();
                    if let Some(shadow) = explicit_popover_shadow {
                        view.with_style(move |s| {
                            s.shadow(shadow.softness, shadow.color, shadow.offset)
                        })
                    } else {
                        view
                    }
                })
            }) as Rc<dyn Fn() -> View>
        };

        if self.editable {
            self.build_editable(
                td.input_theme,
                base_key,
                width,
                control_size,
                icons,
                format_fn,
                parse_fn,
                effective_validation,
                popover_surface,
                popover_content,
            )
        } else {
            self.build_button_trigger(
                &td,
                base_key,
                width,
                control_size,
                icons,
                selected,
                open,
                format_fn,
                effective_validation,
                popover_surface,
                popover_content,
            )
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn build_editable(
        self,
        input_theme: TextInputThemeData,
        base_key: String,
        width: f32,
        control_size: ControlSize,
        icons: WidgetIcons,
        format_fn: FormatFn,
        parse_fn: ParseFn,
        validation: ValidationResult,
        popover_surface: PopoverSurface,
        popover_content: Rc<dyn Fn() -> View>,
    ) -> View {
        let state = self.state.clone();
        let constraints = self.constraints.clone();
        let clearable = self.clearable;
        let on_change = self.on_change.clone();
        let format_for_commit = format_fn.clone();
        let parse_for_commit = parse_fn.clone();

        let commit_text: Rc<dyn Fn(&str)> = Rc::new(move |raw: &str| {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                if clearable {
                    let changed = state.calendar.selected_untracked().is_some();
                    state.calendar.clear();
                    state.input.sync("");
                    state.clear_error();
                    state.sync_tracker.set((true, None));
                    *state.last_formatted_text.borrow_mut() = Some(String::new());
                    if changed && let Some(ref cb) = on_change {
                        cb(None);
                    }
                } else {
                    let restored = state
                        .calendar
                        .selected_untracked()
                        .map(|d| format_for_commit(d))
                        .unwrap_or_default();
                    state.input.sync(&restored);
                    *state.last_formatted_text.borrow_mut() = Some(restored);
                    state.clear_error();
                }
                return;
            }

            let Some(parsed) = parse_for_commit(trimmed) else {
                #[cfg(feature = "i18n")]
                let msg = crate::i18n::try_t("lumina-date-picker-invalid")
                    .unwrap_or_else(|| "Enter a valid date".to_string());
                #[cfg(not(feature = "i18n"))]
                let msg = "Enter a valid date";
                state.set_error(raw, msg);
                return;
            };

            if constraints.is_disabled(parsed) {
                let is_range = constraints.min_date.is_some_and(|m| parsed < m)
                    || constraints.max_date.is_some_and(|m| parsed > m);
                #[cfg(feature = "i18n")]
                let msg = if is_range {
                    crate::i18n::try_t("lumina-date-picker-out-of-range")
                        .unwrap_or_else(|| "Date is outside the allowed range".to_string())
                } else {
                    crate::i18n::try_t("lumina-date-picker-unavailable")
                        .unwrap_or_else(|| "Date is unavailable".to_string())
                };
                #[cfg(not(feature = "i18n"))]
                let msg = if is_range {
                    "Date is outside the allowed range"
                } else {
                    "Date is unavailable"
                };
                state.set_error(raw, msg);
                return;
            }

            let changed = state.calendar.selected_untracked() != Some(parsed);
            let formatted = format_for_commit(parsed);
            state.calendar.set_selected(Some(parsed));
            state.input.sync(&formatted);
            state.clear_error();
            state.sync_tracker.set((true, Some(parsed)));
            *state.last_formatted_text.borrow_mut() = Some(formatted);
            if changed && let Some(ref cb) = on_change {
                cb(Some(parsed));
            }
        });

        let submit_cb = commit_text.clone();
        let blur_cb = commit_text.clone();
        let on_blur = self.on_blur.clone();
        let input_for_blur = self.state.input.clone();
        let state_for_change = self.state.clone();

        let mut field = text_input(&self.state.input)
            .key(format!("{base_key}-input"))
            .theme_data(input_theme)
            .size(control_size)
            .placeholder(&self.placeholder)
            .disabled(self.disabled)
            .consume_vertical_arrows(false)
            .trailing_icon(icons.calendar)
            .validation(validation)
            .on_change(move |raw| {
                if state_for_change.parse_error.get_untracked().is_some()
                    && state_for_change.error_source.borrow().as_deref() != Some(raw)
                {
                    state_for_change.clear_error();
                }
            })
            .on_submit(move |raw| submit_cb(raw))
            .on_blur(move || {
                blur_cb(&input_for_blur.get_untracked());
                if let Some(ref cb) = on_blur {
                    cb();
                }
            });

        if !self.disabled {
            let state_toggle = self.state.clone();
            field = field.on_trailing_icon("Open calendar", move || {
                let next = !state_toggle.open.get_untracked();
                state_toggle.set_open(next);
            });
        }

        let input_view = field.build().with_style(|s| s.width_percent(100.0));

        let mut anchor = View::new()
            .key(base_key)
            .style(Style::new().column().width(width).flex_shrink(0.0))
            .child(input_view);

        if !self.disabled {
            let state_for_key = self.state.clone();
            let registration = OverlayRegistration::Popover(PopoverRegistration {
                visible: self.state.open.clone(),
                content: popover_content,
                placement: self.placement,
                offset: 6.0,
                flip: true,
                dismiss_on_outside: true,
                dismiss_on_escape: true,
                trap_focus: true,
                blocks_pointer: true,
                match_anchor_width: false,
                surface: popover_surface,
                control_size,
                theme_scope: crate::theme::current_scoped_theme(),
            });
            anchor = anchor
                .user_data(registration)
                .on_key_down(move |event: &KeyEvent| {
                    let KeyEvent::Down { key, .. } = event else {
                        return EventResult::Propagate;
                    };
                    if *key == Key::Down && !state_for_key.open.get_untracked() {
                        state_for_key.set_open(true);
                        return EventResult::Consume;
                    }
                    EventResult::Propagate
                });
        }

        anchor
    }

    #[allow(clippy::too_many_arguments)]
    fn build_button_trigger(
        self,
        td: &DatePickerThemeData,
        base_key: String,
        width: f32,
        control_size: ControlSize,
        icons: WidgetIcons,
        selected: Option<CivilDate>,
        open: bool,
        format_fn: FormatFn,
        validation: ValidationResult,
        popover_surface: PopoverSurface,
        popover_content: Rc<dyn Fn() -> View>,
    ) -> View {
        let density = td.density;
        let resolved = td.sizes.get(control_size);
        let height = resolved
            .metrics
            .resolve_dimension(td.input_height, density)
            .round();
        let pad_h = (td.padding_horizontal * density).round();
        let has_validation = !validation.is_valid();

        let border_color = match &validation {
            ValidationResult::Error(_) => td.error,
            ValidationResult::Warning(_) => td.warning,
            ValidationResult::Valid => td.border_color,
        };
        let bg = td.background;

        let display_text = selected
            .map(|d| format_fn(d))
            .unwrap_or_else(|| self.placeholder.clone());
        let text_color = if selected.is_some() {
            td.text
        } else {
            td.text_tertiary
        };

        let label_view = View::new()
            .text(&display_text)
            .typography(resolved.font)
            .text_color(text_color)
            .text_overflow(TextOverflow::Ellipsis)
            .style(
                Style::new()
                    .flex_grow(1.0)
                    .min_width(0.0)
                    .overflow(Overflow::Hidden)
                    .pointer_events(false),
            )
            .a11y_hidden(true);

        let icon_view = icon(icons.calendar)
            .size(resolved.font.size)
            .color(td.text_secondary)
            .build()
            .with_style(|s| s.flex_shrink(0.0).pointer_events(false))
            .a11y_hidden(true);

        let mut trigger_style = Style::new()
            .width(width)
            .height(height)
            .flex_shrink(0.0)
            .row()
            .align(AlignItems::Center)
            .justify(JustifyContent::SpaceBetween)
            .gap(Space::Px(td.spacing_sm * density))
            .padding_inline_start(Space::Px(pad_h))
            .padding_inline_end(Space::Px(pad_h))
            .border(td.border_width, border_color)
            .corner_radius(Radius::Px(td.corner_radius));
        trigger_style = match &td.trigger_gloss {
            Some(gloss) => gloss.apply(trigger_style),
            None => trigger_style.background(bg),
        };

        if self.disabled {
            trigger_style = trigger_style.opacity(0.5);
        } else {
            trigger_style = trigger_style.cursor(CursorStyle::Pointer);
        }

        let mut trigger = View::new()
            .style(trigger_style)
            .role(Role::ComboBox)
            .label(self.label.as_deref().unwrap_or("Date"))
            .a11y_value(&display_text)
            .a11y_expanded(open)
            .a11y_has_popup(HasPopup::Grid)
            .a11y_disabled(self.disabled)
            .children(vec![label_view, icon_view]);

        if let Some(msg) = validation.message() {
            trigger = trigger.a11y_description(msg);
        }

        if !self.disabled {
            let focus_border = match &validation {
                ValidationResult::Error(_) => td.error,
                ValidationResult::Warning(_) => td.warning,
                ValidationResult::Valid => td.primary,
            };
            let focus_ring_color = match &validation {
                ValidationResult::Error(_) => td.error.with_alpha(0.4),
                ValidationResult::Warning(_) => td.warning.with_alpha(0.4),
                ValidationResult::Valid => td.focus_color,
            };
            let state_key = self.state.clone();
            let clearable = self.clearable;
            let on_change = self.on_change.clone();

            let hover_override = if td.trigger_gloss.is_some() {
                StyleOverride::new().brightness(0.05)
            } else {
                StyleOverride::new().background_overlay(td.hover_overlay)
            };
            trigger = focus_on_itself_with(
                trigger
                    .focusable(true)
                    .tab_index(0)
                    .hover_style(hover_override),
                td.focus_style,
                td.focus_width,
                focus_ring_color,
                td.focus_offset,
                Some(StyleOverride::new().border_color(focus_border)),
                false,
            )
            .on_key_down(move |event: &KeyEvent| {
                let KeyEvent::Down { key, .. } = event else {
                    return EventResult::Propagate;
                };
                match *key {
                    Key::Enter | Key::Space | Key::Down => {
                        let next = !state_key.open.get_untracked();
                        state_key.set_open(next);
                        EventResult::Consume
                    }
                    Key::Backspace | Key::Delete
                        if clearable && !state_key.open.get_untracked() =>
                    {
                        if state_key.calendar.selected_untracked().is_some() {
                            state_key.set(None);
                            if let Some(ref cb) = on_change {
                                cb(None);
                            }
                        }
                        EventResult::Consume
                    }
                    _ => EventResult::Propagate,
                }
            });
            if let Some(cb) = self.on_blur {
                trigger = trigger.on_blur(move || {
                    cb();
                    EventResult::Propagate
                });
            }

            trigger = Popover::new(&self.state.open)
                .key(base_key.clone())
                .trigger(trigger)
                .placement(self.placement)
                .surface(popover_surface)
                .trap_focus(true)
                .content(move || popover_content())
                .build();
        } else {
            trigger = trigger.key(base_key.clone());
        }

        if has_validation {
            let val_key = claim_scoped_key(&format!("__date_picker_validation_{base_key}"), None);
            let drawer = validation_message_drawer(
                &val_key,
                &validation,
                td.error,
                td.warning,
                td.error_font,
            );
            View::new()
                .style(Style::new().column().width(width).gap(Space::Px(0.0)))
                .children(vec![trigger, drawer])
        } else {
            trigger
        }
    }
}

impl From<DatePicker> for View {
    fn from(picker: DatePicker) -> Self {
        picker.build()
    }
}
