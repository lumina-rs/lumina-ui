//! Popup list renderer for [`Combobox`](super::Combobox).

use std::ops::Range;
use std::rc::Rc;

use lumina::{
    AlignItems, Color, CursorStyle, EventResult, JustifyContent, Overflow, Radius, RichText, Role,
    Signal, Space, SpanStyle, Style, TextOverflow, TextSpan, View,
};

use crate::icons::WidgetIcons;
use crate::theme::{
    ControlSize, ControlSizeSet, ShadowPreset, StyledText, TextMetrics, TextTier, Theme, best_ink,
    composite_over,
};
use crate::widgets::icon::icon;
use crate::widgets::rich_label::rich_label;
use crate::widgets::scroll_controller::ScrollController;
use crate::widgets::scroll_view::scroll_view;

use super::{ComboboxOption, FilteredEntry, HighlightTarget};

/// Resolved theme snapshot for the combobox popup list and trigger chrome.
#[derive(Clone)]
pub(crate) struct ComboboxThemeData {
    pub(crate) input_theme: crate::widgets::text_input::TextInputThemeData,
    pub(crate) density: f32,
    pub(crate) icons: WidgetIcons,
    pub(crate) sizes: ControlSizeSet,
    pub(crate) item_height: f32,
    pub(crate) item_padding: f32,
    pub(crate) item_radius: f32,
    pub(crate) highlight_inset: f32,
    pub(crate) popup_padding: f32,
    pub(crate) popup_bg: Color,
    pub(crate) popup_border: Color,
    pub(crate) popup_border_width: f32,
    pub(crate) popup_radius: f32,
    pub(crate) popup_shadow: ShadowPreset,
    pub(crate) text: Color,
    pub(crate) text_secondary: Color,
    pub(crate) text_tertiary: Color,
    pub(crate) primary: Color,
    pub(crate) disabled_text: Color,
    pub(crate) hover_bg: Color,
    pub(crate) hover_text: Color,
    pub(crate) hover_description: Color,
    pub(crate) selected_row_tint: Color,
    pub(crate) chip_bg: Color,
    pub(crate) chip_text: Color,
    pub(crate) chip_border: Color,
    pub(crate) chip_border_width: f32,
    pub(crate) chip_radius: f32,
    pub(crate) chip_height: f32,
    pub(crate) chip_font: TextMetrics,
    pub(crate) field_pad_h: f32,
    pub(crate) error: Color,
    pub(crate) warning: Color,
    pub(crate) item_font: TextMetrics,
    pub(crate) desc_font: TextMetrics,
    pub(crate) error_font: TextMetrics,
    pub(crate) spacing_sm: f32,
}

impl ComboboxThemeData {
    pub(crate) fn from_theme(theme: &dyn Theme, control_size: ControlSize) -> Self {
        let colors = theme.colors();
        let menu = theme.menu();
        let pop = theme.popover_theme();
        let input = theme.text_input();
        let density = theme.density().scale;

        let popup_bg = pop.background.unwrap_or(colors.surface_elevated);
        let hover_bg = menu.hover_background.unwrap_or(colors.hover_overlay);
        let eff_hover = composite_over(hover_bg, popup_bg);
        let hover_text = menu.hover_text.unwrap_or_else(|| {
            let sel_bg = menu.selected_background.unwrap_or(colors.primary);
            if hover_bg == sel_bg || hover_bg == colors.primary {
                menu.selected_text.unwrap_or_else(|| best_ink(eff_hover))
            } else {
                // Keep normal text color when contrast holds, otherwise flip.
                if crate::theme::contrast_ratio(colors.text, eff_hover) >= 4.5 {
                    colors.text
                } else {
                    best_ink(eff_hover)
                }
            }
        });
        let hover_description =
            if crate::theme::contrast_ratio(colors.text_secondary, eff_hover) >= 4.5 {
                colors.text_secondary
            } else {
                hover_text.with_alpha(0.86)
            };

        let sizes = ControlSizeSet::from_theme(theme, input.text);
        let resolved_ctrl = sizes.get(control_size);
        let item_font = resolved_ctrl.font;
        let field_height =
            resolved_ctrl
                .metrics
                .resolve_row_height(input.height, item_font, density);
        let field_pad_h =
            resolved_ctrl
                .metrics
                .resolve_padding(input.padding_horizontal, 8.0, density);

        let badge = theme.badge();
        let input_bg = input.background.unwrap_or(colors.surface);
        let dark_field = crate::theme::contrast_ratio(input_bg, Color::WHITE)
            > crate::theme::contrast_ratio(input_bg, Color::BLACK);
        let chip_bg = colors
            .primary
            .with_alpha(if dark_field { 0.24 } else { 0.14 });
        let eff_chip = composite_over(chip_bg, input_bg);
        let chip_text = if crate::theme::contrast_ratio(colors.text, eff_chip) >= 4.5 {
            colors.text
        } else {
            best_ink(eff_chip)
        };
        let chip_border = colors
            .primary
            .with_alpha(if dark_field { 0.38 } else { 0.24 });
        let chip_height = (field_height - (10.0 * density).round()).clamp(18.0, 26.0);
        let chip_radius = badge
            .chip_corner_radius
            .map_or(chip_height / 2.0, |r| (r * density).min(chip_height / 2.0));
        let chip_font_base = theme.text_style(badge.chip_text);
        let chip_font_size = chip_font_base
            .size
            .min((item_font.size - 1.0).max(10.0))
            .max(10.0);
        let chip_font = chip_font_base.with_size(chip_font_size);

        Self {
            input_theme: crate::widgets::text_input::TextInputThemeData::from_theme(theme),
            density,
            icons: theme.widget_icons().unwrap_or_else(WidgetIcons::glyphs),
            sizes,
            item_height: resolved_ctrl
                .metrics
                .resolve_dimension(menu.item_height.max(30.0), density)
                .round(),
            item_padding: (menu.item_padding * density).round(),
            item_radius: menu.item_radius,
            highlight_inset: (menu.highlight_inset * density).round(),
            popup_padding: (menu.padding.max(4.0) * density).round(),
            popup_bg,
            popup_border: pop.border_color.unwrap_or(colors.border),
            popup_border_width: pop.border_width,
            popup_radius: pop.corner_radius,
            popup_shadow: theme.shadow_preset(pop.shadow_level),
            text: colors.text,
            text_secondary: colors.text_secondary,
            text_tertiary: colors.text_tertiary,
            primary: colors.primary,
            disabled_text: colors.disabled,
            hover_bg,
            hover_text,
            hover_description,
            selected_row_tint: colors
                .primary
                .with_alpha(if dark_field { 0.16 } else { 0.08 }),
            chip_bg,
            chip_text,
            chip_border,
            chip_border_width: badge
                .chip_border_width
                .max(if badge.chip_border_width > 0.0 {
                    badge.chip_border_width
                } else {
                    0.0
                }),
            chip_radius,
            chip_height,
            chip_font,
            field_pad_h,
            error: colors.error,
            warning: colors.warning,
            item_font,
            desc_font: theme.text_style(TextTier::Caption),
            error_font: theme.text_style(TextTier::Caption),
            spacing_sm: (theme.spacing().sm * density).round(),
        }
    }
}

/// Reactive runtime snapshot supplied to [`build_popup`] by either
/// [`Combobox`](super::Combobox) or [`MultiCombobox`](super::MultiCombobox).
pub(crate) struct PopupRuntime {
    pub(crate) query: String,
    pub(crate) highlighted: Option<HighlightTarget>,
    pub(crate) highlighted_signal: Signal<Option<HighlightTarget>>,
    pub(crate) popup_scroll: ScrollController,
    pub(crate) is_selected: Rc<dyn Fn(usize) -> bool>,
    pub(crate) is_multi: bool,
}

/// Configuration snapshot passed into the popup content builder.
#[derive(Clone)]
pub(crate) struct PopupBuildSpec {
    pub(crate) base_key: String,
    pub(crate) options: Rc<[ComboboxOption]>,
    pub(crate) filter: super::ComboboxFilter,
    pub(crate) highlight_matches: bool,
    pub(crate) allow_custom: bool,
    pub(crate) empty_message: String,
    pub(crate) max_height: f32,
    pub(crate) explicit_surface: bool,
    pub(crate) td: ComboboxThemeData,
    pub(crate) on_commit_option: Rc<dyn Fn(usize)>,
    pub(crate) on_commit_custom: Rc<dyn Fn(String)>,
}

/// Estimates a single option row's logical height so scroll-into-view stays
/// aligned with the rendered list.
pub(crate) fn option_row_height(opt: &ComboboxOption, td: &ComboboxThemeData) -> f32 {
    if opt.description.is_some() {
        (td.item_height + td.desc_font.line_height).round()
    } else {
        td.item_height
    }
}

/// Builds a [`RichText`] value highlighting matched byte ranges on `label`.
pub(crate) fn build_highlighted_rich_text(
    label: &str,
    ranges: &[Range<usize>],
    base_color: Color,
    highlight_color: Color,
) -> RichText {
    let mut rt = RichText::new();
    let mut cursor = 0usize;
    for r in ranges {
        if r.start > cursor && r.start <= label.len() && label.is_char_boundary(r.start) {
            rt = rt.push(TextSpan::colored(&label[cursor..r.start], base_color));
        }
        if r.start < r.end
            && r.end <= label.len()
            && label.is_char_boundary(r.start)
            && label.is_char_boundary(r.end)
        {
            rt = rt.push(
                TextSpan::new(&label[r.start..r.end])
                    .style(SpanStyle::new().color(highlight_color).bold()),
            );
            cursor = r.end;
        }
    }
    if cursor < label.len() && label.is_char_boundary(cursor) {
        rt = rt.push(TextSpan::colored(&label[cursor..], base_color));
    }
    rt
}

/// Builds the combobox popup list view for the current reactive filter and
/// highlight state.
pub(crate) fn build_popup(rt: &PopupRuntime, spec: &PopupBuildSpec) -> View {
    let td = &spec.td;
    let entries = super::filter_options(&spec.options, &rt.query, spec.filter);
    let trimmed_query = rt.query.trim();
    let has_exact_match = !trimmed_query.is_empty()
        && spec
            .options
            .iter()
            .any(|o| !o.disabled && o.label.eq_ignore_ascii_case(trimmed_query));
    let show_create = spec.allow_custom && !trimmed_query.is_empty() && !has_exact_match;

    let mut rows: Vec<View> = Vec::with_capacity(entries.len() + usize::from(show_create));
    let mut content_height = 0.0_f32;
    let total_set_size = entries.len() + usize::from(show_create);

    for (pos, entry) in entries.iter().enumerate() {
        if let Some(opt) = spec.options.get(entry.index) {
            let row_h = option_row_height(opt, td);
            content_height += row_h;
            let is_selected = (rt.is_selected)(entry.index);
            let is_highlighted = rt.highlighted == Some(HighlightTarget::Option(entry.index));
            rows.push(build_option_row(
                &rt.highlighted_signal,
                spec,
                entry,
                opt,
                pos,
                total_set_size,
                row_h,
                is_selected,
                is_highlighted,
                rt.is_multi,
            ));
        }
    }

    if show_create {
        let create_h = td.item_height;
        content_height += create_h;
        let is_highlighted = rt.highlighted == Some(HighlightTarget::CreateCustom);
        rows.push(build_create_row(
            &rt.highlighted_signal,
            spec,
            trimmed_query,
            entries.len(),
            total_set_size,
            create_h,
            is_highlighted,
            rt.is_multi,
        ));
    }

    let list_body = if rows.is_empty() {
        View::new()
            .key(format!("{}-empty", spec.base_key))
            .style(
                Style::new()
                    .row()
                    .align(AlignItems::Center)
                    .justify(JustifyContent::Center)
                    .padding_inline_start(Space::Px(td.item_padding))
                    .padding_inline_end(Space::Px(td.item_padding))
                    .padding_top(Space::Px(td.spacing_sm * 2.0))
                    .padding_bottom(Space::Px(td.spacing_sm * 2.0)),
            )
            .child(
                View::new()
                    .text(&spec.empty_message)
                    .typography(td.desc_font)
                    .text_color(td.text_tertiary),
            )
    } else {
        let list_column = View::new()
            .key(format!("{}-listbox", spec.base_key))
            .role(Role::List)
            .style(
                Style::new()
                    .column()
                    .width_percent(100.0)
                    .gap(Space::Px(0.0)),
            )
            .children(rows);

        let max_h = spec.max_height.max(td.item_height);
        if content_height > max_h + 0.5 {
            let mut sc = rt.popup_scroll.clone();
            sc.set_viewport_height(max_h);
            sc.set_content_height(content_height);
            scroll_view(list_column)
                .controller(&sc)
                .viewport_height(max_h)
                .build()
        } else {
            list_column
        }
    };

    let mut panel = View::new()
        .key(format!("{}-popup", spec.base_key))
        .style(
            Style::new()
                .column()
                .width_percent(100.0)
                .gap(Space::Px(0.0)),
        )
        .child(list_body);

    if spec.explicit_surface {
        let mut s = Style::new()
            .column()
            .background(td.popup_bg)
            .corner_radius(Radius::Px(td.popup_radius))
            .padding_top(Space::Px(td.popup_padding))
            .padding_bottom(Space::Px(td.popup_padding))
            .padding_inline_start(Space::Px(td.highlight_inset))
            .padding_inline_end(Space::Px(td.highlight_inset))
            .gap(Space::Px(0.0));
        if td.popup_border_width > 0.0 {
            s = s.border(td.popup_border_width, td.popup_border);
        }
        if td.popup_shadow.softness > 0.0 {
            s = s.shadow(
                td.popup_shadow.softness,
                td.popup_shadow.color,
                td.popup_shadow.offset,
            );
        }
        panel = panel.style(s);
    }

    panel
}

#[allow(clippy::too_many_arguments)]
fn build_option_row(
    highlighted_signal: &Signal<Option<HighlightTarget>>,
    spec: &PopupBuildSpec,
    entry: &FilteredEntry,
    opt: &ComboboxOption,
    pos: usize,
    total_set_size: usize,
    row_h: f32,
    is_selected: bool,
    is_highlighted: bool,
    is_multi: bool,
) -> View {
    let td = &spec.td;
    let text_color = if opt.disabled {
        td.disabled_text
    } else if is_highlighted {
        td.hover_text
    } else {
        td.text
    };
    let desc_color = if opt.disabled {
        td.disabled_text
    } else if is_highlighted {
        td.hover_description
    } else {
        td.text_secondary
    };
    let check_color = if is_highlighted {
        td.hover_text
    } else {
        td.primary
    };

    let mut row_children: Vec<View> = Vec::with_capacity(3);

    // Reserve consistent leading icon/checkmark slot so labels align cleanly.
    let slot_size = (td.item_font.size * 1.1).round().max(14.0);
    if let Some(src) = opt.icon {
        row_children.push(
            icon(src)
                .size(td.item_font.size)
                .color(text_color)
                .build()
                .with_style(move |s| s.width(slot_size).flex_shrink(0.0).pointer_events(false))
                .a11y_hidden(true),
        );
    }

    let label_view = if spec.highlight_matches && !entry.match_ranges.is_empty() && !opt.disabled {
        let match_color = if is_highlighted {
            td.hover_text
        } else {
            td.primary
        };
        let rt =
            build_highlighted_rich_text(&opt.label, &entry.match_ranges, text_color, match_color);
        rich_label(rt)
            .font_size(td.item_font.size)
            .line_height(td.item_font.line_height)
            .truncate()
            .build()
            .with_style(|s| {
                s.min_width(0.0)
                    .overflow(Overflow::Hidden)
                    .pointer_events(false)
            })
            .a11y_hidden(true)
    } else {
        View::new()
            .text(&opt.label)
            .typography(td.item_font)
            .text_color(text_color)
            .text_overflow(TextOverflow::Ellipsis)
            .style(
                Style::new()
                    .min_width(0.0)
                    .overflow(Overflow::Hidden)
                    .pointer_events(false),
            )
            .a11y_hidden(true)
    };

    let text_block = if let Some(ref desc) = opt.description {
        let desc_view = View::new()
            .text(desc)
            .typography(td.desc_font)
            .text_color(desc_color)
            .text_overflow(TextOverflow::Ellipsis)
            .style(
                Style::new()
                    .min_width(0.0)
                    .overflow(Overflow::Hidden)
                    .pointer_events(false),
            )
            .a11y_hidden(true);
        View::new()
            .style(
                Style::new()
                    .column()
                    .flex_grow(1.0)
                    .min_width(0.0)
                    .gap(Space::Px(1.0))
                    .pointer_events(false),
            )
            .children(vec![label_view, desc_view])
    } else {
        label_view.with_style(|s| s.flex_grow(1.0))
    };
    row_children.push(text_block);

    if is_selected {
        row_children.push(
            icon(td.icons.checkmark)
                .size((td.item_font.size * 0.92).round().max(11.0))
                .color(check_color)
                .build()
                .with_style(|s| s.flex_shrink(0.0).pointer_events(false))
                .a11y_hidden(true),
        );
    }

    let mut row_style = Style::new()
        .row()
        .align(AlignItems::Center)
        .width_percent(100.0)
        .height(row_h)
        .flex_shrink(0.0)
        .padding_inline_start(Space::Px(td.item_padding))
        .padding_inline_end(Space::Px(td.item_padding))
        .gap(Space::Px(td.spacing_sm))
        .corner_radius(Radius::Px(td.item_radius));

    if is_highlighted && !opt.disabled {
        row_style = row_style.background(td.hover_bg);
    } else if is_multi && is_selected && !opt.disabled {
        row_style = row_style.background(td.selected_row_tint);
    }
    if !opt.disabled {
        row_style = row_style.cursor(CursorStyle::Pointer);
    }

    let mut row = View::new()
        .key(format!("{}-option-{}", spec.base_key, entry.index))
        .role(Role::ListItem)
        .label(&opt.label)
        .a11y_selected(is_selected)
        .a11y_disabled(opt.disabled)
        .a11y_in_set(pos + 1, total_set_size)
        .style(row_style)
        .children(row_children);

    if let Some(ref desc) = opt.description {
        row = row.a11y_description(desc);
    }

    if !opt.disabled {
        let on_commit = Rc::clone(&spec.on_commit_option);
        let idx = entry.index;
        let hl_hover = highlighted_signal.clone();
        row = row
            .on_mouse_enter(move |_| {
                let target = Some(HighlightTarget::Option(idx));
                if hl_hover.get_untracked() != target {
                    hl_hover.set(target);
                }
                EventResult::Propagate
            })
            .on_click(move || {
                on_commit(idx);
            });
    }

    row
}

#[allow(clippy::too_many_arguments)]
fn build_create_row(
    highlighted_signal: &Signal<Option<HighlightTarget>>,
    spec: &PopupBuildSpec,
    query: &str,
    pos: usize,
    total_set_size: usize,
    row_h: f32,
    is_highlighted: bool,
    is_multi: bool,
) -> View {
    let td = &spec.td;
    let label_text = if is_multi {
        format!("Add \"{query}\"")
    } else {
        format!("Use \"{query}\"")
    };
    let text_color = if is_highlighted {
        td.hover_text
    } else {
        td.primary
    };

    let mut row_style = Style::new()
        .row()
        .align(AlignItems::Center)
        .width_percent(100.0)
        .height(row_h)
        .flex_shrink(0.0)
        .padding_inline_start(Space::Px(td.item_padding))
        .padding_inline_end(Space::Px(td.item_padding))
        .gap(Space::Px(td.spacing_sm))
        .corner_radius(Radius::Px(td.item_radius))
        .cursor(CursorStyle::Pointer);
    if is_highlighted {
        row_style = row_style.background(td.hover_bg);
    }

    let on_create = Rc::clone(&spec.on_commit_custom);
    let custom_val = query.to_string();
    let hl_hover = highlighted_signal.clone();

    View::new()
        .key(format!("{}-create-custom", spec.base_key))
        .role(Role::ListItem)
        .label(&label_text)
        .a11y_in_set(pos + 1, total_set_size)
        .style(row_style)
        .on_mouse_enter(move |_| {
            let target = Some(HighlightTarget::CreateCustom);
            if hl_hover.get_untracked() != target {
                hl_hover.set(target);
            }
            EventResult::Propagate
        })
        .on_click(move || {
            on_create(custom_val.clone());
        })
        .child(
            View::new()
                .text(&label_text)
                .typography(td.item_font)
                .text_color(text_color)
                .text_overflow(TextOverflow::Ellipsis)
                .style(
                    Style::new()
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .overflow(Overflow::Hidden)
                        .pointer_events(false),
                )
                .a11y_hidden(true),
        )
}
