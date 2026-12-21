//! Frame-by-frame motion continuity recording for [`TestHarness`].
//!
//! Records [`ViewTree::painted_regions`](lumina::ViewTree::painted_regions) on
//! every presented frame while an interaction (or multi-step retarget sequence)
//! plays out, feeding them into [`ContinuityRecorder`] so tests can enforce
//! [`ContinuityPolicy`] directly in `cargo test` without a GPU.

use std::time::Duration;

use lumina::continuity::{ContinuityRecorder, ContinuityReport};

use super::{TestError, TestHarness};

/// One timed step inside [`TestHarness::record_continuity_sequence`]: runs
/// `action`, then advances virtual time by `hold` while recording every frame.
pub struct ContinuityStep<'a> {
    hold: Duration,
    action: Box<dyn FnOnce(&mut TestHarness) -> Result<(), TestError> + 'a>,
}

impl<'a> ContinuityStep<'a> {
    /// Creates a sequence step that executes `action` and then records frames
    /// for `hold`.
    pub fn new(
        hold: Duration,
        action: impl FnOnce(&mut TestHarness) -> Result<(), TestError> + 'a,
    ) -> Self {
        Self {
            hold,
            action: Box::new(action),
        }
    }
}

impl TestHarness {
    /// Records every presented frame across `action` and the following
    /// `duration` at `fps` Hz, returning the engine's [`ContinuityReport`].
    ///
    /// Captures the current settled tree as frame 0 (baseline), marks an input
    /// boundary before invoking `action`, captures every intermediate frame
    /// stepped inside `action` (e.g., `click`, `drag`, `press_key`), and then
    /// steps virtual time forward by `duration`.
    pub fn record_continuity(
        &mut self,
        duration: Duration,
        fps: u32,
        action: impl FnOnce(&mut Self) -> Result<(), TestError>,
    ) -> Result<ContinuityReport, TestError> {
        self.record_continuity_sequence(fps, [ContinuityStep::new(duration, action)])
    }

    /// Records every presented frame across an ordered sequence of timed steps
    /// at `fps` Hz (for example, opening a drawer and retargeting it closed at
    /// `t = 120 ms` while the opening spring is still in flight).
    ///
    /// Captures the current tree as baseline frame 0, marks an input boundary
    /// before each step's action, runs the action, and steps virtual time for
    /// that step's hold duration.
    pub fn record_continuity_sequence<'a>(
        &mut self,
        fps: u32,
        steps: impl IntoIterator<Item = ContinuityStep<'a>>,
    ) -> Result<ContinuityReport, TestError> {
        let fps = fps.max(1);
        let nominal_dt = 1.0 / fps as f32;

        // Establish baseline frame 0 from the current settled view tree,
        // warming scene caches so presence exit ghosts capture frozen
        // fragments on CPU just as they do in the live GPU frame loop.
        self.converge()?;
        self.warm_scene_caches();
        let baseline = self.tree()?.painted_regions();
        let mut recorder = ContinuityRecorder::new();
        recorder.push(nominal_dt, baseline);

        let prev_fps = self.fps;
        self.fps = fps;
        self.continuity = Some(recorder);

        let run_result = (|| -> Result<(), TestError> {
            for step in steps {
                self.mark_continuity_input();
                (step.action)(self)?;
                self.step(step.hold)?;
            }
            Ok(())
        })();

        self.fps = prev_fps;
        let recorder = self.continuity.take();
        run_result?;

        Ok(recorder.map(ContinuityRecorder::finish).unwrap_or_default())
    }

    pub(crate) fn mark_continuity_input(&mut self) {
        if let Some(recorder) = self.continuity.as_mut() {
            recorder.mark_input();
        }
    }

    pub(crate) fn warm_scene_caches(&mut self) {
        if let Some(tree) = self.view_tree.as_mut() {
            tree.warm_scene_caches(self.backend.interaction_state());
        }
    }

    pub(crate) fn push_continuity_frame(&mut self, dt: f32) {
        if self.continuity.is_none() {
            return;
        }
        self.warm_scene_caches();
        if let (Some(recorder), Some(tree)) = (self.continuity.as_mut(), self.view_tree.as_ref()) {
            recorder.push(dt, tree.painted_regions());
        }
    }
}
