//! Theme Platform Abstractions — Verification Demo
//!
//! Demonstrates every variant of every theme platform abstraction from
//! `docs/completed/THEME_PLATFORM_PLAN.md`. Use this to visually confirm that all 29
//! theme properties are correctly wired end-to-end.
//!
//! # Running
//!
//! ```bash
//! cargo run --example theme_verification
//! ```
//!
//! Press ⌘D to cycle themes (Default → Frosted → Obsidian).
//! Press Q/Escape to quit.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::rc::Rc;
use std::time::Duration;

use lumina::{AlignItems, FlexDirection, Key, Modifier, Shortcut, Signal, Style, Transition, View};

use lumina_ui::layout::{divider, hstack, label, section, vstack};
use lumina_ui::theme::{DefaultTheme, Space, TextTier, Theme};
use lumina_ui::{
    ButtonOrder, ButtonVariant, ControlShape, Density, ElevationStyle, FocusIndicatorStyle,
    FrostedTheme, InteractionFeedback, ObsidianTheme, Radius, ScrollOverscroll, ScrollState,
    SeparatorStyle, TextFieldState, TextFieldVariant, ThemeContext, button, confirm_dialog, panel,
    scroll_view, text_input, with_theme,
};

/// Persistent state for widgets that need it across rebuilds.
struct DemoState {
    theme_index: Signal<usize>,
    tf_outlined: TextFieldState,
    tf_underlined: TextFieldState,
    tf_filled: TextFieldState,
    scroll_bounce: Signal<ScrollState>,
    scroll_glow: Signal<ScrollState>,
    scroll_clamp: Signal<ScrollState>,
}

impl DemoState {
    fn new() -> Self {
        Self {
            theme_index: Signal::new(0),
            tf_outlined: TextFieldState::new("Outlined"),
            tf_underlined: TextFieldState::new("Underlined"),
            tf_filled: TextFieldState::new("Filled"),
            scroll_bounce: Signal::new(ScrollState::new()),
            scroll_glow: Signal::new(ScrollState::new()),
            scroll_clamp: Signal::new(ScrollState::new()),
        }
    }
}

fn apply_theme_index(idx: usize) {
    let ctx = match idx % 3 {
        1 => ThemeContext::new(FrostedTheme::new(), FrostedTheme::new()),
        2 => ThemeContext::new(ObsidianTheme::new(), ObsidianTheme::new()),
        _ => ThemeContext::new(DefaultTheme::new(), DefaultTheme::new()),
    };
    ThemeContext::set_current(ctx);
}

fn theme_name(idx: usize) -> &'static str {
    match idx % 3 {
        1 => "Frosted",
        2 => "Obsidian",
        _ => "Default",
    }
}

fn main() {
    let state = DemoState::new();
    apply_theme_index(state.theme_index.get_untracked());

    let cycle_theme = {
        let ti = state.theme_index.clone();
        move || {
            let next = (ti.get_untracked() + 1) % 3;
            apply_theme_index(next);
            ti.set(next);
        }
    };

    lumina_ui::app("Theme Verification")
        .size(1100, 900)
        .min_size(900, 600)
        .shortcut(
            Shortcut::key_only(Key::Escape),
            "Quit",
            lumina_ui::request_close,
        )
        .shortcut(Shortcut::key_only(Key::Q), "Quit", lumina_ui::request_close)
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Cycle Theme",
            cycle_theme.clone(),
        )
        .build(move |_cx| {
            let body = scene(&state, cycle_theme.clone());
            scroll_view(body).key_prefix("theme-verify").build()
        })
        .run()
        .expect("failed to run app");
}

// =============================================================================
// Helpers
// =============================================================================

/// Creates a modified DefaultTheme seeded from the active theme's palette and
/// widget tokens (`Default`, `Frosted`, or `Obsidian`), with a specific platform
/// abstraction override applied so dark/light contrast holds across theme cycling.
fn themed(f: impl FnOnce(&mut DefaultTheme)) -> Rc<dyn Theme> {
    let active = ThemeContext::current_theme();
    let mut t = DefaultTheme::new();
    t.colors = active.colors().clone();
    t.panel = active.panel().clone();
    t.text_input = active.text_input().clone();
    t.button = active.button().clone();
    t.dialog = active.dialog();
    t.label = active.label().clone();
    t.focus_ring = active.focus_ring().clone();
    f(&mut t);
    Rc::new(t)
}

/// Wraps a widget with a small caption label above it.
fn labeled_widget(caption: &str, widget: View) -> View {
    vstack([
        label(caption)
            .tier(TextTier::Footnote)
            .color(ThemeContext::current_theme().colors().text_tertiary)
            .build(),
        widget,
    ])
    .gap(Space::Sm)
    .build()
}

// =============================================================================
// Scene
// =============================================================================

/// Top-level scene — wrapped in `scroll_view` in `main`.
fn scene(state: &DemoState, on_cycle: impl Fn() + 'static) -> View {
    let cycle_hint = Shortcut::new(Modifier::Primary, Key::D).display();
    let current = theme_name(state.theme_index.get());
    let header = hstack([
        vstack([
            label("Theme Platform Abstractions").title().build(),
            label(format!(
                "Verification demo — every variant of every abstraction ({current}). Press {cycle_hint} to cycle themes."
            ))
            .caption()
            .build(),
        ])
        .gap(Space::Xs)
        .build(),
        lumina_ui::layout::spacer().build(),
        button(format!("Theme: {current}"))
            .variant(ButtonVariant::Secondary)
            .build()
            .on_click(on_cycle),
    ])
    .align(AlignItems::Center)
    .build();

    vstack([
        header,
        divider().build(),
        interaction_feedback_section(),
        divider().build(),
        control_shape_section(),
        divider().build(),
        elevation_style_section(),
        divider().build(),
        text_field_variant_section(state),
        divider().build(),
        focus_indicator_section(),
        divider().build(),
        gradient_strength_section(),
        divider().build(),
        density_section(),
        divider().build(),
        button_order_section(),
        divider().build(),
        separator_style_section(),
        divider().build(),
        type_scale_section(),
        divider().build(),
        motion_profile_section(),
        divider().build(),
        scroll_overscroll_section(state),
        divider().build(),
        highlight_inset_section(),
    ])
    .gap(Space::Lg)
    .padding(Space::Xxl)
    .build()
}

// =============================================================================
// Section: InteractionFeedback
// =============================================================================

fn interaction_feedback_section() -> View {
    let tint = themed(|t| t.interaction_feedback = InteractionFeedback::Tint);
    let scale = themed(|t| t.interaction_feedback = InteractionFeedback::Scale { factor: 0.95 });
    let ripple = themed(|t| t.interaction_feedback = InteractionFeedback::Ripple);
    let reveal = themed(|t| t.interaction_feedback = InteractionFeedback::Reveal);
    let none = themed(|t| t.interaction_feedback = InteractionFeedback::None);

    vstack([
        section("InteractionFeedback").build(),
        label("Hover and click each button — Tint darkens, Scale shrinks, Ripple splashes, Reveal glows, None is inert.")
            .caption()
            .build(),
        hstack([
            labeled_widget("Tint (default)", with_theme(tint, || button("Tint").build())),
            labeled_widget("Scale (0.95)", with_theme(scale, || button("Scale").build())),
            labeled_widget("Ripple", with_theme(ripple, || button("Ripple").build())),
            labeled_widget("Reveal", with_theme(reveal, || button("Reveal").build())),
            labeled_widget("None", with_theme(none, || button("None").build())),
        ])
        .gap(Space::Lg)
        .build(),
    ])
    .build()
}

// =============================================================================
// Section: ControlShape
// =============================================================================

fn control_shape_section() -> View {
    let rounded = themed(|t| t.control_shape = ControlShape::Rounded { radius: 8.0 });
    let pill = themed(|t| t.control_shape = ControlShape::Pill);
    let sharp = themed(|t| t.control_shape = ControlShape::Sharp);
    let squircle = themed(|t| t.control_shape = ControlShape::Squircle { radius: 8.0 });

    vstack([
        section("ControlShape").build(),
        hstack([
            labeled_widget(
                "Rounded (8px)",
                with_theme(rounded, || button("Rounded").build()),
            ),
            labeled_widget("Pill", with_theme(pill, || button("Pill").build())),
            labeled_widget("Sharp", with_theme(sharp, || button("Sharp").build())),
            labeled_widget(
                "Squircle",
                with_theme(squircle, || button("Squircle").build()),
            ),
        ])
        .gap(Space::Lg)
        .build(),
    ])
    .build()
}

// =============================================================================
// Section: ElevationStyle
// =============================================================================

fn elevation_style_section() -> View {
    let shadow = themed(|t| t.elevation_style = ElevationStyle::Shadow);
    let tonal = themed(|t| t.elevation_style = ElevationStyle::Tonal);
    let blur = themed(|t| t.elevation_style = ElevationStyle::Blur);
    let flat = themed(|t| t.elevation_style = ElevationStyle::Flat);

    let panel_card = |text: &str| {
        let text_color = ThemeContext::current_theme().colors().text;
        panel().build(vec![
            View::new()
                .text(text)
                .text_tier(TextTier::Body)
                .text_color(text_color),
        ])
    };

    vstack([
        section("ElevationStyle").build(),
        hstack([
            labeled_widget("Shadow", with_theme(shadow, || panel_card("Shadow"))),
            labeled_widget("Tonal (M3)", with_theme(tonal, || panel_card("Tonal"))),
            labeled_widget("Blur", with_theme(blur, || panel_card("Blur"))),
            labeled_widget("Flat", with_theme(flat, || panel_card("Flat"))),
        ])
        .gap(Space::Lg)
        .build(),
    ])
    .build()
}

// =============================================================================
// Section: TextFieldVariant
// =============================================================================

fn text_field_variant_section(state: &DemoState) -> View {
    let outlined = themed(|t| t.text_field_variant = TextFieldVariant::Outlined);
    let underlined = themed(|t| t.text_field_variant = TextFieldVariant::Underlined);
    let filled = themed(|t| t.text_field_variant = TextFieldVariant::Filled);

    vstack([
        section("TextFieldVariant").build(),
        hstack([
            labeled_widget(
                "Outlined",
                with_theme(outlined, || {
                    text_input(&state.tf_outlined)
                        .key("tf-outlined")
                        .min_width(120.0)
                        .build()
                }),
            ),
            labeled_widget(
                "Underlined",
                with_theme(underlined, || {
                    text_input(&state.tf_underlined)
                        .key("tf-underlined")
                        .min_width(120.0)
                        .build()
                }),
            ),
            labeled_widget(
                "Filled",
                with_theme(filled, || {
                    text_input(&state.tf_filled)
                        .key("tf-filled")
                        .min_width(120.0)
                        .build()
                }),
            ),
        ])
        .gap(Space::Lg)
        .build(),
    ])
    .build()
}

// =============================================================================
// Section: FocusIndicatorStyle
// =============================================================================

fn focus_indicator_section() -> View {
    let ring = themed(|t| t.focus_ring.style = FocusIndicatorStyle::Ring);
    let underline = themed(|t| t.focus_ring.style = FocusIndicatorStyle::Underline);

    vstack([
        section("FocusIndicatorStyle").build(),
        label("Both buttons rendered with focused=true.")
            .caption()
            .build(),
        hstack([
            labeled_widget(
                "Ring",
                with_theme(ring, || button("Ring Focus").focused(true).build()),
            ),
            labeled_widget(
                "Underline (Breeze)",
                with_theme(underline, || {
                    button("Underline Focus").focused(true).build()
                }),
            ),
        ])
        .gap(Space::Lg)
        .build(),
    ])
    .build()
}

// =============================================================================
// Section: gradient_strength
// =============================================================================

fn gradient_strength_section() -> View {
    let flat = themed(|t| t.button.gradient_strength = 0.0);
    let gradient = themed(|t| t.button.gradient_strength = 0.08);

    vstack([
        section("ButtonTheme::gradient_strength").build(),
        hstack([
            labeled_widget(
                "Flat (0.0)",
                with_theme(Rc::clone(&flat), || button("Flat Button").build()),
            ),
            labeled_widget(
                "Gradient (0.08)",
                with_theme(Rc::clone(&gradient), || button("Gradient Button").build()),
            ),
            labeled_widget(
                "Secondary Flat",
                with_theme(flat, || {
                    button("Secondary")
                        .variant(ButtonVariant::Secondary)
                        .build()
                }),
            ),
            labeled_widget(
                "Secondary Gradient",
                with_theme(gradient, || {
                    button("Secondary")
                        .variant(ButtonVariant::Secondary)
                        .build()
                }),
            ),
        ])
        .gap(Space::Lg)
        .build(),
    ])
    .build()
}

// =============================================================================
// Section: Density
// =============================================================================

fn density_section() -> View {
    let compact = themed(|t| {
        t.density = Density {
            scale: 0.8,
            ..Density::default()
        }
    });
    let normal = themed(|_| {});
    let spacious = themed(|t| {
        t.density = Density {
            scale: 1.2,
            ..Density::default()
        }
    });

    vstack([
        section("Density").build(),
        label("Same button at different density scales.")
            .caption()
            .build(),
        hstack([
            labeled_widget(
                "Compact (0.8x)",
                with_theme(compact, || button("Compact").build()),
            ),
            labeled_widget(
                "Normal (1.0x)",
                with_theme(normal, || button("Normal").build()),
            ),
            labeled_widget(
                "Spacious (1.2x)",
                with_theme(spacious, || button("Spacious").build()),
            ),
        ])
        .gap(Space::Lg)
        .build(),
    ])
    .build()
}

// =============================================================================
// Section: ButtonOrder
// =============================================================================

fn button_order_section() -> View {
    let trailing = themed(|t| t.button_order = ButtonOrder::ConfirmTrailing);
    let leading = themed(|t| t.button_order = ButtonOrder::ConfirmLeading);
    let stacked = themed(|t| t.button_order = ButtonOrder::Stacked);

    vstack([
        section("ButtonOrder").build(),
        label("Dialog button placement varies by platform convention.")
            .caption()
            .build(),
        hstack([
            labeled_widget(
                "ConfirmTrailing (macOS)",
                with_theme(trailing, || {
                    confirm_dialog("Delete?", "This cannot be undone.")
                        .confirm_label("Delete")
                        .danger(true)
                        .build()
                }),
            ),
            labeled_widget(
                "ConfirmLeading (Windows)",
                with_theme(leading, || {
                    confirm_dialog("Delete?", "This cannot be undone.")
                        .confirm_label("Delete")
                        .danger(true)
                        .build()
                }),
            ),
            labeled_widget(
                "Stacked (iOS)",
                with_theme(stacked, || {
                    confirm_dialog("Delete?", "This cannot be undone.")
                        .confirm_label("Delete")
                        .danger(true)
                        .build()
                }),
            ),
        ])
        .gap(Space::Lg)
        .align(AlignItems::Start)
        .build(),
    ])
    .build()
}

// =============================================================================
// Section: SeparatorStyle
// =============================================================================

fn separator_style_section() -> View {
    let colors = ThemeContext::current_theme().colors().clone();
    let items = ["Inbox", "Sent", "Drafts", "Archive"];

    let make_list = |sep: SeparatorStyle, label_text: &str| -> View {
        let mut rows: Vec<View> = Vec::new();
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                match &sep {
                    SeparatorStyle::FullWidth => {
                        rows.push(
                            View::new().style(
                                Style::new()
                                    .height(1.0)
                                    .width_percent(100.0)
                                    .background(colors.divider),
                            ),
                        );
                    }
                    SeparatorStyle::Inset { leading } => {
                        rows.push(
                            View::new().style(
                                Style::new()
                                    .height(1.0)
                                    .width_percent(100.0)
                                    .margin_left(*leading)
                                    .background(colors.divider),
                            ),
                        );
                    }
                    SeparatorStyle::None => {}
                    _ => {}
                }
            }
            rows.push(
                View::new()
                    .text(*item)
                    .text_tier(TextTier::Body)
                    .text_color(colors.text)
                    .style(Style::new().padding(Space::Md)),
            );
        }
        labeled_widget(
            label_text,
            View::new()
                .style(
                    Style::new()
                        .flex_direction(FlexDirection::Column)
                        .width(160.0)
                        .background(colors.surface)
                        .corner_radius(Radius::Md)
                        .border(1.0, colors.border),
                )
                .children(rows),
        )
    };

    vstack([
        section("SeparatorStyle").build(),
        hstack([
            make_list(SeparatorStyle::FullWidth, "FullWidth"),
            make_list(SeparatorStyle::Inset { leading: 16.0 }, "Inset (16px)"),
            make_list(SeparatorStyle::None, "None"),
        ])
        .gap(Space::Lg)
        .build(),
    ])
    .build()
}

// =============================================================================
// Section: TypeScale
// =============================================================================

fn type_scale_section() -> View {
    vstack([
        section("TypeScale").build(),
        label("Font weights from TypeScale: heading (600), label (500), body (400).")
            .caption()
            .build(),
        hstack([
            labeled_widget(
                "Heading (SemiBold)",
                label("The quick brown fox").heading().build(),
            ),
            labeled_widget(
                "Label (Medium)",
                label("The quick brown fox").subheading().build(),
            ),
            labeled_widget(
                "Body (Regular)",
                label("The quick brown fox").body().build(),
            ),
        ])
        .gap(Space::Xl)
        .build(),
    ])
    .build()
}

// =============================================================================
// Section: MotionProfile
// =============================================================================

fn motion_profile_section() -> View {
    // Motion is ambient: the app runner installs the current theme's
    // `motion_profile().transition()` as the renderer default, so a widget's
    // `.theme()` carries colors, shape and type but not motion. A view that
    // must move differently says so itself with `.transition()`.
    vstack([
        section("MotionProfile").build(),
        label("Hover to compare: the first two override the ambient spring, the third follows the theme.")
            .caption()
            .build(),
        hstack([
            labeled_widget(
                "Snappy (0.15s, 1.0)",
                button("Snappy")
                    .build()
                    .transition(Transition::response(Duration::from_millis(150), 1.0)),
            ),
            labeled_widget(
                "Gentle (0.5s, 0.7)",
                button("Gentle")
                    .build()
                    .transition(Transition::response(Duration::from_millis(500), 0.7)),
            ),
            labeled_widget("Theme default", button("Ambient").build()),
        ])
        .gap(Space::Lg)
        .build(),
    ])
    .build()
}

// =============================================================================
// Section: ScrollOverscroll
// =============================================================================

fn scroll_overscroll_section(state: &DemoState) -> View {
    let colors = ThemeContext::current_theme().colors().clone();

    let make_scroll_content = || -> View {
        let mut items = Vec::new();
        for i in 0..20 {
            items.push(
                View::new()
                    .text(format!("Item {}", i + 1))
                    .text_tier(TextTier::Body)
                    .text_color(colors.text)
                    .style(Style::new().padding(Space::Md).padding_left(Space::Lg)),
            );
        }
        View::new()
            .style(Style::new().flex_direction(FlexDirection::Column))
            .children(items)
    };

    let make_scroll_box = |mode: ScrollOverscroll, sig: &Signal<ScrollState>, prefix: &str| {
        let surface = colors.surface;
        let border = colors.border;
        scroll_view(make_scroll_content())
            .scroll(sig)
            .key_prefix(prefix)
            .overscroll(mode)
            .viewport_height(150.0)
            .build()
            .with_style(move |s| {
                s.width(180.0)
                    .background(surface)
                    .corner_radius(Radius::Md)
                    .border(1.0, border)
            })
    };

    vstack([
        section("ScrollOverscroll").build(),
        label("Scroll past the edges to see different overscroll behaviors.")
            .caption()
            .build(),
        hstack([
            labeled_widget(
                "Bounce (iOS)",
                make_scroll_box(
                    ScrollOverscroll::Bounce,
                    &state.scroll_bounce,
                    "overscroll-bounce",
                ),
            ),
            labeled_widget(
                "Glow (Android)",
                make_scroll_box(
                    ScrollOverscroll::Glow,
                    &state.scroll_glow,
                    "overscroll-glow",
                ),
            ),
            labeled_widget(
                "Clamp (Windows)",
                make_scroll_box(
                    ScrollOverscroll::Clamp,
                    &state.scroll_clamp,
                    "overscroll-clamp",
                ),
            ),
        ])
        .gap(Space::Lg)
        .align(AlignItems::Start)
        .build(),
    ])
    .build()
}

// =============================================================================
// Section: highlight_inset
// =============================================================================

fn highlight_inset_section() -> View {
    let colors = ThemeContext::current_theme().colors().clone();
    let items = ["Messages", "Calendar", "Photos", "Settings"];

    let make_list = |inset: f32, radius: f32, label_text: &str| -> View {
        let mut rows = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let is_selected = i == 1;
            let mut row_style = Style::new()
                .flex_direction(FlexDirection::Row)
                .align(AlignItems::Center)
                .padding(Space::Md)
                .padding_left(Space::Px(12.0 - inset))
                .margin_left(inset)
                .margin_right(inset)
                .corner_radius(Radius::Px(radius));

            if is_selected {
                row_style = row_style.background(colors.selection);
            }

            rows.push(
                View::new()
                    .text(*item)
                    .text_tier(TextTier::Body)
                    .text_color(colors.text)
                    .style(row_style),
            );
        }
        labeled_widget(
            label_text,
            View::new()
                .style(
                    Style::new()
                        .flex_direction(FlexDirection::Column)
                        .width(180.0)
                        .padding_top(Space::Sm)
                        .padding_bottom(Space::Sm)
                        .background(colors.surface)
                        .corner_radius(Radius::Md)
                        .border(1.0, colors.border),
                )
                .children(rows),
        )
    };

    vstack([
        section("ListTheme::highlight_inset").build(),
        label("Second item is selected in each list.")
            .caption()
            .build(),
        hstack([
            make_list(0.0, 0.0, "Full-bleed (0px)"),
            make_list(4.0, 6.0, "Inset pill (4px, r=6)"),
        ])
        .gap(Space::Lg)
        .build(),
    ])
    .build()
}
