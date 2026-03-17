//! Standard overlay resolver implementation.
//!
//! This module provides [`StandardResolver`], an implementation of Lumina's
//! [`OverlayResolver`](lumina::layout::OverlayResolver) trait that discovers
//! Modal, Tooltip, and Dropdown registrations from the view tree.
//!
//! # Usage
//!
//! ```ignore
//! use lumina::ViewTree;
//! use lumina_ui::overlay::StandardResolver;
//!
//! let mut tree = ViewTree::new(build_ui())?;
//!
//! // One-time setup - install the resolver
//! tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
//!
//! // From now on, overlays are managed automatically:
//! // - compute_layout_with_text() discovers and creates overlay layers
//! // - handle_pointer_event() routes to overlays first
//! // - frame.view_tree() renders overlays automatically
//! ```

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use lumina::layout::{Backdrop, OverlayLayer, OverlayResolver, RenderTransform, TextMeasurer};
use lumina::{Rect, Shape, Style, TriangleDirection, View, ViewId, ViewTree};

use super::registration::{
    ContextMenuRegistration, DropdownRegistration, ModalRegistration, OverlayRegistration,
    TooltipContent, TooltipRegistration, UserDismissReason,
};
use super::types::{Alignment, ModalBackdrop};
use crate::theme::ThemeContext;

/// State tracked per tooltip for hover delay handling.
#[derive(Debug, Clone)]
struct TooltipState {
    /// When hover started (for delay tracking).
    hover_start: Option<Instant>,
    /// Whether tooltip is currently showing.
    is_showing: bool,
    /// When the cursor left the trigger (for interactive tooltip grace period).
    leave_time: Option<Instant>,
}

impl Default for TooltipState {
    fn default() -> Self {
        Self {
            hover_start: None,
            is_showing: false,
            leave_time: None,
        }
    }
}

/// Grace period for interactive tooltips — how long the tooltip stays
/// after the cursor leaves the trigger before hiding (allows cursor to
/// move onto the tooltip itself).
const INTERACTIVE_GRACE_MS: u64 = 300;

/// Standard overlay resolver for lumina-ui components.
///
/// This resolver discovers [`Modal`](super::Modal), [`Tooltip`](super::Tooltip),
/// and [`Dropdown`](super::Dropdown) registrations from the view tree and
/// creates corresponding [`OverlayLayer`]s.
///
/// # How It Works
///
/// 1. During layout, Lumina calls [`resolve()`](Self::resolve)
/// 2. The resolver queries `tree.query_user_data::<OverlayRegistration>()`
/// 3. For each visible registration, it creates an `OverlayLayer`
/// 4. Lumina adds these layers and handles rendering/events automatically
///
/// # Example
///
/// ```ignore
/// use lumina_ui::overlay::StandardResolver;
///
/// // One-time setup
/// tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
///
/// // Build UI with overlay components
/// let ui = vstack([
///     Modal::new(&show_modal)
///         .trigger(button("Open").build())
///         .content(|| dialog_content())
///         .build(),
/// ]).build();
///
/// // Standard ViewTree usage - ZERO overlay-specific code
/// tree.set_root(ui)?;
/// tree.compute_layout_with_text(w, h, &mut measurer)?;
/// tree.handle_pointer_event(event, kind);
/// renderer.frame(clear, time).view_tree(&tree).present()?;
/// ```
pub struct StandardResolver {
    /// Tooltip hover state per registration key (interior mutability for resolve()).
    tooltip_states: RefCell<HashMap<String, TooltipState>>,
    /// Currently hovered view ID (for tooltip delay tracking).
    hovered_view: RefCell<Option<ViewId>>,
    /// Last-active time per delay group (for armed-hover behavior).
    delay_group_states: RefCell<HashMap<String, Instant>>,
}

impl StandardResolver {
    /// Creates a new standard resolver.
    pub fn new() -> Self {
        Self {
            tooltip_states: RefCell::new(HashMap::new()),
            hovered_view: RefCell::new(None),
            delay_group_states: RefCell::new(HashMap::new()),
        }
    }

    /// Sets the currently hovered view ID for tooltip tracking.
    ///
    /// Call this before layout to update hover state for tooltips.
    pub fn set_hovered(&self, view_id: Option<ViewId>) {
        *self.hovered_view.borrow_mut() = view_id;
    }

    /// Resolves a modal registration into an overlay layer.
    fn resolve_modal(
        &self,
        key: &str,
        reg: &ModalRegistration,
        measurer: &mut &mut dyn TextMeasurer,
        viewport: (f32, f32),
    ) -> Option<OverlayLayer> {
        if !reg.visible.get() {
            return None;
        }

        // Build modal content
        let content = (reg.content)();

        // Create overlay tree
        let mut overlay_tree = ViewTree::new(content).ok()?;
        overlay_tree
            .compute_layout_with_text(viewport.0, viewport.1, measurer)
            .ok()?;

        // Get content size and center in viewport
        let bounds = overlay_tree.cached_bounds()?;
        let offset_x = (viewport.0 - bounds.width) / 2.0;
        let offset_y = (viewport.1 - bounds.height) / 2.0;
        overlay_tree.set_transform(RenderTransform::with_offset(offset_x, offset_y));

        // Convert backdrop
        let backdrop = match reg.backdrop {
            ModalBackdrop::Scrim(color) => Some(Backdrop::color(color)),
            ModalBackdrop::Blur { radius, tint } => {
                if let Some(tint) = tint {
                    Some(Backdrop {
                        color: Some(tint),
                        blur_radius: radius,
                    })
                } else {
                    Some(Backdrop::blur(radius))
                }
            }
            ModalBackdrop::None => None,
        };

        // Use as_modal for proper entry/exit animations
        let dim = match &backdrop {
            Some(b) => b.color.map(|c| c.a).unwrap_or(0.5),
            None => 0.0,
        };
        let mut layer = OverlayLayer::new(key, overlay_tree)
            .as_modal(dim)
            .traps_focus(reg.trap_focus);

        // Override backdrop if custom blur/color specified
        if let Some(backdrop) = backdrop {
            layer = layer.backdrop(backdrop);
        }

        Some(layer)
    }

    /// Resolves a tooltip registration into an overlay layer.
    fn resolve_tooltip(
        &self,
        key: &str,
        reg: &TooltipRegistration,
        anchor_bounds: Rect,
        anchor_id: ViewId,
        measurer: &mut &mut dyn TextMeasurer,
        viewport: (f32, f32),
    ) -> Option<OverlayLayer> {
        // Check if anchor is hovered
        let is_hovered = *self.hovered_view.borrow() == Some(anchor_id);

        // Check delay group: if another tooltip in the same group was recently showing,
        // skip the delay for this one
        let group_armed = if let Some(ref group) = reg.delay_group {
            self.delay_group_states.borrow().get(group)
                .map(|t| t.elapsed() < Duration::from_millis(500))
                .unwrap_or(false)
        } else {
            false
        };

        // Get or create tooltip state
        let mut states = self.tooltip_states.borrow_mut();
        let state = states.entry(key.to_string()).or_default();

        match (is_hovered, state.hover_start, state.is_showing) {
            // Started hovering — begin delay timer (or skip if group is armed)
            (true, None, false) => {
                state.leave_time = None;
                if group_armed {
                    state.hover_start = Some(Instant::now());
                    state.is_showing = true;
                    tracing::debug!(key = %key, "tooltip shown (delay group armed)");
                } else {
                    state.hover_start = Some(Instant::now());
                    return None;
                }
            }

            // Still hovering, no tooltip yet — check if delay elapsed
            (true, Some(start), false) => {
                state.leave_time = None;
                if start.elapsed() < reg.delay {
                    return None;
                }
                state.is_showing = true;
                tracing::debug!(key = %key, delay_ms = reg.delay.as_millis(), "tooltip shown");
            }

            // Hovering with tooltip showing — keep it
            (true, _, true) => {
                state.leave_time = None;
            }

            // Stopped hovering
            (false, _, showing) => {
                if showing && reg.interactive {
                    // Interactive mode: grace period before hiding
                    let leave = state.leave_time.get_or_insert_with(Instant::now);
                    if leave.elapsed() < Duration::from_millis(INTERACTIVE_GRACE_MS) {
                        // Still in grace period — keep showing
                    } else {
                        // Grace period expired — hide
                        state.hover_start = None;
                        state.is_showing = false;
                        state.leave_time = None;
                        return None;
                    }
                } else {
                    // Non-interactive: hide immediately
                    state.hover_start = None;
                    state.is_showing = false;
                    state.leave_time = None;

                    // Record dismiss time for delay group
                    if let Some(ref group) = reg.delay_group {
                        self.delay_group_states.borrow_mut()
                            .insert(group.clone(), Instant::now());
                    }

                    return None;
                }
            }
        }
        drop(states); // Release borrow before creating ViewTree

        // Record active time for delay group
        if let Some(ref group) = reg.delay_group {
            self.delay_group_states.borrow_mut()
                .insert(group.clone(), Instant::now());
        }

        // Build tooltip content
        let body = match &reg.content {
            TooltipContent::Text(s) => create_tooltip_text_view(s),
            TooltipContent::Custom(f) => f(),
        };

        // Wrap with arrow if theme requests it
        let theme = ThemeContext::current_theme();
        let tt = theme.tooltip_theme();
        let content = if tt.arrow_size > 0.0 {
            create_tooltip_with_arrow(body, reg.placement, &tt, theme.colors())
        } else {
            body
        };

        // Create overlay tree
        let mut overlay_tree = ViewTree::new(content).ok()?;
        overlay_tree
            .compute_layout_with_text(viewport.0, viewport.1, measurer)
            .ok()?;

        // Position relative to anchor
        let bounds = overlay_tree.cached_bounds()?;
        let tooltip_size = (bounds.width, bounds.height);
        let (x, y) = compute_anchored_position(
            &anchor_bounds,
            tooltip_size,
            reg.placement,
            reg.offset,
            reg.flip,
            viewport,
        );
        overlay_tree.set_transform(RenderTransform::with_offset(x, y));

        // Interactive tooltips block pointer so they can receive hover events
        let layer = if reg.interactive {
            OverlayLayer::new(key, overlay_tree)
                .blocks_pointer(true)
                .traps_focus(false)
                .entry(lumina::layout::OverlayTransition::fade().with_offset(0.0, 4.0))
                .spring_config(400.0, 1.0)
        } else {
            OverlayLayer::new(key, overlay_tree).as_tooltip()
        };

        Some(layer)
    }

    /// Resolves a context menu registration into an overlay layer.
    fn resolve_context_menu(
        &self,
        key: &str,
        reg: &ContextMenuRegistration,
        measurer: &mut &mut dyn TextMeasurer,
        viewport: (f32, f32),
    ) -> Option<OverlayLayer> {
        if !reg.visible.get() {
            return None;
        }

        let (click_x, click_y) = reg.position.get();

        // Build content
        let content = (reg.content)();

        // Create overlay tree
        let mut overlay_tree = ViewTree::new(content).ok()?;
        overlay_tree
            .compute_layout_with_text(viewport.0, viewport.1, measurer)
            .ok()?;

        // Position at click coordinates using a zero-size anchor
        let bounds = overlay_tree.cached_bounds()?;
        let menu_size = (bounds.width, bounds.height);
        let anchor = Rect {
            x: click_x,
            y: click_y,
            width: 0.0,
            height: 0.0,
        };
        let (x, y) = compute_anchored_position(
            &anchor,
            menu_size,
            reg.placement,
            reg.offset,
            reg.flip,
            viewport,
        );
        overlay_tree.set_transform(RenderTransform::with_offset(x, y));

        Some(OverlayLayer::new(key, overlay_tree).as_dropdown())
    }

    /// Resolves a dropdown registration into an overlay layer.
    fn resolve_dropdown(
        &self,
        key: &str,
        reg: &DropdownRegistration,
        anchor_bounds: Rect,
        measurer: &mut &mut dyn TextMeasurer,
        viewport: (f32, f32),
    ) -> Option<OverlayLayer> {
        if !reg.visible.get() {
            return None;
        }

        // Build dropdown content
        let content = (reg.content)();

        // Create overlay tree
        let mut overlay_tree = ViewTree::new(content).ok()?;
        overlay_tree
            .compute_layout_with_text(viewport.0, viewport.1, measurer)
            .ok()?;

        // Position relative to anchor
        let bounds = overlay_tree.cached_bounds()?;
        let dropdown_size = (bounds.width, bounds.height);
        let (x, y) = compute_anchored_position(
            &anchor_bounds,
            dropdown_size,
            reg.placement,
            reg.offset,
            reg.flip,
            viewport,
        );
        overlay_tree.set_transform(RenderTransform::with_offset(x, y));

        let mut layer = OverlayLayer::new(key, overlay_tree).as_dropdown();
        if !reg.blocks_pointer {
            layer = layer.blocks_pointer(false).traps_focus(false);
        }
        Some(layer)
    }
}

impl Default for StandardResolver {
    fn default() -> Self {
        Self::new()
    }
}

impl OverlayResolver for StandardResolver {
    fn resolve(
        &self,
        tree: &ViewTree,
        text_measurer: &mut dyn TextMeasurer,
        viewport: (f32, f32),
    ) -> Vec<OverlayLayer> {
        let mut layers = Vec::new();

        // We need a double reference: &mut &mut dyn TextMeasurer
        // because compute_layout_with_text takes &mut M where M: TextMeasurer,
        // and we have impl TextMeasurer for &mut dyn TextMeasurer
        let mut measurer = text_measurer;

        // Discover all overlay registrations
        for (view_id, stable_key, registration, bounds) in
            tree.query_user_data::<OverlayRegistration>()
        {
            // Use the View's stable key as identity; skip views without keys
            let Some(key) = stable_key else {
                continue;
            };

            let layer = match registration {
                OverlayRegistration::Modal(reg) => {
                    self.resolve_modal(key, reg, &mut measurer, viewport)
                }
                OverlayRegistration::Tooltip(reg) => {
                    self.resolve_tooltip(key, reg, bounds, view_id, &mut measurer, viewport)
                }
                OverlayRegistration::Dropdown(reg) => {
                    self.resolve_dropdown(key, reg, bounds, &mut measurer, viewport)
                }
                OverlayRegistration::ContextMenu(reg) => {
                    self.resolve_context_menu(key, reg, &mut measurer, viewport)
                }
            };

            if let Some(layer) = layer {
                layers.push(layer);
            }
        }

        let phase1_count = layers.len();

        // Phase 2: Scan overlay trees for nested registrations (e.g., submenus
        // inside menu bar dropdowns). One level of nesting is supported.
        let mut nested_layers = Vec::new();
        for parent_layer in &layers {
            let parent_offset = parent_layer
                .tree
                .transform()
                .map(|t| t.offset)
                .unwrap_or((0.0, 0.0));

            for (view_id, stable_key, registration, local_bounds) in
                parent_layer
                    .tree
                    .query_user_data::<OverlayRegistration>()
            {
                let Some(key) = stable_key else {
                    continue;
                };

                // Transform anchor bounds from overlay-local to screen coordinates
                let screen_bounds = Rect {
                    x: local_bounds.x + parent_offset.0,
                    y: local_bounds.y + parent_offset.1,
                    width: local_bounds.width,
                    height: local_bounds.height,
                };

                let layer = match registration {
                    OverlayRegistration::Modal(reg) => {
                        self.resolve_modal(key, reg, &mut measurer, viewport)
                    }
                    OverlayRegistration::Tooltip(reg) => {
                        self.resolve_tooltip(
                            key,
                            reg,
                            screen_bounds,
                            view_id,
                            &mut measurer,
                            viewport,
                        )
                    }
                    OverlayRegistration::Dropdown(reg) => {
                        self.resolve_dropdown(key, reg, screen_bounds, &mut measurer, viewport)
                    }
                    OverlayRegistration::ContextMenu(reg) => {
                        self.resolve_context_menu(key, reg, &mut measurer, viewport)
                    }
                };

                if let Some(layer) = layer {
                    nested_layers.push(layer);
                }
            }
        }
        let nested_count = nested_layers.len();
        layers.extend(nested_layers);

        if !layers.is_empty() {
            tracing::debug!(
                phase1 = phase1_count,
                nested = nested_count,
                total = layers.len(),
                "overlay resolve",
            );
        }

        // Clean up stale tooltip states
        let active_keys: std::collections::HashSet<_> = tree
            .query_user_data::<OverlayRegistration>()
            .filter_map(|(_, key, _, _)| key.map(|k| k.to_string()))
            .collect();

        self.tooltip_states
            .borrow_mut()
            .retain(|k, _| active_keys.contains(k));

        layers
    }

    fn handle_backdrop_click(&self, tree: &ViewTree, overlay_key: &str) -> bool {
        // Find the registration and check dismiss_on_outside
        for (_, key, registration, _) in tree.query_user_data::<OverlayRegistration>() {
            if key != Some(overlay_key) {
                continue;
            }

            match registration {
                OverlayRegistration::Modal(reg) => {
                    if reg.dismiss_on_outside {
                        tracing::debug!(key = %overlay_key, kind = "modal", "overlay dismissed via backdrop");
                        // Set visibility to false
                        reg.visible.set(false);

                        // Invoke callback if provided
                        if let Some(ref on_dismiss) = reg.on_dismiss {
                            on_dismiss(UserDismissReason::ClickedOutside);
                        }

                        return true;
                    }
                }
                OverlayRegistration::Dropdown(reg) => {
                    if reg.dismiss_on_outside {
                        tracing::debug!(key = %overlay_key, kind = "dropdown", "overlay dismissed via backdrop");
                        reg.visible.set(false);
                        return true;
                    }
                }
                OverlayRegistration::ContextMenu(reg) => {
                    if reg.dismiss_on_outside {
                        tracing::debug!(key = %overlay_key, kind = "context_menu", "overlay dismissed via backdrop");
                        reg.visible.set(false);
                        return true;
                    }
                }
                OverlayRegistration::Tooltip(_) => {
                    // Tooltips don't dismiss on backdrop click
                }
            }

            break;
        }

        false
    }
}

/// Creates a simple text tooltip view using the current theme.
fn create_tooltip_text_view(text: &str) -> View {
    let theme = ThemeContext::current_theme();
    let tt = theme.tooltip_theme();
    let colors = theme.colors();
    let shadow = theme.shadow_preset(tt.shadow_level);

    let bg = tt.background.unwrap_or(colors.surface_elevated);
    let text_color = tt.text_color.unwrap_or(colors.text);
    let border_color = tt.border_color.unwrap_or(colors.border);

    let mut style = Style::new()
        .background(bg)
        .corner_radius(tt.corner_radius)
        .padding_left(tt.padding_horizontal)
        .padding_right(tt.padding_horizontal)
        .padding_top(tt.padding_vertical)
        .padding_bottom(tt.padding_vertical)
        .shadow(shadow.softness, shadow.color, shadow.offset);

    if tt.border_width > 0.0 {
        style = style.border(tt.border_width, border_color);
    }

    View::new()
        .style(style)
        .text(text)
        .font_size(tt.font_size)
        .font_family(theme.font_family())
        .text_color(text_color)
}

/// Wraps tooltip content with an arrow triangle pointing toward the anchor.
fn create_tooltip_with_arrow(
    body: View,
    placement: Alignment,
    tt: &crate::theme::TooltipTheme,
    colors: &crate::theme::ThemeColors,
) -> View {
    let bg = tt.background.unwrap_or(colors.surface_elevated);
    let arrow_size = tt.arrow_size;
    let half = arrow_size / 2.0;

    // Arrow direction is opposite to placement (tooltip above → arrow points down)
    let (direction, is_vertical) = match placement {
        Alignment::Top | Alignment::TopStart | Alignment::TopEnd => (TriangleDirection::Down, true),
        Alignment::Bottom | Alignment::BottomStart | Alignment::BottomEnd => (TriangleDirection::Up, true),
        Alignment::Start | Alignment::StartTop | Alignment::StartBottom => (TriangleDirection::Right, false),
        Alignment::End | Alignment::EndTop | Alignment::EndBottom => (TriangleDirection::Left, false),
    };

    let arrow = View::new().style(
        Style::new()
            .width(if is_vertical { arrow_size } else { half })
            .height(if is_vertical { half } else { arrow_size })
            .shape(Shape::triangle(direction))
            .background(bg),
    );

    // Stack body + arrow in the right order
    let container_style = if is_vertical {
        Style::new().column().align(lumina::AlignItems::Center)
    } else {
        Style::new().row().align(lumina::AlignItems::Center)
    };

    let children = match direction {
        // Arrow below body (tooltip above anchor)
        TriangleDirection::Down => vec![body, arrow],
        // Arrow above body (tooltip below anchor)
        TriangleDirection::Up => vec![arrow, body],
        // Arrow right of body (tooltip left of anchor)
        TriangleDirection::Right => vec![body, arrow],
        // Arrow left of body (tooltip right of anchor)
        TriangleDirection::Left => vec![arrow, body],
    };

    View::new().style(container_style).children(children)
}

/// Computes position for an anchored overlay with optional flip.
fn compute_anchored_position(
    anchor: &Rect,
    content_size: (f32, f32),
    alignment: Alignment,
    offset: f32,
    flip: bool,
    viewport: (f32, f32),
) -> (f32, f32) {
    let (content_width, content_height) = content_size;
    let (viewport_width, viewport_height) = viewport;

    // Compute initial position
    let (mut x, mut y) = compute_alignment_position(anchor, content_size, alignment, offset);

    // Check if we need to flip
    if flip {
        let would_clip = x < 0.0
            || y < 0.0
            || x + content_width > viewport_width
            || y + content_height > viewport_height;

        if would_clip {
            let opposite = alignment.opposite();
            let (flip_x, flip_y) =
                compute_alignment_position(anchor, content_size, opposite, offset);

            // Use flipped position if it fits better
            let flip_clips = flip_x < 0.0
                || flip_y < 0.0
                || flip_x + content_width > viewport_width
                || flip_y + content_height > viewport_height;

            if !flip_clips {
                x = flip_x;
                y = flip_y;
            }
        }
    }

    // Clamp to viewport
    x = x.max(0.0).min(viewport_width - content_width);
    y = y.max(0.0).min(viewport_height - content_height);

    (x, y)
}

/// Computes raw position for a given alignment.
fn compute_alignment_position(
    anchor: &Rect,
    content_size: (f32, f32),
    alignment: Alignment,
    offset: f32,
) -> (f32, f32) {
    let (content_width, content_height) = content_size;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_resolver_starts_empty() {
        let resolver = StandardResolver::new();
        assert!(resolver.tooltip_states.borrow().is_empty());
        assert!(resolver.hovered_view.borrow().is_none());
    }

    #[test]
    fn compute_bottom_start_position() {
        let anchor = Rect {
            x: 100.0,
            y: 50.0,
            width: 80.0,
            height: 30.0,
        };
        let (x, y) = compute_anchored_position(
            &anchor,
            (120.0, 60.0), // content size
            Alignment::BottomStart,
            4.0,   // offset
            false, // no flip
            (800.0, 600.0),
        );
        assert_eq!(x, 100.0); // Same x as anchor
        assert_eq!(y, 84.0); // anchor.y + anchor.height + offset
    }

    #[test]
    fn flip_when_clipping() {
        let anchor = Rect {
            x: 100.0,
            y: 10.0, // Very close to top
            width: 80.0,
            height: 30.0,
        };
        let (_, y) = compute_anchored_position(
            &anchor,
            (60.0, 50.0),
            Alignment::Top, // Would clip at top
            4.0,
            true, // Enable flip
            (800.0, 600.0),
        );
        // Should flip to Bottom since Top would clip
        assert!(y >= anchor.y + anchor.height); // Should be below anchor
    }
}
