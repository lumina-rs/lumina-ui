//! Smooth Live Resize diagnostic ruler.
//!
//! Renders high-contrast edge bars flush against all four sides of the content
//! area, distinct corner fiducials, and a machine-decodable binary barcode
//! encoding the current laid-out `viewport()` width and height in logical
//! pixels. During a live corner drag, any frame where the OS window edge
//! separates from the magenta edge bar, clips the bottom-right orange corner,
//! or disagrees with the decoded barcode size is a wobble frame.
//!
//! ```bash
//! cargo run --release --example resize_ruler
//! ```

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lumina::{AlignItems, Color, JustifyContent, Position, Style, View};
use lumina_ui::layout::{label, vstack};
use lumina_ui::theme::Space;

const EDGE_THICKNESS: f32 = 4.0;
const CORNER_SIZE: f32 = 20.0;
const BIT_COUNT: usize = 14;
const CELL_SIZE: f32 = 10.0;

const BG_COLOR: Color = Color::rgb(18, 22, 28);
const EDGE_COLOR: Color = Color::rgb(255, 0, 255);
const TL_COLOR: Color = Color::rgb(0, 255, 255);
const TR_COLOR: Color = Color::rgb(255, 255, 0);
const BL_COLOR: Color = Color::rgb(0, 255, 0);
const BR_COLOR: Color = Color::rgb(255, 128, 0);
const SYNC_COLOR: Color = Color::rgb(0, 220, 120);
const BIT_ONE: Color = Color::rgb(255, 255, 255);
const BIT_ZERO: Color = Color::rgb(0, 0, 0);
const PLATE_COLOR: Color = Color::rgb(32, 38, 48);

fn barcode_row(value: u32) -> View {
    let mut cells = Vec::with_capacity(BIT_COUNT + 2);
    cells.push(
        View::new().style(
            Style::new()
                .size(CELL_SIZE, CELL_SIZE)
                .background(SYNC_COLOR),
        ),
    );
    for bit in (0..BIT_COUNT).rev() {
        let on = ((value >> bit) & 1) != 0;
        cells.push(
            View::new().style(Style::new().size(CELL_SIZE, CELL_SIZE).background(if on {
                BIT_ONE
            } else {
                BIT_ZERO
            })),
        );
    }
    cells.push(
        View::new().style(
            Style::new()
                .size(CELL_SIZE, CELL_SIZE)
                .background(SYNC_COLOR),
        ),
    );
    View::new()
        .style(Style::new().row().gap(Space::Px(2.0)))
        .children(cells)
}

fn edge_bar(style: Style) -> View {
    View::new().style(style.position(Position::Absolute).background(EDGE_COLOR))
}

fn corner_marker(style: Style, color: Color) -> View {
    View::new().style(
        style
            .position(Position::Absolute)
            .size(CORNER_SIZE, CORNER_SIZE)
            .background(color),
    )
}

fn build_ruler() -> View {
    let vp = lumina_ui::viewport().get();
    let w = vp.width.round().max(0.0) as u32;
    let h = vp.height.round().max(0.0) as u32;

    let barcode = View::new()
        .style(
            Style::new()
                .position(Position::Absolute)
                .left(32.0)
                .top(32.0)
                .column()
                .gap(Space::Px(4.0))
                .padding(Space::Px(4.0))
                .background(PLATE_COLOR),
        )
        .children(vec![barcode_row(w), barcode_row(h)]);

    let center_hud = vstack([
        label(format!("{w} × {h} px")).title().build(),
        label("Drag any window edge or corner to test live resize synchronization")
            .caption()
            .build(),
    ])
    .gap(Space::Sm)
    .align(AlignItems::Center)
    .build();

    View::new()
        .style(
            Style::new()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(BG_COLOR)
                .column()
                .justify(JustifyContent::Center)
                .align(AlignItems::Center),
        )
        .children(vec![
            center_hud,
            // Exact perimeter bars flush to content extents.
            edge_bar(
                Style::new()
                    .left(0.0)
                    .right(0.0)
                    .top(0.0)
                    .height(EDGE_THICKNESS),
            ),
            edge_bar(
                Style::new()
                    .left(0.0)
                    .right(0.0)
                    .bottom(0.0)
                    .height(EDGE_THICKNESS),
            ),
            edge_bar(
                Style::new()
                    .left(0.0)
                    .top(0.0)
                    .bottom(0.0)
                    .width(EDGE_THICKNESS),
            ),
            edge_bar(
                Style::new()
                    .right(0.0)
                    .top(0.0)
                    .bottom(0.0)
                    .width(EDGE_THICKNESS),
            ),
            // Distinct corner fiducials right inside the perimeter bars.
            corner_marker(
                Style::new().left(EDGE_THICKNESS).top(EDGE_THICKNESS),
                TL_COLOR,
            ),
            corner_marker(
                Style::new().right(EDGE_THICKNESS).top(EDGE_THICKNESS),
                TR_COLOR,
            ),
            corner_marker(
                Style::new().left(EDGE_THICKNESS).bottom(EDGE_THICKNESS),
                BL_COLOR,
            ),
            corner_marker(
                Style::new().right(EDGE_THICKNESS).bottom(EDGE_THICKNESS),
                BR_COLOR,
            ),
            barcode,
        ])
}

fn main() {
    lumina_ui::app("Lumina Resize Ruler")
        .size(640, 440)
        .min_size(320, 240)
        .background(BG_COLOR)
        .build(|_cx| build_ruler())
        .run()
        .expect("failed to run resize_ruler");
}
