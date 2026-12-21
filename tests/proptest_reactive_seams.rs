//! Stateful property tests for `lumina-ui`'s reactive + overlay + focus seams.
//!
//! Drives randomized sequences of `component()` partial rebuilds, `Modal` /
//! `Popover` open & dismiss churn, pointer moves/clicks, `Tab` / `Shift+Tab`,
//! and `Escape`, verifying zero panics, finite layout bounds, clean overlay
//! teardown (zero leaked overlays when closed), and `run_until_idle` settling.

#![cfg(not(target_arch = "wasm32"))]

use std::time::Duration;

use lumina::{Key, Modifiers, Signal, Space};
use lumina_ui::overlay::{Modal, Popover};
use lumina_ui::testing::{TestHarness, by_key};
use lumina_ui::widgets::button;
use lumina_ui::{component, label, vstack};
use proptest::prelude::*;

fn proptest_config(default_cases: u32) -> ProptestConfig {
    let cases = std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(default_cases);
    ProptestConfig {
        cases,
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

#[derive(Debug, Clone)]
enum SeamOp {
    MutateCounter(u32),
    ToggleModal,
    TogglePopover,
    PressTab,
    PressShiftTab,
    PressEscape,
    ClickPoint(u16, u16),
    MovePointer(u16, u16),
    StepFrame,
}

fn seam_op_strategy() -> impl Strategy<Value = SeamOp> {
    prop_oneof![
        4 => (0u32..1000).prop_map(SeamOp::MutateCounter),
        3 => Just(SeamOp::ToggleModal),
        3 => Just(SeamOp::TogglePopover),
        3 => Just(SeamOp::PressTab),
        2 => Just(SeamOp::PressShiftTab),
        3 => Just(SeamOp::PressEscape),
        3 => (10u16..580, 10u16..380).prop_map(|(x, y)| SeamOp::ClickPoint(x, y)),
        2 => (0u16..600, 0u16..400).prop_map(|(x, y)| SeamOp::MovePointer(x, y)),
        2 => Just(SeamOp::StepFrame),
    ]
}

proptest! {
    #![proptest_config(proptest_config(32))]

    #[test]
    fn reactive_component_and_overlay_churn_invariants(
        ops in prop::collection::vec(seam_op_strategy(), 1..30)
    ) {
        let counter = Signal::new(0u32);
        let show_modal = Signal::new(false);
        let show_popover = Signal::new(false);

        let c_view = counter.clone();
        let m_view = show_modal.clone();
        let p_view = show_popover.clone();

        let mut harness = TestHarness::new(600, 400, move || {
            let c_comp = c_view.clone();
            let c_btn = c_view.clone();
            let m_close = m_view.clone();
            let p_close = p_view.clone();

            vstack([
                component("counter-pane", move || {
                    label(format!("Count: {}", c_comp.get())).build()
                }),
                button("Bump")
                    .key("bump-btn")
                    .build()
                    .on_click(move || c_btn.set(c_btn.get().wrapping_add(1))),
                Modal::new(&m_view)
                    .key("prop-modal")
                    .trigger(button("Open Modal").key("open-modal-btn").build())
                    .content(move || {
                        let m_close = m_close.clone();
                        vstack([
                            label("Modal Body").build(),
                            button("Close Modal")
                                .key("close-modal-btn")
                                .build()
                                .on_click(move || m_close.set(false)),
                        ])
                        .gap(Space::Sm)
                        .padding(Space::Md)
                        .build()
                    })
                    .build(),
                Popover::new(&p_view)
                    .key("prop-popover")
                    .trigger(button("Open Popover").key("open-popover-btn").build())
                    .content(move || {
                        let p_close = p_close.clone();
                        vstack([
                            label("Popover Body").build(),
                            button("Close Popover")
                                .key("close-popover-btn")
                                .build()
                                .on_click(move || p_close.set(false)),
                        ])
                        .gap(Space::Sm)
                        .padding(Space::Sm)
                        .build()
                    })
                    .build(),
            ])
            .gap(Space::Md)
            .padding(Space::Lg)
            .build()
            .with_style(|s| s.width_percent(100.0).height_percent(100.0))
        })
        .expect("harness");

        for op in ops {
            match op {
                SeamOp::MutateCounter(v) => {
                    counter.set(v);
                    harness.step_frames(1).expect("step after counter");
                }
                SeamOp::ToggleModal => {
                    show_modal.set(!show_modal.get());
                    harness.step_frames(1).expect("step after modal toggle");
                }
                SeamOp::TogglePopover => {
                    show_popover.set(!show_popover.get());
                    harness.step_frames(1).expect("step after popover toggle");
                }
                SeamOp::PressTab => {
                    harness.press_tab().expect("tab");
                }
                SeamOp::PressShiftTab => {
                    harness.press_shift_tab().expect("shift-tab");
                }
                SeamOp::PressEscape => {
                    harness.press_key(Key::Escape, Modifiers::none()).expect("esc");
                }
                SeamOp::ClickPoint(x, y) => {
                    harness.click_at(f32::from(x), f32::from(y)).expect("click_at");
                }
                SeamOp::MovePointer(x, y) => {
                    harness.move_to(f32::from(x), f32::from(y)).expect("move_to");
                }
                SeamOp::StepFrame => {
                    harness.step_frames(1).expect("step");
                }
            }

            // Root bounds must remain finite and non-negative after every step.
            let bump = harness.find(&by_key("bump-btn")).expect("bump button exists");
            prop_assert!(
                bump.bounds.x.is_finite()
                    && bump.bounds.y.is_finite()
                    && bump.bounds.width > 0.0
                    && bump.bounds.height > 0.0
            );
        }

        // Teardown: close all overlays and verify they drain cleanly to 0 overlays.
        show_modal.set(false);
        show_popover.set(false);
        harness
            .run_until_idle(Duration::from_secs(3))
            .expect("harness must settle to idle after closing overlays");
        prop_assert_eq!(
            harness.tree().expect("tree").overlay_count(),
            0,
            "overlays leaked after closing and settling"
        );
    }
}
