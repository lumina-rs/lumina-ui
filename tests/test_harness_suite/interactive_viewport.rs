//! CPU `TestHarness` integration tests for interactive GPU viewports
//! (`canvas(&GpuCanvas).on_input(...)` and shared `ViewportEvent` routing).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use lumina::{EventResult, GpuCanvas, ImeEvent, Key, KeyEvent, Modifiers, Role, Signal, Space};
use lumina_ui::prelude::*;
use lumina_ui::testing::{TestConfig, TestError, TestHarness, by_key, by_label};

#[test]
fn interactive_canvas_forwards_pointer_drag_scroll_key_focus_and_resize() -> Result<(), TestError> {
    let plot = GpuCanvas::new(|_| {});
    let log: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let resizes: Rc<RefCell<Vec<ViewportResizeEvent>>> = Rc::new(RefCell::new(Vec::new()));
    let last_scroll: Rc<RefCell<Option<ViewportScrollEvent>>> = Rc::new(RefCell::new(None));

    let log_h = Rc::clone(&log);
    let resizes_h = Rc::clone(&resizes);
    let scroll_h = Rc::clone(&last_scroll);

    let mut harness = TestHarness::with_config(TestConfig::new(500, 320).scale(2.0), move || {
        let log_in = Rc::clone(&log_h);
        let resizes_in = Rc::clone(&resizes_h);
        let scroll_in = Rc::clone(&scroll_h);

        vstack([
            button("Other control").build(),
            canvas(&plot)
                .key("scene-vp")
                .label("3D scene")
                .flex_grow(1.0)
                .min_size(100.0, 100.0)
                .on_input(move |event| match event {
                    ViewportEvent::PointerDown(e) => {
                        log_in.borrow_mut().push(format!(
                            "down:{:.0},{:.0}/{:.0}x{:.0}",
                            e.local_x, e.local_y, e.view_width, e.view_height
                        ));
                        EventResult::ConsumeAndCapture
                    }
                    ViewportEvent::PointerMove(e) => {
                        if e.buttons_down != 0 {
                            log_in
                                .borrow_mut()
                                .push(format!("drag:{:.0},{:.0}", e.local_x, e.local_y));
                        }
                        EventResult::Consume
                    }
                    ViewportEvent::PointerUp(_) => {
                        log_in.borrow_mut().push("up".to_owned());
                        EventResult::Release
                    }
                    ViewportEvent::Scroll(e) => {
                        *scroll_in.borrow_mut() = Some(*e);
                        log_in.borrow_mut().push("scroll".to_owned());
                        EventResult::Consume
                    }
                    ViewportEvent::KeyDown(KeyEvent::Down { key, .. }) => {
                        log_in.borrow_mut().push(format!("key_down:{key:?}"));
                        EventResult::Consume
                    }
                    ViewportEvent::KeyUp(KeyEvent::Up { key, .. }) => {
                        log_in.borrow_mut().push(format!("key_up:{key:?}"));
                        EventResult::Consume
                    }
                    ViewportEvent::Focus => {
                        log_in.borrow_mut().push("focus".to_owned());
                        EventResult::Consume
                    }
                    ViewportEvent::Blur => {
                        log_in.borrow_mut().push("blur".to_owned());
                        EventResult::Consume
                    }
                    ViewportEvent::Resize(r) => {
                        resizes_in.borrow_mut().push(*r);
                        EventResult::Consume
                    }
                    _ => EventResult::Propagate,
                })
                .build(),
        ])
        .padding(Space::Lg)
        .gap(Space::Md)
        .build()
        .fill_width()
        .fill_height()
    })?;

    // Initial layout emitted exactly one Resize with 2× physical pixels.
    assert_eq!(resizes.borrow().len(), 1);
    let initial = resizes.borrow()[0];
    assert!((initial.scale_factor - 2.0).abs() < 1e-6);
    assert_eq!(
        initial.physical_width,
        (initial.logical_width * 2.0).round() as u32
    );
    assert_eq!(
        initial.physical_height,
        (initial.logical_height * 2.0).round() as u32
    );

    let vp = harness.find(&by_label("3D scene"))?;
    assert_eq!(vp.role, Role::Group);
    let (cx, cy) = vp.center();

    // Drag starting inside the viewport and ending outside (tests capture!).
    harness.drag((cx, cy), (vp.bounds.x - 20.0, cy), 3)?;
    {
        let entries = log.borrow();
        assert!(
            entries.iter().any(|e| e == "focus"),
            "clicking viewport should focus it: {entries:?}"
        );
        assert!(
            entries.iter().any(|e| e.starts_with("down:")),
            "drag start should emit PointerDown: {entries:?}"
        );
        assert!(
            entries.iter().any(|e| e.starts_with("drag:-")),
            "pointer capture should keep delivering drag moves outside viewport bounds: {entries:?}"
        );
        assert!(
            entries.iter().any(|e| e == "up"),
            "drag release should emit PointerUp: {entries:?}"
        );
    }

    // Scroll inside the viewport reports local coordinates relative to viewport origin.
    harness.scroll(&by_key("scene-vp"), 0.0, 24.0)?;
    let scroll_ev = last_scroll
        .borrow()
        .expect("scroll event should reach viewport");
    assert!((scroll_ev.local_x - (cx - vp.bounds.x)).abs() < 1.0);
    assert!((scroll_ev.local_y - (cy - vp.bounds.y)).abs() < 1.0);
    assert!((scroll_ev.scroll_up_amount() - 24.0).abs() < 1e-4);

    // Keyboard events reach the focused viewport.
    harness.press_key(Key::R, Modifiers::default())?;
    assert!(log.borrow().iter().any(|e| e == "key_down:R"));
    assert!(log.borrow().iter().any(|e| e == "key_up:R"));

    // Clicking another control blurs the viewport.
    harness.click(&by_label("Other control"))?;
    assert!(log.borrow().iter().any(|e| e == "blur"));

    // Resizing the harness emits a new Resize with updated dimensions.
    harness.resize(700, 480)?;
    assert_eq!(resizes.borrow().len(), 2);
    let resized = resizes.borrow()[1];
    assert!(resized.logical_width > initial.logical_width + 100.0);
    assert!(resized.logical_height > initial.logical_height + 100.0);
    assert_eq!(
        resized.physical_width,
        (resized.logical_width * 2.0).round() as u32
    );

    Ok(())
}

#[test]
fn interactive_canvas_ime_is_opt_in_and_forwards_preedit_and_commit() -> Result<(), TestError> {
    let plot = GpuCanvas::new(|_| {});
    let ime_log: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let ime_h = Rc::clone(&ime_log);

    let mut harness = TestHarness::new(320, 200, move || {
        let log = Rc::clone(&ime_h);
        canvas(&plot)
            .key("terminal-vp")
            .label("Terminal")
            .size(300.0, 180.0)
            .accepts_ime(true)
            .on_input(move |event| match event {
                ViewportEvent::Ime(ImeEvent::Preedit { text, .. }) => {
                    log.borrow_mut().push(format!("preedit:{text}"));
                    EventResult::Consume
                }
                ViewportEvent::Ime(ImeEvent::Commit(text)) => {
                    log.borrow_mut().push(format!("commit:{text}"));
                    EventResult::Consume
                }
                ViewportEvent::PointerDown(_) => EventResult::Consume,
                _ => EventResult::Propagate,
            })
            .build()
    })?;

    harness.click(&by_label("Terminal"))?;
    harness.ime_preedit("nihon", Some((0, 5)))?;
    harness.ime_commit("日本")?;

    let events = ime_log.borrow();
    assert_eq!(*events, vec!["preedit:nihon", "commit:日本"]);
    Ok(())
}

#[test]
fn viewport_propagation_lets_outer_scroll_view_scroll_when_declined() -> Result<(), TestError> {
    let plot = GpuCanvas::new(|_| {});
    let scroller = ScrollController::new(150.0, 520.0);
    let scroller_build = scroller.clone();
    let consume_scroll = Rc::new(Cell::new(false));
    let consume_build = Rc::clone(&consume_scroll);

    let mut harness = TestHarness::new(300, 150, move || {
        let consume = Rc::clone(&consume_build);
        scroll_view(
            vstack([
                canvas(&plot)
                    .key("nested-vp")
                    .label("Nested viewport")
                    .size(260.0, 120.0)
                    .on_input(move |event| match event {
                        ViewportEvent::Scroll(_) => {
                            if consume.get() {
                                EventResult::Consume
                            } else {
                                EventResult::Propagate
                            }
                        }
                        _ => EventResult::Propagate,
                    })
                    .build(),
                View::new().style(Style::new().size(260.0, 400.0)),
            ])
            .build(),
        )
        .controller(&scroller_build)
        .build()
    })?;

    // When viewport returns Propagate, outer scroll_view receives the wheel.
    harness.scroll(&by_key("nested-vp"), 0.0, -40.0)?;
    let offset_after_propagate = scroller.offset();
    assert!(
        offset_after_propagate > 0.0,
        "declined viewport scroll should bubble to outer scroll_view, got offset {offset_after_propagate}"
    );

    // When viewport returns Consume, outer scroll_view stays put.
    consume_scroll.set(true);
    harness.scroll(&by_key("nested-vp"), 0.0, -40.0)?;
    assert!(
        (scroller.offset() - offset_after_propagate).abs() < 1e-3,
        "consumed viewport scroll must not scroll outer container"
    );

    Ok(())
}

#[test]
fn viewport_mount_unmount_churn_and_zero_collapse_are_safe() -> Result<(), TestError> {
    let plot = GpuCanvas::new(|_| {});
    let mounted = Signal::new(true);
    let collapsed = Signal::new(false);
    let resize_count = Rc::new(Cell::new(0usize));

    let mounted_b = mounted.clone();
    let collapsed_b = collapsed.clone();
    let count_b = Rc::clone(&resize_count);

    let mut harness = TestHarness::new(300, 200, move || {
        if !mounted_b.get() {
            return vstack([label("Empty").build()]).build();
        }
        let c = Rc::clone(&count_b);
        let w = if collapsed_b.get() { 0.0 } else { 240.0 };
        canvas(&plot)
            .key("churn-vp")
            .label("Churn viewport")
            .size(w, 160.0)
            .on_input(move |event| {
                if let ViewportEvent::Resize(r) = event {
                    assert!(r.physical_width >= 1 && r.physical_height >= 1);
                    c.set(c.get() + 1);
                }
                EventResult::Consume
            })
            .build()
    })?;

    assert_eq!(resize_count.get(), 1);

    // Collapsing width to 0 must NOT emit a 0-width Resize event.
    collapsed.set(true);
    harness.step(std::time::Duration::from_millis(16))?;
    assert_eq!(resize_count.get(), 1);

    // Expanding back keeps prior size, so no redundant resize; unmounting and
    // remounting 10 times cleanly prunes and re-emits Resize on every remount.
    collapsed.set(false);
    harness.step(std::time::Duration::from_millis(16))?;
    let before_churn = resize_count.get();

    for _ in 0..10 {
        mounted.set(false);
        harness.step(std::time::Duration::from_millis(16))?;
        mounted.set(true);
        harness.step(std::time::Duration::from_millis(16))?;
    }
    assert_eq!(resize_count.get(), before_churn + 10);

    Ok(())
}

#[test]
fn modal_overlay_occludes_interactive_viewport_clicks() -> Result<(), TestError> {
    let plot = GpuCanvas::new(|_| {});
    let modal_open = Signal::new(true);
    let clicks = Rc::new(Cell::new(0usize));

    let modal_b = modal_open.clone();
    let clicks_b = Rc::clone(&clicks);

    let mut harness = TestHarness::new(400, 300, move || {
        let c = Rc::clone(&clicks_b);
        let content = canvas(&plot)
            .key("occluded-vp")
            .label("Background scene")
            .size(360.0, 260.0)
            .on_input(move |event| {
                if matches!(event, ViewportEvent::PointerDown(_)) {
                    c.set(c.get() + 1);
                }
                EventResult::Consume
            })
            .build();
        let dialog = lumina_ui::overlay::Modal::new(&modal_b)
            .content(|| {
                vstack([label("Blocking dialog").build()])
                    .padding(Space::Lg)
                    .build()
            })
            .build();
        vstack([content, dialog]).build()
    })?;

    let vp = harness.find(&by_key("occluded-vp"))?;
    let (cx, cy) = vp.center();
    harness.click_at(cx, cy)?;
    assert_eq!(
        clicks.get(),
        0,
        "modal overlay must intercept clicks over the viewport"
    );

    Ok(())
}
