//! Pluggable string-catalog hooks, typed message arguments, multi-layer
//! fallback chains, pseudolocalization, and CI translation completeness audits.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use crate::widgets::CivilDate;

use super::format::{CurrencyCode, DateStyle, LocaleFormatter, PluralCategory};
use super::locale::LocaleTag;

/// Strongly typed argument value passed to localized message interpolation.
///
/// Uses an explicit enum rather than `dyn Any` so both [`MapCatalog`] and
/// Fluent bundles can format numbers, dates, and currencies with full locale
/// fidelity.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum MessageArg {
    /// Text string.
    Text(Cow<'static, str>),
    /// Signed 64-bit integer (formatted with locale grouping and used for
    /// CLDR plural selection).
    Int(i64),
    /// Floating-point number (formatted with locale decimal separators).
    Float(f64),
    /// Calendar date (formatted in the active locale and calendar).
    Date(CivilDate),
    /// Monetary amount paired with an ISO 4217 currency code.
    Currency {
        /// Monetary value.
        amount: f64,
        /// ISO 4217 currency code.
        code: CurrencyCode,
    },
}

impl From<&'static str> for MessageArg {
    fn from(s: &'static str) -> Self {
        Self::Text(Cow::Borrowed(s))
    }
}

impl From<String> for MessageArg {
    fn from(s: String) -> Self {
        Self::Text(Cow::Owned(s))
    }
}

impl From<i32> for MessageArg {
    fn from(v: i32) -> Self {
        Self::Int(i64::from(v))
    }
}

impl From<i64> for MessageArg {
    fn from(v: i64) -> Self {
        Self::Int(v)
    }
}

impl From<usize> for MessageArg {
    fn from(v: usize) -> Self {
        Self::Int(i64::try_from(v).unwrap_or(i64::MAX))
    }
}

impl From<f64> for MessageArg {
    fn from(v: f64) -> Self {
        Self::Float(v)
    }
}

impl From<CivilDate> for MessageArg {
    fn from(d: CivilDate) -> Self {
        Self::Date(d)
    }
}

impl MessageArg {
    /// Formats this argument standalone using `formatter`.
    pub fn format_with(&self, formatter: &LocaleFormatter) -> String {
        match self {
            Self::Text(s) => s.to_string(),
            Self::Int(v) => formatter.format_i64(*v),
            Self::Float(v) => formatter.format_f64(*v),
            Self::Date(d) => formatter.format_date(*d, DateStyle::Medium),
            Self::Currency { amount, code } => formatter.format_currency(*amount, *code),
        }
    }
}

/// Named parameter map passed to [`MessageCatalog::format_message`] and
/// [`t_args`](super::t_args).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MessageArgs {
    entries: Vec<(Cow<'static, str>, MessageArg)>,
}

impl MessageArgs {
    /// Creates an empty argument list.
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Appends or replaces a named argument (`key` → `value`).
    pub fn with(mut self, key: impl Into<Cow<'static, str>>, value: impl Into<MessageArg>) -> Self {
        self.set(key, value);
        self
    }

    /// Inserts or replaces a named argument in place.
    pub fn set(&mut self, key: impl Into<Cow<'static, str>>, value: impl Into<MessageArg>) {
        let key = key.into();
        let value = value.into();
        if let Some((_, existing)) = self.entries.iter_mut().find(|(k, _)| *k == key) {
            *existing = value;
        } else {
            self.entries.push((key, value));
        }
    }

    /// Looks up an argument by name.
    pub fn get(&self, key: &str) -> Option<&MessageArg> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// Iterates over `(name, value)` pairs.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &MessageArg)> {
        self.entries.iter().map(|(k, v)| (k.as_ref(), v))
    }

    /// Returns `true` when no arguments are present.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Policy applied when [`t`](super::t) cannot find a message key in the active
/// [`MessageCatalog`].
#[derive(Clone, Default)]
#[non_exhaustive]
pub enum MissingKeyBehavior {
    /// Return the raw message ID unchanged (production-safe default).
    #[default]
    ReturnKey,
    /// Return `"[missing: <id>]"` so untranslated keys stand out visibly in
    /// development builds.
    Bracketed,
    /// Invoke a custom fallback handler (for CI failure tracking, telemetry,
    /// or custom formatting).
    Custom(Arc<dyn Fn(&LocaleTag, &str) -> String + Send + Sync>),
}

impl std::fmt::Debug for MissingKeyBehavior {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ReturnKey => f.write_str("MissingKeyBehavior::ReturnKey"),
            Self::Bracketed => f.write_str("MissingKeyBehavior::Bracketed"),
            Self::Custom(_) => f.write_str("MissingKeyBehavior::Custom(..)"),
        }
    }
}

/// Pluggable string-catalog interface consumed by [`t`](super::t),
/// [`t_args`](super::t_args), and built-in widget chrome.
///
/// Implement this trait to bridge any existing localization backend
/// (JSON/TOML tables, gettext, compile-time catalogs, remote CMS) into Lumina
/// UI, or use the built-in [`MapCatalog`] or `FluentCatalog` (with the `fluent` feature).
pub trait MessageCatalog: Send + Sync {
    /// Resolves and formats message `id` for `locale`.
    ///
    /// Returns `None` when `id` is not defined in this catalog (allowing
    /// [`CatalogChain`] or fallback policies to take over).
    fn format_message(
        &self,
        locale: &LocaleTag,
        id: &str,
        args: Option<&MessageArgs>,
    ) -> Option<String>;

    /// Resolves and formats a message attribute (`id.attr`, such as
    /// `"save-btn"` + `"aria-label"`). Defaults to `None`.
    fn format_attribute(
        &self,
        _locale: &LocaleTag,
        _id: &str,
        _attr: &str,
        _args: Option<&MessageArgs>,
    ) -> Option<String> {
        None
    }

    /// Returns the list of locales bundled in this catalog (for language
    /// switchers and [`audit_catalog`]).
    fn available_locales(&self) -> Vec<LocaleTag> {
        Vec::new()
    }

    /// Returns all message IDs defined directly for `locale` (used by
    /// [`audit_catalog`] to detect missing or extra translations in CI).
    fn message_ids(&self, _locale: &LocaleTag) -> BTreeSet<String> {
        BTreeSet::new()
    }
}

/// Pluralized message templates for [`MapCatalog::insert_plural`].
///
/// Selects the matching CLDR [`PluralCategory`] for the locale's plural rules,
/// falling back to `other` whenever a more specific category is unset.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PluralForms {
    /// Zero form (used in Arabic, Latvian, etc.).
    pub zero: Option<String>,
    /// Singular / one form.
    pub one: Option<String>,
    /// Dual / two form (Arabic, Welsh, etc.).
    pub two: Option<String>,
    /// Paucal / few form (Polish, Russian, Czech, etc.).
    pub few: Option<String>,
    /// Many form (Polish, Russian, Arabic, French, etc.).
    pub many: Option<String>,
    /// Catch-all fallback form (required).
    pub other: String,
}

impl PluralForms {
    /// Creates plural forms with an English-style `one` / `other` pair.
    pub fn one_other(one: impl Into<String>, other: impl Into<String>) -> Self {
        Self {
            zero: None,
            one: Some(one.into()),
            two: None,
            few: None,
            many: None,
            other: other.into(),
        }
    }

    /// Creates plural forms with only the catch-all `other` template.
    pub fn other(other: impl Into<String>) -> Self {
        Self {
            zero: None,
            one: None,
            two: None,
            few: None,
            many: None,
            other: other.into(),
        }
    }

    /// Sets the `zero` template.
    pub fn zero(mut self, template: impl Into<String>) -> Self {
        self.zero = Some(template.into());
        self
    }

    /// Sets the `one` template.
    pub fn one(mut self, template: impl Into<String>) -> Self {
        self.one = Some(template.into());
        self
    }

    /// Sets the `two` template.
    pub fn two(mut self, template: impl Into<String>) -> Self {
        self.two = Some(template.into());
        self
    }

    /// Sets the `few` template.
    pub fn few(mut self, template: impl Into<String>) -> Self {
        self.few = Some(template.into());
        self
    }

    /// Sets the `many` template.
    pub fn many(mut self, template: impl Into<String>) -> Self {
        self.many = Some(template.into());
        self
    }

    /// Selects the template for `category`, falling back to `other`.
    pub fn select(&self, category: PluralCategory) -> &str {
        match category {
            PluralCategory::Zero => self.zero.as_deref().unwrap_or(&self.other),
            PluralCategory::One => self.one.as_deref().unwrap_or(&self.other),
            PluralCategory::Two => self.two.as_deref().unwrap_or(&self.other),
            PluralCategory::Few => self.few.as_deref().unwrap_or(&self.other),
            PluralCategory::Many => self.many.as_deref().unwrap_or(&self.other),
            PluralCategory::Other => &self.other,
        }
    }
}

#[derive(Debug, Clone)]
enum MapEntry {
    Simple(String),
    Plural {
        count_arg: String,
        forms: PluralForms,
    },
}

/// Lightweight, zero-Fluent in-memory [`MessageCatalog`] with `{arg}`
/// interpolation, CLDR plural selection, attributes, and BCP-47 fallback.
#[derive(Debug, Clone, Default)]
pub struct MapCatalog {
    default_locale: Option<LocaleTag>,
    messages: HashMap<LocaleTag, HashMap<String, MapEntry>>,
    attributes: HashMap<LocaleTag, HashMap<(String, String), String>>,
}

impl MapCatalog {
    /// Creates an empty [`MapCatalog`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the fallback locale consulted when neither the requested locale
    /// nor its BCP-47 parent tags contain a message.
    pub fn with_default_locale(mut self, locale: LocaleTag) -> Self {
        self.default_locale = Some(locale);
        self
    }

    /// Inserts a localized template for `(locale, id)`.
    ///
    /// Placeholders written `{name}` are interpolated from [`MessageArgs`] using
    /// the locale's [`LocaleFormatter`].
    pub fn insert(
        &mut self,
        locale: LocaleTag,
        id: impl Into<String>,
        template: impl Into<String>,
    ) -> &mut Self {
        self.messages
            .entry(locale)
            .or_default()
            .insert(id.into(), MapEntry::Simple(template.into()));
        self
    }

    /// Inserts a CLDR-pluralized message keyed on integer argument `count_arg`.
    pub fn insert_plural(
        &mut self,
        locale: LocaleTag,
        id: impl Into<String>,
        count_arg: impl Into<String>,
        forms: PluralForms,
    ) -> &mut Self {
        self.messages.entry(locale).or_default().insert(
            id.into(),
            MapEntry::Plural {
                count_arg: count_arg.into(),
                forms,
            },
        );
        self
    }

    /// Inserts a localized message attribute (`id.attr`).
    pub fn insert_attribute(
        &mut self,
        locale: LocaleTag,
        id: impl Into<String>,
        attr: impl Into<String>,
        template: impl Into<String>,
    ) -> &mut Self {
        self.attributes
            .entry(locale)
            .or_default()
            .insert((id.into(), attr.into()), template.into());
        self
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

impl MessageCatalog for MapCatalog {
    fn format_message(
        &self,
        locale: &LocaleTag,
        id: &str,
        args: Option<&MessageArgs>,
    ) -> Option<String> {
        let formatter = LocaleFormatter::new(locale.clone());
        for candidate in self.candidate_locales(locale) {
            if let Some(entry) = self.messages.get(&candidate).and_then(|m| m.get(id)) {
                let template = match entry {
                    MapEntry::Simple(s) => s.as_str(),
                    MapEntry::Plural { count_arg, forms } => {
                        let cat = match args.and_then(|a| a.get(count_arg)) {
                            Some(MessageArg::Int(n)) => formatter.plural_category(*n),
                            Some(MessageArg::Float(f)) => formatter.plural_category_f64(*f, 2),
                            _ => PluralCategory::Other,
                        };
                        forms.select(cat)
                    }
                };
                return Some(interpolate_braces(template, args, &formatter));
            }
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
        let key = (id.to_string(), attr.to_string());
        for candidate in self.candidate_locales(locale) {
            if let Some(template) = self.attributes.get(&candidate).and_then(|m| m.get(&key)) {
                return Some(interpolate_braces(template, args, &formatter));
            }
        }
        None
    }

    fn available_locales(&self) -> Vec<LocaleTag> {
        let mut out: Vec<LocaleTag> = self.messages.keys().cloned().collect();
        out.sort_by_key(ToString::to_string);
        out
    }

    fn message_ids(&self, locale: &LocaleTag) -> BTreeSet<String> {
        self.messages
            .get(locale)
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default()
    }
}

fn interpolate_braces(
    template: &str,
    args: Option<&MessageArgs>,
    formatter: &LocaleFormatter,
) -> String {
    let Some(args) = args else {
        return template.to_string();
    };
    if args.is_empty() || !template.contains('{') {
        return template.to_string();
    }
    let mut out = String::with_capacity(template.len());
    let mut chars = template.char_indices().peekable();
    while let Some((idx, ch)) = chars.next() {
        if ch == '{' {
            if let Some(&(_, '{')) = chars.peek() {
                chars.next();
                out.push('{');
                continue;
            }
            let start = idx + 1;
            let mut end = None;
            for (j, c) in chars.by_ref() {
                if c == '}' {
                    end = Some(j);
                    break;
                }
            }
            if let Some(end_idx) = end {
                let name = template[start..end_idx].trim();
                if let Some(arg) = args.get(name) {
                    out.push_str(&arg.format_with(formatter));
                } else {
                    out.push('{');
                    out.push_str(&template[start..end_idx]);
                    out.push('}');
                }
            } else {
                out.push_str(&template[idx..]);
            }
        } else if ch == '}' {
            if let Some(&(_, '}')) = chars.peek() {
                chars.next();
            }
            out.push('}');
        } else {
            out.push(ch);
        }
    }
    out
}

/// Layered [`MessageCatalog`] that queries catalogs in priority order,
/// returning the first match.
///
/// Useful for layering tenant/plugin overrides over a base app catalog and
/// built-in widget translations.
#[derive(Default)]
pub struct CatalogChain {
    layers: Vec<Arc<dyn MessageCatalog>>,
}

impl CatalogChain {
    /// Creates an empty chain.
    pub fn new() -> Self {
        Self { layers: Vec::new() }
    }

    /// Appends a lower-priority fallback catalog layer.
    pub fn push(mut self, catalog: Arc<dyn MessageCatalog>) -> Self {
        self.layers.push(catalog);
        self
    }
}

impl MessageCatalog for CatalogChain {
    fn format_message(
        &self,
        locale: &LocaleTag,
        id: &str,
        args: Option<&MessageArgs>,
    ) -> Option<String> {
        for layer in &self.layers {
            if let Some(msg) = layer.format_message(locale, id, args) {
                return Some(msg);
            }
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
        for layer in &self.layers {
            if let Some(msg) = layer.format_attribute(locale, id, attr, args) {
                return Some(msg);
            }
        }
        None
    }

    fn available_locales(&self) -> Vec<LocaleTag> {
        let mut seen = Vec::new();
        for layer in &self.layers {
            for loc in layer.available_locales() {
                if !seen.contains(&loc) {
                    seen.push(loc);
                }
            }
        }
        seen
    }

    fn message_ids(&self, locale: &LocaleTag) -> BTreeSet<String> {
        let mut ids = BTreeSet::new();
        for layer in &self.layers {
            ids.extend(layer.message_ids(locale));
        }
        ids
    }
}

/// Pseudolocalization decorator for testing text expansion, truncation,
/// diacritic rendering, and hardcoded-string leaks without waiting on real
/// translations.
///
/// Transforms ASCII letters into accented equivalents, expands text length by
/// ~35%, and wraps strings in `[!! ... !!]` brackets so clipping or
/// unlocalized strings stand out immediately in live UI and visual tests.
pub struct PseudoCatalog {
    inner: Arc<dyn MessageCatalog>,
    expansion_percent: u8,
    brackets: bool,
}

impl PseudoCatalog {
    /// Wraps `inner` with default pseudolocalization (35% expansion + `[!! ... !!]` brackets).
    pub fn new(inner: Arc<dyn MessageCatalog>) -> Self {
        Self {
            inner,
            expansion_percent: 35,
            brackets: true,
        }
    }

    /// Sets the target expansion percentage (default: `35`, typical for German/Finnish).
    pub fn expansion_percent(mut self, percent: u8) -> Self {
        self.expansion_percent = percent;
        self
    }

    /// Controls whether output is wrapped in `[!! ... !!]` markers (default: `true`).
    pub fn brackets(mut self, brackets: bool) -> Self {
        self.brackets = brackets;
        self
    }

    /// Applies pseudolocalization directly to a string.
    pub fn transform(&self, input: &str) -> String {
        pseudolocalize(input, self.expansion_percent, self.brackets)
    }
}

impl MessageCatalog for PseudoCatalog {
    fn format_message(
        &self,
        locale: &LocaleTag,
        id: &str,
        args: Option<&MessageArgs>,
    ) -> Option<String> {
        self.inner
            .format_message(locale, id, args)
            .map(|s| self.transform(&s))
    }

    fn format_attribute(
        &self,
        locale: &LocaleTag,
        id: &str,
        attr: &str,
        args: Option<&MessageArgs>,
    ) -> Option<String> {
        self.inner
            .format_attribute(locale, id, attr, args)
            .map(|s| self.transform(&s))
    }

    fn available_locales(&self) -> Vec<LocaleTag> {
        self.inner.available_locales()
    }

    fn message_ids(&self, locale: &LocaleTag) -> BTreeSet<String> {
        self.inner.message_ids(locale)
    }
}

/// Transforms text into accented, length-expanded pseudolocalized copy.
pub fn pseudolocalize(input: &str, expansion_percent: u8, brackets: bool) -> String {
    let mut accented = String::with_capacity(input.len() * 2);
    let mut letter_count = 0usize;
    for ch in input.chars() {
        let mapped = match ch {
            'a' => 'á',
            'b' => 'ƀ',
            'c' => 'ç',
            'd' => 'đ',
            'e' => 'é',
            'f' => 'ƒ',
            'g' => 'ĝ',
            'h' => 'ĥ',
            'i' => 'î',
            'j' => 'ĵ',
            'k' => 'ķ',
            'l' => 'ļ',
            'm' => 'ɱ',
            'n' => 'ñ',
            'o' => 'ö',
            'p' => 'þ',
            'q' => 'ǫ',
            'r' => 'ŕ',
            's' => 'š',
            't' => 'ţ',
            'u' => 'û',
            'v' => 'ṽ',
            'w' => 'ŵ',
            'x' => 'ẋ',
            'y' => 'ý',
            'z' => 'ž',
            'A' => 'Å',
            'B' => 'Ɓ',
            'C' => 'Ç',
            'D' => 'Đ',
            'E' => 'É',
            'F' => 'Ƒ',
            'G' => 'Ĝ',
            'H' => 'Ĥ',
            'I' => 'Î',
            'J' => 'Ĵ',
            'K' => 'Ķ',
            'L' => 'Ļ',
            'M' => 'Ṁ',
            'N' => 'Ñ',
            'O' => 'Ö',
            'P' => 'Þ',
            'Q' => 'Ǫ',
            'R' => 'Ŕ',
            'S' => 'Š',
            'T' => 'Ţ',
            'U' => 'Û',
            'V' => 'Ṽ',
            'W' => 'Ŵ',
            'X' => 'Ẋ',
            'Y' => 'Ý',
            'Z' => 'Ž',
            other => other,
        };
        if ch.is_ascii_alphabetic() {
            letter_count += 1;
        }
        accented.push(mapped);
    }

    let extra_chars = (letter_count * usize::from(expansion_percent)).div_ceil(100);
    if extra_chars > 0 {
        accented.push(' ');
        const FILLER: &[char] = &['~', '·', 'ö', 'é', 'á'];
        for i in 0..extra_chars {
            accented.push(FILLER[i % FILLER.len()]);
        }
    }

    if brackets {
        format!("[!! {accented} !!]")
    } else {
        accented
    }
}

/// Per-locale translation completeness diff produced by [`audit_catalog`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct LocaleAudit {
    /// Target locale audited against the reference locale.
    pub locale: LocaleTag,
    /// Message IDs present in the reference locale but missing from `locale`.
    pub missing_keys: BTreeSet<String>,
    /// Message IDs present in `locale` that do not exist in the reference locale.
    pub extra_keys: BTreeSet<String>,
}

/// Completeness report across every locale in a [`MessageCatalog`], suitable
/// for asserting zero missing translations in CI tests.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CatalogAudit {
    /// Reference locale (typically the source language, e.g., `"en-US"`).
    pub reference_locale: LocaleTag,
    /// Total message keys defined in `reference_locale`.
    pub reference_key_count: usize,
    /// Audit findings per target locale (keyed by BCP-47 string).
    pub locales: BTreeMap<String, LocaleAudit>,
}

impl CatalogAudit {
    /// Returns `true` when every audited locale defines every key in
    /// `reference_locale` (ignores `extra_keys`).
    pub fn is_complete(&self) -> bool {
        self.locales.values().all(|a| a.missing_keys.is_empty())
    }

    /// Returns `true` when every audited locale has neither missing nor extra keys.
    pub fn is_exact(&self) -> bool {
        self.locales
            .values()
            .all(|a| a.missing_keys.is_empty() && a.extra_keys.is_empty())
    }
}

/// Audits every locale in `catalog` against `reference_locale` for missing or
/// stale message keys.
pub fn audit_catalog(catalog: &dyn MessageCatalog, reference_locale: &LocaleTag) -> CatalogAudit {
    let reference_ids = catalog.message_ids(reference_locale);
    let mut locales = BTreeMap::new();
    for loc in catalog.available_locales() {
        if &loc == reference_locale {
            continue;
        }
        let target_ids = catalog.message_ids(&loc);
        let missing_keys: BTreeSet<String> =
            reference_ids.difference(&target_ids).cloned().collect();
        let extra_keys: BTreeSet<String> = target_ids.difference(&reference_ids).cloned().collect();
        locales.insert(
            loc.to_string(),
            LocaleAudit {
                locale: loc,
                missing_keys,
                extra_keys,
            },
        );
    }
    CatalogAudit {
        reference_locale: reference_locale.clone(),
        reference_key_count: reference_ids.len(),
        locales,
    }
}
