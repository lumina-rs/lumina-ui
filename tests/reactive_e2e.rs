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
