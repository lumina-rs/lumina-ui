# Layout & Composition System Implementation

## Overview

This document describes the design and implementation plan for lumina-ui' layout and composition system. The goal is to enable the declarative API shown in the README:

```rust
Panel::new()
    .padding(24.0)
    .children([
        Label::new("Sign In").font_size(24.0),
        TextInput::new().placeholder("Email"),
        Button::primary("Sign In"),
    ])
```

Currently, widgets must be manually positioned with absolute coordinates. This document describes how to build automatic layout, widget composition, and the application scaffold.

## Current State vs Target State

### Current (Manual Everything)
```rust
// Developer must manually:
// 1. Calculate positions
// 2. Set bounds on each widget
// 3. Register focus for each widget
// 4. Call update() on each widget
// 5. Collect render output from each widget
// 6. Submit to GPU

let mut button = Button::new("Save");
button.state.bounds = [40.0, 380.0, 140.0, 40.0]; // Manual!
focus_manager.register(button.state.id);          // Manual!

// In update loop:
button.update(&input);                            // Manual!

// In render loop:
let output = button.render(&theme);               // Manual!
all_quads.extend(output.quads);                   // Manual!
```

### Target (Declarative Composition)
```rust
// Developer describes UI structure, library handles everything else
fn app_ui(state: &mut AppState) -> impl View {
    VStack::new()
        .spacing(12.0)
        .padding(24.0)
        .children((
            Label::new("Settings").font_size(24.0),

            Checkbox::new(&mut state.dark_mode, "Dark Mode"),

            HStack::new().children((
                Label::new("Volume"),
                Slider::new(&mut state.volume, 0.0..=1.0),
            )),

            Button::new("Save")
                .style(ButtonStyle::Primary)
                .on_click(|| state.save()),
        ))
}

// Application scaffold handles everything
App::new()
    .theme(DefaultTheme::dark())
    .build(|state| app_ui(state))
    .run();
```

## Architecture

### Layer Diagram

```
┌─────────────────────────────────────────────────────────────┐
│                     User Application                         │
│                      fn my_ui() -> impl View                 │
├─────────────────────────────────────────────────────────────┤
│                        View Layer                            │
│         VStack, HStack, ZStack, Padding, Spacer             │
├─────────────────────────────────────────────────────────────┤
│                       UI Context                             │
│    Layout Engine (Taffy) · Focus · Input Routing · State    │
├─────────────────────────────────────────────────────────────┤
│                     Widget Layer                             │
│       Button, TextInput, Slider, Checkbox, Label            │
├─────────────────────────────────────────────────────────────┤
│                        Lumina                                │
│        Compositor · Renderer · Text · Accessibility         │
└─────────────────────────────────────────────────────────────┘
```

### Core Concepts

#### 1. View Trait
A `View` is anything that can be laid out and rendered. This is the composition primitive.

```rust
/// A composable UI element.
pub trait View {
    /// Build the layout tree for this view.
    fn layout(&self, ctx: &mut LayoutContext) -> NodeId;

    /// Handle input events. Returns true if the event was consumed.
    fn event(&mut self, ctx: &mut EventContext, event: &Event) -> bool;

    /// Render the view given computed layout.
    fn render(&self, ctx: &RenderContext, layout: &Layout) -> RenderOutput;

    /// Provide accessibility information.
    fn accessibility(&self, ctx: &AccessibilityContext) -> Option<AccessNode>;
}
```

#### 2. Layout Engine
We use [Taffy](https://github.com/DioxusLabs/taffy) for flexbox/grid layout. Lumina already depends on Taffy.

```rust
pub struct LayoutContext<'a> {
    taffy: &'a mut Taffy,
    scale_factor: f32,
}

impl LayoutContext<'_> {
    /// Create a layout node with the given style.
    pub fn add_node(&mut self, style: Style) -> NodeId;

    /// Create a leaf node (no children) with fixed or measured size.
    pub fn add_leaf(&mut self, style: Style, measure: MeasureFunc) -> NodeId;

    /// Set children of a container node.
    pub fn set_children(&mut self, parent: NodeId, children: &[NodeId]);
}
```

#### 3. UI Context
The central coordinator that manages the widget tree.

```rust
pub struct UI {
    // Layout
    taffy: Taffy,
    root: Option<NodeId>,

    // State
    focus_manager: FocusManager,
    input: InputState,

    // Rendering
    theme: Box<dyn Theme>,
    scale_factor: f32,

    // Accessibility
    access_tree: AccessTree,
}

impl UI {
    pub fn new(theme: impl Theme + 'static) -> Self;

    /// Process a platform event.
    pub fn handle_event(&mut self, event: &Event);

    /// Update the UI with a view tree.
    pub fn update<V: View>(&mut self, view: &mut V, size: Size);

    /// Render the UI, returning quads and text to submit.
    pub fn render(&self) -> RenderOutput;
}
```

### Layout Containers

#### VStack (Vertical Stack)
```rust
pub struct VStack<C> {
    children: C,
    spacing: f32,
    alignment: HorizontalAlignment,
    padding: Edges,
}

impl<C: ViewTuple> VStack<C> {
    pub fn new() -> Self;
    pub fn spacing(self, spacing: f32) -> Self;
    pub fn alignment(self, alignment: HorizontalAlignment) -> Self;
    pub fn padding(self, padding: impl Into<Edges>) -> Self;
    pub fn children(self, children: C) -> Self;
}
```

#### HStack (Horizontal Stack)
```rust
pub struct HStack<C> {
    children: C,
    spacing: f32,
    alignment: VerticalAlignment,
    padding: Edges,
}
```

#### ZStack (Overlay Stack)
```rust
pub struct ZStack<C> {
    children: C,
    alignment: Alignment,
}
```

#### Grid
```rust
pub struct Grid<C> {
    children: C,
    columns: Vec<TrackSize>,
    rows: Vec<TrackSize>,
    gap: (f32, f32),
}
```

### View Modifiers

Modifiers wrap views to add behavior:

```rust
// Padding
Label::new("Hello").padding(16.0)

// Frame (explicit size)
Button::new("OK").frame(width: 100.0, height: 44.0)

// Alignment within parent
Image::new("logo").alignment(.center)

// Flex grow/shrink
TextInput::new().flex_grow(1.0)

// Background
Panel::new().background(Color::surface())

// Border
Panel::new().border(1.0, Color::border())
```

Implementation via wrapper types:

```rust
pub struct Padding<V> {
    inner: V,
    edges: Edges,
}

impl<V: View> View for Padding<V> {
    fn layout(&self, ctx: &mut LayoutContext) -> NodeId {
        let child = self.inner.layout(ctx);
        let style = Style {
            padding: self.edges.into(),
            ..Default::default()
        };
        let node = ctx.add_node(style);
        ctx.set_children(node, &[child]);
        node
    }

    // delegate event, render, accessibility to inner
}
```

### ViewTuple Trait

To support variadic children without macros:

```rust
pub trait ViewTuple {
    fn layout_all(&self, ctx: &mut LayoutContext) -> Vec<NodeId>;
    fn event_all(&mut self, ctx: &mut EventContext, event: &Event) -> bool;
    fn render_all(&self, ctx: &RenderContext, layouts: &[Layout]) -> RenderOutput;
}

// Implement for tuples up to 12 elements
impl<A: View, B: View> ViewTuple for (A, B) {
    fn layout_all(&self, ctx: &mut LayoutContext) -> Vec<NodeId> {
        vec![self.0.layout(ctx), self.1.layout(ctx)]
    }
    // ...
}

// Also implement for arrays/Vec of boxed views
impl ViewTuple for Vec<Box<dyn View>> { ... }
```

### Lifting Widgets to Views

Existing widgets become views via a wrapper or direct implementation:

```rust
impl View for Button {
    fn layout(&self, ctx: &mut LayoutContext) -> NodeId {
        let theme = ctx.theme().button();
        ctx.add_leaf(
            Style {
                min_size: Size {
                    width: Dimension::Length(theme.min_width),
                    height: Dimension::Length(theme.height),
                },
                padding: Rect::from(theme.padding),
                ..Default::default()
            },
            // Measure function for text content
            MeasureFunc::Boxed(Box::new(move |known, available| {
                // Measure button text
            })),
        )
    }

    fn event(&mut self, ctx: &mut EventContext, event: &Event) -> bool {
        // Delegate to existing update() logic
        let response = self.update(ctx.input());
        response.clicked || response.changed
    }

    fn render(&self, ctx: &RenderContext, layout: &Layout) -> RenderOutput {
        // Set bounds from computed layout
        self.state.bounds = [
            layout.location.x,
            layout.location.y,
            layout.size.width,
            layout.size.height,
        ];
        // Delegate to existing render()
        Widget::render(self, ctx.theme())
    }
}
```

### Application Scaffold

```rust
pub struct App<S> {
    state: S,
    theme: Box<dyn Theme>,
    title: String,
    size: (u32, u32),
}

impl<S: 'static> App<S> {
    pub fn new(state: S) -> Self;
    pub fn theme(self, theme: impl Theme + 'static) -> Self;
    pub fn title(self, title: impl Into<String>) -> Self;
    pub fn size(self, width: u32, height: u32) -> Self;

    pub fn run<V, F>(self, build: F) -> !
    where
        V: View,
        F: FnMut(&mut S) -> V + 'static;
}
```

Usage:

```rust
struct AppState {
    count: i32,
}

fn main() {
    App::new(AppState { count: 0 })
        .title("Counter")
        .size(400, 300)
        .theme(DefaultTheme::dark())
        .run(|state| {
            VStack::new().children((
                Label::new(format!("Count: {}", state.count)),
                HStack::new().spacing(8.0).children((
                    Button::new("-").on_click(|| state.count -= 1),
                    Button::new("+").on_click(|| state.count += 1),
                )),
            ))
        });
}
```

### Event Propagation

Events flow through the view tree:

```rust
pub enum Event {
    Pointer(PointerEvent),
    Key(KeyEvent),
    Text(String),
    Ime(ImeEvent),
    Focus(FocusEvent),
}

pub struct EventContext<'a> {
    input: &'a InputState,
    focus: &'a mut FocusManager,
    consumed: bool,
}
```

Propagation order:
1. Focused widget gets keyboard events first
2. Pointer events do hit-testing through layout tree
3. Containers can intercept or pass through
4. Events bubble up until consumed

### Focus Integration

Focus is managed automatically based on the view tree:

```rust
impl UI {
    fn rebuild_focus_order(&mut self, root: &impl View) {
        self.focus_manager.clear();
        self.visit_focusable(root, |widget_id| {
            self.focus_manager.register(widget_id);
        });
    }
}
```

Tab order follows document order (depth-first traversal).

## Implementation Plan

### Phase 1: Core Infrastructure
**Files:** `src/ui/mod.rs`, `src/ui/context.rs`, `src/view.rs`

1. Define `View` trait
2. Create `UI` context struct
3. Implement `LayoutContext` with Taffy integration
4. Create `EventContext` and `RenderContext`
5. Write basic tests

### Phase 2: Layout Containers
**Files:** `src/views/stack.rs`, `src/views/spacer.rs`, `src/views/mod.rs`

1. Implement `VStack`
2. Implement `HStack`
3. Implement `Spacer`
4. Implement `ViewTuple` for tuples (1-12 elements)
5. Write layout tests

### Phase 3: View Modifiers
**Files:** `src/views/modifiers.rs`

1. Implement `Padding` modifier
2. Implement `Frame` modifier
3. Implement `Background` modifier
4. Implement `Border` modifier
5. Add modifier extension trait

### Phase 4: Widget Adaptation
**Files:** `src/widgets/*.rs` (modifications)

1. Implement `View` for `Button`
2. Implement `View` for `Label`
3. Implement `View` for `Checkbox`
4. Implement `View` for `Slider`
5. Implement `View` for `TextInput`
6. Implement `View` for `Panel` (with children support)
7. Implement `View` for `List` (virtualized)

### Phase 5: Application Scaffold
**Files:** `src/app.rs`

1. Create `App` builder
2. Implement event loop integration
3. Implement render loop
4. Add window management
5. Create simple examples

### Phase 6: Advanced Features
**Files:** `src/views/grid.rs`, `src/views/scroll.rs`, `src/views/zstack.rs`

1. Implement `ZStack`
2. Implement `Grid`
3. Implement `ScrollView` as a View
4. Add conditional rendering (`If`, `Optional`)
5. Add list rendering (`ForEach`)

## File Structure

```
src/
├── lib.rs
├── app.rs                 # App scaffold
├── ui/
│   ├── mod.rs
│   ├── context.rs         # UI, LayoutContext, EventContext
│   └── focus.rs           # Focus management (existing, moved)
├── view.rs                # View trait, ViewTuple
├── views/
│   ├── mod.rs
│   ├── stack.rs           # VStack, HStack, ZStack
│   ├── grid.rs            # Grid
│   ├── spacer.rs          # Spacer, Divider
│   └── modifiers.rs       # Padding, Frame, Background, etc.
├── widgets/               # Existing widgets (implement View)
│   ├── mod.rs
│   ├── button.rs
│   ├── label.rs
│   └── ...
├── theme/                 # Existing theming
├── input/                 # Existing input handling
└── ...
```

## API Examples

### Simple Form
```rust
fn login_form(state: &mut LoginState) -> impl View {
    VStack::new()
        .spacing(16.0)
        .padding(24.0)
        .children((
            Label::new("Sign In")
                .font_size(24.0)
                .bold(),

            TextInput::new(&mut state.email)
                .placeholder("Email"),

            TextInput::new(&mut state.password)
                .placeholder("Password")
                .password(true),

            Spacer::vertical(8.0),

            Button::new("Sign In")
                .style(ButtonStyle::Primary)
                .disabled(state.email.is_empty())
                .on_click(|| state.submit()),
        ))
}
```

### Settings Page
```rust
fn settings(state: &mut Settings) -> impl View {
    VStack::new()
        .spacing(24.0)
        .children((
            // Section: Appearance
            VStack::new().spacing(8.0).children((
                Label::new("Appearance").font_size(18.0).bold(),
                Checkbox::new(&mut state.dark_mode, "Dark Mode"),
                Checkbox::new(&mut state.reduce_motion, "Reduce Motion"),
            )),

            // Section: Audio
            VStack::new().spacing(8.0).children((
                Label::new("Audio").font_size(18.0).bold(),
                HStack::new().children((
                    Label::new("Volume"),
                    Slider::new(&mut state.volume, 0.0..=1.0),
                    Label::new(format!("{}%", (state.volume * 100.0) as i32)),
                )),
            )),

            Spacer::flex(),

            // Actions
            HStack::new().spacing(8.0).children((
                Button::new("Cancel").on_click(|| state.cancel()),
                Button::new("Save")
                    .style(ButtonStyle::Primary)
                    .on_click(|| state.save()),
            )),
        ))
}
```

### Dynamic List
```rust
fn todo_list(state: &mut TodoState) -> impl View {
    VStack::new().children((
        HStack::new().children((
            TextInput::new(&mut state.new_item)
                .placeholder("New todo..."),
            Button::new("+")
                .on_click(|| state.add_item()),
        )),

        // Dynamic list of items
        List::new(state.items.len())
            .item_height(44.0)
            .render_item(|i| {
                let item = &mut state.items[i];
                HStack::new().spacing(8.0).children((
                    Checkbox::new(&mut item.done, ""),
                    Label::new(&item.text)
                        .strikethrough(item.done),
                    Spacer::flex(),
                    Button::new("x")
                        .style(ButtonStyle::Ghost)
                        .on_click(|| state.remove_item(i)),
                ))
            }),
    ))
}
```

## Open Questions

1. **Immediate vs Retained State**: Should widgets own their state (like now) or should state be passed in (like SwiftUI's bindings)?
   - Current: `Checkbox { checked: bool }` owns state
   - Alternative: `Checkbox::new(&mut bool)` borrows state
   - Recommendation: Support both patterns

2. **Reactive Updates**: When state changes, how do we know what to re-layout?
   - Option A: Re-run entire view function (simple, like React)
   - Option B: Fine-grained reactivity with signals (like Solid.js)
   - Recommendation: Start with Option A, optimize later

3. **Animation Integration**: How do views animate?
   - Option: Modifier like `.animation(.spring())` that wraps layout changes
   - Needs design for enter/exit animations

4. **Conditional Views**: How to handle `if` in the view tree?
   - SwiftUI uses `@ViewBuilder` macro
   - We could use `Option<impl View>` or explicit `If` view
   - Recommendation: `Option<V: View>` implements View

## Success Criteria

The layout system is complete when:

1. The README's code examples actually compile and run
2. The showcase example uses zero manual positioning
3. New widgets can be added without modifying layout code
4. Tab navigation works automatically from document order
5. A developer can build a real app without touching coordinates

## References

- [Taffy Layout Engine](https://github.com/DioxusLabs/taffy)
- [SwiftUI Layout System](https://developer.apple.com/documentation/swiftui/layout)
- [Flutter Layout](https://docs.flutter.dev/ui/layout)
- [Xilem Architecture](https://github.com/linebender/xilem)
