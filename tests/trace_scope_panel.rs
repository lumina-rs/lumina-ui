//! Headless layout and interactive state tests for `TraceScopePanel`.

#![cfg(feature = "trace-viewer")]

use lumina::{Style, View, ViewTree};
use lumina_ui::tools::{TraceScopePanel, WireframeLayer};
use lumina_ui::{TraceRingConfig, TraceRingLayer};
use tracing_subscriber::layer::SubscriberExt;

fn record_sample_session() -> (lumina_ui::TraceRecorderHandle, lumina_ui::TraceSession) {
    let (layer, handle) = TraceRingLayer::new(
        TraceRingConfig::default()
            .with_app_name("widget-demo")
            .with_target_fps(60.0),
    );
    let subscriber = tracing_subscriber::registry().with(layer);

    tracing::subscriber::with_default(subscriber, || {
        // Frame 1: quiet frame
        {
            let _f = lumina::trace_frame_span(1, 1280, 720).entered();
            let _l = tracing::trace_span!(
                "ViewTree::compute_layout_with_text",
                width = 1280.0_f64,
                height = 720.0_f64
            )
            .entered();
            tracing::debug!(
                created = 0_u32,
                style_updated = 1_u32,
                children_updated = 0_u32,
                fully_reused = 99_u32,
                "layout diff with text complete"
            );
        }
        // Frame 2: layout churn + damage + drag interaction
        {
            let _f = lumina::trace_frame_span(2, 1280, 720).entered();
            {
                let _l = tracing::trace_span!(
                    "ViewTree::compute_layout_with_text",
                    width = 1280.0_f64,
                    height = 720.0_f64
                )
                .entered();
                let _d = tracing::debug_span!("view_tree_diff_with_text").entered();
                tracing::debug!(
                    created = 12_u32,
                    style_updated = 5_u32,
                    children_updated = 2_u32,
                    fully_reused = 81_u32,
                    "layout diff with text complete"
                );
            }
            tracing::trace!(
                x = 80_u32,
                y = 60_u32,
                w = 400_u32,
                h = 120_u32,
                "Damage region marked"
            );
            tracing::trace!(view_id = 42_u64, "DragInteraction — entered target");
            tracing::trace!(
                instances = 84_u32,
                batches = 4_u32,
                has_blur = true,
                material_count = 2_u32,
                buffer = "foreground",
                "quad buffer upload"
            );
        }
    });

    let session = handle.freeze_capture().into_session();
    (handle, session)
}

#[test]
fn trace_scope_panel_freezes_lays_out_and_resumes_cleanly() {
    let (recorder, _session) = record_sample_session();
    assert!(recorder.is_armed());

    let mut panel = TraceScopePanel::new();
    let mut tree = ViewTree::new(View::new().style(Style::new().width(1280.0).height(720.0)))
        .expect("root tree");

    // Record wireframe on the live tree before opening
    tree.compute_layout(1280.0, 720.0).expect("initial layout");
    recorder.record_wireframe(&tree);

    // Opening frozen must disarm the recorder first so overlay rendering never pollutes capture
    panel.open_frozen(&recorder);
    assert!(!recorder.is_armed());
    assert!(panel.is_visible());
    assert!(panel.has_session());
    // Must auto-select the anomalous frame (index 1, frame #2)
    assert_eq!(panel.selected_frame(), 1);

    // Mount overlay into host ViewTree and verify headless layout succeeds cleanly
    panel.update(&mut tree);
    let overlay = tree
        .overlay_mut("__trace_scope_panel")
        .expect("trace scope overlay mounted");
    overlay
        .compute_layout(1280.0, 720.0)
        .expect("trace scope overlay layout must succeed");
    let root_bounds = overlay
        .get_bounds(overlay.root().id())
        .expect("overlay root bounds");
    assert!(root_bounds.width >= 1200.0 && root_bounds.height >= 700.0);

    // Embedded workspace view also lays out cleanly inside a desktop pane
    let embedded = panel.build_embedded_view();
    let mut embedded_tree = ViewTree::new(embedded).expect("embedded tree");
    embedded_tree
        .compute_layout(1100.0, 680.0)
        .expect("embedded trace scope layout must succeed");
    let emb_bounds = embedded_tree
        .get_bounds(embedded_tree.root().id())
        .expect("embedded bounds");
    assert!(emb_bounds.width >= 1000.0 && emb_bounds.height >= 600.0);

    // Frame navigation & wireframe layer enum coverage
    panel.select_frame(0);
    assert_eq!(panel.selected_frame(), 0);
    for layer in WireframeLayer::ALL {
        assert_eq!(WireframeLayer::from_index(layer.to_index()), layer);
    }
    assert_eq!(WireframeLayer::Damage.label(), "Damage");
    assert_eq!(WireframeLayer::DiffChurn.label(), "Diff Churn");
    assert_eq!(WireframeLayer::RenderCost.label(), "Render Cost");

    // Closing removes overlay and re-arms the flight recorder
    panel.close();
    panel.update(&mut tree);
    assert!(!panel.is_visible());
    assert!(recorder.is_armed());
    assert!(tree.overlay_mut("__trace_scope_panel").is_none());
}

#[test]
fn trace_scope_keyboard_navigation_and_theme_contrast() {
    use lumina::{InteractionContext, Key, KeyEvent, Modifiers};
    use lumina_ui::theme::{
        FrostedTheme, ObsidianTheme, Theme, ThemeContext, accessible_ink, contrast_ratio,
    };

    // Active pill ink over primary accent must meet WCAG AA (4.5:1) on both dark and light themes
    let themes: [(&str, Box<dyn Theme>); 2] = [
        ("Obsidian", Box::new(ObsidianTheme::new())),
        ("Frosted", Box::new(FrostedTheme::new())),
    ];
    for (name, theme) in &themes {
        let c = theme.colors();
        let ink = accessible_ink(c.text, c.primary, 4.5);
        assert!(
            contrast_ratio(ink, c.primary) >= 4.5,
            "active swimlane pill ink contrast must be >= 4.5 on {name}"
        );
    }

    ThemeContext::set_current(ThemeContext::new(FrostedTheme::new(), FrostedTheme::new()));
    let (_recorder, session) = record_sample_session();
    let mut panel = TraceScopePanel::new();
    panel.load_session(session);
    assert_eq!(panel.selected_frame(), 1);

    let mut tree = ViewTree::new(panel.build_embedded_view()).expect("embedded tree");
    tree.compute_layout(1280.0, 800.0)
        .expect("light theme layout");

    // Verify all scrollable panes & horizontal swimlane tracks mount their controlled viewports
    for key in [
        "ts-flamegraph-scroll-viewport",
        "ts-swimlanes-scroll-viewport",
        "ts-counters-scroll-viewport",
        "ts_sl_lane_Drag-scroll-viewport",
        "ts_sl_lane_Overlays-scroll-viewport",
    ] {
        assert!(
            tree.find_view_by_key(key).is_some(),
            "expected controlled scroll viewport `{key}` to be mounted"
        );
    }

    // Verify swimlane horizontal scroll viewport keeps full 30px height (Overlay gutter,
    // never reserving a bottom scrollbar gutter that slices off pill descenders/borders).
    let lane_vp_id = tree
        .find_view_by_key("ts_sl_lane_Drag-scroll-viewport")
        .expect("drag swimlane scroll viewport must exist");
    let lane_vp = tree.get_bounds(lane_vp_id).expect("lane viewport bounds");
    assert!(
        lane_vp.height >= 28.0,
        "swimlane viewport height ({}) must not be shrunk by a bottom scrollbar gutter",
        lane_vp.height
    );
    let pill_id = tree
        .find_view_by_key("ts_sl_Drag_0")
        .expect("drag swimlane pill must exist");
    let pill_bounds = tree.get_bounds(pill_id).expect("pill bounds");
    assert!(
        pill_bounds.y >= lane_vp.y
            && pill_bounds.y + pill_bounds.height <= lane_vp.y + lane_vp.height,
        "swimlane pill ({pill_bounds:?}) must sit fully inside its viewport ({lane_vp:?})"
    );

    // Focus the trace scope workspace root and verify Left / Right / Home / End stepping
    assert!(
        tree.find_view_by_key("trace_scope_workspace").is_some(),
        "trace_scope_workspace view must exist"
    );
    let mut interaction = InteractionContext::new();
    interaction.set_focused(Some("trace_scope_workspace"));

    let down = |key: Key| KeyEvent::Down {
        key,
        modifiers: Modifiers::default(),
    };

    tree.handle_key_event(&mut interaction, down(Key::Left));
    assert_eq!(
        panel.selected_frame(),
        0,
        "Left arrow steps to previous frame"
    );

    tree.handle_key_event(&mut interaction, down(Key::Right));
    assert_eq!(panel.selected_frame(), 1, "Right arrow steps to next frame");

    tree.handle_key_event(&mut interaction, down(Key::Home));
    assert_eq!(panel.selected_frame(), 0, "Home jumps to first frame");

    tree.handle_key_event(&mut interaction, down(Key::End));
    assert_eq!(panel.selected_frame(), 1, "End jumps to last frame");
}

#[test]
fn trace_scope_custom_config_baseline_diff_hotspots_and_custom_tracks() {
    use lumina_devtools::trace::{FRAME_SPAN_NAME, TraceRingConfig, TraceRingLayer};
    use lumina_ui::TraceScopeConfig;
    use tracing_subscriber::layer::SubscriberExt;

    let (layer, handle) = TraceRingLayer::new(TraceRingConfig::default().with_app_name("custom"));
    let sub = tracing_subscriber::registry().with(layer);
    tracing::subscriber::with_default(sub, || {
        let _f = tracing::trace_span!(
            FRAME_SPAN_NAME,
            frame = 1_u64,
            width = 1280_u32,
            height = 720_u32
        )
        .entered();
        handle.mark("user clicked sync");
        let _s = tracing::info_span!("sync_records").entered();
        tracing::info!(lumina.swimlane = "Network", "batch uploaded");
        tracing::info!(
            lumina.counter = "queue_depth",
            value = 42_u64,
            max = 100_u64,
            unit = "jobs"
        );
    });

    let baseline = handle.freeze_capture().into_session();
    let candidate = handle.freeze_capture().into_session();

    let mut panel = TraceScopePanel::new();
    panel.load_session(candidate);
    panel.set_baseline_session(baseline);
    assert!(panel.has_baseline());

    let mut tree = ViewTree::new(panel.build_embedded_view()).expect("embedded tree");
    tree.compute_layout(1280.0, 800.0).expect("layout");
    // Custom swimlane tracks + Flamegraph mode picker + filter input should mount cleanly
    assert!(tree.find_view_by_key("ts_fg_mode-0").is_some());
    assert!(tree.find_view_by_key("ts_fg_mode-1").is_some());
    assert!(tree.find_view_by_key("ts_fg_filter").is_some());
    assert!(
        tree.find_view_by_key("ts_sl_custom_Markers-scroll-viewport")
            .is_some()
    );
    assert!(
        tree.find_view_by_key("ts_sl_custom_Network-scroll-viewport")
            .is_some()
    );

    // Switching to Hotspots mode via segmented control should lay out cleanly
    let hotspots_seg = tree.find_view_by_key("ts_fg_mode-1").expect("hotspots seg");
    assert!(tree.dispatch_click(hotspots_seg));
    let mut tree2 = ViewTree::new(panel.build_embedded_view()).expect("hotspots tree");
    tree2
        .compute_layout(1280.0, 800.0)
        .expect("hotspots layout");

    // Hiding wireframe & swimlanes via TraceScopeConfig collapses those split panes cleanly
    panel.set_config(
        TraceScopeConfig::default()
            .show_wireframe(false)
            .show_swimlanes(false)
            .redact_on_save(true),
    );
    let mut tree3 = ViewTree::new(panel.build_embedded_view()).expect("minimal tree");
    tree3.compute_layout(1280.0, 800.0).expect("minimal layout");
    assert!(tree3.find_view_by_key("ts_wf_layer-0").is_none());
    assert!(
        tree3
            .find_view_by_key("ts-swimlanes-scroll-viewport")
            .is_none()
    );
    assert!(
        tree3
            .find_view_by_key("ts-counters-scroll-viewport")
            .is_some()
    );

    panel.clear_baseline();
    assert!(!panel.has_baseline());
}

#[test]
fn trace_scope_enables_tabular_figures_on_numeric_readouts() {
    let (_recorder, session) = record_sample_session();
    let mut panel = TraceScopePanel::new();
    panel.load_session(session);

    let mut tree = ViewTree::new(panel.build_embedded_view()).expect("embedded tree");
    tree.compute_layout(1280.0, 800.0).expect("layout");
    let runs = tree.generate_positioned_text(None);
    let has_tnum = |run: &lumina::layout::PositionedText| {
        run.font_features.as_ref().is_some_and(|f| {
            f.as_slice()
                .iter()
                .any(|feat| feat.tag == *b"tnum" && feat.value == 1)
        })
    };

    for needle in [
        "med ",
        "2 / 2",
        "budget",
        "Flamegraph · Frame #2",
        "1280×720",
        "400×120",
        "Layout Reuse",
        "84 instances",
    ] {
        if needle == "Layout Reuse" {
            let run = runs
                .iter()
                .find(|r| r.text == needle)
                .expect("Layout Reuse label");
            assert!(
                !has_tnum(run),
                "static counter label {needle:?} should not force tnum"
            );
            continue;
        }
        let run = runs
            .iter()
            .find(|r| r.text.contains(needle))
            .unwrap_or_else(|| panic!("expected TraceScope run containing {needle:?}"));
        assert!(
            has_tnum(run),
            "TraceScope numeric run {:?} should enable tabular figures",
            run.text
        );
    }
}
