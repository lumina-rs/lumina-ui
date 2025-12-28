//! Overlay manager - manages the overlay stack and event dispatch.
//!
//! The OverlayManager sits alongside ViewTree, intercepting events and
//! rendering overlays above the main UI.

use lumina::{
    Color, LayoutError, Quad, Rect, RenderTransform, TextMeasurer, View, ViewId, ViewTree,
};

use super::entry::OverlayEntry;
use super::options::{DropdownOptions, ModalOptions, TooltipOptions};
use super::types::{Alignment, AnimationState, DismissReason, OverlayId, OverlayPosition};

/// Z-index base for overlays (main UI uses 0-999).
const Z_INDEX_BASE: f32 = 1000.0;

/// Z-index increment per overlay in the stack.
const Z_INDEX_PER_OVERLAY: f32 = 100.0;

/// Z-index increment per priority level.
const Z_INDEX_PER_PRIORITY: f32 = 10.0;

/// Manages a stack of overlays (tooltips, dropdowns, modals).
///
/// The overlay manager:
/// - Maintains a LIFO stack of overlays (last = topmost)
/// - Handles event dispatch, intercepting events before the main ViewTree
/// - Computes positioning for anchored overlays
/// - Manages enter/exit animations
/// - Provides focus trapping for modals
///
/// # Example
///
/// ```ignore
/// let mut overlays = OverlayManager::new(viewport_width, viewport_height);
///
/// // Show a tooltip
/// let id = overlays.tooltip(tooltip_view, 100.0, 200.0, TooltipOptions::default());
///
/// // Show a modal
/// let id = overlays.modal(modal_view, ModalOptions::default());
///
/// // In event loop:
/// if overlays.handle_pointer_event(event) {
///     // Event consumed by overlay
/// }
///
/// // In render loop:
/// overlays.tick(dt); // Advance animations
/// let overlay_quads = overlays.generate_quads(&main_tree);
/// ```
pub struct OverlayManager {
    /// Stack of overlays (last = topmost).
    stack: Vec<OverlayEntry>,

    /// ViewTree for each overlay's content (parallel to stack).
    trees: Vec<ViewTree>,

    /// Next overlay ID to assign.
    next_id: u64,

    /// Viewport dimensions.
    viewport_width: f32,
    viewport_height: f32,
}

impl OverlayManager {
    /// Creates a new overlay manager.
    pub fn new(viewport_width: f32, viewport_height: f32) -> Self {
        Self {
            stack: Vec::new(),
            trees: Vec::new(),
            next_id: 1,
            viewport_width,
            viewport_height,
        }
    }

    /// Updates the viewport dimensions (call when window resizes).
    pub fn set_viewport(&mut self, width: f32, height: f32) {
        self.viewport_width = width;
        self.viewport_height = height;
    }

    /// Returns the viewport dimensions.
    pub fn viewport(&self) -> (f32, f32) {
        (self.viewport_width, self.viewport_height)
    }

    /// Returns the number of open overlays.
    pub fn len(&self) -> usize {
        self.stack.len()
    }

    /// Returns true if there are no overlays.
    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }

    /// Returns an iterator over overlay entries.
    pub fn iter(&self) -> impl Iterator<Item = &OverlayEntry> {
        self.stack.iter()
    }

    /// Returns true if there's a modal or alert blocking background interaction.
    pub fn has_blocking_overlay(&self) -> bool {
        self.stack.iter().any(|e| e.kind.blocks_background())
    }

    /// Returns the topmost overlay, if any.
    pub fn top(&self) -> Option<&OverlayEntry> {
        self.stack.last()
    }

    /// Returns the topmost overlay mutably, if any.
    pub fn top_mut(&mut self) -> Option<&mut OverlayEntry> {
        self.stack.last_mut()
    }

    /// Gets an overlay by ID.
    pub fn get(&self, id: OverlayId) -> Option<&OverlayEntry> {
        self.stack.iter().find(|e| e.id == id)
    }

    /// Gets an overlay mutably by ID.
    pub fn get_mut(&mut self, id: OverlayId) -> Option<&mut OverlayEntry> {
        self.stack.iter_mut().find(|e| e.id == id)
    }

    // =========================================================================
    // Opening overlays
    // =========================================================================

    /// Shows a tooltip at absolute screen coordinates.
    pub fn tooltip(
        &mut self,
        content: View,
        x: f32,
        y: f32,
        options: TooltipOptions,
    ) -> Result<OverlayId, LayoutError> {
        let id = self.allocate_id();
        let entry = OverlayEntry::tooltip(id, x, y, options);
        self.push_overlay(entry, content)
    }

    /// Shows a tooltip anchored to a view.
    pub fn tooltip_anchored(
        &mut self,
        content: View,
        anchor_id: ViewId,
        options: TooltipOptions,
    ) -> Result<OverlayId, LayoutError> {
        let id = self.allocate_id();
        let entry = OverlayEntry::tooltip_anchored(id, anchor_id, options);
        self.push_overlay(entry, content)
    }

    /// Shows a dropdown anchored to a view.
    pub fn dropdown(
        &mut self,
        content: View,
        anchor_id: ViewId,
        options: DropdownOptions,
    ) -> Result<OverlayId, LayoutError> {
        let id = self.allocate_id();
        let entry = OverlayEntry::dropdown(id, anchor_id, options);
        self.push_overlay(entry, content)
    }

    /// Shows a centered modal.
    pub fn modal(
        &mut self,
        content: View,
        options: ModalOptions,
    ) -> Result<OverlayId, LayoutError> {
        let id = self.allocate_id();
        let entry = OverlayEntry::modal(id, options);
        self.push_overlay(entry, content)
    }

    /// Internal: allocate the next overlay ID.
    fn allocate_id(&mut self) -> OverlayId {
        let id = OverlayId::new(self.next_id);
        self.next_id += 1;
        id
    }

    /// Internal: push an overlay onto the stack.
    fn push_overlay(
        &mut self,
        mut entry: OverlayEntry,
        content: View,
    ) -> Result<OverlayId, LayoutError> {
        let id = entry.id;

        // Compute z-index based on stack position and kind
        let stack_z = Z_INDEX_BASE + (self.stack.len() as f32 * Z_INDEX_PER_OVERLAY);
        let kind_z = entry.kind.priority() as f32 * Z_INDEX_PER_PRIORITY;
        entry.z_base = stack_z + kind_z;

        // Wrap content with z-index so it renders above the backdrop/scrim
        // Backdrop uses z_base - 1, so content at z_base renders on top
        let content_with_z = content.with_style(|s| s.z_index(entry.z_base));

        // Create ViewTree for overlay content
        let tree = ViewTree::new(content_with_z)?;

        self.stack.push(entry);
        self.trees.push(tree);

        Ok(id)
    }

    // =========================================================================
    // Closing overlays
    // =========================================================================

    /// Starts closing an overlay (triggers exit animation).
    pub fn close(&mut self, id: OverlayId, reason: DismissReason) {
        if let Some(entry) = self.get_mut(id) {
            entry.start_closing();
            entry.invoke_dismiss(reason);
        }
    }

    /// Starts closing the topmost overlay.
    pub fn close_top(&mut self, reason: DismissReason) {
        if let Some(entry) = self.top_mut() {
            entry.start_closing();
            entry.invoke_dismiss(reason);
        }
    }

    /// Starts closing all overlays.
    pub fn close_all(&mut self, reason: DismissReason) {
        for entry in &mut self.stack {
            entry.start_closing();
            entry.invoke_dismiss(reason);
        }
    }

    /// Immediately removes closed overlays (call after animations complete).
    fn remove_closed(&mut self) {
        let mut i = 0;
        while i < self.stack.len() {
            if matches!(self.stack[i].animation_state, AnimationState::Closed) {
                self.stack.remove(i);
                self.trees.remove(i);
            } else {
                i += 1;
            }
        }
    }

    // =========================================================================
    // Animation
    // =========================================================================

    /// Advances overlay animations using spring physics.
    ///
    /// Call this every frame with delta time in seconds.
    /// Returns true if any overlays are still animating.
    pub fn tick(&mut self, dt: f32) -> bool {
        let mut any_animating = false;

        for entry in &mut self.stack {
            match entry.animation_state {
                AnimationState::Opening { .. } => {
                    // Update spring physics
                    let still_animating = entry.progress_spring.update(dt);
                    let progress = entry.progress_spring.current;

                    // Use 0.98 threshold - the last 2% is imperceptible
                    if !still_animating || progress >= 0.98 {
                        entry.animation_state = AnimationState::Open;
                        entry.progress_spring.current = 1.0;
                    } else {
                        entry.animation_state = AnimationState::Opening { progress };
                        any_animating = true;
                    }
                }
                AnimationState::Closing { .. } => {
                    // Update spring physics
                    let still_animating = entry.progress_spring.update(dt);
                    let progress = entry.progress_spring.current;

                    // Use 0.02 threshold - the last 2% is imperceptible
                    if !still_animating || progress <= 0.02 {
                        entry.animation_state = AnimationState::Closed;
                        entry.progress_spring.current = 0.0;
                    } else {
                        entry.animation_state = AnimationState::Closing { progress };
                        any_animating = true;
                    }
                }
                AnimationState::Open | AnimationState::Closed => {}
            }
        }

        // Remove fully closed overlays
        self.remove_closed();

        any_animating
    }

    // =========================================================================
    // Layout & Positioning
    // =========================================================================

    /// Computes layout for all overlay content.
    ///
    /// Call this after updating viewport or overlay content.
    /// The `main_tree` is used to get anchor view bounds for positioned overlays.
    pub fn compute_layout<M: TextMeasurer>(
        &mut self,
        main_tree: &ViewTree,
        measurer: &mut M,
    ) -> Result<(), LayoutError> {
        for i in 0..self.stack.len() {
            // Compute layout for overlay content
            self.trees[i].compute_layout_with_text(
                self.viewport_width,
                self.viewport_height,
                measurer,
            )?;

            // Get content size from tree
            let content_bounds = self.trees[i]
                .get_bounds(self.trees[i].root().id())
                .unwrap_or(Rect {
                    x: 0.0,
                    y: 0.0,
                    width: 0.0,
                    height: 0.0,
                });

            // Store content size
            self.stack[i].content_width = content_bounds.width;
            self.stack[i].content_height = content_bounds.height;

            // Compute position based on positioning mode
            self.compute_position_for(i, main_tree);
        }

        Ok(())
    }

    /// Computes the screen position for an overlay at index i.
    fn compute_position_for(&mut self, i: usize, main_tree: &ViewTree) {
        let entry = &mut self.stack[i];
        let content_width = entry.content_width;
        let content_height = entry.content_height;
        let viewport_width = self.viewport_width;
        let viewport_height = self.viewport_height;

        match entry.position {
            OverlayPosition::Absolute { x, y } => {
                entry.computed_x = x;
                entry.computed_y = y;
            }
            OverlayPosition::Centered => {
                entry.computed_x = (viewport_width - content_width) / 2.0;
                entry.computed_y = (viewport_height - content_height) / 2.0;
            }
            OverlayPosition::Anchored {
                anchor_id,
                alignment,
                offset,
                flip,
            } => {
                // Get anchor bounds from main tree
                if let Some(anchor_bounds) = main_tree.get_bounds(anchor_id) {
                    let (x, y, actual_alignment) = compute_anchored_position(
                        &anchor_bounds,
                        content_width,
                        content_height,
                        alignment,
                        offset,
                        flip,
                        viewport_width,
                        viewport_height,
                    );
                    entry.computed_x = x;
                    entry.computed_y = y;
                    entry.actual_alignment = Some(actual_alignment);
                }
            }
        }
    }

    // =========================================================================
    // Rendering
    // =========================================================================

    /// Updates RenderTransform on each overlay's ViewTree.
    ///
    /// Call this before rendering to apply position, scale, and opacity
    /// transforms based on overlay positioning and animation state.
    /// Then use [`trees()`](Self::trees) to get the trees for rendering.
    ///
    /// # Example
    ///
    /// ```ignore
    /// overlays.update_transforms();
    ///
    /// let mut frame = renderer.frame(clear, time)?;
    /// frame = frame.animated_view_tree(&main_tree);
    ///
    /// // Add backdrop quads (z-indexed between main and overlays)
    /// frame = frame.quads(&overlays.generate_backdrop_quads());
    ///
    /// // Add overlay trees
    /// for tree in overlays.trees() {
    ///     frame = frame.add_animated_view_tree(tree);
    /// }
    ///
    /// frame.present()?;
    /// ```
    pub fn update_transforms(&mut self) {
        for (entry, tree) in self.stack.iter().zip(self.trees.iter_mut()) {
            if !entry.animation_state.is_visible() {
                tree.clear_transform();
                continue;
            }

            let progress = entry.animation_state.progress();
            // Subtle scale animation: 0.98 -> 1.0
            let scale = 0.98 + (0.02 * progress);

            tree.set_transform(
                RenderTransform::new()
                    .offset(entry.computed_x, entry.computed_y)
                    .scale(scale)
                    .opacity(progress), // .force_rtt(false) // Let lumina auto-manage based on scale/opacity
            );
        }
    }

    /// Returns an iterator over the overlay ViewTrees.
    ///
    /// Call [`update_transforms()`](Self::update_transforms) before rendering
    /// to ensure transforms are up-to-date.
    pub fn trees(&self) -> impl Iterator<Item = &ViewTree> {
        self.trees.iter()
    }

    /// Returns a mutable iterator over the overlay ViewTrees.
    pub fn trees_mut(&mut self) -> impl Iterator<Item = &mut ViewTree> {
        self.trees.iter_mut()
    }

    /// Generates backdrop quads for modal overlays.
    ///
    /// Returns quads for scrim/blur backdrops, z-indexed to render
    /// between the main UI and overlay content.
    pub fn generate_backdrop_quads(&self) -> Vec<Quad> {
        let mut quads = Vec::new();

        for entry in &self.stack {
            if !entry.animation_state.is_visible() {
                continue;
            }

            let progress = entry.animation_state.progress();

            if let Some(ref backdrop) = entry.backdrop {
                if let Some(quad) =
                    self.create_backdrop_quad(backdrop, entry.z_base - 1.0, progress)
                {
                    quads.push(quad);
                }
            }
        }

        quads
    }

    /// Creates a single backdrop quad.
    fn create_backdrop_quad(
        &self,
        backdrop: &super::types::ModalBackdrop,
        z_index: f32,
        progress: f32,
    ) -> Option<Quad> {
        match backdrop {
            super::types::ModalBackdrop::Scrim(color) => {
                let animated_color = color.with_alpha(color.a * progress);
                Some(
                    Quad::new()
                        .at(0.0, 0.0)
                        .size(self.viewport_width, self.viewport_height)
                        .color(animated_color)
                        .z_index(z_index),
                )
            }
            super::types::ModalBackdrop::Blur { radius: _, tint } => {
                // TODO: Generate backdrop blur region
                // For now, fall back to tint or semi-transparent overlay
                let base_color = tint.unwrap_or(Color::BLACK.with_alpha(0.3));
                let animated_color = base_color.with_alpha(base_color.a * progress);
                Some(
                    Quad::new()
                        .at(0.0, 0.0)
                        .size(self.viewport_width, self.viewport_height)
                        .color(animated_color)
                        .z_index(z_index),
                )
            }
            super::types::ModalBackdrop::None => None,
        }
    }

    // =========================================================================
    // Event Handling
    // =========================================================================

    /// Handles a pointer event, dispatching to overlays first.
    ///
    /// Returns `true` if the event was consumed by an overlay (don't dispatch to main tree).
    /// Returns `false` if the event should be passed to the main ViewTree.
    pub fn handle_pointer_event(
        &mut self,
        event: lumina::PointerEvent,
        kind: lumina::PointerEventKind,
    ) -> bool {
        // If there's a blocking overlay (modal/alert), consume all events
        // unless they hit the overlay content
        let has_blocking = self.has_blocking_overlay();

        // Hit test overlays from top to bottom (reverse order)
        for i in (0..self.stack.len()).rev() {
            let entry = &self.stack[i];

            if !entry.animation_state.is_visible() || entry.is_closing() {
                continue;
            }

            // Transform event coordinates to overlay-local space
            let local_x = event.x - entry.computed_x;
            let local_y = event.y - entry.computed_y;

            // Check if point is within overlay content bounds
            let hit = local_x >= 0.0
                && local_y >= 0.0
                && local_x < entry.content_width
                && local_y < entry.content_height;

            if hit {
                // Dispatch to overlay's ViewTree with SCREEN coordinates.
                // The ViewTree's RenderTransform already encodes the overlay offset,
                // so it will inverse-transform from screen space to local space
                // when hit-testing in node_at().
                let tree = &mut self.trees[i];
                tree.handle_pointer_event(event, kind);
                return true;
            }
        }

        // Click missed all overlays - check for click-outside dismissal
        if matches!(kind, lumina::PointerEventKind::Down) {
            self.handle_click_outside();
        }

        // If blocking overlay exists, consume the event even if it missed
        has_blocking
    }

    /// Handles click-outside by dismissing eligible overlays.
    fn handle_click_outside(&mut self) {
        // Find overlays to dismiss (those with dismiss_on_outside)
        // Dismiss from top down
        for i in (0..self.stack.len()).rev() {
            if self.stack[i].dismiss_on_outside && !self.stack[i].is_closing() {
                let id = self.stack[i].id;
                self.close(id, DismissReason::ClickOutside);
                // Only dismiss the topmost eligible overlay per click
                break;
            }
        }
    }

    /// Handles a key event, dispatching to overlays first.
    ///
    /// Returns `true` if the event was consumed by an overlay.
    pub fn handle_key_event(&mut self, event: lumina::KeyEvent) -> bool {
        use lumina::Key;

        // Check for Escape key
        if let lumina::KeyEvent::Down {
            key: Key::Escape, ..
        } = &event
        {
            // Find topmost overlay that dismisses on Escape
            for i in (0..self.stack.len()).rev() {
                if self.stack[i].dismiss_on_escape && !self.stack[i].is_closing() {
                    let id = self.stack[i].id;
                    self.close(id, DismissReason::Escape);
                    return true;
                }
            }
        }

        // Dispatch to topmost overlay's ViewTree
        if let Some(tree) = self.trees.last_mut() {
            if let Some(entry) = self.stack.last() {
                if entry.animation_state.is_visible() && !entry.is_closing() {
                    return tree.handle_key_event(event);
                }
            }
        }

        false
    }

    // =========================================================================
    // Focus Management
    // =========================================================================

    /// Gets the focused view within overlays, if any.
    pub fn focused(&self) -> Option<ViewId> {
        // Return focus from topmost overlay
        self.trees.last().and_then(|tree| tree.focused())
    }

    /// Sets focus to a view within an overlay.
    ///
    /// Returns true if focus was set successfully.
    pub fn set_focus(&mut self, overlay_id: OverlayId, view_id: Option<ViewId>) -> bool {
        if let Some(idx) = self.stack.iter().position(|e| e.id == overlay_id) {
            self.trees[idx].set_focus(view_id);
            return true;
        }
        false
    }

    /// Advances focus to the next/previous focusable element.
    ///
    /// If focus is trapped (modal), cycles within the overlay.
    /// Returns the newly focused view ID, if any.
    pub fn focus_next(&mut self, reverse: bool) -> Option<ViewId> {
        // Only operate on topmost overlay
        if let Some(tree) = self.trees.last_mut() {
            if let Some(entry) = self.stack.last() {
                if entry.trap_focus {
                    // Tab cycles within overlay
                    return tree.focus_next(reverse);
                }
            }
        }
        None
    }

    /// Navigates focus within a focus group using arrow keys.
    ///
    /// Views can be grouped using `View::focus_group("name")`. Arrow keys
    /// navigate between focusable views in the same group:
    /// - Left/Right for horizontal layouts
    /// - Up/Down for vertical layouts
    ///
    /// Returns true if focus was moved.
    pub fn navigate_in_group(&mut self, direction: lumina::FocusDirection) -> bool {
        // Only operate on topmost overlay
        if let Some(tree) = self.trees.last_mut() {
            if let Some(entry) = self.stack.last() {
                if entry.animation_state.is_visible() && !entry.is_closing() {
                    return tree.navigate_in_group(direction);
                }
            }
        }
        false
    }

    /// Stores the previous focus when opening a modal.
    /// Call this after `modal()` to enable focus restoration on close.
    #[allow(dead_code)]
    pub(crate) fn store_previous_focus(&mut self, overlay_id: OverlayId, view_id: ViewId) {
        if let Some(entry) = self.get_mut(overlay_id) {
            entry.previous_focus = Some(view_id);
        }
    }

    /// Gets the previous focus to restore when closing a modal.
    pub fn get_previous_focus(&self, overlay_id: OverlayId) -> Option<ViewId> {
        self.get(overlay_id).and_then(|e| e.previous_focus)
    }
}

// =============================================================================
// Positioning helpers
// =============================================================================

/// Computes position for an anchored overlay.
///
/// Returns (x, y, actual_alignment) where actual_alignment may differ from
/// preferred if flip was applied.
fn compute_anchored_position(
    anchor: &Rect,
    content_width: f32,
    content_height: f32,
    preferred: Alignment,
    offset: f32,
    flip: bool,
    viewport_width: f32,
    viewport_height: f32,
) -> (f32, f32, Alignment) {
    let (mut x, mut y) =
        compute_alignment_position(anchor, content_width, content_height, preferred, offset);

    let mut actual = preferred;

    // Check if we need to flip
    if flip {
        let would_clip = would_clip_viewport(
            x,
            y,
            content_width,
            content_height,
            viewport_width,
            viewport_height,
        );

        if would_clip {
            let opposite = preferred.opposite();
            let (flip_x, flip_y) =
                compute_alignment_position(anchor, content_width, content_height, opposite, offset);

            // Use flipped position if it fits better
            if !would_clip_viewport(
                flip_x,
                flip_y,
                content_width,
                content_height,
                viewport_width,
                viewport_height,
            ) {
                x = flip_x;
                y = flip_y;
                actual = opposite;
            }
        }
    }

    // Clamp to viewport
    x = x.max(0.0).min(viewport_width - content_width);
    y = y.max(0.0).min(viewport_height - content_height);

    (x, y, actual)
}

/// Computes raw position for a given alignment.
fn compute_alignment_position(
    anchor: &Rect,
    content_width: f32,
    content_height: f32,
    alignment: Alignment,
    offset: f32,
) -> (f32, f32) {
    match alignment {
        // Top variants
        Alignment::TopStart => (anchor.x, anchor.y - content_height - offset),
        Alignment::Top => (
            anchor.x + (anchor.width - content_width) / 2.0,
            anchor.y - content_height - offset,
        ),
        Alignment::TopEnd => (
            anchor.x + anchor.width - content_width,
            anchor.y - content_height - offset,
        ),

        // Bottom variants
        Alignment::BottomStart => (anchor.x, anchor.y + anchor.height + offset),
        Alignment::Bottom => (
            anchor.x + (anchor.width - content_width) / 2.0,
            anchor.y + anchor.height + offset,
        ),
        Alignment::BottomEnd => (
            anchor.x + anchor.width - content_width,
            anchor.y + anchor.height + offset,
        ),

        // Start (left) variants
        Alignment::StartTop => (anchor.x - content_width - offset, anchor.y),
        Alignment::Start => (
            anchor.x - content_width - offset,
            anchor.y + (anchor.height - content_height) / 2.0,
        ),
        Alignment::StartBottom => (
            anchor.x - content_width - offset,
            anchor.y + anchor.height - content_height,
        ),

        // End (right) variants
        Alignment::EndTop => (anchor.x + anchor.width + offset, anchor.y),
        Alignment::End => (
            anchor.x + anchor.width + offset,
            anchor.y + (anchor.height - content_height) / 2.0,
        ),
        Alignment::EndBottom => (
            anchor.x + anchor.width + offset,
            anchor.y + anchor.height - content_height,
        ),
    }
}

/// Checks if a rect would clip the viewport.
fn would_clip_viewport(
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    viewport_width: f32,
    viewport_height: f32,
) -> bool {
    x < 0.0 || y < 0.0 || x + width > viewport_width || y + height > viewport_height
}

impl std::fmt::Debug for OverlayManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OverlayManager")
            .field("count", &self.stack.len())
            .field("viewport", &(self.viewport_width, self.viewport_height))
            .field("overlays", &self.stack)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_manager_starts_empty() {
        let manager = OverlayManager::new(800.0, 600.0);
        assert!(manager.is_empty());
        assert_eq!(manager.len(), 0);
        assert!(!manager.has_blocking_overlay());
    }

    #[test]
    fn compute_bottom_start_position() {
        let anchor = Rect {
            x: 100.0,
            y: 50.0,
            width: 80.0,
            height: 30.0,
        };
        let (x, y, _) = compute_anchored_position(
            &anchor,
            120.0, // content width
            60.0,  // content height
            Alignment::BottomStart,
            4.0,   // offset
            false, // no flip
            800.0,
            600.0,
        );
        assert_eq!(x, 100.0); // Same x as anchor
        assert_eq!(y, 84.0); // anchor.y + anchor.height + offset
    }

    #[test]
    fn compute_centered_position() {
        let anchor = Rect {
            x: 100.0,
            y: 50.0,
            width: 80.0,
            height: 30.0,
        };
        let (x, y, _) = compute_anchored_position(
            &anchor,
            40.0, // content width
            20.0, // content height
            Alignment::Bottom,
            4.0,
            false,
            800.0,
            600.0,
        );
        // Centered: anchor.x + (anchor.width - content.width) / 2 = 100 + (80-40)/2 = 120
        assert_eq!(x, 120.0);
        assert_eq!(y, 84.0);
    }

    #[test]
    fn flip_when_clipping() {
        let anchor = Rect {
            x: 100.0,
            y: 10.0, // Very close to top
            width: 80.0,
            height: 30.0,
        };
        let (_, y, actual) = compute_anchored_position(
            &anchor,
            60.0,
            50.0,
            Alignment::Top, // Would clip at top
            4.0,
            true, // Enable flip
            800.0,
            600.0,
        );
        // Should flip to Bottom since Top would clip
        assert_eq!(actual, Alignment::Bottom);
        assert!(y >= anchor.y + anchor.height); // Should be below anchor
    }
}
