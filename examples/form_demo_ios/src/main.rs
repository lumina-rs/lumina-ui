//! Form Demo — iOS harness.
//!
//! Runs the exact same responsive, scrollable `form_demo::scene` as desktop,
//! web, and Android through [`lumina_ui::AppBuilder::run`].
//!
//! # Building & Running on iOS Simulator
//!
//! ```bash
//! ./examples/form_demo_ios/run_sim.sh
//! ```

use lumina_ui::example_scenes::form_demo::{self, FormDemoState};

fn main() {
    use tracing_subscriber::filter::{LevelFilter, Targets};
    use tracing_subscriber::prelude::*;

    let filter = Targets::new()
        .with_default(LevelFilter::INFO)
        .with_target("lumina::platform::ios", LevelFilter::DEBUG)
        .with_target("winit::platform_impl::ios", LevelFilter::ERROR)
        .with_target("wgpu_core", LevelFilter::WARN)
        .with_target("wgpu_hal", LevelFilter::WARN)
        .with_target("naga", LevelFilter::WARN);
    let _ = tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer())
        .with(filter)
        .try_init();

    tracing::info!("starting lumina-ui form demo on iOS");

    let state = FormDemoState::new();
    state.apply_theme();
    if let Err(err) = lumina_ui::app("Form Demo — lumina-ui")
        .build(move |_cx| form_demo::scene(&state))
        .run()
    {
        tracing::error!("form_demo_ios exited with error: {err}");
    }
}
