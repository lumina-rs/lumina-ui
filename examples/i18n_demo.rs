//! Interactive showcase for `lumina-ui`'s pure-Rust ICU4X formatting,
//! non-Gregorian calendars (`Calendar` & `DatePicker`), CLDR RTL directionality,
//! and Project Fluent `.ftl` localization hooks.
//!
//! Run with:
//! ```bash
//! cargo run --example i18n_demo --features fluent,app-runner,default-fonts,overlays
//! ```

use std::sync::Arc;

use lumina::Signal;
use lumina_ui::i18n::{
    self, CalendarSystem, CivilTime, CompactStyle, CurrencyCode, CurrencyOptions, DateStyle,
    FluentCatalog, ListKind, ListWidth, LocaleTag, MessageArgs, MessageCatalog, PseudoCatalog,
    RelativeUnit, TimeStyle,
};
use lumina_ui::prelude::*;

struct LocalePreset {
    tag: &'static str,
    name: &'static str,
    currency: CurrencyCode,
}

const LOCALES: &[LocalePreset] = &[
    LocalePreset {
        tag: "en-US",
        name: "English (US) · LTR",
        currency: CurrencyCode::USD,
    },
    LocalePreset {
        tag: "de-DE",
        name: "Deutsch (DE) · LTR",
        currency: CurrencyCode::EUR,
    },
    LocalePreset {
        tag: "fr-FR",
        name: "Français (FR) · LTR",
        currency: CurrencyCode::EUR,
    },
    LocalePreset {
        tag: "ja-JP-u-ca-japanese",
        name: "日本語 (令和) · LTR",
        currency: CurrencyCode::JPY,
    },
    LocalePreset {
        tag: "ar-SA-u-ca-islamic-umalqura",
        name: "العربية (Hijri) · RTL",
        currency: CurrencyCode::SAR,
    },
    LocalePreset {
        tag: "he-IL-u-ca-hebrew",
        name: "עברית (Hebrew) · RTL",
        currency: CurrencyCode::ILS,
    },
    LocalePreset {
        tag: "fa-IR-u-ca-persian",
        name: "فارسی (Persian) · RTL",
        currency: CurrencyCode::IRR,
    },
    LocalePreset {
        tag: "th-TH-u-ca-buddhist",
        name: "ไทย (Buddhist) · LTR",
        currency: CurrencyCode::THB,
    },
];

const CALENDAR_OPTIONS: &[(Option<CalendarSystem>, &str)] = &[
    (None, "Locale Default"),
    (Some(CalendarSystem::Gregorian), "Gregorian"),
    (Some(CalendarSystem::Japanese), "Japanese (Reiwa)"),
    (Some(CalendarSystem::Hebrew), "Hebrew (12/13 mo)"),
    (Some(CalendarSystem::Persian), "Persian (Solar Hijri)"),
    (Some(CalendarSystem::HijriUmmAlQura), "Hijri (Umm al-Qura)"),
    (Some(CalendarSystem::Buddhist), "Thai Buddhist (BE)"),
    (Some(CalendarSystem::Ethiopian), "Ethiopian (13 mo)"),
];

fn add_ftl_or_warn(cat: &mut FluentCatalog, tag: &str, src: &str) {
    match LocaleTag::parse(tag).and_then(|loc| {
        cat.add_ftl(loc, src)?;
        Ok(())
    }) {
        Ok(()) => {}
        Err(err) => tracing::error!(target: "i18n_demo", tag, %err, "invalid demo FTL"),
    }
}

fn build_fluent_catalog() -> Arc<dyn MessageCatalog> {
    let mut cat =
        FluentCatalog::new().with_default_locale(LocaleTag::parse("en-US").unwrap_or_default());

    add_ftl_or_warn(
        &mut cat,
        "en-US",
        r#"
app-title = Internationalization Studio
app-subtitle = Pure-Rust ICU4X formatting, non-Gregorian calendars, automatic RTL, and Fluent .ftl hooks
section-fluent = Fluent Localization & Plurals
section-formatting = ICU4X Formatting Matrix
section-calendars = Non-Gregorian Calendars & DatePicker
label-locale = Locale
label-calendar = Calendar System
label-pseudo = Pseudolocalize
label-items = Cart items
cart-summary = { $count ->
    [0] Your cart is empty.
    [one] 1 item ready — total { CURRENCY($total, currency: "USD") }
   *[other] { DECIMAL($count) } items ready — total { CURRENCY($total, currency: "USD") }
}
rank-badge = { NUMBER($rank, type: "ordinal") ->
    [one] { $rank }st percentile
    [two] { $rank }nd percentile
    [few] { $rank }rd percentile
   *[other] { $rank }th percentile
}
release-note = Updated { RELATIVE($days, unit: "day") } · { DATETIME($date, dateStyle: "long") }
stack-list = Built with { LIST($a, $b, $c, type: "and") }
btn-hebrew-leap = Jump to Hebrew Leap Year (13 mo)
btn-theme = Theme
field-name-label = Localized Validation
field-name-placeholder = Type at least 4 characters…
lumina-calendar-today = Today
lumina-calendar-clear = Clear
lumina-validation-required = This field is required
lumina-validation-min-length = Enter at least { $min } characters
"#,
    );

    add_ftl_or_warn(
        &mut cat,
        "de-DE",
        r#"
app-title = Internationalisierungs-Studio
app-subtitle = Reines Rust ICU4X-Formatting, nicht-gregorianische Kalender, automatisches RTL & Fluent
section-fluent = Fluent-Lokalisierung & Pluralformen
section-formatting = ICU4X-Formatierungsmatrix
section-calendars = Nicht-gregorianische Kalender & DatePicker
label-locale = Sprache / Region
label-calendar = Kalendersystem
label-pseudo = Pseudolokalisierung
label-items = Artikel im Warenkorb
cart-summary = { $count ->
    [0] Ihr Warenkorb ist leer.
    [one] 1 Artikel bereit — Summe { CURRENCY($total, currency: "EUR") }
   *[other] { DECIMAL($count) } Artikel bereit — Summe { CURRENCY($total, currency: "EUR") }
}
rank-badge = { $rank }. Perzentil
release-note = Aktualisiert { RELATIVE($days, unit: "day") } · { DATETIME($date, dateStyle: "long") }
stack-list = Gebaut mit { LIST($a, $b, $c, type: "and") }
btn-hebrew-leap = Hebräisches Schaltjahr (13 Mon.)
btn-theme = Design
field-name-label = Lokalisierte Validierung
field-name-placeholder = Mindestens 4 Zeichen eingeben…
lumina-calendar-today = Heute
lumina-calendar-clear = Löschen
lumina-validation-required = Dieses Feld ist erforderlich
lumina-validation-min-length = Mindestens { $min } Zeichen erforderlich
"#,
    );

    add_ftl_or_warn(
        &mut cat,
        "fr-FR",
        r#"
app-title = Studio d'internationalisation
app-subtitle = Formatage ICU4X pur Rust, calendriers non grégoriens, RTL automatique et Fluent
section-fluent = Localisation Fluent et pluriels
section-formatting = Matrice de formatage ICU4X
section-calendars = Calendriers non grégoriens et sélecteur
label-locale = Langue
label-calendar = Calendrier
label-pseudo = Pseudo-localiser
label-items = Articles
cart-summary = { $count ->
    [0] Votre panier est vide.
    [one] 1 article prêt — total { CURRENCY($total, currency: "EUR") }
   *[other] { DECIMAL($count) } articles prêts — total { CURRENCY($total, currency: "EUR") }
}
rank-badge = { $rank }e centile
release-note = Mis à jour { RELATIVE($days, unit: "day") } · { DATETIME($date, dateStyle: "long") }
stack-list = Conçu avec { LIST($a, $b, $c, type: "and") }
btn-hebrew-leap = Année bissextile hébraïque (13 mois)
btn-theme = Thème
field-name-label = Validation localisée
field-name-placeholder = Saisissez au moins 4 caractères…
lumina-calendar-today = Aujourd'hui
lumina-calendar-clear = Effacer
lumina-validation-required = Ce champ est obligatoire
lumina-validation-min-length = Saisissez au moins { $min } caractères
"#,
    );

    add_ftl_or_warn(
        &mut cat,
        "ja-JP",
        r#"
app-title = 国際化スタジオ
app-subtitle = 純粋 Rust の ICU4X フォーマット・和暦/非グレゴリオ暦・自動 RTL・Fluent
section-fluent = Fluent ローカライズと複数形
section-formatting = ICU4X フォーマット一覧
section-calendars = 非グレゴリオ暦カレンダー＆日付選択
label-locale = ロケール
label-calendar = 暦法
label-pseudo = 疑似ローカライズ
label-items = カート内の商品
cart-summary = { $count ->
    [0] カートは空です。
   *[other] { DECIMAL($count) } 点の商品 — 合計 { CURRENCY($total, currency: "JPY") }
}
rank-badge = 上位 { $rank } パーセンタイル
release-note = { RELATIVE($days, unit: "day") }に更新 · { DATETIME($date, dateStyle: "long") }
stack-list = { LIST($a, $b, $c, type: "and") } で構築
btn-hebrew-leap = ヘブライ閏年 (13か月) へ移動
btn-theme = テーマ
field-name-label = ローカライズ検証
field-name-placeholder = 4文字以上入力…
lumina-calendar-today = 今日
lumina-calendar-clear = クリア
lumina-validation-required = 必須項目です
lumina-validation-min-length = { $min } 文字以上で入力してください
"#,
    );

    add_ftl_or_warn(
        &mut cat,
        "ar-SA",
        r#"
app-title = استوديو التدويل
app-subtitle = تنسيق ICU4X بلغة Rust، التقويمات غير الميلادية، اتجاه RTL التلقائي، و Fluent
section-fluent = ترجمة Fluent وصيغ الجمع العربية
section-formatting = مصفوفة تنسيق ICU4X
section-calendars = التقويم الهجري وغير الميلادي
label-locale = اللغة والمنطقة
label-calendar = نظام التقويم
label-pseudo = ترجمة تجريبية
label-items = عدد العناصر
cart-summary = { $count ->
    [zero] السلة فارغة تماماً.
    [one] عنصر واحد — الإجمالي { CURRENCY($total, currency: "SAR") }
    [two] عنصران اثنان — الإجمالي { CURRENCY($total, currency: "SAR") }
    [few] { DECIMAL($count) } عناصر — الإجمالي { CURRENCY($total, currency: "SAR") }
    [many] { DECIMAL($count) } عنصراً — الإجمالي { CURRENCY($total, currency: "SAR") }
   *[other] { DECIMAL($count) } عنصر — الإجمالي { CURRENCY($total, currency: "SAR") }
}
rank-badge = المرتبة { DECIMAL($rank) }
release-note = آخر تحديث { RELATIVE($days, unit: "day") } · { DATETIME($date, dateStyle: "long") }
stack-list = مبني باستخدام { LIST($a, $b, $c, type: "and") }
btn-hebrew-leap = الانتقال إلى سنة كبيسة عبرية (13 شهراً)
btn-theme = المظهر
field-name-label = التحقق المترجم
field-name-placeholder = أدخل 4 أحرف على الأقل…
lumina-calendar-today = اليوم
lumina-calendar-clear = مسح
lumina-validation-required = هذا الحقل مطلوب
lumina-validation-min-length = أدخل { $min } أحرف على الأقل
"#,
    );

    add_ftl_or_warn(
        &mut cat,
        "he-IL",
        r#"
app-title = סטודיו בינאום
app-subtitle = עיצוב ICU4X ב-Rust טהור, לוחות שנה לא-גרגוריאניים, RTL אוטומטי ו-Fluent
section-fluent = תרגום Fluent וריבוי
section-formatting = מטריצת עיצוב ICU4X
section-calendars = לוח שנה עברי ובוחר תאריכים
label-locale = שפה ואזור
label-calendar = לוח שנה
label-pseudo = תרגום דמה
label-items = פריטים בסל
cart-summary = { $count ->
    [0] הסל ריק.
    [one] פריט אחד — סה״כ { CURRENCY($total, currency: "ILS") }
    [two] שני פריטים — סה״כ { CURRENCY($total, currency: "ILS") }
   *[other] { DECIMAL($count) } פריטים — סה״כ { CURRENCY($total, currency: "ILS") }
}
rank-badge = אחוזון { DECIMAL($rank) }
release-note = עודכן { RELATIVE($days, unit: "day") } · { DATETIME($date, dateStyle: "long") }
stack-list = בנוי עם { LIST($a, $b, $c, type: "and") }
btn-hebrew-leap = קפיצה לשנה מעוברת (13 חודשים)
btn-theme = ערכת נושא
field-name-label = אימות מתורגם
field-name-placeholder = הזן לפחות 4 תווים…
lumina-calendar-today = היום
lumina-calendar-clear = נקה
lumina-validation-required = שדה זה הוא חובה
lumina-validation-min-length = יש להזין לפחות { $min } תווים
"#,
    );

    add_ftl_or_warn(
        &mut cat,
        "fa-IR",
        r#"
app-title = استودیوی بین‌المللی‌سازی
app-subtitle = قالب‌بندی ICU4X، تقویم خورشیدی، راست‌به‌چپ خودکار و Fluent
section-fluent = بومی‌سازی Fluent و جمع‌بندی
section-formatting = ماتریس قالب‌بندی ICU4X
section-calendars = تقویم خورشیدی و انتخابگر تاریخ
label-locale = زبان و منطقه
label-calendar = سیستم تقویم
label-pseudo = شبه‌بومی‌سازی
label-items = تعداد اقلام
cart-summary = { $count ->
    [0] سبد خرید خالی است.
   *[other] { DECIMAL($count) } قلم آماده — مجموع { CURRENCY($total, currency: "IRR") }
}
rank-badge = صدک { DECIMAL($rank) }
release-note = به‌روزرسانی { RELATIVE($days, unit: "day") } · { DATETIME($date, dateStyle: "long") }
stack-list = ساخته شده با { LIST($a, $b, $c, type: "and") }
btn-hebrew-leap = پرش به سال کبیسه عبری (۱۳ ماه)
btn-theme = پوسته
field-name-label = اعتبارسنجی بومی‌سازی‌شده
field-name-placeholder = حداقل ۴ کاراکتر وارد کنید…
lumina-calendar-today = امروز
lumina-calendar-clear = پاک کردن
lumina-validation-required = این فیلد الزامی است
lumina-validation-min-length = حداقل { $min } کاراکتر وارد کنید
"#,
    );

    add_ftl_or_warn(
        &mut cat,
        "th-TH",
        r#"
app-title = สตูดิโอสากล
app-subtitle = การจัดรูปแบบ ICU4X ด้วย Rust ล้วน ปฏิทินพุทธศักราช RTL อัตโนมัติ และ Fluent
section-fluent = การแปลด้วย Fluent
section-formatting = ตารางการจัดรูปแบบ ICU4X
section-calendars = ปฏิทินพุทธศักราชและตัวเลือกวันที่
label-locale = ภาษาและภูมิภาค
label-calendar = ระบบปฏิทิน
label-pseudo = จำลองข้อความยาว
label-items = รายการในตะกร้า
cart-summary = { $count ->
    [0] ตะกร้าสินค้าว่างเปล่า
   *[other] { DECIMAL($count) } รายการ — รวม { CURRENCY($total, currency: "THB") }
}
rank-badge = เปอร์เซ็นไทล์ที่ { DECIMAL($rank) }
release-note = อัปเดต{ RELATIVE($days, unit: "day") } · { DATETIME($date, dateStyle: "long") }
stack-list = สร้างด้วย { LIST($a, $b, $c, type: "and") }
btn-hebrew-leap = ไปยังปีอธิกมาสฮีบรู (13 เดือน)
btn-theme = ธีม
field-name-label = การตรวจสอบแบบแปลภาษา
field-name-placeholder = กรอกอย่างน้อย 4 ตัวอักษร…
lumina-calendar-today = วันนี้
lumina-calendar-clear = ล้าง
lumina-validation-required = จำเป็นต้องกรอกช่องนี้
lumina-validation-min-length = กรอกอย่างน้อย { $min } ตัวอักษร
"#,
    );

    cat.into_arc()
}

fn format_row(title: &str, value: String) -> View {
    hstack([
        label(title).secondary().caption().build(),
        spacer().build(),
        label(&value).body().build(),
    ])
    .gap(Space::Md)
    .build()
}

fn main() -> Result<(), lumina_ui::AppRunError> {
    let base_catalog = build_fluent_catalog();
    let pseudo_catalog: Arc<dyn MessageCatalog> =
        Arc::new(PseudoCatalog::new(Arc::clone(&base_catalog)));

    let locale_select = SelectState::new(Some(0));
    let calendar_select = SelectState::new(Some(0));
    let pseudo_enabled = Signal::new(false);
    let item_count = Signal::new(3.0_f32);
    let name_input = TextFieldState::new("");
    let initial_date = CivilDate::new(2026, 12, 23).unwrap_or_else(CivilDate::today_utc);
    let picker_state = DatePickerState::new(Some(initial_date));

    lumina_ui::app("Lumina UI — Internationalization Studio")
        .size(1120, 780)
        .min_size(860, 620)
        .locale("en-US")
        .catalog(Arc::clone(&base_catalog))
        .build(move |_cx| {
            let active_idx = locale_select.get().unwrap_or(0);
            let preset = LOCALES.get(active_idx).unwrap_or(&LOCALES[0]);
            let cal_idx = calendar_select.get().unwrap_or(0);
            let cal_override = CALENDAR_OPTIONS.get(cal_idx).and_then(|(c, _)| *c);
            let current_loc = i18n::current_locale();
            let active_cal = cal_override.unwrap_or_else(|| current_loc.calendar());
            let dir_badge = if current_loc.is_rtl() { "RTL" } else { "LTR" };

            let locale_names: Vec<&str> = LOCALES.iter().map(|p| p.name).collect();
            let calendar_names: Vec<&str> =
                CALENDAR_OPTIONS.iter().map(|(_, name)| *name).collect();

            let top_bar = hstack([
                vstack([
                    hstack([
                        label(i18n::t("app-title")).title().build(),
                        badge(dir_badge)
                            .variant(if current_loc.is_rtl() {
                                BadgeVariant::Warning
                            } else {
                                BadgeVariant::Info
                            })
                            .build(),
                        badge(active_cal.bcp47_identifier())
                            .variant(BadgeVariant::Default)
                            .build(),
                    ])
                    .gap(Space::Sm)
                    .build(),
                    label(i18n::t("app-subtitle")).secondary().caption().build(),
                ])
                .gap(Space::Xs)
                .build(),
                spacer().build(),
                hstack([
                    select_with_state(&locale_names, &locale_select)
                        .on_change(|idx, _label| {
                            if let Some(p) = LOCALES.get(idx) {
                                let _ = i18n::set_locale(p.tag);
                            }
                        })
                        .build()
                        .with_style(|s| s.width(230.0))
                        .key("locale-select"),
                    toggle(&pseudo_enabled, i18n::t("label-pseudo"))
                        .on_change({
                            let base_catalog = Arc::clone(&base_catalog);
                            let pseudo_catalog = Arc::clone(&pseudo_catalog);
                            move |on| {
                                if on {
                                    i18n::set_catalog(Arc::clone(&pseudo_catalog));
                                } else {
                                    i18n::set_catalog(Arc::clone(&base_catalog));
                                }
                            }
                        })
                        .build(),
                    button(i18n::t("btn-theme"))
                        .variant(ButtonVariant::Secondary)
                        .on_click(lumina_ui::toggle_color_scheme)
                        .build(),
                ])
                .gap(Space::Md)
                .build(),
            ])
            .gap(Space::Md)
            .build();

            let count_i64 = item_count.get().round() as i64;
            let selected_date = picker_state.get().unwrap_or(initial_date);
            let total_amount = (count_i64 as f64) * 49.95;
            let fluent_args = MessageArgs::new()
                .with("count", count_i64)
                .with("total", total_amount)
                .with("currency", preset.currency.as_str().to_string())
                .with("rank", (count_i64.max(1) % 25) + 1)
                .with("days", -2_i64)
                .with("date", selected_date)
                .with("a", "Lumina")
                .with("b", "ICU4X")
                .with("c", "Fluent");

            let name_val = name_input.get();
            let validation = if name_val.is_empty() {
                Required.validate(&name_val)
            } else {
                MinLength(4).validate(&name_val)
            };

            let fluent_card = panel().build(vec![
                vstack([
                    label(i18n::t("section-fluent")).heading().build(),
                    hstack([
                        label(i18n::t("label-items")).secondary().build(),
                        spacer().build(),
                        badge(i18n::format_int(count_i64)).build(),
                        badge(i18n::plural_category(count_i64).as_str())
                            .variant(BadgeVariant::Info)
                            .build(),
                    ])
                    .gap(Space::Sm)
                    .build(),
                    slider(&item_count).range(0.0, 25.0).step(1.0).build(),
                    alert(i18n::t_args("cart-summary", &fluent_args))
                        .variant(AlertVariant::Info)
                        .build(),
                    format_row("Ordinal / Rank", i18n::t_args("rank-badge", &fluent_args)),
                    format_row(
                        "Relative + Date",
                        i18n::t_args("release-note", &fluent_args),
                    ),
                    format_row("List", i18n::t_args("stack-list", &fluent_args)),
                    divider().build(),
                    label(i18n::t("field-name-label"))
                        .secondary()
                        .caption()
                        .build(),
                    text_input(&name_input)
                        .key("localized-validation-input")
                        .placeholder(i18n::t("field-name-placeholder"))
                        .validation(validation)
                        .build(),
                ])
                .gap(Space::Md)
                .build(),
            ]);

            let sample_time = CivilTime::new(14, 35, 0).unwrap_or_default();
            let format_card = panel().build(vec![
                vstack([
                    label(i18n::t("section-formatting")).heading().build(),
                    format_row("Decimal", i18n::format_number(1_234_567.89)),
                    format_row(
                        "Compact (Short)",
                        i18n::format_compact(1_540_000.0, CompactStyle::Short),
                    ),
                    format_row("Percent", i18n::format_percent(0.425)),
                    format_row(
                        "Currency",
                        i18n::format_currency(12_345.67, preset.currency),
                    ),
                    format_row(
                        "Accounting (-)",
                        i18n::format_currency_with(
                            -249.50,
                            preset.currency,
                            CurrencyOptions::new().accounting(true),
                        ),
                    ),
                    format_row(
                        "Date (Full)",
                        i18n::format_date_in_calendar(selected_date, active_cal, DateStyle::Full),
                    ),
                    format_row(
                        "Time (Short)",
                        i18n::format_time(sample_time, TimeStyle::Short),
                    ),
                    format_row(
                        "Relative (-2d / +3d)",
                        format!(
                            "{} · {}",
                            i18n::format_relative(-2, RelativeUnit::Day),
                            i18n::format_relative(3, RelativeUnit::Day),
                        ),
                    ),
                    format_row(
                        "List (Or)",
                        i18n::format_list(
                            &["Metal", "Vulkan", "WebGPU"],
                            ListKind::Or,
                            ListWidth::Wide,
                        ),
                    ),
                ])
                .gap(Space::Sm)
                .build(),
            ]);

            let mut dp = date_picker(&picker_state)
                .key("i18n-date-picker")
                .width(240.0)
                .clearable(true);
            let mut cal = calendar(picker_state.calendar())
                .key("i18n-calendar")
                .show_today(true)
                .show_clear(true)
                .on_change({
                    let picker_state = picker_state.clone();
                    move |picked| {
                        picker_state.set(picked);
                    }
                });
            if let Some(sys) = cal_override {
                dp = dp.calendar_system(sys);
                cal = cal.calendar_system(sys);
            }

            let calendar_card = panel().build(vec![
                vstack([
                    label(i18n::t("section-calendars")).heading().build(),
                    hstack([
                        label(i18n::t("label-calendar")).secondary().build(),
                        spacer().build(),
                        select_with_state(&calendar_names, &calendar_select)
                            .build()
                            .with_style(|s| s.width(200.0))
                            .key("calendar-select"),
                    ])
                    .gap(Space::Sm)
                    .build(),
                    hstack([
                        dp.build(),
                        spacer().build(),
                        badge(format!("ISO: {}", selected_date.format_iso()))
                            .variant(BadgeVariant::Default)
                            .build(),
                    ])
                    .gap(Space::Sm)
                    .build(),
                    cal.build(),
                    button(i18n::t("btn-hebrew-leap"))
                        .variant(ButtonVariant::Secondary)
                        .on_click({
                            let picker_state = picker_state.clone();
                            let calendar_select = calendar_select.clone();
                            move || {
                                if let Some(d) = CivilDate::new(2024, 3, 1) {
                                    picker_state.set(Some(d));
                                }
                                calendar_select.set(Some(3));
                            }
                        })
                        .build()
                        .key("hebrew-leap-btn"),
                ])
                .gap(Space::Md)
                .build(),
            ]);

            page(
                vstack([
                    top_bar,
                    divider().build(),
                    columns([
                        vstack([fluent_card, format_card])
                            .gap(Space::Lg)
                            .build()
                            .with_style(|s| s.flex_grow(1.0).min_width(0.0)),
                        calendar_card,
                    ])
                    .gap(Space::Lg)
                    .build(),
                ])
                .gap(Space::Lg)
                .build(),
            )
            .max_width(1160.0)
            .build()
        })
        .run()
}
