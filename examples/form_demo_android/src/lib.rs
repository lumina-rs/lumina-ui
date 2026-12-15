//! Form Demo — Android NativeActivity harness.
//!
//! Runs the exact same responsive, scrollable `form_demo::scene` as desktop and
//! web through [`lumina_ui::AppBuilder::run_android`].
//!
//! # Building & Running
//!
//! ```bash
//! cd examples/form_demo_android
//! export RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"
//! cargo apk run --target aarch64-linux-android --release
//! adb logcat -s LuminaFormDemo
//! ```

#[cfg(target_os = "android")]
use lumina_ui::example_scenes::form_demo::{self, FormDemoState};

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: lumina_ui::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("LuminaFormDemo")
            .with_filter(
                android_logger::FilterBuilder::new()
                    .parse("info,wgpu_core=warn,wgpu_hal=warn,naga=warn")
                    .build(),
            ),
    );

    std::panic::set_hook(Box::new(|info| {
        log::error!("panic: {info}");
    }));

    log::info!("starting lumina-ui form demo on Android");

    let state = FormDemoState::new();
    let result = lumina_ui::app("Form Demo — lumina-ui")
        // `form_demo::scene` wraps its content in a scrolling `page()`
        // container with safe-area padding, so disable the outer runner
        // wrapper to avoid nesting two vertical scrollers.
        .scroll(false)
        .build(move |_cx| form_demo::scene(&state))
        .run_android(app);

    if let Err(err) = result {
        log::error!("form_demo_android exited with error: {err}");
    }
}
