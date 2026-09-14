//! Image viewer — a photo library that browses, not a widget catalogue.
//!
//! The library is a reflowing grid of square tiles over a virtualized list of
//! rows: the column count comes from the pane's measured width, so the grid
//! answers a window resize, and only the rows in view are built, so a folder
//! of ten thousand photographs costs what a screen of them costs.
//!
//! What the viewer holds is every photograph's *encoded* bytes. The engine
//! sizes each decode to the box the tile lands in and evicts the textures
//! behind it, so the resident cost of a large library is the files, not the
//! pixels. A viewer that decoded eagerly, or held what it decoded, would be
//! the same program and would not survive a real folder.
//!
//! It opens on twelve plates it draws itself — see [`samples`] for why it
//! ships no photographs.

mod chrome;
mod detail;
mod library;
mod samples;
mod state;

pub use detail::transform_driver;
pub use state::{Drag, Photo, ViewerState};

use lumina::{AlignItems, Style, View};

use crate::layout::hstack;

/// Builds the viewer. The caller owns the [`ViewerState`] so the interactive
/// binary and a headless test drive the same scene.
///
/// One photograph open replaces the library rather than covering it: the
/// detail pane is a place the viewer goes, not a layer over where it was, and
/// a library left built underneath would keep a screen of decoded thumbnails
/// resident for nothing.
pub fn scene(state: &ViewerState) -> View {
    let photos = state.photos();
    let shown = |id: Option<u64>| {
        id.and_then(|id| photos.iter().find(|item| item.id == id))
            .map(|item| (item.id, item.data.clone()))
    };

    let open = shown(state.open().get());
    let content: View = match &open {
        Some((id, photo)) => detail::detail(state, *id, photo),
        None => library::library(state),
    };

    // The info panel describes whatever the viewer is looking at: the open
    // photograph, or the selected one back in the library.
    let described = open.or_else(|| shown(state.selected().get()));
    let mut row = vec![content.with_style(|s| s.flex_grow(1.0).flex_shrink(1.0).min_width(0.0))];
    if state.info_open().get() {
        row.push(chrome::info_panel(
            described.as_ref().map(|(_, photo)| photo),
        ));
    }

    View::new()
        .style(Style::new().column().fill())
        .child(chrome::toolbar_view(state))
        .child(
            // Stretch, or the panes collapse to their content height and an
            // absolutely-positioned photograph renders in the middle of
            // nowhere. See docs/reference/LAYOUT_PATTERNS.md.
            hstack(row)
                .align(AlignItems::Stretch)
                .build()
                .with_style(|s| s.flex_grow(1.0).min_height(0.0)),
        )
}
