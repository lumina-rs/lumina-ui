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

mod library;
mod samples;
mod state;

pub use state::{Photo, ViewerState};

use lumina::View;

/// Builds the viewer. The caller owns the [`ViewerState`] so the interactive
/// binary and a headless test drive the same scene.
pub fn scene(state: &ViewerState) -> View {
    library::library(state)
}
