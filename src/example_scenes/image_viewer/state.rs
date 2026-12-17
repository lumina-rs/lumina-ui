//! What the viewer knows: the photographs it holds and which one is selected.

use std::cell::Cell;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use lumina::Signal;

use crate::example_scenes::themes;
use crate::theme::ThemeContext;
use crate::widgets::{ListItem, ToolbarOverflow, VirtualListState};
use crate::{SharedTransition, Viewport, shared_transition, transition_group};

use super::samples;
use super::{detail, library};

/// The morph a photograph makes between its tile in the library and the
/// detail pane, and the only motion this app arranges for itself.
///
/// On the theme's own spring rather than a duration of its own: a theme that
/// moves differently should move this too.
fn hero() -> SharedTransition {
    shared_transition().curve(ThemeContext::current_theme().motion_profile().transition())
}

/// Orders `photos` in place.
///
/// Name compares case-insensitively, because a library holding `IMG_0001.jpg`
/// beside `sunset.jpg` should not put every capital letter first.
fn sort_photos(photos: &mut [ListItem<Photo>], sort: Sort) {
    match sort {
        Sort::Name => photos.sort_by(|a, b| {
            a.data
                .name
                .to_lowercase()
                .cmp(&b.data.name.to_lowercase())
                .then_with(|| a.id.cmp(&b.id))
        }),
        Sort::Pixels => photos.sort_by(|a, b| {
            let pixels = |p: &Photo| p.size.0 as u64 * p.size.1 as u64;
            pixels(&b.data)
                .cmp(&pixels(&a.data))
                .then_with(|| a.id.cmp(&b.id))
        }),
    }
}

/// Hands the keyboard to the pane that is about to be built.
///
/// Swapping the library for a photograph replaces the focused view with one
/// that has never been focused, and focus does not follow: the arrow keys go
/// nowhere until something is clicked, which reads as a pane that ignores the
/// keyboard. The callback runs after the rebuild that this swap triggers, so
/// the key it names exists by the time focus resolves it.
fn focus(key: &'static str) {
    crate::register_post_build(move |ctx| ctx.set_focused(Some(key)));
}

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
    /// Where it came from, for the info panel. `None` for a generated plate.
    pub path: Option<PathBuf>,
}

/// An immutable snapshot of the library.
///
/// A newtype only so a `Signal` holding it can tell one snapshot from another
/// in constant time: two snapshots are the same when they are the same
/// allocation, which is exactly true for a slice that is replaced wholesale
/// and never mutated in place. Comparing element by element would walk every
/// photograph's name on every write, and asking `Photo` for a `PartialEq`
/// would raise the question of what it means for two photographs to be equal,
/// which nothing here needs an answer to.
#[derive(Clone, Debug)]
pub struct Library(Arc<[ListItem<Photo>]>);

impl PartialEq for Library {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl std::ops::Deref for Library {
    type Target = [ListItem<Photo>];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl FromIterator<ListItem<Photo>> for Library {
    fn from_iter<I: IntoIterator<Item = ListItem<Photo>>>(iter: I) -> Self {
        Library(iter.into_iter().collect())
    }
}

/// How the library is ordered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    /// Alphabetical by name.
    Name,
    /// Largest photograph first, by pixel count.
    Pixels,
}

impl Sort {
    /// Every order the viewer offers, in the order the control lists them.
    pub const ALL: [Sort; 2] = [Sort::Name, Sort::Pixels];

    /// What the control calls it.
    pub fn label(self) -> &'static str {
        match self {
            Sort::Name => "Name",
            // Not "Size": the info panel distinguishes a photograph's pixels
            // from its size on disk, and this orders by the first.
            Sort::Pixels => "Pixels",
        }
    }
}

impl fmt::Debug for Photo {
    /// Never the bytes: a derived `Debug` on a photograph prints a megabyte
    /// of pixels into whatever was trying to be helpful.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Photo")
            .field("name", &self.name)
            .field("size", &self.size)
            .field("bytes", &format_args!("{} B", self.bytes.len()))
            .field("path", &self.path)
            .finish()
    }
}

/// The viewer's state, owned by the caller so the interactive binary and a
/// headless test drive the same scene.
#[derive(Debug, Clone)]
pub struct ViewerState {
    photos: Signal<Library>,
    /// Ids are identity, not position: sorting reorders the slice and a new
    /// file takes the next number, so a selection survives both.
    next_id: Rc<Cell<u64>>,
    sort: Signal<Sort>,
    /// Index into [`THEME_NAMES`](crate::example_scenes::themes::THEME_NAMES).
    theme: Signal<usize>,
    info_open: Signal<bool>,
    /// Whether a file is being dragged over the window.
    drop_target: Signal<bool>,
    selected: Signal<Option<u64>>,
    grid: VirtualListState,
    pane: Signal<Viewport>,
    /// The column count the last library build resolved. Closing a
    /// photograph needs it to work out which row to bring back into view,
    /// and by then the pane that knows it is not in the tree.
    columns: Rc<Cell<usize>>,
    open: Signal<Option<u64>>,
    detail_pane: Signal<Viewport>,
    /// Multiplier on the scale at which the photograph fits. Read by the
    /// build, so writing it re-sizes the box and the decode with it.
    zoom: Signal<f32>,
    /// Offset from centred, in logical pixels. Read by nothing but the
    /// per-frame hook, so writing it during a drag rebuilds nothing.
    pan: Signal<(f32, f32)>,
    drag: Rc<Cell<Option<Drag>>>,
    /// How far the navigator's outline moves per pixel of pan, on each axis.
    /// Set by the navigator's build; read by the per-frame hook, which has
    /// no build to ask.
    navigator_scale: Rc<Cell<(f32, f32)>>,
    /// What each bar has measured of itself, so it can fold what does not
    /// fit. One per bar: the two hold different items in different places.
    library_bar: ToolbarOverflow,
    detail_bar: ToolbarOverflow,
}

impl ViewerState {
    /// The library the viewer opens with: the generated plates, measured the
    /// same way a file would be.
    ///
    /// A plate whose bytes cannot be read is dropped rather than shown at a
    /// guessed size — the same thing that has to happen to the file in a
    /// folder that is named `.jpg` and is not one.
    pub fn with_samples() -> Self {
        let mut photos: Vec<ListItem<Photo>> = samples::library()
            .into_iter()
            .filter_map(|(name, bytes)| {
                let size = lumina::image_dimensions(&bytes).ok()?;
                Some(Photo {
                    name: name.to_string(),
                    bytes,
                    size,
                    path: None,
                })
            })
            .enumerate()
            .map(|(index, photo)| ListItem::new(index as u64, photo))
            .collect();

        let next_id = photos.len() as u64;
        // Ids are assigned in the order the plates are drawn; the library is
        // then ordered the way the control says it is, which it would not be
        // if the initial sort were left implicit.
        let sort = Sort::Name;
        sort_photos(&mut photos, sort);

        Self {
            photos: Signal::new(photos.into_iter().collect()),
            next_id: Rc::new(Cell::new(next_id)),
            sort: Signal::new(sort),
            theme: Signal::new(themes::system_theme_index()),
            info_open: Signal::new(false),
            drop_target: Signal::new(false),
            selected: Signal::new(None),
            grid: VirtualListState::new(),
            pane: Signal::new(Viewport {
                width: 0.0,
                height: 0.0,
            }),
            columns: Rc::new(Cell::new(1)),
            open: Signal::new(None),
            detail_pane: Signal::new(Viewport {
                width: 0.0,
                height: 0.0,
            }),
            zoom: Signal::new(1.0),
            pan: Signal::new((0.0, 0.0)),
            drag: Rc::new(Cell::new(None)),
            navigator_scale: Rc::new(Cell::new((0.0, 0.0))),
            library_bar: ToolbarOverflow::new(),
            detail_bar: ToolbarOverflow::new(),
        }
    }

    /// Every photograph, in library order. Tracked: a build that reads this
    /// re-runs when a file is added or the order changes.
    pub fn photos(&self) -> Library {
        self.photos.get()
    }

    /// The same, without tracking — for event handlers, which must not
    /// subscribe the build they happen to run inside.
    pub fn photos_untracked(&self) -> Library {
        self.photos.get_untracked()
    }

    /// How the library is ordered.
    pub fn sort(&self) -> &Signal<Sort> {
        &self.sort
    }

    /// Which theme the viewer wears, as an index into
    /// [`THEME_NAMES`](crate::example_scenes::themes::THEME_NAMES).
    pub fn theme(&self) -> &Signal<usize> {
        &self.theme
    }

    /// Installs the ambient theme matching the viewer's current choice.
    pub fn apply_theme(&self) {
        themes::install_theme(self.theme.get_untracked());
    }

    /// Selects and installs the theme at `index` in one atomic transaction.
    pub fn set_theme(&self, index: usize) {
        lumina::batch(|| {
            themes::install_theme(index);
            self.theme.set(index);
        });
    }

    /// Steps to the next theme, wrapping.
    pub fn cycle_theme(&self) {
        self.set_theme(themes::next_theme_index(self.theme.get_untracked()));
    }

    /// Whether the info panel is showing.
    pub fn info_open(&self) -> &Signal<bool> {
        &self.info_open
    }

    /// The library bar's measurements.
    pub fn library_bar(&self) -> &ToolbarOverflow {
        &self.library_bar
    }

    /// The detail bar's measurements.
    pub fn detail_bar(&self) -> &ToolbarOverflow {
        &self.detail_bar
    }

    /// Whether a file is being dragged over the window.
    pub fn drop_target(&self) -> &Signal<bool> {
        &self.drop_target
    }

    /// Reorders the library and keeps it there.
    pub fn set_sort(&self, sort: Sort) {
        if self.sort.get_untracked() == sort {
            return;
        }
        self.sort.set_quiet(sort);
        let mut photos: Vec<ListItem<Photo>> = self.photos.get_untracked().to_vec();
        sort_photos(&mut photos, sort);
        self.photos.set(photos.into_iter().collect());
    }

    /// Reads an image file and adds it to the library, selected.
    ///
    /// The extension is checked against what the engine can decode before the
    /// file is read, and the header is probed before it is kept: a file that
    /// is named like an image and is not one is rejected here rather than
    /// becoming a tile that never draws.
    pub fn add_file(&self, path: &Path) -> io::Result<u64> {
        let extension = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !crate::widgets::IMAGE_EXTENSIONS.contains(&extension.as_str()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{extension:?} is not an image format this can decode"),
            ));
        }
        let bytes: Arc<[u8]> = std::fs::read(path)?.into();
        let size = lumina::image_dimensions(&bytes)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;

        let id = self.next_id.get();
        self.next_id.set(id + 1);
        let photo = Photo {
            name: path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Untitled")
                .to_string(),
            bytes,
            size,
            path: Some(path.to_path_buf()),
        };

        let mut photos: Vec<ListItem<Photo>> = self.photos.get_untracked().to_vec();
        photos.push(ListItem::new(id, photo));
        sort_photos(&mut photos, self.sort.get_untracked());
        self.selected.set_quiet(Some(id));
        self.photos.set(photos.into_iter().collect());
        Ok(id)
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

    /// Opens the photograph at `index` from the library: its tile flies out
    /// of the grid and grows into the detail pane.
    pub fn open_index(&self, index: usize) {
        transition_group(hero(), || self.show(index));
    }

    /// Shows the photograph at `index`, fitted and centred, with no motion
    /// of its own — what opening and stepping both do, once whichever motion
    /// belongs to them has been arranged.
    fn show(&self, index: usize) {
        let photos = self.photos.get_untracked();
        let Some(item) = photos.get(index) else {
            return;
        };
        self.selected.set(Some(item.id));
        self.pan.set_quiet((0.0, 0.0));
        self.zoom.set_quiet(1.0);
        self.open.set(Some(item.id));
        focus(detail::PANE_KEY);
    }

    /// Opens the selected photograph, if one is selected.
    pub fn open_selected(&self) {
        if let Some(index) = self
            .selected
            .get_untracked()
            .and_then(|id| self.index_of(id))
        {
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
        let last = self.photos.get_untracked().len().saturating_sub(1);
        let next = (index as isize + delta).clamp(0, last as isize) as usize;
        if next != index {
            // No morph: the tile the outgoing photograph would fly back to
            // is not in this tree, and the one the incoming photograph would
            // fly out of is not either.
            self.show(next);
        }
    }

    /// Shows or hides the info panel.
    pub fn toggle_info(&self) {
        let open = !self.info_open.get_untracked();
        self.info_open.set(open);
    }

    /// Takes a dropped file into the library, selected.
    ///
    /// Returns the reason a file was refused, for the caller to show; a drop
    /// is a deliberate act, so a file that cannot be opened deserves to be
    /// told about rather than silently ignored.
    pub fn drop_file(&self, path: &Path) -> io::Result<()> {
        self.drop_target.set(false);
        self.add_file(path).map(|_| ())
    }

    /// Returns to the library, the photograph shrinking back into its tile.
    pub fn close(&self) {
        let Some(row) = self
            .open
            .get_untracked()
            .and_then(|id| self.index_of(id))
            .map(|index| index / self.columns.get().max(1))
        else {
            // Nothing open. The app-level Escape reaches here whenever the
            // library's own handler did not claim the key, and closing what
            // is not open would hand the library focus it may not have asked
            // for.
            return;
        };
        transition_group(hero(), || {
            // The tile is what the photograph shrinks into, and a row
            // outside the window is not built — stepping through the library
            // from the detail pane can leave the grid scrolled anywhere.
            self.grid.scroll_to_index(row, false);
            self.open.set(None);
        });
        focus(library::PANE_KEY);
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
        self.photos
            .get_untracked()
            .iter()
            .position(|item| item.id == id)
    }

    /// Records the column count of the library build that just ran. See
    /// [`close`](Self::close), which is the reader.
    pub(super) fn set_columns(&self, columns: usize) {
        self.columns.set(columns.max(1));
    }

    /// How far the navigator's outline moves per pixel of pan.
    pub(super) fn navigator_scale(&self) -> (f32, f32) {
        self.navigator_scale.get()
    }

    pub(super) fn set_navigator_scale(&self, scale: (f32, f32)) {
        self.navigator_scale.set(scale);
    }

    /// Selects the photograph at `index` and brings its row into view.
    pub fn select_index(&self, index: usize, columns: usize) {
        let photos = self.photos.get_untracked();
        let Some(item) = photos.get(index) else {
            return;
        };
        self.selected.set(Some(item.id));
        self.grid.scroll_to_index(index / columns.max(1), false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumina::InteractionContext;

    /// Opening and closing hand the keyboard to the pane that replaces the
    /// one being left. Without this the arrow keys do nothing until
    /// something is clicked, because focus stays on a view that is no longer
    /// in the tree.
    #[test]
    fn the_keyboard_follows_the_pane() {
        let state = ViewerState::with_samples();
        let mut ctx = InteractionContext::new();

        state.open_index(0);
        crate::run_post_build(&mut ctx);
        assert_eq!(ctx.focused(), Some(detail::PANE_KEY));

        state.close();
        crate::run_post_build(&mut ctx);
        assert_eq!(ctx.focused(), Some(library::PANE_KEY));
    }

    /// The app-level Escape reaches `close` whenever the focused view did
    /// not claim the key, which in the library is most of the time. It has
    /// to be inert there rather than scrolling the grid and taking the
    /// keyboard off whatever the reader was using.
    #[test]
    fn closing_what_is_not_open_does_nothing() {
        let state = ViewerState::with_samples();
        let mut tree = lumina::ViewTree::new(library::library(&state)).expect("tree");
        tree.compute_layout(720.0, 380.0).expect("layout");
        state.select_index(6, 4);
        let before = state.grid().scroll_signal().get_untracked().offset();

        state.close();

        assert_eq!(state.open().get_untracked(), None);
        assert_eq!(
            state.selected().get_untracked(),
            state.photos_untracked().get(6).map(|p| p.id)
        );
        assert_eq!(
            state.grid().scroll_signal().get_untracked().offset(),
            before
        );
    }

    /// Closing brings the photograph's own tile back into view. Stepping
    /// through the library from the detail pane can leave the grid scrolled
    /// anywhere, and the tile is both where the eye expects to land and what
    /// the photograph shrinks into.
    #[test]
    fn closing_brings_the_photograph_back_into_view() {
        let state = ViewerState::with_samples();
        // Building the library is what gives the grid its row layout and
        // tells the state how many columns it resolved.
        let mut tree = lumina::ViewTree::new(library::library(&state)).expect("tree");
        tree.compute_layout(720.0, 380.0).expect("layout");

        // The bounds a live viewport would have measured: without them the
        // scroll has no idea what "into view" means.
        let layout = state.grid().layout().expect("a built grid");
        let viewport = 380.0;
        let mut scroll = state.grid().scroll_signal().get_untracked();
        scroll.set_bounds(0.0, 0.0, layout.total(), viewport);
        state.grid().scroll_signal().set(scroll);

        let last = state.photos_untracked().len() - 1;
        state.open_index(last);
        state.close();

        // The last photograph is in the last row, which reveals the grid's
        // bottom padding with it.
        assert_eq!(state.grid().offset(), layout.total() - viewport);
    }

    /// The order the control names is the order the library is in, from the
    /// first frame — not just after someone changes it.
    #[test]
    fn the_library_opens_in_the_order_the_control_says() {
        let state = ViewerState::with_samples();
        assert_eq!(state.sort().get_untracked(), Sort::Name);

        let names: Vec<String> = state
            .photos_untracked()
            .iter()
            .map(|item| item.data.name.clone())
            .collect();
        let mut sorted = names.clone();
        sorted.sort_by_key(|n| n.to_lowercase());
        assert_eq!(names, sorted);
    }

    #[test]
    fn sorting_by_size_puts_the_largest_first() {
        let state = ViewerState::with_samples();
        state.set_sort(Sort::Pixels);

        let pixels: Vec<u64> = state
            .photos_untracked()
            .iter()
            .map(|item| item.data.size.0 as u64 * item.data.size.1 as u64)
            .collect();
        assert!(
            pixels.windows(2).all(|w| w[0] >= w[1]),
            "not descending: {pixels:?}"
        );
    }

    /// Sorting reorders positions; it must not renumber identities, or the
    /// selection would jump to whatever photograph took its place.
    #[test]
    fn sorting_moves_photographs_not_identities() {
        let state = ViewerState::with_samples();
        let id = state.photos_untracked()[3].id;
        state.selected().set(Some(id));
        let name = state.photos_untracked()[3].data.name.clone();

        state.set_sort(Sort::Pixels);

        let index = state.index_of(id).expect("the selection is still there");
        assert_eq!(state.photos_untracked()[index].data.name, name);
        assert_eq!(state.selected().get_untracked(), Some(id));
    }

    // ==================== Opening files ====================

    #[test]
    fn a_file_that_is_not_an_image_format_is_refused_unread() {
        let state = ViewerState::with_samples();
        let before = state.photos_untracked().len();

        let error = state
            .add_file(Path::new("/nonexistent/notes.txt"))
            .expect_err("txt is not an image");

        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert_eq!(state.photos_untracked().len(), before);
    }

    /// Named like an image and not one: caught by the header probe rather
    /// than becoming a tile that never draws.
    #[test]
    fn a_file_that_only_looks_like_an_image_is_refused() {
        let dir = std::env::temp_dir().join("lumina-image-viewer-tests");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("liar.png");
        std::fs::write(&path, b"this is not a picture").expect("write");

        let state = ViewerState::with_samples();
        let before = state.photos_untracked().len();
        let error = state.add_file(&path).expect_err("not decodable");

        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert_eq!(state.photos_untracked().len(), before);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn an_added_file_joins_the_library_selected_and_in_order() {
        let dir = std::env::temp_dir().join("lumina-image-viewer-tests");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("aaa-first.bmp");
        let (_, bytes) = samples::library().remove(0);
        std::fs::write(&path, &bytes[..]).expect("write");

        let state = ViewerState::with_samples();
        let before = state.photos_untracked().len();
        let id = state.add_file(&path).expect("a real image");

        assert_eq!(state.photos_untracked().len(), before + 1);
        assert_eq!(state.selected().get_untracked(), Some(id));
        assert_eq!(
            state.index_of(id),
            Some(0),
            "sorted into place by name, not appended"
        );
        assert_eq!(
            state.photos_untracked()[0].data.path.as_deref(),
            Some(path.as_path())
        );
        let _ = std::fs::remove_file(&path);
    }

    /// Stepping between photographs stays in the detail pane, so the
    /// keyboard must not move anywhere else either.
    #[test]
    fn stepping_between_photographs_keeps_the_keyboard() {
        let state = ViewerState::with_samples();
        let mut ctx = InteractionContext::new();
        state.open_index(0);
        crate::run_post_build(&mut ctx);

        state.step_open(1);
        crate::run_post_build(&mut ctx);

        // By position, not by id: ids are identity and the library is sorted.
        let second = state.photos_untracked()[1].id;
        assert_eq!(state.open().get_untracked(), Some(second));
        assert_eq!(ctx.focused(), Some(detail::PANE_KEY));
    }
}
