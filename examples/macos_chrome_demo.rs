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

    let hud_pad_left = titlebar_clearance().max(12.0);
    let header = hstack([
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
            .padding_left(Space::Px(hud_pad_left))
            .padding_right(Space::Md)
            .flex_shrink(0.0)
            .background(if cfg!(target_os = "macos") {
                tc.surface.with_alpha(0.28)
            } else {
                tc.surface
            })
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
    .with_style(move |s| {
        s.background(if cfg!(target_os = "macos") {
            tc.background.with_alpha(0.32)
        } else {
            tc.background
        })
    });

    with_control_size(ControlSize::Small, || {
        View::new()
            .style(Style::new().column().fill().background(Color::TRANSPARENT))
            .children(vec![header, body])
    })
}

fn main() {
    let start_on_services = std::env::args().any(|arg| arg == "--os-services");
    let material_idx = Signal::new(1_usize); // Sidebar vibrancy by default
    let state_idx = Signal::new(1_usize); // Active vibrancy so desktop blur is always clear
    let inset_idx = Signal::new(0_usize); // [14.0, 14.0] centered in 44 pt unified toolbar
    let nav_idx = Signal::new(if start_on_services { 3_usize } else { 0_usize });
    let dark_mode = Signal::new(0_usize); // 0 = Dark, 1 = Light
    let click_count = Signal::new(0_u32);
    let hud_id: Signal<Option<WindowId>> = Signal::new(None);
    let spell_state = TextFieldState::new(
        "Lumina renders crisp teh text with nativ macOS spelcheck.\nRight-click any underlined word for suggestions, Ignore Word, or Learn Word.",
    );
    let clipboard_status =
        Signal::new("Ready to copy or inspect system clipboard formats.".to_string());
    let drag_count = Signal::new(0_u32);
    let notif_status = Signal::new("Click to test native macOS notification delivery.".to_string());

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

            let vibrancy_enabled = cfg!(target_os = "macos") && material_for_index(mat).is_some();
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
            let toolbar_pad_left = titlebar_clearance().max(12.0);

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
                            .padding_left(Space::Px(toolbar_pad_left))
                            .padding_right(Space::Md)
                            .flex_shrink(0.0)
                            .background(toolbar_bg)
                            .border_bottom(1.0, tc.border.with_alpha(0.65))
                    });

                    // ── Translucent vibrancy sidebar ──
                    let nav_titles = [
                        ("Workspace", "Unified titlebar and live controls"),
                        ("Materials", "Behind-window desktop blur"),
                        ("Window Chrome", "Traffic lights and floating inspector"),
                        (
                            "OS Services",
                            "Spell checking, rich clipboard, outbound drag, and notifications",
                        ),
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

                    let detail_content: Vec<View> = if active_nav == 3 {
                        let current_spell_text = spell_state.get();
                        let issue_count = SpellChecker::check_text(&current_spell_text, None).len();
                        let issue_badge = if issue_count == 0 {
                            badge("No spelling issues")
                                .variant(BadgeVariant::Success)
                                .build()
                        } else if issue_count == 1 {
                            badge("1 spelling issue")
                                .variant(BadgeVariant::Error)
                                .build()
                        } else {
                            badge(format!("{issue_count} spelling issues"))
                                .variant(BadgeVariant::Error)
                                .build()
                        };

                        let spell_card = panel()
                            .gap(Space::Sm)
                            .build(vec![
                                hstack([
                                    label("Live Spell Checking")
                                        .weight(FontWeight::SemiBold)
                                        .build(),
                                    spacer().into(),
                                    issue_badge,
                                ])
                                .align(AlignItems::Center)
                                .build()
                                .with_style(|s| s.width_percent(100.0)),
                                text_area(&spell_state)
                                    .key("os-services-spellcheck")
                                    .rows(3)
                                    .spellcheck(true)
                                    .build(),
                                label("Misspelled words use native macOS dotted red underlines. Right-click a word for ranked suggestions, Ignore Word, or Learn Word.")
                                    .caption()
                                    .secondary()
                                    .build(),
                            ])
                            .with_style(|s| s.width_percent(100.0));

                        let clip_msg = clipboard_status.get();
                        let clipboard_card = panel()
                            .gap(Space::Sm)
                            .build(vec![
                                hstack([
                                    icon(WidgetIcons::pick_or(|i| i.copy, 'C'))
                                        .size(15.0)
                                        .color(tc.primary)
                                        .build(),
                                    label("Rich Clipboard")
                                        .weight(FontWeight::SemiBold)
                                        .build(),
                                ])
                                .gap(Space::Xs)
                                .align(AlignItems::Center)
                                .build(),
                                label("Publishes formatted rich text and plain text together so editors paste styled markup while terminals paste plain text.")
                                    .caption()
                                    .secondary()
                                    .build(),
                                hstack([
                                    button("Copy Rich Text")
                                        .variant(ButtonVariant::Primary)
                                        .on_click(clone!([clipboard_status], move || {
                                            #[cfg(all(
                                                not(any(
                                                    target_arch = "wasm32",
                                                    target_os = "android",
                                                    target_os = "ios"
                                                )),
                                                feature = "clipboard"
                                            ))]
                                            {
                                                let payload = RichClipboardPayload::build(|p| {
                                                    p.plain_text = Some("Hello from Lumina OS Services".to_string());
                                                    p.html = Some(
                                                        "<strong>Hello</strong> from <em>Lumina</em> OS Services".to_string(),
                                                    );
                                                    p.rtf = Some(
                                                        r"{\rtf1\ansi {\b Hello} from {\i Lumina} OS Services}".to_string(),
                                                    );
                                                });
                                                let msg = match lumina::Clipboard::new()
                                                    .and_then(|mut cb| cb.set_rich(&payload))
                                                {
                                                    Ok(()) => "Copied plain text, HTML, and RTF atomically.".to_string(),
                                                    Err(err) => format!("Clipboard write failed: {err}"),
                                                };
                                                clipboard_status.set(msg);
                                            }
                                            #[cfg(not(all(
                                                not(any(
                                                    target_arch = "wasm32",
                                                    target_os = "android",
                                                    target_os = "ios"
                                                )),
                                                feature = "clipboard"
                                            )))]
                                            {
                                                clipboard_status.set("Clipboard feature is not enabled.".to_string());
                                            }
                                        }))
                                        .build(),
                                    button("Inspect Clipboard")
                                        .variant(ButtonVariant::Secondary)
                                        .on_click(clone!([clipboard_status], move || {
                                            #[cfg(all(
                                                not(any(
                                                    target_arch = "wasm32",
                                                    target_os = "android",
                                                    target_os = "ios"
                                                )),
                                                feature = "clipboard"
                                            ))]
                                            {
                                                let msg = match lumina::Clipboard::new()
                                                    .and_then(|mut cb| cb.get_rich())
                                                {
                                                    Ok(rich) => {
                                                        let mut formats = Vec::new();
                                                        if rich.plain_text.is_some() {
                                                            formats.push("Plain text");
                                                        }
                                                        if rich.html.is_some() {
                                                            formats.push("HTML");
                                                        }
                                                        if rich.rtf.is_some() {
                                                            formats.push("RTF");
                                                        }
                                                        if rich.png.is_some() {
                                                            formats.push("PNG image");
                                                        }
                                                        if !rich.file_paths.is_empty() {
                                                            formats.push("Files");
                                                        }
                                                        format!("Present formats: {}", formats.join(", "))
                                                    }
                                                    Err(err) => format!("Clipboard read: {err}"),
                                                };
                                                clipboard_status.set(msg);
                                            }
                                            #[cfg(not(all(
                                                not(any(
                                                    target_arch = "wasm32",
                                                    target_os = "android",
                                                    target_os = "ios"
                                                )),
                                                feature = "clipboard"
                                            )))]
                                            {
                                                clipboard_status.set("Clipboard feature is not enabled.".to_string());
                                            }
                                        }))
                                        .build(),
                                ])
                                .gap(Space::Sm)
                                .build(),
                                label(clip_msg).caption().tertiary().build(),
                            ])
                            .with_style(|s| s.flex_grow(1.0).min_width(0.0));

                        let drags = drag_count.get();
                        let drag_surface = View::new()
                            .style(
                                Style::new()
                                    .row()
                                    .align(AlignItems::Center)
                                    .gap(Space::Sm)
                                    .width_percent(100.0)
                                    .padding(Space::Md)
                                    .corner_radius(Radius::Md)
                                    .background(tc.surface_elevated)
                                    .border(1.0, tc.border)
                                    .cursor(CursorStyle::Grab),
                            )
                            .children(vec![
                                icon(WidgetIcons::pick_or(|i| i.arrow_right, '>'))
                                    .size(15.0)
                                    .color(tc.primary)
                                    .build()
                                    .with_style(|s| s.pointer_events_none()),
                                vstack([
                                    label("Drag to Another App")
                                        .weight(FontWeight::Medium)
                                        .build(),
                                    label(if drags == 0 {
                                        "Press and drag into Notes, Safari, or a text editor".to_string()
                                    } else {
                                        format!("Started {drags} native drag session(s)")
                                    })
                                    .caption()
                                    .secondary()
                                    .build(),
                                ])
                                .gap(Space::Xs)
                                .build()
                                .with_style(|s| s.pointer_events_none()),
                            ])
                            .on_pointer_down(clone!([cx, drag_count], move |e| {
                                if e.button == 0 {
                                    drag_count.update(|n| *n += 1);
                                    let payload = OutboundDragPayload::new()
                                        .with_text("Dragged from Lumina OS Services")
                                        .with_url("https://lumina-rs.org")
                                        .with_operations([DragOperation::Copy, DragOperation::Link])
                                        .with_label("Lumina Drag Card");
                                    cx.begin_outbound_drag(payload);
                                    EventResult::Consume
                                } else {
                                    EventResult::Propagate
                                }
                            }));

                        let notif_msg = notif_status.get();
                        let right_col = vstack([
                            panel()
                                .gap(Space::Sm)
                                .build(vec![
                                    label("Outbound Drag and Drop")
                                        .weight(FontWeight::SemiBold)
                                        .build(),
                                    drag_surface,
                                ])
                                .with_style(|s| s.width_percent(100.0)),
                            panel()
                                .gap(Space::Sm)
                                .build(vec![
                                    hstack([
                                        icon(WidgetIcons::pick_or(|i| i.info, 'i'))
                                            .size(15.0)
                                            .color(tc.primary)
                                            .build(),
                                        label("System Notifications")
                                            .weight(FontWeight::SemiBold)
                                            .build(),
                                    ])
                                    .gap(Space::Xs)
                                    .align(AlignItems::Center)
                                    .build(),
                                    hstack([
                                        button("Send Notification")
                                            .variant(ButtonVariant::Secondary)
                                            .on_click(clone!([notif_status], move || {
                                                let notif = Notification::new(
                                                    "Lumina OS Services",
                                                    "Native notification delivered from macOS demo.",
                                                )
                                                .with_subtitle("Desktop Integration");
                                                let status = match send_notification(&notif) {
                                                    Ok(()) => "Delivered to Notification Center.".to_string(),
                                                    Err(NotificationError::UnbundledApp) => {
                                                        "Requires a bundled macOS app (running as a standalone binary).".to_string()
                                                    }
                                                    Err(NotificationError::PermissionDenied) => {
                                                        "Notification permission was denied in System Settings.".to_string()
                                                    }
                                                    Err(NotificationError::Unsupported) => {
                                                        "Not supported on this platform.".to_string()
                                                    }
                                                    Err(other) => format!("Delivery error: {other}"),
                                                };
                                                notif_status.set(status);
                                            }))
                                            .build(),
                                    ])
                                    .build(),
                                    label(notif_msg).caption().tertiary().build(),
                                ])
                                .with_style(|s| s.width_percent(100.0)),
                        ])
                        .gap(Space::Md)
                        .build()
                        .with_style(|s| s.flex_grow(1.0).min_width(0.0));

                        let services_grid = columns([clipboard_card, right_col])
                            .gap(Space::Md)
                            .build()
                            .with_style(|s| s.width_percent(100.0));

                        vec![
                            vstack([
                                label(section_title).title().build(),
                                label(section_subtitle).secondary().build(),
                            ])
                            .gap(Space::Xs)
                            .build(),
                            spell_card,
                            services_grid,
                        ]
                    } else {
                        vec![
                            vstack([
                                label(section_title).title().build(),
                                label(section_subtitle).secondary().build(),
                            ])
                            .gap(Space::Xs)
                            .build(),
                            metrics_row,
                            controls_card,
                        ]
                    };

                    let detail_pane = vstack(detail_content)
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
