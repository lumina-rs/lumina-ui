//! Inline calendar grid widget supporting single-date and date-range selection.

use std::rc::Rc;

use lumina::a11y::Live;
use lumina::{
    AlignItems, Color, CursorStyle, EventResult, FontWeight, JustifyContent, Key, KeyEvent, Radius,
    Role, Signal, Space, Style, StyleOverride, TextAlign, View,
};

use crate::icons::WidgetIcons;
use crate::theme::{
    CalendarRangeStyle, CalendarTheme, ControlShape, ControlSize, FocusIndicatorStyle, StyledText,
    TextMetrics, Theme, ThemeContext, best_ink, current_control_size,
};
use crate::widgets::claim_scoped_key;
use crate::widgets::focus::focus_on_itself;
use crate::widgets::icon::icon;

use super::{CalendarLocale, CivilDate, DateRange, Weekday, YearMonth};

/// Number of years shown per page in [`CalendarView::Years`].
pub(super) const YEARS_PER_PAGE: i32 = 12;

/// Active navigation view inside a [`Calendar`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum CalendarView {
    /// 6×7 day grid for a single month.
    #[default]
    Days,
    /// 3×4 grid of the 12 months in the viewed year.
    Months,
    /// 3×4 grid of 12 years for rapid decade jumps.
    Years,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SelectionMode {
    Single,
    Range,
}

/// Persistent reactive state for [`calendar`].
///
/// Store on app state (or in [`StateStore`](crate::StateStore) /
/// [`component_state`](crate::component_state)) so selection, displayed month,
/// drill-down view, and roving keyboard focus survive rebuilds.
#[derive(Clone)]
pub struct CalendarState {
    mode: SelectionMode,
    /// Single mode: selected date. Range mode: range start (anchor) date.
    selected: Signal<Option<CivilDate>>,
    /// Range mode only: range end date (`None` while choosing the second endpoint).
    range_end: Signal<Option<CivilDate>>,
    /// Range mode only: live pointer-hovered date for previewing a pending span.
    hovered: Signal<Option<CivilDate>>,
    /// Currently displayed month and year.
    viewing: Signal<YearMonth>,
    /// Exact civil date inside the currently viewed month (supports
    /// non-Gregorian month boundaries that do not align with Gregorian months).
    #[cfg(feature = "i18n")]
    viewing_anchor: Signal<CivilDate>,
    /// Date holding roving keyboard focus (`tab_index == 0`) inside the grid.
    focused_date: Signal<CivilDate>,
    /// Active drill-down view (`Days` / `Months` / `Years`).
    view: Signal<CalendarView>,
}

impl CalendarState {
    /// Creates single-date calendar state with an optional initial selection.
    ///
    /// Displays `initial`'s month when `Some`, or [`CivilDate::today_utc()`]'s
    /// month when `None`.
    pub fn new(initial: Option<CivilDate>) -> Self {
        let anchor = initial.unwrap_or_else(CivilDate::today_utc);
        Self {
            mode: SelectionMode::Single,
            selected: Signal::new(initial),
            range_end: Signal::new(None),
            hovered: Signal::new(None),
            viewing: Signal::new(anchor.year_month()),
            #[cfg(feature = "i18n")]
            viewing_anchor: Signal::new(anchor),
            focused_date: Signal::new(anchor),
            view: Signal::new(CalendarView::Days),
        }
    }

    /// Creates single-date calendar state with no selection, initially viewing `month`.
    pub fn empty(month: YearMonth) -> Self {
        let anchor = month.first_day();
        Self {
            mode: SelectionMode::Single,
            selected: Signal::new(None),
            range_end: Signal::new(None),
            hovered: Signal::new(None),
            viewing: Signal::new(month),
            #[cfg(feature = "i18n")]
            viewing_anchor: Signal::new(anchor),
            focused_date: Signal::new(anchor),
            view: Signal::new(CalendarView::Days),
        }
    }

    /// Creates date-range calendar state with optional initial endpoints.
    pub fn range(start: Option<CivilDate>, end: Option<CivilDate>) -> Self {
        let (norm_start, norm_end) = match (start, end) {
            (Some(a), Some(b)) => {
                let r = DateRange::new(a, b);
                (Some(r.start()), Some(r.end()))
            }
            (Some(a), None) => (Some(a), None),
            (None, Some(b)) => (Some(b), None),
            (None, None) => (None, None),
        };
        let anchor = norm_start.unwrap_or_else(CivilDate::today_utc);
        Self {
            mode: SelectionMode::Range,
            selected: Signal::new(norm_start),
            range_end: Signal::new(norm_end),
            hovered: Signal::new(None),
            viewing: Signal::new(anchor.year_month()),
            #[cfg(feature = "i18n")]
            viewing_anchor: Signal::new(anchor),
            focused_date: Signal::new(anchor),
            view: Signal::new(CalendarView::Days),
        }
    }

    /// Returns whether this state is configured for date-range selection.
    pub fn is_range_mode(&self) -> bool {
        self.mode == SelectionMode::Range
    }

    /// Returns the selected date in single mode (or range start in range mode),
    /// subscribing the current reactive scope.
    pub fn selected(&self) -> Option<CivilDate> {
        self.selected.get()
    }

    /// Returns the selected date without reactive tracking.
    pub fn selected_untracked(&self) -> Option<CivilDate> {
        self.selected.get_untracked()
    }

    /// Returns the reactive selected-date signal.
    pub fn selected_signal(&self) -> Signal<Option<CivilDate>> {
        self.selected.clone()
    }

    /// Sets the selected date (and shifts the displayed month and focus to it
    /// when `Some`).
    pub fn set_selected(&self, date: Option<CivilDate>) {
        self.selected.set(date);
        if self.mode == SelectionMode::Range {
            self.range_end.set(None);
            self.hovered.set(None);
        }
        if let Some(d) = date {
            self.viewing.set(d.year_month());
            #[cfg(feature = "i18n")]
            self.viewing_anchor.set(d);
            self.focused_date.set(d);
        }
    }

    /// Synchronizes the selected date with an external model without redundant
    /// signal writes.
    pub fn sync(&self, date: Option<CivilDate>) {
        if self.selected.get_untracked() == date {
            return;
        }
        self.set_selected(date);
    }

    /// Returns the completed [`DateRange`] in range mode, subscribing the
    /// current reactive scope.
    pub fn selected_range(&self) -> Option<DateRange> {
        match (self.selected.get(), self.range_end.get()) {
            (Some(a), Some(b)) => Some(DateRange::new(a, b)),
            _ => None,
        }
    }

    /// Returns the completed [`DateRange`] without reactive tracking.
    pub fn selected_range_untracked(&self) -> Option<DateRange> {
        match (
            self.selected.get_untracked(),
            self.range_end.get_untracked(),
        ) {
            (Some(a), Some(b)) => Some(DateRange::new(a, b)),
            _ => None,
        }
    }

    /// Returns the range anchor (first endpoint) in range mode.
    pub fn range_start(&self) -> Option<CivilDate> {
        self.selected.get()
    }

    /// Returns the second endpoint in range mode (`None` while picking).
    pub fn range_end(&self) -> Option<CivilDate> {
        self.range_end.get()
    }

    /// Sets the selected date range (jumping the displayed month to `start`
    /// when `Some`).
    pub fn set_range(&self, range: Option<DateRange>) {
        match range {
            Some(r) => {
                self.selected.set(Some(r.start()));
                self.range_end.set(Some(r.end()));
                self.hovered.set(None);
                self.viewing.set(r.start().year_month());
                #[cfg(feature = "i18n")]
                self.viewing_anchor.set(r.start());
                self.focused_date.set(r.start());
            }
            None => {
                self.selected.set(None);
                self.range_end.set(None);
                self.hovered.set(None);
            }
        }
    }

    /// Synchronizes the selected range with an external model without redundant
    /// signal writes.
    pub fn sync_range(&self, range: Option<DateRange>) {
        if self.selected_range_untracked() == range {
            return;
        }
        self.set_range(range);
    }

    /// Clears any selection (single date or range).
    pub fn clear(&self) {
        self.selected.set(None);
        self.range_end.set(None);
        self.hovered.set(None);
    }

    /// Returns the currently displayed [`YearMonth`], subscribing the current
    /// reactive scope.
    pub fn viewing(&self) -> YearMonth {
        self.viewing.get()
    }

    /// Sets the displayed [`YearMonth`] and clamps roving focus into it.
    pub fn set_viewing(&self, month: YearMonth) {
        self.viewing.set(month);
        #[cfg(feature = "i18n")]
        self.viewing_anchor.set(month.first_day());
        let current_focus = self.focused_date.get_untracked();
        if current_focus.year_month() != month {
            let clamped_day = current_focus.day().min(month.days_in_month());
            if let Some(d) = CivilDate::new(month.year(), month.month(), clamped_day) {
                self.focused_date.set(d);
            }
        }
    }

    #[cfg(feature = "i18n")]
    pub(crate) fn viewing_anchor_untracked(&self) -> CivilDate {
        self.viewing_anchor.get_untracked()
    }

    #[cfg(feature = "i18n")]
    pub(crate) fn set_viewing_anchor(
        &self,
        anchor: CivilDate,
        calendar: crate::i18n::CalendarSystem,
    ) {
        self.viewing_anchor.set(anchor);
        self.viewing.set(anchor.year_month());
        let current_focus = self.focused_date.get_untracked();
        if !crate::i18n::calendar_ops::same_calendar_month(current_focus, anchor, calendar) {
            self.focused_date.set(anchor);
        }
    }

    /// Returns the active [`CalendarView`] (`Days`, `Months`, or `Years`).
    pub fn view(&self) -> CalendarView {
        self.view.get()
    }

    /// Sets the active [`CalendarView`].
    pub fn set_view(&self, view: CalendarView) {
        self.view.set(view);
    }

    /// Returns the date holding roving keyboard focus.
    pub fn focused_date(&self) -> CivilDate {
        self.focused_date.get()
    }

    /// Moves roving keyboard focus to `date`, switching the displayed month if
    /// `date` lies outside it.
    pub fn set_focused_date(&self, date: CivilDate) {
        self.focused_date.set(date);
        #[cfg(feature = "i18n")]
        self.viewing_anchor.set(date);
        if self.viewing.get_untracked() != date.year_month() {
            self.viewing.set(date.year_month());
        }
    }

    /// Jumps the calendar to `date` in [`CalendarView::Days`] without changing
    /// the selection.
    pub fn jump_to(&self, date: CivilDate) {
        self.viewing.set(date.year_month());
        #[cfg(feature = "i18n")]
        self.viewing_anchor.set(date);
        self.focused_date.set(date);
        self.view.set(CalendarView::Days);
    }

    /// Applies a user day activation (click or Enter/Space) and returns the
    /// resulting single-date or completed range change for callbacks.
    pub(crate) fn activate_date(&self, date: CivilDate) -> (Option<CivilDate>, Option<DateRange>) {
        self.focused_date.set(date);
        #[cfg(feature = "i18n")]
        self.viewing_anchor.set(date);
        if self.viewing.get_untracked() != date.year_month() {
            self.viewing.set(date.year_month());
        }
        match self.mode {
            SelectionMode::Single => {
                self.selected.set(Some(date));
                (Some(date), None)
            }
            SelectionMode::Range => {
                let start = self.selected.get_untracked();
                let end = self.range_end.get_untracked();
                match (start, end) {
                    (Some(a), None) => {
                        let range = DateRange::new(a, date);
                        self.selected.set(Some(range.start()));
                        self.range_end.set(Some(range.end()));
                        self.hovered.set(None);
                        (Some(range.start()), Some(range))
                    }
                    _ => {
                        self.selected.set(Some(date));
                        self.range_end.set(None);
                        self.hovered.set(None);
                        (Some(date), None)
                    }
                }
            }
        }
    }
}

/// Resolved theme snapshot for a [`Calendar`] build.
#[derive(Clone)]
pub(crate) struct CalendarStyle {
    pub(super) header_font: TextMetrics,
    pub(super) weekday_font: TextMetrics,
    pub(super) day_font: TextMetrics,
    pub(super) cell_size: f32,
    pub(super) cell_gap: f32,
    pub(super) cell_radius: f32,
    pub(super) container_padding: f32,
    pub(super) container_radius: f32,
    pub(super) section_gap: f32,
    pub(super) background: Color,
    pub(super) border_color: Color,
    pub(super) border_width: f32,
    pub(super) text: Color,
    pub(super) weekday_color: Color,
    pub(super) outside_month_text: Color,
    pub(super) selected_bg: Color,
    pub(super) selected_text: Color,
    pub(super) range_bg: Color,
    pub(super) range_text: Color,
    pub(super) today_border: Color,
    pub(super) hover_bg: Color,
    pub(super) divider_color: Color,
    pub(super) accent: Color,
    pub(super) disabled_opacity: f32,
    pub(super) range_style: CalendarRangeStyle,
    pub(super) focus_style: FocusIndicatorStyle,
    pub(super) focus_width: f32,
    pub(super) focus_offset: f32,
    pub(super) focus_color: Color,
    pub(super) icons: WidgetIcons,
}

impl CalendarStyle {
    pub(crate) fn from_theme(theme: &dyn Theme, control_size: ControlSize) -> Self {
        let cal: CalendarTheme = theme.calendar();
        cal.debug_validate();

        let colors = theme.colors();
        let spacing = theme.spacing();
        let radii = theme.radii();
        let focus = theme.focus_ring();
        let density = theme.density().scale;
        let cs = theme.control_size_metrics(control_size);

        let cell_size = cs
            .resolve_dimension(cal.cell_size, density)
            .max(24.0)
            .round();
        let cell_gap = (cal.cell_gap * density).max(0.0).round();
        let cell_radius = cal
            .cell_radius
            .unwrap_or_else(|| match theme.control_shape() {
                ControlShape::Pill => cell_size / 2.0,
                ControlShape::Sharp => 0.0,
                ControlShape::Rounded { .. } | ControlShape::Squircle { .. } => {
                    radii.sm.min(cell_size / 2.0)
                }
            });

        let header_font = cs.resolve_font(theme, theme.text_style(cal.header_text));
        let weekday_font = cs.resolve_font(theme, theme.text_style(cal.weekday_text));
        let day_font = cs.resolve_font(theme, theme.text_style(cal.day_text));

        let selected_bg = cal.selected_background.unwrap_or(colors.primary);
        let selected_text = cal.selected_text.unwrap_or_else(|| best_ink(selected_bg));

        Self {
            header_font,
            weekday_font,
            day_font,
            cell_size,
            cell_gap,
            cell_radius,
            container_padding: cal.container_padding.unwrap_or(spacing.md) * density,
            container_radius: cal.container_radius.unwrap_or(radii.md),
            section_gap: (spacing.sm * density).round(),
            background: cal.background.unwrap_or(colors.surface_elevated),
            border_color: cal.border_color.unwrap_or(colors.divider),
            border_width: cal.border_width,
            text: colors.text,
            weekday_color: cal.weekday_color.unwrap_or(colors.text_secondary),
            outside_month_text: cal.outside_month_text.unwrap_or(colors.text_tertiary),
            selected_bg,
            selected_text,
            range_bg: cal.range_background.unwrap_or(colors.selection),
            range_text: cal.range_text.unwrap_or(colors.text),
            today_border: cal.today_border_color.unwrap_or(colors.primary),
            hover_bg: cal.hover_background.unwrap_or(colors.hover_overlay),
            divider_color: colors.divider,
            accent: colors.primary,
            disabled_opacity: cal.disabled_opacity.clamp(0.05, 1.0),
            range_style: cal.range_style,
            focus_style: focus.style,
            focus_width: focus.width,
            focus_offset: focus.offset,
            focus_color: focus.color,
            icons: theme.widget_icons().unwrap_or_else(WidgetIcons::glyphs),
        }
    }

    pub(super) fn grid_width(&self) -> f32 {
        self.cell_size * 7.0 + self.cell_gap * 6.0
    }
}

/// Shared constraint predicate for [`Calendar`].
#[derive(Clone)]
pub(crate) struct DateConstraints {
    pub min_date: Option<CivilDate>,
    pub max_date: Option<CivilDate>,
    pub disabled_date: Option<Rc<dyn Fn(CivilDate) -> bool>>,
}

impl DateConstraints {
    pub(crate) fn is_disabled(&self, date: CivilDate) -> bool {
        if let Some(min) = self.min_date
            && date < min
        {
            return true;
        }
        if let Some(max) = self.max_date
            && date > max
        {
            return true;
        }
        if let Some(ref pred) = self.disabled_date
            && pred(date)
        {
            return true;
        }
        false
    }

    pub(crate) fn is_month_out_of_bounds(&self, ym: YearMonth) -> bool {
        if let Some(min) = self.min_date
            && ym.last_day() < min
        {
            return true;
        }
        if let Some(max) = self.max_date
            && ym.first_day() > max
        {
            return true;
        }
        false
    }

    pub(crate) fn is_year_out_of_bounds(&self, year: i32) -> bool {
        if let Some(min) = self.min_date
            && year < min.year()
        {
            return true;
        }
        if let Some(max) = self.max_date
            && year > max.year()
        {
            return true;
        }
        false
    }

    #[cfg(feature = "i18n")]
    pub(crate) fn is_span_out_of_bounds(&self, first_day: CivilDate, last_day: CivilDate) -> bool {
        if let Some(min) = self.min_date
            && last_day < min
        {
            return true;
        }
        if let Some(max) = self.max_date
            && first_day > max
        {
            return true;
        }
        false
    }
}

/// Creates an inline calendar widget bound to persistent [`CalendarState`].
pub fn calendar(state: &CalendarState) -> Calendar {
    Calendar::new(state)
}

/// Builder for [`calendar`].
pub struct Calendar {
    state: CalendarState,
    key: Option<String>,
    size: Option<ControlSize>,
    constraints: DateConstraints,
    today: Option<CivilDate>,
    locale: CalendarLocale,
    locale_explicit: bool,
    #[cfg(feature = "i18n")]
    calendar_system: Option<crate::i18n::CalendarSystem>,
    show_today: bool,
    show_clear: bool,
    framed: bool,
    disabled: bool,
    label: Option<String>,
    style_override: Option<CalendarStyle>,
    on_change: Option<Rc<dyn Fn(Option<CivilDate>)>>,
    on_range_change: Option<Rc<dyn Fn(Option<DateRange>)>>,
}

impl Calendar {
    fn new(state: &CalendarState) -> Self {
        Self {
            state: state.clone(),
            key: None,
            size: None,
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
            show_today: false,
            show_clear: false,
            framed: true,
            disabled: false,
            label: None,
            style_override: None,
            on_change: None,
            on_range_change: None,
        }
    }

    /// Sets a stable key prefix for this calendar and its roving focus cells.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Overrides the ambient [`ControlSize`] for cell dimensions and typography.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = Some(size);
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

    /// Sets a predicate returning `true` for dates that cannot be selected
    /// (e.g., weekends or blackout dates).
    pub fn disabled_date<F: Fn(CivilDate) -> bool + 'static>(mut self, f: F) -> Self {
        self.constraints.disabled_date = Some(Rc::new(f));
        self
    }

    /// Overrides the date highlighted as "today" (defaults to
    /// [`CivilDate::today_utc()`]). Useful for deterministic tests or local-timezone dates.
    pub fn today(mut self, date: CivilDate) -> Self {
        self.today = Some(date);
        self
    }

    /// Sets custom month/weekday names, button labels, and week start.
    pub fn locale(mut self, locale: CalendarLocale) -> Self {
        self.locale = locale;
        self.locale_explicit = true;
        self
    }

    /// Sets which weekday appears in the first column (shorthand for mutating
    /// `locale.week_start`).
    pub fn week_start(mut self, weekday: Weekday) -> Self {
        self.locale.week_start = weekday;
        self
    }

    /// Sets the [`CalendarSystem`](crate::i18n::CalendarSystem) rendered by
    /// this calendar (for example Japanese, Hebrew, Persian, Hijri, Buddhist,
    /// Chinese, or Ethiopian).
    ///
    /// The selected date always stays a [`CivilDate`], so switching calendars
    /// at runtime preserves the exact selected day without data loss.
    #[cfg(feature = "i18n")]
    pub fn calendar_system(mut self, calendar: crate::i18n::CalendarSystem) -> Self {
        self.calendar_system = Some(calendar);
        self
    }

    /// Shows or hides the "Today" quick-jump action in the footer (default: `false`).
    pub fn show_today(mut self, show: bool) -> Self {
        self.show_today = show;
        self
    }

    /// Shows or hides the "Clear" action in the footer (default: `false`).
    pub fn show_clear(mut self, show: bool) -> Self {
        self.show_clear = show;
        self
    }

    /// Controls whether the calendar draws its own themed outer container
    /// (background, border, corner radius, padding). Default: `true`.
    ///
    /// Pass `false` when embedding inside a themed [`Popover`](crate::overlay::Popover)
    /// to avoid double borders and double padding.
    pub fn framed(mut self, framed: bool) -> Self {
        self.framed = framed;
        self
    }

    /// Disables all interaction on the calendar.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the accessible label for the calendar region (default: `"Calendar"`).
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Applies an explicit theme instead of the ambient theme context.
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        let cs = self.size.unwrap_or_else(current_control_size);
        self.style_override = Some(CalendarStyle::from_theme(theme, cs));
        self
    }

    /// Callback fired when the selected date changes (or is cleared to `None`).
    pub fn on_change<F: Fn(Option<CivilDate>) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Callback fired in range mode when a complete [`DateRange`] is selected
    /// or cleared.
    pub fn on_range_change<F: Fn(Option<DateRange>) + 'static>(mut self, f: F) -> Self {
        self.on_range_change = Some(Rc::new(f));
        self
    }

    #[cfg(feature = "overlays")]
    pub(crate) fn constraints_shared(mut self, constraints: DateConstraints) -> Self {
        self.constraints = constraints;
        self
    }

    #[cfg(feature = "overlays")]
    pub(crate) fn with_style_override(mut self, style: CalendarStyle) -> Self {
        self.style_override = Some(style);
        self
    }

    /// Builds the calendar [`View`].
    pub fn build(mut self) -> View {
        let control_size = self.size.unwrap_or_else(current_control_size);
        let cs = self.style_override.take().unwrap_or_else(|| {
            let theme = ThemeContext::current_theme();
            CalendarStyle::from_theme(&*theme, control_size)
        });

        let cal_key = self.key.take().unwrap_or_else(|| {
            claim_scoped_key(&format!("calendar-{:?}", self.state.selected.id()), None)
        });
        let today = self.today.unwrap_or_else(CivilDate::today_utc);
        let is_rtl = crate::current_direction().is_rtl();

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

        // Reactive reads so view switches, month steps, selection, and roving
        // focus rebuild the calendar subtree automatically.
        let view_mode = self.state.view.get();
        let viewing = self.state.viewing.get();
        #[cfg(feature = "i18n")]
        let viewing_anchor = self.state.viewing_anchor.get();
        let selected = self.state.selected.get();
        let range_end = self.state.range_end.get();
        let hovered = if self.state.is_range_mode() {
            self.state.hovered.get()
        } else {
            None
        };
        let focused_date = self.state.focused_date.get();

        let grid_width = cs.grid_width();
        #[cfg(feature = "i18n")]
        let header = if let Some(ref i18n_loc) = self.locale.i18n_locale {
            self.build_localized_header(
                &cal_key,
                &cs,
                view_mode,
                viewing_anchor,
                i18n_loc,
                self.locale.calendar_system,
            )
        } else {
            self.build_header(&cal_key, &cs, view_mode, viewing)
        };
        #[cfg(not(feature = "i18n"))]
        let header = self.build_header(&cal_key, &cs, view_mode, viewing);

        let (body, active_cell_key) = match view_mode {
            CalendarView::Days => self.build_days_view(
                &cal_key,
                &cs,
                viewing,
                #[cfg(feature = "i18n")]
                viewing_anchor,
                selected,
                range_end,
                hovered,
                focused_date,
                today,
                is_rtl,
            ),
            CalendarView::Months => {
                #[cfg(feature = "i18n")]
                if let Some(ref i18n_loc) = self.locale.i18n_locale {
                    super::localized_calendar::build_localized_months_view(
                        &self.state,
                        &self.constraints,
                        self.disabled,
                        &cal_key,
                        &cs,
                        viewing_anchor,
                        i18n_loc,
                        self.locale.calendar_system,
                        is_rtl,
                    )
                } else {
                    self.build_months_view(&cal_key, &cs, viewing, focused_date, is_rtl)
                }
                #[cfg(not(feature = "i18n"))]
                self.build_months_view(&cal_key, &cs, viewing, focused_date, is_rtl)
            }
            CalendarView::Years => {
                #[cfg(feature = "i18n")]
                if let Some(ref i18n_loc) = self.locale.i18n_locale {
                    super::localized_calendar::build_localized_years_view(
                        &self.state,
                        &self.constraints,
                        self.disabled,
                        &cal_key,
                        &cs,
                        viewing_anchor,
                        i18n_loc,
                        self.locale.calendar_system,
                        is_rtl,
                    )
                } else {
                    self.build_years_view(&cal_key, &cs, viewing, focused_date, is_rtl)
                }
                #[cfg(not(feature = "i18n"))]
                self.build_years_view(&cal_key, &cs, viewing, focused_date, is_rtl)
            }
        };

        // Keep keyboard focus synchronized with the active roving cell whenever
        // focus is already inside this calendar's grid.
        if !self.disabled {
            let grid_prefix = format!("{cal_key}-cell-");
            crate::register_post_build(move |ctx| {
                let inside_grid = ctx.focused().is_some_and(|f| f.starts_with(&grid_prefix));
                if inside_grid && ctx.focused() != Some(active_cell_key.as_str()) {
                    ctx.set_focused(Some(active_cell_key.clone()));
                }
            });
        }

        let mut sections = vec![header, body];
        if self.show_today || self.show_clear {
            sections.push(self.build_footer(&cal_key, &cs, today));
        }

        let mut root_style = Style::new()
            .column()
            .width(if self.framed {
                grid_width + cs.container_padding * 2.0 + cs.border_width * 2.0
            } else {
                grid_width
            })
            .flex_shrink(0.0)
            .gap(Space::Px(cs.section_gap));

        if self.framed {
            root_style = root_style
                .padding(Space::Px(cs.container_padding))
                .background(cs.background)
                .corner_radius(Radius::Px(cs.container_radius));
            if cs.border_width > 0.0 {
                root_style = root_style.border(cs.border_width, cs.border_color);
            }
        }
        if self.disabled {
            root_style = root_style.opacity(cs.disabled_opacity);
        }

        View::new()
            .key(cal_key)
            .style(root_style)
            .role(Role::Group)
            .label(self.label.as_deref().unwrap_or("Calendar"))
            .a11y_disabled(self.disabled)
            .children(sections)
    }

    #[cfg(feature = "i18n")]
    fn build_localized_header(
        &self,
        cal_key: &str,
        cs: &CalendarStyle,
        view_mode: CalendarView,
        anchor: CivilDate,
        locale: &crate::i18n::LocaleTag,
        calendar: crate::i18n::CalendarSystem,
    ) -> View {
        use crate::i18n::calendar_ops::{
            last_day_of_month, localized_year_slots, step_calendar_month, step_calendar_year,
            year_bounds,
        };
        let formatter = crate::i18n::formatter_for_locale(locale);

        let (title_text, prev_label, next_label, prev_disabled, next_disabled) = match view_mode {
            CalendarView::Days => {
                let prev = step_calendar_month(anchor, calendar, -1);
                let next = step_calendar_month(anchor, calendar, 1);
                (
                    formatter.format_month_year(anchor, calendar),
                    self.locale.prev_month_label.clone(),
                    self.locale.next_month_label.clone(),
                    self.disabled
                        || prev.is_none_or(|d| {
                            self.constraints
                                .is_span_out_of_bounds(d, last_day_of_month(d, calendar))
                        }),
                    self.disabled
                        || next.is_none_or(|d| {
                            self.constraints
                                .is_span_out_of_bounds(d, last_day_of_month(d, calendar))
                        }),
                )
            }
            CalendarView::Months => {
                let prev = step_calendar_year(anchor, calendar, -1);
                let next = step_calendar_year(anchor, calendar, 1);
                (
                    formatter.format_year(anchor, calendar),
                    self.locale.prev_year_label.clone(),
                    self.locale.next_year_label.clone(),
                    self.disabled
                        || prev.is_none_or(|d| {
                            let (first, last) = year_bounds(d, calendar);
                            self.constraints.is_span_out_of_bounds(first, last)
                        }),
                    self.disabled
                        || next.is_none_or(|d| {
                            let (first, last) = year_bounds(d, calendar);
                            self.constraints.is_span_out_of_bounds(first, last)
                        }),
                )
            }
            CalendarView::Years => {
                let (slots, range_header) =
                    localized_year_slots(anchor, locale, calendar, YEARS_PER_PAGE);
                let prev_blocked = slots.first().is_some_and(|first| {
                    self.constraints
                        .min_date
                        .is_some_and(|m| first.first_day <= m)
                });
                let next_blocked = slots.last().is_some_and(|last| {
                    self.constraints
                        .max_date
                        .is_some_and(|m| last.last_day >= m)
                });
                (
                    range_header,
                    self.locale.prev_years_label.clone(),
                    self.locale.next_years_label.clone(),
                    self.disabled || prev_blocked,
                    self.disabled || next_blocked,
                )
            }
        };

        let nav_size = cs.cell_size;
        let icon_size = (cs.day_font.size * 1.05).round();

        let prev_btn = self.nav_button(
            format!("{cal_key}-prev"),
            cs,
            nav_size,
            icon_size,
            cs.icons.chevron_left,
            &prev_label,
            prev_disabled,
            {
                let state = self.state.clone();
                move || match view_mode {
                    CalendarView::Days => {
                        if let Some(prev) = step_calendar_month(anchor, calendar, -1) {
                            state.set_viewing_anchor(prev, calendar);
                        }
                    }
                    CalendarView::Months => {
                        if let Some(prev) = step_calendar_year(anchor, calendar, -1) {
                            state.set_viewing_anchor(prev, calendar);
                        }
                    }
                    CalendarView::Years => {
                        if let Some(prev) = step_calendar_year(anchor, calendar, -YEARS_PER_PAGE) {
                            state.set_viewing_anchor(prev, calendar);
                        }
                    }
                }
            },
        );

        let next_btn = self.nav_button(
            format!("{cal_key}-next"),
            cs,
            nav_size,
            icon_size,
            cs.icons.chevron_right,
            &next_label,
            next_disabled,
            {
                let state = self.state.clone();
                move || match view_mode {
                    CalendarView::Days => {
                        if let Some(next) = step_calendar_month(anchor, calendar, 1) {
                            state.set_viewing_anchor(next, calendar);
                        }
                    }
                    CalendarView::Months => {
                        if let Some(next) = step_calendar_year(anchor, calendar, 1) {
                            state.set_viewing_anchor(next, calendar);
                        }
                    }
                    CalendarView::Years => {
                        if let Some(next) = step_calendar_year(anchor, calendar, YEARS_PER_PAGE) {
                            state.set_viewing_anchor(next, calendar);
                        }
                    }
                }
            },
        );

        let title_style = Style::new()
            .height(nav_size)
            .flex_grow(1.0)
            .min_width(0.0)
            .center()
            .padding_inline_start(Space::Px(cs.section_gap))
            .padding_inline_end(Space::Px(cs.section_gap))
            .corner_radius(Radius::Px(cs.cell_radius))
            .cursor(if self.disabled {
                CursorStyle::Default
            } else {
                CursorStyle::Pointer
            });

        let title_label = View::new()
            .text(&title_text)
            .typography(cs.header_font)
            .text_weight(FontWeight::SemiBold)
            .text_color(cs.text)
            .text_align(TextAlign::Center)
            .style(Style::new().pointer_events(false))
            .a11y_hidden(true);

        let mut title_btn = View::new()
            .key(format!("{cal_key}-title"))
            .style(title_style)
            .role(Role::Button)
            .label(&title_text)
            .live(Live::Polite)
            .a11y_disabled(self.disabled)
            .child(title_label);

        if !self.disabled {
            let state = self.state.clone();
            let toggle_view = move || {
                let next = match state.view.get_untracked() {
                    CalendarView::Days => CalendarView::Months,
                    CalendarView::Months => CalendarView::Years,
                    CalendarView::Years => CalendarView::Days,
                };
                state.view.set(next);
            };
            let toggle_key = toggle_view.clone();
            title_btn = focus_on_itself(
                title_btn
                    .focusable(true)
                    .tab_index(0)
                    .hover_style(StyleOverride::new().background(cs.hover_bg)),
                cs.focus_style,
                cs.focus_width,
                cs.focus_color,
                cs.focus_offset,
            )
            .on_click(toggle_view)
            .on_key_down(move |e: &KeyEvent| match e.key() {
                Some(Key::Enter) | Some(Key::Space) => {
                    toggle_key();
                    EventResult::Consume
                }
                _ => EventResult::Propagate,
            });
        }

        View::new()
            .style(
                Style::new()
                    .row()
                    .align(AlignItems::Center)
                    .justify(JustifyContent::SpaceBetween)
                    .gap(Space::Px(cs.cell_gap)),
            )
            .children(vec![prev_btn, title_btn, next_btn])
    }

    fn build_header(
        &self,
        cal_key: &str,
        cs: &CalendarStyle,
        view_mode: CalendarView,
        viewing: YearMonth,
    ) -> View {
        let decade_start = decade_page_start(viewing.year());

        let (title_text, prev_label, next_label, prev_disabled, next_disabled) = match view_mode {
            CalendarView::Days => {
                let prev_ym = viewing.add_months(-1);
                let next_ym = viewing.add_months(1);
                (
                    format!(
                        "{} {}",
                        self.locale.month_name(viewing.month()),
                        viewing.year()
                    ),
                    self.locale.prev_month_label.clone(),
                    self.locale.next_month_label.clone(),
                    self.disabled
                        || prev_ym.is_none_or(|ym| self.constraints.is_month_out_of_bounds(ym)),
                    self.disabled
                        || next_ym.is_none_or(|ym| self.constraints.is_month_out_of_bounds(ym)),
                )
            }
            CalendarView::Months => (
                format!("{}", viewing.year()),
                self.locale.prev_year_label.clone(),
                self.locale.next_year_label.clone(),
                self.disabled
                    || viewing
                        .year()
                        .checked_sub(1)
                        .is_none_or(|y| self.constraints.is_year_out_of_bounds(y)),
                self.disabled
                    || viewing
                        .year()
                        .checked_add(1)
                        .is_none_or(|y| self.constraints.is_year_out_of_bounds(y)),
            ),
            CalendarView::Years => {
                let end_year = decade_start.saturating_add(YEARS_PER_PAGE - 1);
                (
                    format!("{decade_start} – {end_year}"),
                    self.locale.prev_years_label.clone(),
                    self.locale.next_years_label.clone(),
                    self.disabled
                        || self
                            .constraints
                            .min_date
                            .is_some_and(|m| decade_start <= m.year()),
                    self.disabled
                        || self
                            .constraints
                            .max_date
                            .is_some_and(|m| end_year >= m.year()),
                )
            }
        };

        let nav_size = cs.cell_size;
        let icon_size = (cs.day_font.size * 1.05).round();

        let prev_btn = self.nav_button(
            format!("{cal_key}-prev"),
            cs,
            nav_size,
            icon_size,
            cs.icons.chevron_left,
            &prev_label,
            prev_disabled,
            {
                let state = self.state.clone();
                move || match view_mode {
                    CalendarView::Days => {
                        if let Some(prev) = viewing.add_months(-1) {
                            state.set_viewing(prev);
                        }
                    }
                    CalendarView::Months => {
                        if let Some(y) = viewing.year().checked_sub(1)
                            && let Some(ym) = YearMonth::new(y, viewing.month())
                        {
                            state.set_viewing(ym);
                        }
                    }
                    CalendarView::Years => {
                        if let Some(y) = viewing.year().checked_sub(YEARS_PER_PAGE)
                            && let Some(ym) = YearMonth::new(y, viewing.month())
                        {
                            state.set_viewing(ym);
                        }
                    }
                }
            },
        );

        let next_btn = self.nav_button(
            format!("{cal_key}-next"),
            cs,
            nav_size,
            icon_size,
            cs.icons.chevron_right,
            &next_label,
            next_disabled,
            {
                let state = self.state.clone();
                move || match view_mode {
                    CalendarView::Days => {
                        if let Some(next) = viewing.add_months(1) {
                            state.set_viewing(next);
                        }
                    }
                    CalendarView::Months => {
                        if let Some(y) = viewing.year().checked_add(1)
                            && let Some(ym) = YearMonth::new(y, viewing.month())
                        {
                            state.set_viewing(ym);
                        }
                    }
                    CalendarView::Years => {
                        if let Some(y) = viewing.year().checked_add(YEARS_PER_PAGE)
                            && let Some(ym) = YearMonth::new(y, viewing.month())
                        {
                            state.set_viewing(ym);
                        }
                    }
                }
            },
        );

        let title_style = Style::new()
            .height(nav_size)
            .flex_grow(1.0)
            .min_width(0.0)
            .center()
            .padding_inline_start(Space::Px(cs.section_gap))
            .padding_inline_end(Space::Px(cs.section_gap))
            .corner_radius(Radius::Px(cs.cell_radius))
            .cursor(if self.disabled {
                CursorStyle::Default
            } else {
                CursorStyle::Pointer
            });

        let title_label = View::new()
            .text(&title_text)
            .typography(cs.header_font)
            .text_weight(FontWeight::SemiBold)
            .text_color(cs.text)
            .text_align(TextAlign::Center)
            .style(Style::new().pointer_events(false))
            .a11y_hidden(true);

        let mut title_btn = View::new()
            .key(format!("{cal_key}-title"))
            .style(title_style)
            .role(Role::Button)
            .label(&title_text)
            .live(Live::Polite)
            .a11y_disabled(self.disabled)
            .child(title_label);

        if !self.disabled {
            let state = self.state.clone();
            let toggle_view = move || {
                let next = match state.view.get_untracked() {
                    CalendarView::Days => CalendarView::Months,
                    CalendarView::Months => CalendarView::Years,
                    CalendarView::Years => CalendarView::Days,
                };
                state.view.set(next);
            };
            let toggle_key = toggle_view.clone();
            title_btn = focus_on_itself(
                title_btn
                    .focusable(true)
                    .tab_index(0)
                    .hover_style(StyleOverride::new().background(cs.hover_bg)),
                cs.focus_style,
                cs.focus_width,
                cs.focus_color,
                cs.focus_offset,
            )
            .on_click(toggle_view)
            .on_key_down(move |e: &KeyEvent| match e.key() {
                Some(Key::Enter) | Some(Key::Space) => {
                    toggle_key();
                    EventResult::Consume
                }
                _ => EventResult::Propagate,
            });
        }

        View::new()
            .style(
                Style::new()
                    .row()
                    .align(AlignItems::Center)
                    .justify(JustifyContent::SpaceBetween)
                    .gap(Space::Px(cs.cell_gap)),
            )
            .children(vec![prev_btn, title_btn, next_btn])
    }

    #[allow(clippy::too_many_arguments)]
    fn nav_button(
        &self,
        key: String,
        cs: &CalendarStyle,
        size: f32,
        icon_size: f32,
        source: crate::widgets::IconSource,
        label: &str,
        disabled: bool,
        action: impl Fn() + Clone + 'static,
    ) -> View {
        let mut style = Style::new()
            .size(size, size)
            .flex_shrink(0.0)
            .center()
            .corner_radius(Radius::Px(cs.cell_radius));
        if !disabled {
            style = style.cursor(CursorStyle::Pointer);
        }

        let icon_color = if disabled {
            cs.text.with_alpha(cs.disabled_opacity)
        } else {
            cs.text
        };
        let glyph = icon(source)
            .size(icon_size)
            .color(icon_color)
            .mirror_in_rtl(true)
            .build()
            .with_style(|s| s.pointer_events(false))
            .a11y_hidden(true);

        let mut btn = View::new()
            .key(key)
            .style(style)
            .role(Role::Button)
            .label(label)
            .a11y_disabled(disabled)
            .child(glyph);

        if !disabled {
            let key_action = action.clone();
            btn = focus_on_itself(
                btn.focusable(true)
                    .tab_index(0)
                    .hover_style(StyleOverride::new().background(cs.hover_bg)),
                cs.focus_style,
                cs.focus_width,
                cs.focus_color,
                cs.focus_offset,
            )
            .on_click(action)
            .on_key_down(move |e: &KeyEvent| match e.key() {
                Some(Key::Enter) | Some(Key::Space) => {
                    key_action();
                    EventResult::Consume
                }
                _ => EventResult::Propagate,
            });
        }
        btn
    }

    #[allow(clippy::too_many_arguments)]
    fn build_days_view(
        &self,
        cal_key: &str,
        cs: &CalendarStyle,
        viewing: YearMonth,
        #[cfg(feature = "i18n")] viewing_anchor: CivilDate,
        selected: Option<CivilDate>,
        range_end: Option<CivilDate>,
        hovered: Option<CivilDate>,
        focused_date: CivilDate,
        today: CivilDate,
        is_rtl: bool,
    ) -> (View, String) {
        let grid_days: [(CivilDate, bool, String); 42] = {
            #[cfg(feature = "i18n")]
            if let Some(ref i18n_loc) = self.locale.i18n_locale {
                let cal_sys = self.locale.calendar_system;
                let cells = crate::i18n::calendar_ops::localized_month_grid(
                    viewing_anchor,
                    cal_sys,
                    self.locale.week_start,
                );
                let fmt = crate::i18n::formatter_for_locale(i18n_loc);
                std::array::from_fn(|i| {
                    let c = cells[i];
                    (
                        c.date,
                        c.in_current_month,
                        fmt.format_day_number(c.local_day),
                    )
                })
            } else {
                let raw = viewing.month_grid(self.locale.week_start);
                std::array::from_fn(|i| {
                    let d = raw[i];
                    (d, d.year_month() == viewing, format!("{}", d.day()))
                })
            }
            #[cfg(not(feature = "i18n"))]
            {
                let raw = viewing.month_grid(self.locale.week_start);
                std::array::from_fn(|i| {
                    let d = raw[i];
                    (d, d.year_month() == viewing, format!("{}", d.day()))
                })
            }
        };

        // Compute active highlight span in range mode (either completed range
        // or live hover preview between anchor and hovered date).
        let active_range: Option<DateRange> = if self.state.is_range_mode() {
            match (selected, range_end, hovered) {
                (Some(a), Some(b), _) => Some(DateRange::new(a, b)),
                (Some(a), None, Some(h)) => Some(DateRange::new(a, h)),
                _ => None,
            }
        } else {
            None
        };

        // Determine which grid index holds roving tab_index(0).
        let roving_idx = grid_days
            .iter()
            .position(|(d, _, _)| *d == focused_date)
            .or_else(|| grid_days.iter().position(|(_, in_m, _)| *in_m))
            .unwrap_or(0);
        let active_cell_key = format!("{cal_key}-cell-day-{roving_idx}");

        // Weekday column headers
        let mut weekday_cells = Vec::with_capacity(7);
        for offset in 0..7u8 {
            let wd =
                Weekday::from_sunday_index(self.locale.week_start.days_since_sunday() + offset);
            weekday_cells.push(
                View::new()
                    .style(
                        Style::new()
                            .size(cs.cell_size, (cs.cell_size * 0.78).round())
                            .center(),
                    )
                    .role(Role::ColumnHeader)
                    .label(self.locale.weekday_full(wd))
                    .child(
                        View::new()
                            .text(self.locale.weekday_short(wd))
                            .typography(cs.weekday_font)
                            .text_weight(FontWeight::Medium)
                            .text_color(cs.weekday_color)
                            .text_align(TextAlign::Center)
                            .style(Style::new().pointer_events(false))
                            .a11y_hidden(true),
                    ),
            );
        }
        let weekday_row = View::new()
            .style(Style::new().row().gap(Space::Px(cs.cell_gap)))
            .role(Role::Row)
            .children(weekday_cells);

        let mut rows = Vec::with_capacity(7);
        rows.push(weekday_row);

        let prev_day_key = if is_rtl { Key::Right } else { Key::Left };
        let next_day_key = if is_rtl { Key::Left } else { Key::Right };

        let connected_range =
            self.state.is_range_mode() && cs.range_style == CalendarRangeStyle::Connected;
        let half_gap_start = (cs.cell_gap / 2.0).floor();
        let half_gap_end = cs.cell_gap - half_gap_start;

        for week in 0..6usize {
            let mut week_cells = Vec::with_capacity(7);
            for col in 0..7usize {
                let idx = week * 7 + col;
                let (date, in_month, ref day_label) = grid_days[idx];
                let is_today = date == today;
                let cell_disabled = self.disabled || self.constraints.is_disabled(date);

                let is_selected = if self.state.is_range_mode() {
                    selected == Some(date) || range_end == Some(date)
                } else {
                    selected == Some(date)
                };
                let in_range_interior =
                    active_range.is_some_and(|r| r.contains(date) && !is_selected);

                let base_text_color = if is_selected {
                    cs.selected_text
                } else if in_range_interior {
                    cs.range_text
                } else if in_month {
                    cs.text
                } else {
                    cs.outside_month_text
                };
                let text_color = if cell_disabled {
                    base_text_color.with_alpha(base_text_color.alpha() * cs.disabled_opacity)
                } else {
                    base_text_color
                };

                let mut cell_style = Style::new()
                    .size(cs.cell_size, cs.cell_size)
                    .flex_shrink(0.0)
                    .center()
                    .corner_radius(Radius::Px(cs.cell_radius));

                if is_selected {
                    cell_style = cell_style.background(if cell_disabled {
                        cs.selected_bg
                            .with_alpha(cs.selected_bg.alpha() * cs.disabled_opacity)
                    } else {
                        cs.selected_bg
                    });
                } else if in_range_interior && !connected_range {
                    cell_style = cell_style.background(if cell_disabled {
                        cs.range_bg
                            .with_alpha(cs.range_bg.alpha() * cs.disabled_opacity)
                    } else {
                        cs.range_bg
                    });
                }
                if is_today && !is_selected {
                    let border_col = if cell_disabled {
                        cs.today_border
                            .with_alpha(cs.today_border.alpha() * cs.disabled_opacity)
                    } else {
                        cs.today_border
                    };
                    cell_style = cell_style.border(1.5, border_col);
                }
                if cell_disabled {
                    cell_style = cell_style.cursor(CursorStyle::Default);
                } else {
                    cell_style = cell_style.cursor(CursorStyle::Pointer);
                }

                let weight = if is_selected || is_today {
                    FontWeight::SemiBold
                } else {
                    cs.day_font.weight
                };

                let day_text = View::new()
                    .text(day_label)
                    .typography(cs.day_font)
                    .text_weight(weight)
                    .font_features(lumina::FontFeatures::new().tabular_figures())
                    .text_color(text_color)
                    .text_align(TextAlign::Center)
                    .style(Style::new().pointer_events(false))
                    .a11y_hidden(true);

                let cell_key = format!("{cal_key}-cell-day-{idx}");
                let mut cell = View::new()
                    .key(cell_key)
                    .style(cell_style)
                    .role(Role::Button)
                    .label(self.locale.accessible_date_label(date, is_today))
                    .a11y_selected(is_selected)
                    .a11y_disabled(cell_disabled)
                    .child(day_text);

                if !self.disabled {
                    let is_roving = idx == roving_idx;
                    cell = focus_on_itself(
                        cell.focusable(true)
                            .tab_index(if is_roving { 0 } else { -1 }),
                        cs.focus_style,
                        cs.focus_width,
                        cs.focus_color,
                        cs.focus_offset,
                    );

                    if !cell_disabled && !is_selected {
                        cell =
                            cell.hover_style(StyleOverride::new().background_overlay(cs.hover_bg));
                    }

                    // Click activates enabled days; disabled days still ignore activation.
                    if !cell_disabled {
                        let state = self.state.clone();
                        let on_change = self.on_change.clone();
                        let on_range_change = self.on_range_change.clone();
                        cell = cell.on_click(move || {
                            apply_day_activation(
                                &state,
                                date,
                                on_change.as_ref(),
                                on_range_change.as_ref(),
                            );
                        });
                    }

                    // Live range hover preview while picking the second endpoint.
                    if self.state.is_range_mode() && !cell_disabled {
                        let state_enter = self.state.clone();
                        let state_leave = self.state.clone();
                        cell = cell
                            .on_mouse_enter(move |_| {
                                if state_enter.selected.get_untracked().is_some()
                                    && state_enter.range_end.get_untracked().is_none()
                                {
                                    state_enter.hovered.set(Some(date));
                                }
                                EventResult::Propagate
                            })
                            .on_mouse_leave(move |_| {
                                if state_leave.hovered.get_untracked() == Some(date) {
                                    state_leave.hovered.set(None);
                                }
                                EventResult::Propagate
                            });
                    }

                    // 2D roving keyboard navigation across days, weeks, months, and years.
                    let state = self.state.clone();
                    let on_change = self.on_change.clone();
                    let on_range_change = self.on_range_change.clone();
                    let constraints = self.constraints.clone();
                    let week_start = self.locale.week_start;
                    #[cfg(feature = "i18n")]
                    let i18n_cal = self
                        .locale
                        .i18n_locale
                        .as_ref()
                        .map(|_| self.locale.calendar_system);
                    cell = cell.on_key_down(move |event: &KeyEvent| {
                        let KeyEvent::Down { key, modifiers, .. } = event else {
                            return EventResult::Propagate;
                        };
                        let cur = state.focused_date.get_untracked();
                        let next_date = match *key {
                            k if k == prev_day_key => cur.add_days(-1),
                            k if k == next_day_key => cur.add_days(1),
                            Key::Up => cur.add_days(-7),
                            Key::Down => cur.add_days(7),
                            Key::Home => {
                                let back = cur.weekday().offset_from(week_start) as i64;
                                cur.add_days(-back)
                            }
                            Key::End => {
                                let forward = 6 - cur.weekday().offset_from(week_start) as i64;
                                cur.add_days(forward)
                            }
                            Key::PageUp => {
                                #[cfg(feature = "i18n")]
                                if let Some(cal_sys) = i18n_cal {
                                    if modifiers.shift {
                                        crate::i18n::calendar_ops::step_calendar_year(
                                            cur, cal_sys, -1,
                                        )
                                    } else {
                                        crate::i18n::calendar_ops::step_calendar_month(
                                            cur, cal_sys, -1,
                                        )
                                    }
                                } else if modifiers.shift {
                                    cur.add_years(-1)
                                } else {
                                    cur.add_months(-1)
                                }
                                #[cfg(not(feature = "i18n"))]
                                if modifiers.shift {
                                    cur.add_years(-1)
                                } else {
                                    cur.add_months(-1)
                                }
                            }
                            Key::PageDown => {
                                #[cfg(feature = "i18n")]
                                if let Some(cal_sys) = i18n_cal {
                                    if modifiers.shift {
                                        crate::i18n::calendar_ops::step_calendar_year(
                                            cur, cal_sys, 1,
                                        )
                                    } else {
                                        crate::i18n::calendar_ops::step_calendar_month(
                                            cur, cal_sys, 1,
                                        )
                                    }
                                } else if modifiers.shift {
                                    cur.add_years(1)
                                } else {
                                    cur.add_months(1)
                                }
                                #[cfg(not(feature = "i18n"))]
                                if modifiers.shift {
                                    cur.add_years(1)
                                } else {
                                    cur.add_months(1)
                                }
                            }
                            Key::Enter | Key::Space => {
                                if !constraints.is_disabled(cur) {
                                    apply_day_activation(
                                        &state,
                                        cur,
                                        on_change.as_ref(),
                                        on_range_change.as_ref(),
                                    );
                                }
                                return EventResult::Consume;
                            }
                            _ => return EventResult::Propagate,
                        };
                        if let Some(target) = next_date {
                            state.set_focused_date(target);
                        }
                        EventResult::Consume
                    });
                }

                if connected_range {
                    let pad_start = if col == 0 { 0.0 } else { half_gap_start };
                    let pad_end = if col == 6 { 0.0 } else { half_gap_end };
                    let slot_w = pad_start + cs.cell_size + pad_end;

                    let band_view = active_range.and_then(|r| {
                        let is_multi_day = r.start() != r.end();
                        let band_bg = if cell_disabled {
                            cs.range_bg
                                .with_alpha(cs.range_bg.alpha() * cs.disabled_opacity)
                        } else {
                            cs.range_bg
                        };
                        let (band_start, band_end, start_r, end_r) = if in_range_interior {
                            let connect_start = col > 0 && date > r.start();
                            let connect_end = col < 6 && date < r.end();
                            let bs = if connect_start { 0.0 } else { pad_start };
                            let be = if connect_end {
                                slot_w
                            } else {
                                pad_start + cs.cell_size
                            };
                            let sr = if connect_start {
                                Radius::None
                            } else {
                                Radius::Px(cs.cell_radius)
                            };
                            let er = if connect_end {
                                Radius::None
                            } else {
                                Radius::Px(cs.cell_radius)
                            };
                            (bs, be, sr, er)
                        } else if is_selected && is_multi_day {
                            let is_start = date == r.start();
                            let is_end = date == r.end();
                            let mid = pad_start + cs.cell_size * 0.5;
                            if is_start && col < 6 {
                                (mid, slot_w, Radius::None, Radius::None)
                            } else if is_end && col > 0 {
                                (0.0, mid, Radius::None, Radius::None)
                            } else {
                                return None;
                            }
                        } else {
                            return None;
                        };

                        let radii = if is_rtl {
                            [end_r, start_r, start_r, end_r]
                        } else {
                            [start_r, end_r, end_r, start_r]
                        };
                        let mut bs = Style::new()
                            .absolute()
                            .top(0.0)
                            .width(band_end - band_start)
                            .height(cs.cell_size)
                            .background(band_bg)
                            .corner_radii(radii)
                            .pointer_events(false);
                        bs = if is_rtl {
                            bs.right(band_start)
                        } else {
                            bs.left(band_start)
                        };
                        Some(
                            View::new()
                                .key(format!("{cal_key}-range-band-{idx}"))
                                .style(bs)
                                .a11y_hidden(true),
                        )
                    });

                    let mut slot_children = Vec::with_capacity(2);
                    if let Some(band) = band_view {
                        slot_children.push(band);
                    }
                    slot_children.push(cell);

                    week_cells.push(
                        View::new()
                            .style(
                                Style::new()
                                    .size(slot_w, cs.cell_size)
                                    .flex_shrink(0.0)
                                    .padding_inline_start(Space::Px(pad_start))
                                    .padding_inline_end(Space::Px(pad_end)),
                            )
                            .children(slot_children),
                    );
                } else {
                    week_cells.push(cell);
                }
            }

            let row_gap = if connected_range { 0.0 } else { cs.cell_gap };
            rows.push(
                View::new()
                    .style(Style::new().row().gap(Space::Px(row_gap)))
                    .role(Role::Row)
                    .children(week_cells),
            );
        }

        #[cfg(feature = "i18n")]
        let table_label = if let Some(ref i18n_loc) = self.locale.i18n_locale {
            crate::i18n::formatter_for_locale(i18n_loc)
                .format_month_year(viewing_anchor, self.locale.calendar_system)
        } else {
            format!(
                "{} {}",
                self.locale.month_name(viewing.month()),
                viewing.year()
            )
        };
        #[cfg(not(feature = "i18n"))]
        let table_label = format!(
            "{} {}",
            self.locale.month_name(viewing.month()),
            viewing.year()
        );

        let grid = View::new()
            .style(Style::new().column().gap(Space::Px(cs.cell_gap)))
            .role(Role::Table)
            .label(table_label)
            .children(rows);

        (grid, active_cell_key)
    }

    fn build_months_view(
        &self,
        cal_key: &str,
        cs: &CalendarStyle,
        viewing: YearMonth,
        focused_date: CivilDate,
        is_rtl: bool,
    ) -> (View, String) {
        let grid_width = cs.grid_width();
        let tile_w = ((grid_width - cs.cell_gap * 2.0) / 3.0).floor();
        let tile_h = (cs.cell_size * 1.35).round();
        let active_month = viewing.month();
        let active_cell_key = format!("{cal_key}-cell-month-{active_month}");

        let prev_key = if is_rtl { Key::Right } else { Key::Left };
        let next_key = if is_rtl { Key::Left } else { Key::Right };

        let mut rows = Vec::with_capacity(4);
        for row_idx in 0..4usize {
            let mut row_tiles = Vec::with_capacity(3);
            for col_idx in 0..3usize {
                let month = (row_idx * 3 + col_idx + 1) as u8;
                let Some(ym) = YearMonth::new(viewing.year(), month) else {
                    continue;
                };
                let is_current = month == active_month;
                let tile_disabled = self.disabled || self.constraints.is_month_out_of_bounds(ym);

                let mut style = Style::new()
                    .size(tile_w, tile_h)
                    .flex_shrink(0.0)
                    .center()
                    .corner_radius(Radius::Px(cs.cell_radius));
                if is_current {
                    style = style.background(if tile_disabled {
                        cs.selected_bg
                            .with_alpha(cs.selected_bg.alpha() * cs.disabled_opacity)
                    } else {
                        cs.selected_bg
                    });
                }
                style = style.cursor(if tile_disabled {
                    CursorStyle::Default
                } else {
                    CursorStyle::Pointer
                });

                let base_color = if is_current {
                    cs.selected_text
                } else {
                    cs.text
                };
                let text_color = if tile_disabled {
                    base_color.with_alpha(base_color.alpha() * cs.disabled_opacity)
                } else {
                    base_color
                };
                let text_view = View::new()
                    .text(self.locale.month_short_name(month))
                    .typography(cs.day_font)
                    .text_weight(if is_current {
                        FontWeight::SemiBold
                    } else {
                        cs.day_font.weight
                    })
                    .text_color(text_color)
                    .text_align(TextAlign::Center)
                    .style(Style::new().pointer_events(false))
                    .a11y_hidden(true);

                let mut tile = View::new()
                    .key(format!("{cal_key}-cell-month-{month}"))
                    .style(style)
                    .role(Role::Button)
                    .label(format!(
                        "{} {}",
                        self.locale.month_name(month),
                        viewing.year()
                    ))
                    .a11y_selected(is_current)
                    .a11y_disabled(tile_disabled)
                    .child(text_view);

                if !self.disabled {
                    tile = focus_on_itself(
                        tile.focusable(true)
                            .tab_index(if is_current { 0 } else { -1 }),
                        cs.focus_style,
                        cs.focus_width,
                        cs.focus_color,
                        cs.focus_offset,
                    );
                    if !tile_disabled && !is_current {
                        tile = tile.hover_style(StyleOverride::new().background(cs.hover_bg));
                    }
                    if !tile_disabled {
                        let state = self.state.clone();
                        tile = tile.on_click(move || {
                            select_month(&state, ym, focused_date);
                        });
                    }
                    let state = self.state.clone();
                    let constraints = self.constraints.clone();
                    tile = tile.on_key_down(move |event: &KeyEvent| {
                        let KeyEvent::Down { key, .. } = event else {
                            return EventResult::Propagate;
                        };
                        let cur = state.viewing.get_untracked();
                        match *key {
                            k if k == prev_key => {
                                if let Some(target) = cur.add_months(-1) {
                                    state.set_viewing(target);
                                }
                                EventResult::Consume
                            }
                            k if k == next_key => {
                                if let Some(target) = cur.add_months(1) {
                                    state.set_viewing(target);
                                }
                                EventResult::Consume
                            }
                            Key::Up => {
                                if let Some(target) = cur.add_months(-3) {
                                    state.set_viewing(target);
                                }
                                EventResult::Consume
                            }
                            Key::Down => {
                                if let Some(target) = cur.add_months(3) {
                                    state.set_viewing(target);
                                }
                                EventResult::Consume
                            }
                            Key::Enter | Key::Space => {
                                if !constraints.is_month_out_of_bounds(cur) {
                                    select_month(&state, cur, state.focused_date.get_untracked());
                                }
                                EventResult::Consume
                            }
                            Key::Escape => {
                                state.view.set(CalendarView::Days);
                                EventResult::Consume
                            }
                            _ => EventResult::Propagate,
                        }
                    });
                }

                row_tiles.push(tile);
            }
            rows.push(
                View::new()
                    .style(Style::new().row().gap(Space::Px(cs.cell_gap)))
                    .role(Role::Row)
                    .children(row_tiles),
            );
        }

        let grid = View::new()
            .style(Style::new().column().gap(Space::Px(cs.cell_gap)))
            .role(Role::Table)
            .label(format!("Months of {}", viewing.year()))
            .children(rows);

        (grid, active_cell_key)
    }

    fn build_years_view(
        &self,
        cal_key: &str,
        cs: &CalendarStyle,
        viewing: YearMonth,
        focused_date: CivilDate,
        is_rtl: bool,
    ) -> (View, String) {
        let grid_width = cs.grid_width();
        let tile_w = ((grid_width - cs.cell_gap * 2.0) / 3.0).floor();
        let tile_h = (cs.cell_size * 1.35).round();
        let decade_start = decade_page_start(viewing.year());
        let active_year = viewing.year();
        let active_cell_key = format!("{cal_key}-cell-year-{active_year}");

        let prev_key = if is_rtl { Key::Right } else { Key::Left };
        let next_key = if is_rtl { Key::Left } else { Key::Right };

        let mut rows = Vec::with_capacity(4);
        for row_idx in 0..4usize {
            let mut row_tiles = Vec::with_capacity(3);
            for col_idx in 0..3usize {
                let offset = (row_idx * 3 + col_idx) as i32;
                let year = decade_start.saturating_add(offset);
                let is_current = year == active_year;
                let tile_disabled = self.disabled || self.constraints.is_year_out_of_bounds(year);

                let mut style = Style::new()
                    .size(tile_w, tile_h)
                    .flex_shrink(0.0)
                    .center()
                    .corner_radius(Radius::Px(cs.cell_radius));
                if is_current {
                    style = style.background(if tile_disabled {
                        cs.selected_bg
                            .with_alpha(cs.selected_bg.alpha() * cs.disabled_opacity)
                    } else {
                        cs.selected_bg
                    });
                }
                style = style.cursor(if tile_disabled {
                    CursorStyle::Default
                } else {
                    CursorStyle::Pointer
                });

                let base_color = if is_current {
                    cs.selected_text
                } else {
                    cs.text
                };
                let text_color = if tile_disabled {
                    base_color.with_alpha(base_color.alpha() * cs.disabled_opacity)
                } else {
                    base_color
                };
                let text_view = View::new()
                    .text(format!("{year}"))
                    .typography(cs.day_font)
                    .text_weight(if is_current {
                        FontWeight::SemiBold
                    } else {
                        cs.day_font.weight
                    })
                    .font_features(lumina::FontFeatures::new().tabular_figures())
                    .text_color(text_color)
                    .text_align(TextAlign::Center)
                    .style(Style::new().pointer_events(false))
                    .a11y_hidden(true);

                let mut tile = View::new()
                    .key(format!("{cal_key}-cell-year-{year}"))
                    .style(style)
                    .role(Role::Button)
                    .label(format!("{year}"))
                    .a11y_selected(is_current)
                    .a11y_disabled(tile_disabled)
                    .child(text_view);

                if !self.disabled {
                    tile = focus_on_itself(
                        tile.focusable(true)
                            .tab_index(if is_current { 0 } else { -1 }),
                        cs.focus_style,
                        cs.focus_width,
                        cs.focus_color,
                        cs.focus_offset,
                    );
                    if !tile_disabled && !is_current {
                        tile = tile.hover_style(StyleOverride::new().background(cs.hover_bg));
                    }
                    if !tile_disabled {
                        let state = self.state.clone();
                        tile = tile.on_click(move || {
                            select_year(&state, year, viewing.month(), focused_date);
                        });
                    }
                    let state = self.state.clone();
                    let constraints = self.constraints.clone();
                    tile = tile.on_key_down(move |event: &KeyEvent| {
                        let KeyEvent::Down { key, .. } = event else {
                            return EventResult::Propagate;
                        };
                        let cur = state.viewing.get_untracked();
                        let step_year = |delta: i32| {
                            if let Some(y) = cur.year().checked_add(delta)
                                && let Some(ym) = YearMonth::new(y, cur.month())
                            {
                                state.set_viewing(ym);
                            }
                        };
                        match *key {
                            k if k == prev_key => {
                                step_year(-1);
                                EventResult::Consume
                            }
                            k if k == next_key => {
                                step_year(1);
                                EventResult::Consume
                            }
                            Key::Up => {
                                step_year(-3);
                                EventResult::Consume
                            }
                            Key::Down => {
                                step_year(3);
                                EventResult::Consume
                            }
                            Key::PageUp => {
                                step_year(-YEARS_PER_PAGE);
                                EventResult::Consume
                            }
                            Key::PageDown => {
                                step_year(YEARS_PER_PAGE);
                                EventResult::Consume
                            }
                            Key::Enter | Key::Space => {
                                if !constraints.is_year_out_of_bounds(cur.year()) {
                                    select_year(
                                        &state,
                                        cur.year(),
                                        cur.month(),
                                        state.focused_date.get_untracked(),
                                    );
                                }
                                EventResult::Consume
                            }
                            Key::Escape => {
                                state.view.set(CalendarView::Months);
                                EventResult::Consume
                            }
                            _ => EventResult::Propagate,
                        }
                    });
                }

                row_tiles.push(tile);
            }
            rows.push(
                View::new()
                    .style(Style::new().row().gap(Space::Px(cs.cell_gap)))
                    .role(Role::Row)
                    .children(row_tiles),
            );
        }

        let grid = View::new()
            .style(Style::new().column().gap(Space::Px(cs.cell_gap)))
            .role(Role::Table)
            .label(format!(
                "Years {decade_start} to {}",
                decade_start.saturating_add(YEARS_PER_PAGE - 1)
            ))
            .children(rows);

        (grid, active_cell_key)
    }

    fn build_footer(&self, cal_key: &str, cs: &CalendarStyle, today: CivilDate) -> View {
        let mut actions = Vec::new();
        let btn_height = (cs.cell_size * 0.88).round();

        if self.show_clear {
            let has_selection = self.state.selected.get().is_some();
            let clear_disabled = self.disabled || !has_selection;
            actions.push(self.footer_action(
                format!("{cal_key}-clear"),
                cs,
                btn_height,
                &self.locale.clear_label,
                cs.weekday_color,
                clear_disabled,
                {
                    let state = self.state.clone();
                    let on_change = self.on_change.clone();
                    let on_range_change = self.on_range_change.clone();
                    move || {
                        state.clear();
                        if let Some(ref cb) = on_change {
                            cb(None);
                        }
                        if let Some(ref cb) = on_range_change {
                            cb(None);
                        }
                    }
                },
            ));
        }

        if self.show_today {
            let today_disabled = self.disabled || self.constraints.is_disabled(today);
            actions.push(self.footer_action(
                format!("{cal_key}-today"),
                cs,
                btn_height,
                &self.locale.today_label,
                cs.accent,
                today_disabled,
                {
                    let state = self.state.clone();
                    let on_change = self.on_change.clone();
                    let on_range_change = self.on_range_change.clone();
                    let constraints = self.constraints.clone();
                    move || {
                        state.jump_to(today);
                        if !state.is_range_mode() && !constraints.is_disabled(today) {
                            apply_day_activation(
                                &state,
                                today,
                                on_change.as_ref(),
                                on_range_change.as_ref(),
                            );
                        }
                    }
                },
            ));
        }

        View::new()
            .style(
                Style::new()
                    .row()
                    .align(AlignItems::Center)
                    .justify(if actions.len() > 1 {
                        JustifyContent::SpaceBetween
                    } else {
                        JustifyContent::End
                    })
                    .padding_top(Space::Px(cs.section_gap))
                    .border_top(1.0, cs.divider_color),
            )
            .children(actions)
    }

    #[allow(clippy::too_many_arguments)]
    fn footer_action(
        &self,
        key: String,
        cs: &CalendarStyle,
        height: f32,
        text: &str,
        color: Color,
        disabled: bool,
        action: impl Fn() + Clone + 'static,
    ) -> View {
        let mut style = Style::new()
            .height(height)
            .padding_inline_start(Space::Px(cs.section_gap))
            .padding_inline_end(Space::Px(cs.section_gap))
            .center()
            .corner_radius(Radius::Px(cs.cell_radius));
        if !disabled {
            style = style.cursor(CursorStyle::Pointer);
        }

        let text_color = if disabled {
            color.with_alpha(color.alpha() * cs.disabled_opacity)
        } else {
            color
        };
        let label_view = View::new()
            .text(text)
            .typography(cs.day_font)
            .text_weight(FontWeight::Medium)
            .text_color(text_color)
            .style(Style::new().pointer_events(false))
            .a11y_hidden(true);

        let mut btn = View::new()
            .key(key)
            .style(style)
            .role(Role::Button)
            .label(text)
            .a11y_disabled(disabled)
            .child(label_view);

        if !disabled {
            let key_action = action.clone();
            btn = focus_on_itself(
                btn.focusable(true)
                    .tab_index(0)
                    .hover_style(StyleOverride::new().background(cs.hover_bg)),
                cs.focus_style,
                cs.focus_width,
                cs.focus_color,
                cs.focus_offset,
            )
            .on_click(action)
            .on_key_down(move |e: &KeyEvent| match e.key() {
                Some(Key::Enter) | Some(Key::Space) => {
                    key_action();
                    EventResult::Consume
                }
                _ => EventResult::Propagate,
            });
        }
        btn
    }
}

impl From<Calendar> for View {
    fn from(cal: Calendar) -> Self {
        cal.build()
    }
}

fn decade_page_start(year: i32) -> i32 {
    year.div_euclid(YEARS_PER_PAGE) * YEARS_PER_PAGE
}

fn select_month(state: &CalendarState, ym: YearMonth, focused_date: CivilDate) {
    state.viewing.set(ym);
    let clamped_day = focused_date.day().min(ym.days_in_month());
    if let Some(d) = CivilDate::new(ym.year(), ym.month(), clamped_day) {
        state.focused_date.set(d);
    }
    state.view.set(CalendarView::Days);
}

fn select_year(state: &CalendarState, year: i32, month: u8, focused_date: CivilDate) {
    if let Some(ym) = YearMonth::new(year, month) {
        state.viewing.set(ym);
        let clamped_day = focused_date.day().min(ym.days_in_month());
        if let Some(d) = CivilDate::new(ym.year(), ym.month(), clamped_day) {
            state.focused_date.set(d);
        }
    }
    state.view.set(CalendarView::Months);
}

fn apply_day_activation(
    state: &CalendarState,
    date: CivilDate,
    on_change: Option<&Rc<dyn Fn(Option<CivilDate>)>>,
    on_range_change: Option<&Rc<dyn Fn(Option<DateRange>)>>,
) {
    let (single, range) = state.activate_date(date);
    if let Some(r) = range
        && let Some(cb) = on_range_change
    {
        cb(Some(r));
    }
    if let Some(cb) = on_change {
        cb(single);
    }
}
