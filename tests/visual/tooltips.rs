//! Tooltips and the popover panel.
//!
//! A tooltip scene hovers a real trigger, so the overlay resolver builds and
//! places the tooltip as it does in an app. The tooltip's tree states its
//! tokens and where it sits; the placement states where its pointer points,
//! which must be the trigger's centre even when the tooltip is held inside
//! the frame. Pixels confirm the shape drew where the tree says.

use lumina::layout::{OverlayLayer, Rect, ViewTree};
use lumina::{
    CalloutConfig, Color, DeferredShape, Edge, PointerEvent, PointerEventKind, Role, Shadow, ViewId,
};
use lumina_ui::theme::{Theme, ThemeContext};

use crate::golden::inspect::{
    assert_border, assert_no_border, assert_reads, bounds, keyed, over, page, srgb, style,
    text_color, theme,
};
use crate::golden::scenes::{GRAY_PAGE, TOOLTIP_GLASS_PAGE, TOOLTIP_GLASS_STRIP, TOOLTIP_TRIGGER};
use crate::golden::{Rendered, harness, scenes};

const TOOLTIP_WIDTH: u32 = 300;
const TOOLTIP_HEIGHT: u32 = 120;

/// The gap the resolver leaves between a tooltip and its trigger.
const TOOLTIP_OFFSET: f32 = 4.0;

/// A tooltip scene with the pointer resting on its trigger.
struct Hovered {
    scene: Rendered,
    /// Where the trigger was laid out.
    trigger: Rect,
}

impl Hovered {
    /// Lays out the scene `build` makes, rests the pointer on its trigger,
    /// and draws the frame the tooltip shows in, collected for review as
    /// `name`. The scene is built after the harness, which sets the app's
    /// theme a scene may replace.
    fn new(name: &str, build: fn() -> lumina::View) -> Self {
        let mut harness = harness(TOOLTIP_WIDTH, TOOLTIP_HEIGHT);
        let mut tree = harness.view_to_tree(build()).expect("layout");
        let trigger = bounds(&tree, keyed(&tree, TOOLTIP_TRIGGER));
        let (x, y) = centre(trigger);
        harness.pointer(&mut tree, PointerEventKind::Move, PointerEvent::new(x, y));
        harness.rest(&mut tree).expect("rest");
        let scene = harness.render_tree(name, tree).expect("render");
        Self { scene, trigger }
    }

    /// The tooltip's layer.
    fn layer(&self) -> &OverlayLayer {
        self.scene
            .tree
            .overlays()
            .next()
            .expect("the hovered trigger shows its tooltip")
    }

    /// The tooltip's tree and its root.
    fn tooltip(&self) -> (&ViewTree, ViewId) {
        let tree = &self.layer().tree;
        (tree, tree.root().id())
    }

    /// Where the tooltip sits in the frame, its pointer included.
    fn placed(&self) -> Rect {
        let (tree, root) = self.tooltip();
        let local = bounds(tree, root);
        let (dx, dy) = tree
            .transform()
            .expect("the resolver places its tooltip")
            .offset;
        Rect::new(local.x + dx, local.y + dy, local.width, local.height)
    }
}

/// The centre of `r`.
fn centre(r: Rect) -> (f32, f32) {
    (r.x + r.width / 2.0, r.y + r.height / 2.0)
}

/// Asserts the tooltip wears `theme`'s tokens: its role and name, padding,
/// radius, text colour and depth, and, unless the theme gives it a
/// material, its fill and border.
#[track_caller]
fn assert_tokens(hovered: &Hovered, theme: &dyn Theme, text: &str) {
    let (tree, root) = hovered.tooltip();
    let (tt, colors) = (theme.tooltip_theme(), theme.colors());
    let attrs = tree.root().a11y();
    assert_eq!(attrs.role, Role::Tooltip, "the tooltip's role");
    assert_eq!(attrs.label.as_deref(), Some(text), "the tooltip's name");
    assert_eq!(
        text_color(tree, text),
        tt.text_color.unwrap_or(colors.text),
        "the tooltip's text"
    );
    let s = style(tree, root);
    assert_eq!(
        s.padding_px(),
        [
            tt.padding_vertical,
            tt.padding_horizontal,
            tt.padding_vertical,
            tt.padding_horizontal
        ],
        "the tooltip's padding"
    );
    let shadow = theme.shadow_preset(tt.shadow_level);
    match &tt.material {
        None => {
            assert_eq!(
                s.background,
                tt.background.unwrap_or(colors.surface_elevated),
                "the tooltip's fill"
            );
            let expected = (shadow.softness > 0.0)
                .then_some(Shadow {
                    offset: shadow.offset,
                    blur: shadow.softness,
                    spread: 0.0,
                    color: shadow.color,
                    inset: false,
                })
                .into_iter()
                .collect::<Vec<_>>();
            assert_eq!(s.box_shadows, expected, "the tooltip's shadow");
            if tt.border_width > 0.0 {
                let border = tt.border_color.unwrap_or(colors.border);
                assert_border(tree, root, tt.border_width, border, "the tooltip");
            } else {
                assert_no_border(tree, root, "the tooltip");
            }
        }
        Some(material) => {
            // A material carries the border and shadow; `Material` has no
            // equality, and its debug form names every field.
            let mut expected = material.clone();
            if tt.border_width > 0.0 {
                expected =
                    expected.border(tt.border_width, tt.border_color.unwrap_or(colors.border));
            }
            if shadow.softness > 0.0 {
                expected = expected.shadow(shadow.softness, shadow.color, shadow.offset);
            }
            assert_eq!(
                format!("{:?}", s.inline_material),
                format!("{:?}", Some(expected)),
                "the tooltip's material"
            );
            assert_eq!(s.background, Color::TRANSPARENT, "the material is the fill");
        }
    }
}

/// Asserts the tooltip sits on the `edge` side of its trigger, `edge`
/// being the side its pointer is on, centred on the trigger unless held
/// inside the frame, and that its pointer is the theme's, placed along the
/// edge so its apex is over the trigger's centre. Returns the apex.
#[track_caller]
fn assert_points_at_trigger(hovered: &Hovered, theme: &dyn Theme, edge: Edge) -> (f32, f32) {
    let tt = theme.tooltip_theme();
    let (tree, root) = hovered.tooltip();
    let (t, p) = (hovered.trigger, hovered.placed());
    let trigger_x = centre(t).0;
    let x = (trigger_x - p.width / 2.0)
        .clamp(0.0, TOOLTIP_WIDTH as f32 - p.width)
        .round();
    assert_eq!(
        p.x, x,
        "the tooltip centres on its trigger inside the frame, on a whole pixel"
    );
    let apex_y = match edge {
        Edge::Bottom => {
            assert_eq!(
                p.y + p.height + TOOLTIP_OFFSET,
                t.y,
                "the tooltip sits above its trigger"
            );
            p.y + p.height
        }
        Edge::Top => {
            assert_eq!(
                p.y,
                t.y + t.height + TOOLTIP_OFFSET,
                "the tooltip sits below its trigger"
            );
            p.y
        }
        _ => unreachable!("tooltips here hang above or below their trigger"),
    };
    let position = ((trigger_x - p.x) / p.width).clamp(0.1, 0.9);
    assert_eq!(
        style(tree, root).deferred_shape,
        Some(DeferredShape::Callout(
            CalloutConfig::new(edge)
                .pointer_size(tt.pointer_width(), tt.arrow_size)
                .position(position)
                .corner_radius(tt.corner_radius)
        )),
        "the tooltip's pointer"
    );
    let apex_x = p.x + position * p.width;
    assert!(
        (apex_x - trigger_x).abs() < 0.01,
        "the pointer's apex is at x={apex_x}, its trigger's centre at {trigger_x}"
    );
    (apex_x, apex_y)
}

/// Asserts the pointer drew: at its apex column, in the row just on the
/// body's side of half its height, the frame shows the tooltip's `fill`, and
/// a pixel beyond either side of its base does not. The row on the apex's
/// side is not wholly inside the pointer: its tip is rounded, and stops short
/// of the apex by about where that row ends.
#[track_caller]
fn assert_pointer_drawn(hovered: &Hovered, theme: &dyn Theme, apex: (f32, f32), edge: Edge) {
    let tt = theme.tooltip_theme();
    let fill = srgb(tt.background.unwrap_or(theme.colors().surface_elevated));
    let towards_body = if edge == Edge::Bottom { -1.0 } else { 1.0 };
    let half_height = apex.1 + towards_body * tt.arrow_size / 2.0;
    let y = (half_height + towards_body * 0.5) as u32;
    assert_reads(
        hovered.scene.pixel(apex.0 as u32, y),
        fill,
        1.0,
        "the pointer, at half its height",
    );
    let half = tt.pointer_width() / 2.0 + 2.0;
    for x in [apex.0 - half, apex.0 + half] {
        let p = hovered.scene.pixel(x as u32, y);
        let off = (0..3)
            .map(|c| (f32::from(p[c]) - fill[c]).abs())
            .fold(0.0, f32::max);
        assert!(
            off > 4.0,
            "beside the pointer at x={x}, the frame reads {p:?}"
        );
    }
}

/// Frosted's tooltip: its tokens over the trigger it points at.
#[test]
fn tooltip_themed() {
    let hovered = Hovered::new("tooltip_themed", scenes::tooltip_themed);
    let theme = theme();
    assert_tokens(&hovered, &*theme, "Save document (\u{2318}S)");
    assert_points_at_trigger(&hovered, &*theme, Edge::Bottom);
    // Inside the body, past the text's end, the tooltip's fill.
    let p = hovered.placed();
    let fill = theme
        .tooltip_theme()
        .background
        .unwrap_or(theme.colors().surface_elevated);
    let (x, y) = ((p.x + p.width - 3.0) as u32, (p.y + 2.0) as u32);
    assert_reads(
        hovered.scene.pixel(x, y),
        srgb(fill),
        1.0,
        "the tooltip's fill",
    );
}

/// Obsidian's tooltip in an app whose theme is Obsidian: its tokens, on the
/// dark page.
#[test]
fn tooltip_dark() {
    let hovered = Hovered::new("tooltip_dark", scenes::tooltip_dark);
    let dark = ThemeContext::current_theme();
    assert_eq!(
        dark.colors().background,
        lumina_ui::theme::ObsidianTheme::new().colors().background,
        "the app's theme is Obsidian"
    );
    assert_tokens(&hovered, &*dark, "Delete permanently");
    assert_points_at_trigger(&hovered, &*dark, Edge::Bottom);
    let p = hovered.placed();
    let fill = dark
        .tooltip_theme()
        .background
        .unwrap_or(dark.colors().surface_elevated);
    let (x, y) = ((p.x + p.width - 3.0) as u32, (p.y + 2.0) as u32);
    assert_reads(
        hovered.scene.pixel(x, y),
        srgb(fill),
        1.0,
        "the tooltip's fill",
    );
    assert_reads(
        hovered.scene.pixel(TOOLTIP_WIDTH - 1, 0),
        srgb(page()),
        0.5,
        "the dark page",
    );
}

/// The glass theme's tooltip: its measured material, which samples what is
/// under it, so its body reads differently over the strip and over the
/// page, while the page beyond its halo is untouched.
#[test]
fn tooltip_glass() {
    let hovered = Hovered::new("tooltip_glass", scenes::tooltip_glass);
    let glass = ThemeContext::current_theme();
    assert_tokens(&hovered, &*glass, "Delete permanently");
    assert_points_at_trigger(&hovered, &*glass, Edge::Bottom);

    let p = hovered.placed();
    let row = (p.y + 3.0) as u32;
    let over_strip = hovered.scene.pixel((p.x + 6.0) as u32, row);
    let over_page = hovered.scene.pixel((p.x + p.width - 6.0) as u32, row);
    assert!(
        p.x + 6.0 < 150.0 && p.x + p.width - 6.0 > 150.0,
        "the tooltip spans the strip's edge"
    );
    let apart = (0..3)
        .map(|c| over_strip[c].abs_diff(over_page[c]))
        .max()
        .unwrap_or(0);
    assert!(
        apart >= 20,
        "the body reads {over_strip:?} over the strip and {over_page:?} over the page"
    );
    let s = &hovered.scene;
    assert_reads(
        s.pixel(2, TOOLTIP_HEIGHT - 2),
        srgb(TOOLTIP_GLASS_STRIP),
        0.5,
        "the strip",
    );
    assert_reads(
        s.pixel(TOOLTIP_WIDTH - 2, TOOLTIP_HEIGHT - 2),
        srgb(TOOLTIP_GLASS_PAGE),
        0.5,
        "the page",
    );
}

/// Placed above its trigger, the tooltip's pointer is on its bottom edge,
/// at its centre, and drawn there.
#[test]
fn tooltip_with_arrow_down() {
    let hovered = Hovered::new("tooltip_with_arrow_down", scenes::tooltip_with_arrow_down);
    let theme = theme();
    let apex = assert_points_at_trigger(&hovered, &*theme, Edge::Bottom);
    assert_pointer_drawn(&hovered, &*theme, apex, Edge::Bottom);
}

/// Placed below its trigger, the tooltip's pointer is on its top edge.
#[test]
fn tooltip_with_arrow_up() {
    let hovered = Hovered::new("tooltip_with_arrow_up", scenes::tooltip_with_arrow_up);
    let theme = theme();
    let apex = assert_points_at_trigger(&hovered, &*theme, Edge::Top);
    assert_pointer_drawn(&hovered, &*theme, apex, Edge::Top);
}

/// A tooltip with too little room left of its trigger is held inside the
/// frame, and its pointer moves off its centre to stay over the trigger.
#[test]
fn tooltip_arrow_offset() {
    let hovered = Hovered::new("tooltip_arrow_offset", scenes::tooltip_arrow_offset);
    let theme = theme();
    let apex = assert_points_at_trigger(&hovered, &*theme, Edge::Bottom);
    let p = hovered.placed();
    assert_eq!(p.x, 0.0, "the tooltip is held at the frame's edge");
    assert!(
        apex.0 < p.x + p.width / 2.0,
        "its pointer moves left of its centre"
    );
    assert_pointer_drawn(&hovered, &*theme, apex, Edge::Bottom);
}

/// The panel every popover is drawn in: the theme's fill, radius, padding,
/// border and shadow around its content.
#[test]
fn popover_panel_themed() {
    let mut harness = harness(300, 180);
    let scene = harness
        .render("popover_panel_themed", scenes::popover_panel_themed())
        .expect("render");
    let tree = &scene.tree;
    let theme = theme();
    let (pt, colors) = (theme.popover_theme(), theme.colors());
    let panel = crate::golden::inspect::parent(
        tree,
        crate::golden::inspect::parent(tree, crate::golden::inspect::text_view(tree, "Popover")),
    );
    let s = style(tree, panel);
    let fill = pt.background.unwrap_or(colors.surface_elevated);
    assert_eq!(s.background, fill, "the panel's fill");
    assert_eq!(
        s.corner_radii_px(),
        [pt.corner_radius; 4],
        "the panel's radius"
    );
    assert_eq!(s.padding_px(), [pt.padding; 4], "the panel's padding");
    let shadow = theme.shadow_preset(pt.shadow_level);
    assert_eq!(
        s.box_shadows,
        vec![Shadow {
            offset: shadow.offset,
            blur: shadow.softness,
            spread: 0.0,
            color: shadow.color,
            inset: false,
        }],
        "the panel's shadow"
    );
    if pt.border_width > 0.0 {
        let border = pt.border_color.unwrap_or(colors.border);
        assert_border(tree, panel, pt.border_width, border, "the panel");
    } else {
        assert_no_border(tree, panel, "the panel");
    }
    let b = bounds(tree, panel);
    assert!(
        b.width >= pt.min_width,
        "the panel is at least its min width"
    );
    let (x, y) = (
        (b.x + b.width - pt.padding / 2.0) as u32,
        (b.y + b.height / 2.0) as u32,
    );
    assert_reads(
        scene.pixel(x, y),
        over(fill, GRAY_PAGE),
        1.0,
        "the panel's fill",
    );
}
