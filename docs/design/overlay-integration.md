# Overlay System Integration Design

## Problem

The current overlay API requires users to manually orchestrate everything:

```rust
// User must manage overlay context separately
overlays: OverlayContext,

// User must sync, layout, route events, update animations, render manually
self.overlays.sync_with_tree(&tree);
self.overlays.compute_layout(&tree, text_measurer);
if self.overlays.handle_pointer_event(event, kind) { return; }
self.overlays.update(dt);
// ... 50+ lines of boilerplate
```

This is React-level burden. SwiftUI and Flutter users just attach a modifier/widget and the framework handles everything.

## Goal: SwiftUI-like Ergonomics

```rust
// Once at startup
tree.set_overlay_resolver(Box::new(lumina_ui::OverlayResolver::new()));

// Event loop - nothing special for overlays
tree.set_root(build_ui());  // UI contains Modal, Tooltip declaratively
renderer.layout_view_tree(&mut tree, w, h);  // Discovers & layouts overlays
tree.handle_pointer_event(event, kind);  // Routes to overlays automatically
renderer.frame(clear, time).view_tree(&tree).present();  // Renders overlays
```

Zero overlay-specific code in the event loop. It just works.

## Design: Resolver Trait

### Lumina Provides

```rust
// In lumina

/// Trait for discovering and managing overlay content.
///
/// Implement this to enable automatic overlay handling in ViewTree.
/// The resolver is called during layout to discover overlay registrations
/// and create/destroy overlay layers.
pub trait OverlayResolver: Send + Sync {
    /// Called during layout to discover overlays from the tree.
    ///
    /// Implementations should:
    /// 1. Query user_data for overlay registrations
    /// 2. Return instructions for creating/updating/removing overlay layers
    fn resolve(&mut self, tree: &ViewTree, measurer: &mut dyn TextMeasurer) -> Vec<OverlayAction>;

    /// Called to build content for a specific overlay.
    fn build_content(&self, key: &str) -> Option<View>;

    /// Called when an overlay is dismissed (click-outside, escape, etc.)
    fn on_dismiss(&mut self, key: &str, reason: DismissReason);
}

/// Actions returned by resolver during layout.
pub enum OverlayAction {
    /// Create or update an overlay layer.
    Upsert {
        key: String,
        content: View,
        anchor: Rect,
        kind: OverlayKind,
        backdrop: Option<BackdropConfig>,
    },
    /// Remove an overlay layer.
    Remove { key: String },
}

pub enum OverlayKind {
    /// Centered modal with optional backdrop.
    Modal { dismiss_on_outside: bool, dismiss_on_escape: bool },
    /// Anchored to trigger, positioned relative to it.
    Anchored { placement: Alignment, offset: f32, flip: bool },
}

pub enum DismissReason {
    ClickedOutside,
    PressedEscape,
    Programmatic,
}
```

### Lumina ViewTree Changes

```rust
// In lumina::ViewTree

pub struct ViewTree {
    root: View,
    layout: LayoutTree,
    focus: FocusState,

    // NEW: Overlay infrastructure
    overlay_resolver: Option<Box<dyn OverlayResolver>>,
    overlay_layers: Vec<OverlayLayer>,
}

struct OverlayLayer {
    key: String,
    tree: ViewTree,  // Each overlay has its own tree
    kind: OverlayKind,
    backdrop: Option<BackdropConfig>,
    animation: AnimationState,
}

impl ViewTree {
    /// Sets the overlay resolver for automatic overlay management.
    pub fn set_overlay_resolver(&mut self, resolver: Box<dyn OverlayResolver>) {
        self.overlay_resolver = Some(resolver);
    }

    /// Layout now automatically discovers and manages overlays.
    pub fn compute_layout_with_text(
        &mut self,
        width: f32,
        height: f32,
        measurer: &mut dyn TextMeasurer,
    ) -> Result<(), LayoutError> {
        // 1. Layout main tree
        self.layout.compute(width, height, measurer)?;

        // 2. If resolver exists, discover and sync overlays
        if let Some(resolver) = &mut self.overlay_resolver {
            let actions = resolver.resolve(self, measurer);
            self.apply_overlay_actions(actions, measurer)?;
        }

        Ok(())
    }

    /// Event routing automatically checks overlays first.
    pub fn handle_pointer_event(
        &mut self,
        event: PointerEvent,
        kind: PointerEventKind,
    ) -> EventResult {
        // Check overlays first (front to back)
        for layer in self.overlay_layers.iter_mut().rev() {
            if layer.tree.handle_pointer_event(event, kind).is_consumed() {
                return EventResult::Consume;
            }

            // Click-outside dismissal
            if kind == PointerEventKind::Up {
                if let OverlayKind::Modal { dismiss_on_outside: true, .. } = layer.kind {
                    if !layer.tree.bounds().contains(event.x, event.y) {
                        if let Some(resolver) = &mut self.overlay_resolver {
                            resolver.on_dismiss(&layer.key, DismissReason::ClickedOutside);
                        }
                    }
                }
            }
        }

        // Block events if modal is open
        if self.has_blocking_modal() {
            return EventResult::Consume;
        }

        // Route to main tree
        self.dispatch_pointer_event(event, kind)
    }

    /// Key events check for Escape dismissal.
    pub fn handle_key_event(&mut self, event: KeyEvent) -> EventResult {
        if let KeyEvent::Down { key: Key::Escape, .. } = event {
            for layer in self.overlay_layers.iter().rev() {
                if let OverlayKind::Modal { dismiss_on_escape: true, .. } = layer.kind {
                    if let Some(resolver) = &mut self.overlay_resolver {
                        resolver.on_dismiss(&layer.key, DismissReason::PressedEscape);
                    }
                    return EventResult::Consume;
                }
            }
        }
        // ... route to focused element
    }
}
```

### Lumina Frame Changes

```rust
// In lumina::Frame

impl Frame<'_> {
    /// Renders ViewTree including overlay layers.
    pub fn view_tree(self, tree: &ViewTree) -> Self {
        let mut f = self.add_animated_view_tree_internal(tree);

        // Render overlay layers in order
        for layer in &tree.overlay_layers {
            // Backdrop
            if let Some(backdrop) = &layer.backdrop {
                f = f.backdrop_quad(backdrop, tree.viewport());
            }
            // Overlay content
            f = f.add_animated_view_tree_internal(&layer.tree);
        }

        f
    }
}
```

### lumina-ui Provides

```rust
// In lumina_ui::overlay

/// Overlay resolver implementation for lumina-ui components.
pub struct Resolver {
    /// Tracked overlay state (visibility, animation, etc.)
    state: HashMap<String, OverlayState>,
}

impl Resolver {
    pub fn new() -> Self {
        Self { state: HashMap::new() }
    }
}

impl lumina::OverlayResolver for Resolver {
    fn resolve(&mut self, tree: &ViewTree, measurer: &mut dyn TextMeasurer) -> Vec<OverlayAction> {
        let mut actions = Vec::new();
        let mut seen = HashSet::new();

        // Discover registrations from user_data
        for (view_id, key, registration, bounds) in tree.query_user_data::<OverlayRegistration>() {
            let Some(key) = key else { continue };
            seen.insert(key.to_string());

            match registration {
                OverlayRegistration::Modal(reg) => {
                    if reg.visible.get() {
                        let content = (reg.content)();
                        actions.push(OverlayAction::Upsert {
                            key: key.to_string(),
                            content,
                            anchor: bounds,
                            kind: OverlayKind::Modal {
                                dismiss_on_outside: reg.dismiss_on_outside,
                                dismiss_on_escape: reg.dismiss_on_escape,
                            },
                            backdrop: Some(reg.backdrop.into()),
                        });
                    }
                }
                OverlayRegistration::Tooltip(reg) => {
                    // Handle hover state, delay, etc.
                    if self.state.get(key).map(|s| s.should_show).unwrap_or(false) {
                        let content = match &reg.content {
                            TooltipContent::Text(s) => tooltip_view(s),
                            TooltipContent::Custom(f) => f(),
                        };
                        actions.push(OverlayAction::Upsert {
                            key: key.to_string(),
                            content,
                            anchor: bounds,
                            kind: OverlayKind::Anchored {
                                placement: reg.placement,
                                offset: reg.offset,
                                flip: reg.flip,
                            },
                            backdrop: None,
                        });
                    }
                }
                OverlayRegistration::Dropdown(reg) => {
                    if reg.visible.get() {
                        let content = (reg.content)();
                        actions.push(OverlayAction::Upsert {
                            key: key.to_string(),
                            content,
                            anchor: bounds,
                            kind: OverlayKind::Anchored {
                                placement: reg.placement,
                                offset: reg.offset,
                                flip: reg.flip,
                            },
                            backdrop: None,
                        });
                    }
                }
            }
        }

        // Remove stale overlays
        for key in self.state.keys() {
            if !seen.contains(key) {
                actions.push(OverlayAction::Remove { key: key.clone() });
            }
        }

        actions
    }

    fn build_content(&self, key: &str) -> Option<View> {
        // Content is provided in resolve() via OverlayAction::Upsert
        None
    }

    fn on_dismiss(&mut self, key: &str, reason: DismissReason) {
        // Find the registration and set its visibility signal to false
        if let Some(state) = self.state.get_mut(key) {
            if let Some(visible) = &state.visible_signal {
                visible.set(false);
            }
        }
    }
}
```

## User Code: Before vs After

### Before (current)

```rust
struct App {
    tree: Option<ViewTree>,
    overlays: OverlayContext,  // Extra state to manage
    engine: Engine,
}

impl App {
    fn rebuild_ui(&mut self) {
        let view = self.build_ui();
        let mut tree = ViewTree::new(view)?;
        renderer.layout_view_tree(&mut tree, w, h)?;

        // Manual overlay orchestration (THE PROBLEM)
        self.overlays.sync_with_tree(&tree);
        self.overlays.compute_layout(&tree, text_measurer)?;
        self.overlays.set_viewport(w, h);

        self.tree = Some(tree);
    }

    fn handle_pointer(&mut self, event: PointerEvent, kind: PointerEventKind) {
        // Manual event routing (THE PROBLEM)
        if self.overlays.handle_pointer_event(event, kind) {
            return;
        }
        if let Some(tree) = &mut self.tree {
            tree.handle_pointer_event(event, kind);
        }
    }

    fn render(&mut self, renderer: &mut Renderer) {
        // Manual animation + render (THE PROBLEM)
        self.overlays.update(dt);
        self.overlays.update_transforms();

        renderer.frame(clear, time)?
            .add_animated_view_tree(&self.tree)
            .quads(&self.overlays.backdrop_quads())
            .add_animated_view_tree(&overlay1)
            .add_animated_view_tree(&overlay2)
            .present()?;
    }
}
```

### After (with resolver)

```rust
struct App {
    tree: ViewTree,  // Just ViewTree, nothing else
    engine: Engine,
}

impl App {
    fn new() -> Self {
        let mut tree = ViewTree::new(View::new()).unwrap();

        // Once at startup - install the resolver
        tree.set_overlay_resolver(Box::new(lumina_ui::overlay::Resolver::new()));

        Self { tree, engine: Engine::new(240) }
    }

    fn rebuild_ui(&mut self, renderer: &mut Renderer) {
        self.tree.set_root(self.build_ui());
        renderer.layout_view_tree(&mut self.tree, w, h)?;
        // That's it. Overlays discovered and laid out automatically.
    }

    fn handle_pointer(&mut self, event: PointerEvent, kind: PointerEventKind) {
        self.tree.handle_pointer_event(event, kind);
        // That's it. Routed to overlays automatically.
    }

    fn render(&mut self, renderer: &mut Renderer) {
        self.tree.update(&mut self.engine);  // Ticks all animations
        renderer.frame(clear, time)?
            .view_tree(&self.tree)  // Renders overlays automatically
            .present()?;
    }
}
```

## What Changes

### In Lumina

1. **OverlayResolver trait** - defined in lumina, implemented by lumina-ui
2. **OverlayLayer storage** - `Vec<OverlayLayer>` in ViewTree
3. **set_overlay_resolver()** - one-time setup method
4. **Event routing** - `handle_pointer_event` / `handle_key_event` check overlays first
5. **Frame::view_tree()** - automatically renders overlay layers with backdrops
6. **ViewTree::update()** - ticks animations for main tree and all overlays

### In lumina-ui

1. **Resolver implementation** - discovers registrations, manages state
2. **Keep Modal/Tooltip/Dropdown** - component builders unchanged
3. **Delete OverlayContext/OverlayManager** - no longer needed

## What Gets Deleted

From lumina-ui:
- `OverlayContext` (~400 lines)
- `OverlayManager` (~300 lines)
- `context.rs`, `manager.rs`

From user code:
- All overlay-specific orchestration
- Manual event routing
- Manual backdrop/overlay rendering loops

## Migration

1. Add `tree.set_overlay_resolver(Box::new(lumina_ui::overlay::Resolver::new()))` once at startup
2. Delete all `OverlayContext` / `OverlayManager` code
3. Delete manual event routing
4. Delete manual render loop - just use `frame.view_tree(&tree)`
