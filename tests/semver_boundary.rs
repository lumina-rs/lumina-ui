//! External-crate ergonomics and SemVer boundary verification.
//!
//! Confirms that every `#[non_exhaustive]` theme, token, tool, and widget
//! configuration struct can be constructed and customized cleanly from outside
//! `lumina_ui` via `::build(|t| ...)` / `.with(|t| ...)` (without `E0639`
//! struct-update failures), and that `SplitViewTheme::{divider_inset,
//! divider_hit_width}` flow through `split_view` and serde config round-trips.

use lumina::{Color, Style, View, ViewTree};
use lumina_ui::icons::WidgetIcons;
use lumina_ui::theme::{
    BadgeTheme, BreadcrumbTheme, ButtonSurface, ButtonTheme, CalendarTheme, CheckboxTheme,
    CodeEditorTheme, ContextMenuTheme, ControlSize, ControlSizeMetrics, DefaultTheme, DialogTheme,
    DragTheme, FocusRingTheme, Gloss, HandleTheme, HighlightAnchor, IconButtonMetrics,
    InteractionStates, LabelTheme, ListTheme, MagnifierTheme, MarkdownTheme, MenuBarTheme,
    MenuTheme, PanelTheme, PopoverTheme, ProgressTheme, RadioTheme, ScrollViewTheme, SelectTheme,
    ShadowPreset, ShortcutTheme, SliderTheme, SplitViewTheme, StatusBarTheme, SurfaceHighlight,
    SurfaceLabel, SyntaxPalette, TableTheme, TabsTheme, TextInputTheme, Theme, ThemeColors,
    ThemeTiming, ThumbVisuals, ToastTheme, ToggleTheme, ToolbarTheme, TooltipTheme,
};
use lumina_ui::widgets::{
    HandleVisibility, ScrollToStep, ScrollbarConfig, ScrollbarState, ToolbarPriority, split_view,
};

#[test]
fn external_theme_build_and_with_ergonomics() {
    let accent = Color::hex(0x7C3AED);

    let theme = DefaultTheme::build(|t| {
        t.colors = ThemeColors::build(|c| {
            c.primary = accent;
        });
        t.timing = ThemeTiming::build(|tm| {
            tm.tooltip_delay = std::time::Duration::from_millis(350);
        });
        t.focus_ring = FocusRingTheme::build(|f| {
            f.width = 2.5;
        });
        t.button = ButtonTheme::build(|b| {
            b.primary_background = Some(accent);
            b.corner_radius = 12.0;
        });
        t.text_input = TextInputTheme::build(|ti| {
            ti.corner_radius = 8.0;
        });
        t.checkbox = CheckboxTheme::build(|cb| {
            cb.size = 18.0;
        });
        t.toggle = ToggleTheme::build(|tg| {
            tg.track_width = 44.0;
        });
        t.radio = RadioTheme::build(|r| {
            r.circle_size = 18.0;
        });
        t.progress = ProgressTheme::build(|p| {
            p.bar_height = 6.0;
        });
        t.slider = SliderTheme::build(|s| {
            s.thumb =
                InteractionStates::uniform(ThumbVisuals::solid(18.0, Color::WHITE)).with(|st| {
                    st.pressed = Some(ThumbVisuals::build(|tv| {
                        tv.size = 22.0;
                        tv.color = accent;
                    }));
                });
        });
        t.label = LabelTheme::build(|l| {
            l.color = Some(Color::hex(0x111827));
        });
        t.panel = PanelTheme::build(|p| {
            p.corner_radius = 10.0;
        });
        t.list = ListTheme::build(|l| {
            l.item_height = 34.0;
        });
        t.menu = MenuTheme::build(|m| {
            m.corner_radius = 8.0;
        });
        t.context_menu = ContextMenuTheme::build(|cm| {
            cm.flip = false;
        });
        t.menu_bar = MenuBarTheme::build(|mb| {
            mb.height = 30.0;
        });
        t.select = SelectTheme::build(|sel| {
            sel.trigger_min_width = 140.0;
        });
        t.tabs = TabsTheme::build(|tb| {
            tb.indicator_height = 3.0;
        });
        t.toast = ToastTheme::build(|ts| {
            ts.corner_radius = 10.0;
        });
        t.scroll_view = ScrollViewTheme::build(|sv| {
            sv.scrollbar_width = 10.0;
        });
        t.split_view = SplitViewTheme::build(|sv| {
            sv.divider_width = 1.0;
            sv.divider_hit_width = 14.0;
            sv.divider_inset = 12.0;
        });
        t.table = TableTheme::build(|tb| {
            tb.row_height = 32.0;
        });
        t.selection_handles = HandleTheme::build(|h| {
            h.knob_size = 14.0;
        });
        t.selection_magnifier = MagnifierTheme::build(|m| {
            m.zoom = 1.6;
        });
        t.badge = BadgeTheme::build(|b| {
            b.height = 22.0;
        });
        t.toolbar = ToolbarTheme::build(|tb| {
            tb.height = 38.0;
        });
        t.breadcrumb = BreadcrumbTheme::build(|bc| {
            bc.gap = 4.0;
        });
        t.status_bar = StatusBarTheme::build(|sb| {
            sb.height = 24.0;
        });
        t.tooltip = TooltipTheme::build(|tt| {
            tt.padding_horizontal = 10.0;
        });
        t.popover = PopoverTheme::build(|pv| {
            pv.corner_radius = 10.0;
        });
        t.shortcut = ShortcutTheme::build(|sc| {
            sc.overlay_width = 480.0;
        });
        t.drag = DragTheme::build(|d| {
            d.preview_opacity = 0.85;
        });
        t.dialog = DialogTheme::build(|d| {
            d.width = 460.0;
        });
        t.markdown = MarkdownTheme::build(|m| {
            m.blockquote_border_width = 4.0;
        });
        t.calendar = CalendarTheme::build(|c| {
            c.cell_size = 34.0;
        });
        t.icon_button = IconButtonMetrics::build(|ib| {
            ib.visual_size = 26.0;
        });
    });

    assert_eq!(theme.colors().primary, accent);
    assert_eq!(theme.button().corner_radius, 12.0);
    assert_eq!(theme.split_view().divider_hit_width, 14.0);
    assert_eq!(theme.split_view().divider_inset, 12.0);

    // Chained `.with` updates an existing theme cleanly.
    let refined = theme.clone().with(|t| {
        t.button = t.button.clone().with(|b| {
            b.corner_radius = 4.0;
        });
    });
    assert_eq!(refined.button().corner_radius, 4.0);
    assert_eq!(refined.button().primary_background, Some(accent));

    // Sub-token structs without `Default` or with `Default`.
    let _syntax = SyntaxPalette::build(|s| {
        s.keyword = Some(accent);
    });
    let _code_editor = CodeEditorTheme::build(|ce| {
        ce.background = Some(Color::hex(0x1E1E2E));
    });
    let _shadow = ShadowPreset::new(8.0, Color::BLACK.with_alpha(0.2), [0.0, 2.0]).with(|s| {
        s.softness = 12.0;
    });
    let _surface_label = SurfaceLabel::build(|sl| {
        sl.letter_spacing = 0.5;
    });
    let _highlight = SurfaceHighlight::new(
        2.0,
        10.0,
        HighlightAnchor::Top(1.0),
        vec![
            (Color::WHITE.with_alpha(0.5), 0.0),
            (Color::TRANSPARENT, 1.0),
        ],
    )
    .with(|h| {
        h.blur = 2.0;
        h.above_label = true;
    });
    let _button_surface = ButtonSurface::new(vec![(accent, 0.0), (Color::BLACK, 1.0)]).with(|bs| {
        bs.hover_brightness = 0.08;
        bs.label = Some(_surface_label);
        bs.highlights.push(_highlight);
    });
    let _gloss = Gloss::new(vec![(Color::WHITE, 0.0), (Color::BLACK, 1.0)]).with(|g| {
        g.shadows.clear();
    });
    let _metrics = ControlSizeMetrics::default_for(ControlSize::Small).with(|m| {
        m.height_scale = 0.80;
    });
    let _icons = WidgetIcons::build(|icons| {
        let _ = icons.close;
    });
}

#[test]
fn external_split_view_theme_fields_drive_layout_and_hit_testing() {
    let custom = DefaultTheme::build(|t| {
        t.split_view = SplitViewTheme::build(|sv| {
            sv.divider_width = 1.0;
            sv.divider_hit_width = 13.0;
            sv.divider_inset = 10.0;
        });
    });

    let ratio = lumina::Signal::new(0.5);
    let key = format!("__split_divider_{:?}", ratio.id());
    let root = View::new()
        .style(Style::new().width(301.0).height(160.0))
        .child(
            split_view(
                View::new().style(Style::new().width_percent(100.0).height_percent(100.0)),
                View::new().style(Style::new().width_percent(100.0).height_percent(100.0)),
            )
            .ratio(&ratio)
            .theme(&custom)
            .build(),
        );
    let mut tree = ViewTree::new(root).expect("tree");
    tree.compute_layout(301.0, 160.0).expect("layout");

    let divider_id = tree.find_view_by_key(&key).expect("divider");
    let bounds = tree.get_bounds(divider_id).expect("bounds");
    assert!((bounds.y - 10.0).abs() < 0.5);
    assert!((bounds.height - 140.0).abs() < 0.5);
    // 13px hit width on 1px bar gives ±6px slop.
    assert_eq!(tree.node_at(bounds.x - 5.5, 80.0), Some(divider_id));
    assert_ne!(tree.node_at(bounds.x - 7.0, 80.0), Some(divider_id));
}

#[test]
fn external_scrollbar_and_enum_ergonomics() {
    let cfg = ScrollbarConfig::build(|c| {
        c.width = 10.0;
        c.padding = 3.0;
    })
    .with(|c| {
        c.radius = 5.0;
    });
    assert_eq!(cfg.width, 10.0);
    assert_eq!(cfg.radius, 5.0);

    let state = ScrollbarState::build(|s| {
        s.hovered = true;
    })
    .with(|s| {
        s.visible = true;
    });
    assert!(state.hovered && state.visible);

    // Confirm newly #[non_exhaustive] widget enums match cleanly with wildcard arms.
    let step = ScrollToStep::WhenFocused;
    assert!(matches!(step, ScrollToStep::WhenFocused | _));
    let handle = HandleVisibility::Always;
    assert!(matches!(handle, HandleVisibility::Always | _));
    let prio = ToolbarPriority::High;
    assert!(matches!(prio, ToolbarPriority::High | _));
}

#[cfg(feature = "overlays")]
#[test]
fn external_overlay_enum_ergonomics() {
    use lumina_ui::overlay::{PopoverSurface, TooltipContent};

    let surface = PopoverSurface::Themed;
    assert!(matches!(surface, PopoverSurface::Themed | _));

    let content = TooltipContent::Text("Hello".to_string());
    assert!(matches!(content, TooltipContent::Text(_) | _));
}

#[cfg(feature = "serde")]
#[test]
fn external_theme_config_seed_shadow_scale_and_split_view_serde() {
    use lumina_ui::theme::{ShadowScale, ThemeConfig, ThemeSeed};

    let cfg = ThemeConfig::build(|c| {
        c.name = Some("Custom".to_string());
        c.seed = Some(ThemeSeed::build(|s| {
            s.accent = Color::hex(0x0D9488);
            s.radius_scale = 1.25;
        }));
        c.shadows = ShadowScale::build(|sc| {
            sc.md = ShadowPreset::new(10.0, Color::BLACK.with_alpha(0.25), [0.0, 4.0]);
        });
        c.split_view = SplitViewTheme::build(|sv| {
            sv.divider_width = 1.0;
            sv.divider_hit_width = 14.0;
            sv.divider_inset = 16.0;
        });
    });

    let toml_text = cfg.to_toml().expect("serialize ThemeConfig to TOML");
    let decoded = ThemeConfig::from_toml(&toml_text).expect("deserialize ThemeConfig from TOML");
    assert_eq!(decoded.split_view.divider_width, 1.0);
    assert_eq!(decoded.split_view.divider_hit_width, 14.0);
    assert_eq!(decoded.split_view.divider_inset, 16.0);

    // Older TOML omitting divider_hit_width and divider_inset keeps defaults (8.0 and 0.0).
    let legacy = "[split_view]\ndivider_width = 2.0\n";
    let legacy_cfg = ThemeConfig::from_toml(legacy).expect("deserialize legacy split_view TOML");
    assert_eq!(legacy_cfg.split_view.divider_width, 2.0);
    assert_eq!(legacy_cfg.split_view.divider_hit_width, 8.0);
    assert_eq!(legacy_cfg.split_view.divider_inset, 0.0);
}

#[cfg(feature = "trace-viewer")]
#[test]
fn external_trace_scope_config_callbacks_and_enums() {
    use lumina_ui::tools::{
        FlamegraphViewMode, TraceScopeCallbacks, TraceScopeConfig, WireframeLayer,
    };

    let cfg = TraceScopeConfig::build(|c| {
        c.show_wireframe = false;
        c.redact_on_save = true;
    })
    .with(|c| {
        c.show_counters = false;
    });
    assert!(!cfg.show_wireframe);
    assert!(cfg.redact_on_save);
    assert!(!cfg.show_counters);

    let callbacks = TraceScopeCallbacks::build(|cb| {
        cb.on_select_view = Some(std::rc::Rc::new(|_id| {}));
    });
    assert!(callbacks.on_select_view.is_some());

    let mode = FlamegraphViewMode::Frame;
    assert!(matches!(mode, FlamegraphViewMode::Frame | _));
    let layer = WireframeLayer::Damage;
    assert!(matches!(layer, WireframeLayer::Damage | _));
}
