//! Registry of scroll containers the app runner drives each frame.
//!
//! A scroll container registers itself during build with its
//! [`ScrollController`] and the keys of the views it wants driven. Every frame
//! the runner then:
//!
//! - **in the tick loop**, advances the controller's physics and scrollbar
//!   fades ([`drive_physics`]);
//! - **after the tick loop**, translates the container's content node and
//!   scrollbar thumbs to the Scroller's current offsets through the tree's
//!   scroll-offset map ([`drive_offsets`]) — the render-time path, so a
//!   scrolled pixel never rebuilds a view, and fades its scrollbars to their
//!   current opacity ([`drive_fades`]), so an auto-hide never does either;
//! - **after layout**, pushes the laid-out viewport size and the content
//!   extent into the Scroller ([`drive_bounds`]), so a container that fills
//!   its parent learns its own bounds without caller wiring.
//!
//! The same entries serve focus reveal: the runner routes programmatic
//! scroll adjustments through [`scroll_container_signal`], so the signal a
//! container's gestures drive stays the single authority over its position.
//!
//! Entries whose keys are absent from the tree being driven are skipped, so a
//! registration outliving its view is inert, and a panel that lives in an
//! overlay tree drives its own containers by calling the two `drive_*`
//! functions with that tree.

use std::collections::HashMap;

use lumina::{NodeTransform, Signal, ViewTree};

use crate::widgets::{ScrollAxis, ScrollController, ScrollState};

/// Where a container's scrollable extent comes from after layout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExtentSource {
    /// Taffy's content size of the viewport node — content that sizes itself.
    Measured,
    /// Known without measuring: an explicit caller value, or a virtualized
    /// list's analytic total. Width, then height.
    Fixed(f32, f32),
}

/// A keyed holder the runner translates so its child, the scrollbar thumb,
/// tracks the scroll position without a rebuild.
#[derive(Debug, Clone, PartialEq)]
pub struct ThumbDrive {
    /// Key of the holder view; its child is the thumb visual.
    pub holder_key: String,
    /// Which offset the thumb reflects.
    pub axis: ScrollAxis,
    /// Distance the thumb travels from the track start at full scroll.
    pub travel: f32,
}

/// A keyed scrollbar the runner fades at render time, so the auto-hide
/// animation never rebuilds the view tree.
///
/// The opacity lands on the bar's container view as a
/// [`NodeTransform`] and cascades to the track and
/// thumb beneath it. Only the *fade* travels this channel: whether the bar
/// exists at all stays a build-time decision, because an invisible bar must
/// not keep hit-testing or claim the cursor.
#[derive(Debug, Clone, PartialEq)]
pub struct BarFade {
    /// Key of the scrollbar's container view.
    pub bar_key: String,
    /// Which scrollbar's fade drives it.
    pub axis: ScrollAxis,
}

/// One registered scroll container.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct ScrollContainer {
    /// Key of the view carrying `Overflow::Scroll`; also the registry key.
    pub viewport_key: String,
    /// The physics unit the container's gestures drive: Scroller, scrollbar
    /// signals, axis, fade knobs. Bounds on an axis it does not scroll are
    /// left alone.
    pub controller: ScrollController,
    /// Content node translated each frame. `None` when the widget positions
    /// its content at build time and must not be translated twice.
    pub content_key: Option<String>,
    /// Bounds pushed after layout. `None` when the widget owns its bounds.
    pub extent: Option<ExtentSource>,
    /// Scrollbar thumbs translated each frame.
    pub thumbs: Vec<ThumbDrive>,
    /// Scrollbars faded each frame.
    pub fades: Vec<BarFade>,
    /// Keep the vertical scroll position pinned to the bottom as content grows.
    ///
    /// When enabled, layout-driven bounds changes advance the vertical offset
    /// to the new bottom whenever the viewport was already at the bottom
    /// before layout. Scrolling up unpins until the user returns to the bottom.
    pub stick_to_bottom: bool,
}

impl ScrollContainer {
    /// A container with measured extent and nothing driven but physics,
    /// bounds, and focus reveal. Add the driven parts with the setters.
    pub fn new(viewport_key: impl Into<String>, controller: &ScrollController) -> Self {
        Self {
            viewport_key: viewport_key.into(),
            controller: controller.clone(),
            content_key: None,
            extent: Some(ExtentSource::Measured),
            thumbs: Vec::new(),
            fades: Vec::new(),
            stick_to_bottom: false,
        }
    }

    /// The Scroller signal, the single authority over the position.
    pub fn signal(&self) -> &Signal<ScrollState> {
        self.controller.scroll_signal()
    }

    /// Names the content node the runner translates each frame.
    pub fn content_key(mut self, key: impl Into<String>) -> Self {
        self.content_key = Some(key.into());
        self
    }

    /// Sets where the extent comes from; `None` leaves bounds to the widget.
    pub fn extent(mut self, extent: Option<ExtentSource>) -> Self {
        self.extent = extent;
        self
    }

    /// Adds a scrollbar thumb to drive.
    pub fn thumb(mut self, thumb: ThumbDrive) -> Self {
        self.thumbs.push(thumb);
        self
    }

    /// Adds a scrollbar whose fade the runner drives.
    pub fn fade(mut self, fade: BarFade) -> Self {
        self.fades.push(fade);
        self
    }

    /// Keeps the vertical offset pinned to the bottom as content grows,
    /// releasing when the user scrolls away and re-engaging when they return.
    pub fn stick_to_bottom(mut self, enabled: bool) -> Self {
        self.stick_to_bottom = enabled;
        self
    }
}

#[derive(Clone)]
pub(crate) struct RegisteredScroll {
    container: ScrollContainer,
    in_overlay: bool,
    auto_managed: bool,
}

pub(crate) type ScrollContainerMap = HashMap<String, RegisteredScroll>;

fn register_scroll_container_inner(container: ScrollContainer, auto_managed: bool) {
    crate::window_scope::with_ambient(|ambient| {
        let mut map = ambient.scroll_containers.borrow_mut();
        let in_overlay = map
            .get(&container.viewport_key)
            .is_some_and(|existing| existing.in_overlay);
        map.insert(
            container.viewport_key.clone(),
            RegisteredScroll {
                container,
                in_overlay,
                auto_managed,
            },
        );
    });
}

/// Registers a scroll container under its viewport key, replacing any
/// prior entry for that key.
///
/// `scroll_view` and the app runner's root scroll call this during build.
/// Custom scrollable widgets register too if they want the runner to drive
/// them or to take part in focus reveal; the key must match the view that
/// carries `Overflow::Scroll`.
pub fn register_scroll_container(container: ScrollContainer) {
    register_scroll_container_inner(container, false);
}

/// Registers an auto-managed scroll container created by a `scroll_view`
/// without an explicit `.controller(...)` or `.scroll(...)`.
pub(crate) fn register_auto_scroll_container(container: ScrollContainer) {
    register_scroll_container_inner(container, true);
}

/// Evicts registered scroll containers whose viewport keys are no longer
/// present in the active tree or overlay trees.
///
/// Called by [`crate::component::sync_with_tree`] on full tree updates,
/// partial component patches, and runner teardown so unmounted dynamic
/// `scroll_view` containers do not accumulate in the thread-local registry or
/// continue ticking physics after unmount.
pub(crate) fn sync_with_tree<P: Fn(&str) -> bool>(present: P) {
    crate::window_scope::with_ambient(|ambient| {
        ambient
            .scroll_containers
            .borrow_mut()
            .retain(|k, _| present(k.as_str()));
    });
}

/// Synchronises scroll containers mounted inside overlay trees after overlay
/// layout, evicting overlay scroll containers once their overlay unmounts
/// without touching main-tree containers.
#[cfg(any(
    feature = "app-runner",
    feature = "test-harness",
    all(test, feature = "overlays")
))]
pub(crate) fn sync_overlay_with_tree<P: Fn(&str) -> bool>(in_overlay_tree: P) {
    crate::window_scope::with_ambient(|ambient| {
        ambient.scroll_containers.borrow_mut().retain(|k, entry| {
            if in_overlay_tree(k.as_str()) {
                entry.in_overlay = true;
                true
            } else {
                !entry.in_overlay
            }
        });
    });
}

/// Replaces the driven scrollbar thumbs and fades for an already-registered
/// scroll container. Called from `scroll_view`'s isolated scrollbar component
/// so bounds and scrollbar-fade updates never rebuild scrolled content.
pub(crate) fn update_scroll_chrome(
    viewport_key: &str,
    thumbs: Vec<ThumbDrive>,
    fades: Vec<BarFade>,
) {
    crate::window_scope::with_ambient(|ambient| {
        if let Some(entry) = ambient.scroll_containers.borrow_mut().get_mut(viewport_key) {
            entry.container.thumbs = thumbs;
            entry.container.fades = fades;
        }
    });
}

/// Looks up a registered scroll container's state signal by viewport key.
pub fn scroll_container_signal(viewport_key: &str) -> Option<Signal<ScrollState>> {
    crate::window_scope::with_ambient(|ambient| {
        ambient
            .scroll_containers
            .borrow()
            .get(viewport_key)
            .map(|entry| entry.container.signal().clone())
    })
}

/// Looks up the controller registered under `viewport_key`.
///
/// A `scroll_view` bound to a bare scroll signal reuses it across rebuilds so
/// the scrollbar state it synthesized (fade timing, drag) persists.
pub fn scroll_container_controller(viewport_key: &str) -> Option<ScrollController> {
    crate::window_scope::with_ambient(|ambient| {
        ambient
            .scroll_containers
            .borrow()
            .get(viewport_key)
            .map(|entry| entry.container.controller.clone())
    })
}

/// Looks up an auto-managed controller registered under `viewport_key`.
///
/// Returns `None` when the key holds a caller-owned controller or signal so an
/// uncontrolled `scroll_view` never silently reuses external state.
pub(crate) fn scroll_container_auto_controller(viewport_key: &str) -> Option<ScrollController> {
    crate::window_scope::with_ambient(|ambient| {
        ambient
            .scroll_containers
            .borrow()
            .get(viewport_key)
            .filter(|entry| entry.auto_managed)
            .map(|entry| entry.container.controller.clone())
    })
}

/// Advances every registered container's physics and scrollbar fades by `dt`.
///
/// The runner calls this inside its fixed-rate tick loop, before the app's
/// own `on_tick` callbacks. Unmounted containers are evicted on tree sync
/// (`sync_components` / runner teardown).
pub fn drive_physics(dt: f32) {
    for container in snapshot() {
        container.controller.tick(dt);
    }
}

/// Snapshot of the registry, taken so a driver never holds the borrow while
/// touching signals: a `set` runs dependent effects synchronously, which may
/// build and re-register.
fn snapshot() -> Vec<ScrollContainer> {
    crate::window_scope::with_ambient(|ambient| {
        ambient
            .scroll_containers
            .borrow()
            .values()
            .map(|entry| entry.container.clone())
            .collect()
    })
}

/// Whether any registered container still has physics or a fade to run, so
/// the runner keeps ticking at the physics rate instead of sleeping on the
/// frame after an input event.
pub fn any_animating() -> bool {
    crate::window_scope::with_ambient(|ambient| {
        ambient
            .scroll_containers
            .borrow()
            .values()
            .any(|entry| entry.container.controller.is_animating())
    })
}

/// Translates every registered container's content node and thumbs in
/// `tree` to its Scroller's current offsets.
///
/// Writes the `current` half of the tree's interpolated offsets, so it
/// belongs after the physics ticks and after
/// [`ViewTree::tick_scroll_offsets`] has advanced `prev` for the frame.
pub fn drive_offsets(tree: &mut ViewTree) {
    apply_offsets(tree, |tree, key, x, y| {
        tree.set_scroll_offset_current_by_key(key, x, y);
    });
}

/// Fades every registered container's scrollbars to their current opacity.
///
/// The opacity rides a [`NodeTransform`] on the bar's container view, so the
/// auto-hide animation costs no rebuild: the build decides only whether the
/// bar exists, and this decides how visible it is.
///
/// A write is skipped when the opacity already matches, because setting a
/// node transform marks content changed for the frame, which bypasses every
/// content-layer cache. A resting bar must therefore not be written at all.
pub fn drive_fades(tree: &mut ViewTree) {
    for container in snapshot() {
        for fade in &container.fades {
            let bar = match fade.axis {
                ScrollAxis::Horizontal => container.controller.scrollbar_h_signal(),
                ScrollAxis::Vertical | ScrollAxis::Both => container.controller.scrollbar_signal(),
            };
            let opacity = bar.get_untracked().opacity;
            let Some(id) = tree.id_for_key(&fade.bar_key) else {
                continue;
            };
            // Absent transform means the node renders as built: fully opaque.
            let rendered = tree.get_node_transform(id).map_or(1.0, |t| t.opacity);
            if rendered == opacity {
                continue;
            }
            tree.set_node_transform_by_key(
                &fade.bar_key,
                NodeTransform {
                    opacity,
                    ..NodeTransform::default()
                },
            );
        }
    }
}

fn apply_offsets(tree: &mut ViewTree, mut write: impl FnMut(&mut ViewTree, &str, f32, f32)) {
    for container in snapshot() {
        let state = container.signal().get_untracked();
        if let Some(content_key) = &container.content_key {
            write(
                tree,
                content_key,
                state.child_translation_x(),
                -state.offset(),
            );
        }
        let is_rtl = state.direction().is_rtl();
        for thumb in &container.thumbs {
            let (offset, max_scroll) = match thumb.axis {
                ScrollAxis::Horizontal => (
                    state.offset_x(),
                    state.content_width() - state.viewport_width(),
                ),
                ScrollAxis::Vertical | ScrollAxis::Both => (
                    state.offset(),
                    state.content_height() - state.viewport_height(),
                ),
            };
            if max_scroll <= 0.0 {
                continue;
            }
            let along = (offset / max_scroll).clamp(0.0, 1.0) * thumb.travel;
            let (x, y) = match thumb.axis {
                ScrollAxis::Horizontal => (if is_rtl { -along } else { along }, 0.0),
                ScrollAxis::Vertical | ScrollAxis::Both => (0.0, along),
            };
            write(tree, &thumb.holder_key, x, y);
        }
    }
}

/// Like [`drive_offsets`], but sets both halves of each interpolated offset
/// so the position lands at once. For trees whose offsets are not advanced
/// frame to frame — overlay panels that rebuild on demand — where a
/// current-only write would interpolate from a stale start forever.
pub fn snap_offsets(tree: &mut ViewTree) {
    apply_offsets(tree, |tree, key, x, y| {
        tree.set_scroll_offset_by_key(key, x, y);
    });
}

/// Distance from the bottom edge (in logical pixels) that still counts as
/// pinned. Absorbs subpixel layout rounding without swallowing an intentional
/// scroll-up gesture.
const STICK_TO_BOTTOM_TOLERANCE: f32 = 2.0;

/// Advances `after`'s vertical offset to the new bottom when `before` was
/// pinned at the previous bottom and the vertical scroll range changed.
///
/// Returns `true` when `after`'s offset changed. Leaves the offset alone when
/// the user scrolled away, is actively coasting upward, or is rubber-banding
/// past the new bottom.
pub(crate) fn apply_stick_to_bottom(before: &ScrollState, after: &mut ScrollState) -> bool {
    let old_max = (before.content_height() - before.viewport_height()).max(0.0);
    let new_max = (after.content_height() - after.viewport_height()).max(0.0);
    if (new_max - old_max).abs() <= 0.001 {
        return false;
    }
    let was_at_bottom =
        before.offset() >= old_max - STICK_TO_BOTTOM_TOLERANCE && before.velocity() >= -1.0;
    let overscrolled_past_new = before.offset() > old_max + 0.5 && before.offset() > new_max;
    if was_at_bottom && !overscrolled_past_new && (after.offset() - new_max).abs() > 0.001 {
        after.set_offset(new_max);
        return true;
    }
    false
}

/// Pushes each registered container's laid-out viewport size and content
/// extent into its Scroller. Containers without an extent source, or whose
/// viewport is not in `tree`, are left alone.
///
/// A change notifies the signal, so a build that depends on the bounds (the
/// scrollbar's geometry) re-runs; unchanged bounds are not written at all.
pub fn drive_bounds(tree: &ViewTree) {
    let _ = drive_bounds_inner(tree);
}

/// Like [`drive_bounds`], and immediately snaps the tree's scroll offsets for
/// any `stick_to_bottom` container whose vertical offset moved so newly
/// laid-out content renders pinned on the same frame.
#[cfg(any(feature = "app-runner", feature = "test-harness", test))]
pub(crate) fn drive_bounds_and_sync(tree: &mut ViewTree) {
    let moved = drive_bounds_inner(tree);
    for container in moved {
        snap_container_offsets(tree, &container);
    }
}

fn drive_bounds_inner(tree: &ViewTree) -> Vec<ScrollContainer> {
    let mut moved = Vec::new();
    for container in snapshot() {
        let Some(extent) = container.extent else {
            continue;
        };
        let Some((viewport_id, viewport)) = tree.view_by_key(&container.viewport_key) else {
            continue;
        };
        let (content_w, content_h) = match extent {
            ExtentSource::Fixed(w, h) => (w, h),
            ExtentSource::Measured => tree
                .content_size_by_key(&container.viewport_key)
                .unwrap_or((0.0, 0.0)),
        };
        let before = container.signal().get_untracked();
        let mut after = before.clone();
        after.set_direction(tree.resolved_direction(viewport_id));
        match container.controller.axis() {
            ScrollAxis::Vertical => after.set_vertical_bounds(content_h, viewport.height),
            ScrollAxis::Horizontal => after.set_horizontal_bounds(content_w, viewport.width),
            ScrollAxis::Both => {
                after.set_bounds(content_w, viewport.width, content_h, viewport.height)
            }
        }
        let offset_moved = container.stick_to_bottom
            && matches!(
                container.controller.axis(),
                ScrollAxis::Vertical | ScrollAxis::Both
            )
            && !container.controller.is_dragging()
            && apply_stick_to_bottom(&before, &mut after);
        if after != before {
            container.signal().set(after);
        }
        if offset_moved {
            moved.push(container);
        }
    }
    moved
}

#[cfg(any(feature = "app-runner", feature = "test-harness", test))]
pub(crate) fn snap_container_by_key(tree: &mut ViewTree, viewport_key: &str) {
    let container = crate::window_scope::with_ambient(|ambient| {
        ambient
            .scroll_containers
            .borrow()
            .get(viewport_key)
            .map(|entry| entry.container.clone())
    });
    let Some(container) = container else {
        return;
    };
    snap_container_in_tree_or_overlays(tree, &container);
}

#[cfg(any(feature = "app-runner", feature = "test-harness", test))]
fn snap_container_in_tree_or_overlays(tree: &mut ViewTree, container: &ScrollContainer) -> bool {
    if tree.id_for_key(&container.viewport_key).is_some() {
        snap_container_offsets(tree, container);
        return true;
    }
    let keys: Vec<String> = tree.overlays().map(|o| o.key.clone()).collect();
    for key in keys {
        if let Some(overlay_tree) = tree.overlay_mut(&key)
            && snap_container_in_tree_or_overlays(overlay_tree, container)
        {
            return true;
        }
    }
    false
}

#[cfg(any(feature = "app-runner", feature = "test-harness", test))]
fn snap_container_offsets(tree: &mut ViewTree, container: &ScrollContainer) {
    let state = container.signal().get_untracked();
    if let Some(content_key) = &container.content_key {
        snap_key_offset(
            tree,
            content_key,
            state.child_translation_x(),
            -state.offset(),
        );
    }
    let is_rtl = state.direction().is_rtl();
    for thumb in &container.thumbs {
        let (offset, max_scroll) = match thumb.axis {
            ScrollAxis::Horizontal => (
                state.offset_x(),
                state.content_width() - state.viewport_width(),
            ),
            ScrollAxis::Vertical | ScrollAxis::Both => (
                state.offset(),
                state.content_height() - state.viewport_height(),
            ),
        };
        if max_scroll <= 0.0 {
            continue;
        }
        let along = (offset / max_scroll).clamp(0.0, 1.0) * thumb.travel;
        let (x, y) = match thumb.axis {
            ScrollAxis::Horizontal => (if is_rtl { -along } else { along }, 0.0),
            ScrollAxis::Vertical | ScrollAxis::Both => (0.0, along),
        };
        snap_key_offset(tree, &thumb.holder_key, x, y);
    }
}

/// Sets a view's scroll offset so both `prev` and `current` land at `(x, y)`
/// on this frame without interpolating from the pre-layout position.
#[cfg(any(feature = "app-runner", feature = "test-harness", test))]
fn snap_key_offset(tree: &mut ViewTree, key: &str, x: f32, y: f32) {
    if x == 0.0 && y == 0.0 {
        tree.set_scroll_offset_by_key(key, 0.0, 0.0);
        if let Some(id) = tree.id_for_key(key) {
            tree.clear_scroll_offset(id);
        }
    } else {
        if let Some(id) = tree.id_for_key(key) {
            tree.clear_scroll_offset(id);
        }
        tree.set_scroll_offset_by_key(key, x, y);
    }
}

/// Drives bounds, offsets, and scrollbar fades for every active overlay tree
/// attached to `tree` (recursing into nested overlays).
///
/// Resolver-managed overlays (`Modal`, `Popover`, `Drawer`, `Sheet`,
/// `Dropdown`) build fresh overlay `ViewTree`s during `layout_view_tree`, so
/// their scroll containers must be measured and snapped right after layout —
/// otherwise their bounds stay at zero and scroll offsets never reach the
/// rendered overlay tree.
pub fn drive_overlays(tree: &mut ViewTree) {
    let keys: Vec<String> = tree.overlays().map(|o| o.key.clone()).collect();
    for key in keys {
        if let Some(overlay_tree) = tree.overlay_mut(&key) {
            drive_bounds(overlay_tree);
            snap_offsets(overlay_tree);
            drive_fades(overlay_tree);
            drive_overlays(overlay_tree);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumina::{Overflow, Style, View};

    fn vertical(signal: &Signal<ScrollState>) -> ScrollController {
        ScrollController::from_signals(signal, None, None, ScrollAxis::Vertical)
    }

    #[test]
    fn register_and_lookup() {
        let signal = Signal::new(ScrollState::new());
        register_scroll_container(ScrollContainer::new("test-viewport", &vertical(&signal)));

        let found = scroll_container_signal("test-viewport").expect("registered");
        // Writes through the looked-up signal reach the original.
        let mut state = found.get();
        state.set_bounds(0.0, 0.0, 1000.0, 400.0);
        state.scroll_to(150.0, false);
        found.set(state);
        assert_eq!(signal.get().offset(), 150.0);

        assert!(scroll_container_signal("unknown-viewport").is_none());
    }

    #[test]
    fn re_registering_replaces_the_entry() {
        let first = Signal::new(ScrollState::new());
        let second = Signal::new(ScrollState::new());
        register_scroll_container(ScrollContainer::new("swap-viewport", &vertical(&first)));
        register_scroll_container(ScrollContainer::new("swap-viewport", &vertical(&second)));

        let found = scroll_container_signal("swap-viewport").expect("registered");
        let mut state = found.get();
        state.set_bounds(0.0, 0.0, 500.0, 100.0);
        state.scroll_to(42.0, false);
        found.set(state);
        assert_eq!(second.get().offset(), 42.0);
        assert_eq!(first.get().offset(), 0.0);
    }

    /// A viewport of 100px over 500px of content, with a thumb holder that
    /// travels 80px.
    fn driven_tree() -> (ViewTree, Signal<ScrollState>) {
        let signal = Signal::new(ScrollState::new());
        let content = View::new()
            .key("drv-content")
            .style(Style::new().width(100.0).height(500.0));
        let thumb = View::new()
            .key("drv-thumb")
            .style(Style::new().width(8.0).height(20.0));
        let viewport = View::new()
            .key("drv-viewport")
            .style(
                Style::new()
                    .column()
                    .width(100.0)
                    .height(100.0)
                    .overflow(Overflow::Scroll),
            )
            .child(content);
        let root = View::new()
            .style(Style::new().width(100.0).height(100.0))
            .children([viewport, thumb]);
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(100.0, 100.0).expect("layout");
        register_scroll_container(
            ScrollContainer::new("drv-viewport", &vertical(&signal))
                .content_key("drv-content")
                .thumb(ThumbDrive {
                    holder_key: "drv-thumb".into(),
                    axis: ScrollAxis::Vertical,
                    travel: 80.0,
                }),
        );
        (tree, signal)
    }

    #[test]
    fn bounds_come_from_layout_and_notify_once() {
        let (tree, signal) = driven_tree();
        drive_bounds(&tree);
        let state = signal.get();
        assert_eq!(state.viewport_height(), 100.0);
        assert_eq!(state.content_height(), 500.0);

        // A second pass with nothing changed writes nothing: the signal's
        // version is untouched, so no dependent re-runs.
        let runs = std::rc::Rc::new(std::cell::Cell::new(0));
        let _effect = lumina::Effect::new({
            let signal = signal.clone();
            let runs = runs.clone();
            move || {
                let _ = signal.get();
                runs.set(runs.get() + 1);
            }
        });
        drive_bounds(&tree);
        assert_eq!(runs.get(), 1, "unchanged bounds must not notify");
    }

    #[test]
    fn offsets_translate_content_and_thumb() {
        let (mut tree, signal) = driven_tree();
        drive_bounds(&tree);
        let mut state = signal.get();
        state.scroll_to(200.0, false); // halfway through 400px of travel
        signal.set(state);

        drive_offsets(&mut tree);
        let content = tree.id_for_key("drv-content").expect("content");
        assert_eq!(tree.scroll_offset(content), Some((0.0, -200.0)));
        let thumb = tree.id_for_key("drv-thumb").expect("thumb");
        assert_eq!(tree.scroll_offset(thumb), Some((0.0, 40.0)));
    }

    /// Physics runs from the registry: an animated scroll_to on a registered
    /// container advances under `drive_physics`, and its scrollbar fades in
    /// as the bar becomes visible; a controller nobody registered is untouched.
    #[test]
    fn physics_and_fades_run_from_the_registry() {
        let (tree, signal) = driven_tree();
        drive_bounds(&tree);
        let registered = vertical(&signal);
        register_scroll_container(ScrollContainer::new("drv-viewport", &registered));
        let mut state = signal.get();
        state.scroll_to(300.0, true);
        signal.set(state);

        let stray = Signal::new(ScrollState::new());
        let mut stray_state = stray.get();
        stray_state.set_bounds(0.0, 0.0, 500.0, 100.0);
        stray_state.scroll_to(300.0, true);
        stray.set(stray_state);

        assert!(
            any_animating(),
            "a pending target is work for the next tick"
        );
        for _ in 0..60 {
            drive_physics(1.0 / 120.0);
        }
        assert!(
            signal.get().offset() > 100.0,
            "the registered scroller moved"
        );
        assert!(
            registered.scrollbar_signal().get().opacity > 0.0,
            "the fade ticked with the physics"
        );
        assert_eq!(
            stray.get().offset(),
            0.0,
            "an unregistered scroller is untouched"
        );
    }

    #[test]
    fn missing_keys_are_skipped() {
        let signal = Signal::new(ScrollState::new());
        register_scroll_container(
            ScrollContainer::new("absent-viewport", &vertical(&signal))
                .content_key("absent-content"),
        );
        let mut tree = ViewTree::new(View::new()).expect("tree");
        drive_offsets(&mut tree);
        drive_bounds(&tree);
        assert_eq!(signal.get().viewport_height(), 0.0);
    }

    /// The fade reaches the screen as a node transform, and — because setting
    /// one marks content changed for the frame, which bypasses *every*
    /// content-layer cache — a bar already at the right opacity must not be
    /// written at all. A resting scroll view has to stay cacheable.
    #[test]
    fn a_fade_writes_the_bar_but_only_when_it_moved() {
        use lumina::InteractionContext;

        let signal = Signal::new(ScrollState::new());
        let controller = vertical(&signal);
        let bar = View::new()
            .key("fade-bar")
            .style(Style::new().width(8.0).height(100.0));
        let root = View::new()
            .style(Style::new().width(100.0).height(100.0))
            .child(bar);
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(100.0, 100.0).expect("layout");
        register_scroll_container(ScrollContainer::new("fade-viewport", &controller).fade(
            BarFade {
                bar_key: "fade-bar".into(),
                axis: ScrollAxis::Vertical,
            },
        ));

        let ctx = InteractionContext::new();
        let bar_id = tree.id_for_key("fade-bar").expect("bar");

        // The build only ever puts a bar in the tree at full opacity, which is
        // how it already renders: nothing to write.
        let mut state = controller.scrollbar_signal().get();
        state.on_scroll_activity();
        controller.scrollbar_signal().set(state);
        drive_fades(&mut tree);
        assert!(
            tree.get_node_transform(bar_id).is_none(),
            "an opaque bar needs no transform"
        );
        assert!(
            !tree.should_bypass_content_caches(&ctx),
            "a resting fade must leave content caches alone"
        );

        // Mid-fade, the opacity lands on the bar.
        let mut state = controller.scrollbar_signal().get();
        state.opacity = 0.5;
        controller.scrollbar_signal().set(state);
        drive_fades(&mut tree);
        assert_eq!(
            tree.get_node_transform(bar_id).map(|t| t.opacity),
            Some(0.5)
        );
        assert!(
            tree.should_bypass_content_caches(&ctx),
            "a moving fade does change what is rendered"
        );
    }

    #[test]
    fn drive_overlays_measures_bounds_and_applies_offsets_in_overlay() {
        let signal = Signal::new(ScrollState::new());
        let controller = vertical(&signal);
        register_scroll_container(
            ScrollContainer::new("ov-viewport", &controller).content_key("ov-content"),
        );

        let overlay_root = View::new()
            .key("ov-viewport")
            .style(
                Style::new()
                    .width(200.0)
                    .height(100.0)
                    .overflow(Overflow::Scroll)
                    .column(),
            )
            .child(
                View::new()
                    .key("ov-content")
                    .style(Style::new().width(200.0).height(600.0).flex_shrink(0.0)),
            );
        let mut overlay_tree = ViewTree::new(overlay_root).expect("overlay tree");
        overlay_tree.compute_layout(200.0, 100.0).expect("layout");

        let mut root_tree = ViewTree::new(View::new()).expect("root tree");
        root_tree.compute_layout(400.0, 400.0).expect("layout");
        root_tree.set_overlay(lumina::OverlayLayer::new("test-modal", overlay_tree));

        drive_overlays(&mut root_tree);
        assert_eq!(signal.get().viewport_height(), 100.0);
        assert_eq!(signal.get().content_height(), 600.0);

        let mut state = signal.get();
        state.scroll_to(180.0, false);
        signal.set(state);

        drive_overlays(&mut root_tree);
        let layer = root_tree.overlay("test-modal").expect("modal overlay");
        let content_id = layer.tree.id_for_key("ov-content").expect("content");
        assert_eq!(layer.tree.scroll_offset(content_id), Some((0.0, -180.0)));
    }

    fn sticky_tree(prefix: &str, content_height: f32) -> ViewTree {
        let content = View::new().key(format!("{prefix}-content")).style(
            Style::new()
                .width(100.0)
                .height(content_height)
                .flex_shrink(0.0),
        );
        let viewport = View::new()
            .key(format!("{prefix}-viewport"))
            .style(
                Style::new()
                    .column()
                    .width(100.0)
                    .height(100.0)
                    .overflow(Overflow::Scroll),
            )
            .child(content);
        let mut tree = ViewTree::new(viewport).expect("tree");
        tree.compute_layout(100.0, 100.0).expect("layout");
        tree
    }

    #[test]
    fn stick_to_bottom_follows_growing_content_and_snaps_tree_offset() {
        let signal = Signal::new(ScrollState::new());
        let controller = vertical(&signal);
        register_scroll_container(
            ScrollContainer::new("stk-grow-viewport", &controller)
                .content_key("stk-grow-content")
                .stick_to_bottom(true),
        );

        // Short content stays at 0.
        let mut tree = sticky_tree("stk-grow", 60.0);
        drive_bounds_and_sync(&mut tree);
        assert_eq!(signal.get().offset(), 0.0);

        // Crossing overflow pins straight to the bottom and snaps the tree
        // offset on the same frame.
        let mut tree = sticky_tree("stk-grow", 350.0);
        drive_bounds_and_sync(&mut tree);
        assert_eq!(signal.get().offset(), 250.0);
        let content_id = tree.id_for_key("stk-grow-content").expect("content");
        assert_eq!(tree.scroll_offset(content_id), Some((0.0, -250.0)));

        // Further growth advances both signal and tree offset together.
        let mut tree = sticky_tree("stk-grow", 520.0);
        tree.set_scroll_offset_by_key("stk-grow-content", 0.0, -250.0);
        drive_bounds_and_sync(&mut tree);
        assert_eq!(signal.get().offset(), 420.0);
        let content_id = tree.id_for_key("stk-grow-content").expect("content");
        assert_eq!(tree.scroll_offset(content_id), Some((0.0, -420.0)));
    }

    #[test]
    fn stick_to_bottom_unpins_when_user_scrolls_up_and_repins_at_bottom() {
        let signal = Signal::new(ScrollState::new());
        let controller = vertical(&signal);
        register_scroll_container(
            ScrollContainer::new("stk-unpin-viewport", &controller)
                .content_key("stk-unpin-content")
                .stick_to_bottom(true),
        );

        let mut tree = sticky_tree("stk-unpin", 400.0);
        drive_bounds_and_sync(&mut tree);
        assert_eq!(signal.get().offset(), 300.0);

        // User scrolls up to inspect earlier lines.
        let mut state = signal.get();
        state.scroll_to(120.0, false);
        signal.set(state);

        // More content arrives: reading position must not move.
        let mut tree = sticky_tree("stk-unpin", 650.0);
        drive_bounds_and_sync(&mut tree);
        assert_eq!(signal.get().offset(), 120.0);

        // User scrolls back down to the bottom (650 - 100 = 550).
        let mut state = signal.get();
        state.scroll_to(550.0, false);
        signal.set(state);

        // Next growth automatically re-pins.
        let mut tree = sticky_tree("stk-unpin", 800.0);
        drive_bounds_and_sync(&mut tree);
        assert_eq!(signal.get().offset(), 700.0);
    }

    #[test]
    fn stick_to_bottom_respects_scrollbar_drag_upward_velocity_and_shrink() {
        let signal = Signal::new(ScrollState::new());
        let controller = vertical(&signal);
        register_scroll_container(
            ScrollContainer::new("stk-guard-viewport", &controller)
                .content_key("stk-guard-content")
                .stick_to_bottom(true),
        );

        let mut tree = sticky_tree("stk-guard", 400.0);
        drive_bounds_and_sync(&mut tree);
        assert_eq!(signal.get().offset(), 300.0);

        // Active scrollbar drag suppresses auto-pinning.
        controller.scrollbar_signal().update(|b| b.dragging = true);
        let mut tree = sticky_tree("stk-guard", 500.0);
        drive_bounds_and_sync(&mut tree);
        assert_eq!(signal.get().offset(), 300.0);
        controller.scrollbar_signal().update(|b| b.dragging = false);

        // Return to bottom (400), then flick upward with negative velocity:
        // even within the pixel tolerance, upward velocity must not be yanked.
        signal.update(|s| {
            s.scroll_to(399.5, false);
            s.set_velocity(-150.0);
        });
        let mut tree = sticky_tree("stk-guard", 600.0);
        drive_bounds_and_sync(&mut tree);
        assert!((signal.get().offset() - 399.5).abs() < 0.01);

        // Re-pin at bottom (500), then shrink content (e.g. ring-buffer wrap):
        // offset clamps cleanly to the smaller bottom without leaving a gap.
        signal.update(|s| s.scroll_to(500.0, false));
        let mut tree = sticky_tree("stk-guard", 450.0);
        drive_bounds_and_sync(&mut tree);
        assert_eq!(signal.get().offset(), 350.0);

        // Shrinking all the way below viewport resets offset to 0.
        let mut tree = sticky_tree("stk-guard", 50.0);
        drive_bounds_and_sync(&mut tree);
        assert_eq!(signal.get().offset(), 0.0);
    }

    #[test]
    fn sync_components_retains_mounted_and_evicts_unmounted_scroll_containers() {
        let kept_sig = Signal::new(ScrollState::new());
        let kept_ctrl = vertical(&kept_sig);
        let stale_sig = Signal::new(ScrollState::new());
        let stale_ctrl = vertical(&stale_sig);
        // Kick stale container into an active animation so we also verify
        // eviction stops it from keeping `any_animating()` alive.
        stale_sig.update(|s| s.set_velocity(240.0));

        register_scroll_container(
            ScrollContainer::new("gc-kept-viewport", &kept_ctrl).content_key("gc-kept-content"),
        );
        register_scroll_container(
            ScrollContainer::new("gc-stale-viewport", &stale_ctrl).content_key("gc-stale-content"),
        );

        assert!(scroll_container_signal("gc-kept-viewport").is_some());
        assert!(scroll_container_signal("gc-stale-viewport").is_some());

        // Mount only `gc-kept-viewport` in the tree; `gc-stale-viewport` is unmounted.
        let tree = sticky_tree("gc-kept", 300.0);
        crate::component::sync_components(&tree);

        assert!(
            scroll_container_signal("gc-kept-viewport").is_some(),
            "mounted scroll container must survive sync_components"
        );
        assert!(
            scroll_container_signal("gc-stale-viewport").is_none(),
            "unmounted scroll container must be evicted by sync_components"
        );

        // Unmounting everything (teardown) evicts the remaining entry.
        crate::component::sync_with_tree(|_| false);
        assert!(scroll_container_signal("gc-kept-viewport").is_none());
    }
}
