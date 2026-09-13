//! What the viewer knows: the photographs it holds and which one is selected.

use std::fmt;
use std::sync::Arc;

use lumina::Signal;

use crate::Viewport;
use crate::widgets::{ListItem, VirtualListState};

use super::samples;

/// One photograph in the library.
///
/// The encoded bytes are held for the life of the library, not re-read per
/// frame: `image_bytes` takes an `Arc<[u8]>` and the engine caches the
/// decoded texture on a content hash, so cloning these into a rebuilt view
/// costs a refcount. What that buys is the memory story a photo application
/// lives or dies by — a library of ten thousand files is bounded by the
/// *encoded* bytes, because the engine sizes each decode to the box it is
/// drawn in and evicts the textures behind it. Holding decoded pixels
/// instead is the mistake this is shaped to avoid.
#[derive(Clone)]
pub struct Photo {
    /// What the library calls it.
    pub name: String,
    /// The file's own bytes, as they would arrive from disk.
    pub bytes: Arc<[u8]>,
    /// Pixel size as the file describes it, EXIF orientation applied.
    pub size: (u32, u32),
}

impl fmt::Debug for Photo {
    /// Never the bytes: a derived `Debug` on a photograph prints a megabyte
    /// of pixels into whatever was trying to be helpful.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Photo")
            .field("name", &self.name)
            .field("size", &self.size)
            .field("bytes", &format_args!("{} B", self.bytes.len()))
            .finish()
    }
}

/// The viewer's state, owned by the caller so the interactive binary and a
/// headless test drive the same scene.
#[derive(Debug, Clone)]
pub struct ViewerState {
    photos: Arc<[ListItem<Photo>]>,
    selected: Signal<Option<u64>>,
    grid: VirtualListState,
    pane: Signal<Viewport>,
}

impl ViewerState {
    /// The library the viewer opens with: the generated plates, measured the
    /// same way a file would be.
    ///
    /// A plate whose bytes cannot be read is dropped rather than shown at a
    /// guessed size — the same thing that has to happen to the file in a
    /// folder that is named `.jpg` and is not one.
    pub fn with_samples() -> Self {
        let photos: Vec<ListItem<Photo>> = samples::library()
            .into_iter()
            .filter_map(|(name, bytes)| {
                let size = lumina::image_dimensions(&bytes).ok()?;
                Some(Photo {
                    name: name.to_string(),
                    bytes,
                    size,
                })
            })
            .enumerate()
            .map(|(index, photo)| ListItem::new(index as u64, photo))
            .collect();

        Self {
            photos: photos.into(),
            selected: Signal::new(None),
            grid: VirtualListState::new(),
            pane: Signal::new(Viewport {
                width: 0.0,
                height: 0.0,
            }),
        }
    }

    /// Every photograph, in library order.
    pub fn photos(&self) -> &Arc<[ListItem<Photo>]> {
        &self.photos
    }

    /// The selected photograph's id, or none.
    pub fn selected(&self) -> &Signal<Option<u64>> {
        &self.selected
    }

    /// The grid's scroll and window state.
    pub fn grid(&self) -> &VirtualListState {
        &self.grid
    }

    /// The library pane as layout last measured it — what the column count
    /// is derived from. Persisted here rather than created per build: a
    /// fresh signal each time would oscillate between its seed and the
    /// measurement forever.
    pub fn pane(&self) -> &Signal<Viewport> {
        &self.pane
    }

    /// Where the photograph with `id` sits in library order.
    pub fn index_of(&self, id: u64) -> Option<usize> {
        self.photos.iter().position(|item| item.id == id)
    }

    /// Selects the photograph at `index` and brings its row into view.
    pub fn select_index(&self, index: usize, columns: usize) {
        let Some(item) = self.photos.get(index) else {
            return;
        };
        self.selected.set(Some(item.id));
        self.grid.scroll_to_index(index / columns.max(1), false);
    }
}
