//! The profiler panel: its header and summary over the frame timeline, and
//! the frame it details beneath, first the latest frame and then the
//! over-budget spike, selected.
//!
//! Every number the panel shows comes from the mock snapshot its scenes give
//! it, so the laid-out tree states what each scene must show: a summary
//! whose cells line up as a grid, a bar per frame scaled so the budget is
//! half the chart and coloured by the band it falls in, and each timing as
//! text over a meter against the longest. Pixels confirm what the tree
//! can't: that the bars draw on the chart's ground and the budget line over
//! them.

use lumina::layout::{Rect, ViewTree};
use lumina::{Color, ViewId};
use lumina_ui::Hsv;
use lumina_ui::theme::{Theme, ThemeContext};

use crate::common::inspect::{
    assert_reads, bounds, children, keyed, labelled, onto, parent, srgb, style, text_color,
    text_run, text_view, texts_under,
};
use crate::common::{Rendered, harness, scenes};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 600;

/// The panel's default budget, one frame at 60 fps, in µs.
const BUDGET_US: f64 = 1_000_000.0 / 60.0;

/// The chart's height. The budget line sits at half of it.
const CHART_HEIGHT: f32 = 80.0;

/// The bands the chart colours a frame by, by its share of the budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Band {
    /// Under three quarters of it.
    Within,
    /// Over three quarters, but within it.
    Near,
    /// Over it.
    Over,
}

impl Band {
    const ALL: [Band; 3] = [Band::Within, Band::Near, Band::Over];

    fn of(us: f64) -> Self {
        match us / BUDGET_US {
            share if share < 0.75 => Band::Within,
            share if share < 1.0 => Band::Near,
            _ => Band::Over,
        }
    }

    /// The hue the band reads as, in degrees: green, amber, red.
    fn hue(self) -> f32 {
        match self {
            Band::Within => 120.0,
            Band::Near => 45.0,
            Band::Over => 0.0,
        }
    }
}

/// One line of a detail section: its name, what it shows, and the meter
/// under it, if it has one.
struct Line {
    name: &'static str,
    shows: &'static str,
    meter: Option<Meter>,
}

/// How full a meter is: in the accent for a measure where more is better,
/// neutral for one where less is.
#[derive(Clone, Copy)]
enum Meter {
    Accent(f64),
    Neutral(f64),
}

/// The mock's GPU passes, each against the longest, and their total.
const GPU_PASSES: [Line; 4] = [
    Line {
        name: "sdf_render",
        shows: "800µs",
        meter: Some(Meter::Accent(1.0)),
    },
    Line {
        name: "blur_down",
        shows: "200µs",
        meter: Some(Meter::Accent(200.0 / 800.0)),
    },
    Line {
        name: "composite",
        shows: "150µs",
        meter: Some(Meter::Accent(150.0 / 800.0)),
    },
    Line {
        name: "Total",
        shows: "1.15ms",
        meter: None,
    },
];

/// The mock's resources: three gauges, the last neutral because less
/// damage is better, then the workload's counts.
const RESOURCES: [Line; 7] = [
    Line {
        name: "Text cache",
        shows: "94% (48 entries)",
        meter: Some(Meter::Accent(0.94)),
    },
    Line {
        name: "Buffer reuse",
        shows: "95% (760/800)",
        meter: Some(Meter::Accent(0.95)),
    },
    Line {
        name: "Damage area",
        shows: "15% (2 regions)",
        meter: Some(Meter::Neutral(0.15)),
    },
    Line {
        name: "Quads",
        shows: "150",
        meter: None,
    },
    Line {
        name: "Text regions",
        shows: "5",
        meter: None,
    },
    Line {
        name: "Draw calls",
        shows: "3",
        meter: None,
    },
    Line {
        name: "Render targets",
        shows: "2",
        meter: None,
    },
];

/// The panel's palette: it draws in the dark theme whatever the ambient one.
fn dark() -> std::rc::Rc<dyn Theme> {
    ThemeContext::current_dark()
}

fn rgb(color: Color) -> [f32; 3] {
    [color.r, color.g, color.b]
}

/// What the chart draws: a bar per frame, in history order, and the budget
/// line over them.
struct Chart {
    id: ViewId,
    area: Rect,
    bars: Vec<ViewId>,
    budget: ViewId,
}

/// The chart, found through the target that selects a frame in it, which
/// covers it and lies over everything it draws.
#[track_caller]
fn chart(tree: &ViewTree) -> Chart {
    let target = labelled(tree, "Frame timeline — click to select a frame");
    let id = parent(tree, target);
    let area = bounds(tree, id);
    assert_eq!(bounds(tree, target), area, "the target covers the chart");
    let mut parts = children(tree, id);
    assert_eq!(parts.pop(), Some(target), "the target lies over the chart");
    let budget = parts.pop().expect("the chart draws its budget line");
    Chart {
        id,
        area,
        bars: parts,
        budget,
    }
}

/// Asserts the chart draws a bar per frame the scenes time, tiling its
/// width in history order, each standing on its floor and as tall as its
/// time with the budget at half the chart, each in its band's colour except
/// `selected`, drawn in the accent; and the budget line across it at half
/// its height. Returns the colour of each band some unselected frame is in.
#[track_caller]
fn assert_chart(tree: &ViewTree, selected: Option<usize>) -> [Option<Color>; 3] {
    let Chart {
        area, bars, budget, ..
    } = chart(tree);
    assert_eq!(area.height, CHART_HEIGHT, "the chart's height");
    let times = scenes::profiler_frame_times();
    assert_eq!(bars.len(), times.len(), "a bar per frame");
    let floor = area.y + area.height;
    let share = area.width / times.len() as f32;
    let mut colors = [None; 3];
    let mut left = area.x;
    for (i, (&bar, &us)) in bars.iter().zip(&times).enumerate() {
        let b = bounds(tree, bar);
        assert_eq!(b.x, left, "bar {i} follows the one before it");
        assert!(
            (b.width - share).abs() < 1.0,
            "bar {i} is {} px wide, a frame's share being {share}",
            b.width
        );
        left = b.x + b.width;
        assert_eq!(b.y + b.height, floor, "bar {i} stands on the floor");
        let tall = (us / BUDGET_US) as f32 * CHART_HEIGHT / 2.0;
        assert!(
            (b.height - tall).abs() <= 0.5,
            "bar {i} is {} px tall for {us} µs, expected {tall}",
            b.height
        );

        let fill = style(tree, bar).background;
        if selected == Some(i) {
            assert_eq!(rgb(fill), rgb(dark().colors().primary), "bar {i}, selected");
            continue;
        }
        let band = Band::of(us);
        let seen = *colors[band as usize].get_or_insert(fill);
        assert_eq!(fill, seen, "bar {i} is in the colour of the {band:?} band");
    }
    assert_eq!(left, area.x + area.width, "the bars fill the chart");

    let line = bounds(tree, budget);
    assert_eq!(
        [line.x, line.width, line.height],
        [area.x, area.width, 1.0],
        "the budget line crosses the chart"
    );
    assert_eq!(
        line.y + line.height,
        floor - CHART_HEIGHT / 2.0,
        "the budget line is at half the chart"
    );
    colors
}

/// Asserts the frame draws the chart its tree declares: its ground on the
/// panel, the spike on the ground, and the budget line over the spike.
#[track_caller]
fn assert_chart_drawn(scene: &Rendered) {
    let tree = &scene.tree;
    let Chart {
        id,
        area,
        bars,
        budget,
    } = chart(tree);
    let fill = |id| style(tree, id).background;
    let read = |x: f32, y: f32| scene.pixel(x as u32, y as u32);
    let panel = fill(keyed(tree, "__profiler_panel"));
    let ground = onto(fill(id), srgb(panel));
    // A GPU stores each blend to within a level, and part of the error
    // beneath shows through the next: the ground is one blend, the spike
    // two, the line three. The chart's top is clear of every bar but the
    // spike, which stops short of it.
    assert_reads(
        read(area.x + area.width / 2.0, area.y + 4.0),
        ground,
        1.0,
        "the chart's ground",
    );

    let spike = bars[scenes::PROFILER_SPIKE];
    let (s, line) = (bounds(tree, spike), bounds(tree, budget));
    let x = s.x + s.width / 2.0;
    let on_ground = onto(fill(spike), ground);
    assert_reads(
        read(x, (s.y + line.y) / 2.0),
        on_ground,
        1.5,
        "the spike above the budget line",
    );
    assert_reads(
        read(x, line.y),
        onto(fill(budget), on_ground),
        2.0,
        "the budget line over the spike",
    );
}

/// The cell of the summary that `name` names.
#[track_caller]
fn cell(tree: &ViewTree, name: &str) -> ViewId {
    parent(tree, text_view(tree, name))
}

/// Asserts `track`'s fill runs from its start to `meter`'s share of its
/// length, in the meter's colour.
#[track_caller]
fn assert_meter(tree: &ViewTree, track: ViewId, meter: Meter, what: &str) {
    let theme = dark();
    let c = theme.colors();
    let (full, color) = match meter {
        Meter::Accent(full) => (full, c.primary),
        Meter::Neutral(full) => (full, c.text_secondary),
    };
    let fill = children(tree, track);
    assert_eq!(fill.len(), 1, "{what}'s meter has one fill");
    let (t, f) = (bounds(tree, track), bounds(tree, fill[0]));
    assert_eq!(f.x, t.x, "{what}'s meter fills from its start");
    let expected = full as f32 * t.width;
    assert!(
        (f.width - expected).abs() <= 0.5,
        "{what}'s meter fills {} of {} px, expected {expected}",
        f.width,
        t.width
    );
    assert_eq!(
        style(tree, fill[0]).background,
        color,
        "{what}'s meter colour"
    );
}

/// Asserts the header shows the badge on the accent, the frame rate in the
/// colour of a frame within budget, and the close button as far from the
/// header's end as the badge is from its start.
#[track_caller]
fn assert_header(tree: &ViewTree, within: Color) {
    let badge = text_run(tree, "PROFILER");
    assert_eq!(
        style(tree, badge.view_id).background,
        dark().colors().primary,
        "the badge's chip"
    );
    assert_eq!(Color::from_linear_array(badge.color), Color::WHITE);
    assert_eq!(text_color(tree, "58 fps"), within, "the frame rate");

    let close = labelled(tree, "Close profiler");
    let header = bounds(tree, parent(tree, close));
    let (b, x) = (bounds(tree, badge.view_id), bounds(tree, close));
    assert_eq!(
        header.x + header.width - (x.x + x.width),
        b.x - header.x,
        "the close button is inset as the badge is"
    );
}

/// Asserts the summary is a grid of two equal columns whose rows line up:
/// the frame rate beside the budget, over the frame time beside the frame
/// count, each cell its name over its value. The budget reads, and its
/// meter fills, in the colour of its band.
#[track_caller]
fn assert_summary(tree: &ViewTree, within: Color) {
    let [fps, budget, frame, frames] =
        ["FPS", "Budget", "Frame", "Frames"].map(|name| bounds(tree, cell(tree, name)));
    assert_eq!(
        (fps.y, fps.height),
        (budget.y, budget.height),
        "the first row lines up"
    );
    assert_eq!(
        (frame.y, frame.height),
        (frames.y, frames.height),
        "the second row lines up"
    );
    assert_eq!(
        (fps.x, fps.width, budget.x),
        (frame.x, frame.width, frames.x),
        "the columns line up"
    );
    assert_eq!(fps.width, budget.width, "the columns are equal");
    assert!(
        fps.y + fps.height < frame.y && fps.x + fps.width < budget.x,
        "the cells don't overlap"
    );

    let theme = dark();
    let c = theme.colors();
    for (name, value, color) in [
        ("FPS", "58", c.primary),
        ("Budget", "50%", within),
        ("Frame", "8.40ms", c.primary),
        ("Frames", "60", c.text_secondary),
    ] {
        let runs = texts_under(tree, cell(tree, name));
        let read: Vec<&str> = runs.iter().map(|run| run.text.as_str()).collect();
        assert_eq!(read, [name, value], "the {name} cell");
        assert_eq!(
            Color::from_linear_array(runs[1].color),
            color,
            "{name}'s value"
        );
    }

    let track = children(tree, cell(tree, "Budget"))[2];
    let fill = children(tree, track)[0];
    assert_eq!(style(tree, fill).background, within, "the budget's meter");
    let (t, f) = (bounds(tree, track), bounds(tree, fill));
    let expected = (8400.0 / BUDGET_US) as f32 * t.width;
    assert!(
        f.x == t.x && (f.width - expected).abs() <= 0.5,
        "the budget's meter fills {} of {} px, expected {expected}",
        f.width,
        t.width
    );
}

/// Asserts the chart is as far from the panel's edges, and from the rules
/// above and below it, as the summary's cells are from theirs.
#[track_caller]
fn assert_chart_inset(tree: &ViewTree) {
    let panel = bounds(tree, keyed(tree, "__profiler_panel"));
    let rules: Vec<Rect> = children(tree, keyed(tree, "__profiler_panel"))
        .into_iter()
        .map(|id| bounds(tree, id))
        .filter(|r| r.height == 1.0 && r.width == panel.width)
        .collect();
    assert_eq!(rules.len(), 3, "rules under the header, summary and chart");
    // [top, right, bottom, left]
    let inset = |top: f32, right: f32, bottom: f32, left: f32, above: Rect, below: Rect| {
        [
            top - (above.y + above.height),
            panel.x + panel.width - right,
            below.y - bottom,
            left - panel.x,
        ]
    };
    let (first, last) = (
        bounds(tree, cell(tree, "FPS")),
        bounds(tree, cell(tree, "Frames")),
    );
    let cells = inset(
        first.y,
        last.x + last.width,
        last.y + last.height,
        first.x,
        rules[0],
        rules[1],
    );
    let area = chart(tree).area;
    let chart = inset(
        area.y,
        area.x + area.width,
        area.y + area.height,
        area.x,
        rules[1],
        rules[2],
    );
    assert_eq!(
        chart, cells,
        "the chart is inset as the summary's cells are"
    );
}

/// Asserts the detail section titled `title` is open and shows `lines` top
/// to bottom: each its name at its start and what it shows at its end, in
/// the accent, over its meter if it has one.
#[track_caller]
fn assert_section(tree: &ViewTree, title: &str, lines: &[Line]) {
    let section = parent(tree, parent(tree, text_view(tree, title)));
    let parts = children(tree, section);
    assert_eq!(parts.len(), 2, "{title} is open");
    let rows = children(tree, parts[1]);
    assert_eq!(rows.len(), lines.len(), "{title}'s lines");
    for (&row, line) in rows.iter().zip(lines) {
        let what = format!("{title}: {}", line.name);
        let (text, track) = match line.meter {
            Some(_) => {
                let parts = children(tree, row);
                (parts[0], Some(parts[1]))
            }
            None => (row, None),
        };
        let runs = texts_under(tree, text);
        let read: Vec<&str> = runs.iter().map(|run| run.text.as_str()).collect();
        assert_eq!(read, [line.name, line.shows], "{what}");
        assert_eq!(
            Color::from_linear_array(runs[1].color),
            dark().colors().primary,
            "{what}'s value"
        );
        let r = bounds(tree, text);
        let (name, shows) = (bounds(tree, runs[0].view_id), bounds(tree, runs[1].view_id));
        assert_eq!(
            (name.x, shows.x + shows.width),
            (r.x, r.x + r.width),
            "{what} spans its row"
        );
        if let (Some(meter), Some(track)) = (line.meter, track) {
            assert_meter(tree, track, meter, &what);
        }
    }
}

/// Asserts the detail names `frame` and its `time` at the two ends of its
/// row, over the CPU phases `cpu`, the GPU passes and the resources, in
/// that order.
#[track_caller]
fn assert_detail(tree: &ViewTree, frame: &str, time: &str, cpu: &[Line]) {
    let row = parent(tree, text_view(tree, frame));
    let read: Vec<String> = texts_under(tree, row)
        .into_iter()
        .map(|run| run.text)
        .collect();
    assert_eq!(read, [frame, time], "the frame and its time");

    let mut above = bounds(tree, row);
    for (title, lines) in [
        ("CPU Phases", cpu),
        ("GPU Passes", &GPU_PASSES[..]),
        ("Resources", &RESOURCES[..]),
    ] {
        assert_section(tree, title, lines);
        let header = bounds(tree, parent(tree, text_view(tree, title)));
        assert!(
            header.y >= above.y + above.height,
            "{title} lies below what comes before it"
        );
        above = header;
    }
}

/// The panel detailing the latest frame: the header and the summary over a
/// chart that draws every band, and the frame's timings.
#[test]
fn profiler_panel() {
    let mut harness = harness(WIDTH, HEIGHT);
    let scene = harness
        .render("profiler_panel", scenes::profiler_panel())
        .expect("render");
    let tree = &scene.tree;
    assert_chart_inset(tree);
    let colors = assert_chart(tree, None);
    let [within, near, over] = Band::ALL.map(|band| {
        let color = colors[band as usize].unwrap_or_else(|| panic!("a frame is {band:?}"));
        let off = (Hsv::from_color(color).h - band.hue() + 180.0).rem_euclid(360.0) - 180.0;
        assert!(
            off.abs() <= 30.0,
            "the {band:?} band's colour is {off}° from its hue"
        );
        color
    });
    assert!(
        within != near && near != over && over != within,
        "each band has its own colour"
    );
    assert_chart_drawn(&scene);
    assert_header(tree, within);
    assert_summary(tree, within);
    assert_detail(
        tree,
        "Frame #1042",
        "8.40ms",
        &[
            Line {
                name: "prepare",
                shows: "1.20ms",
                meter: Some(Meter::Accent(1200.0 / 2400.0)),
            },
            Line {
                name: "render",
                shows: "2.40ms",
                meter: Some(Meter::Accent(1.0)),
            },
            Line {
                name: "submit",
                shows: "400µs",
                meter: Some(Meter::Accent(400.0 / 2400.0)),
            },
            Line {
                name: "convert_quads",
                shows: "600µs",
                meter: Some(Meter::Accent(600.0 / 2400.0)),
            },
        ],
    );
}

/// Selecting the spike draws its bar in the accent in place of its band's
/// colour, every other bar keeping its own, and details the spike's frame.
#[test]
fn profiler_panel_selected() {
    let mut harness = harness(WIDTH, HEIGHT);
    let scene = harness
        .render("profiler_panel_selected", scenes::profiler_panel_selected())
        .expect("render");
    let tree = &scene.tree;
    assert_chart_inset(tree);
    assert_chart(tree, Some(scenes::PROFILER_SPIKE));
    assert_chart_drawn(&scene);
    assert_detail(
        tree,
        "Frame #1084",
        "22.00ms",
        &[
            Line {
                name: "prepare",
                shows: "3.80ms",
                meter: Some(Meter::Accent(3800.0 / 12000.0)),
            },
            Line {
                name: "render",
                shows: "12.00ms",
                meter: Some(Meter::Accent(1.0)),
            },
            Line {
                name: "submit",
                shows: "1.20ms",
                meter: Some(Meter::Accent(1200.0 / 12000.0)),
            },
        ],
    );
}
