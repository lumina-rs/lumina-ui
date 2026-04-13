//! Workshop scene model.
//!
//! Everything the workshop edits lives here. Elements hold per-field
//! [`Signal`]s so inspector widgets bind directly to the authoritative state
//! and the canvas re-renders on mutation without an intermediate translation
//! layer. The [`Material`] signal on [`LensSpec`] is the full engine type —
//! not a reduced bag — so every preset and every future field is reachable
//! (see the rationale in `docs/GLASS_WORKSHOP_PLAN.md`).

use lumina::backend::materials::Material;
use lumina::{Color, Signal};

/// Scene frame width. Matches the `clipped_backdrop_nested_two_panels`
/// golden so the workshop opens to the regression canary exactly.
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

/// Backdrop pattern rendered behind all canvas elements.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BackdropPattern {
    /// White base with black cells on `(row + col) % 2 == 0`, matching the
    /// golden's fixture backdrop. `cell` is the cell side length in px.
    Checkerboard {
        /// Cell side length in pixels.
        cell: f32,
    },
    /// Flat color backdrop.
    Solid(Color),
}

/// A glass panel — renders with a full [`Material`] applied to its background.
#[derive(Clone)]
pub struct LensSpec {
    /// Element identity.
    pub id: ElementId,
    /// Stacking order within the scene frame (lower = further back).
    pub z: Signal<f32>,
    /// Position of the top-left corner in scene-frame coordinates.
    pub position: Signal<[f32; 2]>,
    /// Width, height in scene-frame coordinates.
    pub size: Signal<[f32; 2]>,
    /// Corner radius in pixels (use `size.min() / 2` for a pill/circle).
    pub corner_radius: Signal<f32>,
    /// Rotation in radians (matches [`lumina::Style::rotate`]).
    pub angle: Signal<f32>,
    /// Outline shape.
    pub shape: Signal<LensShape>,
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
    /// Position of the top-left corner in scene-frame coordinates.
    pub position: Signal<[f32; 2]>,
    /// Width, height in scene-frame coordinates.
    pub size: Signal<[f32; 2]>,
    /// Corner radius in pixels.
    pub corner_radius: Signal<f32>,
    /// Rotation in radians.
    pub angle: Signal<f32>,
    /// Outline shape.
    pub shape: Signal<LensShape>,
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

    /// Current rotation signal, regardless of kind. Clones are cheap — the
    /// signal is `Rc`-backed.
    pub fn angle(&self) -> Signal<f32> {
        match self {
            Element::Lens(l) => l.angle.clone(),
            Element::Decoration(d) => d.angle.clone(),
        }
    }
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
    /// Split view ratio between canvas and inspector panes.
    pub split_ratio: Signal<f32>,
}

impl WorkshopState {
    /// Builds the default scene — a parameter-for-parameter replica of the
    /// `clipped_backdrop_nested_two_panels` golden in `lumina/tests/visual/
    /// clipped_backdrop_nested.rs`. A regression against this scene means
    /// either a preset drifted, the material composite pipeline changed, or
    /// rotation stopped threading through.
    pub fn default_scene() -> Self {
        let elements = vec![
            // z=0.5: blue→red linear gradient clipped to a 100×100 circle
            // (rect with corner_radius = 50 = half side, matching the golden's
            // `.corner_radius(50.0)` trick rather than `.ellipse()`).
            Element::Decoration(DecoSpec {
                id: ElementId(0),
                z: Signal::new(0.5),
                position: Signal::new([300.0, 120.0]),
                size: Signal::new([100.0, 100.0]),
                corner_radius: Signal::new(50.0),
                angle: Signal::new(0.0),
                shape: Signal::new(LensShape::Rect),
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
                position: Signal::new([30.0, 20.0]),
                size: Signal::new([340.0, 260.0]),
                corner_radius: Signal::new(24.0),
                angle: Signal::new(0.0),
                shape: Signal::new(LensShape::Rect),
                material: Signal::new(Material::glass_clear()),
            }),
            // z=1.5: red rectangle sandwiched between the two glass panels,
            // so the upper panel's blur has content to pick up.
            Element::Decoration(DecoSpec {
                id: ElementId(2),
                z: Signal::new(1.5),
                position: Signal::new([50.0, 40.0]),
                size: Signal::new([150.0, 110.0]),
                corner_radius: Signal::new(0.0),
                angle: Signal::new(0.0),
                shape: Signal::new(LensShape::Rect),
                fill: Signal::new(Fill::Solid(Color::rgba(255, 0, 0, 255))),
            }),
            // z=2.0: upper glass_clear panel, rotated 25° — the rotation
            // canary the workshop was built around.
            Element::Lens(LensSpec {
                id: ElementId(3),
                z: Signal::new(2.0),
                position: Signal::new([60.0, 30.0]),
                size: Signal::new([240.0, 200.0]),
                corner_radius: Signal::new(24.0),
                angle: Signal::new(25.0_f32.to_radians()),
                shape: Signal::new(LensShape::Rect),
                material: Signal::new(Material::glass_clear()),
            }),
        ];

        Self {
            elements: Signal::new(elements),
            selected: Signal::new(None),
            backdrop: Signal::new(BackdropPattern::Checkerboard { cell: 20.0 }),
            split_ratio: Signal::new(0.70),
        }
    }
}
