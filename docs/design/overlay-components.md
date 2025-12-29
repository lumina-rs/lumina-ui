# Design: High-Level Overlay Components

## Overview

This document designs a high-level API for overlays (modals, tooltips, dropdowns) that wraps the existing `OverlayManager` infrastructure. The goal is to provide a container-based, Signal-bound API familiar to web developers while keeping the low-level API available for power users.

## Problem Statement

Currently, using overlays requires significant boilerplate:

```rust
// Current approach - too much manual wiring
let mut overlays = OverlayManager::new(w, h);

// Show modal
let id = overlays.modal(content, ModalOptions::default())?;

// In event loop - manual dispatch
overlays.handle_pointer_event(event, kind);
overlays.handle_key_event(event);

// In render loop - manual animation updates
overlays.tick(dt);
for tree in overlays.trees_mut() {
    engine.tick_view_tree_animations(tree);
}
overlays.update_transforms();

// Manual rendering integration
frame.add_animated_view_tree(tree);
frame.quads(&overlays.generate_backdrop_quads());
for overlay_tree in overlays.trees() {
    frame = frame.add_animated_view_tree(overlay_tree);
}
```

This is too complex for a UI library. Users shouldn't need to understand the overlay stack, coordinate transforms, or animation tick requirements.

## Design Goals

1. **Container-based** - Overlays wrap their triggers, making relationships explicit
2. **Signal-based visibility** - Modal shows/hides based on `Signal<bool>` binding
3. **Zero manual wiring** - Events, animations, rendering handled automatically
4. **Familiar API** - Similar to React (Radix UI, MUI) and HTML patterns
5. **Type-safe** - No runtime type checking, no silent failures
6. **Low-level escape hatch** - Power users can still access OverlayManager

## Competitive Analysis

### Desktop Frameworks

| Framework | Pattern | Strengths | Weaknesses |
|-----------|---------|-----------|------------|
| SwiftUI | `.sheet(isPresented: $bool)` | Declarative, binding-based | Requires view modifier type system |
| Flutter | `showDialog(context, builder)` | Simple imperative | Not reactive |
| iced | `Modal::new(visible, underlay, overlay)` | Type-safe container | Verbose |
| egui | `Modal::new(ctx, id).show()` | Simple | Immediate-mode specific |

### Web Frameworks (Primary Inspiration)

| Framework | Pattern | Example |
|-----------|---------|---------|
| HTML `<dialog>` | Container | `<dialog><content /></dialog>` |
| React (Radix UI) | Container + slots | `<Dialog.Root><Dialog.Trigger>...<Dialog.Content>...</Dialog.Root>` |
| React (MUI) | Container | `<Modal open={show}><Box>...</Box></Modal>` |
| React (Headless UI) | Container | `<Dialog open={show}><Dialog.Panel>...</Dialog.Panel></Dialog>` |
| Vue (Vuetify) | Container + slots | `<v-dialog v-model="show"><template #activator>...</template>...</v-dialog>` |
| CSS Popover API | Container + attribute | `<div popover>` + `<button popovertarget="id">` |
| Bootstrap | Container | `<div class="modal"><div class="modal-dialog">...</div></div>` |

**Chosen approach**: Container widget pattern (web-style), adapted for Rust's ownership with Signal bindings.

The web universally uses containers. This pattern is familiar to the majority of developers and makes the trigger-content relationship explicit in the code structure.

## Proposed API

### Modal Component

```rust
use lumina::Signal;
use lumina_ui::{Modal, ModalBackdrop, DismissReason};

let show = Signal::new(false);

// Modal wraps its trigger - relationship is explicit
let ui = Modal::new(&show)
    .trigger(
        button("Delete Item")
            .variant(Danger)
            .build()
    )
    .content(|| {
        vstack([
            label("Are you sure?"),
            hstack([
                button("Cancel").on_click(/* ... */).build(),
                button("Delete").variant(Danger).on_click(/* ... */).build(),
            ]).build(),
        ]).build()
    })
    .build();
```

### Modal Builder API

```rust
pub struct Modal {
    visible: Signal<bool>,
    trigger: Option<View>,              // Optional - headless if not provided
    content: Option<Box<dyn Fn() -> View>>,
    backdrop: ModalBackdrop,
    dismiss_on_outside: bool,
    dismiss_on_escape: bool,
    trap_focus: bool,
    on_dismiss: Option<Box<dyn Fn(DismissReason)>>,
}

impl Modal {
    /// Creates a modal bound to a visibility signal.
    pub fn new(visible: &Signal<bool>) -> Self;

    /// The trigger view (e.g., button that opens the modal).
    /// Click events automatically toggle visibility.
    ///
    /// If not provided, the modal is "headless" - it renders as a zero-sized
    /// invisible container and is controlled entirely via the visibility Signal.
    /// Use headless modals when the trigger lives elsewhere in the UI.
    pub fn trigger(self, view: View) -> Self;

    /// Content shown in the overlay when visible.
    pub fn content<F: Fn() -> View + 'static>(self, f: F) -> Self;

    /// Backdrop style (default: scrim).
    pub fn backdrop(self, backdrop: ModalBackdrop) -> Self;

    /// Dismiss when clicking outside (default: true).
    pub fn dismiss_on_outside(self, dismiss: bool) -> Self;

    /// Dismiss on Escape key (default: true).
    pub fn dismiss_on_escape(self, dismiss: bool) -> Self;

    /// Trap focus within modal (default: true).
    pub fn trap_focus(self, trap: bool) -> Self;

    /// Callback when dismissed.
    pub fn on_dismiss<F: Fn(DismissReason) + 'static>(self, f: F) -> Self;

    /// Build the modal container.
    ///
    /// Panics if `.content()` was not called.
    /// If `.trigger()` was not called, returns a zero-sized invisible container.
    pub fn build(self) -> View;
}

pub enum ModalBackdrop {
    /// Semi-transparent dark scrim.
    Scrim { opacity: f32 },
    /// Blurred background.
    Blur { radius: f32, tint: Option<Color> },
    /// No backdrop.
    None,
}

pub enum DismissReason {
    ClickedOutside,
    PressedEscape,
    Programmatic,
}
```

### Tooltip Component

```rust
use lumina_ui::{Tooltip, Placement};
use std::time::Duration;

// Simple text tooltip
let ui = Tooltip::new("Keyboard shortcut: ⌘D")
    .trigger(button("Delete").build())
    .build();

// Configured tooltip
let ui = Tooltip::new("This action cannot be undone")
    .trigger(button("Delete").variant(Danger).build())
    .placement(Placement::Bottom)
    .delay(Duration::from_millis(300))
    .build();

// Rich content tooltip
let ui = Tooltip::custom(|| {
        vstack([
            label("Pro Tip"),
            label("Hold Shift to delete without confirmation")
                .text_color(palette::TEXT_SECONDARY),
        ]).build()
    })
    .trigger(button("Delete").build())
    .build();
```

### Tooltip Builder API

```rust
pub struct Tooltip {
    trigger: Option<View>,
    content: TooltipContent,
    placement: Placement,
    delay: Duration,
    offset: f32,
    flip: bool,
}

enum TooltipContent {
    Text(String),
    Custom(Box<dyn Fn() -> View>),
}

impl Tooltip {
    /// Text tooltip.
    pub fn new(text: impl Into<String>) -> Self;

    /// Custom content tooltip.
    pub fn custom<F: Fn() -> View + 'static>(content: F) -> Self;

    /// The trigger view (hover target).
    pub fn trigger(self, view: View) -> Self;

    /// Preferred placement (default: Top).
    pub fn placement(self, placement: Placement) -> Self;

    /// Delay before showing (default: 500ms).
    pub fn delay(self, delay: Duration) -> Self;

    /// Offset from trigger edge (default: 4.0).
    pub fn offset(self, offset: f32) -> Self;

    /// Flip if clipped by viewport (default: true).
    pub fn flip(self, flip: bool) -> Self;

    /// Build the tooltip container.
    ///
    /// Panics if `.trigger()` was not called.
    pub fn build(self) -> View;
}

pub enum Placement {
    Top,
    TopStart,
    TopEnd,
    Bottom,
    BottomStart,
    BottomEnd,
    Left,
    LeftStart,
    LeftEnd,
    Right,
    RightStart,
    RightEnd,
}
```

### Dropdown Component

```rust
use lumina::Signal;
use lumina_ui::{Dropdown, Placement};

let show_menu = Signal::new(false);

let ui = Dropdown::new(&show_menu)
    .trigger(
        button("Options")
            .trailing_icon(Icon::ChevronDown)
            .build()
    )
    .content(|| {
        vstack([
            menu_item("Edit", Icon::Pencil),
            menu_item("Duplicate", Icon::Copy),
            divider(),
            menu_item("Delete", Icon::Trash).variant(Danger),
        ]).build()
    })
    .placement(Placement::BottomStart)
    .build();
```

### Dropdown Builder API

```rust
pub struct Dropdown {
    visible: Signal<bool>,
    trigger: Option<View>,
    content: Option<Box<dyn Fn() -> View>>,
    placement: Placement,
    offset: f32,
    flip: bool,
    dismiss_on_outside: bool,
    dismiss_on_select: bool,
}

impl Dropdown {
    /// Creates a dropdown bound to a visibility signal.
    pub fn new(visible: &Signal<bool>) -> Self;

    /// The trigger view (e.g., button that opens the dropdown).
    pub fn trigger(self, view: View) -> Self;

    /// Content shown in the overlay when visible.
    pub fn content<F: Fn() -> View + 'static>(self, f: F) -> Self;

    /// Preferred placement (default: BottomStart).
    pub fn placement(self, placement: Placement) -> Self;

    /// Offset from trigger edge (default: 4.0).
    pub fn offset(self, offset: f32) -> Self;

    /// Flip if clipped by viewport (default: true).
    pub fn flip(self, flip: bool) -> Self;

    /// Dismiss when clicking outside (default: true).
    pub fn dismiss_on_outside(self, dismiss: bool) -> Self;

    /// Close when a child fires a click event (default: true).
    pub fn dismiss_on_select(self, dismiss: bool) -> Self;

    /// Build the dropdown container.
    ///
    /// Panics if `.trigger()` or `.content()` were not called.
    pub fn build(self) -> View;
}
```

## Architecture

### Lumina Features Used

**Stable Keys** - View identity across rebuilds:
```rust
View::new()
    .key("settings-modal")  // Stable identity
    .child(...)

tree.view_by_key("settings-modal")  // -> Option<(ViewId, Rect)>
```

**User Data** - Typed metadata attached to Views:
```rust
View::new()
    .user_data(OverlayRegistration::Modal(...))

// Query all views with overlay registrations
for (view_id, reg, bounds) in tree.query_user_data::<OverlayRegistration>() {
    // ...
}
```

### Declarative Discovery Pattern

Overlay components use a **declarative** pattern inspired by React/SwiftUI:
- `build()` returns a View with registration data attached via `user_data`
- `sync_with_tree()` discovers registrations by querying the tree
- No manual registration - view presence in tree = registered
- Automatic cleanup when views leave the tree

```
┌─────────────────────────────────────────┐
│ View Tree                               │
│ ┌─────────────────────────────────────┐ │
│ │ Trigger (button)                    │ │
│ │ .key("settings-modal")              │ │
│ │ .user_data(OverlayRegistration {    │ │  ← Registration travels
│ │     visible, content, options       │ │     WITH the View
│ │ })                                  │ │
│ └─────────────────────────────────────┘ │
└─────────────────────────────────────────┘
              │
              │ sync_with_tree() discovers
              ▼
┌─────────────────────────────────────────┐
│ OverlayContext                          │
│                                         │
│ for (id, reg, bounds) in                │
│     tree.query_user_data::<Overlay...>()│
│ {                                       │
│     // Create/update/destroy overlays   │
│ }                                       │
└─────────────────────────────────────────┘
              │
              │ when visible.get() == true
              ▼
┌─────────────────────────────────────────┐
│ Overlay Layer                           │
│ ┌─────────────────────────────────────┐ │
│ │ Modal Content                       │ │
│ │ (positioned relative to trigger)    │ │
│ └─────────────────────────────────────┘ │
└─────────────────────────────────────────┘
```

**Why this pattern:**
- Composes naturally - helper functions just return Views
- Dynamic content "just works" - no special handling for lists
- Matches React/SwiftUI/iced patterns developers expect
- No manual registration/cleanup

### OverlayContext

Manages overlay lifecycle by discovering registrations from the view tree.

```rust
/// Shared overlay state for an application.
pub struct OverlayContext {
    manager: OverlayManager,

    // Active overlays keyed by stable key
    active_modals: HashMap<String, ActiveModal>,
    active_tooltips: HashMap<String, ActiveTooltip>,
    active_dropdowns: HashMap<String, ActiveDropdown>,

    // Tooltip hover state (delay tracking)
    tooltip_states: HashMap<String, TooltipState>,
}

struct ActiveModal {
    overlay_id: OverlayId,
}

struct TooltipState {
    hover_start: Option<Instant>,
    overlay_id: Option<OverlayId>,
}

impl OverlayContext {
    pub fn new(viewport_width: f32, viewport_height: f32) -> Self;

    /// Updates viewport (call on window resize).
    pub fn set_viewport(&mut self, width: f32, height: f32);

    /// Synchronizes overlay state with the view tree.
    /// - Discovers registrations via tree.query_user_data::<OverlayRegistration>()
    /// - Creates/destroys overlays based on Signal values and hover state
    /// - Automatically cleans up overlays for views no longer in tree
    pub fn sync_with_tree(&mut self, tree: &ViewTree);

    /// Processes animations and updates. Call once per frame.
    pub fn update(&mut self, dt: f32);

    /// Handles pointer events, dispatching to overlays first.
    /// Returns true if consumed by an overlay.
    pub fn handle_pointer_event(&mut self, event: PointerEvent, kind: PointerEventKind) -> bool;

    /// Handles key events.
    pub fn handle_key_event(&mut self, event: KeyEvent) -> bool;

    /// Returns iterator over overlay trees for rendering.
    pub fn trees(&self) -> impl Iterator<Item = &ViewTree>;

    /// Returns backdrop quads for rendering.
    pub fn backdrop_quads(&self) -> Vec<Quad>;

    /// Low-level access to the underlying OverlayManager.
    pub fn manager(&self) -> &OverlayManager;
    pub fn manager_mut(&mut self) -> &mut OverlayManager;
}
```

### Registration Types (lumina-ui)

```rust
/// Overlay registration data attached to Views via user_data.
pub enum OverlayRegistration {
    Modal(ModalRegistration),
    Tooltip(TooltipRegistration),
    Dropdown(DropdownRegistration),
}

pub struct ModalRegistration {
    pub visible: Signal<bool>,
    pub content: Box<dyn Fn() -> View + Send + Sync>,
    pub backdrop: ModalBackdrop,
    pub dismiss_on_outside: bool,
    pub dismiss_on_escape: bool,
    pub trap_focus: bool,
    pub on_dismiss: Option<Box<dyn Fn(DismissReason) + Send + Sync>>,
}

pub struct TooltipRegistration {
    pub content: TooltipContent,
    pub placement: Placement,
    pub delay: Duration,
    pub offset: f32,
    pub flip: bool,
}

pub struct DropdownRegistration {
    pub visible: Signal<bool>,
    pub content: Box<dyn Fn() -> View + Send + Sync>,
    pub placement: Placement,
    pub offset: f32,
    pub flip: bool,
    pub dismiss_on_outside: bool,
    pub dismiss_on_select: bool,
}
```

### View Integration

`build()` returns a View with registration attached via `user_data`. No manual registration needed.

```rust
impl Modal {
    pub fn build(self) -> View {
        let key = self.key.unwrap_or_else(generate_unique_key);
        let content = self.content.expect("Modal requires .content()");

        let trigger = self.trigger
            .unwrap_or_else(|| View::new().display(Display::None));

        // Attach registration to the trigger view
        trigger
            .key(&key)
            .user_data(OverlayRegistration::Modal(ModalRegistration {
                visible: self.visible.clone(),
                content,
                backdrop: self.backdrop,
                dismiss_on_outside: self.dismiss_on_outside,
                dismiss_on_escape: self.dismiss_on_escape,
                trap_focus: self.trap_focus,
                on_dismiss: self.on_dismiss,
            }))
            .on_click({
                let visible = self.visible.clone();
                move |_| {
                    visible.set(true);
                    EventResult::Consume
                }
            })
    }
}
```

**Usage is clean and composable:**

```rust
// Static overlay
let ui = vstack([
    Modal::new(&show_settings)
        .trigger(button("Settings").build())
        .content(|| settings_panel())
        .build(),  // Just returns View - no registration step!
]).build();

// Dynamic overlays in lists - works identically
fn item_row(&self, item: &Item) -> View {
    hstack([
        Tooltip::new(&item.description)
            .trigger(label(&item.name))
            .build(),  // Composes naturally

        Dropdown::new(&item.menu_open)
            .trigger(button("...").build())
            .content(|| item_menu(item))
            .build(),
    ]).build()
}
```

**Why this works:**
- `build()` returns a single View - no tuples, no context threading
- Registration data travels with the View via `user_data`
- `sync_with_tree()` discovers all registrations by querying the tree
- Cleanup is automatic when views leave the tree

### Sync Logic

```rust
impl OverlayContext {
    pub fn sync_with_tree(&mut self, tree: &ViewTree) {
        // Collect current keys from tree
        let mut current_keys = HashSet::new();

        // Discover and sync all overlay registrations from the tree
        for (view_id, registration, bounds) in tree.query_user_data::<OverlayRegistration>() {
            let key = tree.key_for_id(view_id)
                .expect("Overlay views must have stable keys");
            current_keys.insert(key.clone());

            match registration {
                OverlayRegistration::Modal(reg) => {
                    self.sync_modal(&key, reg, bounds);
                }
                OverlayRegistration::Tooltip(reg) => {
                    self.sync_tooltip(&key, reg, bounds, tree.hovered() == Some(view_id));
                }
                OverlayRegistration::Dropdown(reg) => {
                    self.sync_dropdown(&key, reg, bounds);
                }
            }
        }

        // Clean up overlays for views no longer in tree
        self.cleanup_stale(&current_keys);
    }

    fn sync_modal(&mut self, key: &str, reg: &ModalRegistration, bounds: Rect) {
        let is_visible = reg.visible.get();
        let is_active = self.active_modals.contains_key(key);

        match (is_active, is_visible) {
            // Should be visible but isn't showing - create overlay
            (false, true) => {
                let content = (reg.content)();
                let options = ModalOptions {
                    backdrop: reg.backdrop.clone(),
                    dismiss_on_outside: reg.dismiss_on_outside,
                    dismiss_on_escape: reg.dismiss_on_escape,
                    trap_focus: reg.trap_focus,
                };
                if let Ok(overlay_id) = self.manager.modal(content, options) {
                    self.active_modals.insert(key.to_string(), ActiveModal { overlay_id });
                }
            }
            // Should be hidden but is showing - close overlay
            (true, false) => {
                if let Some(active) = self.active_modals.remove(key) {
                    self.manager.close(active.overlay_id, DismissReason::Programmatic);
                }
            }
            // Active and should be - check if user dismissed
            (true, true) => {
                if let Some(active) = self.active_modals.get(key) {
                    if !self.manager.exists(active.overlay_id) {
                        // User dismissed via escape/click-outside - sync signal back
                        reg.visible.set(false);
                        if let Some(on_dismiss) = &reg.on_dismiss {
                            on_dismiss(self.manager.last_dismiss_reason());
                        }
                        self.active_modals.remove(key);
                    }
                }
            }
            (false, false) => {} // Inactive and should be
        }
    }

    fn sync_tooltip(&mut self, key: &str, reg: &TooltipRegistration, bounds: Rect, is_hovered: bool) {
        let state = self.tooltip_states.entry(key.to_string()).or_default();

        match (is_hovered, state.hover_start, state.overlay_id) {
            // Started hovering - begin delay timer
            (true, None, None) => {
                state.hover_start = Some(Instant::now());
            }
            // Still hovering - check if delay elapsed
            (true, Some(start), None) if start.elapsed() >= reg.delay => {
                let content = match &reg.content {
                    TooltipContent::Text(s) => tooltip_text_view(s),
                    TooltipContent::Custom(f) => f(),
                };
                if let Ok(id) = self.manager.tooltip_anchored(content, bounds, reg.placement, reg.offset) {
                    state.overlay_id = Some(id);
                }
            }
            // Stopped hovering - hide tooltip
            (false, _, Some(id)) => {
                self.manager.close(id, DismissReason::MouseLeave);
                state.overlay_id = None;
                state.hover_start = None;
            }
            (false, _, None) => {
                state.hover_start = None;
            }
            _ => {}
        }
    }

    fn sync_dropdown(&mut self, key: &str, reg: &DropdownRegistration, bounds: Rect) {
        // Similar to modal but anchored to trigger bounds
        let is_visible = reg.visible.get();
        let is_active = self.active_dropdowns.contains_key(key);

        match (is_active, is_visible) {
            (false, true) => {
                let content = (reg.content)();
                if let Ok(overlay_id) = self.manager.dropdown_anchored(content, bounds, reg.placement, reg.offset) {
                    self.active_dropdowns.insert(key.to_string(), ActiveDropdown { overlay_id });
                }
            }
            (true, false) => {
                if let Some(active) = self.active_dropdowns.remove(key) {
                    self.manager.close(active.overlay_id, DismissReason::Programmatic);
                }
            }
            (true, true) => {
                // Check for user dismiss, similar to modal
            }
            (false, false) => {}
        }
    }

    fn cleanup_stale(&mut self, current_keys: &HashSet<String>) {
        // Close modals for views no longer in tree
        let stale_modals: Vec<_> = self.active_modals.keys()
            .filter(|k| !current_keys.contains(*k))
            .cloned()
            .collect();
        for key in stale_modals {
            if let Some(active) = self.active_modals.remove(&key) {
                self.manager.close(active.overlay_id, DismissReason::Programmatic);
            }
        }

        // Same for tooltips and dropdowns
        self.tooltip_states.retain(|k, state| {
            if current_keys.contains(k) {
                true
            } else {
                if let Some(id) = state.overlay_id {
                    self.manager.close(id, DismissReason::Programmatic);
                }
                false
            }
        });

        // ... dropdowns similar
    }
}
```

## Complete Example

```rust
use lumina::{Engine, Renderer, Signal, ViewTree};
use lumina_ui::{button, vstack, hstack, label, Modal, Dropdown, Tooltip, OverlayContext};
use lumina_ui::frosted_palette as palette;

struct App {
    engine: Engine,
    renderer: Renderer,
    view_tree: Option<ViewTree>,
    overlays: OverlayContext,

    // App state
    show_settings: Signal<bool>,
    show_delete_confirm: Signal<bool>,
    selected_item: Signal<Option<ItemId>>,
    items: Signal<Vec<Item>>,
}

impl App {
    fn new(renderer: Renderer, width: f32, height: f32) -> Self {
        Self {
            engine: Engine::new(),
            renderer,
            view_tree: None,
            overlays: OverlayContext::new(width, height),
            show_settings: Signal::new(false),
            show_delete_confirm: Signal::new(false),
            selected_item: Signal::new(None),
            items: Signal::new(vec![]),
        }
        // No registration step needed!
    }

    fn build_ui(&self) -> View {
        vstack([
            // Settings button with modal - just build it inline
            Modal::new(&self.show_settings)
                .trigger(button("Settings").build())
                .content(|| self.settings_panel())
                .backdrop(ModalBackdrop::Blur { radius: 20.0, tint: None })
                .build(),

            // Item list with per-item overlays
            self.item_list(),

            // Delete confirmation - headless modal (opened via Signal from menu items)
            Modal::new(&self.show_delete_confirm)
                .content(|| self.delete_confirmation())
                .on_dismiss({
                    let selected = self.selected_item.clone();
                    move |_| selected.set(None)
                })
                .build(),
        ]).build()
    }

    fn item_list(&self) -> View {
        vstack(
            self.items.get().iter().map(|item| self.item_row(item)).collect()
        ).build()
    }

    fn item_row(&self, item: &Item) -> View {
        // Dynamic overlays work identically - no special handling
        hstack([
            // Tooltip on status icon
            Tooltip::new(&item.status_description)
                .trigger(status_icon(item.status))
                .placement(Placement::Left)
                .build(),

            label(&item.name),

            // Actions dropdown
            Dropdown::new(&item.menu_open)
                .trigger(
                    button("")
                        .variant(Ghost)
                        .icon(Icon::MoreHorizontal)
                        .build()
                )
                .content(|| {
                    vstack([
                        menu_item("Edit", Icon::Pencil),
                        menu_item("Duplicate", Icon::Copy),
                        divider(),
                        menu_item("Delete", Icon::Trash)
                            .variant(Danger)
                            .on_click({
                                let show = self.show_delete_confirm.clone();
                                let selected = self.selected_item.clone();
                                let id = item.id;
                                move |_| {
                                    selected.set(Some(id));
                                    show.set(true);
                                    EventResult::Consume
                                }
                            }),
                    ]).build()
                })
                .placement(Placement::BottomEnd)
                .build(),
        ]).build()
    }

    fn delete_confirmation(&self) -> View {
        vstack([
            label("Delete this item?"),
            label("This action cannot be undone.")
                .text_color(palette::TEXT_SECONDARY),
            hstack([
                button("Cancel")
                    .on_click({
                        let show = self.show_delete_confirm.clone();
                        move |_| {
                            show.set(false);
                            EventResult::Consume
                        }
                    })
                    .build(),
                button("Delete")
                    .variant(Danger)
                    .on_click({
                        let show = self.show_delete_confirm.clone();
                        let selected = self.selected_item.clone();
                        move |_| {
                            if let Some(id) = selected.get() {
                                // Perform deletion...
                            }
                            show.set(false);
                            EventResult::Consume
                        }
                    })
                    .build(),
            ]).build(),
        ]).build()
    }
}

// Event loop integration
impl ApplicationHandler for App {
    fn window_event(&mut self, event: WindowEvent) {
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y) = self.renderer.to_logical(position.x, position.y);
                let event = PointerEvent { x, y, .. };

                // Overlays get first crack at events
                if !self.overlays.handle_pointer_event(event, Move) {
                    if let Some(tree) = &mut self.view_tree {
                        tree.handle_pointer_event(event, Move);
                    }
                }
            }

            WindowEvent::RedrawRequested => {
                let tree = self.view_tree.get_or_insert_with(|| {
                    ViewTree::new(self.build_ui()).unwrap()
                });

                // Sync overlay state with view tree
                self.overlays.sync_with_tree(tree);

                // Update timing and animations
                self.engine.update_timing();
                while self.engine.consume_tick() {
                    self.engine.tick_view_tree_animations(tree);
                    self.overlays.update(self.engine.tick_dt());
                }

                // Render
                self.renderer.frame(clear, time)
                    .add_animated_view_tree(tree)
                    .quads(&self.overlays.backdrop_quads())
                    .add_overlay_trees(&self.overlays)
                    .present();
            }
            // ...
        }
    }
}
```

## Comparison with Web Patterns

| Aspect | Radix UI (React) | Our Design |
|--------|------------------|------------|
| **Structure** | `<Dialog.Root><Dialog.Trigger>...<Dialog.Content>...` | `Modal::new().trigger(...).content(...)` |
| **Visibility** | `open` prop + `onOpenChange` | `Signal<bool>` binding |
| **Backdrop** | `<Dialog.Overlay>` component | `.backdrop(ModalBackdrop::Blur {...})` |
| **Focus trap** | Automatic | `.trap_focus(true)` (default) |
| **Escape to close** | Automatic | `.dismiss_on_escape(true)` (default) |
| **Click outside** | Configurable | `.dismiss_on_outside(true)` (default) |

The API will feel immediately familiar to React/Vue developers.

## Implementation Phases

### Phase 1: OverlayContext Wrapper
- [ ] Create `OverlayContext` wrapping `OverlayManager`
- [ ] Add active overlay tracking (`HashMap<String, Active*>`)
- [ ] Add tooltip state tracking (`HashMap<String, TooltipState>`)
- [ ] Implement `sync_with_tree()` using `tree.query_user_data::<OverlayRegistration>()`
- [ ] Implement `cleanup_stale()` for automatic cleanup
- [ ] Implement `update()`, `handle_pointer_event()`, `handle_key_event()`
- [ ] Update overlay_demo to use `OverlayContext`

### Phase 2: Registration Types
- [ ] Create `OverlayRegistration` enum (Modal, Tooltip, Dropdown variants)
- [ ] Create `ModalRegistration`, `TooltipRegistration`, `DropdownRegistration` structs
- [ ] Create `ModalBackdrop`, `Placement`, `TooltipContent`, `DismissReason` types
- [ ] Implement `Clone` where needed for content closures (Arc?)

### Phase 3: Modal Component
- [ ] Create `Modal` builder struct with `.trigger()`, `.content()`, `.backdrop()`, etc.
- [ ] Implement `build() -> View` attaching registration via `user_data`
- [ ] Auto-generate stable key if not provided
- [ ] Wire trigger click handler to Signal
- [ ] Headless modals (no trigger) use zero-sized View with Display::None
- [ ] Implement `sync_modal()` with bidirectional Signal sync
- [ ] Test modal in overlay_demo

### Phase 4: Tooltip Component
- [ ] Create `Tooltip` builder with `.trigger()`, `.placement()`, `.delay()`, etc.
- [ ] Implement `build() -> View` with user_data
- [ ] Text and custom content variants
- [ ] Implement `sync_tooltip()` with hover delay tracking
- [ ] Tooltip positioning relative to trigger bounds
- [ ] Flip logic when clipped by viewport
- [ ] Test tooltip in overlay_demo

### Phase 5: Dropdown Component
- [ ] Create `Dropdown` builder with `.trigger()`, `.content()`, `.placement()`, etc.
- [ ] Implement `build() -> View` with user_data
- [ ] Anchor-relative positioning using trigger bounds
- [ ] Implement `dismiss_on_select` behavior
- [ ] Keyboard navigation (arrow keys, Enter, Escape)
- [ ] Test dropdown in overlay_demo

### Phase 6: Documentation & Polish
- [ ] Update CLAUDE.md with new API
- [ ] Create comprehensive examples
- [ ] Add golden image tests for overlay components
- [ ] Accessibility testing (focus trap, screen reader announcements)
- [ ] Performance testing with many dynamic overlays

## Design Decisions

### Why Container Pattern Over View Modifiers?

View modifiers (SwiftUI-style `.sheet()`) require either:
- A trait-based View system with dynamic dispatch
- Complex generic type compositions (`Sheet<Tooltip<Dropdown<V>>>`)
- Significant lumina architecture changes

The container pattern:
- Works with lumina's existing `View` struct
- Is type-safe without generics complexity
- Is familiar to web developers (majority of the industry)
- Makes trigger-content relationships explicit

### Why Signal Binding?

Imperative APIs (`overlay_ctx.show_modal()`) require manual lifecycle management. Signal binding provides:
- Automatic show/hide based on state
- Bidirectional sync (user dismiss updates Signal)
- Integration with lumina's reactive system
- Familiar pattern from React/Vue/SwiftUI

### Why Panic on Missing trigger/content?

Options considered:
1. Return `Result` - clutters call sites with `?`
2. Return `Option<View>` - loses type safety
3. Panic with clear message - catches bugs at development time

Since missing `.trigger()` or `.content()` is always a programmer error (not a runtime condition), panic is appropriate. The error message will be clear:
```
Modal::build() called without .trigger() - did you forget to call .trigger(view)?
```

## References

- [Radix UI Dialog](https://www.radix-ui.com/primitives/docs/components/dialog)
- [MUI Modal](https://mui.com/material-ui/react-modal/)
- [Headless UI Dialog](https://headlessui.com/react/dialog)
- [HTML dialog element](https://developer.mozilla.org/en-US/docs/Web/HTML/Element/dialog)
- [CSS Popover API](https://developer.mozilla.org/en-US/docs/Web/API/Popover_API)
- [iced Modal](https://docs.rs/iced_aw/latest/iced_aw/widgets/modal/index.html)
