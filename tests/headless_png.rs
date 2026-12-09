//! Integration tests for direct headless PNG rendering via `AppBuilder`.

use std::cell::Cell;
use std::io::Cursor;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use lumina::{Color, Signal, Space, Style, View};
use lumina_ui::{AppRunError, ButtonVariant, SnapConfig, button, label, vstack};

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
