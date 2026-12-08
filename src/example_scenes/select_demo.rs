//! Scene function for `examples/select_demo.rs`.

use lumina::{ColorScheme, Signal, Style, View};

use crate::icons::WidgetIcons;
use crate::layout::{hstack, label, spacer, vstack};
use crate::theme::{
    FrostedTheme, ListTheme, ObsidianTheme, RadiusScale, SelectTheme, Space, SpacingScale, Theme,
    ThemeColors, ThemeContext, ThemeTiming,
};
use crate::widgets::{ButtonVariant, button, select, slider};

// =============================================================================
// Theme wrapper
// =============================================================================

/// Theme wrapper that overrides menu/list fields from signal values.
///
/// The dropdown's own appearance lives on [`MenuTheme`], because that is what
/// `select` passes to the `Menu` it opens.
pub struct DemoTheme {
    inner: Box<dyn Theme>,
    menu_override: crate::theme::MenuTheme,
    list_override: ListTheme,
}

impl DemoTheme {
    /// Creates a demo theme with custom select/list overrides.
    pub fn new(
        inner: Box<dyn Theme>,
        menu_radius: f32,
        menu_border: f32,
        item_radius: f32,
        highlight_inset: f32,
    ) -> Self {
        let base_menu = inner.menu().clone();
        let base_list = inner.list().clone();

        Self {
            menu_override: crate::theme::MenuTheme {
                corner_radius: menu_radius,
                border_width: menu_border,
                ..base_menu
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
    fn colors(&self) -> &ThemeColors {
        self.inner.colors()
    }
    fn spacing(&self) -> &SpacingScale {
        self.inner.spacing()
    }
    fn radii(&self) -> &RadiusScale {
        self.inner.radii()
    }
    fn timing(&self) -> &ThemeTiming {
        self.inner.timing()
    }
    fn focus_ring(&self) -> &crate::theme::FocusRingTheme {
        self.inner.focus_ring()
    }
    fn font_family(&self) -> &str {
        self.inner.font_family()
    }
    fn button(&self) -> &crate::theme::ButtonTheme {
        self.inner.button()
    }
    fn text_input(&self) -> &crate::theme::TextInputTheme {
        self.inner.text_input()
    }
    fn checkbox(&self) -> &crate::theme::CheckboxTheme {
        self.inner.checkbox()
    }
    fn slider(&self) -> &crate::theme::SliderTheme {
        self.inner.slider()
    }
    fn label(&self) -> &crate::theme::LabelTheme {
        self.inner.label()
    }
    fn panel(&self) -> &crate::theme::PanelTheme {
        self.inner.panel()
    }
    fn list(&self) -> &ListTheme {
        &self.list_override
    }
    fn menu(&self) -> &crate::theme::MenuTheme {
        &self.menu_override
    }
    fn menu_bar(&self) -> &crate::theme::MenuBarTheme {
        self.inner.menu_bar()
    }
    fn select(&self) -> &SelectTheme {
        self.inner.select()
    }
    fn scroll_view(&self) -> &crate::theme::ScrollViewTheme {
        self.inner.scroll_view()
    }
    fn tabs(&self) -> &crate::theme::TabsTheme {
        self.inner.tabs()
    }
    fn toast(&self) -> &crate::theme::ToastTheme {
        self.inner.toast()
    }
    fn toggle(&self) -> &crate::theme::ToggleTheme {
        self.inner.toggle()
    }
    fn radio(&self) -> &crate::theme::RadioTheme {
        self.inner.radio()
    }
    fn progress(&self) -> &crate::theme::ProgressTheme {
        self.inner.progress()
    }
    fn split_view(&self) -> &crate::theme::SplitViewTheme {
        self.inner.split_view()
    }
    fn table(&self) -> &crate::theme::TableTheme {
        self.inner.table()
    }
    fn icon_button(&self) -> &crate::theme::IconButtonMetrics {
        self.inner.icon_button()
    }
    fn widget_icons(&self) -> Option<crate::icons::WidgetIcons> {
        self.inner.widget_icons()
    }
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
) -> View {
    let lbl = label(name).body().build().with_style(|s| s.width(160.0));

    let s = slider(signal)
        .key(name)
        .range(min, max)
        .build()
        .with_style(|s| s.width(200.0));

    let val = label(value_text)
        .caption()
        .build()
        .with_style(|s| s.width(60.0));

    hstack([lbl, s, val]).gap(Space::Lg).build()
}

#[allow(clippy::too_many_arguments)]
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
// Scene
// =============================================================================

/// Builds the select demo view.
#[allow(clippy::too_many_arguments)]
pub fn scene(
    dark: bool,
    selected: &Signal<Option<usize>>,
    open: &Signal<bool>,
    menu_radius: &Signal<f32>,
    menu_border: &Signal<f32>,
    item_radius: &Signal<f32>,
    highlight_inset: &Signal<f32>,
    icons: Option<WidgetIcons>,
) -> View {
    let base: Box<dyn Theme> = if dark {
        let mut t = ObsidianTheme::new();
        if let Some(icons) = icons {
            t = t.with_widget_icons(icons);
        }
        Box::new(t)
    } else {
        let mut t = FrostedTheme::new();
        if let Some(icons) = icons {
            t = t.with_widget_icons(icons);
        }
        Box::new(t)
    };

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
        .on_click(crate::toggle_color_scheme);

    let header = hstack([
        label("Select Theme Playground").title().into(),
        spacer().into(),
        theme_btn,
    ])
    .build();

    // Select widget
    let select_widget = select(
        &["Apple", "Banana", "Cherry", "Date", "Elderberry", "Fig"],
        selected,
        open,
    )
    .placeholder("Pick a fruit...")
    .theme(&demo)
    .build();

    let select_section = vstack([label("Dropdown").body().into(), select_widget])
        .gap(Space::Md)
        .build();

    // Slider controls
    let mr_val = menu_radius.get();
    let mb_val = menu_border.get();
    let ir_val = item_radius.get();
    let hi_val = highlight_inset.get();

    let controls = vstack([
        label("Theme Settings").heading().into(),
        build_slider_row(
            "Menu Corner Radius",
            &format!("{:.0}px", mr_val),
            menu_radius,
            0.0,
            16.0,
        ),
        build_slider_row(
            "Menu Border Width",
            &format!("{:.1}px", mb_val),
            menu_border,
            0.0,
            3.0,
        ),
        build_slider_row(
            "Item Radius",
            &format!("{:.0}px", ir_val),
            item_radius,
            0.0,
            12.0,
        ),
        build_slider_row(
            "Highlight Inset",
            &format!("{:.0}px", hi_val),
            highlight_inset,
            0.0,
            12.0,
        ),
        label("Presets").caption().into(),
        hstack([
            build_preset_button(
                "Default",
                8.0,
                0.5,
                0.0,
                0.0,
                menu_radius,
                menu_border,
                item_radius,
                highlight_inset,
            ),
            build_preset_button(
                "Sharp (XFCE)",
                0.0,
                1.0,
                0.0,
                0.0,
                menu_radius,
                menu_border,
                item_radius,
                highlight_inset,
            ),
            build_preset_button(
                "Pill Inset",
                8.0,
                0.5,
                6.0,
                4.0,
                menu_radius,
                menu_border,
                item_radius,
                highlight_inset,
            ),
            build_preset_button(
                "Rounded Items",
                12.0,
                0.5,
                4.0,
                0.0,
                menu_radius,
                menu_border,
                item_radius,
                highlight_inset,
            ),
        ])
        .gap(Space::Md)
        .build(),
        label(format!(
            "menu_corner_radius: {:.1}  menu_border_width: {:.1}  item_radius: {:.1}  highlight_inset: {:.1}",
            mr_val, mb_val, ir_val, hi_val
        ))
        .caption()
        .into(),
    ])
    .gap(Space::Lg)
    .build();

    let footer = label("\u{2318}D: Theme  |  Q / Esc: Quit").caption().into();

    // Main layout
    let content = vstack([header, select_section, controls, spacer().into(), footer])
        .gap(Space::Xl)
        .build()
        .with_style(|s| s.width_percent(100.0).flex_grow(1.0));

    View::new()
        .style(
            Style::new()
                .column()
                .width_percent(100.0)
                .height_percent(100.0)
                .padding(Space::Px(32.0))
                .background(tc.background),
        )
        .children(vec![content])
}
