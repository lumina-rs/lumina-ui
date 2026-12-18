//! Headless CPU integration tests for touch text-selection handles, floating
//! magnifier loupe, and Cut/Copy/Paste/Select All edit toolbar.
//!
//! Exercises the real `ViewTree` + `StandardResolver` + `TextFieldState`
//! pipeline with `winit::event::TouchPhase`, `InteractionContext::tick_timers`,
//! and `ViewTree::poll_touch_long_press` — no GPU required.

#![cfg(feature = "overlays")]

use std::collections::HashMap;

use lumina::layout::{LONG_PRESS_DURATION, ViewTree};
use lumina::{
    ImeContentKind, ImeContentType, InteractionContext, KeyEvent, Modifiers, PointerEvent,
    PointerEventKind, Shape, Style, TextHitCache, View,
};
use lumina_ui::overlay::StandardResolver;
use lumina_ui::theme::{EmberTheme, FrostedTheme, HighContrastTheme, Theme, ThemeContext};
use lumina_ui::widgets::{NumberInputState, TextFieldState, number_input, text_area, text_input};
use lumina_ui::{Viewport, set_text_hit_cache, viewport};
use winit::event::TouchPhase;

/// Builds a deterministic single-line `TextHitCache` with 10px monospace-like
/// grapheme advances starting at `(origin_x, origin_y)`.
fn linear_hit_cache(text: &str, origin_x: f32, origin_y: f32, line_height: f32) -> TextHitCache {
    let mut row = Vec::new();
    let mut x = 0.0;
    for (idx, _) in text.char_indices() {
        row.push((x, idx));
        x += 10.0;
    }
    row.push((x, text.len()));
    let mut cache = TextHitCache::default();
    cache.text_origin = [origin_x, origin_y];
    cache.rows = vec![row];
    cache.row_bounds = vec![(0.0, line_height)];
    cache.line_height = line_height;
    cache
}

/// Builds a deterministic two-line `TextHitCache` for `text_area` tests.
fn two_line_hit_cache(
    line1: &str,
    line2: &str,
    origin_x: f32,
    origin_y: f32,
    line_height: f32,
) -> TextHitCache {
    let mut r1 = Vec::new();
    let mut x = 0.0;
    for (idx, _) in line1.char_indices() {
        r1.push((x, idx));
        x += 10.0;
    }
    r1.push((x, line1.len()));

    let line2_base = line1.len() + 1; // +1 for '\n'
    let mut r2 = Vec::new();
    let mut x2 = 0.0;
    for (idx, _) in line2.char_indices() {
        r2.push((x2, line2_base + idx));
        x2 += 10.0;
    }
    r2.push((x2, line2_base + line2.len()));

    let mut cache = TextHitCache::default();
    cache.text_origin = [origin_x, origin_y];
    cache.rows = vec![r1, r2];
    // `row_bounds` stores `(top, height)` per visual row (matching compositor).
    cache.row_bounds = vec![(0.0, line_height), (line_height, line_height)];
    cache.line_height = line_height;
    cache
}

fn setup_tree(content: View, measurer: &mut lumina::text::TextRenderer) -> ViewTree {
    viewport().set(Viewport {
        width: 600.0,
        height: 400.0,
    });
    let root = View::new()
        .style(Style::new().width(600.0).height(400.0).padding_edges(
            lumina::Space::Px(100.0),
            lumina::Space::Px(40.0),
            lumina::Space::Px(40.0),
            lumina::Space::Px(40.0),
        ))
        .child(content);
    let mut tree = ViewTree::new(root).expect("view tree");
    tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
    tree.compute_layout_with_text(600.0, 400.0, measurer)
        .expect("layout");
    tree
}

fn relayout(tree: &mut ViewTree, measurer: &mut lumina::text::TextRenderer) {
    tree.compute_layout_with_text(600.0, 400.0, measurer)
        .expect("relayout");
    for _ in 0..4 {
        if !tree.update_overlay_animations(1.0) {
            break;
        }
    }
}

fn overlay_by_key<'a>(tree: &'a ViewTree, key: &str) -> Option<&'a lumina::layout::OverlayLayer> {
    tree.overlays().find(|layer| layer.key == key)
}

#[test]
fn double_tap_selects_word_shows_handles_and_copy_preserves_focus() {
    ThemeContext::set_current(ThemeContext::new(EmberTheme::new(), EmberTheme::new()));
    let mut measurer = lumina::text::TextRenderer::new_bundled();
    let state = TextFieldState::new("Hello touch world");
    let mut tree = setup_tree(text_input(&state).key("msg").build(), &mut measurer);

    let (_, field_bounds) = tree.view_by_key("msg").expect("field bounds");
    let text_x = field_bounds.x + 12.0;
    let text_y = field_bounds.y + 8.0;
    set_text_hit_cache(HashMap::from([(
        "msg-text".to_string(),
        linear_hit_cache("Hello touch world", text_x, text_y, 20.0),
    )]));

    let mut ctx = InteractionContext::new();
    // Tap over 'o' in "touch" (byte 7 -> x = text_x + 70)
    let tap_x = text_x + 75.0;
    let tap_y = field_bounds.y + field_bounds.height * 0.5;

    // Double tap
    tree.handle_touch(&mut ctx, 1, TouchPhase::Started, tap_x, tap_y);
    tree.handle_touch(&mut ctx, 1, TouchPhase::Ended, tap_x, tap_y);
    tree.handle_touch(&mut ctx, 2, TouchPhase::Started, tap_x, tap_y);
    tree.handle_touch(&mut ctx, 2, TouchPhase::Ended, tap_x, tap_y);

    assert_eq!(
        state.selection(),
        (6, 11),
        "double-tap should select 'touch'"
    );
    assert!(state.focused_signal().get_untracked());

    relayout(&mut tree, &mut measurer);

    let sel_layer =
        overlay_by_key(&tree, "msg::touch-selection").expect("selection overlay should mount");
    assert!(
        sel_layer.tree.view_by_key("msg::handle-start").is_some(),
        "start handle should mount"
    );
    assert!(
        sel_layer.tree.view_by_key("msg::handle-end").is_some(),
        "end handle should mount"
    );
    assert!(
        sel_layer.tree.view_by_key("msg::edit-menu").is_some(),
        "edit menu should mount"
    );
    assert!(
        overlay_by_key(&tree, "msg::touch-magnifier").is_none(),
        "magnifier should stay hidden when not actively dragging"
    );

    // Find the "Copy" button in the edit menu and tap it.
    let (_, copy_bounds) = sel_layer
        .tree
        .view_by_key("msg::edit-menu-copy")
        .expect("Copy button in edit menu");

    let cx = copy_bounds.x + copy_bounds.width * 0.5;
    let cy = copy_bounds.y + copy_bounds.height * 0.5;
    tree.handle_touch(&mut ctx, 3, TouchPhase::Started, cx, cy);
    tree.handle_touch(&mut ctx, 3, TouchPhase::Ended, cx, cy);

    // Clicking Copy inside the unreachable floating overlay must NOT blur the input,
    // and dismissing on click must not strand `pressed` state in InteractionContext.
    assert_eq!(ctx.focused(), Some("msg"));
    assert!(state.focused_signal().get_untracked());
    assert!(
        !ctx.is_pressed("msg::edit-menu-copy"),
        "tapping an edit menu button must not leave pressed state stuck after dismiss"
    );

    relayout(&mut tree, &mut measurer);
    assert!(
        overlay_by_key(&tree, "msg::touch-selection").is_none(),
        "Copy should dismiss the touch selection overlay"
    );
}

#[test]
fn google_long_press_selects_word_drags_with_bar_magnifier_and_shows_menu_on_lift() {
    ThemeContext::set_current(ThemeContext::new(EmberTheme::new(), EmberTheme::new()));
    let mut measurer = lumina::text::TextRenderer::new_bundled();
    let state = TextFieldState::new("Hello touch world");
    let mut tree = setup_tree(text_input(&state).key("google-msg").build(), &mut measurer);

    let (_, field_bounds) = tree.view_by_key("google-msg").expect("field bounds");
    let text_x = field_bounds.x + 12.0;
    let text_y = field_bounds.y + 8.0;
    set_text_hit_cache(HashMap::from([(
        "google-msg-text".to_string(),
        linear_hit_cache("Hello touch world", text_x, text_y, 20.0),
    )]));

    let mut ctx = InteractionContext::new();
    let press_x = text_x + 75.0; // inside "touch"
    let press_y = field_bounds.y + field_bounds.height * 0.5;

    tree.handle_touch(&mut ctx, 1, TouchPhase::Started, press_x, press_y);
    ctx.tick_timers(LONG_PRESS_DURATION.as_secs_f32() + 0.02);
    assert!(
        tree.poll_touch_long_press(&mut ctx),
        "long-press timer should fire"
    );
    assert_eq!(state.selection(), (6, 11), "long-press selects 'touch'");

    relayout(&mut tree, &mut measurer);
    assert!(
        overlay_by_key(&tree, "google-msg::touch-magnifier").is_some(),
        "bar magnifier should appear while finger stays down after long-press"
    );
    let sel_layer = overlay_by_key(&tree, "google-msg::touch-selection").expect("handles layer");
    assert!(
        sel_layer
            .tree
            .view_by_key("google-msg::edit-menu")
            .is_none(),
        "edit menu should stay hidden while dragging"
    );

    // Drag forward into "world" (byte 14 -> text_x + 140)
    tree.handle_touch(&mut ctx, 1, TouchPhase::Moved, text_x + 145.0, press_y);
    assert_eq!(
        state.selection(),
        (6, 17),
        "dragging after long-press extends selection by word to 'touch world'"
    );

    // Lift finger: magnifier hides, edit menu appears
    tree.handle_touch(&mut ctx, 1, TouchPhase::Ended, text_x + 145.0, press_y);
    relayout(&mut tree, &mut measurer);
    assert!(overlay_by_key(&tree, "google-msg::touch-magnifier").is_none());
    let sel_layer = overlay_by_key(&tree, "google-msg::touch-selection").expect("handles layer");
    assert!(
        sel_layer
            .tree
            .view_by_key("google-msg::edit-menu")
            .is_some(),
        "edit menu should appear on finger lift"
    );
}

#[test]
fn apple_long_press_places_caret_with_round_magnifier_and_drags_caret() {
    ThemeContext::set_current(ThemeContext::new(FrostedTheme::new(), FrostedTheme::new()));
    let mut measurer = lumina::text::TextRenderer::new_bundled();
    let state = TextFieldState::new("Hello touch world");
    let mut tree = setup_tree(text_input(&state).key("apple-msg").build(), &mut measurer);

    let (_, field_bounds) = tree.view_by_key("apple-msg").expect("field bounds");
    let text_x = field_bounds.x + 12.0;
    let text_y = field_bounds.y + 8.0;
    set_text_hit_cache(HashMap::from([(
        "apple-msg-text".to_string(),
        linear_hit_cache("Hello touch world", text_x, text_y, 20.0),
    )]));

    let mut ctx = InteractionContext::new();
    let press_x = text_x + 70.0;
    let press_y = field_bounds.y + field_bounds.height * 0.5;

    tree.handle_touch(&mut ctx, 1, TouchPhase::Started, press_x, press_y);
    ctx.tick_timers(LONG_PRESS_DURATION.as_secs_f32() + 0.02);
    assert!(tree.poll_touch_long_press(&mut ctx));

    // Apple idiom places a collapsed caret rather than selecting a word.
    assert!(!state.has_selection());
    assert_eq!(state.cursor(), 7);

    relayout(&mut tree, &mut measurer);
    let mag_layer =
        overlay_by_key(&tree, "apple-msg::touch-magnifier").expect("round magnifier mounts");
    let (loupe_id, _) = mag_layer
        .tree
        .view_by_key("apple-msg::magnifier-loupe")
        .expect("loupe view");
    assert_eq!(
        *mag_layer
            .tree
            .get_style(loupe_id)
            .expect("loupe")
            .shape_ref(),
        Shape::Ellipse,
        "Apple themes render a round ellipse loupe"
    );

    // Slide finger to byte 12 ("world")
    tree.handle_touch(&mut ctx, 1, TouchPhase::Moved, text_x + 120.0, press_y);
    assert!(!state.has_selection());
    assert_eq!(state.cursor(), 12);

    // Release hides magnifier
    tree.handle_touch(&mut ctx, 1, TouchPhase::Ended, text_x + 120.0, press_y);
    relayout(&mut tree, &mut measurer);
    assert!(overlay_by_key(&tree, "apple-msg::touch-magnifier").is_none());
}

#[test]
fn handle_drag_adjusts_selection_meets_target_floor_and_preserves_focus() {
    ThemeContext::set_current(ThemeContext::new(EmberTheme::new(), EmberTheme::new()));
    let mut measurer = lumina::text::TextRenderer::new_bundled();
    let state = TextFieldState::new("Hello touch world");
    let mut tree = setup_tree(text_input(&state).key("drag-msg").build(), &mut measurer);

    let (_, field_bounds) = tree.view_by_key("drag-msg").expect("field bounds");
    let text_x = field_bounds.x + 12.0;
    let text_y = field_bounds.y + 8.0;
    set_text_hit_cache(HashMap::from([(
        "drag-msg-text".to_string(),
        linear_hit_cache("Hello touch world", text_x, text_y, 20.0),
    )]));

    let mut ctx = InteractionContext::new();
    let tap_x = text_x + 75.0;
    let tap_y = field_bounds.y + field_bounds.height * 0.5;
    tree.handle_touch(&mut ctx, 1, TouchPhase::Started, tap_x, tap_y);
    tree.handle_touch(&mut ctx, 1, TouchPhase::Ended, tap_x, tap_y);
    tree.handle_touch(&mut ctx, 2, TouchPhase::Started, tap_x, tap_y);
    tree.handle_touch(&mut ctx, 2, TouchPhase::Ended, tap_x, tap_y);
    assert_eq!(state.selection(), (6, 11));

    relayout(&mut tree, &mut measurer);
    let sel_layer = overlay_by_key(&tree, "drag-msg::touch-selection").expect("handles");
    let (_, end_bounds) = sel_layer
        .tree
        .view_by_key("drag-msg::handle-end")
        .expect("end handle");

    let min_target = EmberTheme::new().density().min_target_size;
    assert!(
        end_bounds.width >= min_target && end_bounds.height >= min_target,
        "handle hit target {:?} must meet density minimum {min_target}",
        end_bounds
    );

    // Grab the end handle and drag right across " world"
    let hx = end_bounds.x + end_bounds.width * 0.5;
    let hy = end_bounds.y + end_bounds.height * 0.5;
    tree.handle_touch(&mut ctx, 3, TouchPhase::Started, hx, hy);
    assert_eq!(ctx.focused(), Some("drag-msg"));
    assert!(state.focused_signal().get_untracked());

    relayout(&mut tree, &mut measurer);
    assert!(
        overlay_by_key(&tree, "drag-msg::touch-magnifier").is_some(),
        "dragging a selection handle opens the magnifier loupe"
    );

    tree.handle_touch(&mut ctx, 3, TouchPhase::Moved, text_x + 170.0, hy);
    assert_eq!(state.selection(), (6, 17));
    assert_eq!(ctx.focused(), Some("drag-msg"));

    tree.handle_touch(&mut ctx, 3, TouchPhase::Ended, text_x + 170.0, hy);
    relayout(&mut tree, &mut measurer);
    assert!(overlay_by_key(&tree, "drag-msg::touch-magnifier").is_none());
    assert_eq!(ctx.focused(), Some("drag-msg"));
}

#[test]
fn mouse_input_never_shows_touch_selection_chrome() {
    ThemeContext::set_current(ThemeContext::new(EmberTheme::new(), EmberTheme::new()));
    let mut measurer = lumina::text::TextRenderer::new_bundled();
    let state = TextFieldState::new("Hello mouse world");
    let mut tree = setup_tree(text_input(&state).key("mouse-msg").build(), &mut measurer);

    let (_, field_bounds) = tree.view_by_key("mouse-msg").expect("field bounds");
    let text_x = field_bounds.x + 12.0;
    let text_y = field_bounds.y + 8.0;
    set_text_hit_cache(HashMap::from([(
        "mouse-msg-text".to_string(),
        linear_hit_cache("Hello mouse world", text_x, text_y, 20.0),
    )]));

    let mut ctx = InteractionContext::new();
    let x = text_x + 75.0;
    let y = field_bounds.y + field_bounds.height * 0.5;
    // Double-click with mouse (default PointerType::Mouse)
    tree.handle_pointer_event(&mut ctx, PointerEvent::new(x, y), PointerEventKind::Down);
    tree.handle_pointer_event(&mut ctx, PointerEvent::new(x, y), PointerEventKind::Up);
    tree.handle_pointer_event(&mut ctx, PointerEvent::new(x, y), PointerEventKind::Down);
    tree.handle_pointer_event(&mut ctx, PointerEvent::new(x, y), PointerEventKind::Up);

    relayout(&mut tree, &mut measurer);
    assert!(overlay_by_key(&tree, "mouse-msg::touch-selection").is_none());
    assert!(overlay_by_key(&tree, "mouse-msg::touch-magnifier").is_none());
}

#[test]
fn typing_and_blur_dismiss_touch_selection_chrome() {
    ThemeContext::set_current(ThemeContext::new(EmberTheme::new(), EmberTheme::new()));
    let mut measurer = lumina::text::TextRenderer::new_bundled();
    let state = TextFieldState::new("Hello touch");
    let mut tree = setup_tree(text_input(&state).key("dismiss-msg").build(), &mut measurer);

    let (_, field_bounds) = tree.view_by_key("dismiss-msg").expect("field bounds");
    let text_x = field_bounds.x + 12.0;
    let text_y = field_bounds.y + 8.0;
    set_text_hit_cache(HashMap::from([(
        "dismiss-msg-text".to_string(),
        linear_hit_cache("Hello touch", text_x, text_y, 20.0),
    )]));

    let mut ctx = InteractionContext::new();
    let x = text_x + 75.0;
    let y = field_bounds.y + field_bounds.height * 0.5;
    tree.handle_touch(&mut ctx, 1, TouchPhase::Started, x, y);
    tree.handle_touch(&mut ctx, 1, TouchPhase::Ended, x, y);
    tree.handle_touch(&mut ctx, 2, TouchPhase::Started, x, y);
    tree.handle_touch(&mut ctx, 2, TouchPhase::Ended, x, y);
    relayout(&mut tree, &mut measurer);
    assert!(overlay_by_key(&tree, "dismiss-msg::touch-selection").is_some());

    // Typing dismisses touch selection chrome
    tree.handle_key_event(
        &mut ctx,
        KeyEvent::Char {
            ch: '!',
            modifiers: Modifiers::default(),
        },
    );
    relayout(&mut tree, &mut measurer);
    assert!(overlay_by_key(&tree, "dismiss-msg::touch-selection").is_none());

    // Re-open with double-tap, then tap outside to blur
    tree.handle_touch(&mut ctx, 3, TouchPhase::Started, x, y);
    tree.handle_touch(&mut ctx, 3, TouchPhase::Ended, x, y);
    tree.handle_touch(&mut ctx, 4, TouchPhase::Started, x, y);
    tree.handle_touch(&mut ctx, 4, TouchPhase::Ended, x, y);
    relayout(&mut tree, &mut measurer);
    assert!(overlay_by_key(&tree, "dismiss-msg::touch-selection").is_some());

    tree.handle_touch(&mut ctx, 5, TouchPhase::Started, 5.0, 5.0);
    tree.handle_touch(&mut ctx, 5, TouchPhase::Ended, 5.0, 5.0);
    relayout(&mut tree, &mut measurer);
    assert!(overlay_by_key(&tree, "dismiss-msg::touch-selection").is_none());
}

#[test]
fn password_field_hides_cut_copy_and_selects_full_value() {
    ThemeContext::set_current(ThemeContext::new(
        HighContrastTheme::new(),
        HighContrastTheme::dark(),
    ));
    let mut measurer = lumina::text::TextRenderer::new_bundled();
    let state = TextFieldState::new("two words");
    let mut tree = setup_tree(
        text_input(&state)
            .key("pw")
            .content_type(ImeContentType::new(ImeContentKind::Password))
            .build(),
        &mut measurer,
    );

    let (_, field_bounds) = tree.view_by_key("pw").expect("field bounds");
    let text_x = field_bounds.x + 12.0;
    let text_y = field_bounds.y + 8.0;
    // Masked bullets: 9 chars -> 9 bullet glyphs
    let bullets = "•".repeat(9);
    let mut row = Vec::new();
    let mut x = 0.0;
    for (idx, _) in bullets.char_indices() {
        row.push((x, idx));
        x += 10.0;
    }
    row.push((x, bullets.len()));
    let mut cache = TextHitCache::default();
    cache.text_origin = [text_x, text_y];
    cache.rows = vec![row];
    cache.row_bounds = vec![(0.0, 20.0)];
    cache.line_height = 20.0;
    set_text_hit_cache(HashMap::from([("pw-text".to_string(), cache)]));

    let mut ctx = InteractionContext::new();
    let tap_x = text_x + 15.0;
    let tap_y = field_bounds.y + field_bounds.height * 0.5;
    tree.handle_touch(&mut ctx, 1, TouchPhase::Started, tap_x, tap_y);
    tree.handle_touch(&mut ctx, 1, TouchPhase::Ended, tap_x, tap_y);
    tree.handle_touch(&mut ctx, 2, TouchPhase::Started, tap_x, tap_y);
    tree.handle_touch(&mut ctx, 2, TouchPhase::Ended, tap_x, tap_y);

    assert_eq!(
        state.selection(),
        (0, "two words".len()),
        "password double-tap selects the entire field without leaking word boundaries"
    );

    relayout(&mut tree, &mut measurer);
    if let Some(sel_layer) = overlay_by_key(&tree, "pw::touch-selection") {
        assert!(
            sel_layer.tree.view_by_key("pw::edit-menu-cut").is_none(),
            "password edit menu must never expose Cut"
        );
        assert!(
            sel_layer.tree.view_by_key("pw::edit-menu-copy").is_none(),
            "password edit menu must never expose Copy"
        );
    }
}

#[test]
fn text_area_and_number_input_support_touch_long_press() {
    ThemeContext::set_current(ThemeContext::new(EmberTheme::new(), EmberTheme::new()));

    // 1. Multi-line text_area
    let mut measurer = lumina::text::TextRenderer::new_bundled();
    let notes = TextFieldState::new("first line\nsecond word");
    let mut area_tree = setup_tree(
        text_area(&notes).key("notes").rows(3).build(),
        &mut measurer,
    );
    let (_, area_bounds) = area_tree.view_by_key("notes").expect("area bounds");
    let ax = area_bounds.x + 10.0;
    let ay = area_bounds.y + 10.0;
    set_text_hit_cache(HashMap::from([(
        "notes-text".to_string(),
        two_line_hit_cache("first line", "second word", ax, ay, 20.0),
    )]));

    let mut ctx = InteractionContext::new();
    // Long-press on "second" on line 2
    area_tree.handle_touch(&mut ctx, 1, TouchPhase::Started, ax + 25.0, ay + 28.0);
    ctx.tick_timers(LONG_PRESS_DURATION.as_secs_f32() + 0.02);
    assert!(area_tree.poll_touch_long_press(&mut ctx));
    assert_eq!(notes.selection(), (11, 17), "selected 'second' on line 2");

    relayout(&mut area_tree, &mut measurer);
    assert!(overlay_by_key(&area_tree, "notes::touch-selection").is_some());
    assert!(overlay_by_key(&area_tree, "notes::touch-magnifier").is_some());

    // 2. NumberInput
    let qty = NumberInputState::new(42.5);
    let mut num_tree = setup_tree(
        number_input(&qty).key("qty").precision(1).build(),
        &mut measurer,
    );
    let (_, num_bounds) = num_tree.view_by_key("qty").expect("qty bounds");
    let nx = num_bounds.x + 10.0;
    let ny = num_bounds.y + 8.0;
    set_text_hit_cache(HashMap::from([(
        "qty-text".to_string(),
        linear_hit_cache("42.5", nx, ny, 20.0),
    )]));

    let mut num_ctx = InteractionContext::new();
    let press_y = num_bounds.y + num_bounds.height * 0.5;
    num_tree.handle_touch(&mut num_ctx, 1, TouchPhase::Started, nx + 15.0, press_y);
    num_ctx.tick_timers(LONG_PRESS_DURATION.as_secs_f32() + 0.02);
    assert!(num_tree.poll_touch_long_press(&mut num_ctx));

    relayout(&mut num_tree, &mut measurer);
    assert!(overlay_by_key(&num_tree, "qty::touch-selection").is_some());
    assert!(overlay_by_key(&num_tree, "qty::touch-magnifier").is_some());
}

#[test]
fn touch_scroll_over_selected_text_preserves_selection() {
    ThemeContext::set_current(ThemeContext::new(EmberTheme::new(), EmberTheme::new()));
    let mut measurer = lumina::text::TextRenderer::new_bundled();
    let notes = TextFieldState::new("first line\nsecond word");
    let scroll = lumina::Signal::new(lumina_ui::ScrollState::new());
    let tall_body = lumina_ui::vstack([
        text_area(&notes).key("scroll-notes").rows(3).build(),
        View::new().style(Style::new().height(900.0)),
    ])
    .build();
    let scroller = lumina_ui::scroll_view(tall_body)
        .scroll(&scroll)
        .key_prefix("test-page")
        .build();

    viewport().set(Viewport {
        width: 400.0,
        height: 400.0,
    });
    let mut tree = ViewTree::new(
        View::new()
            .style(Style::new().width(400.0).height(400.0))
            .child(scroller),
    )
    .expect("tree");
    tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
    tree.compute_layout_with_text(400.0, 400.0, &mut measurer)
        .expect("layout");

    let (_, area_bounds) = tree.view_by_key("scroll-notes").expect("area bounds");
    let ax = area_bounds.x + 10.0;
    let ay = area_bounds.y + 10.0;
    set_text_hit_cache(HashMap::from([(
        "scroll-notes-text".to_string(),
        two_line_hit_cache("first line", "second word", ax, ay, 20.0),
    )]));

    let mut ctx = InteractionContext::new();
    // Double-tap "first" to select it
    tree.handle_touch(&mut ctx, 1, TouchPhase::Started, ax + 15.0, ay + 8.0);
    tree.handle_touch(&mut ctx, 1, TouchPhase::Ended, ax + 15.0, ay + 8.0);
    tree.handle_touch(&mut ctx, 2, TouchPhase::Started, ax + 15.0, ay + 8.0);
    tree.handle_touch(&mut ctx, 2, TouchPhase::Ended, ax + 15.0, ay + 8.0);
    assert_eq!(notes.selection(), (0, 5));

    // Touch down inside the text_area and drag vertically past touch slop to scroll
    tree.handle_touch(&mut ctx, 3, TouchPhase::Started, ax + 60.0, ay + 30.0);
    tree.handle_touch(&mut ctx, 3, TouchPhase::Moved, ax + 60.0, ay - 20.0);
    tree.handle_touch(&mut ctx, 3, TouchPhase::Ended, ax + 60.0, ay - 20.0);

    assert_eq!(
        notes.selection(),
        (0, 5),
        "swiping to scroll over a textarea must not unselect the existing selection"
    );
}

#[test]
fn multiline_handle_drag_moves_across_rows_with_real_row_bounds() {
    ThemeContext::set_current(ThemeContext::new(EmberTheme::new(), EmberTheme::new()));
    let mut measurer = lumina::text::TextRenderer::new_bundled();
    let notes = TextFieldState::new("selection handles\nmagnifier loupe");
    let mut tree = setup_tree(
        text_area(&notes).key("multi").rows(3).build(),
        &mut measurer,
    );
    let (_, area_bounds) = tree.view_by_key("multi").expect("area bounds");
    let ax = area_bounds.x + 10.0;
    let ay = area_bounds.y + 10.0;
    let line_h = 20.0;
    set_text_hit_cache(HashMap::from([(
        "multi-text".to_string(),
        two_line_hit_cache("selection handles", "magnifier loupe", ax, ay, line_h),
    )]));

    // Verify `text_caret_rect` returns full `line_height` on row 1 (not 1px!).
    let row0_rect = lumina_ui::text_caret_rect("multi-text", 0).expect("row 0 rect");
    let row1_rect = lumina_ui::text_caret_rect("multi-text", 18).expect("row 1 rect");
    assert_eq!(row0_rect.height, line_h);
    assert_eq!(row1_rect.height, line_h);
    assert!((row1_rect.y - (ay + line_h)).abs() < 0.01);

    let mut ctx = InteractionContext::new();
    // Double-tap "selection" on row 0 (bytes 0..9)
    tree.handle_touch(&mut ctx, 1, TouchPhase::Started, ax + 25.0, ay + 10.0);
    tree.handle_touch(&mut ctx, 1, TouchPhase::Ended, ax + 25.0, ay + 10.0);
    tree.handle_touch(&mut ctx, 2, TouchPhase::Started, ax + 25.0, ay + 10.0);
    tree.handle_touch(&mut ctx, 2, TouchPhase::Ended, ax + 25.0, ay + 10.0);
    assert_eq!(notes.selection(), (0, 9));

    relayout(&mut tree, &mut measurer);
    let sel_layer = overlay_by_key(&tree, "multi::touch-selection").expect("handles");
    let (_, end_bounds) = sel_layer
        .tree
        .view_by_key("multi::handle-end")
        .expect("end handle");

    // Grab the end handle and drag down by 1 full line height into "magnifier" on row 1
    let hx = end_bounds.x + end_bounds.width * 0.5;
    let hy = end_bounds.y + end_bounds.height * 0.5;
    tree.handle_touch(&mut ctx, 3, TouchPhase::Started, hx, hy);
    tree.handle_touch(&mut ctx, 3, TouchPhase::Moved, ax + 90.0, hy + line_h);

    let (anchor, active) = notes.selection();
    assert_eq!(anchor, 0);
    assert!(
        active >= 18,
        "dragging end handle down one line must enter row 1 ('magnifier'), got active={active}"
    );
    tree.handle_touch(&mut ctx, 3, TouchPhase::Ended, ax + 90.0, hy + line_h);
}
