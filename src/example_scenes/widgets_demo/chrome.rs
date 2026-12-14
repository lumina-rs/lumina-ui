//! The gallery's shared chrome: the screen scaffold, the nav bar, the index
//! grid, the section drawer, and the specimen card every widget sits in.

use lumina::{
    AlignItems, Color, JustifyContent, Key, Modifier, Radius, Role, Shortcut, Style, StyleOverride,
    Transition, View,
};

use super::{Route, SECTIONS, WidgetsDemoState, route_title, section_body};
use crate::example_scenes::themes::{GLASS_THEME_INDEX, THEME_NAMES};
use crate::layout::{divider, hstack, label, responsive_grid, spacer, vstack};
use crate::theme::{Space, SpacingScale, ThemeColors, ThemeContext};
use crate::widgets::{
    Badge, BadgeVariant, ButtonVariant, IconSource, badge, button, icon, icon_button, panel,
    scroll_view, select,
};
use crate::{WidgetIcons, page, safe_area_insets};

/// The gallery index caps wider than a section: it is a grid, not prose.
const GALLERY_MAX_WIDTH: f32 = 1040.0;
/// Section bodies cap at a comfortable reading measure for their captions.
const SECTION_MAX_WIDTH: f32 = 860.0;
/// Index cards below this width stack into fewer columns.
const CARD_MIN_WIDTH: f32 = 280.0;

// =============================================================================
// Screens
// =============================================================================

/// The index: a hero, then every section as a card.
pub(super) fn gallery_screen(state: &WidgetsDemoState, theme_index: usize) -> View {
    let cards = responsive_grid((0..SECTIONS.len()).map(|i| index_card(state, i)))
        .min_column_width(CARD_MIN_WIDTH)
        .gap(Space::Lg)
        .build();

    let body = vstack([hero(state), cards]).gap(Space::Xl).build();

    screen(
        state,
        menu_button(state),
        "Lumina UI",
        body,
        GALLERY_MAX_WIDTH,
        theme_index,
    )
}

/// One section: its blurb, its specimens, and a pager to the neighbours.
pub(super) fn section_screen(state: &WidgetsDemoState, index: usize, theme_index: usize) -> View {
    let Some(meta) = SECTIONS.get(index) else {
        return screen(
            state,
            back_button(state),
            "Not found",
            View::new(),
            SECTION_MAX_WIDTH,
            theme_index,
        );
    };

    let intro = vstack([
        label(meta.blurb).body().build(),
        label(meta.contents)
            .caption()
            .color(colors().text_tertiary)
            .build(),
    ])
    .gap(Space::Sm)
    .build();

    let body = vstack([intro, section_body(state, index), pager(state, index)])
        .gap(Space::Xl)
        .build();

    screen(
        state,
        back_button(state),
        meta.title,
        body,
        SECTION_MAX_WIDTH,
        theme_index,
    )
}

/// The screen scaffold every route shares: a pinned nav bar over a scrolling
/// page body.
///
/// The body scrolls rather than the whole screen, so the back affordance and
/// the theme picker stay reachable on a section taller than the window. The
/// app runner's own root scroll is switched off for this reason; the example's
/// `on_tick` / `after_layout` / `after_tick` callbacks drive
/// [`state.scroll`](WidgetsDemoState::scroll).
///
/// The scroll view sits *inside* [`page`], not around it: `page` fills the
/// space under the nav bar and bounds it, and the scroll view fills `page`.
/// Wrapping the other way round would leave `page` capped at one viewport with
/// the overflowing body squeezed into it instead of scrolling.
fn screen(
    state: &WidgetsDemoState,
    leading: View,
    title: &str,
    body: View,
    max_width: f32,
    theme_index: usize,
) -> View {
    // The scroll view's content node is a row, so the body has to claim the
    // width itself or it would size to its own content and sit narrower than
    // the page.
    let scrolling = scroll_view(body.with_style(|s| s.width_percent(100.0)))
        .controller(&state.scroll)
        .build();
    // Each screen paints its own backing rather than borrowing the root's: a
    // navigation transition composites two of them over each other, and a
    // screen you can see through double-exposes the one behind it. Under the
    // Glass theme that backing is the wallpaper itself — the surfaces above it
    // still have something vibrant to blur, and each screen carries its own
    // copy across the slide.
    let mut layers = Vec::with_capacity(3);
    if let Some(paper) = wallpaper(theme_index) {
        layers.push(paper);
    }
    layers.push(nav_bar(state, leading, title));
    layers.push(page(scrolling).max_width(max_width).build());

    View::new()
        .style(
            Style::new()
                .column()
                .gap(Space::Px(0.0))
                .width_percent(100.0)
                .height_percent(100.0)
                .background(colors().background),
        )
        .children(layers)
}

// =============================================================================
// Nav bar
// =============================================================================

/// Leading control, title, and the theme picker, over a hairline.
fn nav_bar(state: &WidgetsDemoState, leading: View, title: &str) -> View {
    let colors = colors();
    let sp = spacing();
    let safe = safe_area_insets();

    let bar = hstack([
        leading,
        label(title).subheading().build(),
        spacer().build(),
        theme_picker(state),
    ])
    .align(AlignItems::Center)
    .gap(Space::Md)
    .build()
    .key("gallery-nav-bar-row")
    .with_style(move |s| {
        s.width_percent(100.0)
            .background(colors.surface)
            .padding_edges(
                Space::Px(sp.md + safe.top),
                Space::Px(sp.lg + safe.right),
                Space::Md,
                Space::Px(sp.md + safe.left),
            )
    });

    vstack([bar, divider().build().key("gallery-nav-bar-divider")])
        .gap(Space::Px(0.0))
        .build()
        .key("gallery-nav-bar")
        .with_style(|s| s.width_percent(100.0).flex_shrink(0.0))
}

/// The theme picker — a `select` over [`THEME_NAMES`], bound to the same
/// choice ⌘/Ctrl-D cycles.
fn theme_picker(state: &WidgetsDemoState) -> View {
    select(&THEME_NAMES, &state.theme_choice, &state.theme_open)
        .build()
        .with_style(|s| s.width(140.0))
}

/// Opens the section drawer. Shown at the navigation root, where there is
/// nothing to go back to.
fn menu_button(state: &WidgetsDemoState) -> View {
    icon_button(widget_icon(|i| i.menu, '\u{2630}'), "Sections")
        .build()
        .on_click({
            let open = state.menu_open.clone();
            move || open.set(true)
        })
}

/// Pops one screen. Only built for routes that have somewhere to go back to.
fn back_button(state: &WidgetsDemoState) -> View {
    button("Gallery")
        .variant(ButtonVariant::Ghost)
        .icon(widget_icon(|i| i.arrow_left, '\u{2039}'))
        .build()
        .on_click({
            let nav = state.nav.clone();
            move || {
                nav.back();
            }
        })
}

// =============================================================================
// Index
// =============================================================================

/// The index hero: what this is, and how big it is.
fn hero(state: &WidgetsDemoState) -> View {
    let counts = hstack([
        stat(badge(format!("{} sections", SECTIONS.len()))),
        stat(badge("30+ widgets").variant(BadgeVariant::Info)),
        stat(badge(format!("{} themes", THEME_NAMES.len())).variant(BadgeVariant::Success)),
    ])
    .gap(Space::Md)
    .build();

    vstack([
        label("Widget Gallery").title().build(),
        label(
            "Every widget in the toolkit, grouped by what it does. Open a section to \
             try it — everything on screen is live and bound to real state.",
        )
        .body()
        .color(colors().text_secondary)
        .build(),
        counts,
        theme_hint(state),
    ])
    .gap(Space::Md)
    .build()
}

/// Builds a badge into the hero's stat row.
fn stat(badge: Badge) -> View {
    badge.build()
}

/// The one line of instruction the gallery needs.
fn theme_hint(state: &WidgetsDemoState) -> View {
    let name = THEME_NAMES
        .get(state.theme_index())
        .copied()
        .unwrap_or_default();
    let cycle = Shortcut::new(Modifier::Primary, Key::D).display();
    let jump_start = Shortcut::new(Modifier::Primary, Key::Num1).display();
    let quit = Shortcut::new(Modifier::Primary, Key::Q).display();
    label(format!(
        "Showing the {name} theme — switch in the top right or press {cycle}  ·  \
         {jump_start}–0: Jump section  ·  {quit}: Quit"
    ))
    .caption()
    .build()
}

/// One section as a card: icon tile, title, blurb, and what is inside.
fn index_card(state: &WidgetsDemoState, index: usize) -> View {
    let colors = colors();
    let Some(meta) = SECTIONS.get(index) else {
        return View::new();
    };

    let tile = View::new()
        .style(
            Style::new()
                .size(40.0, 40.0)
                .align(AlignItems::Center)
                .justify(JustifyContent::Center)
                .background(colors.primary.with_alpha(0.12))
                .corner_radius(Radius::Md),
        )
        .child(
            icon(section_icon(index))
                .size(20.0)
                .color(colors.primary)
                .build(),
        );

    let content = vstack([
        tile,
        label(meta.title).heading().build(),
        label(meta.blurb).caption().build(),
        spacer().build(),
        label(meta.contents)
            .caption()
            .color(colors.text_tertiary)
            .build(),
    ])
    .gap(Space::Sm)
    .build();

    // A flat surface tile, not a `panel()`: these ten sit at the base layer,
    // where depth belongs to the surface tier. (It is also what keeps the
    // index inside the compositor's backdrop-region budget — on the themes
    // whose panels blur, ten blurred cards is ten regions.)
    View::new()
        .style(
            Style::new()
                .column()
                .width_percent(100.0)
                .height_percent(100.0)
                .padding(Space::Lg)
                .background(colors.surface)
                .corner_radius(Radius::Lg)
                .border(1.0, colors.border),
        )
        .child(content)
        // A card is a large click target with no chrome of its own; the lift
        // is what says it is pressable.
        .hover_style(
            StyleOverride::new()
                .background(colors.surface_elevated)
                .translation(0.0, -2.0),
        )
        .transition(Transition::SNAPPY)
        .role(Role::Button)
        .label(meta.title)
        .on_click({
            let nav = state.nav.clone();
            move || nav.push(Route::Section(index))
        })
}

/// Previous / next section, replacing the top of the stack so paging sideways
/// never deepens the history.
fn pager(state: &WidgetsDemoState, index: usize) -> View {
    let last = SECTIONS.len() - 1;
    let previous = if index == 0 { last } else { index - 1 };
    let next = if index == last { 0 } else { index + 1 };

    let step = |target: usize, text: String| {
        button(text)
            .variant(ButtonVariant::Ghost)
            .build()
            .on_click({
                let nav = state.nav.clone();
                move || nav.replace_top(Route::Section(target))
            })
    };

    hstack([
        step(
            previous,
            format!("‹  {}", route_title(&Route::Section(previous))),
        ),
        spacer().build(),
        step(next, format!("{}  ›", route_title(&Route::Section(next)))),
    ])
    .gap(Space::Md)
    .build()
    .with_style(|s| s.width_percent(100.0))
}

// =============================================================================
// Drawer
// =============================================================================

/// The section list, reachable from the root screen's menu button or by
/// swiping in from the leading edge.
pub(super) fn sections_drawer(state: &WidgetsDemoState) -> View {
    let colors = colors();
    let sp = spacing();
    let safe = safe_area_insets();

    let current = match state.nav.top() {
        Some(Route::Section(i)) => Some(i),
        _ => None,
    };

    let rows = (0..SECTIONS.len()).map(|i| drawer_row(state, i, current == Some(i)));

    let mut children = vec![label("Sections").heading().build()];
    children.extend(rows);

    vstack(children)
        .gap(Space::Xs)
        .build()
        .with_style(move |s| {
            s.width_percent(100.0)
                .height_percent(100.0)
                .background(colors.surface)
                .padding_edges(
                    Space::Px(sp.xxl + safe.top),
                    Space::Md,
                    Space::Px(sp.lg + safe.bottom),
                    Space::Px(sp.md + safe.left),
                )
        })
}

/// One drawer row. Selecting a section from here is a lateral move: the stack
/// is reset to the gallery and the section pushed on top of it.
fn drawer_row(state: &WidgetsDemoState, index: usize, current: bool) -> View {
    let colors = colors();
    let Some(meta) = SECTIONS.get(index) else {
        return View::new();
    };

    let background = if current {
        colors.selection
    } else {
        Color::TRANSPARENT
    };

    hstack([
        icon(section_icon(index))
            .size(16.0)
            .color(if current {
                colors.primary
            } else {
                colors.text_secondary
            })
            .build(),
        label(meta.title).body().build(),
    ])
    .align(AlignItems::Center)
    .gap(Space::Md)
    .build()
    .with_style(move |s| {
        s.width_percent(100.0)
            .padding_vh(Space::Md, Space::Md)
            .background(background)
            .corner_radius(Radius::Md)
    })
    .hover_style(StyleOverride::new().background(colors.hover_overlay))
    .role(Role::Button)
    .label(meta.title)
    .on_click({
        let nav = state.nav.clone();
        let open = state.menu_open.clone();
        move || {
            open.set(false);
            nav.pop_to_root();
            nav.push(Route::Section(index));
        }
    })
}

// =============================================================================
// Specimens
// =============================================================================

/// One widget on display: a titled card with a caption saying what to look for.
pub(super) fn specimen(title: &str, caption: &str, content: View) -> View {
    let heading = vstack([
        label(title).subheading().build(),
        label(caption).caption().build(),
    ])
    .gap(Space::Xs)
    .build();

    panel()
        .padding(Space::Lg)
        .corner_radius(Radius::Lg)
        .build(vec![
            vstack([heading, content])
                .gap(Space::Lg)
                .build()
                .with_style(|s| s.width_percent(100.0)),
        ])
        .with_style(|s| s.width_percent(100.0))
}

/// Stacks a section's specimens with the gap that separates cards.
pub(super) fn specimens(cards: impl IntoIterator<Item = View>) -> View {
    vstack(cards)
        .gap(Space::Lg)
        .build()
        .with_style(|s| s.width_percent(100.0))
}

/// A labelled cell inside a specimen — the caption/control pair that recurs
/// wherever several variants of one widget sit side by side.
pub(super) fn cell(caption: &str, content: View) -> View {
    vstack([label(caption).caption().build(), content])
        .gap(Space::Sm)
        .build()
}

/// A row of controls, left-aligned and content-sized.
///
/// A specimen's content column is full-width so tables and toolbars fill it,
/// which would otherwise stretch a lone button across the card. The trailing
/// spacer absorbs the width instead.
pub(super) fn actions(controls: impl IntoIterator<Item = View>) -> View {
    let mut children: Vec<View> = controls.into_iter().collect();
    children.push(spacer().build());
    hstack(children)
        .align(AlignItems::Center)
        .gap(Space::Md)
        .build()
        .with_style(|s| s.width_percent(100.0))
}

/// A flat content block one surface tier up — for the inner surfaces inside a
/// specimen, where a second blurred `panel()` would be both visually noisy and
/// a second backdrop region.
pub(super) fn tile(content: View) -> View {
    let colors = colors();
    View::new()
        .style(
            Style::new()
                .column()
                .width_percent(100.0)
                .padding(Space::Lg)
                .background(colors.background)
                .corner_radius(Radius::Md)
                .border(1.0, colors.border),
        )
        .child(content)
}

/// A muted line of running commentary under a specimen's controls.
pub(super) fn note(text: impl Into<String>) -> View {
    label(text).caption().color(colors().text_tertiary).build()
}

// =============================================================================
// Icons and wallpaper
// =============================================================================

/// The ambient theme's spacing scale.
///
/// Every token accessor here clones the small value struct rather than holding
/// a borrow of the theme `Rc`, so a builder can read spacing, colors, and radii
/// in any order without threading one binding through the whole function.
pub(super) fn spacing() -> SpacingScale {
    *ThemeContext::current_theme().spacing()
}

/// The ambient theme's palette.
pub(super) fn colors() -> ThemeColors {
    ThemeContext::current_theme().colors().clone()
}

/// Resolves an icon from the ambient set, falling back to a glyph when no icon
/// set is installed (headless tests, SVG-less builds).
pub(super) fn widget_icon(pick: impl Fn(&WidgetIcons) -> IconSource, fallback: char) -> IconSource {
    match WidgetIcons::current() {
        Some(icons) => pick(&icons),
        None => IconSource::glyph(fallback),
    }
}

/// The glyph each section falls back to when no icon set is installed.
const SECTION_GLYPHS: [char; 10] = [
    '\u{25CF}', '\u{2713}', '\u{2261}', '\u{25D0}', '\u{2192}', '\u{2139}', '\u{25A6}', '\u{25A3}',
    '\u{2751}', '\u{00C6}',
];

/// The icon that stands for a section, on its card and in the drawer.
fn section_icon(index: usize) -> IconSource {
    let fallback = SECTION_GLYPHS.get(index).copied().unwrap_or('\u{25CF}');
    widget_icon(
        |i| match index {
            0 => i.plus,
            1 => i.checkmark,
            2 => i.document,
            3 => i.filter,
            4 => i.arrow_right,
            5 => i.info,
            6 => i.grid_view,
            7 => i.sidebar,
            8 => i.external_link,
            9 => i.document,
            _ => i.document,
        },
        fallback,
    )
}

/// The wallpaper a theme wants behind its screens, if any.
///
/// Backdrop blur needs something vibrant to sample: over a flat background it
/// collapses into a flat tint and the effect is invisible. Only a theme whose
/// *page* is meant to sit on a desktop asks for one — a theme that merely owns
/// a glass material does not, since a light window body behind it is exactly
/// what makes the blur invisible.
pub(super) fn wallpaper(theme_index: usize) -> Option<View> {
    match theme_index {
        GLASS_THEME_INDEX => Some(glass_wallpaper()),
        _ => None,
    }
}

/// The gradient wallpaper behind the Glass theme.
///
/// Absolute and `pointer_events(false)`, so it never intercepts a click.
fn glass_wallpaper() -> View {
    // Indigo → orange diagonal sweep: dim enough that foreground glass and
    // white text still read, saturated enough that the blur shows movement.
    View::new().style(
        Style::new()
            .absolute()
            .top(0.0)
            .left(0.0)
            .fill()
            .gradient(Color::hex(0x1E1B4B), Color::hex(0xC2410C))
            .gradient_angle_degrees(135.0)
            .pointer_events(false),
    )
}
