//! Borderless transparent HUD demo exercising `AppBuilder::transparent(true)`,
//! `AppBuilder::decorations(false)`, `AppBuilder::window_attributes(...)`, and
//! `lumina_ui::drag_window()`.
//!
//! Launches a Raycast-style floating transparent window with no OS titlebar or
//! rectangular window shadow: grab the top pill to drag the floating cards
//! directly across your desktop, or toggle native window decorations live.
//!
//! ```bash
//! cargo run --example transparent_hud_demo
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lumina::{
    AlignItems, Color, CursorStyle, EventResult, FontWeight, Key, Radius, Shortcut, Signal, Space,
    Style, View, clone,
};
use lumina_ui::Tooltip;
use lumina_ui::WidgetIcons;
use lumina_ui::layout::{hstack, label, spacer, vstack};
use lumina_ui::theme::{FrostedTheme, GlassTheme, ObsidianTheme, Theme, ThemeContext};
use lumina_ui::widgets::{
    ButtonVariant, ControlSize, button, icon, segmented_control, slider, toggle, with_control_size,
};

fn resolve_theme(theme_idx: usize, dark: bool) -> Box<dyn Theme> {
    match (theme_idx, dark) {
        (0, true) => Box::new(GlassTheme::dark()),
        (0, false) => Box::new(GlassTheme::light()),
        (_, true) => Box::new(ObsidianTheme::new()),
        (_, false) => Box::new(FrostedTheme::new()),
    }
}

fn floating_card(
    children: Vec<View>,
    bg: Color,
    border_color: Color,
    show_border: bool,
    radius_px: f32,
    pad: Space,
) -> View {
    let mut style = Style::new()
        .column()
        .width_percent(100.0)
        .padding(pad)
        .gap(Space::Sm)
        .background(bg)
        .corner_radius(Radius::Px(radius_px));
    if show_border {
        style = style.border(1.0, border_color);
    }
    View::new().style(style).children(children)
}

fn main() {
    let opacity = Signal::new(0.85_f32);
    let radius = Signal::new(20.0_f32);
    let theme_idx = Signal::new(0_usize); // 0 = Glass, 1 = System (Frosted/Obsidian)
    let dark_mode = Signal::new(0_usize); // 0 = Dark, 1 = Light
    let show_border = Signal::new(true);
    let borderless = Signal::new(true);

    ThemeContext::set_current(ThemeContext::glass());

    lumina_ui::app("Lumina Transparent HUD")
        .size(460, 400)
        .min_size(360, 360)
        .transparent(true)
        .decorations(false)
        .window_attributes(|attrs| {
            let attrs = attrs.with_window_level(winit::window::WindowLevel::AlwaysOnTop);
            #[cfg(target_os = "macos")]
            let attrs = {
                use winit::platform::macos::WindowAttributesExtMacOS;
                attrs.with_has_shadow(false)
            };
            attrs
        })
        .global_shortcut(
            Shortcut::key_only(Key::Escape),
            "Close HUD",
            lumina_ui::request_close,
        )
        .build(move |_cx| {
            let alpha = opacity.get().clamp(0.30, 1.0);
            let rad = radius.get().clamp(0.0, 36.0);
            let t_idx = theme_idx.get();
            let is_dark = dark_mode.get() == 0;
            let bordered = show_border.get();

            let active_theme = resolve_theme(t_idx, is_dark);
            let tc = active_theme.colors();

            let card_bg = tc.surface.with_alpha(alpha);
            let pill_bg = tc.surface_elevated.with_alpha((alpha + 0.06).min(0.96));
            let rim = tc.border;

            with_control_size(ControlSize::Small, || {
                // ── Top floating header pill (drag anywhere on the pill to move) ──
                let status_dot = View::new().style(
                    Style::new()
                        .size(8.0, 8.0)
                        .corner_radius(Radius::Full)
                        .background(tc.success)
                        .pointer_events_none(),
                );
                let grip = Tooltip::new("Drag to move HUD")
                    .trigger(
                        icon(WidgetIcons::pick_or(|i| i.drag_handle, ':'))
                            .size(14.0)
                            .color(tc.text_tertiary)
                            .build(),
                    )
                    .build();
                let header_pill = floating_card(
                    vec![
                        hstack([
                            grip,
                            status_dot,
                            label("Lumina Floating HUD")
                                .weight(FontWeight::SemiBold)
                                .color(tc.text)
                                .build()
                                .with_style(|s| s.pointer_events_none()),
                            spacer().into(),
                            segmented_control(&["Dark", "Light"], &dark_mode)
                                .theme(&*active_theme)
                                .build(),
                        ])
                        .gap(Space::Sm)
                        .align(AlignItems::Center)
                        .build()
                        .with_style(|s| s.width_percent(100.0)),
                    ],
                    pill_bg,
                    rim,
                    bordered,
                    rad.min(24.0),
                    Space::Sm,
                )
                .with_style(|s| s.cursor(CursorStyle::Grab))
                .on_pointer_down(|e| {
                    if e.button == 0 {
                        lumina_ui::drag_window();
                        EventResult::Consume
                    } else {
                        EventResult::Propagate
                    }
                });

                // ── Main floating controls card ──────────────────────────
                let opacity_pct = (alpha * 100.0).round() as u32;
                let opacity_row = vstack([
                    hstack([
                        label("Card Opacity").color(tc.text).build(),
                        spacer().into(),
                        label(format!("{opacity_pct}%"))
                            .caption()
                            .color(tc.text_secondary)
                            .build(),
                    ])
                    .build()
                    .with_style(|s| s.width_percent(100.0)),
                    slider(&opacity)
                        .range(0.30, 1.0)
                        .step(0.01)
                        .theme(&*active_theme)
                        .build(),
                ])
                .gap(Space::Xs)
                .build()
                .with_style(|s| s.width_percent(100.0));

                let radius_row = vstack([
                    hstack([
                        label("Corner Radius").color(tc.text).build(),
                        spacer().into(),
                        label(format!("{rad:.0} px"))
                            .caption()
                            .color(tc.text_secondary)
                            .build(),
                    ])
                    .build()
                    .with_style(|s| s.width_percent(100.0)),
                    slider(&radius)
                        .range(0.0, 36.0)
                        .step(1.0)
                        .theme(&*active_theme)
                        .build(),
                ])
                .gap(Space::Xs)
                .build()
                .with_style(|s| s.width_percent(100.0));

                let theme_row = vstack([
                    label("Surface Palette")
                        .caption()
                        .color(tc.text_secondary)
                        .build(),
                    segmented_control(&["Glass", "System"], &theme_idx)
                        .full_width(true)
                        .theme(&*active_theme)
                        .build(),
                ])
                .gap(Space::Xs)
                .build()
                .with_style(|s| s.width_percent(100.0));

                let toggles_row = hstack([
                    toggle(&borderless, "Borderless")
                        .theme(&*active_theme)
                        .on_change(|on| lumina_ui::set_window_decorations(!on))
                        .build(),
                    toggle(&show_border, "Rim border")
                        .theme(&*active_theme)
                        .build(),
                    spacer().into(),
                    button("Reset")
                        .variant(ButtonVariant::Secondary)
                        .theme(&*active_theme)
                        .on_click(clone!(
                            [opacity, radius, theme_idx, dark_mode, show_border, borderless],
                            move || {
                                opacity.set(0.85);
                                radius.set(20.0);
                                theme_idx.set(0);
                                dark_mode.set(0);
                                show_border.set(true);
                                borderless.set(true);
                                lumina_ui::set_window_decorations(false);
                            }
                        ))
                        .build(),
                    button("Close")
                        .variant(ButtonVariant::Ghost)
                        .theme(&*active_theme)
                        .on_click(lumina_ui::request_close)
                        .build(),
                ])
                .gap(Space::Sm)
                .align(AlignItems::Center)
                .build()
                .with_style(|s| s.width_percent(100.0));

                let main_card = floating_card(
                    vec![opacity_row, radius_row, theme_row, toggles_row],
                    card_bg,
                    rim,
                    bordered,
                    rad,
                    Space::Md,
                );

                // ── Separated bottom hint pill (also draggable) ──────────
                let hint_pill = floating_card(
                    vec![
                        label("Grab the header pill to drag this borderless HUD over your desktop or editor. Press Esc to close.")
                            .caption()
                            .color(tc.text_secondary)
                            .build()
                            .with_style(|s| s.pointer_events_none()),
                    ],
                    pill_bg.with_alpha((alpha * 0.85).max(0.30)),
                    rim,
                    bordered,
                    rad.min(18.0),
                    Space::Sm,
                )
                .with_style(|s| s.cursor(CursorStyle::Grab))
                .on_pointer_down(|e| {
                    if e.button == 0 {
                        lumina_ui::drag_window();
                        EventResult::Consume
                    } else {
                        EventResult::Propagate
                    }
                });

                View::new()
                    .style(
                        Style::new()
                            .column()
                            .fill()
                            .padding(Space::Lg)
                            .gap(Space::Md)
                            .background(Color::TRANSPARENT),
                    )
                    .children(vec![header_pill, main_card, hint_pill])
            })
        })
        .run()
        .expect("failed to run transparent HUD demo");
}
