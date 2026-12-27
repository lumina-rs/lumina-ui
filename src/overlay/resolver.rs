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

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;
use web_time::Instant;

use lumina::a11y::Role;
use lumina::layout::{
    Backdrop, InteractiveDismiss, OverlayFocus, OverlayLayer, OverlayResolver, RenderTransform,
    ResolvedOverlay, ScreenTransition, ScreenTransitionResolution, TextMeasurer,
};
use lumina::{
    AlignItems, CalloutConfig, Color, Direction, Edge, Effect, EventResult, PanAxis, PanGesture,
    PanPhase, Radius, Rect, ResolvedDirection, Space, Style, Transition, View, ViewId,
    ViewTransition, ViewTree,
};

#[cfg(feature = "toast")]
use super::registration::ToastStackRegistration;
use super::registration::{
    ContextMenuRegistration, DropdownRegistration, FloatingRegistration, OverlayRegistration,
    PopoverRegistration, PresentationRegistration, TooltipContent, TooltipRegistration,
    UserDismissReason,
};
use super::types::{Alignment, Detent, ModalBackdrop, PopoverSurface, Presentation};
use crate::nav::NavTransitionRegistration;
use crate::theme::{StyledText, Theme, ThemeContext, seed_theme_defaults};

/// State tracked per tooltip for hover delay handling.
#[derive(Debug, Clone, Default)]
struct TooltipState {
    /// When hover started (for delay tracking).
    hover_start: Option<Instant>,
    /// Whether tooltip is currently showing.
    is_showing: bool,
    /// When the cursor left the trigger (for interactive tooltip grace period).
    leave_time: Option<Instant>,
}

/// Reactive cache record for a live presentation overlay (modal / sheet /
/// drawer / fullscreen).
///
/// The [`Effect`] subscribes to every [`Signal`](lumina::Signal) read inside
/// `reg.content` on the build pass and flips `dirty` on the next signal change
/// without re-running the closure eagerly. While `dirty` stays false and the
/// non-signal inputs (viewport, theme, tokens, motion preference, font
/// generation, registration identity) match, `StandardResolver::resolve_entries`
/// returns [`ResolvedOverlay::Keep`] so the existing laid-out overlay `ViewTree`
/// and its scene cache stay in place across frames.
struct CachedPresentation {
    _effect: Effect,
    dirty: Rc<Cell<bool>>,
    viewport_bits: (u32, u32),
    design_tokens: lumina::DesignTokens,
    direction: ResolvedDirection,
    reduces_motion: bool,
    font_generation: u64,
    content: Rc<dyn Fn() -> View>,
    theme: Rc<dyn Theme>,
    presentation: Presentation,
    backdrop: ModalBackdrop,
    trap_focus: bool,
}

/// Cached state for an open popover overlay.
///
/// Mirrors [`CachedPresentation`]: keeps the live popover's [`OverlayLayer`]
/// intact (`ResolvedOverlay::Keep`) on unchanged frames while an `Effect`
/// tracks every reactive signal read during content construction and marks the
/// entry dirty on change. Anchor coordinates are included so scrolling or
/// moving the trigger re-anchors immediately.
struct CachedPopover {
    _effect: Effect,
    dirty: Rc<Cell<bool>>,
    viewport_bits: (u32, u32),
    anchor_bits: [u32; 4],
    design_tokens: lumina::DesignTokens,
    direction: ResolvedDirection,
    reduces_motion: bool,
    font_generation: u64,
    content: Rc<dyn Fn() -> View>,
    theme: Rc<dyn Theme>,
    placement: Alignment,
    offset_bits: u32,
    flip: bool,
    trap_focus: bool,
    blocks_pointer: bool,
    match_anchor_width: bool,
    surface: PopoverSurface,
    control_size: crate::theme::ControlSize,
}

/// Grace period for interactive tooltips — how long the tooltip stays
/// after the cursor leaves the trigger before hiding (allows cursor to
/// move onto the tooltip itself).
const INTERACTIVE_GRACE_MS: u64 = 300;

/// Derives a critically-damped overlay spring from the ambient theme's
/// [`MotionProfile`](crate::theme::MotionProfile), scaled by `factor` so
/// larger surfaces travel slightly longer than compact popovers while every
/// theme keeps its own tempo.
fn overlay_spring(factor: f32) -> Transition {
    let base = crate::theme::ThemeContext::current_theme()
        .motion_profile()
        .transition()
        .duration();
    Transition::spring(base.mul_f32(factor), 0.0)
}

/// The spring sheets, drawers and fullscreen presentations slide in on.
fn surface_spring() -> Transition {
    overlay_spring(1.4)
}

/// The spring modals, popovers and dropdowns enter on.
fn panel_spring() -> Transition {
    overlay_spring(1.0)
}

/// The spring tooltips fade in on.
fn tooltip_spring() -> Transition {
    overlay_spring(1.2)
}

/// Z-band for the toast stack: above presentations (which sit at the default
/// `0` — a toast must be visible over a modal), below devtools panels (1000).
#[cfg(feature = "toast")]
const TOAST_STACK_Z: i32 = 100;

/// Cached view IDs carrying overlay or screen-transition registrations for a
/// specific main-tree generation `(root_id, rebuild_counter)`.
///
/// Invalidates whenever the tree structure changes (`set_root`, `patch_subtree`,
/// or `set_design_tokens`, which bump `rebuild_counter`) or when the resolver
/// is invoked against a different `ViewTree` (`root_id` differs). Anchor bounds
/// are never cached here — they are read lazily via `ViewTree::get_bounds` only
/// for registrations that actually open, so scroll offsets and layout shifts
/// always place overlays accurately.
struct RegistrationCache {
    stamp: (ViewId, u64),
    overlay_views: Vec<ViewId>,
    nav_transition_views: Vec<ViewId>,
}

/// Which tree owns the currently hovered view for tooltip tracking.
#[derive(Debug, Clone, PartialEq, Eq)]
enum HoverTarget {
    /// Hover landed in the main view tree (not occluded by any overlay).
    Main(ViewId),
    /// Hover landed inside the named overlay layer.
    Overlay {
        overlay_key: String,
        view_id: ViewId,
    },
    /// Unscoped hover set through the legacy `0.3.x` [`StandardResolver::set_hovered`].
    Legacy(ViewId),
}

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
    /// Currently hovered view and its owning tree (for tooltip delay tracking).
    hovered_target: RefCell<Option<HoverTarget>>,
    /// Last-active time per delay group (for armed-hover behavior).
    delay_group_states: RefCell<HashMap<String, Instant>>,
    /// Id of the screen transition currently installed in the tree, if any.
    /// Lets `resolve_screen_transition` begin each transition exactly once,
    /// `Keep` it while running, and replace it on interruption (a new id).
    last_screen_transition: Cell<Option<u64>>,
    /// Presentation keys whose swipe-to-dismiss release has been handed to the
    /// engine but whose dismiss/reopen decision hasn't been observed yet. The
    /// engine decides in `update_overlay_animations` (decisive fling, else
    /// position); the next resolve reads the overlay's `is_closing` to learn
    /// which way it went. Scoped to released swipes so an overlay re-shown
    /// mid-exit is never mistaken for a swipe dismissal.
    pending_swipe_decisions: RefCell<HashSet<String>>,
    /// The rest progress each in-flight swipe started from, captured once when
    /// its drag begins and held until the drag ends. `0.0` opening from a
    /// closed drawer (no prior overlay), `~1.0` dismissing an open one, or
    /// wherever a mid-animation grab caught it. Translation maps to progress
    /// relative to this base, so the same signal drives entry from the closed
    /// side and exit from the open side without the surface ever jumping.
    swipe_drag_base: RefCell<HashMap<String, f32>>,
    /// The design tokens of the tree being resolved, captured at the start
    /// of each pass so every overlay tree measures its text against them.
    design_tokens: Cell<lumina::DesignTokens>,
    /// Cached registration view IDs for the most recent main-tree generation.
    registration_cache: RefCell<Option<RegistrationCache>>,
    /// Reactive cache of live presentation overlays, keyed by overlay key.
    presentation_cache: RefCell<HashMap<String, CachedPresentation>>,
    /// Reactive cache of live popover overlays, keyed by overlay key.
    popover_cache: RefCell<HashMap<String, CachedPopover>>,
}

/// Builds an overlay's content inside a key scope named after the overlay.
///
/// Generated keys inside the content (`modal-0::dropdown-0`) then never
/// alias a view in the main tree or in another overlay. Hover, press, and
/// focus state are looked up by key string in the one `InteractionContext`
/// every tree shares, so an unscoped `dropdown-0` in a modal would light up
/// the main tree's `dropdown-0` under the pointer.
fn build_in_scope<T>(overlay_key: &str, build: impl FnOnce() -> T) -> T {
    let _scope = crate::widgets::enter_component_scope(Cow::Owned(overlay_key.to_owned()));
    build()
}

impl StandardResolver {
    /// Creates a new standard resolver.
    pub fn new() -> Self {
        Self {
            tooltip_states: RefCell::new(HashMap::new()),
            hovered_target: RefCell::new(None),
            delay_group_states: RefCell::new(HashMap::new()),
            last_screen_transition: Cell::new(None),
            pending_swipe_decisions: RefCell::new(HashSet::new()),
            swipe_drag_base: RefCell::new(HashMap::new()),
            design_tokens: Cell::new(lumina::DesignTokens::default()),
            registration_cache: RefCell::new(None),
            presentation_cache: RefCell::new(HashMap::new()),
            popover_cache: RefCell::new(HashMap::new()),
        }
    }

    /// Ensures `registration_cache` matches `tree`'s current `(root_id, rebuild_counter)`.
    ///
    /// Returns `true` when the cache was rebuilt (tree structure or identity changed),
    /// and `false` on a cache hit.
    fn ensure_registration_cache(&self, tree: &ViewTree) -> bool {
        let stamp = (tree.root().id(), tree.rebuild_counter());
        if self
            .registration_cache
            .borrow()
            .as_ref()
            .is_some_and(|cache| cache.stamp == stamp)
        {
            return false;
        }
        let overlay_views = tree
            .query_user_data_views::<OverlayRegistration>()
            .filter_map(|(id, key, _)| key.map(|_| id))
            .collect();
        let nav_transition_views = tree
            .query_user_data_views::<NavTransitionRegistration>()
            .map(|(id, _, _)| id)
            .collect();
        *self.registration_cache.borrow_mut() = Some(RegistrationCache {
            stamp,
            overlay_views,
            nav_transition_views,
        });
        true
    }

    /// A tree for overlay content whose text resolves against the tokens of
    /// the tree the overlay sits over, so the resolver sizes and places the
    /// overlay from the same metrics it will render with. Its root is seeded
    /// with the theme's text colour and font family, as the app's is, and its
    /// unanchored auto-keys are scoped under `overlay:<overlay_key>` so unkeyed
    /// views inside overlays cannot alias the main tree or sibling overlays in
    /// the shared `InteractionContext`.
    fn overlay_tree(&self, overlay_key: &str, content: View) -> Option<ViewTree> {
        let theme = ThemeContext::current_theme();
        let is_rtl = crate::current_direction().is_rtl();
        let content = if crate::component::is_registered(&content) {
            // Seed theme defaults and RTL direction on a non-component ancestor
            // so `patch_subtree` on a bare `component(...)` overlay root does
            // not strip inherited typography or direction.
            let mut style = Style::new()
                .column()
                .text_color(theme.colors().text)
                .font_family(theme.font_family());
            if let Some(features) = theme.font_features() {
                style = style.font_features(features);
            }
            if is_rtl {
                style = style.direction(Direction::Rtl);
            }
            View::new().style(style).child(content)
        } else {
            let mut content = seed_theme_defaults(content, &*theme);
            if is_rtl {
                content = content.with_style(|s| {
                    if s.direction.is_none() {
                        s.direction(Direction::Rtl)
                    } else {
                        s
                    }
                });
            }
            content
        };
        let mut tree = ViewTree::new_in_scope(content, format!("overlay:{overlay_key}")).ok()?;
        tree.set_design_tokens(self.design_tokens.get());
        Some(tree)
    }

    /// A tree for a full-viewport screen transition snapshot.
    ///
    /// Unlike floating overlays, a screen stretches any `Auto` viewport axes
    /// and sits on a theme-background backing page so screens that rely on the
    /// window clear colour (transparent root) still composite as opaque pages
    /// that cleanly occlude the outgoing screen as they slide over it.
    fn screen_tree(&self, content: View, scale_factor: f32) -> Option<ViewTree> {
        let theme = ThemeContext::current_theme();
        let colors = theme.colors();
        let filled = content.with_style(|mut s| {
            if matches!(s.width, lumina::Dimension::Auto) {
                s.width = lumina::Dimension::Percent(100.0);
            }
            if matches!(s.height, lumina::Dimension::Auto) {
                s.height = lumina::Dimension::Percent(100.0);
            }
            s
        });
        let mut page_style = Style::new()
            .column()
            .width_percent(100.0)
            .height_percent(100.0)
            .background(colors.background)
            .text_color(colors.text)
            .font_family(theme.font_family());
        if crate::current_direction().is_rtl() {
            page_style = page_style.direction(Direction::Rtl);
        }
        let page = View::new().style(page_style).child(filled);
        let mut tree = ViewTree::new(page).ok()?;
        tree.set_design_tokens(self.design_tokens.get());
        tree.set_scale_factor(scale_factor);
        Some(tree)
    }

    /// Sets the currently hovered view ID for tooltip tracking.
    ///
    /// Prefer [`set_hovered_target`](Self::set_hovered_target) (which
    /// [`ViewTree`] calls automatically during pointer dispatch and overlay
    /// layout) so hits inside overlays are scoped to their owning layer.
    pub fn set_hovered(&self, view_id: Option<ViewId>) {
        *self.hovered_target.borrow_mut() = view_id.map(HoverTarget::Legacy);
    }

    /// Sets the currently hovered view scoped to its owning overlay (`None`
    /// for the main tree).
    pub fn set_hovered_target(&self, overlay_key: Option<&str>, view_id: Option<ViewId>) {
        let mut slot = self.hovered_target.borrow_mut();
        match (overlay_key, view_id) {
            (None, Some(id)) => *slot = Some(HoverTarget::Main(id)),
            (Some(key), Some(id)) => {
                if let Some(HoverTarget::Overlay {
                    overlay_key: existing_key,
                    view_id: existing_id,
                }) = slot.as_mut()
                    && existing_key == key
                {
                    *existing_id = id;
                } else {
                    *slot = Some(HoverTarget::Overlay {
                        overlay_key: key.to_owned(),
                        view_id: id,
                    });
                }
            }
            (_, None) => *slot = None,
        }
    }

    /// Returns whether the pointer is currently inside the named overlay layer.
    fn is_overlay_hovered(&self, overlay_key: &str) -> bool {
        matches!(
            self.hovered_target.borrow().as_ref(),
            Some(HoverTarget::Overlay {
                overlay_key: hovered_key,
                ..
            }) if hovered_key == overlay_key
        )
    }

    /// Builds the ancestor chain of the hovered view inside `target_tree` when
    /// the current hover target belongs to `overlay_key` (`None` = main tree).
    fn hovered_ancestors_in(
        &self,
        target_tree: &ViewTree,
        overlay_key: Option<&str>,
    ) -> Vec<ViewId> {
        let hovered = match self.hovered_target.borrow().as_ref() {
            Some(HoverTarget::Main(id)) if overlay_key.is_none() => Some(*id),
            Some(HoverTarget::Overlay {
                overlay_key: hovered_key,
                view_id,
            }) if overlay_key == Some(hovered_key.as_str()) => Some(*view_id),
            Some(HoverTarget::Legacy(id)) => target_tree.view_at(*id).map(|_| *id),
            _ => None,
        };
        let mut chain = Vec::new();
        if let Some(mut current) = hovered {
            chain.push(current);
            while let Some(parent) = target_tree.find_parent(current) {
                chain.push(parent);
                current = parent;
            }
        }
        chain
    }

    /// Returns the innermost view in `hovered_ancestors` carrying a keyed
    /// [`OverlayRegistration::Tooltip`].
    ///
    /// `hovered_ancestors` is ordered innermost-to-outermost, so picking the
    /// first match ensures at most one tooltip activates for a pointer
    /// position when tooltipped views are nested.
    fn nearest_tooltip_anchor(tree: &ViewTree, hovered_ancestors: &[ViewId]) -> Option<ViewId> {
        hovered_ancestors.iter().copied().find(|&id| {
            tree.view_at(id).is_some_and(|view| {
                view.get_key().is_some()
                    && matches!(
                        view.get_user_data::<OverlayRegistration>(),
                        Some(OverlayRegistration::Tooltip(_))
                    )
            })
        })
    }

    /// Observes a previously released swipe gesture on `key` and returns `true`
    /// if the engine decided to dismiss it (finalizing the dismiss in place).
    fn check_pending_swipe_dismiss(
        &self,
        tree: &ViewTree,
        key: &str,
        reg: &PresentationRegistration,
    ) -> bool {
        if self.pending_swipe_decisions.borrow().contains(key) {
            match tree.overlay(key) {
                Some(layer) if layer.is_closing => {
                    self.pending_swipe_decisions.borrow_mut().remove(key);
                    self.finalize_swipe_dismiss(reg);
                    return true;
                }
                Some(layer) if layer.interactive_dismiss.is_none() => {
                    // The engine consumed the release and chose reopen.
                    self.pending_swipe_decisions.borrow_mut().remove(key);
                }
                Some(_) => {} // release not yet ticked — keep waiting
                None => {
                    // Removed before we observed (an instant exit under
                    // reduced motion settles within a frame): dismissed.
                    self.pending_swipe_decisions.borrow_mut().remove(key);
                    self.finalize_swipe_dismiss(reg);
                    return true;
                }
            }
        }
        false
    }

    /// Resolves a presentation registration into a [`ResolvedOverlay`], keeping
    /// the live overlay tree in place when neither its tracked signals nor its
    /// layout/theme/registration inputs changed since the last build.
    fn resolve_presentation_entry(
        &self,
        tree: &ViewTree,
        key: &str,
        reg: &PresentationRegistration,
        measurer: &mut &mut dyn TextMeasurer,
        viewport: (f32, f32),
    ) -> Option<ResolvedOverlay> {
        if !reg.visible.get() {
            self.presentation_cache.borrow_mut().remove(key);
            self.pending_swipe_decisions.borrow_mut().remove(key);
            self.swipe_drag_base.borrow_mut().remove(key);
            return None;
        }
        if self.check_pending_swipe_dismiss(tree, key, reg) {
            self.presentation_cache.borrow_mut().remove(key);
            return None;
        }

        let swipe_axis = if reg.dismiss_on_swipe {
            swipe_dismiss_axis(&reg.presentation)
        } else {
            None
        };
        let swipe_active = swipe_axis.is_some()
            && (reg.drag.get_untracked().is_some()
                || reg.drag_release.get_untracked().is_some()
                || self.pending_swipe_decisions.borrow().contains(key));

        let viewport_bits = (viewport.0.to_bits(), viewport.1.to_bits());
        let design_tokens = self.design_tokens.get();
        let direction = crate::current_direction();
        let reduces_motion = crate::preferences::reduces_motion();
        let font_generation = measurer.font_generation();

        let _theme_scope = reg
            .theme_scope
            .as_ref()
            .map(|t| crate::theme::enter_theme_scope(Rc::clone(t)));
        let current_theme = ThemeContext::current_theme();

        if !swipe_active && tree.overlay(key).is_some_and(|o| !o.is_closing) {
            let cache_hit = self.presentation_cache.borrow().get(key).is_some_and(|c| {
                !c.dirty.get()
                    && c.viewport_bits == viewport_bits
                    && c.design_tokens == design_tokens
                    && c.direction == direction
                    && c.reduces_motion == reduces_motion
                    && c.font_generation == font_generation
                    && Rc::ptr_eq(&c.content, &reg.content)
                    && Rc::ptr_eq(&c.theme, &current_theme)
                    && c.presentation == reg.presentation
                    && c.backdrop == reg.backdrop
                    && c.trap_focus == reg.trap_focus
            });
            if cache_hit {
                return Some(ResolvedOverlay::Keep(key.to_string()));
            }
        }

        // Drop any prior subscription before building the fresh content tree.
        self.presentation_cache.borrow_mut().remove(key);

        let built: Rc<RefCell<Option<View>>> = Rc::new(RefCell::new(None));
        let dirty = Rc::new(Cell::new(false));
        let initial = Cell::new(true);
        let effect = {
            let built = Rc::clone(&built);
            let dirty = Rc::clone(&dirty);
            let reg_content = Rc::clone(&reg.content);
            let key_owned = key.to_string();
            let theme_scope = reg.theme_scope.clone();
            Effect::new(move || {
                if initial.replace(false) {
                    let _ts = theme_scope
                        .as_ref()
                        .map(|t| crate::theme::enter_theme_scope(Rc::clone(t)));
                    let view = imply_role(
                        build_in_scope(&key_owned, || {
                            crate::theme::with_control_size(
                                crate::theme::ControlSize::Regular,
                                || (reg_content)(),
                            )
                        }),
                        Role::Dialog,
                    );
                    *built.borrow_mut() = Some(view);
                } else if !dirty.replace(true) {
                    crate::component::request_redraw();
                }
            })
        };
        let content = built.borrow_mut().take()?;

        let layer = self.resolve_presentation_with_content(
            tree, key, reg, content, swipe_axis, measurer, viewport,
        )?;
        self.presentation_cache.borrow_mut().insert(
            key.to_string(),
            CachedPresentation {
                _effect: effect,
                dirty,
                viewport_bits,
                design_tokens,
                direction,
                reduces_motion,
                font_generation,
                content: Rc::clone(&reg.content),
                theme: current_theme,
                presentation: reg.presentation.clone(),
                backdrop: reg.backdrop,
                trap_focus: reg.trap_focus,
            },
        );
        Some(ResolvedOverlay::replace(layer))
    }

    /// Resolves a presentation registration (modal / sheet / drawer /
    /// fullscreen) into a single overlay layer.
    ///
    /// Each style picks its own content layout box, screen anchor, and entry
    /// transition; backdrop, pointer-blocking, and focus-trapping are shared.
    fn resolve_presentation(
        &self,
        tree: &ViewTree,
        key: &str,
        reg: &PresentationRegistration,
        measurer: &mut &mut dyn TextMeasurer,
        viewport: (f32, f32),
    ) -> Option<OverlayLayer> {
        if !reg.visible.get() {
            self.pending_swipe_decisions.borrow_mut().remove(key);
            self.swipe_drag_base.borrow_mut().remove(key);
            return None;
        }
        if self.check_pending_swipe_dismiss(tree, key, reg) {
            return None;
        }

        let swipe_axis = if reg.dismiss_on_swipe {
            swipe_dismiss_axis(&reg.presentation)
        } else {
            None
        };
        let _theme_scope = reg
            .theme_scope
            .as_ref()
            .map(|t| crate::theme::enter_theme_scope(Rc::clone(t)));
        let content = imply_role(
            build_in_scope(key, || {
                crate::theme::with_control_size(crate::theme::ControlSize::Regular, || {
                    (reg.content)()
                })
            }),
            Role::Dialog,
        );
        self.resolve_presentation_with_content(
            tree, key, reg, content, swipe_axis, measurer, viewport,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_presentation_with_content(
        &self,
        tree: &ViewTree,
        key: &str,
        reg: &PresentationRegistration,
        content: View,
        swipe_axis: Option<(PanAxis, f32)>,
        measurer: &mut &mut dyn TextMeasurer,
        viewport: (f32, f32),
    ) -> Option<OverlayLayer> {
        let (vw, vh) = viewport;

        // Per-style: build the content tree at its layout box, then compute the
        // screen offset and the slide/fade the layer animates in with, and the
        // spring it rides.
        let (mut overlay_tree, offset_x, offset_y, entry, spring, layout_box) = match &reg
            .presentation
        {
            Presentation::Modal {
                max_width,
                max_height,
            } => {
                // Lay out within the optional caps, measure, then center.
                let avail_w = max_width.map(|m| m.min(vw)).unwrap_or(vw);
                let avail_h = max_height.map(|m| m.min(vh)).unwrap_or(vh);
                let mut tree = self.overlay_tree(key, content)?;
                tree.compute_layout_with_text(avail_w, avail_h, measurer)
                    .ok()?;
                let b = tree.cached_bounds()?;
                let ox = ((vw - b.width) / 2.0).max(0.0);
                let oy = ((vh - b.height) / 2.0).max(0.0);
                (
                    tree,
                    ox,
                    oy,
                    ViewTransition::scale_and_fade(0.97),
                    panel_spring(),
                    (avail_w, avail_h),
                )
            }

            Presentation::Sheet {
                detents,
                initial,
                grabber,
            } => {
                let detent = detents
                    .get(*initial)
                    .or_else(|| detents.first())
                    .copied()
                    .unwrap_or(Detent::MEDIUM);
                let sheet_h = detent.resolve(vh);
                let body = if *grabber {
                    sheet_with_grabber(content)
                } else {
                    content
                };
                // The pan wraps the whole surface (grabber included) so a
                // drag starting on the grabber — the primary affordance —
                // arms too.
                let body = match swipe_axis {
                    Some((axis, _)) => attach_dismiss_pan(body, axis, reg),
                    None => body,
                };
                let mut tree = self.overlay_tree(key, body)?;
                tree.compute_layout_with_text(vw, sheet_h, measurer).ok()?;
                // Bottom-anchored; slides up from below its own height.
                (
                    tree,
                    0.0,
                    vh - sheet_h,
                    ViewTransition::offset(0.0, sheet_h),
                    surface_spring(),
                    (vw, sheet_h),
                )
            }

            Presentation::Drawer { edge, size } => {
                let size = *size;
                let (w, h, ox, oy, entry) = match edge.resolve() {
                    Edge::Left => (size, vh, 0.0, 0.0, ViewTransition::offset(-size, 0.0)),
                    Edge::Right => (size, vh, vw - size, 0.0, ViewTransition::offset(size, 0.0)),
                    Edge::Top => (vw, size, 0.0, 0.0, ViewTransition::offset(0.0, -size)),
                    Edge::Bottom => (vw, size, 0.0, vh - size, ViewTransition::offset(0.0, size)),
                };
                let content = match swipe_axis {
                    Some((axis, _)) => attach_dismiss_pan(content, axis, reg),
                    None => content,
                };
                let mut tree = self.overlay_tree(key, content)?;
                tree.compute_layout_with_text(w, h, measurer).ok()?;
                (tree, ox, oy, entry, surface_spring(), (w, h))
            }

            Presentation::Fullscreen => {
                let mut tree = self.overlay_tree(key, content)?;
                tree.compute_layout_with_text(vw, vh, measurer).ok()?;
                (
                    tree,
                    0.0,
                    0.0,
                    ViewTransition::fade(),
                    surface_spring(),
                    (vw, vh),
                )
            }
        };

        overlay_tree.set_transform(RenderTransform::with_offset(offset_x, offset_y));

        // Reduced motion: collapse the entry to an instant appearance AND make the
        // spring snap, so entry and exit are both instant. Dropping only the entry
        // transform is no longer enough now that resolver overlays exit-animate:
        // the engine would still run the spring 1 -> 0 for its full duration with
        // an identity transform, leaving the panel fully visible and then popping
        // out a beat later. An INSTANT spring is at its target on the first
        // tick. Anchor, backdrop, and focus trap are unaffected. (Identity
        // transition: opacity 1, scale 1, zero offset.)
        let (entry, spring) = if crate::preferences::reduces_motion() {
            (ViewTransition::identity(), Transition::INSTANT)
        } else {
            (entry, spring)
        };

        let mut layer = OverlayLayer::new(key, overlay_tree)
            .blocks_pointer(true)
            .focus(container_focus(reg.trap_focus))
            .entry(entry)
            .spring(spring)
            .layout_size(layout_box.0, layout_box.1);

        if let Some(backdrop) = backdrop_to_lumina(reg.backdrop) {
            layer = layer.backdrop(backdrop);
        }

        // A bit of initial velocity gives the modal immediate visual response
        // while fading smoothly from 0.0 opacity (zero frame-1 pop and clean
        // reverse fade to 0.0 on dismiss).
        if matches!(reg.presentation, Presentation::Modal { .. }) {
            layer = layer.initial_velocity(3.0);
        }

        // Map the live swipe signals onto the layer's interactive-dismiss
        // state. The field is set fresh each frame (`set_overlay` deliberately
        // does not migrate it): while dragging it pins the overlay to the
        // finger; a release hands the engine the fling exactly once — the
        // signals clear here, so later frames leave the spring alone while
        // the pending-decision set waits for the engine's verdict.
        if let Some((axis, sign)) = swipe_axis {
            let extent = match axis {
                PanAxis::Horizontal => layout_box.0,
                PanAxis::Vertical => layout_box.1,
            }
            .max(1.0);
            // `-sign * t / extent` is the signed progress the finger has added
            // toward open; a dismiss subtracts from a base of ~1, an edge-open
            // adds to a base of 0. The base makes the two directions one
            // mapping. Release velocity keeps its own (base-independent) sign.
            let progress = |base: f32, t: f32| (base + (-sign * t) / extent).clamp(0.0, 1.0);
            match (reg.drag.get(), reg.drag_release.get()) {
                (drag, Some(velocity)) => {
                    let base = self.take_swipe_base(key, tree);
                    layer.interactive_dismiss = Some(InteractiveDismiss {
                        progress: progress(base, drag.unwrap_or(0.0)),
                        released: Some(-(sign * velocity) / extent),
                    });
                    reg.drag.set(None);
                    reg.drag_release.set(None);
                    self.pending_swipe_decisions
                        .borrow_mut()
                        .insert(key.to_string());
                }
                (Some(translation), None) => {
                    let base = self.swipe_base(key, tree);
                    layer.interactive_dismiss = Some(InteractiveDismiss {
                        progress: progress(base, translation),
                        released: None,
                    });
                }
                (None, None) => {
                    self.swipe_drag_base.borrow_mut().remove(key);
                }
            }
        }

        Some(layer)
    }

    /// Ends a swipe the engine decided as dismiss: the registration stops
    /// declaring (the exit reconciliation finishes the spring) and the app
    /// hears why.
    fn finalize_swipe_dismiss(&self, reg: &PresentationRegistration) {
        reg.visible.set(false);
        if let Some(on_dismiss) = &reg.on_dismiss {
            on_dismiss(UserDismissReason::Swiped);
        }
        tracing::debug!("presentation dismissed by swipe");
    }

    /// The rest progress this swipe started from, captured once on the first
    /// drag frame and held for the gesture. Reads the pre-rebuild overlay's
    /// settled progress: `0.0` when opening from a closed drawer (no overlay
    /// yet), `~1.0` when dismissing an open one, or a mid-animation grab's
    /// actual position — so the surface continues from where it was, never
    /// jumping.
    fn swipe_base(&self, key: &str, tree: &ViewTree) -> f32 {
        *self
            .swipe_drag_base
            .borrow_mut()
            .entry(key.to_string())
            .or_insert_with(|| {
                tree.overlay(key)
                    .map(|o| o.animation_progress)
                    .unwrap_or(0.0)
            })
    }

    /// [`swipe_base`](Self::swipe_base), then clears it — the drag is ending
    /// (its release maps this frame), so the next gesture recaptures fresh.
    fn take_swipe_base(&self, key: &str, tree: &ViewTree) -> f32 {
        let base = self.swipe_base(key, tree);
        self.swipe_drag_base.borrow_mut().remove(key);
        base
    }

    /// Resolves a tooltip registration into an overlay layer.
    // Resolving one tooltip needs its key, registration, anchor geometry and
    // id, the hover ancestry, a text measurer, and the viewport — all distinct
    // inputs with no natural grouping.
    #[allow(clippy::too_many_arguments)]
    fn resolve_tooltip(
        &self,
        key: &str,
        reg: &TooltipRegistration,
        anchor_bounds: impl FnOnce() -> Rect,
        is_anchor_hovered: bool,
        hovered_self: bool,
        measurer: &mut &mut dyn TextMeasurer,
        viewport: (f32, f32),
    ) -> Option<OverlayLayer> {
        // Active when this view is the nearest hovered tooltip anchor, or — for
        // interactive tooltips — while the pointer rests on the tooltip itself.
        let is_hovered = is_anchor_hovered || (reg.interactive && hovered_self);

        // Fast path for unhovered tooltips: avoid allocating a String key,
        // inserting an empty TooltipState, or computing anchor bounds when the
        // tooltip is not active.
        if !is_hovered {
            let mut states = self.tooltip_states.borrow_mut();
            let state = states.get_mut(key)?;
            if state.is_showing && reg.interactive {
                let leave = state.leave_time.get_or_insert_with(Instant::now);
                if leave.elapsed() >= Duration::from_millis(INTERACTIVE_GRACE_MS) {
                    state.hover_start = None;
                    state.is_showing = false;
                    state.leave_time = None;
                    return None;
                }
            } else {
                let was_showing = state.is_showing;
                state.hover_start = None;
                state.is_showing = false;
                state.leave_time = None;
                if was_showing && let Some(ref group) = reg.delay_group {
                    self.delay_group_states
                        .borrow_mut()
                        .insert(group.clone(), Instant::now());
                }
                return None;
            }
            drop(states);
        } else {
            // Check delay group: if another tooltip in the same group was recently showing,
            // skip the delay for this one
            let group_armed = if let Some(ref group) = reg.delay_group {
                self.delay_group_states
                    .borrow()
                    .get(group)
                    .map(|t| t.elapsed() < Duration::from_millis(500))
                    .unwrap_or(false)
            } else {
                false
            };

            let mut states = self.tooltip_states.borrow_mut();
            let state = states.entry(key.to_string()).or_default();

            match (state.hover_start, state.is_showing) {
                // Started hovering — begin delay timer (or skip if group is armed)
                (None, false) => {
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
                (Some(start), false) => {
                    state.leave_time = None;
                    if start.elapsed() < reg.delay {
                        return None;
                    }
                    state.is_showing = true;
                    tracing::debug!(key = %key, delay_ms = reg.delay.as_millis(), "tooltip shown");
                }

                // Hovering with tooltip showing — keep it
                (_, true) => {
                    state.leave_time = None;
                }
            }
            drop(states); // Release borrow before creating ViewTree
        }

        let anchor_bounds = anchor_bounds();

        // Record active time for delay group
        if let Some(ref group) = reg.delay_group {
            self.delay_group_states
                .borrow_mut()
                .insert(group.clone(), Instant::now());
        }

        // Check if this is a text tooltip with an arrow — needs two-pass positioning
        let _theme_scope = reg
            .theme_scope
            .as_ref()
            .map(|t| crate::theme::enter_theme_scope(std::rc::Rc::clone(t)));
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
            let shortcut = reg.shortcut.as_deref().filter(|s| !s.is_empty());
            let measure_view = create_tooltip_text_view(text, shortcut, None);
            let mut measure_tree = self.overlay_tree(key, measure_view)?;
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

            // Position with flip detection (resolve logical Start/End against active direction)
            let physical_placement = reg.placement.resolve_for(crate::current_direction());
            let (x, y, resolved) = compute_anchored_position(
                &anchor_bounds,
                full_size,
                physical_placement,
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
            let content = create_tooltip_text_view(text, shortcut, Some((edge, arrow_pos)));
            let content = if reg.interactive {
                content
            } else if crate::component::is_registered(&content) {
                View::new().style(Style::new().inert()).child(content)
            } else {
                content.with_style(|s| s.inert())
            };
            let mut tree = self.overlay_tree(key, content)?;
            tree.compute_layout_with_text(viewport.0, viewport.1, measurer)
                .ok()?;
            // Layout rounds the pointer's height into the box, so the box
            // is placed by its laid-out size, on the side already chosen.
            // The pointer's axis keeps its length, so `x` above, which the
            // pointer's position was found from, still holds along it.
            let laid_out = tree.cached_bounds()?;
            let (x, y, _) = compute_anchored_position(
                &anchor_bounds,
                (laid_out.width, laid_out.height),
                resolved,
                reg.offset,
                false,
                viewport,
            );
            tree.set_transform(RenderTransform::with_offset(x, y));
            tree
        } else {
            // Single-pass: custom content or no arrow
            let shortcut = reg.shortcut.as_deref().filter(|s| !s.is_empty());
            let content = match &reg.content {
                TooltipContent::Text(s) => create_tooltip_text_view(s, shortcut, None),
                TooltipContent::Custom(f) => imply_role(build_in_scope(key, || f()), Role::Tooltip),
            };
            let content = if reg.interactive {
                content
            } else if crate::component::is_registered(&content) {
                View::new().style(Style::new().inert()).child(content)
            } else {
                content.with_style(|s| s.inert())
            };
            let mut tree = self.overlay_tree(key, content)?;
            tree.compute_layout_with_text(viewport.0, viewport.1, measurer)
                .ok()?;
            let bounds = tree.cached_bounds()?;
            let size = (bounds.width, bounds.height);
            let (x, y, _) = compute_anchored_position(
                &anchor_bounds,
                size,
                reg.placement.resolve_for(crate::current_direction()),
                reg.offset,
                reg.flip,
                viewport,
            );
            tree.set_transform(RenderTransform::with_offset(x, y));
            tree
        };

        // Interactive tooltips hit-test their own content without blocking the
        // rest of the window so the trigger and surrounding controls stay live.
        // Non-interactive tooltips are inert and content-hit-tested so they
        // never steal hover or clicks even when positioned close to the cursor.
        let layer = if reg.interactive {
            OverlayLayer::new(key, overlay_tree)
                .blocks_pointer(false)
                .hit_test_content(true)
                .focus(OverlayFocus::Unreachable)
                .entry(ViewTransition::fade().with_offset(0.0, 4.0))
                .spring(tooltip_spring())
        } else {
            OverlayLayer::new(key, overlay_tree)
                .as_tooltip()
                .hit_test_content(true)
                .spring(tooltip_spring())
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

        let _theme_scope = reg
            .theme_scope
            .as_ref()
            .map(|t| crate::theme::enter_theme_scope(std::rc::Rc::clone(t)));
        let content = build_in_scope(key, || (reg.content)());
        let mut overlay_tree = self.overlay_tree(key, content)?;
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
            reg.placement.resolve_for(crate::current_direction()),
            reg.offset,
            reg.flip,
            viewport,
        );
        overlay_tree.set_transform(RenderTransform::with_offset(x, y));

        Some(
            OverlayLayer::new(key, overlay_tree)
                .as_dropdown()
                .spring(panel_spring()),
        )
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

        let _theme_scope = reg
            .theme_scope
            .as_ref()
            .map(|t| crate::theme::enter_theme_scope(std::rc::Rc::clone(t)));
        let content = build_in_scope(key, || (reg.content)());
        let mut overlay_tree = self.overlay_tree(key, content)?;
        overlay_tree
            .compute_layout_with_text(viewport.0, viewport.1, measurer)
            .ok()?;

        let mut layer = OverlayLayer::new(key, overlay_tree)
            .blocks_pointer(false)
            .focus(OverlayFocus::Unreachable)
            .hit_test_content(reg.hit_test_content)
            .layout_size(viewport.0, viewport.1)
            .z_index(reg.z_index);

        if reg.instant {
            let identity = ViewTransition::identity();
            layer = layer.entry(identity).spring(Transition::INSTANT);
        }

        Some(layer)
    }

    /// Resolves the toast stack registration into a full-viewport,
    /// content-hit-tested layer.
    ///
    /// The layer is declared every frame the attach exists — even with no
    /// active toasts. An empty stack renders nothing and consumes no input,
    /// and keeping the layer alive is what lets `set_overlay`'s replace
    /// branch capture an exit ghost when the last toast dismisses (an
    /// undeclared layer would begin closing before the ghost was frozen).
    /// The layer itself never animates (identity entry, instant spring);
    /// all motion is per-card presence animation inside the tree.
    #[cfg(feature = "toast")]
    fn resolve_toast_stack(
        &self,
        key: &str,
        reg: &ToastStackRegistration,
        measurer: &mut &mut dyn TextMeasurer,
        viewport: (f32, f32),
    ) -> Option<OverlayLayer> {
        let (vw, vh) = viewport;
        let content = crate::widgets::toast_host::build_stack(&reg.host);
        let mut overlay_tree = self.overlay_tree(key, content)?;
        overlay_tree
            .compute_layout_with_text(vw, vh, measurer)
            .ok()?;

        // Identity: opacity 1, scale 1, zero offset — the layer appears
        // as-is at any spring progress.
        let identity = ViewTransition::identity();

        Some(
            OverlayLayer::new(key, overlay_tree)
                .blocks_pointer(false)
                .focus(OverlayFocus::InTabOrder)
                .hit_test_content(true)
                .layout_size(vw, vh)
                .entry(identity)
                .spring(Transition::INSTANT)
                .z_index(TOAST_STACK_Z),
        )
    }

    /// Resolves a dropdown registration into an overlay layer.
    fn resolve_dropdown(
        &self,
        key: &str,
        reg: &DropdownRegistration,
        anchor_bounds: impl FnOnce() -> Rect,
        measurer: &mut &mut dyn TextMeasurer,
        viewport: (f32, f32),
    ) -> Option<OverlayLayer> {
        if !reg.visible.get() {
            return None;
        }
        let anchor_bounds = anchor_bounds();

        let _theme_scope = reg
            .theme_scope
            .as_ref()
            .map(|t| crate::theme::enter_theme_scope(std::rc::Rc::clone(t)));
        let content = build_in_scope(key, || (reg.content)());
        let mut overlay_tree = self.overlay_tree(key, content)?;
        overlay_tree
            .compute_layout_with_text(viewport.0, viewport.1, measurer)
            .ok()?;

        // Position relative to anchor
        let bounds = overlay_tree.cached_bounds()?;
        let dropdown_size = (bounds.width, bounds.height);
        let (x, y, _) = compute_anchored_position(
            &anchor_bounds,
            dropdown_size,
            reg.placement.resolve_for(crate::current_direction()),
            reg.offset,
            reg.flip,
            viewport,
        );
        overlay_tree.set_transform(RenderTransform::with_offset(x, y));

        let mut layer = OverlayLayer::new(key, overlay_tree)
            .as_dropdown()
            .spring(panel_spring());
        if !reg.blocks_pointer {
            layer = layer.blocks_pointer(false).focus(OverlayFocus::Unreachable);
        }
        Some(layer)
    }

    /// Resolves a popover registration into an overlay layer.
    ///
    /// Structurally a dropdown (anchored, flipped, blocking), with two
    /// deltas: the content may be wrapped in the theme's popover panel
    /// (see [`themed_popover_surface`]), and focus trapping follows the
    /// registration instead of being always-on — lightweight popovers
    /// keep document tab order.
    /// Resolves a popover registration, returning [`ResolvedOverlay::Keep`] when
    /// the live popover's anchor, inputs, theme, and reactive dependencies are
    /// unchanged since the last build.
    fn resolve_popover_entry(
        &self,
        tree: &ViewTree,
        key: &str,
        reg: &PopoverRegistration,
        anchor_bounds: impl FnOnce() -> Rect,
        measurer: &mut &mut dyn TextMeasurer,
        viewport: (f32, f32),
    ) -> Option<ResolvedOverlay> {
        if !reg.visible.get() {
            self.popover_cache.borrow_mut().remove(key);
            return None;
        }
        let anchor = anchor_bounds();
        let viewport_bits = (viewport.0.to_bits(), viewport.1.to_bits());
        let anchor_bits = [
            anchor.x.to_bits(),
            anchor.y.to_bits(),
            anchor.width.to_bits(),
            anchor.height.to_bits(),
        ];
        let offset_bits = reg.offset.to_bits();
        let design_tokens = self.design_tokens.get();
        let direction = crate::current_direction();
        let reduces_motion = crate::preferences::reduces_motion();
        let font_generation = measurer.font_generation();

        let _theme_scope = reg
            .theme_scope
            .as_ref()
            .map(|t| crate::theme::enter_theme_scope(Rc::clone(t)));
        let current_theme = ThemeContext::current_theme();

        if tree.overlay(key).is_some_and(|o| !o.is_closing) {
            let cache_hit = self.popover_cache.borrow().get(key).is_some_and(|c| {
                !c.dirty.get()
                    && c.viewport_bits == viewport_bits
                    && c.anchor_bits == anchor_bits
                    && c.design_tokens == design_tokens
                    && c.direction == direction
                    && c.reduces_motion == reduces_motion
                    && c.font_generation == font_generation
                    && Rc::ptr_eq(&c.content, &reg.content)
                    && Rc::ptr_eq(&c.theme, &current_theme)
                    && c.placement == reg.placement
                    && c.offset_bits == offset_bits
                    && c.flip == reg.flip
                    && c.trap_focus == reg.trap_focus
                    && c.blocks_pointer == reg.blocks_pointer
                    && c.match_anchor_width == reg.match_anchor_width
                    && c.surface == reg.surface
                    && c.control_size == reg.control_size
            });
            if cache_hit {
                return Some(ResolvedOverlay::Keep(key.to_string()));
            }
        }

        // Drop any prior subscription before building the fresh content tree.
        self.popover_cache.borrow_mut().remove(key);

        let built: Rc<RefCell<Option<View>>> = Rc::new(RefCell::new(None));
        let dirty = Rc::new(Cell::new(false));
        let initial = Cell::new(true);
        let effect = {
            let built = Rc::clone(&built);
            let dirty = Rc::clone(&dirty);
            let reg_content = Rc::clone(&reg.content);
            let key_owned = key.to_string();
            let theme_scope = reg.theme_scope.clone();
            let control_size = reg.control_size;
            Effect::new(move || {
                if initial.replace(false) {
                    let _ts = theme_scope
                        .as_ref()
                        .map(|t| crate::theme::enter_theme_scope(Rc::clone(t)));
                    let view = build_in_scope(&key_owned, || {
                        crate::theme::with_control_size(control_size, || (reg_content)())
                    });
                    *built.borrow_mut() = Some(view);
                } else if !dirty.replace(true) {
                    crate::component::request_redraw();
                }
            })
        };
        let content = built.borrow_mut().take()?;

        let layer =
            self.resolve_popover_with_content(key, reg, content, anchor, measurer, viewport)?;
        self.popover_cache.borrow_mut().insert(
            key.to_string(),
            CachedPopover {
                _effect: effect,
                dirty,
                viewport_bits,
                anchor_bits,
                design_tokens,
                direction,
                reduces_motion,
                font_generation,
                content: Rc::clone(&reg.content),
                theme: current_theme,
                placement: reg.placement,
                offset_bits,
                flip: reg.flip,
                trap_focus: reg.trap_focus,
                blocks_pointer: reg.blocks_pointer,
                match_anchor_width: reg.match_anchor_width,
                surface: reg.surface,
                control_size: reg.control_size,
            },
        );
        Some(ResolvedOverlay::replace(layer))
    }

    fn resolve_popover(
        &self,
        key: &str,
        reg: &PopoverRegistration,
        anchor_bounds: impl FnOnce() -> Rect,
        measurer: &mut &mut dyn TextMeasurer,
        viewport: (f32, f32),
    ) -> Option<OverlayLayer> {
        if !reg.visible.get() {
            return None;
        }
        let anchor_bounds = anchor_bounds();
        let _theme_scope = reg
            .theme_scope
            .as_ref()
            .map(|t| crate::theme::enter_theme_scope(Rc::clone(t)));
        let content = build_in_scope(key, || {
            crate::theme::with_control_size(reg.control_size, || (reg.content)())
        });
        self.resolve_popover_with_content(key, reg, content, anchor_bounds, measurer, viewport)
    }

    fn resolve_popover_with_content(
        &self,
        key: &str,
        reg: &PopoverRegistration,
        content: View,
        anchor_bounds: Rect,
        measurer: &mut &mut dyn TextMeasurer,
        viewport: (f32, f32),
    ) -> Option<OverlayLayer> {
        let mut content = match reg.surface {
            PopoverSurface::Themed => super::popover_panel(content),
            PopoverSurface::Bare => content,
        };
        if reg.match_anchor_width && anchor_bounds.width > 0.0 {
            let anchor_w = anchor_bounds.width.min((viewport.0 - 16.0).max(0.0));
            if crate::component::is_registered(&content) {
                content = View::new()
                    .style(Style::new().column().width(anchor_w))
                    .child(content);
            } else {
                content = content.with_style(move |s| s.width(anchor_w));
            }
        }

        let mut overlay_tree = self.overlay_tree(key, content)?;
        overlay_tree
            .compute_layout_with_text(viewport.0, viewport.1, measurer)
            .ok()?;

        let bounds = overlay_tree.cached_bounds()?;
        let (x, y, _) = compute_anchored_position(
            &anchor_bounds,
            (bounds.width, bounds.height),
            reg.placement.resolve_for(crate::current_direction()),
            reg.offset,
            reg.flip,
            viewport,
        );
        overlay_tree.set_transform(RenderTransform::with_offset(x, y));

        // Scale + fade from the anchor on the modal's spring: the same
        // personality as a modal's entry, scaled down to panel weight.
        let focus = if !reg.blocks_pointer {
            OverlayFocus::Unreachable
        } else {
            container_focus(reg.trap_focus)
        };
        Some(
            OverlayLayer::new(key, overlay_tree)
                .blocks_pointer(reg.blocks_pointer)
                .focus(focus)
                .entry(ViewTransition::modal(0.96, 0.0))
                .spring(panel_spring())
                .initial_velocity(3.0),
        )
    }

    /// Dismisses the overlay registered under `overlay_key` for `reason`,
    /// returning whether anything was actually dismissed. Backs both
    /// [`handle_backdrop_click`](Self::handle_backdrop_click) and
    /// [`handle_escape`](Self::handle_escape).
    ///
    /// An overlay usually registers on a view in the main `tree`, but one built
    /// inside another overlay's content — a [`select`](crate::select) dropdown
    /// in a [`Modal`](super::Modal) — registers in that overlay's tree. The
    /// main tree is scanned first (the handlers work before any `resolve()`,
    /// as the unit tests exercise them), then the live layers' trees.
    fn dismiss(&self, tree: &ViewTree, overlay_key: &str, reason: UserDismissReason) -> bool {
        let main = tree.query_user_data_views::<OverlayRegistration>();
        let nested = tree
            .overlays()
            .flat_map(|layer| layer.tree.query_user_data_views::<OverlayRegistration>());
        for (_, key, registration) in main.chain(nested) {
            if key == Some(overlay_key) {
                return Self::dismiss_registration(overlay_key, registration, reason);
            }
        }
        false
    }

    /// Applies `reason` to a single registration: clears its visibility signal
    /// and fires any dismiss callback, honoring the per-overlay opt-outs
    /// (`dismiss_on_backdrop` / `dismiss_on_escape` / `dismiss_on_outside`).
    /// Returns whether the overlay actually dismissed.
    fn dismiss_registration(
        overlay_key: &str,
        registration: &OverlayRegistration,
        reason: UserDismissReason,
    ) -> bool {
        let kind = match registration {
            OverlayRegistration::Presentation(reg) => {
                let allowed = match reason {
                    UserDismissReason::ClickedOutside => reg.dismiss_on_backdrop,
                    UserDismissReason::PressedEscape => reg.dismiss_on_escape,
                    UserDismissReason::Swiped => reg.dismiss_on_swipe,
                    UserDismissReason::Programmatic => false,
                };
                if !allowed {
                    return false;
                }
                reg.visible.set(false);
                if let Some(ref on_dismiss) = reg.on_dismiss {
                    on_dismiss(reason);
                }
                "presentation"
            }
            OverlayRegistration::Popover(reg) => {
                let allowed = match reason {
                    UserDismissReason::ClickedOutside => reg.dismiss_on_outside,
                    UserDismissReason::PressedEscape => reg.dismiss_on_escape,
                    // A popover has no swipe affordance.
                    UserDismissReason::Swiped | UserDismissReason::Programmatic => false,
                };
                if !allowed {
                    return false;
                }
                reg.visible.set(false);
                "popover"
            }
            OverlayRegistration::Dropdown(reg) if reg.dismiss_on_outside => {
                reg.visible.set(false);
                "dropdown"
            }
            OverlayRegistration::ContextMenu(reg) if reg.dismiss_on_outside => {
                reg.visible.set(false);
                "context_menu"
            }
            // A dropdown / context menu that opted out of outside-dismiss, or a
            // tooltip / floating overlay — which never blocks pointer or traps
            // focus, so the engine never offers it these events.
            _ => return false,
        };

        tracing::debug!(key = %overlay_key, kind, ?reason, "overlay dismissed");
        true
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
        self.design_tokens.set(*tree.design_tokens());
        let mut layers = Vec::new();

        // We need a double reference: &mut &mut dyn TextMeasurer
        // because compute_layout_with_text takes &mut M where M: TextMeasurer,
        // and we have impl TextMeasurer for &mut dyn TextMeasurer
        let mut measurer = text_measurer;

        // Reset the key counters so overlay content builds produce
        // deterministic keys across frames; unstable keys break set_overlay's
        // pointer-state transfer, which matches views by key. Counters only:
        // the per-frame cache collection belongs to the main build, or the
        // caches a modal's content touched would be gone by the time its
        // dropdown resolves.
        crate::reset_build_counters();

        let cache_refreshed = self.ensure_registration_cache(tree);

        // Discover all overlay registrations from the cached generation index.
        // Resolve non-tooltip overlays first so we know whether any blocking
        // overlay (modal, dropdown, popover, context menu) occludes the main
        // tree before resolving main-tree tooltips.
        {
            let cache_ref = self.registration_cache.borrow();
            let overlay_views = cache_ref
                .as_ref()
                .map(|c| c.overlay_views.as_slice())
                .unwrap_or(&[]);

            let mut main_tree_blocked = false;
            let mut has_tooltips = false;

            for &view_id in overlay_views {
                let Some(view) = tree.view_at(view_id) else {
                    continue;
                };
                let Some(key) = view.get_key() else {
                    continue;
                };
                let Some(registration) = view.get_user_data::<OverlayRegistration>() else {
                    continue;
                };
                if matches!(registration, OverlayRegistration::Tooltip(_)) {
                    has_tooltips = true;
                    continue;
                }
                let anchor_bounds = || tree.get_bounds(view_id).unwrap_or_default();
                let anchor_dir = tree.resolved_direction(view_id);

                let layer = crate::with_resolved_direction(anchor_dir, || match registration {
                    OverlayRegistration::Presentation(reg) => {
                        self.resolve_presentation(tree, key, reg, &mut measurer, viewport)
                    }
                    OverlayRegistration::Tooltip(_) => None,
                    OverlayRegistration::Dropdown(reg) => {
                        self.resolve_dropdown(key, reg, anchor_bounds, &mut measurer, viewport)
                    }
                    OverlayRegistration::Popover(reg) => {
                        self.resolve_popover(key, reg, anchor_bounds, &mut measurer, viewport)
                    }
                    OverlayRegistration::ContextMenu(reg) => {
                        self.resolve_context_menu(key, reg, &mut measurer, viewport)
                    }
                    OverlayRegistration::Floating(reg) => {
                        self.resolve_floating(key, reg, &mut measurer, viewport)
                    }
                    #[cfg(feature = "toast")]
                    OverlayRegistration::ToastStack(reg) => {
                        self.resolve_toast_stack(key, reg, &mut measurer, viewport)
                    }
                });

                if let Some(layer) = layer {
                    main_tree_blocked |= layer.blocks_pointer;
                    layers.push(layer);
                }
            }

            if has_tooltips {
                let hovered_ancestors = if main_tree_blocked {
                    Vec::new()
                } else {
                    self.hovered_ancestors_in(tree, None)
                };
                let active_tooltip_anchor = Self::nearest_tooltip_anchor(tree, &hovered_ancestors);
                for &view_id in overlay_views {
                    let Some(view) = tree.view_at(view_id) else {
                        continue;
                    };
                    let Some(key) = view.get_key() else {
                        continue;
                    };
                    let Some(OverlayRegistration::Tooltip(reg)) =
                        view.get_user_data::<OverlayRegistration>()
                    else {
                        continue;
                    };
                    let anchor_bounds = || tree.get_bounds(view_id).unwrap_or_default();
                    let anchor_dir = tree.resolved_direction(view_id);
                    let hovered_self = !main_tree_blocked && self.is_overlay_hovered(key);
                    let layer = crate::with_resolved_direction(anchor_dir, || {
                        self.resolve_tooltip(
                            key,
                            reg,
                            anchor_bounds,
                            active_tooltip_anchor == Some(view_id),
                            hovered_self,
                            &mut measurer,
                            viewport,
                        )
                    });
                    if let Some(layer) = layer {
                        layers.push(layer);
                    }
                }
            }

            // Clean up stale tooltip states only when the main tree's
            // registrations changed and there is tracked tooltip state to prune.
            if cache_refreshed && !self.tooltip_states.borrow().is_empty() {
                let active_keys: HashSet<&str> = overlay_views
                    .iter()
                    .filter_map(|&id| tree.view_at(id).and_then(View::get_key))
                    .collect();
                self.tooltip_states.borrow_mut().retain(|k, _| {
                    k.starts_with("__@overlay:") || active_keys.contains(k.as_str())
                });
            }
        }

        let phase1_count = layers.len();

        // Phase 2: Scan overlay trees level-by-level for nested registrations
        // (e.g., dropdowns, popovers, submenus, or tooltips inside modals/dialogs).
        let mut level_start = 0usize;
        for _depth in 0..8 {
            if level_start >= layers.len() {
                break;
            }
            let level_end = layers.len();
            let mut nested_layers = Vec::new();
            for (idx, parent_layer) in layers[level_start..level_end].iter().enumerate() {
                let global_idx = level_start + idx;
                let parent_key = parent_layer.key.clone();
                let parent_z = parent_layer.z_index;
                let parent_offset = parent_layer
                    .tree
                    .transform()
                    .map(|t| t.offset)
                    .unwrap_or((0.0, 0.0));
                let parent_occluded = layers.iter().enumerate().any(|(j, other)| {
                    j != global_idx
                        && other.blocks_pointer
                        && other.parent.as_deref() != Some(parent_key.as_str())
                        && (other.z_index > parent_z
                            || (other.z_index == parent_z && j > global_idx))
                });

                let mut nested_blocked = parent_occluded;
                let mut has_nested_tooltips = false;

                for (view_id, stable_key, registration) in parent_layer
                    .tree
                    .query_user_data_views::<OverlayRegistration>()
                {
                    let Some(key) = stable_key else {
                        continue;
                    };
                    if matches!(registration, OverlayRegistration::Tooltip(_)) {
                        has_nested_tooltips = true;
                        continue;
                    }

                    // Transform anchor bounds from overlay-local to screen coordinates lazily
                    let screen_bounds = || {
                        let local_bounds =
                            parent_layer.tree.get_bounds(view_id).unwrap_or_default();
                        Rect {
                            x: local_bounds.x + parent_offset.0,
                            y: local_bounds.y + parent_offset.1,
                            width: local_bounds.width,
                            height: local_bounds.height,
                        }
                    };

                    let anchor_dir = parent_layer.tree.resolved_direction(view_id);

                    let layer = crate::with_resolved_direction(anchor_dir, || match registration {
                        OverlayRegistration::Presentation(reg) => {
                            self.resolve_presentation(tree, key, reg, &mut measurer, viewport)
                        }
                        OverlayRegistration::Tooltip(_) => None,
                        OverlayRegistration::Dropdown(reg) => {
                            self.resolve_dropdown(key, reg, screen_bounds, &mut measurer, viewport)
                        }
                        OverlayRegistration::Popover(reg) => {
                            self.resolve_popover(key, reg, screen_bounds, &mut measurer, viewport)
                        }
                        OverlayRegistration::ContextMenu(reg) => {
                            self.resolve_context_menu(key, reg, &mut measurer, viewport)
                        }
                        OverlayRegistration::Floating(reg) => {
                            self.resolve_floating(key, reg, &mut measurer, viewport)
                        }
                        #[cfg(feature = "toast")]
                        OverlayRegistration::ToastStack(reg) => {
                            self.resolve_toast_stack(key, reg, &mut measurer, viewport)
                        }
                    });

                    if let Some(mut layer) = layer {
                        nested_blocked |= layer.blocks_pointer;
                        if layer.z_index < parent_z {
                            layer.z_index = parent_z;
                        }
                        // The layer keeps the link to the one it was opened
                        // from: it sits directly above it, closes with it, and
                        // rides its transform. The dismiss handlers find its
                        // registration through that parent's tree.
                        nested_layers.push(layer.parent(parent_key.clone()));
                    }
                }

                if has_nested_tooltips {
                    let hovered_ancestors = if nested_blocked {
                        Vec::new()
                    } else {
                        self.hovered_ancestors_in(&parent_layer.tree, Some(parent_key.as_str()))
                    };
                    let active_tooltip_anchor =
                        Self::nearest_tooltip_anchor(&parent_layer.tree, &hovered_ancestors);
                    for (view_id, stable_key, registration) in parent_layer
                        .tree
                        .query_user_data_views::<OverlayRegistration>()
                    {
                        let Some(key) = stable_key else {
                            continue;
                        };
                        let OverlayRegistration::Tooltip(reg) = registration else {
                            continue;
                        };
                        let screen_bounds = || {
                            let local_bounds =
                                parent_layer.tree.get_bounds(view_id).unwrap_or_default();
                            Rect {
                                x: local_bounds.x + parent_offset.0,
                                y: local_bounds.y + parent_offset.1,
                                width: local_bounds.width,
                                height: local_bounds.height,
                            }
                        };
                        let anchor_dir = parent_layer.tree.resolved_direction(view_id);
                        let hovered_self = !nested_blocked && self.is_overlay_hovered(key);
                        let layer = crate::with_resolved_direction(anchor_dir, || {
                            self.resolve_tooltip(
                                key,
                                reg,
                                screen_bounds,
                                active_tooltip_anchor == Some(view_id),
                                hovered_self,
                                &mut measurer,
                                viewport,
                            )
                        });
                        if let Some(mut layer) = layer {
                            if layer.z_index < parent_z {
                                layer.z_index = parent_z;
                            }
                            nested_layers.push(layer.parent(parent_key.clone()));
                        }
                    }
                }
            }
            if nested_layers.is_empty() {
                break;
            }
            layers.extend(nested_layers);
            level_start = level_end;
        }
        let nested_count = layers.len().saturating_sub(phase1_count);

        if !layers.is_empty() {
            tracing::debug!(
                phase1 = phase1_count,
                nested = nested_count,
                total = layers.len(),
                "overlay resolve",
            );
        }

        layers
    }

    fn resolve_entries(
        &self,
        tree: &ViewTree,
        text_measurer: &mut dyn TextMeasurer,
        viewport: (f32, f32),
    ) -> Vec<ResolvedOverlay> {
        self.design_tokens.set(*tree.design_tokens());
        let mut entries = Vec::new();
        let mut measurer = text_measurer;
        crate::reset_build_counters();

        let cache_refreshed = self.ensure_registration_cache(tree);

        {
            let cache_ref = self.registration_cache.borrow();
            let overlay_views = cache_ref
                .as_ref()
                .map(|c| c.overlay_views.as_slice())
                .unwrap_or(&[]);

            let mut main_tree_blocked = false;
            let mut has_tooltips = false;

            for &view_id in overlay_views {
                let Some(view) = tree.view_at(view_id) else {
                    continue;
                };
                let Some(key) = view.get_key() else {
                    continue;
                };
                let Some(registration) = view.get_user_data::<OverlayRegistration>() else {
                    continue;
                };
                if matches!(registration, OverlayRegistration::Tooltip(_)) {
                    has_tooltips = true;
                    continue;
                }
                let anchor_bounds = || tree.get_bounds(view_id).unwrap_or_default();
                let anchor_dir = tree.resolved_direction(view_id);

                let entry = crate::with_resolved_direction(anchor_dir, || match registration {
                    OverlayRegistration::Presentation(reg) => {
                        self.resolve_presentation_entry(tree, key, reg, &mut measurer, viewport)
                    }
                    OverlayRegistration::Tooltip(_) => None,
                    OverlayRegistration::Dropdown(reg) => self
                        .resolve_dropdown(key, reg, anchor_bounds, &mut measurer, viewport)
                        .map(ResolvedOverlay::replace),
                    OverlayRegistration::Popover(reg) => self.resolve_popover_entry(
                        tree,
                        key,
                        reg,
                        anchor_bounds,
                        &mut measurer,
                        viewport,
                    ),
                    OverlayRegistration::ContextMenu(reg) => self
                        .resolve_context_menu(key, reg, &mut measurer, viewport)
                        .map(ResolvedOverlay::replace),
                    OverlayRegistration::Floating(reg) => self
                        .resolve_floating(key, reg, &mut measurer, viewport)
                        .map(ResolvedOverlay::replace),
                    #[cfg(feature = "toast")]
                    OverlayRegistration::ToastStack(reg) => self
                        .resolve_toast_stack(key, reg, &mut measurer, viewport)
                        .map(ResolvedOverlay::replace),
                });

                if let Some(entry) = entry {
                    main_tree_blocked |= resolved_entry_blocks_pointer(tree, &entry);
                    entries.push(entry);
                }
            }

            if has_tooltips {
                let hovered_ancestors = if main_tree_blocked {
                    Vec::new()
                } else {
                    self.hovered_ancestors_in(tree, None)
                };
                let active_tooltip_anchor = Self::nearest_tooltip_anchor(tree, &hovered_ancestors);
                for &view_id in overlay_views {
                    let Some(view) = tree.view_at(view_id) else {
                        continue;
                    };
                    let Some(key) = view.get_key() else {
                        continue;
                    };
                    let Some(OverlayRegistration::Tooltip(reg)) =
                        view.get_user_data::<OverlayRegistration>()
                    else {
                        continue;
                    };
                    let anchor_bounds = || tree.get_bounds(view_id).unwrap_or_default();
                    let anchor_dir = tree.resolved_direction(view_id);
                    let hovered_self = !main_tree_blocked && self.is_overlay_hovered(key);
                    let entry = crate::with_resolved_direction(anchor_dir, || {
                        self.resolve_tooltip(
                            key,
                            reg,
                            anchor_bounds,
                            active_tooltip_anchor == Some(view_id),
                            hovered_self,
                            &mut measurer,
                            viewport,
                        )
                        .map(ResolvedOverlay::replace)
                    });
                    if let Some(entry) = entry {
                        entries.push(entry);
                    }
                }
            }

            if cache_refreshed && !self.tooltip_states.borrow().is_empty() {
                let active_keys: HashSet<&str> = overlay_views
                    .iter()
                    .filter_map(|&id| tree.view_at(id).and_then(View::get_key))
                    .collect();
                self.tooltip_states.borrow_mut().retain(|k, _| {
                    k.starts_with("__@overlay:") || active_keys.contains(k.as_str())
                });
            }
        }

        let phase1_count = entries.len();

        // Phase 2: Scan overlay trees level-by-level (both freshly built and kept
        // live layers) for nested registrations (e.g., dropdowns/popovers/tooltips
        // inside modals or dialogs).
        let mut level_start = 0usize;
        for _depth in 0..8 {
            if level_start >= entries.len() {
                break;
            }
            let level_end = entries.len();
            let mut nested_entries = Vec::new();
            for (idx, parent_entry) in entries[level_start..level_end].iter().enumerate() {
                let global_idx = level_start + idx;
                let Some(parent_layer) = resolved_entry_layer(tree, parent_entry) else {
                    continue;
                };
                let parent_key = parent_layer.key.clone();
                let parent_z = parent_layer.z_index;
                let parent_offset = parent_layer
                    .tree
                    .transform()
                    .map(|t| t.offset)
                    .unwrap_or((0.0, 0.0));
                let parent_occluded = entries.iter().enumerate().any(|(j, other)| {
                    j != global_idx
                        && resolved_entry_layer(tree, other).is_some_and(|other_layer| {
                            other_layer.blocks_pointer
                                && other_layer.parent.as_deref() != Some(parent_key.as_str())
                                && (other_layer.z_index > parent_z
                                    || (other_layer.z_index == parent_z && j > global_idx))
                        })
                });

                let mut nested_blocked = parent_occluded;
                let mut has_nested_tooltips = false;

                for (view_id, stable_key, registration) in parent_layer
                    .tree
                    .query_user_data_views::<OverlayRegistration>()
                {
                    let Some(key) = stable_key else {
                        continue;
                    };
                    if matches!(registration, OverlayRegistration::Tooltip(_)) {
                        has_nested_tooltips = true;
                        continue;
                    }

                    let screen_bounds = || {
                        let local_bounds =
                            parent_layer.tree.get_bounds(view_id).unwrap_or_default();
                        Rect {
                            x: local_bounds.x + parent_offset.0,
                            y: local_bounds.y + parent_offset.1,
                            width: local_bounds.width,
                            height: local_bounds.height,
                        }
                    };

                    let anchor_dir = parent_layer.tree.resolved_direction(view_id);

                    let entry = crate::with_resolved_direction(anchor_dir, || match registration {
                        OverlayRegistration::Presentation(reg) => {
                            self.resolve_presentation_entry(tree, key, reg, &mut measurer, viewport)
                        }
                        OverlayRegistration::Tooltip(_) => None,
                        OverlayRegistration::Dropdown(reg) => self
                            .resolve_dropdown(key, reg, screen_bounds, &mut measurer, viewport)
                            .map(ResolvedOverlay::replace),
                        OverlayRegistration::Popover(reg) => self.resolve_popover_entry(
                            tree,
                            key,
                            reg,
                            screen_bounds,
                            &mut measurer,
                            viewport,
                        ),
                        OverlayRegistration::ContextMenu(reg) => self
                            .resolve_context_menu(key, reg, &mut measurer, viewport)
                            .map(ResolvedOverlay::replace),
                        OverlayRegistration::Floating(reg) => self
                            .resolve_floating(key, reg, &mut measurer, viewport)
                            .map(ResolvedOverlay::replace),
                        #[cfg(feature = "toast")]
                        OverlayRegistration::ToastStack(reg) => self
                            .resolve_toast_stack(key, reg, &mut measurer, viewport)
                            .map(ResolvedOverlay::replace),
                    });

                    if let Some(entry) = entry {
                        nested_blocked |= resolved_entry_blocks_pointer(tree, &entry);
                        let linked = match entry {
                            ResolvedOverlay::Replace(mut layer) => {
                                if layer.z_index < parent_z {
                                    layer.z_index = parent_z;
                                }
                                ResolvedOverlay::replace(layer.parent(parent_key.clone()))
                            }
                            other => other,
                        };
                        nested_entries.push(linked);
                    }
                }

                if has_nested_tooltips {
                    let hovered_ancestors = if nested_blocked {
                        Vec::new()
                    } else {
                        self.hovered_ancestors_in(&parent_layer.tree, Some(parent_key.as_str()))
                    };
                    let active_tooltip_anchor =
                        Self::nearest_tooltip_anchor(&parent_layer.tree, &hovered_ancestors);
                    for (view_id, stable_key, registration) in parent_layer
                        .tree
                        .query_user_data_views::<OverlayRegistration>()
                    {
                        let Some(key) = stable_key else {
                            continue;
                        };
                        let OverlayRegistration::Tooltip(reg) = registration else {
                            continue;
                        };
                        let screen_bounds = || {
                            let local_bounds =
                                parent_layer.tree.get_bounds(view_id).unwrap_or_default();
                            Rect {
                                x: local_bounds.x + parent_offset.0,
                                y: local_bounds.y + parent_offset.1,
                                width: local_bounds.width,
                                height: local_bounds.height,
                            }
                        };
                        let anchor_dir = parent_layer.tree.resolved_direction(view_id);
                        let hovered_self = !nested_blocked && self.is_overlay_hovered(key);
                        let entry = crate::with_resolved_direction(anchor_dir, || {
                            self.resolve_tooltip(
                                key,
                                reg,
                                screen_bounds,
                                active_tooltip_anchor == Some(view_id),
                                hovered_self,
                                &mut measurer,
                                viewport,
                            )
                            .map(ResolvedOverlay::replace)
                        });
                        if let Some(entry) = entry {
                            let linked = match entry {
                                ResolvedOverlay::Replace(mut layer) => {
                                    if layer.z_index < parent_z {
                                        layer.z_index = parent_z;
                                    }
                                    ResolvedOverlay::replace(layer.parent(parent_key.clone()))
                                }
                                other => other,
                            };
                            nested_entries.push(linked);
                        }
                    }
                }
            }
            if nested_entries.is_empty() {
                break;
            }
            entries.extend(nested_entries);
            level_start = level_end;
        }
        let nested_count = entries.len().saturating_sub(phase1_count);

        // Evict cached presentation and popover entries that were not declared
        // this frame (e.g., their host view unmounted without flipping `visible`).
        if !self.presentation_cache.borrow().is_empty() || !self.popover_cache.borrow().is_empty() {
            let live_keys: HashSet<&str> = entries
                .iter()
                .filter_map(|e| match e {
                    ResolvedOverlay::Replace(l) => Some(l.key.as_str()),
                    ResolvedOverlay::Keep(k) => Some(k.as_str()),
                    _ => None,
                })
                .collect();
            self.presentation_cache
                .borrow_mut()
                .retain(|k, _| live_keys.contains(k.as_str()));
            self.popover_cache
                .borrow_mut()
                .retain(|k, _| live_keys.contains(k.as_str()));
        }

        if !entries.is_empty() {
            tracing::debug!(
                phase1 = phase1_count,
                nested = nested_count,
                total = entries.len(),
                "overlay resolve",
            );
        }

        entries
    }

    fn handle_backdrop_click(&self, tree: &ViewTree, overlay_key: &str) -> bool {
        self.dismiss(tree, overlay_key, UserDismissReason::ClickedOutside)
    }

    /// Keyboard analog of [`handle_backdrop_click`](Self::handle_backdrop_click):
    /// the engine calls this for the topmost blocking/focus-trapping overlay
    /// when Escape is pressed (after the overlay's own subtree declines it), and
    /// removes the overlay if this returns `true`.
    ///
    /// We set the registration's `visible` signal to `false` so the next resolve
    /// does not re-create the layer, fire `on_dismiss`, and return `true`. A
    /// presentation with `dismiss_on_escape == false` (e.g. fullscreen) returns
    /// `false`; since it blocks pointer, Escape is swallowed rather than closing
    /// it or leaking to the app.
    fn handle_escape(&self, tree: &ViewTree, overlay_key: &str) -> bool {
        self.dismiss(tree, overlay_key, UserDismissReason::PressedEscape)
    }

    fn resolve_screen_transition(
        &self,
        tree: &ViewTree,
        text_measurer: &mut dyn TextMeasurer,
        viewport: (f32, f32),
    ) -> ScreenTransitionResolution {
        self.design_tokens.set(*tree.design_tokens());
        self.ensure_registration_cache(tree);
        // The first registration still in flight. A finalized one (settle
        // already reported) is about to be dropped by the next build, so
        // ignore it and let the slot clear. Cloning detaches the borrow on
        // `tree` so we can read `tree.screen_transition()` below.
        let found = {
            let cache_ref = self.registration_cache.borrow();
            let nav_views = cache_ref
                .as_ref()
                .map(|c| c.nav_transition_views.as_slice())
                .unwrap_or(&[]);
            nav_views.iter().find_map(|&view_id| {
                let view = tree.view_at(view_id)?;
                let reg = view.get_user_data::<NavTransitionRegistration>()?;
                if reg.is_finalized() {
                    return None;
                }
                let bounds = tree.get_bounds(view_id).unwrap_or_default();
                let rounded_clip = reg
                    .clip_to_bounds
                    .then(|| tree.rounded_clip_for_view(view_id))
                    .flatten();
                let dir = tree.resolved_direction(view_id);
                Some((reg.clone(), bounds, rounded_clip, dir))
            })
        };

        let Some((reg, container_bounds, rounded_clip, nav_dir)) = found else {
            self.last_screen_transition.set(None);
            return ScreenTransitionResolution::Clear;
        };

        // When the NavigationStack opts into pane-scoped clipping, lay out and
        // clip the transition to its container bounds rather than full viewport.
        let region = if reg.clip_to_bounds {
            sub_region(container_bounds, viewport)
        } else {
            None
        };

        if self.last_screen_transition.get() == Some(reg.id) {
            // We already began this transition on a prior frame.
            match (&reg.interactive, tree.screen_transition()) {
                (None, Some(st)) if !st.is_completed() => ScreenTransitionResolution::Keep,
                (None, Some(_)) => {
                    // Settled: flip `completed` so the next build clears the
                    // pending transition and reveals the live screen. Keep the
                    // settled snapshots composited on this frame so hiding the
                    // live screen during the transition never flashes blank;
                    // the next rebuild drops the registration and the
                    // no-registration path clears the slot seamlessly.
                    reg.completed.set(true);
                    ScreenTransitionResolution::Keep
                }
                (None, None) => {
                    // The engine slot vanished (manual clear); report complete
                    // so the build drops the stale registration.
                    reg.completed.set(true);
                    self.last_screen_transition.set(None);
                    ScreenTransitionResolution::Clear
                }
                (Some(drive), Some(st)) if st.is_settled() => {
                    // The gesture's spring settled (completed or cancelled).
                    // Report the outcome so the next build commits/cancels the
                    // pop and restores the live screen's opacity; keep
                    // compositing the settled snapshots on this frame so
                    // clearing never flashes a hidden live screen.
                    drive.outcome.set(Some(st.is_completed()));
                    ScreenTransitionResolution::Keep
                }
                (Some(drive), Some(_)) => {
                    // In flight: map the pixel-domain drag signals into
                    // progress-units using the region width (or viewport when
                    // full-window). Release is idempotent in the engine, so
                    // re-emitting it while the spring runs is harmless.
                    let slide_width = region.map_or(viewport.0, |r| r.width).max(1.0);
                    let sign = nav_dir.trailing_sign();
                    match drive.released.get() {
                        Some(velocity) => {
                            ScreenTransitionResolution::Release((velocity * sign) / slide_width)
                        }
                        None => ScreenTransitionResolution::Drive(
                            ((drive.translation.get() * sign) / slide_width).clamp(0.0, 1.0),
                        ),
                    }
                }
                (Some(drive), None) => {
                    // The slot vanished under the gesture (a manual
                    // begin/clear raced it). Nothing settled at complete —
                    // report cancel so the stack stays put.
                    drive.outcome.set(Some(false));
                    self.last_screen_transition.set(None);
                    ScreenTransitionResolution::Clear
                }
            }
        } else {
            // A new (or replacement) transition: materialize both screens, lay
            // them out at the region (or full viewport), and begin. The engine
            // replaces any in-flight transition (the interruption policy).
            let (lw, lh) = region.map_or(viewport, |r| (r.width, r.height));
            let mut measurer = text_measurer;

            let scale_factor = tree.scale_factor();
            let (Some(mut outgoing), Some(mut incoming)) =
                crate::with_resolved_direction(nav_dir, || {
                    (
                        self.screen_tree((reg.outgoing)(), scale_factor),
                        self.screen_tree((reg.incoming)(), scale_factor),
                    )
                })
            else {
                return ScreenTransitionResolution::Clear;
            };
            if outgoing
                .compute_layout_with_text(lw, lh, &mut measurer)
                .is_err()
                || incoming
                    .compute_layout_with_text(lw, lh, &mut measurer)
                    .is_err()
            {
                return ScreenTransitionResolution::Clear;
            }

            self.last_screen_transition.set(Some(reg.id));
            let mut transition = if reg.interactive.is_some() {
                // Paused at progress 0 under the finger; Drive/Release own it
                // from here.
                ScreenTransition::new_interactive(
                    outgoing,
                    incoming,
                    reg.style.clone(),
                    reg.direction,
                    reg.transition,
                )
            } else {
                ScreenTransition::new(
                    outgoing,
                    incoming,
                    reg.style.clone(),
                    reg.direction,
                    reg.transition,
                )
            }
            .trailing_sign(nav_dir.trailing_sign());
            if let Some(r) = region {
                transition = transition.region(r);
            }
            if let Some((clip_rect, radii)) = rounded_clip {
                transition = transition.region_rounded_clip(clip_rect, radii);
            }
            ScreenTransitionResolution::Begin(Box::new(transition))
        }
    }

    fn set_hovered(&self, view_id: Option<ViewId>) {
        StandardResolver::set_hovered(self, view_id);
    }

    fn set_hovered_target(&self, overlay_key: Option<&str>, view_id: Option<ViewId>) {
        StandardResolver::set_hovered_target(self, overlay_key, view_id);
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

/// Extracts the live or replacement [`OverlayLayer`] referenced by a [`ResolvedOverlay`].
fn resolved_entry_layer<'a>(
    tree: &'a ViewTree,
    entry: &'a ResolvedOverlay,
) -> Option<&'a OverlayLayer> {
    match entry {
        ResolvedOverlay::Replace(layer) => Some(layer.as_ref()),
        ResolvedOverlay::Keep(key) => tree.overlay(key),
        _ => None,
    }
}

/// Returns whether a resolved overlay entry blocks pointer events below it.
fn resolved_entry_blocks_pointer(tree: &ViewTree, entry: &ResolvedOverlay) -> bool {
    resolved_entry_layer(tree, entry).is_some_and(|layer| layer.blocks_pointer)
}

/// Returns `Some(bounds)` when `bounds` is a non-empty sub-region strictly
/// smaller than (or offset within) `viewport`; returns `None` for full-window
/// stacks and unmeasured trees so full-viewport transitions stay unchanged.
fn sub_region(bounds: Rect, viewport: (f32, f32)) -> Option<Rect> {
    let (vw, vh) = viewport;
    if bounds.width <= 0.0 || bounds.height <= 0.0 {
        return None;
    }
    let covers_viewport = bounds.x.abs() < 0.5
        && bounds.y.abs() < 0.5
        && (bounds.width - vw).abs() < 0.5
        && (bounds.height - vh).abs() < 0.5;
    if covers_viewport { None } else { Some(bounds) }
}

/// How the keyboard reaches a container the user works in, a presentation
/// or a popover. One that traps focus takes every key. One that does not is
/// part of the window: Tab passes through it where it was opened.
fn container_focus(trap_focus: bool) -> OverlayFocus {
    if trap_focus {
        OverlayFocus::Trapped
    } else {
        OverlayFocus::InTabOrder
    }
}

/// The dismiss axis for a swipeable presentation, with the drag sign that
/// moves the surface toward its exit edge (`+1` = positive along the axis).
/// `None` for styles with no natural drag axis (modal, fullscreen).
fn swipe_dismiss_axis(presentation: &Presentation) -> Option<(PanAxis, f32)> {
    match presentation {
        Presentation::Sheet { .. } => Some((PanAxis::Vertical, 1.0)),
        Presentation::Drawer { edge, .. } => Some(match edge.resolve() {
            Edge::Left => (PanAxis::Horizontal, -1.0),
            Edge::Right => (PanAxis::Horizontal, 1.0),
            Edge::Top => (PanAxis::Vertical, -1.0),
            Edge::Bottom => (PanAxis::Vertical, 1.0),
        }),
        Presentation::Modal { .. } | Presentation::Fullscreen => None,
    }
}

/// Attaches the swipe-to-dismiss pan to a presentation surface.
///
/// The handler writes raw pixel translation/velocity along the axis into the
/// registration's drag signals; the resolver converts to progress-units where
/// the surface extent is known. Cross-axis movement never arms (the engine
/// recognizer rejects it), so a horizontal carousel inside a sheet keeps
/// working.
fn attach_dismiss_pan(content: View, axis: PanAxis, reg: &PresentationRegistration) -> View {
    let drag = reg.drag.clone();
    let release = reg.drag_release.clone();
    // A filling wrapper carries the gesture, for two load-bearing reasons:
    // the pan must cover the ENTIRE presented box (a drag arms from a
    // drawer's empty lower half, not only where the app's content happens to
    // lay out), and the engine migrates an in-flight pan across the
    // per-frame `set_overlay` rebuild by KEY — the wrapper owns a stable one
    // without touching the app's own content keys.
    View::new()
        .key("__presentation-dismiss-surface")
        .style(Style::new().width_percent(100.0).height_percent(100.0))
        .child(content)
        .on_pan(PanGesture::new(axis), move |phase| match phase {
            PanPhase::Begin { .. } => EventResult::Consume,
            PanPhase::Update {
                translation_x,
                translation_y,
            } => {
                drag.set(Some(match axis {
                    PanAxis::Horizontal => translation_x,
                    PanAxis::Vertical => translation_y,
                }));
                EventResult::Consume
            }
            PanPhase::End {
                translation_x,
                translation_y,
                velocity_x,
                velocity_y,
            } => {
                // The lift's translation is the finger's final position — it may
                // land past the last Update, and the release decision uses it.
                drag.set(Some(match axis {
                    PanAxis::Horizontal => translation_x,
                    PanAxis::Vertical => translation_y,
                }));
                release.set(Some(match axis {
                    PanAxis::Horizontal => velocity_x,
                    PanAxis::Vertical => velocity_y,
                }));
                EventResult::Release
            }
            PanPhase::Cancel => {
                release.set(Some(0.0));
                EventResult::Release
            }
        })
}

/// Converts a lumina-ui [`ModalBackdrop`] into the engine's [`Backdrop`].
fn backdrop_to_lumina(backdrop: ModalBackdrop) -> Option<Backdrop> {
    match backdrop {
        ModalBackdrop::Scrim(color) => Some(Backdrop::color(color)),
        ModalBackdrop::Blur { radius, tint } => Some(match tint {
            Some(tint) => Backdrop {
                color: Some(tint),
                blur_radius: radius,
            },
            None => Backdrop::blur(radius),
        }),
        ModalBackdrop::None => None,
    }
}

/// Wraps sheet content with a centered grab handle at the top — the visual cue
/// that a panel is a sheet. (Drag-to-resize / swipe-to-dismiss is a separate,
/// deferred capability; this is the affordance, not the gesture.)
fn sheet_with_grabber(content: View) -> View {
    let theme = ThemeContext::current_theme();
    let colors = theme.colors();

    let grabber = View::new().style(
        Style::new()
            .width(36.0)
            .height(5.0)
            .background(colors.text_tertiary.with_alpha(0.5))
            .corner_radius(Radius::Px(2.5)),
    );
    let handle = View::new()
        .style(
            Style::new()
                .row()
                .center()
                .width_percent(100.0)
                .padding_top(Space::Sm)
                .padding_bottom(Space::Xs),
        )
        .child(grabber);

    View::new()
        .style(
            Style::new()
                .column()
                .gap(Space::Px(0.0))
                .width_percent(100.0)
                .height_percent(100.0),
        )
        .child(handle)
        .child(content)
}

/// Creates a tooltip text view using the current theme.
///
/// When `callout` is `Some((edge, position))`, a callout arrow is rendered on
/// the specified edge at the given position (0.0–1.0). When `None`, the tooltip
/// uses a plain rounded rectangle — used for the measurement pass or when
/// `arrow_size` is zero.
fn create_tooltip_text_view(
    text: &str,
    shortcut: Option<&str>,
    callout: Option<(Edge, f32)>,
) -> View {
    let theme = ThemeContext::current_theme();
    create_tooltip_text_view_with_theme(text, shortcut, callout, &*theme)
}

/// Renders a themed text tooltip bubble, optionally with a muted keyboard
/// shortcut hint and callout pointer. Shared by the overlay resolver and
/// [`Tooltip::preview_view`](super::Tooltip::preview_view).
pub(crate) fn create_tooltip_text_view_with_theme(
    text: &str,
    shortcut: Option<&str>,
    callout: Option<(Edge, f32)>,
    theme: &dyn Theme,
) -> View {
    let tt = theme.tooltip_theme();
    tt.debug_validate();
    let colors = theme.colors();
    let shadow = theme.shadow_preset(tt.shadow_level);

    let bg = tt.background.unwrap_or(colors.surface_elevated);
    let text_color = tt.text_color.unwrap_or(colors.text);
    let border_color = tt.border_color.unwrap_or(colors.border);

    let padded = Style::new()
        .padding_left(Space::Px(tt.padding_horizontal))
        .padding_right(Space::Px(tt.padding_horizontal))
        .padding_top(Space::Px(tt.padding_vertical))
        .padding_bottom(Space::Px(tt.padding_vertical));

    let shaped = |style: Style| match callout {
        Some((edge, position)) => style.callout(
            CalloutConfig::new(edge)
                .pointer_size(tt.pointer_width(), tt.arrow_size)
                .position(position)
                .corner_radius(tt.corner_radius),
        ),
        None => style.corner_radius(Radius::Px(tt.corner_radius)),
    };

    // A theme material replaces the background and takes the theme's
    // border and shadow layered onto it, since a style border or shadow
    // is ignored once an inline material is set.
    let style = if let Some(mut material) = tt.material.clone() {
        if tt.border_width > 0.0 {
            material = material.border(tt.border_width, border_color);
        }
        if shadow.softness > 0.0 {
            material = material.shadow(shadow.softness, shadow.color, shadow.offset);
        }
        shaped(padded.background(Color::TRANSPARENT)).with_material(material)
    } else {
        let mut style = shaped(padded.background(bg).shadow(
            shadow.softness,
            shadow.color,
            shadow.offset,
        ));
        if tt.border_width > 0.0 {
            style = style.border(tt.border_width, border_color);
        }
        style
    };

    let typography = theme.text_style(tt.text);

    if let Some(sc) = shortcut.filter(|s| !s.is_empty()) {
        let text_view = View::new()
            .text(text)
            .typography(typography)
            .text_color(text_color)
            .style(Style::new().pointer_events(false));
        let shortcut_view = View::new()
            .text(sc)
            .typography(typography)
            .text_color(text_color.with_alpha(text_color.alpha() * 0.65))
            .style(Style::new().pointer_events(false));
        let a11y_label = if text.is_empty() {
            sc.to_string()
        } else {
            format!("{text} ({sc})")
        };
        View::new()
            .style(style.row().align(AlignItems::Center).gap(Space::Sm))
            .children(vec![text_view, shortcut_view])
            .role(Role::Tooltip)
            .label(a11y_label)
    } else {
        View::new()
            .style(style)
            .text(text)
            .typography(typography)
            .text_color(text_color)
            .role(Role::Tooltip)
            .label(text)
    }
}

/// Gives an overlay's content the role its presentation implies, unless the
/// content has already said what it is.
///
/// A modal, sheet, drawer or fullscreen cover traps focus and takes over
/// interaction, which is what makes it a dialog — the surface itself need not
/// know. Content that declares a role keeps it: a `dialog()` names itself, and
/// a second role over the top is a second way to get it wrong.
fn imply_role(content: View, role: Role) -> View {
    if content.a11y().role == Role::GenericContainer {
        content.role(role)
    } else {
        content
    }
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
    x = x.clamp(0.0, (viewport_width - content_width).max(0.0));
    y = y.clamp(0.0, (viewport_height - content_height).max(0.0));

    // Whole pixels, as layout puts every box: centring on an anchor or a
    // click's position would otherwise leave the overlay's edges between
    // two.
    (x.round(), y.round(), resolved)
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
    use super::super::types::DrawerEdge;
    use super::*;
    use crate::preferences::FollowedPreferences;
    use std::rc::Rc;

    /// Deterministic measurer so layout is GPU-free in unit tests.
    struct MockMeasurer;
    impl TextMeasurer for MockMeasurer {
        fn measure_text(
            &mut self,
            text: &str,
            font_size: f32,
            line_height: f32,
            _max_width: Option<f32>,
            _font_weight: Option<u16>,
            _font_family: Option<&str>,
        ) -> (f32, f32) {
            (text.len() as f32 * font_size * 0.6, line_height)
        }
    }

    /// A 200×120 content presentation registration in the given style.
    fn presentation_reg(presentation: Presentation, visible: bool) -> PresentationRegistration {
        PresentationRegistration {
            visible: lumina::Signal::new(visible),
            content: Rc::new(|| View::new().style(Style::new().width(200.0).height(120.0))),
            backdrop: presentation.default_backdrop(),
            dismiss_on_backdrop: presentation.default_dismiss_on_backdrop(),
            dismiss_on_escape: presentation.default_dismiss_on_escape(),
            trap_focus: true,
            dismiss_on_swipe: presentation.default_dismiss_on_swipe(),
            drag: lumina::Signal::new(None),
            drag_release: lumina::Signal::new(None),
            presentation,
            on_dismiss: None,
            theme_scope: None,
        }
    }

    fn layer_for(presentation: Presentation) -> Option<OverlayLayer> {
        let resolver = StandardResolver::new();
        let reg = presentation_reg(presentation, true);
        let main = ViewTree::new(View::new()).unwrap();
        let mut m = MockMeasurer;
        let mut measurer: &mut dyn TextMeasurer = &mut m;
        resolver.resolve_presentation(&main, "p", &reg, &mut measurer, (800.0, 600.0))
    }

    fn layer_offset(layer: &OverlayLayer) -> (f32, f32) {
        layer
            .tree
            .transform()
            .map(|t| t.offset)
            .unwrap_or((0.0, 0.0))
    }

    /// Overlay content is seeded with the theme's text colour as the app's
    /// root is, so a plain label in a presentation is never the engine's
    /// black.
    #[test]
    fn a_plain_label_in_an_overlay_takes_the_theme_text_colour() {
        ThemeContext::ensure_current();
        let expected = ThemeContext::current_theme().colors().text;
        let resolver = StandardResolver::new();
        let mut reg = presentation_reg(Presentation::Fullscreen, true);
        reg.content = Rc::new(|| crate::label("Body").build());
        let main = ViewTree::new(View::new()).unwrap();
        let mut m = MockMeasurer;
        let mut measurer: &mut dyn TextMeasurer = &mut m;
        let layer = resolver
            .resolve_presentation(&main, "p", &reg, &mut measurer, (800.0, 600.0))
            .expect("presented");

        let text = layer.tree.generate_positioned_text(None);
        let body = text.iter().find(|t| t.text == "Body").expect("drawn");
        assert_eq!(
            body.color,
            [
                expected.linear_r(),
                expected.linear_g(),
                expected.linear_b(),
                expected.alpha()
            ]
        );
    }

    /// A tooltip explains the control it hangs beside, and both vocabularies
    /// have a role that says exactly that. Its text is its name: a role
    /// outside the consumer's name-from-descendants list announces as nothing
    /// unless it names itself.
    #[test]
    fn tooltip_publishes_its_role_and_its_text() {
        let resolver = StandardResolver::new();
        let reg = TooltipRegistration {
            content: TooltipContent::Text("Save the document".into()),
            delay: Duration::ZERO,
            ..Default::default()
        };
        let anchor = Rect {
            x: 100.0,
            y: 100.0,
            width: 80.0,
            height: 30.0,
        };
        let mut m = MockMeasurer;
        let mut measurer: &mut dyn TextMeasurer = &mut m;

        // The first resolve starts the delay timer; the second, with the delay
        // already elapsed, is the one that shows the tooltip.
        let mut layer = None;
        for _ in 0..2 {
            layer = resolver.resolve_tooltip(
                "tip",
                &reg,
                || anchor,
                true,
                false,
                &mut measurer,
                (800.0, 600.0),
            );
        }

        let layer = layer.expect("a hovered tooltip past its delay shows");
        let attrs = layer.tree.root().a11y();
        assert_eq!(attrs.role, Role::Tooltip);
        assert_eq!(attrs.label.as_deref(), Some("Save the document"));
    }

    #[test]
    fn presentation_hidden_yields_no_layer() {
        let resolver = StandardResolver::new();
        let reg = presentation_reg(Presentation::modal(), false);
        let mut m = MockMeasurer;
        let mut measurer: &mut dyn TextMeasurer = &mut m;
        assert!(
            resolver
                .resolve_presentation(
                    &ViewTree::new(View::new()).unwrap(),
                    "p",
                    &reg,
                    &mut measurer,
                    (800.0, 600.0),
                )
                .is_none()
        );
    }

    #[test]
    fn modal_is_centered_blocks_and_traps() {
        let layer = layer_for(Presentation::modal()).expect("visible modal yields a layer");
        assert!(layer.blocks_pointer);
        assert_eq!(layer.focus, OverlayFocus::Trapped);
        assert!(layer.backdrop.is_some());
        // 200×120 content centered in 800×600 → (300, 240).
        let (ox, oy) = layer_offset(&layer);
        assert!((ox - 300.0).abs() < 1.0, "modal x {ox}");
        assert!((oy - 240.0).abs() < 1.0, "modal y {oy}");
    }

    #[test]
    fn sheet_is_bottom_anchored() {
        // Medium detent = 0.5·600 = 300 → anchored at y = 600 − 300 = 300.
        let layer = layer_for(Presentation::sheet()).expect("sheet layer");
        let (ox, oy) = layer_offset(&layer);
        assert_eq!(ox, 0.0);
        assert!((oy - 300.0).abs() < 1.0, "sheet y {oy}");
    }

    #[test]
    fn drawer_anchors_to_resolved_edge() {
        // Leading (left in LTR) sits at the origin.
        let leading = layer_for(Presentation::drawer(DrawerEdge::Leading, 280.0)).unwrap();
        assert_eq!(layer_offset(&leading), (0.0, 0.0));

        // Trailing (right in LTR) sits at viewport_w − size.
        let trailing = layer_for(Presentation::drawer(DrawerEdge::Trailing, 280.0)).unwrap();
        let (tx, _) = layer_offset(&trailing);
        assert!((tx - (800.0 - 280.0)).abs() < 1.0, "trailing x {tx}");

        // Bottom sits at viewport_h − size.
        let bottom = layer_for(Presentation::drawer(DrawerEdge::Bottom, 200.0)).unwrap();
        let (_, by) = layer_offset(&bottom);
        assert!((by - (600.0 - 200.0)).abs() < 1.0, "bottom y {by}");
    }

    #[test]
    fn fullscreen_fills_origin_with_backdrop() {
        let layer = layer_for(Presentation::fullscreen()).expect("fullscreen layer");
        assert_eq!(layer_offset(&layer), (0.0, 0.0));
        assert!(layer.backdrop.is_some());
        assert!(layer.blocks_pointer);
    }

    #[test]
    fn reduced_motion_collapses_presentation_entry_to_instant() {
        // Normally a sheet slides up — a non-identity entry transition.
        let sheet = layer_for(Presentation::sheet()).expect("sheet layer");
        assert!(
            !sheet.entry_transition.is_identity(),
            "sheet slides up under normal motion"
        );

        // Under reduced motion every presentation appears instantly: the slide /
        // scale / fade collapses to identity, but the anchor still positions it.
        let _reduced = FollowedPreferences::reduced_motion();
        let drawer = layer_for(Presentation::drawer(DrawerEdge::Leading, 280.0)).unwrap();
        assert!(
            drawer.entry_transition.is_identity(),
            "reduced motion drops the drawer slide"
        );
        assert_eq!(
            layer_offset(&drawer),
            (0.0, 0.0),
            "drawer still anchors left"
        );
        let modal = layer_for(Presentation::modal()).expect("modal layer");
        assert!(
            modal.entry_transition.is_identity(),
            "reduced motion drops the modal scale/fade"
        );
    }

    #[test]
    fn reduced_motion_presentation_exit_is_instant() {
        // The dismiss must honor reduced motion too — and not by leaving the panel
        // fully visible while an identity transform springs to 0. Under reduced
        // motion the layer spring is INSTANT, so the exit snaps out in a single
        // tick; under normal motion it animates over many.
        fn ticks_to_remove_after_dismiss(reduce: bool) -> usize {
            let _reduced = reduce.then(FollowedPreferences::reduced_motion);
            let (mut tree, visible) = tree_with_presentation(Presentation::sheet());
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            let mut m = MockMeasurer;

            // Entry, settled.
            tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();
            for _ in 0..300 {
                tree.update_overlay_animations(0.016);
            }
            assert_eq!(
                tree.overlays().count(),
                1,
                "presentation present before dismiss"
            );

            // Dismiss: the next layout marks it closing (engine reconciliation).
            visible.set(false);
            tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();

            // Count exit ticks until removal.
            let mut ticks = 0;
            while tree.overlays().count() > 0 && ticks <= 1000 {
                tree.update_overlay_animations(0.016);
                ticks += 1;
            }
            ticks
        }

        assert_eq!(
            ticks_to_remove_after_dismiss(true),
            1,
            "reduced-motion exit snaps out in one tick"
        );
        assert!(
            ticks_to_remove_after_dismiss(false) > 1,
            "normal-motion exit animates over multiple ticks"
        );
    }

    /// Resolves `presentation` with content that fills its container, then
    /// returns the overlay tree's laid-out bounds — so a test can assert the
    /// overlay is sized to its anchored box, not stretched to the 800×600 window.
    fn filling_overlay_bounds(presentation: Presentation) -> lumina::Rect {
        let reg = PresentationRegistration {
            visible: lumina::Signal::new(true),
            content: Rc::new(|| {
                View::new().style(Style::new().width_percent(100.0).height_percent(100.0))
            }),
            backdrop: presentation.default_backdrop(),
            dismiss_on_backdrop: presentation.default_dismiss_on_backdrop(),
            dismiss_on_escape: presentation.default_dismiss_on_escape(),
            dismiss_on_swipe: presentation.default_dismiss_on_swipe(),
            drag: lumina::Signal::new(None),
            drag_release: lumina::Signal::new(None),
            trap_focus: true,
            presentation,
            on_dismiss: None,
            theme_scope: None,
        };
        let view = View::new()
            .key("p")
            .user_data(OverlayRegistration::Presentation(reg));
        let mut tree = ViewTree::new(view).unwrap();
        tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
        let mut m = MockMeasurer;
        tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();
        tree.overlays()
            .next()
            .unwrap()
            .tree
            .cached_bounds()
            .unwrap()
    }

    #[test]
    fn overlay_content_keys_carry_the_overlay_prefix() {
        // Hover, press, and focus are looked up by key in the one interaction
        // context every tree shares, so a dropdown built inside an overlay
        // must not reuse the main tree's `dropdown-0`.
        use crate::overlay::Dropdown;
        use lumina::Signal;

        crate::reset_build_ids();
        let outer_open = Signal::new(true);
        let inner_open = Signal::new(false);
        let outer = Dropdown::new(&outer_open)
            .trigger(View::new().style(Style::new().size(80.0, 24.0)))
            .content(move || {
                Dropdown::new(&inner_open)
                    .trigger(View::new().style(Style::new().size(80.0, 24.0)))
                    .content(View::new)
                    .build()
            })
            .build();
        let root = View::new()
            .style(Style::new().size(800.0, 600.0))
            .child(outer);
        let mut tree = ViewTree::new(root).unwrap();
        tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
        let mut m = MockMeasurer;
        tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();

        let outer_key = tree.root().child_views()[0]
            .get_key()
            .expect("main-tree trigger has structural key")
            .to_owned();
        let layer = tree.overlays().next().expect("open dropdown layer");
        assert_eq!(layer.key, outer_key);
        let inner_key = layer
            .tree
            .query_user_data_views::<OverlayRegistration>()
            .next()
            .and_then(|(_, k, _)| k)
            .expect("inner dropdown registration in overlay tree");
        assert!(
            inner_key.contains(&format!("overlay:{outer_key}")),
            "inner trigger ({inner_key}) must be scoped under the overlay ({outer_key})"
        );
        assert_ne!(
            inner_key, outer_key,
            "the inner trigger must not alias the main tree's key"
        );
        assert!(
            layer.tree.find_view_by_key(&outer_key).is_none(),
            "the inner trigger must not alias the main tree's key"
        );
    }

    #[test]
    fn hover_reaches_a_widget_built_inside_an_overlay() {
        use crate::overlay::Modal;
        use crate::widgets::button;
        use lumina::{InteractionContext, PointerEvent, PointerEventKind, Signal};

        crate::reset_build_ids();
        let open = Signal::new(true);
        let modal = Modal::new(&open)
            .content(|| {
                View::new()
                    .style(Style::new().size(200.0, 120.0))
                    .child(button("Hi").build())
            })
            .build();
        let root = View::new()
            .style(Style::new().size(800.0, 600.0))
            .child(modal);
        let mut tree = ViewTree::new(root).unwrap();
        tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
        let mut m = MockMeasurer;
        tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();

        let layer = tree.overlays().next().expect("modal layer");
        let key = format!("{}::hi", layer.key);
        let mut keys = Vec::new();
        layer.tree.for_each_view(|v| {
            if let Some(k) = v.get_key() {
                keys.push(k.to_owned());
            }
        });
        let (_, local) = layer
            .tree
            .view_by_key(&key)
            .unwrap_or_else(|| panic!("button in the overlay tree; keys: {keys:?}"));
        let (ox, oy) = layer
            .tree
            .transform()
            .map(|t| t.offset)
            .unwrap_or((0.0, 0.0));
        let (x, y) = (
            ox + local.x + local.width / 2.0,
            oy + local.y + local.height / 2.0,
        );

        let mut state = InteractionContext::new();
        tree.handle_pointer_event(&mut state, PointerEvent::new(x, y), PointerEventKind::Move);
        assert_eq!(
            state.hovered(),
            Some(key.as_str()),
            "pointer at ({x}, {y}) over button bounds {local:?} with overlay offset ({ox}, {oy})"
        );
    }

    #[test]
    fn hovering_a_submenu_item_in_an_open_menu_opens_the_submenu() {
        // The menu_demo failure, headless: open the File menu, rest the
        // pointer on its submenu item, let the open delay elapse, and the
        // submenu must resolve as a second layer.
        use crate::widgets::{menu_bar, menu_bar_item, menu_item};
        use lumina::{InteractionContext, PointerEvent, PointerEventKind};

        crate::reset_build_ids();
        let mut ctx = InteractionContext::new();
        let timer = ctx.timer_handle();

        let bar = menu_bar(vec![menu_bar_item(
            "File",
            vec![
                menu_item("New").into(),
                menu_item("Open Recent")
                    .submenu(vec![menu_item("project.rs").into()])
                    .into(),
            ],
        )])
        .timer(timer)
        .build();
        let root = View::new()
            .style(Style::new().size(800.0, 600.0))
            .child(bar);
        let mut tree = ViewTree::new(root).unwrap();
        tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
        let mut m = MockMeasurer;
        tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();

        // Click the title to open the File menu.
        let mut title_id = None;
        tree.for_each_view(|v| {
            if title_id.is_none() && v.get_user_data::<OverlayRegistration>().is_some() {
                title_id = Some(v.id());
            }
        });
        let title = tree
            .get_bounds(title_id.expect("menu bar title carries the dropdown registration"))
            .expect("title bounds");
        let (tx, ty) = (title.x + title.width / 2.0, title.y + title.height / 2.0);
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(tx, ty), PointerEventKind::Down);
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(tx, ty), PointerEventKind::Up);
        tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();
        assert_eq!(tree.overlays().count(), 1, "the File menu is open");

        // Rest the pointer on the submenu item.
        let layer = tree.overlays().next().unwrap();
        let mut item_id = None;
        layer.tree.for_each_view(|v| {
            if item_id.is_none() && v.get_user_data::<OverlayRegistration>().is_some() {
                item_id = Some(v.id());
            }
        });
        let item = layer
            .tree
            .get_bounds(item_id.expect("submenu trigger in the menu layer"))
            .expect("submenu item bounds");
        let (ox, oy) = layer
            .tree
            .transform()
            .map(|t| t.offset)
            .unwrap_or((0.0, 0.0));
        let (ix, iy) = (
            ox + item.x + item.width / 2.0,
            oy + item.y + item.height / 2.0,
        );
        tree.handle_pointer_event(&mut ctx, PointerEvent::new(ix, iy), PointerEventKind::Move);

        // Let the theme's open delay elapse.
        ctx.tick_timers(1.0);
        tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();

        assert_eq!(
            tree.overlays().count(),
            2,
            "the submenu resolves as a second layer once the open delay elapses"
        );
    }

    #[test]
    fn mouse_enter_fires_for_a_widget_built_inside_an_overlay() {
        // Hover *state* reaching an overlay is not the same as the view's own
        // on_mouse_enter running. A submenu opens from that handler, so if the
        // handler is skipped the submenu can never appear no matter how
        // correct its timing is.
        use crate::overlay::Modal;
        use lumina::{InteractionContext, PointerEvent, PointerEventKind, Signal};
        use std::cell::Cell;
        use std::rc::Rc;

        crate::reset_build_ids();
        let entered = Rc::new(Cell::new(0u32));
        let open = Signal::new(true);
        let modal = Modal::new(&open)
            .content({
                let entered = entered.clone();
                move || {
                    let entered = entered.clone();
                    View::new().style(Style::new().size(200.0, 120.0)).child(
                        View::new()
                            .key("inner-target")
                            .style(Style::new().size(80.0, 24.0))
                            .on_mouse_enter(move |_| {
                                entered.set(entered.get() + 1);
                                lumina::EventResult::Propagate
                            }),
                    )
                }
            })
            .build();
        let root = View::new()
            .style(Style::new().size(800.0, 600.0))
            .child(modal);
        let mut tree = ViewTree::new(root).unwrap();
        tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
        let mut m = MockMeasurer;
        tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();

        let layer = tree.overlays().next().expect("modal layer");
        let (_, local) = layer
            .tree
            .view_by_key("inner-target")
            .expect("target in the overlay tree");
        let (ox, oy) = layer
            .tree
            .transform()
            .map(|t| t.offset)
            .unwrap_or((0.0, 0.0));
        let (x, y) = (
            ox + local.x + local.width / 2.0,
            oy + local.y + local.height / 2.0,
        );

        let mut state = InteractionContext::new();
        tree.handle_pointer_event(&mut state, PointerEvent::new(x, y), PointerEventKind::Move);

        assert_eq!(
            state.hovered(),
            Some("inner-target"),
            "hover state reaches the overlay view"
        );
        assert_eq!(
            entered.get(),
            1,
            "on_mouse_enter must fire for a view inside overlay content"
        );
    }

    /// A select inside a modal: hovering a row of its open dropdown must
    /// still be highlighted after the next frame rebuilds both overlays.
    #[test]
    fn a_menu_row_hovered_inside_a_modal_stays_highlighted_across_frames() {
        use crate::overlay::Modal;
        use crate::widgets::select;
        use lumina::{InteractionContext, PointerEvent, PointerEventKind, Signal};

        crate::reset_build_ids();
        let modal_open = Signal::new(true);
        let selected = Signal::new(None);
        let dropdown_open = Signal::new(true);
        let content = {
            let (selected, dropdown_open) = (selected.clone(), dropdown_open.clone());
            move || {
                View::new()
                    .style(Style::new().size(300.0, 200.0))
                    .child(select(&["A", "B", "C"], &selected, &dropdown_open).build())
            }
        };
        let root = View::new()
            .style(Style::new().size(800.0, 600.0))
            .child(Modal::new(&modal_open).content(content).build());
        let mut tree = ViewTree::new(root).unwrap();
        tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
        let mut m = MockMeasurer;
        let mut frame = |tree: &mut ViewTree| {
            crate::reset_build_ids();
            tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();
        };
        frame(&mut tree);

        // Row "B" of the dropdown opened from inside the modal. Nested
        // overlays are hoisted into the main tree's layer list, positioned
        // in window coordinates.
        let row = |tree: &ViewTree| {
            let modal = tree
                .overlays()
                .find(|o| o.parent.is_none())
                .expect("modal layer");
            let dropdown = tree
                .overlays()
                .find(|o| o.parent.is_some())
                .expect("dropdown layer");
            assert_eq!(
                dropdown.parent.as_deref(),
                Some(modal.key.as_str()),
                "a hoisted layer keeps the link to the layer it was opened from"
            );
            let mut key = None;
            dropdown.tree.for_each_view(|v| {
                if let Some(k) = v.get_key()
                    && k.ends_with("/1")
                {
                    key = Some(k.to_owned());
                }
            });
            let key = key.expect("row 1 in the dropdown");
            let (_, local) = dropdown.tree.view_by_key(&key).expect("row bounds");
            let (dx, dy) = dropdown
                .tree
                .transform()
                .map(|t| t.offset)
                .unwrap_or((0.0, 0.0));
            (
                key,
                dx + local.x + local.width / 2.0,
                dy + local.y + local.height / 2.0,
            )
        };
        let (key, x, y) = row(&tree);
        let menu_id = key.rsplit_once('/').expect("menu id prefix").0.to_owned();

        let mut state = InteractionContext::new();
        tree.handle_pointer_event(&mut state, PointerEvent::new(x, y), PointerEventKind::Move);
        assert_eq!(state.hovered(), Some(key.as_str()));
        assert_eq!(
            crate::widgets::menu::cached_highlight(&menu_id).get_untracked(),
            Some(1),
            "the row's mouse-enter highlights it"
        );

        frame(&mut tree);
        let (rebuilt_key, _, _) = row(&tree);
        assert_eq!(rebuilt_key, key, "row keys are stable across frames");
        assert_eq!(
            crate::widgets::menu::cached_highlight(&menu_id).get_untracked(),
            Some(1),
            "the highlight survives the frame that rebuilds the modal and its dropdown"
        );
    }

    #[test]
    fn presentation_overlays_size_to_their_box_not_the_window() {
        // width/height-percent content must fill the presentation's anchored box,
        // not stretch to the whole window on relayout — the bug that made a drawer
        // slide in from mid-screen and a sheet barely move on dismiss.

        // A 280px leading drawer is 280 wide and full-height.
        let drawer = filling_overlay_bounds(Presentation::drawer(DrawerEdge::Leading, 280.0));
        assert!(
            (drawer.width - 280.0).abs() < 1.0,
            "drawer width {}",
            drawer.width
        );
        assert!(
            (drawer.height - 600.0).abs() < 1.0,
            "drawer height {}",
            drawer.height
        );

        // A medium sheet (Detent::MEDIUM = 0.5) is full-width and half-height —
        // not the full 600 the window relayout used to give it.
        let sheet = filling_overlay_bounds(Presentation::sheet());
        assert!(
            (sheet.width - 800.0).abs() < 1.0,
            "sheet width {}",
            sheet.width
        );
        assert!(
            (sheet.height - 300.0).abs() < 1.0,
            "sheet height {}",
            sheet.height
        );
    }

    /// The first view in `view`'s subtree that carries text.
    fn first_text(view: &View) -> Option<&lumina::TextContent> {
        view.text_content()
            .or_else(|| view.child_views().iter().find_map(first_text))
    }

    #[test]
    fn overlay_text_is_measured_against_the_tokens_of_the_tree_below() {
        // The resolver lays overlay trees out itself to size and place them,
        // so they must carry the host tree's tokens before that layout, not
        // only once the engine installs the layer.
        let mut tokens = lumina::DesignTokens::default();
        tokens.density.text = lumina::TextDensity::Compact;
        let mut reg = presentation_reg(Presentation::modal(), true);
        reg.content = Rc::new(|| View::new().text("Hello"));
        let view = View::new()
            .key("p")
            .user_data(OverlayRegistration::Presentation(reg));
        let mut main = ViewTree::new(view).expect("tree");
        main.set_design_tokens(tokens);

        let resolver = StandardResolver::new();
        let mut m = MockMeasurer;
        let layers = resolver.resolve(&main, &mut m, (800.0, 600.0));
        let layer = layers.first().expect("modal layer");

        assert_eq!(layer.tree.design_tokens(), &tokens);
        let text = first_text(layer.tree.root()).expect("text");
        assert_eq!(text.font_size, 13.0, "compact body, not the default 14");
    }

    /// Builds a tree whose root carries a presentation registration under `key`.
    fn tree_with_presentation(presentation: Presentation) -> (ViewTree, lumina::Signal<bool>) {
        let reg = presentation_reg(presentation, true);
        let visible = reg.visible.clone();
        let view = View::new()
            .key("p")
            .user_data(OverlayRegistration::Presentation(reg));
        (ViewTree::new(view).expect("tree"), visible)
    }

    #[test]
    fn escape_dismisses_a_dismissible_presentation() {
        let (tree, visible) = tree_with_presentation(Presentation::sheet());
        let resolver = StandardResolver::new();
        assert!(
            resolver.handle_escape(&tree, "p"),
            "sheet dismisses on Escape"
        );
        assert!(!visible.get(), "Escape clears the visibility signal");
    }

    #[test]
    fn escape_leaves_explicit_only_presentation_open() {
        // Fullscreen is explicit-dismiss only (dismiss_on_escape == false): the
        // resolver declines, so the engine swallows Escape without closing it.
        let (tree, visible) = tree_with_presentation(Presentation::fullscreen());
        let resolver = StandardResolver::new();
        assert!(!resolver.handle_escape(&tree, "p"));
        assert!(visible.get(), "fullscreen stays open on Escape");
    }

    #[test]
    fn escape_ignores_unknown_key() {
        let (tree, visible) = tree_with_presentation(Presentation::modal());
        let resolver = StandardResolver::new();
        assert!(!resolver.handle_escape(&tree, "no-such-key"));
        assert!(visible.get());
    }

    #[test]
    fn standard_resolver_starts_empty() {
        let resolver = StandardResolver::new();
        assert!(resolver.tooltip_states.borrow().is_empty());
        assert!(resolver.hovered_target.borrow().is_none());
    }

    /// A 160×100 content popover registration.
    fn popover_reg(visible: bool) -> PopoverRegistration {
        PopoverRegistration {
            visible: lumina::Signal::new(visible),
            content: Rc::new(|| View::new().style(Style::new().width(160.0).height(100.0))),
            ..PopoverRegistration::default()
        }
    }

    fn popover_layer(reg: &PopoverRegistration) -> Option<OverlayLayer> {
        let resolver = StandardResolver::new();
        let anchor = Rect {
            x: 100.0,
            y: 50.0,
            width: 40.0,
            height: 24.0,
        };
        let mut m = MockMeasurer;
        let mut measurer: &mut dyn TextMeasurer = &mut m;
        resolver.resolve_popover("pop", reg, || anchor, &mut measurer, (800.0, 600.0))
    }

    #[test]
    fn popover_hidden_yields_no_layer() {
        assert!(popover_layer(&popover_reg(false)).is_none());
    }

    #[test]
    fn popover_content_is_cached_across_frames_and_invalidates_on_signal_and_close() {
        let visible = lumina::Signal::new(true);
        let counter = lumina::Signal::new(0u32);
        let builds = Rc::new(Cell::new(0usize));

        let builds_cb = Rc::clone(&builds);
        let counter_cb = counter.clone();
        let reg = PopoverRegistration {
            visible: visible.clone(),
            content: Rc::new(move || {
                let _ = counter_cb.get();
                builds_cb.set(builds_cb.get() + 1);
                View::new().style(Style::new().width(160.0).height(100.0))
            }),
            ..PopoverRegistration::default()
        };

        let root = View::new()
            .style(Style::new().width(800.0).height(600.0))
            .child(
                View::new()
                    .key("pop-trigger")
                    .style(Style::new().width(120.0).height(32.0))
                    .user_data(OverlayRegistration::Popover(reg)),
            );
        let mut tree = ViewTree::new(root).expect("tree");
        tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
        let mut measurer = MockMeasurer;

        // First layout builds the popover content once.
        tree.compute_layout_with_text(800.0, 600.0, &mut measurer)
            .expect("layout 1");
        assert_eq!(builds.get(), 1);

        // Unchanged second layout hits CachedPopover (ResolvedOverlay::Keep) — zero rebuilds.
        tree.compute_layout_with_text(800.0, 600.0, &mut measurer)
            .expect("layout 2");
        assert_eq!(
            builds.get(),
            1,
            "unchanged popover must be kept across frames"
        );

        // Mutating a tracked signal inside content invalidates the cache on the next layout.
        counter.set(1);
        tree.compute_layout_with_text(800.0, 600.0, &mut measurer)
            .expect("layout 3");
        assert_eq!(builds.get(), 2, "signal change inside popover must rebuild");

        // Closing and reopening drops the cache and rebuilds fresh.
        visible.set(false);
        tree.compute_layout_with_text(800.0, 600.0, &mut measurer)
            .expect("layout 4");
        visible.set(true);
        tree.compute_layout_with_text(800.0, 600.0, &mut measurer)
            .expect("layout 5");
        assert_eq!(builds.get(), 3, "reopening popover must rebuild fresh");
    }

    #[test]
    fn popover_blocks_pointer_without_trapping_focus() {
        let layer = popover_layer(&popover_reg(true)).expect("visible popover yields a layer");
        assert!(
            layer.blocks_pointer,
            "outside-click dismiss requires blocking"
        );
        assert_eq!(
            layer.focus,
            OverlayFocus::InTabOrder,
            "focus trap is opt-in: Tab passes through the popover"
        );

        let trapping = popover_layer(&PopoverRegistration {
            trap_focus: true,
            ..popover_reg(true)
        })
        .unwrap();
        assert_eq!(trapping.focus, OverlayFocus::Trapped);
    }

    #[test]
    fn popover_anchors_below_start_with_offset() {
        let layer = popover_layer(&popover_reg(true)).unwrap();
        let (x, y) = layer_offset(&layer);
        assert_eq!(x, 100.0, "BottomStart shares the anchor's left edge");
        assert_eq!(y, 50.0 + 24.0 + 6.0, "below the anchor plus the 6px offset");
    }

    #[test]
    fn popover_themed_surface_adds_panel_padding() {
        // The themed wrapper must add the theme's panel chrome around the
        // content; the bare surface must not. Compare laid-out sizes.
        let themed = popover_layer(&popover_reg(true)).unwrap();
        let bare = popover_layer(&PopoverRegistration {
            surface: PopoverSurface::Bare,
            ..popover_reg(true)
        })
        .unwrap();

        let themed_bounds = themed.tree.cached_bounds().unwrap();
        let bare_bounds = bare.tree.cached_bounds().unwrap();
        assert_eq!(bare_bounds.width, 160.0);
        assert_eq!(bare_bounds.height, 100.0);

        let theme = crate::theme::ThemeContext::current_theme();
        let popover = theme.popover_theme();
        let inset = popover.padding + popover.border_width;
        assert_eq!(themed_bounds.width, 160.0 + 2.0 * inset);
        assert_eq!(themed_bounds.height, 100.0 + 2.0 * inset);
    }

    /// Builds a tree whose root carries a popover registration under `key`.
    fn tree_with_popover(reg: PopoverRegistration) -> (ViewTree, lumina::Signal<bool>) {
        let visible = reg.visible.clone();
        let view = View::new()
            .key("pop")
            .user_data(OverlayRegistration::Popover(reg));
        (ViewTree::new(view).expect("tree"), visible)
    }

    #[test]
    fn popover_dismisses_on_escape_and_outside_click() {
        let (tree, visible) = tree_with_popover(popover_reg(true));
        let resolver = StandardResolver::new();
        assert!(resolver.handle_escape(&tree, "pop"));
        assert!(!visible.get(), "Escape clears the visibility signal");

        let (tree, visible) = tree_with_popover(popover_reg(true));
        assert!(resolver.handle_backdrop_click(&tree, "pop"));
        assert!(!visible.get(), "outside click clears the visibility signal");
    }

    #[test]
    fn popover_dismiss_opt_outs_are_honored() {
        let resolver = StandardResolver::new();

        let (tree, visible) = tree_with_popover(PopoverRegistration {
            dismiss_on_escape: false,
            ..popover_reg(true)
        });
        assert!(!resolver.handle_escape(&tree, "pop"));
        assert!(visible.get(), "escape opt-out keeps the popover open");

        let (tree, visible) = tree_with_popover(PopoverRegistration {
            dismiss_on_outside: false,
            ..popover_reg(true)
        });
        assert!(!resolver.handle_backdrop_click(&tree, "pop"));
        assert!(
            visible.get(),
            "outside-click opt-out keeps the popover open"
        );
    }

    #[test]
    fn popover_restores_focus_to_trigger_on_escape_and_signal_close() {
        use lumina::{InteractionContext, Key, KeyEvent, Modifiers, Signal};

        let visible = Signal::new(false);
        let vis_for_btn = visible.clone();
        let trigger = crate::widgets::button("Guide").key("guide-trigger").build();
        let pop = crate::overlay::Popover::new(&visible)
            .key("guide-trigger")
            .trap_focus(true)
            .trigger(trigger)
            .content(move || {
                let v = vis_for_btn.clone();
                crate::widgets::button("Done")
                    .key("guide-done")
                    .build()
                    .on_click(move || v.set(false))
            })
            .build();

        let root = View::new()
            .style(Style::new().width(800.0).height(600.0).row())
            .child(pop);
        let mut tree = ViewTree::new(root).expect("tree");
        tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));

        let mut ctx = InteractionContext::new();
        let mut measurer = MockMeasurer;

        // Focus trigger, open popover, lay out, and Tab inside.
        ctx.layout_frame(&mut tree, 800.0, 600.0, 0.0, &mut measurer)
            .expect("initial layout");
        assert!(tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Tab, Modifiers::default())));
        assert_eq!(ctx.focused(), Some("guide-trigger"));

        visible.set(true);
        ctx.layout_frame(&mut tree, 800.0, 600.0, 0.0, &mut measurer)
            .expect("open layout");
        assert!(tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Tab, Modifiers::default())));
        assert_eq!(ctx.focused(), Some("guide-done"));

        // Escape dismisses and returns focus to the trigger immediately.
        assert!(tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Escape, Modifiers::default())));
        assert!(!visible.get());
        assert_eq!(ctx.focused(), Some("guide-trigger"));
        assert!(ctx.is_focus_visible());

        // Reopen, Tab to Done, and activate Done with Enter: layout marks the
        // popover closing and returns focus to the trigger.
        visible.set(true);
        ctx.layout_frame(&mut tree, 800.0, 600.0, 0.0, &mut measurer)
            .expect("reopen layout");
        assert!(tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Tab, Modifiers::default())));
        assert_eq!(ctx.focused(), Some("guide-done"));

        assert!(tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Enter, Modifiers::default())));
        assert!(!visible.get());
        ctx.layout_frame(&mut tree, 800.0, 600.0, 0.0, &mut measurer)
            .expect("close layout");
        assert_eq!(ctx.focused(), Some("guide-trigger"));
        assert!(ctx.is_focus_visible());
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
        assert!(
            (arrow_pos - 0.5).abs() < 0.01,
            "arrow should be centered: {arrow_pos}"
        );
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
        assert!(
            (arrow_pos - 0.5).abs() < 0.01,
            "narrow anchor arrow: {arrow_pos}"
        );

        // For the stretched anchor, the tooltip centers over a much wider area,
        // but the arrow position is still computed to point at anchor center
        let stretched_cx = stretched_anchor.x + stretched_anchor.width / 2.0; // 200.0
        let arrow_pos_stretched = ((stretched_cx - x) / tooltip_width).clamp(0.1, 0.9);
        assert!(
            (arrow_pos_stretched - 0.5).abs() < 0.01,
            "stretched anchor arrow: {arrow_pos_stretched}"
        );
    }

    /// Centred on an anchor whose width differs from its own by an odd
    /// number, or at a click between pixels, an overlay still sits on whole
    /// pixels, as every laid-out box does.
    #[test]
    fn anchored_overlays_sit_on_whole_pixels() {
        let anchor = Rect {
            x: 100.0,
            y: 50.0,
            width: 41.0,
            height: 30.0,
        };
        let (x, y, _) = compute_anchored_position(
            &anchor,
            (20.0, 10.0),
            Alignment::Bottom,
            4.0,
            false,
            (800.0, 600.0),
        );
        assert_eq!((x, y), (111.0, 84.0), "centred 110.5 rounds to a pixel");

        let click = Rect {
            x: 200.3,
            y: 99.6,
            width: 0.0,
            height: 0.0,
        };
        let (x, y, _) = compute_anchored_position(
            &click,
            (80.0, 40.0),
            Alignment::BottomStart,
            0.0,
            false,
            (800.0, 600.0),
        );
        assert_eq!((x, y), (200.0, 100.0));
    }

    /// A tooltip whose pointer is a fractional height, as the glass
    /// theme's is, still keeps its gap to its trigger: it is placed by the
    /// size layout gave it, not by its body plus the pointer's height.
    #[test]
    fn a_tooltip_with_a_fractional_pointer_keeps_its_gap() {
        let glass = crate::theme::GlassTheme::new();
        assert_eq!(
            crate::theme::Theme::tooltip_theme(&glass)
                .arrow_size
                .fract(),
            0.5
        );
        ThemeContext::set_current(ThemeContext::new(glass.clone(), glass));
        let resolver = StandardResolver::new();
        let reg = TooltipRegistration {
            content: TooltipContent::Text("Save".into()),
            delay: Duration::ZERO,
            ..Default::default()
        };
        let anchor = Rect {
            x: 100.0,
            y: 100.0,
            width: 80.0,
            height: 30.0,
        };
        let mut m = MockMeasurer;
        let mut measurer: &mut dyn TextMeasurer = &mut m;
        let mut layer = None;
        for _ in 0..2 {
            layer = resolver.resolve_tooltip(
                "tip",
                &reg,
                || anchor,
                true,
                false,
                &mut measurer,
                (800.0, 600.0),
            );
        }
        let layer = layer.expect("a hovered tooltip past its delay shows");
        let height = layer.tree.cached_bounds().expect("laid out").height;
        let (_, y) = layer.tree.transform().expect("placed").offset;
        assert_eq!(y + height + reg.offset, anchor.y, "the gap to the trigger");
        ThemeContext::set_current(ThemeContext::system());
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
        assert!(
            (arrow_pos - 0.25).abs() < 0.01,
            "clamped arrow: {arrow_pos}"
        );
    }

    /// Full engine→resolver Escape path — ported from the main-branch Modal
    /// tests and re-pointed at `Presentation`. A real key event flows
    /// `handle_key_event` → `try_escape_dismiss` → `handle_escape` and dismisses
    /// (or is swallowed by) the overlay. The unknown-key case is already covered
    /// by `escape_ignores_unknown_key` above, so it is not duplicated here.
    mod escape_engine_path {
        use super::*;
        use lumina::{InteractionContext, Key, KeyEvent, Modifiers, Signal};
        use std::rc::Rc;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::{Arc, Mutex};

        fn modal_reg(
            visible: &Signal<bool>,
            dismiss_on_escape: bool,
            on_dismiss: Option<Rc<dyn Fn(UserDismissReason)>>,
        ) -> OverlayRegistration {
            OverlayRegistration::Presentation(PresentationRegistration {
                visible: visible.clone(),
                content: Rc::new(|| View::new().style(Style::new().width(200.0).height(100.0))),
                presentation: Presentation::modal(),
                backdrop: ModalBackdrop::None,
                dismiss_on_backdrop: true,
                dismiss_on_escape,
                dismiss_on_swipe: false,
                drag: Signal::new(None),
                drag_release: Signal::new(None),
                trap_focus: true,
                on_dismiss,
                theme_scope: None,
            })
        }

        /// Build a main tree with one keyed presentation carrier, install the
        /// resolver, and resolve overlays so the engine has a layer to act on.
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
        fn presentation_dismissed_by_escape_through_engine() {
            let visible = Signal::new(true);
            let reason: Arc<Mutex<Option<UserDismissReason>>> = Arc::new(Mutex::new(None));
            let on_dismiss: Rc<dyn Fn(UserDismissReason)> = Rc::new({
                let reason = reason.clone();
                move |r| *reason.lock().unwrap() = Some(r)
            });

            let mut tree = tree_with_modal(&visible, modal_reg(&visible, true, Some(on_dismiss)));
            assert_eq!(
                tree.overlay_count(),
                1,
                "presentation resolved into an overlay layer"
            );

            let mut state = InteractionContext::new();
            let consumed = tree.handle_key_event(
                &mut state,
                KeyEvent::down(Key::Escape, Modifiers::default()),
            );

            assert!(consumed, "Escape is consumed by the presentation");
            assert!(!visible.get(), "visible signal set to false");
            assert_eq!(
                *reason.lock().unwrap(),
                Some(UserDismissReason::PressedEscape),
                "on_dismiss fired with PressedEscape"
            );
            // The presentation begins its close animation rather than vanishing;
            // `update_overlay_animations` drops it once the spring settles.
            assert!(
                tree.overlays().next().is_some_and(|o| o.is_closing),
                "the presentation begins closing"
            );
            for _ in 0..300 {
                tree.update_overlay_animations(0.016);
            }
            assert_eq!(tree.overlay_count(), 0, "removed once the close settles");
        }

        #[test]
        fn dismiss_on_escape_false_is_not_removed() {
            let visible = Signal::new(true);
            let mut tree = tree_with_modal(&visible, modal_reg(&visible, false, None));
            assert_eq!(tree.overlay_count(), 1);

            let mut state = InteractionContext::new();
            let consumed = tree.handle_key_event(
                &mut state,
                KeyEvent::down(Key::Escape, Modifiers::default()),
            );

            // The resolver declines (dismiss_on_escape == false). The presentation
            // blocks pointer, so the engine swallows Escape rather than letting it
            // leak, but the overlay stays open.
            assert!(
                consumed,
                "a blocking presentation swallows Escape even when it declines"
            );
            assert!(visible.get(), "presentation stays visible");
            assert_eq!(tree.overlay_count(), 1, "overlay remains");
        }

        #[test]
        fn on_dismiss_not_fired_when_escape_declined() {
            let visible = Signal::new(true);
            let fired = Arc::new(AtomicBool::new(false));
            let on_dismiss: Rc<dyn Fn(UserDismissReason)> = Rc::new({
                let fired = fired.clone();
                move |_| fired.store(true, Ordering::SeqCst)
            });

            let mut tree = tree_with_modal(&visible, modal_reg(&visible, false, Some(on_dismiss)));
            let mut state = InteractionContext::new();
            tree.handle_key_event(
                &mut state,
                KeyEvent::down(Key::Escape, Modifiers::default()),
            );

            assert!(
                !fired.load(Ordering::SeqCst),
                "on_dismiss only fires on actual dismissal"
            );
        }
    }

    // --- screen transitions --------------------------------------------------

    mod screen_transition {
        use super::*;
        use crate::nav::{EntryScope, NavPath, NavigationStack};

        #[derive(Clone, PartialEq)]
        enum R {
            Home,
            Detail,
        }

        fn screen(route: &R, _: &EntryScope) -> View {
            match route {
                R::Home => View::new().text("home"),
                R::Detail => View::new().text("detail"),
            }
        }

        fn build(nav: &NavPath<R>) -> View {
            NavigationStack::new(nav).destination(screen).build()
        }

        #[test]
        fn begins_keeps_and_clears_with_completion_handshake() {
            let nav = NavPath::new(R::Home);

            let mut tree = ViewTree::new(build(&nav)).expect("tree");
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            let mut m = MockMeasurer;

            // Initial screen: no transition.
            tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();
            assert!(
                tree.screen_transition().is_none(),
                "the initial screen does not transition"
            );

            // Navigate, rebuild (as the build effect would), and lay out: the
            // resolver should begin a transition at rest.
            nav.push(R::Detail);
            tree.set_root(build(&nav)).unwrap();
            tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();
            assert!(
                tree.screen_transition().is_some(),
                "a push begins a screen transition"
            );
            assert_eq!(tree.screen_transition().unwrap().progress, 0.0);

            // While running, repeated layouts Keep the same spring (no rebuild
            // of the two screens).
            for _ in 0..3 {
                tree.update_screen_transition(0.016);
            }
            let progress = tree.screen_transition().unwrap().progress;
            assert!(progress > 0.0, "the spring advanced");
            tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();
            assert_eq!(
                tree.screen_transition().unwrap().progress,
                progress,
                "Keep preserves the running spring"
            );

            // Drive to settle, then lay out: the completion signal flips while
            // the settled snapshot stays composited for this frame (the live
            // screen is hidden until the rebuild lands).
            let mut guard = 0;
            while tree.update_screen_transition(0.016) && guard < 600 {
                guard += 1;
            }
            assert!(tree.screen_transition().unwrap().is_completed());
            tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();
            assert!(
                nav.pending_transition().is_some_and(|p| p.completed.get()),
                "settle flips the completion handshake signal"
            );
            assert!(
                tree.screen_transition().is_some(),
                "settled snapshot stays up until the post-settle rebuild reveals the live screen"
            );

            // Rebuild (drops the registration and restores live screen
            // opacity) and lay out: now the transition clears cleanly.
            tree.set_root(build(&nav)).unwrap();
            tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();
            assert!(
                tree.screen_transition().is_none(),
                "a settled transition clears once the post-settle rebuild lands"
            );
            assert!(
                nav.pending_transition().is_none(),
                "post-settle rebuild clears the pending transition record"
            );
        }

        /// Screens without an explicit root background rely on the window clear
        /// colour when resting, so their transition snapshots must fill the
        /// viewport with an opaque theme backing page and the live destination
        /// screen underneath must stay hidden while the transition runs.
        #[test]
        fn transition_snapshots_are_opaque_full_viewport_and_live_screen_is_hidden() {
            ThemeContext::ensure_current();
            let expected_bg = ThemeContext::current_theme().colors().background;
            let nav = NavPath::new(R::Home);

            let mut tree = ViewTree::new(build(&nav)).expect("tree");
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            let mut m = MockMeasurer;
            tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();
            let resting_text = tree.generate_positioned_text(None);
            assert!(
                !resting_text.is_empty() && resting_text.iter().all(|t| t.color[3] > 0.99),
                "resting live screen text must be visible"
            );

            // Push Detail: the live tree now mounts Detail hidden underneath
            // while opaque full-viewport snapshots animate the slide.
            nav.push(R::Detail);
            tree.set_root(build(&nav)).unwrap();
            tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();
            let hidden_text = tree.generate_positioned_text(None);
            assert!(
                hidden_text.iter().all(|t| t.color[3] == 0.0),
                "live destination screen text must be hidden while transition snapshots draw"
            );

            let st = tree.screen_transition().expect("transition running");
            for (name, snap) in [("outgoing", &st.outgoing), ("incoming", &st.incoming)] {
                let bounds = snap.cached_bounds().expect("snapshot laid out");
                assert_eq!(
                    (bounds.width, bounds.height),
                    (800.0, 600.0),
                    "{name} snapshot must fill the viewport"
                );
                let quads = snap.generate_quads();
                assert!(
                    quads.iter().any(|q| {
                        let b = q.bounds();
                        let bg = q.style.background;
                        (b[2] - 800.0).abs() < 0.5
                            && (b[3] - 600.0).abs() < 0.5
                            && (bg.linear_r() - expected_bg.linear_r()).abs() < 1e-4
                            && (bg.linear_g() - expected_bg.linear_g()).abs() < 1e-4
                            && (bg.linear_b() - expected_bg.linear_b()).abs() < 1e-4
                            && (bg.alpha() - expected_bg.alpha()).abs() < 1e-4
                    }),
                    "{name} snapshot must paint an opaque full-viewport theme backing quad"
                );
            }

            // Settle, rebuild, and confirm the live screen is visible again.
            let mut guard = 0;
            while tree.update_screen_transition(0.016) && guard < 600 {
                guard += 1;
            }
            tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();
            tree.set_root(build(&nav)).unwrap();
            tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();
            let settled_text = tree.generate_positioned_text(None);
            assert!(
                !settled_text.is_empty() && settled_text.iter().all(|t| t.color[3] > 0.99),
                "live destination screen must be visible again after settle rebuild"
            );
            assert!(tree.screen_transition().is_none());
        }

        /// Reproduces an in-screen signal updating mid-transition (e.g. a
        /// `ScrollView` learning its initial bounds on its first visit to a
        /// screen): `patch_subtree` replaces the screen's root view, and the
        /// `NavTransitionRegistration` must survive it so the transition
        /// finishes cleanly instead of clearing early and stranding the live
        /// screen hidden.
        #[test]
        fn mid_transition_patch_subtree_preserves_registration_and_reveals_screen() {
            let nav = NavPath::new(R::Home);
            let scroll_bounds_rev = lumina::Signal::new(0usize);
            let build_with_signal = || {
                let rev = scroll_bounds_rev.clone();
                NavigationStack::new(&nav)
                    .destination(move |route, _| match route {
                        R::Home => View::new().text("home"),
                        R::Detail => {
                            let n = rev.get();
                            View::new().text(format!("detail-{n}"))
                        }
                    })
                    .build()
            };

            let mut tree = ViewTree::new(build_with_signal()).expect("tree");
            crate::sync_components(&tree);
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            let mut m = MockMeasurer;
            tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();

            // Push Detail and start the transition.
            nav.push(R::Detail);
            tree.set_root(build_with_signal()).unwrap();
            crate::sync_components(&tree);
            tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();
            assert!(tree.screen_transition().is_some());

            // Simulate an in-screen signal update (e.g. `drive_bounds`) firing
            // `patch_subtree` on the hidden destination screen mid-transition.
            scroll_bounds_rev.set(1);
            let patched = crate::process_partial_updates(&mut tree, |k, e| {
                panic!("patch_subtree({k}) failed: {e}");
            });
            assert_eq!(patched, 1, "active screen component should patch");

            // Next frame: the transition must still be running, not cleared.
            tree.update_screen_transition(0.016);
            tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();
            assert!(
                tree.screen_transition().is_some(),
                "mid-transition patch_subtree must not drop NavTransitionRegistration"
            );

            // Settle, rebuild, and verify the destination screen is visible.
            let mut guard = 0;
            while tree.update_screen_transition(0.016) && guard < 600 {
                guard += 1;
            }
            tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();
            assert!(
                nav.pending_transition().is_some_and(|p| p.completed.get()),
                "transition must still reach completion handshake"
            );
            tree.set_root(build_with_signal()).unwrap();
            crate::sync_components(&tree);
            tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();
            assert!(tree.screen_transition().is_none());
            let final_text = tree.generate_positioned_text(None);
            assert!(
                !final_text.is_empty() && final_text.iter().all(|t| t.color[3] > 0.99),
                "destination screen must not be stranded hidden after transition"
            );
        }

        /// Regression: consecutive `NavigationStack` transitions between
        /// screens that place an unselected chip and a selected chip at the
        /// same positional widget index (Dashboard's `"Backend"` vs Tasks's
        /// `"All"`) must give each transition snapshot its own key scope so
        /// the incoming `"All"` chip renders selected immediately on frame 1
        /// instead of starting a dark->blue style transition frozen at `t = 0`.
        #[test]
        fn consecutive_nav_transitions_do_not_bleed_chip_style_transitions() {
            use crate::widgets::{TextFieldState, chip, text_input};
            use lumina::layout::{InteractionContext, collect_screen_transition_layers};

            #[derive(Clone, PartialEq)]
            enum Page {
                Dashboard,
                Tasks,
            }

            let filter = TextFieldState::new("");
            let nav = NavPath::new(Page::Dashboard);
            let build = {
                let nav = nav.clone();
                let filter = filter.clone();
                move || {
                    crate::widgets::reset_widget_keys();
                    NavigationStack::new(&nav)
                        .destination({
                            let filter = filter.clone();
                            move |route, _| match route {
                                // Two unselected chips: chip-0 ("Design"), chip-1 ("Backend").
                                Page::Dashboard => View::new()
                                    .style(Style::new().column().fill())
                                    .child(chip("Design").selected(false).build())
                                    .child(chip("Backend").selected(false).build()),
                                // text-input-0 ("Filter"), then chip-1 ("All", selected = true).
                                Page::Tasks => View::new()
                                    .style(Style::new().column().fill())
                                    .child(text_input(&filter).build())
                                    .child(chip("All").selected(true).build()),
                            }
                        })
                        .build()
                }
            };

            let mut tree = ViewTree::new(build()).unwrap();
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            crate::sync_components(&tree);
            let mut state = InteractionContext::new();
            let mut m = MockMeasurer;

            let settle_transition =
                |tree: &mut ViewTree, state: &mut InteractionContext, m: &mut MockMeasurer| {
                    let mut guard = 0;
                    while tree.update_screen_transition(0.016) && guard < 600 {
                        guard += 1;
                    }
                    state.layout_frame(tree, 800.0, 600.0, 0.016, m).unwrap();
                    tree.set_root(build()).unwrap();
                    crate::sync_components(tree);
                    state.layout_frame(tree, 800.0, 600.0, 0.016, m).unwrap();
                    crate::run_post_build(state);
                    assert!(tree.screen_transition().is_none());
                };

            // Initial frame on Dashboard.
            state
                .layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .unwrap();
            crate::run_post_build(&mut state);

            // Transition 1: Dashboard -> Tasks, then settle.
            nav.push(Page::Tasks);
            tree.set_root(build()).unwrap();
            crate::sync_components(&tree);
            state
                .layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .unwrap();
            crate::run_post_build(&mut state);
            if let Some(st) = tree.screen_transition() {
                state.init_animations_from_tree(&st.outgoing, Transition::SMOOTH);
                state.init_animations_from_tree(&st.incoming, Transition::SMOOTH);
            }
            settle_transition(&mut tree, &mut state, &mut m);

            // Transition 2: Tasks -> Dashboard (where Dashboard's chip-1 is dark), then settle.
            nav.pop();
            tree.set_root(build()).unwrap();
            crate::sync_components(&tree);
            state
                .layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .unwrap();
            crate::run_post_build(&mut state);
            if let Some(st) = tree.screen_transition() {
                state.init_animations_from_tree(&st.outgoing, Transition::SMOOTH);
                state.init_animations_from_tree(&st.incoming, Transition::SMOOTH);
            }
            settle_transition(&mut tree, &mut state, &mut m);

            // Transition 3: Dashboard -> Tasks again. On frame 1 of this transition,
            // the incoming "All" chip must NOT blend from Dashboard's dark "Backend" chip.
            nav.push(Page::Tasks);
            tree.set_root(build()).unwrap();
            crate::sync_components(&tree);
            state
                .layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .unwrap();
            crate::run_post_build(&mut state);
            if let Some(st) = tree.screen_transition() {
                state.init_animations_from_tree(&st.outgoing, Transition::SMOOTH);
                state.init_animations_from_tree(&st.incoming, Transition::SMOOTH);
            }
            tree.update_screen_transition(0.016);

            let st = tree.screen_transition().expect("transition 3 active");
            let layers = collect_screen_transition_layers(st, &state, (800.0, 600.0));
            let incoming = layers
                .iter()
                .find(|l| l.role == lumina::layout::ScreenRole::Incoming)
                .expect("incoming Tasks layer");
            assert!(
                incoming.content_is_static,
                "fresh incoming snapshot must not inherit an active style transition"
            );

            // Expected selected chip background from the current theme.
            let expected_bg = crate::theme::ThemeContext::current_theme().colors().primary;
            let has_selected_chip_quad =
                incoming
                    .groups
                    .iter()
                    .flat_map(|g| g.quads.iter())
                    .any(|q| {
                        let bg = q.style.background;
                        (bg.linear_r() - expected_bg.linear_r()).abs() < 0.02
                            && (bg.linear_g() - expected_bg.linear_g()).abs() < 0.02
                            && (bg.linear_b() - expected_bg.linear_b()).abs() < 0.02
                            && bg.alpha() > 0.9
                    });
            assert!(
                has_selected_chip_quad,
                "incoming Tasks snapshot must paint the selected 'All' chip in primary blue on frame 1"
            );
        }
    }

    // --- nested overlay dismissal --------------------------------------------

    /// An overlay built inside another overlay's content registers in *that*
    /// overlay's tree, not the main tree the dismiss handlers scan. These guard
    /// the Preferences regression: a `select` dropdown inside a `Modal` that
    /// would not close on outside-click or Escape because the handlers never
    /// found its registration.
    mod nested_dismiss {
        use super::*;
        use lumina::Signal;
        use lumina::layout::OverlayResolver;
        use std::rc::Rc;

        /// Builds a main tree whose root presents a modal whose content carries a
        /// single keyed dropdown (`"dd"`). Returns the tree, the dropdown's shared
        /// visibility signal, and a resolver that has already `resolve()`d once —
        /// so the tree holds both layers, as it does in a live frame.
        fn modal_with_nested_dropdown(
            dismiss_on_outside: bool,
        ) -> (ViewTree, Signal<bool>, StandardResolver) {
            let dropdown_visible = Signal::new(true);
            let content_visible = dropdown_visible.clone();

            let modal = PresentationRegistration {
                visible: Signal::new(true),
                content: Rc::new(move || {
                    View::new()
                        .key("dd")
                        .user_data(OverlayRegistration::Dropdown(DropdownRegistration {
                            visible: content_visible.clone(),
                            dismiss_on_outside,
                            ..DropdownRegistration::default()
                        }))
                }),
                backdrop: ModalBackdrop::None,
                dismiss_on_backdrop: true,
                dismiss_on_escape: true,
                dismiss_on_swipe: false,
                drag: Signal::new(None),
                drag_release: Signal::new(None),
                trap_focus: true,
                presentation: Presentation::modal(),
                on_dismiss: None,
                theme_scope: None,
            };

            let root = View::new()
                .key("modal")
                .user_data(OverlayRegistration::Presentation(modal));
            let mut tree = ViewTree::new(root).expect("tree");
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            let mut m = MockMeasurer;
            tree.compute_layout_with_text(800.0, 600.0, &mut m)
                .expect("layout");
            (tree, dropdown_visible, StandardResolver::new())
        }

        #[test]
        fn backdrop_click_closes_dropdown_nested_in_modal() {
            // The registration lives in the modal's overlay tree, so the
            // main-tree scan misses it and the scan of the live layers must
            // catch it. Pre-fix this returned false and the dropdown stuck open.
            let (tree, visible, resolver) = modal_with_nested_dropdown(true);
            assert!(
                resolver.handle_backdrop_click(&tree, "dd"),
                "nested dropdown dismisses on outside click"
            );
            assert!(!visible.get(), "its shared visibility signal is cleared");
        }

        #[test]
        fn escape_closes_dropdown_nested_in_modal() {
            let (tree, visible, resolver) = modal_with_nested_dropdown(true);
            assert!(
                resolver.handle_escape(&tree, "dd"),
                "nested dropdown dismisses on Escape"
            );
            assert!(!visible.get());
        }

        #[test]
        fn nested_dropdown_opted_out_of_outside_dismiss_stays_open() {
            let (tree, visible, resolver) = modal_with_nested_dropdown(false);
            assert!(
                !resolver.handle_backdrop_click(&tree, "dd"),
                "dismiss_on_outside == false keeps the nested dropdown open"
            );
            assert!(visible.get());
        }

        #[test]
        fn top_level_dropdown_still_dismisses_without_resolve() {
            // Regression guard for the primary path: a dropdown registered on the
            // main tree dismisses via the main-tree scan with no resolve() call,
            // so the (empty) nested registry is never consulted.
            let visible = Signal::new(true);
            let root = View::new()
                .key("dd")
                .user_data(OverlayRegistration::Dropdown(DropdownRegistration {
                    visible: visible.clone(),
                    ..DropdownRegistration::default()
                }));
            let tree = ViewTree::new(root).expect("tree");

            let resolver = StandardResolver::new();
            assert!(
                resolver.handle_backdrop_click(&tree, "dd"),
                "top-level dropdown dismisses via the main-tree scan"
            );
            assert!(!visible.get());
        }
    }

    // ======================================================================
    // Toast stack lifecycle: one keyed card per active toast
    // ======================================================================
    // The stacked-lifetime motion itself is engine-tested (per-view presence);
    // these verify our keys and wiring — the registration resolves to the
    // right layer shape, and dismissing the middle toast removes exactly
    // that key from the rebuilt stack.
    #[cfg(feature = "toast")]
    mod toast_stack {
        use super::*;
        use crate::overlay::ToastLayerExt;
        use crate::widgets::{ToastHost, toast};

        fn host_tree(host: &ToastHost) -> ViewTree {
            crate::reset_build_ids();
            let root = View::new()
                .style(Style::new().width(800.0).height(600.0))
                .toasts(host);
            let mut tree = ViewTree::new(root).expect("tree");
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            tree
        }

        fn layout(tree: &mut ViewTree) {
            let mut m = MockMeasurer;
            tree.compute_layout_with_text(800.0, 600.0, &mut m)
                .expect("layout");
        }

        #[test]
        fn stack_layer_carries_one_keyed_card_per_active_toast() {
            let host = ToastHost::new();
            let ids: Vec<_> = ["a", "b", "c"]
                .iter()
                .map(|m| host.show(toast(*m), Duration::ZERO))
                .collect();
            let mut tree = host_tree(&host);
            layout(&mut tree);

            let layer = tree.overlays().next().expect("toast layer declared");
            assert!(!layer.blocks_pointer, "toasts never block the app");
            assert_eq!(
                layer.focus,
                OverlayFocus::InTabOrder,
                "Tab reaches a toast's buttons"
            );
            assert!(
                layer.hit_test_content,
                "only the cards themselves intercept input"
            );
            assert!(layer.backdrop.is_none());
            for id in &ids {
                assert!(
                    layer.tree.find_view_by_key(&id.to_string()).is_some(),
                    "card keyed {id} present"
                );
            }
        }

        #[test]
        fn dismissing_the_middle_toast_removes_exactly_that_key() {
            let host = ToastHost::new();
            let ids: Vec<_> = ["a", "b", "c"]
                .iter()
                .map(|m| host.show(toast(*m), Duration::ZERO))
                .collect();
            let mut tree = host_tree(&host);
            layout(&mut tree);

            host.dismiss(ids[1]);
            layout(&mut tree);

            let layer = tree.overlays().next().expect("toast layer");
            assert!(layer.tree.find_view_by_key(&ids[0].to_string()).is_some());
            assert!(
                layer.tree.find_view_by_key(&ids[1].to_string()).is_none(),
                "the dismissed key left the rebuilt stack"
            );
            assert!(layer.tree.find_view_by_key(&ids[2].to_string()).is_some());
        }

        #[test]
        fn empty_host_still_declares_an_inert_layer() {
            // The layer exists while the attach does, so the engine can
            // capture exit ghosts when the last toast dismisses. Empty, it
            // renders nothing and (content-hit-tested) consumes nothing.
            let host = ToastHost::new();
            let mut tree = host_tree(&host);
            layout(&mut tree);
            assert_eq!(tree.overlays().count(), 1);
        }

        #[test]
        fn idle_correctness_over_a_timed_toast_lifetime() {
            // The loop must stay awake exactly as long as something owes
            // frames: the enter spring, then the pending auto-dismiss timer,
            // then the exit — and idle after that. (Without a rendered frame
            // there is no cached fragment, so the exit snaps rather than
            // ghosting — the engine's documented graceful path; the ghost is
            // checked in the toast visual tests.)
            let mut ctx = lumina::InteractionContext::new();
            let host = ToastHost::with_timer(ctx.timer_handle());
            let mut tree = host_tree(&host);
            host.show(toast("timed"), Duration::from_millis(200));
            layout(&mut tree);

            // Enter animates, then settles.
            let dt = 1.0 / 60.0;
            let mut ticks = 0;
            while ctx.update_presence_animations(&mut tree, dt) {
                ticks += 1;
                assert!(ticks < 600, "enter spring never settled");
            }
            assert!(ticks > 0, "the card's enter owes at least one frame");

            // Settled — but the pending timer still holds the loop awake.
            assert!(
                ctx.tick_timers(dt),
                "the pending auto-dismiss keeps the loop awake"
            );

            // Expire the timer: the toast dismisses through the host.
            ctx.tick_timers(0.5);
            assert_eq!(host.visible_count(), 0);
            layout(&mut tree);

            // Drain whatever the exit owes, then the loop is fully idle.
            let mut ticks = 0;
            while ctx.update_presence_animations(&mut tree, dt) {
                ticks += 1;
                assert!(ticks < 600, "exit never settled");
            }
            assert!(!ctx.tick_timers(dt), "no timers remain — fully idle");
        }

        #[test]
        fn toast_layer_sits_above_a_presentation() {
            let host = ToastHost::new();
            host.show(toast("over the modal"), Duration::ZERO);

            let reg = presentation_reg(Presentation::modal(), true);
            let root = View::new()
                .style(Style::new().width(800.0).height(600.0))
                .child(
                    View::new()
                        .key("p")
                        .user_data(OverlayRegistration::Presentation(reg)),
                )
                .toasts(&host);
            crate::reset_build_ids();
            let mut tree = ViewTree::new(root).expect("tree");
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            layout(&mut tree);

            let layers: Vec<_> = tree.overlays().collect();
            assert_eq!(layers.len(), 2);
            // Overlays are kept sorted by z_index; the toast stack renders last.
            assert!(layers[0].z_index < layers[1].z_index);
            assert!(
                layers[1].hit_test_content,
                "the top layer is the toast stack"
            );
        }
    }

    mod swipe_dismiss {
        use super::*;
        use lumina::Signal;
        use std::cell::RefCell;

        /// A sheet registration with captured dismiss reasons and cloned drag
        /// signal handles: `(reg, drag, release, visible, dismissed)`.
        #[allow(clippy::type_complexity)]
        fn swipe_sheet() -> (
            PresentationRegistration,
            Signal<Option<f32>>,
            Signal<Option<f32>>,
            Signal<bool>,
            Rc<RefCell<Vec<UserDismissReason>>>,
        ) {
            let dismissed = Rc::new(RefCell::new(Vec::new()));
            let sink = dismissed.clone();
            let mut reg = presentation_reg(Presentation::sheet(), true);
            reg.on_dismiss = Some(Rc::new(move |reason| sink.borrow_mut().push(reason)));
            let drag = reg.drag.clone();
            let release = reg.drag_release.clone();
            let visible = reg.visible.clone();
            (reg, drag, release, visible, dismissed)
        }

        /// Main tree with a keyed sheet carrier and an installed resolver.
        fn tree_with_sheet(reg: PresentationRegistration) -> ViewTree {
            let root = View::new()
                .key("sheet")
                .user_data(OverlayRegistration::Presentation(reg));
            let mut tree = ViewTree::new(root).unwrap();
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            tree
        }

        fn layout(tree: &mut ViewTree) {
            let mut m = MockMeasurer;
            tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();
        }

        fn settle(tree: &mut ViewTree) {
            for _ in 0..600 {
                layout(tree);
                if !tree.update_overlay_animations(0.016) {
                    return;
                }
            }
            panic!("overlay animations must settle");
        }

        /// The full loop: drag pins the sheet to the finger, a decisive
        /// downward fling dismisses, the resolver observes the engine's
        /// decision, flips `visible`, and reports `Swiped`.
        #[test]
        fn sheet_fling_dismisses_and_reports_swiped() {
            let (reg, drag, release, visible, dismissed) = swipe_sheet();
            let mut tree = tree_with_sheet(reg);
            settle(&mut tree);
            assert!(tree.overlay("sheet").unwrap().animation_progress > 0.99);

            // Drag 200 px down: the medium detent on a 600-high viewport is a
            // 300 px sheet, so the finger pins progress at 1 − 200/300.
            drag.set(Some(200.0));
            layout(&mut tree);
            tree.update_overlay_animations(0.016);
            let pinned = tree.overlay("sheet").unwrap().animation_progress;
            assert!(
                (pinned - (1.0 - 200.0 / 300.0)).abs() < 1e-3,
                "pinned {pinned}"
            );

            // Release with a hard downward fling: 900 px/s over a 300 px sheet
            // is −3 progress-units/sec — decisive toward dismiss.
            release.set(Some(900.0));
            layout(&mut tree);
            assert_eq!(drag.get(), None, "signals clear once the release maps");
            assert_eq!(release.get(), None);
            tree.update_overlay_animations(0.016);
            assert!(
                tree.overlay("sheet").unwrap().is_closing,
                "the engine decided dismiss"
            );
            assert!(visible.get(), "not yet observed");

            // The next resolve observes the decision.
            layout(&mut tree);
            assert!(
                !visible.get(),
                "swipe dismissal flips the visibility signal"
            );
            assert_eq!(*dismissed.borrow(), vec![UserDismissReason::Swiped]);

            // The exit spring finishes and the overlay is removed.
            settle(&mut tree);
            assert!(tree.overlay("sheet").is_none());
        }

        /// The full device path: real touch events through the root tree,
        /// with layout (and therefore a fresh overlay tree via `set_overlay`)
        /// between every event, as the frame loop produces. Regression for
        /// the armed pan being destroyed by the per-frame overlay rebuild.
        #[test]
        fn touch_drag_on_the_sheet_pins_and_dismisses() {
            use winit::event::TouchPhase;

            let (reg, _drag, _release, visible, dismissed) = swipe_sheet();
            let mut tree = tree_with_sheet(reg);
            settle(&mut tree);
            let mut state = lumina::InteractionContext::new();

            // 800×600 viewport, medium detent → a 300 px sheet at y = 300.
            tree.handle_touch(&mut state, 1, TouchPhase::Started, 400.0, 350.0);
            layout(&mut tree); // per-frame rebuild while the pan is pending
            // Fast first move: past the 8 px touch slop in one event.
            tree.handle_touch(&mut state, 1, TouchPhase::Moved, 400.0, 362.0);
            layout(&mut tree);
            tree.handle_touch(&mut state, 1, TouchPhase::Moved, 400.0, 470.0);
            layout(&mut tree);
            tree.update_overlay_animations(0.016);
            let pinned = tree.overlay("sheet").unwrap().animation_progress;
            assert!(
                (pinned - (1.0 - 120.0 / 300.0)).abs() < 1e-3,
                "sheet pinned to the finger through per-frame rebuilds, got {pinned}"
            );

            // Lift below the halfway progress (all velocity samples are
            // microseconds apart → zero-velocity window → position decides).
            tree.handle_touch(&mut state, 1, TouchPhase::Ended, 400.0, 520.0);
            layout(&mut tree); // maps the release into the engine
            tree.update_overlay_animations(0.016); // engine decides: dismiss
            layout(&mut tree); // resolver observes the verdict
            assert!(!visible.get(), "touch swipe dismisses the sheet");
            assert_eq!(*dismissed.borrow(), vec![UserDismissReason::Swiped]);
        }

        #[test]
        fn short_drag_release_springs_back_open() {
            let (reg, drag, release, visible, dismissed) = swipe_sheet();
            let mut tree = tree_with_sheet(reg);
            settle(&mut tree);

            drag.set(Some(60.0)); // progress 0.8 — above the dismiss threshold
            layout(&mut tree);
            tree.update_overlay_animations(0.016);

            release.set(Some(0.0)); // no fling: position decides — reopen
            layout(&mut tree);
            tree.update_overlay_animations(0.016);
            assert!(!tree.overlay("sheet").unwrap().is_closing);

            settle(&mut tree);
            let overlay = tree.overlay("sheet").expect("cancel keeps the sheet");
            assert!((overlay.animation_progress - 1.0).abs() < 1e-2);
            assert!(visible.get(), "a cancelled swipe never flips visibility");
            assert!(dismissed.borrow().is_empty(), "no dismiss report on cancel");

            // The decision bookkeeping cleared: a second gesture works.
            drag.set(Some(250.0));
            layout(&mut tree);
            tree.update_overlay_animations(0.016);
            release.set(Some(0.0)); // low position — dismiss
            layout(&mut tree);
            tree.update_overlay_animations(0.016);
            layout(&mut tree);
            assert!(!visible.get(), "the second gesture dismisses");
            assert_eq!(*dismissed.borrow(), vec![UserDismissReason::Swiped]);
        }

        #[test]
        fn dismiss_on_swipe_false_ignores_drag_signals() {
            let (mut reg, drag, release, visible, dismissed) = swipe_sheet();
            reg.dismiss_on_swipe = false;
            let mut tree = tree_with_sheet(reg);
            settle(&mut tree);

            drag.set(Some(250.0));
            layout(&mut tree);
            tree.update_overlay_animations(0.016);
            assert!(
                (tree.overlay("sheet").unwrap().animation_progress - 1.0).abs() < 1e-2,
                "a disabled swipe never pins progress"
            );

            release.set(Some(900.0));
            layout(&mut tree);
            tree.update_overlay_animations(0.016);
            layout(&mut tree);
            assert!(visible.get());
            assert!(dismissed.borrow().is_empty());
        }

        #[test]
        fn left_drawer_dismisses_leftward() {
            // A left drawer's exit edge is the left: negative-x drag lowers
            // progress.
            let mut reg = presentation_reg(
                Presentation::Drawer {
                    edge: DrawerEdge::Leading,
                    size: 260.0,
                },
                true,
            );
            reg.dismiss_on_swipe = true;
            let drag = reg.drag.clone();
            let root = View::new()
                .key("drawer")
                .user_data(OverlayRegistration::Presentation(reg));
            let mut tree = ViewTree::new(root).unwrap();
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            settle(&mut tree);

            drag.set(Some(-130.0)); // half the 260 px drawer leftward
            layout(&mut tree);
            tree.update_overlay_animations(0.016);
            let pinned = tree.overlay("drawer").unwrap().animation_progress;
            assert!((pinned - 0.5).abs() < 1e-3, "pinned {pinned}");
        }

        /// The drawer twin of the sheet touch test: leftward drag on an open
        /// leading drawer, real touch events, per-frame overlay rebuilds.
        #[test]
        fn touch_drag_on_the_drawer_pins_and_dismisses() {
            use winit::event::TouchPhase;

            let dismissed = Rc::new(RefCell::new(Vec::new()));
            let sink = dismissed.clone();
            let mut reg = presentation_reg(
                Presentation::Drawer {
                    edge: DrawerEdge::Leading,
                    size: 260.0,
                },
                true,
            );
            reg.on_dismiss = Some(Rc::new(move |reason| sink.borrow_mut().push(reason)));
            let visible = reg.visible.clone();
            let root = View::new()
                .key("drawer")
                .user_data(OverlayRegistration::Presentation(reg));
            let mut tree = ViewTree::new(root).unwrap();
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            settle(&mut tree);
            let mut state = lumina::InteractionContext::new();

            // Press inside the 260 px drawer, drag left past halfway, lift.
            tree.handle_touch(&mut state, 1, TouchPhase::Started, 200.0, 300.0);
            layout(&mut tree);
            tree.handle_touch(&mut state, 1, TouchPhase::Moved, 188.0, 302.0);
            layout(&mut tree);
            tree.handle_touch(&mut state, 1, TouchPhase::Moved, 70.0, 305.0);
            layout(&mut tree);
            tree.update_overlay_animations(0.016);
            let pinned = tree.overlay("drawer").unwrap().animation_progress;
            assert!(
                (pinned - (1.0 - 130.0 / 260.0)).abs() < 1e-3,
                "drawer pinned to the finger, got {pinned}"
            );

            tree.handle_touch(&mut state, 1, TouchPhase::Ended, 40.0, 305.0);
            layout(&mut tree);
            tree.update_overlay_animations(0.016);
            layout(&mut tree);
            assert!(!visible.get(), "leftward touch drag dismisses the drawer");
            assert_eq!(*dismissed.borrow(), vec![UserDismissReason::Swiped]);
        }

        #[test]
        fn swiped_reason_honors_the_dismiss_on_swipe_flag() {
            let (mut reg, _drag, _release, visible, dismissed) = swipe_sheet();
            reg.dismiss_on_swipe = false;
            let wrapped = OverlayRegistration::Presentation(reg);
            assert!(!StandardResolver::dismiss_registration(
                "k",
                &wrapped,
                UserDismissReason::Swiped
            ));
            assert!(visible.get());
            assert!(dismissed.borrow().is_empty());
        }
    }

    /// Edge-swipe-to-open, driven through the real touch path against a real
    /// `NavigationStack` + `.drawer()` tree — the shape the collision actually
    /// takes on a device. The back-swipe and the drawer's open-pan both filter
    /// the leading edge; which one a swipe means depends on whether a pop
    /// exists, and that is decided by the engine's ancestor-yield, not by
    /// anything either widget knows about the other.
    mod drawer_edge_open {
        use super::*;
        use crate::nav::{NavPath, NavigationStack};
        use crate::overlay::PresentExt;
        use lumina::Signal;
        use winit::event::TouchPhase;

        #[derive(Clone, PartialEq)]
        enum Route {
            Home,
            Detail,
        }

        const DRAWER_SIZE: f32 = 280.0;

        /// `nav.build().drawer(…)` — the placement apps use, which puts the
        /// drawer's open-pan on an *ancestor* of the screen carrying the
        /// back-swipe. Both edge strips are 20 px, so a press at x = 10 is
        /// inside both and the choice is made by Begin, not by geometry.
        fn nav_with_drawer(nav: &NavPath<Route>, menu: &Signal<bool>) -> ViewTree {
            let view = NavigationStack::new(nav)
                .destination(|_, _| View::new().style(Style::new().width(800.0).height(600.0)))
                .back_swipe_edge_width(20.0)
                .build()
                .drawer(DrawerEdge::Leading, menu, || {
                    View::new().style(Style::new().width(DRAWER_SIZE).height(600.0))
                });
            let mut tree = ViewTree::new(view).expect("tree");
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            tree
        }

        fn layout(tree: &mut ViewTree) {
            let mut m = MockMeasurer;
            tree.compute_layout_with_text(800.0, 600.0, &mut m).unwrap();
        }

        fn settle(tree: &mut ViewTree) {
            for _ in 0..600 {
                layout(tree);
                if !tree.update_overlay_animations(0.016) {
                    return;
                }
            }
            panic!("overlay animations must settle");
        }

        /// The single resolved drawer layer, if the drawer is on screen.
        fn drawer_progress(tree: &ViewTree) -> Option<f32> {
            tree.overlays().next().map(|o| o.animation_progress)
        }

        /// Presses inside the leading edge strip and crosses the touch slop
        /// rightward in one move — a real phone flick, not a crawl.
        fn swipe_in_from_edge(tree: &mut ViewTree, state: &mut lumina::InteractionContext) {
            tree.handle_touch(state, 1, TouchPhase::Started, 10.0, 300.0);
            layout(tree);
            tree.handle_touch(state, 1, TouchPhase::Moved, 30.0, 302.0);
        }

        #[test]
        fn edge_swipe_opens_the_drawer_at_the_navigation_root() {
            let nav = NavPath::new(Route::Home); // root — nothing to pop
            let menu = Signal::new(false);
            let mut tree = nav_with_drawer(&nav, &menu);
            settle(&mut tree);
            assert!(drawer_progress(&tree).is_none(), "closed to begin with");

            let mut state = lumina::InteractionContext::new();
            swipe_in_from_edge(&mut tree, &mut state);
            assert!(
                menu.get(),
                "the back-swipe declines at the root, so the drawer takes the edge drag"
            );
            assert!(
                nav.interactive_pop().is_none(),
                "nothing was popped — there is nothing to pop"
            );

            // The drawer starts pinned closed at the finger, not spring-flashed
            // open: Begin seeds the drag at 0.
            layout(&mut tree);
            tree.update_overlay_animations(0.016);
            assert_eq!(drawer_progress(&tree), Some(0.0), "pinned at the finger");

            // Drag well past halfway, then lift with no fling (events are
            // microseconds apart, so the velocity window reads zero and
            // position decides).
            tree.handle_touch(&mut state, 1, TouchPhase::Moved, 210.0, 305.0);
            layout(&mut tree);
            tree.update_overlay_animations(0.016);
            let pinned = drawer_progress(&tree).expect("drawer on screen");
            assert!(
                (pinned - 200.0 / DRAWER_SIZE).abs() < 1e-3,
                "progress follows the finger from the closed side, got {pinned}"
            );

            tree.handle_touch(&mut state, 1, TouchPhase::Ended, 210.0, 305.0);
            layout(&mut tree); // maps the release into the engine
            tree.update_overlay_animations(0.016); // engine decides: open
            assert!(
                !tree.overlays().next().expect("still on screen").is_closing,
                "released past halfway settles open"
            );

            settle(&mut tree);
            assert!(menu.get(), "the drawer stays open");
            let settled = drawer_progress(&tree).expect("drawer stayed");
            assert!((settled - 1.0).abs() < 1e-2, "settled open, got {settled}");
        }

        #[test]
        fn an_open_drag_released_short_dismisses_instead_of_half_opening() {
            let nav = NavPath::new(Route::Home);
            let menu = Signal::new(false);
            let mut tree = nav_with_drawer(&nav, &menu);
            settle(&mut tree);

            let mut state = lumina::InteractionContext::new();
            swipe_in_from_edge(&mut tree, &mut state);
            assert!(menu.get(), "the gesture presented the drawer");

            // Only 50 px in — well under the halfway dismiss threshold.
            layout(&mut tree);
            tree.handle_touch(&mut state, 1, TouchPhase::Moved, 60.0, 302.0);
            layout(&mut tree);
            tree.update_overlay_animations(0.016);
            let pinned = drawer_progress(&tree).expect("drawer on screen");
            assert!(
                pinned < 0.5,
                "short drag stays under the threshold, {pinned}"
            );

            tree.handle_touch(&mut state, 1, TouchPhase::Ended, 60.0, 302.0);
            layout(&mut tree);
            tree.update_overlay_animations(0.016); // engine decides: dismiss
            layout(&mut tree); // resolver observes the verdict
            assert!(
                !menu.get(),
                "a release that falls short closes the drawer — it never half-opens"
            );

            settle(&mut tree);
            assert!(drawer_progress(&tree).is_none(), "the layer is gone");
        }

        /// The navigation demo's own composition, at phone proportions: screens
        /// that size themselves with `height_percent(100)` inside a scaffold,
        /// an 80 px back-swipe strip, and a sheet *and* drawer *and* modal
        /// chained off the stack — the shape `navigation_demo.rs` builds and the
        /// wasm harness runs. The earlier fixtures pinned an explicit
        /// destination size and carried one presentation, which is exactly the
        /// gap a device found.
        fn demo_shaped_tree(nav: &NavPath<Route>, menu: &Signal<bool>) -> ViewTree {
            let sheet_open = Signal::new(false);
            let modal_open = Signal::new(false);
            let view = NavigationStack::new(nav)
                .back_swipe_edge_width(80.0)
                .destination(|_, _| {
                    // scaffold(): a column that fills its parent, header + body.
                    View::new()
                        .style(
                            Style::new()
                                .column()
                                .width_percent(100.0)
                                .height_percent(100.0),
                        )
                        .child(
                            View::new().style(Style::new().row().width_percent(100.0).height(56.0)),
                        )
                        .child(View::new().style(Style::new().width_percent(100.0)))
                })
                .build()
                .sheet(&sheet_open, View::new)
                .drawer(DrawerEdge::Leading, menu, || {
                    View::new().style(Style::new().width(DRAWER_SIZE).height_percent(100.0))
                })
                .modal(&modal_open, View::new);
            // The runner fills any Auto axis of the ROOT view.
            let view = view.with_style(|mut s| {
                if matches!(s.width, lumina::Dimension::Auto) {
                    s.width = lumina::Dimension::Percent(100.0);
                }
                if matches!(s.height, lumina::Dimension::Auto) {
                    s.height = lumina::Dimension::Percent(100.0);
                }
                s
            });
            let mut tree = ViewTree::new(view).expect("tree");
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            tree
        }

        /// Phone viewport (Pixel-class logical pixels), not the 800×600 desktop
        /// box the other fixtures use.
        fn layout_phone(tree: &mut ViewTree) {
            let mut m = MockMeasurer;
            tree.compute_layout_with_text(412.0, 915.0, &mut m).unwrap();
        }

        /// The app runner wraps every root in a scroll viewport, which consumes
        /// once content outgrows the window — true on a narrow phone, false in
        /// a wide desktop window. Reproduces `app.rs`'s `wrap_in_scroll_container`.
        fn in_app_scroll_wrapper(content: View) -> View {
            View::new()
                .key("app-scroll-viewport")
                .style(
                    Style::new()
                        .column()
                        .width_percent(100.0)
                        .height_percent(100.0)
                        .overflow(lumina::Overflow::Scroll),
                )
                // Content taller than the viewport: the runner's handler
                // consumes, whatever the event's axis.
                .on_scroll(move |_| lumina::EventResult::Consume)
                .child(content)
        }

        #[test]
        fn edge_swipe_survives_the_app_scroll_wrapper() {
            let nav = NavPath::new(Route::Home);
            nav.push(Route::Detail);
            let menu = Signal::new(false);

            let sheet_open = Signal::new(false);
            let inner = NavigationStack::new(&nav)
                .back_swipe_edge_width(80.0)
                .destination(|_, _| {
                    View::new().style(
                        Style::new()
                            .column()
                            .width_percent(100.0)
                            .height_percent(100.0),
                    )
                })
                .build()
                .sheet(&sheet_open, View::new)
                .drawer(DrawerEdge::Leading, &menu, || {
                    View::new().style(Style::new().width(DRAWER_SIZE).height_percent(100.0))
                });
            let mut tree = ViewTree::new(in_app_scroll_wrapper(inner)).expect("tree");
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            layout_phone(&mut tree);

            let mut state = lumina::InteractionContext::new();
            tree.handle_touch(&mut state, 1, TouchPhase::Started, 30.0, 600.0);
            layout_phone(&mut tree);
            tree.handle_touch(&mut state, 1, TouchPhase::Moved, 62.0, 604.0);

            assert!(
                nav.interactive_pop().is_some(),
                "a deliberate edge swipe must not be swallowed by the app's \
                 scroll wrapper — it is a vertical scroller and this is a \
                 horizontal drag that started inside the edge strip"
            );
        }

        #[test]
        fn demo_shaped_back_swipe_still_pops_on_a_phone_viewport() {
            let nav = NavPath::new(Route::Home);
            nav.push(Route::Detail);
            let menu = Signal::new(false);
            let mut tree = demo_shaped_tree(&nav, &menu);
            layout_phone(&mut tree);

            let mut state = lumina::InteractionContext::new();
            // Inside the 80 px back-swipe strip, low on a tall screen.
            tree.handle_touch(&mut state, 1, TouchPhase::Started, 30.0, 600.0);
            layout_phone(&mut tree);
            tree.handle_touch(&mut state, 1, TouchPhase::Moved, 60.0, 604.0);

            assert!(
                nav.interactive_pop().is_some(),
                "the back-swipe must still arm in the demo's own composition"
            );
            assert!(!menu.get(), "and it is a pop, not a drawer open");
        }

        #[test]
        fn demo_shaped_edge_swipe_opens_the_drawer_at_the_root() {
            let nav = NavPath::new(Route::Home);
            let menu = Signal::new(false);
            let mut tree = demo_shaped_tree(&nav, &menu);
            layout_phone(&mut tree);

            let mut state = lumina::InteractionContext::new();
            tree.handle_touch(&mut state, 1, TouchPhase::Started, 30.0, 600.0);
            layout_phone(&mut tree);
            tree.handle_touch(&mut state, 1, TouchPhase::Moved, 60.0, 604.0);

            assert!(
                menu.get(),
                "at the root the declined back-swipe yields to the drawer"
            );
        }

        #[test]
        fn edge_swipe_pops_instead_of_opening_when_a_pop_exists() {
            let nav = NavPath::new(Route::Home);
            nav.push(Route::Detail); // a pop is now possible
            let menu = Signal::new(false);
            let mut tree = nav_with_drawer(&nav, &menu);
            settle(&mut tree);

            let mut state = lumina::InteractionContext::new();
            swipe_in_from_edge(&mut tree, &mut state);

            assert!(
                nav.interactive_pop().is_some(),
                "the nearer back-swipe accepts where a pop exists"
            );
            assert!(
                !menu.get(),
                "the drawer never sees the drag — the same edge means back here"
            );
        }
    }

    mod interactive_screen_transition {
        use super::*;
        use crate::nav::InteractiveDrive;
        use lumina::Signal;
        use lumina::layout::{NavDirection, ScreenTransitionResolution, ScreenTransitionStyle};

        fn drive() -> InteractiveDrive {
            InteractiveDrive {
                translation: Signal::new(0.0),
                released: Signal::new(None),
                outcome: Signal::new(None),
            }
        }

        fn interactive_reg(drive: &InteractiveDrive) -> NavTransitionRegistration {
            NavTransitionRegistration {
                id: 7,
                incoming: Rc::new(View::new),
                outgoing: Rc::new(View::new),
                style: ScreenTransitionStyle::slide(),
                direction: NavDirection::Pop,
                transition: lumina::Transition::SNAPPY,
                completed: Signal::new(false),
                interactive: Some(drive.clone()),
                clip_to_bounds: false,
            }
        }

        /// The full resolver loop for a back-swipe: Begin installs a held
        /// interactive transition, Drive maps drag pixels into progress-units,
        /// Release maps the fling, and the settle reports the outcome.
        #[test]
        fn drives_releases_and_reports_outcome() {
            let drive = drive();
            let mut tree = ViewTree::new(View::new().user_data(interactive_reg(&drive))).unwrap();
            let resolver = StandardResolver::new();
            let mut m = MockMeasurer;
            let viewport = (800.0, 600.0);

            // Frame 1: Begin — installed paused at 0; ticking is inert.
            let mut measurer: &mut dyn TextMeasurer = &mut m;
            let res = OverlayResolver::resolve_screen_transition(
                &resolver,
                &tree,
                &mut measurer,
                viewport,
            );
            let ScreenTransitionResolution::Begin(st) = res else {
                panic!("expected Begin, got {res:?}");
            };
            tree.begin_screen_transition(*st);
            assert!(
                !tree.update_screen_transition(0.016),
                "held under the finger"
            );
            assert_eq!(tree.screen_transition().unwrap().progress, 0.0);

            // Frame 2: Drive — 200 px over the 800 px slide width = 0.25.
            drive.translation.set(200.0);
            let mut measurer: &mut dyn TextMeasurer = &mut m;
            let res = OverlayResolver::resolve_screen_transition(
                &resolver,
                &tree,
                &mut measurer,
                viewport,
            );
            let ScreenTransitionResolution::Drive(p) = res else {
                panic!("expected Drive, got {res:?}");
            };
            assert!((p - 0.25).abs() < 1e-6);
            tree.set_screen_transition_progress(p);
            assert_eq!(tree.screen_transition().unwrap().progress, 0.25);

            // Frame 3: Release — a decisive forward fling, two slide-widths/sec.
            drive.released.set(Some(1600.0));
            let mut measurer: &mut dyn TextMeasurer = &mut m;
            let res = OverlayResolver::resolve_screen_transition(
                &resolver,
                &tree,
                &mut measurer,
                viewport,
            );
            let ScreenTransitionResolution::Release(v) = res else {
                panic!("expected Release, got {res:?}");
            };
            assert!((v - 2.0).abs() < 1e-6);
            tree.release_screen_transition(v);
            for _ in 0..600 {
                if !tree.update_screen_transition(0.016) {
                    break;
                }
            }

            // Frame 4: settled at complete — outcome reported, but the slot
            // is KEPT: the live tree still shows the origin until the
            // commit's rebuild lands, and clearing now would flash it
            // through.
            let mut measurer: &mut dyn TextMeasurer = &mut m;
            let res = OverlayResolver::resolve_screen_transition(
                &resolver,
                &tree,
                &mut measurer,
                viewport,
            );
            assert!(
                matches!(res, ScreenTransitionResolution::Keep),
                "completion must keep compositing until the rebuild lands, got {res:?}"
            );
            assert_eq!(drive.outcome.get(), Some(true));

            // Frame 5: the commit's rebuild dropped the registration (the
            // record was cleared) — now the slot clears against the new live
            // tree.
            tree.set_root(View::new()).unwrap();
            let mut measurer: &mut dyn TextMeasurer = &mut m;
            let res = OverlayResolver::resolve_screen_transition(
                &resolver,
                &tree,
                &mut measurer,
                viewport,
            );
            assert!(matches!(res, ScreenTransitionResolution::Clear));
        }

        #[test]
        fn cancelled_settle_reports_false() {
            let drive = drive();
            let mut tree = ViewTree::new(View::new().user_data(interactive_reg(&drive))).unwrap();
            let resolver = StandardResolver::new();
            let mut m = MockMeasurer;
            let viewport = (800.0, 600.0);

            let mut measurer: &mut dyn TextMeasurer = &mut m;
            let res = OverlayResolver::resolve_screen_transition(
                &resolver,
                &tree,
                &mut measurer,
                viewport,
            );
            let ScreenTransitionResolution::Begin(st) = res else {
                panic!("expected Begin, got {res:?}");
            };
            tree.begin_screen_transition(*st);

            // A short drag released with no fling springs back and cancels.
            tree.set_screen_transition_progress(0.2);
            tree.release_screen_transition(0.0);
            for _ in 0..600 {
                if !tree.update_screen_transition(0.016) {
                    break;
                }
            }

            let mut measurer: &mut dyn TextMeasurer = &mut m;
            let res = OverlayResolver::resolve_screen_transition(
                &resolver,
                &tree,
                &mut measurer,
                viewport,
            );
            assert!(
                matches!(res, ScreenTransitionResolution::Keep),
                "cancel keeps settled origin snapshot until rebuild reveals live screen, got {res:?}"
            );
            assert_eq!(drive.outcome.get(), Some(false));

            // Next frame: rebuild drops the registration, slot clears.
            tree.set_root(View::new()).unwrap();
            let mut measurer: &mut dyn TextMeasurer = &mut m;
            let res = OverlayResolver::resolve_screen_transition(
                &resolver,
                &tree,
                &mut measurer,
                viewport,
            );
            assert!(matches!(res, ScreenTransitionResolution::Clear));
        }

        #[test]
        fn finalized_interactive_registration_is_ignored() {
            let drive = drive();
            drive.outcome.set(Some(false));
            let tree = ViewTree::new(View::new().user_data(interactive_reg(&drive))).unwrap();
            let resolver = StandardResolver::new();
            let mut m = MockMeasurer;
            let mut measurer: &mut dyn TextMeasurer = &mut m;
            let res = OverlayResolver::resolve_screen_transition(
                &resolver,
                &tree,
                &mut measurer,
                (800.0, 600.0),
            );
            assert!(
                matches!(res, ScreenTransitionResolution::Clear),
                "a settled gesture's registration must not be re-begun"
            );
        }

        #[test]
        fn subregion_container_scopes_transition_region_and_layout() {
            let reg = NavTransitionRegistration {
                id: 99,
                incoming: Rc::new(|| View::new().style(lumina::Style::new().fill())),
                outgoing: Rc::new(|| View::new().style(lumina::Style::new().fill())),
                style: ScreenTransitionStyle::slide(),
                direction: NavDirection::Push,
                transition: lumina::Transition::SMOOTH,
                completed: Signal::new(false),
                interactive: None,
                clip_to_bounds: true,
            };
            let pane = View::new()
                .style(lumina::Style::new().width(360.0).height(540.0))
                .user_data(reg);
            let root = View::new()
                .style(
                    lumina::Style::new()
                        .width(1200.0)
                        .height(800.0)
                        .padding_left(lumina::Space::Px(220.0))
                        .padding_top(lumina::Space::Px(90.0)),
                )
                .child(pane);
            let mut tree = ViewTree::new(root).unwrap();
            tree.compute_layout(1200.0, 800.0).unwrap();

            let resolver = StandardResolver::new();
            let mut m = MockMeasurer;
            let mut measurer: &mut dyn TextMeasurer = &mut m;
            let res = OverlayResolver::resolve_screen_transition(
                &resolver,
                &tree,
                &mut measurer,
                (1200.0, 800.0),
            );
            let ScreenTransitionResolution::Begin(st) = res else {
                panic!("expected Begin, got {res:?}");
            };
            assert_eq!(st.region, Some(Rect::new(220.0, 90.0, 360.0, 540.0)));
            assert_eq!(
                st.incoming.cached_bounds(),
                Some(Rect::new(0.0, 0.0, 360.0, 540.0))
            );
        }

        #[test]
        fn subregion_nav_transition_inherits_parent_scale_and_rounded_ancestor_clip() {
            let reg = NavTransitionRegistration {
                id: 100,
                incoming: Rc::new(|| View::new().style(lumina::Style::new().fill())),
                outgoing: Rc::new(|| View::new().style(lumina::Style::new().fill())),
                style: ScreenTransitionStyle::slide(),
                direction: NavDirection::Push,
                transition: lumina::Transition::SMOOTH,
                completed: Signal::new(false),
                interactive: None,
                clip_to_bounds: true,
            };
            let sidebar = View::new().style(lumina::Style::new().width(164.0).height(600.0));
            let pane = View::new()
                .style(lumina::Style::new().width(636.0).height(600.0))
                .user_data(reg);
            let frame = View::new()
                .style(
                    lumina::Style::new()
                        .row()
                        .width(802.0)
                        .height(602.0)
                        .corner_radius(lumina::Radius::Px(10.0))
                        .border(1.0, lumina::Color::WHITE)
                        .overflow(lumina::Overflow::Hidden),
                )
                .child(sidebar)
                .child(pane);
            let root = View::new()
                .style(
                    lumina::Style::new()
                        .width(1200.0)
                        .height(800.0)
                        .padding_left(lumina::Space::Px(100.0))
                        .padding_top(lumina::Space::Px(50.0)),
                )
                .child(frame);
            let mut tree = ViewTree::new(root).unwrap();
            tree.set_scale_factor(2.0);
            tree.compute_layout(1200.0, 800.0).unwrap();

            let resolver = StandardResolver::new();
            let mut m = MockMeasurer;
            let mut measurer: &mut dyn TextMeasurer = &mut m;
            let res = OverlayResolver::resolve_screen_transition(
                &resolver,
                &tree,
                &mut measurer,
                (1200.0, 800.0),
            );
            let ScreenTransitionResolution::Begin(st) = res else {
                panic!("expected Begin, got {res:?}");
            };
            assert_eq!(st.outgoing.scale_factor(), 2.0);
            assert_eq!(st.incoming.scale_factor(), 2.0);
            assert_eq!(
                st.region_rounded_clip,
                Some((Rect::new(101.0, 51.0, 800.0, 600.0), [9.0; 4]))
            );
        }
    }

    mod registration_cache {
        use super::*;

        fn dropdown_reg(visible: &lumina::Signal<bool>) -> OverlayRegistration {
            OverlayRegistration::Dropdown(DropdownRegistration {
                visible: visible.clone(),
                content: Rc::new(|| View::new().style(Style::new().width(100.0).height(40.0))),
                placement: Alignment::BottomStart,
                offset: 4.0,
                flip: false,
                dismiss_on_outside: true,
                dismiss_on_select: true,
                blocks_pointer: true,
                theme_scope: None,
            })
        }

        #[test]
        fn cache_hits_preserve_live_scrolled_anchor_bounds() {
            let visible = lumina::Signal::new(true);
            let scroller = View::new()
                .key("scroller")
                .style(
                    Style::new()
                        .column()
                        .width(400.0)
                        .height(300.0)
                        .overflow(lumina::Overflow::Scroll),
                )
                .child(View::new().style(Style::new().width(80.0).height(120.0)))
                .child(
                    View::new()
                        .key("dd")
                        .style(Style::new().width(80.0).height(30.0))
                        .user_data(dropdown_reg(&visible)),
                );
            let mut tree = ViewTree::new(scroller).unwrap();
            tree.compute_layout(400.0, 300.0).unwrap();
            let scroller_id = tree.view_by_key("scroller").unwrap().0;

            let resolver = StandardResolver::new();
            let mut m = MockMeasurer;
            let mut measurer: &mut dyn TextMeasurer = &mut m;

            // First resolve populates the cache (miss).
            let layers1 = OverlayResolver::resolve(&resolver, &tree, &mut measurer, (400.0, 300.0));
            assert_eq!(layers1.len(), 1);
            let y1 = layers1[0].tree.transform().unwrap().offset.1;

            // Scroll without rebuilding: cache hits, yet dropdown moves with the scrolled anchor.
            let rebuild_before = tree.rebuild_counter();
            tree.set_scroll_offset(scroller_id, 0.0, -50.0);
            assert_eq!(tree.rebuild_counter(), rebuild_before);
            assert!(!resolver.ensure_registration_cache(&tree));

            let layers2 = OverlayResolver::resolve(&resolver, &tree, &mut measurer, (400.0, 300.0));
            assert_eq!(layers2.len(), 1);
            let y2 = layers2[0].tree.transform().unwrap().offset.1;
            assert!(
                (y2 - (y1 - 50.0)).abs() < 0.01,
                "expected scrolled dropdown y={} to shift by -50 from {}",
                y2,
                y1
            );
        }

        #[test]
        fn cache_invalidates_on_patch_subtree_set_root_and_tree_switch() {
            let visible_a = lumina::Signal::new(true);
            let visible_b = lumina::Signal::new(true);
            let root = View::new()
                .key("root")
                .style(Style::new().column().width(400.0).height(300.0))
                .child(
                    View::new()
                        .key("slot")
                        .style(Style::new().width(80.0).height(30.0)),
                );
            let mut tree = ViewTree::new(root).unwrap();
            tree.compute_layout(400.0, 300.0).unwrap();

            let resolver = StandardResolver::new();
            let mut m = MockMeasurer;
            let mut measurer: &mut dyn TextMeasurer = &mut m;

            // Initially no registrations.
            let layers = OverlayResolver::resolve(&resolver, &tree, &mut measurer, (400.0, 300.0));
            assert!(layers.is_empty());
            assert!(!resolver.ensure_registration_cache(&tree));

            // patch_subtree bumps rebuild_counter and invalidates the cache.
            tree.patch_subtree(
                "slot",
                View::new()
                    .key("slot")
                    .style(Style::new().width(80.0).height(30.0))
                    .user_data(dropdown_reg(&visible_a)),
            )
            .unwrap();
            tree.compute_layout(400.0, 300.0).unwrap();
            let layers = OverlayResolver::resolve(&resolver, &tree, &mut measurer, (400.0, 300.0));
            assert_eq!(layers.len(), 1);
            assert_eq!(layers[0].key, "slot");

            // set_root invalidates the cache and drops removed registrations.
            tree.set_root(
                View::new()
                    .key("root")
                    .style(Style::new().width(400.0).height(300.0)),
            )
            .unwrap();
            tree.compute_layout(400.0, 300.0).unwrap();
            let layers = OverlayResolver::resolve(&resolver, &tree, &mut measurer, (400.0, 300.0));
            assert!(layers.is_empty());

            // Switching to a fresh ViewTree (rebuild_counter == 0, different root_id) invalidates cache.
            let mut other_tree = ViewTree::new(
                View::new()
                    .key("other-dd")
                    .style(Style::new().width(80.0).height(30.0))
                    .user_data(dropdown_reg(&visible_b)),
            )
            .unwrap();
            other_tree.compute_layout(400.0, 300.0).unwrap();
            let layers =
                OverlayResolver::resolve(&resolver, &other_tree, &mut measurer, (400.0, 300.0));
            assert_eq!(layers.len(), 1);
            assert_eq!(layers[0].key, "other-dd");
        }

        #[test]
        fn modal_content_is_cached_across_frames_and_invalidates_on_signal_resize_and_reopen() {
            let visible = lumina::Signal::new(true);
            let label_sig = lumina::Signal::new("v1".to_string());
            let builds = Rc::new(Cell::new(0usize));

            let modal = crate::overlay::Modal::new(&visible)
                .key("cached-modal")
                .content({
                    let label_sig = label_sig.clone();
                    let builds = Rc::clone(&builds);
                    move || {
                        builds.set(builds.get() + 1);
                        View::new()
                            .key("modal-body")
                            .style(Style::new().width(300.0).height(200.0))
                            .text(label_sig.get())
                    }
                })
                .build();

            let mut tree = ViewTree::new(
                View::new()
                    .style(Style::new().width(800.0).height(600.0))
                    .child(modal),
            )
            .unwrap();
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            let mut measurer = MockMeasurer;
            let mut ctx = lumina::InteractionContext::new();

            // First layout builds once.
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut measurer)
                .unwrap();
            assert_eq!(builds.get(), 1);
            let first_root_id = tree.overlay("cached-modal").unwrap().tree.root().id();

            // Subsequent frames keep the live overlay tree without re-running content().
            for _ in 0..5 {
                tree.update_overlay_animations(0.016);
                ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut measurer)
                    .unwrap();
            }
            assert_eq!(builds.get(), 1);
            assert_eq!(
                tree.overlay("cached-modal").unwrap().tree.root().id(),
                first_root_id
            );

            // Mutating a tracked signal invalidates the cache on the next layout.
            label_sig.set("v2".to_string());
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut measurer)
                .unwrap();
            assert_eq!(builds.get(), 2);

            // Viewport resize invalidates so the modal re-centers.
            ctx.layout_frame(&mut tree, 1000.0, 700.0, 0.016, &mut measurer)
                .unwrap();
            assert_eq!(builds.get(), 3);

            // Closing and reopening rebuilds fresh.
            visible.set(false);
            ctx.layout_frame(&mut tree, 1000.0, 700.0, 0.016, &mut measurer)
                .unwrap();
            assert_eq!(builds.get(), 3);
            assert!(tree.overlay("cached-modal").unwrap().is_closing);

            visible.set(true);
            ctx.layout_frame(&mut tree, 1000.0, 700.0, 0.016, &mut measurer)
                .unwrap();
            assert_eq!(builds.get(), 4);
            assert!(!tree.overlay("cached-modal").unwrap().is_closing);
        }

        #[test]
        fn child_component_inside_kept_modal_patches_without_rebuilding_modal() {
            let visible = lumina::Signal::new(true);
            let inner_sig = lumina::Signal::new(1usize);
            let modal_builds = Rc::new(Cell::new(0usize));
            let inner_builds = Rc::new(Cell::new(0usize));

            let modal = crate::overlay::Modal::new(&visible)
                .key("comp-modal")
                .content({
                    let inner_sig = inner_sig.clone();
                    let modal_builds = Rc::clone(&modal_builds);
                    let inner_builds = Rc::clone(&inner_builds);
                    move || {
                        modal_builds.set(modal_builds.get() + 1);
                        let child = crate::component("comp-modal-inner", {
                            let inner_sig = inner_sig.clone();
                            let inner_builds = Rc::clone(&inner_builds);
                            move || {
                                inner_builds.set(inner_builds.get() + 1);
                                View::new()
                                    .style(Style::new().width(100.0).height(40.0))
                                    .text(format!("count={}", inner_sig.get()))
                            }
                        });
                        View::new()
                            .style(Style::new().width(300.0).height(200.0))
                            .child(child)
                    }
                })
                .build();

            let mut tree = ViewTree::new(
                View::new()
                    .style(Style::new().width(800.0).height(600.0))
                    .child(modal),
            )
            .unwrap();
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            let mut measurer = MockMeasurer;
            let mut ctx = lumina::InteractionContext::new();

            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut measurer)
                .unwrap();
            crate::component::sync_overlay_components(&tree);
            assert_eq!(modal_builds.get(), 1);
            assert_eq!(inner_builds.get(), 1);

            // Updating the inner component's signal patches only the inner subtree
            // inside the kept modal without rebuilding the modal itself.
            inner_sig.set(2);
            let patched = crate::component::process_partial_updates(&mut tree, |k, e| {
                panic!("unexpected patch failure for {k}: {e}");
            });
            assert_eq!(patched, 1);
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut measurer)
                .unwrap();
            assert_eq!(modal_builds.get(), 1);
            assert_eq!(inner_builds.get(), 2);

            let ov_tree = &tree.overlay("comp-modal").unwrap().tree;
            let inner_id = ov_tree.id_for_key("comp-modal-inner").unwrap();
            assert_eq!(
                ov_tree
                    .view_at(inner_id)
                    .unwrap()
                    .text_content()
                    .map(|t| t.text.as_str()),
                Some("count=2")
            );
        }

        #[test]
        fn conditional_swapped_tooltips_in_keyed_subtrees_do_not_alias_or_steal_hover() {
            use crate::overlay::Tooltip;
            use lumina::{InteractionContext, PointerEvent, PointerEventKind, Signal};

            let minimized = Signal::new(false);
            let build = |is_min: bool| {
                crate::reset_build_ids();
                let body = if is_min {
                    View::new()
                        .key("pill")
                        .style(Style::new().width(100.0).height(40.0))
                        .child(
                            Tooltip::new("Expand")
                                .trigger(View::new().style(Style::new().width(40.0).height(40.0)))
                                .delay(std::time::Duration::from_millis(500))
                                .build(),
                        )
                } else {
                    View::new()
                        .key("inspector")
                        .style(Style::new().width(100.0).height(40.0))
                        .child(
                            Tooltip::new("Minimize")
                                .trigger(View::new().style(Style::new().width(40.0).height(40.0)))
                                .delay(std::time::Duration::ZERO)
                                .build(),
                        )
                };
                View::new()
                    .style(Style::new().width(400.0).height(200.0))
                    .child(body)
            };

            let find_tooltip_key = |tree: &ViewTree| -> String {
                let mut found = None;
                tree.for_each_view(|v| {
                    if matches!(
                        v.get_user_data::<OverlayRegistration>(),
                        Some(OverlayRegistration::Tooltip(_))
                    ) {
                        found = v.get_key().map(str::to_owned);
                    }
                });
                found.expect("tooltip trigger view")
            };

            let mut tree = ViewTree::new(build(minimized.get_untracked())).unwrap();
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            let mut ctx = InteractionContext::new();
            let mut m = MockMeasurer;
            ctx.layout_frame(&mut tree, 400.0, 200.0, 0.016, &mut m)
                .unwrap();

            let inspector_tip_key = find_tooltip_key(&tree);
            assert!(
                inspector_tip_key.starts_with("__@inspector/"),
                "expected inspector-anchored key, got {inspector_tip_key:?}"
            );

            // Hover the minimize button (mirroring app_runner's CursorMoved hook):
            // frame 1 arms hover_start, frame 2 shows tooltip.
            tree.handle_pointer_event(
                &mut ctx,
                PointerEvent::new(20.0, 20.0),
                PointerEventKind::Move,
            );
            let hovered = tree.node_at(20.0, 20.0);
            tree.overlay_resolver().unwrap().set_hovered(hovered);
            ctx.layout_frame(&mut tree, 400.0, 200.0, 0.016, &mut m)
                .unwrap();
            ctx.layout_frame(&mut tree, 400.0, 200.0, 0.016, &mut m)
                .unwrap();
            assert_eq!(tree.overlays().count(), 1, "inspector tooltip opened");

            // Swap to the minimized pill occupying the exact same coordinates.
            minimized.set(true);
            tree.set_root(build(true)).unwrap();
            ctx.layout_frame(&mut tree, 400.0, 200.0, 0.016, &mut m)
                .unwrap();

            let pill_tip_key = find_tooltip_key(&tree);
            assert!(
                pill_tip_key.starts_with("__@pill/"),
                "expected pill-anchored key, got {pill_tip_key:?}"
            );
            assert_ne!(
                inspector_tip_key, pill_tip_key,
                "swapped tooltips in distinct keyed subtrees must never collide"
            );
            // The unmounted inspector tooltip may still be fading out, so advance
            // past its exit animation and assert no active or pill-keyed overlay exists.
            assert!(
                tree.overlay(&pill_tip_key).is_none(),
                "pill tooltip must not open immediately on swap"
            );
            for _ in 0..60 {
                if !tree.update_overlay_animations(0.016) {
                    break;
                }
            }
            assert_eq!(
                tree.overlays().count(),
                0,
                "unmounted inspector tooltip must exit cleanly and not alias onto the pill"
            );

            // Even after hovering the pill at the same position, its 500ms delay starts fresh.
            tree.handle_pointer_event(
                &mut ctx,
                PointerEvent::new(20.0, 20.0),
                PointerEventKind::Move,
            );
            let hovered = tree.node_at(20.0, 20.0);
            tree.overlay_resolver().unwrap().set_hovered(hovered);
            ctx.layout_frame(&mut tree, 400.0, 200.0, 0.016, &mut m)
                .unwrap();
            ctx.layout_frame(&mut tree, 400.0, 200.0, 0.016, &mut m)
                .unwrap();
            assert_eq!(
                tree.overlays().count(),
                0,
                "pill tooltip must not inherit inspector tooltip's showing state"
            );
        }

        #[test]
        fn dropdown_preserves_trigger_key_and_survives_conditional_sibling_overlay() {
            use crate::overlay::Dropdown;
            use crate::widgets::button;
            use lumina::{InteractionContext, Signal};

            let show_first = Signal::new(false);
            let open_first = Signal::new(false);
            let open_second = Signal::new(true);

            let build = |include_first: bool| {
                crate::reset_build_ids();
                let mut root = View::new().style(Style::new().column().width(400.0).height(300.0));
                if include_first {
                    root = root.child(
                        View::new().key("first-bar").child(
                            Dropdown::new(&open_first)
                                .trigger(button("Temp").build())
                                .content(|| View::new().style(Style::new().size(80.0, 40.0)))
                                .build(),
                        ),
                    );
                }
                root.child(
                    View::new().key("second-bar").child(
                        Dropdown::new(&open_second)
                            .trigger(button("File").key("file-trigger").build())
                            .content(|| View::new().style(Style::new().size(120.0, 60.0)))
                            .build(),
                    ),
                )
            };

            let mut tree = ViewTree::new(build(false)).unwrap();
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            let mut ctx = InteractionContext::new();
            let mut m = MockMeasurer;
            ctx.layout_frame(&mut tree, 400.0, 300.0, 0.016, &mut m)
                .unwrap();

            assert!(
                tree.id_for_key("file-trigger").is_some(),
                "Dropdown must preserve the trigger's existing key instead of overwriting it"
            );
            assert!(tree.overlay("file-trigger").is_some());

            // Insert a conditional Dropdown ahead of the second bar.
            show_first.set(true);
            tree.set_root(build(true)).unwrap();
            ctx.layout_frame(&mut tree, 400.0, 300.0, 0.016, &mut m)
                .unwrap();

            assert!(tree.id_for_key("file-trigger").is_some());
            assert!(
                tree.overlay("file-trigger").is_some(),
                "second Dropdown's overlay must stay open under the same key when a conditional sibling appears"
            );
        }

        #[test]
        fn conditional_sibling_widgets_do_not_renumber_or_drop_focus() {
            use crate::widgets::{TextFieldState, collapsible, slider, tabs, text_input};
            use lumina::{InteractionContext, Signal};

            let s1 = Signal::new(10.0f32);
            let s2 = Signal::new(50.0f32);
            let t1 = TextFieldState::new("first");
            let t2 = TextFieldState::new("second");
            let tab1 = Signal::new(0usize);
            let tab2 = Signal::new(1usize);

            let build = |include_first: bool| {
                crate::reset_build_ids();
                let mut root = View::new().style(Style::new().column().width(500.0).height(400.0));
                if include_first {
                    root = root.child(
                        View::new()
                            .key("panel-a")
                            .child(slider(&s1).build())
                            .child(text_input(&t1).build())
                            .child(tabs(&["X", "Y"], &tab1).build())
                            .child(collapsible(true, View::new().text("a")).build()),
                    );
                }
                root.child(
                    View::new()
                        .key("panel-b")
                        .child(slider(&s2).build())
                        .child(text_input(&t2).build())
                        .child(tabs(&["A", "B"], &tab2).build())
                        .child(collapsible(true, View::new().text("b")).build()),
                )
            };

            let child_keys_in = |tree: &ViewTree, parent_key: &str| -> Vec<String> {
                let parent_id = tree.id_for_key(parent_key).expect(parent_key);
                let mut keys = Vec::new();
                tree.for_each_view(|v| {
                    if tree.find_parent(v.id()) == Some(parent_id) {
                        keys.push(v.get_key().expect("child key").to_owned());
                    }
                });
                keys
            };

            let mut tree = ViewTree::new(build(false)).unwrap();
            let mut ctx = InteractionContext::new();
            let mut m = MockMeasurer;
            ctx.layout_frame(&mut tree, 500.0, 400.0, 0.016, &mut m)
                .unwrap();

            let keys_before = child_keys_in(&tree, "panel-b");
            let input_key = keys_before[1].clone();
            ctx.set_focused(Some(input_key.clone()));

            // Mount conditional sibling panel-a before panel-b.
            tree.set_root(build(true)).unwrap();
            ctx.layout_frame(&mut tree, 500.0, 400.0, 0.016, &mut m)
                .unwrap();

            let keys_after = child_keys_in(&tree, "panel-b");
            assert_eq!(
                keys_before, keys_after,
                "inserting conditional sibling widgets must not change any widget keys in panel-b"
            );
            assert_eq!(
                ctx.focused(),
                Some(input_key.as_str()),
                "focus on panel-b's TextInput must survive conditional sibling insertion"
            );
        }

        #[test]
        fn unkeyed_nested_tooltip_inside_overlay_is_scoped_and_does_not_collide_with_main_tree() {
            use crate::overlay::{Modal, Tooltip};
            use lumina::{InteractionContext, PointerEvent, PointerEventKind, Signal};

            let open = Signal::new(true);
            let build = || {
                crate::reset_build_ids();
                View::new()
                    .style(Style::new().width(600.0).height(400.0))
                    .child(
                        Tooltip::new("Main tip")
                            .trigger(View::new().style(Style::new().width(60.0).height(30.0)))
                            .delay(std::time::Duration::ZERO)
                            .build(),
                    )
                    .child(
                        Modal::new(&open)
                            .key("info-modal")
                            .content(|| {
                                View::new()
                                    .style(Style::new().width(200.0).height(120.0))
                                    .child(
                                        Tooltip::new("Modal tip")
                                            .trigger(
                                                View::new()
                                                    .style(Style::new().width(80.0).height(30.0)),
                                            )
                                            .delay(std::time::Duration::ZERO)
                                            .build(),
                                    )
                            })
                            .build(),
                    )
            };

            let mut tree = ViewTree::new(build()).unwrap();
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            let mut ctx = InteractionContext::new();
            let mut m = MockMeasurer;
            ctx.layout_frame(&mut tree, 600.0, 400.0, 0.016, &mut m)
                .unwrap();

            let mut main_tip_key = None;
            tree.for_each_view(|v| {
                if matches!(
                    v.get_user_data::<OverlayRegistration>(),
                    Some(OverlayRegistration::Tooltip(_))
                ) {
                    main_tip_key = v.get_key().map(str::to_owned);
                }
            });
            let main_tip_key = main_tip_key.expect("main tooltip key");

            let modal_layer = tree.overlay("info-modal").expect("modal overlay");
            let mut modal_tip_id = None;
            let mut modal_tip_key = None;
            modal_layer.tree.for_each_view(|v| {
                if matches!(
                    v.get_user_data::<OverlayRegistration>(),
                    Some(OverlayRegistration::Tooltip(_))
                ) {
                    modal_tip_id = Some(v.id());
                    modal_tip_key = v.get_key().map(str::to_owned);
                }
            });
            let modal_tip_key = modal_tip_key.expect("modal tooltip key");
            let modal_tip_bounds = modal_layer
                .tree
                .get_bounds(modal_tip_id.unwrap())
                .expect("modal tooltip bounds");
            let (ox, oy) = modal_layer
                .tree
                .transform()
                .map(|t| t.offset)
                .unwrap_or((0.0, 0.0));

            assert_ne!(
                main_tip_key, modal_tip_key,
                "unkeyed overlay tooltip must never alias unkeyed main-tree tooltip"
            );
            assert!(
                modal_tip_key.starts_with("__@overlay:info-modal"),
                "expected overlay-scoped auto-key, got {modal_tip_key:?}"
            );

            // Hover the nested tooltip inside the modal: frame 1 arms hover_start, frame 2 shows it.
            let (px, py) = (
                ox + modal_tip_bounds.x + modal_tip_bounds.width / 2.0,
                oy + modal_tip_bounds.y + modal_tip_bounds.height / 2.0,
            );
            let hovered_in_modal = tree
                .overlay("info-modal")
                .and_then(|layer| layer.tree.node_at(px, py));
            assert_eq!(hovered_in_modal, modal_tip_id);
            tree.handle_pointer_event(&mut ctx, PointerEvent::new(px, py), PointerEventKind::Move);
            tree.overlay_resolver()
                .unwrap()
                .set_hovered(hovered_in_modal);
            ctx.layout_frame(&mut tree, 600.0, 400.0, 0.016, &mut m)
                .unwrap();
            ctx.layout_frame(&mut tree, 600.0, 400.0, 0.016, &mut m)
                .unwrap();
            assert_eq!(
                tree.overlays().count(),
                2,
                "modal + nested tooltip overlay must both be active"
            );
            ctx.layout_frame(&mut tree, 600.0, 400.0, 0.016, &mut m)
                .unwrap();
            assert_eq!(
                tree.overlays().count(),
                2,
                "nested tooltip state must not be pruned on subsequent main-tree resolves"
            );
        }

        #[test]
        fn main_tree_tooltip_does_not_activate_through_modal_scrim() {
            use crate::overlay::{Modal, Tooltip};
            use lumina::layout::{InteractionContext, ViewTree};
            use lumina::{PointerEvent, PointerEventKind, Signal};

            crate::theme::ThemeContext::set_current(crate::theme::ThemeContext::system());

            let modal_open = Signal::new(true);
            let top_btn = Tooltip::new("Top bar action")
                .key("top-bar-tip")
                .delay(Duration::ZERO)
                .trigger(
                    View::new()
                        .style(Style::new().width(100.0).height(36.0))
                        .child(View::new().text("Flow")),
                )
                .build();

            let modal = Modal::new(&modal_open)
                .key("welcome-modal")
                .content(|| View::new().style(Style::new().width(240.0).height(140.0)))
                .build();

            let root = View::new()
                .style(Style::new().column().width(800.0).height(600.0))
                .children(vec![top_btn, modal]);

            let mut tree = ViewTree::new(root).unwrap();
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            let mut ctx = InteractionContext::new();
            let mut m = MockMeasurer;
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .unwrap();

            assert!(tree.overlay("welcome-modal").is_some());

            // Move the pointer directly over the top-bar button behind the scrim.
            tree.handle_pointer_event(
                &mut ctx,
                PointerEvent::new(40.0, 18.0),
                PointerEventKind::Move,
            );
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .unwrap();
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .unwrap();

            assert!(
                tree.overlay("top-bar-tip").is_none(),
                "tooltip behind a blocking modal scrim must never activate"
            );

            // Once the modal closes and finishes its exit animation, hovering the
            // top-bar button activates its tooltip normally.
            modal_open.set(false);
            for _ in 0..40 {
                ctx.layout_frame(&mut tree, 800.0, 600.0, 0.05, &mut m)
                    .unwrap();
                tree.update_overlay_animations(0.05);
            }
            assert!(tree.overlay("welcome-modal").is_none());

            tree.handle_pointer_event(
                &mut ctx,
                PointerEvent::new(40.0, 18.0),
                PointerEventKind::Move,
            );
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .unwrap();
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .unwrap();
            assert!(
                tree.overlay("top-bar-tip").is_some(),
                "tooltip must activate once the blocking modal is dismissed"
            );
        }

        #[test]
        fn opening_modal_immediately_suppresses_already_showing_main_tooltip() {
            use crate::overlay::{Modal, Tooltip};
            use lumina::layout::{InteractionContext, ViewTree};
            use lumina::{PointerEvent, PointerEventKind, Signal};

            crate::theme::ThemeContext::set_current(crate::theme::ThemeContext::system());

            let modal_open = Signal::new(false);
            let top_btn = Tooltip::new("Top bar action")
                .key("top-bar-tip")
                .delay(Duration::ZERO)
                .trigger(View::new().style(Style::new().width(100.0).height(36.0)))
                .build();
            let modal = Modal::new(&modal_open)
                .key("prefs-modal")
                .content(|| View::new().style(Style::new().width(240.0).height(140.0)))
                .build();

            let root = View::new()
                .style(Style::new().column().width(800.0).height(600.0))
                .children(vec![top_btn, modal]);

            let mut tree = ViewTree::new(root).unwrap();
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            let mut ctx = InteractionContext::new();
            let mut m = MockMeasurer;
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .unwrap();

            // Hover top-bar button until its tooltip is active.
            tree.handle_pointer_event(
                &mut ctx,
                PointerEvent::new(40.0, 18.0),
                PointerEventKind::Move,
            );
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .unwrap();
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .unwrap();
            assert!(tree.overlay("top-bar-tip").is_some_and(|o| !o.is_closing));

            // Open the modal via keyboard/state without moving the pointer.
            modal_open.set(true);
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .unwrap();

            assert!(tree.overlay("prefs-modal").is_some_and(|o| !o.is_closing));
            assert!(
                tree.overlay("top-bar-tip").is_none_or(|o| o.is_closing),
                "opening a blocking modal must dismiss any active main-tree tooltip on the same frame"
            );
        }

        #[test]
        fn nested_tooltip_on_multi_child_anchor_inside_modal_activates_on_pointer_move() {
            use crate::overlay::{Modal, Tooltip};
            use lumina::layout::{InteractionContext, ViewTree};
            use lumina::{PointerEvent, PointerEventKind, Signal};

            crate::theme::ThemeContext::set_current(crate::theme::ThemeContext::system());

            let modal_open = Signal::new(true);
            let modal = Modal::new(&modal_open)
                .key("dialog-modal")
                .content(|| {
                    View::new()
                        .style(Style::new().width(240.0).height(140.0).padding(Space::Md))
                        .child(
                            Tooltip::new("Copy project path")
                                .key("modal-copy-tip")
                                .delay(Duration::ZERO)
                                .trigger(
                                    View::new()
                                        .style(Style::new().width(80.0).height(32.0))
                                        .child(
                                            View::new()
                                                .key("modal-copy-child")
                                                .style(Style::new().width(80.0).height(32.0)),
                                        ),
                                )
                                .build(),
                        )
                })
                .build();

            let root = View::new()
                .style(Style::new().width(800.0).height(600.0))
                .child(modal);

            let mut tree = ViewTree::new(root).unwrap();
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            let mut ctx = InteractionContext::new();
            let mut m = MockMeasurer;
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .unwrap();

            let modal_layer = tree.overlay("dialog-modal").expect("modal open");
            let (ox, oy) = modal_layer
                .tree
                .transform()
                .map(|t| t.offset)
                .unwrap_or((0.0, 0.0));
            let (_, child_bounds) = modal_layer
                .tree
                .view_by_key("modal-copy-child")
                .expect("child inside modal tooltip trigger");
            let px = ox + child_bounds.x + child_bounds.width / 2.0;
            let py = oy + child_bounds.y + child_bounds.height / 2.0;

            // Real pointer move only — no manual set_hovered call.
            tree.handle_pointer_event(&mut ctx, PointerEvent::new(px, py), PointerEventKind::Move);
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .unwrap();
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .unwrap();

            assert!(
                tree.overlay("modal-copy-tip")
                    .is_some_and(|o| !o.is_closing),
                "nested tooltip inside a modal must activate when hovering a descendant child"
            );
        }

        #[test]
        fn interactive_tooltip_stays_open_when_hovering_content_without_blocking_window() {
            use crate::overlay::{Alignment, Tooltip};
            use lumina::layout::{InteractionContext, ViewTree};
            use lumina::{PointerEvent, PointerEventKind};

            crate::theme::ThemeContext::set_current(crate::theme::ThemeContext::system());

            let tip = Tooltip::new("Interactive details")
                .key("interactive-tip")
                .delay(Duration::ZERO)
                .interactive(true)
                .placement(Alignment::Bottom)
                .trigger(View::new().style(Style::new().width(100.0).height(30.0)))
                .build();
            let root = View::new()
                .style(Style::new().width(800.0).height(600.0))
                .child(tip);

            let mut tree = ViewTree::new(root).unwrap();
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            let mut ctx = InteractionContext::new();
            let mut m = MockMeasurer;
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .unwrap();

            // Hover trigger to open the interactive tooltip.
            tree.handle_pointer_event(
                &mut ctx,
                PointerEvent::new(50.0, 15.0),
                PointerEventKind::Move,
            );
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .unwrap();
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .unwrap();

            let tip_layer = tree
                .overlay("interactive-tip")
                .expect("interactive tooltip open");
            assert!(
                !tip_layer.blocks_pointer,
                "interactive tooltip must not install a full-window pointer block"
            );
            let (ox, oy) = tip_layer
                .tree
                .transform()
                .map(|t| t.offset)
                .unwrap_or((0.0, 0.0));
            let tip_bounds = tip_layer.tree.cached_bounds().expect("tooltip bounds");

            // Move pointer off the trigger and onto the tooltip itself.
            tree.handle_pointer_event(
                &mut ctx,
                PointerEvent::new(ox + tip_bounds.width / 2.0, oy + tip_bounds.height / 2.0),
                PointerEventKind::Move,
            );
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .unwrap();
            assert!(
                tree.overlay("interactive-tip")
                    .is_some_and(|o| !o.is_closing),
                "interactive tooltip must remain active while its own content is hovered"
            );
        }

        #[test]
        fn bare_component_popover_keeps_theme_and_anchor_width_after_patch_subtree() {
            use crate::overlay::{Popover, PopoverSurface};
            use lumina::Signal;
            use lumina::layout::{InteractionContext, ViewTree};

            let theme_ctx = crate::theme::ThemeContext::new(
                crate::theme::ObsidianTheme::new(),
                crate::theme::FrostedTheme::new(),
            );
            crate::theme::ThemeContext::set_current(theme_ctx);
            let expected_text_color = crate::theme::ThemeContext::current_theme().colors().text;

            let open = Signal::new(true);
            let rev = Signal::new(0_u32);
            let rev_for_pop = rev.clone();
            let pop = Popover::new(&open)
                .key("bare-comp-pop")
                .surface(PopoverSurface::Bare)
                .match_anchor_width(true)
                .trigger(
                    View::new()
                        .key("pop-anchor")
                        .style(Style::new().width(220.0).height(32.0)),
                )
                .content(move || {
                    let rev = rev_for_pop.clone();
                    crate::component("pop-comp-root", move || {
                        let n = rev.get();
                        View::new()
                            .style(Style::new().height(48.0))
                            .text(format!("rev={n}"))
                    })
                })
                .build();

            let root = View::new()
                .style(Style::new().width(800.0).height(600.0))
                .child(pop);
            let mut tree = ViewTree::new(root).expect("tree");
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            let mut ctx = InteractionContext::new();
            let mut m = MockMeasurer;
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .expect("initial layout");
            crate::component::sync_overlay_components(&tree);

            let initial_bounds = {
                let layer = tree.overlay("bare-comp-pop").expect("popover open");
                let (_, b) = layer
                    .tree
                    .view_by_key("pop-comp-root")
                    .expect("popover component");
                assert!(
                    (b.width - 220.0).abs() <= 0.5,
                    "bare component popover must match anchor width 220px, got {}",
                    b.width
                );
                assert_eq!(
                    layer
                        .tree
                        .get_style(layer.tree.root().id())
                        .and_then(|s| s.text_color),
                    Some(expected_text_color),
                    "overlay root ancestor must carry seeded theme text_color"
                );
                b
            };

            rev.set(1);
            let patched = crate::component::process_partial_updates(&mut tree, |k, e| {
                panic!("patch_subtree({k}) failed: {e}")
            });
            assert_eq!(patched, 1);
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .expect("post-patch layout");

            let layer = tree.overlay("bare-comp-pop").expect("popover still open");
            let (_, after_bounds) = layer
                .tree
                .view_by_key("pop-comp-root")
                .expect("popover component after patch");
            assert_eq!(
                after_bounds, initial_bounds,
                "patch_subtree must preserve match_anchor_width on bare component popover"
            );
            assert_eq!(
                layer
                    .tree
                    .get_style(layer.tree.root().id())
                    .and_then(|s| s.text_color),
                Some(expected_text_color),
                "patch_subtree must preserve seeded theme text_color on overlay root ancestor"
            );
        }

        #[test]
        fn tooltip_wrapping_icon_button_shows_single_overriding_tooltip_on_hover() {
            use crate::overlay::{Alignment, Tooltip};
            use crate::widgets::{IconSource, icon_button};
            use lumina::layout::{InteractionContext, ViewTree};
            use lumina::{PointerEvent, PointerEventKind};

            crate::widgets::reset_widget_keys();
            crate::theme::ThemeContext::set_current(crate::theme::ThemeContext::system());

            let btn = Tooltip::new("Close panel")
                .shortcut("⌘W")
                .placement(Alignment::Bottom)
                .delay(Duration::ZERO)
                .trigger(icon_button(IconSource::glyph('\u{2715}'), "Close").build())
                .build();
            let btn_key = btn.get_key().expect("keyed icon button").to_string();

            let root = View::new()
                .style(Style::new().width(400.0).height(200.0))
                .child(btn);

            let mut tree = ViewTree::new(root).expect("tree");
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            let mut ctx = InteractionContext::new();
            let mut m = MockMeasurer;
            ctx.layout_frame(&mut tree, 400.0, 200.0, 0.016, &mut m)
                .unwrap();

            let (_, bounds) = tree.view_by_key(&btn_key).expect("icon button bounds");
            tree.handle_pointer_event(
                &mut ctx,
                PointerEvent::new(
                    bounds.x + bounds.width * 0.5,
                    bounds.y + bounds.height * 0.5,
                ),
                PointerEventKind::Move,
            );
            ctx.layout_frame(&mut tree, 400.0, 200.0, 0.016, &mut m)
                .unwrap();
            ctx.layout_frame(&mut tree, 400.0, 200.0, 0.016, &mut m)
                .unwrap();

            let active: Vec<_> = tree.overlays().filter(|o| !o.is_closing).collect();
            assert_eq!(
                active.len(),
                1,
                "hovering an icon button wrapped in Tooltip must show exactly one tooltip"
            );
            assert_eq!(
                active[0].tree.root().a11y().label.as_deref(),
                Some("Close panel (⌘W)")
            );
        }

        #[test]
        fn nested_tooltips_activate_only_nearest_hovered_ancestor() {
            use crate::overlay::{Alignment, Tooltip};
            use crate::widgets::{IconSource, icon_button};
            use lumina::layout::{InteractionContext, ViewTree};
            use lumina::{PointerEvent, PointerEventKind};

            crate::widgets::reset_widget_keys();
            crate::theme::ThemeContext::set_current(crate::theme::ThemeContext::system());

            let inner_btn = Tooltip::new("Delete item")
                .key("inner-delete-tip")
                .delay(Duration::ZERO)
                .placement(Alignment::Bottom)
                .trigger(
                    icon_button(IconSource::glyph('\u{2715}'), "Delete")
                        .size(16.0)
                        .build(),
                )
                .build();

            let row = Tooltip::new("Inspect row details")
                .key("outer-row-tip")
                .delay(Duration::ZERO)
                .placement(Alignment::Bottom)
                .trigger(
                    View::new()
                        .style(Style::new().row().width(240.0).height(40.0))
                        .child(
                            View::new()
                                .key("row-label-area")
                                .style(Style::new().width(160.0).height(40.0)),
                        )
                        .child(inner_btn),
                )
                .build();

            let root = View::new()
                .style(Style::new().width(600.0).height(300.0))
                .child(row);

            let mut tree = ViewTree::new(root).expect("tree");
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            let mut ctx = InteractionContext::new();
            let mut m = MockMeasurer;
            ctx.layout_frame(&mut tree, 600.0, 300.0, 0.016, &mut m)
                .unwrap();

            let (_, label_bounds) = tree.view_by_key("row-label-area").expect("row label");
            let (_, btn_bounds) = tree.view_by_key("inner-delete-tip").expect("inner button");

            // 1. Hovering the row outside the button activates only the outer tooltip.
            tree.handle_pointer_event(
                &mut ctx,
                PointerEvent::new(
                    label_bounds.x + label_bounds.width * 0.5,
                    label_bounds.y + label_bounds.height * 0.5,
                ),
                PointerEventKind::Move,
            );
            ctx.layout_frame(&mut tree, 600.0, 300.0, 0.016, &mut m)
                .unwrap();
            ctx.layout_frame(&mut tree, 600.0, 300.0, 0.016, &mut m)
                .unwrap();

            let active: Vec<&str> = tree
                .overlays()
                .filter(|o| !o.is_closing)
                .map(|o| o.key.as_str())
                .collect();
            assert_eq!(active, vec!["outer-row-tip"]);

            // 2. Moving onto the nested icon button dismisses the outer tooltip
            //    and shows only the inner tooltip.
            tree.handle_pointer_event(
                &mut ctx,
                PointerEvent::new(
                    btn_bounds.x + btn_bounds.width * 0.5,
                    btn_bounds.y + btn_bounds.height * 0.5,
                ),
                PointerEventKind::Move,
            );
            ctx.layout_frame(&mut tree, 600.0, 300.0, 0.016, &mut m)
                .unwrap();
            ctx.layout_frame(&mut tree, 600.0, 300.0, 0.016, &mut m)
                .unwrap();

            let active: Vec<&str> = tree
                .overlays()
                .filter(|o| !o.is_closing)
                .map(|o| o.key.as_str())
                .collect();
            assert_eq!(active, vec!["inner-delete-tip"]);

            // 3. Moving back onto the row switches back to the outer tooltip only.
            tree.handle_pointer_event(
                &mut ctx,
                PointerEvent::new(
                    label_bounds.x + label_bounds.width * 0.5,
                    label_bounds.y + label_bounds.height * 0.5,
                ),
                PointerEventKind::Move,
            );
            ctx.layout_frame(&mut tree, 600.0, 300.0, 0.016, &mut m)
                .unwrap();
            ctx.layout_frame(&mut tree, 600.0, 300.0, 0.016, &mut m)
                .unwrap();

            let active: Vec<&str> = tree
                .overlays()
                .filter(|o| !o.is_closing)
                .map(|o| o.key.as_str())
                .collect();
            assert_eq!(active, vec!["outer-row-tip"]);
        }

        #[test]
        fn nested_tooltips_inside_modal_activate_only_nearest_hovered_ancestor() {
            use crate::overlay::{Alignment, Modal, Tooltip};
            use crate::widgets::{IconSource, icon_button};
            use lumina::Signal;
            use lumina::layout::{InteractionContext, ViewTree};
            use lumina::{PointerEvent, PointerEventKind};

            crate::widgets::reset_widget_keys();
            crate::theme::ThemeContext::set_current(crate::theme::ThemeContext::system());

            let modal_open = Signal::new(true);
            let modal = Modal::new(&modal_open)
                .key("nested-tip-modal")
                .content(|| {
                    let inner_btn = Tooltip::new("Copy value")
                        .key("modal-inner-tip")
                        .delay(Duration::ZERO)
                        .placement(Alignment::Bottom)
                        .trigger(
                            icon_button(IconSource::glyph('\u{2713}'), "Copy")
                                .size(16.0)
                                .build(),
                        )
                        .build();

                    Tooltip::new("Modal row")
                        .key("modal-outer-tip")
                        .delay(Duration::ZERO)
                        .placement(Alignment::Bottom)
                        .trigger(
                            View::new()
                                .style(Style::new().row().width(240.0).height(40.0))
                                .child(
                                    View::new()
                                        .key("modal-row-label")
                                        .style(Style::new().width(160.0).height(40.0)),
                                )
                                .child(inner_btn),
                        )
                        .build()
                })
                .build();

            let root = View::new()
                .style(Style::new().width(800.0).height(600.0))
                .child(modal);

            let mut tree = ViewTree::new(root).expect("tree");
            tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
            let mut ctx = InteractionContext::new();
            let mut m = MockMeasurer;
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .unwrap();

            let (ox, oy, btn_bounds) = {
                let layer = tree.overlay("nested-tip-modal").expect("modal open");
                let (ox, oy) = layer
                    .tree
                    .transform()
                    .map(|t| t.offset)
                    .unwrap_or((0.0, 0.0));
                let (_, b) = layer
                    .tree
                    .view_by_key("modal-inner-tip")
                    .expect("inner button in modal");
                (ox, oy, b)
            };

            tree.handle_pointer_event(
                &mut ctx,
                PointerEvent::new(
                    ox + btn_bounds.x + btn_bounds.width * 0.5,
                    oy + btn_bounds.y + btn_bounds.height * 0.5,
                ),
                PointerEventKind::Move,
            );
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .unwrap();
            ctx.layout_frame(&mut tree, 800.0, 600.0, 0.016, &mut m)
                .unwrap();

            let active_tips: Vec<&str> = tree
                .overlays()
                .filter(|o| !o.is_closing && o.key != "nested-tip-modal")
                .map(|o| o.key.as_str())
                .collect();
            assert_eq!(
                active_tips,
                vec!["modal-inner-tip"],
                "hovering nested tooltip trigger inside a modal must activate only the innermost tooltip"
            );
        }
    }
}
