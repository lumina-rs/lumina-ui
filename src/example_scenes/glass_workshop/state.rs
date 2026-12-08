//! Workshop scene model.
//!
//! Everything the workshop edits lives here. Elements hold per-field
//! [`Signal`]s (or [`NumberInputState`]s where number_input widgets bind
//! directly) so inspector widgets bind to the authoritative state and the
//! canvas re-renders on mutation without an intermediate translation layer.
//! The [`Material`] signal on [`LensSpec`] is the full engine type — not a
//! reduced bag — so every preset and every future field is reachable
//! (see the rationale in `docs/completed/GLASS_WORKSHOP_PLAN.md`).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::{fmt, io};

use lumina::backend::materials::Material;
use lumina::{Color, Signal};
use lumina::{ColorScheme, GlassVariant};

use crate::widgets::{ColorSwatchState, IMAGE_EXTENSIONS, NumberInputState, ScrollController};

/// Scene frame width. Matches lumina's nested two-panel backdrop scene, so
/// the workshop opens to that scene exactly.
pub const SCENE_W: f32 = 400.0;
/// Scene frame height. Pairs with [`SCENE_W`].
pub const SCENE_H: f32 = 300.0;

/// Stable identifier for a canvas element.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ElementId(pub u32);

/// Visual shape of a canvas element. `Rect` is the default; `Ellipse` is a
/// shortcut that the inspector can set via shape selector. Rounded rectangles
/// are represented as `Rect` with a non-zero `corner_radius`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LensShape {
    /// Rectangle (use `corner_radius` for rounded corners).
    Rect,
    /// Ellipse; for square sizes, a circle.
    Ellipse,
}

/// Fill style for a [`DecoSpec`]. Linear gradient only in v1 — radial and
/// image fills ship with later commits.
#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    /// Solid color fill.
    Solid(Color),
    /// Linear gradient from `start` to `end` at `angle_rad` radians
    /// (0 = left-to-right, following [`lumina::Style::gradient_angle`]).
    Gradient {
        /// Start color (left side at angle 0).
        start: Color,
        /// End color (right side at angle 0).
        end: Color,
        /// Angle in radians.
        angle_rad: f32,
    },
}

/// Encoded image bytes for an image backdrop. Compared by content hash so
/// `Signal::set` dedupes a reload of the same file without touching the
/// bytes; the engine decodes them in its image resolve pass.
#[derive(Clone)]
pub struct BackdropImage {
    /// The encoded file contents.
    pub data: Arc<[u8]>,
    /// Content hash of `data`, the identity `PartialEq` compares.
    pub hash: u64,
}

impl BackdropImage {
    /// Wraps encoded image bytes, hashing them once.
    pub fn new(data: impl Into<Arc<[u8]>>) -> Self {
        use std::hash::{Hash, Hasher};
        let data: Arc<[u8]> = data.into();
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        data.hash(&mut hasher);
        Self {
            hash: hasher.finish(),
            data,
        }
    }
}

impl PartialEq for BackdropImage {
    fn eq(&self, other: &Self) -> bool {
        self.hash == other.hash
    }
}

impl fmt::Debug for BackdropImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BackdropImage")
            .field("hash", &self.hash)
            .field("len", &self.data.len())
            .finish()
    }
}

/// Backdrop pattern rendered behind all canvas elements.
#[derive(Clone, Debug, PartialEq)]
pub enum BackdropPattern {
    /// White base with black cells on `(row + col) % 2 == 0`, matching
    /// lumina's two-panel scene's backdrop. `cell` is the cell side length in px.
    Checkerboard {
        /// Cell side length in pixels.
        cell: f32,
    },
    /// Flat color backdrop.
    Solid(Color),
    /// Two-color linear gradient across the scene frame.
    LinearGradient {
        /// Start color (left side at angle 0).
        start: Color,
        /// End color.
        end: Color,
        /// Angle in radians (0 = left-to-right, following
        /// [`lumina::Style::gradient_angle`]).
        angle_rad: f32,
    },
    /// Two-color radial gradient centered in the scene frame.
    RadialGradient {
        /// Color at the center.
        center: Color,
        /// Color at the edge.
        edge: Color,
    },
    /// Paragraphs of placeholder prose — the readability fixture. Glass
    /// legibility over body text is the everyday case (sidebars, sheets,
    /// toolbars float over documents), and fine strokes expose blur and
    /// displacement artifacts that flat fields hide.
    TextBlock {
        /// Body font size in px.
        font_size: f32,
    },
    /// A user-supplied image, cover-fit to the scene frame. The everyday
    /// backdrop glass floats over in real applications, and the one that
    /// shows how blur, vibrancy, and displacement treat natural color and
    /// detail.
    Image(BackdropImage),
}

/// Canvas zoom level. `Fit` (the default) scales the scene frame to fill
/// most of the measured canvas pane; `Percent` pins an exact factor.
/// Painted via `subtree_scale` — layout stays in scene coordinates, so
/// inspector values and visual tests are zoom-independent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zoom {
    /// Scale the scene frame to the canvas pane, leaving breathing room.
    Fit,
    /// Fixed scale factor (1.0 = 100%).
    Percent(f32),
}

/// Shared transform fields for every canvas element. Stored as
/// [`NumberInputState`] so inspector number inputs bind directly and the
/// canvas reads the same underlying signal — no translation layer, no edit
/// state loss on external writes.
#[derive(Clone)]
pub struct Transform {
    /// X of the top-left corner, in scene-frame coordinates.
    pub x: NumberInputState,
    /// Y of the top-left corner, in scene-frame coordinates.
    pub y: NumberInputState,
    /// Width in scene-frame coordinates.
    pub w: NumberInputState,
    /// Height in scene-frame coordinates.
    pub h: NumberInputState,
    /// Corner radius in pixels.
    pub corner_radius: NumberInputState,
    /// Rotation in radians (matches [`lumina::Style::rotate`]). Kept as a
    /// raw `Signal<f32>` so `rotatable()` can bind directly; the inspector
    /// wraps it in a degrees-facing [`NumberInputState`] per-build.
    pub angle: Signal<f32>,
    /// Outline shape.
    pub shape: Signal<LensShape>,
}

impl Transform {
    fn new(
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        corner_radius: f32,
        angle_rad: f32,
        shape: LensShape,
    ) -> Self {
        Self {
            x: NumberInputState::new(x),
            y: NumberInputState::new(y),
            w: NumberInputState::new(w),
            h: NumberInputState::new(h),
            corner_radius: NumberInputState::new(corner_radius),
            angle: Signal::new(angle_rad),
            shape: Signal::new(shape),
        }
    }

    /// Deep copy with independent state, nudged by `offset` (Clone shares
    /// the underlying signals — see [`Element::duplicate_as`]).
    fn duplicate_offset(&self, offset: [f32; 2]) -> Self {
        Self::new(
            self.x.get_untracked() + offset[0],
            self.y.get_untracked() + offset[1],
            self.w.get_untracked(),
            self.h.get_untracked(),
            self.corner_radius.get_untracked(),
            self.angle.get_untracked(),
            self.shape.get_untracked(),
        )
    }
}

/// A glass panel — renders with a full [`Material`] applied to its background.
#[derive(Clone)]
pub struct LensSpec {
    /// Element identity.
    pub id: ElementId,
    /// Stacking order within the scene frame (lower = further back).
    pub z: Signal<f32>,
    /// Position, size, corner radius, rotation, shape.
    pub transform: Transform,
    /// Full material — surface lighting, backdrop composite, displacement, etc.
    pub material: Signal<Material>,
}

/// A non-glass decoration — solid quad or gradient, composited between glass
/// panels. Used to seed the backdrop with content so material effects on the
/// glass above have something to sample.
#[derive(Clone)]
pub struct DecoSpec {
    /// Element identity.
    pub id: ElementId,
    /// Stacking order within the scene frame.
    pub z: Signal<f32>,
    /// Position, size, corner radius, rotation, shape.
    pub transform: Transform,
    /// Fill (solid or gradient).
    pub fill: Signal<Fill>,
}

/// A canvas element — either a glass lens or a decoration. Render order is
/// determined by [`Self::z`].
#[derive(Clone)]
pub enum Element {
    /// Glass panel with a [`Material`].
    Lens(LensSpec),
    /// Solid or gradient decoration.
    Decoration(DecoSpec),
}

impl Element {
    /// Element identity, regardless of kind.
    pub fn id(&self) -> ElementId {
        match self {
            Element::Lens(l) => l.id,
            Element::Decoration(d) => d.id,
        }
    }

    /// Current z-order, regardless of kind.
    pub fn z(&self) -> f32 {
        match self {
            Element::Lens(l) => l.z.get(),
            Element::Decoration(d) => d.z.get(),
        }
    }

    /// Shared transform, regardless of kind.
    pub fn transform(&self) -> &Transform {
        match self {
            Element::Lens(l) => &l.transform,
            Element::Decoration(d) => &d.transform,
        }
    }

    /// Writes the z-order signal, regardless of kind.
    pub fn set_z(&self, z: f32) {
        match self {
            Element::Lens(l) => l.z.set(z),
            Element::Decoration(d) => d.z.set(z),
        }
    }

    /// Deep copy with fresh identity and independent signals — `Clone` on
    /// an `Element` shares signals (it's a handle), which is right for the
    /// canvas/inspector but wrong for duplication: editing the copy would
    /// edit the original. The copy is nudged by `offset` and stacked at
    /// `z`.
    fn duplicate_as(&self, id: ElementId, offset: [f32; 2], z: f32) -> Element {
        let t = self.transform().duplicate_offset(offset);
        match self {
            Element::Lens(l) => Element::Lens(LensSpec {
                id,
                z: Signal::new(z),
                transform: t,
                material: Signal::new(l.material.get_untracked()),
            }),
            Element::Decoration(d) => Element::Decoration(DecoSpec {
                id,
                z: Signal::new(z),
                transform: t,
                fill: Signal::new(d.fill.get_untracked()),
            }),
        }
    }
}

/// In-flight canvas drag-to-move gesture. Only one element can be dragged
/// at a time, so a single slot on [`WorkshopState`] is enough. Held in an
/// [`Rc<Cell<...>>`] because the canvas rebuilds on every transform-signal
/// write (drag writes x/y on each move), which would otherwise destroy
/// gesture state created inside the build closure.
#[derive(Clone, Copy, Default)]
pub struct MoveGesture {
    /// Pointer position at gesture start (window coordinates).
    pub pointer_start: [f32; 2],
    /// Element's top-left at gesture start (scene-frame coordinates).
    pub element_start: [f32; 2],
    /// Pointer-down seen, move not yet exceeded the drag-slop threshold.
    pub pending: bool,
    /// Move gesture is live and writing position on every move.
    pub active: bool,
}

/// Top-level workshop state. Every signal is a live binding shared between
/// the canvas (read) and the inspector / gesture handlers (write).
#[derive(Clone)]
pub struct WorkshopState {
    /// Ordered list of canvas elements. The list signal drives canvas
    /// re-render when elements are added, removed, or reordered; each
    /// element's internal signals drive finer-grained updates.
    pub elements: Signal<Vec<Element>>,
    /// Currently selected element's id, or `None` for no selection.
    pub selected: Signal<Option<ElementId>>,
    /// Backdrop pattern behind all canvas elements.
    pub backdrop: Signal<BackdropPattern>,
    /// Open state for the canvas's backdrop-pattern dropdown. Persistent at
    /// workshop-state scope for the same reason as the inspector selects:
    /// the canvas rebuilds on every element-signal write, and a build-local
    /// open signal would snap the dropdown shut mid-interaction.
    pub backdrop_select_open: Signal<bool>,
    /// Canvas zoom level. See [`Zoom`].
    pub zoom: Signal<Zoom>,
    /// Open state for the canvas's zoom dropdown.
    pub zoom_select_open: Signal<bool>,
    /// Whether the inspector is minified to a floating pill. While
    /// minified the canvas takes the full window (zoom-to-fit expands
    /// with it) and the selection ring + rotation handle are hidden — a
    /// clean look at the glass. Selection itself is untouched, and
    /// [`Self::split_ratio`] is never written, so expanding restores the
    /// exact previous layout.
    pub inspector_minified: Signal<bool>,
    /// Measured size of the canvas pane in logical px, written by the
    /// binary's `after_layout` callback (the pane is only knowable after
    /// layout). Seeded with the default-window estimate so the first frame
    /// fits approximately instead of flashing at 1:1; `Signal::set` dedupes
    /// on equality, so steady-state layouts don't rebuild the canvas.
    pub canvas_pane: Signal<[f32; 2]>,
    /// Split view ratio between canvas and inspector panes.
    pub split_ratio: Signal<f32>,
    /// Open/closed state for the inspector's shape `select` dropdown.
    /// Persistent across inspector rebuilds so the dropdown toggles cleanly;
    /// lives at workshop-state scope because only one inspector is visible
    /// at a time (only one shape dropdown is ever open).
    pub inspector_shape_open: Signal<bool>,
    /// Open state for the Displacement tab's shape dropdown. Same rationale
    /// as [`Self::inspector_shape_open`] — one selectable shape field visible
    /// at a time, so a single slot here survives inspector rebuilds without
    /// resetting mid-click.
    pub inspector_displacement_shape_open: Signal<bool>,
    /// Open state for the Composite tab's algorithm dropdown.
    pub inspector_algorithm_open: Signal<bool>,
    /// Open state for the Lighting tab's mode dropdown.
    pub inspector_lighting_mode_open: Signal<bool>,
    /// Open state for the Surface Effect group's effect dropdown.
    pub inspector_surface_effect_mode_open: Signal<bool>,
    /// Open state for the Adaptive Vibrancy group's blend-mode dropdown.
    pub inspector_blend_mode_open: Signal<bool>,
    /// Expanded state for the collapsed-by-default inspector groups:
    /// Surface Effect (Lighting tab), Shape Styling (Transform tab), and
    /// Noise / Adaptive Vibrancy / Advanced (Composite tab). Collapsed
    /// groups keep the default inspector short while leaving every knob
    /// one click away; persistent here so expanding survives rebuilds.
    pub inspector_surface_effect_expanded: Signal<bool>,
    /// Expanded state for the Transform tab's Shape Styling group.
    pub inspector_shape_styling_expanded: Signal<bool>,
    /// Expanded state for the Composite tab's Noise group.
    pub inspector_noise_expanded: Signal<bool>,
    /// Expanded state for the Composite tab's Rim band group.
    pub inspector_rim_expanded: Signal<bool>,
    /// Expanded state for the Composite tab's Adaptive Vibrancy group.
    pub inspector_adaptive_expanded: Signal<bool>,
    /// Expanded state for the Composite tab's Advanced group.
    pub inspector_advanced_expanded: Signal<bool>,
    /// Which inspector tab is active: 0 = Transform, 1 = Composite,
    /// 2 = Displacement, 3 = Lighting. The tab switcher renders this as a
    /// horizontal `tabs()` bar and the inspector body matches on its value.
    /// Persistent across inspector rebuilds so switching tabs while
    /// dragging (etc.) doesn't reset to Transform.
    pub active_tab: Signal<usize>,
    /// Active drag-to-move gesture. Persistent across canvas rebuilds —
    /// pointer_move writes transform signals, which rebuilds the canvas,
    /// which would reset a build-local gesture Rc mid-drag.
    pub drag: Rc<Cell<MoveGesture>>,
    /// Scroll controller for the inspector pane. The Composite +
    /// Displacement tabs host content (3 color pickers, several sliders,
    /// shape-dependent fields) that overruns one viewport at the default
    /// 720px window height — `scroll_view(body).controller(...)` fills the
    /// inspector pane automatically. Bounds are auto-measured each
    /// frame by `update_bounds(tree)` in an `after_layout` callback wired
    /// up in `examples/glass_workshop.rs`; physics tick by the same.
    /// `ScrollController` clones share the underlying signal state, so
    /// taking `&state.inspector_scroll` here and `state.clone()` into the
    /// binary's callbacks all read/write the same scroll position.
    pub inspector_scroll: ScrollController,
    /// Persistent state for the inspector's color swatches. Each owns its
    /// popover's open signal and the picker's `Signal<Hsv>` — both must
    /// survive inspector rebuilds (the picker goes static and the popover
    /// snaps shut otherwise). Seeded from the selected element's material
    /// on selection change (see [`Self::inspector_seeded_for`]).
    pub inspector_tint: ColorSwatchState,
    /// Swatch state for the glass-fill color. See [`Self::inspector_tint`].
    pub inspector_glass_fill: ColorSwatchState,
    /// Swatch state for the rim band's fill color. See [`Self::inspector_tint`].
    pub inspector_rim_fill: ColorSwatchState,
    /// Swatch state for the Shape Styling border color.
    pub inspector_border_color: ColorSwatchState,
    /// Swatch state for the Shape Styling shadow color.
    pub inspector_shadow_color: ColorSwatchState,
    /// Swatch state for the Advanced group's reduced-transparency
    /// fallback color.
    pub inspector_fallback_color: ColorSwatchState,
    /// Element whose colors most recently seeded the swatch states.
    /// Used by the inspector to detect selection changes and reseed once
    /// per change (not every rebuild — reseeding mid-drag would round-trip
    /// the just-written Color through `Hsv::from_color`, which is lossy at
    /// `s=0` and `v=0` and would snap the picker indicator).
    pub inspector_seeded_for: Rc<Cell<Option<ElementId>>>,
    /// Persistent [`NumberInputState`] map for inspector fields that adapt
    /// `Signal<Material>` or radian `Signal<f32>` values. Persisting these
    /// across inspector rebuilds keeps keyboard edit mode and cursor state
    /// intact instead of resetting on the rebuild triggered by entering edit
    /// mode.
    pub inspector_numbers: Rc<RefCell<HashMap<String, NumberInputState>>>,
    /// Open state for the canvas toolbar's keyboard-shortcuts legend popover.
    pub shortcuts_open: Signal<bool>,
}

impl WorkshopState {
    /// Builds the default scene — a parameter-for-parameter replica of the
    /// nested two-panel backdrop scene in `lumina/tests/visual/
    /// clipped_backdrop_nested.rs`. A regression against this scene means
    /// either a preset drifted, the material composite pipeline changed, or
    /// rotation stopped threading through.
    pub fn default_scene() -> Self {
        let elements = vec![
            // z=0.5: blue→red linear gradient clipped to a 100×100 circle
            // (rect with corner_radius = 50 = half side, matching that scene's
            // `.corner_radius(50.0)` trick rather than `.ellipse()`).
            Element::Decoration(DecoSpec {
                id: ElementId(0),
                z: Signal::new(0.5),
                transform: Transform::new(300.0, 120.0, 100.0, 100.0, 50.0, 0.0, LensShape::Rect),
                fill: Signal::new(Fill::Gradient {
                    start: Color::rgba(0, 0, 255, 255),
                    end: Color::rgba(255, 0, 0, 255),
                    angle_rad: 0.0,
                }),
            }),
            // z=1.0: lower glass_clear panel.
            Element::Lens(LensSpec {
                id: ElementId(1),
                z: Signal::new(1.0),
                transform: Transform::new(30.0, 20.0, 340.0, 260.0, 24.0, 0.0, LensShape::Rect),
                material: Signal::new(Material::glass(GlassVariant::Clear, ColorScheme::Light)),
            }),
            // z=1.5: red rectangle sandwiched between the two glass panels,
            // so the upper panel's blur has content to pick up.
            Element::Decoration(DecoSpec {
                id: ElementId(2),
                z: Signal::new(1.5),
                transform: Transform::new(50.0, 40.0, 150.0, 110.0, 0.0, 0.0, LensShape::Rect),
                fill: Signal::new(Fill::Solid(Color::rgba(255, 0, 0, 255))),
            }),
            // z=2.0: upper glass_clear panel, rotated 25° — the rotation
            // canary the workshop was built around.
            Element::Lens(LensSpec {
                id: ElementId(3),
                z: Signal::new(2.0),
                transform: Transform::new(
                    60.0,
                    30.0,
                    240.0,
                    200.0,
                    24.0,
                    25.0_f32.to_radians(),
                    LensShape::Rect,
                ),
                material: Signal::new(Material::glass(GlassVariant::Clear, ColorScheme::Light)),
            }),
        ];

        Self {
            elements: Signal::new(elements),
            selected: Signal::new(None),
            backdrop: Signal::new(BackdropPattern::Checkerboard { cell: 20.0 }),
            backdrop_select_open: Signal::new(false),
            zoom: Signal::new(Zoom::Fit),
            inspector_minified: Signal::new(false),
            zoom_select_open: Signal::new(false),
            // Default 1100×720 window at the 0.58 split → ~638×720 canvas
            // pane. Corrected by the first after_layout measurement.
            canvas_pane: Signal::new([638.0, 720.0]),
            // 0.58 gives the inspector ~460px at the default 1100px window
            // width — enough headroom for the four tab labels (through
            // Lighting) to fit without truncation, while the canvas pane
            // still holds the 400px scene frame with breathing room. A
            // scrollable tab bar is deferred; the later Surface/Shape/
            // Noise/Adaptive/Advanced sections will need one.
            split_ratio: Signal::new(0.58),
            inspector_shape_open: Signal::new(false),
            inspector_displacement_shape_open: Signal::new(false),
            inspector_algorithm_open: Signal::new(false),
            inspector_lighting_mode_open: Signal::new(false),
            inspector_surface_effect_mode_open: Signal::new(false),
            inspector_blend_mode_open: Signal::new(false),
            inspector_surface_effect_expanded: Signal::new(false),
            inspector_shape_styling_expanded: Signal::new(false),
            inspector_noise_expanded: Signal::new(false),
            inspector_rim_expanded: Signal::new(false),
            inspector_adaptive_expanded: Signal::new(false),
            inspector_advanced_expanded: Signal::new(false),
            active_tab: Signal::new(0),
            drag: Rc::new(Cell::new(MoveGesture::default())),
            // Zero initial bounds — `update_bounds(tree)` in the binary's
            // after_layout fills in actual viewport/content sizes on the
            // first frame. `key_prefix("inspector")` namespaces the keyed
            // scroll-content/viewport nodes so the binary can apply
            // `set_scroll_offset_by_key("inspector-scroll-content", ...)`.
            inspector_scroll: ScrollController::new(0.0, 0.0).key_prefix("inspector"),
            // HSV signals start at black; inspector::reseed_color_pickers
            // sets real values on first selection.
            inspector_tint: ColorSwatchState::new(Color::BLACK),
            inspector_glass_fill: ColorSwatchState::new(Color::BLACK),
            inspector_rim_fill: ColorSwatchState::new(Color::BLACK),
            inspector_border_color: ColorSwatchState::new(Color::BLACK),
            inspector_shadow_color: ColorSwatchState::new(Color::BLACK),
            inspector_fallback_color: ColorSwatchState::new(Color::BLACK),
            inspector_seeded_for: Rc::new(Cell::new(None)),
            inspector_numbers: Rc::new(RefCell::new(HashMap::new())),
            shortcuts_open: Signal::new(false),
        }
    }

    /// Returns the persistent [`NumberInputState`] for an inspector field,
    /// creating it on first use and syncing its numeric value from `current`
    /// whenever the user is not actively typing in that field.
    pub fn inspector_number(&self, key: &str, current: f32) -> NumberInputState {
        let mut map = self.inspector_numbers.borrow_mut();
        let entry = map
            .entry(key.to_string())
            .or_insert_with(|| NumberInputState::new(current))
            .clone();
        drop(map);
        if !entry.is_editing() && (entry.get_untracked() - current).abs() > 1e-5 {
            entry.set(current);
        }
        entry
    }

    /// Handles `Escape` at the workshop level: closes any open popover or
    /// dropdown first, otherwise clears the current canvas selection. Returns
    /// `true` if any state changed.
    pub fn handle_escape(&self) -> bool {
        let popovers = [
            &self.shortcuts_open,
            &self.backdrop_select_open,
            &self.zoom_select_open,
            &self.inspector_shape_open,
            &self.inspector_displacement_shape_open,
            &self.inspector_algorithm_open,
            &self.inspector_lighting_mode_open,
            &self.inspector_surface_effect_mode_open,
            &self.inspector_blend_mode_open,
            &self.inspector_tint.open,
            &self.inspector_glass_fill.open,
            &self.inspector_rim_fill.open,
            &self.inspector_border_color.open,
            &self.inspector_shadow_color.open,
            &self.inspector_fallback_color.open,
        ];
        let mut closed_any = false;
        for open in popovers {
            if open.get_untracked() {
                open.set(false);
                closed_any = true;
            }
        }
        if closed_any {
            return true;
        }
        if self.selected.get_untracked().is_some() {
            self.selected.set(None);
            return true;
        }
        false
    }

    /// The next unused element id (max existing + 1).
    fn next_element_id(&self) -> ElementId {
        let max = self
            .elements
            .get_untracked()
            .iter()
            .map(|e| e.id().0)
            .max()
            .unwrap_or(0);
        ElementId(max + 1)
    }

    /// Duplicates the selected element: a deep copy (independent signals)
    /// offset by (12, 12) — the standard paste-nudge — placed above
    /// everything in z, and selected.
    pub fn duplicate_selected(&self) {
        let Some(sel) = self.selected.get_untracked() else {
            return;
        };
        let elements = self.elements.get_untracked();
        let Some(source) = elements.iter().find(|e| e.id() == sel) else {
            return;
        };

        let id = self.next_element_id();
        let top_z = elements
            .iter()
            .map(Element::z)
            .fold(f32::NEG_INFINITY, f32::max);
        let copy = source.duplicate_as(id, [12.0, 12.0], top_z + 0.5);

        let mut next = elements;
        next.push(copy);
        // `Element` has no `PartialEq` (it's a bundle of signals), so
        // `set` can't dedupe — `set_unchecked` notifies unconditionally,
        // which is what a structural edit wants anyway.
        self.elements.set_unchecked(next);
        self.selected.set(Some(id));
    }

    /// Deletes the selected element and clears the selection.
    pub fn delete_selected(&self) {
        let Some(sel) = self.selected.get_untracked() else {
            return;
        };
        let next: Vec<Element> = self
            .elements
            .get_untracked()
            .into_iter()
            .filter(|e| e.id() != sel)
            .collect();
        self.elements.set_unchecked(next);
        self.selected.set(None);
    }

    /// Moves the selected element one step up (`true`) or down (`false`)
    /// in z-order by swapping z values with its neighbor. No-op at the
    /// top/bottom of the stack.
    pub fn shift_selected_z(&self, up: bool) {
        let Some(sel) = self.selected.get_untracked() else {
            return;
        };
        let elements = self.elements.get_untracked();
        let mut order: Vec<&Element> = elements.iter().collect();
        order.sort_by(|a, b| a.z().total_cmp(&b.z()));

        let Some(idx) = order.iter().position(|e| e.id() == sel) else {
            return;
        };
        let neighbor = if up { idx + 1 } else { idx.wrapping_sub(1) };
        let Some(other) = order.get(neighbor) else {
            return;
        };

        let (za, zb) = (order[idx].z(), other.z());
        order[idx].set_z(zb);
        other.set_z(za);
        // No list-signal write needed: the canvas build reads each z via
        // `Element::z()` (a subscribing `.get()`), so the swap re-sorts
        // and re-renders on its own.
    }

    /// Makes the image file at `path` the backdrop. The file dialog and the
    /// window drop both come through here, so the two routes cannot drift.
    ///
    /// # Errors
    ///
    /// `InvalidData` naming the extension when it is not one of
    /// [`IMAGE_EXTENSIONS`], or the read error. Neither touches the signal.
    /// A listed extension whose bytes fail to decode is the engine's warning;
    /// the image view's neutral background is what shows then.
    pub fn set_backdrop_image(&self, path: &Path) -> io::Result<()> {
        let extension = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();
        if !IMAGE_EXTENSIONS.contains(&extension.as_str()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("not an image file extension: {extension:?}"),
            ));
        }
        let bytes = std::fs::read(path)?;
        self.backdrop
            .set(BackdropPattern::Image(BackdropImage::new(bytes)));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_backdrop_image_rejects_unlisted_extension_without_touching_signal() {
        let state = WorkshopState::default_scene();
        let before = state.backdrop.get_untracked();

        let err = state
            .set_backdrop_image(Path::new("notes.txt"))
            .expect_err("a .txt is not an image");
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        assert!(
            err.to_string().contains("txt"),
            "names the extension: {err}"
        );
        assert_eq!(state.backdrop.get_untracked(), before);

        let err = state
            .set_backdrop_image(Path::new("no-extension"))
            .expect_err("no extension is not an image");
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn set_backdrop_image_dedupes_identical_bytes_by_hash() {
        let dir = std::env::temp_dir().join(format!(
            "lumina-ui-workshop-backdrop-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let a = dir.join("a.PNG");
        let b = dir.join("b.png");
        std::fs::write(&a, b"same bytes").expect("write a");
        std::fs::write(&b, b"same bytes").expect("write b");

        let state = WorkshopState::default_scene();
        state
            .set_backdrop_image(&a)
            .expect("uppercase extension is accepted");
        let first = state.backdrop.get_untracked();
        assert!(matches!(first, BackdropPattern::Image(_)));
        state.set_backdrop_image(&b).expect("second load");
        assert_eq!(
            state.backdrop.get_untracked(),
            first,
            "identical bytes compare equal, so the signal stays put"
        );

        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn backdrop_image_debug_shows_length_not_bytes() {
        let image = BackdropImage::new(b"secret pixels".as_slice());
        let debug = format!("{image:?}");
        assert!(debug.contains("len: 13"), "{debug}");
        assert!(!debug.contains("secret"), "{debug}");
    }

    #[test]
    fn duplicate_creates_independent_copy_and_selects_it() {
        let state = WorkshopState::default_scene();
        let original_count = state.elements.get_untracked().len();
        // Select the top lens (id 3 in the default scene).
        state.selected.set(Some(ElementId(3)));

        state.duplicate_selected();

        let elements = state.elements.get_untracked();
        assert_eq!(elements.len(), original_count + 1);
        let copy_id = state.selected.get_untracked().expect("copy is selected");
        assert_ne!(copy_id, ElementId(3), "selection moved to the copy");

        let source = elements.iter().find(|e| e.id() == ElementId(3)).unwrap();
        let copy = elements.iter().find(|e| e.id() == copy_id).unwrap();

        // Nudged by (12, 12).
        assert_eq!(
            copy.transform().x.get_untracked(),
            source.transform().x.get_untracked() + 12.0
        );
        // Stacked above everything.
        assert!(copy.z() > elements.iter().map(Element::z).fold(f32::MIN, f32::max) - 0.6);

        // Signals are independent: editing the copy leaves the source alone.
        copy.transform().x.set(999.0);
        assert_ne!(source.transform().x.get_untracked(), 999.0);
    }

    #[test]
    fn delete_removes_selected_and_clears_selection() {
        let state = WorkshopState::default_scene();
        let original_count = state.elements.get_untracked().len();
        state.selected.set(Some(ElementId(3)));

        state.delete_selected();

        let elements = state.elements.get_untracked();
        assert_eq!(elements.len(), original_count - 1);
        assert!(elements.iter().all(|e| e.id() != ElementId(3)));
        assert!(state.selected.get_untracked().is_none());
    }

    #[test]
    fn shift_z_swaps_with_neighbor_and_stops_at_extremes() {
        let state = WorkshopState::default_scene();
        // Default scene z-order: deco(0)=0.5, lens(1)=1.0, deco(2)=1.5, lens(3)=2.0.
        state.selected.set(Some(ElementId(1)));
        let z_of = |state: &WorkshopState, id: u32| {
            state
                .elements
                .get_untracked()
                .iter()
                .find(|e| e.id() == ElementId(id))
                .unwrap()
                .z()
        };

        state.shift_selected_z(true); // swap with deco(2)
        assert_eq!(z_of(&state, 1), 1.5);
        assert_eq!(z_of(&state, 2), 1.0);

        state.shift_selected_z(false); // swap back
        assert_eq!(z_of(&state, 1), 1.0);
        assert_eq!(z_of(&state, 2), 1.5);

        // Bottom element can't go lower.
        state.selected.set(Some(ElementId(0)));
        state.shift_selected_z(false);
        assert_eq!(z_of(&state, 0), 0.5);

        // Top element can't go higher.
        state.selected.set(Some(ElementId(3)));
        state.shift_selected_z(true);
        assert_eq!(z_of(&state, 3), 2.0);
    }

    #[test]
    fn ops_without_selection_are_noops() {
        let state = WorkshopState::default_scene();
        let count = state.elements.get_untracked().len();
        state.duplicate_selected();
        state.delete_selected();
        state.shift_selected_z(true);
        assert_eq!(state.elements.get_untracked().len(), count);
    }
}
