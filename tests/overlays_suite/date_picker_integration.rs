//! Behavioral integration tests for `Calendar` and `DatePicker` driven through
//! real `ViewTree` pointer/keyboard dispatch and `StandardResolver`.

use std::cell::RefCell;
use std::rc::Rc;

use lumina::{
    InteractionContext, Key, KeyEvent, Modifiers, PointerEvent, PointerEventKind,
    ResolvedDirection, Role, Style, TextMeasurer, View, ViewTree,
};
use lumina_ui::overlay::StandardResolver;
use lumina_ui::widgets::{
    CalendarLocale, CalendarState, CalendarView, CivilDate, DatePickerState, DateRange, YearMonth,
    calendar, date_picker,
};
use lumina_ui::{
    process_partial_updates, run_post_build, sync_components, with_resolved_direction,
};

struct StubMeasurer;

impl TextMeasurer for StubMeasurer {
    fn measure_text(
        &mut self,
        text: &str,
        font_size: f32,
        line_height: f32,
        _max_width: Option<f32>,
        _font_weight: Option<u16>,
        _font_family: Option<&str>,
    ) -> (f32, f32) {
        let w = text.chars().count() as f32 * (font_size * 0.6);
        (w.max(8.0), (font_size * line_height).max(12.0))
    }
}

fn click_view_by_key(tree: &mut ViewTree, ctx: &mut InteractionContext, key: &str) {
    let (_, rect) = tree
        .view_by_key(key)
        .unwrap_or_else(|| panic!("missing view key `{key}`"));
    let cx = rect.x + rect.width * 0.5;
    let cy = rect.y + rect.height * 0.5;
    tree.handle_pointer_event(ctx, PointerEvent::new(cx, cy), PointerEventKind::Down);
    tree.handle_pointer_event(ctx, PointerEvent::new(cx, cy), PointerEventKind::Up);
}

fn send_key(tree: &mut ViewTree, ctx: &mut InteractionContext, key: Key, modifiers: Modifiers) {
    tree.handle_key_event(ctx, KeyEvent::Down { key, modifiers });
}

fn send_char(tree: &mut ViewTree, ctx: &mut InteractionContext, ch: char) {
    tree.handle_key_event(
        ctx,
        KeyEvent::Char {
            ch,
            modifiers: Modifiers::default(),
        },
    );
}

fn layout_tree(view: View) -> ViewTree {
    let mut tree = ViewTree::new(view).expect("tree");
    tree.compute_layout(800.0, 600.0).expect("layout");
    tree
}

#[test]
fn calendar_day_click_keyboard_nav_and_view_drilldown() {
    let initial = CivilDate::new(2026, 12, 15).unwrap();
    let state = CalendarState::new(Some(initial));
    let picked = Rc::new(RefCell::new(Vec::<Option<CivilDate>>::new()));

    let build = {
        let state = state.clone();
        let picked = picked.clone();
        move || {
            let picked_cb = picked.clone();
            calendar(&state)
                .key("cal")
                .today(initial)
                .min_date(CivilDate::new(2026, 12, 10).unwrap())
                .max_date(CivilDate::new(2027, 1, 20).unwrap())
                .on_change(move |d| picked_cb.borrow_mut().push(d))
                .build()
        }
    };

    let mut ctx = InteractionContext::new();
    let mut tree = layout_tree(build());

    // December 2026 starts on Tuesday (index 2 in Sunday-first grid).
    // Day 15 is at index 2 + 14 = 16; Day 18 is at index 2 + 17 = 19.
    // Day 5 (before min_date Dec 10) is at index 2 + 4 = 6.
    click_view_by_key(&mut tree, &mut ctx, "cal-cell-day-6");
    assert_eq!(
        state.selected_untracked(),
        Some(initial),
        "disabled day before min_date must not change selection"
    );

    click_view_by_key(&mut tree, &mut ctx, "cal-cell-day-19");
    assert_eq!(state.selected_untracked(), CivilDate::new(2026, 12, 18));
    assert_eq!(
        picked.borrow().last().copied().flatten(),
        CivilDate::new(2026, 12, 18)
    );

    // Rebuild and drive 2D keyboard navigation from focused Dec 18 (index 19).
    tree = layout_tree(build());
    ctx.set_focused(Some("cal-cell-day-19"));

    // Right → Dec 19; Down → Dec 26; Enter selects Dec 26.
    send_key(&mut tree, &mut ctx, Key::Right, Modifiers::default());
    assert_eq!(state.focused_date(), CivilDate::new(2026, 12, 19).unwrap());
    tree = layout_tree(build());
    run_post_build(&mut ctx);
    assert_eq!(ctx.focused(), Some("cal-cell-day-20"));

    send_key(&mut tree, &mut ctx, Key::Down, Modifiers::default());
    assert_eq!(state.focused_date(), CivilDate::new(2026, 12, 26).unwrap());
    tree = layout_tree(build());
    run_post_build(&mut ctx);
    assert_eq!(ctx.focused(), Some("cal-cell-day-27"));

    send_key(&mut tree, &mut ctx, Key::Enter, Modifiers::default());
    assert_eq!(state.selected_untracked(), CivilDate::new(2026, 12, 26));

    // PageDown advances one month (Dec 26 → Jan 26, 2027), updating viewing month.
    tree = layout_tree(build());
    send_key(&mut tree, &mut ctx, Key::PageDown, Modifiers::default());
    assert_eq!(state.viewing(), YearMonth::new(2027, 1).unwrap());
    assert_eq!(state.focused_date(), CivilDate::new(2027, 1, 26).unwrap());

    // Shift+PageUp steps back one year (Jan 26, 2027 → Jan 26, 2026).
    tree = layout_tree(build());
    run_post_build(&mut ctx);
    send_key(
        &mut tree,
        &mut ctx,
        Key::PageUp,
        Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    );
    assert_eq!(state.viewing(), YearMonth::new(2026, 1).unwrap());

    // Click title button to drill Days → Months → Years, then Escape back down.
    tree = layout_tree(build());
    click_view_by_key(&mut tree, &mut ctx, "cal-title");
    assert_eq!(state.view(), CalendarView::Months);

    tree = layout_tree(build());
    click_view_by_key(&mut tree, &mut ctx, "cal-title");
    assert_eq!(state.view(), CalendarView::Years);

    // Escape in Years returns to Months; Escape in Months returns to Days.
    tree = layout_tree(build());
    ctx.set_focused(Some("cal-cell-year-2026"));
    send_key(&mut tree, &mut ctx, Key::Escape, Modifiers::default());
    assert_eq!(state.view(), CalendarView::Months);

    tree = layout_tree(build());
    ctx.set_focused(Some("cal-cell-month-1"));
    send_key(&mut tree, &mut ctx, Key::Escape, Modifiers::default());
    assert_eq!(state.view(), CalendarView::Days);
}

#[test]
fn calendar_rtl_flips_horizontal_arrow_stepping() {
    let start = CivilDate::new(2026, 12, 15).unwrap();
    let state = CalendarState::new(Some(start));

    let view = with_resolved_direction(ResolvedDirection::Rtl, || {
        calendar(&state).key("rtl-cal").today(start).build()
    });
    let mut tree = layout_tree(view);
    let mut ctx = InteractionContext::new();
    ctx.set_focused(Some("rtl-cal-cell-day-16"));

    // In RTL, ArrowLeft moves forward (+1 day) and ArrowRight moves backward (-1 day).
    send_key(&mut tree, &mut ctx, Key::Left, Modifiers::default());
    assert_eq!(state.focused_date(), CivilDate::new(2026, 12, 16).unwrap());

    send_key(&mut tree, &mut ctx, Key::Right, Modifiers::default());
    assert_eq!(state.focused_date(), CivilDate::new(2026, 12, 15).unwrap());
}

#[test]
fn calendar_range_mode_picks_normalized_endpoints_and_clears() {
    let state = CalendarState::range(None, None);
    state.set_viewing(YearMonth::new(2026, 12).unwrap());
    let committed = Rc::new(RefCell::new(Vec::<Option<DateRange>>::new()));

    let build = {
        let state = state.clone();
        let committed = committed.clone();
        move || {
            let cb = committed.clone();
            calendar(&state)
                .key("rcal")
                .today(CivilDate::new(2026, 12, 19).unwrap())
                .show_clear(true)
                .on_range_change(move |r| cb.borrow_mut().push(r))
                .build()
        }
    };

    let mut ctx = InteractionContext::new();
    let mut tree = layout_tree(build());

    // Pick Dec 20 (index 2 + 19 = 21) first, then earlier Dec 10 (index 2 + 9 = 11):
    // Range must normalize to Dec 10 ..= Dec 20.
    click_view_by_key(&mut tree, &mut ctx, "rcal-cell-day-21");
    assert_eq!(state.range_start(), CivilDate::new(2026, 12, 20));
    assert_eq!(state.range_end(), None);
    assert!(committed.borrow().is_empty());

    tree = layout_tree(build());
    click_view_by_key(&mut tree, &mut ctx, "rcal-cell-day-11");
    let expected = DateRange::new(
        CivilDate::new(2026, 12, 10).unwrap(),
        CivilDate::new(2026, 12, 20).unwrap(),
    );
    assert_eq!(state.selected_range_untracked(), Some(expected));
    assert_eq!(committed.borrow().last().copied().flatten(), Some(expected));

    // Clicking Clear resets both endpoints and fires on_range_change(None).
    tree = layout_tree(build());
    click_view_by_key(&mut tree, &mut ctx, "rcal-clear");
    assert_eq!(state.selected_range_untracked(), None);
    assert_eq!(committed.borrow().last().copied(), Some(None));
}

#[test]
fn date_picker_editable_text_commit_validation_and_popover_selection() {
    let initial = CivilDate::new(2026, 12, 19).unwrap();
    let state = DatePickerState::new(Some(initial));
    let changes = Rc::new(RefCell::new(Vec::<Option<CivilDate>>::new()));

    let build = {
        let state = state.clone();
        let changes = changes.clone();
        move || {
            let cb = changes.clone();
            View::new()
                .style(
                    Style::new()
                        .width(600.0)
                        .height(500.0)
                        .padding(lumina::Space::Px(20.0)),
                )
                .child(
                    date_picker(&state)
                        .key("dp")
                        .today(initial)
                        .min_date(CivilDate::new(2026, 12, 1).unwrap())
                        .max_date(CivilDate::new(2026, 12, 31).unwrap())
                        .clearable(true)
                        .on_change(move |d| cb.borrow_mut().push(d))
                        .build(),
                )
        }
    };

    let mut ctx = InteractionContext::new();
    let mut tree = layout_tree(build());
    tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));

    // Focus input, replace with invalid date text, press Enter → parse error.
    ctx.set_focused(Some("dp-input"));
    state.text_state().set("not-a-date");
    tree = layout_tree(build());
    send_key(&mut tree, &mut ctx, Key::Enter, Modifiers::default());
    assert!(
        state.parse_error().is_some(),
        "invalid date must report parse error"
    );
    assert_eq!(state.get_untracked(), Some(initial));

    // Out-of-range date → range error.
    state.text_state().set("2027-01-05");
    tree = layout_tree(build());
    send_key(&mut tree, &mut ctx, Key::Enter, Modifiers::default());
    assert!(
        state
            .parse_error()
            .as_deref()
            .is_some_and(|m| m.contains("range")),
        "out-of-range date must report range error"
    );

    // Valid flexible input ("2026/12/5") normalizes to "2026-12-05" and clears error.
    state.text_state().set("2026/12/5");
    tree = layout_tree(build());
    send_key(&mut tree, &mut ctx, Key::Enter, Modifiers::default());
    assert_eq!(state.parse_error(), None);
    assert_eq!(state.get_untracked(), CivilDate::new(2026, 12, 5));
    assert_eq!(state.text_state().get_untracked(), "2026-12-05");
    assert_eq!(
        changes.borrow().last().copied().flatten(),
        CivilDate::new(2026, 12, 5)
    );

    // Typing clears parse error, and Key::Down opens the calendar popover.
    assert!(!state.is_open());
    tree = layout_tree(build());
    send_key(&mut tree, &mut ctx, Key::Down, Modifiers::default());
    assert!(state.is_open(), "ArrowDown must open the calendar popover");

    // Resolve the popover layer through tree + StandardResolver and click Dec 24 (index 2 + 23 = 25)
    // in window coordinates through the real parent ViewTree overlay dispatch path.
    let mut measurer = StubMeasurer;
    tree = layout_tree(build());
    tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
    tree.compute_layout_with_text(600.0, 500.0, &mut measurer)
        .expect("layout with overlay");
    assert_eq!(
        tree.overlays().count(),
        1,
        "open DatePicker must mount one popover layer"
    );
    let (cx, cy) = {
        let layer = tree.overlays().next().unwrap();
        let (_, rect) = layer
            .tree
            .view_by_key("dp-calendar-cell-day-25")
            .expect("Dec 24 cell in popover");
        let (ox, oy) = layer
            .tree
            .transform()
            .map(|t| t.offset)
            .unwrap_or((0.0, 0.0));
        (
            ox + rect.x + rect.width * 0.5,
            oy + rect.y + rect.height * 0.5,
        )
    };
    tree.handle_pointer_event(&mut ctx, PointerEvent::new(cx, cy), PointerEventKind::Down);
    tree.handle_pointer_event(&mut ctx, PointerEvent::new(cx, cy), PointerEventKind::Up);

    assert_eq!(state.get_untracked(), CivilDate::new(2026, 12, 24));
    assert_eq!(state.text_state().get_untracked(), "2026-12-24");
    assert!(!state.is_open(), "picking a day must close the popover");

    // Verify component partial updates inside an open popover advance viewing month cleanly.
    state.set_open(true);
    tree = layout_tree(build());
    tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
    tree.compute_layout_with_text(600.0, 500.0, &mut measurer)
        .expect("layout with overlay");
    sync_components(&tree);
    assert_eq!(tree.overlays().count(), 1);
    state
        .calendar()
        .set_viewing(YearMonth::new(2027, 1).unwrap());
    let patched = process_partial_updates(&mut tree, |_, _| {});
    assert!(
        patched >= 1,
        "overlay calendar component must patch on viewing change"
    );

    // Multi-frame human click on the trailing calendar icon: PointerDown, an
    // intervening layout frame while held, then PointerUp must open the popover
    // on release and leave it open (not open on Down and dismiss on Up).
    state.close();
    tree = layout_tree(build());
    tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
    tree.compute_layout_with_text(600.0, 500.0, &mut measurer)
        .expect("layout before trailing icon click");
    let (_, icon_rect) = tree
        .view_by_key("dp-input-trailing-icon")
        .expect("trailing calendar icon key");
    let ix = icon_rect.x + icon_rect.width * 0.5;
    let iy = icon_rect.y + icon_rect.height * 0.5;
    tree.handle_pointer_event(&mut ctx, PointerEvent::new(ix, iy), PointerEventKind::Down);
    assert!(
        !state.is_open(),
        "popover must wait for click release, not open on pointer-down"
    );
    tree.compute_layout_with_text(600.0, 500.0, &mut measurer)
        .expect("intervening frame while mouse button held");
    tree.handle_pointer_event(&mut ctx, PointerEvent::new(ix, iy), PointerEventKind::Up);
    assert!(
        state.is_open(),
        "releasing on trailing calendar icon must open popover and keep it open"
    );

    // Clicking the trailing icon again while open dismisses via outside click
    // without re-opening.
    tree.compute_layout_with_text(600.0, 500.0, &mut measurer)
        .expect("layout with open popover");
    assert_eq!(tree.overlays().count(), 1);
    tree.handle_pointer_event(&mut ctx, PointerEvent::new(ix, iy), PointerEventKind::Down);
    tree.compute_layout_with_text(600.0, 500.0, &mut measurer)
        .expect("intervening frame on close click");
    tree.handle_pointer_event(&mut ctx, PointerEvent::new(ix, iy), PointerEventKind::Up);
    assert!(
        !state.is_open(),
        "clicking outside on the icon while open must dismiss without reopening"
    );

    // Verify typing characters after error clears error.
    state.close();
    state.text_state().set("bad");
    tree = layout_tree(build());
    send_key(&mut tree, &mut ctx, Key::Enter, Modifiers::default());
    assert!(state.parse_error().is_some());
    send_char(&mut tree, &mut ctx, '2');
    assert!(state.parse_error().is_none());
}

#[test]
fn date_picker_button_mode_a11y_and_clear_shortcut() {
    let initial = CivilDate::new(2026, 12, 19).unwrap();
    let state = DatePickerState::new(Some(initial));

    let view = date_picker(&state)
        .key("dp-btn")
        .editable(false)
        .clearable(true)
        .label("Due date")
        .locale(CalendarLocale::iso())
        .build();

    let mut tree = layout_tree(view);
    let (id, _) = tree.view_by_key("dp-btn").expect("trigger key");
    let v = tree.view_at(id).expect("trigger view");
    assert_eq!(v.a11y().role, Role::ComboBox);
    assert_eq!(v.a11y().label.as_deref(), Some("Due date"));
    assert_eq!(v.a11y().value.as_deref(), Some("2026-12-19"));
    assert_eq!(v.a11y().has_popup, Some(lumina::a11y::HasPopup::Grid));

    let mut ctx = InteractionContext::new();
    ctx.set_focused(Some("dp-btn"));
    send_key(&mut tree, &mut ctx, Key::Backspace, Modifiers::default());
    assert_eq!(
        state.get_untracked(),
        None,
        "Backspace clears clearable button trigger"
    );

    send_key(&mut tree, &mut ctx, Key::Space, Modifiers::default());
    assert!(state.is_open(), "Space opens popover in button mode");
}

#[cfg(feature = "serde")]
#[test]
fn calendar_theme_round_trips_through_theme_config() {
    use lumina_ui::theme::{CalendarRangeStyle, CalendarTheme, Theme, ThemeConfig};

    let cfg = ThemeConfig {
        calendar: CalendarTheme {
            cell_size: 36.0,
            cell_gap: 4.0,
            border_width: 2.0,
            range_style: CalendarRangeStyle::Separated,
            ..CalendarTheme::default()
        },
        ..ThemeConfig::default()
    };
    let json = serde_json::to_string(&cfg).expect("serialize ThemeConfig");
    let back: ThemeConfig = serde_json::from_str(&json).expect("deserialize ThemeConfig");
    assert_eq!(back.calendar.cell_size, 36.0);
    assert_eq!(back.calendar.cell_gap, 4.0);
    assert_eq!(back.calendar.border_width, 2.0);
    assert_eq!(back.calendar.range_style, CalendarRangeStyle::Separated);
    let custom = back.into_theme();
    assert_eq!(custom.calendar().cell_size, 36.0);
    assert_eq!(custom.calendar().range_style, CalendarRangeStyle::Separated);
}

#[test]
fn calendar_connected_vs_separated_range_geometry() {
    use lumina_ui::theme::{CalendarRangeStyle, CalendarTheme, DefaultTheme};

    // December 2026 (Sunday-first): index 2 = Dec 1 (Tue).
    // Week 2 (row 1): Sun Dec 6 (idx 7) .. Sat Dec 12 (idx 13).
    // Range Dec 8 (idx 9) .. Dec 11 (idx 12).
    let state = CalendarState::range(
        Some(CivilDate::new(2026, 12, 8).unwrap()),
        Some(CivilDate::new(2026, 12, 11).unwrap()),
    );

    // 1. Default Connected mode: adjacent range bands meet with 0.0px horizontal gap
    //    while unselected cell spacing and vertical week gaps stay at cell_gap.
    let connected_theme = DefaultTheme {
        calendar: CalendarTheme {
            cell_size: 32.0,
            cell_gap: 4.0,
            range_style: CalendarRangeStyle::Connected,
            ..CalendarTheme::default()
        },
        ..DefaultTheme::default()
    };
    let view = calendar(&state)
        .key("cal-conn")
        .theme(&connected_theme)
        .build();
    let mut tree = ViewTree::new(view).expect("tree");
    tree.compute_layout(400.0, 400.0).expect("layout");

    let b9 = tree
        .get_bounds(
            tree.find_view_by_key("cal-conn-range-band-9")
                .expect("band 9"),
        )
        .expect("b9");
    let b10 = tree
        .get_bounds(
            tree.find_view_by_key("cal-conn-range-band-10")
                .expect("band 10"),
        )
        .expect("b10");
    let b11 = tree
        .get_bounds(
            tree.find_view_by_key("cal-conn-range-band-11")
                .expect("band 11"),
        )
        .expect("b11");
    let b12 = tree
        .get_bounds(
            tree.find_view_by_key("cal-conn-range-band-12")
                .expect("band 12"),
        )
        .expect("b12");

    assert!(
        ((b9.x + b9.width) - b10.x).abs() < 0.5,
        "start band must meet interior band with 0px gap: {b9:?} vs {b10:?}"
    );
    assert!(
        ((b10.x + b10.width) - b11.x).abs() < 0.5,
        "consecutive interior bands must meet with 0px gap: {b10:?} vs {b11:?}"
    );
    assert!(
        ((b11.x + b11.width) - b12.x).abs() < 0.5,
        "interior band must meet end band with 0px gap: {b11:?} vs {b12:?}"
    );

    // Unselected day buttons still preserve cell_gap (4.0px) horizontally and vertically.
    let c7 = tree
        .get_bounds(
            tree.find_view_by_key("cal-conn-cell-day-7")
                .expect("cell 7"),
        )
        .expect("c7");
    let c8 = tree
        .get_bounds(
            tree.find_view_by_key("cal-conn-cell-day-8")
                .expect("cell 8"),
        )
        .expect("c8");
    let c14 = tree
        .get_bounds(
            tree.find_view_by_key("cal-conn-cell-day-14")
                .expect("cell 14"),
        )
        .expect("c14");
    assert!(
        ((c8.x - (c7.x + c7.width)) - 4.0).abs() < 0.5,
        "unselected day buttons must keep cell_gap horizontally: {c7:?} vs {c8:?}"
    );
    assert!(
        ((c14.y - (c7.y + c7.height)) - 4.0).abs() < 0.5,
        "week rows must keep cell_gap vertically: {c7:?} vs {c14:?}"
    );

    // 2. Separated mode: no connected range bands, cells separated by cell_gap.
    let separated_theme = DefaultTheme {
        calendar: CalendarTheme {
            cell_size: 32.0,
            cell_gap: 4.0,
            range_style: CalendarRangeStyle::Separated,
            ..CalendarTheme::default()
        },
        ..DefaultTheme::default()
    };
    let sep_view = calendar(&state)
        .key("cal-sep")
        .theme(&separated_theme)
        .build();
    let mut sep_tree = ViewTree::new(sep_view).expect("sep tree");
    sep_tree.compute_layout(400.0, 400.0).expect("sep layout");

    assert!(
        sep_tree.find_view_by_key("cal-sep-range-band-10").is_none(),
        "Separated mode must not render connected range bands"
    );
    let s10 = sep_tree
        .get_bounds(
            sep_tree
                .find_view_by_key("cal-sep-cell-day-10")
                .expect("s10"),
        )
        .expect("s10");
    let s11 = sep_tree
        .get_bounds(
            sep_tree
                .find_view_by_key("cal-sep-cell-day-11")
                .expect("s11"),
        )
        .expect("s11");
    assert!(
        ((s11.x - (s10.x + s10.width)) - 4.0).abs() < 0.5,
        "Separated mode cells must be separated by cell_gap: {s10:?} vs {s11:?}"
    );
}
