//! External-crate integration tests for the opt-in `markdown` feature.
//!
//! Verifies crate-root and prelude re-exports, copy-button partial component
//! rebuild, composition inside `scroll_view`, and `MarkdownTheme`
//! theme integration.

#![cfg(feature = "markdown")]

use std::cell::RefCell;
use std::rc::Rc;

use lumina::{InteractionContext, PointerEvent, PointerEventKind, Role, View, ViewTree};
use lumina_ui::prelude::*;
use lumina_ui::theme::Theme;
use lumina_ui::{Markdown, MarkdownTheme, markdown, process_partial_updates, sync_components};

fn collect_views<'a>(view: &'a View, out: &mut Vec<&'a View>) {
    out.push(view);
    for child in view.child_views() {
        collect_views(child, out);
    }
}

#[test]
fn external_reexports_and_prelude_work() {
    let md: Markdown = markdown("# Hello\n\nBody text");
    let view: View = md.into();
    let _theme: MarkdownTheme = lumina_ui::theme::DefaultTheme::new().markdown();
    let _mono: &str = system_monospace_font_family();

    let mut tree = ViewTree::new(view).expect("view tree");
    tree.compute_layout(400.0, 300.0).expect("layout");
}

#[test]
fn copy_button_partial_rebuild_switches_to_copied() {
    let copied_text: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    let copied_cb = Rc::clone(&copied_text);

    let root = markdown("```rust\nfn answer() -> u32 { 42 }\n```")
        .key("int-copy")
        .on_copy(move |code| *copied_cb.borrow_mut() = Some(code.to_string()))
        .build();

    let mut tree = ViewTree::new(root).expect("view tree");
    sync_components(&tree);
    tree.compute_layout(500.0, 200.0).expect("layout");

    let find_copy_btn = |tree: &ViewTree| {
        let mut all = Vec::new();
        collect_views(tree.root(), &mut all);
        all.into_iter()
            .find(|v| v.a11y().role == Role::Button)
            .map(|v| (v.id(), v.a11y().label.clone()))
    };

    let (btn_id, initial_label) = find_copy_btn(&tree).expect("copy button");
    assert_eq!(initial_label.as_deref(), Some("Copy code"));

    let b = tree.get_bounds(btn_id).expect("copy button bounds");
    let cx = b.x + b.width * 0.5;
    let cy = b.y + b.height * 0.5;
    let mut ctx = InteractionContext::new();
    tree.handle_pointer_event(&mut ctx, PointerEvent::new(cx, cy), PointerEventKind::Down);
    tree.handle_pointer_event(&mut ctx, PointerEvent::new(cx, cy), PointerEventKind::Up);

    assert_eq!(
        copied_text.borrow().as_deref(),
        Some("fn answer() -> u32 { 42 }")
    );

    assert!(
        process_partial_updates(&mut tree, |_, _| {}) > 0,
        "clicking Copy should trigger a scoped component rebuild"
    );
    let (_, after_label) = find_copy_btn(&tree).expect("copy button after rebuild");
    assert_eq!(after_label.as_deref(), Some("Copied code"));
}

#[test]
fn markdown_composes_cleanly_inside_scroll_view() {
    let long_doc = (0..12)
        .map(|i| format!("## Section {i}\n\nParagraph {i} with **bold** and `code`.\n\n---\n"))
        .collect::<Vec<_>>()
        .join("\n");

    let ctrl = ScrollController::new(300.0, 800.0).key_prefix("md-scroll-int");
    let view = scroll_view(markdown(long_doc).build())
        .controller(&ctrl)
        .viewport_height(300.0)
        .build();

    let mut tree = ViewTree::new(view).expect("view tree");
    tree.compute_layout(480.0, 300.0).expect("layout");
    let root_bounds = tree.get_bounds(tree.root().id()).expect("root bounds");
    assert!((root_bounds.height - 300.0).abs() < 1.0);
}

#[cfg(feature = "serde")]
#[test]
fn markdown_theme_round_trips_through_theme_config_json() {
    let mut cfg = ThemeConfig::default();
    cfg.markdown.heading_divider_max_level = 1;
    cfg.markdown.link_underline = false;
    cfg.markdown.code_font_family = Some("JetBrains Mono".to_string());

    let json = cfg.to_json().expect("serialize ThemeConfig");
    let parsed = ThemeConfig::from_json(&json).expect("deserialize ThemeConfig");
    assert_eq!(parsed.markdown.heading_divider_max_level, 1);
    assert!(!parsed.markdown.link_underline);
    assert_eq!(
        parsed.markdown.code_font_family.as_deref(),
        Some("JetBrains Mono")
    );
}

#[test]
fn selectable_text_external_api_and_reexports_work() {
    let state: SelectableTextState = SelectableTextState::new();
    let store = StateStore::new();
    let stored_state = store.selectable_text("copyable");
    stored_state.select_all(5);
    assert_eq!(stored_state.selection_untracked(), Some((0, 5)));

    let root = vstack([
        label("Static label")
            .selectable(true)
            .key("ext-lbl")
            .build(),
        label("Controlled label")
            .selection_state(&state)
            .key("ext-ctrl")
            .build(),
        rich_label(lumina::RichText::new().text("Rich ").bold("copy"))
            .selectable(true)
            .key("ext-rich")
            .build(),
        markdown("# Title\n\nSelectable **markdown** paragraph.")
            .selectable(true)
            .key("ext-md")
            .build(),
    ])
    .build();

    let mut tree = ViewTree::new(root).expect("view tree");
    sync_components(&tree);
    tree.compute_layout(500.0, 400.0).expect("layout");
    assert!(tree.view_by_key("ext-lbl").is_some());
    assert!(tree.view_by_key("ext-ctrl").is_some());
    assert!(tree.view_by_key("ext-rich").is_some());
    assert!(tree.view_by_key("ext-md").is_some());
}
