//! Internationalization: pure-Rust ICU4X formatting, non-Gregorian calendars,
//! CLDR script directionality, and pluggable string-catalog / Project Fluent
//! localization hooks.
//!
//! Enable with `features = ["i18n"]` for ICU4X formatting, non-Gregorian
//! calendar grids in [`Calendar`](crate::Calendar) and
//! [`DatePicker`](crate::DatePicker), and the [`MessageCatalog`] /
//! [`MapCatalog`] hooks. Enable `features = ["fluent"]` (which implies `i18n`)
//! to add `FluentCatalog` with `.ftl` bundles and built-in ICU4X Fluent
//! functions.
//!
//! # Quick Start
//!
//! ```ignore
//! use lumina_ui::i18n::{self, CurrencyCode, DateStyle, RelativeUnit};
//! use lumina_ui::CivilDate;
//!
//! i18n::set_locale("de-DE").unwrap();
//! let price = i18n::format_currency(1234.50, CurrencyCode::EUR); // "1.234,50 €"
//! let date  = i18n::format_date(CivilDate::new(2026, 12, 23).unwrap(), DateStyle::Long);
//! let ago   = i18n::format_relative(-2, RelativeUnit::Day);      // "vorgestern"
//! ```
//!
//! # Reactive Locale & Subtree Scoping
//!
//! Reading [`current_locale`], [`t`], or any top-level `format_*` helper inside
//! a build closure or [`component`](crate::component()) subscribes that scope to
//! runtime locale and catalog changes. Use [`with_locale`] to render a subtree
//! in another locale (including automatic RTL direction propagation).

pub(crate) mod calendar_ops;
mod catalog;
mod collate;
#[cfg(feature = "fluent")]
mod fluent;
mod format;
mod locale;

use std::cell::{OnceCell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

use lumina::{Direction, Signal, View};

use crate::widgets::CivilDate;

pub use calendar_ops::{parse_localized_date, week_start_for_locale};
pub use catalog::{
    CatalogAudit, CatalogChain, LocaleAudit, MapCatalog, MessageArg, MessageArgs, MessageCatalog,
    MissingKeyBehavior, PluralForms, PseudoCatalog, audit_catalog, pseudolocalize,
};
pub use collate::{CollationOptions, CollationStrength, LocaleCollator};
#[cfg(feature = "fluent")]
pub use fluent::FluentCatalog;
pub use format::{
    CivilTime, CompactStyle, CurrencyCode, CurrencyDisplay, CurrencyOptions, DateStyle,
    GroupingStrategy, ListKind, ListWidth, LocaleFormatter, NumberOptions, PercentOptions,
    PluralCategory, RelativeNumeric, RelativeStyle, RelativeTimeOptions, RelativeUnit, SignDisplay,
    TimeStyle,
};
pub use locale::{CalendarSystem, I18nError, LocaleTag};

// ============================================================================
// Ambient Reactive Locale & Catalog State
// ============================================================================

thread_local! {
    /// App-wide ambient locale (`None` until explicitly set via `set_locale`,
    /// `follow_system_locale`, `AppBuilder::locale`, or `TestHarnessBuilder::locale`).
    static AMBIENT_LOCALE: OnceCell<Signal<Option<LocaleTag>>> = const { OnceCell::new() };
    /// Stack of scoped subtree locale overrides pushed by `with_locale` /
    /// `with_locale_scope` and captured across lazy `component()` rebuilds.
    static SCOPED_LOCALES: RefCell<Vec<LocaleTag>> = const { RefCell::new(Vec::new()) };

    /// App-wide message catalog plus a monotonic reactive revision signal so
    /// swapping or updating the catalog triggers targeted UI rebuilds.
    static AMBIENT_CATALOG: RefCell<Option<Arc<dyn MessageCatalog>>> = const { RefCell::new(None) };
    static CATALOG_REVISION: OnceCell<Signal<u64>> = const { OnceCell::new() };
    static SCOPED_CATALOGS: RefCell<Vec<Arc<dyn MessageCatalog>>> = const { RefCell::new(Vec::new()) };

    /// Missing-key policy and deduplication set for `tracing::warn!`.
    static MISSING_KEY_BEHAVIOR: RefCell<MissingKeyBehavior> = const { RefCell::new(MissingKeyBehavior::ReturnKey) };
    static WARNED_MISSING_KEYS: RefCell<HashSet<(String, String)>> = RefCell::new(HashSet::new());

    /// Thread-local cached formatter for the most recently formatted locale so
    /// repeated `i18n::format_*` calls inside a 60 fps build loop avoid
    /// rebuilding ICU4X formatters.
    static THREAD_FORMATTER: RefCell<Option<(LocaleTag, Rc<LocaleFormatter>)>> = const { RefCell::new(None) };

    /// Thread-local cached collator for the most recently collated
    /// `(locale, options)` pair.
    static THREAD_COLLATOR: RefCell<Option<(LocaleTag, CollationOptions, Rc<LocaleCollator>)>> = const { RefCell::new(None) };
}

fn ambient_locale_signal() -> Signal<Option<LocaleTag>> {
    AMBIENT_LOCALE.with(|cell| cell.get_or_init(|| Signal::new(None)).clone())
}

fn catalog_revision_signal() -> Signal<u64> {
    CATALOG_REVISION.with(|cell| cell.get_or_init(|| Signal::new(0)).clone())
}

/// RAII guard restoring the previous scoped locale on drop.
pub(crate) struct LocaleScopeGuard;

impl Drop for LocaleScopeGuard {
    fn drop(&mut self) {
        let _ = SCOPED_LOCALES.try_with(|stack| {
            stack.borrow_mut().pop();
        });
    }
}

pub(crate) fn enter_locale_scope(locale: LocaleTag) -> LocaleScopeGuard {
    SCOPED_LOCALES.with(|stack| {
        stack.borrow_mut().push(locale);
    });
    LocaleScopeGuard
}

/// Returns the current explicitly-scoped subtree locale, if inside
/// [`with_locale`] or [`with_locale_scope`] (captured by `component()`).
pub(crate) fn current_scoped_locale() -> Option<LocaleTag> {
    SCOPED_LOCALES.with(|stack| stack.borrow().last().cloned())
}

/// RAII guard restoring the previous scoped catalog on drop.
pub(crate) struct CatalogScopeGuard;

impl Drop for CatalogScopeGuard {
    fn drop(&mut self) {
        let _ = SCOPED_CATALOGS.try_with(|stack| {
            stack.borrow_mut().pop();
        });
    }
}

pub(crate) fn enter_catalog_scope(catalog: Arc<dyn MessageCatalog>) -> CatalogScopeGuard {
    SCOPED_CATALOGS.with(|stack| {
        stack.borrow_mut().push(catalog);
    });
    CatalogScopeGuard
}

/// Returns the current explicitly-scoped subtree catalog, if any (captured by
/// `component()`).
pub(crate) fn current_scoped_catalog() -> Option<Arc<dyn MessageCatalog>> {
    SCOPED_CATALOGS.with(|stack| stack.borrow().last().cloned())
}

/// Sets the app-wide ambient locale from a BCP-47 string (for example
/// `"en-US"`, `"de-DE"`, `"ar-SA-u-ca-islamic-umalqura"`, `"ja-JP-u-ca-japanese"`).
///
/// Updates the reactive locale signal, triggering rebuilds of any UI or
/// [`component`](crate::component()) that read [`current_locale`], [`t`], or
/// ambient formatting helpers.
pub fn set_locale(tag: impl AsRef<str>) -> Result<LocaleTag, I18nError> {
    let parsed = LocaleTag::parse(tag.as_ref())?;
    set_locale_tag(parsed.clone());
    Ok(parsed)
}

/// Sets the app-wide ambient locale from a validated [`LocaleTag`].
pub fn set_locale_tag(locale: LocaleTag) {
    let sig = ambient_locale_signal();
    if sig.get_untracked().as_ref() != Some(&locale) {
        sig.set(Some(locale));
    }
}

/// Clears the app-wide ambient locale back to the unset default (`en-US`,
/// Gregorian, LTR). Useful for resetting thread-local state between tests.
pub fn clear_locale() {
    let sig = ambient_locale_signal();
    if sig.get_untracked().is_some() {
        sig.set(None);
    }
}

/// Detects the active operating-system or browser locale via
/// [`LocaleTag::system`] and installs it as the ambient locale.
pub fn follow_system_locale() -> LocaleTag {
    let sys = LocaleTag::system();
    set_locale_tag(sys.clone());
    sys
}

/// Returns the active [`LocaleTag`], subscribing the current reactive build or
/// [`Effect`](lumina::Effect) scope to app-wide locale changes.
///
/// Returns the innermost [`with_locale`] override when inside one, otherwise
/// the app-wide ambient locale (defaulting to [`LocaleTag::en_us`] when unset).
pub fn current_locale() -> LocaleTag {
    if let Some(scoped) = current_scoped_locale() {
        return scoped;
    }
    ambient_locale_signal()
        .get()
        .unwrap_or_else(LocaleTag::en_us)
}

/// Returns the active [`LocaleTag`] without creating a reactive dependency.
pub fn current_locale_untracked() -> LocaleTag {
    if let Some(scoped) = current_scoped_locale() {
        return scoped;
    }
    ambient_locale_signal()
        .get_untracked()
        .unwrap_or_else(LocaleTag::en_us)
}

/// Returns `Some(locale)` when a locale is actively configured (either via
/// [`with_locale`] or via [`set_locale`] / [`follow_system_locale`]),
/// subscribing the current reactive scope to ambient locale changes.
///
/// Returns `None` when no locale was ever configured, allowing widgets such as
/// [`Calendar`](crate::Calendar) and [`DatePicker`](crate::DatePicker) to keep
/// their exact historical English defaults unless opted into a locale.
pub(crate) fn active_locale_opt() -> Option<LocaleTag> {
    if let Some(scoped) = current_scoped_locale() {
        return Some(scoped);
    }
    ambient_locale_signal().get()
}

/// Returns the CLDR layout [`Direction`] derived from the active locale when a
/// locale has been configured, or `None` when no locale is active.
///
/// Subscribes the current reactive scope so runtime switches between LTR and
/// RTL locales automatically flip the root layout direction unless the app
/// explicitly pinned `.direction(...)`.
#[cfg(any(feature = "app-runner", feature = "test-harness"))]
pub(crate) fn active_locale_direction() -> Option<Direction> {
    active_locale_opt().map(|loc| {
        if loc.is_rtl() {
            Direction::Rtl
        } else {
            Direction::Ltr
        }
    })
}

/// Runs `f` inside a scoped [`LocaleTag`] and applies the locale's CLDR
/// direction (`Ltr` or `Rtl`) to both the ambient direction scope and the
/// returned [`View`].
///
/// Both the locale and direction propagate across lazy
/// [`component`](crate::component()) rebuilds inside `f`.
pub fn with_locale(locale: LocaleTag, f: impl FnOnce() -> View) -> View {
    let dir = if locale.is_rtl() {
        Direction::Rtl
    } else {
        Direction::Ltr
    };
    let _guard = enter_locale_scope(locale);
    crate::with_direction(dir, f)
}

/// Runs `f` inside a scoped [`LocaleTag`] without modifying layout direction
/// or wrapping a [`View`].
pub fn with_locale_scope<R>(locale: LocaleTag, f: impl FnOnce() -> R) -> R {
    let _guard = enter_locale_scope(locale);
    f()
}

/// Installs an app-wide [`MessageCatalog`] and triggers a reactive rebuild of
/// any scope that read [`t`], [`t_args`], or [`current_catalog`].
pub fn set_catalog(catalog: Arc<dyn MessageCatalog>) {
    AMBIENT_CATALOG.with(|cell| {
        *cell.borrow_mut() = Some(catalog);
    });
    WARNED_MISSING_KEYS.with(|set| set.borrow_mut().clear());
    catalog_revision_signal().update(|rev| *rev = rev.wrapping_add(1));
}

/// Removes the app-wide [`MessageCatalog`] and triggers a reactive rebuild.
pub fn clear_catalog() {
    let had_one = AMBIENT_CATALOG.with(|cell| cell.borrow_mut().take().is_some());
    if had_one {
        WARNED_MISSING_KEYS.with(|set| set.borrow_mut().clear());
        catalog_revision_signal().update(|rev| *rev = rev.wrapping_add(1));
    }
}

/// Returns the active [`MessageCatalog`], subscribing the current reactive
/// scope to catalog swaps.
pub fn current_catalog() -> Option<Arc<dyn MessageCatalog>> {
    if let Some(scoped) = current_scoped_catalog() {
        return Some(scoped);
    }
    let _ = catalog_revision_signal().get();
    AMBIENT_CATALOG.with(|cell| cell.borrow().clone())
}

#[cfg(feature = "test-harness")]
pub(crate) fn snapshot_ambient_i18n() -> (Option<LocaleTag>, Option<Arc<dyn MessageCatalog>>) {
    let locale = ambient_locale_signal().get_untracked();
    let catalog = AMBIENT_CATALOG.with(|cell| cell.borrow().clone());
    (locale, catalog)
}

#[cfg(feature = "test-harness")]
pub(crate) fn restore_ambient_i18n(prev: (Option<LocaleTag>, Option<Arc<dyn MessageCatalog>>)) {
    let (prev_locale, prev_catalog) = prev;
    let sig = ambient_locale_signal();
    if sig.get_untracked() != prev_locale {
        sig.set(prev_locale);
    }
    AMBIENT_CATALOG.with(|cell| {
        *cell.borrow_mut() = prev_catalog;
    });
    WARNED_MISSING_KEYS.with(|set| set.borrow_mut().clear());
    catalog_revision_signal().update(|rev| *rev = rev.wrapping_add(1));
}

/// Runs `f` inside a scoped [`MessageCatalog`] override (propagated across
/// lazy [`component`](crate::component()) rebuilds).
pub fn with_catalog<R>(catalog: Arc<dyn MessageCatalog>, f: impl FnOnce() -> R) -> R {
    let _guard = enter_catalog_scope(catalog);
    f()
}

/// Configures how [`t`] and [`t_args`] handle message keys absent from the
/// active catalog.
pub fn set_missing_key_behavior(behavior: MissingKeyBehavior) {
    MISSING_KEY_BEHAVIOR.with(|cell| {
        *cell.borrow_mut() = behavior;
    });
}

// ============================================================================
// Shorthand Message Lookup (`t`, `t_args`, `t_attr`, `try_t`)
// ============================================================================

/// Looks up and formats message `id` in the active [`current_locale`] and
/// [`current_catalog`].
///
/// Subscribes the current reactive scope to both locale and catalog changes.
/// Falls back according to [`set_missing_key_behavior`] (default: returns `id`).
pub fn t(id: &str) -> String {
    let locale = current_locale();
    resolve_message(&locale, id, None)
}

/// Looks up and formats message `id` with named [`MessageArgs`] in the active
/// locale and catalog.
pub fn t_args(id: &str, args: &MessageArgs) -> String {
    let locale = current_locale();
    resolve_message(&locale, id, Some(args))
}

/// Looks up and formats message attribute `id.attr` (for example,
/// `t_attr("save-button", "aria-label")`) in the active locale and catalog.
pub fn t_attr(id: &str, attr: &str) -> String {
    let locale = current_locale();
    resolve_attribute(&locale, id, attr, None)
}

/// Looks up and formats message attribute `id.attr` with named [`MessageArgs`].
pub fn t_attr_args(id: &str, attr: &str, args: &MessageArgs) -> String {
    let locale = current_locale();
    resolve_attribute(&locale, id, attr, Some(args))
}

/// Looks up message `id` in the active locale and catalog, returning `None`
/// without triggering missing-key fallbacks or warnings when absent.
pub fn try_t(id: &str) -> Option<String> {
    let locale = current_locale();
    try_t_in_locale(&locale, id)
}

/// Looks up message `id` with named arguments, returning `None` when absent.
pub fn try_t_args(id: &str, args: &MessageArgs) -> Option<String> {
    let locale = current_locale();
    let catalog = current_catalog()?;
    catalog.format_message(&locale, id, Some(args))
}

pub(crate) fn try_t_in_locale(locale: &LocaleTag, id: &str) -> Option<String> {
    let catalog = current_catalog()?;
    catalog.format_message(locale, id, None)
}

fn resolve_message(locale: &LocaleTag, id: &str, args: Option<&MessageArgs>) -> String {
    if let Some(catalog) = current_catalog()
        && let Some(msg) = catalog.format_message(locale, id, args)
    {
        return msg;
    }
    handle_missing_key(locale, id)
}

fn resolve_attribute(
    locale: &LocaleTag,
    id: &str,
    attr: &str,
    args: Option<&MessageArgs>,
) -> String {
    if let Some(catalog) = current_catalog()
        && let Some(msg) = catalog.format_attribute(locale, id, attr, args)
    {
        return msg;
    }
    let full = format!("{id}.{attr}");
    handle_missing_key(locale, &full)
}

fn handle_missing_key(locale: &LocaleTag, key: &str) -> String {
    let should_warn = WARNED_MISSING_KEYS.with(|set| {
        let mut s = set.borrow_mut();
        s.insert((locale.to_string(), key.to_string()))
    });
    if should_warn {
        tracing::warn!(
            target: "lumina_ui::i18n",
            locale = %locale,
            key,
            "missing localized message key"
        );
    }
    MISSING_KEY_BEHAVIOR.with(|cell| match &*cell.borrow() {
        MissingKeyBehavior::ReturnKey => key.to_string(),
        MissingKeyBehavior::Bracketed => format!("[missing: {key}]"),
        MissingKeyBehavior::Custom(f) => f(locale, key),
    })
}

// ============================================================================
// Ambient Cached Formatting Helpers
// ============================================================================

/// Returns a thread-local cached [`LocaleFormatter`] for [`current_locale`],
/// subscribing the current reactive scope to locale changes.
pub fn current_formatter() -> Rc<LocaleFormatter> {
    let locale = current_locale();
    formatter_for_locale(&locale)
}

pub(crate) fn formatter_for_locale(locale: &LocaleTag) -> Rc<LocaleFormatter> {
    THREAD_FORMATTER.with(|cell| {
        let mut slot = cell.borrow_mut();
        if let Some((cached_loc, cached_fmt)) = slot.as_ref()
            && cached_loc == locale
        {
            return Rc::clone(cached_fmt);
        }
        let built = Rc::new(LocaleFormatter::new(locale.clone()));
        *slot = Some((locale.clone(), Rc::clone(&built)));
        built
    })
}

/// Formats an integer using [`current_locale`].
pub fn format_int(value: i64) -> String {
    current_formatter().format_i64(value)
}

/// Formats a floating-point number using [`current_locale`].
pub fn format_number(value: f64) -> String {
    current_formatter().format_f64(value)
}

/// Formats a number with explicit [`NumberOptions`] using [`current_locale`].
pub fn format_number_with(value: f64, options: NumberOptions) -> String {
    current_formatter().format_number(value, options)
}

/// Formats a number in compact notation (`"1.2K"`, `"1,2 Mio."`, `"150万"`)
/// using [`current_locale`].
pub fn format_compact(value: f64, style: CompactStyle) -> String {
    current_formatter().format_compact(value, style)
}

/// Formats a ratio (`0.425` → `"42.5%"` / `"42,5 %"`) using [`current_locale`].
pub fn format_percent(ratio: f64) -> String {
    current_formatter().format_percent(ratio)
}

/// Formats a ratio with explicit [`PercentOptions`] using [`current_locale`].
pub fn format_percent_with(ratio: f64, options: PercentOptions) -> String {
    current_formatter().format_percent_with(ratio, options)
}

/// Formats a monetary amount using [`current_locale`].
pub fn format_currency(amount: f64, currency: CurrencyCode) -> String {
    current_formatter().format_currency(amount, currency)
}

/// Formats a monetary amount with explicit [`CurrencyOptions`] using
/// [`current_locale`].
pub fn format_currency_with(
    amount: f64,
    currency: CurrencyCode,
    options: CurrencyOptions,
) -> String {
    current_formatter().format_currency_with(amount, currency, options)
}

/// Formats a [`CivilDate`] using [`current_locale`] and its active calendar.
pub fn format_date(date: CivilDate, style: DateStyle) -> String {
    current_formatter().format_date(date, style)
}

/// Formats a [`CivilDate`] in an explicit [`CalendarSystem`] using
/// [`current_locale`].
pub fn format_date_in_calendar(
    date: CivilDate,
    calendar: CalendarSystem,
    style: DateStyle,
) -> String {
    current_formatter().format_date_in_calendar(date, calendar, style)
}

/// Formats a [`CivilTime`] using [`current_locale`].
pub fn format_time(time: CivilTime, style: TimeStyle) -> String {
    current_formatter().format_time(time, style)
}

/// Formats a combined [`CivilDate`] and [`CivilTime`] using [`current_locale`].
pub fn format_date_time(
    date: CivilDate,
    time: CivilTime,
    date_style: DateStyle,
    time_style: TimeStyle,
) -> String {
    current_formatter().format_date_time(date, time, date_style, time_style)
}

/// Formats a relative time offset (`-2` = 2 units ago, `+3` = in 3 units)
/// using [`current_locale`].
pub fn format_relative(delta: i64, unit: RelativeUnit) -> String {
    current_formatter().format_relative(delta, unit)
}

/// Formats a relative time offset with explicit [`RelativeTimeOptions`] using
/// [`current_locale`].
pub fn format_relative_with(
    delta: i64,
    unit: RelativeUnit,
    options: RelativeTimeOptions,
) -> String {
    current_formatter().format_relative_with(delta, unit, options)
}

/// Formats a list of strings using [`current_locale`].
pub fn format_list<S: AsRef<str>>(items: &[S], kind: ListKind, width: ListWidth) -> String {
    current_formatter().format_list(items, kind, width)
}

/// Returns the CLDR cardinal [`PluralCategory`] for `count` in [`current_locale`].
pub fn plural_category(count: i64) -> PluralCategory {
    current_formatter().plural_category(count)
}

/// Returns the CLDR ordinal [`PluralCategory`] for `rank` in [`current_locale`].
pub fn ordinal_category(rank: i64) -> PluralCategory {
    current_formatter().ordinal_category(rank)
}

/// Parses a user-entered number string using [`current_locale`]'s decimal and
/// grouping separators, Unicode digits, and Unicode minus sign.
pub fn parse_number(input: &str) -> Option<f64> {
    current_formatter().parse_number(input)
}

fn collator_for_locale(
    locale: &LocaleTag,
    options: CollationOptions,
) -> Option<Rc<LocaleCollator>> {
    THREAD_COLLATOR.with(|cell| {
        let mut slot = cell.borrow_mut();
        if let Some((cached_loc, cached_opts, cached_col)) = slot.as_ref()
            && cached_loc == locale
            && *cached_opts == options
        {
            return Some(Rc::clone(cached_col));
        }
        let built = Rc::new(LocaleCollator::with_options(locale, options).ok()?);
        *slot = Some((locale.clone(), options, Rc::clone(&built)));
        Some(built)
    })
}

/// Compares two strings using [`current_locale`]'s CLDR collation rules.
pub fn compare_str(a: &str, b: &str) -> std::cmp::Ordering {
    compare_str_with(a, b, CollationOptions::default())
}

/// Compares two strings using [`current_locale`]'s CLDR collation rules and
/// explicit [`CollationOptions`].
pub fn compare_str_with(a: &str, b: &str, options: CollationOptions) -> std::cmp::Ordering {
    let locale = current_locale();
    match collator_for_locale(&locale, options) {
        Some(col) => col.compare(a, b),
        None => a.cmp(b),
    }
}

/// Sorts a slice of string-like items in place using [`current_locale`]'s CLDR
/// collation rules.
pub fn sort_strings<T: AsRef<str>>(items: &mut [T]) {
    sort_strings_with(items, CollationOptions::default());
}

/// Sorts a slice of string-like items in place using [`current_locale`]'s CLDR
/// collation rules and explicit [`CollationOptions`].
pub fn sort_strings_with<T: AsRef<str>>(items: &mut [T], options: CollationOptions) {
    let locale = current_locale();
    if let Some(col) = collator_for_locale(&locale, options) {
        col.sort_slice(items);
    } else {
        items.sort_by(|a, b| a.as_ref().cmp(b.as_ref()));
    }
}
