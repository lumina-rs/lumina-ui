//! Visual tests for touch text-selection handles, floating Cut/Copy/Paste/Select All
//! toolbar, and live backdrop magnifier loupes across Apple (Lollipop + Round) and
//! Google/Material (Teardrop + Bar) theme idioms.

use lumina::layout::LONG_PRESS_DURATION;
use lumina::{Space, Style, View};
use lumina_ui::theme::{EmberTheme, FrostedTheme, ThemeContext};
use lumina_ui::widgets::{TextFieldState, text_input};
use lumina_ui::{Viewport, viewport};
use winit::event::TouchPhase;

use crate::common::{WidgetTestHarness, harness};

const W: u32 = 420;
const H: u32 = 240;

fn field_scene(state: &TextFieldState, key: &'static str) -> View {
    View::new()
        .style(Style::new().width(W as f32).height(H as f32).padding_edges(
            Space::Px(110.0),
            Space::Px(40.0),
            Space::Px(40.0),
            Space::Px(40.0),
        ))
        .child(text_input(state).key(key).build())
}

fn save_review_png(name: &str, pixels: &[u8], width: u32, height: u32) {
    if std::env::var("LUMINA_DUMP_TOUCH_PNGS").is_err() {
        return;
    }
    let dir = std::path::Path::new("/tmp/touch-selection-review");
    let _ = std::fs::create_dir_all(dir);
    let path = dir.join(format!("{name}.png"));
    let file = std::fs::File::create(&path).expect("create review png");
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("png header");
    writer.write_image_data(pixels).expect("png data");
}

/// Renders an initial frame so the real shaped `TextHitCache` is published,
/// returning the laid-out tree and the field's bounding box.
fn prime_field(
    harness: &mut WidgetTestHarness,
    state: &TextFieldState,
    key: &'static str,
) -> (lumina::layout::ViewTree, lumina::Rect) {
    viewport().set(Viewport {
        width: W as f32,
        height: H as f32,
    });
    let tree = harness
        .view_to_tree(field_scene(state, key))
        .expect("layout");
    let _ = harness.draw(&tree).expect("prime draw");
    let (_, bounds) = tree.view_by_key(key).expect("field bounds");
    (tree, bounds)
}

#[test]
fn teardrop_handles_and_edit_menu_on_ember() {
    let mut h = harness(W, H).scroll(false);
    ThemeContext::set_current(ThemeContext::new(EmberTheme::new(), EmberTheme::new()));

    let state = TextFieldState::new("Hello touch world");
    let (mut tree, bounds) = prime_field(&mut h, &state, "ember-field");

    let tap_x = bounds.x + 68.0;
    let tap_y = bounds.y + bounds.height * 0.5;
    {
        let ctx = h.context_mut().interaction_state_mut();
        tree.handle_touch(ctx, 1, TouchPhase::Started, tap_x, tap_y);
        tree.handle_touch(ctx, 1, TouchPhase::Ended, tap_x, tap_y);
        tree.handle_touch(ctx, 2, TouchPhase::Started, tap_x, tap_y);
        tree.handle_touch(ctx, 2, TouchPhase::Ended, tap_x, tap_y);
    }

    // Rebuild root so SelectionInfo highlight draws alongside handles & edit menu.
    h.set_root(&mut tree, field_scene(&state, "ember-field"))
        .expect("rebuild");
    h.layout(&mut tree).expect("relayout");

    assert!(
        tree.overlays()
            .any(|o| o.key == "ember-field::touch-selection"),
        "teardrop handles + edit menu overlay should mount"
    );

    let rendered = h
        .render_tree("touch_selection_teardrop_ember", tree)
        .expect("render");
    save_review_png("touch_selection_teardrop_ember", &rendered.pixels, W, H);
}

#[test]
fn lollipop_handles_and_edit_menu_on_frosted() {
    let mut h = harness(W, H).scroll(false);
    ThemeContext::set_current(ThemeContext::new(FrostedTheme::new(), FrostedTheme::new()));

    let state = TextFieldState::new("Hello touch world");
    let (mut tree, bounds) = prime_field(&mut h, &state, "frosted-sel");

    let tap_x = bounds.x + 68.0;
    let tap_y = bounds.y + bounds.height * 0.5;
    {
        let ctx = h.context_mut().interaction_state_mut();
        tree.handle_touch(ctx, 1, TouchPhase::Started, tap_x, tap_y);
        tree.handle_touch(ctx, 1, TouchPhase::Ended, tap_x, tap_y);
        tree.handle_touch(ctx, 2, TouchPhase::Started, tap_x, tap_y);
        tree.handle_touch(ctx, 2, TouchPhase::Ended, tap_x, tap_y);
    }

    h.set_root(&mut tree, field_scene(&state, "frosted-sel"))
        .expect("rebuild");
    h.layout(&mut tree).expect("relayout");

    assert!(
        tree.overlays()
            .any(|o| o.key == "frosted-sel::touch-selection"),
        "lollipop handles + edit menu overlay should mount"
    );

    let rendered = h
        .render_tree("touch_selection_lollipop_frosted", tree)
        .expect("render");
    save_review_png("touch_selection_lollipop_frosted", &rendered.pixels, W, H);
}

#[test]
fn round_magnifier_and_lollipop_on_frosted() {
    let mut h = harness(W, H).scroll(false);
    ThemeContext::set_current(ThemeContext::new(FrostedTheme::new(), FrostedTheme::new()));

    let state = TextFieldState::new("Hello touch world");
    let (mut tree, bounds) = prime_field(&mut h, &state, "frosted-field");

    let press_x = bounds.x + 68.0;
    let press_y = bounds.y + bounds.height * 0.5;
    {
        let ctx = h.context_mut().interaction_state_mut();
        tree.handle_touch(ctx, 1, TouchPhase::Started, press_x, press_y);
        ctx.tick_timers(LONG_PRESS_DURATION.as_secs_f32() + 0.02);
        assert!(tree.poll_touch_long_press(ctx));
    }

    h.set_root(&mut tree, field_scene(&state, "frosted-field"))
        .expect("rebuild");
    h.layout(&mut tree).expect("relayout");

    assert!(
        tree.overlays()
            .any(|o| o.key == "frosted-field::touch-magnifier"),
        "round magnifier overlay should mount during Apple long-press"
    );

    let rendered = h
        .render_tree("touch_selection_round_magnifier_frosted", tree)
        .expect("render");
    save_review_png(
        "touch_selection_round_magnifier_frosted",
        &rendered.pixels,
        W,
        H,
    );
}

#[test]
fn bar_magnifier_and_teardrops_during_long_press_on_ember() {
    let mut h = harness(W, H).scroll(false);
    ThemeContext::set_current(ThemeContext::new(EmberTheme::new(), EmberTheme::new()));

    let state = TextFieldState::new("Hello touch world");
    let (mut tree, bounds) = prime_field(&mut h, &state, "ember-mag");

    let press_x = bounds.x + 68.0;
    let press_y = bounds.y + bounds.height * 0.5;
    {
        let ctx = h.context_mut().interaction_state_mut();
        tree.handle_touch(ctx, 1, TouchPhase::Started, press_x, press_y);
        ctx.tick_timers(LONG_PRESS_DURATION.as_secs_f32() + 0.02);
        assert!(tree.poll_touch_long_press(ctx));
    }

    h.set_root(&mut tree, field_scene(&state, "ember-mag"))
        .expect("rebuild");
    h.layout(&mut tree).expect("relayout");

    assert!(
        tree.overlays()
            .any(|o| o.key == "ember-mag::touch-selection"),
        "selection handles overlay should mount"
    );
    assert!(
        tree.overlays()
            .any(|o| o.key == "ember-mag::touch-magnifier"),
        "bar magnifier overlay should mount during Google long-press"
    );

    let rendered = h
        .render_tree("touch_selection_bar_magnifier_ember", tree)
        .expect("render");
    save_review_png(
        "touch_selection_bar_magnifier_ember",
        &rendered.pixels,
        W,
        H,
    );
}
