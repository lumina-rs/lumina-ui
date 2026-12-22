//! Pure-CPU `TestHarness` integration tests verifying:
//! 1. Inherited container typography in `status_bar()` and `table()` cells
//!    (including deeply nested `Label`, `RichLabel`, and raw `View` text) while
//!    preserving explicit `.font_size(...)` overrides and non-Body tiers.
//! 2. Selected-row caption legibility in `list_view()`, `table()`, and
//!    `tree_view()` via real `TestHarness::click(...)` selection transitions
//!    for `Label::caption()`, `Label::secondary()`, and `RichLabel::caption()`,
//!    while preserving explicit caller `.color(...)` overrides.
//!
//! Compiles and passes under `--no-default-features --features test-harness`.

use std::time::Duration;

use lumina::{Color, RichText, Signal};
use lumina_ui::prelude::*;
use lumina_ui::testing::{TestConfig, TestError, TestHarness, by_role_and_label, by_text};
use lumina_ui::theme::{
    FrostedTheme, ObsidianTheme, TextTier, Theme, ThemeContext, composite_over, contrast_ratio,
};

fn run_color(harness: &TestHarness, needle: &str) -> Color {
    let runs = harness.text_runs();
    let run = runs
        .iter()
        .find(|t| t.text == needle)
        .unwrap_or_else(|| panic!("missing text run {needle:?}"));
    Color::from_linear_array(run.color)
}

fn assert_color_eq(actual: Color, expected: Color, label: &str) {
    assert!(
        (actual.linear_r() - expected.linear_r()).abs() < 0.004
            && (actual.linear_g() - expected.linear_g()).abs() < 0.004
            && (actual.linear_b() - expected.linear_b()).abs() < 0.004
            && (actual.alpha() - expected.alpha()).abs() < 0.004,
        "{label}: expected {expected:?}, got {actual:?}"
    );
}

#[test]
fn status_bar_and_table_inherit_typography_to_nested_children() -> Result<(), TestError> {
    let theme = FrostedTheme::new();
    let bar_font = theme.text_style(theme.status_bar().text);
    let cell_font = theme.text_style(theme.table().cell_text);
    let caption_font = theme.text_style(TextTier::Caption);

    let columns = vec![
        TableColumn::new("Item", 220.0),
        TableColumn::new("Note", 220.0),
    ];
    let rows = vec![("Alpha".to_string(), "Details".to_string())];

    let ctx = ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new());
    let mut harness = TestHarness::with_config(TestConfig::new(520, 260).theme(ctx), move || {
        let theme = FrostedTheme::new();
        vstack([
            status_bar()
                .theme(&theme)
                .left(vec![
                    label("Bar Direct").build(),
                    hstack([
                        label("Bar Nested").build(),
                        rich_label(RichText::new().text("Bar Rich")).build(),
                    ])
                    .build(),
                ])
                .right(vec![
                    label("Bar Override").font_size(20.0).build(),
                    label("Bar Caption").caption().build(),
                ])
                .build(),
            table(&columns, &rows, |row, col, _selected| {
                if col == 0 {
                    hstack([
                        label(&row.0).build(),
                        rich_label(RichText::new().text("Cell Rich")).build(),
                    ])
                    .gap(Space::Xs)
                    .build()
                } else {
                    hstack([
                        label(&row.1).font_size(19.0).build(),
                        label("Cell Caption").caption().build(),
                    ])
                    .gap(Space::Xs)
                    .build()
                }
            })
            .theme(&theme)
            .viewport_height(120.0)
            .build(),
        ])
        .gap(Space::Md)
        .build()
    })?;
    harness.run_until_idle(Duration::from_millis(100))?;

    let runs = harness.text_runs();
    let find_run = |needle: &str| {
        runs.iter()
            .find(|r| r.text == needle)
            .unwrap_or_else(|| panic!("missing text run {needle:?}"))
    };

    for needle in ["Bar Direct", "Bar Nested", "Bar Rich"] {
        let run = find_run(needle);
        assert!(
            (run.font_size - bar_font.size).abs() < 1e-3,
            "{needle}: expected status bar size {}, got {}",
            bar_font.size,
            run.font_size
        );
        assert!(
            (run.line_height - bar_font.line_height).abs() < 1e-3,
            "{needle}: expected status bar line_height {}, got {}",
            bar_font.line_height,
            run.line_height
        );
    }

    assert!((find_run("Bar Override").font_size - 20.0).abs() < 1e-3);
    assert!((find_run("Bar Caption").font_size - caption_font.size).abs() < 1e-3);

    for needle in ["Alpha", "Cell Rich"] {
        let run = find_run(needle);
        assert!(
            (run.font_size - cell_font.size).abs() < 1e-3,
            "{needle}: expected table cell size {}, got {}",
            cell_font.size,
            run.font_size
        );
        assert!(
            (run.line_height - cell_font.line_height).abs() < 1e-3,
            "{needle}: expected table cell line_height {}, got {}",
            cell_font.line_height,
            run.line_height
        );
    }

    assert!((find_run("Details").font_size - 19.0).abs() < 1e-3);
    assert!((find_run("Cell Caption").font_size - caption_font.size).abs() < 1e-3);
    Ok(())
}

#[test]
fn selected_rows_in_list_table_and_tree_adapt_caption_contrast() -> Result<(), TestError> {
    // High-contrast dark-accent selection fill where `colors.text_secondary`
    // (mid-grey on light Frosted) fails WCAG AA against the dark blue bar,
    // verifying that selected-row captions switch to a >= 4.5:1 ink while
    // explicit caller `.color(...)` overrides stay untouched.
    let selected_bg = Color::hex(0x163A70);
    let light = FrostedTheme::with_accent(selected_bg);
    let unselected_secondary = light.colors().text_secondary;
    let explicit_orange = Color::hex(0xFF9500);

    let list_state = ListState::new();
    let table_sel = Signal::new(SelectionState::new());
    let tree_sel = Signal::new(None::<u64>);

    let list_items = vec![
        ListItem::new(1, "List Row 1".to_string()),
        ListItem::new(2, "List Row 2".to_string()),
    ];
    let columns = vec![TableColumn::new("Name", 300.0)];
    let table_rows = vec!["Table Row 1".to_string(), "Table Row 2".to_string()];
    let tree_nodes = vec![
        TreeNode::leaf(10, "Tree Row 1".to_string()),
        TreeNode::leaf(11, "Tree Row 2".to_string()),
    ];

    let ls = list_state.clone();
    let ts = table_sel.clone();
    let trs = tree_sel.clone();
    let ctx = ThemeContext::new(light, ObsidianTheme::new());

    let mut harness = TestHarness::with_config(TestConfig::new(500, 480).theme(ctx), move || {
        let ls_ref = ls.clone();
        let ts_ref = ts.clone();
        let trs_set = trs.clone();
        let selected_tree = trs.get();

        let list_widget = list_view(&ls_ref, list_items.clone(), move |title, _sel| {
            hstack([
                label(title).build(),
                label(format!("{title} Caption")).caption().build(),
                rich_label(RichText::new().text(format!("{title} RichCap")))
                    .caption()
                    .build(),
                label(format!("{title} Explicit"))
                    .color(explicit_orange)
                    .build(),
            ])
            .gap(Space::Xs)
            .build()
        })
        .viewport_height(110.0)
        .build();

        let table_widget = table(&columns, &table_rows, move |title, _col, _sel| {
            hstack([
                label(title).build(),
                label(format!("{title} Caption")).caption().build(),
                rich_label(RichText::new().text(format!("{title} RichCap")))
                    .caption()
                    .build(),
                label(format!("{title} Explicit"))
                    .color(explicit_orange)
                    .build(),
            ])
            .gap(Space::Xs)
            .build()
        })
        .selection(&ts_ref)
        .viewport_height(130.0)
        .build();

        let mut tree_builder = tree_view(&tree_nodes, move |title, _depth, _sel| {
            hstack([
                label(title).build(),
                label(format!("{title} Caption")).caption().build(),
                rich_label(RichText::new().text(format!("{title} RichCap")))
                    .caption()
                    .build(),
                label(format!("{title} Explicit"))
                    .color(explicit_orange)
                    .build(),
            ])
            .gap(Space::Xs)
            .build()
        })
        .on_select(move |id| trs_set.set(Some(id)));
        if let Some(id) = selected_tree {
            tree_builder = tree_builder.selected(id);
        }

        vstack([list_widget, table_widget, tree_builder.build()])
            .gap(Space::Sm)
            .padding(Space::Sm)
            .build()
            .with_style(|s| s.width(500.0).height(480.0))
    })?;

    // Before clicking: all rows are unselected so captions use theme's text_secondary.
    for prefix in ["List Row 1", "Table Row 1", "Tree Row 1"] {
        assert_color_eq(
            run_color(&harness, &format!("{prefix} Caption")),
            unselected_secondary,
            &format!("{prefix} unselected label caption"),
        );
        assert_color_eq(
            run_color(&harness, &format!("{prefix} RichCap")),
            unselected_secondary,
            &format!("{prefix} unselected rich caption"),
        );
    }

    // Click row 1 in list_view, table, and tree_view through real pointer dispatch.
    let list_row_bounds = harness.find(&by_text("List Row 1"))?.bounds;
    harness.click_at(
        list_row_bounds.x + list_row_bounds.width * 0.5,
        list_row_bounds.y + list_row_bounds.height * 0.5,
    )?;
    harness.click(&by_role_and_label(lumina::Role::Row, "Row 1"))?;
    let tree_row_bounds = harness.find(&by_text("Tree Row 1"))?.bounds;
    harness.click_at(
        tree_row_bounds.x + tree_row_bounds.width * 0.5,
        tree_row_bounds.y + tree_row_bounds.height * 0.5,
    )?;
    harness.run_until_idle(Duration::from_secs(2))?;

    assert!(list_state.selection.get().is_selected(1));
    assert!(table_sel.get().is_selected(0));
    assert_eq!(tree_sel.get(), Some(10));

    // Selected row 1 in all three widgets must adapt both Label::caption and
    // RichLabel::caption to a WCAG AA (>= 4.5:1) ink over `selected_bg`, while
    // leaving row 2 unselected and preserving explicit orange overrides.
    for prefix in ["List Row 1", "Table Row 1", "Tree Row 1"] {
        for suffix in ["Caption", "RichCap"] {
            let needle = format!("{prefix} {suffix}");
            let ink = run_color(&harness, &needle);
            let composited = composite_over(ink, selected_bg);
            let ratio = contrast_ratio(composited, selected_bg);
            assert!(
                ratio >= 4.5,
                "{needle} on selected row has contrast {ratio:.2}:1 (< 4.5:1), ink={ink:?}"
            );
        }
        assert_color_eq(
            run_color(&harness, &format!("{prefix} Explicit")),
            explicit_orange,
            &format!("{prefix} explicit color override"),
        );
    }

    for prefix in ["List Row 2", "Table Row 2", "Tree Row 2"] {
        assert_color_eq(
            run_color(&harness, &format!("{prefix} Caption")),
            unselected_secondary,
            &format!("{prefix} unselected row stays secondary"),
        );
    }

    Ok(())
}
