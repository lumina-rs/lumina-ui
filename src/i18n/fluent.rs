//! Project Fluent (`.ftl`) [`MessageCatalog`] implementation with automatic
//! BCP-47 locale fallback and built-in ICU4X formatting functions.
//!
//! Available when the `fluent` Cargo feature is enabled (which implies `i18n`).
//!
//! # Built-in Fluent Functions
//!
//! Every [`FluentCatalog`] bundle registers Fluent's standard `NUMBER` builtin
//! (preserving `{ NUMBER($n, type: "ordinal") -> ... }` plural selectors) plus
//! six ICU4X-backed formatting functions:
//!
//! - `DECIMAL($n, minFractionDigits: ..., maxFractionDigits: ..., grouping: "auto"|"never"|"min2", compact: "short"|"long")`
//! - `PERCENT($ratio, minFractionDigits: ..., maxFractionDigits: ...)`
//! - `CURRENCY($amount, currency: "USD", display: "symbol"|"narrow"|"code"|"name", accounting: "true"|"false")`
//! - `DATETIME($isoDate, dateStyle: "short"|"medium"|"long"|"full", calendar: "gregory"|"japanese"|"hebrew"|...)`
//! - `RELATIVE($delta, unit: "second"|"minute"|"hour"|"day"|"week"|"month"|"quarter"|"year", style: "long"|"short"|"narrow", numeric: "auto"|"always")`
//! - `LIST($a, $b, ..., type: "and"|"or"|"unit", width: "wide"|"short"|"narrow")`

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::types::FluentNumber;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use unic_langid::LanguageIdentifier;

use crate::widgets::CivilDate;

use super::catalog::{MessageArg, MessageArgs, MessageCatalog};
use super::format::{
    CompactStyle, CurrencyCode, CurrencyDisplay, CurrencyOptions, DateStyle, GroupingStrategy,
    ListKind, ListWidth, LocaleFormatter, NumberOptions, PercentOptions, RelativeNumeric,
    RelativeStyle, RelativeTimeOptions, RelativeUnit,
};
use super::locale::{CalendarSystem, I18nError, LocaleTag};

/// Thread-safe Project Fluent message catalog supporting multiple locales,
/// BCP-47 fallback chains, message attributes, and ICU4X formatting functions.
pub struct FluentCatalog {
    default_locale: Option<LocaleTag>,
    use_isolating: bool,
    bundles: HashMap<LocaleTag, FluentBundle<FluentResource>>,
    /// Message IDs recorded per locale for [`audit_catalog`](super::audit_catalog).
    keys_by_locale: HashMap<LocaleTag, BTreeSet<String>>,
}

impl Default for FluentCatalog {
    fn default() -> Self {
        Self::new()
    }
}

impl FluentCatalog {
    /// Creates an empty [`FluentCatalog`].
    ///
    /// BiDi isolation marks (`U+2068`/`U+2069`) default to `false` so
    /// interpolated numbers and names do not insert invisible control characters
    /// unless explicitly enabled via [`use_isolating(true)`](Self::use_isolating).
    pub fn new() -> Self {
        Self {
            default_locale: None,
            use_isolating: false,
            bundles: HashMap::new(),
            keys_by_locale: HashMap::new(),
        }
    }

    /// Sets the fallback locale consulted when neither the active locale nor
    /// its BCP-47 ancestors define a message.
    pub fn with_default_locale(mut self, locale: LocaleTag) -> Self {
        self.default_locale = Some(locale);
        self
    }

    /// Controls whether Fluent wraps interpolated placeables in Unicode BiDi
    /// isolation characters (`U+2068` FSI / `U+2069` PDI). Default: `false`.
    pub fn use_isolating(mut self, enabled: bool) -> Self {
        self.use_isolating = enabled;
        for bundle in self.bundles.values_mut() {
            bundle.set_use_isolating(enabled);
        }
        self
    }

    /// Parses and adds a Fluent `.ftl` resource to `locale`.
    ///
    /// Multiple calls for the same `locale` accumulate resources in the same
    /// bundle; later resources override duplicate message IDs cleanly via
    /// `add_resource_overriding`. Returns an [`I18nError::FluentParse`] if the
    /// `.ftl` source contains syntax errors.
    pub fn add_ftl(&mut self, locale: LocaleTag, ftl_source: &str) -> Result<&mut Self, I18nError> {
        let resource = FluentResource::try_new(ftl_source.to_string()).map_err(|(_, errs)| {
            I18nError::FluentParse {
                locale: locale.to_string(),
                diagnostics: errs.into_iter().map(|e| e.to_string()).collect(),
            }
        })?;

        let mut recorded_ids = BTreeSet::new();
        for entry in resource.entries() {
            if let fluent_syntax::ast::Entry::Message(msg) = entry {
                recorded_ids.insert(msg.id.name.to_string());
            }
        }

        let bundle = self
            .bundles
            .entry(locale.clone())
            .or_insert_with(|| create_bundle(&locale, self.use_isolating));
        bundle.add_resource_overriding(resource);

        self.keys_by_locale
            .entry(locale)
            .or_default()
            .extend(recorded_ids);

        Ok(self)
    }

    /// Parses and adds multiple `.ftl` sources to `locale` in order.
    pub fn add_ftl_sources(
        &mut self,
        locale: LocaleTag,
        sources: &[&str],
    ) -> Result<&mut Self, I18nError> {
        for src in sources {
            self.add_ftl(locale.clone(), src)?;
        }
        Ok(self)
    }

    /// Wraps this catalog in an [`Arc`] ready for [`set_catalog`](super::set_catalog)
    /// or [`AppBuilder::catalog`](crate::AppBuilder::catalog).
    pub fn into_arc(self) -> Arc<Self> {
        Arc::new(self)
    }

    fn candidate_locales(&self, locale: &LocaleTag) -> Vec<LocaleTag> {
        let mut chain = locale.fallback_chain();
        if let Some(def) = &self.default_locale {
            for tag in def.fallback_chain() {
                if !chain.contains(&tag) {
                    chain.push(tag);
                }
            }
        }
        chain
    }
}

impl MessageCatalog for FluentCatalog {
    fn format_message(
        &self,
        locale: &LocaleTag,
        id: &str,
        args: Option<&MessageArgs>,
    ) -> Option<String> {
        let formatter = LocaleFormatter::new(locale.clone());
        let fluent_args = args.map(|a| to_fluent_args(a, &formatter));
        for candidate in self.candidate_locales(locale) {
            let Some(bundle) = self.bundles.get(&candidate) else {
                continue;
            };
            let Some(msg) = bundle.get_message(id) else {
                continue;
            };
            let Some(pattern) = msg.value() else {
                continue;
            };
            let mut errors = Vec::new();
            let formatted = bundle.format_pattern(pattern, fluent_args.as_ref(), &mut errors);
            if !errors.is_empty() {
                tracing::warn!(
                    target: "lumina_ui::i18n",
                    locale = %locale,
                    message_id = id,
                    ?errors,
                    "Fluent formatting reported resolver errors"
                );
            }
            return Some(formatted.into_owned());
        }
        None
    }

    fn format_attribute(
        &self,
        locale: &LocaleTag,
        id: &str,
        attr: &str,
        args: Option<&MessageArgs>,
    ) -> Option<String> {
        let formatter = LocaleFormatter::new(locale.clone());
        let fluent_args = args.map(|a| to_fluent_args(a, &formatter));
        for candidate in self.candidate_locales(locale) {
            let Some(bundle) = self.bundles.get(&candidate) else {
                continue;
            };
            let Some(msg) = bundle.get_message(id) else {
                continue;
            };
            let Some(attribute) = msg.get_attribute(attr) else {
                continue;
            };
            let mut errors = Vec::new();
            let formatted =
                bundle.format_pattern(attribute.value(), fluent_args.as_ref(), &mut errors);
            if !errors.is_empty() {
                tracing::warn!(
                    target: "lumina_ui::i18n",
                    locale = %locale,
                    message_id = id,
                    attribute = attr,
                    ?errors,
                    "Fluent attribute formatting reported resolver errors"
                );
            }
            return Some(formatted.into_owned());
        }
        None
    }

    fn available_locales(&self) -> Vec<LocaleTag> {
        let mut out: Vec<LocaleTag> = self.bundles.keys().cloned().collect();
        out.sort_by_key(ToString::to_string);
        out
    }

    fn message_ids(&self, locale: &LocaleTag) -> BTreeSet<String> {
        self.keys_by_locale.get(locale).cloned().unwrap_or_default()
    }
}

fn create_bundle(locale: &LocaleTag, use_isolating: bool) -> FluentBundle<FluentResource> {
    let langid: LanguageIdentifier = locale
        .to_string()
        .split("-u-")
        .next()
        .and_then(|base| base.parse().ok())
        .unwrap_or_default();

    let mut bundle = FluentBundle::new_concurrent(vec![langid]);
    bundle.set_use_isolating(use_isolating);
    let _ = bundle.add_builtins();

    let formatter = Arc::new(LocaleFormatter::new(locale.clone()));
    register_icu_functions(&mut bundle, formatter);
    bundle
}

fn to_fluent_args<'a>(args: &'a MessageArgs, formatter: &LocaleFormatter) -> FluentArgs<'a> {
    let mut out = FluentArgs::new();
    for (k, v) in args.iter() {
        let fv = match v {
            MessageArg::Text(s) => FluentValue::String(Cow::Owned(s.to_string())),
            MessageArg::Int(n) => FluentValue::from(*n),
            MessageArg::Float(f) => FluentValue::from(*f),
            MessageArg::Date(d) => FluentValue::String(Cow::Owned(d.format_iso())),
            MessageArg::Currency { amount, code } => {
                FluentValue::String(Cow::Owned(formatter.format_currency(*amount, *code)))
            }
        };
        out.set(k, fv);
    }
    out
}

fn register_icu_functions(
    bundle: &mut FluentBundle<FluentResource>,
    formatter: Arc<LocaleFormatter>,
) {
    // DECIMAL($val, minFractionDigits: ..., maxFractionDigits: ..., grouping: ..., compact: ...)
    {
        let fmt = Arc::clone(&formatter);
        let _ = bundle.add_function("DECIMAL", move |positional, named| {
            let Some(val) = positional.first().and_then(fluent_value_as_f64) else {
                return FluentValue::Error;
            };
            if let Some(compact_str) = named_str(named, "compact") {
                let style = match compact_str {
                    "long" => CompactStyle::Long,
                    _ => CompactStyle::Short,
                };
                return FluentValue::String(Cow::Owned(fmt.format_compact(val, style)));
            }
            let mut opts = NumberOptions::new();
            if let Some(min_f) = named_u8(named, "minFractionDigits") {
                opts.min_fraction_digits = Some(min_f);
            }
            if let Some(max_f) = named_u8(named, "maxFractionDigits") {
                opts.max_fraction_digits = Some(max_f);
            }
            if let Some(min_i) = named_u8(named, "minIntegerDigits") {
                opts.min_integer_digits = Some(min_i);
            }
            if let Some(grp) = named_str(named, "grouping") {
                opts.grouping = match grp {
                    "never" | "false" => GroupingStrategy::Never,
                    "always" => GroupingStrategy::Always,
                    "min2" => GroupingStrategy::Min2,
                    _ => GroupingStrategy::Auto,
                };
            }
            FluentValue::String(Cow::Owned(fmt.format_number(val, opts)))
        });
    }

    // PERCENT($ratio, minFractionDigits: ..., maxFractionDigits: ...)
    {
        let fmt = Arc::clone(&formatter);
        let _ = bundle.add_function("PERCENT", move |positional, named| {
            let Some(val) = positional.first().and_then(fluent_value_as_f64) else {
                return FluentValue::Error;
            };
            let mut opts = PercentOptions::new();
            if let Some(min_f) = named_u8(named, "minFractionDigits") {
                opts.min_fraction_digits = Some(min_f);
            }
            if let Some(max_f) = named_u8(named, "maxFractionDigits") {
                opts.max_fraction_digits = Some(max_f);
            }
            FluentValue::String(Cow::Owned(fmt.format_percent_with(val, opts)))
        });
    }

    // CURRENCY($amount, currency: "USD", display: "symbol"|"narrow"|"code"|"name", accounting: "true")
    {
        let fmt = Arc::clone(&formatter);
        let _ = bundle.add_function("CURRENCY", move |positional, named| {
            let Some(amount) = positional.first().and_then(fluent_value_as_f64) else {
                return FluentValue::Error;
            };
            let code_str = named_str(named, "currency").unwrap_or("USD");
            let Ok(code) = CurrencyCode::try_new(code_str) else {
                return FluentValue::Error;
            };
            let display = match named_str(named, "display") {
                Some("narrow") => CurrencyDisplay::NarrowSymbol,
                Some("code") => CurrencyDisplay::Code,
                Some("name") => CurrencyDisplay::Name,
                _ => CurrencyDisplay::Symbol,
            };
            let accounting = matches!(named_str(named, "accounting"), Some("true" | "accounting"));
            let opts = CurrencyOptions::new()
                .display(display)
                .accounting(accounting);
            FluentValue::String(Cow::Owned(fmt.format_currency_with(amount, code, opts)))
        });
    }

    // DATETIME($isoDate, dateStyle: "short"|"medium"|"long"|"full", calendar: ...)
    {
        let fmt = Arc::clone(&formatter);
        let _ = bundle.add_function("DATETIME", move |positional, named| {
            let Some(raw) = positional.first().and_then(fluent_value_as_str) else {
                return FluentValue::Error;
            };
            let Some(date) = CivilDate::parse_flexible(&raw) else {
                return FluentValue::String(Cow::Owned(raw));
            };
            let style = match named_str(named, "dateStyle") {
                Some("short") => DateStyle::Short,
                Some("long") => DateStyle::Long,
                Some("full") => DateStyle::Full,
                _ => DateStyle::Medium,
            };
            let calendar = named_str(named, "calendar")
                .and_then(CalendarSystem::from_bcp47)
                .unwrap_or_else(|| fmt.locale().calendar());
            FluentValue::String(Cow::Owned(
                fmt.format_date_in_calendar(date, calendar, style),
            ))
        });
    }

    // RELATIVE($delta, unit: "day", style: "long"|"short"|"narrow", numeric: "auto"|"always")
    {
        let fmt = Arc::clone(&formatter);
        let _ = bundle.add_function("RELATIVE", move |positional, named| {
            let Some(val) = positional.first().and_then(fluent_value_as_f64) else {
                return FluentValue::Error;
            };
            let delta = val.round() as i64;
            let unit = match named_str(named, "unit") {
                Some("second" | "seconds") => RelativeUnit::Second,
                Some("minute" | "minutes") => RelativeUnit::Minute,
                Some("hour" | "hours") => RelativeUnit::Hour,
                Some("week" | "weeks") => RelativeUnit::Week,
                Some("month" | "months") => RelativeUnit::Month,
                Some("quarter" | "quarters") => RelativeUnit::Quarter,
                Some("year" | "years") => RelativeUnit::Year,
                _ => RelativeUnit::Day,
            };
            let style = match named_str(named, "style") {
                Some("short") => RelativeStyle::Short,
                Some("narrow") => RelativeStyle::Narrow,
                _ => RelativeStyle::Long,
            };
            let numeric = match named_str(named, "numeric") {
                Some("always") => RelativeNumeric::Always,
                _ => RelativeNumeric::Auto,
            };
            let opts = RelativeTimeOptions::new().style(style).numeric(numeric);
            FluentValue::String(Cow::Owned(fmt.format_relative_with(delta, unit, opts)))
        });
    }

    // LIST($a, $b, ..., type: "and"|"or"|"unit", width: "wide"|"short"|"narrow")
    {
        let fmt = Arc::clone(&formatter);
        let _ = bundle.add_function("LIST", move |positional, named| {
            let items: Vec<String> = positional.iter().filter_map(fluent_value_as_str).collect();
            let kind = match named_str(named, "type") {
                Some("or" | "disjunction") => ListKind::Or,
                Some("unit") => ListKind::Unit,
                _ => ListKind::And,
            };
            let width = match named_str(named, "width") {
                Some("short") => ListWidth::Short,
                Some("narrow") => ListWidth::Narrow,
                _ => ListWidth::Wide,
            };
            FluentValue::String(Cow::Owned(fmt.format_list(&items, kind, width)))
        });
    }
}

fn fluent_value_as_f64(val: &FluentValue<'_>) -> Option<f64> {
    match val {
        FluentValue::Number(FluentNumber { value, .. }) => Some(*value),
        FluentValue::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn fluent_value_as_str(val: &FluentValue<'_>) -> Option<String> {
    match val {
        FluentValue::String(s) => Some(s.to_string()),
        FluentValue::Number(n) => Some(n.as_string().into_owned()),
        _ => None,
    }
}

fn named_str<'a>(args: &'a FluentArgs<'a>, key: &'a str) -> Option<&'a str> {
    match args.get(key)? {
        FluentValue::String(s) => Some(s.as_ref()),
        _ => None,
    }
}

fn named_u8(args: &FluentArgs<'_>, key: &str) -> Option<u8> {
    match args.get(key)? {
        FluentValue::Number(FluentNumber { value, .. }) if *value >= 0.0 && *value <= 20.0 => {
            Some(*value as u8)
        }
        FluentValue::String(s) => s.trim().parse::<u8>().ok(),
        _ => None,
    }
}
