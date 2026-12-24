//! Pure-Rust ICU4X formatters for numbers, compact decimals, percentages,
//! currencies, dates/times, relative time, plurals, and lists.

use std::collections::HashMap;
use std::fmt;
use std::str::FromStr;
use std::sync::Mutex;

use fixed_decimal::{Decimal, FloatPrecision, SignDisplay as FixedSignDisplay};
use icu_calendar::{AnyCalendar, Date as IcuDate};
use icu_datetime::fieldsets;
use icu_datetime::input::{DateTime as IcuDateTime, Time as IcuTime};
use icu_datetime::{DateTimeFormatter, DateTimeFormatterPreferences};
use icu_decimal::options::{DecimalFormatterOptions, GroupingStrategy as IcuGrouping};
use icu_decimal::{CompactDecimalFormatter, DecimalFormatter, DecimalFormatterPreferences};
use icu_experimental::dimension::currency::CurrencyType;
use icu_experimental::dimension::currency::formatter::{
    CurrencyFormatter, CurrencyFormatterPreferences,
};
use icu_experimental::dimension::currency::options::{CurrencyFormatterOptions, CurrencyUsage};
use icu_experimental::dimension::percent::formatter::{
    PercentFormatter, PercentFormatterPreferences,
};
use icu_experimental::dimension::percent::options::PercentFormatterOptions;
use icu_experimental::relativetime::options::Numeric as IcuRelativeNumeric;
use icu_experimental::relativetime::{
    RelativeTimeFormatter, RelativeTimeFormatterOptions, RelativeTimeFormatterPreferences,
};
use icu_list::ListFormatter;
use icu_list::options::{ListFormatterOptions, ListLength};
use icu_plurals::{PluralCategory as IcuPluralCategory, PluralOperands, PluralRules};
use writeable::Writeable;

use crate::widgets::CivilDate;

use super::locale::{CalendarSystem, I18nError, LocaleTag};

/// Validated 3-letter ISO 4217 currency code (e.g., `"USD"`, `"EUR"`, `"JPY"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CurrencyCode {
    bytes: [u8; 3],
}

impl CurrencyCode {
    /// US Dollar (`USD`).
    pub const USD: Self = Self { bytes: *b"USD" };
    /// Euro (`EUR`).
    pub const EUR: Self = Self { bytes: *b"EUR" };
    /// British Pound Sterling (`GBP`).
    pub const GBP: Self = Self { bytes: *b"GBP" };
    /// Japanese Yen (`JPY`).
    pub const JPY: Self = Self { bytes: *b"JPY" };
    /// Chinese Yuan Renminbi (`CNY`).
    pub const CNY: Self = Self { bytes: *b"CNY" };
    /// Swiss Franc (`CHF`).
    pub const CHF: Self = Self { bytes: *b"CHF" };
    /// Canadian Dollar (`CAD`).
    pub const CAD: Self = Self { bytes: *b"CAD" };
    /// Australian Dollar (`AUD`).
    pub const AUD: Self = Self { bytes: *b"AUD" };
    /// South Korean Won (`KRW`).
    pub const KRW: Self = Self { bytes: *b"KRW" };
    /// Indian Rupee (`INR`).
    pub const INR: Self = Self { bytes: *b"INR" };
    /// Brazilian Real (`BRL`).
    pub const BRL: Self = Self { bytes: *b"BRL" };
    /// Saudi Riyal (`SAR`).
    pub const SAR: Self = Self { bytes: *b"SAR" };
    /// Israeli New Shekel (`ILS`).
    pub const ILS: Self = Self { bytes: *b"ILS" };
    /// Iranian Rial (`IRR`).
    pub const IRR: Self = Self { bytes: *b"IRR" };
    /// Thai Baht (`THB`).
    pub const THB: Self = Self { bytes: *b"THB" };

    /// Parses a 3-letter ASCII alphabetic ISO 4217 currency code
    /// (case-insensitive, normalized to uppercase).
    pub fn try_new(code: &str) -> Result<Self, I18nError> {
        let trimmed = code.trim();
        let bytes = trimmed.as_bytes();
        if bytes.len() != 3 || !bytes.iter().all(u8::is_ascii_alphabetic) {
            return Err(I18nError::InvalidCurrencyCode {
                input: code.to_string(),
            });
        }
        Ok(Self {
            bytes: [
                bytes[0].to_ascii_uppercase(),
                bytes[1].to_ascii_uppercase(),
                bytes[2].to_ascii_uppercase(),
            ],
        })
    }

    /// Returns the uppercase 3-letter ISO 4217 code (e.g., `"USD"`).
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes).unwrap_or("XXX")
    }

    pub(crate) fn to_icu(self) -> Option<CurrencyType> {
        CurrencyType::try_from_str(self.as_str()).ok()
    }
}

impl fmt::Display for CurrencyCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for CurrencyCode {
    type Err = I18nError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_new(s)
    }
}

/// Grouping separator policy for decimal formatting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum GroupingStrategy {
    /// Render grouping separators according to locale defaults.
    #[default]
    Auto,
    /// Omit grouping separators.
    Never,
    /// Always render grouping separators when applicable.
    Always,
    /// Render grouping separators only for numbers with at least two digits
    /// before the final grouping boundary (e.g., `1000` vs `10,000`).
    Min2,
}

impl GroupingStrategy {
    const fn to_icu(self) -> IcuGrouping {
        match self {
            Self::Auto => IcuGrouping::Auto,
            Self::Never => IcuGrouping::Never,
            Self::Always => IcuGrouping::Always,
            Self::Min2 => IcuGrouping::Min2,
        }
    }
}

/// Sign display policy for formatted numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum SignDisplay {
    /// Display minus sign for negative values only.
    #[default]
    Auto,
    /// Never display a sign.
    Never,
    /// Always display `+` or `-` (including zero).
    Always,
    /// Display `+` or `-` for non-zero numbers; omit sign for zero.
    ExceptZero,
}

impl SignDisplay {
    const fn to_fixed(self) -> FixedSignDisplay {
        match self {
            Self::Auto => FixedSignDisplay::Auto,
            Self::Never => FixedSignDisplay::Never,
            Self::Always => FixedSignDisplay::Always,
            Self::ExceptZero => FixedSignDisplay::ExceptZero,
        }
    }
}

/// Options controlling decimal number formatting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct NumberOptions {
    /// Grouping separator policy.
    pub grouping: GroupingStrategy,
    /// Minimum integer digits (pads with leading zeros when set).
    pub min_integer_digits: Option<u8>,
    /// Minimum fractional digits (pads trailing zeros when set).
    pub min_fraction_digits: Option<u8>,
    /// Maximum fractional digits (rounds half-even when set).
    pub max_fraction_digits: Option<u8>,
    /// Sign display behavior.
    pub sign_display: SignDisplay,
}

impl NumberOptions {
    /// Creates default number formatting options.
    pub const fn new() -> Self {
        Self {
            grouping: GroupingStrategy::Auto,
            min_integer_digits: None,
            min_fraction_digits: None,
            max_fraction_digits: None,
            sign_display: SignDisplay::Auto,
        }
    }

    /// Sets the grouping separator strategy.
    pub const fn grouping(mut self, grouping: GroupingStrategy) -> Self {
        self.grouping = grouping;
        self
    }

    /// Sets minimum and maximum fractional digit bounds.
    pub const fn fraction_digits(mut self, min: u8, max: u8) -> Self {
        self.min_fraction_digits = Some(min);
        self.max_fraction_digits = Some(if max < min { min } else { max });
        self
    }

    /// Sets exact fixed fractional digits (both min and max equal to `digits`).
    pub const fn fixed_fraction_digits(mut self, digits: u8) -> Self {
        self.min_fraction_digits = Some(digits);
        self.max_fraction_digits = Some(digits);
        self
    }

    /// Sets minimum integer digits.
    pub const fn min_integer_digits(mut self, digits: u8) -> Self {
        self.min_integer_digits = Some(digits);
        self
    }

    /// Sets sign display behavior.
    pub const fn sign_display(mut self, sign: SignDisplay) -> Self {
        self.sign_display = sign;
        self
    }
}

/// Notation length for compact numbers (`"1.2K"` vs `"1.2 thousand"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum CompactStyle {
    /// Abbreviated compact notation (`"1.2K"`, `"150万"`).
    #[default]
    Short,
    /// Full-word compact notation (`"1.2 thousand"`, `"1,2 Millionen"`).
    Long,
}

/// Options controlling percentage formatting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct PercentOptions {
    /// Minimum fractional digits.
    pub min_fraction_digits: Option<u8>,
    /// Maximum fractional digits (defaults to `1` when unset so ratios like
    /// `0.425` format cleanly as `"42.5%"` without floating-point noise).
    pub max_fraction_digits: Option<u8>,
    /// Sign display behavior.
    pub sign_display: SignDisplay,
}

impl PercentOptions {
    /// Creates default percentage formatting options.
    pub const fn new() -> Self {
        Self {
            min_fraction_digits: None,
            max_fraction_digits: None,
            sign_display: SignDisplay::Auto,
        }
    }

    /// Sets minimum and maximum fractional digit bounds.
    pub const fn fraction_digits(mut self, min: u8, max: u8) -> Self {
        self.min_fraction_digits = Some(min);
        self.max_fraction_digits = Some(if max < min { min } else { max });
        self
    }

    /// Sets sign display behavior.
    pub const fn sign_display(mut self, sign: SignDisplay) -> Self {
        self.sign_display = sign;
        self
    }
}

/// How a currency identifier is rendered alongside the monetary amount.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum CurrencyDisplay {
    /// Standard localized symbol (e.g., `"US$"` or `"$"`).
    #[default]
    Symbol,
    /// Narrow localized symbol (e.g., `"$"` even outside the US).
    NarrowSymbol,
    /// ISO 4217 currency code (e.g., `"USD"`).
    Code,
    /// Localized pluralized currency name (e.g., `"US dollars"`).
    Name,
}

/// Options controlling currency formatting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct CurrencyOptions {
    /// Currency symbol/code/name presentation.
    pub display: CurrencyDisplay,
    /// When `true`, uses accounting sign formatting (e.g., `"($12.34)"` in `en-US`).
    pub accounting: bool,
}

impl CurrencyOptions {
    /// Creates default currency options (localized symbol, standard sign).
    pub const fn new() -> Self {
        Self {
            display: CurrencyDisplay::Symbol,
            accounting: false,
        }
    }

    /// Narrow currency symbol presentation (`$`, `€`, `¥`).
    pub const fn narrow() -> Self {
        Self {
            display: CurrencyDisplay::NarrowSymbol,
            accounting: false,
        }
    }

    /// ISO 4217 code presentation (`USD`, `EUR`, `JPY`).
    pub const fn code() -> Self {
        Self {
            display: CurrencyDisplay::Code,
            accounting: false,
        }
    }

    /// Localized full currency name (`"US dollars"`, `"Euro"`).
    pub const fn name() -> Self {
        Self {
            display: CurrencyDisplay::Name,
            accounting: false,
        }
    }

    /// Sets the currency display mode.
    pub const fn display(mut self, display: CurrencyDisplay) -> Self {
        self.display = display;
        self
    }

    /// Enables or disables accounting sign patterns for negative amounts.
    pub const fn accounting(mut self, accounting: bool) -> Self {
        self.accounting = accounting;
        self
    }
}

/// Date length preset for ICU4X semantic date skeletons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum DateStyle {
    /// Compact numeric date (e.g., `"12/23/26"`, `"23.12.26"`).
    Short,
    /// Abbreviated month name (e.g., `"Dec 23, 2026"`).
    #[default]
    Medium,
    /// Full month name (e.g., `"December 23, 2026"`).
    Long,
    /// Full date including weekday (e.g., `"Wednesday, December 23, 2026"`).
    Full,
}

/// Time length preset for ICU4X time formatting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum TimeStyle {
    /// Hours and minutes (e.g., `"2:30 PM"`, `"14:30"`).
    #[default]
    Short,
    /// Hours, minutes, and seconds (e.g., `"2:30:05 PM"`, `"14:30:05"`).
    Medium,
}

/// Validated wall-clock time-of-day (`00:00:00` .. `23:59:59`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct CivilTime {
    hour: u8,
    minute: u8,
    second: u8,
}

impl CivilTime {
    /// Creates a validated wall-clock time, returning `None` if any field is
    /// out of range (`hour >= 24`, `minute >= 60`, `second >= 60`).
    pub const fn new(hour: u8, minute: u8, second: u8) -> Option<Self> {
        if hour >= 24 || minute >= 60 || second >= 60 {
            return None;
        }
        Some(Self {
            hour,
            minute,
            second,
        })
    }

    /// Returns the hour (`0..=23`).
    pub const fn hour(self) -> u8 {
        self.hour
    }

    /// Returns the minute (`0..=59`).
    pub const fn minute(self) -> u8 {
        self.minute
    }

    /// Returns the second (`0..=59`).
    pub const fn second(self) -> u8 {
        self.second
    }
}

/// Time unit for relative time formatting (`"in 3 days"`, `"2 hours ago"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RelativeUnit {
    /// Seconds.
    Second,
    /// Minutes.
    Minute,
    /// Hours.
    Hour,
    /// Days.
    Day,
    /// Weeks.
    Week,
    /// Months.
    Month,
    /// Quarters.
    Quarter,
    /// Years.
    Year,
}

/// Length style for relative time formatting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum RelativeStyle {
    /// Full unit words (`"in 2 days"`, `"yesterday"`).
    #[default]
    Long,
    /// Abbreviated unit words (`"in 2 days"`, `"2 hr. ago"`).
    Short,
    /// Minimal unit words (`"in 2d"`, `"2h ago"`).
    Narrow,
}

/// Whether relative time uses natural words (`"yesterday"`) when available.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum RelativeNumeric {
    /// Use locale-specific words such as `"yesterday"`, `"today"`, `"tomorrow"`
    /// when defined by CLDR, falling back to numeric offsets otherwise.
    #[default]
    Auto,
    /// Always use numeric phrasing (`"1 day ago"`, `"in 0 days"`).
    Always,
}

/// Options controlling relative time formatting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct RelativeTimeOptions {
    /// Unit length style.
    pub style: RelativeStyle,
    /// Word vs always-numeric phrasing.
    pub numeric: RelativeNumeric,
}

impl RelativeTimeOptions {
    /// Creates default relative time options (`Long` + `Auto`).
    pub const fn new() -> Self {
        Self {
            style: RelativeStyle::Long,
            numeric: RelativeNumeric::Auto,
        }
    }

    /// Short-width relative time options (`"2 d ago"`).
    pub const fn short() -> Self {
        Self {
            style: RelativeStyle::Short,
            numeric: RelativeNumeric::Auto,
        }
    }

    /// Narrow-width relative time options (`"2d ago"`).
    pub const fn narrow() -> Self {
        Self {
            style: RelativeStyle::Narrow,
            numeric: RelativeNumeric::Auto,
        }
    }

    /// Sets unit length style.
    pub const fn style(mut self, style: RelativeStyle) -> Self {
        self.style = style;
        self
    }

    /// Sets whether natural words (`"yesterday"`) are used when available.
    pub const fn numeric(mut self, numeric: RelativeNumeric) -> Self {
        self.numeric = numeric;
        self
    }
}

/// CLDR plural category returned by [`LocaleFormatter::plural_category`] and
/// [`LocaleFormatter::ordinal_category`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PluralCategory {
    /// Explicit zero category (e.g., Arabic `0`).
    Zero,
    /// Singular category (e.g., English `1`, Russian `1, 21, 31`).
    One,
    /// Dual category (e.g., Arabic `2`, Welsh `2`).
    Two,
    /// Paucal / few category (e.g., Polish/Russian `2..=4`).
    Few,
    /// Many category (e.g., Polish/Russian `5..=20`, French `1_000_000`).
    Many,
    /// Default / catch-all category.
    Other,
}

impl PluralCategory {
    const fn from_icu(cat: IcuPluralCategory) -> Self {
        match cat {
            IcuPluralCategory::Zero => Self::Zero,
            IcuPluralCategory::One => Self::One,
            IcuPluralCategory::Two => Self::Two,
            IcuPluralCategory::Few => Self::Few,
            IcuPluralCategory::Many => Self::Many,
            IcuPluralCategory::Other => Self::Other,
        }
    }

    /// Returns the CLDR keyword string (`"zero"`, `"one"`, `"two"`, `"few"`, `"many"`, `"other"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Zero => "zero",
            Self::One => "one",
            Self::Two => "two",
            Self::Few => "few",
            Self::Many => "many",
            Self::Other => "other",
        }
    }
}

/// Conjunction type for localized list formatting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum ListKind {
    /// Conjunction (`"A, B, and C"`).
    #[default]
    And,
    /// Disjunction (`"A, B, or C"`).
    Or,
    /// Unit / measurement list (`"3 feet, 7 inches"`).
    Unit,
}

/// Width style for localized list formatting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum ListWidth {
    /// Standard full conjunction (`"A, B, and C"`).
    #[default]
    Wide,
    /// Abbreviated conjunction (`"A, B, & C"`).
    Short,
    /// Minimal separator (`"A, B, C"`).
    Narrow,
}

impl ListWidth {
    const fn to_icu(self) -> ListLength {
        match self {
            Self::Wide => ListLength::Wide,
            Self::Short => ListLength::Short,
            Self::Narrow => ListLength::Narrow,
        }
    }
}

/// Internal memoized ICU4X formatters for one [`LocaleTag`].
#[derive(Default)]
struct FormatterCache {
    decimals: HashMap<GroupingStrategy, DecimalFormatter>,
    compact: HashMap<CompactStyle, CompactDecimalFormatter>,
    percent: Option<PercentFormatter<DecimalFormatter>>,
    currencies: HashMap<(CurrencyCode, CurrencyOptions), CurrencyFormatter<DecimalFormatter>>,
    relative: HashMap<(RelativeUnit, RelativeTimeOptions), RelativeTimeFormatter>,
    cardinal_plurals: Option<PluralRules>,
    ordinal_plurals: Option<PluralRules>,
    lists: HashMap<(ListKind, ListWidth), ListFormatter>,
}

/// Locale-aware pure-Rust ICU4X formatter bound to a [`LocaleTag`].
///
/// Internally caches constructed ICU4X formatters so repeated calls inside
/// reactive UI build closures pay no redundant CLDR payload lookups.
/// `LocaleFormatter` is `Send + Sync` and safe to share via `Arc`.
pub struct LocaleFormatter {
    locale: LocaleTag,
    cache: Mutex<FormatterCache>,
}

impl fmt::Debug for LocaleFormatter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LocaleFormatter")
            .field("locale", &self.locale)
            .finish_non_exhaustive()
    }
}

impl LocaleFormatter {
    /// Creates a formatter for `locale`.
    pub fn new(locale: LocaleTag) -> Self {
        Self {
            locale,
            cache: Mutex::new(FormatterCache::default()),
        }
    }

    /// Parses a BCP-47 tag and creates a formatter for it.
    pub fn try_from_str(tag: &str) -> Result<Self, I18nError> {
        Ok(Self::new(LocaleTag::parse(tag)?))
    }

    /// Returns the [`LocaleTag`] bound to this formatter.
    pub fn locale(&self) -> &LocaleTag {
        &self.locale
    }

    /// Formats a signed 64-bit integer with locale-appropriate grouping and digits.
    pub fn format_i64(&self, value: i64) -> String {
        let dec = Decimal::from(value);
        self.format_fixed_decimal(&dec, GroupingStrategy::Auto)
    }

    /// Formats a floating-point number with default locale grouping and digits.
    pub fn format_f64(&self, value: f64) -> String {
        self.format_number(value, NumberOptions::default())
    }

    /// Formats a floating-point number with explicit [`NumberOptions`].
    pub fn format_number(&self, value: f64, options: NumberOptions) -> String {
        let Some(mut dec) = f64_to_decimal(value) else {
            return value.to_string();
        };
        apply_number_options(&mut dec, options);
        self.format_fixed_decimal(&dec, options.grouping)
    }

    /// Formats a number in compact notation (e.g., `"1.2K"`, `"1,2 Mio."`, `"150万"`).
    pub fn format_compact(&self, value: f64, style: CompactStyle) -> String {
        let Some(mut dec) = f64_to_decimal(value) else {
            return value.to_string();
        };
        dec.trim_end();
        let mut guard = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if let std::collections::hash_map::Entry::Vacant(e) = guard.compact.entry(style) {
            let prefs = self.locale.as_icu().into();
            let built = match style {
                CompactStyle::Short => {
                    CompactDecimalFormatter::try_new_short(prefs, Default::default())
                }
                CompactStyle::Long => {
                    CompactDecimalFormatter::try_new_long(prefs, Default::default())
                }
            };
            if let Ok(fmt) = built {
                e.insert(fmt);
            }
        }
        if let Some(fmt) = guard.compact.get(&style) {
            fmt.format(&dec).write_to_string().into_owned()
        } else {
            drop(guard);
            self.format_f64(value)
        }
    }

    /// Formats a ratio as a localized percentage (`0.425` → `"42.5%"` / `"42,5 %"`).
    pub fn format_percent(&self, ratio: f64) -> String {
        self.format_percent_with(ratio, PercentOptions::default())
    }

    /// Formats a ratio as a localized percentage with explicit [`PercentOptions`].
    pub fn format_percent_with(&self, ratio: f64, options: PercentOptions) -> String {
        let Some(mut dec) = f64_to_decimal(ratio) else {
            return ratio.to_string();
        };
        // Multiply by 100 in exact decimal space and strip any leading zero
        // carried over from `0.xxx` inputs (e.g., `0.425` → `42.5`, not `042.5`).
        dec.multiply_pow10(2);
        dec.trim_start();
        let max_frac = options.max_fraction_digits.unwrap_or(1);
        dec.round(-(max_frac as i16));
        if let Some(min_frac) = options.min_fraction_digits {
            dec.pad_end(-(min_frac as i16));
        } else {
            dec.trim_end();
        }
        dec.apply_sign_display(options.sign_display.to_fixed());

        let mut guard = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if guard.percent.is_none() {
            let prefs: PercentFormatterPreferences = self.locale.as_icu().into();
            if let Ok(fmt) = PercentFormatter::try_new(prefs, PercentFormatterOptions::default()) {
                guard.percent = Some(fmt);
            }
        }
        if let Some(fmt) = guard.percent.as_ref() {
            fmt.format(&dec).write_to_string().into_owned()
        } else {
            drop(guard);
            format!(
                "{}%",
                self.format_fixed_decimal(&dec, GroupingStrategy::Auto)
            )
        }
    }

    /// Formats a monetary amount using the locale's currency conventions
    /// (e.g., `"$1,234.50"`, `"1.234,50 €"`, `"￥1,235"`).
    pub fn format_currency(&self, amount: f64, currency: CurrencyCode) -> String {
        self.format_currency_with(amount, currency, CurrencyOptions::default())
    }

    /// Formats a monetary amount with explicit [`CurrencyOptions`].
    pub fn format_currency_with(
        &self,
        amount: f64,
        currency: CurrencyCode,
        options: CurrencyOptions,
    ) -> String {
        let Some(dec) = f64_to_decimal(amount) else {
            return format!("{amount} {currency}");
        };
        let Some(icu_currency) = currency.to_icu() else {
            return format!("{amount} {currency}");
        };
        let key = (currency, options);
        let mut guard = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if let std::collections::hash_map::Entry::Vacant(e) = guard.currencies.entry(key) {
            let prefs: CurrencyFormatterPreferences = self.locale.as_icu().into();
            let mut icu_opts = CurrencyFormatterOptions::default();
            icu_opts.usage = if options.accounting {
                CurrencyUsage::Accounting
            } else {
                CurrencyUsage::Standard
            };
            let built = match options.display {
                CurrencyDisplay::Symbol => {
                    CurrencyFormatter::try_new_symbol(prefs, icu_currency, icu_opts)
                }
                CurrencyDisplay::NarrowSymbol => {
                    CurrencyFormatter::try_new_symbol_narrow(prefs, icu_currency, icu_opts)
                }
                CurrencyDisplay::Code => {
                    CurrencyFormatter::try_new_code(prefs, icu_currency, icu_opts)
                }
                CurrencyDisplay::Name => CurrencyFormatter::try_new_name(prefs, icu_currency),
            };
            if let Ok(fmt) = built {
                e.insert(fmt);
            }
        }
        if let Some(fmt) = guard.currencies.get(&key) {
            fmt.format_fixed_decimal(&dec)
                .write_to_string()
                .into_owned()
        } else {
            drop(guard);
            format!(
                "{} {}",
                self.format_number(amount, NumberOptions::new().fixed_fraction_digits(2)),
                currency
            )
        }
    }

    /// Formats a [`CivilDate`] using this formatter's locale and active calendar.
    pub fn format_date(&self, date: CivilDate, style: DateStyle) -> String {
        self.format_date_in_calendar(date, self.locale.calendar(), style)
    }

    /// Parses a user-entered number string according to this locale's decimal
    /// and grouping separators, Unicode digits (such as Arabic-Indic `٠-٩` or
    /// fullwidth `０-９`), and Unicode minus (`−`).
    ///
    /// Also accepts plain ASCII decimals (e.g. `"12.50"`) when the input has no
    /// locale decimal separator and `.` is not used as a valid 3-digit grouping
    /// separator.
    pub fn parse_number(&self, input: &str) -> Option<f64> {
        let (dec_sep, grp_sep) = self.decimal_and_grouping_separators();
        parse_localized_number_with_seps(input, &dec_sep, &grp_sep)
    }

    /// Extracts the locale's ground-truth `(decimal_separator, grouping_separator)`
    /// strings directly from ICU4X `DecimalFormatter`.
    fn decimal_and_grouping_separators(&self) -> (String, String) {
        let sample = self.format_number(
            1234.5,
            NumberOptions::new()
                .fixed_fraction_digits(1)
                .grouping(GroupingStrategy::Always),
        );
        // Normalize digits so `1234.5` becomes `1<grp>234<dec>5` in any numbering system.
        let norm = normalize_unicode_digits(&sample);
        let grp_sep = norm
            .find('1')
            .and_then(|i1| {
                norm[i1 + 1..]
                    .find("234")
                    .map(|off| norm[i1 + 1..i1 + 1 + off].to_string())
            })
            .unwrap_or_else(|| ",".to_string());
        let dec_sep = norm
            .find("234")
            .and_then(|i2| {
                let after = i2 + 3;
                norm[after..]
                    .find('5')
                    .map(|off| norm[after..after + off].to_string())
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| ".".to_string());
        (dec_sep, grp_sep)
    }

    /// Formats a [`CivilDate`] in an explicit [`CalendarSystem`].
    pub fn format_date_in_calendar(
        &self,
        date: CivilDate,
        calendar: CalendarSystem,
        style: DateStyle,
    ) -> String {
        let Some(cal_date) = civil_to_icu_any(date, calendar) else {
            return date.format_iso();
        };
        let eff_locale = self.locale.with_calendar(calendar);
        let prefs: DateTimeFormatterPreferences = eff_locale.as_icu().into();
        match style {
            DateStyle::Short => DateTimeFormatter::try_new(prefs, fieldsets::YMD::short())
                .map(|f| f.format(&cal_date).write_to_string().into_owned()),
            DateStyle::Medium => DateTimeFormatter::try_new(prefs, fieldsets::YMD::medium())
                .map(|f| f.format(&cal_date).write_to_string().into_owned()),
            DateStyle::Long => DateTimeFormatter::try_new(prefs, fieldsets::YMD::long())
                .map(|f| f.format(&cal_date).write_to_string().into_owned()),
            DateStyle::Full => DateTimeFormatter::try_new(prefs, fieldsets::YMDE::long())
                .map(|f| f.format(&cal_date).write_to_string().into_owned()),
        }
        .unwrap_or_else(|_| date.format_iso())
    }

    /// Formats a calendar month + year header (e.g., `"December 2026"`,
    /// `"令和8年12月"`, `"دی ۱۴۰۵"`, `"Kislev 5787"`).
    pub fn format_month_year(&self, date: CivilDate, calendar: CalendarSystem) -> String {
        let Some(cal_date) = civil_to_icu_any(date, calendar) else {
            return format!("{:04}-{:02}", date.year(), date.month());
        };
        let eff_locale = self.locale.with_calendar(calendar);
        let prefs: DateTimeFormatterPreferences = eff_locale.as_icu().into();
        DateTimeFormatter::try_new(prefs, fieldsets::YM::long())
            .map(|f| f.format(&cal_date).write_to_string().into_owned())
            .unwrap_or_else(|_| format!("{:04}-{:02}", date.year(), date.month()))
    }

    /// Formats a standalone localized month name (`long` or `short`) for `date`
    /// in `calendar`.
    pub fn format_month_name(
        &self,
        date: CivilDate,
        calendar: CalendarSystem,
        short: bool,
    ) -> String {
        let Some(cal_date) = civil_to_icu_any(date, calendar) else {
            return date.month().to_string();
        };
        let eff_locale = self.locale.with_calendar(calendar);
        let prefs: DateTimeFormatterPreferences = eff_locale.as_icu().into();
        let res = if short {
            DateTimeFormatter::try_new(prefs, fieldsets::M::medium())
                .map(|f| f.format(&cal_date).write_to_string().into_owned())
        } else {
            DateTimeFormatter::try_new(prefs, fieldsets::M::long())
                .map(|f| f.format(&cal_date).write_to_string().into_owned())
        };
        res.unwrap_or_else(|_| date.month().to_string())
    }

    /// Formats a standalone localized year (including era when applicable, such
    /// as `"令和8年"` in Japanese or `"5787"` in Hebrew).
    pub fn format_year(&self, date: CivilDate, calendar: CalendarSystem) -> String {
        let Some(cal_date) = civil_to_icu_any(date, calendar) else {
            return date.year().to_string();
        };
        let eff_locale = self.locale.with_calendar(calendar);
        let prefs: DateTimeFormatterPreferences = eff_locale.as_icu().into();
        DateTimeFormatter::try_new(prefs, fieldsets::Y::medium())
            .map(|f| f.format(&cal_date).write_to_string().into_owned())
            .unwrap_or_else(|_| date.year().to_string())
    }

    /// Formats a standalone weekday name (`short` or `long`).
    pub fn format_weekday(&self, weekday: crate::widgets::Weekday, short: bool) -> String {
        let icu_wd = match weekday {
            crate::widgets::Weekday::Sunday => icu_calendar::types::Weekday::Sunday,
            crate::widgets::Weekday::Monday => icu_calendar::types::Weekday::Monday,
            crate::widgets::Weekday::Tuesday => icu_calendar::types::Weekday::Tuesday,
            crate::widgets::Weekday::Wednesday => icu_calendar::types::Weekday::Wednesday,
            crate::widgets::Weekday::Thursday => icu_calendar::types::Weekday::Thursday,
            crate::widgets::Weekday::Friday => icu_calendar::types::Weekday::Friday,
            crate::widgets::Weekday::Saturday => icu_calendar::types::Weekday::Saturday,
        };
        let prefs: DateTimeFormatterPreferences = self.locale.as_icu().into();
        let res = if short {
            DateTimeFormatter::try_new(prefs, fieldsets::E::short())
                .map(|f| f.format(&icu_wd).write_to_string().into_owned())
        } else {
            DateTimeFormatter::try_new(prefs, fieldsets::E::long())
                .map(|f| f.format(&icu_wd).write_to_string().into_owned())
        };
        res.unwrap_or_else(|_| format!("{weekday:?}"))
    }

    /// Formats a day-of-month number (`1..=31`) using this locale's numbering
    /// system without grouping separators.
    pub fn format_day_number(&self, day: u8) -> String {
        let dec = Decimal::from(day);
        self.format_fixed_decimal(&dec, GroupingStrategy::Never)
    }

    /// Formats a wall-clock [`CivilTime`].
    pub fn format_time(&self, time: CivilTime, style: TimeStyle) -> String {
        let Ok(icu_time) = IcuTime::try_new(time.hour, time.minute, time.second, 0) else {
            return format!("{:02}:{:02}", time.hour, time.minute);
        };
        let prefs: DateTimeFormatterPreferences = self.locale.as_icu().into();
        let res = match style {
            TimeStyle::Short => DateTimeFormatter::try_new(prefs, fieldsets::T::hm())
                .map(|f| f.format(&icu_time).write_to_string().into_owned()),
            TimeStyle::Medium => DateTimeFormatter::try_new(prefs, fieldsets::T::hms())
                .map(|f| f.format(&icu_time).write_to_string().into_owned()),
        };
        res.unwrap_or_else(|_| format!("{:02}:{:02}", time.hour, time.minute))
    }

    /// Formats a combined [`CivilDate`] and [`CivilTime`] in this locale's
    /// active calendar system.
    pub fn format_date_time(
        &self,
        date: CivilDate,
        time: CivilTime,
        date_style: DateStyle,
        time_style: TimeStyle,
    ) -> String {
        let Some(cal_date) = civil_to_icu_any(date, self.locale.calendar()) else {
            return format!("{} {:02}:{:02}", date.format_iso(), time.hour, time.minute);
        };
        let Ok(icu_time) = IcuTime::try_new(time.hour, time.minute, time.second, 0) else {
            return self.format_date(date, date_style);
        };
        let dt = IcuDateTime {
            date: cal_date,
            time: icu_time,
        };
        let prefs: DateTimeFormatterPreferences = self.locale.as_icu().into();
        let res = match (date_style, time_style) {
            (DateStyle::Short, TimeStyle::Short) => {
                DateTimeFormatter::try_new(prefs, fieldsets::YMD::short().with_time_hm())
                    .map(|f| f.format(&dt).write_to_string().into_owned())
            }
            (DateStyle::Short, TimeStyle::Medium) => {
                DateTimeFormatter::try_new(prefs, fieldsets::YMD::short().with_time_hms())
                    .map(|f| f.format(&dt).write_to_string().into_owned())
            }
            (DateStyle::Medium, TimeStyle::Short) => {
                DateTimeFormatter::try_new(prefs, fieldsets::YMD::medium().with_time_hm())
                    .map(|f| f.format(&dt).write_to_string().into_owned())
            }
            (DateStyle::Medium, TimeStyle::Medium) => {
                DateTimeFormatter::try_new(prefs, fieldsets::YMD::medium().with_time_hms())
                    .map(|f| f.format(&dt).write_to_string().into_owned())
            }
            (DateStyle::Long, TimeStyle::Short) => {
                DateTimeFormatter::try_new(prefs, fieldsets::YMD::long().with_time_hm())
                    .map(|f| f.format(&dt).write_to_string().into_owned())
            }
            (DateStyle::Long, TimeStyle::Medium) => {
                DateTimeFormatter::try_new(prefs, fieldsets::YMD::long().with_time_hms())
                    .map(|f| f.format(&dt).write_to_string().into_owned())
            }
            (DateStyle::Full, TimeStyle::Short) => {
                DateTimeFormatter::try_new(prefs, fieldsets::YMDE::long().with_time_hm())
                    .map(|f| f.format(&dt).write_to_string().into_owned())
            }
            (DateStyle::Full, TimeStyle::Medium) => {
                DateTimeFormatter::try_new(prefs, fieldsets::YMDE::long().with_time_hms())
                    .map(|f| f.format(&dt).write_to_string().into_owned())
            }
        };
        res.unwrap_or_else(|_| {
            format!(
                "{}, {}",
                self.format_date(date, date_style),
                self.format_time(time, time_style)
            )
        })
    }

    /// Formats a signed relative time offset (`-2` = 2 units ago, `0` = now/today,
    /// `+3` = in 3 units) with default [`RelativeTimeOptions`].
    pub fn format_relative(&self, delta: i64, unit: RelativeUnit) -> String {
        self.format_relative_with(delta, unit, RelativeTimeOptions::default())
    }

    /// Formats a signed relative time offset with explicit [`RelativeTimeOptions`].
    pub fn format_relative_with(
        &self,
        delta: i64,
        unit: RelativeUnit,
        options: RelativeTimeOptions,
    ) -> String {
        let dec = Decimal::from(delta);
        let key = (unit, options);
        let mut guard = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if let std::collections::hash_map::Entry::Vacant(e) = guard.relative.entry(key) {
            let prefs: RelativeTimeFormatterPreferences = self.locale.as_icu().into();
            let icu_opts =
                RelativeTimeFormatterOptions::default().with_numeric(match options.numeric {
                    RelativeNumeric::Auto => IcuRelativeNumeric::Auto,
                    RelativeNumeric::Always => IcuRelativeNumeric::Always,
                });
            let built = build_relative_formatter(prefs, unit, options.style, icu_opts);
            if let Ok(fmt) = built {
                e.insert(fmt);
            }
        }
        if let Some(fmt) = guard.relative.get(&key) {
            fmt.format(dec).write_to_string().into_owned()
        } else {
            format!("{delta}")
        }
    }

    /// Returns the CLDR cardinal plural category for an integer count.
    pub fn plural_category(&self, count: i64) -> PluralCategory {
        let mut guard = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if guard.cardinal_plurals.is_none()
            && let Ok(rules) = PluralRules::try_new_cardinal(self.locale.as_icu().into())
        {
            guard.cardinal_plurals = Some(rules);
        }
        guard
            .cardinal_plurals
            .as_ref()
            .map(|r| PluralCategory::from_icu(r.category_for(count)))
            .unwrap_or(PluralCategory::Other)
    }

    /// Returns the CLDR cardinal plural category for a decimal value rounded to
    /// `fraction_digits` visible fraction digits (significant in CLDR rules
    /// where `1.0` can differ from `1`).
    pub fn plural_category_f64(&self, value: f64, fraction_digits: u8) -> PluralCategory {
        let Some(mut dec) = f64_to_decimal(value) else {
            return PluralCategory::Other;
        };
        dec.round(-(fraction_digits as i16));
        dec.pad_end(-(fraction_digits as i16));
        let operands = PluralOperands::from(&dec);
        let mut guard = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if guard.cardinal_plurals.is_none()
            && let Ok(rules) = PluralRules::try_new_cardinal(self.locale.as_icu().into())
        {
            guard.cardinal_plurals = Some(rules);
        }
        guard
            .cardinal_plurals
            .as_ref()
            .map(|r| PluralCategory::from_icu(r.category_for(operands)))
            .unwrap_or(PluralCategory::Other)
    }

    /// Returns the CLDR ordinal plural category for an integer rank (`1st`, `2nd`, `3rd`).
    pub fn ordinal_category(&self, rank: i64) -> PluralCategory {
        let mut guard = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if guard.ordinal_plurals.is_none()
            && let Ok(rules) = PluralRules::try_new_ordinal(self.locale.as_icu().into())
        {
            guard.ordinal_plurals = Some(rules);
        }
        guard
            .ordinal_plurals
            .as_ref()
            .map(|r| PluralCategory::from_icu(r.category_for(rank)))
            .unwrap_or(PluralCategory::Other)
    }

    /// Formats a list of strings using CLDR conjunction/disjunction/unit patterns.
    pub fn format_list<S: AsRef<str>>(
        &self,
        items: &[S],
        kind: ListKind,
        width: ListWidth,
    ) -> String {
        let key = (kind, width);
        let mut guard = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if let std::collections::hash_map::Entry::Vacant(e) = guard.lists.entry(key) {
            let prefs = self.locale.as_icu().into();
            let opts = ListFormatterOptions::default().with_length(width.to_icu());
            let built = match kind {
                ListKind::And => ListFormatter::try_new_and(prefs, opts),
                ListKind::Or => ListFormatter::try_new_or(prefs, opts),
                ListKind::Unit => ListFormatter::try_new_unit(prefs, opts),
            };
            if let Ok(fmt) = built {
                e.insert(fmt);
            }
        }
        if let Some(fmt) = guard.lists.get(&key) {
            fmt.format(items.iter().map(AsRef::as_ref))
                .write_to_string()
                .into_owned()
        } else {
            items
                .iter()
                .map(AsRef::as_ref)
                .collect::<Vec<_>>()
                .join(", ")
        }
    }

    fn format_fixed_decimal(&self, dec: &Decimal, grouping: GroupingStrategy) -> String {
        let mut guard = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if let std::collections::hash_map::Entry::Vacant(e) = guard.decimals.entry(grouping) {
            let prefs: DecimalFormatterPreferences = self.locale.as_icu().into();
            let opts = DecimalFormatterOptions::from(grouping.to_icu());
            if let Ok(fmt) = DecimalFormatter::try_new(prefs, opts) {
                e.insert(fmt);
            }
        }
        if let Some(fmt) = guard.decimals.get(&grouping) {
            fmt.format(dec).write_to_string().into_owned()
        } else {
            dec.to_string()
        }
    }
}

pub(crate) fn civil_to_icu_any(
    date: CivilDate,
    calendar: CalendarSystem,
) -> Option<IcuDate<AnyCalendar>> {
    let iso = IcuDate::try_new_iso(date.year(), date.month(), date.day()).ok()?;
    Some(iso.to_calendar(AnyCalendar::new(calendar.to_icu_kind())))
}

fn f64_to_decimal(value: f64) -> Option<Decimal> {
    if !value.is_finite() {
        return None;
    }
    let normalized = if value == 0.0 { 0.0 } else { value };
    Decimal::try_from_f64(normalized, FloatPrecision::RoundTrip).ok()
}

fn normalize_unicode_digits(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            // Arabic-Indic ٠-٩
            '\u{0660}'..='\u{0669}' => {
                out.push((b'0' + (ch as u32 - 0x0660) as u8) as char);
            }
            // Extended Arabic-Indic / Persian ۰-۹
            '\u{06F0}'..='\u{06F9}' => {
                out.push((b'0' + (ch as u32 - 0x06F0) as u8) as char);
            }
            // Devanagari ०-९
            '\u{0966}'..='\u{096F}' => {
                out.push((b'0' + (ch as u32 - 0x0966) as u8) as char);
            }
            // Thai ๐-๙
            '\u{0E50}'..='\u{0E59}' => {
                out.push((b'0' + (ch as u32 - 0x0E50) as u8) as char);
            }
            // Fullwidth ０-９
            '\u{FF10}'..='\u{FF19}' => {
                out.push((b'0' + (ch as u32 - 0xFF10) as u8) as char);
            }
            // Arabic decimal separator ٫ (U+066B) & thousands separator ٬ (U+066C) stay intact
            // Unicode minus sign & fullwidth hyphen/plus
            '\u{2212}' | '\u{FF0D}' => out.push('-'),
            '\u{FF0B}' => out.push('+'),
            // Strip invisible bidi control characters
            '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{2066}'..='\u{2069}' => {}
            other => out.push(other),
        }
    }
    out
}

fn is_valid_three_digit_grouping(s: &str, sep: &str) -> bool {
    if sep.is_empty() || !s.contains(sep) {
        return false;
    }
    let unsigned = s.strip_prefix(['-', '+']).unwrap_or(s);
    let mut parts = unsigned.split(sep);
    let Some(first) = parts.next() else {
        return false;
    };
    if first.is_empty() || first.len() > 3 || !first.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let mut saw_group = false;
    for part in parts {
        saw_group = true;
        if part.len() != 3 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
    }
    saw_group
}

fn parse_localized_number_with_seps(input: &str, dec_sep: &str, grp_sep: &str) -> Option<f64> {
    let norm = normalize_unicode_digits(input);
    let trimmed = norm.trim();
    if trimmed.is_empty() {
        return None;
    }

    // Remove whitespace / NBSP / NNBSP / thin space (often used as grouping in fr-FR/ru-RU)
    let compact: String = trimmed
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(*c, '\u{00A0}' | '\u{202F}' | '\u{2009}'))
        .collect();
    if compact.is_empty() {
        return None;
    }

    // Fast path: locale uses `.` as decimal separator (e.g. en-US, ja-JP).
    if dec_sep == "." {
        let cleaned = if !grp_sep.is_empty() && grp_sep != "." {
            compact.replace(grp_sep, "")
        } else {
            compact
        };
        return cleaned.parse::<f64>().ok().filter(|v| v.is_finite());
    }

    // Locale uses a non-`.` decimal separator (e.g. `,` in de-DE/fr-FR, `٫` in ar-EG).
    let has_locale_dec = compact.contains(dec_sep);
    let normalized = if has_locale_dec {
        let without_grp = if !grp_sep.is_empty() && grp_sep != dec_sep {
            compact.replace(grp_sep, "")
        } else {
            compact
        };
        without_grp.replace(dec_sep, ".")
    } else if !grp_sep.is_empty() && is_valid_three_digit_grouping(&compact, grp_sep) {
        compact.replace(grp_sep, "")
    } else if compact.contains(',') && !compact.contains('.') && dec_sep != "," {
        // Also accept ASCII `,` if locale uses Arabic decimal `٫` and no `.` is present.
        compact.replace(',', ".")
    } else {
        // Plain integer or fallback ASCII decimal (e.g. "12.50" pasted into a de-DE field).
        compact
    };

    normalized.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn apply_number_options(dec: &mut Decimal, options: NumberOptions) {
    if let Some(max_frac) = options.max_fraction_digits {
        dec.round(-(max_frac as i16));
    }
    if let Some(min_frac) = options.min_fraction_digits {
        dec.pad_end(-(min_frac as i16));
    } else if options.max_fraction_digits.is_some() {
        dec.trim_end();
    }
    if let Some(min_int) = options.min_integer_digits
        && min_int > 0
    {
        dec.pad_start(min_int as i16);
    }
    dec.apply_sign_display(options.sign_display.to_fixed());
}

fn build_relative_formatter(
    prefs: RelativeTimeFormatterPreferences,
    unit: RelativeUnit,
    style: RelativeStyle,
    opts: RelativeTimeFormatterOptions,
) -> Result<RelativeTimeFormatter, icu_provider::DataError> {
    match (unit, style) {
        (RelativeUnit::Second, RelativeStyle::Long) => {
            RelativeTimeFormatter::try_new_long_second(prefs, opts)
        }
        (RelativeUnit::Second, RelativeStyle::Short) => {
            RelativeTimeFormatter::try_new_short_second(prefs, opts)
        }
        (RelativeUnit::Second, RelativeStyle::Narrow) => {
            RelativeTimeFormatter::try_new_narrow_second(prefs, opts)
        }
        (RelativeUnit::Minute, RelativeStyle::Long) => {
            RelativeTimeFormatter::try_new_long_minute(prefs, opts)
        }
        (RelativeUnit::Minute, RelativeStyle::Short) => {
            RelativeTimeFormatter::try_new_short_minute(prefs, opts)
        }
        (RelativeUnit::Minute, RelativeStyle::Narrow) => {
            RelativeTimeFormatter::try_new_narrow_minute(prefs, opts)
        }
        (RelativeUnit::Hour, RelativeStyle::Long) => {
            RelativeTimeFormatter::try_new_long_hour(prefs, opts)
        }
        (RelativeUnit::Hour, RelativeStyle::Short) => {
            RelativeTimeFormatter::try_new_short_hour(prefs, opts)
        }
        (RelativeUnit::Hour, RelativeStyle::Narrow) => {
            RelativeTimeFormatter::try_new_narrow_hour(prefs, opts)
        }
        (RelativeUnit::Day, RelativeStyle::Long) => {
            RelativeTimeFormatter::try_new_long_day(prefs, opts)
        }
        (RelativeUnit::Day, RelativeStyle::Short) => {
            RelativeTimeFormatter::try_new_short_day(prefs, opts)
        }
        (RelativeUnit::Day, RelativeStyle::Narrow) => {
            RelativeTimeFormatter::try_new_narrow_day(prefs, opts)
        }
        (RelativeUnit::Week, RelativeStyle::Long) => {
            RelativeTimeFormatter::try_new_long_week(prefs, opts)
        }
        (RelativeUnit::Week, RelativeStyle::Short) => {
            RelativeTimeFormatter::try_new_short_week(prefs, opts)
        }
        (RelativeUnit::Week, RelativeStyle::Narrow) => {
            RelativeTimeFormatter::try_new_narrow_week(prefs, opts)
        }
        (RelativeUnit::Month, RelativeStyle::Long) => {
            RelativeTimeFormatter::try_new_long_month(prefs, opts)
        }
        (RelativeUnit::Month, RelativeStyle::Short) => {
            RelativeTimeFormatter::try_new_short_month(prefs, opts)
        }
        (RelativeUnit::Month, RelativeStyle::Narrow) => {
            RelativeTimeFormatter::try_new_narrow_month(prefs, opts)
        }
        (RelativeUnit::Quarter, RelativeStyle::Long) => {
            RelativeTimeFormatter::try_new_long_quarter(prefs, opts)
        }
        (RelativeUnit::Quarter, RelativeStyle::Short) => {
            RelativeTimeFormatter::try_new_short_quarter(prefs, opts)
        }
        (RelativeUnit::Quarter, RelativeStyle::Narrow) => {
            RelativeTimeFormatter::try_new_narrow_quarter(prefs, opts)
        }
        (RelativeUnit::Year, RelativeStyle::Long) => {
            RelativeTimeFormatter::try_new_long_year(prefs, opts)
        }
        (RelativeUnit::Year, RelativeStyle::Short) => {
            RelativeTimeFormatter::try_new_short_year(prefs, opts)
        }
        (RelativeUnit::Year, RelativeStyle::Narrow) => {
            RelativeTimeFormatter::try_new_narrow_year(prefs, opts)
        }
    }
}
