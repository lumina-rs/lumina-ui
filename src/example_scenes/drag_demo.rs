//! Scene function for `examples/drag_demo.rs`.

use lumina::{Color, ColorScheme, CursorStyle, DragData, EventResult, Signal, Style, View};

use crate::layout::{hstack, label, section, vstack};
use crate::theme::{FrostedTheme, ObsidianTheme, Space, StyledText, TextTier, ThemeContext};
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

fn make_card(name: &'static str, color: Color, last_source: &Signal<Option<CardPayload>>) -> View {
    let theme = ThemeContext::current_theme();
    let radii = theme.radii();

    let content = View::new()
        .text(name)
        .text_tier(TextTier::Body)
        .text_color(Color::WHITE)
        .text_centered()
        .style(
            Style::new()
                .width(110.0)
                .height(64.0)
                .background(color)
                .corner_radius(radii.lg)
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

fn make_slot(index: usize, filled: &Signal<Vec<Option<CardPayload>>>, is_dark: bool) -> View {
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();
    let radii = theme.radii();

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
        .style(
            Style::new()
                .width(110.0)
                .height(64.0)
                .background(bg)
                .corner_radius(radii.lg)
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
    let theme = ThemeContext::current_theme();
    let radii = theme.radii();

    let card = last_source.get();
    let preview_color = card
        .as_ref()
        .map(|c| c.color)
        .unwrap_or(Color::hex(0x6366F1));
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
                .corner_radius(radii.lg)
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

    let theme = ThemeContext::current_theme();
    let bg = theme.colors().background;

    let cards: Vec<View> = CARDS
        .iter()
        .map(|(name, hex)| make_card(name, Color::hex(*hex), last_source))
        .collect();

    let slot_views: Vec<View> = (0..5).map(|i| make_slot(i, slots, dark)).collect();

    let preview = make_preview(drag_pos, last_source, dark);

    View::new()
        .style(
            Style::new()
                .width_percent(100.0)
                .height_percent(100.0)
                .background(bg)
                .center(),
        )
        .children([
            vstack([
                label("Drag & Drop Demo").title().build(),
                label(
                    "Drag cards into the slots below. Press \u{2318}D for dark mode, R to reset.",
                )
                .caption()
                .build(),
                View::new().style(Style::new().height(20.0)),
                section("Source Cards").build(),
                hstack(cards).gap(Space::Lg).center().build(),
                View::new().style(Style::new().height(24.0)),
                section("Drop Slots").build(),
                hstack(slot_views).gap(Space::Lg).center().build(),
            ])
            .gap(Space::Md)
            .center()
            .padding(Space::Xxl)
            .build(),
            preview,
        ])
}
