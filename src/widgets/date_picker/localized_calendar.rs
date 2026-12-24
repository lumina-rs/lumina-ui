//! Non-Gregorian `Months` (12 or 13 months) and `Years` (era/extended year
//! paging) drill-down views for [`Calendar`].

use lumina::{
    CursorStyle, EventResult, FontWeight, Key, KeyEvent, Radius, Role, Space, Style, StyleOverride,
    TextAlign, View,
};

use crate::i18n::calendar_ops::{
    localized_months_in_year, localized_year_slots, step_calendar_month, step_calendar_year,
};
use crate::i18n::{CalendarSystem, LocaleTag};
use crate::theme::StyledText;
use crate::widgets::focus::focus_on_itself;

use super::CivilDate;
use super::calendar::{
    CalendarState, CalendarStyle, CalendarView, DateConstraints, YEARS_PER_PAGE,
};

#[allow(clippy::too_many_arguments)]
pub(super) fn build_localized_months_view(
    state: &CalendarState,
    constraints: &DateConstraints,
    disabled: bool,
    cal_key: &str,
    cs: &CalendarStyle,
    anchor: CivilDate,
    locale: &LocaleTag,
    calendar: CalendarSystem,
    is_rtl: bool,
) -> (View, String) {
    let slots = localized_months_in_year(anchor, locale, calendar);
    let grid_width = cs.grid_width();
    let tile_w = ((grid_width - cs.cell_gap * 2.0) / 3.0).floor();
    let tile_h = (cs.cell_size * 1.35).round();

    let active_idx = slots.iter().position(|s| s.is_current).unwrap_or(0);
    let active_cell_key = format!("{cal_key}-cell-month-{}", active_idx + 1);

    let prev_key = if is_rtl { Key::Right } else { Key::Left };
    let next_key = if is_rtl { Key::Left } else { Key::Right };

    let mut rows = Vec::with_capacity(slots.len().div_ceil(3));
    for (row_idx, chunk) in slots.chunks(3).enumerate() {
        let mut row_tiles = Vec::with_capacity(chunk.len());
        for (col_idx, slot) in chunk.iter().enumerate() {
            let ordinal = row_idx * 3 + col_idx + 1;
            let is_current = slot.is_current;
            let tile_disabled =
                disabled || constraints.is_span_out_of_bounds(slot.first_day, slot.last_day);

            let mut style = Style::new()
                .size(tile_w, tile_h)
                .flex_shrink(0.0)
                .center()
                .corner_radius(Radius::Px(cs.cell_radius));
            if is_current {
                style = style.background(if tile_disabled {
                    cs.selected_bg
                        .with_alpha(cs.selected_bg.alpha() * cs.disabled_opacity)
                } else {
                    cs.selected_bg
                });
            }
            style = style.cursor(if tile_disabled {
                CursorStyle::Default
            } else {
                CursorStyle::Pointer
            });

            let base_color = if is_current {
                cs.selected_text
            } else {
                cs.text
            };
            let text_color = if tile_disabled {
                base_color.with_alpha(base_color.alpha() * cs.disabled_opacity)
            } else {
                base_color
            };
            let text_view = View::new()
                .text(&slot.short_label)
                .typography(cs.day_font)
                .text_weight(if is_current {
                    FontWeight::SemiBold
                } else {
                    cs.day_font.weight
                })
                .text_color(text_color)
                .text_align(TextAlign::Center)
                .style(Style::new().pointer_events(false))
                .a11y_hidden(true);

            let mut tile = View::new()
                .key(format!("{cal_key}-cell-month-{ordinal}"))
                .style(style)
                .role(Role::Button)
                .label(&slot.full_label)
                .a11y_selected(is_current)
                .a11y_disabled(tile_disabled)
                .child(text_view);

            if !disabled {
                tile = focus_on_itself(
                    tile.focusable(true)
                        .tab_index(if is_current { 0 } else { -1 }),
                    cs.focus_style,
                    cs.focus_width,
                    cs.focus_color,
                    cs.focus_offset,
                );
                if !tile_disabled && !is_current {
                    tile = tile.hover_style(StyleOverride::new().background(cs.hover_bg));
                }
                if !tile_disabled {
                    let state = state.clone();
                    let first_day = slot.first_day;
                    tile = tile.on_click(move || {
                        state.set_viewing_anchor(first_day, calendar);
                        state.set_view(CalendarView::Days);
                    });
                }
                let state = state.clone();
                let constraints = constraints.clone();
                let slot_first = slot.first_day;
                let slot_last = slot.last_day;
                tile = tile.on_key_down(move |event: &KeyEvent| {
                    let KeyEvent::Down { key, .. } = event else {
                        return EventResult::Propagate;
                    };
                    let cur = state.viewing_anchor_untracked();
                    match *key {
                        k if k == prev_key => {
                            if let Some(target) = step_calendar_month(cur, calendar, -1) {
                                state.set_viewing_anchor(target, calendar);
                            }
                            EventResult::Consume
                        }
                        k if k == next_key => {
                            if let Some(target) = step_calendar_month(cur, calendar, 1) {
                                state.set_viewing_anchor(target, calendar);
                            }
                            EventResult::Consume
                        }
                        Key::Up => {
                            if let Some(target) = step_calendar_month(cur, calendar, -3) {
                                state.set_viewing_anchor(target, calendar);
                            }
                            EventResult::Consume
                        }
                        Key::Down => {
                            if let Some(target) = step_calendar_month(cur, calendar, 3) {
                                state.set_viewing_anchor(target, calendar);
                            }
                            EventResult::Consume
                        }
                        Key::Enter | Key::Space => {
                            if !constraints.is_span_out_of_bounds(slot_first, slot_last) {
                                state.set_viewing_anchor(slot_first, calendar);
                                state.set_view(CalendarView::Days);
                            }
                            EventResult::Consume
                        }
                        Key::Escape => {
                            state.set_view(CalendarView::Days);
                            EventResult::Consume
                        }
                        _ => EventResult::Propagate,
                    }
                });
            }

            row_tiles.push(tile);
        }
        rows.push(
            View::new()
                .style(Style::new().row().gap(Space::Px(cs.cell_gap)))
                .role(Role::Row)
                .children(row_tiles),
        );
    }

    let year_label = crate::i18n::formatter_for_locale(locale).format_year(anchor, calendar);
    let grid = View::new()
        .style(Style::new().column().gap(Space::Px(cs.cell_gap)))
        .role(Role::Table)
        .label(format!("Months of {year_label}"))
        .children(rows);

    (grid, active_cell_key)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_localized_years_view(
    state: &CalendarState,
    constraints: &DateConstraints,
    disabled: bool,
    cal_key: &str,
    cs: &CalendarStyle,
    anchor: CivilDate,
    locale: &LocaleTag,
    calendar: CalendarSystem,
    is_rtl: bool,
) -> (View, String) {
    let (slots, range_label) = localized_year_slots(anchor, locale, calendar, YEARS_PER_PAGE);
    let grid_width = cs.grid_width();
    let tile_w = ((grid_width - cs.cell_gap * 2.0) / 3.0).floor();
    let tile_h = (cs.cell_size * 1.35).round();

    let active_idx = slots.iter().position(|s| s.is_current).unwrap_or(0);
    let active_cell_key = format!("{cal_key}-cell-year-{active_idx}");

    let prev_key = if is_rtl { Key::Right } else { Key::Left };
    let next_key = if is_rtl { Key::Left } else { Key::Right };

    let mut rows = Vec::with_capacity(4);
    for (row_idx, chunk) in slots.chunks(3).enumerate() {
        let mut row_tiles = Vec::with_capacity(chunk.len());
        for (col_idx, slot) in chunk.iter().enumerate() {
            let idx = row_idx * 3 + col_idx;
            let is_current = slot.is_current;
            let tile_disabled =
                disabled || constraints.is_span_out_of_bounds(slot.first_day, slot.last_day);

            let mut style = Style::new()
                .size(tile_w, tile_h)
                .flex_shrink(0.0)
                .center()
                .corner_radius(Radius::Px(cs.cell_radius));
            if is_current {
                style = style.background(if tile_disabled {
                    cs.selected_bg
                        .with_alpha(cs.selected_bg.alpha() * cs.disabled_opacity)
                } else {
                    cs.selected_bg
                });
            }
            style = style.cursor(if tile_disabled {
                CursorStyle::Default
            } else {
                CursorStyle::Pointer
            });

            let base_color = if is_current {
                cs.selected_text
            } else {
                cs.text
            };
            let text_color = if tile_disabled {
                base_color.with_alpha(base_color.alpha() * cs.disabled_opacity)
            } else {
                base_color
            };
            let text_view = View::new()
                .text(&slot.label)
                .typography(cs.day_font)
                .text_weight(if is_current {
                    FontWeight::SemiBold
                } else {
                    cs.day_font.weight
                })
                .font_features(lumina::FontFeatures::new().tabular_figures())
                .text_color(text_color)
                .text_align(TextAlign::Center)
                .style(Style::new().pointer_events(false))
                .a11y_hidden(true);

            let mut tile = View::new()
                .key(format!("{cal_key}-cell-year-{idx}"))
                .style(style)
                .role(Role::Button)
                .label(&slot.label)
                .a11y_selected(is_current)
                .a11y_disabled(tile_disabled)
                .child(text_view);

            if !disabled {
                tile = focus_on_itself(
                    tile.focusable(true)
                        .tab_index(if is_current { 0 } else { -1 }),
                    cs.focus_style,
                    cs.focus_width,
                    cs.focus_color,
                    cs.focus_offset,
                );
                if !tile_disabled && !is_current {
                    tile = tile.hover_style(StyleOverride::new().background(cs.hover_bg));
                }
                if !tile_disabled {
                    let state = state.clone();
                    let target_anchor = slot.anchor_date;
                    tile = tile.on_click(move || {
                        state.set_viewing_anchor(target_anchor, calendar);
                        state.set_view(CalendarView::Months);
                    });
                }
                let state = state.clone();
                let constraints = constraints.clone();
                let slot_anchor = slot.anchor_date;
                let slot_first = slot.first_day;
                let slot_last = slot.last_day;
                tile = tile.on_key_down(move |event: &KeyEvent| {
                    let KeyEvent::Down { key, .. } = event else {
                        return EventResult::Propagate;
                    };
                    let cur = state.viewing_anchor_untracked();
                    let step = |delta: i32| {
                        if let Some(target) = step_calendar_year(cur, calendar, delta) {
                            state.set_viewing_anchor(target, calendar);
                        }
                    };
                    match *key {
                        k if k == prev_key => {
                            step(-1);
                            EventResult::Consume
                        }
                        k if k == next_key => {
                            step(1);
                            EventResult::Consume
                        }
                        Key::Up => {
                            step(-3);
                            EventResult::Consume
                        }
                        Key::Down => {
                            step(3);
                            EventResult::Consume
                        }
                        Key::PageUp => {
                            step(-YEARS_PER_PAGE);
                            EventResult::Consume
                        }
                        Key::PageDown => {
                            step(YEARS_PER_PAGE);
                            EventResult::Consume
                        }
                        Key::Enter | Key::Space => {
                            if !constraints.is_span_out_of_bounds(slot_first, slot_last) {
                                state.set_viewing_anchor(slot_anchor, calendar);
                                state.set_view(CalendarView::Months);
                            }
                            EventResult::Consume
                        }
                        Key::Escape => {
                            state.set_view(CalendarView::Months);
                            EventResult::Consume
                        }
                        _ => EventResult::Propagate,
                    }
                });
            }

            row_tiles.push(tile);
        }
        rows.push(
            View::new()
                .style(Style::new().row().gap(Space::Px(cs.cell_gap)))
                .role(Role::Row)
                .children(row_tiles),
        );
    }

    let grid = View::new()
        .style(Style::new().column().gap(Space::Px(cs.cell_gap)))
        .role(Role::Table)
        .label(format!("Years {range_label}"))
        .children(rows);

    (grid, active_cell_key)
}
