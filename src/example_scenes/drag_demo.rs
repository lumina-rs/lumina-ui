//! Scene function for `examples/drag_demo.rs`.

use lumina::{
    AlignItems, Color, CursorStyle, DragData, EventResult, Key, Modifier, Radius, Role, Shortcut,
    Signal, Style, View,
};

use crate::WidgetIcons;
use crate::layout::{hstack, label, section, spacer, vstack};
use crate::theme::{Space, TextTier, ThemeContext};
use crate::widgets::{ButtonVariant, button, drag_preview, draggable, drop_zone};

// =============================================================================
// Payload type
// =============================================================================

/// Drag payload for the drag demo cards.
#[derive(Debug, Clone, PartialEq)]
pub struct CardPayload {
    /// Display name.
    pub name: &'static str,
    /// Card color.
    pub color: Color,
}

/// Source card data: (name, hex color).
pub const CARDS: &[(&str, u32)] = &[
    ("Red", 0xEF4444),
    ("Green", 0x22C55E),
    ("Blue", 0x3B82F6),
    ("Purple", 0xA855F7),
    ("Orange", 0xF97316),
];

// =============================================================================
// UI builders
// =============================================================================

fn make_card(name: &'static str, color: Color, last_source: &Signal<Option<CardPayload>>) -> View {
    let content = View::new()
        .text(name)
        .text_tier(TextTier::Body)
        .text_color(Color::WHITE)
        .text_centered()
        .role(Role::Button)
        .label(format!("{name} card"))
        .style(
            Style::new()
                .width(110.0)
                .height(64.0)
                .background(color)
                .corner_radius(Radius::Lg)
                .shadow(6.0, Color::BLACK.with_alpha(0.25), [0.0, 3.0])
                .cursor(CursorStyle::Grab),
        );

    let payload = CardPayload { name, color };
    let last = last_source.clone();
    draggable(content, DragData::new(payload.clone()))
        .on_start(move |_| {
            last.set(Some(payload.clone()));
            EventResult::Consume
        })
        .build()
}

fn make_slot(index: usize, filled: &Signal<Vec<Option<CardPayload>>>) -> View {
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();

    let slots = filled.get();
    let fill = slots.get(index).and_then(|s| s.clone());

    let (bg, border, text_color, slot_text) = if let Some(ref card) = fill {
        (card.color, card.color, Color::WHITE, card.name)
    } else {
        (
            colors.surface,
            colors.border,
            colors.text_secondary,
            "Drop here",
        )
    };

    let content = View::new()
        .text(slot_text)
        .text_tier(TextTier::Body)
        .text_color(text_color)
        .text_centered()
        .role(Role::Group)
        .label(format!("Drop slot {}", index + 1))
        .style(
            Style::new()
                .width(110.0)
                .height(64.0)
                .background(bg)
                .corner_radius(Radius::Lg)
                .border(if fill.is_some() { 0.0 } else { 1.5 }, border),
        );

    let filled_sig = filled.clone();
    drop_zone(content)
        .accepts::<CardPayload>()
        .on_drop(move |data, _x, _y| {
            if let Some(card) = data.get::<CardPayload>() {
                filled_sig.update(|slots| {
                    if let Some(slot) = slots.get_mut(index) {
                        *slot = Some(card.clone());
                    }
                });
            }
            EventResult::Consume
        })
        .build()
}

fn make_preview(
    drag_pos: &Signal<Option<[f32; 2]>>,
    last_source: &Signal<Option<CardPayload>>,
) -> View {
    let fallback = ThemeContext::current_theme().colors().primary;
    let card = last_source.get();
    let preview_color = card.as_ref().map(|c| c.color).unwrap_or(fallback);
    let preview_name = card.as_ref().map(|c| c.name).unwrap_or("?");

    let preview_content = View::new()
        .text(preview_name)
        .text_tier(TextTier::Body)
        .text_color(Color::WHITE)
        .text_centered()
        .style(
            Style::new()
                .width(90.0)
                .height(52.0)
                .background(preview_color.with_alpha(0.85))
                .corner_radius(Radius::Lg)
                .shadow(12.0, Color::BLACK.with_alpha(0.35), [0.0, 6.0]),
        );

    drag_preview(drag_pos).content(preview_content).build()
}

/// Builds the drag demo view.
pub fn scene(
    slots: &Signal<Vec<Option<CardPayload>>>,
    drag_pos: &Signal<Option<[f32; 2]>>,
    last_source: &Signal<Option<CardPayload>>,
) -> View {
    let dark = ThemeContext::current_theme()
        .colors()
        .background
        .luminance()
        < 0.5;
    let cards: Vec<View> = CARDS
        .iter()
        .map(|(name, hex)| make_card(name, Color::hex(*hex), last_source))
        .collect();

    let slot_views: Vec<View> = (0..5).map(|i| make_slot(i, slots)).collect();

    let preview = make_preview(drag_pos, last_source);
    let theme_key = Shortcut::new(Modifier::Primary, Key::D).display();

    let reset_btn = button("Reset Slots")
        .variant(ButtonVariant::Secondary)
        .build()
        .on_click({
            let slots = slots.clone();
            move || slots.set(vec![None; 5])
        });

    let theme_btn = button(if dark { "Light" } else { "Dark" })
        .variant(ButtonVariant::Secondary)
        .icon(WidgetIcons::pick_or(|i| i.palette, '*'))
        .build()
        .on_click(crate::toggle_color_scheme);

    let header = hstack([
        vstack([
            label("Drag & Drop Demo").title().build(),
            label(format!(
                "Drag cards into the slots below · {theme_key}: Toggle theme · R: Reset · Esc: Quit"
            ))
            .caption()
            .build(),
        ])
        .gap(Space::Xs)
        .build(),
        spacer().build(),
        hstack([reset_btn, theme_btn]).gap(Space::Sm).build(),
    ])
    .align(AlignItems::Center)
    .build()
    .with_style(|s| s.width_percent(100.0));

    View::new().style(Style::new().center()).children([
        vstack([
            header,
            vstack([
                section("Source Cards").build(),
                hstack(cards).gap(Space::Lg).center().build(),
            ])
            .gap(Space::Sm)
            .build(),
            vstack([
                section("Drop Slots").build(),
                hstack(slot_views).gap(Space::Lg).center().build(),
            ])
            .gap(Space::Sm)
            .build(),
        ])
        .gap(Space::Xl)
        .center()
        .padding(Space::Xxl)
        .build(),
        preview,
    ])
}
