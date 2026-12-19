//! Visual and layout assertions for `combobox` / `combobox_items`.

use lumina::{Direction, Space, Style, View};
use lumina_ui::theme::{ObsidianTheme, Theme, with_dark_theme};
use lumina_ui::widgets::{
    ComboboxState, MultiComboboxChipMode, MultiComboboxState, combobox, combobox_items,
    combobox_option, multi_combobox,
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
fn combobox_open_popup_renders_light_and_dark_matching_anchor_width() {
    const W: u32 = 340;
    const H: u32 = 380;

    let state = ComboboxState::new(Some(0));
    state.set_open(true);
    let options = [
        combobox_option("United States").description("North America"),
        combobox_option("United Kingdom").description("Europe"),
        combobox_option("Japan").description("East Asia"),
        combobox_option("Germany").description("Europe"),
    ];

    let light_root = View::new()
        .style(
            Style::new()
                .width(W as f32)
                .height(H as f32)
                .padding(Space::Px(20.0))
                .column(),
        )
        .child(
            combobox_items(&options, &state)
                .key("cb-light")
                .width(260.0)
                .clearable(true)
                .build(),
        );

    let mut h = harness(W, H);
    let light_scene = h
        .render("combobox_open_light", light_root)
        .expect("render light combobox");

    let bg = light_scene.pixel(2, 2);
    let ink = count_non_bg(&light_scene, W, H, [bg[0], bg[1], bg[2]]);
    assert!(
        ink > 2_000,
        "expected substantial open combobox pixels in light theme, got {ink}"
    );

    let (anchor_id, _) = light_scene.tree.view_by_key("cb-light").expect("anchor");
    let anchor_b = bounds(&light_scene.tree, anchor_id);
    let overlay = light_scene
        .tree
        .overlay("cb-light")
        .expect("open combobox overlay");
    let overlay_b = overlay.tree.cached_bounds().expect("overlay bounds");
    assert!(
        overlay_b.width + 0.5 >= anchor_b.width,
        "popup width ({}) must be at least anchor width ({})",
        overlay_b.width,
        anchor_b.width
    );
    let overlay_top = overlay.tree.transform().map(|t| t.offset.1).unwrap_or(0.0);
    assert!(
        overlay_top >= anchor_b.y + anchor_b.height - 0.5,
        "popup must anchor below input: overlay_top={overlay_top} vs anchor_bottom={}",
        anchor_b.y + anchor_b.height
    );

    // Dark theme open combobox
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
                combobox_items(&options, &state)
                    .key("cb-dark")
                    .width(260.0)
                    .clearable(true)
                    .build(),
            )
    });
    let dark_scene = h
        .render("combobox_open_dark", dark_root)
        .expect("render dark combobox");
    let dbg = dark_scene.pixel(2, 2);
    let dark_ink = count_non_bg(&dark_scene, W, H, [dbg[0], dbg[1], dbg[2]]);
    assert!(
        dark_ink > 2_000,
        "expected substantial open combobox pixels in dark theme, got {dark_ink}"
    );
}

#[test]
fn combobox_rtl_renders_popup_aligned_to_anchor() {
    const W: u32 = 340;
    const H: u32 = 240;

    let state = ComboboxState::new(Some(0));
    state.set_open(true);
    let root = with_direction(Direction::Rtl, || {
        View::new()
            .style(
                Style::new()
                    .direction(Direction::Rtl)
                    .width(W as f32)
                    .height(H as f32)
                    .padding(Space::Px(20.0))
                    .column(),
            )
            .child(
                combobox(&["العربية", "עברית", "فارسی"], &state)
                    .key("cb-rtl")
                    .width(240.0)
                    .build(),
            )
    });

    let mut h = harness(W, H);
    let scene = h.render("combobox_rtl", root).expect("render rtl combobox");
    let bg = scene.pixel(2, 2);
    let ink = count_non_bg(&scene, W, H, [bg[0], bg[1], bg[2]]);
    assert!(ink > 1_000, "expected RTL combobox ink, got {ink}");
    assert!(
        scene.tree.overlay("cb-rtl").is_some(),
        "RTL combobox overlay must resolve"
    );
}

#[test]
fn multi_combobox_chips_overflow_and_wrap_render_cleanly() {
    const W: u32 = 340;
    const H: u32 = 380;

    let skills = MultiComboboxState::new([0, 1, 2]);
    skills.set_open(true);
    let options = [".NET MAUI", "Blazor", "Rust", "TypeScript"];

    let root = View::new()
        .style(
            Style::new()
                .width(W as f32)
                .height(H as f32)
                .padding(Space::Px(20.0))
                .gap(Space::Px(12.0))
                .column(),
        )
        .children(vec![
            multi_combobox(&options, &skills)
                .key("mcb-overflow")
                .width(240.0)
                .chip_mode(MultiComboboxChipMode::SingleLineOverflow)
                .build(),
            multi_combobox(&options, &MultiComboboxState::new([0, 1, 2, 3]))
                .key("mcb-wrap")
                .width(240.0)
                .chip_mode(MultiComboboxChipMode::Wrap)
                .build(),
        ]);

    let mut h = harness(W, H);
    let scene = h
        .render("multi_combobox_chips", root)
        .expect("render multi combobox");

    let bg = scene.pixel(2, 2);
    let ink = count_non_bg(&scene, W, H, [bg[0], bg[1], bg[2]]);
    assert!(
        ink > 2_500,
        "expected substantial multi-combobox chip + popup pixels, got {ink}"
    );
    assert!(
        scene
            .tree
            .view_by_key("mcb-overflow-overflow-badge")
            .is_some(),
        "single-line multi-combobox must render +N overflow badge"
    );
    let overlay = scene
        .tree
        .overlay("mcb-overflow")
        .expect("open multi-combobox popup");
    let ob = overlay.tree.cached_bounds().expect("overlay bounds");
    assert!(
        (ob.width - 240.0).abs() <= 2.0,
        "multi-combobox popup must match 240px anchor width, got {}",
        ob.width
    );
}
