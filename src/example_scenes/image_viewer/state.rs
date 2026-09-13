//! What the viewer knows: the photographs it holds and which one is selected.

use std::cell::Cell;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use lumina::Signal;

use crate::Viewport;
use crate::widgets::{ListItem, VirtualListState};

use super::detail;
use super::samples;

/// A drag in progress: where it started, and the pan it started from.
///
/// Held outside the build. A pan does not rebuild the pane, but a zoom does,
/// and a gesture that lost its origin to a rebuild would jump.
#[derive(Clone, Copy, Debug)]
pub struct Drag {
    /// Pointer position when the drag began, in window coordinates.
    pub pointer: (f32, f32),
    /// The pan the drag began from.
    pub pan: (f32, f32),
}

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
    open: Signal<Option<u64>>,
    detail_pane: Signal<Viewport>,
    /// Multiplier on the scale at which the photograph fits. Read by the
    /// build, so writing it re-sizes the box and the decode with it.
    zoom: Signal<f32>,
    /// Offset from centred, in logical pixels. Read by nothing but the
    /// per-frame hook, so writing it during a drag rebuilds nothing.
    pan: Signal<(f32, f32)>,
    drag: Rc<Cell<Option<Drag>>>,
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
            open: Signal::new(None),
            detail_pane: Signal::new(Viewport {
                width: 0.0,
                height: 0.0,
            }),
            zoom: Signal::new(1.0),
            pan: Signal::new((0.0, 0.0)),
            drag: Rc::new(Cell::new(None)),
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

    /// The photograph filling the window, or none while the library shows.
    pub fn open(&self) -> &Signal<Option<u64>> {
        &self.open
    }

    /// The detail pane as layout last measured it.
    pub fn detail_pane(&self) -> &Signal<Viewport> {
        &self.detail_pane
    }

    /// How far the open photograph is zoomed past fitting.
    pub fn zoom(&self) -> &Signal<f32> {
        &self.zoom
    }

    /// How far the open photograph is panned from centred.
    pub fn pan(&self) -> &Signal<(f32, f32)> {
        &self.pan
    }

    /// The drag in progress, if one is.
    pub fn drag(&self) -> &Rc<Cell<Option<Drag>>> {
        &self.drag
    }

    /// Opens the photograph at `index`, fitted and centred.
    pub fn open_index(&self, index: usize) {
        let Some(item) = self.photos.get(index) else {
            return;
        };
        self.selected.set(Some(item.id));
        self.pan.set_quiet((0.0, 0.0));
        self.zoom.set_quiet(1.0);
        self.open.set(Some(item.id));
    }

    /// Opens the selected photograph, if one is selected.
    pub fn open_selected(&self) {
        if let Some(index) = self.selected.get_untracked().and_then(|id| self.index_of(id)) {
            self.open_index(index);
        }
    }

    /// Moves `delta` photographs through the library without leaving the
    /// detail pane. Stops at the ends rather than wrapping: a library is a
    /// sequence with a beginning and an end, not a carousel.
    pub fn step_open(&self, delta: isize) {
        let Some(index) = self.open.get_untracked().and_then(|id| self.index_of(id)) else {
            return;
        };
        let last = self.photos.len().saturating_sub(1);
        let next = (index as isize + delta).clamp(0, last as isize) as usize;
        if next != index {
            self.open_index(next);
        }
    }

    /// Returns to the library.
    pub fn close(&self) {
        self.open.set(None);
    }

    /// Zooms to `zoom`, keeping the point of the photograph under `cursor`
    /// where it is. `cursor` is measured from the centre of the pane.
    ///
    /// The pan is written quietly and the zoom loudly, in that order: the
    /// zoom is what the build reads, so the rebuild it triggers must already
    /// see the pan that belongs with it.
    pub fn set_zoom(&self, zoom: f32, cursor: (f32, f32), photo: (u32, u32), pane: (f32, f32)) {
        let (min, max) = detail::zoom_bounds(photo, pane);
        let current = self.zoom.get_untracked();
        let next = zoom.clamp(min, max);
        if (next - current).abs() < 1e-4 {
            return;
        }
        let panned = detail::zoom_about(self.pan.get_untracked(), cursor, next / current);
        let drawn = detail::drawn_size(photo, pane, next);
        self.pan
            .set_quiet(detail::clamp_pan(panned, detail::pan_limit(drawn, pane)));
        self.zoom.set(next);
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
