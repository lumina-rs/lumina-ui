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
app-subtitle = Locale-aware numbers, currencies, regional calendars, and automatic right-to-left layouts
section-fluent = Localized Messages & Plurals
section-formatting = Formatting Matrix
section-calendars = Regional Calendars & Date Picker
label-locale = Locale
label-calendar = Calendar System
label-pseudo = Pseudolocalize
label-items = Cart items
label-iso = ISO Date
cal-gregorian = Gregorian
cal-iso = ISO 8601
cal-japanese = Japanese (Reiwa)
cal-buddhist = Thai Buddhist
cal-hebrew = Hebrew
cal-hijri = Hijri
cal-persian = Persian
cal-coptic = Coptic
cal-ethiopian = Ethiopian
cal-chinese = Chinese
cal-indian = Indian
row-ordinal = Ordinal / Rank
row-relative-date = Relative & Date
row-list = List
row-decimal = Decimal
row-compact = Compact (Short)
row-percent = Percent
row-currency = Currency
row-accounting = Accounting
row-date-full = Date (Full)
row-time-short = Time (Short)
row-relative = Relative (-2d / +3d)
row-list-or = List (Alternatives)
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
app-subtitle = Regionale Zahlen, Währungen, Kalender und automatische Schreibrichtung
section-fluent = Lokalisierte Texte & Pluralformen
section-formatting = Formatierungsmatrix
section-calendars = Regionale Kalender & Datumsauswahl
label-locale = Sprache / Region
label-calendar = Kalendersystem
label-pseudo = Pseudolokalisierung
label-items = Artikel im Warenkorb
label-iso = ISO-Datum
cal-gregorian = Gregorianisch
cal-iso = ISO 8601
cal-japanese = Japanisch (Reiwa)
cal-buddhist = Buddhistisch
cal-hebrew = Hebräisch
cal-hijri = Hidschri
cal-persian = Persisch
cal-coptic = Koptisch
cal-ethiopian = Äthiopisch
cal-chinese = Chinesisch
cal-indian = Indisch
row-ordinal = Rangfolge
row-relative-date = Relativ & Datum
row-list = Liste
row-decimal = Dezimalzahl
row-compact = Kompakt (Kurz)
row-percent = Prozent
row-currency = Währung
row-accounting = Buchhaltung
row-date-full = Datum (Lang)
row-time-short = Uhrzeit (Kurz)
row-relative = Relativ (-2 T. / +3 T.)
row-list-or = Liste (Oder)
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
app-subtitle = Nombres, devises, calendriers régionaux et mise en page bidirectionnelle
section-fluent = Messages localisés et pluriels
section-formatting = Matrice de formatage
section-calendars = Calendriers régionaux et sélecteur
label-locale = Langue
label-calendar = Calendrier
label-pseudo = Pseudo-localiser
label-items = Articles
label-iso = Date ISO
cal-gregorian = Grégorien
cal-iso = ISO 8601
cal-japanese = Japonais (Reiwa)
cal-buddhist = Bouddhiste
cal-hebrew = Hébraïque
cal-hijri = Hégirien
cal-persian = Persan
cal-coptic = Copte
cal-ethiopian = Éthiopien
cal-chinese = Chinois
cal-indian = Indien
row-ordinal = Rang ordinal
row-relative-date = Date relative
row-list = Liste
row-decimal = Décimal
row-compact = Compact (Court)
row-percent = Pourcentage
row-currency = Devise
row-accounting = Comptabilité
row-date-full = Date (Complète)
row-time-short = Heure (Courte)
row-relative = Relatif (-2 j / +3 j)
row-list-or = Liste (Choix)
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
app-subtitle = 数値・通貨の地域設定、和暦・各種カレンダー、自動 RTL レイアウト
section-fluent = 多言語メッセージと複数形
section-formatting = フォーマット一覧
section-calendars = 各種カレンダーと日付選択
label-locale = ロケール
label-calendar = 暦法
label-pseudo = 疑似ローカライズ
label-items = カート内の商品
label-iso = ISO 日付
cal-gregorian = 西暦 (グレゴリオ暦)
cal-iso = ISO 8601
cal-japanese = 和暦 (令和)
cal-buddhist = タイ仏暦
cal-hebrew = ヘブライ暦
cal-hijri = ヒジュラ暦
cal-persian = ペルシア暦
cal-coptic = コプト暦
cal-ethiopian = エチオピア暦
cal-chinese = 旧暦
cal-indian = インド暦
row-ordinal = 順位
row-relative-date = 相対・日付
row-list = リスト
row-decimal = 数値
row-compact = 短縮表記
row-percent = パーセント
row-currency = 通貨
row-accounting = 会計表記
row-date-full = 日付 (完全)
row-time-short = 時刻 (短縮)
row-relative = 相対日時 (-2日 / +3日)
row-list-or = リスト (選択)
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
app-subtitle = تنسيق الأرقام والعملات، التقويمات الإقليمية، واتجاه RTL التلقائي
section-fluent = النصوص المترجمة وصيغ الجمع
section-formatting = مصفوفة التنسيق
section-calendars = التقويمات الإقليمية ومنتقي التاريخ
label-locale = اللغة والمنطقة
label-calendar = نظام التقويم
label-pseudo = ترجمة تجريبية
label-items = عدد العناصر
label-iso = تاريخ ISO
cal-gregorian = الميلادي
cal-iso = ISO 8601
cal-japanese = الياباني
cal-buddhist = البوذي التايلاندي
cal-hebrew = العبري
cal-hijri = الهجري
cal-persian = الهجري الشمسي
cal-coptic = القبطي
cal-ethiopian = الإثيوبي
cal-chinese = الصيني
cal-indian = الهندي
row-ordinal = الترتيب
row-relative-date = التاريخ النسبي
row-list = القائمة
row-decimal = الرقم العشري
row-compact = الصيغة المختصرة
row-percent = النسبة المئوية
row-currency = العملة
row-accounting = المحاسبة
row-date-full = التاريخ الكامل
row-time-short = الوقت المختصر
row-relative = نسبي (-2 / +3 يوم)
row-list-or = قائمة الاختيارات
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
app-subtitle = עיצוב מספרים ומטבעות, לוחות שנה אזוריים וכיווניות RTL אוטומטית
section-fluent = תרגום וצורות ריבוי
section-formatting = מטריצת עיצוב
section-calendars = לוח שנה עברי ובוחר תאריכים
label-locale = שפה ואזור
label-calendar = לוח שנה
label-pseudo = תרגום דמה
label-items = פריטים בסל
label-iso = תאריך ISO
cal-gregorian = גרגוריאני
cal-iso = ISO 8601
cal-japanese = יפני
cal-buddhist = בודהיסטי תאילנדי
cal-hebrew = עברי
cal-hijri = היג'רי
cal-persian = פרסי
cal-coptic = קופטי
cal-ethiopian = אתיופי
cal-chinese = סיני
cal-indian = הודי
row-ordinal = דירוג סידורי
row-relative-date = תאריך יחסי
row-list = רשימה
row-decimal = עשרוני
row-compact = מקוצר
row-percent = אחוזים
row-currency = מטבע
row-accounting = חשבונאי
row-date-full = תאריך מלא
row-time-short = שעה מקוצרת
row-relative = יחסי (-2 / +3 ימים)
row-list-or = רשימה (או)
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
app-subtitle = قالب‌بندی اعداد و ارز، تقویم‌های منطقه‌ای و چیدمان راست‌به‌چپ خودکار
section-fluent = پیام‌های بومی‌سازی‌شده و جمع‌بندی
section-formatting = ماتریس قالب‌بندی
section-calendars = تقویم خورشیدی و انتخابگر تاریخ
label-locale = زبان و منطقه
label-calendar = سیستم تقویم
label-pseudo = شبه‌بومی‌سازی
label-items = تعداد اقلام
label-iso = تاریخ ISO
cal-gregorian = میلادی
cal-iso = ISO 8601
cal-japanese = ژاپنی
cal-buddhist = بودایی تایلندی
cal-hebrew = عبری
cal-hijri = هجری قمری
cal-persian = هجری خورشیدی
cal-coptic = قبطی
cal-ethiopian = اتیوپیایی
cal-chinese = چینی
cal-indian = هندی
row-ordinal = رتبه ترتیبی
row-relative-date = تاریخ نسبی
row-list = فهرست
row-decimal = اعشاری
row-compact = فشرده (کوتاه)
row-percent = درصد
row-currency = واحد پول
row-accounting = حسابداری
row-date-full = تاریخ کامل
row-time-short = زمان کوتاه
row-relative = نسبی (-۲ / +۳ روز)
row-list-or = فهرست (یا)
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
app-subtitle = การจัดรูปแบบตัวเลข สกุลเงิน ปฏิทินภูมิภาค และเลย์เอาต์ RTL อัตโนมัติ
section-fluent = ข้อความแปลและรูปพหูพจน์
section-formatting = ตารางการจัดรูปแบบ
section-calendars = ปฏิทินพุทธศักราชและตัวเลือกวันที่
label-locale = ภาษาและภูมิภาค
label-calendar = ระบบปฏิทิน
label-pseudo = จำลองข้อความยาว
label-items = รายการในตะกร้า
label-iso = วันที่ ISO
cal-gregorian = คริสต์ศักราช
cal-iso = ISO 8601
cal-japanese = ญี่ปุ่น (เรวะ)
cal-buddhist = พุทธศักราช
cal-hebrew = ฮีบรู
cal-hijri = ฮิจเราะห์
cal-persian = เปอร์เซีย
cal-coptic = คอปติก
cal-ethiopian = เอธิโอเปีย
cal-chinese = จีน
cal-indian = อินเดีย
row-ordinal = อันดับที่
row-relative-date = สัมพัทธ์และวันที่
row-list = รายการ
row-decimal = ทศนิยม
row-compact = แบบย่อ
row-percent = เปอร์เซ็นต์
row-currency = สกุลเงิน
row-accounting = บัญชี
row-date-full = วันที่แบบเต็ม
row-time-short = เวลาแบบสั้น
row-relative = สัมพัทธ์ (-2 / +3 วัน)
row-list-or = รายการ (หรือ)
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

fn calendar_label(cal: CalendarSystem) -> String {
    let key = match cal {
        CalendarSystem::Gregorian => "cal-gregorian",
        CalendarSystem::Iso => "cal-iso",
        CalendarSystem::Japanese => "cal-japanese",
        CalendarSystem::Buddhist => "cal-buddhist",
        CalendarSystem::Hebrew => "cal-hebrew",
        CalendarSystem::HijriUmmAlQura | CalendarSystem::HijriTabular => "cal-hijri",
        CalendarSystem::Persian => "cal-persian",
        CalendarSystem::Coptic => "cal-coptic",
        CalendarSystem::Ethiopian => "cal-ethiopian",
        CalendarSystem::Chinese => "cal-chinese",
        CalendarSystem::Indian => "cal-indian",
        _ => "cal-gregorian",
    };
    i18n::t(key)
}

fn format_row(title: &str, value: String) -> View {
    hstack([
        label(title)
            .secondary()
            .caption()
            .build()
            .with_style(|s| s.min_width(0.0).flex_shrink(1.0)),
        spacer().build(),
        label(&value)
            .body()
            .build()
            .with_style(|s| s.min_width(0.0).flex_shrink(1.0)),
    ])
    .gap(Space::Md)
    .build()
    .with_style(|s| s.width_percent(100.0))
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
    let validation_touched = Signal::new(false);
    let initial_date = CivilDate::new(2026, 12, 23).unwrap_or_else(CivilDate::today_utc);
    let picker_state = DatePickerState::new(Some(initial_date));
    let theme_shortcut = Shortcut::new(Modifier::Primary, Key::D);

    lumina_ui::app("Lumina UI — Internationalization Studio")
        .size(1120, 780)
        .min_size(860, 620)
        .locale("en-US")
        .catalog(Arc::clone(&base_catalog))
        .shortcut(
            theme_shortcut.clone(),
            "Toggle Dark Mode",
            lumina_ui::toggle_color_scheme,
        )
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

            let theme_tooltip = format!("{} ({})", i18n::t("btn-theme"), theme_shortcut.display());
            let theme_btn = Tooltip::new(theme_tooltip)
                .trigger(
                    button(i18n::t("btn-theme"))
                        .variant(ButtonVariant::Secondary)
                        .icon(WidgetIcons::pick_or(|i| i.palette, '*'))
                        .on_click(lumina_ui::toggle_color_scheme)
                        .build(),
                )
                .build();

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
                        badge(calendar_label(active_cal))
                            .variant(BadgeVariant::Default)
                            .build(),
                    ])
                    .gap(Space::Sm)
                    .build(),
                    label(i18n::t("app-subtitle")).secondary().caption().build(),
                ])
                .gap(Space::Xs)
                .build()
                .with_style(|s| s.min_width(0.0).flex_shrink(1.0)),
                spacer().build(),
                hstack([
                    select_with_state(&locale_names, &locale_select)
                        .on_change(|idx, _label| {
                            if let Some(p) = LOCALES.get(idx) {
                                let _ = i18n::set_locale(p.tag);
                            }
                        })
                        .build()
                        .with_style(|s| s.min_width(180.0))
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
                    theme_btn,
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
                .with("b", "Widgets")
                .with("c", "Calendars");

            let name_val = name_input.get();
            let touched = validation_touched.get();
            let mut validation_field = text_input(&name_input)
                .key("localized-validation-input")
                .placeholder(i18n::t("field-name-placeholder"))
                .on_change({
                    let validation_touched = validation_touched.clone();
                    move |_| {
                        if !validation_touched.get_untracked() {
                            validation_touched.set(true);
                        }
                    }
                })
                .on_submit({
                    let validation_touched = validation_touched.clone();
                    move |_| validation_touched.set(true)
                });
            if touched {
                let validation = if name_val.is_empty() {
                    Required.validate(&name_val)
                } else {
                    MinLength(4).validate(&name_val)
                };
                validation_field = validation_field.validation(validation);
            }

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
                    format_row(
                        &i18n::t("row-ordinal"),
                        i18n::t_args("rank-badge", &fluent_args),
                    ),
                    format_row(
                        &i18n::t("row-relative-date"),
                        i18n::t_args("release-note", &fluent_args),
                    ),
                    format_row(
                        &i18n::t("row-list"),
                        i18n::t_args("stack-list", &fluent_args),
                    ),
                    divider().build(),
                    label(i18n::t("field-name-label"))
                        .secondary()
                        .caption()
                        .build(),
                    validation_field.build(),
                ])
                .gap(Space::Md)
                .build(),
            ]);

            let sample_time = CivilTime::new(14, 35, 0).unwrap_or_default();
            let format_card = panel().build(vec![
                vstack([
                    label(i18n::t("section-formatting")).heading().build(),
                    format_row(&i18n::t("row-decimal"), i18n::format_number(1_234_567.89)),
                    format_row(
                        &i18n::t("row-compact"),
                        i18n::format_compact(1_540_000.0, CompactStyle::Short),
                    ),
                    format_row(&i18n::t("row-percent"), i18n::format_percent(0.425)),
                    format_row(
                        &i18n::t("row-currency"),
                        i18n::format_currency(12_345.67, preset.currency),
                    ),
                    format_row(
                        &i18n::t("row-accounting"),
                        i18n::format_currency_with(
                            -249.50,
                            preset.currency,
                            CurrencyOptions::new().accounting(true),
                        ),
                    ),
                    format_row(
                        &i18n::t("row-date-full"),
                        i18n::format_date_in_calendar(selected_date, active_cal, DateStyle::Full),
                    ),
                    format_row(
                        &i18n::t("row-time-short"),
                        i18n::format_time(sample_time, TimeStyle::Short),
                    ),
                    format_row(
                        &i18n::t("row-relative"),
                        format!(
                            "{} · {}",
                            i18n::format_relative(-2, RelativeUnit::Day),
                            i18n::format_relative(3, RelativeUnit::Day),
                        ),
                    ),
                    format_row(
                        &i18n::t("row-list-or"),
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
                            .with_style(|s| s.min_width(170.0))
                            .key("calendar-select"),
                    ])
                    .gap(Space::Sm)
                    .build(),
                    hstack([
                        dp.build().with_style(|s| s.min_width(180.0)),
                        spacer().build(),
                        badge(format!(
                            "{}: {}",
                            i18n::t("label-iso"),
                            selected_date.format_iso()
                        ))
                        .variant(BadgeVariant::Default)
                        .build(),
                    ])
                    .gap(Space::Sm)
                    .build(),
                    hstack([spacer().build(), cal.build(), spacer().build()])
                        .build()
                        .with_style(|s| s.width_percent(100.0)),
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
