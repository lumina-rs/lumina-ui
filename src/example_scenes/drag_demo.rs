//! Scene function for `examples/drag_demo.rs`.

use lumina::{Color, ColorScheme, CursorStyle, DragData, EventResult, Signal, Style, View};

use crate::layout::{hstack, label, vstack};
use crate::theme::{FrostedTheme, ObsidianTheme, Theme, ThemeContext};
use crate::widgets::{drag_preview, draggable, drop_zone};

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

fn make_card(
    name: &'static str,
    color: Color,
    last_source: &Signal<Option<CardPayload>>,
) -> View {
    let content = View::new()
        .text(name)
        .font_size(14.0)
        .text_color(Color::WHITE)
        .text_centered()
        .style(
            Style::new()
                .width(110.0)
                .height(64.0)
                .background(color)
                .corner_radius(10.0)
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

fn make_slot(
    index: usize,
    filled: &Signal<Vec<Option<CardPayload>>>,
    is_dark: bool,
) -> View {
    let slots = filled.get();
    let fill = slots.get(index).and_then(|s| s.clone());

    let (bg, border, text_color, slot_text) = if let Some(ref card) = fill {
        (card.color, card.color, Color::WHITE, card.name)
    } else if is_dark {
        (
            Color::hex(0x1E293B),
            Color::hex(0x334155),
            Color::hex(0x64748B),
            "Drop here",
        )
    } else {
        (
            Color::hex(0xF1F5F9),
            Color::hex(0xE2E8F0),
            Color::hex(0x94A3B8),
            "Drop here",
        )
    };

    let content = View::new()
        .text(slot_text)
        .font_size(13.0)
        .text_color(text_color)
        .text_centered()
        .style(
            Style::new()
                .width(110.0)
                .height(64.0)
                .background(bg)
                .corner_radius(10.0)
                .border(if fill.is_some() { 0.0 } else { 1.5 }, border),
        );

    let filled_sig = filled.clone();
    let mut zone = drop_zone(content)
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
        });

    if is_dark {
        zone = zone.dark();
    }

    zone.build()
}

fn make_preview(
    drag_pos: &Signal<Option<[f32; 2]>>,
    last_source: &Signal<Option<CardPayload>>,
    is_dark: bool,
) -> View {
    let card = last_source.get();
    let preview_color = card
        .as_ref()
        .map(|c| c.color)
        .unwrap_or(Color::hex(0x6366F1));
    let preview_name = card.as_ref().map(|c| c.name).unwrap_or("?");

    let preview_content = View::new()
        .text(preview_name)
        .font_size(13.0)
        .text_color(Color::WHITE)
        .text_centered()
        .style(
            Style::new()
                .width(90.0)
                .height(52.0)
                .background(preview_color.with_alpha(0.85))
                .corner_radius(8.0)
                .shadow(12.0, Color::BLACK.with_alpha(0.35), [0.0, 6.0]),
        );

    let mut preview = drag_preview(drag_pos).content(preview_content);
    if is_dark {
        preview = preview.dark();
    }
    preview.build()
}

/// Builds the drag demo view.
pub fn scene(
    dark: bool,
    slots: &Signal<Vec<Option<CardPayload>>>,
    drag_pos: &Signal<Option<[f32; 2]>>,
    last_source: &Signal<Option<CardPayload>>,
) -> View {
    let theme: Box<dyn Theme> = if dark {
        Box::new(ObsidianTheme::new())
    } else {
        Box::new(FrostedTheme::new())
    };
    let ctx = ThemeContext::from_boxed(
        Box::new(FrostedTheme::new()),
        Box::new(ObsidianTheme::new()),
    );
    if dark {
        ctx.apply_color_scheme(ColorScheme::Dark);
    } else {
        ctx.apply_color_scheme(ColorScheme::Light);
    }
    ThemeContext::set_current(ctx);

    let colors = theme.colors();
    let bg = colors.background;
    let text = colors.text;
    let text_sec = colors.text_secondary;

    // Source cards
    let cards: Vec<View> = CARDS
        .iter()
        .map(|(name, hex)| make_card(name, Color::hex(*hex), last_source))
        .collect();

    // Drop slots
    let slot_views: Vec<View> = (0..5)
        .map(|i| make_slot(i, slots, dark))
        .collect();

    // Preview overlay
    let preview = make_preview(drag_pos, last_source, dark);

    View::new()
        .style(
            Style::new()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(bg),
        )
        .children([
            vstack([
                label("Drag & Drop Demo")
                    .font_size(22.0)
                    .color(text)
                    .build(),
                label("Drag cards into the slots below. Press D for dark mode, R to reset.")
                    .font_size(13.0)
                    .color(text_sec)
                    .build(),
                View::new().style(Style::new().height(20.0)),
                label("Source Cards")
                    .font_size(11.0)
                    .color(text_sec)
                    .build(),
                hstack(cards).gap(12.0).center().build(),
                View::new().style(Style::new().height(24.0)),
                label("Drop Slots")
                    .font_size(11.0)
                    .color(text_sec)
                    .build(),
                hstack(slot_views).gap(12.0).center().build(),
            ])
            .gap(6.0)
            .center()
            .padding(32.0)
            .build(),
            preview,
        ])
}
