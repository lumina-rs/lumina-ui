//! The four input sections: Buttons & Actions, Selection, Text & Numbers, and
//! Pickers.

use lumina::{Color, ImeContentKind, ImeContentType, Radius, Signal, Style, View};

use super::WidgetsDemoState;
use super::chrome::{cell, colors, note, specimen, specimens, widget_icon};
use crate::Hsv;
use crate::component::{component, component_state};
use crate::layout::{hstack, label, spacer, vstack};
use crate::theme::Space;
use crate::widgets::{
    ButtonVariant, CalendarLocale, ComboboxOption, IconSource, MultiComboboxChipMode, ScrollToStep,
    TextFieldState, ToolbarItem, button, calendar, checkbox, color_picker, combobox,
    combobox_items, combobox_option, date_picker, icon_button, interactive_surface, multi_combobox,
    number_input, radio_group, segmented_control, select, select_static, slider, status_bar,
    text_area, text_input, toggle, toolbar,
};

// =============================================================================
// Buttons & Actions
// =============================================================================

/// Button variants, icon buttons, and the two bars built from them.
pub(super) fn buttons(state: &WidgetsDemoState) -> View {
    specimens([
        variants(state),
        icon_buttons(state),
        toolbar_specimen(state),
        status_bar_specimen(state),
    ])
}

fn variants(state: &WidgetsDemoState) -> View {
    let variant = |text: &'static str, variant: ButtonVariant| {
        button(text)
            .variant(variant)
            .build()
            .on_click(record(state, text))
    };

    let row = hstack([
        variant("Primary", ButtonVariant::Primary),
        variant("Secondary", ButtonVariant::Secondary),
        variant("Ghost", ButtonVariant::Ghost),
        variant("Danger", ButtonVariant::Danger),
        button("Disabled").disabled(true).build(),
    ])
    .build();

    specimen(
        "Variants",
        "One primary action per view; secondary and ghost carry everything else. \
         Danger is reserved for destructive work.",
        vstack([row, last_action(state)]).build(),
    )
}

fn icon_buttons(state: &WidgetsDemoState) -> View {
    let action = |source: IconSource, label: &'static str| {
        icon_button(source, label)
            .build()
            .on_click(record(state, label))
    };

    let row = hstack([
        action(widget_icon(|i| i.save, 'S'), "Save"),
        action(widget_icon(|i| i.copy, 'C'), "Copy"),
        action(widget_icon(|i| i.undo, '\u{21B6}'), "Undo"),
        action(widget_icon(|i| i.redo, '\u{21B7}'), "Redo"),
        action(widget_icon(|i| i.trash, 'D'), "Delete"),
    ])
    .gap(Space::Sm)
    .build();

    specimen(
        "Icon buttons",
        "Square targets that meet the theme's minimum touch size. The label is \
         not drawn, but it is what a screen reader announces.",
        row,
    )
}

fn toolbar_specimen(state: &WidgetsDemoState) -> View {
    let bar = toolbar(vec![
        ToolbarItem::icon(
            widget_icon(|i| i.document_new, '+'),
            "New",
            record(state, "New"),
        )
        .with_tooltip("New document"),
        ToolbarItem::icon(
            widget_icon(|i| i.folder_open, 'O'),
            "Open",
            record(state, "Open"),
        )
        .with_tooltip("Open…"),
        ToolbarItem::icon(widget_icon(|i| i.save, 'S'), "Save", record(state, "Save"))
            .with_tooltip("Save"),
        ToolbarItem::icon(widget_icon(|i| i.bold, 'B'), "Bold", record(state, "Bold")),
        ToolbarItem::icon(
            widget_icon(|i| i.italic, 'I'),
            "Italic",
            record(state, "Italic"),
        ),
        ToolbarItem::icon_disabled(widget_icon(|i| i.underline, 'U'), "Underline"),
        ToolbarItem::custom(spacer().build()),
        ToolbarItem::text("Share", record(state, "Share")),
    ])
    .build();

    specimen(
        "Toolbar",
        "Icon items with hover tooltips, a disabled item, and a trailing text \
         action pushed out by a spacer.",
        bar,
    )
}

fn status_bar_specimen(state: &WidgetsDemoState) -> View {
    let colors = colors();
    let last = state.last_action.get();
    let message = if last.is_empty() {
        "Ready".to_string()
    } else {
        format!("{last} — done")
    };

    let bar = status_bar()
        .left(vec![label(message).caption().build()])
        .right(vec![
            label("UTF-8").caption().color(colors.text_tertiary).build(),
            label("Ln 12, Col 4")
                .caption()
                .color(colors.text_tertiary)
                .build(),
        ])
        .build();

    specimen(
        "Status bar",
        "The quietest surface in the toolkit: persistent, ambient, never \
         demanding attention.",
        bar,
    )
}

/// The running echo of what was last pressed, under the variants row.
fn last_action(state: &WidgetsDemoState) -> View {
    match state.last_action.get().as_str() {
        "" => note("Press anything above — the action lands here."),
        action => note(format!("Last action: {action}")),
    }
}

/// A click handler that records `action` as the last thing pressed.
fn record(state: &WidgetsDemoState, action: &'static str) -> impl Fn() + 'static {
    let last = state.last_action.clone();
    move || last.set(action.to_string())
}

// =============================================================================
// Selection
// =============================================================================

/// Toggles, checkboxes, radio groups, segmented controls, and the slider.
pub(super) fn selection(state: &WidgetsDemoState) -> View {
    specimens([
        toggles(state),
        checkboxes(state),
        radios(state),
        segmented_specimen(),
        slider_specimen(state),
    ])
}

fn toggles(state: &WidgetsDemoState) -> View {
    let off = Signal::new(false);

    let rows = vstack([
        toggle(&state.toggle_wifi, "Wi-Fi").build(),
        toggle(&state.toggle_airdrop, "AirDrop").build(),
        toggle(&state.toggle_notifications, "Notifications").build(),
        toggle(&off, "Location Services").disabled(true).build(),
    ])
    .build();

    specimen(
        "Toggle",
        "Applies immediately, no confirmation. The knob springs with the \
         theme's motion profile.",
        rows,
    )
}

fn checkboxes(state: &WidgetsDemoState) -> View {
    let box_for = |signal: &Signal<bool>, text: &str| {
        checkbox(signal.get(), text).build().on_click({
            let signal = signal.clone();
            move || signal.set(!signal.get())
        })
    };

    let rows = vstack([
        box_for(&state.check_agree, "I accept the terms"),
        box_for(&state.check_newsletter, "Send me release notes"),
        box_for(&state.check_remember, "Stay signed in"),
        checkbox(false, "Unavailable option").disabled(true).build(),
    ])
    .build();

    specimen(
        "Checkbox",
        "For choices that are staged rather than applied — a form the user \
         submits, not a setting that takes effect.",
        rows,
    )
}

fn radios(state: &WidgetsDemoState) -> View {
    let row = hstack([
        cell(
            "Vertical",
            radio_group(&["Small", "Medium", "Large"], &state.radio_selection).build(),
        ),
        cell(
            "Horizontal",
            radio_group(
                &["Option A", "Option B", "Option C"],
                &state.radio_horizontal,
            )
            .horizontal()
            .build(),
        ),
    ])
    .gap(Space::Xxl)
    .build();

    specimen(
        "Radio group",
        "One of a small, fixed set — visible all at once. Past about five \
         options, reach for a select instead.",
        row,
    )
}

fn segmented_specimen() -> View {
    let body = component("widgets-demo-segmented", || {
        let store = component_state();
        let view_mode = store.usize("view-mode", 0);
        let icon_mode = store.usize("icon-mode", 1);
        let compact_mode = store.usize("compact-mode", 0);

        let icons = [
            widget_icon(|i| i.list_view, 'L'),
            widget_icon(|i| i.grid_view, 'G'),
            widget_icon(|i| i.sidebar, 'S'),
        ];

        hstack([
            cell(
                "Labels",
                segmented_control(&["Day", "Week", "Month"], &view_mode)
                    .key("gallery-seg-labels")
                    .build(),
            ),
            cell(
                "Icons + labels",
                segmented_control(&["List", "Grid", "Split"], &icon_mode)
                    .icons(icons)
                    .key("gallery-seg-icons")
                    .build(),
            ),
            cell(
                "Icon only",
                segmented_control(&["List view", "Grid view", "Split view"], &compact_mode)
                    .icons(icons)
                    .icon_only(true)
                    .key("gallery-seg-icon-only")
                    .build(),
            ),
        ])
        .gap(Space::Xl)
        .build()
    });

    specimen(
        "Segmented control",
        "Mutually exclusive choices on a shared track. Icon-only segments keep \
         their option strings as accessibility labels and hover tooltips.",
        body,
    )
}

fn slider_specimen(state: &WidgetsDemoState) -> View {
    let value = state.volume.get();

    let track = slider(&state.volume)
        .range(0.0, 100.0)
        .step(1.0)
        .key("gallery-volume")
        .build();

    specimen(
        "Slider",
        "Direct manipulation over a continuous range. Arrow keys step it once \
         focused.",
        vstack([track, note(format!("Volume: {value:.0}%"))]).build(),
    )
}

// =============================================================================
// Text & Numbers
// =============================================================================

/// Single-line fields, the multi-line area, and numeric steppers.
pub(super) fn text_and_numbers(state: &WidgetsDemoState) -> View {
    specimens([
        text_fields(state),
        text_area_specimen(state),
        number_inputs(state),
    ])
}

fn text_fields(state: &WidgetsDemoState) -> View {
    let read_only = TextFieldState::new("Set by your administrator");

    let fields = vstack([
        cell(
            "Name",
            text_input(&state.name_field)
                .key("gallery-name")
                .placeholder("Ada Lovelace")
                .build(),
        ),
        cell(
            "Search",
            text_input(&state.search_field)
                .key("gallery-search")
                .placeholder("Filter widgets…")
                .leading_icon(widget_icon(|i| i.search, '/'))
                .build(),
        ),
        password_cell(state),
        cell(
            "Managed",
            text_input(&read_only)
                .key("gallery-readonly")
                .disabled(true)
                .build(),
        ),
    ])
    .gap(Space::Lg)
    .build();

    specimen(
        "Text input",
        "Selection, word motion, clipboard, and IME composition — the same \
         editing model as the platform's own fields.",
        fields,
    )
}

/// A password field with the show-password toggle in its trailing icon.
fn password_cell(state: &WidgetsDemoState) -> View {
    let shown = state.password_shown.get();
    let (icon, action) = if shown {
        (widget_icon(|i| i.eye_off, '\u{25CC}'), "Hide password")
    } else {
        (widget_icon(|i| i.eye, '\u{25C9}'), "Show password")
    };
    cell(
        "Password",
        text_input(&state.password_field)
            .key("gallery-password")
            .placeholder("At least 12 characters")
            .content_type(ImeContentType::new(ImeContentKind::Password))
            .reveal(shown)
            .trailing_icon(icon)
            .on_trailing_icon(action, {
                let shown = state.password_shown.clone();
                move || shown.update(|s| *s = !*s)
            })
            .build(),
    )
}

fn text_area_specimen(state: &WidgetsDemoState) -> View {
    let text = state.text_area_state.get();
    let lines = text.matches('\n').count() + 1;

    let area = text_area(&state.text_area_state)
        .key("gallery-textarea")
        .rows(5)
        .resizable(&state.text_area_height)
        .placeholder("Type something…")
        .build();

    specimen(
        "Text area",
        "Multi-line editing with soft wrapping. The row count sets the resting \
         height, not a maximum; drag the corner grip to change it.",
        vstack([
            area,
            note(format!("{} characters, {lines} lines", text.len())),
        ])
        .build(),
    )
}

fn number_inputs(state: &WidgetsDemoState) -> View {
    let disabled = crate::widgets::NumberInputState::new(42.0);
    let temp = state.number_value.get();
    let qty = state.number_quantity.get();
    let pct = state.number_percentage.get();

    let row = hstack([
        cell(
            "Temperature (°F)",
            number_input(&state.number_value)
                .key("gallery-temperature")
                .range(-40.0, 120.0)
                .step(0.5)
                .build(),
        ),
        cell(
            "Quantity",
            number_input(&state.number_quantity)
                .key("gallery-quantity")
                .range(1.0, 99.0)
                .step(1.0)
                .build(),
        ),
        cell(
            "Percentage (hover scroll)",
            number_input(&state.number_percentage)
                .key("gallery-percentage")
                .range(0.0, 100.0)
                .step(5.0)
                .scroll_to_step(ScrollToStep::Always)
                .build(),
        ),
        cell(
            "Disabled",
            number_input(&disabled)
                .key("gallery-number-disabled")
                .disabled(true)
                .build(),
        ),
    ])
    .gap(Space::Lg)
    .build();

    specimen(
        "Number input",
        "A text field first, steppers second — scrub horizontally (Shift ×10, Alt ×0.1), \
         type directly, or scroll over Percentage to step.",
        vstack([
            row,
            note(format!(
                "Temperature: {temp:.1} °F · Quantity: {qty:.0} · Percentage: {pct:.0}%"
            )),
        ])
        .gap(Space::Sm)
        .build(),
    )
}

// =============================================================================
// Pickers
// =============================================================================

/// The dropdown select, searchable combobox, date pickers, inline calendar, and color picker.
pub(super) fn pickers(state: &WidgetsDemoState) -> View {
    specimens([
        selects(state),
        comboboxes(state),
        date_pickers(state),
        calendar_specimen(state),
        color_specimen(state),
    ])
}

fn comboboxes(state: &WidgetsDemoState) -> View {
    const LANGUAGES: &[&str] = &[
        "Rust",
        "TypeScript",
        "Python",
        "Go",
        "Zig",
        "Swift",
        "Kotlin",
        "C++",
        "OCaml",
        "Elixir",
    ];
    let regions: [ComboboxOption; 6] = [
        combobox_option("United States")
            .value("US")
            .description("North America · UTC-5 to UTC-8")
            .keywords(["USA", "America"]),
        combobox_option("United Kingdom")
            .value("GB")
            .description("Europe · UTC+0")
            .keywords(["UK", "Britain", "London"]),
        combobox_option("Germany")
            .value("DE")
            .description("Europe · UTC+1")
            .keywords(["Deutschland", "Berlin"]),
        combobox_option("Japan")
            .value("JP")
            .description("East Asia · UTC+9")
            .keywords(["Nippon", "Tokyo"]),
        combobox_option("Australia")
            .value("AU")
            .description("Oceania · UTC+10")
            .keywords(["Sydney", "Melbourne"]),
        combobox_option("Brazil")
            .value("BR")
            .description("South America · UTC-3")
            .keywords(["Brasil", "Sao Paulo"]),
    ];

    const SKILLS: &[&str] = &[
        "Rust",
        "WebGPU",
        "TypeScript",
        "Swift",
        "WGSL",
        "WASM",
        "Accessibility",
    ];

    let row_single = hstack([
        cell(
            "Fuzzy search",
            combobox(LANGUAGES, &state.combobox_lang)
                .key("gallery-combobox-lang")
                .placeholder("Search language...")
                .clearable(true)
                .build(),
        ),
        cell(
            "Descriptions + custom",
            combobox_items(&regions, &state.combobox_region)
                .key("gallery-combobox-region")
                .placeholder("Search country or alias...")
                .allow_custom(true)
                .clearable(true)
                .build(),
        ),
        cell(
            "Disabled",
            combobox(LANGUAGES, &state.combobox_disabled)
                .key("gallery-combobox-disabled")
                .disabled(true)
                .build(),
        ),
    ])
    .gap(Space::Lg)
    .build();

    let row_multi = hstack([
        cell(
            "Multi-select (+N overflow)",
            multi_combobox(SKILLS, &state.combobox_skills)
                .key("gallery-multi-combobox-skills")
                .placeholder("Add skills...")
                .width(240.0)
                .clearable(true)
                .build(),
        ),
        cell(
            "Multi-select (wrap + custom)",
            multi_combobox(SKILLS, &state.combobox_tags)
                .key("gallery-multi-combobox-tags")
                .placeholder("Add tags...")
                .chip_mode(MultiComboboxChipMode::Wrap)
                .allow_custom(true)
                .width(240.0)
                .clearable(true)
                .build(),
        ),
    ])
    .gap(Space::Lg)
    .build();

    let row = vstack([row_single, row_multi]).gap(Space::Md).build();

    let lang_val = state.combobox_lang.value();
    let region_val = state.combobox_region.value();
    let skills_vals = state.combobox_skills.values();
    let readout = format!(
        "Language: {}   ·   Region: {}   ·   Skills: {}",
        if lang_val.is_empty() {
            "—"
        } else {
            &lang_val
        },
        if region_val.is_empty() {
            "—"
        } else {
            &region_val
        },
        if skills_vals.is_empty() {
            "—".to_string()
        } else {
            skills_vals.join(", ")
        },
    );

    specimen(
        "Combobox",
        "Type to filter options with fuzzy match highlighting, step with \
         ArrowDown/ArrowUp, press Enter to commit, or type a custom value \
         when allow_custom is enabled.",
        vstack([row, note(readout)]).gap(Space::Md).build(),
    )
}

fn date_pickers(state: &WidgetsDemoState) -> View {
    let row = hstack([
        cell(
            "Direct entry",
            date_picker(&state.date_editable)
                .key("gallery-date-editable")
                .clearable(true)
                .build(),
        ),
        cell(
            "Button trigger",
            date_picker(&state.date_trigger)
                .key("gallery-date-trigger")
                .editable(false)
                .clearable(true)
                .format(|d| {
                    let loc = CalendarLocale::default();
                    format!(
                        "{} {}, {}",
                        loc.month_short_name(d.month()),
                        d.day(),
                        d.year()
                    )
                })
                .build(),
        ),
        cell(
            "Disabled",
            date_picker(&state.date_disabled)
                .key("gallery-date-disabled")
                .disabled(true)
                .build(),
        ),
    ])
    .gap(Space::Lg)
    .build();

    let selected_text = match (state.date_editable.get(), state.date_trigger.get()) {
        (Some(a), Some(b)) => format!("Direct: {a}   ·   Button: {b}"),
        (Some(a), None) => format!("Direct: {a}   ·   Button: —"),
        (None, Some(b)) => format!("Direct: —   ·   Button: {b}"),
        (None, None) => "No dates selected".to_string(),
    };

    specimen(
        "Date picker",
        "Type a date directly (YYYY-MM-DD) or open the calendar popover with \
         the icon or ArrowDown. Click the month header to jump months or years.",
        vstack([row, note(selected_text)]).gap(Space::Md).build(),
    )
}

fn calendar_specimen(state: &WidgetsDemoState) -> View {
    let cal = calendar(&state.calendar_range)
        .key("gallery-calendar-range")
        .show_today(true)
        .show_clear(true)
        .build();

    let readout = match state.calendar_range.selected_range() {
        Some(r) => format!("{} → {} ({} days)", r.start(), r.end(), r.len_days()),
        None => match state.calendar_range.range_start() {
            Some(start) => format!("{start} → choose an end date"),
            None => "No range selected".to_string(),
        },
    };

    specimen(
        "Calendar",
        "Inline month grid supporting single dates or ranges, 2D roving \
         keyboard focus, and decade drill-down — no overlay required.",
        vstack([cal, note(readout)]).gap(Space::Md).build(),
    )
}

fn selects(state: &WidgetsDemoState) -> View {
    let row = hstack([
        cell(
            "Size",
            select(
                &["Small", "Medium", "Large", "Extra Large"],
                &state.selected_size,
                &state.size_open,
            )
            .build(),
        ),
        cell(
            "Color",
            select(
                &["Red", "Green", "Blue", "Yellow"],
                &state.selected_color,
                &state.color_open,
            )
            .placeholder("Pick a color…")
            .build(),
        ),
        cell(
            "Disabled",
            select_static(&["Locked"], Some(0)).disabled(true).build(),
        ),
    ])
    .gap(Space::Lg)
    .build();

    specimen(
        "Select",
        "A dropdown over the overlay layer: it flips when it would run off \
         screen, and closes on Escape or an outside click.",
        row,
    )
}

fn color_specimen(state: &WidgetsDemoState) -> View {
    let hsv = state.picker_hsv.get();

    // The picker fills its container; cap it so the saturation/value field
    // keeps a usable aspect ratio instead of stretching the card's full width.
    let picker = color_picker(&state.picker_hsv)
        .swatch_size(32.0)
        .on_change({
            let resolved = state.picker_color.clone();
            move |color| resolved.set(color)
        })
        .build()
        .with_style(|s| s.max_width(340.0));

    let presets = hstack(
        PRESETS
            .iter()
            .map(|(name, color)| preset(state, name, *color)),
    )
    .gap(Space::Lg)
    .build();

    let live_color = state.picker_color.get();
    let live_swatch = View::new().style(
        Style::new()
            .size(18.0, 18.0)
            .background(live_color)
            .corner_radius(Radius::Sm)
            .border(1.0, colors().border),
    );
    let readout = hstack([
        live_swatch,
        note(format!(
            "{}   ·   H {:.0}°   S {:.0}%   V {:.0}%",
            hsv.to_hex_string(),
            hsv.h,
            hsv.s * 100.0,
            hsv.v * 100.0,
        )),
    ])
    .gap(Space::Sm)
    .build();

    specimen(
        "Color picker",
        "Drag the saturation/value field or the hue bar. Both write one HSV \
         signal, so the swatch and the readout never disagree.",
        vstack([picker, cell("Presets", presets), readout])
            .gap(Space::Lg)
            .build(),
    )
}

/// The preset swatches under the color picker.
const PRESETS: [(&str, Color); 5] = [
    ("Red", Color::hex(0xEF4444)),
    ("Amber", Color::hex(0xF59E0B)),
    ("Green", Color::hex(0x22C55E)),
    ("Blue", Color::hex(0x2563EB)),
    ("Violet", Color::hex(0x8B5CF6)),
];

fn preset(state: &WidgetsDemoState, name: &str, color: Color) -> View {
    let swatch = View::new().style(
        Style::new()
            .size(24.0, 24.0)
            .background(color)
            .corner_radius(Radius::Sm),
    );

    let row = hstack([swatch, label(name).caption().build()])
        .gap(Space::Sm)
        .build();

    interactive_surface(row)
        .label(format!("Preset {name}"))
        .padding_vh(Space::Xs, Space::Sm)
        .corner_radius(Radius::Sm)
        .on_click({
            let hsv = state.picker_hsv.clone();
            let resolved = state.picker_color.clone();
            move || {
                hsv.set(Hsv::from_color(color));
                resolved.set(color);
            }
        })
        .build()
}
