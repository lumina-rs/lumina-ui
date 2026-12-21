//! Semantic queries, accessibility inspection, and occlusion-aware hit-testing
//! for [`TestHarness`](super::TestHarness).

use std::fmt;

use lumina::layout::{PositionedText, Rect, ViewTree};
use lumina::{InteractionContext, OverlayLayer, Role, Style, View, ViewId};

use super::{TestError, TestHarness};

/// Selector describing how to locate one or more views in a [`TestHarness`].
///
/// Construct with the shorthand helpers [`by_label`], [`by_role`],
/// [`by_role_and_label`], [`by_key`], [`by_text`], or [`by_id`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum QueryTarget {
    /// Matches a view by its exact [`ViewId`].
    ById(ViewId),
    /// Matches a view by its declared `.key(...)`.
    ByKey(String),
    /// Matches any view whose accessibility [`Role`] equals the target.
    ByRole(Role),
    /// Matches any view whose accessibility label equals the target.
    ByLabel(String),
    /// Matches any view with both the given accessibility [`Role`] and label.
    ByRoleAndLabel(Role, String),
    /// Matches any view whose text content equals the target, or whose
    /// accessibility label matches when no separate text node holds it.
    ByText(String),
}

impl fmt::Display for QueryTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ById(id) => write!(f, "id({id:?})"),
            Self::ByKey(key) => write!(f, "key({key:?})"),
            Self::ByRole(role) => write!(f, "role({role:?})"),
            Self::ByLabel(label) => write!(f, "label({label:?})"),
            Self::ByRoleAndLabel(role, label) => write!(f, "role({role:?}) + label({label:?})"),
            Self::ByText(text) => write!(f, "text({text:?})"),
        }
    }
}

/// Selects a view by its [`ViewId`].
pub fn by_id(id: ViewId) -> QueryTarget {
    QueryTarget::ById(id)
}

/// Selects a view by its `.key(...)`.
pub fn by_key(key: impl Into<String>) -> QueryTarget {
    QueryTarget::ByKey(key.into())
}

/// Selects a view by its accessibility [`Role`].
pub fn by_role(role: Role) -> QueryTarget {
    QueryTarget::ByRole(role)
}

/// Selects a view by its accessibility label.
pub fn by_label(label: impl Into<String>) -> QueryTarget {
    QueryTarget::ByLabel(label.into())
}

/// Selects a view by both accessibility [`Role`] and label.
pub fn by_role_and_label(role: Role, label: impl Into<String>) -> QueryTarget {
    QueryTarget::ByRoleAndLabel(role, label.into())
}

/// Selects a view by its exact text content (or matching accessibility label).
pub fn by_text(text: impl Into<String>) -> QueryTarget {
    QueryTarget::ByText(text.into())
}

/// Snapshot of a laid-out view across the main tree or an active overlay.
///
/// [`bounds`](Self::bounds) are expressed in logical window coordinates,
/// incorporating overlay [`RenderTransform`](lumina::layout::RenderTransform)s
/// and per-view paint transforms so [`center`](Self::center) lines up directly
/// with pointer dispatch.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct NodeSnapshot {
    /// View identifier within its owning tree.
    pub id: ViewId,
    /// Declared or auto-assigned view key, if any.
    pub key: Option<String>,
    /// Overlay layer key when this node lives inside an active overlay, or
    /// `None` for the main view tree.
    pub layer: Option<String>,
    /// Semantic accessibility role.
    pub role: Role,
    /// Explicit accessibility label, if declared.
    pub label: Option<String>,
    /// Direct text content on this view, if any.
    pub text: Option<String>,
    /// Published accessibility value (masked for password fields), if any.
    pub value: Option<String>,
    /// Numeric accessibility value (sliders, progress bars, spin buttons), if any.
    pub numeric_value: Option<f64>,
    /// Painted bounding box in logical window coordinates.
    pub bounds: Rect,
    /// Whether this node currently holds keyboard focus.
    pub focused: bool,
    /// Whether the pointer is currently hovering this node.
    pub hovered: bool,
    /// Whether the node is marked disabled.
    pub disabled: bool,
    /// Checked state for checkboxes/radios/switches, if applicable.
    pub checked: Option<bool>,
    /// Expanded state for disclosures/dropdowns/trees, if applicable.
    pub expanded: Option<bool>,
    /// Selected state for tabs/options/list items, if applicable.
    pub selected: Option<bool>,
}

impl NodeSnapshot {
    /// Returns the center `(x, y)` of [`bounds`](Self::bounds) in logical
    /// window coordinates.
    pub fn center(&self) -> (f32, f32) {
        (
            self.bounds.x + self.bounds.width * 0.5,
            self.bounds.y + self.bounds.height * 0.5,
        )
    }

    pub(crate) fn summary(&self) -> String {
        let layer = self.layer.as_deref().unwrap_or("main");
        let label = self
            .label
            .as_deref()
            .or(self.text.as_deref())
            .unwrap_or("<unnamed>");
        format!(
            "{:?}({label:?}, key={:?}, layer={layer}, bounds=[{:.1},{:.1} {:.1}x{:.1}])",
            self.role,
            self.key,
            self.bounds.x,
            self.bounds.y,
            self.bounds.width,
            self.bounds.height
        )
    }
}

/// Computes the window-space painted bounds of `view_id` inside `tree`,
/// folding in any tree-level [`RenderTransform`](lumina::layout::RenderTransform).
pub(crate) fn window_bounds(tree: &ViewTree, view_id: ViewId) -> Rect {
    let local = tree
        .get_rendered_bounds(view_id)
        .or_else(|| tree.get_bounds(view_id))
        .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
    let Some(rt) = tree.transform() else {
        return local;
    };
    let pivot_bounds = tree
        .get_bounds(tree.root().id())
        .unwrap_or(Rect::new(0.0, 0.0, 100.0, 100.0));
    let (x0, y0) = rt.apply_scale(local.x, local.y, &pivot_bounds);
    let (x1, y1) = rt.apply_scale(local.x + local.width, local.y + local.height, &pivot_bounds);
    Rect::new(x0.min(x1), y0.min(y1), (x1 - x0).abs(), (y1 - y0).abs())
}

fn build_snapshot(
    tree: &ViewTree,
    view: &View,
    layer: Option<&str>,
    state: &InteractionContext,
) -> NodeSnapshot {
    let id = view.id();
    let key = view.get_key().map(str::to_owned);
    let focused = key.as_deref().is_some_and(|k| state.is_focused(k));
    let hovered = key.as_deref().is_some_and(|k| state.is_hovered(k));
    let a11y = view.a11y();
    NodeSnapshot {
        id,
        key,
        layer: layer.map(str::to_owned),
        role: a11y.role,
        label: a11y.label.clone(),
        text: view.text_content().map(|tc| tc.text.clone()),
        value: a11y.published_value().as_deref().map(str::to_owned),
        numeric_value: a11y.numeric_value,
        bounds: window_bounds(tree, id),
        focused,
        hovered,
        disabled: a11y.disabled,
        checked: a11y.checked,
        expanded: a11y.expanded,
        selected: a11y.selected,
    }
}

fn matches_target(snapshot: &NodeSnapshot, target: &QueryTarget) -> bool {
    match target {
        QueryTarget::ById(id) => snapshot.id == *id,
        QueryTarget::ByKey(key) => snapshot.key.as_deref() == Some(key.as_str()),
        QueryTarget::ByRole(role) => snapshot.role == *role,
        QueryTarget::ByLabel(label) => snapshot.label.as_deref() == Some(label.as_str()),
        QueryTarget::ByRoleAndLabel(role, label) => {
            snapshot.role == *role && snapshot.label.as_deref() == Some(label.as_str())
        }
        QueryTarget::ByText(text) => {
            snapshot.text.as_deref() == Some(text.as_str())
                || (snapshot.text.is_none() && snapshot.label.as_deref() == Some(text.as_str()))
        }
    }
}

fn collect_matching_in_tree(
    tree: &ViewTree,
    view: &View,
    layer: Option<&str>,
    state: &InteractionContext,
    target: &QueryTarget,
    out: &mut Vec<NodeSnapshot>,
) {
    let snap = build_snapshot(tree, view, layer, state);
    if matches_target(&snap, target) {
        out.push(snap);
    }
    for child in view.child_views() {
        collect_matching_in_tree(tree, child, layer, state, target, out);
    }
}

fn collect_all_in_tree(
    tree: &ViewTree,
    view: &View,
    layer: Option<&str>,
    state: &InteractionContext,
    out: &mut Vec<NodeSnapshot>,
) {
    out.push(build_snapshot(tree, view, layer, state));
    for child in view.child_views() {
        collect_all_in_tree(tree, child, layer, state, out);
    }
}

fn is_descendant(tree: &ViewTree, mut candidate: ViewId, ancestor: ViewId) -> bool {
    loop {
        if candidate == ancestor {
            return true;
        }
        match tree.find_parent(candidate) {
            Some(parent) => candidate = parent,
            None => return false,
        }
    }
}

fn layer_takes_point(layer: &OverlayLayer, x: f32, y: f32) -> bool {
    if layer.hit_test_content {
        return layer.tree.node_at(x, y).is_some();
    }
    let root_bounds = window_bounds(&layer.tree, layer.tree.root().id());
    x >= root_bounds.x
        && x <= root_bounds.x + root_bounds.width
        && y >= root_bounds.y
        && y <= root_bounds.y + root_bounds.height
}

/// Verifies that clicking `snapshot.center()` actually reaches `snapshot`
/// through the engine's real overlay and hit-test routing rather than being
/// occluded by a modal backdrop, higher overlay, or sibling view.
pub(crate) fn check_hittable(
    tree: &ViewTree,
    snapshot: &NodeSnapshot,
    target: &QueryTarget,
) -> Result<(f32, f32), TestError> {
    let point = snapshot.center();
    if !point.0.is_finite()
        || !point.1.is_finite()
        || snapshot.bounds.width <= 0.0
        || snapshot.bounds.height <= 0.0
    {
        return Err(TestError::NotHittable {
            target: target.to_string(),
            point,
            reason: format!(
                "view has non-positive or non-finite bounds ({}x{})",
                snapshot.bounds.width, snapshot.bounds.height
            ),
        });
    }

    let overlays: Vec<&OverlayLayer> = tree.overlays().collect();
    let target_overlay_index = snapshot
        .layer
        .as_deref()
        .and_then(|key| overlays.iter().position(|o| o.key == key));

    if snapshot.layer.is_some() && target_overlay_index.is_none() {
        return Err(TestError::NotHittable {
            target: target.to_string(),
            point,
            reason: format!(
                "overlay {:?} is no longer mounted",
                snapshot.layer.as_deref().unwrap_or("")
            ),
        });
    }

    // Check every overlay drawn in front of the target layer.
    let first_front = target_overlay_index.map_or(0, |idx| idx + 1);
    for front in overlays.iter().skip(first_front).rev() {
        if layer_takes_point(front, point.0, point.1) {
            return Err(TestError::NotHittable {
                target: target.to_string(),
                point,
                reason: format!("occluded by overlay {:?}", front.key),
            });
        }
        if front.blocks_pointer {
            return Err(TestError::NotHittable {
                target: target.to_string(),
                point,
                reason: format!("blocked by modal/blocking overlay {:?}", front.key),
            });
        }
    }

    let owner_tree = match target_overlay_index {
        Some(idx) => match overlays.get(idx) {
            Some(layer) => &layer.tree,
            None => {
                return Err(TestError::NotHittable {
                    target: target.to_string(),
                    point,
                    reason: "overlay index out of bounds".to_owned(),
                });
            }
        },
        None => tree,
    };

    match owner_tree.node_at(point.0, point.1) {
        Some(hit) if is_descendant(owner_tree, hit, snapshot.id) => Ok(point),
        Some(other) => {
            let other_desc = owner_tree
                .view_at(other)
                .and_then(|v| {
                    v.get_key()
                        .map(|k| format!("key({k:?})"))
                        .or_else(|| v.a11y().label.as_ref().map(|l| format!("label({l:?})")))
                })
                .unwrap_or_else(|| format!("{other:?}"));
            Err(TestError::NotHittable {
                target: target.to_string(),
                point,
                reason: format!("occluded by {other_desc} at point"),
            })
        }
        None => Err(TestError::NotHittable {
            target: target.to_string(),
            point,
            reason: "hit-test returned no view (clipped or pointer_events(false))".to_owned(),
        }),
    }
}

impl TestHarness {
    /// Finds every laid-out view matching `target`, searching active overlays
    /// front-to-back before the main view tree.
    pub fn find_all(&self, target: &QueryTarget) -> Vec<NodeSnapshot> {
        let Some(tree) = self.view_tree.as_ref() else {
            return Vec::new();
        };
        let state = self.interaction_state();
        let mut out = Vec::new();
        let overlays: Vec<&OverlayLayer> = tree.overlays().collect();
        for layer in overlays.into_iter().rev() {
            collect_matching_in_tree(
                &layer.tree,
                layer.tree.root(),
                Some(&layer.key),
                state,
                target,
                &mut out,
            );
        }
        collect_matching_in_tree(tree, tree.root(), None, state, target, &mut out);
        out
    }

    /// Finds the unique laid-out view matching `target`.
    ///
    /// Returns [`TestError::NotFound`] if nothing matches or
    /// [`TestError::Ambiguous`] if multiple views match.
    pub fn find(&self, target: &QueryTarget) -> Result<NodeSnapshot, TestError> {
        let mut matches = self.find_all(target);
        match matches.len() {
            0 => Err(TestError::NotFound {
                target: target.to_string(),
            }),
            1 => matches.pop().ok_or_else(|| TestError::NotFound {
                target: target.to_string(),
            }),
            count => Err(TestError::Ambiguous {
                target: target.to_string(),
                count,
                matches: matches.iter().map(NodeSnapshot::summary).collect(),
            }),
        }
    }

    /// Returns snapshots of all laid-out views across active overlays (front
    /// to back) and the main view tree.
    pub fn all_nodes(&self) -> Vec<NodeSnapshot> {
        let Some(tree) = self.view_tree.as_ref() else {
            return Vec::new();
        };
        let state = self.interaction_state();
        let mut out = Vec::new();
        let overlays: Vec<&OverlayLayer> = tree.overlays().collect();
        for layer in overlays.into_iter().rev() {
            collect_all_in_tree(
                &layer.tree,
                layer.tree.root(),
                Some(&layer.key),
                state,
                &mut out,
            );
        }
        collect_all_in_tree(tree, tree.root(), None, state, &mut out);
        out
    }

    /// Returns the currently keyboard-focused view snapshot, if any.
    pub fn focused(&self) -> Option<NodeSnapshot> {
        let tree = self.view_tree.as_ref()?;
        let focused_key = self.interaction_state().focused()?;
        let state = self.interaction_state();
        let overlays: Vec<&OverlayLayer> = tree.overlays().collect();
        for layer in overlays.into_iter().rev() {
            if let Some(id) = layer.tree.find_view_by_key(focused_key)
                && let Some(view) = layer.tree.view_at(id)
            {
                return Some(build_snapshot(&layer.tree, view, Some(&layer.key), state));
            }
        }
        let id = tree.find_view_by_key(focused_key)?;
        let view = tree.view_at(id)?;
        Some(build_snapshot(tree, view, None, state))
    }

    /// Returns the laid-out window bounds of `id` in the main tree or any
    /// active overlay.
    pub fn bounds(&self, id: ViewId) -> Option<Rect> {
        let tree = self.view_tree.as_ref()?;
        if tree.view_at(id).is_some() {
            return Some(window_bounds(tree, id));
        }
        for layer in tree.overlays() {
            if layer.tree.view_at(id).is_some() {
                return Some(window_bounds(&layer.tree, id));
            }
        }
        None
    }

    /// Returns the declared [`Style`] of `id` in the main tree or any active
    /// overlay.
    pub fn style(&self, id: ViewId) -> Option<&Style> {
        let tree = self.view_tree.as_ref()?;
        if let Some(style) = tree.get_style(id) {
            return Some(style);
        }
        for layer in tree.overlays() {
            if let Some(style) = layer.tree.get_style(id) {
                return Some(style);
            }
        }
        None
    }

    /// Returns the effective [`Style`] of `id` after current interaction
    /// overrides (`selected`, `hover`, `focused`, `pressed`, `disabled`,
    /// `value`) are applied.
    pub fn effective_style(&self, id: ViewId) -> Option<Style> {
        let tree = self.view_tree.as_ref()?;
        let state = self.interaction_state();
        let (owner_tree, view) = match tree.view_at(id) {
            Some(view) => (tree, view),
            None => tree
                .overlays()
                .find_map(|layer| layer.tree.view_at(id).map(|v| (&layer.tree, v)))?,
        };
        let mut resolved = owner_tree.get_style(id)?.clone();
        if let Some(interactive) = view.interactive_styles()
            && let Some(key) = view.get_key()
            && let Some(anim) = state.get_animation(key)
        {
            for (over, t) in [
                (interactive.value.as_ref(), anim.value.position()),
                (interactive.selected(), anim.selected().position()),
                (interactive.hover(), anim.hover().position()),
                (interactive.focused(), anim.focused().position()),
                (interactive.pressed(), anim.pressed().position()),
                (interactive.disabled(), anim.disabled().position()),
            ] {
                if let Some(over) = over
                    && t > 0.0
                {
                    resolved = resolved.apply_override(over, t);
                }
            }
        }
        Some(resolved)
    }

    /// Returns every positioned text run in the main view tree, with
    /// interaction overrides resolved.
    pub fn text_runs(&self) -> Vec<PositionedText> {
        let Some(tree) = self.view_tree.as_ref() else {
            return Vec::new();
        };
        tree.generate_positioned_text(Some(self.interaction_state()))
    }

    /// Returns the total quad count generated by the main tree and active
    /// overlays.
    pub fn quad_count(&self) -> usize {
        let Some(tree) = self.view_tree.as_ref() else {
            return 0;
        };
        let mut total = tree.generate_quads().len();
        for layer in tree.overlays() {
            total += layer.tree.generate_quads().len();
        }
        total
    }
}
