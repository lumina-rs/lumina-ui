//! Scene functions for scroll-related examples.

use lumina::{Color, ColorScheme, FlexDirection, Radius, Style, View};

use crate::ScrollOverscroll;
use crate::layout::{label, spacer, vstack};
use crate::theme::{FrostedTheme, ObsidianTheme, Space, Theme, ThemeContext};
use crate::widgets::{ScrollController, scroll_view};

// =============================================================================
// scroll_quads_demo
// =============================================================================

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
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();

    let quad = quad_colors();
    let item_count = (QUADS_CONTENT_HEIGHT / (QUADS_ITEM_HEIGHT + QUADS_ITEM_GAP)) as usize;

    let items: Vec<View> = (0..item_count)
        .map(|i| {
            View::new().style(
                Style::new()
                    .width_percent(100.0)
                    .height(QUADS_ITEM_HEIGHT)
                    .background(quad[i % quad.len()])
                    .corner_radius(Radius::Lg),
            )
        })
        .collect();

    let content = View::new()
        .style(
            Style::new()
                .width_percent(100.0)
                .flex_direction(FlexDirection::Column)
                .gap(Space::Px(QUADS_ITEM_GAP))
                .padding(Space::Px(16.0)),
        )
        .children(items);

    let scrollable = scroll_view(content).controller(scroll).dark().build();

    let scroll_container = View::new()
        .style(
            Style::new()
                .width_percent(100.0)
                .background(colors.surface)
                .corner_radius(Radius::Lg)
                // A hairline inset, not a spacing step: it keeps the child's square
                // corners from bleeding past this surface's radius.
                .padding(Space::Px(1.0)),
        )
        .child(scrollable);

    View::new()
        .style(
            Style::new()
                .width_percent(100.0)
                .flex_direction(FlexDirection::Column)
                .padding(Space::Px(32.0))
                .background(colors.background),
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
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();

    let quad = quad_colors();
    let item_count = (HORIZ_CONTENT_WIDTH / (HORIZ_ITEM_WIDTH + HORIZ_ITEM_GAP)) as usize;

    let items: Vec<View> = (0..item_count)
        .map(|i| {
            View::new().style(
                Style::new()
                    .width(HORIZ_ITEM_WIDTH)
                    .height(HORIZ_VIEWPORT_HEIGHT - 40.0)
                    .background(quad[i % quad.len()])
                    .corner_radius(Radius::Xl),
            )
        })
        .collect();

    let content = View::new()
        .style(
            Style::new()
                .height_percent(100.0)
                .flex_direction(FlexDirection::Row)
                .gap(Space::Px(HORIZ_ITEM_GAP))
                .padding(Space::Px(16.0)),
        )
        .children(items);

    let scrollable = scroll_view(content).controller(scroll).dark().build();

    let scroll_container = View::new()
        .style(
            Style::new()
                .width(HORIZ_VIEWPORT_WIDTH)
                .height(HORIZ_VIEWPORT_HEIGHT)
                .background(colors.surface)
                .corner_radius(Radius::Lg)
                // A hairline inset, not a spacing step: it keeps the child's square
                // corners from bleeding past this surface's radius.
                .padding(Space::Px(1.0)),
        )
        .child(scrollable);

    View::new()
        .style(
            Style::new()
                .width_percent(100.0)
                .height_percent(100.0)
                .flex_direction(FlexDirection::Column)
                .padding(Space::Px(32.0))
                .gap(Space::Px(16.0))
                .background(colors.background),
        )
        .child(label("Horizontal Scroll Demo").title().build())
        .child(scroll_container)
        .child(
            label("Wheel / Shift+Wheel / Left,Right / Home,End  |  Q: Quit")
                .caption()
                .build(),
        )
}

// =============================================================================
// scroll_demo
// =============================================================================

fn build_scroll_content() -> View {
    let sections: &[(&str, &str)] = &[
        (
            "Getting Started",
            "Install the toolkit with a single command and scaffold a new project \
             from the built-in template. The default configuration works out of the \
             box for most applications, so you can start building immediately.",
        ),
        (
            "Configuration",
            "All settings live in a single configuration file at the project root. \
             Override individual values through environment variables or command-line \
             flags. Changes take effect on the next build without restarting the \
             development server.",
        ),
        (
            "Architecture",
            "The system follows a layered design where rendering, layout, and \
             interaction each occupy distinct modules. Views compose declaratively \
             and state flows through reactive signals, keeping the data model \
             separate from presentation.",
        ),
        (
            "Theming",
            "Colors, spacing, and radii are defined by a theme trait rather than \
             hardcoded values. Switch between bundled themes at runtime or create \
             a custom theme by implementing the trait. Widgets adapt automatically \
             without per-component overrides.",
        ),
        (
            "Accessibility",
            "Every widget exposes a semantic role, label, and keyboard binding \
             through the accessibility tree. Screen readers can navigate the full \
             interface, and focus indicators follow platform conventions for shape \
             and contrast.",
        ),
        (
            "Deployment",
            "Build a release binary with a single command or target WebAssembly for \
             browser distribution. The output is a self-contained artifact with \
             fonts and assets embedded, ready to ship without external dependencies.",
        ),
    ];

    let items: Vec<View> = sections
        .iter()
        .map(|(title, body)| {
            vstack([
                label(*title).heading().build(),
                label(*body).body().build(),
                spacer().min(16.0).into(),
            ])
            .gap(Space::Sm)
            .build()
        })
        .collect();

    vstack(items).gap(Space::Md).padding(Space::Lg).build()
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

    let content = build_scroll_content();

    let scrollable = scroll_view(content)
        .controller(scroll)
        .theme(&*theme)
        .overscroll(overscroll)
        .build();

    // Stats — use measured dimensions from the controller
    let content_h = scroll.content_height();
    let viewport_h = scroll.viewport_height();
    let max_scroll = (content_h - viewport_h).max(0.0);
    let offset = scroll.offset();
    let velocity = scroll.velocity();
    let scroll_percent = if max_scroll > 0.0 {
        (offset / max_scroll * 100.0).round()
    } else {
        0.0
    };

    let title = label("ScrollView Demo").title().build();

    let stats = label(format!(
        "Scroll: {:5.0}px / {:5.0}px ({:3.0}%) | Velocity: {:6.1}",
        offset.max(0.0),
        max_scroll,
        scroll_percent,
        velocity
    ))
    .caption()
    .build();

    let overscroll_info = label(format!("Overscroll: {}", overscroll_label(overscroll)))
        .caption()
        .build();

    let rebuild_info = label(format!("Rebuilds: {}", rebuild_count))
        .caption()
        .build();

    let instructions = vstack([
        label("Mouse wheel: Scroll | Arrows: Line scroll | Page Up/Down: Page scroll")
            .caption()
            .build(),
        label(
            "Home/End: Jump to top/bottom | O: Cycle overscroll | \u{2318}D: Dark mode | Q: Quit",
        )
        .caption()
        .build(),
    ])
    .gap(Space::Xs)
    .build();

    let scroll_container = View::new()
        .style(
            Style::new()
                .width_percent(100.0)
                .flex_grow(1.0)
                .background(colors.surface)
                .corner_radius(Radius::Lg)
                // A hairline inset, not a spacing step: it keeps the child's square
                // corners from bleeding past this surface's radius.
                .padding(Space::Px(1.0))
                .overflow(lumina::Overflow::Hidden),
        )
        .child(scrollable);

    vstack([
        title,
        stats,
        overscroll_info,
        rebuild_info,
        scroll_container,
        instructions,
    ])
    .gap(Space::Md)
    .padding(Space::Xxl)
    .build()
    .with_style(|s| {
        s.width_percent(100.0)
            .height_percent(100.0)
            .background(colors.background)
    })
}
