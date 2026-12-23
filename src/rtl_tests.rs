//! RTL (Right-to-Left) integration tests for `lumina-ui`.

use std::collections::{HashMap, HashSet};

use lumina::layout::TextMeasurer;
use lumina::{
    Direction, Edge, InteractionContext, Key, KeyEvent, Modifiers, PointerEvent, PointerEventKind,
    ResolvedDirection, Signal, Style, TextHitCache, TextureId, View, ViewTree,
};

use crate::overlay::{Alignment, DrawerEdge, PresentExt, StandardResolver};
use crate::scroll_registry::{drive_bounds, drive_offsets};
use crate::widgets::{
    IconSource, ScrollController, TextFieldState, TreeNode, breadcrumb, disclosure_group, icon,
    progress_bar, scroll_view, segmented_control, slider, tabs, text_input, toggle, tree_view,
};
use crate::{current_direction, with_direction, with_resolved_direction};

struct FixedMeasurer;

impl TextMeasurer for FixedMeasurer {
    fn measure_text(
        &mut self,
        text: &str,
        font_size: f32,
        line_height: f32,
        _max_width: Option<f32>,
        _font_weight: Option<u16>,
        _font_family: Option<&str>,
    ) -> (f32, f32) {
        let w = (text.chars().count() as f32) * font_size * 0.5;
        (w.max(8.0), line_height)
    }
}

#[test]
fn ambient_direction_scopes_nest_and_restore() {
    assert_eq!(current_direction(), ResolvedDirection::Ltr);
    let inner = with_resolved_direction(ResolvedDirection::Rtl, || {
        assert_eq!(current_direction(), ResolvedDirection::Rtl);
        with_resolved_direction(ResolvedDirection::Ltr, || {
            assert_eq!(current_direction(), ResolvedDirection::Ltr);
            42
        })
    });
    assert_eq!(inner, 42);
    assert_eq!(current_direction(), ResolvedDirection::Ltr);

    // Direction::Auto preserves inherited resolved direction.
    with_resolved_direction(ResolvedDirection::Rtl, || {
        let v = with_direction(Direction::Auto, || {
            assert_eq!(current_direction(), ResolvedDirection::Rtl);
            View::new()
        });
        let tree = ViewTree::new(v).expect("tree");
        assert_eq!(tree.root_direction(), ResolvedDirection::Ltr);
    });
}

#[test]
fn component_preserves_rtl_direction_across_partial_rebuilds() {
    let tick = Signal::new(0u32);
    let observed = Signal::new(ResolvedDirection::Ltr);

    let root = with_direction(Direction::Rtl, || {
        let tick = tick.clone();
        let observed = observed.clone();
        crate::component("rtl-comp", move || {
            let _ = tick.get();
            observed.set(current_direction());
            View::new().key("inner")
        })
    });

    assert_eq!(observed.get_untracked(), ResolvedDirection::Rtl);
    assert_eq!(current_direction(), ResolvedDirection::Ltr);

    // Mutating the signal outside the RTL scope triggers a partial rebuild
    // that must restore the captured RTL ambient direction.
    observed.set(ResolvedDirection::Ltr);
    let mut tree = ViewTree::new(root).expect("tree");
    tick.set(1);
    crate::component::process_partial_updates(&mut tree, |_, _| {});
    assert_eq!(observed.get_untracked(), ResolvedDirection::Rtl);
    assert_eq!(current_direction(), ResolvedDirection::Ltr);
}

#[test]
fn icon_mirror_in_rtl_mirrors_glyphs_and_svg_scale() {
    let ltr_glyph = icon(IconSource::Glyph('\u{2192}'))
        .mirror_in_rtl(true)
        .build();
    assert_eq!(
        ltr_glyph.text_content().map(|t| t.text.as_str()),
        Some("\u{2192}")
    );

    let rtl_glyph = with_direction(Direction::Rtl, || {
        icon(IconSource::Glyph('\u{2192}'))
            .mirror_in_rtl(true)
            .build()
    });
    assert_eq!(
        rtl_glyph.text_content().map(|t| t.text.as_str()),
        Some("\u{2190}")
    );

    // Without opt-in, glyph is not mirrored in RTL.
    let unmirrored = with_direction(Direction::Rtl, || {
        icon(IconSource::Glyph('\u{2192}')).build()
    });
    assert_eq!(
        unmirrored.text_content().map(|t| t.text.as_str()),
        Some("\u{2192}")
    );

    // Texture icon mirrors horizontally via scale_3d(-1, 1, 1) in RTL.
    let rtl_tex = with_direction(Direction::Rtl, || {
        icon(IconSource::Texture(TextureId(7)))
            .mirror_in_rtl(true)
            .build()
    });
    let rtl_tree = ViewTree::new(rtl_tex).expect("rtl tex tree");
    let rtl_style = rtl_tree
        .get_style(rtl_tree.root().id())
        .expect("rtl tex style");
    assert_eq!(rtl_style.scale_3d_val(), [-1.0, 1.0, 1.0]);

    let ltr_tex = icon(IconSource::Texture(TextureId(7)))
        .mirror_in_rtl(true)
        .build();
    let ltr_tree = ViewTree::new(ltr_tex).expect("ltr tex tree");
    let ltr_style = ltr_tree
        .get_style(ltr_tree.root().id())
        .expect("ltr tex style");
    assert_eq!(ltr_style.scale_3d_val(), [1.0, 1.0, 1.0]);
}

#[test]
fn drawer_edge_and_alignment_resolve_in_rtl() {
    assert_eq!(
        DrawerEdge::Leading.resolve_for(ResolvedDirection::Ltr),
        Edge::Left
    );
    assert_eq!(
        DrawerEdge::Leading.resolve_for(ResolvedDirection::Rtl),
        Edge::Right
    );
    assert_eq!(
        DrawerEdge::Trailing.resolve_for(ResolvedDirection::Rtl),
        Edge::Left
    );
    assert_eq!(
        DrawerEdge::Top.resolve_for(ResolvedDirection::Rtl),
        Edge::Top
    );

    with_resolved_direction(ResolvedDirection::Rtl, || {
        assert_eq!(DrawerEdge::Leading.resolve(), Edge::Right);
        assert_eq!(DrawerEdge::Trailing.resolve(), Edge::Left);
    });

    assert_eq!(
        Alignment::BottomStart.resolve_for(ResolvedDirection::Rtl),
        Alignment::BottomEnd
    );
    assert_eq!(
        Alignment::EndTop.resolve_for(ResolvedDirection::Rtl),
        Alignment::StartTop
    );
    assert_eq!(
        Alignment::Start.resolve_for(ResolvedDirection::Rtl),
        Alignment::End
    );
}

#[test]
fn leading_drawer_anchors_on_right_and_inherits_rtl_in_rtl_tree() {
    let open = Signal::new(true);
    let content = View::new()
        .key("host")
        .style(
            Style::new()
                .width(800.0)
                .height(600.0)
                .direction(Direction::Rtl),
        )
        .drawer(DrawerEdge::Leading, &open, || {
            View::new()
                .key("drawer-body")
                .style(Style::new().width_percent(100.0).height_percent(100.0))
        });

    let mut tree = ViewTree::new(content).expect("tree");
    tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
    let mut measurer = FixedMeasurer;
    tree.compute_layout_with_text(800.0, 600.0, &mut measurer)
        .expect("layout");

    let layer = tree.overlays().next().expect("drawer overlay layer");
    let offset = layer.tree.transform().expect("drawer transform").offset;
    // Default drawer width is 280px; Leading in RTL anchors at right edge: 800 - 280 = 520.
    assert!(
        (offset.0 - 520.0).abs() < 1.0,
        "expected RTL leading drawer at x=520, got {}",
        offset.0
    );
    assert_eq!(layer.tree.root_direction(), ResolvedDirection::Rtl);
}

#[test]
fn dropdown_bottom_start_aligns_right_edge_in_rtl_tree() {
    let open = Signal::new(true);
    let trigger = crate::overlay::Dropdown::new(&open)
        .trigger(
            View::new()
                .style(Style::new().width(100.0).height(32.0))
                .child(
                    View::new()
                        .key("trigger-inner")
                        .style(Style::new().width_percent(100.0).height_percent(100.0)),
                ),
        )
        .content(|| {
            View::new()
                .key("menu")
                .style(Style::new().width(160.0).height(80.0))
        })
        .placement(Alignment::BottomStart)
        .offset(4.0)
        .flip(false)
        .build();

    // Place trigger at x=300..400 in an 800px RTL container (400px from right).
    let root = View::new()
        .style(
            Style::new()
                .row()
                .width(800.0)
                .height(600.0)
                .direction(Direction::Rtl)
                .padding_inline_start(lumina::Space::Px(400.0)),
        )
        .child(trigger);

    let mut tree = ViewTree::new(root).expect("tree");
    tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
    let mut measurer = FixedMeasurer;
    tree.compute_layout_with_text(800.0, 600.0, &mut measurer)
        .expect("layout");

    let (_, trigger_bounds) = tree.view_by_key("trigger-inner").expect("trigger");
    let layer = tree.overlays().next().expect("dropdown overlay");
    let offset = layer.tree.transform().expect("dropdown transform").offset;
    let menu_right = offset.0 + 160.0;
    let trigger_right = trigger_bounds.x + trigger_bounds.width;
    assert!(
        (menu_right - trigger_right).abs() < 1.0,
        "RTL BottomStart dropdown right edge ({menu_right}) should align with trigger right ({trigger_right})"
    );
    assert_eq!(layer.tree.root_direction(), ResolvedDirection::Rtl);
}

#[test]
fn rtl_scroll_view_drives_direction_positive_translation_and_flipped_keys() {
    let controller = ScrollController::horizontal(200.0, 600.0);
    let scroll_sig = controller.scroll_signal().clone();

    let view = with_direction(Direction::Rtl, || {
        let wide = View::new()
            .key("rtl-wide")
            .style(Style::new().width(600.0).height(100.0).flex_shrink(0.0));
        View::new()
            .style(
                Style::new()
                    .width(200.0)
                    .height(120.0)
                    .direction(Direction::Rtl),
            )
            .child(
                scroll_view(wide)
                    .controller(&controller)
                    .key_prefix("rtl-sv")
                    .viewport_width(200.0)
                    .viewport_height(120.0)
                    .build(),
            )
    });

    let mut tree = ViewTree::new(view).expect("tree");
    let mut measurer = FixedMeasurer;
    tree.compute_layout_with_text(200.0, 120.0, &mut measurer)
        .expect("layout");

    drive_bounds(&tree);
    assert_eq!(
        scroll_sig.get_untracked().direction(),
        ResolvedDirection::Rtl
    );

    // Key::Left in RTL scrolls forward toward inline-end (increases offset_x).
    let mut ctx = InteractionContext::new();
    ctx.set_focused(Some("rtl-sv-scroll-viewport"));
    tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Left, Modifiers::default()));
    let after_left = scroll_sig.get_untracked().offset_x();
    assert!(
        after_left > 0.0,
        "Key::Left in RTL horizontal scroll should increase logical offset_x, got {after_left}"
    );

    // Content translation in RTL is +offset_x (moving content rightward to reveal left overflow).
    drive_offsets(&mut tree);
    let vp_id = tree.id_for_key("rtl-sv-scroll-viewport").expect("vp");
    let applied = tree.scroll_offset(vp_id).unwrap_or((0.0, 0.0));
    assert!(
        (applied.0 - after_left).abs() < 0.01,
        "RTL scroll_view content translation should be +offset_x ({after_left}), got {}",
        applied.0
    );

    // Horizontal scrollbar thumb translates leftward (-along) as offset_x increases.
    if let Some(thumb_id) = tree.id_for_key("rtl-sv-scrollbar-h-thumb") {
        let thumb_off = tree.scroll_offset(thumb_id).unwrap_or((0.0, 0.0));
        assert!(
            thumb_off.0 < 0.0,
            "RTL horizontal scrollbar thumb should translate leftward (negative), got {}",
            thumb_off.0
        );
    }

    // Key::Right scrolls back toward inline-start (0.0).
    tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Right, Modifiers::default()));
    assert!(
        scroll_sig.get_untracked().offset_x() < 0.01,
        "Key::Right should return to 0.0"
    );
}

#[test]
fn rtl_text_input_steps_visually_via_text_hit_cache() {
    // Pure RTL text "שלום" (4 Hebrew chars, 2 bytes each = 8 bytes).
    // Visual left-to-right order of byte boundaries on screen: 8 (leftmost), 6, 4, 2, 0 (rightmost).
    let text = "שלום";
    let state = TextFieldState::new(text);
    state.with_field(|f| f.set_cursor(0)); // logical start = visual right edge

    let key = "rtl-input";
    let text_key = format!("{key}-text");
    let mut cache = TextHitCache::default();
    cache.rows = vec![vec![(0.0, 8), (10.0, 6), (20.0, 4), (30.0, 2), (40.0, 0)]];
    cache.line_height = 16.0;
    cache.rtl = true;
    crate::set_text_hit_cache(HashMap::from([(text_key, cache)]));

    let view = with_direction(Direction::Rtl, || text_input(&state).key(key).build());
    let mut tree = ViewTree::new(view).expect("tree");
    let mut measurer = FixedMeasurer;
    tree.compute_layout_with_text(200.0, 40.0, &mut measurer)
        .expect("layout");

    let mut ctx = InteractionContext::new();
    ctx.set_focused(Some(key));

    // Pressing Left moves visually left: byte 0 -> byte 2 -> byte 4.
    tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Left, Modifiers::default()));
    assert_eq!(state.cursor(), 2);
    tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Left, Modifiers::default()));
    assert_eq!(state.cursor(), 4);

    // Pressing Right moves visually right: byte 4 -> byte 2.
    tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Right, Modifiers::default()));
    assert_eq!(state.cursor(), 2);

    // Shift+Left extends selection visually left: anchor 2 -> active 4.
    let shift = Modifiers {
        shift: true,
        ..Default::default()
    };
    tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Left, shift));
    let sel = state.selection();
    assert_eq!(sel, (2, 4));
}

#[test]
fn rtl_slider_flips_pointer_and_arrow_keys() {
    let val = Signal::new(0.5_f32);
    let view = with_direction(Direction::Rtl, || {
        View::new()
            .style(
                Style::new()
                    .width(200.0)
                    .height(40.0)
                    .direction(Direction::Rtl),
            )
            .child(
                slider(&val)
                    .range(0.0, 100.0)
                    .step(10.0)
                    .key("rtl-slider")
                    .build(),
            )
    });

    let mut tree = ViewTree::new(view).expect("tree");
    let mut measurer = FixedMeasurer;
    tree.compute_layout_with_text(200.0, 40.0, &mut measurer)
        .expect("layout");

    let (_, bounds) = tree.view_by_key("rtl-slider").expect("slider");
    let mut ctx = InteractionContext::new();

    // Clicking near physical right edge in RTL gives minimum (0.0).
    let right_click = PointerEvent::new(
        bounds.x + bounds.width - 2.0,
        bounds.y + bounds.height / 2.0,
    );
    tree.handle_pointer_event(&mut ctx, right_click, PointerEventKind::Down);
    assert!(
        (val.get_untracked() - 0.0).abs() < 0.01,
        "RTL right edge click should be min (0), got {}",
        val.get_untracked()
    );

    // Clicking near physical left edge in RTL gives maximum (100.0).
    let left_click = PointerEvent::new(bounds.x + 2.0, bounds.y + bounds.height / 2.0);
    tree.handle_pointer_event(&mut ctx, left_click, PointerEventKind::Down);
    assert!(
        (val.get_untracked() - 100.0).abs() < 0.01,
        "RTL left edge click should be max (100), got {}",
        val.get_untracked()
    );

    // Arrow keys: Left increases, Right decreases in RTL.
    val.set(50.0);
    ctx.set_focused(Some("rtl-slider"));
    tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Left, Modifiers::default()));
    assert_eq!(val.get_untracked(), 60.0);
    tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Right, Modifiers::default()));
    assert_eq!(val.get_untracked(), 50.0);
}

#[test]
fn rtl_toggle_and_progress_anchor_to_right_edge() {
    let enabled = Signal::new(false);
    let root = with_direction(Direction::Rtl, || {
        View::new()
            .style(
                Style::new()
                    .column()
                    .width(200.0)
                    .height(100.0)
                    .direction(Direction::Rtl),
            )
            .child(toggle(&enabled, "RTL").build())
            .child(progress_bar(0.25).key("rtl-prog-fill").build())
    });

    let mut tree = ViewTree::new(root).expect("tree");
    let mut measurer = FixedMeasurer;
    tree.compute_layout_with_text(200.0, 100.0, &mut measurer)
        .expect("layout");

    // Progress bar fill (25% of 200px = 50px) sits flush against physical right edge (x=150..200).
    let (_, fill_bounds) = tree.view_by_key("rtl-prog-fill").expect("progress fill");
    assert!(
        (fill_bounds.x - 150.0).abs() < 1.5,
        "RTL 25% progress fill should start at x=150 (right-anchored), got {}",
        fill_bounds.x
    );
}

#[test]
fn rtl_tabs_and_segmented_control_flip_left_right_stepping() {
    crate::reset_build_ids();
    let active_tab = Signal::new(0usize);
    let active_seg = Signal::new(0usize);
    let view = with_direction(Direction::Rtl, || {
        View::new()
            .style(
                Style::new()
                    .column()
                    .width(400.0)
                    .height(200.0)
                    .direction(Direction::Rtl),
            )
            .child(tabs(&["A", "B", "C"], &active_tab).key("rtl-tabs").build())
            .child(
                segmented_control(&["X", "Y", "Z"], &active_seg)
                    .key("rtl-seg")
                    .build(),
            )
    });

    let mut tree = ViewTree::new(view).expect("tree");
    let mut measurer = FixedMeasurer;
    tree.compute_layout_with_text(400.0, 200.0, &mut measurer)
        .expect("layout");

    let mut ctx = InteractionContext::new();
    // Tab 0 focused: Key::Left advances to tab 1 in RTL.
    ctx.set_focused(Some("rtl-tabs-0"));
    tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Left, Modifiers::default()));
    assert_eq!(active_tab.get_untracked(), 1);

    // Segmented control 0 focused: Key::Left advances to segment 1 in RTL.
    ctx.set_focused(Some("rtl-seg-0"));
    tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Left, Modifiers::default()));
    assert_eq!(active_seg.get_untracked(), 1);
}

#[test]
fn rtl_tree_view_expands_on_left_collapses_on_right_and_mirrors_chevron() {
    let nodes = vec![TreeNode::new(1, "Root").children(vec![TreeNode::leaf(2, "Child")])];
    let expanded = Signal::new(HashSet::<u64>::new());
    let selected = Signal::new(Some(1u64));
    let vstate = crate::widgets::VirtualListState::new();

    let build_tree = |expanded: &Signal<HashSet<u64>>, selected: &Signal<Option<u64>>| {
        with_direction(Direction::Rtl, || {
            View::new()
                .style(
                    Style::new()
                        .width(300.0)
                        .height(200.0)
                        .direction(Direction::Rtl),
                )
                .child(
                    tree_view(&nodes, |label, _, _| View::new().text(*label))
                        .key("rtl-tree")
                        .state(&vstate)
                        .viewport_height(200.0)
                        .expanded_signal(expanded.clone())
                        .selected(selected.get_untracked().unwrap_or(1))
                        .on_select({
                            let selected = selected.clone();
                            move |id| selected.set(Some(id))
                        })
                        .build(),
                )
        })
    };

    let mut tree = ViewTree::new(build_tree(&expanded, &selected)).expect("tree");
    let mut measurer = FixedMeasurer;
    tree.compute_layout_with_text(300.0, 200.0, &mut measurer)
        .expect("layout");

    // Collapsed chevron in RTL is mirrored (either glyph ◂ or SVG scale_3d(-1, 1, 1)).
    let (chev_id, _) = tree.view_by_key("rtl-tree-chevron-1").expect("chevron");
    let is_mirrored_glyph = tree
        .view_at(chev_id)
        .and_then(|v| v.text_content())
        .is_some_and(|t| t.text == "\u{25C2}");
    let is_mirrored_svg = tree
        .get_style(chev_id)
        .is_some_and(|s| s.scale_3d_val() == [-1.0, 1.0, 1.0]);
    assert!(
        is_mirrored_glyph || is_mirrored_svg,
        "tree chevron should mirror in RTL (either glyph ◂ or horizontal scale -1)"
    );

    // Tab focuses the tree; Key::Left expands in RTL and Key::Right collapses.
    let mut ctx = InteractionContext::new();
    tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Tab, Modifiers::default()));
    tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Left, Modifiers::default()));
    assert!(
        expanded.get_untracked().contains(&1),
        "Key::Left must expand collapsed branch in RTL"
    );

    // Rebuild expanded tree and press Key::Right to collapse.
    tree.set_root(build_tree(&expanded, &selected))
        .expect("rebuild");
    tree.compute_layout_with_text(300.0, 200.0, &mut measurer)
        .expect("layout2");
    tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Right, Modifiers::default()));
    assert!(
        !expanded.get_untracked().contains(&1),
        "Key::Right must collapse expanded branch in RTL"
    );
}

#[test]
fn rtl_disclosure_group_and_breadcrumb_mirror_chevrons() {
    let open = Signal::new(false);
    let disc = with_direction(Direction::Rtl, || {
        disclosure_group("Section", &open, || View::new().text("Body"))
            .key("rtl-disc")
            .build()
    });
    let tree = ViewTree::new(disc).expect("tree");
    let chev_id = tree.id_for_key("rtl-disc::chevron").expect("chevron");
    let is_mirrored_glyph = tree
        .view_at(chev_id)
        .and_then(|v| v.text_content())
        .is_some_and(|t| t.text == "\u{25C2}");
    let is_mirrored_svg = tree
        .get_style(chev_id)
        .is_some_and(|s| s.scale_3d_val() == [-1.0, 1.0, 1.0]);
    assert!(
        is_mirrored_glyph || is_mirrored_svg,
        "disclosure chevron should mirror in RTL (either glyph ◂ or horizontal scale -1)"
    );

    let crumb = with_direction(Direction::Rtl, || {
        breadcrumb(&["Home", "Docs"]).separator("\u{203A}").build()
    });
    let has_mirrored_sep = crumb
        .child_views()
        .iter()
        .any(|c| c.text_content().map(|t| t.text.as_str()) == Some("\u{2039}"));
    assert!(
        has_mirrored_sep,
        "breadcrumb separator › should mirror to ‹ in RTL"
    );
}
