//! Integration tests for direct headless PNG rendering via `AppBuilder`.

use std::cell::Cell;
use std::io::Cursor;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use lumina::{Color, Key, Modifiers, Shortcut, Signal, Space, Style, View};
use lumina_ui::{AppRunError, ButtonVariant, ScriptAction, SnapConfig, button, label, vstack};

fn decode_png(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let decoder = png::Decoder::new(Cursor::new(bytes));
    let mut reader = decoder.read_info().expect("valid PNG");
    let mut buf = vec![0; reader.output_buffer_size().expect("buffer size")];
    let info = reader.next_frame(&mut buf).expect("decode PNG frame");
    buf.truncate(info.buffer_size());
    (info.width, info.height, buf)
}

#[test]
fn render_to_png_without_build_returns_not_built() {
    let err = lumina_ui::app("Empty")
        .render_to_png_bytes(SnapConfig::default())
        .expect_err("missing build() must fail");
    assert!(matches!(err, AppRunError::NotBuilt), "got: {err}");
}

#[test]
fn render_to_png_bytes_honors_scale_and_paints_widgets() {
    let bytes = lumina_ui::app("Scale Test")
        .size(320, 200)
        .background(Color::srgb(0.08, 0.1, 0.14))
        .build(|_cx| {
            vstack([
                label("Headless PNG").title().into(),
                button("Primary Action")
                    .variant(ButtonVariant::Primary)
                    .build(),
            ])
            .padding(Space::Lg)
            .gap(Space::Md)
            .into()
        })
        .render_to_png_bytes(SnapConfig::default().scale(2.0).bundled_fonts_only(true))
        .expect("render_to_png_bytes");

    let (w, h, pixels) = decode_png(&bytes);
    assert_eq!(
        (w, h),
        (640, 400),
        "2x scale should double output dimensions"
    );

    // Verify the frame actually drew non-uniform widget pixels over the background.
    let (chunks, _) = pixels.as_chunks::<4>();
    let first = chunks[0];
    let has_variation = chunks.iter().any(|px| *px != first);
    assert!(
        has_variation,
        "rendered PNG should not be a flat clear color"
    );
}

#[test]
fn render_to_png_virtual_clock_drives_setup_ticks_intervals_and_convergence() {
    let setup_seen = Rc::new(Cell::new(false));
    let setup_size = Rc::new(Cell::new((0.0_f32, 0.0_f32)));
    let setup_headless = Rc::new(Cell::new(false));
    let interval_fires = Rc::new(Cell::new(0u32));
    let tick_elapsed = Rc::new(Cell::new(0.0_f32));
    let measured_width = Signal::new(0.0_f32);
    let last_build_elapsed = Rc::new(Cell::new(0.0_f64));
    let sender_ran = Arc::new(AtomicBool::new(false));
    let sender_signal = Signal::new(false);

    let dir = std::env::temp_dir().join(format!(
        "lumina_ui_headless_png_test_{}",
        std::process::id()
    ));
    let _ = std::fs::create_dir_all(&dir);
    let out_path = dir.join("virtual_clock.png");
    let partial_path = dir.join("virtual_clock.png.partial");
    let _ = std::fs::remove_file(&out_path);

    let posted_once = Rc::new(Cell::new(false));

    lumina_ui::app("Virtual Clock")
        .size(400, 300)
        .scroll(false)
        .on_setup({
            let setup_seen = setup_seen.clone();
            let setup_size = setup_size.clone();
            let setup_headless = setup_headless.clone();
            move |cx| {
                setup_seen.set(true);
                setup_size.set(cx.size());
                setup_headless.set(cx.is_headless());
                assert!(cx.window().is_none());
                assert!(cx.renderer().is_none());
            }
        })
        .on_tick({
            let tick_elapsed = tick_elapsed.clone();
            let sender_ran = sender_ran.clone();
            let sender_signal = sender_signal.clone();
            move |dt| {
                tick_elapsed.set(tick_elapsed.get() + dt);
                if sender_ran.load(Ordering::Acquire) && !sender_signal.get_untracked() {
                    sender_signal.set(true);
                }
            }
        })
        .on_interval(Duration::from_millis(100), {
            let interval_fires = interval_fires.clone();
            move || interval_fires.set(interval_fires.get() + 1)
        })
        .after_layout({
            let measured_width = measured_width.clone();
            move |tree| {
                if let Some(bounds) = tree
                    .find_view_by_key("probe-box")
                    .and_then(|id| tree.get_bounds(id))
                {
                    measured_width.set(bounds.width);
                }
            }
        })
        .build({
            let measured_width = measured_width.clone();
            let last_build_elapsed = last_build_elapsed.clone();
            let sender_ran = sender_ran.clone();
            let sender_signal = sender_signal.clone();
            let posted_once = posted_once.clone();
            move |cx| {
                assert!(cx.window().is_none());
                cx.set_title("no-op in headless");
                last_build_elapsed.set(cx.elapsed());

                if !posted_once.replace(true) {
                    let tx = cx.main_thread_sender();
                    let flag = sender_ran.clone();
                    tx.send(move || flag.store(true, Ordering::Release));
                }

                let w = measured_width.get();
                let done = sender_signal.get();
                let fill = if done && w > 0.0 {
                    Color::srgb(0.15, 0.75, 0.35)
                } else {
                    Color::srgb(0.8, 0.1, 0.1)
                };
                View::new()
                    .key("probe-box")
                    .style(Style::new().width(200.0).height(100.0).background(fill))
            }
        })
        .render_to_png(
            SnapConfig::new(&out_path)
                .size(240, 160)
                .after(Duration::from_millis(350))
                .bundled_fonts_only(true),
        )
        .expect("render_to_png");

    assert!(setup_seen.get(), "on_setup must run");
    assert!(
        setup_headless.get(),
        "SetupContext::is_headless must be true"
    );
    assert_eq!(
        setup_size.get(),
        (240.0, 160.0),
        "size override reaches on_setup"
    );
    assert_eq!(
        interval_fires.get(),
        3,
        "100ms interval should fire 3 times in 350ms"
    );
    assert!(
        (tick_elapsed.get() - 0.35).abs() < 0.02,
        "fixed ticks should cover ~0.35s, got {}",
        tick_elapsed.get()
    );
    assert!(
        sender_ran.load(Ordering::Acquire),
        "MainThreadSender closure must drain headlessly"
    );
    assert_eq!(
        measured_width.get(),
        200.0,
        "after_layout feedback must converge"
    );
    assert!(out_path.exists(), "PNG file must be written");
    assert!(
        !partial_path.exists(),
        "atomic partial file must not remain"
    );

    let disk = std::fs::read(&out_path).expect("read saved PNG");
    let (w, h, pixels) = decode_png(&disk);
    assert_eq!((w, h), (240, 160));
    // Center of the 200x100 green probe-box (at 100, 50) should be green, proving
    // both MainThreadSender and after_layout converged before rendering.
    let idx = (50 * w as usize + 100) * 4;
    let (r, g, b) = (pixels[idx], pixels[idx + 1], pixels[idx + 2]);
    assert!(
        g > r + 40 && g > b + 40,
        "expected converged green fill at (100, 50), got rgb({r}, {g}, {b})"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn scripted_click_shortcut_resize_tree_trace_and_video() {
    let count = Signal::new(0u32);
    let shortcut_fired = Rc::new(Cell::new(false));

    let dir = std::env::temp_dir().join(format!(
        "lumina_ui_headless_tier2_test_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let mid_png = dir.join("mid.png");
    let final_png = dir.join("final.png");
    let tree_json = dir.join("tree.json");
    let trace_jsonl = dir.join("trace.jsonl");
    let video_dir = dir.join("video");

    lumina_ui::app("Tier 2 Script")
        .size(320, 200)
        .scroll(false)
        .shortcut(Shortcut::key_only(Key::R), "Reset", {
            let shortcut_fired = shortcut_fired.clone();
            move || shortcut_fired.set(true)
        })
        .build({
            let count = count.clone();
            move |_cx| {
                let n = count.get();
                let vp = lumina_ui::viewport().get();
                vstack([
                    View::from(label(format!(
                        "Count: {n} ({}x{})",
                        vp.width as u32, vp.height as u32
                    )))
                    .key("status-label"),
                    button("Increment")
                        .variant(ButtonVariant::Primary)
                        .build()
                        .on_click({
                            let count = count.clone();
                            move || count.update(|v| *v += 1)
                        })
                        .key("inc-btn"),
                ])
                .padding(Space::Md)
                .gap(Space::Sm)
                .into()
            }
        })
        .run_headless(
            SnapConfig::new(&final_png)
                .fps(30)
                .bundled_fonts_only(true)
                .tree_out(&tree_json)
                .trace_out(&trace_jsonl)
                .video_dir(&video_dir)
                .script(vec![
                    ScriptAction::ClickKey {
                        key: "inc-btn".to_owned(),
                        button: 0,
                    },
                    ScriptAction::ClickLabel {
                        label: "Increment".to_owned(),
                        button: 0,
                    },
                    ScriptAction::Key {
                        key: Key::R,
                        modifiers: Modifiers::none(),
                    },
                    ScriptAction::Resize {
                        width: 480,
                        height: 260,
                    },
                    ScriptAction::Wait {
                        duration: Duration::from_millis(60),
                    },
                    ScriptAction::Snap {
                        path: mid_png.clone(),
                    },
                ]),
        )
        .expect("run_headless");

    assert_eq!(
        count.get(),
        2,
        "both ClickKey and ClickLabel must click the button"
    );
    assert!(
        shortcut_fired.get(),
        "Key::R shortcut must fire in headless script"
    );

    let (mw, mh, _) = decode_png(&std::fs::read(&mid_png).expect("read mid.png"));
    assert_eq!(
        (mw, mh),
        (480, 260),
        "resize must update rendered PNG dimensions"
    );
    let (fw, fh, _) = decode_png(&std::fs::read(&final_png).expect("read final.png"));
    assert_eq!((fw, fh), (480, 260));

    let tree_text = std::fs::read_to_string(&tree_json).expect("read tree.json");
    assert!(
        tree_text.contains("\"key\": \"inc-btn\""),
        "tree must include keys"
    );
    assert!(
        tree_text.contains("Count: 2 (480x260)"),
        "tree must reflect clicks + resize"
    );

    let trace_text = std::fs::read_to_string(&trace_jsonl).expect("read trace.jsonl");
    let lines: Vec<&str> = trace_text.lines().collect();
    assert!(
        lines.len() >= 5,
        "trace should record multiple frames, got {}",
        lines.len()
    );
    assert!(lines[0].contains("\"event\":\"init\""));
    assert!(trace_text.contains("\"event\":\"resize\""));

    let frame0 = video_dir.join("frame_0000.png");
    let frame1 = video_dir.join("frame_0001.png");
    assert!(
        frame0.exists() && frame1.exists(),
        "video frames must be written"
    );
    let (v0w, v0h, _) = decode_png(&std::fs::read(&frame0).expect("read frame_0000"));
    assert_eq!(
        (v0w, v0h),
        (320, 200),
        "initial video frame uses initial size"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn script_file_json_types_into_focused_text_input() {
    let field = lumina_ui::TextFieldState::new("");
    let revision = Signal::new(0u64);

    let dir = std::env::temp_dir().join(format!(
        "lumina_ui_headless_script_file_test_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let script_path = dir.join("type_flow.json");
    let tree_path = dir.join("after_type.json");
    std::fs::write(
        &script_path,
        r#"{
            "actions": [
                {"action": "click_key", "key": "name-input"},
                {"action": "type", "text": "Lumina"},
                {"action": "tree", "path": "after_type.json"}
            ]
        }"#,
    )
    .expect("write script");

    lumina_ui::app("Type Script")
        .size(360, 140)
        .scroll(false)
        .on_tick({
            let field = field.clone();
            let revision = revision.clone();
            let mut last = 0u64;
            move |_dt| {
                let rev = field.revision();
                if rev != last {
                    last = rev;
                    revision.set(rev);
                }
            }
        })
        .build({
            let field = field.clone();
            let revision = revision.clone();
            move |_cx| {
                let _ = revision.get();
                vstack([lumina_ui::text_input(&field)
                    .placeholder("Name")
                    .build()
                    .key("name-input")])
                .padding(Space::Md)
                .into()
            }
        })
        .run_headless(
            SnapConfig::default()
                .script_file(&script_path)
                .bundled_fonts_only(true),
        )
        .expect("run_headless");

    assert_eq!(field.get(), "Lumina");
    assert!(
        tree_path.exists(),
        "relative tree path inside script must resolve next to script"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn gpu_canvas_widget_renders_and_resizes_in_headless_app() {
    use lumina_ui::prelude::*;
    use std::cell::RefCell;

    let sizes: Rc<RefCell<Vec<(u32, u32, bool)>>> = Rc::new(RefCell::new(Vec::new()));
    let setup_saw_device = Rc::new(Cell::new(false));

    let plot = GpuCanvas::new({
        let sizes = sizes.clone();
        move |cx: &mut CanvasContext<'_>| {
            sizes.borrow_mut().push((cx.width, cx.height, cx.resized));
            let _pass = cx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("headless canvas widget test"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: cx.target,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.05,
                            g: 0.75,
                            b: 0.25,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        }
    });

    let dir = std::env::temp_dir().join(format!(
        "lumina_ui_headless_canvas_test_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let before_png = dir.join("before.png");
    let after_png = dir.join("after.png");

    lumina_ui::app("Canvas Headless Test")
        .size(200, 120)
        .scroll(false)
        .on_setup({
            let setup_saw_device = setup_saw_device.clone();
            move |cx| {
                // Both device() and queue() are available in headless setup.
                assert!(cx.device().limits().max_texture_dimension_2d >= 2048);
                let _ = cx.queue();
                setup_saw_device.set(true);
            }
        })
        .build({
            let plot = plot.clone();
            move |_cx| {
                canvas(&plot)
                    .key("chart")
                    .label("Sample chart")
                    .flex_grow(1.0)
                    .build()
            }
        })
        .run_headless(
            SnapConfig::new(&after_png)
                .scale(2.0)
                .bundled_fonts_only(true)
                .script(vec![
                    ScriptAction::Snap {
                        path: before_png.clone(),
                    },
                    ScriptAction::Resize {
                        width: 300,
                        height: 160,
                    },
                ]),
        )
        .expect("run_headless");

    assert!(setup_saw_device.get());

    let (bw, bh, before_px) = decode_png(&std::fs::read(&before_png).expect("before.png"));
    assert_eq!((bw, bh), (400, 240));
    let center = ((bh / 2) * bw + (bw / 2)) as usize * 4;
    assert!(
        before_px[center + 1] > 200 && before_px[center] < 90,
        "expected green canvas fill before resize, got {:?}",
        &before_px[center..center + 4]
    );

    let (aw, ah, after_px) = decode_png(&std::fs::read(&after_png).expect("after.png"));
    assert_eq!((aw, ah), (600, 320));
    let far = (300 * aw + 560) as usize * 4;
    assert!(
        after_px[far + 1] > 200 && after_px[far] < 90,
        "expected green canvas fill in resized area, got {:?}",
        &after_px[far..far + 4]
    );

    let recorded = sizes.borrow();
    assert_eq!(recorded.len(), 2);
    assert_eq!(recorded[0], (400, 240, true));
    assert_eq!(recorded[1], (600, 320, true));

    let _ = std::fs::remove_dir_all(&dir);
}
