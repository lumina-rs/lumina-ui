//! Lumina UI Horizontal Scroll Demo
//!
//! Demonstrates the scroll view widget with horizontal scrolling:
//! - Horizontal scrollable container
//! - Momentum scrolling with spring physics
//! - Auto-hiding horizontal scrollbar with fade animation
//! - Keyboard navigation (Left/Right, Home/End)
//!
//! # Controls
//!
//! - **Mouse wheel**: Scroll horizontally
//! - **Arrow Left/Right**: Scroll by step
//! - **Home/End**: Jump to start/end
//! - **Q**: Quit

use lumina::{Color, ColorScheme, FlexDirection, Style, View};
use lumina_ui::theme::ThemeContext;
use lumina_ui::{
    apply_scroll_offset_2d, obsidian_palette, scroll_view, ScrollController,
};
use winit::keyboard::KeyCode;

const VIEWPORT_WIDTH: f32 = 500.0;
const VIEWPORT_HEIGHT: f32 = 200.0;
const CONTENT_WIDTH: f32 = 2000.0;
const ITEM_WIDTH: f32 = 120.0;
const ITEM_GAP: f32 = 12.0;

fn build_content() -> View {
    let item_count = (CONTENT_WIDTH / (ITEM_WIDTH + ITEM_GAP)) as usize;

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
                    .width(ITEM_WIDTH)
                    .height(VIEWPORT_HEIGHT - 40.0)
                    .background(color)
                    .corner_radius(12.0),
            )
        })
        .collect();

    View::new()
        .style(
            Style::new()
                .height_percent(100.0)
                .flex_direction(FlexDirection::Row)
                .gap(ITEM_GAP)
                .padding(16.0),
        )
        .children(items)
}

fn main() {
    let scroll = ScrollController::horizontal(VIEWPORT_WIDTH, CONTENT_WIDTH);

    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Dark));

    lumina_ui::app("Horizontal Scroll Demo")
        .size(600, 350)
        .min_size(400, 300)
        .shortcut(KeyCode::KeyQ, || std::process::exit(0))
        .on_tick({
            let mut scroll = scroll.clone();
            move |dt| scroll.tick(dt)
        })
        .after_build({
            let scroll = scroll.clone();
            move |tree| {
                let offset_x = scroll.offset_x();
                apply_scroll_offset_2d(tree, offset_x, 0.0);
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
                            .width(VIEWPORT_WIDTH)
                            .height(VIEWPORT_HEIGHT)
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
                            .gap(16.0)
                            .background(obsidian_palette::BACKGROUND),
                    )
                    .child(scroll_container)
            }
        })
        .run();
}
