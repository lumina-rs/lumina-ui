//! View renderer for parsed Markdown documents.
//!
//! Maps the normalized AST from [`super::parser`] onto `lumina::View` trees
//! using resolved [`MarkdownTheme`](crate::theme::MarkdownTheme) tokens,
//! `RichText` inline spans with exact grapheme-level link hit-testing,
//! RTL-aware logical edges, AccessKit roles, and self-contained copy buttons
//! on fenced code blocks.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use lumina::{
    AlignItems, Color, CursorStyle, EventResult, FontFeatures, FontWeight, JustifyContent, Key,
    Overflow, Radius, RichText, Role, Space, SpanStyle, Style, StyleOverride, TextAlign,
    TextEditInfo, TextHitCache, TextOverflow, TextSpan, Transition, View,
};

use crate::component::{component, component_state};
use crate::icons::WidgetIcons;
use crate::theme::{
    FocusRingTheme, MarkdownTheme, StyledText, TextMetrics, Theme, best_ink, font_weight_from_u16,
    system_monospace_font_family,
};
use crate::widgets::focus::focus_on_itself;
use crate::widgets::icon::icon;
use crate::widgets::selectable_text::{
    SelectableLinkHooks, SelectableTextConfig, build_selectable_text_view, copy_text_to_clipboard,
};
use crate::widgets::{KeySpace, generate_scoped_key};

use super::parser::{
    Block, CalloutKind, Document, InlineRun, LinkTarget, ListItem, TableAlignment, TableBlock,
};

/// Callback invoked with a destination URL when a Markdown link is activated.
pub(crate) type LinkCallback = Rc<dyn Fn(&str)>;

/// Callback invoked with raw code text when a fenced code block is copied.
pub(crate) type CopyCallback = Rc<dyn Fn(&str)>;

/// Callback invoked with `(task_index, new_checked)` when a task item is toggled.
pub(crate) type TaskToggleCallback = Rc<dyn Fn(usize, bool)>;

/// Duration that a code block's copy button displays "Copied" feedback.
const COPY_FEEDBACK_DURATION: Duration = Duration::from_millis(1500);

/// Resolved theme snapshot for rendering a Markdown document.
#[derive(Clone)]
pub(crate) struct MarkdownThemeData {
    pub heading_metrics: [TextMetrics; 6],
    pub heading_divider_max_level: u8,
    pub body_metrics: TextMetrics,
    pub code_metrics: TextMetrics,
    pub table_header_metrics: TextMetrics,
    pub footnote_metrics: TextMetrics,
    pub code_font_family: String,
    pub block_gap: f32,
    pub heading_top_gap: f32,
    pub list_item_gap: f32,
    pub list_indent: f32,
    pub blockquote_border_width: f32,
    pub blockquote_border: Color,
    pub blockquote_bg: Color,
    pub blockquote_text: Color,
    pub link: Color,
    pub link_underline: bool,
    pub inline_code_bg: Color,
    pub inline_code_color: Color,
    pub code_block_bg: Color,
    pub code_block_header_bg: Color,
    pub code_block_border: Color,
    pub code_block_border_width: f32,
    pub code_block_radius: f32,
    pub code_block_padding: f32,
    pub rule_thickness: f32,
    pub rule_color: Color,
    pub table_border: Color,
    pub table_header_bg: Color,
    pub table_stripe_bg: Color,
    pub table_radius: f32,
    pub table_cell_padding_h: f32,
    pub table_cell_padding_v: f32,
    pub text: Color,
    pub text_secondary: Color,
    pub primary: Color,
    pub secondary: Color,
    pub text_on_primary: Color,
    pub success: Color,
    pub warning: Color,
    pub error: Color,
    pub task_unchecked_bg: Color,
    pub task_unchecked_border: Color,
    pub hover_overlay: Color,
    pub press_overlay: Color,
    pub selection_color: Color,
    pub focus_ring: FocusRingTheme,
    pub focus_ring_color: Color,
    pub icons: WidgetIcons,
    pub space_xs: f32,
    pub space_sm: f32,
    pub space_md: f32,
    pub radius_sm: f32,
}

impl MarkdownThemeData {
    pub(crate) fn from_theme(theme: &dyn Theme, override_md: Option<MarkdownTheme>) -> Self {
        let md = override_md.unwrap_or_else(|| theme.markdown());
        md.debug_validate();
        let colors = theme.colors();
        let spacing = theme.spacing();
        let radii = theme.radii();
        let type_scale = theme.type_scale();
        let label_weight = font_weight_from_u16(type_scale.label_weight);

        let mut heading_metrics = md.heading_tiers.map(|tier| theme.text_style(tier));
        // Ensure smaller heading tiers (H5/H6) retain heading/label visual weight
        // even when mapped onto body-weight ramp tiers like Callout/Caption.
        for metrics in heading_metrics.iter_mut().skip(4) {
            if metrics.weight.to_value() < label_weight.to_value() {
                metrics.weight = label_weight;
            }
        }

        let body_metrics = theme.text_style(md.body_text);
        let code_metrics = theme.text_style(md.code_text);
        let mut table_header_metrics = theme.text_style(md.table_header_text);
        if table_header_metrics.weight.to_value() < label_weight.to_value() {
            table_header_metrics.weight = label_weight;
        }
        let footnote_metrics = theme.text_style(crate::theme::TextTier::Footnote);

        let code_font_family = md
            .code_font_family
            .unwrap_or_else(|| system_monospace_font_family().to_string());

        let cb = theme.checkbox();
        Self {
            heading_metrics,
            heading_divider_max_level: md.heading_divider_max_level,
            body_metrics,
            code_metrics,
            table_header_metrics,
            footnote_metrics,
            code_font_family,
            block_gap: md.block_gap.unwrap_or(spacing.md),
            heading_top_gap: md.heading_top_gap.unwrap_or(spacing.sm),
            list_item_gap: md.list_item_gap.unwrap_or(spacing.xs),
            list_indent: md.list_indent.unwrap_or(spacing.xl),
            blockquote_border_width: md.blockquote_border_width,
            blockquote_border: md.blockquote_border_color.unwrap_or(colors.border),
            blockquote_bg: md
                .blockquote_background
                .unwrap_or_else(|| colors.text.with_alpha(0.035)),
            blockquote_text: md.blockquote_text_color.unwrap_or(colors.text_secondary),
            link: md.link_color.unwrap_or(colors.primary),
            link_underline: md.link_underline,
            inline_code_bg: md
                .inline_code_background
                .unwrap_or_else(|| colors.text.with_alpha(0.08)),
            inline_code_color: md.inline_code_color.unwrap_or(colors.text),
            code_block_bg: md.code_block_background.unwrap_or(colors.surface),
            code_block_header_bg: md
                .code_block_header_background
                .unwrap_or_else(|| colors.text.with_alpha(0.04)),
            code_block_border: md.code_block_border_color.unwrap_or(colors.border),
            code_block_border_width: md.code_block_border_width,
            code_block_radius: md.code_block_radius.unwrap_or(radii.md),
            code_block_padding: md.code_block_padding.unwrap_or(spacing.md),
            rule_thickness: md.rule_thickness.max(1.0),
            rule_color: md.rule_color.unwrap_or(colors.divider),
            table_border: md.table_border_color.unwrap_or(colors.border),
            table_header_bg: md.table_header_background.unwrap_or(colors.surface),
            table_stripe_bg: md.table_stripe_background.unwrap_or(colors.row_stripe),
            table_radius: md.table_radius.unwrap_or(radii.md),
            table_cell_padding_h: md.table_cell_padding_h.unwrap_or(spacing.md),
            table_cell_padding_v: md.table_cell_padding_v.unwrap_or(spacing.sm),
            text: colors.text,
            text_secondary: colors.text_secondary,
            primary: colors.primary,
            secondary: colors.secondary,
            text_on_primary: best_ink(colors.primary),
            success: colors.success,
            warning: colors.warning,
            error: colors.error,
            task_unchecked_bg: cb.unchecked_background.unwrap_or(colors.surface),
            task_unchecked_border: cb.unchecked_border.unwrap_or(colors.border),
            hover_overlay: colors.hover_overlay,
            press_overlay: colors.press_overlay,
            selection_color: theme
                .text_input()
                .selection_color
                .unwrap_or(colors.selection),
            focus_ring: theme.focus_ring().clone(),
            focus_ring_color: colors.focus_ring,
            icons: theme.widget_icons().unwrap_or_default(),
            space_xs: spacing.xs,
            space_sm: spacing.sm,
            space_md: spacing.md,
            radius_sm: radii.sm,
        }
    }

    fn callout_accent(&self, kind: CalloutKind) -> Color {
        match kind {
            CalloutKind::Note => self.primary,
            CalloutKind::Tip => self.success,
            CalloutKind::Important => self.secondary,
            CalloutKind::Warning => self.warning,
            CalloutKind::Caution => self.error,
        }
    }

    fn apply_focus_ring(&self, view: View) -> View {
        let ring = &self.focus_ring;
        focus_on_itself(
            view,
            ring.style,
            ring.width,
            self.focus_ring_color,
            ring.offset,
        )
    }
}

/// Shared rendering context threaded through recursive block builders.
pub(crate) struct RenderContext {
    pub theme: MarkdownThemeData,
    pub on_link: Option<LinkCallback>,
    pub on_copy: Option<CopyCallback>,
    pub on_task_toggle: Option<TaskToggleCallback>,
    pub on_selection_change: Option<Rc<dyn Fn(Option<&str>)>>,
    pub show_copy_button: bool,
    pub selectable: bool,
    pub key_prefix: Option<String>,
    pub next_local_id: Cell<usize>,
}

impl RenderContext {
    fn next_key(&self, role: &str) -> String {
        let id = self.next_local_id.get();
        self.next_local_id.set(id + 1);
        match &self.key_prefix {
            Some(prefix) => format!("{prefix}::{role}-{id}"),
            None => generate_scoped_key(KeySpace::Widget, &format!("md-{role}")),
        }
    }
}

/// Renders a parsed Markdown [`Document`] into a root column [`View`].
pub(crate) fn render_document(doc: &Document, ctx: &RenderContext) -> View {
    let mut root_style = Style::new()
        .column()
        .width_percent(100.0)
        .gap(Space::Px(ctx.theme.block_gap))
        .text_color(ctx.theme.text);

    if doc.blocks.is_empty() {
        root_style = root_style.gap(Space::Px(0.0));
    }

    let children = render_blocks(&doc.blocks, ctx, 0, ctx.theme.text, false);
    let mut root = View::new().style(root_style).children(children);
    if let Some(prefix) = &ctx.key_prefix {
        root = root.key(prefix.clone());
    }
    root
}

fn render_blocks(
    blocks: &[Block],
    ctx: &RenderContext,
    list_depth: usize,
    inherited_text: Color,
    compact_gap: bool,
) -> Vec<View> {
    let mut out = Vec::with_capacity(blocks.len());
    for (idx, block) in blocks.iter().enumerate() {
        let is_first = idx == 0;
        out.push(render_block(
            block,
            ctx,
            list_depth,
            inherited_text,
            is_first,
            compact_gap,
        ));
    }
    out
}

fn render_block(
    block: &Block,
    ctx: &RenderContext,
    list_depth: usize,
    inherited_text: Color,
    is_first: bool,
    compact_gap: bool,
) -> View {
    match block {
        Block::Heading { level, content } => render_heading(*level, content, ctx, is_first),
        Block::Paragraph(run) => render_inline_view(
            run,
            ctx.theme.body_metrics,
            inherited_text,
            None,
            Role::StaticText,
            ctx,
        ),
        Block::Quote { kind, blocks } => {
            render_blockquote(*kind, blocks, ctx, list_depth, compact_gap)
        }
        Block::Code { language, code } => render_code_block(language.as_deref(), code, ctx),
        Block::List { start, items } => render_list(*start, items, ctx, list_depth, inherited_text),
        Block::Rule => render_rule(ctx),
        Block::Table(table) => render_table(table, ctx),
    }
}

fn render_heading(level: u8, content: &InlineRun, ctx: &RenderContext, is_first: bool) -> View {
    let clamped = level.clamp(1, 6);
    let idx = usize::from(clamped - 1);
    let metrics = ctx.theme.heading_metrics[idx];
    let color = if clamped == 6 {
        ctx.theme.text_secondary
    } else {
        ctx.theme.text
    };

    let heading_view = render_inline_view(
        content,
        metrics,
        color,
        None,
        Role::Heading { level: clamped },
        ctx,
    );

    let needs_top_gap = !is_first && ctx.theme.heading_top_gap > 0.0;
    let needs_divider = clamped <= ctx.theme.heading_divider_max_level;
    if !needs_top_gap && !needs_divider {
        return heading_view;
    }

    let mut wrapper_style = Style::new().column().width_percent(100.0);
    if needs_top_gap {
        wrapper_style = wrapper_style.margin_top(ctx.theme.heading_top_gap);
    }
    if needs_divider {
        wrapper_style = wrapper_style
            .padding_bottom(Space::Px(ctx.theme.space_xs))
            .border_bottom(1.0, ctx.theme.rule_color);
    }

    View::new().style(wrapper_style).child(heading_view)
}

fn render_blockquote(
    kind: Option<CalloutKind>,
    blocks: &[Block],
    ctx: &RenderContext,
    list_depth: usize,
    compact_gap: bool,
) -> View {
    let (accent, bg, text_color) = match kind {
        Some(callout) => {
            let accent = ctx.theme.callout_accent(callout);
            (accent, accent.with_alpha(0.08), ctx.theme.text)
        }
        None => (
            ctx.theme.blockquote_border,
            ctx.theme.blockquote_bg,
            ctx.theme.blockquote_text,
        ),
    };

    let gap = if compact_gap {
        ctx.theme.list_item_gap
    } else {
        ctx.theme.space_sm
    };

    let style = Style::new()
        .column()
        .width_percent(100.0)
        .gap(Space::Px(gap))
        .background(bg)
        .corner_radius(Radius::Px(ctx.theme.radius_sm))
        .border_inline_start(ctx.theme.blockquote_border_width, accent)
        .padding_top(Space::Px(ctx.theme.space_sm))
        .padding_bottom(Space::Px(ctx.theme.space_sm))
        .padding_inline_start(Space::Px(ctx.theme.space_md))
        .padding_inline_end(Space::Px(ctx.theme.space_md))
        .text_color(text_color);

    let mut children = Vec::with_capacity(blocks.len() + usize::from(kind.is_some()));
    if let Some(callout) = kind {
        let mut title_metrics = ctx.theme.body_metrics;
        title_metrics.weight = FontWeight::SemiBold;
        children.push(
            View::new()
                .text(callout.label())
                .typography(title_metrics)
                .text_color(accent)
                .style(Style::new().width_percent(100.0).pointer_events(false)),
        );
    }
    children.extend(render_blocks(blocks, ctx, list_depth, text_color, true));

    let label = match kind {
        Some(callout) => callout.label(),
        None => "Blockquote",
    };

    View::new()
        .style(style)
        .role(Role::Group)
        .label(label)
        .children(children)
}

fn render_code_block(language: Option<&str>, code: &str, ctx: &RenderContext) -> View {
    let td = &ctx.theme;
    let card_style = Style::new()
        .column()
        .width_percent(100.0)
        .background(td.code_block_bg)
        .border(td.code_block_border_width, td.code_block_border)
        .corner_radius(Radius::Px(td.code_block_radius))
        .overflow(Overflow::Hidden);

    let mut children = Vec::with_capacity(2);
    let show_header = language.is_some() || ctx.show_copy_button;

    if show_header {
        let header_style = Style::new()
            .row()
            .width_percent(100.0)
            .align(AlignItems::Center)
            .justify(JustifyContent::SpaceBetween)
            .background(td.code_block_header_bg)
            .border_bottom(1.0, td.code_block_border)
            .padding_top(Space::Px(td.space_xs))
            .padding_bottom(Space::Px(td.space_xs))
            .padding_inline_start(Space::Px(td.code_block_padding))
            .padding_inline_end(Space::Px(td.space_sm));

        let mut header_children = Vec::with_capacity(2);
        let lang_label = language.unwrap_or("");
        header_children.push(
            View::new()
                .text(lang_label)
                .typography(td.footnote_metrics)
                .text_color(td.text_secondary)
                .style(Style::new().pointer_events(false)),
        );

        if ctx.show_copy_button {
            header_children.push(render_copy_button(code, ctx));
        }

        children.push(View::new().style(header_style).children(header_children));
    }

    let code_view = if ctx.selectable && !code.is_empty() {
        let code_key = ctx.next_key("code-text");
        let code_rc: Rc<str> = Rc::from(code);
        let code_for_base = Rc::clone(&code_rc);
        let code_metrics = td.code_metrics;
        let code_font = td.code_font_family.clone();
        let text_color = td.text;
        let code_padding = td.code_block_padding;
        build_selectable_text_view(
            SelectableTextConfig {
                key: code_key,
                plain_text: code_rc,
                external_state: None,
                selection_color: Some(td.selection_color),
                focus_ring: Some((td.focus_ring.clone(), td.focus_ring_color)),
                on_selection_change: ctx.on_selection_change.clone(),
                wrap_outer: false,
                link_hooks: None,
            },
            move || {
                View::new()
                    .text(code_for_base.as_ref())
                    .typography(code_metrics)
                    .font_family(&code_font)
                    .text_color(text_color)
                    .text_overflow(TextOverflow::Wrap { max_lines: None })
                    .style(
                        Style::new()
                            .width_percent(100.0)
                            .padding(Space::Px(code_padding)),
                    )
                    .role(Role::StaticText)
                    .label(code_for_base.as_ref())
            },
        )
    } else {
        View::new()
            .text(code)
            .typography(td.code_metrics)
            .font_family(&td.code_font_family)
            .text_color(td.text)
            .text_overflow(TextOverflow::Wrap { max_lines: None })
            .style(
                Style::new()
                    .width_percent(100.0)
                    .padding(Space::Px(td.code_block_padding)),
            )
            .role(Role::StaticText)
            .label(code)
    };
    children.push(code_view);

    let block_label = match language {
        Some(lang) => format!("{lang} code block"),
        None => "Code block".to_string(),
    };

    View::new()
        .style(card_style)
        .role(Role::Group)
        .label(block_label)
        .children(children)
}

fn render_copy_button(code: &str, ctx: &RenderContext) -> View {
    let comp_key = ctx.next_key("code-copy");
    let timer_key = format!("{comp_key}::reset");
    let code_owned: Rc<str> = Rc::from(code);
    let on_copy = ctx.on_copy.clone();
    let theme = ctx.theme.clone();

    component(comp_key, move || {
        let copied = component_state().bool("copied", false);
        let is_copied = copied.get();

        let icon_src = if is_copied {
            theme.icons.checkmark
        } else {
            theme.icons.copy
        };
        let label_text = if is_copied { "Copied" } else { "Copy" };
        let ink = if is_copied {
            theme.success
        } else {
            theme.text_secondary
        };

        let btn_style = Style::new()
            .row()
            .align(AlignItems::Center)
            .gap(Space::Px(theme.space_xs))
            .padding_top(Space::Px(theme.space_xs))
            .padding_bottom(Space::Px(theme.space_xs))
            .padding_inline_start(Space::Px(theme.space_sm))
            .padding_inline_end(Space::Px(theme.space_sm))
            .corner_radius(Radius::Px(theme.radius_sm))
            .background(Color::TRANSPARENT)
            .cursor(CursorStyle::Pointer)
            .flex_shrink(0.0);

        let hover_style = StyleOverride::new().background_overlay(theme.hover_overlay);
        let pressed_style = StyleOverride::new().background_overlay(theme.press_overlay);

        let icon_view = icon(icon_src)
            .size(12.0)
            .color(ink)
            .build()
            .with_style(|s| s.pointer_events(false));
        let text_view = View::new()
            .text(label_text)
            .typography(theme.footnote_metrics)
            .text_color(ink)
            .style(Style::new().pointer_events(false));

        let btn = View::new()
            .style(btn_style)
            .transition(Transition::SNAPPY)
            .hover_style(hover_style)
            .pressed_style(pressed_style)
            .focusable(true)
            .role(Role::Button)
            .label(if is_copied {
                "Copied code"
            } else {
                "Copy code"
            })
            .children(vec![icon_view, text_view])
            .on_click({
                let code_owned = Rc::clone(&code_owned);
                let on_copy = on_copy.clone();
                let copied = copied.clone();
                let timer_key = timer_key.clone();
                move || {
                    copy_code_to_clipboard(&code_owned);
                    if let Some(cb) = &on_copy {
                        cb(&code_owned);
                    }
                    copied.set(true);
                    if let Some(timer) = crate::current_timer() {
                        let copied_reset = copied.clone();
                        timer.schedule(timer_key.clone(), COPY_FEEDBACK_DURATION, move || {
                            copied_reset.set(false);
                        });
                    }
                }
            });

        theme.apply_focus_ring(btn)
    })
}

fn copy_code_to_clipboard(text: &str) {
    copy_text_to_clipboard(text);
}

fn render_list(
    start: Option<u64>,
    items: &[ListItem],
    ctx: &RenderContext,
    depth: usize,
    inherited_text: Color,
) -> View {
    let total = items.len();
    let max_digits = start
        .map(|s| {
            let max_num = s.saturating_add(total.saturating_sub(1) as u64);
            max_num.to_string().len()
        })
        .unwrap_or(1);
    let ordered_marker_width = (max_digits as f32 * 8.0 + 12.0).max(22.0);

    let mut list_style = Style::new()
        .column()
        .width_percent(100.0)
        .gap(Space::Px(ctx.theme.list_item_gap));
    if depth > 0 {
        list_style = list_style.padding_inline_start(Space::Px(ctx.theme.list_indent));
    }

    let mut children = Vec::with_capacity(total);
    for (idx, item) in items.iter().enumerate() {
        let marker = if let Some((task_index, checked)) = item.task {
            render_task_marker(task_index, checked, ctx)
        } else if let Some(first) = start {
            let num = first.saturating_add(idx as u64);
            View::new()
                .text(format!("{num}."))
                .typography(ctx.theme.body_metrics)
                .font_features(FontFeatures::new().tabular_figures())
                .text_color(ctx.theme.text_secondary)
                .text_align(TextAlign::End)
                .style(
                    Style::new()
                        .min_width(ordered_marker_width)
                        .flex_shrink(0.0)
                        .pointer_events(false),
                )
                .a11y_hidden(true)
        } else {
            let bullet = match depth {
                0 => "\u{2022}",
                1 => "\u{25E6}",
                _ => "\u{25AA}",
            };
            View::new()
                .text(bullet)
                .typography(ctx.theme.body_metrics)
                .text_color(ctx.theme.text_secondary)
                .text_centered()
                .style(
                    Style::new()
                        .width(16.0)
                        .flex_shrink(0.0)
                        .pointer_events(false),
                )
                .a11y_hidden(true)
        };

        let item_blocks = render_blocks(&item.blocks, ctx, depth + 1, inherited_text, true);
        let content_col = View::new()
            .style(
                Style::new()
                    .column()
                    .flex_grow(1.0)
                    .min_width(0.0)
                    .gap(Space::Px(ctx.theme.list_item_gap)),
            )
            .children(item_blocks);

        let row = View::new()
            .style(
                Style::new()
                    .row()
                    .width_percent(100.0)
                    .align(AlignItems::Start)
                    .gap(Space::Px(ctx.theme.space_sm)),
            )
            .role(Role::ListItem)
            .a11y_in_set(idx + 1, total)
            .children(vec![marker, content_col]);

        children.push(row);
    }

    View::new()
        .style(list_style)
        .role(Role::List)
        .a11y_set_size(total)
        .children(children)
}

fn render_task_marker(task_index: usize, checked: bool, ctx: &RenderContext) -> View {
    let td = &ctx.theme;
    let box_size = 15.0_f32;
    let top_offset = ((td.body_metrics.line_height - box_size) * 0.5).max(1.0);
    let box_radius = td.radius_sm.min(4.0);

    let mut box_style = Style::new()
        .width(box_size)
        .height(box_size)
        .margin_top(top_offset)
        .corner_radius(Radius::Px(box_radius))
        .center()
        .flex_shrink(0.0);

    if checked {
        box_style = box_style.background(td.primary);
    } else {
        box_style = box_style
            .background(td.task_unchecked_bg)
            .border(1.5, td.task_unchecked_border);
    }

    let interactive = ctx.on_task_toggle.is_some();
    if interactive {
        box_style = box_style.cursor(CursorStyle::Pointer);
    }

    let mut indicator = View::new()
        .style(box_style)
        .transition(Transition::SNAPPY)
        .role(Role::Checkbox)
        .label(if checked {
            "Completed task"
        } else {
            "Incomplete task"
        })
        .a11y_checked(checked);

    if checked {
        indicator = indicator.child(
            View::new()
                .text("\u{2713}")
                .font_size(box_size * 0.72)
                .text_color(td.text_on_primary)
                .text_centered()
                .style(Style::new().pointer_events(false))
                .a11y_hidden(true),
        );
    }

    if let Some(on_toggle) = ctx.on_task_toggle.clone() {
        indicator = indicator
            .focusable(true)
            .hover_style(StyleOverride::new().brightness(0.08))
            .on_click(move || on_toggle(task_index, !checked));
        td.apply_focus_ring(indicator)
    } else {
        indicator.a11y_disabled(true)
    }
}

fn render_rule(ctx: &RenderContext) -> View {
    View::new()
        .style(
            Style::new()
                .width_percent(100.0)
                .height(ctx.theme.rule_thickness)
                .margin_top(ctx.theme.space_xs)
                .margin_bottom(ctx.theme.space_xs)
                .background(ctx.theme.rule_color)
                .flex_shrink(0.0)
                .pointer_events(false),
        )
        .a11y_hidden(true)
}

fn render_table(table: &TableBlock, ctx: &RenderContext) -> View {
    let td = &ctx.theme;
    let col_count = table
        .header
        .len()
        .max(table.alignments.len())
        .max(table.rows.iter().map(Vec::len).max().unwrap_or(0));

    if col_count == 0 {
        return View::new();
    }

    let outer_style = Style::new()
        .column()
        .width_percent(100.0)
        .border(1.0, td.table_border)
        .corner_radius(Radius::Px(td.table_radius))
        .overflow(Overflow::Hidden);

    let mut rows = Vec::with_capacity(table.rows.len() + usize::from(!table.header.is_empty()));

    if !table.header.is_empty() {
        let mut header_cells = Vec::with_capacity(col_count);
        for col in 0..col_count {
            let align = table
                .alignments
                .get(col)
                .copied()
                .unwrap_or(TableAlignment::None);
            let cell_run = table.header.get(col);
            header_cells.push(render_table_cell(
                cell_run,
                col,
                align,
                td.table_header_metrics,
                Role::ColumnHeader,
                ctx,
            ));
        }

        let header_row_style = Style::new()
            .row()
            .width_percent(100.0)
            .align(AlignItems::Stretch)
            .background(td.table_header_bg)
            .border_bottom(1.0, td.table_border);

        rows.push(
            View::new()
                .style(header_row_style)
                .role(Role::Row)
                .children(header_cells),
        );
    }

    for (row_idx, row_data) in table.rows.iter().enumerate() {
        let mut cells = Vec::with_capacity(col_count);
        for col in 0..col_count {
            let align = table
                .alignments
                .get(col)
                .copied()
                .unwrap_or(TableAlignment::None);
            let cell_run = row_data.get(col);
            cells.push(render_table_cell(
                cell_run,
                col,
                align,
                td.body_metrics,
                Role::Cell,
                ctx,
            ));
        }

        let mut row_style = Style::new()
            .row()
            .width_percent(100.0)
            .align(AlignItems::Stretch);
        if row_idx > 0 {
            row_style = row_style.border_top(1.0, td.table_border);
        }
        if row_idx % 2 == 1 {
            row_style = row_style.background(td.table_stripe_bg);
        }

        rows.push(View::new().style(row_style).role(Role::Row).children(cells));
    }

    View::new()
        .style(outer_style)
        .role(Role::Table)
        .children(rows)
}

fn render_table_cell(
    run: Option<&InlineRun>,
    col_idx: usize,
    alignment: TableAlignment,
    metrics: TextMetrics,
    role: Role,
    ctx: &RenderContext,
) -> View {
    let td = &ctx.theme;
    let mut cell_style = Style::new()
        .column()
        .flex_grow(1.0)
        .flex_basis(0.0)
        .min_width(0.0)
        .padding_top(Space::Px(td.table_cell_padding_v))
        .padding_bottom(Space::Px(td.table_cell_padding_v))
        .padding_inline_start(Space::Px(td.table_cell_padding_h))
        .padding_inline_end(Space::Px(td.table_cell_padding_h));

    if col_idx > 0 {
        cell_style = cell_style.border_inline_start(1.0, td.table_border);
    }

    let is_rtl = crate::current_direction().is_rtl();
    let text_align = match alignment {
        TableAlignment::None => None,
        TableAlignment::Left => Some(if is_rtl {
            TextAlign::End
        } else {
            TextAlign::Start
        }),
        TableAlignment::Center => Some(TextAlign::Center),
        TableAlignment::Right => Some(if is_rtl {
            TextAlign::Start
        } else {
            TextAlign::End
        }),
    };

    let mut cell = View::new().style(cell_style).role(role);
    if let Some(run) = run
        && !run.is_empty()
    {
        cell = cell.label(run.plain_text.clone()).child(render_inline_view(
            run,
            metrics,
            td.text,
            text_align,
            Role::StaticText,
            ctx,
        ));
    } else {
        cell = cell.label("");
    }
    cell
}

/// Renders an [`InlineRun`] as a single shaped `RichText` [`View`], wiring
/// exact grapheme-level link hit-testing and keyboard link activation whenever
/// the run contains links and an `on_link` handler is configured.
fn render_inline_view(
    run: &InlineRun,
    metrics: TextMetrics,
    base_color: Color,
    align: Option<TextAlign>,
    role: Role,
    ctx: &RenderContext,
) -> View {
    if run.is_empty() {
        return View::new();
    }

    let td = &ctx.theme;
    let rich = build_rich_text(run, metrics, td);

    let has_interactive_links = !run.links.is_empty() && ctx.on_link.is_some();
    let whole_run_is_single_link = has_interactive_links
        && run.links.len() == 1
        && run.links[0].range.start == 0
        && run.links[0].range.end == run.plain_text.len();

    let effective_role = if whole_run_is_single_link && matches!(role, Role::StaticText) {
        Role::Link
    } else {
        role
    };

    if ctx.selectable {
        let text_key = if has_interactive_links {
            ctx.next_key("link-text")
        } else {
            ctx.next_key("sel-text")
        };
        let plain_text: Rc<str> = Rc::from(run.plain_text.as_str());
        let plain_len = plain_text.len();

        let link_hooks = if has_interactive_links && let Some(on_link) = ctx.on_link.clone() {
            let links: Rc<[LinkTarget]> = Rc::from(run.links.as_slice());
            let active_link = Rc::new(Cell::new(0usize));

            let hit_test_link: Rc<dyn Fn(&TextHitCache, f32, f32) -> Option<usize>> = {
                let links = Rc::clone(&links);
                Rc::new(move |cache, x, y| hit_test_link_in_cache(cache, &links, x, y))
            };

            let on_click_link: Rc<dyn Fn(&lumina::PointerEvent) -> EventResult> = {
                let text_key = text_key.clone();
                let links = Rc::clone(&links);
                let on_link = Rc::clone(&on_link);
                Rc::new(move |event| {
                    let hit = crate::read_text_geometry(&text_key, |cache| {
                        hit_test_link_in_cache(cache, &links, event.x, event.y)
                    })
                    .flatten();

                    if let Some(idx) = hit
                        && let Some(target) = links.get(idx)
                    {
                        on_link(&target.url);
                        return EventResult::Consume;
                    }

                    let has_cache = crate::read_text_geometry(&text_key, |_| ()).is_some();
                    if !has_cache
                        && links.len() == 1
                        && links[0].range.start == 0
                        && links[0].range.end == plain_len
                    {
                        on_link(&links[0].url);
                        return EventResult::Consume;
                    }

                    EventResult::Propagate
                })
            };

            let on_key_link: Rc<dyn Fn(&lumina::KeyEvent) -> EventResult> = {
                let links = Rc::clone(&links);
                let on_link = Rc::clone(&on_link);
                let active_link = Rc::clone(&active_link);
                Rc::new(move |event| {
                    if links.is_empty() {
                        return EventResult::Propagate;
                    }
                    let is_rtl = crate::current_direction().is_rtl();
                    match event.key() {
                        Some(Key::Enter | Key::Space) => {
                            let idx = active_link.get().min(links.len().saturating_sub(1));
                            if let Some(target) = links.get(idx) {
                                on_link(&target.url);
                                return EventResult::Consume;
                            }
                            EventResult::Propagate
                        }
                        Some(Key::Right) if links.len() > 1 => {
                            let cur = active_link.get();
                            let next = if is_rtl {
                                cur.checked_sub(1).unwrap_or(links.len() - 1)
                            } else {
                                (cur + 1) % links.len()
                            };
                            active_link.set(next);
                            EventResult::Consume
                        }
                        Some(Key::Left) if links.len() > 1 => {
                            let cur = active_link.get();
                            let next = if is_rtl {
                                (cur + 1) % links.len()
                            } else {
                                cur.checked_sub(1).unwrap_or(links.len() - 1)
                            };
                            active_link.set(next);
                            EventResult::Consume
                        }
                        _ => EventResult::Propagate,
                    }
                })
            };

            Some(SelectableLinkHooks {
                whole_run_is_link: whole_run_is_single_link,
                hit_test_link,
                on_click_link,
                on_key_link,
            })
        } else {
            None
        };

        let single_link_url = if has_interactive_links && run.links.len() == 1 {
            Some(run.links[0].url.clone())
        } else {
            None
        };
        let plain_for_base = Rc::clone(&plain_text);

        return build_selectable_text_view(
            SelectableTextConfig {
                key: text_key,
                plain_text,
                external_state: None,
                selection_color: Some(td.selection_color),
                focus_ring: Some((td.focus_ring.clone(), td.focus_ring_color)),
                on_selection_change: ctx.on_selection_change.clone(),
                wrap_outer: false,
                link_hooks,
            },
            move || {
                let mut view = View::new()
                    .rich_text(rich.clone())
                    .typography(metrics)
                    .text_color(base_color)
                    .text_overflow(TextOverflow::Wrap { max_lines: None })
                    .style(Style::new().width_percent(100.0).min_width(0.0))
                    .role(effective_role)
                    .label(plain_for_base.as_ref());
                if let Some(a) = align {
                    view = view.text_align(a);
                }
                if let Some(ref url) = single_link_url {
                    view = view.a11y_description(url.clone());
                }
                view
            },
        );
    }

    let mut style = Style::new().width_percent(100.0).min_width(0.0);
    if has_interactive_links {
        style = style.pointer_events(true);
        if whole_run_is_single_link {
            style = style.cursor(CursorStyle::Pointer);
        }
    } else {
        style = style.pointer_events(false);
    }

    let mut view = View::new()
        .rich_text(rich)
        .typography(metrics)
        .text_color(base_color)
        .text_overflow(TextOverflow::Wrap { max_lines: None })
        .style(style)
        .role(effective_role)
        .label(run.plain_text.clone());

    if let Some(a) = align {
        view = view.text_align(a);
    }

    if has_interactive_links && let Some(on_link) = ctx.on_link.clone() {
        let text_key = ctx.next_key("link-text");
        let links: Rc<[LinkTarget]> = Rc::from(run.links.as_slice());
        let plain_len = run.plain_text.len();

        // Request grapheme hit-test geometry from the compositor without
        // drawing any caret or selection highlight.
        view = view
            .key(text_key.clone())
            .text_edit_info(Some(TextEditInfo {
                caret: None,
                selection: None,
            }))
            .focusable(true);

        if links.len() == 1 {
            view = view.a11y_description(links[0].url.clone());
        }

        let active_link = Rc::new(Cell::new(0usize));
        view = view
            .on_click_event({
                let text_key = text_key.clone();
                let links = Rc::clone(&links);
                let on_link = Rc::clone(&on_link);
                move |event| {
                    let hit = crate::read_text_geometry(&text_key, |cache| {
                        hit_test_link_in_cache(cache, &links, event.x, event.y)
                    })
                    .flatten();

                    if let Some(idx) = hit
                        && let Some(target) = links.get(idx)
                    {
                        on_link(&target.url);
                        return EventResult::Consume;
                    }

                    // Fallback when geometry has not been populated yet (e.g.,
                    // headless ViewTree-only tests) and the entire text run is
                    // a single link.
                    let has_cache = crate::read_text_geometry(&text_key, |_| ()).is_some();
                    if !has_cache
                        && links.len() == 1
                        && links[0].range.start == 0
                        && links[0].range.end == plain_len
                    {
                        on_link(&links[0].url);
                        return EventResult::Consume;
                    }

                    EventResult::Propagate
                }
            })
            .on_key_down({
                let links = Rc::clone(&links);
                let on_link = Rc::clone(&on_link);
                let active_link = Rc::clone(&active_link);
                move |event| {
                    if links.is_empty() {
                        return EventResult::Propagate;
                    }
                    let is_rtl = crate::current_direction().is_rtl();
                    match event.key() {
                        Some(Key::Enter | Key::Space) => {
                            let idx = active_link.get().min(links.len().saturating_sub(1));
                            if let Some(target) = links.get(idx) {
                                on_link(&target.url);
                                return EventResult::Consume;
                            }
                            EventResult::Propagate
                        }
                        Some(Key::Right) if links.len() > 1 => {
                            let cur = active_link.get();
                            let next = if is_rtl {
                                cur.checked_sub(1).unwrap_or(links.len() - 1)
                            } else {
                                (cur + 1) % links.len()
                            };
                            active_link.set(next);
                            EventResult::Consume
                        }
                        Some(Key::Left) if links.len() > 1 => {
                            let cur = active_link.get();
                            let next = if is_rtl {
                                (cur + 1) % links.len()
                            } else {
                                cur.checked_sub(1).unwrap_or(links.len() - 1)
                            };
                            active_link.set(next);
                            EventResult::Consume
                        }
                        _ => EventResult::Propagate,
                    }
                }
            });

        view = td.apply_focus_ring(view);
    }

    view
}

fn build_rich_text(run: &InlineRun, base_metrics: TextMetrics, td: &MarkdownThemeData) -> RichText {
    let mut rich = RichText::new();
    for seg in &run.segments {
        let is_link = seg.link_index.is_some();
        let has_override = seg.bold || seg.italic || seg.strikethrough || seg.code || is_link;
        if !has_override {
            rich = rich.push(TextSpan::new(seg.text.clone()));
            continue;
        }

        let mut span_style = SpanStyle::new();
        if seg.bold {
            span_style = span_style.weight(FontWeight::Bold);
        }
        if seg.italic {
            span_style = span_style.italic();
        }
        if seg.strikethrough {
            span_style = span_style.strikethrough();
        }
        if seg.code {
            span_style = span_style
                .font_family(td.code_font_family.clone())
                .background(td.inline_code_bg);
            // Scale inline code slightly down relative to surrounding text
            // (optical x-height parity with Inter) while respecting headings.
            let code_size = (base_metrics.size
                * (td.code_metrics.size / td.body_metrics.size.max(1.0)))
            .max(10.0);
            span_style = span_style.font_size(code_size);
            if !is_link {
                span_style = span_style.color(td.inline_code_color);
            }
        }
        if is_link {
            span_style = span_style.color(td.link);
            if td.link_underline {
                span_style = span_style.underline_color(td.link);
            }
        }
        rich = rich.push(TextSpan::new(seg.text.clone()).style(span_style));
    }
    rich
}

/// Resolves a window-space pointer point `(window_x, window_y)` against a
/// shaped [`TextHitCache`] and returns the index of the link under the pointer,
/// or `None` if the pointer is on non-link prose or outside the text rows.
pub(crate) fn hit_test_link_in_cache(
    cache: &TextHitCache,
    links: &[LinkTarget],
    window_x: f32,
    window_y: f32,
) -> Option<usize> {
    if cache.rows.is_empty() || links.is_empty() {
        return None;
    }

    let rel_x = window_x - cache.text_origin[0];
    let rel_y = window_y - cache.text_origin[1];
    if rel_y < 0.0 {
        return None;
    }

    let row_idx = if cache.row_bounds.len() == cache.rows.len() {
        cache
            .row_bounds
            .iter()
            .position(|&(top, height)| rel_y >= top && rel_y < top + height)?
    } else if cache.line_height > 0.0 {
        let idx = (rel_y / cache.line_height).floor() as usize;
        if idx >= cache.rows.len() {
            return None;
        }
        idx
    } else {
        return None;
    };

    let boundaries = cache.rows.get(row_idx)?;
    for pair in boundaries.windows(2) {
        let (x0, b0) = pair[0];
        let (x1, b1) = pair[1];
        if rel_x >= x0 && rel_x <= x1 {
            let lo = b0.min(b1);
            let hi = b0.max(b1);
            if let Some(link_idx) = links.iter().position(|link| {
                if lo < hi {
                    lo < link.range.end && hi > link.range.start
                } else {
                    link.range.contains(&lo)
                }
            }) {
                return Some(link_idx);
            }
        }
    }

    None
}
