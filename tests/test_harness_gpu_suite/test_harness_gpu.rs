//! External-consumer GPU integration tests for `lumina_ui::testing::TestHarness`
//! under the `test-harness-gpu` feature (no `example-scenes` dependency).

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use lumina::{Color, Signal};
use lumina_ui::prelude::*;
use lumina_ui::testing::{Fuzz, TestError, TestHarness, by_label, by_role};

#[test]
fn gpu_harness_renders_clean_fidelity_and_supports_same_run_reftests() -> Result<(), TestError> {
    let active = Signal::new(false);
    let active_b = active.clone();

    let mut harness = TestHarness::new_gpu(320, 200, move || {
        let a_click = active_b.clone();
        let variant = if active_b.get() {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Secondary
        };
        vstack([
            label("GPU Harness").title().build(),
            button("Toggle")
                .variant(variant)
                .build()
                .on_click(move || a_click.set(!a_click.get())),
        ])
        .padding(Space::Lg)
        .gap(Space::Md)
        .build()
    })?;

    harness.settle_animations()?;
    let before = harness.render()?;
    assert_eq!(before.size(), (320, 200));
    assert!(
        before.fidelity().is_complete(),
        "unexpected dropped or degraded content: {}",
        before.fidelity()
    );

    // Frame must paint visible widget content over the background.
    let corner = before.pixel(0, 0).expect("corner pixel in bounds");
    let has_variation = before
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .any(|px| *px != corner);
    assert!(has_variation, "rendered frame should not be a flat clear");

    // Re-rendering the unchanged tree matches byte-exact.
    let before_repeat = harness.render()?;
    harness.compare_renders("gpu_harness_repeat", &before_repeat, &before, Fuzz::EXACT)?;

    // Clicking the button changes variant (Secondary -> Primary), moving pixels.
    harness.click(&by_label("Toggle"))?;
    harness.run_until_idle(Duration::from_secs(1))?;
    assert!(active.get());

    let after = harness.render()?;
    assert!(after.fidelity().is_complete());
    assert!(
        harness
            .compare_renders("gpu_harness_changed", &after, &before, Fuzz::EXACT)
            .is_err(),
        "clicking Toggle should produce visibly different pixels"
    );
    Ok(())
}

#[cfg(feature = "app-runner")]
#[test]
fn from_app_gpu_runs_on_setup_and_renders() -> Result<(), TestError> {
    let saw_headless_setup = Rc::new(Cell::new(false));
    let setup_flag = Rc::clone(&saw_headless_setup);

    let builder = lumina_ui::app("GPU App Test")
        .size(280, 160)
        .background(Color::rgb(18, 22, 30))
        .on_setup(move |cx| {
            setup_flag.set(cx.is_headless());
        })
        .build(|_cx| {
            vstack([label("Setup Verified").title().build()])
                .padding(Space::Md)
                .build()
        });

    let mut harness = TestHarness::from_app_gpu(builder)?;
    assert!(
        saw_headless_setup.get(),
        "on_setup should see is_headless()"
    );
    let frame = harness.render()?;
    assert_eq!(frame.size(), (280, 160));
    assert!(frame.fidelity().is_complete());
    Ok(())
}

#[cfg(feature = "overlays")]
#[test]
fn select_popup_inside_modal_dialog_renders_above_and_captures_clicks() -> Result<(), TestError> {
    use lumina::Overflow;
    use lumina_ui::layout::{Divider, columns};
    use lumina_ui::overlay::{Modal, ModalBackdrop};
    use lumina_ui::testing::{TestConfig, by_role_and_label};
    use lumina_ui::theme::DefaultTheme;
    use lumina_ui::widgets::{
        NumberInputState, SelectState, dialog_shell, number_input, scroll_view, select_with_state,
        toggle,
    };
    use lumina_ui::{ScrollState, vstack};

    let modal_open = Signal::new(true);
    let theme_sel = SelectState::new(Some(0));
    let size_sel = SelectState::new(Some(0));
    let scheme_state = SelectState::new(Some(0));
    let bg_state = SelectState::new(Some(0));
    let accent_enabled = Signal::new(false);
    let delay_ms = NumberInputState::new(500.0);
    let scroll = Signal::new(ScrollState::new());

    let modal_open_b = modal_open.clone();
    let theme_b = theme_sel.clone();
    let size_b = size_sel.clone();
    let scheme_b = scheme_state.clone();
    let bg_b = bg_state.clone();
    let accent_b = accent_enabled.clone();
    let delay_b = delay_ms.clone();
    let scroll_b = scroll.clone();

    let cfg = TestConfig::new(1000, 760)
        .gpu(true)
        .theme(ThemeContext::new(DefaultTheme::new(), DefaultTheme::new()));
    let mut harness = TestHarness::with_config(cfg, move || {
        let theme_sel = theme_b.clone();
        let size_sel = size_b.clone();
        let scheme = scheme_b.clone();
        let bg_sel = bg_b.clone();
        let accent = accent_b.clone();
        let delay_ms = delay_b.clone();
        let scroll = scroll_b.clone();
        Modal::new(&modal_open_b)
            .key("preferences-modal")
            .dismiss_on_outside(false)
            .backdrop(ModalBackdrop::Blur {
                radius: 4.0,
                tint: Some(Color::BLACK.with_alpha(0.45)),
            })
            .content(move || {
                let sidebar = vstack([label("Appearance").build()])
                    .padding(Space::Md)
                    .build()
                    .with_style(|s| s.width(160.0).flex_shrink(0.0));
                let body = vstack([
                    select_with_state(&["Studio", "Default"], &theme_sel).build(),
                    select_with_state(&["Compact", "Default"], &size_sel).build(),
                    select_with_state(
                        &["System", "Light", "Dark", "True Black", "High Contrast"],
                        &scheme,
                    )
                    .build(),
                    toggle(&accent, "Custom accent color").build(),
                    select_with_state(&["Theme Default", "System Window", "Custom"], &bg_sel)
                        .build(),
                    number_input(&delay_ms).build(),
                ])
                .gap(Space::Md)
                .padding(Space::Md)
                .build();
                let content_panel = View::new()
                    .style(
                        Style::new()
                            .flex_grow(1.0)
                            .min_width(0.0)
                            .min_height(0.0)
                            .column()
                            .overflow(Overflow::Hidden),
                    )
                    .child(scroll_view(body).scroll(&scroll).build());
                let body_row = columns(vec![sidebar, Divider::vertical().build(), content_panel])
                    .build()
                    .with_style(|s| s.flex_grow(1.0).min_height(0.0).width_percent(100.0));
                dialog_shell("Preferences", body_row)
                    .size(600.0, 460.0)
                    .cancel_label("Cancel")
                    .confirm_label("Save")
                    .build()
            })
            .build()
    })?;

    harness.settle_animations()?;
    let closed_frame = harness.render()?;
    assert!(closed_frame.fidelity().is_complete());

    // Open the 3rd ComboBox ("Color Scheme" showing "System").
    let combos = harness.find_all(&by_role(lumina::Role::ComboBox));
    assert_eq!(combos.len(), 4);
    let target_combo = &combos[2];
    let cx = target_combo.bounds.x + target_combo.bounds.width * 0.5;
    let cy = target_combo.bounds.y + target_combo.bounds.height * 0.5;
    harness.click_at(cx, cy)?;
    harness.run_until_idle(Duration::from_secs(1))?;
    harness.settle_animations()?;
    assert!(scheme_state.is_open(), "Select popup should open");

    let open_frame = harness.render()?;
    assert!(open_frame.fidelity().is_complete());

    let dark_item = harness.find(&by_role_and_label(lumina::Role::MenuItem, "Dark"))?;
    // Pixels over the menu item must differ from the closed dialog frame underneath.
    assert!(
        harness
            .compare_renders(
                "select_in_dialog_open",
                &open_frame,
                &closed_frame,
                Fuzz::EXACT
            )
            .is_err(),
        "opening Select menu inside Modal Dialog must visibly paint the menu over the dialog"
    );
    let mut changed_over_dark = 0usize;
    let x0 = (dark_item.bounds.x.max(0.0) as u32).min(999);
    let x1 = ((dark_item.bounds.x + dark_item.bounds.width).ceil() as u32).min(1000);
    let y0 = (dark_item.bounds.y.max(0.0) as u32).min(759);
    let y1 = ((dark_item.bounds.y + dark_item.bounds.height).ceil() as u32).min(760);
    for y in y0..y1 {
        for x in x0..x1 {
            if open_frame.pixel(x, y) != closed_frame.pixel(x, y) {
                changed_over_dark += 1;
            }
        }
    }
    assert!(
        changed_over_dark > 20,
        "Menu item area ({:?}) must paint over the Dialog underneath (changed pixels: {changed_over_dark})",
        dark_item.bounds
    );

    harness.click(&by_role_and_label(lumina::Role::MenuItem, "Dark"))?;
    harness.run_until_idle(Duration::from_secs(1))?;
    assert_eq!(scheme_state.get(), Some(2));
    assert!(
        !accent_enabled.get(),
        "Clicking MenuItem inside Dialog must not click through to Custom accent color"
    );
    Ok(())
}
