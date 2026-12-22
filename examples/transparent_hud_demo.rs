//! Transparent window HUD demo exercising `AppBuilder::transparent(true)`.
//!
//! Renders floating translucent cards separated by fully transparent gaps so
//! the desktop wallpaper or underlying windows show through both around the
//! window edges and between cards. Drag the window over bright and dark
//! surfaces to inspect premultiplied-alpha compositing, rounded corner
//! anti-aliasing, and live opacity/theme switching.
//!
//! ```bash
//! cargo run --example transparent_hud_demo
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lumina::{AlignItems, Color, FontWeight, Radius, Signal, Space, Style, View, clone};
use lumina_ui::layout::{hstack, label, spacer, vstack};
use lumina_ui::theme::{FrostedTheme, GlassTheme, ObsidianTheme, Theme, ThemeContext};
use lumina_ui::widgets::{
    ButtonVariant, ControlSize, button, segmented_control, slider, toggle, with_control_size,
};

fn resolve_theme(theme_idx: usize, dark: bool) -> Box<dyn Theme> {
    match (theme_idx, dark) {
        (0, true) => Box::new(GlassTheme::dark()),
        (0, false) => Box::new(GlassTheme::light()),
        (1, _) => Box::new(ObsidianTheme::new()),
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
    let opacity = Signal::new(0.76_f32);
    let radius = Signal::new(20.0_f32);
    let theme_idx = Signal::new(0_usize);
    let dark_mode = Signal::new(0_usize); // 0 = Dark, 1 = Light
    let show_border = Signal::new(true);

    ThemeContext::set_current(ThemeContext::glass());

    lumina_ui::app("Lumina Transparent HUD")
        .size(480, 440)
        .min_size(360, 360)
        .transparent(true)
        .build(move |_cx| {
            let alpha = opacity.get().clamp(0.08, 1.0);
            let rad = radius.get().clamp(0.0, 36.0);
            let t_idx = theme_idx.get();
            let is_dark = dark_mode.get() == 0;
            let bordered = show_border.get();

            let active_theme = resolve_theme(t_idx, is_dark);
            let tc = active_theme.colors();

            let card_bg = tc.surface.with_alpha(alpha);
            let pill_bg = tc.surface_elevated.with_alpha((alpha + 0.08).min(0.96));
            let rim = if is_dark {
                Color::WHITE.with_alpha(0.18)
            } else {
                Color::BLACK.with_alpha(0.14)
            };

            with_control_size(ControlSize::Small, || {
                // ── Top floating header pill ─────────────────────────────
                let status_dot = View::new().style(
                    Style::new()
                        .size(8.0, 8.0)
                        .corner_radius(Radius::Px(4.0))
                        .background(tc.success),
                );
                let header_pill = floating_card(
                    vec![
                        hstack([
                            status_dot,
                            label("Lumina Transparent HUD")
                                .weight(FontWeight::SemiBold)
                                .color(tc.text)
                                .build(),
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
                );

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
                        .range(0.08, 1.0)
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
                        label(format!("{:.0} px", rad))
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
                    segmented_control(&["Glass", "Obsidian", "Frosted"], &theme_idx)
                        .full_width(true)
                        .theme(&*active_theme)
                        .build(),
                ])
                .gap(Space::Xs)
                .build()
                .with_style(|s| s.width_percent(100.0));

                let footer_row = hstack([
                    toggle(&show_border, "Rim border")
                        .theme(&*active_theme)
                        .build(),
                    spacer().into(),
                    button("Reset")
                        .variant(ButtonVariant::Secondary)
                        .theme(&*active_theme)
                        .on_click(clone!(
                            [opacity, radius, theme_idx, dark_mode, show_border],
                            move || {
                                opacity.set(0.76);
                                radius.set(20.0);
                                theme_idx.set(0);
                                dark_mode.set(0);
                                show_border.set(true);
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
                    vec![opacity_row, radius_row, theme_row, footer_row],
                    card_bg,
                    rim,
                    bordered,
                    rad,
                    Space::Md,
                );

                // ── Separated bottom hint pill (shows transparent gap) ───
                let hint_pill = floating_card(
                    vec![
                        label("Drag this window over your desktop or editor to inspect live alpha compositing through the gaps and translucent surfaces.")
                            .caption()
                            .color(tc.text_secondary)
                            .build(),
                    ],
                    pill_bg.with_alpha((alpha * 0.85).max(0.12)),
                    rim,
                    bordered,
                    rad.min(18.0),
                    Space::Sm,
                );

                // Outer root stays completely transparent so both margins and
                // gaps between cards reveal the desktop underneath.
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
