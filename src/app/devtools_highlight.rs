//! Remote devtools highlight overlay and port resolution for the app runner.
//!
//! Renders a non-interactive box-model overlay (`__devtools_highlight`) for
//! nodes targeted by remote `Highlight` and `Select` commands (or F12 remote
//! picking when the full `inspector` panel feature is not enabled). The overlay
//! is cached by resolved window-space geometry so idle frames do not dirty
//! layout or compositor damage regions.

use lumina::layout::{OverlayLayer, Rect};
use lumina::{Color, Overflow, Position, Style, View, ViewId, ViewTree};
use lumina_devtools::InspectorCommand;

/// Default WebSocket port for the embedded devtools server.
#[cfg(not(target_arch = "wasm32"))]
pub(super) const DEFAULT_DEVTOOLS_PORT: u16 = 9229;

/// Environment variable overriding the devtools server port at launch time.
#[cfg(not(target_arch = "wasm32"))]
const DEVTOOLS_PORT_ENV: &str = "LUMINA_DEVTOOLS_PORT";

/// Overlay key for remote devtools highlights. Excluded from `WidgetSnapshot`
/// broadcasts by `lumina-devtools` so highlights never pollute the element tree.
pub(super) const DEVTOOLS_HIGHLIGHT_KEY: &str = "__devtools_highlight";

/// Overlay key owned by `InspectorPanel`'s in-app highlight, skipped when
/// resolving target node bounds across app overlays.
const INSPECTOR_HIGHLIGHT_KEY: &str = "__inspector_highlight";

/// Resolves the devtools server port: `LUMINA_DEVTOOLS_PORT` (when set to a
/// valid `u16`) takes precedence over [`AppBuilder::devtools_port`], falling
/// back to [`DEFAULT_DEVTOOLS_PORT`] (`9229`).
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn resolve_devtools_port(explicit: Option<u16>) -> u16 {
    let env_val = std::env::var(DEVTOOLS_PORT_ENV).ok();
    resolve_devtools_port_from(explicit, env_val.as_deref())
}

#[cfg(not(target_arch = "wasm32"))]
fn resolve_devtools_port_from(explicit: Option<u16>, env_val: Option<&str>) -> u16 {
    if let Some(raw) = env_val {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            match trimmed.parse::<u16>() {
                Ok(port) => return port,
                Err(_) => {
                    tracing::warn!(
                        env = DEVTOOLS_PORT_ENV,
                        value = trimmed,
                        "Ignoring invalid devtools port; falling back to configured/default port"
                    );
                }
            }
        }
    }
    explicit.unwrap_or(DEFAULT_DEVTOOLS_PORT)
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BoxGeometry {
    bounds: [f32; 4],
    padding: [f32; 4],
    margin: [f32; 4],
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct RenderedHighlight {
    selected: Option<BoxGeometry>,
    highlighted: Option<BoxGeometry>,
    viewport: (f32, f32),
}

/// Tracks remote devtools highlight/selection targets and maintains the
/// `__devtools_highlight` overlay on the app's `ViewTree`.
pub(super) struct DevToolsHighlightState {
    highlighted: Option<u64>,
    selected: Option<u64>,
    last_rendered: Option<RenderedHighlight>,
    #[cfg(not(feature = "inspector"))]
    picking: bool,
    #[cfg(not(feature = "inspector"))]
    cursor_pos: (f32, f32),
}

impl DevToolsHighlightState {
    pub(super) fn new() -> Self {
        Self {
            highlighted: None,
            selected: None,
            last_rendered: None,
            #[cfg(not(feature = "inspector"))]
            picking: false,
            #[cfg(not(feature = "inspector"))]
            cursor_pos: (0.0, 0.0),
        }
    }

    /// Applies one inbound inspector command.
    ///
    /// Returns `Some(new_selection)` when the command explicitly changed the
    /// remote selection (`Select` → `Some(Some(id))`, `ClearSelection` →
    /// `Some(None)`), so callers can keep `InspectorPanel` in sync without
    /// echoing the change back over the socket.
    pub(super) fn apply_command(&mut self, cmd: &InspectorCommand) -> Option<Option<u64>> {
        match cmd {
            InspectorCommand::Highlight { id } => {
                self.highlighted = Some(*id);
                None
            }
            InspectorCommand::Select { id } => {
                self.selected = Some(*id);
                self.highlighted = None;
                Some(Some(*id))
            }
            InspectorCommand::ClearSelection => {
                self.selected = None;
                self.highlighted = None;
                Some(None)
            }
            _ => None,
        }
    }

    /// Synchronizes local `InspectorPanel` selection changes into the remote
    /// highlight state so stale remote highlights do not linger after a local
    /// pick or tree click.
    #[cfg(feature = "inspector")]
    pub(super) fn set_local_selection(&mut self, id: Option<u64>) {
        if self.has_active_target() {
            self.selected = id;
            self.highlighted = None;
        }
    }

    /// Whether any remote highlight or selection target is currently active.
    pub(super) fn has_active_target(&self) -> bool {
        self.highlighted.is_some() || self.selected.is_some() || self.last_rendered.is_some()
    }

    /// Returns the currently selected remote node ID, if any.
    pub(super) fn selected(&self) -> Option<u64> {
        self.selected
    }

    /// Clears all highlight/selection state and removes the overlay if present.
    pub(super) fn clear_all(&mut self, tree: &mut ViewTree) {
        self.highlighted = None;
        self.selected = None;
        #[cfg(not(feature = "inspector"))]
        {
            self.picking = false;
        }
        if self.last_rendered.take().is_some() {
            tree.remove_overlay(DEVTOOLS_HIGHLIGHT_KEY);
        }
    }

    /// Updates the `__devtools_highlight` overlay to match the current targets.
    ///
    /// Call after layout and before `layout_pending_overlays` so resolved
    /// rendered bounds reflect this frame's layout, scroll offsets, and
    /// overlay transforms.
    pub(super) fn sync_overlay(&mut self, tree: &mut ViewTree, viewport: (f32, f32)) {
        let sel_geo = self
            .selected
            .and_then(|id| find_node_geometry(tree, ViewId(id)));
        let hov_geo = self
            .highlighted
            .filter(|id| Some(*id) != self.selected)
            .and_then(|id| find_node_geometry(tree, ViewId(id)));

        if sel_geo.is_none() && hov_geo.is_none() {
            if self.last_rendered.take().is_some() {
                tree.remove_overlay(DEVTOOLS_HIGHLIGHT_KEY);
            }
            return;
        }

        let next = RenderedHighlight {
            selected: sel_geo,
            highlighted: hov_geo,
            viewport,
        };
        if self.last_rendered.as_ref() == Some(&next) {
            return;
        }

        let mut children = Vec::new();
        if let Some(geo) = sel_geo {
            push_box_model_views(&mut children, geo, true);
        }
        if let Some(geo) = hov_geo {
            push_box_model_views(&mut children, geo, false);
        }

        let highlight_view = View::new()
            .key(DEVTOOLS_HIGHLIGHT_KEY)
            .style(
                Style::new()
                    .width(viewport.0)
                    .height(viewport.1)
                    .overflow(Overflow::Hidden)
                    .pointer_events(false),
            )
            .children(children);

        if let Some(overlay_tree) = tree.overlay_mut(DEVTOOLS_HIGHLIGHT_KEY) {
            let _ = overlay_tree.set_root(highlight_view);
        } else if let Ok(overlay_tree) = ViewTree::new(highlight_view) {
            // Sits just below InspectorPanel's highlight (999) and panel (1000).
            tree.set_overlay(OverlayLayer::new(DEVTOOLS_HIGHLIGHT_KEY, overlay_tree).z_index(998));
        }

        self.last_rendered = Some(next);
    }

    /// Toggles one-shot F12 element picking when `inspector` is not enabled.
    #[cfg(not(feature = "inspector"))]
    pub(super) fn toggle_picking(&mut self) {
        self.picking = !self.picking;
        if !self.picking {
            self.highlighted = None;
        }
    }

    /// Whether lightweight F12 remote picking is currently active.
    #[cfg(not(feature = "inspector"))]
    pub(super) fn is_picking(&self) -> bool {
        self.picking
    }

    /// Updates cursor position and hover highlight during lightweight F12 picking.
    #[cfg(not(feature = "inspector"))]
    pub(super) fn set_cursor_position(&mut self, x: f32, y: f32, tree: &ViewTree) {
        self.cursor_pos = (x, y);
        if self.picking {
            self.highlighted = hit_test_window(tree, x, y).map(|id| id.0);
        }
    }

    /// Picks the element under the cursor, exits one-shot picking, and returns
    /// the picked `ViewId` (if any) for broadcasting `SelectionChanged`.
    #[cfg(not(feature = "inspector"))]
    pub(super) fn pick_at_cursor(&mut self, tree: &ViewTree) -> Option<u64> {
        if !self.picking {
            return None;
        }
        let picked = hit_test_window(tree, self.cursor_pos.0, self.cursor_pos.1).map(|id| id.0);
        self.picking = false;
        self.highlighted = None;
        self.selected = picked;
        picked
    }
}

fn is_internal_highlight_key(key: &str) -> bool {
    matches!(key, DEVTOOLS_HIGHLIGHT_KEY | INSPECTOR_HIGHLIGHT_KEY)
}

/// Maps tree-local bounds through `tree`'s render transform into window
/// logical coordinates, matching `ViewTree::snapshot`.
fn tree_transform_to_window(tree: &ViewTree, bounds: Rect) -> Rect {
    let Some(transform) = tree.transform() else {
        return bounds;
    };
    let root = tree.cached_bounds().unwrap_or(bounds);
    let (x, y) = transform.apply_scale(bounds.x, bounds.y, &root);
    Rect::new(
        x,
        y,
        bounds.width * transform.scale,
        bounds.height * transform.scale,
    )
}

fn geometry_in_tree(tree: &ViewTree, view_id: ViewId) -> Option<BoxGeometry> {
    let rect = tree.get_rendered_bounds(view_id)?;
    let window_rect = tree_transform_to_window(tree, rect);
    let padding = tree.get_computed_padding(view_id).unwrap_or([0.0; 4]);
    let margin = tree.get_computed_margin(view_id).unwrap_or([0.0; 4]);
    Some(BoxGeometry {
        bounds: [
            window_rect.x,
            window_rect.y,
            window_rect.width,
            window_rect.height,
        ],
        padding,
        margin,
    })
}

/// Resolves window-space geometry for `view_id` across the main tree and all
/// non-highlight app overlays (modals, menus, drawers).
fn find_node_geometry(tree: &ViewTree, view_id: ViewId) -> Option<BoxGeometry> {
    if let Some(geo) = geometry_in_tree(tree, view_id) {
        return Some(geo);
    }
    for layer in tree.overlays() {
        if is_internal_highlight_key(&layer.key) {
            continue;
        }
        if let Some(geo) = geometry_in_tree(&layer.tree, view_id) {
            return Some(geo);
        }
    }
    None
}

/// Hit-tests window logical coordinates `(x, y)` against app overlays first
/// (excluding internal highlight overlays), then the main tree.
///
/// `ViewTree::node_at` already applies each tree's `RenderTransform` inverse,
/// so window coordinates are passed directly.
#[cfg(any(test, not(feature = "inspector")))]
fn hit_test_window(tree: &ViewTree, x: f32, y: f32) -> Option<ViewId> {
    let overlays: Vec<_> = tree
        .overlays()
        .filter(|layer| !is_internal_highlight_key(&layer.key))
        .collect();
    for layer in overlays.into_iter().rev() {
        if let Some(id) = layer.tree.node_at(x, y) {
            return Some(id);
        }
    }
    tree.node_at(x, y)
}

fn push_box_model_views(children: &mut Vec<View>, geo: BoxGeometry, is_selection: bool) {
    let [bx, by, bw, bh] = geo.bounds;
    let [pt, pr, pb, pl] = geo.padding;
    let [mt, mr, mb, ml] = geo.margin;

    if mt > 0.0 || mr > 0.0 || mb > 0.0 || ml > 0.0 {
        children.push(
            View::new().style(
                Style::new()
                    .position(Position::Absolute)
                    .left(bx - ml)
                    .top(by - mt)
                    .width(bw + ml + mr)
                    .height(bh + mt + mb)
                    .background(Color::srgba(0.96, 0.65, 0.25, 0.15))
                    .pointer_events(false),
            ),
        );
    }

    if pt > 0.0 || pr > 0.0 || pb > 0.0 || pl > 0.0 {
        children.push(
            View::new().style(
                Style::new()
                    .position(Position::Absolute)
                    .left(bx)
                    .top(by)
                    .width(bw)
                    .height(bh)
                    .background(Color::srgba(0.39, 0.78, 0.47, 0.15))
                    .pointer_events(false),
            ),
        );
    }

    let (fill, border_color) = if is_selection {
        (
            Color::srgba(0.93, 0.2, 0.93, 0.08),
            Color::srgba(0.93, 0.2, 0.93, 0.85),
        )
    } else {
        (
            Color::srgba(0.31, 0.55, 1.0, 0.08),
            Color::srgba(0.31, 0.55, 1.0, 0.75),
        )
    };

    let content_x = bx + pl;
    let content_y = by + pt;
    let content_w = (bw - pl - pr).max(0.0);
    let content_h = (bh - pt - pb).max(0.0);

    children.push(
        View::new().style(
            Style::new()
                .position(Position::Absolute)
                .left(content_x)
                .top(content_y)
                .width(content_w)
                .height(content_h)
                .background(fill)
                .border_top(2.0, border_color)
                .border_right(2.0, border_color)
                .border_bottom(2.0, border_color)
                .border_left(2.0, border_color)
                .pointer_events(false),
        ),
    );
}

/// Applies live-editing inspector commands (`RequestNodeStyle`, `SetProperty`,
/// `ClearProperty`, `ClearAllProperties`) against `tree` and pushes refreshed
/// `NodeStyle` / `NodeStyleNotFound` responses back over `dt`.
pub(super) fn handle_live_edit_command(
    cmd: &InspectorCommand,
    tree: &mut ViewTree,
    dt: &super::DevToolsHandle,
    selected_id: Option<u64>,
) {
    match cmd {
        InspectorCommand::RequestNodeStyle { id } => {
            dt.send_node_style(tree, *id);
        }
        InspectorCommand::SetProperty { id, property } => {
            tree.set_live_property(ViewId(*id), property.clone());
            dt.send_node_style(tree, *id);
        }
        InspectorCommand::ClearProperty { id, field } => {
            tree.clear_live_property(ViewId(*id), *field);
            dt.send_node_style(tree, *id);
        }
        InspectorCommand::ClearAllProperties => {
            tree.clear_all_live_properties();
            if let Some(sel) = selected_id {
                dt.send_node_style(tree, sel);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumina::RenderTransform;
    use lumina::api::design::Space;

    fn sample_tree() -> (ViewTree, ViewId) {
        let child = View::new().label("Target").style(
            Style::new()
                .width(100.0)
                .height(40.0)
                .padding(Space::Px(6.0))
                .margin(4.0),
        );
        let child_id = child.id();
        let root = View::new()
            .style(
                Style::new()
                    .width(400.0)
                    .height(300.0)
                    .padding(Space::Px(10.0)),
            )
            .child(child);
        let mut tree = ViewTree::new(root).expect("tree");
        tree.compute_layout(400.0, 300.0).expect("layout");
        (tree, child_id)
    }

    #[test]
    fn resolve_port_precedence_and_fallback() {
        assert_eq!(
            resolve_devtools_port_from(None, None),
            DEFAULT_DEVTOOLS_PORT
        );
        assert_eq!(resolve_devtools_port_from(Some(9300), None), 9300);
        assert_eq!(resolve_devtools_port_from(Some(9300), Some("9230")), 9230);
        assert_eq!(resolve_devtools_port_from(None, Some(" 0 ")), 0);
        assert_eq!(
            resolve_devtools_port_from(Some(9300), Some("not-a-port")),
            9300
        );
        assert_eq!(
            resolve_devtools_port_from(None, Some("")),
            DEFAULT_DEVTOOLS_PORT
        );
    }

    #[test]
    fn highlight_select_and_clear_manage_overlay() {
        let (mut tree, child_id) = sample_tree();
        let mut state = DevToolsHighlightState::new();

        assert_eq!(
            state.apply_command(&InspectorCommand::Highlight { id: child_id.0 }),
            None
        );
        state.sync_overlay(&mut tree, (400.0, 300.0));
        assert!(tree.overlay_mut(DEVTOOLS_HIGHLIGHT_KEY).is_some());
        let first_snapshot = state.last_rendered;
        assert!(first_snapshot.is_some());

        // Calling sync_overlay again with unchanged geometry keeps cache intact.
        state.sync_overlay(&mut tree, (400.0, 300.0));
        assert_eq!(state.last_rendered, first_snapshot);

        // Select replaces hover and reports the new selection for syncing.
        assert_eq!(
            state.apply_command(&InspectorCommand::Select { id: child_id.0 }),
            Some(Some(child_id.0))
        );
        state.sync_overlay(&mut tree, (400.0, 300.0));
        assert!(state.last_rendered.and_then(|r| r.selected).is_some());
        assert!(state.last_rendered.and_then(|r| r.highlighted).is_none());

        // ClearSelection removes the overlay cleanly.
        assert_eq!(
            state.apply_command(&InspectorCommand::ClearSelection),
            Some(None)
        );
        state.sync_overlay(&mut tree, (400.0, 300.0));
        assert!(tree.overlay_mut(DEVTOOLS_HIGHLIGHT_KEY).is_none());
        assert!(!state.has_active_target());
    }

    #[test]
    fn highlight_resolves_node_inside_transformed_app_overlay() {
        let (mut tree, _child_id) = sample_tree();

        let modal_btn = View::new()
            .label("Modal OK")
            .style(Style::new().width(80.0).height(32.0));
        let modal_btn_id = modal_btn.id();
        let mut modal_tree = ViewTree::new(
            View::new()
                .style(Style::new().width(160.0).height(100.0))
                .child(modal_btn),
        )
        .expect("modal tree");
        modal_tree.compute_layout(160.0, 100.0).expect("layout");
        modal_tree.set_transform(RenderTransform::with_offset(120.0, 80.0));
        tree.set_overlay(OverlayLayer::new("confirm-modal", modal_tree).z_index(100));

        let geo = find_node_geometry(&tree, modal_btn_id).expect("modal button geometry");
        assert_eq!(geo.bounds, [120.0, 80.0, 80.0, 32.0]);

        // Window-space hit-test should prefer the modal button over the main tree.
        let hit = hit_test_window(&tree, 140.0, 95.0);
        assert_eq!(hit, Some(modal_btn_id));
    }

    #[test]
    fn clear_all_removes_overlay_on_disconnect() {
        let (mut tree, child_id) = sample_tree();
        let mut state = DevToolsHighlightState::new();
        state.apply_command(&InspectorCommand::Select { id: child_id.0 });
        state.sync_overlay(&mut tree, (400.0, 300.0));
        assert!(tree.overlay_mut(DEVTOOLS_HIGHLIGHT_KEY).is_some());

        state.clear_all(&mut tree);
        assert!(tree.overlay_mut(DEVTOOLS_HIGHLIGHT_KEY).is_none());
        assert!(!state.has_active_target());
    }

    #[cfg(feature = "inspector")]
    #[test]
    fn local_selection_updates_active_remote_highlight_without_spawning_one() {
        let (mut tree, child_id) = sample_tree();
        let mut state = DevToolsHighlightState::new();

        // Without an active remote target, local selection stays a no-op.
        state.set_local_selection(Some(child_id.0));
        state.sync_overlay(&mut tree, (400.0, 300.0));
        assert!(tree.overlay_mut(DEVTOOLS_HIGHLIGHT_KEY).is_none());

        // With an active remote highlight/selection, local selection replaces it.
        state.apply_command(&InspectorCommand::Highlight { id: child_id.0 });
        state.sync_overlay(&mut tree, (400.0, 300.0));
        state.set_local_selection(Some(child_id.0));
        state.sync_overlay(&mut tree, (400.0, 300.0));
        assert!(state.last_rendered.and_then(|r| r.selected).is_some());
        assert!(state.last_rendered.and_then(|r| r.highlighted).is_none());
    }

    #[cfg(not(feature = "inspector"))]
    #[test]
    fn lightweight_picking_hovers_picks_and_exits_one_shot() {
        let (tree, child_id) = sample_tree();
        let mut state = DevToolsHighlightState::new();
        assert!(!state.is_picking());

        state.toggle_picking();
        assert!(state.is_picking());

        // Child sits at (14, 14, 100, 40) inside root padding (10) + margin (4).
        state.set_cursor_position(30.0, 30.0, &tree);
        assert_eq!(state.highlighted, Some(child_id.0));

        let picked = state.pick_at_cursor(&tree);
        assert_eq!(picked, Some(child_id.0));
        assert!(!state.is_picking());
        assert_eq!(state.selected, Some(child_id.0));
        assert_eq!(state.highlighted, None);
    }

    #[test]
    fn handle_live_edit_command_applies_clears_and_resets_tree() {
        let (mut tree, child_id) = sample_tree();
        let dt = lumina_devtools::DevToolsServer::new(0);

        handle_live_edit_command(
            &InspectorCommand::SetProperty {
                id: child_id.0,
                property: lumina_devtools::LiveProperty::Width(lumina::Dimension::Px(180.0)),
            },
            &mut tree,
            &dt,
            Some(child_id.0),
        );
        assert_eq!(tree.live_override_count(), 1);
        tree.compute_layout(400.0, 300.0).unwrap();
        assert!((tree.get_bounds(child_id).unwrap().width - 180.0).abs() < 0.5);

        handle_live_edit_command(
            &InspectorCommand::ClearProperty {
                id: child_id.0,
                field: lumina_devtools::LivePropertyField::Width,
            },
            &mut tree,
            &dt,
            Some(child_id.0),
        );
        assert_eq!(tree.live_override_count(), 0);
        tree.compute_layout(400.0, 300.0).unwrap();
        assert!((tree.get_bounds(child_id).unwrap().width - 100.0).abs() < 0.5);

        handle_live_edit_command(
            &InspectorCommand::SetProperty {
                id: child_id.0,
                property: lumina_devtools::LiveProperty::Opacity(0.5),
            },
            &mut tree,
            &dt,
            Some(child_id.0),
        );
        assert_eq!(tree.live_override_count(), 1);
        handle_live_edit_command(
            &InspectorCommand::ClearAllProperties,
            &mut tree,
            &dt,
            Some(child_id.0),
        );
        assert_eq!(tree.live_override_count(), 0);
    }
}
