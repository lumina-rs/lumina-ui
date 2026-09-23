//! Backdrop pattern views.
//!
//! A backdrop is the bottom layer of the scene frame (z=0). Glass panels above
//! sample it through their blur + displacement pipelines, so a patterned
//! backdrop is what makes material knobs visible at a glance.

use lumina::{Color, Gradient, ImageFit, Overflow, Role, Space, Style, View};

use super::state::{BackdropImage, BackdropPattern};

/// Builds the backdrop view sized to the scene frame. Absolutely positioned
/// at `(0, 0)` inside its parent so the scene frame can layer it under the
/// element list without flex ordering concerns.
pub fn backdrop_view(pattern: BackdropPattern, scene_w: f32, scene_h: f32) -> View {
    match pattern {
        BackdropPattern::Solid(color) => solid_view(color, scene_w, scene_h),
        BackdropPattern::Checkerboard { cell } => checkerboard_view(cell, scene_w, scene_h),
        BackdropPattern::LinearGradient {
            start,
            end,
            angle_rad,
        } => linear_gradient_view(start, end, angle_rad, scene_w, scene_h),
        BackdropPattern::RadialGradient { center, edge } => {
            radial_gradient_view(center, edge, scene_w, scene_h)
        }
        BackdropPattern::TextBlock { font_size } => text_block_view(font_size, scene_w, scene_h),
        BackdropPattern::Image(image) => image_view(&image, scene_w, scene_h),
    }
}

/// A user's image, cover-fit: the scene frame is a fixed 4:3 box the
/// backdrop must fill, and letterboxing would hand the glass panels the
/// frame's empty black to sample at the edges. The mid-gray behind it is
/// the Solid option's neutral, and is what shows if the bytes fail to
/// decode. Colors are not themed: the image is scene content, like the
/// checkerboard and the text page.
fn image_view(image: &BackdropImage, w: f32, h: f32) -> View {
    View::new()
        .style(scene_rect_style(w, h).background(Color::rgba(128, 128, 128, 255)))
        .raster_image(image.data.clone())
        .image_fit(ImageFit::Cover)
        .role(Role::Image)
        .label("Backdrop image")
}

fn solid_view(color: Color, w: f32, h: f32) -> View {
    View::new().style(scene_rect_style(w, h).background(color))
}

fn linear_gradient_view(start: Color, end: Color, angle_rad: f32, w: f32, h: f32) -> View {
    View::new().style(
        scene_rect_style(w, h)
            .gradient(start, end)
            .gradient_angle(angle_rad),
    )
}

/// Center→edge radial. The simple 2-color gradient path is linear/conic
/// only, so this goes through an inline [`Gradient`] definition (default
/// center (0.5, 0.5), radius reaching the quad edge).
fn radial_gradient_view(center: Color, edge: Color, w: f32, h: f32) -> View {
    let gradient = Gradient::radial().stop(center, 0.0).stop(edge, 1.0).build();
    View::new().style(scene_rect_style(w, h).inline_gradient(gradient))
}

/// Body text on a paper-white page. Dark-on-light prose is the everyday
/// content glass floats over, and fine glyph strokes make blur radius and
/// displacement artifacts visible where flat fields hide them. Colors are
/// fixed (not themed) like the checkerboard's black/white — the backdrop is
/// scene content, and goldens need it identical under every theme.
fn text_block_view(font_size: f32, w: f32, h: f32) -> View {
    const LOREM: &str = "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do \
        eiusmod tempor incididunt ut labore et dolore magna aliqua. Ut enim ad minim \
        veniam, quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo \
        consequat. Duis aute irure dolor in reprehenderit in voluptate velit esse cillum \
        dolore eu fugiat nulla pariatur. Excepteur sint occaecat cupidatat non proident, \
        sunt in culpa qui officia deserunt mollit anim id est laborum. Sed ut perspiciatis \
        unde omnis iste natus error sit voluptatem accusantium doloremque laudantium, \
        totam rem aperiam, eaque ipsa quae ab illo inventore veritatis et quasi architecto \
        beatae vitae dicta sunt explicabo.";

    let text = View::new()
        .text(LOREM)
        .wrap()
        .font_size(font_size)
        .line_height(font_size * 1.5)
        .text_color(Color::rgba(40, 40, 46, 255));

    View::new()
        .style(
            scene_rect_style(w, h)
                .background(Color::WHITE)
                .padding(Space::Px(16.0))
                .overflow(Overflow::Hidden),
        )
        .child(text)
}

/// White base with black cells on `(row + col) % 2 == 0`, matching the
/// golden's `checkerboard_quads` fixture exactly. Rendered as a stack of
/// absolute-positioned Views — one per black cell — plus a white rect at z=0.
/// For the default cell size (20px) on a 400×300 scene that's ≈150 cells; well
/// within the View count other examples run at (`list_demo` keeps 10k items
/// live).
fn checkerboard_view(cell: f32, w: f32, h: f32) -> View {
    let cols = (w / cell).ceil() as u32;
    let rows = (h / cell).ceil() as u32;

    let mut children: Vec<View> = Vec::with_capacity(((cols * rows) / 2 + 1) as usize);
    children.push(View::new().style(scene_rect_style(w, h).background(Color::WHITE)));
    for r in 0..rows {
        for c in 0..cols {
            if (r + c) % 2 == 0 {
                children.push(
                    View::new().style(
                        Style::new()
                            .absolute()
                            .left(c as f32 * cell)
                            .top(r as f32 * cell)
                            .size(cell, cell)
                            .background(Color::BLACK),
                    ),
                );
            }
        }
    }
    View::new().style(scene_rect_style(w, h)).children(children)
}

/// Absolute-positioned rect that fills the scene frame. Used for the
/// backdrop's outer container and its solid-fill base.
fn scene_rect_style(w: f32, h: f32) -> Style {
    Style::new().absolute().left(0.0).top(0.0).size(w, h)
}
