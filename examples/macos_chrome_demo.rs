//! Native macOS window chrome demo exercising unified transparent titlebars,
//! relocated traffic lights, behind-window vibrancy underlays, and floating
//! utility windows.
//!
//! ```bash
//! cargo ex macos_chrome_demo
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::rc::Rc;

use lumina::{AlignItems, FontWeight};
use lumina_ui::prelude::*;
use lumina_ui::theme::{ObsidianTheme, Theme, ThemeContext};
use lumina_ui::{FrostedTheme, WidgetIcons, WindowId, WindowSpec};

const MATERIAL_LABELS: &[&str] = &["Under Window", "Sidebar", "HUD Window", "Popover", "Off"];

const STATE_LABELS: &[&str] = &["Auto", "Active", "Inactive"];
const INSET_LABELS: &[&str] = &["44 pt Toolbar", "Spacious"];

fn material_for_index(idx: usize) -> Option<MacosVibrancyMaterial> {
    match idx {
        0 => Some(MacosVibrancyMaterial::UnderWindowBackground),
        1 => Some(MacosVibrancyMaterial::Sidebar),
        2 => Some(MacosVibrancyMaterial::HudWindow),
        3 => Some(MacosVibrancyMaterial::Popover),
        _ => None,
    }
}

fn state_for_index(idx: usize) -> MacosVibrancyState {
    match idx {
        1 => MacosVibrancyState::Active,
        2 => MacosVibrancyState::Inactive,
        _ => MacosVibrancyState::FollowsWindowActiveState,
    }
}

fn inset_for_index(idx: usize) -> [f64; 2] {
    match idx {
        1 => [18.0, 16.0],
        _ => [14.0, 14.0],
    }
}

fn build_chrome(material_idx: usize, state_idx: usize, inset_idx: usize) -> MacosWindowChrome {
    let [ix, iy] = inset_for_index(inset_idx);
    let mut chrome = MacosWindowChrome::new()
        .with_titlebar(MacosTitlebarStyle::unified().with_traffic_light_inset(ix, iy));
    if let Some(material) = material_for_index(material_idx) {
        chrome = chrome
            .with_vibrancy(MacosVibrancy::new(material).with_state(state_for_index(state_idx)));
    }
    chrome
}

fn build_floating_hud(
    cx: &AppContext,
    hud_id: &Signal<Option<WindowId>>,
    click_count: &Signal<u32>,
    material_idx: &Signal<usize>,
) -> View {
    let theme = ThemeContext::current_theme();
    let tc = theme.colors();
    let count = click_count.get();
    let mat_name = MATERIAL_LABELS
        .get(material_idx.get())
        .copied()
        .unwrap_or("Off");

    let header = hstack([
        // Clears the floating window's relocated traffic lights at [12, 12].
        View::new().style(Style::new().width(80.0).flex_shrink(0.0)),
        label("Floating Inspector")
            .weight(FontWeight::SemiBold)
            .color(tc.text)
            .build()
            .with_style(|s| s.pointer_events_none()),
        spacer().into(),
        badge("Floating")
            .variant(BadgeVariant::Info)
            .build()
            .with_style(|s| s.pointer_events_none()),
    ])
    .gap(Space::Sm)
    .align(AlignItems::Center)
    .build()
    .with_style(move |s| {
        s.width_percent(100.0)
            .height(40.0)
            .padding_right(Space::Md)
            .flex_shrink(0.0)
            .background(tc.surface.with_alpha(0.28))
            .border_bottom(1.0, tc.border.with_alpha(0.5))
            .cursor(CursorStyle::Grab)
    })
    .on_pointer_down(|e| {
        if e.button == 0 {
            lumina_ui::drag_window();
            EventResult::Consume
        } else {
            EventResult::Propagate
        }
    });

    let body = vstack([
        label(
            "This utility window stays above normal windows and uses behind-window HUD vibrancy.",
        )
        .secondary()
        .build(),
        hstack([
            label("Main material").caption().secondary().build(),
            spacer().into(),
            label(mat_name).caption().weight(FontWeight::Medium).build(),
        ])
        .build()
        .with_style(|s| s.width_percent(100.0)),
        hstack([
            label("Shared interactions").caption().secondary().build(),
            spacer().into(),
            label(format!("{count}"))
                .caption()
                .weight(FontWeight::SemiBold)
                .build(),
        ])
        .build()
        .with_style(|s| s.width_percent(100.0)),
        spacer().into(),
        hstack([
            button("Increment")
                .variant(ButtonVariant::Primary)
                .on_click(clone!([click_count], move || {
                    click_count.update(|n| *n += 1);
                }))
                .build(),
            spacer().into(),
            button("Dismiss")
                .variant(ButtonVariant::Ghost)
                .on_click(clone!([cx, hud_id], move || {
                    let id = cx.window_id();
                    hud_id.set(None);
                    cx.close_window(id);
                }))
                .build(),
        ])
        .gap(Space::Sm)
        .align(AlignItems::Center)
        .build()
        .with_style(|s| s.width_percent(100.0)),
    ])
    .gap(Space::Md)
    .padding(Space::Lg)
    .build()
    .flex_fill()
    .with_style(move |s| s.background(tc.background.with_alpha(0.32)));

    with_control_size(ControlSize::Small, || {
        View::new()
            .style(Style::new().column().fill().background(Color::TRANSPARENT))
            .children(vec![header, body])
    })
}

fn main() {
    let material_idx = Signal::new(1_usize); // Sidebar vibrancy by default
    let state_idx = Signal::new(1_usize); // Active vibrancy so desktop blur is always clear
    let inset_idx = Signal::new(0_usize); // [14.0, 14.0] centered in 44 pt unified toolbar
    let nav_idx = Signal::new(0_usize);
    let dark_mode = Signal::new(0_usize); // 0 = Dark, 1 = Light
    let click_count = Signal::new(0_u32);
    let hud_id: Signal<Option<WindowId>> = Signal::new(None);

    ThemeContext::set_current(ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new()));

    let initial_chrome = build_chrome(1, 1, 0);

    lumina_ui::app("Lumina macOS Chrome")
        .size(980, 640)
        .min_size(740, 480)
        .macos_chrome(initial_chrome)
        .build(move |cx| {
            let mat = material_idx.get();
            let _st = state_idx.get();
            let ins = inset_idx.get();
            let active_nav = nav_idx.get();
            let is_dark = dark_mode.get() == 0;
            let clicks = click_count.get();
            let vp = viewport().get();
            let open_hud = hud_id.get().filter(|id| cx.is_window_open(*id));

            let active_theme: Rc<dyn Theme> = if is_dark {
                Rc::new(ObsidianTheme::new())
            } else {
                Rc::new(FrostedTheme::new())
            };
            let tc = active_theme.colors().clone();

            let vibrancy_enabled = material_for_index(mat).is_some();
            let sidebar_bg = if vibrancy_enabled {
                tc.surface.with_alpha(if is_dark { 0.34 } else { 0.44 })
            } else {
                tc.surface
            };
            let toolbar_bg = if vibrancy_enabled {
                tc.surface.with_alpha(if is_dark { 0.40 } else { 0.52 })
            } else {
                tc.surface_elevated
            };
            let content_bg = if vibrancy_enabled {
                tc.background.with_alpha(if is_dark { 0.88 } else { 0.92 })
            } else {
                tc.background
            };
            let [ix, iy] = inset_for_index(ins);
            let toolbar_height = if ins == 1 { 48.0 } else { 44.0 };
            let traffic_light_clearance = (ix as f32) + 70.0;

            let apply_live_chrome = clone!([cx], move |m: usize, s: usize, i: usize| {
                cx.set_macos_chrome(build_chrome(m, s, i));
            });

            with_theme(active_theme, || {
                with_control_size(ControlSize::Small, || {
                    // ── Unified transparent toolbar with traffic-light clearance ──
                    let drag_handle = View::new()
                        .style(
                            Style::new()
                                .flex_grow(1.0)
                                .height_percent(100.0)
                                .cursor(CursorStyle::Grab),
                        )
                        .on_pointer_down(|e| {
                            if e.button == 0 {
                                lumina_ui::drag_window();
                                EventResult::Consume
                            } else {
                                EventResult::Propagate
                            }
                        });

                    let hud_btn_label = if open_hud.is_some() {
                        "Focus Floating HUD"
                    } else {
                        "Pop Out Floating HUD"
                    };

                    let hud_button = button(hud_btn_label)
                        .variant(ButtonVariant::Primary)
                        .on_click(clone!(
                            [cx, hud_id, click_count, material_idx],
                            move || {
                                if let Some(existing) =
                                    hud_id.get().filter(|id| cx.is_window_open(*id))
                                {
                                    cx.focus_window(existing);
                                    return;
                                }
                                let hud_chrome = MacosWindowChrome::new()
                                    .with_titlebar(
                                        MacosTitlebarStyle::unified()
                                            .with_traffic_light_inset(12.0, 12.0),
                                    )
                                    .with_vibrancy(
                                        MacosVibrancy::new(MacosVibrancyMaterial::HudWindow)
                                            .with_state(MacosVibrancyState::Active),
                                    )
                                    .with_utility(MacosUtilityWindow::floating());
                                let spec = WindowSpec::new("Floating Inspector")
                                    .size(340, 240)
                                    .min_size(280, 200)
                                    .macos_chrome(hud_chrome);
                                let id = cx.open_window(
                                    spec,
                                    clone!([hud_id, click_count, material_idx], move |hud_cx| {
                                        build_floating_hud(
                                            hud_cx,
                                            &hud_id,
                                            &click_count,
                                            &material_idx,
                                        )
                                    }),
                                );
                                hud_id.set(Some(id));
                            }
                        ))
                        .build();

                    let theme_toggle = segmented_control(&["Dark", "Light"], &dark_mode)
                        .build()
                        .with_style(|s| s.align_self(AlignItems::Center));

                    let toolbar_row = hstack([
                        View::new()
                            .style(Style::new().width(traffic_light_clearance).flex_shrink(0.0)),
                        icon(WidgetIcons::pick_or(|i| i.palette, 'P'))
                            .size(16.0)
                            .color(tc.primary)
                            .build()
                            .with_style(|s| s.pointer_events_none()),
                        label("macOS Window Chrome")
                            .weight(FontWeight::SemiBold)
                            .color(tc.text)
                            .build()
                            .with_style(|s| s.pointer_events_none()),
                        drag_handle,
                        theme_toggle,
                        hud_button,
                    ])
                    .gap(Space::Sm)
                    .align(AlignItems::Center)
                    .build()
                    .with_style(move |s| {
                        s.width_percent(100.0)
                            .height(toolbar_height)
                            .padding_right(Space::Md)
                            .flex_shrink(0.0)
                            .background(toolbar_bg)
                            .border_bottom(1.0, tc.border.with_alpha(0.65))
                    });

                    // ── Translucent vibrancy sidebar ──
                    let nav_titles = [
                        ("Workspace", "Unified titlebar & live controls"),
                        ("Materials", "Behind-window desktop blur"),
                        ("Window Chrome", "Traffic lights & floating HUD"),
                    ];
                    let nav_buttons: Vec<View> = nav_titles
                        .iter()
                        .enumerate()
                        .map(|(idx, (title, _))| {
                            button(*title)
                                .variant(ButtonVariant::Ghost)
                                .active(active_nav == idx)
                                .on_click(clone!([nav_idx], move || nav_idx.set(idx)))
                                .build()
                                .with_style(|s| s.width_percent(100.0))
                        })
                        .collect();

                    let material_rows: Vec<View> = MATERIAL_LABELS
                        .iter()
                        .enumerate()
                        .map(|(idx, name)| {
                            button(*name)
                                .variant(ButtonVariant::Ghost)
                                .active(mat == idx)
                                .on_click(clone!(
                                    [material_idx, state_idx, inset_idx, apply_live_chrome],
                                    move || {
                                        material_idx.set(idx);
                                        apply_live_chrome(idx, state_idx.get(), inset_idx.get());
                                    }
                                ))
                                .build()
                                .with_style(|s| s.width_percent(100.0))
                        })
                        .collect();

                    let sidebar = vstack([
                        label("SECTIONS").caption().tertiary().build(),
                        vstack(nav_buttons).gap(Space::Xs).build(),
                        divider().build(),
                        label("BEHIND-WINDOW VIBRANCY").caption().tertiary().build(),
                        vstack(material_rows).gap(Space::Xs).build(),
                        spacer().into(),
                        label(format!("Viewport {:.0} × {:.0} pt", vp.width, vp.height))
                            .caption()
                            .tertiary()
                            .build(),
                    ])
                    .gap(Space::Sm)
                    .padding(Space::Md)
                    .build()
                    .with_style(move |s| {
                        s.width(228.0)
                            .height_percent(100.0)
                            .flex_shrink(0.0)
                            .background(sidebar_bg)
                            .border_right(1.0, tc.border.with_alpha(0.65))
                    });

                    // ── Opaque-leaning main content canvas ──
                    let (section_title, section_subtitle) =
                        nav_titles.get(active_nav).copied().unwrap_or(nav_titles[0]);
                    let active_material_name =
                        MATERIAL_LABELS.get(mat).copied().unwrap_or("Off");

                    let material_bar = segmented_control(MATERIAL_LABELS, &material_idx)
                        .on_change(clone!(
                            [state_idx, inset_idx, apply_live_chrome],
                            move |next_mat| {
                                apply_live_chrome(next_mat, state_idx.get(), inset_idx.get());
                            }
                        ))
                        .build();

                    let state_bar = segmented_control(STATE_LABELS, &state_idx)
                        .on_change(clone!(
                            [material_idx, inset_idx, apply_live_chrome],
                            move |next_state| {
                                apply_live_chrome(material_idx.get(), next_state, inset_idx.get());
                            }
                        ))
                        .build();

                    let inset_bar = segmented_control(INSET_LABELS, &inset_idx)
                        .on_change(clone!(
                            [material_idx, state_idx, apply_live_chrome],
                            move |next_inset| {
                                apply_live_chrome(material_idx.get(), state_idx.get(), next_inset);
                            }
                        ))
                        .build();

                    let metrics_row = hstack([
                        panel()
                            .gap(Space::Xs)
                            .build(vec![
                                label("Vibrancy Material").caption().secondary().build(),
                                label(active_material_name)
                                    .heading()
                                    .color(tc.text)
                                    .build(),
                            ])
                            .with_style(|s| s.flex_grow(1.0)),
                        panel()
                            .gap(Space::Xs)
                            .build(vec![
                                label("Traffic-Light Inset").caption().secondary().build(),
                                label(format!("[{ix:.0}, {iy:.0}] pt"))
                                    .heading()
                                    .color(tc.text)
                                    .build(),
                            ])
                            .with_style(|s| s.flex_grow(1.0)),
                        panel()
                            .gap(Space::Xs)
                            .build(vec![
                                label("Input Verified").caption().secondary().build(),
                                label(if clicks == 1 {
                                    "1 click".to_string()
                                } else {
                                    format!("{clicks} clicks")
                                })
                                .heading()
                                .color(tc.primary)
                                .build(),
                            ])
                            .with_style(|s| s.flex_grow(1.0)),
                    ])
                    .gap(Space::Md)
                    .build()
                    .with_style(|s| s.width_percent(100.0));

                    let controls_card = panel()
                        .gap(Space::Md)
                        .build(vec![
                            vstack([
                                label("Vibrancy Material")
                                    .weight(FontWeight::Medium)
                                    .build(),
                                material_bar,
                            ])
                            .gap(Space::Xs)
                            .build(),
                            hstack([
                                vstack([
                                    label("Vibrancy State")
                                        .weight(FontWeight::Medium)
                                        .build(),
                                    state_bar,
                                ])
                                .gap(Space::Xs)
                                .build(),
                                vstack([
                                    label("Traffic-Light Position")
                                        .weight(FontWeight::Medium)
                                        .build(),
                                    inset_bar,
                                ])
                                .gap(Space::Xs)
                                .build(),
                            ])
                            .gap(Space::Lg)
                            .build(),
                            divider().build(),
                            hstack([
                                button("Test Click Input")
                                    .variant(ButtonVariant::Secondary)
                                    .on_click(clone!([click_count], move || {
                                        click_count.update(|n| *n += 1);
                                    }))
                                    .build(),
                                label("Verify mouse clicks, hover, and resize stay responsive above the vibrancy underlay.")
                                    .caption()
                                    .secondary()
                                    .build(),
                            ])
                            .gap(Space::Md)
                            .align(AlignItems::Center)
                            .build(),
                        ])
                        .with_style(|s| s.width_percent(100.0));

                    let detail_pane = vstack([
                        vstack([
                            label(section_title).title().build(),
                            label(section_subtitle).secondary().build(),
                        ])
                        .gap(Space::Xs)
                        .build(),
                        metrics_row,
                        controls_card,
                    ])
                    .gap(Space::Lg)
                    .padding(Space::Xl)
                    .build()
                    .flex_fill()
                    .with_style(move |s| s.background(content_bg));

                    let body = columns([sidebar, detail_pane])
                        .build()
                        .flex_fill()
                        .with_style(|s| s.min_height(0.0));

                    View::new()
                        .style(Style::new().column().fill().background(Color::TRANSPARENT))
                        .children(vec![toolbar_row, body])
                })
            })
        })
        .run()
        .expect("failed to run macOS chrome demo");
}
