//! Scene function for `examples/list_demo.rs`.

use std::rc::Rc;

use lumina::{Color, ColorScheme, Radius, Style, View};

use crate::component::component;
use crate::layout::{label, spacer, vstack};
use crate::theme::{FrostedTheme, ObsidianTheme, Space, Theme, ThemeContext};
use crate::widgets::{ListItem, ListState, list_view};

/// Builds the list demo view.
pub fn scene(dark: bool, items: Rc<[ListItem<String>]>, list: &ListState, animated: bool) -> View {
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
    let bg_surface = colors.surface;

    let selected_color = if dark { Color::WHITE } else { colors.primary };
    let unselected_color = colors.text;
    let item_count = items.len();
    let list_view = list_view(list, items, move |data, selected| {
        let text_color = if selected {
            selected_color
        } else {
            unselected_color
        };
        label(data).body().color(text_color).build()
    })
    .theme(&*theme)
    .item_height(item_height)
    .viewport_height(list_height)
    .build();

    let title = label("Virtualized List Demo").title().build();

    // The stats line tracks the scroll signal, so it re-renders on every
    // scrolled pixel — inside its own component, so only this label does.
    let stats = component("list-stats", {
        let list = list.clone();
        move || {
            let selected = list.selection.get().selected.len();
            let scroll_offset = list.rows.scroll_signal().get().offset().max(0.0);
            let visible_start = (scroll_offset / item_height).floor() as usize;
            let visible_end = ((scroll_offset + list_height) / item_height).ceil() as usize;
            let visible_count = visible_end.saturating_sub(visible_start).min(item_count);
            label(format!(
                "Items: {item_count:5} | Selected: {selected:4} | Visible: {visible_count:2} | Scroll: {scroll_offset:6.0}px",
            ))
            .caption()
            .build()
        }
    });

    let instructions = vstack([
        label("Click: Select | Cmd+Click: Toggle | Shift+Click: Range")
            .caption()
            .build(),
        label("Arrows: Navigate | Page Up/Down: Page | Home/End: Jump")
            .caption()
            .build(),
        label("\u{2318}D: Dark mode | Cmd+A: Select all | Escape: Clear | Q: Quit")
            .caption()
            .build(),
        label(format!(
            "T: Top | B: Bottom | G: Item 5000 | S: Toggle animation [{}]",
            if animated { "smooth" } else { "instant" }
        ))
        .caption()
        .build(),
    ])
    .gap(Space::Xs)
    .build();

    let list_container = View::new()
        .style(
            Style::new()
                .background(bg_surface)
                .corner_radius(Radius::Lg)
                // A hairline inset, not a spacing step: it keeps the child's square
                // corners from bleeding past this surface's radius.
                .padding(Space::Px(1.0)),
        )
        .child(list_view);

    let content = vstack([
        title,
        stats,
        spacer().min(8.0).into(),
        list_container,
        spacer().min(8.0).into(),
        instructions,
    ])
    .gap(Space::Md)
    .padding(Space::Xxl)
    .build();

    View::new()
        .style(
            Style::new()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(colors.background),
        )
        .child(content)
}
