//! Composition Widgets Demo
//!
//! The page-composition layer from `docs/COMPOSITION_WIDGETS_PLAN.md`, shown
//! across breakpoints. Resize the window to watch each composition adapt.
//!
//! - **[`sidebar_layout`]** docks a drag-resizable navigation pane beside the
//!   content when the window is wide, and collapses it to an edge drawer
//!   (opened from the slim top bar) when it is narrow.
//!
//! ```bash
//! cargo run --example composition_demo
//! ```

use lumina::{Signal, View};
use lumina_ui::theme::{Theme, ThemeContext};
use lumina_ui::{SizeClass, button, label, panel, section, sidebar_layout, vstack, width_class};

/// Navigation pane: a titled column of destinations. Rebuilt each time the
/// Compact drawer opens, so it reads live state every time.
fn nav(theme: &dyn Theme) -> View {
    let gap = theme.spacing().sm;
    let items = ["Overview", "Widgets", "Themes", "Layout", "Settings"]
        .into_iter()
        .map(|name| label(name).build());
    panel()
        .theme(theme)
        .build(vec![
            vstack(std::iter::once(section("Navigation").build()).chain(items))
                .gap(gap)
                .build(),
        ])
        .with_style(|s| s.width_percent(100.0).height_percent(100.0))
}

/// Primary content pane.
fn content(theme: &dyn Theme, open: &Signal<bool>) -> View {
    let gap = theme.spacing().md;
    let open = open.clone();
    let note = match width_class() {
        SizeClass::Compact => "Compact: the sidebar is a drawer — open it from the ☰ button.",
        _ => "Wide: drag the divider to resize the sidebar. Hide it with the button below.",
    };
    let toggle = button("Toggle sidebar")
        .build()
        .on_click(move || open.set(!open.get()));
    panel()
        .theme(theme)
        .build(vec![
            vstack([
                section("Content").build(),
                label(note).wrap(None).build(),
                toggle,
            ])
            .gap(gap)
            .build(),
        ])
        .with_style(|s| s.width_percent(100.0).height_percent(100.0))
}

fn main() {
    // Persistent, so the drawer/collapse state and the dragged width survive
    // the rebuilds a resize or a click triggers. Start closed on a narrow
    // first frame, shown otherwise.
    let sidebar_open = Signal::new(width_class() != SizeClass::Compact);
    let sidebar_width = Signal::new(260.0);

    lumina_ui::app("Composition Demo")
        .size(1000, 640)
        .min_size(360, 400)
        .build(move |_cx| {
            let theme = ThemeContext::current_theme();
            let nav_theme = theme.clone();
            sidebar_layout(move || nav(&*nav_theme), content(&*theme, &sidebar_open))
                .sidebar_width(&sidebar_width)
                .open(&sidebar_open)
                .min_width(200.0)
                .max_width(420.0)
                .build()
        })
        .run();
}
