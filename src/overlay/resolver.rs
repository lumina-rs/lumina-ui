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
use std::time::Duration;
use web_time::Instant;

use lumina::layout::{Backdrop, OverlayLayer, OverlayResolver, RenderTransform, TextMeasurer};
use lumina::{CalloutConfig, Edge, Rect, Style, View, ViewId, ViewTree};

use super::registration::{
    ContextMenuRegistration, DropdownRegistration, FloatingRegistration, ModalRegistration,
    OverlayRegistration, TooltipContent, TooltipRegistration, UserDismissReason,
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
    /// Sets the currently hovered view ID for tooltip tracking.
    ///
    /// Called by the app builder each frame with the ViewId under the cursor.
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
        hovered_ancestors: &[ViewId],
        measurer: &mut &mut dyn TextMeasurer,
        viewport: (f32, f32),
    ) -> Option<OverlayLayer> {
        // Check if anchor is hovered (directly or via a descendant).
        let is_hovered = hovered_ancestors.contains(&anchor_id);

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

        // Check if this is a text tooltip with an arrow — needs two-pass positioning
        let theme = ThemeContext::current_theme();
        let arrow_size = theme.tooltip_theme().arrow_size;
        let is_text = matches!(reg.content, TooltipContent::Text(_));
        let has_arrow = arrow_size > 0.0 && is_text;

        let overlay_tree = if has_arrow {
            let text = match &reg.content {
                TooltipContent::Text(s) => s.as_str(),
                _ => unreachable!(),
            };

            // Pass 1: Measure body without callout to get content size
            let measure_view = create_tooltip_text_view(text, None);
            let mut measure_tree = ViewTree::new(measure_view).ok()?;
            measure_tree
                .compute_layout_with_text(viewport.0, viewport.1, measurer)
                .ok()?;
            let bounds = measure_tree.cached_bounds()?;
            let body_size = (bounds.width, bounds.height);
            drop(measure_tree);

            // Full size includes callout padding on the arrow edge
            let full_size = if reg.placement.is_vertical() {
                (body_size.0, body_size.1 + arrow_size)
            } else {
                (body_size.0 + arrow_size, body_size.1)
            };

            // Position with flip detection
            let (x, y, resolved) = compute_anchored_position(
                &anchor_bounds,
                full_size,
                reg.placement,
                reg.offset,
                reg.flip,
                viewport,
            );

            // Compute callout edge and arrow position along the edge
            let edge = resolved.callout_edge();
            let arrow_pos = if resolved.is_vertical() {
                let anchor_cx = anchor_bounds.x + anchor_bounds.width / 2.0;
                ((anchor_cx - x) / full_size.0).clamp(0.1, 0.9)
            } else {
                let anchor_cy = anchor_bounds.y + anchor_bounds.height / 2.0;
                ((anchor_cy - y) / full_size.1).clamp(0.1, 0.9)
            };

            // Pass 2: Build final content with correct callout
            let content = create_tooltip_text_view(text, Some((edge, arrow_pos)));
            let mut tree = ViewTree::new(content).ok()?;
            tree.compute_layout_with_text(viewport.0, viewport.1, measurer)
                .ok()?;
            tree.set_transform(RenderTransform::with_offset(x, y));
            tree
        } else {
            // Single-pass: custom content or no arrow
            let content = match &reg.content {
                TooltipContent::Text(s) => create_tooltip_text_view(s, None),
                TooltipContent::Custom(f) => f(),
            };
            let mut tree = ViewTree::new(content).ok()?;
            tree.compute_layout_with_text(viewport.0, viewport.1, measurer)
                .ok()?;
            let bounds = tree.cached_bounds()?;
            let size = (bounds.width, bounds.height);
            let (x, y, _) = compute_anchored_position(
                &anchor_bounds,
                size,
                reg.placement,
                reg.offset,
                reg.flip,
                viewport,
            );
            tree.set_transform(RenderTransform::with_offset(x, y));
            tree
        };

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
        let (x, y, _) = compute_anchored_position(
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

    /// Resolves a floating registration into an overlay layer.
    ///
    /// Content is laid out at viewport size — caller handles positioning
    /// via absolute layout within the content view.
    fn resolve_floating(
        &self,
        key: &str,
        reg: &FloatingRegistration,
        measurer: &mut &mut dyn TextMeasurer,
        viewport: (f32, f32),
    ) -> Option<OverlayLayer> {
        if !reg.visible.get() {
            return None;
        }

        let content = (reg.content)();
        let mut overlay_tree = ViewTree::new(content).ok()?;
        overlay_tree
            .compute_layout_with_text(viewport.0, viewport.1, measurer)
            .ok()?;

        Some(OverlayLayer::new(key, overlay_tree))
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
        let (x, y, _) = compute_anchored_position(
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

        // Reset build ID counters so that overlay content builds produce
        // deterministic keys across frames. Without this, auto-generated
        // keys (from generate_overlay_key, generate_menu_id, etc.) drift
        // each frame because the counters were only reset during the main
        // build Effect. Unstable keys break set_overlay's pointer-state
        // transfer (which matches views by key), causing clicks inside
        // overlay content to silently fail.
        crate::reset_build_ids();

        // Build the ancestor chain of the hovered view (for tooltip hit testing).
        // A tooltip triggers when ANY ancestor of the hovered view is the anchor,
        // not just the exact hovered view — otherwise tooltips on views with
        // children (e.g., icon buttons) would never activate.
        let hovered_ancestors: Vec<ViewId> = {
            let hovered = *self.hovered_view.borrow();
            let mut chain = Vec::new();
            if let Some(mut current) = hovered {
                chain.push(current);
                while let Some(parent) = tree.find_parent(current) {
                    chain.push(parent);
                    current = parent;
                }
            }
            chain
        };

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
                    self.resolve_tooltip(key, reg, bounds, view_id, &hovered_ancestors, &mut measurer, viewport)
                }
                OverlayRegistration::Dropdown(reg) => {
                    self.resolve_dropdown(key, reg, bounds, &mut measurer, viewport)
                }
                OverlayRegistration::ContextMenu(reg) => {
                    self.resolve_context_menu(key, reg, &mut measurer, viewport)
                }
                OverlayRegistration::Floating(reg) => {
                    self.resolve_floating(key, reg, &mut measurer, viewport)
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
                            &hovered_ancestors,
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
                    OverlayRegistration::Floating(reg) => {
                        self.resolve_floating(key, reg, &mut measurer, viewport)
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
                OverlayRegistration::Tooltip(_) | OverlayRegistration::Floating(_) => {
                    // Tooltips and floating overlays don't dismiss on backdrop click
                }
            }

            break;
        }

        false
    }

    fn handle_escape(&self, tree: &ViewTree, overlay_key: &str) -> bool {
        // Keyboard analog of handle_backdrop_click: dismiss the overlay whose key
        // matches, honoring its per-style dismiss policy. Menus/dropdowns also
        // close on Escape via their own focused-item key handler (which consumes
        // the event before the engine reaches this); this arm is the fall-back for
        // when nothing inside the overlay is focused.
        for (_, key, registration, _) in tree.query_user_data::<OverlayRegistration>() {
            if key != Some(overlay_key) {
                continue;
            }

            match registration {
                OverlayRegistration::Modal(reg) => {
                    if reg.dismiss_on_escape {
                        tracing::debug!(key = %overlay_key, kind = "modal", "overlay dismissed via Escape");
                        reg.visible.set(false);
                        if let Some(ref on_dismiss) = reg.on_dismiss {
                            on_dismiss(UserDismissReason::PressedEscape);
                        }
                        return true;
                    }
                }
                OverlayRegistration::Dropdown(reg) => {
                    if reg.dismiss_on_outside {
                        tracing::debug!(key = %overlay_key, kind = "dropdown", "overlay dismissed via Escape");
                        reg.visible.set(false);
                        return true;
                    }
                }
                OverlayRegistration::ContextMenu(reg) => {
                    if reg.dismiss_on_outside {
                        tracing::debug!(key = %overlay_key, kind = "context_menu", "overlay dismissed via Escape");
                        reg.visible.set(false);
                        return true;
                    }
                }
                OverlayRegistration::Tooltip(_) | OverlayRegistration::Floating(_) => {
                    // Tooltips and floating overlays don't dismiss on Escape.
                }
            }

            break;
        }

        false
    }

    fn set_hovered(&self, view_id: Option<ViewId>) {
        StandardResolver::set_hovered(self, view_id);
    }

    fn next_wake(&self) -> Option<Instant> {
        let states = self.tooltip_states.borrow();
        let mut earliest: Option<Instant> = None;
        for state in states.values() {
            // Tooltip is hovering but not yet showing — wake when the delay elapses.
            if let (Some(start), false) = (state.hover_start, state.is_showing) {
                let wake = start + Duration::from_millis(500);
                earliest = Some(match earliest {
                    Some(e) => e.min(wake),
                    None => wake,
                });
            }
        }
        earliest
    }
}

/// Creates a tooltip text view using the current theme.
///
/// When `callout` is `Some((edge, position))`, a callout arrow is rendered on
/// the specified edge at the given position (0.0–1.0). When `None`, the tooltip
/// uses a plain rounded rectangle — used for the measurement pass or when
/// `arrow_size` is zero.
fn create_tooltip_text_view(text: &str, callout: Option<(Edge, f32)>) -> View {
    let theme = ThemeContext::current_theme();
    let tt = theme.tooltip_theme();
    tt.debug_validate();
    let colors = theme.colors();
    let shadow = theme.shadow_preset(tt.shadow_level);

    let bg = tt.background.unwrap_or(colors.surface_elevated);
    let text_color = tt.text_color.unwrap_or(colors.text);
    let border_color = tt.border_color.unwrap_or(colors.border);

    let mut style = Style::new()
        .background(bg)
        .padding_left(tt.padding_horizontal)
        .padding_right(tt.padding_horizontal)
        .padding_top(tt.padding_vertical)
        .padding_bottom(tt.padding_vertical)
        .shadow(shadow.softness, shadow.color, shadow.offset);

    if let Some((edge, position)) = callout {
        let config = CalloutConfig::new(edge)
            .pointer_size(tt.arrow_size * 1.5, tt.arrow_size)
            .position(position)
            .corner_radius(tt.corner_radius);
        style = style.callout(config);
    } else {
        style = style.corner_radius(tt.corner_radius);
    }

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

/// Computes position for an anchored overlay with optional flip.
///
/// Returns `(x, y, resolved_alignment)` — the resolved alignment reflects
/// whether a flip occurred due to viewport clipping.
fn compute_anchored_position(
    anchor: &Rect,
    content_size: (f32, f32),
    alignment: Alignment,
    offset: f32,
    flip: bool,
    viewport: (f32, f32),
) -> (f32, f32, Alignment) {
    let (content_width, content_height) = content_size;
    let (viewport_width, viewport_height) = viewport;

    let mut resolved = alignment;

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
                resolved = opposite;
            }
        }
    }

    // Clamp to viewport
    x = x.max(0.0).min(viewport_width - content_width);
    y = y.max(0.0).min(viewport_height - content_height);

    (x, y, resolved)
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
        let (x, y, resolved) = compute_anchored_position(
            &anchor,
            (120.0, 60.0), // content size
            Alignment::BottomStart,
            4.0,   // offset
            false, // no flip
            (800.0, 600.0),
        );
        assert_eq!(x, 100.0); // Same x as anchor
        assert_eq!(y, 84.0); // anchor.y + anchor.height + offset
        assert_eq!(resolved, Alignment::BottomStart);
    }

    #[test]
    fn flip_when_clipping() {
        let anchor = Rect {
            x: 100.0,
            y: 10.0, // Very close to top
            width: 80.0,
            height: 30.0,
        };
        let (_, y, resolved) = compute_anchored_position(
            &anchor,
            (60.0, 50.0),
            Alignment::Top, // Would clip at top
            4.0,
            true, // Enable flip
            (800.0, 600.0),
        );
        // Should flip to Bottom since Top would clip
        assert!(y >= anchor.y + anchor.height); // Should be below anchor
        assert_eq!(resolved, Alignment::Bottom);
    }

    #[test]
    fn no_flip_preserves_alignment() {
        let anchor = Rect {
            x: 200.0,
            y: 200.0,
            width: 80.0,
            height: 30.0,
        };
        let (_, _, resolved) = compute_anchored_position(
            &anchor,
            (60.0, 40.0),
            Alignment::Top,
            4.0,
            true,
            (800.0, 600.0),
        );
        assert_eq!(resolved, Alignment::Top); // No flip needed
    }

    #[test]
    fn callout_edge_mapping() {
        assert_eq!(Alignment::Top.callout_edge(), Edge::Bottom);
        assert_eq!(Alignment::TopStart.callout_edge(), Edge::Bottom);
        assert_eq!(Alignment::TopEnd.callout_edge(), Edge::Bottom);
        assert_eq!(Alignment::Bottom.callout_edge(), Edge::Top);
        assert_eq!(Alignment::BottomStart.callout_edge(), Edge::Top);
        assert_eq!(Alignment::Start.callout_edge(), Edge::Right);
        assert_eq!(Alignment::End.callout_edge(), Edge::Left);
    }

    #[test]
    fn arrow_position_tracks_anchor_center() {
        // Tooltip wider than anchor — arrow should point at anchor center
        let anchor = Rect {
            x: 300.0,
            y: 200.0,
            width: 40.0,
            height: 20.0,
        };
        let tooltip_width = 120.0;
        let (x, _, resolved) = compute_anchored_position(
            &anchor,
            (tooltip_width, 30.0),
            Alignment::Top,
            4.0,
            false,
            (800.0, 600.0),
        );
        assert_eq!(resolved, Alignment::Top);
        // Compute arrow position the same way resolve_tooltip does
        let anchor_cx = anchor.x + anchor.width / 2.0; // 320.0
        let arrow_pos = ((anchor_cx - x) / tooltip_width).clamp(0.1, 0.9);
        assert!((arrow_pos - 0.5).abs() < 0.01, "arrow should be centered: {arrow_pos}");
    }

    #[test]
    fn arrow_position_shifts_when_anchor_stretched() {
        // Simulates the bug: trigger view stretched to 300px by flex parent,
        // but visible content is only ~60px at the left edge
        let stretched_anchor = Rect {
            x: 50.0,
            y: 200.0,
            width: 300.0, // stretched by parent
            height: 20.0,
        };
        let tooltip_width = 80.0;
        let (x, _, _) = compute_anchored_position(
            &stretched_anchor,
            (tooltip_width, 30.0),
            Alignment::Top,
            4.0,
            false,
            (800.0, 600.0),
        );
        // Anchor center is at 200.0 — the old hardcoded arrow at 0.5 would
        // point there too, but only because it's the tooltip's center.
        // With a non-stretched anchor (width: 60px, x: 50), the center
        // would be at 80.0 — the arrow should track that instead.
        let narrow_anchor = Rect {
            x: 50.0,
            y: 200.0,
            width: 60.0, // actual visible content width
            height: 20.0,
        };
        let (x2, _, _) = compute_anchored_position(
            &narrow_anchor,
            (tooltip_width, 30.0),
            Alignment::Top,
            4.0,
            false,
            (800.0, 600.0),
        );
        let anchor_cx = narrow_anchor.x + narrow_anchor.width / 2.0; // 80.0
        let arrow_pos = ((anchor_cx - x2) / tooltip_width).clamp(0.1, 0.9);
        // Arrow should be at center since tooltip is centered over narrow anchor
        assert!((arrow_pos - 0.5).abs() < 0.01, "narrow anchor arrow: {arrow_pos}");

        // For the stretched anchor, the tooltip centers over a much wider area,
        // but the arrow position is still computed to point at anchor center
        let stretched_cx = stretched_anchor.x + stretched_anchor.width / 2.0; // 200.0
        let arrow_pos_stretched = ((stretched_cx - x) / tooltip_width).clamp(0.1, 0.9);
        assert!((arrow_pos_stretched - 0.5).abs() < 0.01, "stretched anchor arrow: {arrow_pos_stretched}");
    }

    #[test]
    fn arrow_position_clamped_near_viewport_edge() {
        // Anchor near left viewport edge — tooltip clamped, arrow should slide
        let anchor = Rect {
            x: 10.0,
            y: 200.0,
            width: 40.0,
            height: 20.0,
        };
        let tooltip_width = 120.0;
        let (x, _, _) = compute_anchored_position(
            &anchor,
            (tooltip_width, 30.0),
            Alignment::Top,
            4.0,
            false,
            (800.0, 600.0),
        );
        // Tooltip would be at x = 10 + 20 - 60 = -30, clamped to 0
        assert_eq!(x, 0.0);
        let anchor_cx = anchor.x + anchor.width / 2.0; // 30.0
        let arrow_pos = ((anchor_cx - x) / tooltip_width).clamp(0.1, 0.9);
        // Arrow at 30/120 = 0.25 — shifted left to track anchor
        assert!((arrow_pos - 0.25).abs() < 0.01, "clamped arrow: {arrow_pos}");
    }

    // ======================================================================
    // handle_escape — full engine→resolver path
    // ======================================================================
    mod escape {
        use super::*;
        use lumina::{InteractionContext, Key, KeyEvent, Modifiers, Signal};
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::{Arc, Mutex};

        struct MockMeasurer;
        impl TextMeasurer for MockMeasurer {
            fn measure_text(
                &mut self,
                text: &str,
                font_size: f32,
                _line_height: f32,
                _max_width: Option<f32>,
                _font_weight: Option<u16>,
                _font_family: Option<&str>,
            ) -> (f32, f32) {
                (text.chars().count() as f32 * font_size * 0.5, font_size)
            }
        }

        fn modal_reg(
            visible: &Signal<bool>,
            dismiss_on_escape: bool,
            on_dismiss: Option<Arc<dyn Fn(UserDismissReason)>>,
        ) -> OverlayRegistration {
            OverlayRegistration::Modal(ModalRegistration {
                visible: visible.clone(),
                content: Arc::new(|| View::new().style(Style::new().width(200.0).height(100.0))),
                backdrop: ModalBackdrop::None,
                dismiss_on_outside: true,
                dismiss_on_escape,
                trap_focus: true,
                on_dismiss,
            })
        }

        /// Build a main tree containing one keyed modal trigger, resolve overlays.
        fn tree_with_modal(visible: &Signal<bool>, reg: OverlayRegistration) -> ViewTree {
            let root = View::new()
                .style(Style::new().width(400.0).height(300.0))
                .child(View::new().key("modal").user_data(reg));
            let mut tree = ViewTree::new(root).expect("tree");
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            let mut measurer = MockMeasurer;
            tree.compute_layout_with_text(400.0, 300.0, &mut measurer)
                .expect("layout");
            let _ = visible;
            tree
        }

        #[test]
        fn modal_dismissed_by_escape_through_engine() {
            let visible = Signal::new(true);
            let reason: Arc<Mutex<Option<UserDismissReason>>> = Arc::new(Mutex::new(None));
            let on_dismiss: Arc<dyn Fn(UserDismissReason)> = Arc::new({
                let reason = reason.clone();
                move |r| *reason.lock().unwrap() = Some(r)
            });

            let mut tree = tree_with_modal(&visible, modal_reg(&visible, true, Some(on_dismiss)));
            assert_eq!(tree.overlay_count(), 1, "modal resolved into an overlay layer");

            let mut state = InteractionContext::new();
            let consumed =
                tree.handle_key_event(&mut state, KeyEvent::down(Key::Escape, Modifiers::default()));

            assert!(consumed, "Escape is consumed by the modal");
            assert!(!visible.get(), "visible signal set to false");
            assert_eq!(
                *reason.lock().unwrap(),
                Some(UserDismissReason::PressedEscape),
                "on_dismiss fired with PressedEscape"
            );
            assert_eq!(tree.overlay_count(), 0, "overlay removed immediately");
        }

        #[test]
        fn modal_with_dismiss_on_escape_false_is_not_removed() {
            let visible = Signal::new(true);
            let mut tree = tree_with_modal(&visible, modal_reg(&visible, false, None));
            assert_eq!(tree.overlay_count(), 1);

            let mut state = InteractionContext::new();
            let consumed =
                tree.handle_key_event(&mut state, KeyEvent::down(Key::Escape, Modifiers::default()));

            // The resolver declines (dismiss_on_escape == false). The modal blocks
            // pointer, so the engine swallows Escape rather than letting it leak,
            // but the overlay stays open.
            assert!(consumed, "a blocking modal swallows Escape even when it declines");
            assert!(visible.get(), "modal stays visible");
            assert_eq!(tree.overlay_count(), 1, "overlay remains");
        }

        #[test]
        fn on_dismiss_not_fired_when_escape_declined() {
            let visible = Signal::new(true);
            let fired = Arc::new(AtomicBool::new(false));
            let on_dismiss: Arc<dyn Fn(UserDismissReason)> = Arc::new({
                let fired = fired.clone();
                move |_| fired.store(true, Ordering::SeqCst)
            });

            let mut tree = tree_with_modal(&visible, modal_reg(&visible, false, Some(on_dismiss)));
            let mut state = InteractionContext::new();
            tree.handle_key_event(&mut state, KeyEvent::down(Key::Escape, Modifiers::default()));

            assert!(!fired.load(Ordering::SeqCst), "on_dismiss only fires on actual dismissal");
        }

        #[test]
        fn handle_escape_declines_unknown_key() {
            // A key with no matching registration must leave everything untouched.
            let visible = Signal::new(true);
            let tree = tree_with_modal(&visible, modal_reg(&visible, true, None));

            let resolver = StandardResolver::new();
            assert!(!resolver.handle_escape(&tree, "no-such-overlay"));
            assert!(visible.get(), "unrelated registration is not touched");
        }
    }
}
