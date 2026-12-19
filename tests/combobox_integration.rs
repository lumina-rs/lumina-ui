//! Behavioral integration tests for `Combobox` driven through real `ViewTree`
//! pointer/keyboard dispatch and `StandardResolver`.

use std::cell::RefCell;
use std::rc::Rc;

use lumina::{
    InteractionContext, Key, KeyEvent, Modifiers, PointerEvent, PointerEventKind,
    ResolvedDirection, Role, Style, TextMeasurer, View, ViewTree,
};
use lumina_ui::overlay::StandardResolver;
use lumina_ui::theme::ObsidianTheme;
use lumina_ui::widgets::{
    ComboboxFilter, ComboboxState, MultiComboboxChipMode, MultiComboboxState, combobox,
    combobox_items, combobox_option, multi_combobox,
};
use lumina_ui::{StateStore, ValidationResult, with_resolved_direction};

struct StubMeasurer;

impl TextMeasurer for StubMeasurer {
    fn measure_text(
        &mut self,
        text: &str,
        font_size: f32,
        line_height: f32,
        _max_width: Option<f32>,
        _font_weight: Option<u16>,
        _font_family: Option<&str>,
    ) -> (f32, f32) {
        let w = text.chars().count() as f32 * (font_size * 0.6);
        (w.max(8.0), (font_size * line_height).max(12.0))
    }
}

fn layout_with_overlays(view: View) -> ViewTree {
    let mut tree = ViewTree::new(view).expect("tree");
    tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
    let mut measurer = StubMeasurer;
    tree.compute_layout_with_text(800.0, 600.0, &mut measurer)
        .expect("layout");
    tree
}

fn relayout(tree: &mut ViewTree) {
    let mut measurer = StubMeasurer;
    tree.compute_layout_with_text(800.0, 600.0, &mut measurer)
        .expect("layout");
}

fn click_view_by_key(tree: &mut ViewTree, ctx: &mut InteractionContext, key: &str) {
    let (_, rect) = tree
        .view_by_key(key)
        .unwrap_or_else(|| panic!("missing view key `{key}`"));
    let cx = rect.x + rect.width * 0.5;
    let cy = rect.y + rect.height * 0.5;
    tree.handle_pointer_event(ctx, PointerEvent::new(cx, cy), PointerEventKind::Down);
    tree.handle_pointer_event(ctx, PointerEvent::new(cx, cy), PointerEventKind::Up);
}

fn click_overlay_by_key(
    tree: &mut ViewTree,
    ctx: &mut InteractionContext,
    overlay_key: &str,
    view_key: &str,
) {
    let layer = tree
        .overlay(overlay_key)
        .unwrap_or_else(|| panic!("missing overlay `{overlay_key}`"));
    let (_, rect) = layer
        .tree
        .view_by_key(view_key)
        .unwrap_or_else(|| panic!("missing overlay view key `{view_key}`"));
    let offset = layer
        .tree
        .transform()
        .map(|t| t.offset)
        .unwrap_or((0.0, 0.0));
    let cx = offset.0 + rect.x + rect.width * 0.5;
    let cy = offset.1 + rect.y + rect.height * 0.5;
    tree.handle_pointer_event(ctx, PointerEvent::new(cx, cy), PointerEventKind::Down);
    tree.handle_pointer_event(ctx, PointerEvent::new(cx, cy), PointerEventKind::Up);
}

fn send_key(
    tree: &mut ViewTree,
    ctx: &mut InteractionContext,
    key: Key,
    modifiers: Modifiers,
) -> bool {
    tree.handle_key_event(ctx, KeyEvent::Down { key, modifiers })
}

fn send_char(tree: &mut ViewTree, ctx: &mut InteractionContext, ch: char) {
    tree.handle_key_event(
        ctx,
        KeyEvent::Char {
            ch,
            modifiers: Modifiers::default(),
        },
    );
}

#[test]
fn chevron_opens_all_options_and_clicking_option_preserves_input_focus() {
    let state = ComboboxState::new(Some(0));
    let changes: Rc<RefCell<Vec<(Option<usize>, String)>>> = Rc::new(RefCell::new(Vec::new()));
    let blurs = Rc::new(RefCell::new(0usize));

    let build = {
        let state = state.clone();
        let changes = Rc::clone(&changes);
        let blurs = Rc::clone(&blurs);
        move || {
            let changes_cb = Rc::clone(&changes);
            let blurs_cb = Rc::clone(&blurs);
            View::new()
                .style(Style::new().width(800.0).height(600.0).column())
                .child(
                    combobox(&["Rust", "Go", "TypeScript", "Zig"], &state)
                        .key("lang")
                        .on_change(move |idx, val| {
                            changes_cb.borrow_mut().push((idx, val.to_string()));
                        })
                        .on_blur(move || {
                            *blurs_cb.borrow_mut() += 1;
                        })
                        .build(),
                )
        }
    };

    let mut ctx = InteractionContext::new();
    let mut tree = layout_with_overlays(build());
    assert_eq!(state.value_untracked(), "Rust");
    assert_eq!(state.query_untracked(), "Rust");
    assert!(!state.is_open());

    // Click trailing chevron: opens popup in browse mode (all 4 options visible,
    // NOT filtered down to only "Rust").
    click_view_by_key(&mut tree, &mut ctx, "lang-input-trailing-icon");
    assert!(state.is_open(), "chevron click must open popup");
    assert_eq!(ctx.focused(), Some("lang-input"));

    tree.set_root(build()).expect("set_root");
    relayout(&mut tree);
    let overlay = tree.overlay("lang").expect("combobox popover layer");
    for idx in 0..4 {
        assert!(
            overlay
                .tree
                .view_by_key(&format!("lang-option-{idx}"))
                .is_some(),
            "browse mode must show option {idx}"
        );
    }

    // Click "TypeScript" inside the overlay: must NOT blur the input before
    // on_click commits the option, and must keep focus on the input.
    click_overlay_by_key(&mut tree, &mut ctx, "lang", "lang-option-2");
    assert!(!state.is_open(), "selecting an option must close popup");
    assert_eq!(state.selected_untracked(), Some(2));
    assert_eq!(state.value_untracked(), "TypeScript");
    assert_eq!(state.query_untracked(), "TypeScript");
    assert_eq!(ctx.focused(), Some("lang-input"));
    assert_eq!(
        *blurs.borrow(),
        0,
        "clicking an option inside the popup must not blur the text input"
    );
    assert_eq!(
        changes.borrow().as_slice(),
        &[(Some(2), "TypeScript".to_string())]
    );

    // Click outside on empty background: blurs input and fires on_blur.
    tree.handle_pointer_event(
        &mut ctx,
        PointerEvent::new(700.0, 500.0),
        PointerEventKind::Down,
    );
    tree.handle_pointer_event(
        &mut ctx,
        PointerEvent::new(700.0, 500.0),
        PointerEventKind::Up,
    );
    assert_eq!(*blurs.borrow(), 1);
}

#[test]
fn typing_filters_live_arrows_skip_disabled_and_enter_commits() {
    let state = ComboboxState::new(None);
    let picked = Rc::new(RefCell::new(Vec::<(Option<usize>, String)>::new()));
    let per_item_fired = Rc::new(RefCell::new(0usize));

    let build = {
        let state = state.clone();
        let picked = Rc::clone(&picked);
        let per_item_fired = Rc::clone(&per_item_fired);
        move || {
            let picked_cb = Rc::clone(&picked);
            let item_cb = Rc::clone(&per_item_fired);
            let opts = [
                combobox_option("Alpha").value("a"),
                combobox_option("Alpine (unavailable)")
                    .value("alp")
                    .disabled(true),
                combobox_option("Albatross")
                    .value("alb")
                    .on_select(move || *item_cb.borrow_mut() += 1),
                combobox_option("Beta").value("b"),
            ];
            combobox_items(&opts, &state)
                .key("birds")
                .filter(ComboboxFilter::Fuzzy)
                .on_change(move |idx, val| picked_cb.borrow_mut().push((idx, val.to_string())))
                .build()
        }
    };

    let mut ctx = InteractionContext::new();
    let mut tree = layout_with_overlays(build());

    // Focus input and type "al".
    click_view_by_key(&mut tree, &mut ctx, "birds-input");
    send_char(&mut tree, &mut ctx, 'a');
    send_char(&mut tree, &mut ctx, 'l');
    assert!(state.is_open(), "typing must open popup");
    assert_eq!(state.query_untracked(), "al");

    tree.set_root(build()).expect("set_root");
    relayout(&mut tree);
    let overlay = tree.overlay("birds").expect("overlay");
    assert!(overlay.tree.view_by_key("birds-option-0").is_some());
    assert!(overlay.tree.view_by_key("birds-option-2").is_some());
    assert!(
        overlay.tree.view_by_key("birds-option-3").is_none(),
        "Beta must be filtered out for query `al`"
    );

    // ArrowDown skips disabled index 1 ("Alpine") and lands on index 2 ("Albatross").
    send_key(&mut tree, &mut ctx, Key::Down, Modifiers::default());
    send_key(&mut tree, &mut ctx, Key::Enter, Modifiers::default());

    assert!(!state.is_open());
    assert_eq!(state.selected_untracked(), Some(2));
    assert_eq!(state.value_untracked(), "alb");
    assert_eq!(state.query_untracked(), "Albatross");
    assert_eq!(*per_item_fired.borrow(), 1);
    assert_eq!(picked.borrow().as_slice(), &[(Some(2), "alb".to_string())]);
}

#[test]
fn escape_closes_and_restores_committed_label_then_propagates_when_closed() {
    let state = ComboboxState::new(Some(1));
    let build = {
        let state = state.clone();
        move || {
            combobox(&["Apple", "Banana", "Cherry"], &state)
                .key("fruit")
                .build()
        }
    };

    let mut ctx = InteractionContext::new();
    let mut tree = layout_with_overlays(build());
    assert_eq!(state.query_untracked(), "Banana");

    click_view_by_key(&mut tree, &mut ctx, "fruit-input");
    send_char(&mut tree, &mut ctx, 'z');
    assert!(state.is_open());
    assert_eq!(state.query_untracked(), "Bananaz");

    // First Escape closes popup, restores committed "Banana", and consumes the key.
    let consumed = send_key(&mut tree, &mut ctx, Key::Escape, Modifiers::default());
    assert!(consumed, "Escape while open must be consumed");
    assert!(!state.is_open());
    assert_eq!(state.selected_untracked(), Some(1));
    assert_eq!(state.query_untracked(), "Banana");

    // Second Escape while closed propagates so enclosing modals still dismiss.
    let consumed_again = send_key(&mut tree, &mut ctx, Key::Escape, Modifiers::default());
    assert!(
        !consumed_again,
        "Escape while popup is closed must propagate"
    );
}

#[test]
fn allow_custom_and_clearable_workflows_work_end_to_end() {
    let state = ComboboxState::new(None);
    let log = Rc::new(RefCell::new(Vec::<(Option<usize>, String)>::new()));

    let build = {
        let state = state.clone();
        let log = Rc::clone(&log);
        move || {
            let log_cb = Rc::clone(&log);
            combobox(&["Alpha", "Beta"], &state)
                .key("tags")
                .allow_custom(true)
                .clearable(true)
                .on_change(move |idx, val| log_cb.borrow_mut().push((idx, val.to_string())))
                .build()
        }
    };

    let mut ctx = InteractionContext::new();
    let mut tree = layout_with_overlays(build());

    // Type a custom tag not in the list → shows "Use \"Gamma\"" create row.
    click_view_by_key(&mut tree, &mut ctx, "tags-input");
    for ch in "Gamma".chars() {
        send_char(&mut tree, &mut ctx, ch);
    }
    tree.set_root(build()).expect("set_root");
    relayout(&mut tree);
    assert!(
        tree.overlay("tags")
            .expect("overlay")
            .tree
            .view_by_key("tags-create-custom")
            .is_some(),
        "allow_custom must render create row for unmatched query"
    );

    // Click the create row → commits custom value with None index.
    click_overlay_by_key(&mut tree, &mut ctx, "tags", "tags-create-custom");
    assert_eq!(state.selected_untracked(), None);
    assert_eq!(state.value_untracked(), "Gamma");
    assert_eq!(state.query_untracked(), "Gamma");
    assert!(!state.is_open());

    // Click the inline clear button beside the chevron to clear directly.
    tree.set_root(build()).expect("set_root");
    relayout(&mut tree);
    click_view_by_key(&mut tree, &mut ctx, "tags-input-clear-icon");

    assert_eq!(state.selected_untracked(), None);
    assert_eq!(state.value_untracked(), "");
    assert_eq!(state.query_untracked(), "");
    assert!(!state.is_open());
    assert_eq!(
        log.borrow().as_slice(),
        &[(None, "Gamma".to_string()), (None, String::new()),]
    );
}

#[test]
fn combobox_a11y_validation_theme_rtl_and_state_store_invariants() {
    let store = StateStore::new();
    store.scope("item-1");
    let cb_state = store.combobox("country", Some(1));
    assert_eq!(cb_state.selected(), Some(1));
    let same = store.combobox("country", Some(1));
    assert_eq!(same.selected(), Some(1));

    let dark = ObsidianTheme::new();
    let tree = with_resolved_direction(ResolvedDirection::Rtl, || {
        layout_with_overlays(
            combobox(&["Egypt", "Morocco", "Jordan"], &cb_state)
                .key("rtl-cb")
                .label("Country")
                .theme(&dark)
                .validation(ValidationResult::Error("Selection required".into()))
                .build(),
        )
    });

    // Validation drawer must NOT displace Role::ComboBox off the focusable input.
    let (input_id, _) = tree.view_by_key("rtl-cb-input").expect("input view");
    let input_view = tree.view_at(input_id).expect("view");
    let a11y = input_view.a11y();
    assert_eq!(a11y.role, Role::ComboBox);
    assert_eq!(a11y.label.as_deref(), Some("Country"));
    assert_eq!(a11y.description.as_deref(), Some("Selection required"));

    // Scoping to a new subject resets cached StateStore combobox slots.
    store.scope("item-2");
    let fresh = store.combobox_with_value("country", "Custom");
    assert_eq!(fresh.selected(), None);
    assert_eq!(fresh.value(), "Custom");
}

#[test]
fn popup_matches_anchor_width_for_both_ambient_and_explicit_themes() {
    let dark = ObsidianTheme::new();

    for (explicit, key) in [(false, "ambient-w"), (true, "explicit-w")] {
        let state = ComboboxState::new(None);
        state.set_open(true);

        let mut builder = combobox(&["Option 1", "Option 2", "Option 3"], &state)
            .key(key)
            .width(220.0);
        if explicit {
            builder = builder.theme(&dark);
        }
        let root = View::new()
            .style(Style::new().column().width(1200.0).height(600.0))
            .child(builder.build());

        let mut tree = ViewTree::new(root).expect("tree");
        tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
        let mut measurer = StubMeasurer;
        tree.compute_layout_with_text(1200.0, 600.0, &mut measurer)
            .expect("layout");

        let (_, anchor_rect) = tree.view_by_key(key).expect("anchor view");
        let overlay = tree.overlay(key).expect("open popup overlay");
        let overlay_bounds = overlay.tree.cached_bounds().expect("overlay bounds");

        assert!(
            (anchor_rect.width - 220.0).abs() <= 1.0,
            "anchor width for {key} should be 220px, got {}",
            anchor_rect.width
        );
        assert!(
            (overlay_bounds.width - anchor_rect.width).abs() <= 2.0,
            "popup width for {key} (explicit={explicit}) must match anchor ({}px), got {}px",
            anchor_rect.width,
            overlay_bounds.width
        );
    }
}

#[test]
fn multi_combobox_toggles_options_keeps_popup_open_and_removes_via_chip_and_backspace() {
    let state = MultiComboboxState::new(std::iter::empty());
    let log = Rc::new(RefCell::new(Vec::<(Vec<usize>, Vec<String>)>::new()));

    let build = {
        let state = state.clone();
        let log = Rc::clone(&log);
        move || {
            let log_cb = Rc::clone(&log);
            multi_combobox(&["Rust", "TypeScript", "Go", "Swift"], &state)
                .key("skills")
                .width(280.0)
                .on_change(move |indices, vals| {
                    log_cb.borrow_mut().push((indices.to_vec(), vals.to_vec()));
                })
                .build()
        }
    };

    let mut ctx = InteractionContext::new();
    let mut tree = layout_with_overlays(build());

    // Focus input, filter to "Rust", press Enter → selects Rust, clears query,
    // and keeps popup open for picking additional items.
    click_view_by_key(&mut tree, &mut ctx, "skills-input");
    for ch in "Rust".chars() {
        send_char(&mut tree, &mut ctx, ch);
    }
    tree.set_root(build()).expect("set_root");
    relayout(&mut tree);
    send_key(&mut tree, &mut ctx, Key::Enter, Modifiers::default());

    assert_eq!(state.selected_untracked(), vec![0]);
    assert_eq!(state.values_untracked(), vec!["Rust".to_string()]);
    assert_eq!(state.query_untracked(), "");
    assert!(
        state.is_open(),
        "multi-select popup must stay open after toggling an option"
    );

    // Filter to "Go" and press Enter → adds Go alongside Rust.
    tree.set_root(build()).expect("set_root");
    relayout(&mut tree);
    for ch in "Go".chars() {
        send_char(&mut tree, &mut ctx, ch);
    }
    tree.set_root(build()).expect("set_root");
    relayout(&mut tree);
    send_key(&mut tree, &mut ctx, Key::Enter, Modifiers::default());
    assert_eq!(state.selected_untracked(), vec![0, 2]);
    assert_eq!(
        state.values_untracked(),
        vec!["Rust".to_string(), "Go".to_string()]
    );

    // Backspace on empty query pops the last chip ("Go").
    tree.set_root(build()).expect("set_root");
    relayout(&mut tree);
    send_key(&mut tree, &mut ctx, Key::Backspace, Modifiers::default());
    assert_eq!(state.selected_untracked(), vec![0]);
    assert_eq!(state.values_untracked(), vec!["Rust".to_string()]);

    // Click the remaining chip's remove button → clears selection.
    tree.set_root(build()).expect("set_root");
    relayout(&mut tree);
    click_view_by_key(&mut tree, &mut ctx, "skills-chip-remove-0");
    assert!(state.selected_untracked().is_empty());
    assert!(state.values_untracked().is_empty());
    assert_eq!(log.borrow().len(), 4);
}

#[test]
fn multi_combobox_overflow_wrap_custom_clear_and_state_store() {
    let store = StateStore::new();
    store.scope("job-1");
    let state = store.multi_combobox("req-skills", &[0, 1, 2, 3]);
    assert_eq!(state.selected(), vec![0, 1, 2, 3]);

    let options = [
        ".NET MAUI",
        "Blazor WebAssembly",
        "TypeScript",
        "Rust Systems",
    ];

    // Single-line overflow on a 220px field must collapse excess chips into +N.
    let single_tree = layout_with_overlays(
        multi_combobox(&options, &state)
            .key("overflow-cb")
            .width(220.0)
            .chip_mode(MultiComboboxChipMode::SingleLineOverflow)
            .build(),
    );
    let (_, single_rect) = single_tree
        .view_by_key("overflow-cb-input")
        .expect("single input");
    assert!(
        single_tree
            .view_by_key("overflow-cb-overflow-badge")
            .is_some(),
        "narrow single-line multi-combobox must collapse extra chips into +N badge"
    );

    // Wrap mode must show all chips without +N badge and expand taller than one line.
    let wrap_tree = layout_with_overlays(
        multi_combobox(&options, &state)
            .key("wrap-cb")
            .width(220.0)
            .chip_mode(MultiComboboxChipMode::Wrap)
            .allow_custom(true)
            .clearable(true)
            .build(),
    );
    let (_, wrap_rect) = wrap_tree.view_by_key("wrap-cb-input").expect("wrap input");
    assert!(
        wrap_tree.view_by_key("wrap-cb-overflow-badge").is_none(),
        "wrap mode must not collapse chips into +N"
    );
    assert!(
        wrap_rect.height > single_rect.height + 10.0,
        "wrap mode height ({}) should expand above single-line height ({})",
        wrap_rect.height,
        single_rect.height
    );

    // Clicking the inline clear-all button empties all selections.
    let mut ctx = InteractionContext::new();
    let mut clear_tree = wrap_tree;
    click_view_by_key(&mut clear_tree, &mut ctx, "wrap-cb-input-clear-icon");
    assert!(state.selected_untracked().is_empty());
    assert!(state.values_untracked().is_empty());

    // Scoping resets cached StateStore multi_combobox slots.
    store.scope("job-2");
    let fresh = store.multi_combobox_draft("req-skills", &[1]);
    assert_eq!(fresh.selected(), vec![1]);
}
