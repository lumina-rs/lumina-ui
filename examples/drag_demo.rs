//! Drag and Drop Demo
//!
//! Demonstrates lumina-ui's drag-and-drop convenience layer:
//! - `draggable()` builder for drag sources with theme styling
//! - `drop_zone()` builder for drop targets with highlight feedback
//! - `drag_preview()` for floating cursor-tracking ghost images
//! - `on_frame()` to read drag position from ViewTree each frame
//! - Dark/light theme switching
//!
//! # Running
//!
//! ```bash
//! cargo run --example drag_demo
//! ```
//!
//! # Controls
//!
//! - **Mouse**: Drag colored cards from the top row into the slots below
//! - **D**: Toggle dark/light mode
//! - **R**: Reset all slots
//! - **Escape**: Quit

use lumina::{Color, ColorScheme, CursorStyle, DragData, EventResult, Signal, Style, View};
use lumina_ui::layout::{hstack, label, vstack};
use lumina_ui::theme::{FrostedTheme, ObsidianTheme, Theme, ThemeContext};
use lumina_ui::widgets::{drag_preview, draggable, drop_zone};

use winit::keyboard::KeyCode;

// =============================================================================
// Payload type
// =============================================================================

#[derive(Debug, Clone, PartialEq)]
struct CardPayload {
    name: &'static str,
    color: Color,
}

// =============================================================================
// Cards data
// =============================================================================

const CARDS: &[(&str, u32)] = &[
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
    let preview_name = card
        .as_ref()
        .map(|c| c.name)
        .unwrap_or("?");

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

fn build_ui(
    is_dark: bool,
    slots: &Signal<Vec<Option<CardPayload>>>,
    drag_pos: &Signal<Option<[f32; 2]>>,
    last_source: &Signal<Option<CardPayload>>,
) -> View {
    let theme: Box<dyn Theme> = if is_dark {
        Box::new(ObsidianTheme::new())
    } else {
        Box::new(FrostedTheme::new())
    };
    let ctx = ThemeContext::from_boxed(
        Box::new(FrostedTheme::new()),
        Box::new(ObsidianTheme::new()),
    );
    if is_dark {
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
        .map(|i| make_slot(i, slots, is_dark))
        .collect();

    // Preview overlay (positioned absolutely, tracks drag cursor)
    let preview = make_preview(drag_pos, last_source, is_dark);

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

// =============================================================================
// Main
// =============================================================================

fn main() {
    let dark_mode = Signal::new(ColorScheme::detect().is_dark());
    let slots: Signal<Vec<Option<CardPayload>>> = Signal::new(vec![None; 5]);
    let drag_pos: Signal<Option<[f32; 2]>> = Signal::new(None);
    let last_source: Signal<Option<CardPayload>> = Signal::new(None);

    lumina_ui::app("Drag & Drop Demo — lumina-ui")
        .size(740, 420)
        .min_size(500, 350)
        .global_shortcut(KeyCode::Escape, || std::process::exit(0))
        .shortcut(KeyCode::KeyD, {
            let dark_mode = dark_mode.clone();
            move || dark_mode.update(|d| *d = !*d)
        })
        .shortcut(KeyCode::KeyR, {
            let slots = slots.clone();
            move || slots.set(vec![None; 5])
        })
        .on_frame({
            let drag_pos = drag_pos.clone();
            move |tree| {
                drag_pos.set(tree.drag_position());
            }
        })
        .build({
            let dark_mode = dark_mode.clone();
            let slots = slots.clone();
            let drag_pos = drag_pos.clone();
            let last_source = last_source.clone();
            move |_ctx: &lumina_ui::AppContext| {
                let is_dark = dark_mode.get();
                build_ui(is_dark, &slots, &drag_pos, &last_source)
            }
        })
        .run();
}
