//! Calendar and date-picker widgets built on zero-dependency civil dates.
//!
//! Two layered primitives cover both inline and compact form uses:
//!
//! - [`calendar`] — inline month/month-list/year-list grid supporting single
//!   dates and date ranges, 2D roving keyboard navigation, `min_date` /
//!   `max_date` bounds, custom disabled predicates, RTL layouts, and full
//!   [`CalendarTheme`](crate::theme::CalendarTheme) integration. Always
//!   available, including builds without `overlays`.
//! - [`date_picker`] *(requires `overlays`)* — compact field combining direct
//!   keyboard text entry (or button-only mode via `.editable(false)`) with an
//!   anchored [`Popover`](crate::overlay::Popover) hosting [`calendar`],
//!   built-in parse/range validation, and optional clear/today footer actions.
//!
//! # State
//!
//! Both [`CalendarState`] and [`DatePickerState`] are persistent reactive
//! handles — store them on app state (or in [`StateStore`](crate::StateStore) /
//! [`component_state`](crate::component_state)) so selection, displayed month,
//! roving focus, and popover visibility survive rebuilds.

mod calendar;
mod civil_date;
#[cfg(feature = "i18n")]
mod localized_calendar;
#[cfg(feature = "overlays")]
mod picker;

pub use calendar::{Calendar, CalendarState, CalendarView, calendar};
pub use civil_date::{CivilDate, DateRange, ParseDateError, Weekday, YearMonth};
#[cfg(feature = "overlays")]
pub use picker::{DatePicker, DatePickerState, date_picker};

/// Injectable labels and week-start convention for [`Calendar`] and
/// [`DatePicker`].
///
/// Defaults to English month/weekday names and Sunday-first weeks so the crate
/// requires no localization tables by default. Mutate fields or construct a
/// custom instance to localize calendar chrome and screen-reader labels.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CalendarLocale {
    /// First day displayed in each week row (default: [`Weekday::Sunday`]).
    pub week_start: Weekday,
    /// Full month names indexed `0..12` (January .. December).
    pub month_names: [String; 12],
    /// Short month labels shown in the 3×4 month picker grid.
    pub month_short_names: [String; 12],
    /// Short weekday headers indexed from Sunday (`0`) through Saturday (`6`).
    pub weekday_short_names: [String; 7],
    /// Full weekday names indexed from Sunday (`0`) through Saturday (`6`),
    /// used in accessible column headers and day labels.
    pub weekday_full_names: [String; 7],
    /// Footer button label for jumping to today.
    pub today_label: String,
    /// Footer button label for clearing the selection.
    pub clear_label: String,
    /// Accessible label for the previous-month header button.
    pub prev_month_label: String,
    /// Accessible label for the next-month header button.
    pub next_month_label: String,
    /// Accessible label for the previous-year header button.
    pub prev_year_label: String,
    /// Accessible label for the next-year header button.
    pub next_year_label: String,
    /// Accessible label for the previous-years header button.
    pub prev_years_label: String,
    /// Accessible label for the next-years header button.
    pub next_years_label: String,
    /// Optional ICU4X locale driving localized numerals, headers, and dates.
    #[cfg(feature = "i18n")]
    pub(crate) i18n_locale: Option<crate::i18n::LocaleTag>,
    /// Calendar system used when `i18n_locale` is active.
    #[cfg(feature = "i18n")]
    pub(crate) calendar_system: crate::i18n::CalendarSystem,
}

impl Default for CalendarLocale {
    fn default() -> Self {
        Self {
            week_start: Weekday::Sunday,
            month_names: [
                "January".into(),
                "February".into(),
                "March".into(),
                "April".into(),
                "May".into(),
                "June".into(),
                "July".into(),
                "August".into(),
                "September".into(),
                "October".into(),
                "November".into(),
                "December".into(),
            ],
            month_short_names: [
                "Jan".into(),
                "Feb".into(),
                "Mar".into(),
                "Apr".into(),
                "May".into(),
                "Jun".into(),
                "Jul".into(),
                "Aug".into(),
                "Sep".into(),
                "Oct".into(),
                "Nov".into(),
                "Dec".into(),
            ],
            weekday_short_names: [
                "Su".into(),
                "Mo".into(),
                "Tu".into(),
                "We".into(),
                "Th".into(),
                "Fr".into(),
                "Sa".into(),
            ],
            weekday_full_names: [
                "Sunday".into(),
                "Monday".into(),
                "Tuesday".into(),
                "Wednesday".into(),
                "Thursday".into(),
                "Friday".into(),
                "Saturday".into(),
            ],
            today_label: "Today".into(),
            clear_label: "Clear".into(),
            prev_month_label: "Previous month".into(),
            next_month_label: "Next month".into(),
            prev_year_label: "Previous year".into(),
            next_year_label: "Next year".into(),
            prev_years_label: "Previous 12 years".into(),
            next_years_label: "Next 12 years".into(),
            #[cfg(feature = "i18n")]
            i18n_locale: None,
            #[cfg(feature = "i18n")]
            calendar_system: crate::i18n::CalendarSystem::Gregorian,
        }
    }
}

impl CalendarLocale {
    /// Returns the default English locale with ISO 8601 Monday-first weeks.
    pub fn iso() -> Self {
        Self {
            week_start: Weekday::Monday,
            ..Self::default()
        }
    }

    /// Constructs a [`CalendarLocale`] populated from an ICU4X
    /// [`LocaleTag`](crate::i18n::LocaleTag) (CLDR week start, localized month
    /// and weekday names, locale numbering system, and the locale's preferred
    /// [`CalendarSystem`](crate::i18n::CalendarSystem)).
    ///
    /// UI chrome button labels (`Today`, `Clear`, navigation labels) are drawn
    /// from the active [`MessageCatalog`](crate::i18n::MessageCatalog) under
    /// `lumina-calendar-*` keys when defined, falling back to English.
    #[cfg(feature = "i18n")]
    pub fn from_locale(locale: &crate::i18n::LocaleTag) -> Self {
        crate::i18n::calendar_ops::build_calendar_locale(locale, None)
    }

    /// Constructs a [`CalendarLocale`] for the active ambient
    /// [`current_locale`](crate::i18n::current_locale).
    #[cfg(feature = "i18n")]
    pub fn from_current_locale() -> Self {
        let locale = crate::i18n::current_locale();
        Self::from_locale(&locale)
    }

    /// Overrides the [`CalendarSystem`](crate::i18n::CalendarSystem) used by
    /// this locale (for example switching to
    /// [`CalendarSystem::Hebrew`](crate::i18n::CalendarSystem::Hebrew),
    /// [`CalendarSystem::Japanese`](crate::i18n::CalendarSystem::Japanese),
    /// [`CalendarSystem::Persian`](crate::i18n::CalendarSystem::Persian), or
    /// [`CalendarSystem::HijriUmmAlQura`](crate::i18n::CalendarSystem::HijriUmmAlQura)).
    #[cfg(feature = "i18n")]
    pub fn with_calendar(mut self, calendar: crate::i18n::CalendarSystem) -> Self {
        let base = self
            .i18n_locale
            .clone()
            .unwrap_or_else(crate::i18n::current_locale);
        self.i18n_locale = Some(base.with_calendar(calendar));
        self.calendar_system = calendar;
        self
    }

    /// Returns the active [`CalendarSystem`](crate::i18n::CalendarSystem).
    #[cfg(feature = "i18n")]
    pub fn calendar_system(&self) -> crate::i18n::CalendarSystem {
        self.calendar_system
    }

    /// Returns the bound ICU4X [`LocaleTag`](crate::i18n::LocaleTag), if this
    /// locale was created via [`from_locale`](Self::from_locale) or
    /// [`with_calendar`](Self::with_calendar).
    #[cfg(feature = "i18n")]
    pub fn i18n_locale(&self) -> Option<&crate::i18n::LocaleTag> {
        self.i18n_locale.as_ref()
    }

    #[cfg(feature = "i18n")]
    pub(crate) fn set_i18n_calendar(&mut self, calendar: crate::i18n::CalendarSystem) {
        self.calendar_system = calendar;
    }

    /// Returns the full name for `month` (`1..=12`).
    pub fn month_name(&self, month: u8) -> &str {
        self.month_names
            .get(month.saturating_sub(1) as usize)
            .map(String::as_str)
            .unwrap_or("")
    }

    /// Returns the short name for `month` (`1..=12`).
    pub fn month_short_name(&self, month: u8) -> &str {
        self.month_short_names
            .get(month.saturating_sub(1) as usize)
            .map(String::as_str)
            .unwrap_or("")
    }

    /// Returns the short header label for `weekday`.
    pub fn weekday_short(&self, weekday: Weekday) -> &str {
        self.weekday_short_names
            .get(weekday.days_since_sunday() as usize)
            .map(String::as_str)
            .unwrap_or("")
    }

    /// Returns the full accessible name for `weekday`.
    pub fn weekday_full(&self, weekday: Weekday) -> &str {
        self.weekday_full_names
            .get(weekday.days_since_sunday() as usize)
            .map(String::as_str)
            .unwrap_or("")
    }

    /// Formats a descriptive accessible label for `date` (e.g.,
    /// `"Saturday, December 19, 2026"`).
    pub fn accessible_date_label(&self, date: CivilDate, is_today: bool) -> String {
        #[cfg(feature = "i18n")]
        if let Some(ref loc) = self.i18n_locale {
            return crate::i18n::calendar_ops::format_accessible_date(
                loc,
                self.calendar_system,
                date,
                is_today,
                &self.today_label,
            );
        }
        let wd = self.weekday_full(date.weekday());
        let month = self.month_name(date.month());
        if is_today {
            format!(
                "{wd}, {month} {}, {}, {}",
                date.day(),
                date.year(),
                self.today_label
            )
        } else {
            format!("{wd}, {month} {}, {}", date.day(), date.year())
        }
    }
}
