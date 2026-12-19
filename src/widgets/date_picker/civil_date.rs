//! Zero-dependency proleptic Gregorian civil calendar types and arithmetic.
//!
//! [`CivilDate`] represents a calendar date `(year, month, day)` with no time
//! zone or wall-clock instant. Arithmetic uses Howard Hinnant's branch-free
//! civil/serial-day algorithms in `i64`, avoiding external date-crate lock-in
//! and DST/timezone edge cases.

use std::fmt;
use std::str::FromStr;

/// Day of the week.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Weekday {
    /// Sunday (index 0).
    Sunday,
    /// Monday (index 1).
    Monday,
    /// Tuesday (index 2).
    Tuesday,
    /// Wednesday (index 3).
    Wednesday,
    /// Thursday (index 4).
    Thursday,
    /// Friday (index 5).
    Friday,
    /// Saturday (index 6).
    Saturday,
}

impl Weekday {
    /// Days since Sunday (`Sunday == 0`, ..., `Saturday == 6`).
    pub const fn days_since_sunday(self) -> u8 {
        match self {
            Self::Sunday => 0,
            Self::Monday => 1,
            Self::Tuesday => 2,
            Self::Wednesday => 3,
            Self::Thursday => 4,
            Self::Friday => 5,
            Self::Saturday => 6,
        }
    }

    /// Constructs a [`Weekday`] from a `0..=6` Sunday-based index (`index % 7`).
    pub const fn from_sunday_index(index: u8) -> Self {
        match index % 7 {
            0 => Self::Sunday,
            1 => Self::Monday,
            2 => Self::Tuesday,
            3 => Self::Wednesday,
            4 => Self::Thursday,
            5 => Self::Friday,
            _ => Self::Saturday,
        }
    }

    /// Column offset (`0..=6`) of this weekday relative to `week_start`.
    pub const fn offset_from(self, week_start: Self) -> u8 {
        (self.days_since_sunday() + 7 - week_start.days_since_sunday()) % 7
    }
}

/// A validated proleptic Gregorian calendar date (`year`, `month`, `day`).
///
/// Constructing a `CivilDate` via [`CivilDate::new`] guarantees `month` is in
/// `1..=12` and `day` is in `1..=days_in_month(year, month)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CivilDate {
    year: i32,
    month: u8,
    day: u8,
}

impl CivilDate {
    /// Creates a validated calendar date, returning `None` if `month` is
    /// outside `1..=12` or `day` is outside `1..=days_in_month(year, month)`.
    pub const fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        let max_day = Self::days_in_month(year, month);
        if max_day == 0 || day < 1 || day > max_day {
            return None;
        }
        Some(Self { year, month, day })
    }

    /// Returns the proleptic Gregorian year (ISO 8601 astronomical numbering:
    /// year `0` is 1 BCE).
    pub const fn year(self) -> i32 {
        self.year
    }

    /// Returns the month (`1` = January .. `12` = December).
    pub const fn month(self) -> u8 {
        self.month
    }

    /// Returns the day of the month (`1..=31`).
    pub const fn day(self) -> u8 {
        self.day
    }

    /// Returns the enclosing [`YearMonth`].
    pub const fn year_month(self) -> YearMonth {
        YearMonth {
            year: self.year,
            month: self.month,
        }
    }

    /// Returns `true` if `year` is a leap year in the proleptic Gregorian calendar.
    pub const fn is_leap_year(year: i32) -> bool {
        (year % 4 == 0) && (year % 100 != 0 || year % 400 == 0)
    }

    /// Returns the number of days in `(year, month)`, or `0` if `month` is not
    /// in `1..=12`.
    pub const fn days_in_month(year: i32, month: u8) -> u8 {
        match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => {
                if Self::is_leap_year(year) {
                    29
                } else {
                    28
                }
            }
            _ => 0,
        }
    }

    /// Returns the signed day count relative to `1970-01-01` (Howard Hinnant's
    /// `days_from_civil` algorithm).
    pub const fn days_since_unix_epoch(self) -> i64 {
        let y = self.year as i64 - if self.month <= 2 { 1 } else { 0 };
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = (y - era * 400) as u64;
        let m = self.month as u64;
        let d = self.day as u64;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe as i64 - 719_468
    }

    /// Converts a signed day count since `1970-01-01` back into a [`CivilDate`]
    /// (Howard Hinnant's `civil_from_days` algorithm). Returns `None` if the
    /// resulting year does not fit in `i32`.
    pub const fn from_days_since_unix_epoch(days: i64) -> Option<Self> {
        let Some(z) = days.checked_add(719_468) else {
            return None;
        };
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = (z - era * 146_097) as u64;
        let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe as i64 + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
        let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u8;
        let year_i64 = y + if m <= 2 { 1 } else { 0 };
        if year_i64 < i32::MIN as i64 || year_i64 > i32::MAX as i64 {
            return None;
        }
        Some(Self {
            year: year_i64 as i32,
            month: m,
            day: d,
        })
    }

    /// Returns the day of the week for this date.
    pub const fn weekday(self) -> Weekday {
        // 1970-01-01 was a Thursday (Sunday-based index 4).
        let idx = (self.days_since_unix_epoch() + 4).rem_euclid(7) as u8;
        Weekday::from_sunday_index(idx)
    }

    /// Returns the date offset by `delta` days, or `None` on overflow.
    pub const fn add_days(self, delta: i64) -> Option<Self> {
        let Some(days) = self.days_since_unix_epoch().checked_add(delta) else {
            return None;
        };
        Self::from_days_since_unix_epoch(days)
    }

    /// Returns the date offset by `delta` months, clamping the day to the
    /// target month's length (e.g., `2026-01-31` + 1 month → `2026-02-28`).
    pub const fn add_months(self, delta: i32) -> Option<Self> {
        let Some(ym) = self.year_month().add_months(delta) else {
            return None;
        };
        let max_day = ym.days_in_month();
        let day = if self.day > max_day {
            max_day
        } else {
            self.day
        };
        Self::new(ym.year, ym.month, day)
    }

    /// Returns the date offset by `delta` years, clamping Feb 29 to Feb 28 on
    /// non-leap years.
    pub const fn add_years(self, delta: i32) -> Option<Self> {
        let Some(year) = self.year.checked_add(delta) else {
            return None;
        };
        let max_day = Self::days_in_month(year, self.month);
        let day = if self.day > max_day {
            max_day
        } else {
            self.day
        };
        Self::new(year, self.month, day)
    }

    /// Replaces the day component if valid for this date's year and month.
    pub const fn with_day(self, day: u8) -> Option<Self> {
        Self::new(self.year, self.month, day)
    }

    /// Returns the current UTC calendar date using `web_time::SystemTime`
    /// (works on both native targets and `wasm32`). Falls back to `2026-01-01`
    /// only if the platform clock predates the Unix epoch.
    pub fn today_utc() -> Self {
        let fallback = Self {
            year: 2026,
            month: 1,
            day: 1,
        };
        let Ok(elapsed) = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH) else {
            return fallback;
        };
        let days = (elapsed.as_secs() / 86_400) as i64;
        Self::from_days_since_unix_epoch(days).unwrap_or(fallback)
    }

    /// Formats this date in ISO 8601 `YYYY-MM-DD` form.
    pub fn format_iso(self) -> String {
        if self.year < 0 {
            format!(
                "-{:04}-{:02}-{:02}",
                self.year.unsigned_abs(),
                self.month,
                self.day
            )
        } else {
            format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
        }
    }

    /// Parses a strict ISO 8601 `YYYY-MM-DD` string (whitespace trimmed).
    pub fn parse_iso(input: &str) -> Option<Self> {
        let s = input.trim();
        let (negative, rest) = match s.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, s),
        };
        let mut parts = rest.split('-');
        let y_str = parts.next()?;
        let m_str = parts.next()?;
        let d_str = parts.next()?;
        if parts.next().is_some() {
            return None;
        }
        if y_str.len() < 4 || m_str.len() != 2 || d_str.len() != 2 {
            return None;
        }
        if !y_str.bytes().all(|b| b.is_ascii_digit())
            || !m_str.bytes().all(|b| b.is_ascii_digit())
            || !d_str.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        let year_abs: i32 = y_str.parse().ok()?;
        let year = if negative {
            year_abs.checked_neg()?
        } else {
            year_abs
        };
        let month: u8 = m_str.parse().ok()?;
        let day: u8 = d_str.parse().ok()?;
        Self::new(year, month, day)
    }

    /// Parses common typed date formats: `YYYY-MM-DD`, `YYYY/MM/DD`, or
    /// `YYYY.MM.DD` with 1- or 2-digit month/day (whitespace trimmed).
    pub fn parse_flexible(input: &str) -> Option<Self> {
        let s = input.trim();
        if let Some(d) = Self::parse_iso(s) {
            return Some(d);
        }
        let (negative, rest) = match s.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, s),
        };
        let sep = if rest.contains('-') {
            '-'
        } else if rest.contains('/') {
            '/'
        } else if rest.contains('.') {
            '.'
        } else {
            return None;
        };
        let mut parts = rest.split(sep);
        let y_str = parts.next()?;
        let m_str = parts.next()?;
        let d_str = parts.next()?;
        if parts.next().is_some() {
            return None;
        }
        if y_str.len() != 4
            || m_str.is_empty()
            || m_str.len() > 2
            || d_str.is_empty()
            || d_str.len() > 2
        {
            return None;
        }
        if !y_str.bytes().all(|b| b.is_ascii_digit())
            || !m_str.bytes().all(|b| b.is_ascii_digit())
            || !d_str.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        let year_abs: i32 = y_str.parse().ok()?;
        let year = if negative {
            year_abs.checked_neg()?
        } else {
            year_abs
        };
        let month: u8 = m_str.parse().ok()?;
        let day: u8 = d_str.parse().ok()?;
        Self::new(year, month, day)
    }
}

impl fmt::Display for CivilDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_iso())
    }
}

/// Error returned when parsing a [`CivilDate`] from a string fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseDateError;

impl fmt::Display for ParseDateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid ISO 8601 date (expected YYYY-MM-DD)")
    }
}

impl std::error::Error for ParseDateError {}

impl FromStr for CivilDate {
    type Err = ParseDateError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse_iso(s).ok_or(ParseDateError)
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for CivilDate {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.format_iso())
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for CivilDate {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Self::parse_iso(&s).ok_or_else(|| serde::de::Error::custom("invalid ISO 8601 date"))
    }
}

/// A validated `(year, month)` pair identifying a calendar month.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct YearMonth {
    year: i32,
    month: u8,
}

impl YearMonth {
    /// Creates a validated [`YearMonth`], returning `None` if `month` is not in `1..=12`.
    pub const fn new(year: i32, month: u8) -> Option<Self> {
        if month < 1 || month > 12 {
            return None;
        }
        Some(Self { year, month })
    }

    /// Returns the year.
    pub const fn year(self) -> i32 {
        self.year
    }

    /// Returns the month (`1..=12`).
    pub const fn month(self) -> u8 {
        self.month
    }

    /// Returns the number of days in this month.
    pub const fn days_in_month(self) -> u8 {
        CivilDate::days_in_month(self.year, self.month)
    }

    /// Returns the first day of this month.
    pub const fn first_day(self) -> CivilDate {
        CivilDate {
            year: self.year,
            month: self.month,
            day: 1,
        }
    }

    /// Returns the last day of this month.
    pub const fn last_day(self) -> CivilDate {
        CivilDate {
            year: self.year,
            month: self.month,
            day: self.days_in_month(),
        }
    }

    /// Shifts this month by `delta` months, returning `None` on year overflow.
    pub const fn add_months(self, delta: i32) -> Option<Self> {
        let total = self.year as i64 * 12 + (self.month as i64 - 1) + delta as i64;
        let year = total.div_euclid(12);
        let month = total.rem_euclid(12) as u8 + 1;
        if year < i32::MIN as i64 || year > i32::MAX as i64 {
            return None;
        }
        Some(Self {
            year: year as i32,
            month,
        })
    }

    /// Returns the 42 calendar dates (6 rows × 7 columns) covering this month
    /// starting on `week_start`.
    ///
    /// Using a fixed 6-row matrix keeps calendar height stable across months
    /// regardless of whether a month spans 4, 5, or 6 weeks.
    pub fn month_grid(self, week_start: Weekday) -> [CivilDate; 42] {
        let first = self.first_day();
        let leading = first.weekday().offset_from(week_start) as i64;
        let start_days = first.days_since_unix_epoch() - leading;
        let mut grid = [first; 42];
        let mut i = 0usize;
        while i < 42 {
            if let Some(d) = CivilDate::from_days_since_unix_epoch(start_days + i as i64) {
                grid[i] = d;
            }
            i += 1;
        }
        grid
    }
}

/// An inclusive, normalized date range (`start <= end`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DateRange {
    start: CivilDate,
    end: CivilDate,
}

impl DateRange {
    /// Creates an inclusive date range, ordering `a` and `b` so `start <= end`.
    pub const fn new(a: CivilDate, b: CivilDate) -> Self {
        if a.days_since_unix_epoch() <= b.days_since_unix_epoch() {
            Self { start: a, end: b }
        } else {
            Self { start: b, end: a }
        }
    }

    /// Returns the inclusive start date.
    pub const fn start(self) -> CivilDate {
        self.start
    }

    /// Returns the inclusive end date.
    pub const fn end(self) -> CivilDate {
        self.end
    }

    /// Returns `true` if `date` falls within `[start, end]` inclusive.
    pub const fn contains(self, date: CivilDate) -> bool {
        let d = date.days_since_unix_epoch();
        d >= self.start.days_since_unix_epoch() && d <= self.end.days_since_unix_epoch()
    }

    /// Returns the number of calendar days in the range (inclusive; `start == end` is `1`).
    pub const fn len_days(self) -> i64 {
        self.end.days_since_unix_epoch() - self.start.days_since_unix_epoch() + 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leap_year_rules() {
        assert!(CivilDate::is_leap_year(2000));
        assert!(CivilDate::is_leap_year(2024));
        assert!(!CivilDate::is_leap_year(1900));
        assert!(!CivilDate::is_leap_year(2100));
        assert!(!CivilDate::is_leap_year(2026));
        assert!(CivilDate::is_leap_year(0));
    }

    #[test]
    fn new_validates_month_and_day_bounds() {
        assert!(CivilDate::new(2024, 2, 29).is_some());
        assert!(CivilDate::new(2026, 2, 29).is_none());
        assert!(CivilDate::new(2026, 0, 1).is_none());
        assert!(CivilDate::new(2026, 13, 1).is_none());
        assert!(CivilDate::new(2026, 4, 31).is_none());
        assert!(CivilDate::new(2026, 4, 30).is_some());
        assert!(CivilDate::new(2026, 1, 0).is_none());
    }

    #[test]
    fn epoch_round_trip_and_weekdays() {
        let epoch = CivilDate::new(1970, 1, 1).unwrap();
        assert_eq!(epoch.days_since_unix_epoch(), 0);
        assert_eq!(epoch.weekday(), Weekday::Thursday);
        assert_eq!(CivilDate::from_days_since_unix_epoch(0), Some(epoch));

        // Known historical weekdays
        assert_eq!(
            CivilDate::new(2000, 1, 1).unwrap().weekday(),
            Weekday::Saturday
        );
        assert_eq!(
            CivilDate::new(2026, 12, 19).unwrap().weekday(),
            Weekday::Saturday
        );
        assert_eq!(
            CivilDate::new(1969, 7, 20).unwrap().weekday(),
            Weekday::Sunday
        );

        // Continuous round-trip across 50,000 days spanning pre-epoch and leap centuries
        for days in -25_000..=25_000 {
            let d = CivilDate::from_days_since_unix_epoch(days).unwrap();
            assert_eq!(d.days_since_unix_epoch(), days);
            if days > -25_000 {
                let prev = CivilDate::from_days_since_unix_epoch(days - 1).unwrap();
                assert!(prev < d);
            }
        }
    }

    #[test]
    fn add_months_and_years_clamp_month_end() {
        let jan31 = CivilDate::new(2026, 1, 31).unwrap();
        assert_eq!(jan31.add_months(1), CivilDate::new(2026, 2, 28));
        assert_eq!(jan31.add_months(-1), CivilDate::new(2025, 12, 31));
        assert_eq!(jan31.add_months(13), CivilDate::new(2027, 2, 28));

        let leap_jan31 = CivilDate::new(2024, 1, 31).unwrap();
        assert_eq!(leap_jan31.add_months(1), CivilDate::new(2024, 2, 29));

        let feb29 = CivilDate::new(2024, 2, 29).unwrap();
        assert_eq!(feb29.add_years(1), CivilDate::new(2025, 2, 28));
        assert_eq!(feb29.add_years(4), CivilDate::new(2028, 2, 29));
    }

    #[test]
    fn parse_and_format_iso_and_flexible() {
        let d = CivilDate::new(2026, 3, 5).unwrap();
        assert_eq!(d.format_iso(), "2026-03-05");
        assert_eq!(CivilDate::parse_iso("2026-03-05"), Some(d));
        assert_eq!(CivilDate::parse_iso(" 2026-03-05 "), Some(d));
        assert_eq!(CivilDate::parse_iso("2026-3-5"), None);
        assert_eq!(CivilDate::parse_flexible("2026-3-5"), Some(d));
        assert_eq!(CivilDate::parse_flexible("2026/03/05"), Some(d));
        assert_eq!(CivilDate::parse_flexible("2026.3.5"), Some(d));
        assert_eq!(CivilDate::parse_flexible("2026-02-30"), None);
        assert_eq!(CivilDate::parse_flexible("not a date"), None);
        assert_eq!("2026-03-05".parse::<CivilDate>(), Ok(d));
    }

    #[test]
    fn month_grid_respects_week_start() {
        // December 2026 starts on Tuesday (2026-12-01).
        let dec = YearMonth::new(2026, 12).unwrap();
        let sun_grid = dec.month_grid(Weekday::Sunday);
        assert_eq!(sun_grid[0], CivilDate::new(2026, 11, 29).unwrap());
        assert_eq!(sun_grid[2], CivilDate::new(2026, 12, 1).unwrap());
        assert_eq!(sun_grid[32], CivilDate::new(2026, 12, 31).unwrap());

        let mon_grid = dec.month_grid(Weekday::Monday);
        assert_eq!(mon_grid[0], CivilDate::new(2026, 11, 30).unwrap());
        assert_eq!(mon_grid[1], CivilDate::new(2026, 12, 1).unwrap());
    }

    #[test]
    fn date_range_normalizes_and_contains() {
        let a = CivilDate::new(2026, 12, 20).unwrap();
        let b = CivilDate::new(2026, 12, 10).unwrap();
        let r = DateRange::new(a, b);
        assert_eq!(r.start(), b);
        assert_eq!(r.end(), a);
        assert_eq!(r.len_days(), 11);
        assert!(r.contains(CivilDate::new(2026, 12, 15).unwrap()));
        assert!(!r.contains(CivilDate::new(2026, 12, 9).unwrap()));
        assert!(!r.contains(CivilDate::new(2026, 12, 21).unwrap()));
    }

    #[test]
    fn today_utc_produces_valid_date() {
        let today = CivilDate::today_utc();
        assert!(today.year() >= 2020);
        assert!((1..=12).contains(&today.month()));
        assert!((1..=31).contains(&today.day()));
    }
}
