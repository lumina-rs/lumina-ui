//! End-to-end integration tests verifying the full reactive feature ladder
//! through `lumina-ui`'s `component()`, `ViewTree`, `process_partial_updates`,
//! `sync_components`, and `#[derive(Store)]` re-exported from `lumina_ui`.

#![cfg(all(feature = "macros", not(target_arch = "wasm32")))]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use lumina::{BoxFuture, set_task_spawner};
use lumina_ui::prelude::*;
use lumina_ui::{component, process_partial_updates, sync_components};

#[derive(Store, Clone, PartialEq, Debug)]
#[store(crate = lumina_ui)]
struct TaskRow {
    id: u32,
    title: String,
    done: bool,
}

#[derive(Store, Clone, PartialEq, Debug)]
#[store(crate = lumina_ui)]
struct TaskApp {
    rows: Vec<TaskRow>,
}

struct SpawnerGuard;
impl Drop for SpawnerGuard {
    fn drop(&mut self) {
        set_task_spawner(None);
        drain_async_tasks();
    }
}

#[test]
fn store_linked_signal_resource_and_component_partial_rebuild_end_to_end() {
    let pending: Rc<RefCell<Vec<BoxFuture>>> = Rc::new(RefCell::new(Vec::new()));
    set_task_spawner(Some(Rc::new({
        let pending = Rc::clone(&pending);
        move |fut| pending.borrow_mut().push(fut)
    })));
    let _guard = SpawnerGuard;

    let app = Store::new(TaskApp {
        rows: vec![
            TaskRow {
                id: 1,
                title: "First".into(),
                done: false,
            },
            TaskRow {
                id: 2,
                title: "Second".into(),
                done: false,
            },
        ],
    });

    let selected = LinkedSignal::from_source(
        clone!([app], move || {
            app.rows()
                .with(|rows| rows.iter().map(|r| r.id).collect::<Vec<_>>())
        }),
        |ids, prev: Option<&Option<u32>>| {
            if let Some(Some(id)) = prev
                && ids.contains(id)
            {
                return Some(*id);
            }
            ids.first().copied()
        },
    );

    // Persistent Resource on app state driven by `selected`.
    let detail_res: Resource<String, String> = Resource::new(
        clone!([selected], move || selected.get()),
        |id| async move {
            Ok(match id {
                Some(n) => format!("Loaded #{n}"),
                None => "None".into(),
            })
        },
    );

    let header_builds = Rc::new(Cell::new(0));
    let row0_builds = Rc::new(Cell::new(0));
    let row1_builds = Rc::new(Cell::new(0));
    let detail_builds = Rc::new(Cell::new(0));
    let detail_texts: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let scoped_cleanups = Rc::new(Cell::new(0));
    let show_scoped = Signal::new(true);

    let build_root = clone!(
        [
            app,
            detail_res,
            header_builds,
            row0_builds,
            row1_builds,
            detail_builds,
            detail_texts,
            scoped_cleanups,
            show_scoped
        ],
        move || {
            let mut children = vec![
                component(
                    "e2e-header",
                    clone!([app, header_builds], move || {
                        header_builds.set(header_builds.get() + 1);
                        let count = app.rows().len();
                        label(format!("Tasks: {count}")).build()
                    }),
                ),
                component(
                    "e2e-row-0",
                    clone!([app, row0_builds], move || {
                        row0_builds.set(row0_builds.get() + 1);
                        let done = app.rows().at(0).done().get().unwrap_or(false);
                        button(if done { "Done" } else { "Open" }).build()
                    }),
                ),
                component(
                    "e2e-row-1",
                    clone!([app, row1_builds], move || {
                        row1_builds.set(row1_builds.get() + 1);
                        let done = app.rows().at(1).done().get().unwrap_or(false);
                        button(if done { "Done" } else { "Open" }).build()
                    }),
                ),
                component(
                    "e2e-detail",
                    clone!([detail_res, detail_builds, detail_texts], move || {
                        detail_builds.set(detail_builds.get() + 1);
                        let text = detail_res.with(|st| match st {
                            ResourceState::Ready(s) => s.clone(),
                            ResourceState::Reloading(s) => format!("{s} (reloading)"),
                            ResourceState::Loading => "Loading...".into(),
                            ResourceState::Error(e) => e.clone(),
                            _ => "Loading...".into(),
                        });
                        detail_texts.borrow_mut().push(text.clone());
                        label(&text).build()
                    }),
                ),
            ];

            if show_scoped.get() {
                children.push(component(
                    "e2e-scoped",
                    clone!([scoped_cleanups], move || {
                        // A fire-and-forget scoped Resource whose lifetime is
                        // bound to this component's Owner.
                        let _scoped_res: Resource<i32, String> =
                            Resource::new(|| 1_i32, |n| async move { Ok(n) });
                        on_cleanup(clone!([scoped_cleanups], move || {
                            scoped_cleanups.set(scoped_cleanups.get() + 1);
                        }));
                        label("Scoped").build()
                    }),
                ));
            }

            vstack(children).build()
        }
    );

    let mut tree = ViewTree::new(build_root()).expect("initial ViewTree");
    sync_components(&tree);

    assert_eq!(header_builds.get(), 1);
    assert_eq!(row0_builds.get(), 1);
    assert_eq!(row1_builds.get(), 1);
    assert_eq!(detail_builds.get(), 1);
    assert_eq!(*detail_texts.borrow(), vec!["Loading..."]);
    // Two futures spawned: `detail_res` (#1) and `_scoped_res`.
    assert_eq!(pending.borrow().len(), 2);

    // 1. Resolve `detail_res` (#1): ONLY `e2e-detail` rebuilds and patches!
    let f_detail_1 = pending.borrow_mut().remove(0);
    let f_scoped = pending.borrow_mut().remove(0);
    pollster::block_on(f_detail_1);
    assert_eq!(drain_async_tasks(), 1);
    assert_eq!(detail_builds.get(), 2);
    assert_eq!(*detail_texts.borrow(), vec!["Loading...", "Loaded #1"]);
    assert_eq!(header_builds.get(), 1);
    assert_eq!(row0_builds.get(), 1);
    assert_eq!(row1_builds.get(), 1);
    assert_eq!(
        process_partial_updates(&mut tree, |k, e| panic!("patch failed for {k}: {e:?}")),
        1
    );

    // 2. Toggle row 0 `done`: ONLY `e2e-row-0` rebuilds and patches!
    assert!(app.rows().at(0).done().set(true));
    assert_eq!(row0_builds.get(), 2);
    assert_eq!(row1_builds.get(), 1);
    assert_eq!(header_builds.get(), 1);
    assert_eq!(detail_builds.get(), 2);
    assert_eq!(
        process_partial_updates(&mut tree, |k, e| panic!("patch failed for {k}: {e:?}")),
        1
    );

    // 3. Push a new row: ONLY `e2e-header` rebuilds — existing rows & detail stay untouched!
    app.rows().push(TaskRow {
        id: 3,
        title: "Third".into(),
        done: false,
    });
    assert_eq!(header_builds.get(), 2);
    assert_eq!(row0_builds.get(), 2);
    assert_eq!(row1_builds.get(), 1);
    assert_eq!(detail_builds.get(), 2);
    assert_eq!(
        process_partial_updates(&mut tree, |k, e| panic!("patch failed for {k}: {e:?}")),
        1
    );

    // 4. Select row 2: `detail_res` transitions Ready -> Reloading("Loaded #1"),
    // then resolves Ready("Loaded #2"), patching ONLY `e2e-detail` each time.
    selected.set(Some(2));
    assert_eq!(detail_builds.get(), 3);
    assert_eq!(
        detail_texts.borrow().last().map(String::as_str),
        Some("Loaded #1 (reloading)")
    );
    assert_eq!(
        process_partial_updates(&mut tree, |k, e| panic!("patch failed for {k}: {e:?}")),
        1
    );

    let f_detail_2 = pending.borrow_mut().remove(0);
    pollster::block_on(f_detail_2);
    assert_eq!(drain_async_tasks(), 1);
    assert_eq!(detail_builds.get(), 4);
    assert_eq!(
        detail_texts.borrow().last().map(String::as_str),
        Some("Loaded #2")
    );
    assert_eq!(
        process_partial_updates(&mut tree, |k, e| panic!("patch failed for {k}: {e:?}")),
        1
    );

    // 5. Unmount `e2e-scoped` while its Resource fetch is still in flight:
    // `sync_components` drops the component Owner -> runs `on_cleanup` AND
    // cancels the in-flight Resource so resolving it afterward drains 0 tasks.
    show_scoped.set(false);
    tree.set_root(build_root()).expect("unmount scoped");
    sync_components(&tree);
    assert_eq!(scoped_cleanups.get(), 1);

    pollster::block_on(f_scoped);
    assert_eq!(drain_async_tasks(), 0);

    // Clean up remaining registered components for test isolation.
    tree.set_root(View::new()).expect("clear root");
    sync_components(&tree);
}

/// Regression test for uncontrolled `list_detail` / `split_view` / `sidebar_layout`
/// dividers snapping back to their initial width on the first drag rebuild.
#[test]
fn uncontrolled_list_detail_and_split_view_preserve_dragged_width_across_rebuilds() {
    use lumina::{InteractionContext, PointerEvent, PointerEventKind};
    use lumina_ui::{Viewport, list_detail, reset_build_ids, split_view, viewport};

    viewport().set(Viewport {
        width: 1000.0,
        height: 600.0,
    });

    let selection = Signal::new(Some(1u64));
    let pending: Rc<RefCell<Option<View>>> = Rc::new(RefCell::new(None));
    let builds = Rc::new(Cell::new(0));
    let mounted = Signal::new(true);

    // Simulates `AppRunner`'s build Effect: resets generated keys & runs GC
    // before every full rebuild, then builds an uncontrolled `list_detail`
    // (no `.list_width(&sig)` supplied) beside an uncontrolled `split_view`.
    let _build_effect = Effect::new(clone!([selection, pending, builds, mounted], move || {
        reset_build_ids();
        builds.set(builds.get() + 1);
        let view = if mounted.get() {
            list_detail(&selection, View::new().key("list-pane"), |_| {
                split_view(
                    View::new()
                        .key("inner-a")
                        .style(Style::new().width_percent(100.0).height_percent(100.0)),
                    View::new()
                        .key("inner-b")
                        .style(Style::new().width_percent(100.0).height_percent(100.0)),
                )
                .initial_first_size(180.0)
                .build()
            })
            .build()
        } else {
            View::new()
        };
        *pending.borrow_mut() = Some(view);
    }));

    assert_eq!(builds.get(), 1);
    let mut tree = ViewTree::new(pending.borrow_mut().take().expect("initial view"))
        .expect("initial ViewTree");
    tree.compute_layout(1000.0, 600.0).expect("initial layout");

    let bounds = |tree: &ViewTree, key: &str| {
        let id = tree.find_view_by_key(key).expect("key present in tree");
        tree.get_bounds(id).expect("bounds computed for key")
    };

    let list_rect_before = bounds(&tree, "list-pane");
    assert!(
        (list_rect_before.width - 260.0).abs() < 1.5,
        "initial uncontrolled list_detail width should start at 260px, got {}",
        list_rect_before.width
    );

    // Drag the outer list_detail divider +80px to the right (260 -> ~340px).
    let divider_x = list_rect_before.x + list_rect_before.width + 2.0;
    let mut ctx = InteractionContext::new();
    tree.handle_pointer_event(
        &mut ctx,
        PointerEvent::new(divider_x, 300.0),
        PointerEventKind::Down,
    );
    let mut move_ev = PointerEvent::new(divider_x + 80.0, 300.0);
    move_ev.buttons_down = 1;
    tree.handle_pointer_event(&mut ctx, move_ev, PointerEventKind::Move);
    tree.handle_pointer_event(
        &mut ctx,
        PointerEvent::new(divider_x + 80.0, 300.0),
        PointerEventKind::Up,
    );

    // Dragging wrote the internal uncontrolled signal, triggering a full rebuild.
    assert!(
        builds.get() >= 2,
        "dragging uncontrolled divider must trigger a rebuild"
    );
    let rebuilt = pending.borrow_mut().take().expect("rebuilt view");
    tree.set_root(rebuilt).expect("install rebuilt tree");
    tree.compute_layout(1000.0, 600.0).expect("rebuilt layout");

    let list_rect_after = bounds(&tree, "list-pane");
    assert!(
        list_rect_after.width > 320.0,
        "uncontrolled list_detail must keep dragged width (~340px) across rebuild instead of snapping back to 260px; got {}",
        list_rect_after.width
    );

    // Also drag the nested uncontrolled `split_view` (.initial_first_size(180.0))
    // +50px and verify BOTH the outer list_detail AND inner split_view hold
    // their dragged widths across the resulting rebuild.
    let inner_before = bounds(&tree, "inner-a");
    assert!(
        (inner_before.width - 180.0).abs() < 1.5,
        "initial uncontrolled split_view width should start at 180px, got {}",
        inner_before.width
    );
    let inner_div_x = inner_before.x + inner_before.width + 2.0;
    tree.handle_pointer_event(
        &mut ctx,
        PointerEvent::new(inner_div_x, 300.0),
        PointerEventKind::Down,
    );
    let mut inner_move = PointerEvent::new(inner_div_x + 50.0, 300.0);
    inner_move.buttons_down = 1;
    tree.handle_pointer_event(&mut ctx, inner_move, PointerEventKind::Move);
    tree.handle_pointer_event(
        &mut ctx,
        PointerEvent::new(inner_div_x + 50.0, 300.0),
        PointerEventKind::Up,
    );
    let rebuilt_inner = pending
        .borrow_mut()
        .take()
        .expect("rebuilt after inner drag");
    tree.set_root(rebuilt_inner).expect("install rebuilt inner");
    tree.compute_layout(1000.0, 600.0)
        .expect("layout after inner drag");
    let inner_after = bounds(&tree, "inner-a");
    assert!(
        inner_after.width > 215.0,
        "nested uncontrolled split_view must keep dragged width (~230px), got {}",
        inner_after.width
    );
    let list_rect_still = bounds(&tree, "list-pane");
    assert!(
        (list_rect_still.width - list_rect_after.width).abs() < 1.5,
        "dragging inner split must not reset outer uncontrolled list_detail width"
    );

    // Resize narrow (Compact) and back to wide (Regular): dragged width survives.
    viewport().set(Viewport {
        width: 420.0,
        height: 600.0,
    });
    viewport().set(Viewport {
        width: 1000.0,
        height: 600.0,
    });
    let after_resize = pending.borrow_mut().take().expect("resized view");
    tree.set_root(after_resize).expect("install resized tree");
    tree.compute_layout(1000.0, 600.0).expect("resized layout");
    let list_rect_resized = bounds(&tree, "list-pane");
    assert!(
        (list_rect_resized.width - list_rect_after.width).abs() < 1.5,
        "dragged width should survive Compact <-> Regular resize (was {}, got {})",
        list_rect_after.width,
        list_rect_resized.width
    );

    // Unmount across two frames so GC sweeps the uncontrolled cache; remounting
    // starts fresh at 260px (proving zero leaked uncontrolled signals).
    mounted.set(false);
    // Second frame while unmounted sweeps untouched entries.
    selection.set(Some(2u64));
    reset_build_ids();
    mounted.set(true);
    let remounted = pending.borrow_mut().take().expect("remounted view");
    tree.set_root(remounted).expect("install remounted tree");
    tree.compute_layout(1000.0, 600.0)
        .expect("remounted layout");
    let list_rect_remounted = bounds(&tree, "list-pane");
    assert!(
        (list_rect_remounted.width - 260.0).abs() < 1.5,
        "evicted uncontrolled list_detail should reset to 260px on fresh mount, got {}",
        list_rect_remounted.width
    );
}

fn settle_virtual_list(tree: &mut ViewTree, width: f32, height: f32) -> usize {
    let mut patches = 0;
    for _ in 0..8 {
        lumina_ui::scroll_registry::drive_bounds(tree);
        lumina_ui::apply_measured_sizes(tree);
        let n = process_partial_updates(tree, |k, e| panic!("patch failed for {k}: {e:?}"));
        if n == 0 {
            break;
        }
        patches += n;
        tree.compute_layout(width, height).expect("settle layout");
    }
    lumina_ui::scroll_registry::snap_offsets(tree);
    patches
}

#[test]
fn estimated_virtual_list_measures_variable_rows_without_clipping_or_oscillation() {
    use lumina_ui::widgets::{ListItem, RowExtent, VirtualListState, virtual_list};

    let state = VirtualListState::new();
    let items: Rc<[ListItem<f32>]> = (0..200u64)
        .map(|i| {
            let natural_h = match i % 3 {
                0 => 84.0,
                1 => 32.0,
                _ => 128.0,
            };
            ListItem::new(i, natural_h)
        })
        .collect();

    let parent_builds = Rc::new(Cell::new(0usize));
    let build_root = {
        let state = state.clone();
        let items = Rc::clone(&items);
        let parent_builds = Rc::clone(&parent_builds);
        move || {
            parent_builds.set(parent_builds.get() + 1);
            virtual_list(&state, Rc::clone(&items), |_, item| {
                // Natural height comes from child content — no outer clamp.
                View::new().child(View::new().style(Style::new().height(item.data)))
            })
            .key("vl-est")
            .extent(RowExtent::Estimated(44.0))
            .viewport_height(300.0)
            .overscan(4)
            .build()
        }
    };

    let mut tree = ViewTree::new(build_root()).expect("initial ViewTree");
    sync_components(&tree);
    tree.compute_layout(400.0, 300.0).expect("initial layout");

    let patches = settle_virtual_list(&mut tree, 400.0, 300.0);
    assert!(patches >= 1, "initial measurement should update spacers");
    assert_eq!(
        parent_builds.get(),
        1,
        "row height measurement must rebuild only the virtual_list component, never the parent"
    );

    // Every mounted row must keep its full natural height (no 44px clipping).
    let (_, r0) = tree.view_by_key("vl-est-row-0").expect("row 0 mounted");
    let (_, r1) = tree.view_by_key("vl-est-row-1").expect("row 1 mounted");
    let (_, r2) = tree.view_by_key("vl-est-row-2").expect("row 2 mounted");
    assert!(
        (r0.height - 84.0).abs() < 0.5,
        "row 0 height: {}",
        r0.height
    );
    assert!(
        (r1.height - 32.0).abs() < 0.5,
        "row 1 height: {}",
        r1.height
    );
    assert!(
        (r2.height - 128.0).abs() < 0.5,
        "row 2 height: {}",
        r2.height
    );

    // Layout total matches `vl-est-rows` laid-out height and ScrollState bounds.
    let layout = state.layout().expect("layout present");
    let (_, rows_rect) = tree.view_by_key("vl-est-rows").expect("rows container");
    assert!(
        (rows_rect.height - layout.total()).abs() < 1.0,
        "rows container {} must match measured layout total {}",
        rows_rect.height,
        layout.total()
    );
    assert!((state.scroll_signal().get_untracked().content_height() - layout.total()).abs() < 1.0);

    // Zero oscillation: subsequent measurement passes must produce zero patches.
    lumina_ui::apply_measured_sizes(&tree);
    let extra_patches =
        process_partial_updates(&mut tree, |k, e| panic!("patch failed for {k}: {e:?}"));
    assert_eq!(
        extra_patches, 0,
        "settled estimated list must not oscillate"
    );

    tree.set_root(View::new()).expect("clear root");
    sync_components(&tree);
}

#[test]
fn estimated_virtual_list_scroll_up_preserves_anchor_and_momentum() {
    use lumina_ui::widgets::{ListItem, RowExtent, VirtualListState, virtual_list};

    let state = VirtualListState::new();
    // Rows 0..100 are much taller (120px) than the 44px estimate; rows 100..200
    // match the 44px estimate.
    let items: Rc<[ListItem<f32>]> = (0..200u64)
        .map(|i| ListItem::new(i, if i < 100 { 120.0 } else { 44.0 }))
        .collect();

    let view = virtual_list(&state, Rc::clone(&items), |_, item| {
        View::new().child(View::new().style(Style::new().height(item.data)))
    })
    .key("vl-anchor")
    .extent(RowExtent::Estimated(44.0))
    .viewport_height(300.0)
    .overscan(4)
    .build();

    let mut tree = ViewTree::new(view).expect("initial tree");
    sync_components(&tree);
    tree.compute_layout(400.0, 300.0).expect("initial layout");
    settle_virtual_list(&mut tree, 400.0, 300.0);

    // Jump deep into the 44px region (row 108) so rows < 100 remain unmeasured.
    let mut scroller = state.scroll_signal().get_untracked();
    let start_offset = state.layout().expect("layout").top(108);
    scroller.scroll_to(start_offset, false);
    state.scroll_signal().set(scroller);
    let _ = process_partial_updates(&mut tree, |k, e| panic!("patch failed for {k}: {e:?}"));
    tree.compute_layout(400.0, 300.0).expect("jump layout");
    settle_virtual_list(&mut tree, 400.0, 300.0);

    // Scroll upward into rows 100..104 so unmeasured 120px rows (< 100) enter
    // the leading overscan block while row 101 is the visible anchor.
    let pre_scroll_offset = state.layout().expect("layout").top(101) + 12.0;
    let mut scroller = state.scroll_signal().get_untracked();
    scroller.scroll_to(pre_scroll_offset, false);
    scroller.set_velocity(-420.0);
    state.scroll_signal().set(scroller);

    // Capture the expected screen position of anchor row 101 before measurement:
    // `top(101) - (top(101) + 12.0) == -12.0`.
    let expected_anchor_screen_y = -12.0_f32;

    // Component rebuild mounts the unmeasured 120px rows above row 101.
    let mounted_patches =
        process_partial_updates(&mut tree, |k, e| panic!("patch failed for {k}: {e:?}"));
    assert!(
        mounted_patches >= 1,
        "scrolling up should mount upper block"
    );
    tree.compute_layout(400.0, 300.0).expect("up-scroll layout");

    // Measure & settle: anchor compensation must shift scroll offset up by the
    // exact delta of the newly measured rows above row 101 without killing momentum.
    settle_virtual_list(&mut tree, 400.0, 300.0);

    let after_scroller = state.scroll_signal().get_untracked();
    assert!(
        after_scroller.offset() > pre_scroll_offset + 200.0,
        "offset should shift down to compensate for 120px rows above anchor (was {pre_scroll_offset}, now {})",
        after_scroller.offset()
    );
    assert!(
        (after_scroller.velocity() - (-420.0)).abs() < 0.5,
        "anchor compensation must preserve upward momentum velocity (-420.0), got {}",
        after_scroller.velocity()
    );

    let (_, rows_rect) = tree.view_by_key("vl-anchor-rows").expect("rows");
    let (_, anchor_rect) = tree.view_by_key("vl-anchor-row-101").expect("anchor row");
    let anchor_content_y = anchor_rect.y - rows_rect.y;
    let anchor_screen_y = anchor_content_y - after_scroller.offset();
    assert!(
        (anchor_screen_y - expected_anchor_screen_y).abs() < 1.0,
        "anchor row 101 must stay pixel-stationary at {expected_anchor_screen_y}, got {anchor_screen_y}"
    );

    tree.set_root(View::new()).expect("clear root");
    sync_components(&tree);
}

#[test]
fn estimated_virtual_list_scroll_to_index_converges_on_unmeasured_tall_rows() {
    use lumina_ui::widgets::{ListItem, RowExtent, VirtualListState, virtual_list};

    let state = VirtualListState::new();
    // Every row is 110px tall, 2.5x the 44px estimate.
    let items: Rc<[ListItem<f32>]> = (0..500u64).map(|i| ListItem::new(i, 110.0)).collect();

    let view = virtual_list(&state, Rc::clone(&items), |_, item| {
        View::new().child(View::new().style(Style::new().height(item.data)))
    })
    .key("vl-jump")
    .extent(RowExtent::Estimated(44.0))
    .viewport_height(300.0)
    .overscan(4)
    .build();

    let mut tree = ViewTree::new(view).expect("initial tree");
    sync_components(&tree);
    tree.compute_layout(400.0, 300.0).expect("initial layout");
    settle_virtual_list(&mut tree, 400.0, 300.0);

    // Jump to unmeasured row 300.
    assert!(state.scroll_to_index(300, false));
    let _ = process_partial_updates(&mut tree, |k, e| panic!("patch failed for {k}: {e:?}"));
    tree.compute_layout(400.0, 300.0).expect("jump layout");
    settle_virtual_list(&mut tree, 400.0, 300.0);

    let offset = state.offset();
    let (_, rows_rect) = tree.view_by_key("vl-jump-rows").expect("rows");
    let (_, row300) = tree
        .view_by_key("vl-jump-row-300")
        .expect("target row 300 must be mounted after settle");
    let top_in_vp = (row300.y - rows_rect.y) - offset;
    let bottom_in_vp = top_in_vp + row300.height;
    assert!(
        top_in_vp >= -1.0 && bottom_in_vp <= 301.0,
        "row 300 must land fully inside [0, 300], got [{top_in_vp}, {bottom_in_vp}]"
    );

    // Zero oscillation once settled.
    lumina_ui::apply_measured_sizes(&tree);
    assert_eq!(
        process_partial_updates(&mut tree, |k, e| panic!("patch failed for {k}: {e:?}")),
        0
    );

    tree.set_root(View::new()).expect("clear root");
    sync_components(&tree);
}

struct WrappingTextMeasurer;

impl lumina::TextMeasurer for WrappingTextMeasurer {
    fn measure_text(
        &mut self,
        text: &str,
        font_size: f32,
        line_height: f32,
        max_width: Option<f32>,
        _font_weight: Option<u16>,
        _font_family: Option<&str>,
    ) -> (f32, f32) {
        let char_w = (font_size * 0.6).max(6.0);
        let line_h = line_height.max(font_size * 1.25).max(16.0);
        let natural_w = text.chars().count() as f32 * char_w;
        match max_width {
            Some(limit) if limit > 0.0 && natural_w > limit => {
                let chars_per_line = (limit / char_w).floor().max(1.0);
                let lines = (text.chars().count() as f32 / chars_per_line)
                    .ceil()
                    .max(1.0);
                (limit, lines * line_h)
            }
            _ => (natural_w, line_h),
        }
    }
}

fn settle_virtual_list_with_text(tree: &mut ViewTree, width: f32, height: f32) -> usize {
    let mut measurer = WrappingTextMeasurer;
    let mut patches = 0;
    for _ in 0..8 {
        lumina_ui::scroll_registry::drive_bounds(tree);
        lumina_ui::apply_measured_sizes(tree);
        let n = process_partial_updates(tree, |k, e| panic!("patch failed for {k}: {e:?}"));
        if n == 0 {
            break;
        }
        patches += n;
        tree.compute_layout_with_text(width, height, &mut measurer)
            .expect("settle text layout");
    }
    lumina_ui::scroll_registry::snap_offsets(tree);
    patches
}

#[test]
fn estimated_virtual_list_width_resize_invalidates_cached_heights() {
    use lumina_ui::widgets::{ListItem, RowExtent, VirtualListState, virtual_list};

    let state = VirtualListState::new();
    let items: Rc<[ListItem<String>]> = (0..60u64)
        .map(|i| {
            ListItem::new(
                i,
                format!(
                    "Row {i}: a wrapped multi-line description that occupies more vertical lines when the list viewport becomes narrower"
                ),
            )
        })
        .collect();

    // Real wrapped text rows whose height depends on the viewport width.
    let view = virtual_list(&state, Rc::clone(&items), |_, item| {
        View::new()
            .style(
                Style::new()
                    .column()
                    .width_percent(100.0)
                    .padding(Space::Px(8.0)),
            )
            .child(View::new().text(item.data.clone()).wrap())
    })
    .key("vl-wrap")
    .extent(RowExtent::Estimated(44.0))
    .viewport_height(240.0)
    .overscan(4)
    .build();

    let mut measurer = WrappingTextMeasurer;
    let mut tree = ViewTree::new(view).expect("initial tree");
    sync_components(&tree);
    tree.compute_layout_with_text(600.0, 240.0, &mut measurer)
        .expect("wide layout");
    settle_virtual_list_with_text(&mut tree, 600.0, 240.0);

    let wide_h = state.layout().expect("wide layout").height(0);
    assert!(
        wide_h > 30.0,
        "wide wrapped row 0 should have realistic measured height, got {wide_h}"
    );

    // Scroll to the bottom so row 0 is offscreen while still cached at `wide_h`.
    assert!(state.scroll_to_index(59, false));
    let _ = process_partial_updates(&mut tree, |k, e| panic!("patch failed for {k}: {e:?}"));
    tree.compute_layout_with_text(600.0, 240.0, &mut measurer)
        .expect("bottom layout");
    settle_virtual_list_with_text(&mut tree, 600.0, 240.0);
    assert!(tree.view_by_key("vl-wrap-row-0").is_none());

    // Narrow the viewport to 160px: offscreen row 0's cached height must
    // invalidate back to the 44px estimate, and mounted row 59 must re-measure
    // taller due to wrapping onto more lines.
    tree.compute_layout_with_text(160.0, 240.0, &mut measurer)
        .expect("narrow layout");
    settle_virtual_list_with_text(&mut tree, 160.0, 240.0);

    let layout_narrow = state.layout().expect("narrow layout");
    let narrow_row59 = layout_narrow.height(59);
    assert!(
        narrow_row59 > wide_h + 40.0,
        "narrow wrapped row 59 should grow substantially taller than wide height ({wide_h}), got {narrow_row59}"
    );
    assert!(
        (layout_narrow.height(0) - 44.0).abs() < 0.5,
        "narrow resize must invalidate offscreen row 0 back to 44px estimate, got {}",
        layout_narrow.height(0)
    );

    // Scroll back to top: row 0 now re-measures at the taller wrapped height.
    assert!(state.scroll_to_index(0, false));
    let _ = process_partial_updates(&mut tree, |k, e| panic!("patch failed for {k}: {e:?}"));
    tree.compute_layout_with_text(160.0, 240.0, &mut measurer)
        .expect("top narrow layout");
    settle_virtual_list_with_text(&mut tree, 160.0, 240.0);

    let narrow_row0 = state.layout().expect("top narrow layout").height(0);
    assert!(
        narrow_row0 > wide_h + 40.0,
        "row 0 should re-measure taller at narrow width (was {wide_h}, got {narrow_row0})"
    );

    tree.set_root(View::new()).expect("clear root");
    sync_components(&tree);
}

#[test]
fn list_view_supports_estimated_variable_height_rows_without_clipping() {
    use lumina_ui::widgets::{ListItem, ListState, RowExtent, list_view};

    let state = ListState::new();
    let items: Rc<[ListItem<f32>]> = (0..40u64)
        .map(|i| ListItem::new(i, if i % 2 == 0 { 92.0 } else { 36.0 }))
        .collect();

    let view = list_view(&state, Rc::clone(&items), |&h, _| {
        View::new().style(Style::new().height(h))
    })
    .key("lv-est")
    .row_extent(RowExtent::Estimated(44.0))
    .viewport_height(240.0)
    .build();

    let mut tree = ViewTree::new(view).expect("list_view tree");
    sync_components(&tree);
    tree.compute_layout(400.0, 240.0).expect("list_view layout");
    settle_virtual_list(&mut tree, 400.0, 240.0);

    let (_, r0) = tree.view_by_key("lv-est-rows-row-0").expect("row 0");
    let (_, r1) = tree.view_by_key("lv-est-rows-row-1").expect("row 1");
    assert!(
        (r0.height - 92.0).abs() < 0.5,
        "list_view row 0 should keep natural height 92px, got {}",
        r0.height
    );
    assert!(
        (r1.height - 36.0).abs() < 0.5,
        "list_view row 1 should keep natural height 36px, got {}",
        r1.height
    );

    tree.set_root(View::new()).expect("clear root");
    sync_components(&tree);
}

#[test]
fn table_supports_estimated_variable_height_rows_and_scroll_to_index() {
    use lumina_ui::widgets::{RowExtent, SelectionState, TableColumn, VirtualListState, table};

    let state = VirtualListState::new();
    let selection = Signal::new(SelectionState::new());
    let columns = vec![
        TableColumn::new("Title", 140.0),
        TableColumn::new("Content", 240.0),
    ];
    let rows: Vec<(String, f32)> = (0..120)
        .map(|i| (format!("Row {i}"), if i % 3 == 0 { 88.0 } else { 32.0 }))
        .collect();

    let view = table(&columns, &rows, |row, col, _| {
        if col == 0 {
            View::new().style(Style::new().width(100.0).height(20.0))
        } else {
            View::new().style(Style::new().width(180.0).height(row.1))
        }
    })
    .key("tbl-est")
    .state(&state)
    .selection(&selection)
    .row_extent(RowExtent::Estimated(44.0))
    .viewport_height(240.0)
    .build();

    let mut tree = ViewTree::new(view).expect("table tree");
    sync_components(&tree);
    tree.compute_layout(400.0, 320.0).expect("table layout");
    settle_virtual_list(&mut tree, 400.0, 320.0);

    let (_, r0) = tree.view_by_key("tbl-est-row-0").expect("row 0");
    let (_, r1) = tree.view_by_key("tbl-est-row-1").expect("row 1");
    assert!(
        r0.height > r1.height + 40.0,
        "table row 0 ({}) must measure taller than row 1 ({})",
        r0.height,
        r1.height
    );
    assert!(
        tree.view_by_key("tbl-est-row-119").is_none(),
        "off-screen table row must stay unmounted"
    );

    assert!(state.scroll_to_index(80, false));
    settle_virtual_list(&mut tree, 400.0, 320.0);
    assert!(
        tree.view_by_key("tbl-est-row-80").is_some(),
        "scroll_to_index(80) must mount and converge on row 80"
    );

    tree.set_root(View::new()).expect("clear root");
    sync_components(&tree);
}

#[test]
fn tree_view_supports_estimated_variable_height_rows_and_scroll_to_index() {
    use lumina_ui::widgets::{RowExtent, TreeNode, VirtualListState, tree_view};

    let state = VirtualListState::new();
    let children: Vec<TreeNode<f32>> = (1..120u64)
        .map(|i| TreeNode::leaf(i, if i % 4 == 0 { 84.0 } else { 30.0 }))
        .collect();
    let nodes = vec![TreeNode::new(0, 42.0f32).children(children)];

    let view = tree_view(&nodes, |&h, _depth, _sel| {
        View::new().style(Style::new().width(160.0).height(h))
    })
    .key("tv-est")
    .state(&state)
    .row_extent(RowExtent::Estimated(36.0))
    .viewport_height(240.0)
    .build();

    let mut tree = ViewTree::new(view).expect("tree_view tree");
    sync_components(&tree);
    tree.compute_layout(360.0, 240.0).expect("tree_view layout");
    settle_virtual_list(&mut tree, 360.0, 240.0);

    let (_, r1) = tree.view_by_key("tv-est-row-1").expect("row 1");
    let (_, r4) = tree.view_by_key("tv-est-row-4").expect("row 4");
    assert!(
        r4.height > r1.height + 40.0,
        "tree row 4 ({}) must measure taller than row 1 ({})",
        r4.height,
        r1.height
    );
    assert!(
        tree.view_by_key("tv-est-row-119").is_none(),
        "off-screen tree row must stay unmounted"
    );

    assert!(state.scroll_to_index(80, false));
    settle_virtual_list(&mut tree, 360.0, 240.0);
    assert!(
        tree.view_by_key("tv-est-row-80").is_some(),
        "scroll_to_index(80) must mount and converge on tree row 80"
    );

    tree.set_root(View::new()).expect("clear root");
    sync_components(&tree);
}
