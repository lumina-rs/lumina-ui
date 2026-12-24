//! CLDR locale-aware string collation powered by ICU4X `icu_collator`.

use std::cmp::Ordering;

use icu_collator::options::{CollatorOptions, Strength};
use icu_collator::preferences::CollationNumericOrdering;
use icu_collator::{Collator, CollatorBorrowed, CollatorPreferences};

use super::locale::{I18nError, LocaleTag};

/// Comparison sensitivity level for [`LocaleCollator`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum CollationStrength {
    /// Base letters only (ignores diacritics and case: `"a" == "á" == "A"`).
    Primary,
    /// Base letters and diacritics (ignores case: `"a" < "á"`, `"a" == "A"`).
    Secondary,
    /// Base letters, diacritics, and case (CLDR default: `"a" < "A" < "á"`).
    #[default]
    Tertiary,
    /// Adds punctuation/shifted-variable distinctions.
    Quaternary,
    /// Full codepoint tie-breaker after quaternary comparison.
    Identical,
}

impl CollationStrength {
    const fn to_icu(self) -> Strength {
        match self {
            Self::Primary => Strength::Primary,
            Self::Secondary => Strength::Secondary,
            Self::Tertiary => Strength::Tertiary,
            Self::Quaternary => Strength::Quaternary,
            Self::Identical => Strength::Identical,
        }
    }
}

/// Configuration for [`LocaleCollator`] and [`super::compare_str_with`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct CollationOptions {
    /// Comparison sensitivity (defaults to [`CollationStrength::Tertiary`]).
    pub strength: CollationStrength,
    /// When `true`, compares contiguous ASCII digit sequences numerically
    /// (`"item2" < "item10"`). Defaults to `false`.
    pub numeric: bool,
}

impl CollationOptions {
    /// Default CLDR collation options (`Tertiary`, non-numeric).
    pub const fn new() -> Self {
        Self {
            strength: CollationStrength::Tertiary,
            numeric: false,
        }
    }

    /// Sets the collation [`CollationStrength`].
    pub const fn strength(mut self, strength: CollationStrength) -> Self {
        self.strength = strength;
        self
    }

    /// Enables or disables natural numeric ordering (`"file2" < "file10"`).
    pub const fn numeric(mut self, numeric: bool) -> Self {
        self.numeric = numeric;
        self
    }

    fn to_icu(self) -> CollatorOptions {
        let mut opts = CollatorOptions::default();
        opts.strength = Some(self.strength.to_icu());
        opts
    }
}

/// Thread-safe (`Send + Sync`) CLDR string collator for a single [`LocaleTag`].
///
/// Use for locale-correct sorting in `Table`, `ListView`, file browsers, and
/// search results (for example, sorting `"ä"` with `"a"` in German and `"ö"`
/// after `"z"` in Swedish, or natural numeric sorting with
/// [`CollationOptions::numeric`]).
pub struct LocaleCollator {
    locale: LocaleTag,
    options: CollationOptions,
    inner: CollatorBorrowed<'static>,
}

impl std::fmt::Debug for LocaleCollator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocaleCollator")
            .field("locale", &self.locale)
            .field("options", &self.options)
            .finish()
    }
}

impl LocaleCollator {
    /// Builds a collator for `locale` with default CLDR [`CollationOptions`].
    pub fn new(locale: &LocaleTag) -> Result<Self, I18nError> {
        Self::with_options(locale, CollationOptions::default())
    }

    /// Builds a collator for `locale` with explicit [`CollationOptions`].
    pub fn with_options(locale: &LocaleTag, options: CollationOptions) -> Result<Self, I18nError> {
        let mut prefs: CollatorPreferences = locale.as_icu().into();
        if options.numeric {
            prefs.numeric_ordering = Some(CollationNumericOrdering::True);
        }
        let inner =
            Collator::try_new(prefs, options.to_icu()).map_err(|e| I18nError::DataError {
                detail: format!("collator for {locale}: {e}"),
            })?;
        Ok(Self {
            locale: locale.clone(),
            options,
            inner,
        })
    }

    /// Returns the locale this collator was constructed for.
    pub fn locale(&self) -> &LocaleTag {
        &self.locale
    }

    /// Returns the [`CollationOptions`] active on this collator.
    pub const fn options(&self) -> CollationOptions {
        self.options
    }

    /// Compares two strings according to this locale's CLDR collation rules.
    pub fn compare(&self, a: &str, b: &str) -> Ordering {
        self.inner.compare(a, b)
    }

    /// Sorts a slice of string-like items in place using this collator.
    pub fn sort_slice<T: AsRef<str>>(&self, items: &mut [T]) {
        items.sort_by(|a, b| self.compare(a.as_ref(), b.as_ref()));
    }

    /// Sorts a slice in place by a borrowed string key extracted from each item.
    pub fn sort_by_key<T, F>(&self, items: &mut [T], key: F)
    where
        F: Fn(&T) -> &str,
    {
        items.sort_by(|a, b| self.compare(key(a), key(b)));
    }
}
