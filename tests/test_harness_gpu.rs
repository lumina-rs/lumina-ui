//! External-consumer GPU integration tests for `lumina_ui::testing::TestHarness`
//! under the `test-harness-gpu` feature (no `example-scenes` dependency).

#![cfg(not(target_arch = "wasm32"))]

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use lumina::{Color, Signal};
use lumina_ui::prelude::*;
use lumina_ui::testing::{Fuzz, TestError, TestHarness, by_label};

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
