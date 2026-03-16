//! Scene functions for scroll-related examples.

use lumina::{Color, ColorScheme, FlexDirection, Style, View};

use crate::layout::{label, spacer, vstack};
use crate::theme::{FrostedTheme, ObsidianTheme, Theme, ThemeContext};
use crate::widgets::{scroll_view, ScrollController};
use crate::{obsidian_palette, ScrollOverscroll};

// =============================================================================
// scroll_quads_demo
// =============================================================================

const QUADS_VIEWPORT_HEIGHT: f32 = 400.0;
const QUADS_CONTENT_HEIGHT: f32 = 2000.0;
const QUADS_ITEM_HEIGHT: f32 = 60.0;
const QUADS_ITEM_GAP: f32 = 8.0;

fn quad_colors() -> [Color; 6] {
    [
        Color::srgb(0.9, 0.3, 0.3),
        Color::srgb(0.3, 0.7, 0.9),
        Color::srgb(0.3, 0.8, 0.4),
        Color::srgb(0.9, 0.7, 0.2),
        Color::srgb(0.7, 0.4, 0.9),
        Color::srgb(0.9, 0.5, 0.2),
    ]
}

/// Builds the scroll quads demo view (colored rectangles, no text).
pub fn scroll_quads_scene(scroll: &ScrollController) -> View {
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Dark));

    let colors = quad_colors();
    let item_count = (QUADS_CONTENT_HEIGHT / (QUADS_ITEM_HEIGHT + QUADS_ITEM_GAP)) as usize;

    let items: Vec<View> = (0..item_count)
        .map(|i| {
            View::new().style(
                Style::new()
                    .width_percent(100.0)
                    .height(QUADS_ITEM_HEIGHT)
                    .background(colors[i % colors.len()])
                    .corner_radius(8.0),
            )
        })
        .collect();

    let content = View::new()
        .style(
            Style::new()
                .width_percent(100.0)
                .flex_direction(FlexDirection::Column)
                .gap(QUADS_ITEM_GAP)
                .padding(16.0),
        )
        .children(items);

    let scrollable = scroll_view(content).controller(scroll).dark().build();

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

// =============================================================================
// horizontal_scroll_demo
// =============================================================================

const HORIZ_VIEWPORT_WIDTH: f32 = 500.0;
const HORIZ_VIEWPORT_HEIGHT: f32 = 200.0;
const HORIZ_CONTENT_WIDTH: f32 = 2000.0;
const HORIZ_ITEM_WIDTH: f32 = 120.0;
const HORIZ_ITEM_GAP: f32 = 12.0;

/// Builds the horizontal scroll demo view.
pub fn horizontal_scroll_scene(scroll: &ScrollController) -> View {
    ThemeContext::set_current(ThemeContext::from_color_scheme(ColorScheme::Dark));

    let colors = quad_colors();
    let item_count = (HORIZ_CONTENT_WIDTH / (HORIZ_ITEM_WIDTH + HORIZ_ITEM_GAP)) as usize;

    let items: Vec<View> = (0..item_count)
        .map(|i| {
            View::new().style(
                Style::new()
                    .width(HORIZ_ITEM_WIDTH)
                    .height(HORIZ_VIEWPORT_HEIGHT - 40.0)
                    .background(colors[i % colors.len()])
                    .corner_radius(12.0),
            )
        })
        .collect();

    let content = View::new()
        .style(
            Style::new()
                .height_percent(100.0)
                .flex_direction(FlexDirection::Row)
                .gap(HORIZ_ITEM_GAP)
                .padding(16.0),
        )
        .children(items);

    let scrollable = scroll_view(content).controller(scroll).dark().build();

    let scroll_container = View::new()
        .style(
            Style::new()
                .width(HORIZ_VIEWPORT_WIDTH)
                .height(HORIZ_VIEWPORT_HEIGHT)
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

// =============================================================================
// scroll_demo
// =============================================================================

const SCROLL_VIEWPORT_HEIGHT: f32 = 400.0;
const SCROLL_CONTENT_HEIGHT: f32 = 1500.0;

fn build_scroll_content(accent: Color, text_primary: Color) -> View {
    let paragraphs: Vec<View> = (0..15)
        .map(|i| {
            vstack([
                label(&format!("Section {}", i + 1))
                    .font_size(18.0)
                    .color(accent)
                    .build(),
                label(
                    "Lorem ipsum dolor sit amet, consectetur adipiscing elit. \
                     Sed do eiusmod tempor incididunt ut labore et dolore magna aliqua. \
                     Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris \
                     nisi ut aliquip ex ea commodo consequat.",
                )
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

fn overscroll_label(mode: ScrollOverscroll) -> &'static str {
    match mode {
        ScrollOverscroll::Bounce => "Bounce (macOS/iOS rubber-band)",
        ScrollOverscroll::Clamp => "Clamp (hard stop at edges)",
        ScrollOverscroll::Glow => "Glow (Android-style edge glow)",
    }
}

/// Builds the full scroll demo view with stats and overscroll mode display.
pub fn scroll_scene(
    dark: bool,
    scroll: &ScrollController,
    overscroll: ScrollOverscroll,
    rebuild_count: u32,
) -> View {
    let theme: Box<dyn Theme> = if dark {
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

    let content = build_scroll_content(accent, text_primary);

    let scrollable = scroll_view(content)
        .controller(scroll)
        .theme(&*theme)
        .overscroll(overscroll)
        .build();

    // Stats
    let max_scroll = (SCROLL_CONTENT_HEIGHT - SCROLL_VIEWPORT_HEIGHT).max(0.0);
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
        offset.max(0.0),
        max_scroll,
        scroll_percent,
        velocity
    ))
    .font_size(13.0)
    .color(text_secondary)
    .build();

    let overscroll_info = label(&format!("Overscroll: {}", overscroll_label(overscroll)))
        .font_size(13.0)
        .color(text_secondary)
        .build();

    let rebuild_info = label(&format!("Rebuilds: {}", rebuild_count))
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
