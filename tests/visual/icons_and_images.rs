//! Icons and images: every bundled icon drawn in its catalog cell, and an
//! encoded image decoded, fitted and drawn.
//!
//! An icon is checked where it lands: its SVG and tint on the tree, and in
//! the frame some pixel reaching the tint (a stroke covers it) with nothing
//! drawn in its cell outside the icon and its name. An image is predicted
//! pixel by pixel from the texels the fixture encodes.

use std::collections::HashSet;
use std::sync::Arc;

use lumina::Color;
use lumina::api::srgb_u8_to_linear;
use lumina::layout::Rect;
use lumina_ui::theme::ThemeContext;
use lumina_ui::widgets::IconSource;

use crate::common::inspect::{
    assert_reads, bounds, children, icon_svg, keyed, page, parent, srgb, style, svg_of, text_color,
    text_view, theme,
};
use crate::common::{Rendered, harness, scenes};

const ICONS_WIDTH: u32 = 700;
const ICONS_HEIGHT: u32 = 420;
const ICON_SIZE: f32 = 28.0;

/// Whether `(x, y)`'s pixel lies in `rect`.
fn contains(rect: Rect, x: u32, y: u32) -> bool {
    let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
    x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
}

/// How far `pixel` stands from `color`, in levels: its largest channel's.
fn distance(pixel: [u8; 4], color: [f32; 3]) -> f32 {
    (0..3)
        .map(|c| (f32::from(pixel[c]) - color[c]).abs())
        .fold(0.0, f32::max)
}

/// Asserts the cells for `icons` in `scene`: each draws its icon at 28 px in
/// `tint`, some pixel of it reaching the tint where a stroke covers it,
/// under its name in `tint` at 0.6 of its alpha, and nothing else in its
/// cell but `background`. Returns the SVGs the cells draw.
#[track_caller]
fn assert_cells(
    scene: &Rendered,
    icons: &[(IconSource, &str)],
    tint: Color,
    background: Color,
) -> HashSet<Arc<[u8]>> {
    let tree = &scene.tree;
    let mut drawn = HashSet::new();
    for &(source, name) in icons {
        let label = text_view(tree, name);
        let cell = parent(tree, label);
        let glyph = children(tree, cell)[0];
        let svg = svg_of(tree, glyph);
        assert!(svg == icon_svg(source), "{name}'s cell draws {name}");
        drawn.insert(svg);
        assert_eq!(style(tree, glyph).background, tint, "{name}'s tint");
        let (icon, area) = (bounds(tree, glyph), bounds(tree, cell));
        // A glyph's ink can overhang its advance by a side bearing, so the
        // name may ink a pixel past its box.
        let words = {
            let b = bounds(tree, label);
            Rect {
                x: b.x - 1.0,
                y: b.y - 1.0,
                width: b.width + 2.0,
                height: b.height + 2.0,
            }
        };
        // Each edge rounds to a whole pixel on its own, so a box whose edges
        // fall on half pixels can come out a pixel larger.
        assert!(
            (icon.width - ICON_SIZE).abs() <= 1.0 && (icon.height - ICON_SIZE).abs() <= 1.0,
            "{name} is {}×{}, expected {ICON_SIZE}",
            icon.width,
            icon.height
        );
        assert_eq!(
            text_color(tree, name),
            tint.with_alpha(0.6),
            "{name}'s name"
        );

        let (tint_srgb, page_srgb) = (srgb(tint), srgb(background));
        let mut nearest = f32::MAX;
        for y in area.y as u32..(area.y + area.height) as u32 {
            for x in area.x as u32..(area.x + area.width) as u32 {
                let pixel = scene.pixel(x, y);
                if contains(icon, x, y) {
                    nearest = nearest.min(distance(pixel, tint_srgb));
                } else if !contains(words, x, y) {
                    assert_reads(
                        pixel,
                        page_srgb,
                        1.0,
                        &format!("{name}'s cell at ({x}, {y})"),
                    );
                }
            }
        }
        // A stroke two units of the icon's 24 wide covers whole pixels at
        // 28 px, and a covered pixel reads the tint to its rounding.
        assert!(
            nearest <= 1.0,
            "{name} reaches its tint only to {nearest} levels"
        );
    }
    drawn
}

/// The catalog pages show every bundled icon: each cell its icon at 28 px in
/// the theme's text colour over its name, nothing else drawn in it, and the
/// pages together draw every SVG in `src/icons`.
#[test]
fn icon_catalog() {
    let theme = theme();
    let icons = theme
        .widget_icons()
        .expect("the harness loads widget icons");
    let sections = scenes::icon_sections(&icons);
    let tint = theme.colors().text;
    let mut drawn = HashSet::new();
    for (name, shown, height) in scenes::ICON_PAGES {
        let mut harness = harness(ICONS_WIDTH, height);
        let scene = harness
            .render(name, scenes::icon_page(shown))
            .expect("render");
        let page_icons: Vec<(IconSource, &str)> = sections
            .iter()
            .filter(|(title, _)| shown.contains(title))
            .flat_map(|(_, cells)| cells.iter().copied())
            .collect();
        drawn.extend(assert_cells(&scene, &page_icons, tint, page()));
        let last = bounds(
            &scene.tree,
            parent(
                &scene.tree,
                text_view(&scene.tree, page_icons[page_icons.len() - 1].1),
            ),
        );
        assert!(
            last.y + last.height <= height as f32,
            "{name} fits its frame"
        );
    }

    let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/src/icons");
    let files: Vec<_> = std::fs::read_dir(directory)
        .expect("the icon directory reads")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "svg"))
        .collect();
    assert_eq!(files.len(), drawn.len(), "one cell per bundled icon");
    for path in files {
        let bytes: &'static [u8] = Vec::leak(std::fs::read(&path).expect("the icon reads"));
        assert!(
            drawn.contains(&icon_svg(IconSource::Svg(bytes))),
            "{} is in a catalog",
            path.display()
        );
    }
}

/// The dark theme's text tints the same icons light on its dark surface,
/// which fills the page.
#[test]
fn icons_dark() {
    let mut harness = harness(ICONS_WIDTH, ICONS_HEIGHT);
    let scene = harness
        .render("icons_dark", scenes::icons_dark())
        .expect("render");
    let dark = ThemeContext::current_dark();
    let icons = theme()
        .widget_icons()
        .expect("the harness loads widget icons");
    let surface = dark.colors().surface;
    assert_cells(
        &scene,
        &scenes::icons_dark_sample(&icons),
        dark.colors().text,
        surface,
    );
    for (x, y) in [
        (0, 0),
        (ICONS_WIDTH - 1, 0),
        (0, ICONS_HEIGHT - 1),
        (ICONS_WIDTH - 1, ICONS_HEIGHT - 1),
    ] {
        assert_reads(
            scene.pixel(x, y),
            srgb(surface),
            0.5,
            &format!("the surface at ({x}, {y})"),
        );
    }
}

// =============================================================================
// Images
// =============================================================================

const IMAGE_WIDTH: u32 = 400;
const IMAGE_HEIGHT: u32 = 200;

/// How far inside or outside a shape's edge a pixel must lie to be read as
/// wholly one side: its centre is half a pixel from its corners, and a
/// diagonal pixel's corner lies `√2 / 2` from its centre.
const CLEAR_OF_EDGE: f32 = 0.75;

/// The gradient's texel `(x, y)`, clamped to its edge, in linear light.
fn texel(x: i64, y: i64) -> [f32; 3] {
    let (width, height) = scenes::GRADIENT_SIZE;
    let x = x.clamp(0, i64::from(width) - 1) as u32;
    let y = y.clamp(0, i64::from(height) - 1) as u32;
    scenes::gradient_texel(x, y, width, height).map(srgb_u8_to_linear)
}

/// The gradient sampled bilinearly in linear light at `(u, v)` in texels
/// (texel `i` spans `i..i + 1`), and how far a GPU's sample may sit from it:
/// its bilinear weights to 1/256 along each axis, times the spread of the
/// four taps.
fn sample(u: f32, v: f32) -> ([f32; 3], f32) {
    let (x, y) = (u - 0.5, v - 0.5);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (x0, y0) = (x0 as i64, y0 as i64);
    let taps = [
        texel(x0, y0),
        texel(x0 + 1, y0),
        texel(x0, y0 + 1),
        texel(x0 + 1, y0 + 1),
    ];
    let weights = [
        (1.0 - fx) * (1.0 - fy),
        fx * (1.0 - fy),
        (1.0 - fx) * fy,
        fx * fy,
    ];
    let color = [0, 1, 2].map(|c| taps.iter().zip(weights).map(|(t, w)| t[c] * w).sum());
    let spread = (0..3)
        .map(|c| {
            let (lo, hi) = taps.iter().fold((f32::MAX, f32::MIN), |(lo, hi), t| {
                (lo.min(t[c]), hi.max(t[c]))
            });
            hi - lo
        })
        .fold(0.0, f32::max);
    (color, spread * 2.0 / 256.0)
}

/// One linear channel as the unrounded sRGB level it encodes to.
fn encode(linear: f32) -> f32 {
    srgb(Color::from_linear_array([linear, linear, linear, 1.0]))[0]
}

/// Asserts the frame stores, at a pixel, the linear `color` give or take
/// `allowance` in linear light, to a level beyond: half for the sRGB read
/// of each tap, half for the frame's rounding.
#[track_caller]
fn assert_stores(pixel: [u8; 4], color: [f32; 3], allowance: f32, what: &str) {
    for c in 0..3 {
        let (lo, hi) = (
            encode(color[c] - allowance) - 1.0,
            encode(color[c] + allowance) + 1.0,
        );
        let level = f32::from(pixel[c]);
        assert!(
            (lo..=hi).contains(&level),
            "{what} stores {:?}, expected {:?} in {lo}..={hi} on channel {c}",
            &pixel[..3],
            color.map(encode)
        );
    }
}

/// Signed distance from `(x, y)` to a rect with corners of `radius`:
/// negative inside.
fn rounded_distance(rect: Rect, radius: f32, x: f32, y: f32) -> f32 {
    let (cx, cy) = (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
    let qx = (x - cx).abs() - (rect.width / 2.0 - radius);
    let qy = (y - cy).abs() - (rect.height / 2.0 - radius);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - radius
}

/// Asserts every pixel of `scene`: inside the image's `rounded` box and its
/// fitted `image` rect, the gradient as `image` maps it; elsewhere the page.
#[track_caller]
fn assert_image(scene: &Rendered, frame: Rect, radius: f32, image: Rect) {
    let (width, height) = scenes::GRADIENT_SIZE;
    let page = srgb(page());
    for y in 0..IMAGE_HEIGHT {
        for x in 0..IMAGE_WIDTH {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let d =
                rounded_distance(frame, radius, px, py).max(rounded_distance(image, 0.0, px, py));
            let pixel = scene.pixel(x, y);
            if d < -CLEAR_OF_EDGE {
                let u = (px - image.x) * width as f32 / image.width;
                let v = (py - image.y) * height as f32 / image.height;
                let (color, allowance) = sample(u, v);
                assert_stores(pixel, color, allowance, &format!("({x}, {y})"));
            } else if d > CLEAR_OF_EDGE {
                assert_reads(pixel, page, 0.5, &format!("the page at ({x}, {y})"));
            }
        }
    }
}

/// The decoded BMP, upright, scaled to cover the rounded 160 × 120 tile and
/// cropped equally at both sides, the page beyond the tile and its corners.
/// Covering, it draws at its own size, a texel to a pixel.
#[test]
fn image_bytes_card() {
    let mut harness = harness(IMAGE_WIDTH, IMAGE_HEIGHT);
    let scene = harness
        .render("image_bytes_card", scenes::image_bytes_card())
        .expect("render");
    let tile = bounds(&scene.tree, keyed(&scene.tree, "image"));
    assert_eq!((tile.width, tile.height), (160.0, 120.0), "the tile's size");
    let (width, height) = scenes::GRADIENT_SIZE;
    let scale = (tile.width / width as f32).max(tile.height / height as f32);
    let (w, h) = (width as f32 * scale, height as f32 * scale);
    let cover = Rect {
        x: tile.x + (tile.width - w) / 2.0,
        y: tile.y + (tile.height - h) / 2.0,
        width: w,
        height: h,
    };
    assert_image(&scene, tile, 12.0, cover);
}

/// The same image letterboxed: scaled to fit inside the box, centred down
/// it, and the page in the bands above and below.
#[test]
fn image_bytes_contain() {
    let mut harness = harness(IMAGE_WIDTH, IMAGE_HEIGHT);
    let scene = harness
        .render("image_bytes_contain", scenes::image_bytes_contain())
        .expect("render");
    let tile = bounds(&scene.tree, keyed(&scene.tree, "image"));
    let (width, height) = scenes::GRADIENT_SIZE;
    let scale = (tile.width / width as f32).min(tile.height / height as f32);
    let (w, h) = (width as f32 * scale, height as f32 * scale);
    let contain = Rect {
        x: tile.x + (tile.width - w) / 2.0,
        y: tile.y + (tile.height - h) / 2.0,
        width: w,
        height: h,
    };
    assert_eq!(
        (contain.y - tile.y, contain.height),
        (20.0, 80.0),
        "the bands and the image"
    );
    assert_image(&scene, tile, 0.0, contain);
}
