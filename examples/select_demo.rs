//! Select widget theme playground.
//!
//! Demonstrates a single select dropdown with toggleable theme settings:
//! highlight inset, menu corner radius, item radius, and border width.
//!
//! # Running
//!
//! ```bash
//! cargo run --example select_demo
//! ```

use lumina::{ColorScheme, Signal, Style, View};
use lumina_ui::layout::{hstack, label, spacer, vstack};
use lumina_ui::theme::{
    FrostedTheme, ListTheme, ObsidianTheme, SelectTheme, Theme, ThemeAnimation, ThemeColors,
    ThemeContext, ThemeRadii, ThemeSpacing,
};
use lumina_ui::widgets::{button, select, slider, ButtonVariant};
use winit::keyboard::KeyCode;

// =============================================================================
// Theme wrapper that overrides select/list fields from signals
// =============================================================================

struct DemoTheme {
    inner: Box<dyn Theme>,
    select_override: SelectTheme,
    list_override: ListTheme,
}

impl DemoTheme {
    fn new(
        inner: Box<dyn Theme>,
        menu_radius: f32,
        menu_border: f32,
        item_radius: f32,
        highlight_inset: f32,
    ) -> Self {
        let base_select = inner.select().clone();
        let base_list = inner.list().clone();

        Self {
            select_override: SelectTheme {
                menu_corner_radius: menu_radius,
                menu_border_width: menu_border,
                ..base_select
            },
            list_override: ListTheme {
                item_radius,
                highlight_inset,
                ..base_list
            },
            inner,
        }
    }
}

impl Theme for DemoTheme {
    fn colors(&self) -> &ThemeColors { self.inner.colors() }
    fn spacing(&self) -> &ThemeSpacing { self.inner.spacing() }
    fn radii(&self) -> &ThemeRadii { self.inner.radii() }
    fn animation(&self) -> &ThemeAnimation { self.inner.animation() }
    fn focus_ring(&self) -> &lumina_ui::theme::FocusRingTheme { self.inner.focus_ring() }
    fn font_family(&self) -> &str { self.inner.font_family() }
    fn button(&self) -> &lumina_ui::theme::ButtonTheme { self.inner.button() }
    fn text_input(&self) -> &lumina_ui::theme::TextInputTheme { self.inner.text_input() }
    fn checkbox(&self) -> &lumina_ui::theme::CheckboxTheme { self.inner.checkbox() }
    fn slider(&self) -> &lumina_ui::theme::SliderTheme { self.inner.slider() }
    fn label(&self) -> &lumina_ui::theme::LabelTheme { self.inner.label() }
    fn panel(&self) -> &lumina_ui::theme::PanelTheme { self.inner.panel() }
    fn list(&self) -> &ListTheme { &self.list_override }
    fn menu(&self) -> &lumina_ui::theme::MenuTheme { self.inner.menu() }
    fn menu_bar(&self) -> &lumina_ui::theme::MenuBarTheme { self.inner.menu_bar() }
    fn select(&self) -> &SelectTheme { &self.select_override }
    fn scroll_view(&self) -> &lumina_ui::theme::ScrollViewTheme { self.inner.scroll_view() }
    fn tabs(&self) -> &lumina_ui::theme::TabsTheme { self.inner.tabs() }
    fn toast(&self) -> &lumina_ui::theme::ToastTheme { self.inner.toast() }
    fn toggle(&self) -> &lumina_ui::theme::ToggleTheme { self.inner.toggle() }
    fn radio(&self) -> &lumina_ui::theme::RadioTheme { self.inner.radio() }
    fn progress(&self) -> &lumina_ui::theme::ProgressTheme { self.inner.progress() }
    fn split_view(&self) -> &lumina_ui::theme::SplitViewTheme { self.inner.split_view() }
    fn table(&self) -> &lumina_ui::theme::TableTheme { self.inner.table() }
    fn icon_button(&self) -> &lumina_ui::theme::IconButtonMetrics { self.inner.icon_button() }
}

// =============================================================================
// Helpers
// =============================================================================

fn build_slider_row(
    name: &str,
    value_text: &str,
    signal: &Signal<f32>,
    min: f32,
    max: f32,
    tc: &ThemeColors,
) -> View {
    let lbl = label(name)
        .font_size(13.0)
        .color(tc.text)
        .build()
        .with_style(|s| s.width(160.0));

    let s = slider(signal)
        .key(name)
        .range(min, max)
        .build()
        .with_style(|s| s.width(200.0));

    let val = label(value_text)
        .font_size(12.0)
        .color(tc.text_secondary)
        .build()
        .with_style(|s| s.width(60.0));

    hstack([lbl, s, val]).gap(12.0).build()
}

fn build_preset_button(
    name: &str,
    radius: f32,
    border: f32,
    item_r: f32,
    inset: f32,
    mr: &Signal<f32>,
    mb: &Signal<f32>,
    ir: &Signal<f32>,
    hi: &Signal<f32>,
) -> View {
    let mr = mr.clone();
    let mb = mb.clone();
    let ir = ir.clone();
    let hi = hi.clone();

    button(name)
        .variant(ButtonVariant::Secondary)
        .build()
        .on_click(move || {
            mr.set(radius);
            mb.set(border);
            ir.set(item_r);
            hi.set(inset);
        })
}

// =============================================================================
// Main
// =============================================================================

fn main() {
    let dark_mode = Signal::new(ColorScheme::detect().is_dark());
    let selected = Signal::new(Some(1usize));
    let open = Signal::new(false);

    let menu_radius = Signal::new(8.0f32);
    let menu_border = Signal::new(0.5f32);
    let item_radius = Signal::new(0.0f32);
    let highlight_inset = Signal::new(0.0f32);

    lumina_ui::app("Select Theme Playground")
        .size(700, 500)
        .min_size(500, 400)
        .shortcut(KeyCode::Escape, || std::process::exit(0))
        .shortcut(KeyCode::KeyQ, || std::process::exit(0))
        .shortcut({
            let dark_mode = dark_mode.clone();
            KeyCode::KeyD
        }, {
            let dark_mode = dark_mode.clone();
            move || dark_mode.update(|d| *d = !*d)
        })
        .build({
            let dark_mode = dark_mode.clone();
            let selected = selected.clone();
            let open = open.clone();
            let menu_radius = menu_radius.clone();
            let menu_border = menu_border.clone();
            let item_radius = item_radius.clone();
            let highlight_inset = highlight_inset.clone();

            move |_cx| {
                let dark = dark_mode.get();
                let base: Box<dyn Theme> = if dark {
                    Box::new(ObsidianTheme::new())
                } else {
                    Box::new(FrostedTheme::new())
                };

                // Set ambient theme so widgets pick it up
                ThemeContext::set_current(if dark {
                    ThemeContext::from_color_scheme(ColorScheme::Dark)
                } else {
                    ThemeContext::from_color_scheme(ColorScheme::Light)
                });

                let demo = DemoTheme::new(
                    base,
                    menu_radius.get(),
                    menu_border.get(),
                    item_radius.get(),
                    highlight_inset.get(),
                );
                let tc = demo.colors().clone();

                // Title + theme toggle
                let theme_btn_label = if dark { "Light Mode" } else { "Dark Mode" };
                let theme_btn = button(theme_btn_label)
                    .variant(ButtonVariant::Ghost)
                    .build()
                    .on_click({
                        let dark_mode = dark_mode.clone();
                        move || dark_mode.update(|d| *d = !*d)
                    });

                let header = hstack([
                    label("Select Theme Playground").font_size(20.0).color(tc.text).build(),
                    spacer().into(),
                    theme_btn,
                ]).build();

                // Select widget
                let select_widget = select(
                    &["Apple", "Banana", "Cherry", "Date", "Elderberry", "Fig"],
                    &selected,
                )
                .open_signal(&open)
                .placeholder("Pick a fruit...")
                .theme(&demo)
                .build();

                let select_section = vstack([
                    label("Dropdown").font_size(14.0).color(tc.text).build(),
                    select_widget,
                ]).gap(8.0).build();

                // Slider controls
                let mr_val = menu_radius.get();
                let mb_val = menu_border.get();
                let ir_val = item_radius.get();
                let hi_val = highlight_inset.get();

                let controls = vstack([
                    label("Theme Settings").heading().into(),
                    build_slider_row("Menu Corner Radius", &format!("{:.0}px", mr_val), &menu_radius, 0.0, 16.0, &tc),
                    build_slider_row("Menu Border Width", &format!("{:.1}px", mb_val), &menu_border, 0.0, 3.0, &tc),
                    build_slider_row("Item Radius", &format!("{:.0}px", ir_val), &item_radius, 0.0, 12.0, &tc),
                    build_slider_row("Highlight Inset", &format!("{:.0}px", hi_val), &highlight_inset, 0.0, 12.0, &tc),
                    label("Presets").caption().into(),
                    hstack([
                        build_preset_button("Default", 8.0, 0.5, 0.0, 0.0, &menu_radius, &menu_border, &item_radius, &highlight_inset),
                        build_preset_button("Sharp (XFCE)", 0.0, 1.0, 0.0, 0.0, &menu_radius, &menu_border, &item_radius, &highlight_inset),
                        build_preset_button("Pill Inset", 8.0, 0.5, 6.0, 4.0, &menu_radius, &menu_border, &item_radius, &highlight_inset),
                        build_preset_button("Rounded Items", 12.0, 0.5, 4.0, 0.0, &menu_radius, &menu_border, &item_radius, &highlight_inset),
                    ]).gap(8.0).build(),
                    label(&format!(
                        "menu_corner_radius: {:.1}  menu_border_width: {:.1}  item_radius: {:.1}  highlight_inset: {:.1}",
                        mr_val, mb_val, ir_val, hi_val
                    )).font_size(11.0).color(tc.text_secondary).build(),
                ]).gap(12.0).build();

                // Main layout
                let content = vstack([header, select_section, controls])
                    .gap(24.0)
                    .build();

                View::new()
                    .style(Style::new().column().padding(32.0).background(tc.background))
                    .children(vec![content])
            }
        })
        .run();
}
