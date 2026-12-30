//! Headless session execution: virtual clock, scripted input replay, layout
//! convergence, tree/trace inspection, and GPU PNG / video frame output.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use lumina::{
    Effect, HeadlessConfig, HeadlessContext, Key, KeyEvent, Modifiers, PointerEvent,
    PointerEventKind, ScrollEvent, ScrollPhase, View, ViewTree,
};

use super::inspect::{
    TraceFrameInput, TraceLog, find_center_by_key, find_center_by_label, serialize_tree_json,
    write_text_atomic,
};
use super::script::{ScriptAction, load_script_file};
use super::{SnapConfig, SnapError};
use crate::app::{
    AppBuilder, AppClock, AppContext, AppRunError, BackgroundSource, MainThreadSender,
    SetupContext, ShortcutEntry, WindowId, WindowManager, build_shortcut_registry,
    dispatch_app_key_core, dispatch_registered_actions, drain_commands, install_pending_view,
    register_root_scroller, resolve_clear_color, run_post_layout, run_post_tick, step_fixed_tick,
};
use crate::theme::ThemeContext;

/// Fixed physics tick rate matching `Engine::new(240)` in the windowed runner.
const FIXED_TICK_HZ: f64 = 240.0;
const FIXED_TICK_DT: f32 = 1.0 / 240.0;

/// Maximum layout-convergence passes after initial build or scripted actions.
const MAX_CONVERGENCE_PASSES: usize = 4;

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

/// Runs a headless session (script, virtual time, optional `--video`, `--tree`,
/// `--trace`, and final `--snap` PNG if `config.path` is set).
pub(crate) fn run_headless(builder: AppBuilder, config: SnapConfig) -> Result<(), AppRunError> {
    let final_png = config.path.clone();
    let mut session = HeadlessSession::start(builder, config)?;
    session.run_configured()?;
    if let Some(path) = final_png {
        session.save_png(&path)?;
    }
    session.finish();
    Ok(())
}

/// Runs a headless session and saves the final frame to `config.path`.
pub(crate) fn render_to_png(builder: AppBuilder, config: SnapConfig) -> Result<(), AppRunError> {
    let path = config.path.clone().ok_or_else(|| {
        SnapError::InvalidArg("render_to_png requires an output PNG path".to_owned())
    })?;
    let mut session = HeadlessSession::start(builder, config)?;
    session.run_configured()?;
    session.save_png(&path)?;
    session.finish();
    Ok(())
}

/// Runs a headless session and returns the final frame encoded as PNG bytes.
pub(crate) fn render_to_png_bytes(
    builder: AppBuilder,
    config: SnapConfig,
) -> Result<Vec<u8>, AppRunError> {
    let mut session = HeadlessSession::start(builder, config)?;
    session.run_configured()?;
    let png = session.render_png_bytes()?;
    session.finish();
    Ok(png)
}

struct HeadlessSession {
    ctx: HeadlessContext,
    view_tree: Option<ViewTree>,
    transparent: bool,
    background: Option<BackgroundSource>,
    shortcuts: Vec<ShortcutEntry>,
    actions: super::super::ActionRegistry,
    foreign_textures: super::super::ForeignTextureUpdater,
    pre_render_fns: Vec<super::super::PreRenderFn>,
    #[cfg(feature = "overlays")]
    menu_shortcuts: Rc<RefCell<Vec<super::super::menu_bar::MenuShortcutEntry>>>,
    #[cfg(feature = "overlays")]
    _menu_bar_effect: Option<Effect>,
    command_fn: Option<Box<dyn FnMut(lumina::StandardCommand) -> bool>>,
    shortcut_interceptors: Vec<Box<dyn FnMut(Key, Modifiers) -> bool>>,
    key_event_fns: Vec<Box<dyn FnMut(Key, bool, Modifiers)>>,
    tick_fns: Vec<Box<dyn FnMut(f32)>>,
    after_tick_fns: Vec<Box<dyn FnMut(&mut ViewTree)>>,
    after_build_fns: Vec<Box<dyn FnMut(&mut ViewTree)>>,
    after_layout_fns: Vec<Box<dyn FnMut(&mut ViewTree)>>,
    frame_fns: Vec<Box<dyn FnMut(&ViewTree)>>,
    intervals: Vec<VirtualInterval>,
    shared_on_complete: Option<crate::shared_transition::OnComplete>,
    pending_view: Rc<RefCell<Option<View>>>,
    needs_rebuild: Rc<Cell<bool>>,
    main_rx: std::sync::mpsc::Receiver<Box<dyn FnOnce() + Send>>,
    virtual_elapsed: Rc<Cell<Duration>>,
    _build_effect: Effect,

    // Stepping & input state
    fps: u32,
    after: Duration,
    script: Vec<ScriptAction>,
    tick_accumulator: f64,
    frame_index: usize,
    cursor_x: f32,
    cursor_y: f32,
    buttons_down: u8,

    // Inspection & recording outputs
    tree_out: Option<PathBuf>,
    trace_out: Option<PathBuf>,
    trace: Option<TraceLog>,
    video_dir: Option<PathBuf>,
    video_frame: usize,
}

impl HeadlessSession {
    fn start(mut builder: AppBuilder, config: SnapConfig) -> Result<Self, AppRunError> {
        let build_fn = builder.build_fn.take().ok_or(AppRunError::NotBuilt)?;

        let mut script = config.script;
        if let Some(script_path) = &config.script_path {
            script.extend(load_script_file(script_path)?);
        }

        if let Some(video_dir) = &config.video_dir {
            std::fs::create_dir_all(video_dir).map_err(SnapError::from)?;
        }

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
        if builder.transparent {
            ctx.compositor_mut()
                .set_surface_alpha_mode(wgpu::CompositeAlphaMode::PreMultiplied);
        }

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

        let foreign_textures = super::super::ForeignTextureUpdater::default();
        let mut pre_render_fns: Vec<super::super::PreRenderFn> = Vec::new();
        if let Some(setup) = builder.setup_fn.take() {
            let mut setup_cx =
                SetupContext::headless(&mut ctx, &mut pre_render_fns, foreign_textures.clone());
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
        let window_manager = WindowManager::new();
        window_manager.mark_opened(WindowId::PRIMARY, builder.title.clone());

        let build_fn = Rc::new(RefCell::new(build_fn));
        let pending_view: Rc<RefCell<Option<View>>> = Rc::new(RefCell::new(None));
        let needs_rebuild = Rc::new(Cell::new(false));

        #[cfg(feature = "overlays")]
        let drawn_menu_items: Rc<RefCell<Vec<crate::widgets::MenuBarItem>>> =
            Rc::new(RefCell::new(Vec::new()));
        #[cfg(feature = "overlays")]
        let drawn_menu_revision = lumina::Signal::new(0u64);
        #[cfg(feature = "overlays")]
        let menu_shortcuts: Rc<RefCell<Vec<super::super::menu_bar::MenuShortcutEntry>>> =
            Rc::new(RefCell::new(Vec::new()));
        #[cfg(feature = "overlays")]
        let draw_menu_bar =
            builder.menu_bar_fn.is_some() && builder.menu_bar_style.draws_in_window();
        #[cfg(feature = "overlays")]
        let menu_bar_effect = builder.menu_bar_fn.take().map(|menu_bar_fn| {
            let menu_bar_fn = Rc::new(RefCell::new(menu_bar_fn));
            let shortcut_registry = shortcut_registry.clone();
            let actions = builder.actions.clone();
            let foreign_textures = foreign_textures.clone();
            let main_thread_sender = main_thread_sender.clone();
            let clock = clock.clone();
            let window_manager = window_manager.clone();
            let drawn_menu_items = drawn_menu_items.clone();
            let drawn_menu_revision = drawn_menu_revision.clone();
            let menu_shortcuts = menu_shortcuts.clone();
            let warned = Rc::new(RefCell::new(std::collections::HashSet::new()));
            let app_shortcut_meta: Rc<Vec<_>> = Rc::new(
                builder
                    .shortcuts
                    .iter()
                    .map(|s| (s.action_id, s.shortcut.clone(), s.name.clone()))
                    .collect(),
            );
            Effect::new(move || {
                let cx = AppContext {
                    window_id: WindowId::PRIMARY,
                    window_manager: window_manager.clone(),
                    window: None,
                    clock: clock.clone(),
                    shortcut_registry: shortcut_registry.clone(),
                    actions: actions.clone(),
                    foreign_textures: foreign_textures.clone(),
                    main_thread_sender: main_thread_sender.clone(),
                    #[cfg(feature = "trace-capture")]
                    trace_recorder: None,
                };
                let menus = (menu_bar_fn.borrow_mut())(&cx);
                let sc = super::super::menu_bar::collect_menu_shortcuts(&menus);
                super::super::menu_bar::warn_shortcut_collisions(
                    &sc,
                    &app_shortcut_meta,
                    &actions,
                    &mut warned.borrow_mut(),
                );
                *menu_shortcuts.borrow_mut() = sc;
                if draw_menu_bar {
                    *drawn_menu_items.borrow_mut() = menus;
                    drawn_menu_revision.update(|r| *r = r.wrapping_add(1));
                }
            })
        });

        #[cfg(feature = "i18n")]
        {
            if let Some(locale) = builder.locale {
                crate::i18n::set_locale_tag(locale);
            }
            if let Some(catalog) = builder.catalog {
                crate::i18n::set_catalog(catalog);
            }
        }

        let build_effect = Effect::new({
            let build_fn = build_fn.clone();
            let pending_view = pending_view.clone();
            let needs_rebuild = needs_rebuild.clone();
            let shortcut_registry = shortcut_registry.clone();
            let actions = builder.actions.clone();
            let foreign_textures = foreign_textures.clone();
            let main_thread_sender = main_thread_sender.clone();
            let scroll_signal = scroll_signal.clone();
            let direction = builder.direction;
            let clock = clock.clone();
            let window_manager = window_manager.clone();
            #[cfg(feature = "overlays")]
            let drawn_menu_items = drawn_menu_items.clone();
            #[cfg(feature = "overlays")]
            let drawn_menu_revision = drawn_menu_revision.clone();
            move || {
                let _ = crate::preferences();
                crate::reset_build_ids();
                let cx = AppContext {
                    window_id: WindowId::PRIMARY,
                    window_manager: window_manager.clone(),
                    window: None,
                    clock: clock.clone(),
                    shortcut_registry: shortcut_registry.clone(),
                    actions: actions.clone(),
                    foreign_textures: foreign_textures.clone(),
                    main_thread_sender: main_thread_sender.clone(),
                    #[cfg(feature = "trace-capture")]
                    trace_recorder: None,
                };
                let wrap_root = |raw: View| {
                    let root = crate::app_root(raw, scroll_signal.as_ref());
                    #[cfg(feature = "overlays")]
                    if draw_menu_bar {
                        return super::super::menu_bar::wrap_with_drawn_menu_bar(
                            root,
                            drawn_menu_items.clone(),
                            drawn_menu_revision.clone(),
                        );
                    }
                    root
                };
                #[cfg(feature = "i18n")]
                let effective_direction = direction.or_else(crate::i18n::active_locale_direction);
                #[cfg(not(feature = "i18n"))]
                let effective_direction = direction;
                let view = match effective_direction {
                    Some(dir) => crate::with_direction(dir, || {
                        wrap_root((build_fn.borrow_mut())(&cx)).with_style(|s| {
                            if s.direction.is_none() {
                                s.direction(dir)
                            } else {
                                s
                            }
                        })
                    }),
                    None => wrap_root((build_fn.borrow_mut())(&cx)),
                };
                *pending_view.borrow_mut() = Some(view);
                needs_rebuild.set(true);
            }
        });

        let intervals: Vec<VirtualInterval> = builder
            .intervals
            .into_iter()
            .map(|(interval, f)| VirtualInterval {
                interval,
                next_wake: interval,
                f,
            })
            .collect();

        let mut session = Self {
            ctx,
            view_tree: None,
            transparent: builder.transparent,
            background: builder.background,
            shortcuts: builder.shortcuts,
            actions: builder.actions,
            foreign_textures,
            pre_render_fns,
            #[cfg(feature = "overlays")]
            menu_shortcuts,
            #[cfg(feature = "overlays")]
            _menu_bar_effect: menu_bar_effect,
            command_fn: builder.command_fn,
            shortcut_interceptors: builder.shortcut_interceptors,
            key_event_fns: builder.key_event_fns,
            tick_fns: builder.tick_fns,
            after_tick_fns: builder.after_tick_fns,
            after_build_fns: builder.after_build_fns,
            after_layout_fns: builder.after_layout_fns,
            frame_fns: builder.frame_fns,
            intervals,
            shared_on_complete: None,
            pending_view,
            needs_rebuild,
            main_rx,
            virtual_elapsed,
            _build_effect: build_effect,
            fps: config.fps.max(1),
            after: config.after,
            script,
            tick_accumulator: 0.0,
            frame_index: 0,
            cursor_x: 0.0,
            cursor_y: 0.0,
            buttons_down: 0,
            tree_out: config.tree_out,
            trace: config.trace_out.as_ref().map(|_| TraceLog::new()),
            trace_out: config.trace_out,
            video_dir: config.video_dir,
            video_frame: 0,
        };

        install_pending_view(
            &session.pending_view,
            &mut session.view_tree,
            &mut session.shared_on_complete,
            &mut session.after_build_fns,
            Some(session.ctx.interaction_state_mut()),
        );
        session.needs_rebuild.set(false);

        if session.view_tree.is_none() {
            return Err(SnapError::ViewTree("root view tree was not created".to_owned()).into());
        }

        // Initial settle pass at t = 0: drives scrollbar fades, runs layout,
        // and converges signals written by `after_layout` / `apply_measured_sizes`.
        if let Some(tree) = session.view_tree.as_mut() {
            run_post_tick(tree, &mut session.after_tick_fns, &mut session.frame_fns);
        }
        let anim_active = session.layout_and_post(0.0)?;
        session.converge()?;
        session.record_trace_and_video("init", true, 0, anim_active)?;

        Ok(session)
    }

    fn run_configured(&mut self) -> Result<(), AppRunError> {
        if !self.after.is_zero() {
            let after = self.after;
            self.step_virtual(after, "after")?;
        }

        let actions = std::mem::take(&mut self.script);
        for action in actions {
            self.run_action(action)?;
        }

        if let Some(tree_path) = self.tree_out.clone() {
            self.write_tree(&tree_path)?;
        }
        if let (Some(trace_path), Some(trace)) = (&self.trace_out, &self.trace) {
            write_text_atomic(trace_path, &trace.to_jsonl())?;
        }
        Ok(())
    }

    fn run_action(&mut self, action: ScriptAction) -> Result<(), AppRunError> {
        match action {
            ScriptAction::Move { x, y } => {
                self.dispatch_pointer(x, y, 0, PointerEventKind::Move)?;
                self.converge()?;
                self.record_trace_and_video("move", false, 0, false)?;
            }
            ScriptAction::Press { x, y, button } => {
                let (px, py) = self.resolve_point(x, y);
                self.buttons_down |= 1 << button.min(7);
                self.dispatch_pointer(px, py, button, PointerEventKind::Down)?;
                self.converge()?;
                self.record_trace_and_video("press", false, 0, false)?;
            }
            ScriptAction::Release { x, y, button } => {
                let (px, py) = self.resolve_point(x, y);
                self.buttons_down &= !(1 << button.min(7));
                self.dispatch_pointer(px, py, button, PointerEventKind::Up)?;
                self.converge()?;
                self.record_trace_and_video("release", false, 0, false)?;
            }
            ScriptAction::Click { x, y, button } => {
                let (px, py) = self.resolve_point(x, y);
                if x.is_some() || y.is_some() {
                    self.dispatch_pointer(px, py, button, PointerEventKind::Move)?;
                    self.converge()?;
                }
                self.buttons_down |= 1 << button.min(7);
                self.dispatch_pointer(px, py, button, PointerEventKind::Down)?;
                self.step_one_frame("click_down")?;
                self.buttons_down &= !(1 << button.min(7));
                self.dispatch_pointer(px, py, button, PointerEventKind::Up)?;
                self.step_one_frame("click_up")?;
            }
            ScriptAction::ClickKey { key, button } => {
                let Some(tree) = self.view_tree.as_ref() else {
                    return Err(SnapError::ViewTree("view tree missing".to_owned()).into());
                };
                let (x, y) = find_center_by_key(tree, &key).ok_or_else(|| {
                    SnapError::Script(format!("click_key: no laid-out view with key {key:?}"))
                })?;
                self.run_action(ScriptAction::Click {
                    x: Some(x),
                    y: Some(y),
                    button,
                })?;
            }
            ScriptAction::ClickLabel { label, button } => {
                let Some(tree) = self.view_tree.as_ref() else {
                    return Err(SnapError::ViewTree("view tree missing".to_owned()).into());
                };
                let (x, y) = find_center_by_label(tree, &label).ok_or_else(|| {
                    SnapError::Script(format!(
                        "click_label: no laid-out view with label or text {label:?}"
                    ))
                })?;
                self.run_action(ScriptAction::Click {
                    x: Some(x),
                    y: Some(y),
                    button,
                })?;
            }
            ScriptAction::Drag {
                x,
                y,
                steps,
                button,
            } => {
                let steps = steps.max(1);
                let (start_x, start_y) = (self.cursor_x, self.cursor_y);
                let bit = 1 << button.min(7);
                let already_down = (self.buttons_down & bit) != 0;
                if !already_down {
                    self.buttons_down |= bit;
                    self.dispatch_pointer(start_x, start_y, button, PointerEventKind::Down)?;
                    self.step_one_frame("drag_start")?;
                }
                for step in 1..=steps {
                    let t = step as f32 / steps as f32;
                    let ix = start_x + (x - start_x) * t;
                    let iy = start_y + (y - start_y) * t;
                    self.dispatch_pointer(ix, iy, button, PointerEventKind::Move)?;
                    self.step_one_frame("drag_move")?;
                }
                if !already_down {
                    self.buttons_down &= !bit;
                    self.dispatch_pointer(x, y, button, PointerEventKind::Up)?;
                    self.step_one_frame("drag_end")?;
                }
            }
            ScriptAction::Key { key, modifiers } => {
                let tree_consumed = {
                    let Some(tree) = self.view_tree.as_mut() else {
                        return Err(SnapError::ViewTree("view tree missing".to_owned()).into());
                    };
                    tree.handle_key_event(
                        self.ctx.interaction_state_mut(),
                        KeyEvent::down(key, modifiers),
                    )
                };
                #[cfg(feature = "overlays")]
                let menu_sc = self.menu_shortcuts.borrow().clone();
                dispatch_app_key_core(
                    &mut self.key_event_fns,
                    &mut self.shortcut_interceptors,
                    &mut self.shortcuts,
                    &self.actions,
                    #[cfg(feature = "overlays")]
                    &menu_sc,
                    self.view_tree.as_mut(),
                    Some(self.ctx.interaction_state()),
                    key,
                    true,
                    modifiers,
                    tree_consumed,
                );
                drain_commands(
                    self.view_tree.as_mut(),
                    Some(self.ctx.interaction_state_mut()),
                    self.command_fn.as_mut(),
                );
                dispatch_registered_actions(&mut self.shortcuts);
                self.step_one_frame("key_down")?;
                let up_consumed = {
                    let Some(tree) = self.view_tree.as_mut() else {
                        return Err(SnapError::ViewTree("view tree missing".to_owned()).into());
                    };
                    tree.handle_key_event(
                        self.ctx.interaction_state_mut(),
                        KeyEvent::up(key, modifiers),
                    )
                };
                #[cfg(feature = "overlays")]
                let menu_sc_up = self.menu_shortcuts.borrow().clone();
                dispatch_app_key_core(
                    &mut self.key_event_fns,
                    &mut self.shortcut_interceptors,
                    &mut self.shortcuts,
                    &self.actions,
                    #[cfg(feature = "overlays")]
                    &menu_sc_up,
                    self.view_tree.as_mut(),
                    Some(self.ctx.interaction_state()),
                    key,
                    false,
                    modifiers,
                    up_consumed,
                );
                drain_commands(
                    self.view_tree.as_mut(),
                    Some(self.ctx.interaction_state_mut()),
                    self.command_fn.as_mut(),
                );
                dispatch_registered_actions(&mut self.shortcuts);
                self.step_one_frame("key_up")?;
            }
            ScriptAction::Type { text } => {
                if let Some(tree) = self.view_tree.as_mut() {
                    let state = self.ctx.interaction_state_mut();
                    for ch in text.chars() {
                        tree.handle_key_event(state, KeyEvent::char(ch, Modifiers::none()));
                    }
                }
                self.step_one_frame("type")?;
            }
            ScriptAction::Scroll { x, y, dx, dy } => {
                let (px, py) = self.resolve_point(x, y);
                if let Some(tree) = self.view_tree.as_mut() {
                    let mut event = ScrollEvent::default();
                    event.x = px;
                    event.y = py;
                    event.delta_x = dx;
                    event.delta_y = dy;
                    event.precise = true;
                    event.phase = ScrollPhase::Unknown;
                    event.momentum = false;
                    event.modifiers = Modifiers::none();
                    tree.handle_scroll_event(self.ctx.interaction_state_mut(), event);
                }
                self.step_one_frame("scroll")?;
            }
            ScriptAction::Resize { width, height } => {
                let scale = self.ctx.scale_factor();
                let phys_w = ((width.max(1) as f32) * scale).round().max(1.0) as u32;
                let phys_h = ((height.max(1) as f32) * scale).round().max(1.0) as u32;
                self.ctx.resize(phys_w, phys_h)?;
                let (vp_w, vp_h) = self.ctx.logical_size();
                crate::viewport().set(crate::layout::Viewport {
                    width: vp_w,
                    height: vp_h,
                });
                self.step_one_frame("resize")?;
            }
            ScriptAction::Wait { duration } => {
                self.step_virtual(duration, "wait")?;
            }
            ScriptAction::Snap { path } => {
                self.save_png(&path)?;
            }
            ScriptAction::Tree { path } => {
                self.write_tree(&path)?;
            }
        }
        Ok(())
    }

    fn resolve_point(&mut self, x: Option<f32>, y: Option<f32>) -> (f32, f32) {
        let px = x.unwrap_or(self.cursor_x);
        let py = y.unwrap_or(self.cursor_y);
        self.cursor_x = px;
        self.cursor_y = py;
        (px, py)
    }

    fn dispatch_pointer(
        &mut self,
        x: f32,
        y: f32,
        button: u8,
        kind: PointerEventKind,
    ) -> Result<(), AppRunError> {
        self.cursor_x = x;
        self.cursor_y = y;
        let Some(tree) = self.view_tree.as_mut() else {
            return Err(SnapError::ViewTree("view tree missing".to_owned()).into());
        };
        let mut event = PointerEvent::new(x, y).with_button(button);
        event.buttons_down = self.buttons_down;
        tree.handle_pointer_event(self.ctx.interaction_state_mut(), event, kind);
        crate::sync_focus_visibility(self.ctx.interaction_state_mut());
        Ok(())
    }

    fn step_one_frame(&mut self, label: &str) -> Result<(), AppRunError> {
        let step_dt = Duration::from_secs_f64(1.0 / f64::from(self.fps));
        self.step_single(step_dt, label)?;
        self.converge()?;
        Ok(())
    }

    fn step_virtual(&mut self, duration: Duration, label: &str) -> Result<(), AppRunError> {
        if duration.is_zero() {
            return self.converge();
        }
        let step_secs = 1.0 / f64::from(self.fps);
        let target = duration.as_secs_f64();
        let mut advanced = 0.0_f64;

        while advanced + 1e-9 < target {
            let next = (advanced + step_secs).min(target);
            let dt = Duration::from_secs_f64((next - advanced).max(0.0));
            advanced = next;
            self.step_single(dt, label)?;
        }
        self.converge()?;
        Ok(())
    }

    fn step_single(&mut self, dt_dur: Duration, label: &str) -> Result<(), AppRunError> {
        let step_dt = dt_dur.as_secs_f32();
        let now_virtual = self.virtual_elapsed.get() + dt_dur;
        self.virtual_elapsed.set(now_virtual);

        drain_channel(&self.main_rx);
        lumina::drain_async_tasks();
        crate::follow_headless(&mut self.ctx);

        let rebuilt = self.needs_rebuild.replace(false);
        if rebuilt {
            install_pending_view(
                &self.pending_view,
                &mut self.view_tree,
                &mut self.shared_on_complete,
                &mut self.after_build_fns,
                Some(self.ctx.interaction_state_mut()),
            );
        }

        let Some(tree) = self.view_tree.as_mut() else {
            return Err(SnapError::ViewTree("view tree vanished during rebuild".to_owned()).into());
        };

        self.ctx.interaction_state_mut().tick_timers(step_dt);
        tree.tick_scroll_offsets();

        self.tick_accumulator += dt_dur.as_secs_f64();
        let mut frame_dt = 0.0_f32;
        let mut animations_active = false;
        let fixed_step = 1.0 / FIXED_TICK_HZ;
        while self.tick_accumulator >= fixed_step {
            self.tick_accumulator -= fixed_step;
            animations_active |= step_fixed_tick(
                FIXED_TICK_DT,
                self.ctx.interaction_state_mut(),
                tree,
                &mut self.tick_fns,
            );
            frame_dt += FIXED_TICK_DT;
        }
        animations_active |= crate::scroll_registry::any_animating();

        fire_due_virtual_intervals(&mut self.intervals, now_virtual);

        let patched = crate::component::process_partial_updates(tree, |key, err| {
            eprintln!("patch_subtree({}) failed: {}", key, err);
        });
        crate::scroll_registry::drive_offsets(tree);
        crate::scroll_registry::drive_fades(tree);
        for f in &mut self.after_tick_fns {
            f(tree);
        }
        for f in &mut self.frame_fns {
            f(tree);
        }

        animations_active |= self.layout_and_post(frame_dt)?;
        self.record_trace_and_video(label, rebuilt, patched, animations_active)?;
        Ok(())
    }

    fn layout_and_post(&mut self, frame_dt: f32) -> Result<bool, AppRunError> {
        let Some(tree) = self.view_tree.as_mut() else {
            return Err(SnapError::ViewTree("view tree missing before layout".to_owned()).into());
        };
        self.ctx
            .set_design_tokens(ThemeContext::current_theme().tokens());
        let (w, h) = self.ctx.logical_size();
        self.ctx
            .layout_view_tree(tree, w, h, frame_dt)
            .map_err(SnapError::from)?;
        let scale_factor = self.ctx.scale_factor();
        let active = run_post_layout(
            tree,
            self.ctx.interaction_state_mut(),
            frame_dt,
            scale_factor,
            &mut self.shared_on_complete,
            &mut self.after_layout_fns,
        );
        Ok(active)
    }

    fn converge(&mut self) -> Result<(), AppRunError> {
        for _ in 0..MAX_CONVERGENCE_PASSES {
            drain_channel(&self.main_rx);
            lumina::drain_async_tasks();
            crate::follow_headless(&mut self.ctx);

            let rebuilt = self.needs_rebuild.replace(false);
            if rebuilt {
                install_pending_view(
                    &self.pending_view,
                    &mut self.view_tree,
                    &mut self.shared_on_complete,
                    &mut self.after_build_fns,
                    Some(self.ctx.interaction_state_mut()),
                );
            }

            let Some(tree) = self.view_tree.as_mut() else {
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
            for f in &mut self.after_tick_fns {
                f(tree);
            }
            for f in &mut self.frame_fns {
                f(tree);
            }
            self.layout_and_post(0.0)?;
        }
        Ok(())
    }

    fn record_trace_and_video(
        &mut self,
        event: &str,
        rebuilt: bool,
        partial_patches: usize,
        animations_active: bool,
    ) -> Result<(), AppRunError> {
        if let (Some(trace), Some(tree)) = (&mut self.trace, &self.view_tree) {
            trace.record(
                TraceFrameInput {
                    frame: self.frame_index,
                    time_ms: self.virtual_elapsed.get().as_secs_f64() * 1000.0,
                    event,
                    rebuilt,
                    partial_patches,
                    animations_active,
                    has_continuous: tree.has_continuous_animations(),
                },
                tree,
            );
        }
        self.frame_index += 1;

        if let Some(dir) = self.video_dir.clone() {
            let path = dir.join(format!("frame_{:04}.png", self.video_frame));
            self.video_frame += 1;
            self.save_png(&path)?;
        }
        Ok(())
    }

    fn render_gpu_frame(&mut self) -> Result<(), AppRunError> {
        let Some(tree) = self.view_tree.as_mut() else {
            return Err(SnapError::ViewTree("view tree missing before render".to_owned()).into());
        };
        let scale = self.ctx.scale_factor();
        self.ctx.resolve_images(tree, scale);
        self.foreign_textures.flush_headless(&mut self.ctx);
        if !self.pre_render_fns.is_empty() {
            let mut cmds = Vec::new();
            for cb in &mut self.pre_render_fns {
                if let Some(cmd) = cb(self.ctx.device(), self.ctx.queue()) {
                    cmds.push(cmd);
                }
            }
            if !cmds.is_empty() {
                self.ctx.queue().submit(cmds);
            }
        }

        let clear_color = resolve_clear_color(self.background.as_ref(), self.transparent);
        let alpha = ((self.tick_accumulator * FIXED_TICK_HZ) as f32).clamp(0.0, 1.0);
        let time = self.virtual_elapsed.get().as_secs_f64();
        self.ctx
            .frame(clear_color)
            .time(time)
            .interpolation_alpha(alpha)
            .animated_view_tree(tree)
            .submit()?;
        Ok(())
    }

    fn save_png(&mut self, path: &std::path::Path) -> Result<(), AppRunError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(SnapError::from)?;
        }
        self.render_gpu_frame()?;
        self.ctx.save_png(path)?;
        Ok(())
    }

    fn render_png_bytes(&mut self) -> Result<Vec<u8>, AppRunError> {
        self.render_gpu_frame()?;
        Ok(self.ctx.to_png()?)
    }

    fn write_tree(&self, path: &std::path::Path) -> Result<(), AppRunError> {
        let Some(tree) = self.view_tree.as_ref() else {
            return Err(
                SnapError::ViewTree("view tree missing before tree dump".to_owned()).into(),
            );
        };
        let json = serialize_tree_json(tree, self.ctx.interaction_state());
        write_text_atomic(path, &json)?;
        Ok(())
    }

    fn finish(self) {
        drop(self._build_effect);
        crate::window_scope::default_ambient().clear();
    }
}

fn drain_channel(rx: &std::sync::mpsc::Receiver<Box<dyn FnOnce() + Send>>) {
    while let Ok(callback) = rx.try_recv() {
        callback();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
