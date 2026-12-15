//! Scene function and state for `examples/form_demo.rs` and `examples/form_demo_web`.
//!
//! Showcases modern `lumina-ui` form controls, declarative validation,
//! platform IME content types, reactive state (zero `on_tick` polling),
//! responsive scrolling via [`page`], and live theme-pair switching between
//! Frosted / Obsidian (Lollipop handles + Round magnifier) and
//! Solstice / Ember (Teardrop handles + Bar magnifier).

use lumina::{
    ImeAction, ImeContentKind, ImeContentType, RichText, Signal, Space, SpanStyle, TextSpan, View,
};

use crate::layout::{field, hstack, label, page, vstack};
use crate::theme::{
    EmberTheme, FrostedTheme, HighContrastTheme, ObsidianTheme, SolsticeTheme, ThemeContext,
};
use crate::widgets::validation::{Email, MaxLength, MinLength, Required, validate_all};
use crate::widgets::{
    ButtonVariant, NumberInputState, TextFieldState, button, number_input, panel, rich_label,
    segmented_control_controlled, text_area, text_input,
};

/// Theme pair selectable in the demo header so both touch-selection chrome
/// styles (Lollipop + Round vs Teardrop + Bar) can be compared live.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemePair {
    /// Frosted (light) / Obsidian (dark): Lollipop handles + Round loupe.
    FrostedObsidian,
    /// Solstice (light) / Ember (dark): Teardrop handles + Bar loupe.
    SolsticeEmber,
}

impl ThemePair {
    fn index(self) -> usize {
        match self {
            Self::FrostedObsidian => 0,
            Self::SolsticeEmber => 1,
        }
    }

    fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::SolsticeEmber,
            _ => Self::FrostedObsidian,
        }
    }

    /// Installs this pair's light/dark + high-contrast themes as the ambient context.
    pub fn apply(self) {
        let ctx = match self {
            Self::FrostedObsidian => ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new()),
            Self::SolsticeEmber => ThemeContext::new(SolsticeTheme::new(), EmberTheme::new()),
        }
        .with_high_contrast(HighContrastTheme::new(), HighContrastTheme::dark());
        ThemeContext::set_current(ctx);
    }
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
    /// Selected theme pair (Frosted/Obsidian vs Solstice/Ember).
    pub theme_pair: Signal<ThemePair>,
    /// Status message set on form submission.
    pub submitted: Signal<String>,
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
            theme_pair: Signal::new(ThemePair::FrostedObsidian),
            submitted: Signal::new(String::new()),
        }
    }

    /// Resets all editable fields to empty/default values.
    pub fn reset(&self) {
        self.name.set("");
        self.email.set("");
        self.password.set("");
        self.reveal_password.set(false);
        self.seats.set(1.0);
        self.notes.set("");
        self.submitted.set(String::new());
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
            self.submitted.set(format!("Fix before submitting: {err}"));
        } else {
            let seats = self.seats.get_untracked().round() as i32;
            self.submitted
                .set(format!("Submitted for {name} ({email}) — {seats} seat(s)"));
        }
    }
}

/// Builds the responsive, scrollable form demo view.
///
/// Reads all field values reactively through their signals (no `on_tick`
/// polling required) and reads the ambient [`ThemeContext`] + display
/// preferences automatically.
pub fn scene(state: &FormDemoState) -> View {
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();
    let dark = crate::preferences().color_scheme.is_dark();
    let theme_pair = state.theme_pair.get();
    let revealed = state.reveal_password.get();

    // =========================================================================
    // Header & Theme Controls
    // =========================================================================

    let title = rich_label(
        RichText::new()
            .text("Form ")
            .push(TextSpan::new("Demo").style(SpanStyle::new().color(colors.primary).bold())),
    )
    .title()
    .color(colors.text)
    .build();

    let subtitle = rich_label(
        RichText::new()
            .text("Responsive form controls, ")
            .bold("declarative validation")
            .text(", IME content types, and touch selection handles."),
    )
    .caption()
    .build();

    let pair_labels: &[&str] = if dark {
        &["Obsidian", "Ember"]
    } else {
        &["Frosted", "Solstice"]
    };
    let theme_picker = segmented_control_controlled(pair_labels, Some(theme_pair.index()), {
        let pair_sig = state.theme_pair.clone();
        move |idx| {
            let next = ThemePair::from_index(idx);
            pair_sig.set(next);
            next.apply();
        }
    })
    .key("theme-pair")
    .build();

    let mode_button = button(if dark { "Light Mode" } else { "Dark Mode" })
        .key("toggle-mode")
        .variant(ButtonVariant::Secondary)
        .build()
        .on_click(crate::toggle_color_scheme);

    let controls_row = hstack([theme_picker, mode_button]).gap(Space::Sm).build();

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
            .with_style(|s| s.flex_grow(1.0).flex_basis(0.0).min_width(0.0));
        let toggle_btn = button(if revealed { "Hide" } else { "Show" })
            .key("password-reveal")
            .variant(ButtonVariant::Secondary)
            .build()
            .on_click(move || reveal_sig.update(|r| *r = !*r));
        hstack([input, toggle_btn])
            .gap(Space::Sm)
            .build()
            .with_style(|s| s.width_percent(100.0))
    };

    let seats_input = number_input(&state.seats)
        .key("seats")
        .range(1.0, 99.0)
        .step(1.0)
        .precision(0)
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
    let submit_msg = state.submitted.get();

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

    let status_view = if submit_msg.is_empty() {
        rich_label(
            RichText::new()
                .text("Tap ")
                .bold("Submit")
                .text(" or press ")
                .bold("Enter")
                .text(" in Email to validate."),
        )
        .caption()
        .build()
    } else {
        let is_err = submit_msg.starts_with("Fix");
        label(&submit_msg)
            .body()
            .color(if is_err { colors.error } else { colors.success })
            .build()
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
    // Rich Text & Touch Hints Card
    // =========================================================================

    let touch_hint = match theme_pair {
        ThemePair::FrostedObsidian => {
            "Frosted / Obsidian: Lollipop handles + Round 1.5x loupe — double-tap selects a word; long-press places the caret under the loupe."
        }
        ThemePair::SolsticeEmber => {
            "Solstice / Ember: Teardrop handles + Bar 1.25x loupe — long-press or double-tap selects a word and drags under the loupe."
        }
    };

    let hints_card = panel()
        .gap(Space::Sm)
        .build(vec![
            label("Touch & Keyboard Tips").subheading().build(),
            label(touch_hint).caption().build(),
            rich_label(
                RichText::new()
                    .push(TextSpan::new("Tab").style(SpanStyle::new().bold()))
                    .text(": Next field  ·  ")
                    .push(TextSpan::new("⌘D / Ctrl+D").style(SpanStyle::new().bold()))
                    .text(": Dark mode  ·  ")
                    .push(TextSpan::new("Esc").style(SpanStyle::new().bold()))
                    .text(": Quit"),
            )
            .caption()
            .build(),
        ])
        .with_style(|s| s.width_percent(100.0));

    // =========================================================================
    // Responsive Scrollable Page
    // =========================================================================

    let body = vstack([
        title,
        subtitle,
        controls_row,
        form_card,
        preview_card,
        hints_card,
    ])
    .gap(Space::Md)
    .build()
    .with_style(|s| s.width_percent(100.0));

    let bg = colors.background;
    page(body)
        .max_width(580.0)
        .build()
        .with_style(move |s| s.background(bg))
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
