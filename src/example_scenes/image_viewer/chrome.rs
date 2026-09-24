//! The toolbar across the top and the info panel down the side.

use lumina::{AlignItems, Role, View};

use crate::WidgetIcons;
use crate::example_scenes::themes::THEME_NAMES;
use crate::layout::{Divider, label, vstack};
use crate::theme::{Space, TextTier, ThemeContext};
use crate::widgets::{IconSource, ToolbarItem, ToolbarPriority, menu_item, toolbar};

use super::library;
use super::navigator;

use super::detail;
use super::state::{Photo, Sort, ViewerState};

/// How wide the zoom readout is held, in logical pixels. Enough for "800%",
/// so the percentage changing width does not shuffle the controls beside it.
const ZOOM_READOUT_WIDTH: f32 = 48.0;

/// How wide the info panel is, in logical pixels.
const PANEL_WIDTH: f32 = 260.0;

/// Builds the toolbar for whichever pane is showing.
///
/// The two panes get different bars rather than one bar with the other
/// pane's controls left standing. A sort order and a library count describe
/// nothing the reader of a single photograph can act on, and leaving the
/// sort control up while a photograph fills the window puts the loudest
/// thing on screen in service of a pane that is not there — while the one
/// fact that matters, which photograph this is, appears nowhere.
pub fn toolbar_view(state: &ViewerState, open: Option<&Photo>) -> View {
    let (items, overflow) = match open {
        Some(photo) => (detail_items(state, photo), state.detail_bar()),
        None => (library_items(state), state.library_bar()),
    };
    // The bar's first word sits on the grid's first column, not a few pixels
    // before it; the detail bar keeps the same inset so the way back does
    // not jump when the pane changes.
    toolbar(items)
        .overflow(overflow)
        .content_inset(library::PANE_PADDING)
        .build()
}

/// The bar over the library: what to open, how to order it, what the viewer
/// wears, how much there is.
///
/// The two file actions are absent rather than disabled where they cannot
/// work. A disabled control says "not now"; these can never become enabled on
/// the web, and a permanent "not now" is a lie about the platform.
fn library_items(state: &ViewerState) -> Vec<ToolbarItem> {
    let mut items = Vec::new();

    #[cfg(all(feature = "file-dialogs", not(target_arch = "wasm32")))]
    {
        items.push(open_files_item(state));
        items.push(open_folder_item(state));
        items.push(ToolbarItem::Separator);
    }

    // The axis is named in words: a select's trigger shows its current
    // *value*, so a bare trigger reading "Name" says nothing about what
    // changing it does, and the icon set's sort glyphs are column-header
    // direction arrows, which beside the trigger's own chevron read as two
    // controls.
    items.push(sort_item(state));
    items.push(ToolbarItem::Separator);
    items.push(theme_item(state));
    items.push(ToolbarItem::Spacer);
    // The count is the first thing a narrow bar drops: the grid below says
    // the same thing, and no control depends on it.
    items.push(ToolbarItem::label(count_text(state)).priority(ToolbarPriority::Low));
    items.push(info_item(state));

    items
}

/// The bar over one photograph: the way out, which photograph this is, the
/// way to its neighbours, and the zoom.
///
/// Every one of these has a key as well, and its tooltip names the key. The
/// pointer path is the one that has to exist: a detail view is somewhere the
/// viewer goes, and plenty of people browse a photo library with one hand on
/// the mouse and never learn a key they were not shown.
fn detail_items(state: &ViewerState, photo: &Photo) -> Vec<ToolbarItem> {
    let index = state.open().get().and_then(|id| state.index_of(id));
    let last = state.photos().len().saturating_sub(1);

    let size = state.detail_pane().get();
    let pane = (size.width, size.height);
    let zoom = state.zoom().get();
    let (min_zoom, max_zoom) = detail::zoom_bounds(photo.size, pane);

    let percent = detail::zoom_percent(photo.size, pane, zoom);

    // The theme's set, so a theme that restyles widget chrome restyles these
    // too; a build without `svg` has no set, and glyphs stand in. The zoom
    // pair is `minus`/`plus` and not the two magnifier icons: at 18px a
    // magnifier-with-minus and a magnifier-with-plus are the same shape, and
    // the readout between them already says which axis this is. Their labels
    // still say "Zoom".
    let icons = ThemeContext::current_theme().widget_icons();
    let art = |pick: fn(&WidgetIcons) -> IconSource, glyph: char| {
        icons.map_or_else(|| IconSource::glyph(glyph), |icons| pick(&icons))
    };

    let step = |factor: f32| {
        let state = state.clone();
        let photo_size = photo.size;
        move || {
            let zoom = state.zoom().get_untracked() * factor;
            state.set_zoom(zoom, (0.0, 0.0), photo_size, pane);
        }
    };

    vec![
        ToolbarItem::icon(art(|i| i.arrow_left, '\u{2190}'), "Back to the library", {
            let state = state.clone();
            move || state.close()
        })
        .with_tooltip("Back to the library (Esc)"),
        ToolbarItem::Custom(title_label(&photo.name)),
        stepper(
            art(|i| i.chevron_left, '\u{2039}'),
            "Previous photograph",
            "Previous photograph (Left)",
            index.is_some_and(|i| i > 0),
            state,
            -1,
        ),
        stepper(
            art(|i| i.chevron_right, '\u{203A}'),
            "Next photograph",
            "Next photograph (Right)",
            index.is_some_and(|i| i < last),
            state,
            1,
        ),
        ToolbarItem::Separator,
        zoom_item(
            art(|i| i.minus, '\u{2212}'),
            "Zoom out",
            "Zoom out (-)",
            zoom > min_zoom,
            step(1.0 / ZOOM_STEP),
        ),
        ToolbarItem::Custom(zoom_readout(percent)),
        zoom_item(
            art(|i| i.plus, '+'),
            "Zoom in",
            "Zoom in (+)",
            zoom < max_zoom,
            step(ZOOM_STEP),
        ),
        fit_item(state, photo, pane, zoom),
        ToolbarItem::Separator,
        // Theme and Info are the app's own, not the pane's, so they sit in
        // the same place on both bars.
        theme_item(state),
        info_item(state),
    ]
}

/// What a click of the zoom controls multiplies by — the step the keyboard
/// takes, so the two agree.
const ZOOM_STEP: f32 = detail::ZOOM_STEP;

/// One of the photograph-stepping chevrons, disabled at the end it runs into
/// rather than sitting there doing nothing when clicked.
fn stepper(
    art: IconSource,
    label: &str,
    tooltip: &str,
    enabled: bool,
    state: &ViewerState,
    delta: isize,
) -> ToolbarItem {
    let item = if enabled {
        let state = state.clone();
        ToolbarItem::icon(art, label, move || state.step_open(delta))
    } else {
        ToolbarItem::icon_disabled(art, label)
    };
    item.with_tooltip(tooltip)
}

/// One of the zoom steppers, disabled at the end of its range.
fn zoom_item(
    art: IconSource,
    label: &str,
    tooltip: &str,
    enabled: bool,
    on_click: impl Fn() + 'static,
) -> ToolbarItem {
    let item = if enabled {
        ToolbarItem::icon(art, label, on_click)
    } else {
        ToolbarItem::icon_disabled(art, label)
    };
    item.with_tooltip(tooltip)
}

/// The control that puts a zoomed photograph back in the window.
///
/// Stepping out with `−` does not always arrive here: the floor is whichever
/// of fitting and the photograph's own pixels shows more, so a photograph
/// smaller than the pane bottoms out below fitting rather than at it.
fn fit_item(state: &ViewerState, photo: &Photo, pane: (f32, f32), zoom: f32) -> ToolbarItem {
    let fitted = (zoom - 1.0).abs() < 1e-4;
    let item = if fitted {
        ToolbarItem::text_disabled("Fit")
    } else {
        let state = state.clone();
        let photo_size = photo.size;
        ToolbarItem::text("Fit", move || {
            state.set_zoom(1.0, (0.0, 0.0), photo_size, pane)
        })
    };
    item.with_tooltip("Fit to the window (0)")
}

/// The info toggle, which both panes carry: it describes the open
/// photograph, or the selected one back in the library.
fn info_item(state: &ViewerState) -> ToolbarItem {
    let open = state.info_open().get();
    ToolbarItem::text("Info", {
        let state = state.clone();
        move || state.toggle_info()
    })
    .toggled(open)
    .with_tooltip("Photograph information (I)")
    // The control the bar is there for: it folds last.
    .priority(ToolbarPriority::High)
}

/// Which photograph this is, beside the way back to the others.
///
/// It is the bar's flexible space as well as its title, so it takes the gap
/// between the back button and the controls instead of sitting next to a
/// `Spacer` that would win the whole gap and leave the name at zero width —
/// an ellipsized label's min-content size is nothing, so it loses that race.
/// A filename is as long as someone's filename is, and the zoom controls are
/// not negotiable: past the width it has, the name truncates.
fn title_label(name: &str) -> View {
    label(name)
        .tier(TextTier::Callout)
        .truncate()
        .build()
        .with_style(|s| s.flex_grow(1.0).flex_shrink(1.0).min_width(0.0))
}

/// The zoom, as a share of the photograph's own pixels.
fn zoom_readout(percent: f32) -> View {
    label(format!("{}%", percent.round() as i32))
        .tier(TextTier::Caption)
        .centered()
        .build()
        .with_style(|s| s.width(ZOOM_READOUT_WIDTH).flex_shrink(0.0))
}

/// How many photographs there are, for the toolbar's quiet right-hand end.
fn count_text(state: &ViewerState) -> String {
    match state.photos().len() {
        1 => "1 photograph".to_string(),
        n => format!("{n} photographs"),
    }
}

/// How the library is ordered.
fn sort_item(state: &ViewerState) -> ToolbarItem {
    let current = Sort::ALL
        .iter()
        .position(|s| *s == state.sort().get())
        .unwrap_or(0);
    // The signal is build-local because the authority is the viewer's own
    // `Sort`: the callback writes that, and the next build reseeds this from
    // it. What the item needs a signal for is the trigger's own display.
    let selected = lumina::Signal::new(Some(current));
    ToolbarItem::select("Sort", Sort::ALL.iter().map(|s| s.label()), &selected).on_change({
        let state = state.clone();
        move |index| {
            if let Some(sort) = Sort::ALL.get(index) {
                state.set_sort(*sort);
            }
        }
    })
}

/// Which theme the whole viewer wears.
///
/// On the library's bar only. The detail bar has no width to spare at the
/// window's minimum, and a photograph is looked at, not restyled; ⌘/Ctrl-D
/// cycles the theme from either pane.
fn theme_item(state: &ViewerState) -> ToolbarItem {
    let current = state.theme().get();
    let entries = THEME_NAMES
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let theme = state.theme().clone();
            // Every row carries a checkmark, set or not: a check column that
            // only exists on the chosen row indents that row alone.
            menu_item(*name)
                .checked(index == current)
                .action(move || theme.set(index))
                .into()
        })
        .collect();
    // The palette is chrome the crate ships, so a theme that installs no
    // icon set still gets the icon rather than a glyph its font may not hold.
    let source = ThemeContext::current_theme()
        .widget_icons()
        .map_or(IconSource::Svg(crate::icons::PALETTE_SVG), |set| {
            set.palette
        });
    ToolbarItem::menu(source, "Theme", entries).with_tooltip("Theme (T)")
}

/// The info panel: what the viewer knows about `described`, which is the
/// open photograph or the selected one back in the library.
///
/// While a photograph is `open` the panel leads with the navigator. The
/// library gets none: nothing is in view there, and a thumbnail with no
/// viewport on it is the selected tile again, smaller.
pub fn info_panel(state: &ViewerState, described: Option<&Photo>, open: Option<&Photo>) -> View {
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();
    let gap = theme.tokens().space(Space::Sm);
    let inset = theme.tokens().space(Space::Lg);

    let mut sections = Vec::new();
    if let Some(photo) = open {
        sections.push(navigator::navigator(
            state,
            photo,
            PANEL_WIDTH - 2.0 * inset,
        ));
    }

    let body = match described {
        Some(photo) => vstack([
            label(&photo.name).tier(TextTier::Subtitle).build(),
            Divider::new().build(),
            field(
                "Dimensions",
                &format!("{} × {}", photo.size.0, photo.size.1),
            ),
            field("Pixels", &megapixels(photo.size)),
            field("Size on disk", &bytes(photo.bytes.len())),
            field(
                "Where",
                &match &photo.path {
                    Some(path) => path.display().to_string(),
                    None => "Generated by the example".to_string(),
                },
            ),
        ])
        .gap(Space::Md)
        .build(),
        None => label("No photograph selected")
            .tier(TextTier::Caption)
            .build(),
    };

    sections.push(body);
    vstack(sections)
        .gap(Space::Lg)
        .build()
        .with_style(move |s| {
            s.width(PANEL_WIDTH)
                .flex_shrink(0.0)
                .padding(Space::Lg)
                .gap(Space::Px(gap))
                .background(colors.surface)
                .border_left(1.0, colors.divider)
        })
        .key("info-panel")
        .role(Role::Group)
        .label("Photograph information")
}

/// One labelled value, the label above its value so a long path wraps into
/// the panel rather than pushing it wider.
fn field(name: &str, value: &str) -> View {
    vstack([
        label(name).tier(TextTier::Caption).build(),
        label(value).tier(TextTier::Body).build(),
    ])
    .align(AlignItems::Start)
    .gap(Space::Xs)
    .build()
}

fn megapixels(size: (u32, u32)) -> String {
    let mp = size.0 as f64 * size.1 as f64 / 1_000_000.0;
    format!("{mp:.1} MP")
}

fn bytes(len: usize) -> String {
    const UNITS: [&str; 4] = ["B", "kB", "MB", "GB"];
    let mut value = len as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{len} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

// =============================================================================
// File actions
// =============================================================================

/// Opens one or more image files.
///
/// The dialog blocks the main thread, which is acceptable here for the same
/// reason it is in the glass workshop: the window does not paint while it is
/// up, and nothing in the viewer depends on continuous frames.
#[cfg(all(feature = "file-dialogs", not(target_arch = "wasm32")))]
fn open_files_item(state: &ViewerState) -> ToolbarItem {
    use lumina::{FileDialog, FileDialogConfig, FileFilter};

    let state = state.clone();
    ToolbarItem::text("Open…", move || {
        let config = FileDialogConfig::new()
            .title("Open photographs")
            .filter(FileFilter::new("Images", crate::widgets::IMAGE_EXTENSIONS));
        let paths = FileDialog::open_files(config);
        add_all(&state, &paths);
    })
}

/// Adds every image file directly inside a folder.
#[cfg(all(feature = "file-dialogs", not(target_arch = "wasm32")))]
fn open_folder_item(state: &ViewerState) -> ToolbarItem {
    use lumina::{FileDialog, FileDialogConfig};

    let state = state.clone();
    ToolbarItem::text("Folder…", move || {
        let config = FileDialogConfig::new().title("Open a folder of photographs");
        let Some(folder) = FileDialog::open_directory(config) else {
            return;
        };
        let Ok(entries) = std::fs::read_dir(&folder) else {
            FileDialog::error("Cannot read folder", &folder.display().to_string());
            return;
        };
        // Sorted, because a directory hands them back in whatever order the
        // filesystem please, and the ids that fall out of this are the
        // library's identity.
        let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        add_all(&state, &paths);
    })
}

/// Adds every path that is an image, and reports the ones that were not only
/// if none of them were — one summary for a folder of mixed contents beats a
/// dialog per stray file.
#[cfg(all(feature = "file-dialogs", not(target_arch = "wasm32")))]
fn add_all(state: &ViewerState, paths: &[std::path::PathBuf]) {
    use lumina::FileDialog;

    if paths.is_empty() {
        return;
    }
    let mut added = 0;
    let mut first_error = None;
    for path in paths {
        match state.add_file(path) {
            Ok(_) => added += 1,
            Err(e) if first_error.is_none() => {
                first_error = Some(format!("{}: {e}", path.display()))
            }
            Err(_) => {}
        }
    }
    if added == 0
        && let Some(error) = first_error
    {
        FileDialog::error("Nothing to open", &error);
    }
}
