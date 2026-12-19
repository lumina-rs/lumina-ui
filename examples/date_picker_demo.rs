//! Interactive Calendar and DatePicker showcase.
//!
//! Demonstrates direct-entry `date_picker`, button-only `.editable(false)`
//! `date_picker`, constrained min/max + weekend-blackout `date_picker`,
//! standalone Monday-first `calendar`, and interactive range-selection
//! `calendar` across light and dark themes.
//!
//! ```bash
//! cargo ex date_picker_demo
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lumina::{AlignItems, JustifyContent, Signal, Space, Style, View};
use lumina_ui::layout::{divider, hstack, label, spacer, vstack};
use lumina_ui::theme::ThemeContext;
use lumina_ui::toggle_color_scheme;
use lumina_ui::widgets::{
    ButtonVariant, CalendarLocale, CalendarState, CivilDate, DatePickerState, Weekday, button,
    calendar, date_picker, panel,
};

fn main() {
    let today = CivilDate::new(2026, 12, 19).unwrap();
    let editable_state = DatePickerState::new(Some(today));
    let trigger_state = DatePickerState::new(Some(CivilDate::new(2026, 12, 25).unwrap()));
    let constrained_state = DatePickerState::new(Some(CivilDate::new(2026, 12, 22).unwrap()));

    let single_cal = CalendarState::new(Some(today));
    let range_cal = CalendarState::range(
        Some(CivilDate::new(2026, 12, 14).unwrap()),
        Some(CivilDate::new(2026, 12, 21).unwrap()),
    );

    let status = Signal::new(
        "Pick a date, type YYYY-MM-DD, or click a month title to jump years.".to_string(),
    );

    lumina_ui::app("Lumina DatePicker & Calendar Demo")
        .size(920, 660)
        .min_size(640, 520)
        .build(move |_cx| {
            let colors = ThemeContext::current_theme().colors().clone();
            let is_dark = colors.background.luminance() < 0.5;
            let status_text = status.get();

            let theme_btn = button(if is_dark { "Light Theme" } else { "Dark Theme" })
                .variant(ButtonVariant::Secondary)
                .on_click(|| {
                    toggle_color_scheme();
                })
                .build();

            let header = hstack([
                vstack([
                    label("Calendar & DatePicker").title().build(),
                    label("Zero-dependency civil dates with 2D roving keyboard focus and themed popovers")
                        .secondary()
                        .build(),
                ])
                .gap(Space::Xs)
                .build(),
                spacer().build(),
                theme_btn,
            ])
            .align(AlignItems::Center)
            .build();

            let editable_field = vstack([
                label("Direct-Entry DatePicker (clearable)").caption().secondary().build(),
                date_picker(&editable_state)
                    .key("demo-editable")
                    .today(today)
                    .clearable(true)
                    .on_change({
                        let status = status.clone();
                        move |d| {
                            status.set(match d {
                                Some(date) => format!("Editable date set to {date}"),
                                None => "Editable date cleared".into(),
                            });
                        }
                    })
                    .build(),
            ])
            .gap(Space::Xs)
            .build();

            let button_field = vstack([
                label("Button Trigger (.editable(false))").caption().secondary().build(),
                date_picker(&trigger_state)
                    .key("demo-button")
                    .today(today)
                    .editable(false)
                    .clearable(true)
                    .format(|d| {
                        let loc = CalendarLocale::default();
                        format!("{} {}, {}", loc.month_short_name(d.month()), d.day(), d.year())
                    })
                    .on_change({
                        let status = status.clone();
                        move |d| {
                            status.set(match d {
                                Some(date) => format!("Button trigger set to {date}"),
                                None => "Button trigger cleared".into(),
                            });
                        }
                    })
                    .build(),
            ])
            .gap(Space::Xs)
            .build();

            let constrained_field = vstack([
                label("Weekdays Only (Dec 15 – Dec 31)").caption().secondary().build(),
                date_picker(&constrained_state)
                    .key("demo-constrained")
                    .today(today)
                    .min_date(CivilDate::new(2026, 12, 15).unwrap())
                    .max_date(CivilDate::new(2026, 12, 31).unwrap())
                    .disabled_date(|d| {
                        matches!(d.weekday(), Weekday::Saturday | Weekday::Sunday)
                    })
                    .on_change({
                        let status = status.clone();
                        move |d| {
                            if let Some(date) = d {
                                status.set(format!("Business day picked: {date}"));
                            }
                        }
                    })
                    .build(),
            ])
            .gap(Space::Xs)
            .build();

            let pickers_row = panel().build(vec![
                hstack([editable_field, button_field, constrained_field])
                    .gap(Space::Xl)
                    .align(AlignItems::Start)
                    .build(),
            ]);

            let inline_single = vstack([
                label("Inline Calendar (ISO Monday-first)").subheading().build(),
                calendar(&single_cal)
                    .key("demo-inline-single")
                    .today(today)
                    .locale(CalendarLocale::iso())
                    .show_today(true)
                    .show_clear(true)
                    .on_change({
                        let status = status.clone();
                        move |d| {
                            status.set(match d {
                                Some(date) => format!("Inline calendar selected {date}"),
                                None => "Inline calendar cleared".into(),
                            });
                        }
                    })
                    .build(),
            ])
            .gap(Space::Sm)
            .build();

            let range_summary = match range_cal.selected_range() {
                Some(r) => format!("{} → {} ({} days)", r.start(), r.end(), r.len_days()),
                None => match range_cal.range_start() {
                    Some(start) => format!("{start} → pick end date"),
                    None => "No range selected".into(),
                },
            };

            let inline_range = vstack([
                hstack([
                    label("Date Range Calendar").subheading().build(),
                    spacer().build(),
                    label(&range_summary).caption().secondary().build(),
                ])
                .align(AlignItems::Center)
                .build(),
                calendar(&range_cal)
                    .key("demo-inline-range")
                    .today(today)
                    .show_clear(true)
                    .on_range_change({
                        let status = status.clone();
                        move |r| {
                            status.set(match r {
                                Some(range) => format!(
                                    "Range selected: {} to {} ({} days)",
                                    range.start(),
                                    range.end(),
                                    range.len_days()
                                ),
                                None => "Range cleared".into(),
                            });
                        }
                    })
                    .build(),
            ])
            .gap(Space::Sm)
            .build();

            let calendars_row = hstack([inline_single, inline_range])
                .gap(Space::Xl)
                .align(AlignItems::Start)
                .justify(JustifyContent::Start)
                .build();

            let footer = hstack([label(&status_text).caption().secondary().build()])
                .align(AlignItems::Center)
                .build();

            View::new()
                .style(
                    Style::new()
                        .width_percent(100.0)
                        .height_percent(100.0)
                        .background(colors.background)
                        .padding(Space::Xl)
                        .column()
                        .gap(Space::Lg),
                )
                .children(vec![
                    header,
                    divider().build(),
                    pickers_row,
                    calendars_row,
                    spacer().build(),
                    divider().build(),
                    footer,
                ])
        })
        .run()
        .expect("run date_picker_demo");
}
