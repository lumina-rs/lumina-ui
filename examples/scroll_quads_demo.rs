//! Lumina UI ScrollView Demo (Quads Only)
//!
//! A minimal scroll demo using only colored quads (no text rendering).
//! This helps isolate whether scroll jitter is caused by:
//! - Scroll physics/interpolation
//! - Text rendering/layout
//!
//! # Controls
//!
//! - **Mouse wheel**: Scroll the content
//! - **Q**: Quit

use lumina::{Color, ColorScheme, FlexDirection, Style, View};
use lumina_ui::theme::ThemeContext;
use lumina_ui::{
    apply_scroll_offset, obsidian_palette, scroll_view, ScrollController,
};
use winit::keyboard::KeyCode;

const VIEWPORT_HEIGHT: f32 = 400.0;
const CONTENT_HEIGHT: f32 = 2000.0;
const ITEM_HEIGHT: f32 = 60.0;
const ITEM_GAP: f32 = 8.0;

fn build_content() -> View {
    let item_count = (CONTENT_HEIGHT / (ITEM_HEIGHT + ITEM_GAP)) as usize;

    let colors = [
        Color::srgb(0.9, 0.3, 0.3), // Red
        Color::srgb(0.3, 0.7, 0.9), // Blue
        Color::srgb(0.3, 0.8, 0.4), // Green
        Color::srgb(0.9, 0.7, 0.2), // Yellow
        Color::srgb(0.7, 0.4, 0.9), // Purple
        Color::srgb(0.9, 0.5, 0.2), // Orange
    ];

    let items: Vec<View> = (0..item_count)
        .map(|i| {
            let color = colors[i % colors.len()];
            View::new().style(
                Style::new()
                    .width_percent(100.0)
                    .height(ITEM_HEIGHT)
                    .background(color)
                    .corner_radius(8.0),
            )
        })
        .collect();

    View::new()
        .style(
            Style::new()
                .width_percent(100.0)
                .flex_direction(FlexDirection::Column)
                .gap(ITEM_GAP)
                .padding(16.0),
        )
        .children(items)
}

fn main() {
    let scroll = ScrollController::new(VIEWPORT_HEIGHT, CONTENT_HEIGHT);

    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Dark));

    lumina_ui::app("Scroll Demo (Quads Only)")
        .size(500, 500)
        .min_size(300, 300)
        .shortcut(KeyCode::KeyQ, || std::process::exit(0))
        .on_tick({
            let mut scroll = scroll.clone();
            move |dt| scroll.tick(dt)
        })
        .after_build({
            let scroll = scroll.clone();
            move |tree| {
                let offset = scroll.offset();
                apply_scroll_offset(tree, offset, CONTENT_HEIGHT, VIEWPORT_HEIGHT);
            }
        })
        .build({
            let scroll = scroll.clone();

            move |_cx| {
                let content = build_content();

                let scrollable = scroll_view(content)
                    .controller(&scroll)
                    .dark()
                    .build();

                let scroll_container = View::new()
                    .style(
                        Style::new()
                            .width_percent(100.0)
                            .background(obsidian_palette::SURFACE)
                            .corner_radius(8.0)
                            .padding(1.0),
                    )
                    .child(scrollable);

                View::new()
                    .style(
                        Style::new()
                            .width_percent(100.0)
                            .flex_direction(FlexDirection::Column)
                            .padding(32.0)
                            .background(obsidian_palette::BACKGROUND),
                    )
                    .child(scroll_container)
            }
        })
        .run();
}
