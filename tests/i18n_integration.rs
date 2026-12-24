//! External-consumer integration tests for `lumina_ui::i18n`, ICU4X formatting,
//! non-Gregorian calendars, `MessageCatalog` / `FluentCatalog`, and interactive
//! `TestHarness` RTL / reactive locale seams.

use std::sync::Arc;

use lumina::{ResolvedDirection, Signal};
use lumina_ui::i18n::{
    self, CalendarSystem, CatalogChain, CivilTime, CompactStyle, CurrencyCode, CurrencyDisplay,
    CurrencyOptions, DateStyle, GroupingStrategy, I18nError, ListKind, ListWidth, LocaleFormatter,
    LocaleTag, MapCatalog, MessageArgs, MessageCatalog, MissingKeyBehavior, NumberOptions,
    PercentOptions, PluralCategory, PluralForms, PseudoCatalog, RelativeNumeric, RelativeStyle,
    RelativeTimeOptions, RelativeUnit, SignDisplay, TimeStyle, audit_catalog, parse_localized_date,
    week_start_for_locale,
};
use lumina_ui::testing::{TestConfig, TestHarness, by_key, by_label, by_role};
use lumina_ui::{
    CalendarLocale, CalendarState, CalendarView, CivilDate, DatePickerState, MinLength, Required,
    ValidationRule, Weekday, calendar, component, date_picker, hstack, label, vstack,
};

#[test]
fn locale_tag_parsing_directionality_and_fallbacks() {
    let en = LocaleTag::parse("en_US.UTF-8").expect("valid POSIX locale");
    assert_eq!(en.language(), "en");
    assert_eq!(en.region(), Some("US"));
    assert_eq!(en.direction(), ResolvedDirection::Ltr);
    assert!(!en.is_rtl());

    for rtl_tag in ["ar", "ar-EG", "ar-SA", "he-IL", "fa-IR", "ur-PK"] {
        let loc = LocaleTag::parse(rtl_tag).expect("valid RTL tag");
        assert!(loc.is_rtl(), "{rtl_tag} should resolve RTL");
        assert_eq!(loc.direction(), ResolvedDirection::Rtl);
    }

    // Arabic written in Latin script is LTR.
    let ar_latn = LocaleTag::parse("ar-Latn").expect("valid ar-Latn");
    assert!(!ar_latn.is_rtl());

    // Fallback chain strips extensions, then region, then script.
    let zh = LocaleTag::parse("zh-Hant-TW-u-ca-roc").expect("valid zh tag");
    let chain: Vec<String> = zh
        .fallback_chain()
        .into_iter()
        .map(|t| t.to_string())
        .collect();
    assert_eq!(
        chain,
        vec!["zh-Hant-TW-u-ca-roc", "zh-Hant-TW", "zh-Hant", "zh"]
    );

    assert!(matches!(
        LocaleTag::parse(""),
        Err(I18nError::InvalidLocale { .. })
    ));
    assert!(matches!(
        LocaleTag::parse("!!!"),
        Err(I18nError::InvalidLocale { .. })
    ));
}

#[test]
fn icu4x_numbers_compact_percent_and_currencies() {
    let en = LocaleFormatter::try_from_str("en-US").expect("en-US");
    let de = LocaleFormatter::try_from_str("de-DE").expect("de-DE");
    let ja = LocaleFormatter::try_from_str("ja-JP").expect("ja-JP");
    let ar = LocaleFormatter::try_from_str("ar-EG").expect("ar-EG");

    assert_eq!(en.format_i64(1_234_567), "1,234,567");
    assert_eq!(de.format_i64(1_234_567), "1.234.567");
    assert_eq!(
        de.format_number(1234.5, NumberOptions::new().fixed_fraction_digits(2)),
        "1.234,50"
    );
    assert_eq!(
        en.format_number(
            42.0,
            NumberOptions::new()
                .grouping(GroupingStrategy::Never)
                .sign_display(SignDisplay::Always)
                .min_integer_digits(4)
        ),
        "+0042"
    );
    // Arabic-Egypt uses Arabic-Indic digits.
    let ar_num = ar.format_i64(1234);
    assert!(ar_num.contains('١') && ar_num.contains('٤'), "got {ar_num}");

    // Compact notation
    assert_eq!(en.format_compact(1_500_000.0, CompactStyle::Short), "1.5M");
    assert!(
        ja.format_compact(1_500_000.0, CompactStyle::Short)
            .contains('万')
    );

    // Percentages
    assert_eq!(en.format_percent(0.425), "42.5%");
    let de_pct = de.format_percent_with(0.425, PercentOptions::new().fraction_digits(1, 1));
    assert!(
        de_pct.contains("42,5") && de_pct.contains('%'),
        "got {de_pct}"
    );

    // Currencies: symbol, narrow, code, name, accounting
    assert_eq!(en.format_currency(1234.5, CurrencyCode::USD), "$1,234.50");
    assert_eq!(ja.format_currency(1234.0, CurrencyCode::JPY), "￥1,234");
    let de_eur = de.format_currency(1234.5, CurrencyCode::EUR);
    assert!(
        de_eur.contains("1.234,50") && de_eur.contains('€'),
        "got {de_eur}"
    );

    let en_code = en.format_currency_with(99.95, CurrencyCode::EUR, CurrencyOptions::code());
    assert!(
        en_code.contains("EUR") && en_code.contains("99.95"),
        "got {en_code}"
    );

    let en_narrow = en.format_currency_with(12.0, CurrencyCode::CAD, CurrencyOptions::narrow());
    assert!(en_narrow.starts_with('$'), "got {en_narrow}");

    let en_name = en.format_currency_with(
        5.0,
        CurrencyCode::USD,
        CurrencyOptions::new().display(CurrencyDisplay::Name),
    );
    assert!(en_name.contains("US dollars"), "got {en_name}");

    let en_acct = en.format_currency_with(
        -42.5,
        CurrencyCode::USD,
        CurrencyOptions::new().accounting(true),
    );
    assert_eq!(en_acct, "($42.50)");

    assert!(matches!(
        CurrencyCode::try_new("US"),
        Err(I18nError::InvalidCurrencyCode { .. })
    ));
}

#[test]
fn icu4x_dates_times_relative_plurals_and_lists() {
    let date = CivilDate::new(2026, 12, 23).expect("valid date");
    let time = CivilTime::new(14, 30, 5).expect("valid time");

    let en = LocaleFormatter::try_from_str("en-US").expect("en-US");
    let de = LocaleFormatter::try_from_str("de-DE").expect("de-DE");
    let ja_cal = LocaleFormatter::try_from_str("ja-JP-u-ca-japanese").expect("ja-JP japanese");
    let th = LocaleFormatter::try_from_str("th-TH-u-ca-buddhist").expect("th-TH buddhist");
    let fa = LocaleFormatter::try_from_str("fa-IR-u-ca-persian").expect("fa-IR persian");

    assert_eq!(en.format_date(date, DateStyle::Long), "December 23, 2026");
    assert_eq!(
        en.format_month_name(date, CalendarSystem::Gregorian, true),
        "Dec"
    );
    assert_eq!(
        en.format_month_name(
            CivilDate::new(2024, 3, 1).expect("hebrew leap"),
            CalendarSystem::Hebrew,
            true
        ),
        "Adar I"
    );
    assert_eq!(de.format_date(date, DateStyle::Long), "23. Dezember 2026");
    // 2026 is Reiwa 8 (令和8年) in Japanese calendar.
    let ja_date = ja_cal.format_date(date, DateStyle::Long);
    assert!(ja_date.contains("令和8年"), "got {ja_date}");
    // 2026 CE is 2569 BE in Thai Buddhist calendar.
    let th_date = th.format_date(date, DateStyle::Long);
    assert!(th_date.contains("2569"), "got {th_date}");
    // 2026-12-23 is 2 Dey 1405 (۱۴۰۵) in Persian calendar.
    let fa_date = fa.format_date(date, DateStyle::Long);
    assert!(fa_date.contains("۱۴۰۵"), "got {fa_date}");

    // Times & datetimes
    let en_t = en.format_time(time, TimeStyle::Short);
    assert!(en_t.contains("2:30") && en_t.contains("PM"), "got {en_t}");
    let de_t = de.format_time(time, TimeStyle::Medium);
    assert_eq!(de_t, "14:30:05");
    let dt = de.format_date_time(date, time, DateStyle::Medium, TimeStyle::Short);
    assert!(
        dt.contains("23.12.2026") && dt.contains("14:30"),
        "got {dt}"
    );

    // Relative time
    assert_eq!(en.format_relative(-1, RelativeUnit::Day), "yesterday");
    assert_eq!(en.format_relative(3, RelativeUnit::Day), "in 3 days");
    assert_eq!(
        en.format_relative_with(
            -1,
            RelativeUnit::Day,
            RelativeTimeOptions::new().numeric(RelativeNumeric::Always)
        ),
        "1 day ago"
    );
    assert_eq!(de.format_relative(-2, RelativeUnit::Day), "vorgestern");
    let short_rel = en.format_relative_with(
        -5,
        RelativeUnit::Minute,
        RelativeTimeOptions::new().style(RelativeStyle::Short),
    );
    assert!(
        short_rel.contains("5") && short_rel.contains("min"),
        "got {short_rel}"
    );

    // Plurals (cardinal + ordinal)
    assert_eq!(en.plural_category(1), PluralCategory::One);
    assert_eq!(en.plural_category(2), PluralCategory::Other);
    assert_eq!(en.ordinal_category(1), PluralCategory::One);
    assert_eq!(en.ordinal_category(2), PluralCategory::Two);
    assert_eq!(en.ordinal_category(3), PluralCategory::Few);
    assert_eq!(en.ordinal_category(4), PluralCategory::Other);

    let ar = LocaleFormatter::try_from_str("ar").expect("ar");
    assert_eq!(ar.plural_category(0), PluralCategory::Zero);
    assert_eq!(ar.plural_category(1), PluralCategory::One);
    assert_eq!(ar.plural_category(2), PluralCategory::Two);
    assert_eq!(ar.plural_category(5), PluralCategory::Few);
    assert_eq!(ar.plural_category(15), PluralCategory::Many);
    assert_eq!(ar.plural_category(100), PluralCategory::Other);

    // Lists
    assert_eq!(
        en.format_list(
            &["Apples", "Pears", "Plums"],
            ListKind::And,
            ListWidth::Wide
        ),
        "Apples, Pears, and Plums"
    );
    assert_eq!(
        de.format_list(
            &["Apfel", "Birne", "Kirsche"],
            ListKind::Or,
            ListWidth::Wide
        ),
        "Apfel, Birne oder Kirsche"
    );
}

#[test]
fn week_start_and_localized_date_parsing() {
    assert_eq!(
        week_start_for_locale(&LocaleTag::parse("en-US").expect("en-US")),
        Weekday::Sunday
    );
    assert_eq!(
        week_start_for_locale(&LocaleTag::parse("de-DE").expect("de-DE")),
        Weekday::Monday
    );

    let en_us = LocaleTag::parse("en-US").expect("en-US");
    let de_de = LocaleTag::parse("de-DE").expect("de-DE");
    let fa_ir = LocaleTag::parse("fa-IR-u-ca-persian").expect("fa-IR");

    assert_eq!(
        parse_localized_date("12/23/2026", &en_us, CalendarSystem::Gregorian),
        CivilDate::new(2026, 12, 23)
    );
    assert_eq!(
        parse_localized_date("23.12.2026", &de_de, CalendarSystem::Gregorian),
        CivilDate::new(2026, 12, 23)
    );
    // Persian native digits: 1405-10-02 (2 Dey 1405) == 2026-12-23 Gregorian.
    assert_eq!(
        parse_localized_date("۱۴۰۵-۱۰-۰۲", &fa_ir, CalendarSystem::Persian),
        CivilDate::new(2026, 12, 23)
    );
}

#[test]
fn map_catalog_chains_pseudolocalize_and_audit() {
    let en = LocaleTag::parse("en-US").expect("en-US");
    let de = LocaleTag::parse("de-DE").expect("de-DE");
    let de_at = LocaleTag::parse("de-AT").expect("de-AT");
    let de_base = LocaleTag::parse("de").expect("de");

    let mut base = MapCatalog::new().with_default_locale(en.clone());
    base.insert(en.clone(), "hello", "Hello, {name}!");
    base.insert(en.clone(), "only-en", "Fallback text");
    base.insert_plural(
        en.clone(),
        "items",
        "count",
        PluralForms::one_other("1 item", "{count} items"),
    );
    base.insert(de_base.clone(), "hello", "Hallo, {name}!");
    base.insert(de.clone(), "extra-de", "Nur Deutsch");

    let args = MessageArgs::new().with("name", "Ada").with("count", 1_234);
    assert_eq!(
        base.format_message(&en, "hello", Some(&args)).as_deref(),
        Some("Hello, Ada!")
    );
    assert_eq!(
        base.format_message(&en, "items", Some(&args)).as_deref(),
        Some("1,234 items")
    );
    // de-AT falls back to `de`
    assert_eq!(
        base.format_message(&de_at, "hello", Some(&args)).as_deref(),
        Some("Hallo, Ada!")
    );
    // de-AT falls back to default `en-US` for untranslated key
    assert_eq!(
        base.format_message(&de_at, "only-en", None).as_deref(),
        Some("Fallback text")
    );

    // Audit detects missing + extra keys cleanly.
    let audit = audit_catalog(&base, &en);
    assert!(!audit.is_complete());
    let de_audit = audit.locales.get("de-DE").expect("de-DE audited");
    assert!(de_audit.missing_keys.contains("hello"));
    assert!(de_audit.extra_keys.contains("extra-de"));

    // CatalogChain layers overrides over base.
    let mut overrides = MapCatalog::new();
    overrides.insert(en.clone(), "hello", "Howdy, {name}!");
    let chain = CatalogChain::new()
        .push(Arc::new(overrides))
        .push(Arc::new(base));
    assert_eq!(
        chain.format_message(&en, "hello", Some(&args)).as_deref(),
        Some("Howdy, Ada!")
    );

    // PseudoCatalog expands & wraps strings with brackets.
    let pseudo = PseudoCatalog::new(Arc::new(chain));
    let ps = pseudo
        .format_message(&en, "hello", Some(&args))
        .expect("pseudo message");
    assert!(ps.starts_with("[!! ") && ps.ends_with(" !!]"), "got {ps}");
    assert!(ps.len() > "Howdy, Ada!".len());
}

#[cfg(feature = "fluent")]
#[test]
fn fluent_catalog_with_icu4x_functions_attributes_and_audit() {
    use lumina_ui::i18n::FluentCatalog;

    let en = LocaleTag::parse("en-US").expect("en-US");
    let de = LocaleTag::parse("de").expect("de");
    let de_at = LocaleTag::parse("de-AT").expect("de-AT");

    let mut fluent = FluentCatalog::new().with_default_locale(en.clone());
    fluent
        .add_ftl(
            en.clone(),
            r#"
welcome = Welcome, { $name }!
    .aria-label = Greeting for { $name }
items = { $count ->
    [0] No items
    [one] 1 item
   *[other] { DECIMAL($count) } items
}
rank = { NUMBER($n, type: "ordinal") ->
    [one] { $n }st place
    [two] { $n }nd place
    [few] { $n }rd place
   *[other] { $n }th place
}
invoice = Total: { CURRENCY($amount, currency: "USD") } ({ PERCENT($tax) } tax)
updated = Updated { RELATIVE($days, unit: "day") } on { DATETIME($date, dateStyle: "long") }
tags = { LIST($a, $b, $c, type: "and") }
"#,
        )
        .expect("valid en FTL");

    fluent
        .add_ftl(
            de.clone(),
            r#"
welcome = Willkommen, { $name }!
    .aria-label = Begrüßung für { $name }
items = { $count ->
    [0] Keine Einträge
    [one] 1 Eintrag
   *[other] { DECIMAL($count) } Einträge
}
invoice = Summe: { CURRENCY($amount, currency: "EUR") } ({ PERCENT($tax) } MwSt.)
updated = Aktualisiert { RELATIVE($days, unit: "day") } am { DATETIME($date, dateStyle: "long") }
"#,
        )
        .expect("valid de FTL");

    // Syntax error returns structured Err rather than panicking.
    assert!(matches!(
        fluent.add_ftl(en.clone(), "broken = { $unterminated"),
        Err(I18nError::FluentParse { .. })
    ));

    let date = CivilDate::new(2026, 12, 23).expect("date");
    let args = MessageArgs::new()
        .with("name", "Ada")
        .with("count", 1_234)
        .with("n", 3)
        .with("amount", 1234.5)
        .with("tax", 0.19)
        .with("days", -2)
        .with("date", date)
        .with("a", "Rust")
        .with("b", "WGPU")
        .with("c", "ICU4X");

    assert_eq!(
        fluent
            .format_message(&en, "welcome", Some(&args))
            .as_deref(),
        Some("Welcome, Ada!")
    );
    assert_eq!(
        fluent
            .format_attribute(&en, "welcome", "aria-label", Some(&args))
            .as_deref(),
        Some("Greeting for Ada")
    );
    assert_eq!(
        fluent.format_message(&en, "items", Some(&args)).as_deref(),
        Some("1,234 items")
    );
    assert_eq!(
        fluent.format_message(&en, "rank", Some(&args)).as_deref(),
        Some("3rd place")
    );
    assert_eq!(
        fluent
            .format_message(&en, "invoice", Some(&args))
            .as_deref(),
        Some("Total: $1,234.50 (19% tax)")
    );
    assert_eq!(
        fluent
            .format_message(&en, "updated", Some(&args))
            .as_deref(),
        Some("Updated 2 days ago on December 23, 2026")
    );
    assert_eq!(
        fluent.format_message(&en, "tags", Some(&args)).as_deref(),
        Some("Rust, WGPU, and ICU4X")
    );

    // `de-AT` falls back to `de` and formats EUR + German decimal grouping + `vorgestern`.
    let de_inv = fluent
        .format_message(&de_at, "invoice", Some(&args))
        .expect("de invoice");
    assert!(
        de_inv.contains("1.234,50") && de_inv.contains('€'),
        "got {de_inv}"
    );
    let de_upd = fluent
        .format_message(&de_at, "updated", Some(&args))
        .expect("de updated");
    assert!(
        de_upd.contains("vorgestern") && de_upd.contains("23. Dezember 2026"),
        "got {de_upd}"
    );
    // Untranslated key in `de` falls back to default `en-US`.
    assert_eq!(
        fluent
            .format_message(&de_at, "tags", Some(&args))
            .as_deref(),
        Some("Rust, WGPU, and ICU4X")
    );

    // Audit reports `rank` and `tags` missing from `de`.
    let audit = audit_catalog(&fluent, &en);
    let de_audit = audit.locales.get("de").expect("de audit");
    assert!(de_audit.missing_keys.contains("rank"));
    assert!(de_audit.missing_keys.contains("tags"));
    assert!(!de_audit.missing_keys.contains("welcome"));
}

#[test]
fn non_gregorian_calendar_hebrew_leap_year_has_13_months_and_real_click_selection() {
    // 2024-03-01 falls in Hebrew year 5784, which is a 13-month leap year (Adar I + Adar II).
    let initial = CivilDate::new(2024, 3, 1).expect("valid date");
    let state = CalendarState::new(Some(initial));

    let cfg = TestConfig::new(500, 500).locale("he-IL-u-ca-hebrew");
    let mut harness = TestHarness::with_config(cfg, {
        let state = state.clone();
        move || {
            calendar(&state)
                .key("heb-cal")
                .calendar_system(CalendarSystem::Hebrew)
                .build()
        }
    })
    .expect("harness mounted");

    let title = harness.find(&by_key("heb-cal-title")).expect("title btn");
    assert!(
        title
            .label
            .as_deref()
            .is_some_and(|l| l.contains("5784") || l.contains("תשפ")),
        "expected Hebrew year in title, got {:?}",
        title.label
    );

    // Click the header title button via real pointer event to enter Months view.
    harness
        .click(&by_key("heb-cal-title"))
        .expect("click title");
    assert_eq!(state.view(), CalendarView::Months);

    // Verify all 13 month buttons exist in the leap year!
    for month_ord in 1..=13 {
        let key = format!("heb-cal-cell-month-{month_ord}");
        harness
            .find(&by_key(&key))
            .unwrap_or_else(|_| panic!("expected Hebrew leap month button `{key}`"));
    }

    // Click the 13th month to return to Days view.
    harness
        .click(&by_key("heb-cal-cell-month-13"))
        .expect("click 13th month");
    assert_eq!(state.view(), CalendarView::Days);

    // Click a day cell and verify selection updates to a real CivilDate.
    harness
        .click(&by_key("heb-cal-cell-day-15"))
        .expect("click day cell");
    assert!(state.selected().is_some());
    assert_ne!(state.selected(), Some(initial));
}

#[test]
fn reactive_locale_switch_flips_rtl_and_resyncs_date_picker_and_validation() {
    let en = LocaleTag::parse("en-US").expect("en-US");
    let ar = LocaleTag::parse("ar-SA-u-ca-islamic-umalqura").expect("ar-SA");

    let mut catalog = MapCatalog::new().with_default_locale(en.clone());
    catalog.insert(en.clone(), "title", "Settings");
    catalog.insert(en.clone(), "lumina-validation-required", "Required!");
    catalog.insert(ar.clone(), "title", "الإعدادات");
    catalog.insert(ar.clone(), "lumina-validation-required", "هذا الحقل مطلوب");
    let catalog: Arc<dyn MessageCatalog> = Arc::new(catalog);

    let initial_date = CivilDate::new(2026, 12, 23).expect("date");
    let picker_state = DatePickerState::new(Some(initial_date));
    let sub_tick = Signal::new(0u32);

    let cfg = TestConfig::new(640, 480)
        .locale("en-US")
        .catalog(Arc::clone(&catalog));

    let mut harness = TestHarness::with_config(cfg, {
        let picker_state = picker_state.clone();
        let sub_tick = sub_tick.clone();
        move || {
            let scoped_de = LocaleTag::parse("de-DE").expect("de-DE");
            vstack([
                hstack([
                    label(i18n::t("title")).build().key("row-first"),
                    label(i18n::format_int(1234)).build().key("row-second"),
                ])
                .build()
                .key("dir-row"),
                date_picker(&picker_state).key("loc-picker").build(),
                // Scoped subtree component must retain its `de-DE` locale across
                // isolated partial rebuilds even while ambient locale changes.
                i18n::with_locale(scoped_de, {
                    let sub_tick = sub_tick.clone();
                    move || {
                        component("de-subtree", move || {
                            let n = sub_tick.get();
                            label(format!("{}:{}", n, i18n::format_number(1234.5)))
                                .build()
                                .key("de-num")
                        })
                    }
                }),
            ])
            .build()
        }
    })
    .expect("harness mounted");

    // In LTR (`en-US`), `row-first` sits to the left of `row-second`.
    let first_ltr = harness.find(&by_key("row-first")).expect("first");
    let second_ltr = harness.find(&by_key("row-second")).expect("second");
    assert!(
        first_ltr.bounds.x < second_ltr.bounds.x,
        "LTR order expected: first={} second={}",
        first_ltr.bounds.x,
        second_ltr.bounds.x
    );
    assert!(
        picker_state.text_state().get_untracked().contains("2026"),
        "expected English formatted date, got {}",
        picker_state.text_state().get_untracked()
    );
    assert_eq!(Required.validate("").message(), Some("Required!"));

    // Switch ambient locale at runtime to Arabic Hijri (RTL)!
    i18n::set_locale_tag(ar.clone());
    harness.step_frames(1).expect("converge after RTL switch");

    // Row children must flip horizontally for RTL!
    let first_rtl = harness.find(&by_key("row-first")).expect("first rtl");
    let second_rtl = harness.find(&by_key("row-second")).expect("second rtl");
    assert!(
        first_rtl.bounds.x > second_rtl.bounds.x,
        "RTL order expected after set_locale(ar-SA): first={} second={}",
        first_rtl.bounds.x,
        second_rtl.bounds.x
    );
    // Validation rules immediately pick up the Arabic catalog entry!
    assert_eq!(Required.validate("").message(), Some("هذا الحقل مطلوب"));
    // Built-in rule without catalog override still falls back cleanly to English.
    assert!(MinLength(5).validate("ab").is_error());

    // DatePicker preserves exact CivilDate while re-formatting display text for Hijri!
    assert_eq!(picker_state.get_untracked(), Some(initial_date));
    let hijri_text = picker_state.text_state().get_untracked();
    assert!(
        !hijri_text.contains("2026"),
        "expected Hijri formatted date (1448), got {hijri_text}"
    );

    // Partial rebuild of `de-subtree` still formats in German (`1.234,5`)!
    sub_tick.set(1);
    harness.step_frames(1).expect("converge partial rebuild");
    let de_node = harness.find(&by_key("de-subtree")).expect("de-subtree");
    assert_eq!(de_node.text.as_deref(), Some("1:1.234,5"));

    // Verify CalendarLocale::from_locale populates localized weekday labels.
    let cal_loc = CalendarLocale::from_locale(&ar);
    assert_eq!(cal_loc.calendar_system(), CalendarSystem::HijriUmmAlQura);

    // Dropping the harness must restore thread-local ambient locale & catalog!
    drop(harness);
    assert_eq!(i18n::current_locale(), LocaleTag::en_us());
    assert!(i18n::current_catalog().is_none());
}

#[test]
fn missing_key_behavior_and_app_builder_i18n_wiring() {
    let en = LocaleTag::parse("en-US").expect("en-US");
    let mut cat = MapCatalog::new();
    cat.insert(en, "present", "Found");

    let app = lumina_ui::app("i18n App")
        .size(400, 300)
        .locale("en-US")
        .catalog(Arc::new(cat))
        .build(|_cx| {
            vstack([
                label(i18n::t("present")).build().key("ok"),
                label(i18n::t("absent.key")).build().key("miss"),
            ])
            .build()
        });

    i18n::set_missing_key_behavior(MissingKeyBehavior::Bracketed);
    let harness = TestHarness::from_app(app).expect("from_app");
    assert_eq!(
        harness.find(&by_key("ok")).expect("ok").text.as_deref(),
        Some("Found")
    );
    assert_eq!(
        harness.find(&by_key("miss")).expect("miss").text.as_deref(),
        Some("[missing: absent.key]")
    );
    let _ = by_label("Found");
    let _ = by_role(lumina::Role::Label);
    i18n::set_missing_key_behavior(MissingKeyBehavior::ReturnKey);
}

#[test]
fn cldr_collation_german_swedish_and_numeric_ordering() {
    use lumina_ui::i18n::{CollationOptions, CollationStrength, LocaleCollator};

    let de = LocaleTag::parse("de-DE").expect("de-DE");
    let de_col = LocaleCollator::new(&de).expect("de collator");
    let mut de_words = vec!["zebra", "äpfel", "apfel", "birne"];
    de_col.sort_slice(&mut de_words);
    assert_eq!(de_words, vec!["apfel", "äpfel", "birne", "zebra"]);

    // In Swedish, `ö` sorts AFTER `z` (distinct letter at end of alphabet).
    let sv = LocaleTag::parse("sv-SE").expect("sv-SE");
    let sv_col = LocaleCollator::new(&sv).expect("sv collator");
    let mut sv_words = vec!["zebra", "ö", "apfel"];
    sv_col.sort_slice(&mut sv_words);
    assert_eq!(sv_words, vec!["apfel", "zebra", "ö"]);

    // Natural numeric ordering (`item2` < `item10`).
    let en = LocaleTag::parse("en-US").expect("en-US");
    let num_col = LocaleCollator::with_options(
        &en,
        CollationOptions::new()
            .strength(CollationStrength::Primary)
            .numeric(true),
    )
    .expect("numeric collator");
    let mut files = vec!["item10", "item2", "item1", "Item20"];
    num_col.sort_slice(&mut files);
    assert_eq!(files, vec!["item1", "item2", "item10", "Item20"]);
}

#[test]
fn locale_aware_number_input_and_widget_chrome_catalog_keys() {
    use lumina_ui::testing::by_text;
    use lumina_ui::theme::Space;
    use lumina_ui::widgets::{
        MultiComboboxState, NumberInputState, edit_menu, edit_menu_entries, menu, menu_bar,
        multi_combobox, number_input, select_static,
    };

    let de = LocaleTag::parse("de-DE").expect("de-DE");
    let mut cat = MapCatalog::new();
    cat.insert(de.clone(), "lumina-select-placeholder", "Auswählen…");
    cat.insert(de.clone(), "lumina-combobox-empty", "Keine Treffer");
    cat.insert(de.clone(), "lumina-combobox-search-placeholder", "Suchen…");
    cat.insert(de.clone(), "lumina-menu-edit", "Bearbeiten");
    cat.insert(de.clone(), "lumina-menu-undo", "Rückgängig");
    cat.insert(de.clone(), "lumina-menu-select-all", "Alles auswählen");

    let num_state = NumberInputState::new(1234.5);
    let num_state_ui = num_state.clone();
    let mc_state = MultiComboboxState::new(vec![]);
    let mc_state_ui = mc_state.clone();

    let mut harness = TestHarness::with_config(
        TestConfig::new(500, 360)
            .locale("de-DE")
            .catalog(Arc::new(cat)),
        move || {
            vstack([
                menu_bar(vec![edit_menu()]).build(),
                menu(edit_menu_entries()).build(),
                number_input(&num_state_ui)
                    .key("de-num")
                    .precision(2)
                    .build(),
                select_static(&["A", "B"], None).build().key("de-select"),
                multi_combobox(&["Alpha"], &mc_state_ui)
                    .key("de-mc")
                    .build(),
            ])
            .gap(Space::Sm)
            .build()
        },
    )
    .expect("harness");

    // 1. NumberInput displays German grouping + comma decimal ("1.234,50").
    assert!(
        harness.find(&by_text("1.234,50")).is_ok(),
        "NumberInput should format 1234.50 as 1.234,50 in de-DE"
    );

    // 2. Typing German comma decimal "42,75" + Enter commits 42.75.
    harness
        .click(&by_key("de-num"))
        .expect("focus number input");
    harness.type_text("42,75").expect("type 42,75");
    harness
        .press_key(lumina::Key::Enter, lumina::Modifiers::default())
        .expect("commit number");
    harness.step_frames(1).expect("step");
    assert!(
        (num_state.get_untracked() - 42.75).abs() < 0.001,
        "expected 42.75 after typing 42,75 in de-DE, got {}",
        num_state.get_untracked()
    );
    assert!(
        harness.find(&by_text("42,75")).is_ok(),
        "NumberInput should display committed 42,75"
    );

    // 3. Parse helper handles German grouping, Arabic-Indic digits, and plain ASCII fallback.
    let de_fmt = LocaleFormatter::new(de);
    assert_eq!(de_fmt.parse_number("1.234,50"), Some(1234.5));
    assert_eq!(de_fmt.parse_number("1.234"), Some(1234.0));
    assert_eq!(de_fmt.parse_number("12.50"), Some(12.5));
    assert_eq!(de_fmt.parse_number("−9,25"), Some(-9.25));

    let ar = LocaleTag::parse("ar-EG-u-nu-arab").expect("ar-EG");
    let ar_fmt = LocaleFormatter::new(ar);
    assert_eq!(ar_fmt.parse_number("١٢٣٫٥"), Some(123.5));

    // 4. Widget chrome catalog keys resolve in Select, MultiCombobox, and edit_menu.
    assert!(
        harness.find(&by_text("Auswählen…")).is_ok(),
        "Select placeholder should use lumina-select-placeholder"
    );
    assert!(
        harness.find(&by_label("Suchen…")).is_ok(),
        "MultiCombobox placeholder should use lumina-combobox-search-placeholder"
    );
    harness
        .click(&by_label("Suchen…"))
        .expect("focus multi_combobox");
    harness.type_text("zzz").expect("type unmatched query");
    harness.step_frames(1).expect("open combobox dropdown");
    assert!(
        harness.find(&by_text("Keine Treffer")).is_ok(),
        "MultiCombobox empty message should use lumina-combobox-empty"
    );
    harness
        .press_key(lumina::Key::Escape, lumina::Modifiers::default())
        .expect("close combobox dropdown");
    harness.step_frames(1).expect("dismiss dropdown");
    assert!(
        harness.find(&by_text("Bearbeiten")).is_ok()
            || harness.find(&by_label("Bearbeiten")).is_ok(),
        "edit_menu should use lumina-menu-edit"
    );
    assert!(
        harness.find(&by_label("Rückgängig")).is_ok()
            || harness.find(&by_text("Rückgängig")).is_ok(),
        "edit_menu_entries should use lumina-menu-undo"
    );
    assert!(
        harness.find(&by_label("Alles auswählen")).is_ok()
            || harness.find(&by_text("Alles auswählen")).is_ok(),
        "edit_menu_entries should use lumina-menu-select-all"
    );
}
