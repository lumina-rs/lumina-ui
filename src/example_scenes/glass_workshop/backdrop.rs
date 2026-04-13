//! Backdrop pattern views.
//!
//! A backdrop is the bottom layer of the scene frame (z=0). Glass panels above
//! sample it through their blur + displacement pipelines, so a patterned
//! backdrop is what makes material knobs visible at a glance.

use lumina::{Color, Style, View};

use super::state::BackdropPattern;

/// Builds the backdrop view sized to the scene frame. Absolutely positioned
/// at `(0, 0)` inside its parent so the scene frame can layer it under the
/// element list without flex ordering concerns.
pub fn backdrop_view(pattern: BackdropPattern, scene_w: f32, scene_h: f32) -> View {
    match pattern {
        BackdropPattern::Solid(color) => solid_view(color, scene_w, scene_h),
        BackdropPattern::Checkerboard { cell } => checkerboard_view(cell, scene_w, scene_h),
    }
}

fn solid_view(color: Color, w: f32, h: f32) -> View {
    View::new().style(scene_rect_style(w, h).background(color))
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
                children.push(View::new().style(
                    Style::new()
                        .absolute()
                        .left(c as f32 * cell)
                        .top(r as f32 * cell)
                        .size(cell, cell)
                        .background(Color::BLACK),
                ));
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
