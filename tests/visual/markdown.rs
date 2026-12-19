//! Visual and real-shaped interaction tests for the opt-in `markdown` widget.

use std::cell::RefCell;
use std::rc::Rc;

use lumina::{
    InteractionContext, PointerEvent, PointerEventKind, ResolvedDirection, Role, Space, Style, View,
};
use lumina_ui::theme::{ObsidianTheme, Theme, ThemeContext, with_dark_theme};
use lumina_ui::widgets::markdown;
use lumina_ui::with_resolved_direction;

use crate::common::inspect::{bounds, style};
use crate::common::{Rendered, harness};

const SHOWCASE_MD: &str = r#"# Markdown Overview

Paragraph with **bold**, *italic*, ~~deleted~~, `inline_code`, and a [Lumina link](https://lumina-rs.org).

## Lists & Quotes

- Bullet item one
  - Nested bullet
- [x] Completed task
- [ ] Open task

> Quoted prose inherits theme secondary ink and draws a crisp accent bar.

---

```rust
fn greet(name: &str) -> String {
    format!("Hello, {name}!")
}
```

| Column | Align | Value |
| :--- | :---: | ---: |
| Alpha | Center | `42` |
| Beta | **Bold** | [Docs](https://docs.rs) |
"#;

fn collect_views<'a>(view: &'a View, out: &mut Vec<&'a View>) {
    out.push(view);
    for child in view.child_views() {
        collect_views(child, out);
    }
}

fn count_non_bg(scene: &Rendered, width: u32, height: u32, bg: [u8; 3]) -> usize {
    let mut count = 0;
    for y in 0..height {
        for x in 0..width {
            let px = scene.pixel(x, y);
            let dr = px[0].abs_diff(bg[0]);
            let dg = px[1].abs_diff(bg[1]);
            let db = px[2].abs_diff(bg[2]);
            if dr > 8 || dg > 8 || db > 8 {
                count += 1;
            }
        }
    }
    count
}

#[test]
fn markdown_document_renders_light_and_dark() {
    const W: u32 = 640;
    const H: u32 = 760;

    let light_root = View::new()
        .style(
            Style::new()
                .width(W as f32)
                .padding(Space::Px(20.0))
                .column(),
        )
        .child(markdown(SHOWCASE_MD).key("md-light").build());

    let mut h = harness(W, H);
    let light_scene = h
        .render("markdown_light", light_root)
        .expect("render light");

    let light_bg = light_scene.pixel(2, 2);
    let light_ink = count_non_bg(&light_scene, W, H, [light_bg[0], light_bg[1], light_bg[2]]);
    assert!(
        light_ink > 5_000,
        "expected substantial rendered markdown pixels in light theme, got {light_ink}"
    );

    let mut all = Vec::new();
    collect_views(light_scene.tree.root(), &mut all);

    let h1 = all
        .iter()
        .find(|v| v.a11y().role == Role::Heading { level: 1 })
        .expect("H1");
    let h2 = all
        .iter()
        .find(|v| v.a11y().role == Role::Heading { level: 2 })
        .expect("H2");
    assert!(
        h1.text_content().expect("h1 tc").font_size > h2.text_content().expect("h2 tc").font_size,
        "H1 must be larger than H2"
    );

    let copy_btn = all
        .iter()
        .find(|v| v.a11y().role == Role::Button && v.a11y().label.as_deref() == Some("Copy code"))
        .expect("copy button");
    let cb = bounds(&light_scene.tree, copy_btn.id());
    assert!(
        cb.width > 30.0 && cb.height >= 16.0,
        "copy button bounds: {cb:?}"
    );

    let table = all
        .iter()
        .find(|v| v.a11y().role == Role::Table)
        .expect("GFM table");
    let tb = bounds(&light_scene.tree, table.id());
    assert!(tb.width > 500.0 && tb.height > 60.0, "table bounds: {tb:?}");

    let dark = ObsidianTheme::new();
    let dark_root = with_dark_theme(|| {
        View::new()
            .style(
                Style::new()
                    .width(W as f32)
                    .padding(Space::Px(20.0))
                    .background(dark.colors().background)
                    .column(),
            )
            .child(markdown(SHOWCASE_MD).key("md-dark").theme(&dark).build())
    });

    let dark_scene = h.render("markdown_dark", dark_root).expect("render dark");
    let dark_bg = dark_scene.pixel(2, 2);
    let dark_ink = count_non_bg(&dark_scene, W, H, [dark_bg[0], dark_bg[1], dark_bg[2]]);
    assert!(
        dark_ink > 5_000,
        "expected substantial rendered markdown pixels in dark theme, got {dark_ink}"
    );
    assert!(
        dark_bg[0] < 60 && light_bg[0] > 200,
        "dark ({dark_bg:?}) and light ({light_bg:?}) backgrounds should diverge"
    );
}

/// Renders a wrapped paragraph with two inline links through the real text
/// shaper + compositor and clicks the real shaped coordinates of each link,
/// surrounding prose, and trailing whitespace.
#[test]
fn markdown_wrapped_links_hit_test_real_shaped_geometry() {
    const W: u32 = 340;
    const H: u32 = 180;

    let clicked: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let clicked_cb = Rc::clone(&clicked);

    let src = "Read the [Lumina Guide](https://lumina-rs.org/guide) or browse [API Docs](https://docs.rs/lumina-ui) right now.";
    let root = View::new()
        .style(
            Style::new()
                .width(W as f32)
                .padding(Space::Px(20.0))
                .column(),
        )
        .child(
            markdown(src)
                .key("links")
                .on_link(move |url| clicked_cb.borrow_mut().push(url.to_string()))
                .build(),
        );

    let mut h = harness(W, H);
    let mut scene = h.render("markdown_wrapped_links", root).expect("render");

    let text_key = "links::link-text-0";
    let (prose_pt, link1_pt, link2_pt, trailing_pt) =
        lumina_ui::with_text_geometry(text_key, |cache| {
            assert!(
                cache.rows.len() >= 2,
                "narrow paragraph should wrap onto multiple visual rows, got {}",
                cache.rows.len()
            );

            let midpoint_of = |start_byte: usize, end_byte: usize| -> (f32, f32) {
                for (row_idx, boundaries) in cache.rows.iter().enumerate() {
                    let (top, height) = cache
                        .row_bounds
                        .get(row_idx)
                        .copied()
                        .unwrap_or((row_idx as f32 * cache.line_height, cache.line_height));
                    for pair in boundaries.windows(2) {
                        let lo = pair[0].1.min(pair[1].1);
                        let hi = pair[0].1.max(pair[1].1);
                        if lo >= start_byte && hi <= end_byte && hi > lo {
                            let mx = cache.text_origin[0] + (pair[0].0 + pair[1].0) * 0.5;
                            let my = cache.text_origin[1] + top + height * 0.5;
                            return (mx, my);
                        }
                    }
                }
                panic!("could not locate byte range {start_byte}..{end_byte} in shaped rows");
            };

            let prose = midpoint_of(0, 4);
            let link1 = midpoint_of(9, 15);
            let link2 = midpoint_of(32, 35);

            let last_row_idx = cache.rows.len() - 1;
            let last_x = cache.rows[last_row_idx]
                .last()
                .map(|&(x, _)| x)
                .unwrap_or(0.0);
            let (last_top, last_h) = cache
                .row_bounds
                .get(last_row_idx)
                .copied()
                .unwrap_or((last_row_idx as f32 * cache.line_height, cache.line_height));
            let trailing = (
                cache.text_origin[0] + last_x + 40.0,
                cache.text_origin[1] + last_top + last_h * 0.5,
            );
            (prose, link1, link2, trailing)
        })
        .expect("compositor should record TextHitCache for link-bearing markdown paragraph");

    let click = |tree: &mut lumina::ViewTree, (x, y): (f32, f32)| {
        let mut ctx = InteractionContext::new();
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(x, y), PointerEventKind::Down);
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(x, y), PointerEventKind::Up);
    };

    click(&mut scene.tree, prose_pt);
    assert!(
        clicked.borrow().is_empty(),
        "clicking plain prose must not trigger on_link"
    );

    click(&mut scene.tree, link1_pt);
    assert_eq!(
        clicked.borrow().as_slice(),
        &["https://lumina-rs.org/guide"]
    );

    click(&mut scene.tree, link2_pt);
    assert_eq!(
        clicked.borrow().as_slice(),
        &["https://lumina-rs.org/guide", "https://docs.rs/lumina-ui"]
    );

    click(&mut scene.tree, trailing_pt);
    assert_eq!(
        clicked.borrow().len(),
        2,
        "clicking trailing whitespace past line end must not trigger on_link"
    );
}

#[test]
fn markdown_rtl_places_list_markers_and_blockquote_inline_start() {
    const W: u32 = 420;
    const H: u32 = 240;

    let src = "> Quoted RTL line\n\n- First item\n- Second item\n";
    let root = with_resolved_direction(ResolvedDirection::Rtl, || {
        View::new()
            .style(
                Style::new()
                    .width(W as f32)
                    .padding(Space::Px(16.0))
                    .direction(lumina::Direction::Rtl)
                    .column(),
            )
            .child(markdown(src).key("md-rtl").build())
    });

    let mut h = harness(W, H);
    let scene = h.render("markdown_rtl", root).expect("render rtl");

    let mut all = Vec::new();
    collect_views(scene.tree.root(), &mut all);

    let quote = all
        .iter()
        .find(|v| v.a11y().role == Role::Group && v.a11y().label.as_deref() == Some("Blockquote"))
        .expect("blockquote view");
    let default_bw = ThemeContext::current_theme()
        .markdown()
        .blockquote_border_width;
    let quote_edges = style(&scene.tree, quote.id()).border_edges_for(ResolvedDirection::Rtl);
    assert!(
        quote_edges[1].is_some_and(|(w, _)| (w - default_bw).abs() < 0.01)
            && quote_edges[3].is_none(),
        "blockquote border_inline_start should resolve to the right edge in RTL, got {quote_edges:?}"
    );

    let item = all
        .iter()
        .find(|v| v.a11y().role == Role::ListItem)
        .expect("list item");
    assert_eq!(item.child_views().len(), 2);
    let marker_b = bounds(&scene.tree, item.child_views()[0].id());
    let content_b = bounds(&scene.tree, item.child_views()[1].id());
    assert!(
        marker_b.x > content_b.x,
        "in RTL, list marker ({marker_b:?}) should sit to the right of content ({content_b:?})"
    );
}

#[test]
fn markdown_inside_cached_scroll_view_clips_decorations_under_header() {
    use lumina::Color;
    use lumina::layout::ViewTree;
    use lumina::testing::CompositorTestHarness;
    use lumina_ui::widgets::scroll_view;

    const W: u32 = 480;
    const H: u32 = 240;
    const HEADER_H: f32 = 52.0;

    let dark = ObsidianTheme::new();
    let header_color = Color::rgb(12, 16, 26);

    let md = "Inline `first_code_pill`, ~~deleted_top~~, and [Top Link](https://lumina-rs.org).\n\n\
              Second paragraph with `visible_code_pill`, ~~deleted_mid~~, and [Mid Link](https://docs.rs).\n\n\
              Third paragraph with enough text to push content well past the viewport bottom.\n\n\
              Fourth paragraph.\n\nFifth paragraph.\n\nSixth paragraph.";

    let root = with_dark_theme(|| {
        View::new()
            .style(
                Style::new()
                    .width(W as f32)
                    .height(H as f32)
                    .column()
                    .background(dark.colors().background),
            )
            .child(
                View::new().style(
                    Style::new()
                        .width(W as f32)
                        .height(HEADER_H)
                        .background(header_color),
                ),
            )
            .child(
                scroll_view(
                    View::new()
                        .style(
                            Style::new()
                                .width(W as f32)
                                .padding(Space::Px(14.0))
                                .column(),
                        )
                        .child(markdown(md).key("md-scrolled").theme(&dark).build()),
                )
                .fill()
                .build(),
            )
    });

    let mut ch =
        pollster::block_on(CompositorTestHarness::new_with_text(W, H)).expect("compositor harness");
    let mut tree = ViewTree::new(root).expect("view tree");
    {
        let tr = ch
            .compositor_mut()
            .text_renderer_mut()
            .expect("text renderer");
        tree.compute_layout_with_text(W as f32, H as f32, tr)
            .expect("layout");
    }

    // Find the scroll_view's inner Overflow::Scroll container key and scroll
    // the first decorated paragraph cleanly behind the top header bar.
    let scroll_key = {
        let scene0 = tree.generate_clipped_scene(&InteractionContext::new(), 0.0);
        scene0
            .scroll_containers
            .first()
            .expect("scroll_view should register a scroll container")
            .key
            .clone()
    };
    tree.set_scroll_offset_by_key(&scroll_key, 0.0, -44.0);

    let state = InteractionContext::new();
    let empty_cache = std::collections::HashSet::new();
    let scene = tree.generate_clipped_scene_with_cache(&state, 0.0, &empty_cache);
    ch.compositor_mut().queue_positioned_text(scene.text);
    let pixels = ch
        .render_clipped_groups_cached(
            &scene.quad_groups,
            wgpu::Color::BLACK,
            1,
            &scene.scroll_containers,
            true,
        )
        .expect("cached scroll render");

    // Every pixel in the solid top header bar must remain exactly `header_color`
    // (tolerance 2 for sRGB rounding) — zero inline-code pills, underlines, or
    // strikethroughs may bleed over the header from scrolled-off overscan items.
    let mut leaked = 0usize;
    for y in 0..((HEADER_H as u32) - 2) {
        for x in 0..W {
            let idx = ((y * W + x) * 4) as usize;
            let dr = pixels[idx].abs_diff(12);
            let dg = pixels[idx + 1].abs_diff(16);
            let db = pixels[idx + 2].abs_diff(26);
            if dr > 2 || dg > 2 || db > 2 {
                leaked += 1;
            }
        }
    }
    assert_eq!(
        leaked, 0,
        "scrolled-off markdown inline decorations bled {leaked} pixels over top header"
    );
}
