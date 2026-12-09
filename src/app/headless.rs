//! Direct headless PNG rendering for [`AppBuilder`](super::AppBuilder).
//!
//! Runs any `lumina-ui` application without a window or display server using
//! [`HeadlessContext`](lumina::HeadlessContext) on a deterministic virtual
//! clock, triggered either programmatically via
//! [`AppBuilder::render_to_png`](super::AppBuilder::render_to_png) or through
//! CLI flags (`--snap`, `--scale`, `--size`, `--after-ms`) and environment
//! variable fallbacks (`LUMINA_CAPTURE_PNG`, `LUMINA_CAPTURE_AFTER_MS`,
//! `LUMINA_CAPTURE_SCALE`, `LUMINA_CAPTURE_SIZE`).

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use lumina::{Effect, HeadlessAdapter, HeadlessConfig, HeadlessContext, SystemPreferences, View};

use super::{
    AppBuilder, AppClock, AppContext, AppRunError, MainThreadSender, SetupContext,
    build_shortcut_registry, install_pending_view, register_root_scroller, resolve_clear_color,
    run_post_layout, run_post_tick, step_fixed_tick,
};
use crate::theme::ThemeContext;

/// Environment variable naming the output PNG path for headless capture.
pub const CAPTURE_PNG_ENV: &str = "LUMINA_CAPTURE_PNG";
/// Environment variable setting the virtual simulation time before capture, in milliseconds.
pub const CAPTURE_AFTER_MS_ENV: &str = "LUMINA_CAPTURE_AFTER_MS";
/// Environment variable setting the display scale factor for headless capture.
pub const CAPTURE_SCALE_ENV: &str = "LUMINA_CAPTURE_SCALE";
/// Environment variable setting the logical viewport size (`WxH`) for headless capture.
pub const CAPTURE_SIZE_ENV: &str = "LUMINA_CAPTURE_SIZE";

/// Fixed physics tick rate matching `Engine::new(240)` in the windowed runner.
const FIXED_TICK_HZ: f64 = 240.0;
const FIXED_TICK_DT: f32 = 1.0 / 240.0;

/// Maximum layout-convergence passes after initial build or final step.
///
/// `after_layout` callbacks (e.g. measured canvas bounds) and
/// `apply_measured_sizes` (fill-mode virtual lists) write signals that dirty
/// the build Effect or component subtrees; a small bounded convergence pass
/// ensures the captured frame reflects settled layout even at `after = 0`.
const MAX_CONVERGENCE_PASSES: usize = 4;

/// Errors produced while configuring or running a headless PNG capture.
#[derive(Debug)]
pub enum SnapError {
    /// A CLI flag or environment variable controlling headless capture was malformed.
    InvalidArg(String),
    /// Laying out the view tree failed.
    Layout(lumina::LayoutError),
    /// Constructing the root view tree failed.
    ViewTree(String),
}

impl std::fmt::Display for SnapError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidArg(msg) => write!(f, "invalid snap option: {msg}"),
            Self::Layout(err) => write!(f, "layout failed during headless snap: {err}"),
            Self::ViewTree(msg) => {
                write!(f, "view tree creation failed during headless snap: {msg}")
            }
        }
    }
}

impl std::error::Error for SnapError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Layout(err) => Some(err),
            Self::InvalidArg(_) | Self::ViewTree(_) => None,
        }
    }
}

impl From<lumina::LayoutError> for SnapError {
    fn from(err: lumina::LayoutError) -> Self {
        Self::Layout(err)
    }
}

/// Configuration for direct headless PNG rendering of an [`AppBuilder`].
#[derive(Debug, Clone)]
pub struct SnapConfig {
    /// Output PNG file path (used by [`AppBuilder::render_to_png`]).
    pub path: PathBuf,
    /// Optional logical viewport width override; `None` uses the builder's `.size()`.
    pub width: Option<u32>,
    /// Optional logical viewport height override; `None` uses the builder's `.size()`.
    pub height: Option<u32>,
    /// Display scale factor (default `1.0`). Output PNG dimensions are
    /// `round(logical_width * scale) × round(logical_height * scale)`.
    pub scale: f32,
    /// Virtual time to simulate before rendering the captured frame.
    pub after: Duration,
    /// Virtual frame rate used to step time when `after > Duration::ZERO` (default `60`).
    pub fps: u32,
    /// Which GPU adapter to render on (defaults to [`HeadlessAdapter::from_env`]).
    pub adapter: HeadlessAdapter,
    /// Display preferences to render under (defaults to [`SystemPreferences::default`]).
    pub preferences: SystemPreferences,
    /// Skip system font discovery and load bundled fonts only.
    pub bundled_fonts_only: bool,
    /// When `true` (default), tolerate and log dropped content like the windowed
    /// renderer; when `false`, return [`lumina::HeadlessError::ContentDropped`].
    pub report_dropped: bool,
}

impl Default for SnapConfig {
    fn default() -> Self {
        Self {
            path: PathBuf::new(),
            width: None,
            height: None,
            scale: 1.0,
            after: Duration::ZERO,
            fps: 60,
            adapter: HeadlessAdapter::from_env(),
            preferences: SystemPreferences::default(),
            bundled_fonts_only: false,
            report_dropped: true,
        }
    }
}

impl SnapConfig {
    /// Creates a snapshot configuration targeting `path` at 1× scale and `t = 0`.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            ..Self::default()
        }
    }

    /// Overrides the logical viewport size in logical pixels.
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.width = Some(width.max(1));
        self.height = Some(height.max(1));
        self
    }

    /// Sets the display scale factor (clamped above zero).
    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale.max(0.001);
        self
    }

    /// Simulates `duration` of virtual time before capturing the frame.
    pub fn after(mut self, duration: Duration) -> Self {
        self.after = duration;
        self
    }

    /// Sets the simulated frame rate used when stepping `after` (clamped to `>= 1`).
    pub fn fps(mut self, fps: u32) -> Self {
        self.fps = fps.max(1);
        self
    }

    /// Pins the GPU adapter used for headless rendering.
    pub fn adapter(mut self, adapter: HeadlessAdapter) -> Self {
        self.adapter = adapter;
        self
    }

    /// Selects a CPU/software adapter (lavapipe/SwiftShader) when available.
    pub fn software(self) -> Self {
        self.adapter(HeadlessAdapter::Software)
    }

    /// Sets the display preferences the snapshot renders under.
    pub fn preferences(mut self, preferences: SystemPreferences) -> Self {
        self.preferences = preferences;
        self
    }

    /// Uses bundled fonts only, skipping system font scans.
    pub fn bundled_fonts_only(mut self, enabled: bool) -> Self {
        self.bundled_fonts_only = enabled;
        self
    }

    /// Fails the capture with [`lumina::HeadlessError::ContentDropped`] if the
    /// frame drops any content.
    pub fn fail_on_dropped(mut self) -> Self {
        self.report_dropped = false;
        self
    }

    /// Parses headless capture options from process CLI arguments with
    /// environment variable fallbacks.
    ///
    /// Returns `Ok(None)` when neither `--snap` nor `LUMINA_CAPTURE_PNG` is
    /// present, leaving all other flags untouched for the application.
    pub fn from_args_and_env() -> Result<Option<Self>, SnapError> {
        let args: Vec<String> = std::env::args().skip(1).collect();
        Self::parse(&args, |name| std::env::var(name).ok())
    }

    /// Pure parser behind [`from_args_and_env`](Self::from_args_and_env).
    pub(crate) fn parse<F>(args: &[String], mut env_get: F) -> Result<Option<Self>, SnapError>
    where
        F: FnMut(&str) -> Option<String>,
    {
        // First scan only for `--snap` so unrelated flags (e.g. an app's own
        // `--size` or `--scale` flag) are never parsed or rejected when snap
        // mode is inactive.
        let mut cli_snap: Option<String> = None;
        let mut i = 0;
        while i < args.len() {
            let arg = args[i].as_str();
            if arg == "--" {
                break;
            }
            if let Some(val) = take_flag_value(args, &mut i, "--snap")? {
                cli_snap = Some(val);
            } else {
                i += 1;
            }
        }

        let path_str = match cli_snap {
            Some(path) => path,
            None => match env_get(CAPTURE_PNG_ENV) {
                Some(path) => path,
                None => return Ok(None),
            },
        };
        if path_str.trim().is_empty() {
            return Err(SnapError::InvalidArg(
                "output path for --snap / LUMINA_CAPTURE_PNG must not be empty".to_owned(),
            ));
        }

        let mut cli_scale: Option<String> = None;
        let mut cli_size: Option<String> = None;
        let mut cli_after_ms: Option<String> = None;
        let mut i = 0;
        while i < args.len() {
            let arg = args[i].as_str();
            if arg == "--" {
                break;
            }
            if take_flag_value(args, &mut i, "--snap")?.is_some() {
                continue;
            } else if let Some(val) = take_flag_value(args, &mut i, "--scale")? {
                cli_scale = Some(val);
            } else if let Some(val) = take_flag_value(args, &mut i, "--size")? {
                cli_size = Some(val);
            } else if let Some(val) = take_flag_value(args, &mut i, "--after-ms")? {
                cli_after_ms = Some(val);
            } else {
                i += 1;
            }
        }

        let mut config = Self::new(path_str);

        if let Some(scale_raw) = cli_scale.or_else(|| env_get(CAPTURE_SCALE_ENV)) {
            let scale = parse_scale(&scale_raw)?;
            config.scale = scale;
        }
        if let Some(size_raw) = cli_size.or_else(|| env_get(CAPTURE_SIZE_ENV)) {
            let (w, h) = parse_size(&size_raw)?;
            config.width = Some(w);
            config.height = Some(h);
        }
        if let Some(after_raw) = cli_after_ms.or_else(|| env_get(CAPTURE_AFTER_MS_ENV)) {
            let ms = parse_after_ms(&after_raw)?;
            config.after = Duration::from_millis(ms);
        }

        Ok(Some(config))
    }
}

fn take_flag_value(
    args: &[String],
    index: &mut usize,
    flag: &str,
) -> Result<Option<String>, SnapError> {
    let arg = args[*index].as_str();
    if arg == flag {
        let Some(next) = args.get(*index + 1) else {
            return Err(SnapError::InvalidArg(format!("{flag} requires a value")));
        };
        *index += 2;
        return Ok(Some(next.clone()));
    }
    if let Some(rest) = arg.strip_prefix(flag).and_then(|s| s.strip_prefix('=')) {
        *index += 1;
        return Ok(Some(rest.to_owned()));
    }
    Ok(None)
}

fn parse_scale(raw: &str) -> Result<f32, SnapError> {
    let trimmed = raw.trim();
    let value: f32 = trimmed
        .parse()
        .map_err(|_| SnapError::InvalidArg(format!("scale {trimmed:?} is not a valid number")))?;
    if !value.is_finite() || value <= 0.0 {
        return Err(SnapError::InvalidArg(format!(
            "scale {trimmed:?} must be finite and greater than 0"
        )));
    }
    Ok(value)
}

fn parse_size(raw: &str) -> Result<(u32, u32), SnapError> {
    let trimmed = raw.trim();
    let Some((w_str, h_str)) = trimmed.split_once(['x', 'X']) else {
        return Err(SnapError::InvalidArg(format!(
            "size {trimmed:?} must be in WxH form (e.g. 1280x720)"
        )));
    };
    let w: u32 = w_str.trim().parse().map_err(|_| {
        SnapError::InvalidArg(format!(
            "size width in {trimmed:?} is not a positive integer"
        ))
    })?;
    let h: u32 = h_str.trim().parse().map_err(|_| {
        SnapError::InvalidArg(format!(
            "size height in {trimmed:?} is not a positive integer"
        ))
    })?;
    if w == 0 || h == 0 {
        return Err(SnapError::InvalidArg(format!(
            "size {trimmed:?} must have non-zero width and height"
        )));
    }
    Ok((w, h))
}

fn parse_after_ms(raw: &str) -> Result<u64, SnapError> {
    let trimmed = raw.trim();
    trimmed.parse::<u64>().map_err(|_| {
        SnapError::InvalidArg(format!(
            "after-ms {trimmed:?} is not a whole number of milliseconds"
        ))
    })
}

struct VirtualInterval {
    interval: Duration,
    next_wake: Duration,
    f: Box<dyn FnMut()>,
}

fn fire_due_virtual_intervals(intervals: &mut [VirtualInterval], elapsed: Duration) {
    for entry in intervals.iter_mut() {
        if entry.next_wake <= elapsed {
            (entry.f)();
            entry.next_wake = elapsed + entry.interval;
        }
    }
}

/// Renders `builder` to a PNG file at `config.path` without creating a window.
pub(crate) fn render_to_png(builder: AppBuilder, config: SnapConfig) -> Result<(), AppRunError> {
    let path = config.path.clone();
    let context = execute_headless(builder, config)?;
    context.save_png(&path)?;
    Ok(())
}

/// Renders `builder` headlessly and returns the encoded PNG bytes.
pub(crate) fn render_to_png_bytes(
    builder: AppBuilder,
    config: SnapConfig,
) -> Result<Vec<u8>, AppRunError> {
    let context = execute_headless(builder, config)?;
    Ok(context.to_png()?)
}

fn execute_headless(
    mut builder: AppBuilder,
    config: SnapConfig,
) -> Result<HeadlessContext, AppRunError> {
    let build_fn = builder.build_fn.take().ok_or(AppRunError::NotBuilt)?;

    let logical_w = config.width.unwrap_or(builder.width).max(1);
    let logical_h = config.height.unwrap_or(builder.height).max(1);
    let scale = config.scale.max(0.001);
    let phys_w = ((logical_w as f32) * scale).round().max(1.0) as u32;
    let phys_h = ((logical_h as f32) * scale).round().max(1.0) as u32;

    let mut headless_cfg =
        HeadlessConfig::from_renderer_config(phys_w, phys_h, &builder.renderer_config)
            .scale_factor(scale)
            .with_text()
            .adapter(config.adapter)
            .preferences(config.preferences);
    if config.bundled_fonts_only {
        headless_cfg = headless_cfg.bundled_fonts_only();
    }
    if config.report_dropped {
        headless_cfg = headless_cfg.report_dropped();
    }

    let mut ctx = pollster::block_on(HeadlessContext::new(headless_cfg))?;

    if let Err(e) = ctx.set_family_default_features(
        crate::theme::system_font_family(),
        crate::theme::system_font_features(),
    ) {
        eprintln!("Failed to set default font features: {e}");
    }

    crate::follow_headless(&mut ctx);
    let (vp_w, vp_h) = ctx.logical_size();
    crate::viewport().set(crate::layout::Viewport {
        width: vp_w,
        height: vp_h,
    });

    if let Some(setup) = builder.setup_fn.take() {
        let mut setup_cx = SetupContext::headless(&mut ctx);
        setup(&mut setup_cx);
    }

    crate::preferences::adopt_renderer_overrides(ctx.preference_overrides());
    crate::follow_headless(&mut ctx);
    crate::set_timer(ctx.interaction_state().timer_handle());
    ThemeContext::ensure_current();

    // Prevent component() effects from waking any prior window handle.
    crate::component::set_redraw_requester(Rc::new(|| {}));

    let shortcut_registry = build_shortcut_registry(&builder.shortcuts);
    let scroll_signal = register_root_scroller(builder.scrollable);
    let (main_tx, main_rx) = std::sync::mpsc::channel();
    let main_thread_sender = MainThreadSender::headless(main_tx);
    let virtual_elapsed = Rc::new(Cell::new(Duration::ZERO));
    let clock = AppClock::Virtual(virtual_elapsed.clone());

    let build_fn = Rc::new(RefCell::new(build_fn));
    let pending_view: Rc<RefCell<Option<View>>> = Rc::new(RefCell::new(None));
    let needs_rebuild = Rc::new(Cell::new(false));

    let _build_effect = Effect::new({
        let build_fn = build_fn.clone();
        let pending_view = pending_view.clone();
        let needs_rebuild = needs_rebuild.clone();
        let shortcut_registry = shortcut_registry.clone();
        let main_thread_sender = main_thread_sender.clone();
        let scroll_signal = scroll_signal.clone();
        let clock = clock.clone();
        move || {
            let _ = crate::preferences();
            crate::reset_build_ids();
            let cx = AppContext {
                window: None,
                clock: clock.clone(),
                shortcut_registry: shortcut_registry.clone(),
                main_thread_sender: main_thread_sender.clone(),
            };
            let view = crate::app_root((build_fn.borrow_mut())(&cx), scroll_signal.as_ref());
            *pending_view.borrow_mut() = Some(view);
            needs_rebuild.set(true);
        }
    });

    let mut view_tree: Option<lumina::ViewTree> = None;
    let mut shared_on_complete: Option<crate::shared_transition::OnComplete> = None;
    let mut intervals: Vec<VirtualInterval> = builder
        .intervals
        .into_iter()
        .map(|(interval, f)| VirtualInterval {
            interval,
            next_wake: interval,
            f,
        })
        .collect();

    install_pending_view(
        &pending_view,
        &mut view_tree,
        &mut shared_on_complete,
        &mut builder.after_build_fns,
        Some(ctx.interaction_state_mut()),
    );
    needs_rebuild.set(false);

    if view_tree.is_none() {
        return Err(SnapError::ViewTree("root view tree was not created".to_owned()).into());
    }

    // Initial settle pass at t = 0: drives scrollbar fades, runs layout, and
    // converges any signals updated by `after_layout` or `apply_measured_sizes`.
    if let Some(tree) = view_tree.as_mut() {
        run_post_tick(tree, &mut builder.after_tick_fns, &mut builder.frame_fns);
        layout_and_post(
            &mut ctx,
            tree,
            0.0,
            &mut shared_on_complete,
            &mut builder.after_layout_fns,
        )?;
    }

    converge_layout(
        &mut ctx,
        &mut view_tree,
        &main_rx,
        &pending_view,
        &needs_rebuild,
        &mut shared_on_complete,
        &mut builder.after_build_fns,
        &mut builder.after_tick_fns,
        &mut builder.frame_fns,
        &mut builder.after_layout_fns,
    )?;

    // Step virtual time forward if `--after-ms` / `config.after` is non-zero.
    let mut tick_accumulator = 0.0_f64;
    if !config.after.is_zero() {
        let fps = config.fps.max(1);
        let step_secs = 1.0 / (fps as f64);
        let target_secs = config.after.as_secs_f64();
        let mut elapsed_secs = 0.0_f64;

        while elapsed_secs < target_secs {
            let next_secs = (elapsed_secs + step_secs).min(target_secs);
            let step_dt = (next_secs - elapsed_secs) as f32;
            elapsed_secs = next_secs;
            let now_virtual = Duration::from_secs_f64(elapsed_secs);
            virtual_elapsed.set(now_virtual);

            drain_channel(&main_rx);
            crate::follow_headless(&mut ctx);
            if needs_rebuild.replace(false) {
                install_pending_view(
                    &pending_view,
                    &mut view_tree,
                    &mut shared_on_complete,
                    &mut builder.after_build_fns,
                    Some(ctx.interaction_state_mut()),
                );
            }

            let Some(tree) = view_tree.as_mut() else {
                return Err(
                    SnapError::ViewTree("view tree vanished during rebuild".to_owned()).into(),
                );
            };

            ctx.interaction_state_mut().tick_timers(step_dt);
            tree.tick_scroll_offsets();

            tick_accumulator += f64::from(step_dt);
            let mut frame_dt = 0.0_f32;
            let fixed_step = 1.0 / FIXED_TICK_HZ;
            while tick_accumulator >= fixed_step {
                tick_accumulator -= fixed_step;
                step_fixed_tick(
                    FIXED_TICK_DT,
                    ctx.interaction_state_mut(),
                    tree,
                    &mut builder.tick_fns,
                );
                frame_dt += FIXED_TICK_DT;
            }

            fire_due_virtual_intervals(&mut intervals, now_virtual);
            run_post_tick(tree, &mut builder.after_tick_fns, &mut builder.frame_fns);

            layout_and_post(
                &mut ctx,
                tree,
                frame_dt,
                &mut shared_on_complete,
                &mut builder.after_layout_fns,
            )?;
        }

        converge_layout(
            &mut ctx,
            &mut view_tree,
            &main_rx,
            &pending_view,
            &needs_rebuild,
            &mut shared_on_complete,
            &mut builder.after_build_fns,
            &mut builder.after_tick_fns,
            &mut builder.frame_fns,
            &mut builder.after_layout_fns,
        )?;
    }

    let Some(mut tree) = view_tree else {
        return Err(SnapError::ViewTree("view tree missing before render".to_owned()).into());
    };

    let scale_now = ctx.scale_factor();
    ctx.resolve_images(&mut tree, scale_now);

    let clear_color = resolve_clear_color(builder.background.as_ref());
    let alpha = ((tick_accumulator * FIXED_TICK_HZ) as f32).clamp(0.0, 1.0);
    let time = virtual_elapsed.get().as_secs_f64();
    ctx.frame(clear_color)
        .time(time)
        .animated_clipped_view_tree(&tree, alpha)
        .submit()?;

    // Release component subscriptions from this run so subsequent headless
    // captures on the same thread start clean.
    drop(_build_effect);
    crate::component::sync_with_tree(|_| false);

    Ok(ctx)
}

fn drain_channel(rx: &std::sync::mpsc::Receiver<Box<dyn FnOnce() + Send>>) {
    while let Ok(callback) = rx.try_recv() {
        callback();
    }
}

fn layout_and_post(
    ctx: &mut HeadlessContext,
    tree: &mut lumina::ViewTree,
    frame_dt: f32,
    shared_on_complete: &mut Option<crate::shared_transition::OnComplete>,
    after_layout_fns: &mut [Box<dyn FnMut(&mut lumina::ViewTree)>],
) -> Result<(), AppRunError> {
    ctx.set_design_tokens(ThemeContext::current_theme().tokens());
    let (w, h) = ctx.logical_size();
    ctx.layout_view_tree(tree, w, h, frame_dt)
        .map_err(SnapError::from)?;
    run_post_layout(
        tree,
        ctx.interaction_state_mut(),
        frame_dt,
        shared_on_complete,
        after_layout_fns,
    );
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn converge_layout(
    ctx: &mut HeadlessContext,
    view_tree: &mut Option<lumina::ViewTree>,
    main_rx: &std::sync::mpsc::Receiver<Box<dyn FnOnce() + Send>>,
    pending_view: &Rc<RefCell<Option<View>>>,
    needs_rebuild: &Rc<Cell<bool>>,
    shared_on_complete: &mut Option<crate::shared_transition::OnComplete>,
    after_build_fns: &mut [Box<dyn FnMut(&mut lumina::ViewTree)>],
    after_tick_fns: &mut [Box<dyn FnMut(&mut lumina::ViewTree)>],
    frame_fns: &mut [Box<dyn FnMut(&lumina::ViewTree)>],
    after_layout_fns: &mut [Box<dyn FnMut(&mut lumina::ViewTree)>],
) -> Result<(), AppRunError> {
    for _ in 0..MAX_CONVERGENCE_PASSES {
        drain_channel(main_rx);
        crate::follow_headless(ctx);

        let rebuilt = needs_rebuild.replace(false);
        if rebuilt {
            install_pending_view(
                pending_view,
                view_tree,
                shared_on_complete,
                after_build_fns,
                Some(ctx.interaction_state_mut()),
            );
        }

        let Some(tree) = view_tree.as_mut() else {
            break;
        };

        let patched = crate::component::process_partial_updates(tree, |key, err| {
            eprintln!("patch_subtree({}) failed: {}", key, err);
        });
        if !rebuilt && patched == 0 {
            break;
        }

        crate::scroll_registry::drive_offsets(tree);
        crate::scroll_registry::drive_fades(tree);
        for f in after_tick_fns.iter_mut() {
            f(tree);
        }
        for f in frame_fns.iter_mut() {
            f(tree);
        }
        layout_and_post(ctx, tree, 0.0, shared_on_complete, after_layout_fns)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn parse_returns_none_without_snap_flag_or_env() {
        // Unrelated app flags (including bare `--size` at end of argv) must
        // not trigger snap mode or error.
        let parsed =
            SnapConfig::parse(&args(&["--scale", "abc", "--size"]), |_| None).expect("parse");
        assert!(parsed.is_none());
    }

    #[test]
    fn parse_cli_flags_both_forms() {
        let parsed = SnapConfig::parse(
            &args(&[
                "--snap",
                "/tmp/out.png",
                "--scale=2.0",
                "--size",
                "1280x720",
                "--after-ms=350",
            ]),
            |_| None,
        )
        .expect("parse")
        .expect("some");
        assert_eq!(parsed.path, PathBuf::from("/tmp/out.png"));
        assert_eq!(parsed.scale, 2.0);
        assert_eq!(parsed.width, Some(1280));
        assert_eq!(parsed.height, Some(720));
        assert_eq!(parsed.after, Duration::from_millis(350));
    }

    #[test]
    fn parse_env_fallback_and_cli_precedence() {
        let parsed = SnapConfig::parse(&args(&["--scale", "1.5"]), |key| match key {
            CAPTURE_PNG_ENV => Some("/tmp/env.png".to_owned()),
            CAPTURE_AFTER_MS_ENV => Some("200".to_owned()),
            CAPTURE_SCALE_ENV => Some("2.0".to_owned()),
            CAPTURE_SIZE_ENV => Some("900X600".to_owned()),
            _ => None,
        })
        .expect("parse")
        .expect("some");
        assert_eq!(parsed.path, PathBuf::from("/tmp/env.png"));
        assert_eq!(parsed.scale, 1.5);
        assert_eq!(parsed.width, Some(900));
        assert_eq!(parsed.height, Some(600));
        assert_eq!(parsed.after, Duration::from_millis(200));
    }

    #[test]
    fn parse_rejects_malformed_values() {
        assert!(SnapConfig::parse(&args(&["--snap"]), |_| None).is_err());
        assert!(SnapConfig::parse(&args(&["--snap="]), |_| None).is_err());
        assert!(SnapConfig::parse(&args(&["--snap", "a.png", "--scale", "0"]), |_| None).is_err());
        assert!(
            SnapConfig::parse(&args(&["--snap", "a.png", "--scale", "nan"]), |_| None).is_err()
        );
        assert!(SnapConfig::parse(&args(&["--snap", "a.png", "--size", "800"]), |_| None).is_err());
        assert!(
            SnapConfig::parse(&args(&["--snap", "a.png", "--size", "0x600"]), |_| None).is_err()
        );
        assert!(
            SnapConfig::parse(&args(&["--snap", "a.png", "--after-ms", "-5"]), |_| None).is_err()
        );
    }

    #[test]
    fn parse_stops_at_double_dash() {
        let parsed = SnapConfig::parse(&args(&["--", "--snap", "/tmp/ignored.png"]), |_| None)
            .expect("parse");
        assert!(parsed.is_none());
    }

    #[test]
    fn virtual_intervals_fire_and_reschedule_without_catchup() {
        let count = Rc::new(Cell::new(0u32));
        let c = count.clone();
        let mut intervals = vec![VirtualInterval {
            interval: Duration::from_millis(100),
            next_wake: Duration::from_millis(100),
            f: Box::new(move || c.set(c.get() + 1)),
        }];

        fire_due_virtual_intervals(&mut intervals, Duration::from_millis(50));
        assert_eq!(count.get(), 0);
        fire_due_virtual_intervals(&mut intervals, Duration::from_millis(100));
        assert_eq!(count.get(), 1);
        assert_eq!(intervals[0].next_wake, Duration::from_millis(200));
        fire_due_virtual_intervals(&mut intervals, Duration::from_millis(500));
        assert_eq!(count.get(), 2);
        assert_eq!(intervals[0].next_wake, Duration::from_millis(600));
    }
}
