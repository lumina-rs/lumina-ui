//! Pure-Rust CommonMark + GFM Markdown widget.
//!
//! Parsed via `pulldown-cmark` behind the opt-in `markdown` Cargo feature so
//! default release binaries stay lean. Supports:
//!
//! - Headings (`#`–`######`) mapped to [`Theme`](crate::theme::Theme)'s
//!   `TypeRamp` / [`TextTier`](crate::theme::TextTier) via [`MarkdownTheme`]
//! - Paragraphs with inline **bold**, *italic*, ~~strikethrough~~, `code`,
//!   and clickable `[links](url)` via `RichText` + [`Markdown::on_link`]
//! - Ordered, unordered, nested, and GFM task lists (with optional
//!   [`Markdown::on_task_toggle`])
//! - Blockquotes (including GFM alert callouts `> [!NOTE]`, `> [!TIP]`, etc.)
//! - Fenced and indented code blocks with language labels and copy button
//! - Horizontal rules
//! - GFM tables with column alignment and inline formatting in cells
//!
//! # Example
//!
//! ```ignore
//! use lumina_ui::widgets::markdown;
//!
//! let doc = markdown("# Release Notes\n\nSee [lumina-rs.org](https://lumina-rs.org).")
//!     .on_link(|url| println!("Open: {url}"))
//!     .build();
//! ```

mod parser;
mod render;

use std::cell::Cell;
use std::rc::Rc;

use lumina::View;

use crate::theme::{MarkdownTheme, Theme, ThemeContext};

use self::parser::parse_markdown;
use self::render::{
    CopyCallback, LinkCallback, MarkdownThemeData, RenderContext, TaskToggleCallback,
    render_document,
};

/// Builder for a rendered Markdown document widget.
///
/// Created via [`markdown()`]. Configure with builder methods, then call
/// [`.build()`](Self::build) (or convert via `Into<View>`) to produce a
/// [`View`].
pub struct Markdown {
    source: String,
    on_link: Option<LinkCallback>,
    on_copy: Option<CopyCallback>,
    on_task_toggle: Option<TaskToggleCallback>,
    on_selection_change: Option<Rc<dyn Fn(Option<&str>)>>,
    show_copy_button: bool,
    selectable: bool,
    key_prefix: Option<String>,
    theme_data: Option<MarkdownThemeData>,
    markdown_theme: Option<MarkdownTheme>,
}

impl Markdown {
    fn new(source: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            on_link: None,
            on_copy: None,
            on_task_toggle: None,
            on_selection_change: None,
            show_copy_button: true,
            selectable: false,
            key_prefix: None,
            theme_data: None,
            markdown_theme: None,
        }
    }

    /// Registers a callback invoked with the destination URL whenever a user
    /// clicks or keyboard-activates a Markdown link.
    pub fn on_link(mut self, callback: impl Fn(&str) + 'static) -> Self {
        self.on_link = Some(Rc::new(callback));
        self
    }

    /// Registers a callback invoked with the raw code contents whenever a user
    /// activates a code block's Copy button (in addition to writing to the
    /// system clipboard when the `clipboard` feature is enabled).
    pub fn on_copy(mut self, callback: impl Fn(&str) + 'static) -> Self {
        self.on_copy = Some(Rc::new(callback));
        self
    }

    /// Registers a callback invoked with `(task_index, new_checked)` when a
    /// user toggles a GFM task list item's checkbox.
    ///
    /// When omitted, task list checkboxes render as read-only indicators.
    pub fn on_task_toggle(mut self, callback: impl Fn(usize, bool) + 'static) -> Self {
        self.on_task_toggle = Some(Rc::new(callback));
        self
    }

    /// Controls whether code blocks render a Copy button in their header bar.
    /// Defaults to `true`.
    pub fn copy_button(mut self, show: bool) -> Self {
        self.show_copy_button = show;
        self
    }

    /// Makes text blocks throughout the rendered Markdown document (headings,
    /// paragraphs, blockquotes, lists, code blocks, and table cells)
    /// selectable and copyable via mouse drag, double/triple-click, and
    /// `Cmd/Ctrl+A` / `Cmd/Ctrl+C`.
    ///
    /// Inline links continue to show a pointer cursor on hover and activate
    /// [`on_link`](Self::on_link) on clean clicks without dragging, while
    /// dragging across text (including over links) selects text instead of
    /// opening the link.
    pub fn selectable(mut self, selectable: bool) -> Self {
        self.selectable = selectable;
        self
    }

    /// Registers a callback invoked whenever the selected text in any
    /// selectable block changes (`Some(slice)` when non-empty, `None` when
    /// cleared).
    pub fn on_selection_change(mut self, callback: impl Fn(Option<&str>) + 'static) -> Self {
        self.on_selection_change = Some(Rc::new(callback));
        self
    }

    /// Assigns an explicit key prefix for the root container and interactive
    /// child views (link-bearing text runs and code-block copy buttons).
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key_prefix = Some(key.into());
        self
    }

    /// Applies an explicit [`Theme`] instead of reading the ambient
    /// [`ThemeContext`].
    pub fn theme(mut self, theme: &dyn Theme) -> Self {
        self.theme_data = Some(MarkdownThemeData::from_theme(
            theme,
            self.markdown_theme.clone(),
        ));
        self
    }

    /// Overrides the [`MarkdownTheme`] tokens for this widget without replacing
    /// the surrounding [`Theme`].
    pub fn markdown_theme(mut self, markdown_theme: MarkdownTheme) -> Self {
        self.markdown_theme = Some(markdown_theme);
        self
    }

    /// Parses the Markdown source and builds the composed [`View`] tree.
    pub fn build(self) -> View {
        let theme_data = match self.theme_data {
            Some(td) => td,
            None => {
                MarkdownThemeData::from_theme(&*ThemeContext::current_theme(), self.markdown_theme)
            }
        };

        let doc = parse_markdown(&self.source);
        let ctx = RenderContext {
            theme: theme_data,
            on_link: self.on_link,
            on_copy: self.on_copy,
            on_task_toggle: self.on_task_toggle,
            on_selection_change: self.on_selection_change,
            show_copy_button: self.show_copy_button,
            selectable: self.selectable,
            key_prefix: self.key_prefix,
            next_local_id: Cell::new(0),
        };
        render_document(&doc, &ctx)
    }
}

impl From<Markdown> for View {
    fn from(md: Markdown) -> Self {
        md.build()
    }
}

/// Creates a Markdown document widget from CommonMark / GFM source text.
///
/// Requires the `markdown` Cargo feature.
pub fn markdown(source: impl Into<String>) -> Markdown {
    Markdown::new(source)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    use lumina::layout::TextMeasurer;
    use lumina::{
        FontStyle, FontWeight, InteractionContext, Key, KeyEvent, Modifiers, Role, TextHitCache,
        View, ViewTree,
    };

    struct MockMeasurer;
    impl TextMeasurer for MockMeasurer {
        fn measure_text(
            &mut self,
            text: &str,
            font_size: f32,
            line_height: f32,
            _max_width: Option<f32>,
            _font_weight: Option<u16>,
            _font_family: Option<&str>,
        ) -> (f32, f32) {
            (text.len() as f32 * font_size * 0.6, line_height.max(16.0))
        }
    }

    use super::parser::{Block, CalloutKind, TableAlignment, parse_markdown};
    use super::render::hit_test_link_in_cache;
    use super::*;
    use crate::theme::{MarkdownTheme, ObsidianTheme, TextTier, with_dark_theme};
    use crate::widgets::pointer_test_support::{click_center, press, release};

    fn collect_views<'a>(view: &'a View, out: &mut Vec<&'a View>) {
        out.push(view);
        for child in view.child_views() {
            collect_views(child, out);
        }
    }

    #[test]
    fn parse_headings_paragraphs_and_inline_styles() {
        let src = "# Title\n\n## Sub\n\nPlain **bold** *italic* ***both*** ~~strike~~ `code` and [link](https://example.com \"Docs\").";
        let doc = parse_markdown(src);
        assert_eq!(doc.blocks.len(), 3);

        match &doc.blocks[0] {
            Block::Heading { level, content } => {
                assert_eq!(*level, 1);
                assert_eq!(content.plain_text, "Title");
            }
            other => panic!("expected H1, got {other:?}"),
        }

        match &doc.blocks[2] {
            Block::Paragraph(run) => {
                assert_eq!(
                    run.plain_text,
                    "Plain bold italic both strike code and link."
                );
                assert_eq!(run.links.len(), 1);
                assert_eq!(run.links[0].url, "https://example.com");
                assert_eq!(run.links[0].title, "Docs");
                assert_eq!(&run.plain_text[run.links[0].range.clone()], "link");
                assert!(
                    run.segments
                        .iter()
                        .any(|s| s.text == "bold" && s.bold && !s.italic)
                );
                assert!(
                    run.segments
                        .iter()
                        .any(|s| s.text == "italic" && !s.bold && s.italic)
                );
                assert!(
                    run.segments
                        .iter()
                        .any(|s| s.text == "both" && s.bold && s.italic)
                );
                assert!(
                    run.segments
                        .iter()
                        .any(|s| s.text == "strike" && s.strikethrough)
                );
                assert!(run.segments.iter().any(|s| s.text == "code" && s.code));
            }
            other => panic!("expected paragraph, got {other:?}"),
        }
    }

    #[test]
    fn parse_lists_nested_and_tasks() {
        let src = "- [x] Done\n- [ ] Todo\n  1. First\n  2. Second\n";
        let doc = parse_markdown(src);
        assert_eq!(doc.blocks.len(), 1);
        match &doc.blocks[0] {
            Block::List { start, items } => {
                assert_eq!(*start, None);
                assert_eq!(items.len(), 2);
                assert_eq!(items[0].task, Some((0, true)));
                assert_eq!(items[1].task, Some((1, false)));
                assert_eq!(items[1].blocks.len(), 2);
                match &items[1].blocks[1] {
                    Block::List {
                        start: inner_start,
                        items: inner_items,
                    } => {
                        assert_eq!(*inner_start, Some(1));
                        assert_eq!(inner_items.len(), 2);
                    }
                    other => panic!("expected nested ordered list, got {other:?}"),
                }
            }
            other => panic!("expected list, got {other:?}"),
        }
    }

    #[test]
    fn parse_blockquote_and_gfm_callout() {
        let src = "> Classic quote\n\n> [!WARNING]\n> Watch out\n";
        let doc = parse_markdown(src);
        assert_eq!(doc.blocks.len(), 2);
        match &doc.blocks[0] {
            Block::Quote { kind, blocks } => {
                assert_eq!(*kind, None);
                assert_eq!(blocks.len(), 1);
            }
            other => panic!("expected blockquote, got {other:?}"),
        }
        match &doc.blocks[1] {
            Block::Quote { kind, blocks } => {
                assert_eq!(*kind, Some(CalloutKind::Warning));
                assert_eq!(blocks.len(), 1);
            }
            other => panic!("expected warning callout, got {other:?}"),
        }
    }

    #[test]
    fn parse_fenced_code_trims_single_trailing_newline() {
        let src = "```rust\nfn main() {\n    println!(\"hi\");\n}\n```\n";
        let doc = parse_markdown(src);
        assert_eq!(doc.blocks.len(), 1);
        match &doc.blocks[0] {
            Block::Code { language, code } => {
                assert_eq!(language.as_deref(), Some("rust"));
                assert_eq!(code, "fn main() {\n    println!(\"hi\");\n}");
            }
            other => panic!("expected code block, got {other:?}"),
        }
    }

    #[test]
    fn parse_gfm_table_alignments_and_inline_cells() {
        let src = "| Feature | Status | Score |\n| :--- | :---: | ---: |\n| **Parser** | `ready` | [100%](https://lumina-rs.org) |\n";
        let doc = parse_markdown(src);
        assert_eq!(doc.blocks.len(), 1);
        match &doc.blocks[0] {
            Block::Table(table) => {
                assert_eq!(
                    table.alignments,
                    vec![
                        TableAlignment::Left,
                        TableAlignment::Center,
                        TableAlignment::Right
                    ]
                );
                assert_eq!(table.header.len(), 3);
                assert_eq!(table.rows.len(), 1);
                assert_eq!(table.rows[0][0].plain_text, "Parser");
                assert_eq!(table.rows[0][1].plain_text, "ready");
                assert_eq!(table.rows[0][2].links.len(), 1);
                assert_eq!(table.rows[0][2].links[0].url, "https://lumina-rs.org");
            }
            other => panic!("expected table, got {other:?}"),
        }
    }

    #[test]
    fn heading_tiers_map_to_type_ramp() {
        let theme = crate::theme::FrostedTheme::new();
        let md_theme = theme.markdown();
        let view = markdown("# H1\n\n## H2\n\n### H3\n\n#### H4\n\n##### H5\n\n###### H6")
            .theme(&theme)
            .build();

        let mut all = Vec::new();
        collect_views(&view, &mut all);
        for level in 1u8..=6 {
            let heading = all
                .iter()
                .find(|v| v.a11y().role == Role::Heading { level })
                .unwrap_or_else(|| panic!("missing heading level {level}"));
            let tc = heading.text_content().expect("heading text content");
            let expected = theme.text_style(md_theme.heading_tiers[usize::from(level - 1)]);
            assert_eq!(
                tc.font_size,
                expected.size,
                "H{level} size should match theme tier {:?}",
                md_theme.heading_tiers[usize::from(level - 1)]
            );
        }
    }

    #[test]
    fn inline_rich_text_emits_spans_for_bold_italic_strike_code_and_link() {
        let view = markdown("**b** *i* ~~s~~ `c` [l](https://example.com)").build();
        let mut all = Vec::new();
        collect_views(&view, &mut all);
        let para = all
            .iter()
            .find(|v| v.text_content().is_some_and(|t| t.text == "b i s c l"))
            .expect("paragraph view");
        let tc = para.text_content().expect("text content");
        assert!(
            tc.spans
                .iter()
                .any(|s| s.style.weight == Some(FontWeight::Bold))
        );
        assert!(
            tc.spans
                .iter()
                .any(|s| s.style.style == Some(FontStyle::Italic))
        );
        assert!(tc.spans.iter().any(|s| s.style.strikethrough));
        assert!(tc.spans.iter().any(|s| s.style.background.is_some()));
        assert!(tc.spans.iter().any(|s| s.style.underline));
    }

    #[test]
    fn hit_test_link_in_cache_exact_and_no_trailing_false_positive() {
        let doc = parse_markdown("See [Rust](https://rust-lang.org) now");
        let Block::Paragraph(run) = &doc.blocks[0] else {
            panic!("expected paragraph");
        };
        // Monospace 10px/char for "See Rust now" (12 chars)
        let boundaries: Vec<(f32, usize)> = (0..=run.plain_text.len())
            .map(|i| (i as f32 * 10.0, i))
            .collect();
        let mut cache = TextHitCache::default();
        cache.text_origin = [20.0, 50.0];
        cache.rows = vec![boundaries];
        cache.row_bounds = vec![(0.0, 20.0)];
        cache.line_height = 20.0;

        // "See " = 0..4 (x = 20..60) -> prose
        assert_eq!(hit_test_link_in_cache(&cache, &run.links, 35.0, 60.0), None);
        // "Rust" = 4..8 (x = 60..100) -> link 0
        assert_eq!(
            hit_test_link_in_cache(&cache, &run.links, 75.0, 60.0),
            Some(0)
        );
        // " now" = 8..12 (x = 100..140) -> prose
        assert_eq!(
            hit_test_link_in_cache(&cache, &run.links, 115.0, 60.0),
            None
        );
        // Trailing whitespace x = 250 -> None (no clamping false positive)
        assert_eq!(
            hit_test_link_in_cache(&cache, &run.links, 250.0, 60.0),
            None
        );
        // Below row y = 85 -> None
        assert_eq!(hit_test_link_in_cache(&cache, &run.links, 75.0, 85.0), None);
    }

    #[test]
    fn pointer_click_and_keyboard_activate_links_through_view_tree() {
        let clicked: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
        let clicked_cb = Rc::clone(&clicked);

        let view = markdown("Visit [One](https://one.test) and [Two](https://two.test)")
            .key("doc")
            .on_link(move |url| clicked_cb.borrow_mut().push(url.to_string()))
            .build();

        let mut tree = ViewTree::new(view).expect("view tree");
        tree.compute_layout_with_text(400.0, 200.0, &mut MockMeasurer)
            .expect("layout");

        let text_key = "doc::link-text-0";
        let (_text_id, b) = tree.view_by_key(text_key).expect("link text view");

        // Synthetic 10px/char geometry for "Visit One and Two" (17 bytes):
        // "One" = 6..9, "Two" = 14..17
        let boundaries: Vec<(f32, usize)> = (0..=17).map(|i| (i as f32 * 10.0, i)).collect();
        let mut cache = TextHitCache::default();
        cache.text_origin = [b.x, b.y];
        cache.rows = vec![boundaries];
        cache.row_bounds = vec![(0.0, b.height.max(20.0))];
        cache.line_height = b.height.max(20.0);
        crate::set_text_hit_cache(HashMap::from([(text_key.to_string(), cache)]));

        // Click on "One" (byte 7 -> rel_x = 75)
        let click_at = |tree: &mut ViewTree, x: f32, y: f32| {
            let mut ctx = press(tree, x, y);
            release(tree, &mut ctx, x, y);
        };

        let y = b.y + 5.0;
        // Plain prose ("Visit ") must not fire callback
        click_at(&mut tree, b.x + 15.0, y);
        assert!(clicked.borrow().is_empty());

        // First link ("One")
        click_at(&mut tree, b.x + 75.0, y);
        assert_eq!(clicked.borrow().as_slice(), &["https://one.test"]);

        // Second link ("Two")
        click_at(&mut tree, b.x + 155.0, y);
        assert_eq!(
            clicked.borrow().as_slice(),
            &["https://one.test", "https://two.test"]
        );

        // Keyboard focus + Right arrow + Enter activates second link
        let mut ctx = InteractionContext::new();
        ctx.set_focused(Some(text_key.to_string()));
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Right, Modifiers::default()));
        tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Enter, Modifiers::default()));
        assert_eq!(
            clicked.borrow().as_slice(),
            &["https://one.test", "https://two.test", "https://two.test"]
        );

        crate::set_text_hit_cache(HashMap::new());
    }

    #[test]
    fn code_block_copy_button_invokes_on_copy_via_view_tree() {
        let copied: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
        let copied_cb = Rc::clone(&copied);

        let view = markdown("```rust\nlet x = 42;\n```")
            .key("code-doc")
            .on_copy(move |code| copied_cb.borrow_mut().push(code.to_string()))
            .build();

        let mut tree = ViewTree::new(view).expect("view tree");
        tree.compute_layout_with_text(400.0, 200.0, &mut MockMeasurer)
            .expect("layout");

        let mut all = Vec::new();
        collect_views(tree.root(), &mut all);
        let copy_btn_id = all
            .iter()
            .find(|v| {
                v.a11y().role == Role::Button && v.a11y().label.as_deref() == Some("Copy code")
            })
            .map(|v| v.id())
            .expect("copy button view");

        click_center(&mut tree, copy_btn_id);

        assert_eq!(copied.borrow().as_slice(), &["let x = 42;"]);
    }

    #[test]
    fn task_list_toggle_invokes_callback() {
        let toggled: Rc<RefCell<Vec<(usize, bool)>>> = Rc::new(RefCell::new(Vec::new()));
        let toggled_cb = Rc::clone(&toggled);

        let view = markdown("- [ ] Alpha\n- [x] Beta")
            .on_task_toggle(move |idx, checked| toggled_cb.borrow_mut().push((idx, checked)))
            .build();

        let mut tree = ViewTree::new(view).expect("view tree");
        tree.compute_layout_with_text(400.0, 200.0, &mut MockMeasurer)
            .expect("layout");

        let mut all = Vec::new();
        collect_views(tree.root(), &mut all);
        let checkboxes: Vec<_> = all
            .iter()
            .filter(|v| v.a11y().role == Role::Checkbox)
            .map(|v| v.id())
            .collect();
        assert_eq!(checkboxes.len(), 2);

        for id in checkboxes {
            click_center(&mut tree, id);
        }

        assert_eq!(toggled.borrow().as_slice(), &[(0, true), (1, false)]);
    }

    #[test]
    fn custom_markdown_theme_and_dark_theme_work() {
        let mut custom = MarkdownTheme::default();
        custom.heading_tiers[0] = TextTier::Display;
        custom.heading_divider_max_level = 0;

        let dark = ObsidianTheme::new();
        let view = with_dark_theme(|| {
            markdown("# Display Title\n\n---\n\n> Quoted")
                .markdown_theme(custom)
                .theme(&dark)
                .build()
        });

        let mut all = Vec::new();
        collect_views(&view, &mut all);
        let h1 = all
            .iter()
            .find(|v| v.a11y().role == Role::Heading { level: 1 })
            .expect("H1");
        let tc = h1.text_content().expect("H1 text");
        assert_eq!(tc.font_size, dark.text_style(TextTier::Display).size);
    }

    #[test]
    fn headless_layout_separators_and_table_non_collapsed() {
        let src = "# Heading\n\n---\n\n| A | B |\n|---|---|\n| 1 | 2 |\n";
        let view = markdown(src).build();
        let mut tree = ViewTree::new(view).expect("view tree");
        tree.compute_layout_with_text(500.0, 600.0, &mut MockMeasurer)
            .expect("layout");

        let mut all = Vec::new();
        collect_views(tree.root(), &mut all);
        // Verify horizontal rule is non-collapsed (`height >= 1.0`).
        let rule_bounds: Vec<_> = all
            .iter()
            .filter(|v| v.a11y().hidden && v.text_content().is_none() && v.child_views().is_empty())
            .filter_map(|v| tree.get_bounds(v.id()))
            .filter(|b| b.width > 400.0)
            .collect();
        assert_eq!(
            rule_bounds.len(),
            1,
            "expected one full-width horizontal rule"
        );
        assert!(
            rule_bounds[0].height >= 1.0,
            "horizontal rule must not collapse: {:?}",
            rule_bounds[0]
        );

        let table_id = all
            .iter()
            .find(|v| v.a11y().role == Role::Table)
            .map(|v| v.id())
            .expect("table");
        let tb = tree.get_bounds(table_id).expect("table bounds");
        assert!(tb.width > 400.0 && tb.height > 40.0, "table bounds: {tb:?}");

        let header_cells: Vec<_> = all
            .iter()
            .filter(|v| v.a11y().role == Role::ColumnHeader)
            .map(|v| tree.get_bounds(v.id()).expect("header bounds"))
            .collect();
        assert_eq!(header_cells.len(), 2);
        assert!(
            (header_cells[0].y - header_cells[1].y).abs() < 0.5,
            "header cells must align horizontally: {header_cells:?}"
        );
        assert!(
            header_cells[1].x >= header_cells[0].x + header_cells[0].width - 1.0,
            "header cells must not overlap: {header_cells:?}"
        );
    }

    #[test]
    fn selectable_markdown_drag_vs_link_click_cursor_and_code_block() {
        use lumina::{CursorStyle, PointerEvent, PointerEventKind};

        crate::component::clear_for_test();
        let clicked: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
        let clicked_cb = Rc::clone(&clicked);
        let selected_log: Rc<RefCell<Vec<Option<String>>>> = Rc::new(RefCell::new(Vec::new()));
        let selected_cb = Rc::clone(&selected_log);

        let src = "# Heading One\n\nVisit [One](https://one.test) and plain prose.\n\n```rust\nlet x = 7;\n```";
        let view = markdown(src)
            .key("md-sel")
            .selectable(true)
            .on_link(move |url| clicked_cb.borrow_mut().push(url.to_string()))
            .on_selection_change(move |s| selected_cb.borrow_mut().push(s.map(str::to_owned)))
            .build();

        let mut tree = ViewTree::new(view).expect("view tree");
        crate::sync_components(&tree);
        tree.compute_layout_with_text(500.0, 400.0, &mut MockMeasurer)
            .expect("layout");

        let link_key = "md-sel::link-text-1";
        let (_, lb) = tree.view_by_key(link_key).expect("link paragraph");
        // "Visit One and plain prose." (26 bytes): "One" = 6..9
        let plain = "Visit One and plain prose.";
        let boundaries: Vec<(f32, usize)> =
            (0..=plain.len()).map(|i| (i as f32 * 10.0, i)).collect();
        let mut link_cache = TextHitCache::default();
        link_cache.text_origin = [lb.x, lb.y];
        link_cache.rows = vec![boundaries];
        link_cache.row_bounds = vec![(0.0, 20.0)];
        link_cache.line_height = 20.0;

        let code_key = "md-sel::code-text-3";
        let (code_id, cb) = tree.view_by_key(code_key).expect("code block text");
        let code_str = "let x = 7;";
        let code_bounds: Vec<(f32, usize)> =
            (0..=code_str.len()).map(|i| (i as f32 * 10.0, i)).collect();
        let mut code_cache = TextHitCache::default();
        code_cache.text_origin = [cb.x, cb.y];
        code_cache.rows = vec![code_bounds];
        code_cache.row_bounds = vec![(0.0, 20.0)];
        code_cache.line_height = 20.0;

        crate::set_text_hit_cache(HashMap::from([
            (link_key.to_string(), link_cache),
            (code_key.to_string(), code_cache),
        ]));

        let mut ctx = InteractionContext::new();
        let y = lb.y + 8.0;

        // Hover over prose -> Text cursor.
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(lb.x + 15.0, y),
            PointerEventKind::Move,
        );
        assert_eq!(tree.hovered_cursor(&ctx), CursorStyle::Text);

        // Hover over link span "One" -> switches to Pointer cursor after patch.
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(lb.x + 75.0, y),
            PointerEventKind::Move,
        );
        crate::process_partial_updates(&mut tree, |_, _| {});
        tree.compute_layout_with_text(500.0, 400.0, &mut MockMeasurer)
            .expect("relayout");
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(lb.x + 75.0, y),
            PointerEventKind::Move,
        );
        assert_eq!(tree.hovered_cursor(&ctx), CursorStyle::Pointer);

        // Clean single click on "One" activates on_link.
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(lb.x + 75.0, y),
            PointerEventKind::Down,
        );
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(lb.x + 75.0, y),
            PointerEventKind::Up,
        );
        assert_eq!(clicked.borrow().as_slice(), &["https://one.test"]);

        // Dragging from "One" into " and plain" selects text and does NOT re-trigger on_link.
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(lb.x + 60.0, y),
            PointerEventKind::Down,
        );
        let mut drag_move = PointerEvent::new(lb.x + 190.0, y);
        drag_move.buttons_down = 1;
        tree.handle_pointer_event(&mut ctx, drag_move, PointerEventKind::Move);
        tree.handle_pointer_event(
            &mut ctx,
            PointerEvent::new(lb.x + 190.0, y),
            PointerEventKind::Up,
        );
        assert_eq!(
            clicked.borrow().len(),
            1,
            "dragging over a link must select text instead of firing on_link"
        );
        assert_eq!(
            selected_log.borrow().last().and_then(|s| s.as_deref()),
            Some("One and plain")
        );

        let primary = if cfg!(target_os = "macos") {
            Modifiers {
                meta: true,
                ..Modifiers::default()
            }
        } else {
            Modifiers {
                ctrl: true,
                ..Modifiers::default()
            }
        };
        assert!(tree.handle_key_event(&mut ctx, KeyEvent::down(Key::C, primary)));
        assert_eq!(
            crate::widgets::touch_selection::read_clipboard().as_deref(),
            Some("One and plain")
        );
        assert!(tree.focused_ime(&ctx).is_none());

        // Code block text is also selectable with Role::StaticText.
        let code_view = tree.view_at(code_id).expect("code view");
        assert_eq!(code_view.a11y().role, Role::StaticText);
        ctx.set_focused(Some(code_key.to_string()));
        assert!(tree.handle_key_event(&mut ctx, KeyEvent::down(Key::A, primary)));
        assert!(tree.handle_key_event(&mut ctx, KeyEvent::down(Key::C, primary)));
        assert_eq!(
            crate::widgets::touch_selection::read_clipboard().as_deref(),
            Some("let x = 7;")
        );

        // Heading preserves Role::Heading { level: 1 } even when selectable.
        let mut all = Vec::new();
        collect_views(tree.root(), &mut all);
        assert!(
            all.iter()
                .any(|v| v.a11y().role == Role::Heading { level: 1 }
                    && v.a11y().label.as_deref() == Some("Heading One")),
            "selectable Markdown heading must keep Role::Heading"
        );

        crate::set_text_hit_cache(HashMap::new());
    }
}
