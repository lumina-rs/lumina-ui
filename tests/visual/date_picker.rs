//! Visual and layout assertions for `calendar` and `date_picker`.

use lumina::{Direction, Role, Space, Style, View};
use lumina_ui::theme::{ObsidianTheme, Theme, ThemeContext, with_dark_theme};
use lumina_ui::widgets::{
    CalendarLocale, CalendarState, CivilDate, DatePickerState, Weekday, calendar, date_picker,
};
use lumina_ui::with_direction;

use crate::common::inspect::bounds;
use crate::common::{Rendered, harness};

fn count_non_bg(scene: &Rendered, width: u32, height: u32, bg: [u8; 3]) -> usize {
    let mut count = 0;
    for y in 0..height {
        for x in 0..width {
            let px = scene.pixel(x, y);
            if px[0].abs_diff(bg[0]) > 8 || px[1].abs_diff(bg[1]) > 8 || px[2].abs_diff(bg[2]) > 8 {
                count += 1;
            }
        }
    }
    count
}

#[test]
fn calendar_renders_light_and_dark_with_aligned_columns() {
    const W: u32 = 340;
    const H: u32 = 360;

    let today = CivilDate::new(2026, 12, 19).unwrap();
    let selected = CivilDate::new(2026, 12, 15).unwrap();
    let state = CalendarState::new(Some(selected));

    let light_root = View::new()
        .style(
            Style::new()
                .width(W as f32)
                .padding(Space::Px(20.0))
                .column(),
        )
        .child(
            calendar(&state)
                .key("cal-light")
                .today(today)
                .show_today(true)
                .show_clear(true)
                .build(),
        );

    let mut h = harness(W, H);
    let light_scene = h
        .render("calendar_light", light_root)
        .expect("render light calendar");

    let bg = light_scene.pixel(2, 2);
    let ink = count_non_bg(&light_scene, W, H, [bg[0], bg[1], bg[2]]);
    assert!(
        ink > 2_000,
        "expected substantial calendar pixels in light theme, got {ink}"
    );

    // Verify 7-column alignment: day cell 0 and day cell 7 share exact x and width.
    let (c0_id, _) = light_scene
        .tree
        .view_by_key("cal-light-cell-day-0")
        .expect("day 0");
    let (c7_id, _) = light_scene
        .tree
        .view_by_key("cal-light-cell-day-7")
        .expect("day 7");
    let (c1_id, _) = light_scene
        .tree
        .view_by_key("cal-light-cell-day-1")
        .expect("day 1");
    let b0 = bounds(&light_scene.tree, c0_id);
    let b7 = bounds(&light_scene.tree, c7_id);
    let b1 = bounds(&light_scene.tree, c1_id);
    assert!(
        (b0.x - b7.x).abs() < 0.5,
        "column 0 must align vertically: {b0:?} vs {b7:?}"
    );
    assert!(
        (b0.width - b1.width).abs() < 0.5,
        "day cells must share width"
    );
    assert!(b7.y > b0.y + b0.height - 0.5, "week rows must not overlap");

    // Dark theme render
    let dark_theme = ObsidianTheme::new();
    let dark_bg = dark_theme.colors().background;
    let dark_root = with_dark_theme(|| {
        View::new()
            .style(
                Style::new()
                    .width(W as f32)
                    .height(H as f32)
                    .background(dark_bg)
                    .padding(Space::Px(20.0))
                    .column(),
            )
            .child(
                calendar(&state)
                    .key("cal-dark")
                    .today(today)
                    .show_today(true)
                    .build(),
            )
    });
    let dark_scene = h
        .render("calendar_dark", dark_root)
        .expect("render dark calendar");
    let dbg = dark_scene.pixel(2, 2);
    let dark_ink = count_non_bg(&dark_scene, W, H, [dbg[0], dbg[1], dbg[2]]);
    assert!(
        dark_ink > 2_000,
        "expected substantial calendar pixels in dark theme, got {dark_ink}"
    );
}

#[test]
fn calendar_range_and_rtl_layout() {
    const W: u32 = 340;
    const H: u32 = 340;

    let today = CivilDate::new(2026, 12, 19).unwrap();
    let range_state = CalendarState::range(
        Some(CivilDate::new(2026, 12, 10).unwrap()),
        Some(CivilDate::new(2026, 12, 20).unwrap()),
    );

    let root = View::new()
        .style(
            Style::new()
                .width(W as f32)
                .padding(Space::Px(20.0))
                .column(),
        )
        .child(
            calendar(&range_state)
                .key("cal-range")
                .today(today)
                .locale(CalendarLocale::iso())
                .disabled_date(|d| matches!(d.weekday(), Weekday::Sunday))
                .build(),
        );

    let mut h = harness(W, H);
    let scene = h
        .render("calendar_range", root)
        .expect("render range calendar");

    let bg = scene.pixel(2, 2);
    assert!(
        count_non_bg(&scene, W, H, [bg[0], bg[1], bg[2]]) > 2_000,
        "range calendar must render visible content"
    );

    // RTL calendar lays column 0 to the right of column 6.
    let rtl_state = CalendarState::new(Some(today));
    let rtl_root = with_direction(Direction::Rtl, || {
        View::new()
            .style(
                Style::new()
                    .width(W as f32)
                    .padding(Space::Px(20.0))
                    .column(),
            )
            .child(calendar(&rtl_state).key("cal-rtl").today(today).build())
    });
    let rtl_scene = h
        .render("calendar_rtl", rtl_root)
        .expect("render rtl calendar");
    let (first_id, _) = rtl_scene
        .tree
        .view_by_key("cal-rtl-cell-day-0")
        .expect("rtl day 0");
    let (last_id, _) = rtl_scene
        .tree
        .view_by_key("cal-rtl-cell-day-6")
        .expect("rtl day 6");
    let bf = bounds(&rtl_scene.tree, first_id);
    let bl = bounds(&rtl_scene.tree, last_id);
    assert!(
        bf.x > bl.x,
        "RTL week row must place day 0 ({bf:?}) to the right of day 6 ({bl:?})"
    );
}

#[test]
fn date_picker_open_popover_renders_below_trigger() {
    const W: u32 = 420;
    const H: u32 = 460;

    let today = CivilDate::new(2026, 12, 19).unwrap();
    let state = DatePickerState::new(Some(today));
    state.set_open(true);

    let theme_bg = ThemeContext::current_theme().colors().background;
    let root = View::new()
        .style(
            Style::new()
                .width(W as f32)
                .height(H as f32)
                .background(theme_bg)
                .padding(Space::Px(24.0))
                .column()
                .gap(Space::Md),
        )
        .child(
            date_picker(&state)
                .key("dp-vis")
                .today(today)
                .clearable(true)
                .build(),
        );

    let mut h = harness(W, H);
    let scene = h
        .render("date_picker_open_popover", root)
        .expect("render open date_picker");

    assert_eq!(
        scene.tree.overlays().count(),
        1,
        "open date_picker must mount one popover overlay layer"
    );

    let (trigger_id, _) = scene.tree.view_by_key("dp-vis").expect("dp trigger");
    let tb = bounds(&scene.tree, trigger_id);
    let overlay = scene.tree.overlays().next().expect("popover overlay");
    assert!(
        overlay
            .tree
            .cached_bounds()
            .is_some_and(|ob| ob.width > 200.0 && ob.height > 200.0),
        "popover calendar must have non-collapsed bounds"
    );
    let oy = overlay.tree.transform().map(|t| t.offset.1).unwrap_or(0.0);
    assert!(
        oy >= tb.y + tb.height,
        "popover should anchor below the trigger"
    );

    // Verify closed non-editable trigger has ComboBox role and clean bounds.
    let btn_state = DatePickerState::new(Some(today));
    let btn_root = View::new()
        .style(
            Style::new()
                .width(W as f32)
                .padding(Space::Px(24.0))
                .column(),
        )
        .child(
            date_picker(&btn_state)
                .key("dp-btn-vis")
                .editable(false)
                .build(),
        );
    let btn_scene = h
        .render("date_picker_button_trigger", btn_root)
        .expect("render button trigger");
    let (bid, _) = btn_scene
        .tree
        .view_by_key("dp-btn-vis")
        .expect("btn trigger");
    assert_eq!(
        btn_scene.tree.view_at(bid).unwrap().a11y().role,
        Role::ComboBox
    );
    let bb = bounds(&btn_scene.tree, bid);
    assert!(
        bb.width >= 150.0 && bb.height >= 28.0,
        "button trigger bounds: {bb:?}"
    );
}
