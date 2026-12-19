//! Pure-Rust CommonMark + GFM parser backed by `pulldown-cmark`.
//!
//! Translates the pull-event stream into a normalized block/inline AST so the
//! view renderer can handle arbitrary nesting (lists inside lists, blockquotes
//! inside list items, inline formatting and links inside headings and table
//! cells) cleanly without mutable parser state interleaved with view building.

use std::ops::Range;

use pulldown_cmark::{
    Alignment as CmarkAlignment, BlockQuoteKind, CodeBlockKind, Event, HeadingLevel, Options,
    Parser, Tag, TagEnd,
};

/// Parsed Markdown document.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Document {
    pub blocks: Vec<Block>,
}

/// A block-level Markdown element.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Block {
    Heading {
        /// Heading level 1..=6.
        level: u8,
        content: InlineRun,
    },
    Paragraph(InlineRun),
    Quote {
        kind: Option<CalloutKind>,
        blocks: Vec<Block>,
    },
    Code {
        language: Option<String>,
        /// Raw code with at most one trailing CommonMark newline trimmed.
        code: String,
    },
    List {
        /// `Some(start)` for ordered lists, `None` for unordered lists.
        start: Option<u64>,
        items: Vec<ListItem>,
    },
    Rule,
    Table(TableBlock),
}

/// GitHub-style alert callout kind parsed from `> [!NOTE]` etc.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CalloutKind {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

impl CalloutKind {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Note => "Note",
            Self::Tip => "Tip",
            Self::Important => "Important",
            Self::Warning => "Warning",
            Self::Caution => "Caution",
        }
    }
}

/// A single item inside an ordered, unordered, or task list.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ListItem {
    /// Task list checkbox state `(task_index, checked)`, when present.
    pub task: Option<(usize, bool)>,
    pub blocks: Vec<Block>,
}

/// Column alignment in a GFM table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TableAlignment {
    None,
    Left,
    Center,
    Right,
}

/// Parsed GFM table.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TableBlock {
    pub alignments: Vec<TableAlignment>,
    pub header: Vec<InlineRun>,
    pub rows: Vec<Vec<InlineRun>>,
}

/// One styled run of inline text inside a paragraph, heading, or table cell.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct InlineSegment {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strikethrough: bool,
    pub code: bool,
    pub link_index: Option<usize>,
}

/// Hyperlink target anchored to a UTF-8 byte range in [`InlineRun::plain_text`].
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LinkTarget {
    pub url: String,
    pub title: String,
    pub range: Range<usize>,
}

/// Concatenated inline content with styled segments and exact byte-range links.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct InlineRun {
    pub segments: Vec<InlineSegment>,
    pub links: Vec<LinkTarget>,
    pub plain_text: String,
}

impl InlineRun {
    pub(crate) fn is_empty(&self) -> bool {
        self.plain_text.is_empty()
    }

    fn push_text(&mut self, text: &str, style: InlineStyle) {
        if text.is_empty() {
            return;
        }
        self.plain_text.push_str(text);
        if let Some(last) = self.segments.last_mut()
            && last.bold == style.bold
            && last.italic == style.italic
            && last.strikethrough == style.strikethrough
            && last.code == style.code
            && last.link_index == style.link_index
        {
            last.text.push_str(text);
            return;
        }
        self.segments.push(InlineSegment {
            text: text.to_string(),
            bold: style.bold,
            italic: style.italic,
            strikethrough: style.strikethrough,
            code: style.code,
            link_index: style.link_index,
        });
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct InlineStyle {
    bold: bool,
    italic: bool,
    strikethrough: bool,
    code: bool,
    link_index: Option<usize>,
}

struct ActiveLink {
    index: usize,
    start_byte: usize,
    url: String,
    title: String,
}

enum ContainerFrame {
    Document(Vec<Block>),
    BlockQuote {
        kind: Option<CalloutKind>,
        blocks: Vec<Block>,
    },
    List {
        start: Option<u64>,
        items: Vec<ListItem>,
    },
    Item {
        task: Option<(usize, bool)>,
        blocks: Vec<Block>,
        pending_inline: InlineRun,
    },
    Paragraph(InlineRun),
    Heading {
        level: u8,
        content: InlineRun,
    },
    CodeBlock {
        language: Option<String>,
        code: String,
    },
    Table {
        alignments: Vec<TableAlignment>,
        header: Vec<InlineRun>,
        rows: Vec<Vec<InlineRun>>,
        current_row: Vec<InlineRun>,
        in_head: bool,
    },
    TableCell(InlineRun),
}

struct InlineContext {
    bold_depth: u32,
    italic_depth: u32,
    strike_depth: u32,
    links: Vec<ActiveLink>,
    next_link_index: usize,
}

impl InlineContext {
    fn new() -> Self {
        Self {
            bold_depth: 0,
            italic_depth: 0,
            strike_depth: 0,
            links: Vec::new(),
            next_link_index: 0,
        }
    }

    fn reset(&mut self) {
        self.bold_depth = 0;
        self.italic_depth = 0;
        self.strike_depth = 0;
        self.links.clear();
        self.next_link_index = 0;
    }

    fn current_style(&self, code: bool) -> InlineStyle {
        InlineStyle {
            bold: self.bold_depth > 0,
            italic: self.italic_depth > 0,
            strikethrough: self.strike_depth > 0,
            code,
            link_index: self.links.last().map(|l| l.index),
        }
    }
}

/// Parses CommonMark + GFM Markdown into a structured [`Document`].
pub(crate) fn parse_markdown(source: &str) -> Document {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_GFM;

    let parser = Parser::new_ext(source, options);
    let mut stack: Vec<ContainerFrame> = vec![ContainerFrame::Document(Vec::new())];
    let mut inline = InlineContext::new();
    let mut next_task_index: usize = 0;

    for event in parser {
        match event {
            Event::Start(tag) => match tag {
                Tag::Paragraph => {
                    flush_item_inline(&mut stack, &mut inline);
                    inline.reset();
                    stack.push(ContainerFrame::Paragraph(InlineRun::default()));
                }
                Tag::Heading { level, .. } => {
                    flush_item_inline(&mut stack, &mut inline);
                    inline.reset();
                    stack.push(ContainerFrame::Heading {
                        level: heading_level_u8(level),
                        content: InlineRun::default(),
                    });
                }
                Tag::BlockQuote(kind) => {
                    flush_item_inline(&mut stack, &mut inline);
                    stack.push(ContainerFrame::BlockQuote {
                        kind: kind.map(map_callout_kind),
                        blocks: Vec::new(),
                    });
                }
                Tag::CodeBlock(kind) => {
                    flush_item_inline(&mut stack, &mut inline);
                    let language = match kind {
                        CodeBlockKind::Fenced(info) => info
                            .split_whitespace()
                            .next()
                            .filter(|s| !s.is_empty())
                            .map(str::to_string),
                        CodeBlockKind::Indented => None,
                    };
                    stack.push(ContainerFrame::CodeBlock {
                        language,
                        code: String::new(),
                    });
                }
                Tag::List(start) => {
                    flush_item_inline(&mut stack, &mut inline);
                    stack.push(ContainerFrame::List {
                        start,
                        items: Vec::new(),
                    });
                }
                Tag::Item => {
                    inline.reset();
                    stack.push(ContainerFrame::Item {
                        task: None,
                        blocks: Vec::new(),
                        pending_inline: InlineRun::default(),
                    });
                }
                Tag::Table(alignments) => {
                    flush_item_inline(&mut stack, &mut inline);
                    stack.push(ContainerFrame::Table {
                        alignments: alignments.into_iter().map(map_alignment).collect(),
                        header: Vec::new(),
                        rows: Vec::new(),
                        current_row: Vec::new(),
                        in_head: false,
                    });
                }
                Tag::TableHead => {
                    if let Some(ContainerFrame::Table { in_head, .. }) = stack.last_mut() {
                        *in_head = true;
                    }
                }
                Tag::TableRow => {
                    if let Some(ContainerFrame::Table {
                        in_head,
                        current_row,
                        ..
                    }) = stack.last_mut()
                    {
                        *in_head = false;
                        current_row.clear();
                    }
                }
                Tag::TableCell => {
                    inline.reset();
                    stack.push(ContainerFrame::TableCell(InlineRun::default()));
                }
                Tag::Strong => inline.bold_depth = inline.bold_depth.saturating_add(1),
                Tag::Emphasis => inline.italic_depth = inline.italic_depth.saturating_add(1),
                Tag::Strikethrough => inline.strike_depth = inline.strike_depth.saturating_add(1),
                Tag::Link {
                    dest_url, title, ..
                } => {
                    let start_byte = active_inline_run(&mut stack)
                        .map(|r| r.plain_text.len())
                        .unwrap_or(0);
                    let index = inline.next_link_index;
                    inline.next_link_index += 1;
                    inline.links.push(ActiveLink {
                        index,
                        start_byte,
                        url: dest_url.into_string(),
                        title: title.into_string(),
                    });
                }
                // Images emit their alt text as inner Text events; letting them
                // pass through preserves readable alt text without network loads.
                Tag::Image { .. }
                | Tag::HtmlBlock
                | Tag::FootnoteDefinition(_)
                | Tag::DefinitionList
                | Tag::DefinitionListTitle
                | Tag::DefinitionListDefinition
                | Tag::Superscript
                | Tag::Subscript
                | Tag::MetadataBlock(_) => {}
            },
            Event::End(tag_end) => match tag_end {
                TagEnd::Paragraph => {
                    if let Some(ContainerFrame::Paragraph(run)) = stack.pop() {
                        inline.reset();
                        if !run.is_empty() {
                            push_block(&mut stack, Block::Paragraph(run));
                        }
                    }
                }
                TagEnd::Heading(_) => {
                    if let Some(ContainerFrame::Heading { level, content }) = stack.pop() {
                        inline.reset();
                        push_block(&mut stack, Block::Heading { level, content });
                    }
                }
                TagEnd::BlockQuote(_) => {
                    if let Some(ContainerFrame::BlockQuote { kind, blocks }) = stack.pop() {
                        push_block(&mut stack, Block::Quote { kind, blocks });
                    }
                }
                TagEnd::CodeBlock => {
                    if let Some(ContainerFrame::CodeBlock { language, mut code }) = stack.pop() {
                        // CommonMark fenced blocks terminate with a trailing newline;
                        // trim a single line ending so the block renders without an
                        // empty trailing line while preserving internal blank lines.
                        if code.ends_with('\n') {
                            code.pop();
                            if code.ends_with('\r') {
                                code.pop();
                            }
                        }
                        push_block(&mut stack, Block::Code { language, code });
                    }
                }
                TagEnd::List(_) => {
                    if let Some(ContainerFrame::List { start, items }) = stack.pop() {
                        push_block(&mut stack, Block::List { start, items });
                    }
                }
                TagEnd::Item => {
                    if let Some(ContainerFrame::Item {
                        task,
                        mut blocks,
                        pending_inline,
                    }) = stack.pop()
                    {
                        inline.reset();
                        if !pending_inline.is_empty() {
                            blocks.push(Block::Paragraph(pending_inline));
                        }
                        if let Some(ContainerFrame::List { items, .. }) = stack.last_mut() {
                            items.push(ListItem { task, blocks });
                        }
                    }
                }
                TagEnd::TableCell => {
                    if let Some(ContainerFrame::TableCell(cell)) = stack.pop() {
                        inline.reset();
                        if let Some(ContainerFrame::Table {
                            header,
                            current_row,
                            in_head,
                            ..
                        }) = stack.last_mut()
                        {
                            if *in_head {
                                header.push(cell);
                            } else {
                                current_row.push(cell);
                            }
                        }
                    }
                }
                TagEnd::TableHead => {
                    if let Some(ContainerFrame::Table { in_head, .. }) = stack.last_mut() {
                        *in_head = false;
                    }
                }
                TagEnd::TableRow => {
                    if let Some(ContainerFrame::Table {
                        rows, current_row, ..
                    }) = stack.last_mut()
                    {
                        rows.push(std::mem::take(current_row));
                    }
                }
                TagEnd::Table => {
                    if let Some(ContainerFrame::Table {
                        alignments,
                        header,
                        rows,
                        ..
                    }) = stack.pop()
                    {
                        push_block(
                            &mut stack,
                            Block::Table(TableBlock {
                                alignments,
                                header,
                                rows,
                            }),
                        );
                    }
                }
                TagEnd::Strong => inline.bold_depth = inline.bold_depth.saturating_sub(1),
                TagEnd::Emphasis => inline.italic_depth = inline.italic_depth.saturating_sub(1),
                TagEnd::Strikethrough => {
                    inline.strike_depth = inline.strike_depth.saturating_sub(1);
                }
                TagEnd::Link => {
                    if let Some(active) = inline.links.pop()
                        && let Some(run) = active_inline_run(&mut stack)
                    {
                        let end_byte = run.plain_text.len();
                        if end_byte > active.start_byte {
                            run.links.push(LinkTarget {
                                url: active.url,
                                title: active.title,
                                range: active.start_byte..end_byte,
                            });
                        }
                    }
                }
                TagEnd::Image
                | TagEnd::HtmlBlock
                | TagEnd::FootnoteDefinition
                | TagEnd::DefinitionList
                | TagEnd::DefinitionListTitle
                | TagEnd::DefinitionListDefinition
                | TagEnd::Superscript
                | TagEnd::Subscript
                | TagEnd::MetadataBlock(_) => {}
            },
            Event::Text(text) => {
                if let Some(ContainerFrame::CodeBlock { code, .. }) = stack.last_mut() {
                    code.push_str(&text);
                } else {
                    let style = inline.current_style(false);
                    if let Some(run) = active_inline_run(&mut stack) {
                        run.push_text(&text, style);
                    }
                }
            }
            Event::Code(code) => {
                let style = inline.current_style(true);
                if let Some(run) = active_inline_run(&mut stack) {
                    run.push_text(&code, style);
                }
            }
            Event::SoftBreak => {
                let style = inline.current_style(false);
                if let Some(run) = active_inline_run(&mut stack) {
                    run.push_text(" ", style);
                }
            }
            Event::HardBreak => {
                let style = inline.current_style(false);
                if let Some(run) = active_inline_run(&mut stack) {
                    run.push_text("\n", style);
                }
            }
            Event::Rule => {
                flush_item_inline(&mut stack, &mut inline);
                push_block(&mut stack, Block::Rule);
            }
            Event::TaskListMarker(checked) => {
                let idx = next_task_index;
                next_task_index += 1;
                if let Some(ContainerFrame::Item { task, .. }) = stack.last_mut() {
                    *task = Some((idx, checked));
                }
            }
            Event::InlineHtml(html) | Event::Html(html) => {
                let trimmed = html.trim();
                if trimmed.eq_ignore_ascii_case("<br>")
                    || trimmed.eq_ignore_ascii_case("<br/>")
                    || trimmed.eq_ignore_ascii_case("<br />")
                {
                    let style = inline.current_style(false);
                    if let Some(run) = active_inline_run(&mut stack) {
                        run.push_text("\n", style);
                    }
                }
            }
            Event::InlineMath(math) | Event::DisplayMath(math) => {
                let style = inline.current_style(true);
                if let Some(run) = active_inline_run(&mut stack) {
                    run.push_text(&math, style);
                }
            }
            Event::FootnoteReference(label) => {
                let style = inline.current_style(false);
                if let Some(run) = active_inline_run(&mut stack) {
                    run.push_text("[", style);
                    run.push_text(&label, style);
                    run.push_text("]", style);
                }
            }
        }
    }

    match stack.into_iter().next() {
        Some(ContainerFrame::Document(blocks)) => Document { blocks },
        _ => Document::default(),
    }
}

fn active_inline_run(stack: &mut [ContainerFrame]) -> Option<&mut InlineRun> {
    match stack.last_mut()? {
        ContainerFrame::Paragraph(run)
        | ContainerFrame::Heading { content: run, .. }
        | ContainerFrame::TableCell(run)
        | ContainerFrame::Item {
            pending_inline: run,
            ..
        } => Some(run),
        _ => None,
    }
}

fn flush_item_inline(stack: &mut [ContainerFrame], inline: &mut InlineContext) {
    if let Some(ContainerFrame::Item {
        blocks,
        pending_inline,
        ..
    }) = stack.last_mut()
        && !pending_inline.is_empty()
    {
        blocks.push(Block::Paragraph(std::mem::take(pending_inline)));
        inline.reset();
    }
}

fn push_block(stack: &mut [ContainerFrame], block: Block) {
    match stack.last_mut() {
        Some(ContainerFrame::Document(blocks))
        | Some(ContainerFrame::BlockQuote { blocks, .. })
        | Some(ContainerFrame::Item { blocks, .. }) => blocks.push(block),
        _ => {}
    }
}

fn heading_level_u8(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

fn map_callout_kind(kind: BlockQuoteKind) -> CalloutKind {
    match kind {
        BlockQuoteKind::Note => CalloutKind::Note,
        BlockQuoteKind::Tip => CalloutKind::Tip,
        BlockQuoteKind::Important => CalloutKind::Important,
        BlockQuoteKind::Warning => CalloutKind::Warning,
        BlockQuoteKind::Caution => CalloutKind::Caution,
    }
}

fn map_alignment(alignment: CmarkAlignment) -> TableAlignment {
    match alignment {
        CmarkAlignment::None => TableAlignment::None,
        CmarkAlignment::Left => TableAlignment::Left,
        CmarkAlignment::Center => TableAlignment::Center,
        CmarkAlignment::Right => TableAlignment::Right,
    }
}
