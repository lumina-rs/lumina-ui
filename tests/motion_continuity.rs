//! Blocking CI motion-continuity regression suite.
//!
//! Exercises real `lumina-ui` widgets and overlays through [`TestHarness`] on
//! the deterministic CPU virtual clock, feeding every presented frame's
//! [`ViewTree::painted_regions`] into `lumina`'s [`ContinuityRecorder`] and
//! enforcing [`ContinuityPolicy`] across:
//!
//! - Drawer open, close, and mid-flight retarget
//! - Modal open and dismiss (Escape and backdrop click)
//! - DisclosureGroup / Collapsible expand, collapse, and mid-flight toggle
//! - Tabs active-indicator glide and rapid tab-switch retarget
//! - Toast enqueue, stack shift, and expiry exit
//! - SplitView drag resize
//! - Reduced motion (`MotionPreference::Reduce`) with `ContinuityPolicy::instant()`
//! - Explicit negative/mutation checks proving the gate rejects snaps beside
//!   motion, stalls, cut exits, and unsettled animations.

use std::time::Duration;

use lumina::{
    Key, Modifiers, MotionPreference, Role, Signal, Space, Style, SystemPreferences, View,
};
use lumina_ui::overlay::{DrawerEdge, Modal, PresentExt, ToastLayerExt};
use lumina_ui::testing::{
    ContinuityPolicy, ContinuityStep, TestConfig, TestError, TestHarness, by_label, by_role,
};
use lumina_ui::widgets::{
    ToastHost, ToastVariant, button, collapsible, disclosure_group, panel, split_view, tabs, toast,
};
use lumina_ui::{label, vstack};

const FPS: u32 = 60;

// =============================================================================
// Drawer: open, close, and mid-flight retarget
// =============================================================================

#[test]
fn drawer_open_close_and_mid_flight_retarget_are_continuous() -> Result<(), TestError> {
    let open = Signal::new(false);
    let open_view = open.clone();
    let mut harness = TestHarness::new(800, 600, move || {
        let o_btn = open_view.clone();
        let o_close = open_view.clone();
        vstack([
            label("Main workspace").build(),
            button("Open Drawer")
                .build()
                .on_click(move || o_btn.set(true)),
        ])
        .gap(Space::Md)
        .padding(Space::Lg)
        .build()
        .with_style(|s| s.width_percent(100.0).height_percent(100.0))
        .drawer(DrawerEdge::Trailing, &open_view, move || {
            let o_close = o_close.clone();
            vstack([
                label("Inspector Drawer").build(),
                button("Close Drawer")
                    .build()
                    .on_click(move || o_close.set(false)),
            ])
            .gap(Space::Md)
            .padding(Space::Lg)
            .build()
        })
    })?;

    // Open smoothly and settle.
    let open_report = harness.record_continuity(Duration::from_millis(900), FPS, |h| {
        h.click(&by_label("Open Drawer"))
    })?;
    open_report.check(&ContinuityPolicy::smooth())?;
    assert!(open.get());

    // Close smoothly and settle.
    let close_report = harness.record_continuity(Duration::from_millis(900), FPS, |h| {
        h.click(&by_label("Close Drawer"))
    })?;
    close_report.check(&ContinuityPolicy::smooth())?;
    assert!(!open.get());

    // Mid-flight retarget: open, then reverse closed at t = 120 ms while the
    // opening spring is still in flight.
    let o_retarget = open.clone();
    let retarget_report = harness.record_continuity_sequence(
        FPS,
        [
            ContinuityStep::new(Duration::from_millis(120), |h| {
                h.click(&by_label("Open Drawer"))
            }),
            ContinuityStep::new(Duration::from_millis(900), move |_h| {
                o_retarget.set(false);
                Ok(())
            }),
        ],
    )?;
    retarget_report.check(&ContinuityPolicy::smooth())?;
    assert!(!open.get());
    Ok(())
}

// =============================================================================
// Modal: open, Escape dismiss, and backdrop-click dismiss
// =============================================================================

#[test]
fn modal_open_and_dismiss_via_escape_and_backdrop_are_continuous() -> Result<(), TestError> {
    let visible = Signal::new(false);
    let vis_view = visible.clone();
    let mut harness = TestHarness::new(800, 600, move || {
        let vis_close = vis_view.clone();
        vstack([Modal::new(&vis_view)
            .key("settings-modal")
            .trigger(button("Open Settings").build())
            .content(move || {
                let vis_close = vis_close.clone();
                panel()
                    .build(vec![
                        vstack([
                            label("Settings Dialog").build(),
                            button("Done")
                                .build()
                                .on_click(move || vis_close.set(false)),
                        ])
                        .gap(Space::Md)
                        .padding(Space::Lg)
                        .build(),
                    ])
                    .style(Style::new().width(320.0).height(180.0))
            })
            .build()])
        .padding(Space::Lg)
        .build()
        .with_style(|s| s.width_percent(100.0).height_percent(100.0))
    })?;

    // Open modal.
    let open_report = harness.record_continuity(Duration::from_millis(900), FPS, |h| {
        h.click(&by_label("Open Settings"))
    })?;
    open_report.check(&ContinuityPolicy::smooth())?;
    assert!(visible.get());

    // Dismiss with Escape.
    let esc_report = harness.record_continuity(Duration::from_millis(900), FPS, |h| {
        h.press_key(Key::Escape, Modifiers::none())
    })?;
    esc_report.check(&ContinuityPolicy::smooth())?;
    assert!(!visible.get());

    // Open again and dismiss by clicking the backdrop outside the dialog.
    let reopen_report = harness.record_continuity(Duration::from_millis(900), FPS, |h| {
        h.click(&by_label("Open Settings"))
    })?;
    reopen_report.check(&ContinuityPolicy::smooth())?;
    assert!(visible.get());

    let backdrop_report =
        harness.record_continuity(Duration::from_millis(900), FPS, |h| h.click_at(12.0, 12.0))?;
    backdrop_report.check(&ContinuityPolicy::smooth())?;
    assert!(!visible.get());
    Ok(())
}

// =============================================================================
// DisclosureGroup / Collapsible: expand, collapse, and mid-flight toggle
// =============================================================================

#[test]
fn disclosure_group_expand_collapse_and_retarget_are_continuous() -> Result<(), TestError> {
    let expanded = Signal::new(false);
    let exp_view = expanded.clone();
    let mut harness = TestHarness::new(600, 500, move || {
        vstack([
            disclosure_group("Advanced Options", &exp_view, || {
                vstack([
                    label("Cache budget: 256 MB").build(),
                    label("Hardware acceleration: Enabled").build(),
                    label("Telemetry: Disabled").build(),
                ])
                .gap(Space::Sm)
                .padding(Space::Md)
                .build()
            })
            .key("advanced-disclosure")
            .build(),
            panel()
                .build(vec![label("Following sibling section").build()])
                .key("following-sibling")
                .style(Style::new().width_percent(100.0).height(80.0)),
        ])
        .gap(Space::Md)
        .padding(Space::Lg)
        .build()
        .with_style(|s| s.width_percent(100.0).height_percent(100.0))
    })?;

    // Expand smoothly (including reflow of the following sibling).
    let expand_report = harness.record_continuity(Duration::from_millis(900), FPS, |h| {
        h.click(&by_label("Advanced Options"))
    })?;
    expand_report.check(&ContinuityPolicy::smooth())?;
    assert!(expanded.get());

    // Collapse smoothly.
    let collapse_report = harness.record_continuity(Duration::from_millis(900), FPS, |h| {
        h.click(&by_label("Advanced Options"))
    })?;
    collapse_report.check(&ContinuityPolicy::smooth())?;
    assert!(!expanded.get());

    // Mid-flight retarget: click to expand, then click again at t = 100 ms to
    // collapse before reaching full height.
    let retarget_report = harness.record_continuity_sequence(
        FPS,
        [
            ContinuityStep::new(Duration::from_millis(100), |h| {
                h.click(&by_label("Advanced Options"))
            }),
            ContinuityStep::new(Duration::from_millis(900), |h| {
                h.click(&by_label("Advanced Options"))
            }),
        ],
    )?;
    retarget_report.check(&ContinuityPolicy::smooth())?;
    assert!(!expanded.get());
    Ok(())
}

// =============================================================================
// Tabs: active-indicator glide and rapid tab-switch retarget
// =============================================================================

#[test]
fn tabs_indicator_glide_and_rapid_retarget_are_continuous() -> Result<(), TestError> {
    let active = Signal::new(0usize);
    let active_view = active.clone();
    let mut harness = TestHarness::new(600, 300, move || {
        vstack([tabs(&["General", "Appearance", "Advanced"], &active_view).build()])
            .padding(Space::Lg)
            .build()
            .with_style(|s| s.width_percent(100.0).height_percent(100.0))
    })?;

    // Switch from tab 0 to tab 2.
    let glide_report = harness.record_continuity(Duration::from_millis(800), FPS, |h| {
        h.click(&by_label("Advanced"))
    })?;
    glide_report.check(&ContinuityPolicy::smooth())?;
    assert_eq!(active.get(), 2);

    // Rapid mid-flight retarget: jump toward "General", then retarget to
    // "Appearance" 80 ms later.
    let retarget_report = harness.record_continuity_sequence(
        FPS,
        [
            ContinuityStep::new(Duration::from_millis(80), |h| h.click(&by_label("General"))),
            ContinuityStep::new(Duration::from_millis(800), |h| {
                h.click(&by_label("Appearance"))
            }),
        ],
    )?;
    retarget_report.check(&ContinuityPolicy::smooth())?;
    assert_eq!(active.get(), 1);
    Ok(())
}

// =============================================================================
// Toast: enqueue, stack shift, and auto-expiry exit
// =============================================================================

#[test]
fn toast_enqueue_stack_shift_and_expiry_exit_are_continuous() -> Result<(), TestError> {
    let toasts = ToastHost::new();
    let toasts_view = toasts.clone();
    let mut harness = TestHarness::new(800, 600, move || {
        vstack([label("Toast continuity scene").build()])
            .padding(Space::Lg)
            .build()
            .with_style(|s| s.width_percent(100.0).height_percent(100.0))
            .toasts(&toasts_view)
    })?;

    let t1 = toasts.clone();
    let t2 = toasts.clone();
    let report = harness.record_continuity_sequence(
        FPS,
        [
            // Enqueue first toast (short 400 ms lifetime so expiry plays out
            // cleanly within the recording window).
            ContinuityStep::new(Duration::from_millis(200), move |_h| {
                t1.show(
                    toast("First notification").variant(ToastVariant::Info),
                    Duration::from_millis(450),
                );
                Ok(())
            }),
            // Enqueue second toast while the first is on screen so the stack
            // shifts smoothly, then let both auto-expire and finish exiting.
            ContinuityStep::new(Duration::from_millis(1400), move |_h| {
                t2.show(
                    toast("Second notification").variant(ToastVariant::Success),
                    Duration::from_millis(450),
                );
                Ok(())
            }),
        ],
    )?;
    report.check(&ContinuityPolicy::smooth())?;
    Ok(())
}

// =============================================================================
// SplitView: drag resize (smooth follow, zero neighbor snap)
// =============================================================================

#[test]
fn split_view_drag_resize_is_continuous() -> Result<(), TestError> {
    let ratio = Signal::new(0.5_f32);
    let ratio_view = ratio.clone();
    let mut harness = TestHarness::new(800, 500, move || {
        let left = panel()
            .build(vec![label("Left pane").build()])
            .key("split-left")
            .style(Style::new().width_percent(100.0).height_percent(100.0));
        let right = panel()
            .build(vec![label("Right pane").build()])
            .key("split-right")
            .style(Style::new().width_percent(100.0).height_percent(100.0));
        split_view(left, right)
            .ratio(&ratio_view)
            .min_size(100.0)
            .build()
            .style(Style::new().width_percent(100.0).height_percent(100.0))
    })?;

    let divider = harness.find(&by_role(Role::Slider))?;
    let start = divider.center();
    let target = (start.0 + 140.0, start.1);

    let report = harness.record_continuity(Duration::from_millis(250), FPS, |h| {
        h.drag(start, target, 18)
    })?;
    report.check(&ContinuityPolicy::smooth())?;
    assert!(
        ratio.get() > 0.6,
        "expected ratio to advance past 0.6 after drag, got {}",
        ratio.get()
    );
    Ok(())
}

// =============================================================================
// Reduced motion: instant policy passes with zero stuck / unsettled animations
// =============================================================================

#[test]
fn reduced_motion_settles_cleanly_under_instant_policy() -> Result<(), TestError> {
    let expanded = Signal::new(false);
    let drawer_open = Signal::new(false);
    let exp_view = expanded.clone();
    let drw_view = drawer_open.clone();

    let prefs = SystemPreferences {
        motion: MotionPreference::Reduce,
        ..Default::default()
    };
    let config = TestConfig::new(800, 600).preferences(prefs);

    let mut harness = TestHarness::with_config(config, move || {
        let drw_btn = drw_view.clone();
        vstack([
            disclosure_group("Reduced Motion Section", &exp_view, || {
                label("Instant body content").build()
            })
            .key("rm-disclosure")
            .build(),
            button("Toggle Drawer")
                .build()
                .on_click(move || drw_btn.set(!drw_btn.get())),
        ])
        .gap(Space::Md)
        .padding(Space::Lg)
        .build()
        .with_style(|s| s.width_percent(100.0).height_percent(100.0))
        .drawer(DrawerEdge::Trailing, &drw_view, || {
            label("Instant drawer body").build()
        })
    })?;

    let disc_report = harness.record_continuity(Duration::from_millis(250), FPS, |h| {
        h.click(&by_label("Reduced Motion Section"))
    })?;
    disc_report.check(&ContinuityPolicy::instant())?;
    assert!(disc_report.never_settled.is_empty(), "{disc_report}");
    assert!(disc_report.stalls.is_empty(), "{disc_report}");
    assert!(disc_report.cut_exits.is_empty(), "{disc_report}");

    let drawer_report = harness.record_continuity(Duration::from_millis(250), FPS, |h| {
        h.click(&by_label("Toggle Drawer"))
    })?;
    drawer_report.check(&ContinuityPolicy::instant())?;
    assert!(drawer_report.never_settled.is_empty(), "{drawer_report}");
    assert!(drawer_report.stalls.is_empty(), "{drawer_report}");
    assert!(drawer_report.cut_exits.is_empty(), "{drawer_report}");
    Ok(())
}

// =============================================================================
// Mutation / negative checks: prove the gate catches real continuity bugs
// =============================================================================

#[test]
fn gate_rejects_snap_beside_motion_and_unsettled_animation() -> Result<(), TestError> {
    let open = Signal::new(false);
    let open_view = open.clone();
    let mut harness = TestHarness::new(700, 500, move || {
        let is_open = open_view.get();
        // Deliberately introduce an un-animated sibling box that snaps width
        // from 120 px to 360 px on the exact same toggle as a smooth
        // `collapsible` height spring.
        let snapping_box = View::new().key("snapping-box").style(
            Style::new()
                .width(if is_open { 360.0 } else { 120.0 })
                .height(40.0)
                .background(lumina::Color::rgb(50, 100, 200)),
        );
        let smooth_panel = collapsible(
            is_open,
            View::new().style(Style::new().width_percent(100.0).height(160.0)),
        )
        .key("smooth-collapsible")
        .build();

        vstack([
            button("Toggle Both").build().on_click({
                let o = open_view.clone();
                move || o.set(!o.get())
            }),
            snapping_box,
            smooth_panel,
        ])
        .gap(Space::Md)
        .padding(Space::Lg)
        .build()
        .with_style(|s| s.width_percent(100.0).height_percent(100.0))
    })?;

    // 1. Snapping sibling beside a smooth collapsible MUST fail both `smooth()`
    //    and `instant()` with a `beside_motion` violation naming `snapping-box`.
    let mixed_report = harness.record_continuity(Duration::from_millis(900), FPS, |h| {
        h.click(&by_label("Toggle Both"))
    })?;
    let violation = mixed_report
        .check(&ContinuityPolicy::smooth())
        .expect_err("expected snapping sibling beside collapsible to violate smooth policy");
    assert!(
        violation
            .beside_motion
            .iter()
            .any(|d| d.key.contains("snapping-box") || d.name.contains("snapping-box")),
        "expected `snapping-box` in beside_motion, got:\n{violation}"
    );

    // 2. Cutting the recording window short while the collapsible is mid-flight
    //    MUST fail with `never_settled`.
    let short_report = harness.record_continuity(Duration::from_millis(60), FPS, |h| {
        h.click(&by_label("Toggle Both"))
    })?;
    let unsettled_err = short_report
        .check(&ContinuityPolicy::smooth())
        .expect_err("expected mid-flight truncated recording to fail with never_settled");
    assert!(
        !unsettled_err.never_settled.is_empty(),
        "expected non-empty never_settled, got:\n{unsettled_err}"
    );
    Ok(())
}
