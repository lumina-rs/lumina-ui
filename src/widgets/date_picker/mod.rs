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
