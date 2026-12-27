//! Multi-window reactive workspace demo.
//!
//! Opens two side-by-side windows at startup — a primary **Workspace** window
//! and a secondary **Live Inspector** window — backed by shared [`Signal`]s.
//! Edits, counter changes, toggles, and theme switches made in either window
//! synchronize immediately across every open window while each window keeps
//! its own isolated `viewport()`, overlays, focus, and scroll state.
//!
//! Includes controls to open a dynamic third **Scratchpad** window via
//! [`AppContext::open_window`], focus or close windows via
//! [`AppContext::focus_window`] / [`AppContext::close_window`], and test
//! per-window `on_close` veto guards.
//!
//! ```bash
//! cargo ex multi_window_demo
//! ```

use lumina::{AlignItems, Signal, Space, View, clone};
use lumina_ui::layout::section;
use lumina_ui::prelude::*;
use lumina_ui::theme::{EmberTheme, FrostedTheme, ObsidianTheme, SolsticeTheme, ThemeContext};
use lumina_ui::{ClosePolicy, WindowId, WindowSpec};

#[derive(Clone)]
struct WorkspaceState {
    document_title: TextFieldState,
    notes: TextFieldState,
    counter: Signal<i32>,
    theme_preset: Signal<usize>,
    show_metrics: Signal<bool>,
    lock_inspector: Signal<bool>,
    inspector_veto_notice: Signal<bool>,
    inspector_id: Signal<Option<WindowId>>,
    scratchpad_id: Signal<Option<WindowId>>,
}

impl WorkspaceState {
    fn new() -> Self {
        Self {
            document_title: TextFieldState::new("Lumina 0.4 Native OS Parity"),
            notes: TextFieldState::new(
                "Type in either the Workspace or a Scratchpad window.\n\
                 Both windows subscribe to the same reactive signals while\n\
                 keeping independent viewports, scroll offsets, and focus.",
            ),
            counter: Signal::new(3),
            theme_preset: Signal::new(0),
            show_metrics: Signal::new(true),
            lock_inspector: Signal::new(false),
            inspector_veto_notice: Signal::new(false),
            inspector_id: Signal::new(None),
            scratchpad_id: Signal::new(None),
        }
    }

    fn apply_theme(&self, index: usize) {
        self.theme_preset.set(index);
        match index {
            0 => ThemeContext::set_current(ThemeContext::system()),
            1 => ThemeContext::set_current(ThemeContext::new(
                FrostedTheme::new(),
                FrostedTheme::new(),
            )),
            2 => ThemeContext::set_current(ThemeContext::new(
                ObsidianTheme::new(),
                ObsidianTheme::new(),
            )),
            3 => ThemeContext::set_current(ThemeContext::new(
                SolsticeTheme::new(),
                SolsticeTheme::new(),
            )),
            _ => ThemeContext::set_current(ThemeContext::new(EmberTheme::new(), EmberTheme::new())),
        }
    }
}

fn size_class_label(class: SizeClass) -> &'static str {
    match class {
        SizeClass::Compact => "Compact",
        SizeClass::Regular => "Regular",
        SizeClass::Expanded => "Expanded",
    }
}

fn open_inspector_window(cx: &AppContext, state: &WorkspaceState) {
    if let Some(existing) = state.inspector_id.get_untracked()
        && cx.is_window_open(existing)
    {
        cx.focus_window(existing);
        return;
    }
    let st = state.clone();
    let lock = state.lock_inspector.clone();
    let veto = state.inspector_veto_notice.clone();
    let id = cx.open_window(
        WindowSpec::new("Live Inspector")
            .size(420, 520)
            .min_size(340, 400)
            .position(748, 100)
            .on_close(move || {
                if lock.get_untracked() {
                    veto.set(true);
                    false
                } else {
                    veto.set(false);
                    true
                }
            }),
        move |win_cx| build_inspector(win_cx, &st),
    );
    state.inspector_id.set(Some(id));
}

fn open_scratchpad_window(cx: &AppContext, state: &WorkspaceState) {
    if let Some(existing) = state.scratchpad_id.get_untracked()
        && cx.is_window_open(existing)
    {
        cx.focus_window(existing);
        return;
    }
    let st = state.clone();
    let id = cx.open_window(
        WindowSpec::new("Scratchpad")
            .size(440, 380)
            .min_size(320, 280)
            .position(220, 160),
        move |win_cx| build_scratchpad(win_cx, &st),
    );
    state.scratchpad_id.set(Some(id));
}

fn window_roster(cx: &AppContext) -> View {
    let current_id = cx.window_id();
    let open_ids = cx.open_window_ids();

    let rows: Vec<View> = open_ids
        .into_iter()
        .map(|id| {
            let title = cx
                .window_title(id)
                .unwrap_or_else(|| format!("Window {}", id.raw()));
            let is_self = id == current_id;

            let mut row_items: Vec<View> = vec![label(title).build()];
            if is_self {
                row_items.push(badge("This window").variant(BadgeVariant::Info).build());
            } else if id.is_primary() {
                row_items.push(badge("Primary").build());
            }
            row_items.push(spacer().into());

            if !is_self {
                let win_mgr = cx.windows();
                row_items.push(
                    button("Focus")
                        .variant(ButtonVariant::Ghost)
                        .on_click(move || win_mgr.focus_window(id))
                        .build(),
                );
            }
            if !id.is_primary() {
                let win_mgr = cx.windows();
                row_items.push(
                    button("Close")
                        .variant(ButtonVariant::Ghost)
                        .on_click(move || win_mgr.close_window(id))
                        .build(),
                );
            }

            hstack(row_items)
                .gap(Space::Sm)
                .align(AlignItems::Center)
                .build()
                .fill_width()
        })
        .collect();

    with_control_size(ControlSize::Small, || {
        vstack(rows).gap(Space::Sm).build().fill_width()
    })
}

fn build_workspace(cx: &AppContext, state: &WorkspaceState) -> View {
    let vp = viewport().get();
    let class = width_class();
    let count = state.counter.get();
    let show_metrics = state.show_metrics.get();
    let open_count = cx.open_window_ids().len();
    let inspector_open = state
        .inspector_id
        .get()
        .is_some_and(|id| cx.is_window_open(id))
        || cx.open_window_ids().iter().any(|&id| {
            !id.is_primary() && cx.window_title(id).as_deref() == Some("Live Inspector")
        });
    let scratchpad_open = state
        .scratchpad_id
        .get()
        .is_some_and(|id| cx.is_window_open(id));

    let header = hstack([
        vstack([
            label("Workspace").title().build(),
            label("Shared reactive signals across independent native windows.")
                .caption()
                .build(),
        ])
        .gap(Space::Xs)
        .build(),
        spacer().into(),
        badge(format!(
            "{open_count} {}",
            if open_count == 1 { "window" } else { "windows" }
        ))
        .variant(BadgeVariant::Info)
        .build(),
    ])
    .align(AlignItems::Center)
    .build()
    .fill_width();

    let document_card = panel().build(vec![
        vstack([
            section("Shared Document").build(),
            form()
                .field(
                    "Title",
                    text_input(&state.document_title)
                        .placeholder("Document title")
                        .build(),
                )
                .field(
                    "Notes",
                    text_area(&state.notes)
                        .placeholder("Write shared notes...")
                        .rows(4)
                        .build(),
                )
                .build(),
        ])
        .gap(Space::Md)
        .build()
        .fill_width(),
    ]);

    let counter_row = hstack([
        label("Shared counter").secondary().build(),
        spacer().into(),
        button("−")
            .variant(ButtonVariant::Secondary)
            .on_click(clone!([state.counter => counter], move || {
                counter.update(|c| *c -= 1);
            }))
            .build(),
        badge(format!("{count}")).build(),
        button("+")
            .variant(ButtonVariant::Primary)
            .on_click(clone!([state.counter => counter], move || {
                counter.update(|c| *c += 1);
            }))
            .build(),
    ])
    .gap(Space::Sm)
    .align(AlignItems::Center)
    .build()
    .fill_width();

    let window_actions = hstack([
        button(if inspector_open {
            "Focus Inspector"
        } else {
            "Reopen Inspector"
        })
        .variant(ButtonVariant::Secondary)
        .on_click(clone!([cx, state], move || {
            if let Some(id) = cx.open_window_ids().into_iter().find(|&id| {
                !id.is_primary() && cx.window_title(id).as_deref() == Some("Live Inspector")
            }) {
                cx.focus_window(id);
            } else {
                open_inspector_window(&cx, &state);
            }
        }))
        .build(),
        button(if scratchpad_open {
            "Focus Scratchpad"
        } else {
            "Open Scratchpad"
        })
        .variant(ButtonVariant::Primary)
        .on_click(clone!([cx, state], move || {
            open_scratchpad_window(&cx, &state);
        }))
        .build(),
    ])
    .gap(Space::Sm)
    .build();

    let mut controls_children = vec![
        section("Window Controls").build(),
        counter_row,
        divider().build(),
        window_actions,
    ];

    if show_metrics {
        controls_children.push(divider().build());
        controls_children.push(
            hstack([
                label("Workspace viewport").caption().build(),
                spacer().into(),
                label(format!(
                    "{:.0} × {:.0} ({})",
                    vp.width,
                    vp.height,
                    size_class_label(class)
                ))
                .caption()
                .monospace()
                .build(),
            ])
            .align(AlignItems::Center)
            .build()
            .fill_width(),
        );
    }

    let controls_card = panel().build(vec![
        vstack(controls_children)
            .gap(Space::Md)
            .build()
            .fill_width(),
    ]);

    let body = vstack([header, document_card, controls_card])
        .gap(Space::Lg)
        .padding(Space::Lg)
        .build()
        .fill_width();

    scroll_view(body).build()
}

fn build_inspector(cx: &AppContext, state: &WorkspaceState) -> View {
    let vp = viewport().get();
    let class = width_class();
    let title_text = state.document_title.get();
    let notes_text = state.notes.get();
    let word_count = notes_text.split_whitespace().count();
    let char_count = notes_text.chars().count();
    let count = state.counter.get();
    let vetoed = state.inspector_veto_notice.get();
    let preset = state.theme_preset.get();

    let header = vstack([
        hstack([
            label("Live Inspector").heading().build(),
            spacer().into(),
            badge(format!("{:.0} × {:.0}", vp.width, vp.height)).build(),
        ])
        .align(AlignItems::Center)
        .build()
        .fill_width(),
        label(format!(
            "Independent viewport ({}) — live synced with Workspace",
            size_class_label(class)
        ))
        .caption()
        .build(),
    ])
    .gap(Space::Xs)
    .build()
    .fill_width();

    let mut summary_items = vec![
        section("Live State").build(),
        hstack([
            label("Document").secondary().build(),
            spacer().into(),
            label(if title_text.is_empty() {
                "Untitled".to_string()
            } else {
                title_text
            })
            .build(),
        ])
        .align(AlignItems::Center)
        .build()
        .fill_width(),
        hstack([
            label("Notes length").secondary().build(),
            spacer().into(),
            label(format!("{word_count} words · {char_count} chars"))
                .monospace()
                .build(),
        ])
        .align(AlignItems::Center)
        .build()
        .fill_width(),
        hstack([
            label("Shared counter").secondary().build(),
            spacer().into(),
            label(format!("{count}")).monospace().build(),
            button("Reset")
                .variant(ButtonVariant::Ghost)
                .on_click(clone!([state.counter => counter], move || counter.set(0)))
                .build(),
        ])
        .gap(Space::Sm)
        .align(AlignItems::Center)
        .build()
        .fill_width(),
    ];

    if vetoed {
        summary_items.push(
            alert("Close prevented while \"Prevent inspector close\" is enabled.")
                .variant(AlertVariant::Warning)
                .build(),
        );
    }

    let summary_card = panel().build(vec![
        vstack(summary_items).gap(Space::Sm).build().fill_width(),
    ]);

    let theme_picker = segmented_control_controlled(
        &["Auto", "Frosted", "Obsidian", "Solstice", "Ember"],
        Some(preset),
        clone!([state], move |idx| state.apply_theme(idx)),
    )
    .build();

    let lock_signal = state.lock_inspector.clone();
    let veto_signal = state.inspector_veto_notice.clone();
    let preferences_card = panel().build(vec![
        vstack([
            section("Appearance & Guards").build(),
            theme_picker,
            toggle(&state.show_metrics, "Show viewport metrics in Workspace").build(),
            toggle(
                &lock_signal,
                "Prevent inspector close (tests on_close veto)",
            )
            .on_change(move |locked| {
                if !locked {
                    veto_signal.set(false);
                }
            })
            .build(),
        ])
        .gap(Space::Md)
        .build()
        .fill_width(),
    ]);

    let roster_card = panel().build(vec![
        vstack([section("Open Windows").build(), window_roster(cx)])
            .gap(Space::Md)
            .build()
            .fill_width(),
    ]);

    let body = with_control_size(ControlSize::Small, || {
        vstack([header, summary_card, preferences_card, roster_card])
            .gap(Space::Md)
            .padding(Space::Lg)
            .build()
            .fill_width()
    });

    scroll_view(body).build()
}

fn build_scratchpad(cx: &AppContext, state: &WorkspaceState) -> View {
    let vp = viewport().get();
    let count = state.counter.get();
    let win_id = cx.window_id();

    let header = hstack([
        vstack([
            label("Scratchpad").heading().build(),
            label(format!(
                "Dynamic window ({win_id}) · {:.0} × {:.0}",
                vp.width, vp.height
            ))
            .caption()
            .build(),
        ])
        .gap(Space::Xs)
        .build(),
        spacer().into(),
        button("Close")
            .variant(ButtonVariant::Ghost)
            .on_click(clone!([cx], move || cx.close_window(win_id)))
            .build(),
    ])
    .align(AlignItems::Center)
    .build()
    .fill_width();

    let editor_card = panel().build(vec![
        vstack([
            section("Quick Notes").build(),
            text_area(&state.notes)
                .placeholder("Edits sync live with Workspace and Live Inspector...")
                .rows(6)
                .build(),
            hstack([
                label(format!("Shared counter: {count}"))
                    .caption()
                    .monospace()
                    .build(),
                spacer().into(),
                button("Increment")
                    .variant(ButtonVariant::Primary)
                    .on_click(clone!([state.counter => counter], move || {
                        counter.update(|c| *c += 1);
                    }))
                    .build(),
            ])
            .align(AlignItems::Center)
            .build()
            .fill_width(),
        ])
        .gap(Space::Md)
        .build()
        .fill_width(),
    ]);

    let body = vstack([header, editor_card])
        .gap(Space::Md)
        .padding(Space::Lg)
        .build()
        .fill_width();

    scroll_view(body).build()
}

fn main() {
    let state = WorkspaceState::new();
    let workspace_state = state.clone();
    let inspector_state = state.clone();
    let inspector_lock = state.lock_inspector.clone();
    let inspector_veto = state.inspector_veto_notice.clone();

    if let Err(err) = lumina_ui::app("Workspace")
        .size(640, 520)
        .min_size(480, 420)
        .position(80, 100)
        .close_policy(ClosePolicy::ExitOnPrimaryClose)
        .with_window(
            WindowSpec::new("Live Inspector")
                .size(420, 520)
                .min_size(340, 400)
                .position(748, 100)
                .on_close(move || {
                    if inspector_lock.get_untracked() {
                        inspector_veto.set(true);
                        false
                    } else {
                        inspector_veto.set(false);
                        true
                    }
                }),
            move |cx| build_inspector(cx, &inspector_state),
        )
        .build(move |cx| build_workspace(cx, &workspace_state))
        .run()
    {
        eprintln!("Failed to run multi-window demo: {err}");
    }
}
