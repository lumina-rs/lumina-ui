//! Scene function and state for `examples/form_demo.rs` and `examples/form_demo_web`.
//!
//! Showcases modern `lumina-ui` form controls, declarative validation,
//! platform IME content types, reactive state (zero `on_tick` polling),
//! responsive scrolling via [`page`], and the shared theme catalog
//! ([`THEME_NAMES`](super::themes::THEME_NAMES)).

use lumina::{
    AlignItems, ImeAction, ImeContentKind, ImeContentType, Key, Modifier, RichText, Shortcut,
    Signal, Space, SpanStyle, TextSpan, View,
};

use super::themes::{self, THEME_NAMES};
use crate::WidgetIcons;
use crate::layout::{field, hstack, label, page, vstack};
use crate::theme::{HandleStyle, MagnifierStyle, ThemeContext};
use crate::widgets::validation::{Email, MaxLength, MinLength, Required, validate_all};
use crate::widgets::{
    ButtonVariant, NumberInputState, TextFieldState, button, icon, number_input, panel, rich_label,
    select, text_area, text_input,
};

/// Outcome of submitting the form in [`FormDemoState`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubmitOutcome {
    /// Validation succeeded with a confirmation summary.
    Success(String),
    /// Validation failed with an actionable error message.
    Error(String),
}

/// Persistent reactive state for the form demo.
#[derive(Clone)]
pub struct FormDemoState {
    /// Full name (`Required`, `MinLength(2)`).
    pub name: TextFieldState,
    /// Email address (`Required`, `Email`, `ImeContentKind::Email`).
    pub email: TextFieldState,
    /// Password (`ImeContentKind::Password`, reveal toggleable).
    pub password: TextFieldState,
    /// Whether the password field is currently revealed in clear text.
    pub reveal_password: Signal<bool>,
    /// Numeric seat count (`1..=99`).
    pub seats: NumberInputState,
    /// Multi-line notes (`MaxLength(240)`).
    pub notes: TextFieldState,
    /// Disabled read-only reference field.
    pub disabled: TextFieldState,
    /// Selected theme index into [`THEME_NAMES`].
    pub theme_choice: Signal<Option<usize>>,
    /// Dropdown open state for the theme [`select`] control.
    pub theme_open: Signal<bool>,
    /// Status outcome set on form submission (`None` until submitted).
    pub submitted: Signal<Option<SubmitOutcome>>,
}

impl Default for FormDemoState {
    fn default() -> Self {
        Self::new()
    }
}

impl FormDemoState {
    /// Creates a new form demo state pre-populated with sample text so
    /// validation, selection handles, and magnifier loupes are immediately
    /// interactive on load.
    pub fn new() -> Self {
        Self {
            name: TextFieldState::new("Ada Lovelace"),
            email: TextFieldState::new("ada@example.com"),
            password: TextFieldState::new(""),
            reveal_password: Signal::new(false),
            seats: NumberInputState::new(3.0),
            notes: TextFieldState::new(
                "Double-tap or long-press any word to drag touch selection handles and inspect the magnifier loupe.\n\nSwipe vertically anywhere on the page to scroll.",
            ),
            disabled: TextFieldState::new("This field is read-only"),
            theme_choice: Signal::new(Some(themes::system_theme_index())),
            theme_open: Signal::new(false),
            submitted: Signal::new(None),
        }
    }

    /// Returns the currently selected theme index into [`THEME_NAMES`].
    pub fn theme_index(&self) -> usize {
        self.theme_choice
            .get_untracked()
            .unwrap_or_else(themes::system_theme_index)
    }

    /// Installs the ambient theme matching the currently selected choice.
    pub fn apply_theme(&self) {
        themes::install_theme(self.theme_index());
    }

    /// Selects and installs the theme at `index` in [`THEME_NAMES`] in one
    /// atomic reactive transaction.
    pub fn set_theme(&self, index: usize) {
        lumina::batch(|| {
            themes::install_theme(index);
            self.theme_choice.set(Some(index));
        });
    }

    /// Cycles to the next theme in [`THEME_NAMES`].
    pub fn cycle_theme(&self) {
        self.set_theme(themes::next_theme_index(self.theme_index()));
    }

    /// Resets all editable fields to empty/default values.
    pub fn reset(&self) {
        self.name.set("");
        self.email.set("");
        self.password.set("");
        self.reveal_password.set(false);
        self.seats.set(1.0);
        self.notes.set("");
        self.submitted.set(None);
    }

    /// Validates the form and records either a confirmation or an error summary.
    pub fn submit(&self) {
        let name = self.name.get_untracked();
        let email = self.email.get_untracked();
        let notes = self.notes.get_untracked();

        let name_res = validate_all(&name, &[Box::new(Required), Box::new(MinLength(2))]);
        let email_res = validate_all(&email, &[Box::new(Required), Box::new(Email)]);
        let notes_res = validate_all(&notes, &[Box::new(MaxLength(240))]);

        if let Some(err) = name_res
            .message()
            .or_else(|| email_res.message())
            .or_else(|| notes_res.message())
        {
            self.submitted.set(Some(SubmitOutcome::Error(format!(
                "Fix before submitting: {err}"
            ))));
        } else {
            let seats = self.seats.get_untracked().round() as i32;
            self.submitted.set(Some(SubmitOutcome::Success(format!(
                "Submitted for {name} ({email}) — {seats} seat(s)"
            ))));
        }
    }
}

/// Builds the responsive, scrollable form demo view.
///
/// Reads all field values reactively through their signals (no `on_tick`
/// polling required). Call [`FormDemoState::apply_theme`] at startup to
/// install the initial theme.
pub fn scene(state: &FormDemoState) -> View {
    let theme_idx = state
        .theme_choice
        .get()
        .unwrap_or_else(themes::system_theme_index);

    let theme = ThemeContext::current_theme();
    let colors = theme.colors();
    let handles = theme.selection_handles();
    let magnifier = theme.selection_magnifier();
    let theme_name = THEME_NAMES.get(theme_idx).copied().unwrap_or("Frosted");
    let revealed = state.reveal_password.get();

    // =========================================================================
    // Header & Theme Picker
    // =========================================================================

    let title = rich_label(
        RichText::new()
            .text("Form ")
            .push(TextSpan::new("Demo").style(SpanStyle::new().color(colors.primary).bold())),
    )
    .title()
    .color(colors.text)
    .build();

    let theme_picker = hstack([
        icon(WidgetIcons::pick_or(|i| i.palette, '*'))
            .size(16.0)
            .color(colors.text_secondary)
            .build(),
        label("Theme")
            .caption()
            .color(colors.text_secondary)
            .build(),
        select(&THEME_NAMES, &state.theme_choice, &state.theme_open)
            .on_change({
                let state = state.clone();
                move |idx, _| state.set_theme(idx)
            })
            .build()
            .with_style(|s| s.width(176.0)),
    ])
    .gap(Space::Xs)
    .align(AlignItems::Center)
    .build();

    let header_row = hstack([title, crate::layout::spacer().into(), theme_picker])
        .gap(Space::Sm)
        .build();

    let subtitle = rich_label(
        RichText::new()
            .text("Responsive form controls, ")
            .bold("declarative validation")
            .text(", IME content types, and touch selection handles."),
    )
    .caption()
    .build();

    // =========================================================================
    // Account & Contact Form Card
    // =========================================================================

    let name_input = text_input(&state.name)
        .key("name")
        .placeholder("Enter your full name")
        .content_type(ImeContentType::new(ImeContentKind::Text).with_action(ImeAction::Next))
        .validate(Required)
        .validate(MinLength(2))
        .build();

    let email_input = {
        let state_submit = state.clone();
        text_input(&state.email)
            .key("email")
            .placeholder("user@example.com")
            .content_type(ImeContentType::new(ImeContentKind::Email).with_action(ImeAction::Done))
            .validate(Required)
            .validate(Email)
            .on_submit(move |_| state_submit.submit())
            .build()
    };

    let password_input = {
        let reveal_sig = state.reveal_password.clone();
        let input = text_input(&state.password)
            .key("password")
            .placeholder("Optional password (never copied)")
            .content_type(ImeContentType::new(ImeContentKind::Password))
            .reveal(revealed)
            .build()
            .with_style(|s| s.flex(1.0).min_width(0.0));
        let toggle_btn = button(if revealed { "Hide" } else { "Show" })
            .key("password-reveal")
            .variant(ButtonVariant::Secondary)
            .build()
            .on_click(move || reveal_sig.update(|r| *r = !*r));
        hstack([input, toggle_btn]).gap(Space::Sm).build()
    };

    let seats_input = number_input(&state.seats)
        .key("seats")
        .range(1.0, 99.0)
        .step(1.0)
        .build();

    let notes_input = text_area(&state.notes)
        .key("notes")
        .placeholder("Multi-line notes...")
        .rows(4)
        .max_rows(6)
        .validate(MaxLength(240))
        .build();

    let disabled_input = text_input(&state.disabled)
        .key("disabled")
        .disabled(true)
        .build();

    let submit_btn = button("Submit")
        .key("submit-btn")
        .variant(ButtonVariant::Primary)
        .build()
        .on_click({
            let state = state.clone();
            move || state.submit()
        });

    let reset_btn = button("Reset")
        .key("reset-btn")
        .variant(ButtonVariant::Secondary)
        .build()
        .on_click({
            let state = state.clone();
            move || state.reset()
        });

    let form_card = panel()
        .gap(Space::Md)
        .build(vec![
            label("Account & Contact").subheading().build(),
            field("Name *", name_input),
            field("Email *", email_input),
            field("Password", password_input),
            field("Seats (1–99)", seats_input),
            field("Notes (max 240 chars)", notes_input),
            field("Read-only", disabled_input),
            hstack([submit_btn, reset_btn]).gap(Space::Sm).build(),
        ])
        .with_style(|s| s.width_percent(100.0));

    // =========================================================================
    // Live Values Preview Card (fully reactive via Signal::get)
    // =========================================================================

    let name_val = state.name.get();
    let email_val = state.email.get();
    let seats_val = state.seats.get().round() as i32;
    let notes_val = state.notes.get();
    let submit_outcome = state.submitted.get();

    let labeled_value = |prefix: &str, val: &str| {
        let rt = RichText::new().bold(prefix);
        if val.is_empty() {
            rt.colored("(empty)", colors.text_secondary)
        } else {
            rt.text(val)
        }
    };

    let notes_summary = {
        let rt = RichText::new().bold("Notes: ");
        if notes_val.is_empty() {
            rt.colored("(empty)", colors.text_secondary)
        } else {
            let count = notes_val.chars().count();
            let snippet: String = notes_val.chars().take(48).collect();
            let ellipsis = if count > 48 { "…" } else { "" };
            rt.text(format!("{snippet}{ellipsis}"))
                .colored(format!(" ({count}/240)"), colors.text_secondary)
        }
    };

    let status_view = match submit_outcome {
        None => rich_label(
            RichText::new()
                .text("Tap ")
                .bold("Submit")
                .text(" or press ")
                .bold("Enter")
                .text(" in Email to validate."),
        )
        .caption()
        .build(),
        Some(SubmitOutcome::Error(msg)) => label(&msg).body().color(colors.error).build(),
        Some(SubmitOutcome::Success(msg)) => label(&msg).body().color(colors.success).build(),
    };

    let preview_card = panel()
        .gap(Space::Sm)
        .build(vec![
            label("Live Values").subheading().build(),
            rich_label(labeled_value("Name: ", &name_val))
                .caption()
                .color(colors.text)
                .build(),
            rich_label(labeled_value("Email: ", &email_val))
                .caption()
                .color(colors.text)
                .build(),
            rich_label(RichText::new().bold("Seats: ").text(seats_val.to_string()))
                .caption()
                .color(colors.text)
                .build(),
            rich_label(notes_summary)
                .caption()
                .color(colors.text)
                .build(),
            status_view,
        ])
        .with_style(|s| s.width_percent(100.0));

    // =========================================================================
    // Touch & Keyboard Tips Card
    // =========================================================================

    let handle_desc = match handles.style {
        HandleStyle::Lollipop => "Lollipop handles",
        HandleStyle::Teardrop => "Teardrop handles",
    };
    let loupe_desc = match magnifier.style {
        MagnifierStyle::Round => format!("Round {:.2}x loupe", magnifier.zoom),
        MagnifierStyle::Bar => format!("Bar {:.2}x loupe", magnifier.zoom),
    };
    let gesture_desc = match handles.style {
        HandleStyle::Lollipop => {
            "double-tap selects a word; long-press slides the caret under the loupe"
        }
        HandleStyle::Teardrop => {
            "long-press or double-tap selects a word and drags under the loupe"
        }
    };
    let touch_hint = format!("{theme_name}: {handle_desc} + {loupe_desc} — {gesture_desc}.");
    let theme_cycle_key = Shortcut::new(Modifier::Primary, Key::D).display();

    let hints_card = panel().gap(Space::Sm).build(vec![
        label("Touch & Keyboard Tips").subheading().build(),
        label(touch_hint).caption().build(),
        rich_label(
            RichText::new()
                .bold("Tab")
                .text(": Next field  ·  ")
                .bold(theme_cycle_key)
                .text(": Cycle theme  ·  ")
                .bold("Esc")
                .text(": Quit"),
        )
        .caption()
        .build(),
    ]);

    // =========================================================================
    // Responsive Scrollable Page
    // =========================================================================

    let body = vstack([header_row, subtitle, form_card, preview_card, hints_card]).build();

    page(body).max_width(580.0).build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumina::ViewTree;

    fn find_viewport_key(tree: &ViewTree) -> String {
        fn walk(view: &View, out: &mut Option<String>) {
            if let Some(key) = view.get_key()
                && key.ends_with("-scroll-viewport")
            {
                *out = Some(key.to_string());
                return;
            }
            for child in view.child_views() {
                walk(child, out);
            }
        }
        let mut found = None;
        walk(tree.root(), &mut found);
        found.expect("page creates a scroll viewport")
    }

    #[test]
    fn form_demo_produces_scrollable_overflow_on_phone_viewport() {
        crate::widgets::reset_widget_keys();
        let state = FormDemoState::new();
        let view = scene(&state);
        let mut tree = ViewTree::new(view).expect("form_demo builds a tree");
        let mut measurer = lumina::text::TextRenderer::new_bundled();
        tree.compute_layout_with_text(390.0, 640.0, &mut measurer)
            .expect("layout succeeds");

        let vp_key = find_viewport_key(&tree);
        let (_, vp_bounds) = tree.view_by_key(&vp_key).expect("viewport bounds");
        let (content_w, content_h) = tree
            .content_size_by_key(&vp_key)
            .expect("viewport reports content size");
        assert!(
            content_h > vp_bounds.height,
            "form demo must overflow a 390x640 phone viewport so scrolling activates (content_h={content_h}, viewport_h={})",
            vp_bounds.height
        );
        assert!(
            content_w <= 390.5,
            "form demo must fit within a 390px phone viewport without horizontal overflow (content_w={content_w})"
        );
    }
}
