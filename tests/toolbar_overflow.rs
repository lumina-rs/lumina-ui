//! A toolbar that runs out of room gives way instead of drawing over itself.
//!
//! Widths only exist after layout, and only with a text measurer — a bar's
//! labels are text — so these run on the widget harness and settle the way the
//! app does: build, feed the measured sizes back, rebuild. What they assert is
//! what a user can reach, which is what the accessibility tree holds: a folded
//! item is inside a box that hides it from assistive technology and from the
//! pointer alike.

#![cfg(all(feature = "testing", feature = "example-scenes"))]

mod common;

use common::{TreeTestHarness, WidgetTestHarness, inspect};
use lumina::layout::ViewTree;
use lumina::{Style, TextureId, View};
use lumina_ui::{ToolbarItem, ToolbarOverflow, ToolbarPriority, toolbar};

const H: u32 = 80;
/// Wide enough for the widest case below, so one GPU context serves them all.
const MAX_W: u32 = 1300;

/// A bar with a readout that should go first, three buttons, and a separator.
fn items() -> Vec<ToolbarItem> {
    vec![
        ToolbarItem::text("Open…", || {}),
        ToolbarItem::Separator,
        ToolbarItem::text("Rotate", || {}).priority(ToolbarPriority::Normal),
        ToolbarItem::label("13 photographs").priority(ToolbarPriority::Low),
        ToolbarItem::text("Info", || {}).priority(ToolbarPriority::High),
    ]
}

/// Lays the bar out at `width` on CPU, feeds measured sizes back and rebuilds.
fn settle_tree(
    harness: &mut TreeTestHarness,
    overflow: &ToolbarOverflow,
    width: f32,
    items: fn() -> Vec<ToolbarItem>,
) -> ViewTree {
    let bar = |items: Vec<ToolbarItem>| {
        View::new()
            .style(Style::new().width(width).column())
            .child(toolbar(items).overflow(overflow).build())
    };
    let mut tree = harness.view_to_tree(bar(items())).expect("tree");
    lumina_ui::apply_measured_sizes(&tree);
    harness.set_root(&mut tree, bar(items())).expect("set_root");
    harness.layout(&mut tree).expect("layout");
    lumina_ui::apply_measured_sizes(&tree);
    tree
}

/// Lays the bar out at `width`, feeds the measured sizes back and rebuilds —
/// the app's second frame, the first one the fit is right in.
fn settle(
    harness: &mut WidgetTestHarness,
    overflow: &ToolbarOverflow,
    width: f32,
    items: fn() -> Vec<ToolbarItem>,
) -> ViewTree {
    let bar = |items: Vec<ToolbarItem>| {
        View::new()
            .style(Style::new().width(width).column())
            .child(toolbar(items).overflow(overflow).build())
    };
    let mut tree = harness.view_to_tree(bar(items())).expect("tree");
    lumina_ui::apply_measured_sizes(&tree);
    harness.set_root(&mut tree, bar(items())).expect("set_root");
    harness.layout(&mut tree).expect("layout");
    // The rebuild replaced every view, so the post-layout pass that turns an
    // icon's SVG into a texture has to run again — as it does every frame in
    // the runner. Without it the ⋯ draws as an unresolved box.
    harness.context_mut().resolve_images(&mut tree, 1.0);
    lumina_ui::apply_measured_sizes(&tree);
    tree
}

/// The text a user can reach: everything not inside a subtree hidden from
/// assistive technology, which is where folded items are put.
fn reachable_text(tree: &ViewTree) -> Vec<String> {
    fn walk(view: &View, out: &mut Vec<String>) {
        if view.a11y().hidden {
            return;
        }
        if let Some(content) = view.text_content()
            && !content.text.is_empty()
        {
            out.push(content.text.clone());
        }
        for child in view.child_views() {
            walk(child, out);
        }
    }
    let mut out = Vec::new();
    walk(tree.root(), &mut out);
    out
}

/// The bar published as a toolbar.
fn toolbar_of(tree: &ViewTree) -> lumina::ViewId {
    let mut bar = None;
    tree.for_each_view(|view| {
        if bar.is_none() && view.a11y().role == lumina::a11y::Role::Toolbar {
            bar = Some(view.id());
        }
    });
    bar.expect("the bar is published as a toolbar")
}

/// Whether the ⋯ button is in the bar.
fn has_more(tree: &ViewTree) -> bool {
    let mut found = false;
    tree.for_each_view(|view| {
        if view.a11y().label.as_deref() == Some("More") {
            found = true;
        }
    });
    found
}

#[test]
fn a_bar_with_room_folds_nothing() {
    let mut harness = TreeTestHarness::new(MAX_W, H);
    let overflow = ToolbarOverflow::new();
    let tree = settle_tree(&mut harness, &overflow, 1200.0, items);

    let text = reachable_text(&tree);
    for expected in ["Open…", "Rotate", "13 photographs", "Info"] {
        assert!(text.iter().any(|t| t == expected), "{expected} in {text:?}");
    }
    assert!(!has_more(&tree), "nothing folded, so no ⋯");
}

/// The readout is what a reader can do without, so it goes first however far
/// from the trailing end it sits.
#[test]
fn the_lowest_priority_item_folds_first() {
    let mut harness = TreeTestHarness::new(MAX_W, H);
    let overflow = ToolbarOverflow::new();
    let tree = settle_tree(&mut harness, &overflow, 260.0, items);

    let text = reachable_text(&tree);
    assert!(
        !text.iter().any(|t| t == "13 photographs"),
        "the readout folded: {text:?}"
    );
    assert!(
        text.iter().any(|t| t == "Info"),
        "the control the bar is for stayed: {text:?}"
    );
    // A readout folds away rather than into the menu, so nothing has landed
    // in a ⋯ yet — and the bar must not grow one that opens on nothing.
    assert!(!has_more(&tree), "no ⋯ for a readout alone");
}

/// A label folds away rather than into the menu, so folding it alone leaves
/// nothing to put in the ⋯ — but the button that folds next does appear there.
#[test]
fn what_folds_is_offered_in_the_menu() {
    let mut harness = TreeTestHarness::new(MAX_W, H);
    let overflow = ToolbarOverflow::new();
    let tree = settle_tree(&mut harness, &overflow, 170.0, items);

    let text = reachable_text(&tree);
    assert!(has_more(&tree));
    assert!(
        !text.iter().any(|t| t == "Rotate"),
        "a second item folded at this width: {text:?}"
    );
}

/// Widening brings folded items back without another seed frame: their widths
/// were measured all along, in the fold row.
#[test]
fn widening_brings_folded_items_back_in_one_frame() {
    let mut harness = TreeTestHarness::new(MAX_W, H);
    let overflow = ToolbarOverflow::new();
    let narrow = settle_tree(&mut harness, &overflow, 170.0, items);
    assert!(has_more(&narrow), "a button folded, so there is a ⋯");

    let wide = settle_tree(&mut harness, &overflow, 1200.0, items);
    let text = reachable_text(&wide);
    assert!(
        text.iter().any(|t| t == "13 photographs"),
        "back in the bar: {text:?}"
    );
    assert!(
        text.iter().any(|t| t == "Rotate"),
        "and so is the button: {text:?}"
    );
    assert!(!has_more(&wide), "and the ⋯ went away");
}

/// The property that matters at every width: whatever the bar decides, it
/// never lays an item out past its own trailing edge.
#[test]
fn no_item_is_ever_past_the_bars_edge() {
    let mut harness = TreeTestHarness::new(MAX_W, H);

    let mut width = 200.0_f32;
    while width <= 1200.0 {
        // One bar's measurements per width: a bar that has been through
        // another width is a different test.
        let overflow = ToolbarOverflow::new();
        let tree = settle_tree(&mut harness, &overflow, width, items);

        // Only the bar's own subtree: the runner's root viewport around it
        // spans the window.
        let bar = find_toolbar(tree.root()).expect("the bar is published as a toolbar");
        let bounds = tree.get_bounds(bar.id()).expect("bar bounds");
        let right = bounds.x + bounds.width;

        let mut overhang: Vec<(f32, String)> = Vec::new();
        let mut collect = |view: &View| {
            if view.a11y().hidden {
                return;
            }
            if let Some(rect) = tree.get_bounds(view.id())
                && rect.width > 0.0
                && rect.x + rect.width > right + 0.5
            {
                let what = view
                    .text_content()
                    .map(|c| c.text.clone())
                    .or_else(|| view.a11y().label.clone())
                    .unwrap_or_default();
                overhang.push((rect.x + rect.width, what));
            }
        };
        fn walk(view: &View, f: &mut impl FnMut(&View)) {
            if view.a11y().hidden {
                return;
            }
            f(view);
            for child in view.child_views() {
                walk(child, f);
            }
        }
        walk(bar, &mut collect);
        assert!(
            overhang.is_empty(),
            "at {width}px the bar ends at {right} but something reaches past it: {overhang:?}"
        );

        width += 20.0;
    }
}

/// The first view published as a toolbar, depth first.
fn find_toolbar(view: &View) -> Option<&View> {
    if view.a11y().role == lumina::a11y::Role::Toolbar {
        return Some(view);
    }
    view.child_views().iter().find_map(find_toolbar)
}

const TITLE: &str = "a photograph whose filename is longer than any bar it sits in.jpeg";

/// A title between two buttons, the image viewer's bar.
fn titled_items() -> Vec<ToolbarItem> {
    vec![
        ToolbarItem::text("Open…", || {}),
        ToolbarItem::title(TITLE),
        ToolbarItem::text("Info", || {}).priority(ToolbarPriority::High),
    ]
}

/// A title too long for the bar truncates into the gap between the items
/// around it, rather than pushing the trailing item past the bar's edge.
#[test]
fn a_title_gives_way_to_the_items_after_it() {
    let mut harness = TreeTestHarness::new(MAX_W, H);
    for width in [240.0_f32, 320.0, 400.0] {
        let overflow = ToolbarOverflow::new();
        let tree = settle_tree(&mut harness, &overflow, width, titled_items);

        let bounds_of = |text: &str| {
            let mut found = None;
            tree.for_each_view(|view| {
                if view.text_content().is_some_and(|c| c.text == text) {
                    found = tree.get_bounds(view.id());
                }
            });
            found.unwrap_or_else(|| panic!("{text} laid out at {width}px"))
        };
        let title = bounds_of(TITLE);
        let info = bounds_of("Info");

        assert!(title.width > 0.0, "at {width}px the title has room to show");
        assert!(
            title.x + title.width <= info.x + 0.5,
            "at {width}px the title ends at {} but Info starts at {}",
            title.x + title.width,
            info.x
        );
        assert!(
            info.x + info.width <= width + 0.5,
            "at {width}px Info ends at {}",
            info.x + info.width
        );
    }
}

/// What a folded bar looks like: the items that fit, and the ⋯ at the trailing
/// end holding the rest, inside the bar's padding, its icon resolved and
/// drawn. Rendered from a settled tree, because a bar that has not been
/// measured has not folded yet.
#[test]
fn toolbar_overflow_folded() {
    let mut harness = pollster::block_on(WidgetTestHarness::new(170, 60)).expect("harness");
    let overflow = ToolbarOverflow::new();
    let tree = settle(&mut harness, &overflow, 170.0, items);
    assert!(has_more(&tree), "the scene is the folded one");
    let scene = harness
        .render_tree("toolbar_overflow_folded", tree)
        .expect("render");
    let tree = &scene.tree;

    let theme = inspect::theme();
    let more = inspect::labelled(tree, "More");
    let (button, bar) = (
        inspect::bounds(tree, more),
        inspect::bounds(tree, toolbar_of(tree)),
    );
    assert!(
        button.x + button.width <= bar.x + bar.width - theme.toolbar().padding_horizontal,
        "the ⋯ ends inside the bar's padding"
    );
    let glyph = inspect::children(tree, more)[0];
    let icons = theme
        .widget_icons()
        .expect("the harness loads widget icons");
    assert!(
        inspect::svg_of(tree, glyph) == inspect::icon_svg(icons.more_horizontal),
        "the ⋯ draws the more icon"
    );
    assert_ne!(
        inspect::style(tree, glyph).texture_id(),
        TextureId::NONE,
        "its icon resolved"
    );
    // Resolved, the icon draws its dots in the text colour; unresolved, it
    // would fill its box.
    let g = inspect::bounds(tree, glyph);
    let (ink, page) = (
        inspect::srgb(theme.colors().text),
        inspect::srgb(theme.toolbar().background.unwrap_or(theme.colors().surface)),
    );
    let reads = |target: [f32; 3]| {
        (g.y as u32..(g.y + g.height) as u32)
            .flat_map(|y| (g.x as u32..(g.x + g.width) as u32).map(move |x| (x, y)))
            .any(|(x, y)| {
                let pixel = scene.pixel(x, y);
                (0..3).all(|c| (f32::from(pixel[c]) - target[c]).abs() <= 1.0)
            })
    };
    assert!(
        reads(ink) && reads(page),
        "the ⋯ draws dots, not a filled box"
    );
}
