//! Navigation & Presentation demo.
//!
//! Exercises the lumina-ui navigation runtime end to end:
//! - A [`NavigationStack`] over three screens (Library → Item → Settings) with
//!   push / back / set_root.
//! - **Animated transitions**: drilling into or out of an item slides
//!   horizontally; lateral top-level moves (Library ↔ Settings via the drawer)
//!   cross-fade; back reverses the slide. A "Reduce motion" toggle in Settings
//!   collapses every transition to an instant swap.
//! - Per-entry scoped state: an item's tap count survives navigating away and
//!   back, and is dropped when the item is popped.
//! - A bottom **sheet** (filters) and a leading **drawer** (navigation menu).
//! - The **pop guard**: toggling "unsaved changes" on an item blocks back and
//!   raises a confirm **modal**, composing the guard with the presentation layer.
//!
//! ```bash
//! cargo run --example navigation_demo
//! ```
//!
//! Cmd/Ctrl+D toggles light/dark. Escape and the mouse back button act as
//! system back automatically — no wiring in this file: overlays close first,
//! then the stack pops through the guard.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::cell::RefCell;
use std::rc::Rc;

use lumina::{AlignItems, MotionPreference, PreferenceOverrides};
use lumina_ui::prelude::*;
use lumina_ui::theme::Theme;
use lumina_ui::{
    DrawerEdge, EntryScope, NavPath, NavTransition, NavigationStack, PopAttempt, PresentExt, Radius,
};

/// The app's route type. Data rides in the variants.
#[derive(Clone, PartialEq)]
enum Route {
    Library,
    Item(u32),
    Settings,
}

fn route_title(route: &Route) -> String {
    match route {
        Route::Library => "Library".to_string(),
        Route::Item(n) => catalog_item(*n)
            .map(|item| item.title.to_string())
            .unwrap_or_else(|| format!("Item {n}")),
        Route::Settings => "Settings".to_string(),
    }
}

/// Static catalog entry with metadata driven by the Filters sheet.
struct CatalogItem {
    id: u32,
    title: &'static str,
    available: bool,
    recent: bool,
    favorite: bool,
}

const CATALOG: &[CatalogItem] = &[
    CatalogItem {
        id: 1,
        title: "Item 1 — Field Guide",
        available: true,
        recent: true,
        favorite: true,
    },
    CatalogItem {
        id: 2,
        title: "Item 2 — Shader Notes",
        available: true,
        recent: true,
        favorite: false,
    },
    CatalogItem {
        id: 3,
        title: "Item 3 — Layout Spec",
        available: true,
        recent: false,
        favorite: true,
    },
    CatalogItem {
        id: 4,
        title: "Item 4 — Legacy Archive",
        available: false,
        recent: false,
        favorite: false,
    },
    CatalogItem {
        id: 5,
        title: "Item 5 — Token Reference",
        available: true,
        recent: false,
        favorite: false,
    },
    CatalogItem {
        id: 6,
        title: "Item 6 — Upcoming Draft",
        available: false,
        recent: true,
        favorite: true,
    },
];

fn catalog_item(id: u32) -> Option<&'static CatalogItem> {
    CATALOG.iter().find(|item| item.id == id)
}

/// Shared app state, created once and cloned into the build closure.
#[derive(Clone)]
struct App {
    nav: NavPath<Route>,
    filters: Vec<Signal<bool>>,
    show_filters: Signal<bool>,
    menu_open: Signal<bool>,
    unsaved: Signal<bool>,
    show_discard: Signal<bool>,
    dark_switch: Signal<bool>,
    reduced_motion_switch: Signal<bool>,
    pending_pop: Rc<RefCell<Option<PopAttempt>>>,
}

const FILTER_LABELS: [&str; 3] = ["Available now", "Recently added", "Favorites only"];

/// Entry point (`pub` so `examples/navigation_demo_web` can include this file
/// as a module and call the same entry point).
pub fn main() {
    let app = App {
        nav: NavPath::new(Route::Library),
        filters: vec![Signal::new(true), Signal::new(false), Signal::new(false)],
        show_filters: Signal::new(false),
        menu_open: Signal::new(false),
        unsaved: Signal::new(false),
        show_discard: Signal::new(false),
        dark_switch: Signal::new(lumina_ui::preferences().color_scheme.is_dark()),
        reduced_motion_switch: Signal::new(lumina_ui::preferences().motion.prefers_reduced()),
        pending_pop: Rc::new(RefCell::new(None)),
    };

    lumina_ui::app("Navigation Demo")
        .size(900, 640)
        .min_size(520, 420)
        .global_shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            lumina_ui::toggle_color_scheme,
        )
        // No Escape wiring: system back is automatic. Escape (or the mouse
        // back button) closes an open sheet / drawer / modal first, then pops
        // the stack through the pop guard — the runner's back dispatcher
        // routes it to the NavigationStack's registered handler.
        .build({
            let app = app.clone();
            move |_cx| {
                let dark = lumina_ui::preferences().color_scheme.is_dark();
                if app.dark_switch.get_untracked() != dark {
                    app.dark_switch.set(dark);
                }
                let reduced = lumina_ui::preferences().motion.prefers_reduced();
                if app.reduced_motion_switch.get_untracked() != reduced {
                    app.reduced_motion_switch.set(reduced);
                }
                app_view(&app)
            }
        })
        .run()
        .expect("failed to run app");
}

/// The dark-mode switch. It shows the scheme in effect, so it follows the
/// system until it is flipped, and flipping it back onto the system's scheme
/// goes back to following.
fn appearance_switch(app: &App) -> View {
    toggle(&app.dark_switch, "Dark mode")
        .on_change(|_| lumina_ui::toggle_color_scheme())
        .build()
}

/// The reduced-motion switch, the same way on the motion axis: on when the
/// system or the app asks for it. The renderer takes the override, so
/// NavigationStack swaps screens at once and presence stops animating with
/// nothing else to wire.
fn motion_switch(app: &App) -> View {
    toggle(
        &app.reduced_motion_switch,
        "Reduce motion (instant transitions)",
    )
    .on_change(|reduce| {
        let motion = if reduce {
            MotionPreference::Reduce
        } else {
            MotionPreference::NoPreference
        };
        lumina_ui::set_preference_overrides(PreferenceOverrides {
            // Asking for what the system already prefers is following it.
            motion: (motion != lumina_ui::system_preferences().motion).then_some(motion),
            ..lumina_ui::preference_overrides()
        });
    })
    .build()
}

/// Composes the navigation stack with the sheet, drawer, and discard modal.
fn app_view(app: &App) -> View {
    NavigationStack::new(&app.nav)
        // Wider than the 20 px default so the back-swipe stays reachable in a
        // mobile browser, where the OS gesture zone and the browser's history
        // swipe own roughly the outermost 20–30 px of the screen.
        .back_swipe_edge_width(80.0)
        .destination({
            let app = app.clone();
            move |route, scope| match route {
                Route::Library => library_screen(&app),
                Route::Item(id) => item_screen(&app, *id, scope),
                Route::Settings => settings_screen(&app),
            }
        })
        .transition_for(|from, to| match (from, to) {
            // Drilling into or back out of an item slides horizontally.
            (_, Route::Item(_)) | (Route::Item(_), _) => NavTransition::SlidePush,
            // Lateral top-level moves (Library ↔ Settings via the drawer) fade.
            _ => NavTransition::Fade,
        })
        .screen_label(route_title)
        .block_pop(&app.unsaved)
        .on_pop_blocked({
            let app = app.clone();
            move |attempt| {
                *app.pending_pop.borrow_mut() = Some(attempt);
                app.show_discard.set(true);
            }
        })
        .build()
        .sheet(&app.show_filters, {
            let app = app.clone();
            move || filters_sheet(&app)
        })
        .drawer(DrawerEdge::Leading, &app.menu_open, {
            let app = app.clone();
            move || nav_drawer(&app)
        })
        .modal(&app.show_discard, {
            let app = app.clone();
            move || discard_modal(&app)
        })
}

// =============================================================================
// Screens
// =============================================================================

fn library_screen(app: &App) -> View {
    let menu_button = button("Menu")
        .variant(ButtonVariant::Ghost)
        .icon(WidgetIcons::pick_or(|i| i.menu, '\u{2630}'))
        .build()
        .on_click({
            let menu_open = app.menu_open.clone();
            move || menu_open.set(true)
        });

    let only_available = app.filters[0].get();
    let only_recent = app.filters[1].get();
    let only_favorites = app.filters[2].get();

    let active_names: Vec<&str> = FILTER_LABELS
        .iter()
        .enumerate()
        .filter(|(i, _)| app.filters[*i].get())
        .map(|(_, name)| *name)
        .collect();

    let matching: Vec<&CatalogItem> = CATALOG
        .iter()
        .filter(|item| {
            (!only_available || item.available)
                && (!only_recent || item.recent)
                && (!only_favorites || item.favorite)
        })
        .collect();

    let filters_button = button(if active_names.is_empty() {
        "Filters".to_string()
    } else {
        format!("Filters ({})", active_names.len())
    })
    .variant(ButtonVariant::Secondary)
    .build()
    .on_click({
        let show_filters = app.show_filters.clone();
        move || show_filters.set(true)
    });

    let summary_text = if active_names.is_empty() {
        format!("Showing all {} items", CATALOG.len())
    } else {
        format!(
            "Showing {} of {} items · Active: {}",
            matching.len(),
            CATALOG.len(),
            active_names.join(", ")
        )
    };

    let filter_bar = hstack([
        label(summary_text).caption().build(),
        spacer().build(),
        filters_button,
    ])
    .gap(Space::Sm)
    .build()
    .with_style(|s| s.width_percent(100.0));

    let list_body = if matching.is_empty() {
        let clear_filters = button("Clear filters")
            .variant(ButtonVariant::Primary)
            .build()
            .on_click({
                let filters = app.filters.clone();
                move || {
                    for f in &filters {
                        f.set(false);
                    }
                }
            });
        card(
            vstack([
                label("No matching items").build(),
                secondary("No library entries match all active filters.").build(),
                clear_filters,
            ])
            .gap(Space::Sm)
            .build(),
        )
    } else {
        let items: Vec<View> = matching
            .into_iter()
            .map(|item| {
                let mut tags = Vec::new();
                if item.available {
                    tags.push("Available");
                }
                if item.recent {
                    tags.push("Recent");
                }
                if item.favorite {
                    tags.push("Favorite");
                }
                let action = if tags.is_empty() {
                    "Open".to_string()
                } else {
                    format!("{} · Open", tags.join(" · "))
                };
                list_row(item.title, &action, false, {
                    let nav = app.nav.clone();
                    let id = item.id;
                    move || nav.push(Route::Item(id))
                })
            })
            .collect();
        vstack(items).gap(Space::Sm).build()
    };

    scaffold(
        Some(menu_button),
        "Library",
        "nav-library",
        vstack([filter_bar, list_body]).gap(Space::Md).build(),
    )
}

fn item_screen(app: &App, id: u32, scope: &EntryScope) -> View {
    // Per-entry scoped state: a tap count that survives navigating away and
    // back, and is dropped when this item is popped off the stack.
    let taps = scope.state("taps", || 0_i32);

    let tap_button = button(format!("Tapped {} times", taps.get()))
        .variant(ButtonVariant::Secondary)
        .build()
        .on_click({
            let taps = taps.clone();
            move || taps.update(|t| *t += 1)
        });

    let filters_button = button("Filters")
        .variant(ButtonVariant::Secondary)
        .build()
        .on_click({
            let show_filters = app.show_filters.clone();
            move || show_filters.set(true)
        });

    let settings_button = button("Settings")
        .variant(ButtonVariant::Ghost)
        .icon(WidgetIcons::pick_or(|i| i.settings, '*'))
        .build()
        .on_click({
            let nav = app.nav.clone();
            move || nav.push(Route::Settings)
        });

    let body = vstack(vec![
        card(vstack(vec![
            label(format!("Viewing {}", route_title(&Route::Item(id)))).build(),
            secondary("Tap below, then open Settings and come back — the count is kept. Going back to Library drops it.")
                .build(),
            tap_button,
        ])
        .gap(Space::Sm)
        .build()),
        hstack(vec![filters_button, settings_button])
            .gap(Space::Sm)
            .build(),
        toggle(&app.unsaved, "Unsaved changes (blocks back)").build(),
    ])
    .gap(Space::Md)
    .build();

    scaffold(
        back_button(app),
        &route_title(&Route::Item(id)),
        &format!("nav-item-{id}"),
        body,
    )
}

fn settings_screen(app: &App) -> View {
    let reset = button("Reset to Library")
        .variant(ButtonVariant::Danger)
        .build()
        .on_click({
            let nav = app.nav.clone();
            let unsaved = app.unsaved.clone();
            move || {
                unsaved.set(false);
                nav.set_root(Route::Library);
            }
        });

    let body = vstack(vec![
        card(
            vstack(vec![
                label("Appearance").build(),
                appearance_switch(app),
                motion_switch(app),
            ])
            .gap(Space::Sm)
            .build(),
        ),
        card(
            vstack(vec![
                secondary("Reset clears the whole navigation stack back to a single root screen.")
                    .build(),
                reset,
            ])
            .gap(Space::Sm)
            .build(),
        ),
    ])
    .gap(Space::Md)
    .build();

    scaffold(back_button(app), "Settings", "nav-settings", body)
}

// =============================================================================
// Presentations
// =============================================================================

fn filters_sheet(app: &App) -> View {
    let options: Vec<View> = FILTER_LABELS
        .iter()
        .enumerate()
        .map(|(i, label)| toggle(&app.filters[i], *label).build())
        .collect();

    let done = button("Done")
        .variant(ButtonVariant::Primary)
        .build()
        .on_click({
            let show_filters = app.show_filters.clone();
            move || show_filters.set(false)
        });

    let options_scroll = scroll_view(vstack(options).gap(Space::Md).build())
        .key_prefix("nav-filters-scroll")
        .build()
        .with_style(|s| s.flex(1.0).min_height(0.0).width_percent(100.0));

    View::new()
        .style(
            Style::new()
                .column()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(colors().surface)
                .padding(Space::Lg)
                .gap(Space::Md),
        )
        .child(label("Filters").title().build())
        .child(options_scroll)
        .child(done)
}

fn nav_drawer(app: &App) -> View {
    let current = app.nav.top();
    let entry = |dest: Route| -> View {
        let active = current.as_ref() == Some(&dest);
        list_row(&route_title(&dest), "", active, {
            let nav = app.nav.clone();
            let menu_open = app.menu_open.clone();
            move || {
                menu_open.set(false);
                nav.pop_to_root();
                if dest != Route::Library {
                    nav.push(dest.clone());
                }
            }
        })
    };

    View::new()
        .style(
            Style::new()
                .column()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(colors().surface)
                .padding(Space::Lg)
                .gap(Space::Xs),
        )
        .child(label("Go to").title().build())
        .child(entry(Route::Library))
        .child(entry(Route::Settings))
}

fn discard_modal(app: &App) -> View {
    let app_discard = app.clone();
    let app_keep = app.clone();
    confirm_dialog(
        "Discard changes?",
        "You have unsaved changes on this screen.",
    )
    .danger(true)
    .confirm_label("Discard")
    .cancel_label("Keep Editing")
    .on_confirm(move || {
        let attempt = app_discard.pending_pop.borrow().clone();
        if let Some(attempt) = attempt {
            app_discard.unsaved.set(false);
            attempt.proceed();
        }
        *app_discard.pending_pop.borrow_mut() = None;
        app_discard.show_discard.set(false);
    })
    .on_cancel(move || {
        *app_keep.pending_pop.borrow_mut() = None;
        app_keep.show_discard.set(false);
    })
    .build()
}

// =============================================================================
// Themed building blocks
// =============================================================================

fn theme() -> Rc<dyn Theme> {
    ThemeContext::current_theme()
}
fn colors() -> lumina_ui::theme::ThemeColors {
    theme().colors().clone()
}

/// A label in the secondary text tier.
fn secondary(text: impl Into<String>) -> LabelView {
    label(text).color(theme().colors().text_secondary)
}

/// A screen scaffold: a header (optional leading control + title) over a scrollable body.
fn scaffold(leading: Option<View>, title: &str, scroll_prefix: &str, body: View) -> View {
    let leading = leading.unwrap_or_else(|| View::new().style(Style::new().width(0.0)));
    let header = View::new()
        .style(
            Style::new()
                .row()
                .align(AlignItems::Center)
                .gap(Space::Sm)
                .width_percent(100.0)
                .height(56.0)
                .padding_left(Space::Md)
                .padding_right(Space::Md)
                .background(colors().surface),
        )
        .child(leading)
        .child(label(title).title().build());

    let theme_hint = Shortcut::new(Modifier::Primary, Key::D).display();
    let scrolled_body = scroll_view(
        View::new()
            .style(
                Style::new()
                    .column()
                    .width_percent(100.0)
                    .padding(Space::Lg)
                    .gap(Space::Md),
            )
            .child(body),
    )
    .key_prefix(scroll_prefix)
    .build()
    .with_style(|s| s.flex(1.0).min_height(0.0).width_percent(100.0));

    let footer = View::new()
        .style(
            Style::new()
                .row()
                .width_percent(100.0)
                .padding_vh(Space::Sm, Space::Lg),
        )
        .child(
            label(format!(
                "{theme_hint}: Toggle theme  ·  Esc: Back / close overlay"
            ))
            .caption()
            .build(),
        );

    View::new()
        .style(Style::new().column().fill().background(colors().background))
        .child(header)
        .child(divider().build())
        .child(scrolled_body)
        .child(footer)
}

/// The back affordance — present only when there is history to pop.
fn back_button(app: &App) -> Option<View> {
    if !app.nav.can_pop() {
        return None;
    }
    Some(
        button("Back")
            .variant(ButtonVariant::Ghost)
            .icon(WidgetIcons::pick_or(|i| i.arrow_left, '<'))
            .build()
            .on_click({
                let nav = app.nav.clone();
                move || {
                    nav.back();
                }
            }),
    )
}

/// An interactive row with a leading title, optional trailing action label,
/// and chevron indicator.
fn list_row(title: &str, action: &str, selected: bool, on_click: impl Fn() + 'static) -> View {
    let mut children = vec![label(title).build(), spacer().build()];
    if !action.is_empty() {
        children.push(secondary(action).build());
    }
    children.push(
        icon(WidgetIcons::pick_or(|i| i.chevron_right, '>'))
            .size(14.0)
            .color(colors().text_tertiary)
            .build(),
    );

    let row = View::new()
        .style(
            Style::new()
                .row()
                .align(AlignItems::Center)
                .width_percent(100.0)
                .gap(Space::Sm)
                .min_height(44.0),
        )
        .children(children);

    interactive_surface(row)
        .label(title)
        .selected(selected)
        .padding_vh(Space::Sm, Space::Md)
        .corner_radius(Radius::Md)
        .background(colors().surface)
        .on_click(on_click)
        .build()
}

/// A surface card wrapping content with padding and the theme's corner shape.
fn card(content: View) -> View {
    panel()
        .padding(Space::Md)
        .corner_radius(Radius::Lg)
        .build(vec![content])
        .with_style(|s| s.width_percent(100.0))
}
