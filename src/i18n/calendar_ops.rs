//! Non-Gregorian calendar arithmetic, month grids, localized labels, and
//! locale-aware date parsing backed by ICU4X `icu_calendar` and `icu_datetime`.

use icu_calendar::types::{DateDuration, Weekday as IcuWeekday};
use icu_calendar::week::WeekInformation;
use icu_calendar::{AnyCalendar, Date as IcuDate, Iso};

use crate::widgets::{CalendarLocale, CivilDate, Weekday};

use super::format::{DateStyle, LocaleFormatter, civil_to_icu_any};
use super::locale::{CalendarSystem, LocaleTag};

/// One cell in a localized 6×7 calendar month grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LocalizedGridCell {
    /// Underlying civil day (lossless across calendar systems).
    pub date: CivilDate,
    /// `true` if `date` belongs to the displayed month in the active calendar.
    pub in_current_month: bool,
    /// Day-of-month number in the active calendar (`1..=31`).
    pub local_day: u8,
}

/// One slot in the localized `Months` drill-down view (supports 12 or 13
/// months for Hebrew/Chinese/Dangi leap years and Coptic/Ethiopian calendars).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LocalizedMonthSlot {
    /// First civil day of this month.
    pub first_day: CivilDate,
    /// Last civil day of this month.
    pub last_day: CivilDate,
    /// Short localized month label for the button face.
    pub short_label: String,
    /// Full localized month label for accessibility.
    pub full_label: String,
    /// Whether this slot is the currently viewed month.
    pub is_current: bool,
}

/// One slot in the localized 12-year `Years` drill-down view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LocalizedYearSlot {
    /// Representative civil day inside this calendar year (matching the viewed
    /// month ordinal when possible).
    pub anchor_date: CivilDate,
    /// First civil day of this calendar year.
    pub first_day: CivilDate,
    /// Last civil day of this calendar year.
    pub last_day: CivilDate,
    /// Localized year label (e.g., `"2026"`, `"令和8年"`, `"5787"`, `"۱۴۰۵"`).
    pub label: String,
    /// Whether this slot is the currently viewed year.
    pub is_current: bool,
}

/// Resolves the CLDR first day of the week for `locale`.
pub fn week_start_for_locale(locale: &LocaleTag) -> Weekday {
    WeekInformation::try_new(locale.as_icu().into())
        .map(|info| match info.first_weekday {
            IcuWeekday::Sunday => Weekday::Sunday,
            IcuWeekday::Monday => Weekday::Monday,
            IcuWeekday::Tuesday => Weekday::Tuesday,
            IcuWeekday::Wednesday => Weekday::Wednesday,
            IcuWeekday::Thursday => Weekday::Thursday,
            IcuWeekday::Friday => Weekday::Friday,
            IcuWeekday::Saturday => Weekday::Saturday,
        })
        .unwrap_or(Weekday::Sunday)
}

/// Converts an ICU4X [`IcuDate`] back to [`CivilDate`].
fn icu_to_civil(date: &IcuDate<AnyCalendar>) -> Option<CivilDate> {
    let iso = date.to_calendar(Iso);
    CivilDate::new(
        iso.year().extended_year(),
        iso.month().ordinal,
        iso.day_of_month().0,
    )
}

/// Returns the first civil day of the calendar month containing `date`.
pub(crate) fn first_day_of_month(date: CivilDate, calendar: CalendarSystem) -> CivilDate {
    if calendar.is_gregorian_grid() {
        return date.year_month().first_day();
    }
    let Some(cal_date) = civil_to_icu_any(date, calendar) else {
        return date.year_month().first_day();
    };
    let offset = i64::from(cal_date.day_of_month().0.saturating_sub(1));
    date.add_days(-offset).unwrap_or(date)
}

/// Returns the last civil day of the calendar month containing `date`.
pub(crate) fn last_day_of_month(date: CivilDate, calendar: CalendarSystem) -> CivilDate {
    if calendar.is_gregorian_grid() {
        return date.year_month().last_day();
    }
    let Some(cal_date) = civil_to_icu_any(date, calendar) else {
        return date.year_month().last_day();
    };
    let rem = i64::from(
        cal_date
            .days_in_month()
            .saturating_sub(cal_date.day_of_month().0),
    );
    date.add_days(rem).unwrap_or(date)
}

/// Returns the local calendar day-of-month (`1..=31`) for `date`.
pub(crate) fn local_day_of_month(date: CivilDate, calendar: CalendarSystem) -> u8 {
    if calendar.is_gregorian_grid() {
        return date.day();
    }
    civil_to_icu_any(date, calendar)
        .map(|d| d.day_of_month().0)
        .unwrap_or_else(|| date.day())
}

/// Returns `true` when `a` and `b` fall in the same year and month of `calendar`.
pub(crate) fn same_calendar_month(a: CivilDate, b: CivilDate, calendar: CalendarSystem) -> bool {
    if calendar.is_gregorian_grid() {
        return a.year_month() == b.year_month();
    }
    match (civil_to_icu_any(a, calendar), civil_to_icu_any(b, calendar)) {
        (Some(da), Some(db)) => {
            da.year().extended_year() == db.year().extended_year()
                && da.month().ordinal == db.month().ordinal
        }
        _ => a.year_month() == b.year_month(),
    }
}

/// Steps `anchor` forward or backward by `delta` months in `calendar`,
/// returning the first day of the target month.
pub(crate) fn step_calendar_month(
    anchor: CivilDate,
    calendar: CalendarSystem,
    delta: i32,
) -> Option<CivilDate> {
    if calendar.is_gregorian_grid() {
        return anchor
            .year_month()
            .add_months(delta)
            .map(|ym| ym.first_day());
    }
    let first = first_day_of_month(anchor, calendar);
    let mut cur = first;
    if delta > 0 {
        for _ in 0..delta {
            let last = last_day_of_month(cur, calendar);
            cur = last.add_days(1)?;
        }
    } else if delta < 0 {
        for _ in 0..delta.unsigned_abs() {
            let prev_last = cur.add_days(-1)?;
            cur = first_day_of_month(prev_last, calendar);
        }
    }
    Some(cur)
}

/// Steps `anchor` forward or backward by `delta` years in `calendar`,
/// returning a civil date inside the target calendar year.
pub(crate) fn step_calendar_year(
    anchor: CivilDate,
    calendar: CalendarSystem,
    delta: i32,
) -> Option<CivilDate> {
    if calendar.is_gregorian_grid() {
        return anchor.add_years(delta);
    }
    let cal_date = civil_to_icu_any(anchor, calendar)?;
    let duration = DateDuration::for_years(delta);
    let shifted = cal_date
        .try_added_with_options(duration, Default::default())
        .ok()?;
    icu_to_civil(&shifted)
}

/// Returns the extended year number of `date` in `calendar`.
pub(crate) fn calendar_extended_year(date: CivilDate, calendar: CalendarSystem) -> i32 {
    if calendar.is_gregorian_grid() {
        return date.year();
    }
    civil_to_icu_any(date, calendar)
        .map(|d| d.year().extended_year())
        .unwrap_or_else(|| date.year())
}

/// Builds the 42-cell (6×7) grid for the month containing `anchor` in `calendar`.
pub(crate) fn localized_month_grid(
    anchor: CivilDate,
    calendar: CalendarSystem,
    week_start: Weekday,
) -> [LocalizedGridCell; 42] {
    let first = first_day_of_month(anchor, calendar);
    let leading = i64::from(first.weekday().offset_from(week_start));
    let start_days = first.days_since_unix_epoch() - leading;

    let mut cells = [LocalizedGridCell {
        date: first,
        in_current_month: true,
        local_day: 1,
    }; 42];
    for (i, cell) in cells.iter_mut().enumerate() {
        let d = CivilDate::from_days_since_unix_epoch(start_days + i as i64).unwrap_or(first);
        *cell = LocalizedGridCell {
            date: d,
            in_current_month: same_calendar_month(d, first, calendar),
            local_day: local_day_of_month(d, calendar),
        };
    }
    cells
}

/// Lists every month slot in the calendar year containing `anchor` (12 months
/// for most calendars, 13 for Hebrew/Chinese/Dangi leap years and
/// Coptic/Ethiopian calendars).
pub(crate) fn localized_months_in_year(
    anchor: CivilDate,
    locale: &LocaleTag,
    calendar: CalendarSystem,
) -> Vec<LocalizedMonthSlot> {
    let formatter = LocaleFormatter::new(locale.clone());
    let first_of_anchor = first_day_of_month(anchor, calendar);

    if calendar.is_gregorian_grid() {
        let year = anchor.year();
        return (1..=12)
            .filter_map(|m| {
                let first_day = CivilDate::new(year, m, 1)?;
                let last_day = first_day.year_month().last_day();
                Some(LocalizedMonthSlot {
                    first_day,
                    last_day,
                    short_label: formatter.format_month_name(first_day, calendar, true),
                    full_label: formatter.format_month_name(first_day, calendar, false),
                    is_current: same_calendar_month(first_day, first_of_anchor, calendar),
                })
            })
            .collect();
    }

    let Some(cal_anchor) = civil_to_icu_any(first_of_anchor, calendar) else {
        return Vec::new();
    };
    let target_year = cal_anchor.year().extended_year();
    let total_months = cal_anchor.months_in_year();

    // Walk backward from `first_of_anchor` to month ordinal 1 of `target_year`.
    let mut cursor = first_of_anchor;
    let mut safety = 0u8;
    while safety < 14 {
        let Some(prev) = step_calendar_month(cursor, calendar, -1) else {
            break;
        };
        if calendar_extended_year(prev, calendar) != target_year {
            break;
        }
        cursor = prev;
        safety += 1;
    }

    let mut slots = Vec::with_capacity(usize::from(total_months));
    let mut cur = cursor;
    for _ in 0..total_months {
        if calendar_extended_year(cur, calendar) != target_year {
            break;
        }
        let last_day = last_day_of_month(cur, calendar);
        slots.push(LocalizedMonthSlot {
            first_day: cur,
            last_day,
            short_label: formatter.format_month_name(cur, calendar, true),
            full_label: formatter.format_month_name(cur, calendar, false),
            is_current: same_calendar_month(cur, first_of_anchor, calendar),
        });
        let Some(next) = last_day.add_days(1) else {
            break;
        };
        cur = next;
    }
    slots
}

/// Builds the 12-year page for the `Years` drill-down view in `calendar`.
pub(crate) fn localized_year_slots(
    anchor: CivilDate,
    locale: &LocaleTag,
    calendar: CalendarSystem,
    years_per_page: i32,
) -> (Vec<LocalizedYearSlot>, String) {
    let formatter = LocaleFormatter::new(locale.clone());
    let cur_ext_year = calendar_extended_year(anchor, calendar);
    let page_start = cur_ext_year.div_euclid(years_per_page) * years_per_page;

    let mut slots = Vec::with_capacity(years_per_page as usize);
    for offset in 0..years_per_page {
        let target_ext = page_start + offset;
        let delta = target_ext - cur_ext_year;
        let Some(rep) = step_calendar_year(anchor, calendar, delta) else {
            continue;
        };
        let (first_day, last_day) = year_bounds(rep, calendar);
        let label = formatter.format_year(rep, calendar);
        slots.push(LocalizedYearSlot {
            anchor_date: first_day_of_month(rep, calendar),
            first_day,
            last_day,
            label,
            is_current: target_ext == cur_ext_year,
        });
    }

    let header = match (slots.first(), slots.last()) {
        (Some(first), Some(last)) => format!("{} – {}", first.label, last.label),
        _ => format!("{page_start} – {}", page_start + years_per_page - 1),
    };
    (slots, header)
}

/// Returns the `(first_day, last_day)` civil-date bounds of the calendar year
/// containing `date`.
pub(crate) fn year_bounds(date: CivilDate, calendar: CalendarSystem) -> (CivilDate, CivilDate) {
    if calendar.is_gregorian_grid() {
        let y = date.year();
        let first = CivilDate::new(y, 1, 1).unwrap_or(date);
        let last = CivilDate::new(y, 12, 31).unwrap_or(date);
        return (first, last);
    }
    let ext = calendar_extended_year(date, calendar);
    let mut start = first_day_of_month(date, calendar);
    let mut guard = 0u8;
    while guard < 15 {
        let Some(prev) = step_calendar_month(start, calendar, -1) else {
            break;
        };
        if calendar_extended_year(prev, calendar) != ext {
            break;
        }
        start = prev;
        guard += 1;
    }
    let mut end = last_day_of_month(date, calendar);
    guard = 0;
    while guard < 15 {
        let Some(next_start) = end.add_days(1) else {
            break;
        };
        if calendar_extended_year(next_start, calendar) != ext {
            break;
        }
        end = last_day_of_month(next_start, calendar);
        guard += 1;
    }
    (start, end)
}

/// Populates a [`CalendarLocale`] from an ICU4X [`LocaleTag`] and optional
/// [`CalendarSystem`] override, pulling chrome button labels from the active
/// [`MessageCatalog`](super::MessageCatalog) when defined.
pub(crate) fn build_calendar_locale(
    locale: &LocaleTag,
    calendar_override: Option<CalendarSystem>,
) -> CalendarLocale {
    let calendar = calendar_override.unwrap_or_else(|| locale.calendar());
    let effective_locale = locale.with_calendar(calendar);
    let formatter = LocaleFormatter::new(effective_locale.clone());
    let week_start = week_start_for_locale(&effective_locale);

    // Populate Gregorian 12-month arrays so existing `CalendarLocale::month_name`
    // callers get localized month names even for Gregorian calendars.
    let mut month_names: [String; 12] = std::array::from_fn(|i| {
        let d = CivilDate::new(2026, (i + 1) as u8, 15).unwrap_or_else(CivilDate::today_utc);
        formatter.format_month_name(d, CalendarSystem::Gregorian, false)
    });
    let mut month_short_names: [String; 12] = std::array::from_fn(|i| {
        let d = CivilDate::new(2026, (i + 1) as u8, 15).unwrap_or_else(CivilDate::today_utc);
        formatter.format_month_name(d, CalendarSystem::Gregorian, true)
    });
    // Ensure non-empty fallback.
    let en_defaults = CalendarLocale::default();
    for i in 0..12 {
        if month_names[i].is_empty() {
            month_names[i] = en_defaults.month_names[i].clone();
        }
        if month_short_names[i].is_empty() {
            month_short_names[i] = en_defaults.month_short_names[i].clone();
        }
    }

    let weekdays = [
        Weekday::Sunday,
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
        Weekday::Saturday,
    ];
    let weekday_short_names: [String; 7] =
        std::array::from_fn(|i| formatter.format_weekday(weekdays[i], true));
    let weekday_full_names: [String; 7] =
        std::array::from_fn(|i| formatter.format_weekday(weekdays[i], false));

    let catalog_or = |key: &str, fallback: &str| -> String {
        super::try_t_in_locale(&effective_locale, key).unwrap_or_else(|| fallback.to_string())
    };

    let mut out = CalendarLocale {
        week_start,
        month_names,
        month_short_names,
        weekday_short_names,
        weekday_full_names,
        today_label: catalog_or("lumina-calendar-today", &en_defaults.today_label),
        clear_label: catalog_or("lumina-calendar-clear", &en_defaults.clear_label),
        prev_month_label: catalog_or("lumina-calendar-prev-month", &en_defaults.prev_month_label),
        next_month_label: catalog_or("lumina-calendar-next-month", &en_defaults.next_month_label),
        prev_year_label: catalog_or("lumina-calendar-prev-year", &en_defaults.prev_year_label),
        next_year_label: catalog_or("lumina-calendar-next-year", &en_defaults.next_year_label),
        prev_years_label: catalog_or("lumina-calendar-prev-years", &en_defaults.prev_years_label),
        next_years_label: catalog_or("lumina-calendar-next-years", &en_defaults.next_years_label),
        #[cfg(feature = "i18n")]
        i18n_locale: Some(effective_locale),
        #[cfg(feature = "i18n")]
        calendar_system: calendar,
    };
    out.set_i18n_calendar(calendar);
    out
}

/// Formats a descriptive localized accessible label for `date` in `calendar`.
pub(crate) fn format_accessible_date(
    locale: &LocaleTag,
    calendar: CalendarSystem,
    date: CivilDate,
    is_today: bool,
    today_label: &str,
) -> String {
    let formatter = LocaleFormatter::new(locale.with_calendar(calendar));
    let full = formatter.format_date_in_calendar(date, calendar, DateStyle::Full);
    if is_today {
        format!("{full}, {today_label}")
    } else {
        full
    }
}

/// Parses a user-typed date string for [`DatePicker`](crate::DatePicker):
///
/// 1. Normalizes locale-native decimal digits (Arabic-Indic, Extended
///    Arabic-Indic/Persian, Devanagari, Thai, fullwidth ASCII) to ASCII digits.
/// 2. Accepts ISO 8601 `YYYY-MM-DD` (and `YYYY/MM/DD`, `YYYY.MM.DD`) first for
///    Gregorian/ISO calendars; for non-Gregorian calendars, interprets 4-digit-
///    first numeric triples in the active calendar first (e.g., `1405-10-02`
///    in Persian or `5787-04-13` in Hebrew) before falling back to ISO.
/// 3. Accepts regional numeric order (`MM/DD/YYYY` for US/PH, `DD/MM/YYYY` or
///    `DD.MM.YYYY` elsewhere).
pub fn parse_localized_date(
    input: &str,
    locale: &LocaleTag,
    calendar: CalendarSystem,
) -> Option<CivilDate> {
    let ascii = normalize_unicode_digits(input.trim());
    if ascii.is_empty() {
        return None;
    }

    // Split on common date separators (`-`, `/`, `.`, or ASCII space).
    let parts: Vec<&str> = ascii
        .split(['-', '/', '.', ' '])
        .filter(|s| !s.is_empty())
        .collect();

    if parts.len() == 3 && parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit())) {
        let a: i32 = parts[0].parse().ok()?;
        let b: i32 = parts[1].parse().ok()?;
        let c: i32 = parts[2].parse().ok()?;

        // Year-first (`YYYY-MM-DD`): check non-Gregorian calendar first if active.
        if parts[0].len() == 4 {
            if !calendar.is_gregorian_grid()
                && let Some(d) = non_gregorian_ymd_to_civil(a, b, c, calendar)
            {
                return Some(d);
            }
            if let (Ok(m), Ok(day)) = (u8::try_from(b), u8::try_from(c))
                && let Some(d) = CivilDate::new(a, m, day)
            {
                return Some(d);
            }
        }

        // Year-last (`MM/DD/YYYY` or `DD.MM.YYYY` / `DD/MM/YYYY`).
        if parts[2].len() == 4 {
            let prefer_mdy = matches!(locale.region(), Some("US" | "PH" | "BZ" | "FM" | "PW"));
            let (m1, d1, m2, d2) = if prefer_mdy {
                (a, b, b, a)
            } else {
                (b, a, a, b)
            };
            if !calendar.is_gregorian_grid() {
                if let Some(d) = non_gregorian_ymd_to_civil(c, m1, d1, calendar) {
                    return Some(d);
                }
                if let Some(d) = non_gregorian_ymd_to_civil(c, m2, d2, calendar) {
                    return Some(d);
                }
            }
            if let (Ok(m), Ok(day)) = (u8::try_from(m1), u8::try_from(d1))
                && let Some(d) = CivilDate::new(c, m, day)
            {
                return Some(d);
            }
            if let (Ok(m), Ok(day)) = (u8::try_from(m2), u8::try_from(d2))
                && let Some(d) = CivilDate::new(c, m, day)
            {
                return Some(d);
            }
        }
    }

    CivilDate::parse_flexible(&ascii)
}

fn non_gregorian_ymd_to_civil(
    year: i32,
    month: i32,
    day: i32,
    calendar: CalendarSystem,
) -> Option<CivilDate> {
    let m = u8::try_from(month).ok()?;
    let d = u8::try_from(day).ok()?;
    let cal = AnyCalendar::new(calendar.to_icu_kind());
    let mut fields = icu_calendar::types::DateFields::default();
    fields.extended_year = Some(year);
    fields.ordinal_month = Some(m);
    fields.day = Some(d);
    let icu_date = IcuDate::try_from_fields(fields, Default::default(), cal).ok()?;
    icu_to_civil(&icu_date)
}

/// Converts common Unicode decimal digit blocks to ASCII `'0'..='9'`.
fn normalize_unicode_digits(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let mapped = match ch {
            // Arabic-Indic digits (U+0660..=U+0669)
            '\u{0660}'..='\u{0669}' => char::from(b'0' + (u32::from(ch) - 0x0660) as u8),
            // Extended Arabic-Indic / Persian digits (U+06F0..=U+06F9)
            '\u{06F0}'..='\u{06F9}' => char::from(b'0' + (u32::from(ch) - 0x06F0) as u8),
            // Devanagari digits (U+0966..=U+096F)
            '\u{0966}'..='\u{096F}' => char::from(b'0' + (u32::from(ch) - 0x0966) as u8),
            // Thai digits (U+0E50..=U+0E59)
            '\u{0E50}'..='\u{0E59}' => char::from(b'0' + (u32::from(ch) - 0x0E50) as u8),
            // Fullwidth ASCII digits (U+FF10..=U+FF19)
            '\u{FF10}'..='\u{FF19}' => char::from(b'0' + (u32::from(ch) - 0xFF10) as u8),
            // Arabic/Persian slash or fullwidth punctuation
            '\u{FF0F}' => '/',
            '\u{FF0D}' => '-',
            '\u{3002}' => '.',
            other => other,
        };
        out.push(mapped);
    }
    out
}
