//! BCP-47 locale identifiers, system locale detection, script directionality,
//! and calendar system identifiers.

use std::fmt;
use std::str::FromStr;

use icu_calendar::AnyCalendarKind;
use icu_locale::LocaleDirectionality;
use icu_locale_core::Locale;
use icu_locale_core::extensions::unicode::key;
use lumina::ResolvedDirection;

/// Error returned by internationalization parsing, formatting, or catalog
/// loading operations.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum I18nError {
    /// A BCP-47 locale identifier could not be parsed.
    InvalidLocale {
        /// The rejected input string.
        input: String,
    },
    /// An ISO 4217 currency code was not a 3-letter ASCII alphabetic code.
    InvalidCurrencyCode {
        /// The rejected input string.
        input: String,
    },
    /// A Fluent `.ftl` resource contained syntax or duplicate-entry errors.
    #[cfg(feature = "fluent")]
    FluentParse {
        /// The locale the resource was being added to.
        locale: String,
        /// Human-readable parse diagnostics.
        diagnostics: Vec<String>,
    },
    /// ICU4X CLDR data failed to initialize for the requested locale/options.
    DataError {
        /// Human-readable error detail.
        detail: String,
    },
}

impl fmt::Display for I18nError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLocale { input } => {
                write!(f, "invalid BCP-47 locale identifier: `{input}`")
            }
            Self::InvalidCurrencyCode { input } => {
                write!(
                    f,
                    "invalid ISO 4217 currency code (expected 3 ASCII letters): `{input}`"
                )
            }
            Self::DataError { detail } => write!(f, "i18n data error: {detail}"),
            #[cfg(feature = "fluent")]
            Self::FluentParse {
                locale,
                diagnostics,
            } => {
                write!(
                    f,
                    "failed to parse Fluent resource for locale `{locale}`: {}",
                    diagnostics.join("; ")
                )
            }
        }
    }
}

impl std::error::Error for I18nError {}

/// Calendar system supported for date formatting and interactive calendar
/// grids in [`Calendar`](crate::Calendar) and [`DatePicker`](crate::DatePicker).
///
/// The underlying date value always remains [`CivilDate`](crate::CivilDate)
/// (proleptic Gregorian civil day), so switching display calendars at runtime
/// preserves the exact selected day without data loss.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum CalendarSystem {
    /// Proleptic Gregorian calendar (`gregory`).
    #[default]
    Gregorian,
    /// ISO 8601 calendar (`iso8601`).
    Iso,
    /// Japanese imperial era calendar (`japanese`, e.g., Reiwa / Heisei).
    Japanese,
    /// Thai Buddhist era calendar (`buddhist`, BE = CE + 543).
    Buddhist,
    /// Traditional lunisolar Hebrew calendar (`hebrew`, 12 or 13 months).
    Hebrew,
    /// Saudi Arabian Umm al-Qura Hijri lunar calendar (`islamic-umalqura`).
    HijriUmmAlQura,
    /// Tabular arithmetic Hijri lunar calendar (`islamic-tbla`).
    HijriTabular,
    /// Persian / Solar Hijri calendar (`persian`).
    Persian,
    /// Traditional Chinese lunisolar calendar (`chinese`, 12 or 13 months).
    Chinese,
    /// Traditional Korean Dangi lunisolar calendar (`dangi`, 12 or 13 months).
    Dangi,
    /// Coptic calendar (`coptic`, 13 months).
    Coptic,
    /// Ethiopian calendar (`ethiopic`, 13 months).
    Ethiopian,
    /// Indian National civil calendar (`indian`).
    Indian,
    /// Republic of China / Minguo calendar (`roc`, Minguo = CE - 1911).
    Roc,
    /// Julian calendar (`julian`).
    Julian,
}

impl CalendarSystem {
    /// Returns the BCP-47 Unicode `-u-ca-` calendar identifier for this system.
    pub const fn bcp47_identifier(self) -> &'static str {
        match self {
            Self::Gregorian => "gregory",
            Self::Iso => "iso8601",
            Self::Japanese => "japanese",
            Self::Buddhist => "buddhist",
            Self::Hebrew => "hebrew",
            Self::HijriUmmAlQura => "islamic-umalqura",
            Self::HijriTabular => "islamic-tbla",
            Self::Persian => "persian",
            Self::Chinese => "chinese",
            Self::Dangi => "dangi",
            Self::Coptic => "coptic",
            Self::Ethiopian => "ethiopic",
            Self::Indian => "indian",
            Self::Roc => "roc",
            Self::Julian => "julian",
        }
    }

    /// Parses a BCP-47 Unicode calendar identifier (case-insensitive).
    pub fn from_bcp47(id: &str) -> Option<Self> {
        match id.trim().to_ascii_lowercase().as_str() {
            "gregory" | "gregorian" => Some(Self::Gregorian),
            "iso8601" | "iso" => Some(Self::Iso),
            "japanese" => Some(Self::Japanese),
            "buddhist" => Some(Self::Buddhist),
            "hebrew" => Some(Self::Hebrew),
            "islamic-umalqura" | "islamic" | "hijri" => Some(Self::HijriUmmAlQura),
            "islamic-tbla" | "islamic-civil" => Some(Self::HijriTabular),
            "persian" | "jalali" => Some(Self::Persian),
            "chinese" => Some(Self::Chinese),
            "dangi" => Some(Self::Dangi),
            "coptic" => Some(Self::Coptic),
            "ethiopic" | "ethiopian" | "ethioaa" => Some(Self::Ethiopian),
            "indian" => Some(Self::Indian),
            "roc" | "minguo" => Some(Self::Roc),
            "julian" => Some(Self::Julian),
            _ => None,
        }
    }

    /// Returns `true` when this calendar uses standard Gregorian month grids.
    pub const fn is_gregorian_grid(self) -> bool {
        matches!(self, Self::Gregorian | Self::Iso)
    }

    /// Converts to the underlying ICU4X [`AnyCalendarKind`].
    pub(crate) const fn to_icu_kind(self) -> AnyCalendarKind {
        match self {
            Self::Gregorian => AnyCalendarKind::Gregorian,
            Self::Iso => AnyCalendarKind::Iso,
            Self::Japanese => AnyCalendarKind::Japanese,
            Self::Buddhist => AnyCalendarKind::Buddhist,
            Self::Hebrew => AnyCalendarKind::Hebrew,
            Self::HijriUmmAlQura => AnyCalendarKind::HijriUmmAlQura,
            Self::HijriTabular => AnyCalendarKind::HijriTabularTypeIIThursday,
            Self::Persian => AnyCalendarKind::Persian,
            Self::Chinese => AnyCalendarKind::Chinese,
            Self::Dangi => AnyCalendarKind::Dangi,
            Self::Coptic => AnyCalendarKind::Coptic,
            Self::Ethiopian => AnyCalendarKind::Ethiopian,
            Self::Indian => AnyCalendarKind::Indian,
            Self::Roc => AnyCalendarKind::Roc,
            Self::Julian => AnyCalendarKind::Julian,
        }
    }

    /// Converts from an ICU4X [`AnyCalendarKind`].
    pub(crate) fn from_icu_kind(kind: AnyCalendarKind) -> Self {
        match kind {
            AnyCalendarKind::Gregorian => Self::Gregorian,
            AnyCalendarKind::Iso => Self::Iso,
            AnyCalendarKind::Japanese => Self::Japanese,
            AnyCalendarKind::Buddhist => Self::Buddhist,
            AnyCalendarKind::Hebrew => Self::Hebrew,
            AnyCalendarKind::HijriUmmAlQura => Self::HijriUmmAlQura,
            AnyCalendarKind::HijriTabularTypeIIFriday
            | AnyCalendarKind::HijriTabularTypeIIThursday => Self::HijriTabular,
            AnyCalendarKind::Persian => Self::Persian,
            AnyCalendarKind::Chinese => Self::Chinese,
            AnyCalendarKind::Dangi => Self::Dangi,
            AnyCalendarKind::Coptic => Self::Coptic,
            AnyCalendarKind::Ethiopian | AnyCalendarKind::EthiopianAmeteAlem => Self::Ethiopian,
            AnyCalendarKind::Indian => Self::Indian,
            AnyCalendarKind::Roc => Self::Roc,
            AnyCalendarKind::Julian => Self::Julian,
            _ => Self::Gregorian,
        }
    }
}

/// Validated BCP-47 locale identifier (for example `"en-US"`, `"de-DE"`,
/// `"ar-SA-u-ca-islamic-umalqura"`, `"ja-JP-u-ca-japanese"`).
///
/// `LocaleTag` is lightweight, `Clone`, `PartialEq`, `Eq`, `Hash`, `Send`, and
/// `Sync`, and hides ICU4X's internal locale types behind a stable Lumina UI
/// value type.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LocaleTag {
    inner: Locale,
}

impl Default for LocaleTag {
    fn default() -> Self {
        Self::en_us()
    }
}

impl LocaleTag {
    /// Returns the `"en-US"` locale tag.
    pub fn en_us() -> Self {
        Self {
            inner: icu_locale_core::locale!("en-US"),
        }
    }

    /// Parses a BCP-47 locale identifier (underscores such as `"en_US"` are
    /// normalized to hyphens before parsing).
    pub fn parse(tag: &str) -> Result<Self, I18nError> {
        let trimmed = tag.trim();
        if trimmed.is_empty() {
            return Err(I18nError::InvalidLocale {
                input: tag.to_string(),
            });
        }
        // Normalize POSIX-style locale identifiers (`en_US.UTF-8` → `en-US`).
        let without_codeset = trimmed.split('.').next().unwrap_or(trimmed);
        let without_modifier = without_codeset.split('@').next().unwrap_or(without_codeset);
        let normalized = without_modifier.replace('_', "-");
        let inner = Locale::try_from_str(&normalized).map_err(|_| I18nError::InvalidLocale {
            input: tag.to_string(),
        })?;
        Ok(Self { inner })
    }

    /// Detects the active operating-system or browser locale via `sys-locale`,
    /// falling back to [`LocaleTag::en_us`] when unavailable or unparseable.
    pub fn system() -> Self {
        sys_locale::get_locale()
            .and_then(|raw| Self::parse(&raw).ok())
            .unwrap_or_else(Self::en_us)
    }

    /// Returns the canonical BCP-47 language subtag (e.g., `"en"`, `"ja"`, `"ar"`).
    pub fn language(&self) -> &str {
        self.inner.id.language.as_str()
    }

    /// Returns the optional ISO 15924 script subtag (e.g., `"Hans"`, `"Latn"`, `"Arab"`).
    pub fn script(&self) -> Option<&str> {
        self.inner.id.script.as_ref().map(|s| s.as_str())
    }

    /// Returns the optional ISO 3166-1 / UN M.49 region subtag (e.g., `"US"`, `"DE"`, `"419"`).
    pub fn region(&self) -> Option<&str> {
        self.inner.id.region.as_ref().map(|r| r.as_str())
    }

    /// Resolves the CLDR script directionality (`Ltr` or `Rtl`) for this locale.
    ///
    /// Uses ICU4X's extended likely-subtag table so locales like `"ar-EG"`,
    /// `"he-IL"`, `"fa-IR"`, `"ur-PK"`, `"dv-MV"`, and `"yi"` automatically
    /// resolve to [`ResolvedDirection::Rtl`], while `"ar-Latn"` resolves to
    /// [`ResolvedDirection::Ltr`].
    pub fn direction(&self) -> ResolvedDirection {
        let dir = LocaleDirectionality::new_extended();
        if dir.is_right_to_left(&self.inner.id) {
            ResolvedDirection::Rtl
        } else {
            ResolvedDirection::Ltr
        }
    }

    /// Returns `true` when this locale's primary script is written right-to-left.
    pub fn is_rtl(&self) -> bool {
        self.direction().is_rtl()
    }

    /// Resolves the active [`CalendarSystem`] for this locale.
    ///
    /// Honors any explicit `-u-ca-...` Unicode extension first, then falls back
    /// to CLDR's preferred calendar for the locale (for example, Thai
    /// (`th-TH`) defaults to [`CalendarSystem::Buddhist`] and Persian (`fa-IR`)
    /// defaults to [`CalendarSystem::Persian`]).
    pub fn calendar(&self) -> CalendarSystem {
        if let Some(val) = self.inner.extensions.unicode.keywords.get(&key!("ca")) {
            let ca = val.to_string();
            if let Some(cal) = CalendarSystem::from_bcp47(&ca) {
                return cal;
            }
        }
        let kind =
            AnyCalendarKind::try_new((&self.inner).into()).unwrap_or(AnyCalendarKind::Gregorian);
        CalendarSystem::from_icu_kind(kind)
    }

    /// Returns a copy of this locale with its `-u-ca-` calendar extension set
    /// to `calendar`.
    pub fn with_calendar(&self, calendar: CalendarSystem) -> Self {
        let mut inner = self.inner.clone();
        if let Ok(val) =
            icu_locale_core::extensions::unicode::Value::try_from_str(calendar.bcp47_identifier())
        {
            inner.extensions.unicode.keywords.set(key!("ca"), val);
        }
        Self { inner }
    }

    /// Returns a copy of this locale with its `-u-nu-` numbering system
    /// extension set (for example `"latn"`, `"arab"`, `"arabext"`, `"thai"`).
    ///
    /// Returns `Err` if `numbering_system` is not a valid BCP-47 subtag.
    pub fn with_numbering_system(&self, numbering_system: &str) -> Result<Self, I18nError> {
        let mut inner = self.inner.clone();
        let val = icu_locale_core::extensions::unicode::Value::try_from_str(numbering_system)
            .map_err(|_| I18nError::InvalidLocale {
                input: numbering_system.to_string(),
            })?;
        inner.extensions.unicode.keywords.set(key!("nu"), val);
        Ok(Self { inner })
    }

    /// Returns the BCP-47 fallback chain from most-specific to least-specific
    /// (for example `zh-Hant-TW` → `["zh-Hant-TW", "zh-Hant", "zh"]`, or
    /// `en-US-u-ca-hebrew` → `["en-US-u-ca-hebrew", "en-US", "en"]`).
    pub fn fallback_chain(&self) -> Vec<LocaleTag> {
        let mut chain = Vec::with_capacity(4);
        chain.push(self.clone());

        // Strip Unicode/private extensions first if present.
        if !self.inner.extensions.is_empty() {
            let bare = Locale::from(self.inner.id.clone());
            let tag = LocaleTag { inner: bare };
            if !chain.contains(&tag) {
                chain.push(tag);
            }
        }

        // Drop variants, then region, then script.
        let mut id = self.inner.id.clone();
        if !id.variants.is_empty() {
            id.variants = Default::default();
            let tag = LocaleTag {
                inner: Locale::from(id.clone()),
            };
            if !chain.contains(&tag) {
                chain.push(tag);
            }
        }
        if id.region.is_some() {
            id.region = None;
            let tag = LocaleTag {
                inner: Locale::from(id.clone()),
            };
            if !chain.contains(&tag) {
                chain.push(tag);
            }
        }
        if id.script.is_some() {
            id.script = None;
            let tag = LocaleTag {
                inner: Locale::from(id),
            };
            if !chain.contains(&tag) {
                chain.push(tag);
            }
        }
        chain
    }

    /// Returns the underlying ICU4X [`Locale`].
    pub(crate) fn as_icu(&self) -> &Locale {
        &self.inner
    }
}

impl fmt::Display for LocaleTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.inner)
    }
}

impl FromStr for LocaleTag {
    type Err = I18nError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl TryFrom<&str> for LocaleTag {
    type Error = I18nError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::parse(value)
    }
}

impl TryFrom<String> for LocaleTag {
    type Error = I18nError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}
