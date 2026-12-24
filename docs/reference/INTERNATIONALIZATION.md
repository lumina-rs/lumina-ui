# Internationalization (`lumina_ui::i18n`)

`lumina-ui` provides pure-Rust internationalization built on **ICU4X 2.4** and optional **Project Fluent** (`.ftl`) localization bundles — with zero `unsafe`, zero system `libicu` / FFI dependencies, and identical formatting output across macOS, Windows, Linux, iOS, and WebAssembly (`wasm32-unknown-unknown`).

## Cargo Features

Both internationalization features are opt-in so applications that do not need locale formatting or catalogs keep default and embedded binaries lean:

```toml
[dependencies]
# ICU4X formatting, non-Gregorian calendars, CLDR directionality, and MessageCatalog hooks
lumina-ui = { version = "0.3", features = ["i18n"] }

# Or enable Project Fluent (.ftl) bundles + built-in ICU4X Fluent functions (implies `i18n`)
lumina-ui = { version = "0.3", features = ["fluent"] }
```

| Feature | Dependencies Added | Capabilities |
|---|---|---|
| `i18n` | `icu_* 2.4`, `icu_experimental 0.7`, `fixed_decimal 0.7`, `sys-locale 0.3` (compiled CLDR data, pure Rust, zero FFI) | `LocaleTag`, `LocaleFormatter`, reactive ambient locale (`set_locale`, `follow_system_locale`, `with_locale`), CLDR script directionality (`Ltr`/`Rtl`), 15 `CalendarSystem` variants wired into `Calendar` and `DatePicker`, `MessageCatalog`, `MapCatalog`, `CatalogChain`, `PseudoCatalog`, `pseudolocalize`, `audit_catalog`, validation catalog keys, `AppBuilder::{locale, locale_tag, system_locale, catalog}`, `TestConfig::{locale, locale_tag, catalog}` |
| `fluent` | `i18n` + `fluent-bundle 0.16`, `fluent-syntax 0.12`, `unic-langid 0.9` | `FluentCatalog` (thread-safe `Send + Sync` multi-locale `.ftl` store with BCP-47 fallback chain, attribute lookup, message ID auditing, and 6 built-in ICU4X Fluent functions: `DECIMAL`, `PERCENT`, `CURRENCY`, `DATETIME`, `RELATIVE`, `LIST`) |

## Ambient Locale, Subtree Scoping & Automatic RTL

Reading `current_locale()`, `t(...)`, or any top-level `format_*` helper inside a build closure or `component()` subscribes that reactive scope to runtime locale and catalog changes.

```rust
use lumina_ui::i18n::{self, CurrencyCode, DateStyle, RelativeUnit};
use lumina_ui::prelude::*;
use lumina_ui::CivilDate;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    lumina_ui::app("Global App")
        .system_locale() // Or `.locale("de-DE")` / `.locale("ar-SA-u-ca-islamic-umalqura")`
        .build(|_cx| {
            let price = i18n::format_currency(1234.50, CurrencyCode::EUR);
            let date = i18n::format_date(CivilDate::new(2026, 12, 23).unwrap(), DateStyle::Long);
            let ago = i18n::format_relative(-2, RelativeUnit::Day);

            vstack([
                label(price).build(),
                label(date).build(),
                label(ago).build(),
                button("Switch to Arabic (RTL)")
                    .build()
                    .on_click(|| {
                        let _ = i18n::set_locale("ar-SA-u-ca-islamic-umalqura");
                    }),
            ])
            .gap(Space::Sm)
            .build()
        })
        .run()?;
    Ok(())
}
```

### Automatic CLDR Directionality

`LocaleTag::direction()` queries CLDR script directionality (`LocaleDirectionality::new_extended()`):

- When `AppBuilder::direction(...)` (or `TestConfig::direction(...)`) is **not** explicitly pinned, switching to an RTL locale (`ar`, `he`, `fa`, `ur`, `ps`, `yi`, etc.) automatically mirrors the root layout direction to `Direction::Rtl` and switches back to `Direction::Ltr` for LTR locales.
- Use `i18n::with_locale(locale, || ...)` to render an isolated subtree in another locale with automatic direction propagation across lazy `component()` rebuilds.
- Use `i18n::with_locale_scope(locale, || ...)` when you only need locale-scoped formatting without changing layout direction.

## ICU4X Formatting API

Every top-level `i18n::format_*` function formats against the current ambient locale using a thread-local memoized `LocaleFormatter`. You can also construct a `Send + Sync` `LocaleFormatter::new(locale)` directly for background threads or explicit locale formatting.

| Category | Helpers | Notes |
|---|---|---|
| **Numbers & Decimals** | `format_int`, `format_number`, `format_number_with`, `format_compact`, `parse_number` | `NumberOptions` (min/max fraction digits, `GroupingStrategy`, `SignDisplay`), `CompactStyle::{Short, Long}`, respects `-u-nu-*` numbering systems (e.g. `ar-EG-u-nu-arab`); `parse_number` and `NumberInput` accept locale decimal/grouping separators and Unicode digits |
| **Collation & Sorting** | `LocaleCollator`, `compare_str`, `compare_str_with`, `sort_strings`, `sort_strings_with` | `CollationStrength::{Primary, Secondary, Tertiary, Quaternary, Identical}` and `CollationOptions::numeric(true)` for natural numeric ordering (`"item2" < "item10"`) and locale-correct sorting (German `ä` with `a`, Swedish `ö` after `z`) |
| **Percentages** | `format_percent`, `format_percent_with` | `0.425` → `"42.5%"` (`en-US`), `"42,5\u{a0}%"` (`de-DE`) |
| **Currencies** | `format_currency`, `format_currency_with` | `CurrencyCode` (ISO 4217 3-letter code with common constants `USD`, `EUR`, `GBP`, `JPY`, `CHF`, `CAD`, `AUD`, `CNY`, `INR`, `BRL`, `KRW`, `SAR`, `ILS`, `IRR`, `THB`), `CurrencyDisplay::{Symbol, NarrowSymbol, Code, Name}`, `accounting: true` |
| **Dates & Times** | `format_date`, `format_date_in_calendar`, `format_time`, `format_date_time` | `DateStyle::{Short, Medium, Long, Full}`, `TimeStyle::{Short, Medium}`, `CivilTime`, honors `-u-ca-*` calendar extensions |
| **Relative Time** | `format_relative`, `format_relative_with` | `RelativeUnit::{Second, Minute, Hour, Day, Week, Month, Quarter, Year}`, `RelativeStyle::{Long, Short, Narrow}`, `RelativeNumeric::{Auto, Always}` (`-2` days → `"2 days ago"` / `"vorgestern"` / `"avant-hier"`) |
| **Lists** | `format_list` | `ListKind::{And, Or, Unit}`, `ListWidth::{Wide, Short, Narrow}` (`["A", "B", "C"]` → `"A, B, and C"` / `"A, B und C"`) |
| **Plurals** | `plural_category`, `ordinal_category` | CLDR cardinal & ordinal `PluralCategory::{Zero, One, Two, Few, Many, Other}` |

## Non-Gregorian Calendars in `Calendar` & `DatePicker`

`CalendarSystem` supports 15 CLDR calendars (`Gregorian`, `Iso`, `Japanese`, `Buddhist`, `Hebrew`, `HijriUmmAlQura`, `HijriTabular`, `Persian`, `Chinese`, `Dangi`, `Coptic`, `Ethiopian`, `Indian`, `Roc`, `Julian`).

- `Calendar` and `DatePicker` continue to store and emit standard proleptic Gregorian `CivilDate` values so application data models remain calendar-agnostic.
- When an ambient locale is active or `.calendar_system(CalendarSystem::...)` / `CalendarLocale::from_locale(...)` is set, the month grid, month/year drill-down pickers (including 13-month Hebrew/Coptic/Ethiopian leap years such as Hebrew 5784 with *Adar I* and *Adar II*), era labels (such as Japanese *Reiwa*), localized numerals, CLDR territory week start, and accessible date labels all project through ICU4X `AnyCalendar`.
- Built-in calendar, validation, selection, combobox, and standard Edit menu chrome automatically consult optional catalog keys (`lumina-calendar-*`, `lumina-date-picker-*`, `lumina-validation-*`, `lumina-select-placeholder`, `lumina-combobox-empty`, `lumina-combobox-search-placeholder`, `lumina-menu-edit`, `lumina-menu-undo`, `lumina-menu-redo`, `lumina-menu-cut`, `lumina-menu-copy`, `lumina-menu-paste`, `lumina-menu-select-all`) before falling back to English.

## String Catalogs & Project Fluent

### Pluggable `MessageCatalog`

Install any custom catalog implementation (`Send + Sync`) with `AppBuilder::catalog(...)` or `i18n::set_catalog(...)`:

- **`MapCatalog`** — lightweight in-memory map with `{name}` interpolation and CLDR `PluralForms` (works with `features = ["i18n"]` without Fluent).
- **`FluentCatalog`** (`features = ["fluent"]`) — thread-safe multi-locale `.ftl` bundle store with BCP-47 fallback chains (`fr-CA` → `fr` → `en-US`), attribute lookup (`t_attr`), and 6 built-in ICU4X Fluent functions:
  - `DECIMAL($val, minFractionDigits: 2, maxFractionDigits: 2, grouping: "auto", sign: "auto")`
  - `PERCENT($val, minFractionDigits: 0, maxFractionDigits: 1)`
  - `CURRENCY($val, currency: "EUR", display: "symbol", accounting: "false")`
  - `DATETIME($isoDate, dateStyle: "long", timeStyle: "short", calendar: "hebrew")`
  - `RELATIVE($offset, unit: "day", style: "long", numeric: "auto")`
  - `LIST($csv, kind: "and", width: "wide")`
- **`CatalogChain`** — overlays multiple catalogs in priority order (for example, plugin/app overrides on top of a shared base catalog).

```rust
use std::sync::Arc;
use lumina_ui::i18n::{self, FluentCatalog, MessageArgs};

let mut catalog = FluentCatalog::new();
catalog.add_ftl("en-US", r#"
greeting = Hello, { $name }!
cart-total = Total: { CURRENCY($amount, currency: "USD") }
"#)?;
catalog.add_ftl("de-DE", r#"
greeting = Hallo, { $name }!
cart-total = Summe: { CURRENCY($amount, currency: "EUR") }
"#)?;
i18n::set_catalog(Arc::new(catalog));

let args = MessageArgs::new().with("amount", 1234.50_f64);
let summary = i18n::t_args("cart-total", &args);
```

### Pseudolocalization & Catalog Auditing

- **`PseudoCatalog`** wraps any `MessageCatalog` with accented characters, ~35% length expansion, and `[...]` brackets to expose clipping, truncation, and hardcoded strings during visual review (`pseudolocalize(input, 35, true)` is also available directly).
- **`audit_catalog(&catalog, &source_locale, &target_locales)`** compares every target locale against your source locale and reports missing keys and extra keys — ready to assert inside a `cargo test` CI gate.
- **`MissingKeyBehavior`** configures whether missing keys return the key name (`KeyName`, default), bracketed `[missing: key]` (`Bracketed`), or an empty string (`Empty`).

## Testing Localized UI (`TestHarness`)

Use `TestConfig::locale(...)` and `TestConfig::catalog(...)` in CPU `TestHarness` tests — ambient locale and catalog state are automatically restored on `TestHarness::drop`:

```rust
use lumina_ui::testing::{TestConfig, TestHarness};

let harness = TestHarness::with_config(
    TestConfig::new(600, 400)
        .locale("ar-SA-u-ca-islamic-umalqura")
        .catalog(catalog),
    || build_view(),
)?;
```

## Example

Run the interactive multi-locale showcase (switching live between English LTR, German, Japanese *Reiwa*, Arabic RTL *Umm al-Qura*, Hebrew 5784 13-month leap year, Persian, Thai Buddhist, and Pseudolocalization):

```bash
cargo run --example i18n_demo --features fluent
```
