//! Interactive Trace Scope demo preloaded with a realistic 48-frame capture.
//!
//! Run natively:
//!   cargo run --example trace_scope_demo --features trace-viewer
//!
//! Render a headless PNG preview:
//!   cargo run --example trace_scope_demo --features trace-viewer,headless -- --snap trace_scope.png --size 1280x800 --scale 2

use lumina::{ColorScheme, Key, Modifier, PreferenceOverrides, Shortcut};
use lumina_ui::theme::{FrostedTheme, ObsidianTheme, ThemeContext};
use lumina_ui::tools::TraceScopePanel;
use lumina_ui::{TraceCapture, TraceSession};

fn build_demo_session() -> TraceSession {
    use lumina_ui::TraceRingConfig;
    use tracing_subscriber::layer::SubscriberExt;

    // Build a realistic 48-frame capture through the real TraceRingLayer so
    // every span, event, GPU pass, damage rect, and swimlane exercises the live path.
    let (layer, handle) = lumina_ui::TraceRingLayer::new(
        TraceRingConfig::default()
            .with_app_name("inventory-studio")
            .with_target_fps(60.0),
    );
    let subscriber = tracing_subscriber::registry().with(layer);

    let wire_tree = lumina::ViewTree::new(
        lumina::View::new()
            .key("app_root")
            .style(lumina::Style::new().width(1280.0).height(800.0).row())
            .children([
                lumina::View::new()
                    .key("sidebar")
                    .style(lumina::Style::new().width(240.0).height(800.0)),
                lumina::View::new()
                    .key("main_area")
                    .style(lumina::Style::new().flex_grow(1.0).height(800.0).column())
                    .children([
                        lumina::View::new()
                            .key("toolbar")
                            .style(lumina::Style::new().height(48.0).width_percent(100.0)),
                        lumina::View::new()
                            .key("content_grid")
                            .style(
                                lumina::Style::new()
                                    .flex_grow(1.0)
                                    .width_percent(100.0)
                                    .padding(lumina::Space::Lg)
                                    .gap(lumina::Space::Md)
                                    .row(),
                            )
                            .children([
                                lumina::View::new()
                                    .key("card_orders")
                                    .style(lumina::Style::new().width(320.0).height(260.0)),
                                lumina::View::new()
                                    .key("card_metrics")
                                    .style(lumina::Style::new().width(360.0).height(260.0)),
                                lumina::View::new()
                                    .key("card_inspector")
                                    .style(lumina::Style::new().flex_grow(1.0).height(520.0)),
                            ]),
                    ]),
            ]),
    )
    .ok()
    .map(|mut tree| {
        let _ = tree.compute_layout(1280.0, 800.0);
        tree
    });

    tracing::subscriber::with_default(subscriber, || {
        for frame in 1_u64..=48 {
            let _f = lumina::trace_frame_span(frame, 1280, 800).entered();
            if let Some(ref tree) = wire_tree {
                handle.record_wireframe(tree);
            }

            let is_spike = frame == 29;
            let is_menu = frame == 14 || frame == 18;
            let is_drag = (24..=29).contains(&frame);

            {
                let _input = tracing::trace_span!("ViewTree::handle_window_event").entered();
                if frame == 10 {
                    tracing::debug!(key = "save_btn", delay_ms = 400_u64, "tooltip shown");
                }
                if frame == 14 {
                    tracing::debug!(item = 2_u64, "menu: submenu opened");
                }
                if frame == 18 {
                    tracing::debug!("back request consumed by overlay layer");
                    tracing::debug!(
                        key = "file_menu",
                        kind = "menu",
                        reason = "Escape",
                        "overlay dismissed"
                    );
                }
                if frame == 24 {
                    tracing::trace!(
                        view_id = 5_u64,
                        type_name = "OrderCard",
                        threshold = 5.0_f64,
                        "DragInteraction::new — pending"
                    );
                }
                if frame == 26 {
                    tracing::trace!(view_id = 6_u64, "DragInteraction — entered target");
                }
                if is_spike {
                    tracing::trace!(view_id = 6_u64, "DragInteraction — dropped on target");
                }
            }

            {
                let _layout = tracing::trace_span!(
                    "ViewTree::compute_layout_with_text",
                    width = 1280.0_f64,
                    height = 800.0_f64
                )
                .entered();
                if is_spike || is_menu {
                    let _diff = tracing::debug_span!("view_tree_diff_with_text").entered();
                    if is_spike {
                        std::thread::sleep(std::time::Duration::from_millis(12));
                        tracing::debug!(
                            created = 18_u32,
                            style_updated = 9_u32,
                            children_updated = 4_u32,
                            fully_reused = 69_u32,
                            "layout diff with text complete"
                        );
                    } else {
                        std::thread::sleep(std::time::Duration::from_millis(2));
                        tracing::debug!(
                            created = 3_u32,
                            style_updated = 2_u32,
                            children_updated = 1_u32,
                            fully_reused = 94_u32,
                            "layout diff with text complete"
                        );
                    }
                } else {
                    std::thread::sleep(std::time::Duration::from_micros(650));
                    tracing::debug!(
                        created = 0_u32,
                        style_updated = 1_u32,
                        children_updated = 0_u32,
                        fully_reused = 99_u32,
                        "layout diff with text complete"
                    );
                }
            }

            if is_spike {
                let _app = tracing::info_span!("sync_inventory_rows", rows = 240_u64).entered();
                std::thread::sleep(std::time::Duration::from_millis(5));
                tracing::warn!(rows = 240_u64, "unkeyed repeater rebuilt 18 rows");
            }

            {
                let _comp =
                    tracing::trace_span!("Compositor::render_clipped_quads", groups = 6_u64)
                        .entered();
                if is_spike {
                    tracing::trace!(
                        x = 264_u32,
                        y = 72_u32,
                        w = 320_u32,
                        h = 260_u32,
                        "Damage region marked"
                    );
                    tracing::trace!(
                        x = 600_u32,
                        y = 72_u32,
                        w = 360_u32,
                        h = 260_u32,
                        "Damage region marked"
                    );
                    tracing::trace!(
                        x = 240_u32,
                        y = 0_u32,
                        w = 1040_u32,
                        h = 48_u32,
                        "Damage region marked"
                    );
                    tracing::debug!(
                        sigma = 48.0_f64,
                        "Kawase cannot reach sigma; escalating to DualFilter"
                    );
                    tracing::debug!(y = 128_u32, glyphs = 24_u32, "Evicted a glyph atlas shelf");
                    tracing::trace!(
                        instances = 168_u32,
                        batches = 14_u32,
                        has_blur = true,
                        material_count = 5_u32,
                        buffer = "foreground",
                        "quad buffer upload"
                    );
                } else if is_drag {
                    tracing::trace!(
                        x = 264_u32,
                        y = 72_u32,
                        w = 320_u32,
                        h = 260_u32,
                        "Damage region marked"
                    );
                    tracing::trace!(
                        instances = 124_u32,
                        batches = 4_u32,
                        has_blur = true,
                        material_count = 3_u32,
                        buffer = "foreground",
                        "quad buffer upload"
                    );
                } else {
                    tracing::trace!(
                        x = 264_u32,
                        y = 72_u32,
                        w = 180_u32,
                        h = 44_u32,
                        "Damage region marked"
                    );
                    tracing::trace!(
                        instances = 96_u32,
                        batches = 3_u32,
                        has_blur = false,
                        material_count = 2_u32,
                        buffer = "background",
                        "quad buffer upload"
                    );
                }
                tracing::trace!(
                    glyphs = if is_spike { 640_u32 } else { 310_u32 },
                    pipeline = "styled",
                    "text buffer upload"
                );
                std::thread::sleep(std::time::Duration::from_micros(if is_spike {
                    2200
                } else {
                    700
                }));
            }

            // Emit 1-frame-delayed GPU timings for the previous frame
            if frame > 1 {
                let prev = frame - 1;
                let prev_spike = prev == 29;
                let shape_us = if prev_spike { 2140.0 } else { 620.0 };
                let blur_us = if prev_spike { 1680.0 } else { 240.0 };
                let text_us = if prev_spike { 920.0 } else { 380.0 };
                let comp_us = 310.0;
                tracing::debug!(
                    frame,
                    gpu_frame = prev,
                    gpu_us = shape_us,
                    pass = "shape_pass",
                    "GPU pass timing"
                );
                tracing::debug!(
                    frame,
                    gpu_frame = prev,
                    gpu_us = blur_us,
                    pass = "dual_filter_blur",
                    "GPU pass timing"
                );
                tracing::debug!(
                    frame,
                    gpu_frame = prev,
                    gpu_us = text_us,
                    pass = "styled_text",
                    "GPU pass timing"
                );
                tracing::debug!(
                    frame,
                    gpu_frame = prev,
                    gpu_us = comp_us,
                    pass = "composite",
                    "GPU pass timing"
                );
                tracing::debug!(
                    frame,
                    gpu_frame = prev,
                    gpu_total_us = shape_us + blur_us + text_us + comp_us,
                    passes = 4_u32,
                    "GPU frame timing"
                );
            }
        }
    });

    // Round-trip through the binary .lumina-trace format to validate end-to-end
    let bytes = handle.dump_to_bytes();
    TraceCapture::decode_bytes(&bytes)
        .unwrap_or_else(|_| handle.freeze_capture())
        .into_session()
}

fn main() -> Result<(), lumina_ui::AppRunError> {
    let use_light = std::env::args().any(|a| a == "--light")
        || std::env::var("LUMINA_THEME")
            .map(|v| v.eq_ignore_ascii_case("light"))
            .unwrap_or(false);
    ThemeContext::set_current(ThemeContext::new(FrostedTheme::new(), ObsidianTheme::new()));
    lumina_ui::set_preference_overrides(PreferenceOverrides {
        color_scheme: Some(if use_light {
            ColorScheme::Light
        } else {
            ColorScheme::Dark
        }),
        ..lumina_ui::preference_overrides()
    });
    let mut panel = TraceScopePanel::new();
    panel.load_session(build_demo_session());

    lumina_ui::app("Lumina Trace Scope — Demo")
        .size(1280, 800)
        .shortcut(
            Shortcut::new(Modifier::Primary, Key::D),
            "Toggle Dark Mode",
            lumina_ui::toggle_color_scheme,
        )
        .build(move |_cx| panel.build_embedded_view())
        .run()
}
