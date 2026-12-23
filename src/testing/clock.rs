//! Deterministic virtual clock, 240 Hz fixed-step physics, reactive/async
//! convergence, and frame-order stepping for [`TestHarness`](super::TestHarness).

#[cfg(not(target_arch = "wasm32"))]
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use lumina::ViewTree;

use crate::theme::ThemeContext;

use super::{TestError, TestHarness};

/// Fixed physics tick rate matching `Engine::new(240)` and `HeadlessSession`.
pub(crate) const FIXED_TICK_HZ: f64 = 240.0;
pub(crate) const FIXED_TICK_DT: f32 = 1.0 / 240.0;

/// Maximum layout-convergence passes per step (matches `HeadlessSession`).
pub(crate) const MAX_CONVERGENCE_PASSES: usize = 4;

/// Maximum overlay animation settle steps for [`TestHarness::settle_animations`].
const OVERLAY_SETTLE_STEPS: usize = 16;

impl TestHarness {
    /// Returns the total virtual time elapsed since this harness was created.
    pub fn elapsed(&self) -> Duration {
        self.virtual_elapsed.get()
    }

    /// Advances virtual time by `duration` in increments of the configured FPS,
    /// executing the full runner frame pipeline on each frame and converging
    /// reactive updates at the end.
    pub fn step(&mut self, duration: Duration) -> Result<(), TestError> {
        if duration.is_zero() {
            self.converge()?;
            return Ok(());
        }
        let step_secs = 1.0 / f64::from(self.fps);
        let target = duration.as_secs_f64();
        let mut advanced = 0.0_f64;

        while advanced + 1e-9 < target {
            let next = (advanced + step_secs).min(target);
            let dt = Duration::from_secs_f64((next - advanced).max(0.0));
            advanced = next;
            self.step_single(dt)?;
        }
        self.converge()?;
        Ok(())
    }

    /// Advances virtual time by `frames` discrete frames at the configured FPS.
    pub fn step_frames(&mut self, frames: usize) -> Result<(), TestError> {
        let step_dt = Duration::from_secs_f64(1.0 / f64::from(self.fps));
        for _ in 0..frames {
            self.step_single(step_dt)?;
        }
        self.converge()?;
        Ok(())
    }

    /// Polls any queued local async tasks and drains engine async completions,
    /// returning the total number of completed/applied tasks.
    pub fn poll_async_tasks(&mut self) -> usize {
        let mut progressed = 0usize;
        // Loop because completing one future or async applier can enqueue
        // follow-up tasks (e.g., dependent `Resource` reloads).
        for _ in 0..32 {
            let polled = self.poll_pending_futures_once();
            let drained = lumina::drain_async_tasks();
            progressed += polled + drained;
            if polled == 0 && drained == 0 {
                break;
            }
        }
        progressed
    }

    /// Steps virtual time frame-by-frame until no pending rebuilds, partial
    /// component patches, async tasks, or animations remain active.
    ///
    /// Returns the virtual [`Duration`] elapsed during settling, or
    /// [`TestError::DidNotSettle`] if the UI is still active past
    /// `max_duration`.
    pub fn run_until_idle(&mut self, max_duration: Duration) -> Result<Duration, TestError> {
        let start = self.virtual_elapsed.get();
        let step_dt = Duration::from_secs_f64(1.0 / f64::from(self.fps));

        // First settle any synchronous pending work at t = 0, running at least
        // one layout pass so overlay resolvers (Modal/Popover/Drawer visibility
        // signals) and measured-size hooks observe signals written outside the
        // root build closure.
        let mut active = self.converge()?;
        active |= self.layout_and_post(0.0)?;
        active |= self.converge()?;
        if !active && self.is_idle() {
            return Ok(Duration::ZERO);
        }

        while self.virtual_elapsed.get().saturating_sub(start) < max_duration {
            let remaining = max_duration.saturating_sub(self.virtual_elapsed.get() - start);
            let dt = step_dt.min(remaining);
            if dt.is_zero() {
                break;
            }
            active = self.step_single(dt)?;
            active |= self.converge()?;
            if !active && self.is_idle() {
                return Ok(self.virtual_elapsed.get().saturating_sub(start));
            }
        }

        Err(TestError::DidNotSettle {
            elapsed: self.virtual_elapsed.get().saturating_sub(start),
        })
    }

    /// Immediately snaps all active interaction and overlay animations to
    /// their target state and converges layout.
    pub fn settle_animations(&mut self) -> Result<(), TestError> {
        self.converge()?;
        if let Some(tree) = self.view_tree.as_mut() {
            let transition = ThemeContext::current_theme().motion_profile().transition();
            let state = self.backend.interaction_state_mut();
            state.init_animations_from_tree(tree, transition);
            state.settle_animations();
            for _ in 0..OVERLAY_SETTLE_STEPS {
                if !tree.update_overlay_animations(1.0) {
                    break;
                }
            }
        }
        self.layout_and_post(0.0)?;
        self.converge()?;
        Ok(())
    }

    pub(crate) fn step_one_frame(&mut self) -> Result<bool, TestError> {
        let step_dt = Duration::from_secs_f64(1.0 / f64::from(self.fps));
        let mut active = self.step_single(step_dt)?;
        active |= self.converge()?;
        Ok(active)
    }

    pub(crate) fn step_single(&mut self, dt_dur: Duration) -> Result<bool, TestError> {
        let step_dt = dt_dur.as_secs_f32();
        let now_virtual = self.virtual_elapsed.get() + dt_dur;
        self.virtual_elapsed.set(now_virtual);

        self.drain_background_sources();
        self.poll_async_tasks();

        let rebuilt = self.needs_rebuild.replace(false);
        if rebuilt {
            self.install_pending_view()?;
        }

        let animations_active = {
            let tree = self.view_tree.as_mut().ok_or(TestError::NotBuilt)?;
            let state = self.backend.interaction_state_mut();
            state.tick_timers(step_dt);
            tree.tick_scroll_offsets();

            self.tick_accumulator += dt_dur.as_secs_f64();
            let mut frame_dt = 0.0_f32;
            let mut active = false;
            let fixed_step = 1.0 / FIXED_TICK_HZ;
            while self.tick_accumulator >= fixed_step {
                self.tick_accumulator -= fixed_step;
                active |= step_fixed_tick_core(FIXED_TICK_DT, state, tree);
                #[cfg(feature = "app-runner")]
                if let Some(hooks) = self.app_hooks.as_mut() {
                    for f in &mut hooks.tick_fns {
                        f(FIXED_TICK_DT);
                    }
                }
                frame_dt += FIXED_TICK_DT;
            }
            active |= crate::scroll_registry::any_animating();

            #[cfg(feature = "app-runner")]
            if let Some(hooks) = self.app_hooks.as_mut() {
                for entry in &mut hooks.intervals {
                    if entry.next_wake <= now_virtual {
                        (entry.f)();
                        entry.next_wake = now_virtual + entry.interval;
                    }
                }
            }

            let patched = crate::component::process_partial_updates(tree, |_, _| {});
            crate::scroll_registry::drive_offsets(tree);
            crate::scroll_registry::drive_fades(tree);
            #[cfg(feature = "app-runner")]
            if let Some(hooks) = self.app_hooks.as_mut() {
                for f in &mut hooks.after_tick_fns {
                    f(tree);
                }
                for f in &mut hooks.frame_fns {
                    f(tree);
                }
            }
            (active || patched > 0, frame_dt)
        };

        let post_active = self.layout_and_post(animations_active.1)?;
        self.push_continuity_frame(step_dt);
        Ok(animations_active.0 || post_active)
    }

    pub(crate) fn converge(&mut self) -> Result<bool, TestError> {
        let mut any_active = false;
        for _ in 0..MAX_CONVERGENCE_PASSES {
            self.drain_background_sources();
            let async_progressed = self.poll_async_tasks();

            let rebuilt = self.needs_rebuild.replace(false);
            if rebuilt {
                self.install_pending_view()?;
            }

            let patched = {
                let Some(tree) = self.view_tree.as_mut() else {
                    break;
                };
                crate::component::process_partial_updates(tree, |_, _| {})
            };

            if !rebuilt && patched == 0 && async_progressed == 0 {
                break;
            }

            if let Some(tree) = self.view_tree.as_mut() {
                crate::scroll_registry::drive_offsets(tree);
                crate::scroll_registry::drive_fades(tree);
                #[cfg(feature = "app-runner")]
                if let Some(hooks) = self.app_hooks.as_mut() {
                    for f in &mut hooks.after_tick_fns {
                        f(tree);
                    }
                    for f in &mut hooks.frame_fns {
                        f(tree);
                    }
                }
            }

            any_active |= self.layout_and_post(0.0)?;
        }
        Ok(any_active)
    }

    pub(crate) fn install_pending_view(&mut self) -> Result<(), TestError> {
        let Some(view) = self.pending_view.borrow_mut().take() else {
            return Ok(());
        };
        let motion = self.preferences.motion;

        if let Some(tree) = self.view_tree.as_mut() {
            tree.set_motion_preference(motion);
            crate::shared_transition::arm_pending(tree, &mut self.shared_on_complete);
            tree.set_root(view)
                .map_err(|e| TestError::ViewTree(e.to_string()))?;
        } else {
            crate::shared_transition::drain_pending_without_tree();
            let mut tree = ViewTree::new(view).map_err(|e| TestError::ViewTree(e.to_string()))?;
            tree.set_motion_preference(motion);
            #[cfg(feature = "overlays")]
            tree.set_overlay_resolver(Some(Box::new(crate::overlay::StandardResolver::new())));
            self.view_tree = Some(tree);
        }

        if let Some(tree) = self.view_tree.as_ref() {
            crate::component::sync_components(tree);
        }

        #[cfg(feature = "app-runner")]
        if let Some(tree) = self.view_tree.as_mut()
            && let Some(hooks) = self.app_hooks.as_mut()
        {
            for f in &mut hooks.after_build_fns {
                f(tree);
            }
        }

        crate::run_post_build(self.backend.interaction_state_mut());
        Ok(())
    }

    pub(crate) fn layout_and_post(&mut self, frame_dt: f32) -> Result<bool, TestError> {
        let tokens = ThemeContext::current_theme().tokens();
        let motion = self.preferences.motion;
        let width = self.width as f32;
        let height = self.height as f32;
        let scale = self.scale;

        let tree = self.view_tree.as_mut().ok_or(TestError::NotBuilt)?;
        tree.set_scale_factor(scale);
        tree.set_design_tokens(tokens);
        tree.set_motion_preference(motion);
        self.backend
            .layout_tree(tree, width, height, frame_dt, tokens)?;

        let state = self.backend.interaction_state_mut();
        let mut active = tree.has_animating_sizes();
        active |= state.update_presence_animations(tree, frame_dt);
        if tree.has_pending_overlay_animation() {
            active = true;
        }
        if tree
            .screen_transition()
            .is_some_and(|st| !st.is_completed())
        {
            active = true;
        }
        crate::shared_transition::finish_completed(tree, &mut self.shared_on_complete);
        if tree.shared_transition().is_some_and(|t| !t.is_completed()) {
            active = true;
        }

        // Acknowledge state changes already consumed by `update_animations` and
        // `layout_frame` on this frame; any new state changes raised by
        // `run_post_build` below stay set so one follow-up tick starts and
        // settles their springs.
        state.clear_state_changed();
        crate::run_post_build(state);
        if let Some(st) = tree.screen_transition() {
            let ambient = tree.design_tokens().motion.transition();
            state.init_animations_from_tree(&st.outgoing, ambient);
            state.init_animations_from_tree(&st.incoming, ambient);
        }
        active |= state.is_animating() || state.state_changed();
        crate::component::sync_overlay_components(tree);
        crate::scroll_registry::drive_bounds_and_sync(tree);
        crate::scroll_registry::drive_overlays(tree);
        state.drive_scroll_timelines(tree);

        #[cfg(feature = "app-runner")]
        if let Some(hooks) = self.app_hooks.as_mut() {
            for f in &mut hooks.after_layout_fns {
                f(tree);
            }
        }
        active |= crate::apply_measured_sizes_and_sync(tree);
        active |= crate::widgets::viewport::sync_viewports(tree, self.scale);
        Ok(active)
    }

    fn is_idle(&self) -> bool {
        if self.needs_rebuild.get() {
            return false;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if !self.pending_futures.borrow().is_empty() {
            return false;
        }
        let state = self.backend.interaction_state();
        if state.is_animating() || state.state_changed() {
            return false;
        }
        if crate::scroll_registry::any_animating() {
            return false;
        }
        if let Some(tree) = self.view_tree.as_ref()
            && (tree.has_animating_sizes()
                || tree.has_pending_overlay_animation()
                || tree.has_continuous_animations()
                || tree
                    .screen_transition()
                    .is_some_and(|st| !st.is_completed())
                || tree.shared_transition().is_some_and(|t| !t.is_completed()))
        {
            return false;
        }
        true
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn poll_pending_futures_once(&self) -> usize {
        let mut queue = {
            let mut slot = self.pending_futures.borrow_mut();
            std::mem::take(&mut *slot)
        };
        if queue.is_empty() {
            return 0;
        }
        let waker = Waker::noop();
        let mut cx = Context::from_waker(waker);
        let mut completed = 0usize;
        let mut still_pending = Vec::new();
        for mut fut in queue.drain(..) {
            match fut.as_mut().poll(&mut cx) {
                Poll::Ready(()) => completed += 1,
                Poll::Pending => still_pending.push(fut),
            }
        }
        if !still_pending.is_empty() {
            let mut slot = self.pending_futures.borrow_mut();
            still_pending.append(&mut *slot);
            *slot = still_pending;
        }
        completed
    }

    #[cfg(target_arch = "wasm32")]
    fn poll_pending_futures_once(&self) -> usize {
        0
    }

    fn drain_background_sources(&mut self) {
        #[cfg(all(feature = "app-runner", not(target_arch = "wasm32")))]
        if let Some(hooks) = self.app_hooks.as_ref() {
            while let Ok(callback) = hooks.main_rx.try_recv() {
                callback();
            }
        }
        let cmds = crate::drain_pending_commands();
        for cmd in cmds {
            let consumed = if let Some(tree) = self.view_tree.as_mut() {
                tree.handle_command(self.backend.interaction_state_mut(), cmd)
            } else {
                false
            };
            #[cfg(feature = "app-runner")]
            if !consumed
                && let Some(hooks) = self.app_hooks.as_mut()
                && let Some(ref mut handler) = hooks.command_fn
            {
                let _ = handler(cmd);
            }
            #[cfg(not(feature = "app-runner"))]
            let _ = consumed;
        }
    }
}

fn step_fixed_tick_core(
    dt: f32,
    interaction_state: &mut lumina::InteractionContext,
    tree: &mut ViewTree,
) -> bool {
    crate::sync_focus_visibility(interaction_state);
    let mut active = interaction_state.update_animations(dt);
    active |= tree.update_overlay_animations(dt);
    active |= tree.update_screen_transition(dt);
    active |= tree.update_shared_transition(dt);
    crate::scroll_registry::drive_physics(dt);
    active
}
