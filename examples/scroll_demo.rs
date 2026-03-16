//! Lumina UI ScrollView Demo
//!
//! Demonstrates the scroll view widget with:
//! - General scrollable container (not just lists)
//! - Momentum scrolling with spring physics
//! - Auto-hiding scrollbar with fade animation
//! - Keyboard navigation (arrows, Page Up/Down, Home/End)
//! - Dark/light theme support
//! - **Overscroll modes**: Bounce (rubber-band), Clamp (hard stop), Glow (edge glow)
//!
//! # Controls
//!
//! - **Mouse wheel**: Scroll the content
//! - **Arrow Up/Down**: Scroll by line
//! - **Page Up/Down**: Scroll by page
//! - **Home/End**: Jump to top/bottom
//! - **O**: Cycle overscroll mode (Bounce → Clamp → Glow)
//! - **D**: Toggle dark mode
//! - **Q**: Quit

use lumina::{ColorScheme, Signal, Style, View};
use lumina_ui::layout::{label, spacer, vstack};
use lumina_ui::theme::ThemeContext;
use lumina_ui::{
    apply_scroll_offset, scroll_view, FrostedTheme, ObsidianTheme, ScrollController,
    ScrollOverscroll,
};
use winit::keyboard::KeyCode;

const VIEWPORT_HEIGHT: f32 = 400.0;
const CONTENT_HEIGHT: f32 = 1500.0;

fn overscroll_label(mode: ScrollOverscroll) -> &'static str {
    match mode {
        ScrollOverscroll::Bounce => "Bounce (macOS/iOS rubber-band)",
        ScrollOverscroll::Clamp => "Clamp (hard stop at edges)",
        ScrollOverscroll::Glow => "Glow (Android-style edge glow)",
    }
}

fn cycle_overscroll(mode: ScrollOverscroll) -> ScrollOverscroll {
    match mode {
        ScrollOverscroll::Bounce => ScrollOverscroll::Clamp,
        ScrollOverscroll::Clamp => ScrollOverscroll::Glow,
        ScrollOverscroll::Glow => ScrollOverscroll::Bounce,
    }
}

fn build_content(accent: lumina::Color, text_primary: lumina::Color) -> View {
    let paragraphs: Vec<View> = (0..15)
        .map(|i| {
            vstack([
                label(&format!("Section {}", i + 1))
                    .font_size(18.0)
                    .color(accent)
                    .build(),
                label("Lorem ipsum dolor sit amet, consectetur adipiscing elit. \
                       Sed do eiusmod tempor incididunt ut labore et dolore magna aliqua. \
                       Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris \
                       nisi ut aliquip ex ea commodo consequat.")
                    .font_size(14.0)
                    .color(text_primary)
                    .wrap(None)
                    .build(),
                spacer().min(16.0).into(),
            ])
            .gap(4.0)
            .build()
        })
        .collect();

    vstack(paragraphs).gap(8.0).padding(16.0).build()
}

fn main() {
    let scroll = ScrollController::new(VIEWPORT_HEIGHT, CONTENT_HEIGHT);
    let dark_mode = Signal::new(true);
    let overscroll_mode = Signal::new(ScrollOverscroll::Bounce);
    let rebuild_count = Signal::new(0u32);

    lumina_ui::app("Lumina UI - ScrollView Demo")
        .size(600, 600)
        .min_size(400, 400)
        .shortcut(KeyCode::KeyQ, || std::process::exit(0))
        .shortcut(KeyCode::KeyD, {
            let dark_mode = dark_mode.clone();
            move || dark_mode.update(|d| *d = !*d)
        })
        .shortcut(KeyCode::KeyO, {
            let overscroll_mode = overscroll_mode.clone();
            let mut scroll = scroll.clone();
            move || {
                overscroll_mode.update(|m| *m = cycle_overscroll(*m));
                scroll.set_overscroll_mode(overscroll_mode.get());
            }
        })
        .on_tick({
            let mut scroll = scroll.clone();
            move |dt| scroll.tick(dt)
        })
        .after_build({
            let scroll = scroll.clone();
            let rebuild_count = rebuild_count.clone();
            move |tree| {
                let offset = scroll.offset();
                apply_scroll_offset(tree, offset, CONTENT_HEIGHT, VIEWPORT_HEIGHT);
                rebuild_count.update(|c| *c += 1);
            }
        })
        .build({
            let scroll = scroll.clone();
            let dark_mode = dark_mode.clone();
            let overscroll_mode = overscroll_mode.clone();
            let rebuild_count = rebuild_count.clone();

            move |_cx| {
                let dark = dark_mode.get();
                let theme: Box<dyn lumina_ui::theme::Theme> = if dark {
                    Box::new(ObsidianTheme::new())
                } else {
                    Box::new(FrostedTheme::new())
                };

                ThemeContext::set_current(if dark {
                    ThemeContext::from_color_scheme(ColorScheme::Dark)
                } else {
                    ThemeContext::from_color_scheme(ColorScheme::Light)
                });

                let colors = theme.colors();
                let text_primary = colors.text;
                let text_secondary = colors.text_secondary;
                let bg_surface = colors.surface;
                let accent = colors.primary;

                let content = build_content(accent, text_primary);

                let current_overscroll = overscroll_mode.get();

                let scrollable = scroll_view(content)
                    .controller(&scroll)
                    .theme(&*theme)
                    .overscroll(current_overscroll)
                    .build();

                // Stats display
                let max_scroll = (CONTENT_HEIGHT - VIEWPORT_HEIGHT).max(0.0);
                let offset = scroll.offset();
                let velocity = scroll.velocity();
                let scroll_percent = if max_scroll > 0.0 {
                    (offset / max_scroll * 100.0).round()
                } else {
                    0.0
                };

                let title = label("ScrollView Demo")
                    .font_size(24.0)
                    .color(text_primary)
                    .build();

                let stats = label(&format!(
                    "Scroll: {:5.0}px / {:5.0}px ({:3.0}%) | Velocity: {:6.1}",
                    offset.max(0.0), max_scroll, scroll_percent, velocity
                ))
                .font_size(13.0)
                .color(text_secondary)
                .build();

                let overscroll_info =
                    label(&format!("Overscroll: {}", overscroll_label(current_overscroll)))
                        .font_size(13.0)
                        .color(text_secondary)
                        .build();

                let rebuild_info = label(&format!("Rebuilds: {}", rebuild_count.get()))
                    .font_size(13.0)
                    .color(text_secondary)
                    .build();

                let instructions = vstack([
                    label("Mouse wheel: Scroll | Arrows: Line scroll | Page Up/Down: Page scroll")
                        .font_size(12.0)
                        .color(text_secondary)
                        .build(),
                    label("Home/End: Jump to top/bottom | O: Cycle overscroll | D: Dark mode | Q: Quit")
                        .font_size(12.0)
                        .color(text_secondary)
                        .build(),
                ])
                .gap(2.0)
                .build();

                let scroll_container = View::new()
                    .style(
                        Style::new()
                            .width_percent(100.0)
                            .background(bg_surface)
                            .corner_radius(8.0)
                            .padding(1.0),
                    )
                    .child(scrollable);

                let content = vstack([
                    title,
                    stats,
                    overscroll_info,
                    rebuild_info,
                    spacer().min(8.0).into(),
                    scroll_container,
                    spacer().min(8.0).into(),
                    instructions,
                ])
                .gap(8.0)
                .padding(32.0)
                .build();

                View::new()
                    .style(Style::new().width_percent(100.0))
                    .child(content)
            }
        })
        .run();
}
