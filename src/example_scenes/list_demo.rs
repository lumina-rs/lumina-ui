//! Scene function for `examples/list_demo.rs`.

use lumina::{Color, ColorScheme, Signal, Style, View};

use crate::layout::{label, spacer, vstack};
use crate::theme::{FrostedTheme, ObsidianTheme, Theme, ThemeContext};
use crate::widgets::{list_view, ListItem, ScrollController, SelectionState};

/// Builds the list demo view.
pub fn scene(
    dark: bool,
    items: &[ListItem<String>],
    selection: &Signal<SelectionState>,
    scroll: &ScrollController,
    animated: bool,
) -> View {
    let item_height = 44.0f32;
    let list_height = 400.0f32;

    ThemeContext::set_current(if dark {
        ThemeContext::from_color_scheme(ColorScheme::Dark)
    } else {
        ThemeContext::from_color_scheme(ColorScheme::Light)
    });

    let theme: Box<dyn Theme> = if dark {
        Box::new(ObsidianTheme::new())
    } else {
        Box::new(FrostedTheme::new())
    };
    let colors = theme.colors();
    let text_primary = colors.text;
    let text_secondary = colors.text_secondary;
    let bg_surface = colors.surface;

    let selected_color = if dark {
        Color::WHITE
    } else {
        colors.primary
    };
    let unselected_color = text_primary;
    let list = list_view(items, move |data, selected| {
        let text_color = if selected {
            selected_color
        } else {
            unselected_color
        };
        label(data).font_size(14.0).color(text_color).build()
    })
    .selection(selection.clone())
    .controller(scroll)
    .theme(&*theme)
    .item_height(item_height)
    .build();

    // Stats
    let selection_state = selection.get();
    let scroll_offset = scroll.offset();
    let item_count = items.len();
    let visible_start = (scroll_offset / item_height).floor() as usize;
    let visible_end = ((scroll_offset + list_height) / item_height).ceil() as usize;
    let visible_count = visible_end.saturating_sub(visible_start).min(item_count);

    let title = label("Virtualized List Demo")
        .font_size(24.0)
        .color(text_primary)
        .build();

    let stats = label(&format!(
        "Items: {:5} | Selected: {:4} | Visible: {:2} | Scroll: {:6.0}px",
        item_count,
        selection_state.selected.len(),
        visible_count,
        scroll_offset
    ))
    .font_size(13.0)
    .color(text_secondary)
    .build();

    let instructions = vstack([
        label("Click: Select | Cmd+Click: Toggle | Shift+Click: Range")
            .font_size(12.0)
            .color(text_secondary)
            .build(),
        label("Arrows: Navigate | Page Up/Down: Page | Home/End: Jump")
            .font_size(12.0)
            .color(text_secondary)
            .build(),
        label("D: Dark mode | Cmd+A: Select all | Escape: Clear")
            .font_size(12.0)
            .color(text_secondary)
            .build(),
        label(&format!(
            "T: Top | B: Bottom | G: Item 5000 | S: Toggle animation [{}]",
            if animated { "smooth" } else { "instant" }
        ))
        .font_size(12.0)
        .color(text_secondary)
        .build(),
    ])
    .gap(2.0)
    .build();

    let list_container = View::new()
        .style(
            Style::new()
                .background(bg_surface)
                .corner_radius(8.0)
                .padding(1.0),
        )
        .child(list);

    let content = vstack([
        title,
        stats,
        spacer().min(8.0).into(),
        list_container,
        spacer().min(8.0).into(),
        instructions,
    ])
    .gap(8.0)
    .padding(32.0)
    .build();

    View::new()
        .style(Style::new().width_percent(100.0).background(colors.background))
        .child(content)
}
