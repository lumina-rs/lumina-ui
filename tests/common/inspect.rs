//! What a test asks of a laid-out tree and the frame drawn from it: where a
//! view sits, what it paints, what colour its text resolves to, and what a
//! colour reads as on the page.
//!
//! A widget's choice of token is exact on the tree, so assertions compare
//! colours there. Pixels are read only for what the tree can't say (a band
//! that must show, a fill that must reach the frame's edge), and a pixel
//! prediction carries the tolerance of the blend that produced it.

use std::rc::Rc;

use lumina::layout::{InteractionContext, PositionedText, Rect, ViewTree};
use lumina::{Color, Style, ViewId};
use lumina_ui::theme::{Theme, ThemeContext};
use lumina_ui::widgets::{IconSource, icon};

/// The theme the scene was built against.
pub fn theme() -> Rc<dyn Theme> {
    ThemeContext::current_theme()
}

/// The page every frame clears to.
pub fn page() -> Color {
    theme().colors().background
}

/// The one text run that reads `text`, with its resolved colour and box.
#[track_caller]
pub fn text_run(tree: &ViewTree, text: &str) -> PositionedText {
    let mut runs: Vec<PositionedText> = tree
        .generate_positioned_text(None)
        .into_iter()
        .filter(|run| run.text == text)
        .collect();
    assert_eq!(runs.len(), 1, "exactly one text run reads {text:?}");
    runs.remove(0)
}

/// The view that draws `text`.
#[track_caller]
pub fn text_view(tree: &ViewTree, text: &str) -> ViewId {
    text_run(tree, text).view_id
}

/// The colour `text` draws in, with its inherited colour resolved.
#[track_caller]
pub fn text_color(tree: &ViewTree, text: &str) -> Color {
    Color::from_linear_array(text_run(tree, text).color)
}

/// Whether `id` is `root` or lies under it.
pub fn under(tree: &ViewTree, mut id: ViewId, root: ViewId) -> bool {
    loop {
        if id == root {
            return true;
        }
        match tree.find_parent(id) {
            Some(up) => id = up,
            None => return false,
        }
    }
}

/// The text runs drawn under `root`, in the order the tree draws them.
pub fn texts_under(tree: &ViewTree, root: ViewId) -> Vec<PositionedText> {
    tree.generate_positioned_text(None)
        .into_iter()
        .filter(|run| under(tree, run.view_id, root))
        .collect()
}

/// Where `id` was laid out.
#[track_caller]
pub fn bounds(tree: &ViewTree, id: ViewId) -> Rect {
    tree.get_bounds(id)
        .unwrap_or_else(|| panic!("{id:?} was laid out"))
}

/// Asserts `id` was laid out at `[x, y, width, height]`. Layout rounds every
/// edge to a whole pixel, so a rect is compared exactly.
#[track_caller]
pub fn assert_rect(tree: &ViewTree, id: ViewId, expected: [f32; 4], what: &str) {
    let b = bounds(tree, id);
    assert_eq!([b.x, b.y, b.width, b.height], expected, "{what}'s rect");
}

/// The style `id` declares.
#[track_caller]
pub fn style(tree: &ViewTree, id: ViewId) -> &Style {
    tree.get_style(id)
        .unwrap_or_else(|| panic!("{id:?} has a style"))
}

/// The style `id` paints after settled interaction overrides (`selected`,
/// `hover`, `focused`, `pressed`, `disabled`) apply on top of its base style.
#[track_caller]
pub fn effective_style(tree: &ViewTree, state: &InteractionContext, id: ViewId) -> Style {
    let view = tree
        .view_at(id)
        .unwrap_or_else(|| panic!("{id:?} is in the tree"));
    let mut resolved = style(tree, id).clone();
    if let Some(interactive) = view.interactive_styles()
        && let Some(key) = view.get_key()
        && let Some(anim) = state.get_animation(key)
    {
        for (over, t) in [
            (interactive.value.as_ref(), anim.value.position()),
            (interactive.selected(), anim.selected().position()),
            (interactive.hover(), anim.hover().position()),
            (interactive.focused(), anim.focused().position()),
            (interactive.pressed(), anim.pressed().position()),
            (interactive.disabled(), anim.disabled().position()),
        ] {
            if let Some(over) = over
                && t > 0.0
            {
                resolved = resolved.apply_override(over, t);
            }
        }
    }
    resolved
}

/// No edge of `resolved` draws a border.
#[track_caller]
pub fn assert_style_no_border(resolved: &Style, what: &str) {
    for edge in resolved.border_edges() {
        assert!(
            edge.is_none_or(|(width, color)| width == 0.0 || color.alpha() == 0.0),
            "{what} draws no border, but has {edge:?}"
        );
    }
}

/// Every edge of `resolved` draws a `width` border in `color`.
#[track_caller]
pub fn assert_style_border(resolved: &Style, width: f32, color: Color, what: &str) {
    for edge in resolved.border_edges() {
        assert_eq!(edge, Some((width, color)), "{what}'s border");
    }
}

/// No edge of `id` draws a border.
#[track_caller]
pub fn assert_no_border(tree: &ViewTree, id: ViewId, what: &str) {
    for edge in style(tree, id).border_edges() {
        assert!(
            edge.is_none_or(|(width, color)| width == 0.0 || color.alpha() == 0.0),
            "{what} draws no border, but has {edge:?}"
        );
    }
}

/// Every edge of `id` draws a `width` border in `color`.
#[track_caller]
pub fn assert_border(tree: &ViewTree, id: ViewId, width: f32, color: Color, what: &str) {
    for edge in style(tree, id).border_edges() {
        assert_eq!(edge, Some((width, color)), "{what}'s border");
    }
}

/// The view that holds `id`.
#[track_caller]
pub fn parent(tree: &ViewTree, id: ViewId) -> ViewId {
    tree.find_parent(id)
        .unwrap_or_else(|| panic!("{id:?} has a parent"))
}

/// The views `id` holds, in order.
#[track_caller]
pub fn children(tree: &ViewTree, id: ViewId) -> Vec<ViewId> {
    tree.view_at(id)
        .unwrap_or_else(|| panic!("{id:?} is in the tree"))
        .child_views()
        .iter()
        .map(|child| child.id())
        .collect()
}

/// The view whose key is `key`.
#[track_caller]
pub fn keyed(tree: &ViewTree, key: &str) -> ViewId {
    tree.find_view_by_key(key)
        .unwrap_or_else(|| panic!("a view is keyed {key:?}"))
}

/// The SVG the view `id` draws, by content.
#[track_caller]
pub fn svg_of(tree: &ViewTree, id: ViewId) -> std::sync::Arc<[u8]> {
    tree.collect_svg_image_requests(1.0)
        .into_iter()
        .find(|request| request.view_id == id)
        .unwrap_or_else(|| panic!("{id:?} draws an SVG"))
        .source
        .data
}

/// The one view whose accessible label is `label`: how a control without
/// text of its own is found, as assistive technology finds it.
#[track_caller]
pub fn labelled(tree: &ViewTree, label: &str) -> ViewId {
    let mut found = Vec::new();
    tree.for_each_view(|view| {
        if view.a11y().label.as_deref() == Some(label) {
            found.push(view.id());
        }
    });
    assert_eq!(found.len(), 1, "exactly one view is labelled {label:?}");
    found[0]
}

/// The SVG an icon of `source` draws, to compare with [`svg_of`] a view's.
pub fn icon_svg(source: IconSource) -> std::sync::Arc<[u8]> {
    let view = icon(source).size(16.0).build();
    let id = view.id();
    let mut tree = ViewTree::new(view).expect("tree");
    tree.compute_layout(64.0, 64.0).expect("layout");
    svg_of(&tree, id)
}

/// One channel of a linear colour as the sRGB level a frame stores.
fn encode(linear: f32) -> f32 {
    let linear = linear.clamp(0.0, 1.0);
    let srgb = if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    };
    srgb * 255.0
}

/// The sRGB levels an opaque fill of `color` stores, unrounded: with half a
/// level, [`assert_reads`] accepts only the byte a correct encoding stores.
pub fn srgb(color: Color) -> [f32; 3] {
    [color.linear_r(), color.linear_g(), color.linear_b()].map(encode)
}

/// `color` at its alpha over an opaque `page`, as the runner composites: in
/// sRGB, `color.a` of the way from the page to the colour. The result is
/// unrounded; [`assert_reads`] takes the tolerance its rounding needs.
pub fn over(color: Color, page: Color) -> [f32; 3] {
    onto(color, srgb(page))
}

/// `color` at its alpha over what a frame already holds there, as sRGB
/// levels: [`over`] for a ground that is itself a blend.
pub fn onto(color: Color, levels: [f32; 3]) -> [f32; 3] {
    let (top, a) = (srgb(color), color.alpha());
    [0, 1, 2].map(|c| top[c] * a + levels[c] * (1.0 - a))
}

/// Relative luminance of sRGB levels (WCAG 2).
fn luminance(levels: [f32; 3]) -> f32 {
    let [r, g, b] = levels.map(|level| {
        let c = level / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// WCAG contrast ratio between two sRGB colours, as levels.
pub fn contrast(a: [f32; 3], b: [f32; 3]) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Asserts the frame stores `expected` at a pixel, to within `tolerance`
/// levels in each channel; `what` names the pixel in the failure.
#[track_caller]
pub fn assert_reads(actual: [u8; 4], expected: [f32; 3], tolerance: f32, what: &str) {
    let off = (0..3)
        .map(|c| (f32::from(actual[c]) - expected[c]).abs())
        .fold(0.0, f32::max);
    assert!(
        off <= tolerance,
        "{what} reads {:?}, expected {expected:?} to within {tolerance} levels",
        &actual[..3]
    );
}

/// Asserts two colours store the same sRGB bytes and alpha, for a colour that
/// went through a conversion (HSV, hex) and kept its value but not its bits.
#[track_caller]
pub fn assert_same_color(actual: Color, expected: Color, what: &str) {
    let off = srgb(actual)
        .into_iter()
        .zip(srgb(expected))
        .map(|(a, e)| (a - e).abs())
        .fold(0.0, f32::max);
    assert!(
        off < 0.01 && (actual.alpha() - expected.alpha()).abs() < 1e-5,
        "{what} is {actual:?}, expected {expected:?}"
    );
}
