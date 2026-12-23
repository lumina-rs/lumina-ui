//! Real pointer, keyboard, IME, scroll, and resize dispatch for
//! [`TestHarness`](super::TestHarness).

use lumina::{
    ImeEvent, Key, KeyEvent, Modifiers, PointerEvent, PointerEventKind, ScrollEvent, ScrollPhase,
};

use super::query::{QueryTarget, check_hittable};
use super::{TestError, TestHarness};

impl TestHarness {
    /// Moves the virtual cursor to `(x, y)` in logical window coordinates and
    /// converges reactive updates.
    pub fn move_to(&mut self, x: f32, y: f32) -> Result<(), TestError> {
        self.dispatch_pointer(x, y, 0, PointerEventKind::Move)?;
        self.converge()?;
        Ok(())
    }

    /// Moves the virtual cursor to the center of `target` (failing with
    /// [`TestError::NotHittable`] if occluded or zero-sized).
    pub fn hover(&mut self, target: &QueryTarget) -> Result<(), TestError> {
        let node = self.find(target)?;
        let (x, y) = {
            let tree = self.tree()?;
            check_hittable(tree, &node, target)?
        };
        self.move_to(x, y)?;
        self.step_one_frame()?;
        Ok(())
    }

    /// Presses pointer `button` (`0` = primary, `1` = secondary, `2` = middle)
    /// at `(x, y)` in logical window coordinates.
    pub fn pointer_down(&mut self, x: f32, y: f32, button: u8) -> Result<(), TestError> {
        self.mark_continuity_input();
        self.buttons_down |= 1 << button.min(7);
        self.dispatch_pointer(x, y, button, PointerEventKind::Down)?;
        self.converge()?;
        Ok(())
    }

    /// Releases pointer `button` at `(x, y)` in logical window coordinates.
    pub fn pointer_up(&mut self, x: f32, y: f32, button: u8) -> Result<(), TestError> {
        self.mark_continuity_input();
        self.buttons_down &= !(1 << button.min(7));
        self.dispatch_pointer(x, y, button, PointerEventKind::Up)?;
        self.converge()?;
        Ok(())
    }

    /// Clicks the primary pointer button at `(x, y)` in logical window
    /// coordinates (move, press, one frame, release, one frame).
    pub fn click_at(&mut self, x: f32, y: f32) -> Result<(), TestError> {
        self.click_button_at(x, y, 0)
    }

    /// Finds `target`, verifies it is hittable (not occluded or zero-sized),
    /// and clicks its center with the primary pointer button.
    pub fn click(&mut self, target: &QueryTarget) -> Result<(), TestError> {
        let node = self.find(target)?;
        let (x, y) = {
            let tree = self.tree()?;
            check_hittable(tree, &node, target)?
        };
        self.click_button_at(x, y, 0)
    }

    /// Finds `target`, verifies it is hittable, and double-clicks its center.
    pub fn double_click(&mut self, target: &QueryTarget) -> Result<(), TestError> {
        let node = self.find(target)?;
        let (x, y) = {
            let tree = self.tree()?;
            check_hittable(tree, &node, target)?
        };
        self.click_button_at(x, y, 0)?;
        self.click_button_at(x, y, 0)
    }

    /// Finds `target`, verifies it is hittable, and right-clicks its center.
    pub fn right_click(&mut self, target: &QueryTarget) -> Result<(), TestError> {
        let node = self.find(target)?;
        let (x, y) = {
            let tree = self.tree()?;
            check_hittable(tree, &node, target)?
        };
        self.click_button_at(x, y, 1)
    }

    /// Drags the primary pointer button from `from` to `to` across `steps`
    /// interpolated frames.
    pub fn drag(
        &mut self,
        from: (f32, f32),
        to: (f32, f32),
        steps: usize,
    ) -> Result<(), TestError> {
        let steps = steps.max(1);
        self.mark_continuity_input();
        self.move_to(from.0, from.1)?;
        self.buttons_down |= 1;
        self.dispatch_pointer(from.0, from.1, 0, PointerEventKind::Down)?;
        self.step_one_frame()?;

        for step in 1..=steps {
            let t = step as f32 / steps as f32;
            let ix = from.0 + (to.0 - from.0) * t;
            let iy = from.1 + (to.1 - from.1) * t;
            self.dispatch_pointer(ix, iy, 0, PointerEventKind::Move)?;
            self.step_one_frame()?;
        }

        self.buttons_down &= !1;
        self.dispatch_pointer(to.0, to.1, 0, PointerEventKind::Up)?;
        self.step_one_frame()?;
        Ok(())
    }

    /// Dispatches a scroll wheel event at `(x, y)` with logical deltas
    /// `(dx, dy)` and steps one frame.
    pub fn scroll_at(&mut self, x: f32, y: f32, dx: f32, dy: f32) -> Result<(), TestError> {
        self.mark_continuity_input();
        self.cursor_x = x;
        self.cursor_y = y;
        let mut event = ScrollEvent::default();
        event.x = x;
        event.y = y;
        event.delta_x = dx;
        event.delta_y = dy;
        event.precise = true;
        event.phase = ScrollPhase::Unknown;
        event.momentum = false;
        event.modifiers = Modifiers::none();
        let tree = self.view_tree.as_mut().ok_or(TestError::NotBuilt)?;
        tree.handle_scroll_event(self.backend.interaction_state_mut(), event);
        self.step_one_frame()?;
        Ok(())
    }

    /// Finds `target`, verifies it is hittable, and dispatches a scroll event
    /// at its center.
    pub fn scroll(&mut self, target: &QueryTarget, dx: f32, dy: f32) -> Result<(), TestError> {
        let node = self.find(target)?;
        let (x, y) = {
            let tree = self.tree()?;
            check_hittable(tree, &node, target)?
        };
        self.scroll_at(x, y, dx, dy)
    }

    /// Presses and releases `key` with `modifiers` through the real tree and
    /// app-level shortcut/key dispatchers.
    pub fn press_key(&mut self, key: Key, modifiers: Modifiers) -> Result<(), TestError> {
        self.mark_continuity_input();
        let down_consumed = {
            let tree = self.view_tree.as_mut().ok_or(TestError::NotBuilt)?;
            tree.handle_key_event(
                self.backend.interaction_state_mut(),
                KeyEvent::down(key, modifiers),
            )
        };
        self.dispatch_app_key(key, true, modifiers, down_consumed);
        self.step_one_frame()?;

        let up_consumed = {
            let tree = self.view_tree.as_mut().ok_or(TestError::NotBuilt)?;
            tree.handle_key_event(
                self.backend.interaction_state_mut(),
                KeyEvent::up(key, modifiers),
            )
        };
        self.dispatch_app_key(key, false, modifiers, up_consumed);
        self.step_one_frame()?;
        Ok(())
    }

    /// Presses `Tab` to advance keyboard focus.
    pub fn press_tab(&mut self) -> Result<(), TestError> {
        self.press_key(Key::Tab, Modifiers::none())
    }

    /// Presses `Shift+Tab` to move keyboard focus backward.
    pub fn press_shift_tab(&mut self) -> Result<(), TestError> {
        self.press_key(Key::Tab, Modifiers::shift())
    }

    /// Types each Unicode scalar value in `text` into the currently focused
    /// view and steps one frame.
    pub fn type_text(&mut self, text: &str) -> Result<(), TestError> {
        self.mark_continuity_input();
        {
            let tree = self.view_tree.as_mut().ok_or(TestError::NotBuilt)?;
            let state = self.backend.interaction_state_mut();
            for ch in text.chars() {
                tree.handle_key_event(state, KeyEvent::char(ch, Modifiers::none()));
            }
        }
        self.step_one_frame()?;
        Ok(())
    }

    /// Delivers an IME preedit (composition) event to the currently focused
    /// view and steps one frame.
    pub fn ime_preedit(
        &mut self,
        text: &str,
        cursor: Option<(usize, usize)>,
    ) -> Result<(), TestError> {
        self.mark_continuity_input();
        {
            let tree = self.view_tree.as_mut().ok_or(TestError::NotBuilt)?;
            tree.handle_ime_event(
                self.backend.interaction_state(),
                ImeEvent::preedit(text, cursor),
            );
        }
        self.step_one_frame()?;
        Ok(())
    }

    /// Delivers an IME commit event to the currently focused view and steps
    /// one frame.
    pub fn ime_commit(&mut self, text: &str) -> Result<(), TestError> {
        self.mark_continuity_input();
        {
            let tree = self.view_tree.as_mut().ok_or(TestError::NotBuilt)?;
            tree.handle_ime_event(self.backend.interaction_state(), ImeEvent::commit(text));
        }
        self.step_one_frame()?;
        Ok(())
    }

    /// Resizes the virtual viewport to `width × height` logical pixels and
    /// steps one frame.
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), TestError> {
        self.mark_continuity_input();
        let logical_w = width.max(1);
        let logical_h = height.max(1);
        self.width = logical_w;
        self.height = logical_h;
        self.backend.resize(logical_w, logical_h, self.scale)?;
        crate::viewport().set(crate::layout::Viewport {
            width: logical_w as f32,
            height: logical_h as f32,
        });
        self.step_one_frame()?;
        Ok(())
    }

    fn click_button_at(&mut self, x: f32, y: f32, button: u8) -> Result<(), TestError> {
        self.mark_continuity_input();
        self.dispatch_pointer(x, y, button, PointerEventKind::Move)?;
        self.converge()?;
        self.buttons_down |= 1 << button.min(7);
        self.dispatch_pointer(x, y, button, PointerEventKind::Down)?;
        self.step_one_frame()?;
        self.buttons_down &= !(1 << button.min(7));
        self.dispatch_pointer(x, y, button, PointerEventKind::Up)?;
        self.step_one_frame()?;
        Ok(())
    }

    fn dispatch_pointer(
        &mut self,
        x: f32,
        y: f32,
        button: u8,
        kind: PointerEventKind,
    ) -> Result<(), TestError> {
        self.cursor_x = x;
        self.cursor_y = y;
        let tree = self.view_tree.as_mut().ok_or(TestError::NotBuilt)?;
        let mut event = PointerEvent::new(x, y).with_button(button);
        event.buttons_down = self.buttons_down;
        let state = self.backend.interaction_state_mut();
        tree.handle_pointer_event(state, event, kind);
        crate::sync_focus_visibility(state);
        if kind == PointerEventKind::Move
            && let Some(resolver) = tree.overlay_resolver()
        {
            resolver.set_hovered(tree.node_at(x, y));
        }
        Ok(())
    }

    /// Dispatches a [`StandardCommand`](lumina::StandardCommand) through the
    /// focused view tree's responder chain and, if unhandled and this harness
    /// was constructed with [`TestHarness::from_app`], through
    /// [`AppBuilder::on_command`](crate::AppBuilder::on_command).
    ///
    /// Returns `true` if either a view or the app fallback handled the command.
    pub fn dispatch_command(
        &mut self,
        command: lumina::StandardCommand,
    ) -> Result<bool, TestError> {
        let consumed_by_tree = {
            let tree = self.view_tree.as_mut().ok_or(TestError::NotBuilt)?;
            let state = self.backend.interaction_state_mut();
            tree.handle_command(state, command)
        };
        let handled = if consumed_by_tree {
            true
        } else {
            #[cfg(feature = "app-runner")]
            {
                self.app_hooks
                    .as_mut()
                    .and_then(|h| h.command_fn.as_mut())
                    .is_some_and(|f| f(command))
            }
            #[cfg(not(feature = "app-runner"))]
            {
                false
            }
        };
        self.converge()?;
        Ok(handled)
    }

    #[cfg(feature = "app-runner")]
    fn dispatch_app_key(
        &mut self,
        key: Key,
        pressed: bool,
        modifiers: Modifiers,
        tree_consumed: bool,
    ) {
        if let Some(hooks) = self.app_hooks.as_mut() {
            #[cfg(feature = "overlays")]
            let menu_shortcuts = hooks.menu_shortcuts.borrow().clone();
            crate::app::dispatch_app_key_core(
                &mut hooks.key_event_fns,
                &mut hooks.shortcut_interceptors,
                &mut hooks.shortcuts,
                &hooks.actions,
                #[cfg(feature = "overlays")]
                &menu_shortcuts,
                self.view_tree.as_mut(),
                Some(self.backend.interaction_state()),
                key,
                pressed,
                modifiers,
                tree_consumed,
            );
            crate::app::drain_commands(
                self.view_tree.as_mut(),
                Some(self.backend.interaction_state_mut()),
                hooks.command_fn.as_mut(),
            );
        }
    }

    #[cfg(not(feature = "app-runner"))]
    fn dispatch_app_key(
        &mut self,
        _key: Key,
        _pressed: bool,
        _modifiers: Modifiers,
        _tree_consumed: bool,
    ) {
    }
}
