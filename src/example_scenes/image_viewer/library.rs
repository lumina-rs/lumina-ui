//! The library pane: every photograph as a tile in a reflowing grid.

use std::sync::Arc;

use lumina::{
    AccessibilityAttrs, AlignItems, CursorStyle, EventResult, ImageFit, Key, KeyEvent, Position,
    Radius, Role, Style, StyleOverride, View,
};

use crate::layout::label;
use crate::theme::{Space, TextTier, Theme, ThemeContext};
use crate::widgets::{ListItem, RowExtent, image_bytes, virtual_list};

use super::state::{Photo, ViewerState};

/// The pane's key: what the measured-size registry reports on, what carries
/// the focus ring, and what takes the keyboard back when a photograph closes.
pub(super) const PANE_KEY: &str = "library";

/// A tile is never narrower than this before the grid drops a column. Tuned
/// as a multiple of the theme's largest spacing step so a dense theme packs
/// more of them in, and floored at the theme's minimum target size because a
/// tile is a click target.
/// The grid's inset from the pane's edges. The toolbar lines its text up on
/// it, so the bar and the first column share a left edge.
pub(super) const PANE_PADDING: Space = Space::Lg;

fn min_tile(theme: &dyn Theme) -> f32 {
    (theme.spacing().xxl * 5.0).max(theme.density().min_target_size)
}

/// How many columns fit in `content_width`, given `gap` between them.
///
/// The `+ gap` on both sides is the trailing gap a column does not need: `n`
/// columns cost `n * min_tile + (n - 1) * gap`, which rearranges to
/// `(content_width + gap) / (min_tile + gap)`.
pub fn columns(content_width: f32, min_tile: f32, gap: f32) -> usize {
    if content_width <= 0.0 || min_tile <= 0.0 {
        return 1;
    }
    (((content_width + gap) / (min_tile + gap)).floor() as usize).max(1)
}

/// The width each of `columns` tiles gets, with `gap` between them.
pub fn tile_width(content_width: f32, columns: usize, gap: f32) -> f32 {
    let columns = columns.max(1) as f32;
    ((content_width - gap * (columns - 1.0)) / columns).max(1.0)
}

/// Where `key` moves a selection that is on `current`, or `None` if the key
/// is not one the grid navigates by.
///
/// Left and Right run through the library in order, so they wrap between
/// rows — the order the eye reads and the order Enter would open. Up and Down
/// move by a column count and stop at the edges rather than wrapping, because
/// a vertical move that jumped rows would lose the reader's place. Down from
/// the last full row lands on the last photograph even when that changes
/// column: it is the nearest thing below.
pub fn moved(current: usize, key: &Key, columns: usize, len: usize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let last = len - 1;
    let columns = columns.max(1);
    Some(match key {
        Key::Right => (current + 1).min(last),
        Key::Left => current.saturating_sub(1),
        Key::Down => (current + columns).min(last),
        Key::Up if current >= columns => current - columns,
        Key::Up => current,
        Key::Home => 0,
        Key::End => last,
        _ => return None,
    })
}

/// Builds the library pane.
///
/// The grid is a virtualized list of rows, not a `grid_columns` track list.
/// The track list is one line and would be the obvious choice — but it builds
/// a view for every photograph, and this pane has to hold a folder someone
/// actually has. Rows of tiles cost the column arithmetic below and window
/// like any other list.
pub fn library(state: &ViewerState) -> View {
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();
    let gap = theme.tokens().space(Space::Md);
    let pad = theme.tokens().space(PANE_PADDING);
    let radius = theme.radii().lg;
    // A cell is the plate plus the name under it, and the row has to be told
    // that height: a virtualized list windows on an extent it is given, not
    // one it measures.
    let caption = caption_height(&*theme);

    // Layout measures the pane one frame after the build that needs its
    // width, so the first build seeds from the window — which is what the
    // pane fills — and every build after reads what layout granted. Tracked,
    // so a resize re-runs this build with a new column count.
    let measured = state.pane();
    if measured.get_untracked().width <= 0.0 {
        measured.set_quiet(crate::viewport().get_untracked());
    }
    crate::register_measured_size(PANE_KEY, measured);

    // The key is on the pane itself, so the measurement is the whole pane;
    // the grid pads inside it, and the tiles get what is left.
    let content_width = (measured.get().width - 2.0 * pad).max(0.0);
    let cols = columns(content_width, min_tile(&*theme), gap);
    let tile = tile_width(content_width, cols, gap);
    state.set_columns(cols);

    let photos = state.photos();
    let rows: Vec<ListItem<Row>> = (0..photos.len().div_ceil(cols))
        .map(|row| {
            let start = row * cols;
            ListItem::new(
                row as u64,
                Row {
                    start,
                    end: (start + cols).min(photos.len()),
                },
            )
        })
        .collect();

    let selected = state.selected().get();
    let total = photos.len();
    let grid = virtual_list(state.grid(), rows, {
        let photos = photos.clone();
        let state = state.clone();
        move |_, row| {
            let cells = photos[row.data.start..row.data.end]
                .iter()
                .enumerate()
                .map(|(offset, item)| {
                    tile_view(
                        &state,
                        item,
                        row.data.start + offset,
                        total,
                        tile,
                        radius,
                        selected == Some(item.id),
                        &*ThemeContext::current_theme(),
                    )
                })
                .collect::<Vec<_>>();
            // Tiles sit at the top of their band, so the row's extra height
            // reads as the gap below the row rather than as half a gap above
            // and below it.
            View::new()
                .style(
                    Style::new()
                        .row()
                        .gap(Space::Px(gap))
                        .align(AlignItems::Start),
                )
                .children(cells)
        }
    })
    .key("library-grid")
    .extent(RowExtent::Fixed(tile + caption + gap))
    // The pane's padding belongs to the grid's content, not to the wrapper
    // around it: the viewport clips along its own edge, and a wrapper's
    // padding would leave that edge lying on the tiles — cutting the
    // selection ring and the hover lift off the first row and the end
    // columns.
    .content_padding(pad)
    // The pane navigates by the keys the viewport would scroll by, and
    // scrolls through its selection instead.
    .keyboard_scroll(false)
    .build();

    // A file dragged over the window lands in this pane, and the reader has
    // no other way to tell the viewer will take it. Tracked: the drag's
    // arrival and departure both rebuild.
    let mut pane_style = Style::new()
        .column()
        .fill()
        .background(colors.background)
        .position(Position::Relative);
    if state.drop_target().get() {
        pane_style = pane_style
            .outline(2.0, colors.primary)
            .outline_offset(-2.0)
            .background(colors.primary.with_alpha(0.06));
    }

    // The focusable wrapper carries the keyboard model: keys reach it from a
    // focused tile as well as when it holds focus itself.
    View::new()
        .key(PANE_KEY)
        .style(pane_style)
        .child(grid)
        .role(Role::List)
        .label(format!("Library, {total} photographs"))
        .focusable(true)
        .focused_style(
            StyleOverride::new()
                .outline(2.0, colors.focus_ring)
                .outline_offset(-2.0),
        )
        .on_key_down({
            let state = state.clone();
            move |event| {
                let KeyEvent::Down { key, .. } = event else {
                    return EventResult::Propagate;
                };
                let photos = state.photos();
                let current = state
                    .selected()
                    .get_untracked()
                    .and_then(|id| state.index_of(id));
                let Some(target) = moved(current.unwrap_or(0), key, cols, photos.len()) else {
                    // Open and clear act on a selection; without one they
                    // are not the pane's, so a focused tile's Space still
                    // selects it and Escape reaches the app.
                    return match key {
                        Key::Enter | Key::Space if current.is_some() => {
                            state.open_selected();
                            EventResult::Consume
                        }
                        Key::Escape if current.is_some() => {
                            state.selected().set(None);
                            EventResult::Consume
                        }
                        _ => EventResult::Propagate,
                    };
                };
                // With nothing selected, the first arrow selects where it
                // would have started rather than moving away from it.
                let target = if current.is_none() { 0 } else { target };
                state.select_index(target, cols);
                EventResult::Consume
            }
        })
}

/// How much taller a cell is than its plate: the name under it, and the step
/// of space between the two.
fn caption_height(theme: &dyn Theme) -> f32 {
    theme.text_style(TextTier::Caption).line_height + theme.tokens().space(Space::Xs)
}

/// The shared-element id a photograph flies under, tying its tile here to
/// the image in the detail pane.
pub(super) fn hero_id(id: u64) -> String {
    format!("photo-{id}")
}

/// One row of the grid: the half-open range of photographs it holds.
#[derive(Debug, Clone)]
struct Row {
    start: usize,
    end: usize,
}

/// One photograph as a square plate with its name under it.
///
/// The name is not decoration: the library sorts by it, and a grid of
/// untitled crops gives the reader no way to see what that control did. It
/// is also how someone finds the photograph they came for without opening
/// three of them.
#[allow(clippy::too_many_arguments)]
fn tile_view(
    state: &ViewerState,
    item: &ListItem<Photo>,
    index: usize,
    total: usize,
    size: f32,
    radius: f32,
    selected: bool,
    theme: &dyn Theme,
) -> View {
    let colors = theme.colors();
    let photo = &item.data;

    let mut plate_style = Style::new()
        .size(size, size)
        .corner_radius(Radius::Px(radius))
        // What shows while the decode is in flight. Not a pulsing skeleton:
        // the wait here is a frame or two of a worker thread, not a network
        // round trip, and a pulse that starts and stops that fast reads as a
        // flicker. A placeholder tone that the photograph simply replaces is
        // the honest shape of this wait.
        .background(colors.text.with_alpha(0.08))
        .flex_shrink(0.0);
    if selected {
        plate_style = plate_style.outline(2.0, colors.primary).outline_offset(2.0);
    }

    // The plate alone carries the key and the shared-element id: it is what
    // flies into the detail pane, and the detail pane has no caption for the
    // name to land on.
    let plate = View::new()
        .key(format!("photo-{}", item.id))
        .transition_id(hero_id(item.id))
        .style(plate_style)
        .child(
            image_bytes(Arc::clone(&photo.bytes))
                .alt(photo.name.clone())
                .fit(ImageFit::Cover)
                .width(size)
                .height(size)
                .corner_radius(radius)
                .build()
                .key(format!("photo-{}-image", item.id)),
        );

    // Truncated, not wrapped: a second line would push the row off the
    // extent the list was given, and every cell in the grid has to be the
    // same height.
    let caption = label(&photo.name)
        .caption()
        .truncate()
        .centered()
        .build()
        .with_style(move |s| s.width(size).flex_shrink(0.0));

    View::new()
        .style(
            Style::new()
                .column()
                .width(size)
                .gap(Space::Xs)
                .flex_shrink(0.0)
                // A tile opens the photograph, so it reads as something to
                // click rather than a picture that happens to lift on hover.
                .cursor(CursorStyle::Pointer),
        )
        .children(vec![plate, caption])
        // A photograph is not a surface, so the theme's hover tint has
        // nothing to tint — the image covers the background it would change.
        // The cell lifts instead, which reads on any picture.
        .hover_style(StyleOverride::new().subtree_scale(1.03))
        .accessibility(
            AccessibilityAttrs::new()
                .role(Role::ListItem)
                .label(format!(
                    "{}, {} by {}, {} of {}",
                    photo.name,
                    photo.size.0,
                    photo.size.1,
                    index + 1,
                    total
                ))
                .selected(selected),
        )
        .on_click({
            let selection = state.selected().clone();
            let id = item.id;
            move || selection.set(Some(id))
        })
        .on_double_click({
            let state = state.clone();
            let id = item.id;
            move |_| {
                state.selected().set(Some(id));
                state.open_selected();
                EventResult::Consume
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    // ==================== Column arithmetic ====================

    #[test]
    fn columns_fill_the_pane_exactly() {
        // Three 100px tiles and the two gaps between them.
        assert_eq!(columns(320.0, 100.0, 10.0), 3);
    }

    #[test]
    fn one_pixel_short_drops_a_column() {
        assert_eq!(columns(319.0, 100.0, 10.0), 2);
    }

    #[test]
    fn a_pane_narrower_than_a_tile_still_shows_one() {
        assert_eq!(columns(50.0, 100.0, 10.0), 1);
    }

    /// The first build runs before layout has measured anything.
    #[test]
    fn an_unmeasured_pane_shows_one_column() {
        assert_eq!(columns(0.0, 100.0, 10.0), 1);
    }

    #[test]
    fn tiles_and_gaps_fill_the_pane() {
        let cols = columns(1000.0, 160.0, 12.0);
        let tile = tile_width(1000.0, cols, 12.0);
        let used = tile * cols as f32 + 12.0 * (cols - 1) as f32;
        assert!(
            (used - 1000.0).abs() < 0.01,
            "{cols} tiles of {tile} = {used}"
        );
    }

    #[test]
    fn a_single_column_takes_the_whole_pane() {
        assert_eq!(tile_width(400.0, 1, 12.0), 400.0);
    }

    // ==================== Selection movement ====================

    #[test]
    fn horizontal_movement_runs_through_the_library_in_order() {
        // Last of a row, so the wrap is the interesting half.
        assert_eq!(moved(3, &Key::Right, 4, 12), Some(4));
        assert_eq!(moved(4, &Key::Left, 4, 12), Some(3));
    }

    #[test]
    fn horizontal_movement_stops_at_the_ends() {
        assert_eq!(moved(11, &Key::Right, 4, 12), Some(11));
        assert_eq!(moved(0, &Key::Left, 4, 12), Some(0));
    }

    #[test]
    fn vertical_movement_keeps_the_column() {
        assert_eq!(moved(6, &Key::Down, 4, 12), Some(10));
        assert_eq!(moved(6, &Key::Up, 4, 12), Some(2));
    }

    #[test]
    fn the_first_row_has_nothing_above_it() {
        assert_eq!(moved(2, &Key::Up, 4, 12), Some(2));
    }

    /// Down from a full row into a short one lands on the last photograph,
    /// which is the nearest thing below even though it changes column.
    #[test]
    fn down_from_the_last_full_row_lands_on_the_last_photograph() {
        assert_eq!(moved(7, &Key::Down, 4, 10), Some(9));
    }

    #[test]
    fn home_and_end_reach_the_ends() {
        assert_eq!(moved(5, &Key::Home, 4, 12), Some(0));
        assert_eq!(moved(5, &Key::End, 4, 12), Some(11));
    }

    #[test]
    fn an_empty_library_navigates_nowhere() {
        assert_eq!(moved(0, &Key::Down, 4, 0), None);
    }

    /// Keys the grid does not navigate by fall through to whatever else
    /// wants them.
    #[test]
    fn an_unrelated_key_is_not_claimed() {
        assert_eq!(moved(0, &Key::Tab, 4, 12), None);
    }
}
