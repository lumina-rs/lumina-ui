//! The glass workshop's scene frame: what the workshop draws, built from its
//! state through its own view pipeline.
//!
//! How glass looks is lumina's, in its backdrop and material tests. What the
//! workshop owns is that its state reaches the frame: each element where its
//! transform puts it, in z order, turned by its angle and wearing the
//! material the inspector set, and the ring on the selected lens. The tree
//! states all of that. The frame is read for what only it can tell: the red
//! between the panels standing bare beside the upper one and frosted deep
//! under it, a preset changing nothing beyond the lens it lands on, and a
//! user's image filling the frame where no glass covers it.

use lumina::backend::materials::Material;
use lumina::layout::ViewTree;
use lumina::math::sdf::sd_rounded_box_smooth;
use lumina::testing::{Fuzz, compare_renders};
use lumina::{Color, ColorScheme, GlassVariant, View, ViewId};

use crate::common::inspect::{assert_reads, bounds, srgb, style, theme};
use crate::common::{Rendered, harness, pixel, scenes};

const W: u32 = 400;
const H: u32 = 300;

/// The upper lens's rect before its rotation, which turns it about its
/// centre, and its corner radius.
const UPPER: [f32; 4] = [60.0, 30.0, 240.0, 200.0];
const UPPER_RADIUS: f32 = 24.0;
/// The red quad between the panels.
const RED: [f32; 4] = [50.0, 40.0, 150.0, 110.0];

/// Renders a workshop scene as the workshop app does, with no root scroll.
fn render(name: &str, view: View) -> Rendered {
    harness(W, H)
        .scroll(false)
        .render(name, view)
        .expect("render")
}

/// Draws a workshop scene without collecting it: a reftest's reference.
fn draw(view: View) -> Vec<u8> {
    let mut harness = harness(W, H).scroll(false);
    let tree = harness.view_to_tree(view).expect("layout");
    harness.draw(&tree).expect("render")
}

/// The scene's lenses, lower first: the views that wear a material.
fn lenses(tree: &ViewTree) -> Vec<ViewId> {
    let mut found = Vec::new();
    tree.for_each_view(|view| {
        if style(tree, view.id()).inline_material.is_some() {
            found.push(view.id());
        }
    });
    found.sort_by(|&a, &b| style(tree, a).z_index.total_cmp(&style(tree, b).z_index));
    assert_eq!(found.len(), 2, "the scene has two lenses");
    found
}

/// The material `id` wears.
#[track_caller]
fn material(tree: &ViewTree, id: ViewId) -> &Material {
    style(tree, id)
        .inline_material
        .as_ref()
        .expect("a lens wears a material")
}

/// The one view laid out at `rect`.
#[track_caller]
fn laid_out_at(tree: &ViewTree, rect: [f32; 4]) -> ViewId {
    let mut found = Vec::new();
    tree.for_each_view(|view| {
        let b = bounds(tree, view.id());
        if [b.x, b.y, b.width, b.height] == rect {
            found.push(view.id());
        }
    });
    assert_eq!(found.len(), 1, "exactly one view is laid out at {rect:?}");
    found[0]
}

/// Signed distance from pixel `(x, y)`'s centre to the upper lens turned by
/// `degrees` about its centre: the point turned back, measured in the lens's
/// own frame.
fn upper_distance(degrees: f32, x: u32, y: u32) -> f32 {
    smoothed_upper_distance(degrees, 0.0, x, y)
}

/// [`upper_distance`] to the lens with its corners smoothed by `smoothing`,
/// as a material that sets corner smoothing draws them.
fn smoothed_upper_distance(degrees: f32, smoothing: f32, x: u32, y: u32) -> f32 {
    let [ux, uy, uw, uh] = UPPER;
    let (cx, cy) = (ux + uw / 2.0, uy + uh / 2.0);
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
    sd_rounded_box_smooth(
        [dx * cos + dy * sin, -dx * sin + dy * cos],
        [uw / 2.0, uh / 2.0],
        [UPPER_RADIUS; 4],
        smoothing,
    )
}

/// The default scene's elements, as its state lays them out: the circle,
/// the lower lens, the red quad and the upper lens at their rects and z, the
/// upper one turned by `degrees`, both lenses in Clear Light glass. In the
/// frame the red stands bare beside the upper lens and shows frosted deep
/// under it.
#[track_caller]
fn assert_scene(scene: &Rendered, degrees: f32) {
    let tree = &scene.tree;
    let clear = Material::glass(GlassVariant::Clear, ColorScheme::Light);
    let [lower, upper] = lenses(tree)[..] else {
        unreachable!()
    };
    for (what, id, rect, z, angle) in [
        (
            "the circle",
            laid_out_at(tree, [300.0, 120.0, 100.0, 100.0]),
            None,
            0.5,
            0.0,
        ),
        (
            "the lower lens",
            lower,
            Some([30.0, 20.0, 340.0, 260.0]),
            1.0,
            0.0,
        ),
        ("the red quad", laid_out_at(tree, RED), None, 1.5, 0.0),
        (
            "the upper lens",
            upper,
            Some(UPPER),
            2.0,
            degrees.to_radians(),
        ),
    ] {
        if let Some(rect) = rect {
            let b = bounds(tree, id);
            assert_eq!([b.x, b.y, b.width, b.height], rect, "{what}'s rect");
        }
        let s = style(tree, id);
        assert_eq!(s.z_index, z, "{what}'s z");
        assert!(
            (s.rotation - angle).abs() < 1e-6,
            "{what}'s angle: {}",
            s.rotation
        );
    }
    for lens in [lower, upper] {
        assert_eq!(material(tree, lens).quad(), clear.quad(), "a lens's glass");
    }
    let red = laid_out_at(tree, RED);
    assert_eq!(style(tree, red).background, Color::rgba(255, 0, 0, 255));

    let [rx, ry, rw, rh] = RED;
    let inside_red = |x: u32, y: u32| {
        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
        px > rx + 1.0 && px < rx + rw - 1.0 && py > ry + 1.0 && py < ry + rh - 1.0
    };
    // Far enough inside the red that the frost sees red all round.
    let deep_in_red = |x: u32, y: u32| {
        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
        px > rx + 55.0 && px < rx + rw - 55.0 && py > ry + 45.0 && py < ry + rh - 45.0
    };
    let (mut bare, mut frosted) = (0, 0);
    for y in 0..H {
        for x in 0..W {
            if !inside_red(x, y) {
                continue;
            }
            let d = upper_distance(degrees, x, y);
            let [r, g, b, _] = scene.pixel(x, y);
            if d > 1.0 {
                assert_eq!([r, g, b], [255, 0, 0], "bare red at ({x}, {y})");
                bare += 1;
            } else if d < -20.0 && deep_in_red(x, y) {
                assert!(
                    r > 200 && (30..100).contains(&g) && (30..100).contains(&b),
                    "red frosted under the lens at ({x}, {y}) reads {r}, {g}, {b}"
                );
                frosted += 1;
            }
        }
    }
    assert!(
        bare > 100 && frosted > 100,
        "{bare} bare and {frosted} frosted"
    );
}

/// The default scene: the workshop's state reproduces lumina's nested
/// two-panel scene, element for element.
#[test]
fn glass_workshop_default() {
    let scene = render("glass_workshop_default", scenes::glass_workshop_default());
    assert_scene(&scene, 25.0);
}

/// The upper lens's angle reaches it at 45°, and the frost turns with it.
#[test]
fn glass_workshop_rotated() {
    let scene = render("glass_workshop_rotated", scenes::glass_workshop_rotated());
    assert_scene(&scene, 45.0);
}

/// The selected lens draws a 2 px ring in the theme's focus colour, opaque,
/// as a band on its own turned outline: only the band differs from the
/// unselected scene, and its middle reads the ring. A minified inspector
/// hides the ring.
#[test]
fn glass_workshop_selected() {
    let scene = render("glass_workshop_selected", scenes::glass_workshop_selected());
    let tree = &scene.tree;
    let [lower, upper] = lenses(tree)[..] else {
        unreachable!()
    };
    let ring = theme().colors().focus_ring.with_alpha(1.0);
    let s = style(tree, upper);
    assert_eq!((s.outline_width, s.outline_color), (2.0, ring), "the ring");
    assert_eq!(
        style(tree, lower).outline_width,
        0.0,
        "the lower lens has none"
    );

    let minified = harness(W, H)
        .scroll(false)
        .view_to_tree(scenes::glass_workshop_selected_minified())
        .expect("layout");
    let [_, upper] = lenses(&minified)[..] else {
        unreachable!()
    };
    assert_eq!(
        style(&minified, upper).outline_width,
        0.0,
        "minified, no ring"
    );

    let unselected = draw(scenes::glass_workshop_default());
    let mut band = 0;
    for y in 0..H {
        for x in 0..W {
            let d = upper_distance(25.0, x, y);
            let shown = scene.pixel(x, y);
            if !(-1.5..=3.5).contains(&d) {
                assert_eq!(
                    shown,
                    pixel(&unselected, W, x, y),
                    "({x}, {y}), off the band, is the unselected scene's"
                );
            } else if (0.75..=1.25).contains(&d) {
                assert_reads(shown, srgb(ring), 1.0, &format!("the ring at ({x}, {y})"));
                band += 1;
            }
        }
    }
    assert!(
        band > 400,
        "the ring's middle runs round the lens: {band} pixels"
    );
}

/// How far `material`'s shadows reach past its lens: a shadow's offset,
/// spread and twice its blur, and a pixel of anti-aliasing.
fn reach(material: &Material) -> f32 {
    material
        .shadows()
        .iter()
        .map(|s| s.offset[0].abs().max(s.offset[1].abs()) + s.spread + 2.0 * s.blur)
        .fold(0.0, f32::max)
        + 1.5
}

/// Each preset the inspector offers, written as its buttons write it,
/// reaches the upper lens and only it; the frame changes nowhere beyond the
/// lens and its shadow. Clear, which the lens already wears, changes nothing.
/// Each scene is collected for review under its own name: holographic and
/// the liquid glass lens draw over a backdrop nowhere else.
#[test]
fn glass_workshop_presets() {
    let default = draw(scenes::glass_workshop_default());
    let clear = Material::glass(GlassVariant::Clear, ColorScheme::Light);
    for (name, preset) in [
        (
            "glass_workshop_preset_glass_clear",
            Material::glass(GlassVariant::Clear, ColorScheme::Light),
        ),
        (
            "glass_workshop_preset_glass_regular",
            Material::glass(GlassVariant::Regular, ColorScheme::Light),
        ),
        (
            "glass_workshop_preset_glass_regular_dark",
            Material::glass(GlassVariant::Regular, ColorScheme::Dark),
        ),
        ("glass_workshop_preset_holographic", Material::holographic()),
        (
            "glass_workshop_preset_liquid_glass_lens",
            Material::liquid_glass_lens(),
        ),
    ] {
        let reach = reach(&preset);
        let smoothing = preset.quad().corner_smoothing;
        let scene = render(name, scenes::glass_workshop_preset(preset.clone()));
        let tree = &scene.tree;
        let [lower, upper] = lenses(tree)[..] else {
            unreachable!()
        };
        assert_eq!(
            material(tree, upper).quad(),
            preset.quad(),
            "{name}: the lens"
        );
        assert_eq!(
            material(tree, lower).quad(),
            clear.quad(),
            "{name}: the other lens"
        );

        if preset.quad() == clear.quad() {
            compare_renders(name, &scene.pixels, &default, W, H, Fuzz::EXACT)
                .expect("the preset the lens wears changes nothing");
            continue;
        }
        let mut changed = 0;
        for y in 0..H {
            for x in 0..W {
                let same = scene.pixel(x, y) == pixel(&default, W, x, y);
                if smoothed_upper_distance(25.0, smoothing, x, y) > reach {
                    assert!(same, "{name}: ({x}, {y}), past the lens, is unchanged");
                } else if !same {
                    changed += 1;
                }
            }
        }
        assert!(changed > 1000, "{name} changes the lens: {changed} pixels");
    }
}

/// The fixture's pixels, RGB8, and its size.
fn fixture() -> (Vec<u8>, u32, u32) {
    let decoder = png::Decoder::new(std::io::Cursor::new(scenes::WORKSHOP_BACKDROP));
    let mut reader = decoder.read_info().expect("the fixture is a PNG");
    let mut pixels = vec![0; reader.output_buffer_size().expect("its size")];
    let info = reader.next_frame(&mut pixels).expect("it decodes");
    assert_eq!(info.color_type, png::ColorType::Rgb, "the fixture is RGB8");
    pixels.truncate(info.buffer_size());
    (pixels, info.width, info.height)
}

/// One channel of an sRGB level in linear light, and back.
fn to_linear(level: f32) -> f32 {
    let c = level / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn to_level(linear: f32) -> f32 {
    let c = linear.clamp(0.0, 1.0);
    255.0
        * if c <= 0.003_130_8 {
            c * 12.92
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        }
}

/// A user's image fills the frame: cover-fit, the 240×150 fixture is scaled
/// by 2 to 480×300 and centred, cropping 40 px off each side. Where no
/// glass covers it, the frame is the fixture filtered at that scale, in
/// linear light as its sRGB texture is.
#[test]
fn glass_workshop_backdrop_image() {
    let scene = render(
        "glass_workshop_backdrop_image",
        scenes::glass_workshop_backdrop_image(),
    );
    let (texels, tw, th) = fixture();
    let scale = (W as f32 / tw as f32).max(H as f32 / th as f32);
    assert_eq!(scale, 2.0);
    let offset = (W as f32 - tw as f32 * scale) / 2.0;
    let texel = |x: i64, y: i64, c: usize| {
        let (x, y) = (x.clamp(0, tw as i64 - 1), y.clamp(0, th as i64 - 1));
        f32::from(texels[(y as usize * tw as usize + x as usize) * 3 + c])
    };

    // The margins clear of the lower lens's shadow and of the circle.
    let uncovered = |x: u32, y: u32| x < 28 || (y > 283 && x < 300);
    let (mut total, mut count) = (0.0, 0);
    for y in 0..H {
        for x in 0..W {
            if !uncovered(x, y) {
                continue;
            }
            let u = (x as f32 + 0.5 - offset) / scale - 0.5;
            let v = (y as f32 + 0.5) / scale - 0.5;
            let (x0, y0) = (u.floor() as i64, v.floor() as i64);
            let (fu, fv) = (u - u.floor(), v - v.floor());
            let shown = scene.pixel(x, y);
            for (c, &level) in shown[..3].iter().enumerate() {
                let corners = [
                    texel(x0, y0, c),
                    texel(x0 + 1, y0, c),
                    texel(x0, y0 + 1, c),
                    texel(x0 + 1, y0 + 1, c),
                ];
                let [a, b, cc, d] = corners.map(to_linear);
                let top = a + (b - a) * fu;
                let bottom = cc + (d - cc) * fu;
                let expected = to_level(top + (bottom - top) * fv);
                let off = (f32::from(level) - expected).abs();
                total += off;
                count += 1;
                let flat = corners
                    .iter()
                    .fold(0.0_f32, |m, &t| m.max((t - corners[0]).abs()))
                    <= 8.0;
                if flat {
                    assert!(
                        off <= 2.0,
                        "({x}, {y}) channel {c} reads {level}, the fixture filters to {expected}"
                    );
                }
            }
        }
    }
    let mean = total / count as f32;
    assert!(
        mean < 1.0,
        "the margins miss the fixture by {mean} levels on average"
    );
}
