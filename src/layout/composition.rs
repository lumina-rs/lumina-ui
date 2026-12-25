//! Page-composition widgets — reusable page structures assembled from the
//! layout primitives and the responsive layer, so apps stop rebuilding
//! sidebar/form/master-detail scaffolding by hand.
//!
//! Design of record: `docs/completed/COMPOSITION_WIDGETS_PLAN.md`.

use std::rc::Rc;

use lumina::{
    AlignContent, AlignItems, ChildAnimation, Edge, FlexDirection, GridTrack, Signal, Style, View,
};

#[cfg(feature = "overlays")]
use super::hstack;
use super::{captioned, section, vstack};
use crate::theme::{Space, ThemeContext};
use crate::widgets::empty_state;
use crate::{BackHandlerRegistration, SizeClass, safe_area_insets, split_view, width_class};
#[cfg(feature = "overlays")]
use crate::{DrawerEdge, IconSource, PresentExt, WidgetIcons, icon_button};

/// Default content cap — a readable measure that keeps body content from
/// stretching across an ultrawide display.
const DEFAULT_MAX_WIDTH: f32 = 960.0;

/// A page body wrapper: caps content width, centers it horizontally, and keeps
/// it off the window edges with density-scaled padding plus the platform
/// safe-area.
///
/// Above the cap the content centers and the side margins grow; below it the
/// content fills the available width. Every other composition sits inside one.
///
/// # Example
///
/// ```ignore
/// page(
///     vstack([heading, body_text]).gap(Space::Md).build(),
/// )
/// .max_width(720.0)
/// .build()
/// ```
pub struct PageContainer {
    content: View,
    max_width: f32,
    scrolls: bool,
    key: Option<String>,
}

/// Wraps `content` in a [`PageContainer`] with the default content cap.
pub fn page(content: impl Into<View>) -> PageContainer {
    PageContainer {
        content: content.into(),
        max_width: DEFAULT_MAX_WIDTH,
        scrolls: true,
        key: None,
    }
}

impl PageContainer {
    /// Sets a stable key prefix for the page's scrolling viewport.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }
    /// Sets the width the content caps at. Above this the content centers with
    /// growing side margins; below it the content fills. Default: 960.
    pub fn max_width(mut self, px: f32) -> Self {
        self.max_width = px;
        self
    }

    /// Keeps the page at exactly one viewport instead of scrolling content
    /// taller than the window.
    ///
    /// For layouts that manage their own scrolling — a [`ListDetail`] whose
    /// panes scroll independently, a canvas. Content taller than a fixed
    /// page is compressed rather than scrolled; the engine's layout lint
    /// reports that in debug builds.
    pub fn fixed(mut self) -> Self {
        self.scrolls = false;
        self
    }

    /// Builds the wrapper as a [`View`].
    pub fn build(self) -> View {
        let theme = ThemeContext::current_theme();
        // Base gutter scales with the theme's density; the safe-area insets
        // add on top per edge so content clears the notch / on-screen keyboard.
        let pad = theme.spacing().lg * theme.density().scale;
        let safe = safe_area_insets();

        // Inner column: caps at `max_width`, fills below it, padded off the
        // edges. Wraps the content rather than restyling it, so the content
        // keeps its own layout. It grows to the height it is given so a fill
        // child (a list, a scroll view) finds a bounded height.
        let inner = View::new()
            .style(
                Style::new()
                    .flex_direction(FlexDirection::Column)
                    .width_percent(100.0)
                    .max_width(self.max_width)
                    .flex_grow(1.0)
                    .min_height(0.0)
                    .padding_edges(
                        Space::Px(pad + safe.top),
                        Space::Px(pad + safe.right),
                        Space::Px(pad + safe.bottom),
                        Space::Px(pad + safe.left),
                    ),
            )
            .children(vec![self.content]);

        // Outer column fills the window and centers on the cross axis — once
        // `max_width` caps the inner, the leftover space becomes the side
        // margins.
        let outer = |child: View| {
            View::new()
                .style(
                    Style::new()
                        .flex_direction(FlexDirection::Column)
                        .width_percent(100.0)
                        .height_percent(100.0)
                        .align(AlignItems::Center),
                )
                .children(vec![child])
        };

        if !self.scrolls {
            return outer(inner);
        }

        // Scrolling page: the inner rides in a scroll viewport whose content
        // is at least one viewport tall. The centering column grows into
        // that, so short content still hands a fill child a bounded height
        // while tall content grows past the window and scrolls. The scroll
        // state lives in the scroll registry under the viewport's key, so a
        // rebuild finds the offset it left.
        let prefix = self
            .key
            .unwrap_or_else(|| crate::widgets::claim_scoped_key("page", None));
        let scroll = crate::scroll_container_signal(&format!("{prefix}-scroll-viewport"))
            .unwrap_or_else(|| Signal::new(crate::ScrollState::new()));
        let centered_style = Style::new()
            .flex_direction(FlexDirection::Column)
            .width_percent(100.0)
            .flex_grow(1.0)
            .min_height(0.0)
            .align(AlignItems::Center);
        let centered = View::new().style(centered_style).children(vec![inner]);
        // Auto-hiding scrollbars float cleanly inside the page's outer margin
        // without eating mobile width; persistent scrollbars reserve symmetric
        // lanes on both sides so centered content stays centered and never
        // lands underneath an opaque track.
        let gutter = if theme.scroll_view().auto_hide {
            crate::widgets::ScrollbarGutter::Overlay
        } else {
            crate::widgets::ScrollbarGutter::StableBothEdges
        };
        let viewport = crate::widgets::scroll_view(centered)
            .scroll(&scroll)
            .scrollbar_gutter(gutter)
            .key_prefix(prefix)
            .build();
        outer(viewport)
    }
}

impl From<PageContainer> for View {
    fn from(container: PageContainer) -> Self {
        container.build()
    }
}

// =============================================================================
// FormLayout
// =============================================================================

/// One entry in a [`FormLayout`]: either a labelled field or a section header.
///
/// The field content is boxed so the two variants stay close in size — a
/// `View` is large, and a form is mostly sections-and-fields in one `Vec`.
enum FormRow {
    Field { label: String, content: Box<View> },
    Section(String),
}

/// A labelled form whose label/field pairs align on a shared gutter when the
/// viewport is wide, and stack (label above field) when it is
/// [`Compact`](SizeClass::Compact).
///
/// Wide layouts use a CSS Grid whose first track is `Auto` — the engine sizes
/// the label column to the widest label, so the gutter aligns for free with no
/// measurement pass. `columns_when_wide(2)` lays two label/field pairs per row
/// (`[Auto, Fr, Auto, Fr]`); section headers span the full width.
///
/// # Example
///
/// ```ignore
/// form()
///     .field("Name", text_input(&name))
///     .field("Email", text_input(&email))
///     .section("Notes")
///     .field("Body", text_area(&notes))
///     .columns_when_wide(2)
///     .build()
/// ```
pub struct FormLayout {
    rows: Vec<FormRow>,
    columns_when_wide: usize,
}

/// Starts an empty [`FormLayout`]. Add rows with
/// [`field`](FormLayout::field) and [`section`](FormLayout::section).
pub fn form() -> FormLayout {
    FormLayout {
        rows: Vec::new(),
        columns_when_wide: 1,
    }
}

impl FormLayout {
    /// Appends a labelled field. `content` is the input (or any view) the
    /// label describes.
    pub fn field(mut self, label: impl Into<String>, content: impl Into<View>) -> Self {
        self.rows.push(FormRow::Field {
            label: label.into(),
            content: Box::new(content.into()),
        });
        self
    }

    /// Appends a section header spanning the full width, grouping the fields
    /// that follow it.
    pub fn section(mut self, title: impl Into<String>) -> Self {
        self.rows.push(FormRow::Section(title.into()));
        self
    }

    /// Sets how many label/field pairs sit per row when the viewport is wide
    /// (Regular or Expanded). Compact always stacks to one column. Clamped to
    /// at least 1; default 1.
    pub fn columns_when_wide(mut self, columns: usize) -> Self {
        self.columns_when_wide = columns.max(1);
        self
    }

    /// Builds the form as a [`View`]. Reads [`width_class()`], so a build that
    /// uses `form()` re-runs when the viewport crosses a breakpoint.
    pub fn build(self) -> View {
        if width_class() == SizeClass::Compact {
            // One column: each field is its label stacked above its content
            // (the `field()` shape), section titles are headings.
            let children = self.rows.into_iter().map(|row| match row {
                FormRow::Field {
                    label: text,
                    content,
                } => {
                    let (caption, content) = captioned(text, *content);
                    vstack([caption, content]).gap(Space::Sm).build()
                }
                FormRow::Section(title) => section(title).build(),
            });
            // Fill the container width so fields stretch rather than sizing to
            // content — a form owns its width instead of relying on a
            // stretching parent.
            vstack(children)
                .gap(Space::Md)
                .build()
                .with_style(|s| s.width_percent(100.0))
        } else {
            // Wide: `[Auto, Fr]` per column pair. Items flow row-major into the
            // cells; a section header spans every column to force its own row.
            let cols = self.columns_when_wide;
            let tracks: Vec<GridTrack> = (0..cols)
                .flat_map(|_| [GridTrack::Auto, GridTrack::Fr(1.0)])
                .collect();
            let span = (cols * 2) as u16;
            let items: Vec<View> = self
                .rows
                .into_iter()
                .flat_map(|row| match row {
                    FormRow::Field {
                        label: text,
                        content,
                    } => {
                        let (caption, content) = captioned(text, *content);
                        vec![caption, content]
                    }
                    FormRow::Section(title) => {
                        vec![
                            section(title)
                                .build()
                                .with_style(move |s| s.grid_column_span(span)),
                        ]
                    }
                })
                .collect();

            // Fill the container width so the `Fr` field tracks resolve
            // against real free space; without this the grid sizes to content
            // and the field columns collapse to zero. A form taller than its
            // rows (a window's root) keeps them at their content height, so
            // each caption stays level with its field.
            View::new()
                .style(
                    Style::new()
                        .grid_columns(tracks)
                        .width_percent(100.0)
                        .align_content(AlignContent::Start)
                        .row_gap(Space::Md)
                        .column_gap(Space::Md),
                )
                .children(items)
        }
    }
}

impl From<FormLayout> for View {
    fn from(form: FormLayout) -> Self {
        form.build()
    }
}

// =============================================================================
// SidebarLayout
// =============================================================================

/// Default docked sidebar width — wide enough for a navigation list with icons
/// and labels without crowding the content.
const DEFAULT_SIDEBAR_WIDTH: f32 = 260.0;
/// Default lower bound for the drag-resizable docked sidebar.
const DEFAULT_MIN_SIDEBAR_WIDTH: f32 = 200.0;
/// Default upper bound for the drag-resizable docked sidebar.
const DEFAULT_MAX_SIDEBAR_WIDTH: f32 = 400.0;

/// Controlled vs. uncontrolled `f32` state slot for layout builders.
enum WidthSlot {
    Controlled(Signal<f32>),
    Uncontrolled(f32),
}

impl WidthSlot {
    fn resolve(self, prefix: &str, explicit_key: Option<&str>) -> Signal<f32> {
        match self {
            Self::Controlled(sig) => sig,
            Self::Uncontrolled(init) => {
                let key = crate::widgets::uncontrolled_slot_key(prefix, explicit_key);
                crate::widgets::cached_uncontrolled_f32(&key, init)
            }
        }
    }

    #[cfg(test)]
    fn get(&self) -> f32 {
        match self {
            Self::Controlled(sig) => sig.get(),
            Self::Uncontrolled(init) => *init,
        }
    }
}

/// Controlled vs. uncontrolled `bool` state slot for layout builders.
#[cfg(feature = "overlays")]
enum OpenSlot {
    Controlled(Signal<bool>),
    Uncontrolled(bool),
}

#[cfg(feature = "overlays")]
impl OpenSlot {
    fn resolve(self, prefix: &str, explicit_key: Option<&str>) -> Signal<bool> {
        match self {
            Self::Controlled(sig) => sig,
            Self::Uncontrolled(init) => {
                let key = crate::widgets::uncontrolled_slot_key(prefix, explicit_key);
                crate::widgets::cached_uncontrolled_bool(&key, init)
            }
        }
    }

    #[cfg(test)]
    fn get(&self) -> bool {
        match self {
            Self::Controlled(sig) => sig.get(),
            Self::Uncontrolled(init) => *init,
        }
    }
}

#[cfg(feature = "overlays")]
/// A navigation pane beside main content that **docks and drag-resizes when the
/// viewport is wide, and becomes an edge drawer when it is
/// [`Compact`](SizeClass::Compact)** — the standard app shell, responsive
/// without per-app wiring.
///
/// - **Regular / Expanded:** a [`split_view`] whose sidebar
///   holds a fixed pixel [`width`](SidebarLayout::sidebar_width) — draggable via
///   the divider and persistable through a caller `Signal` — with the main
///   content filling the rest. `open == false` hides the sidebar entirely.
/// - **Compact:** the sidebar leaves the flow and is surfaced on demand as a
///   leading [`drawer`](PresentExt::drawer). A built-in toggle in a slim top bar
///   opens it, and tapping the backdrop dismisses it.
///
/// One `open` `Signal` is the single source of truth across both form factors
/// (`true` = sidebar shown / drawer open), so the state survives resizing across
/// a breakpoint.
///
/// # State
///
/// `open` and `width` follow the [`split_view`] convention:
/// bind a caller-owned `Signal` to drive and persist them
/// ([`open`](SidebarLayout::open), [`sidebar_width`](SidebarLayout::sidebar_width)),
/// or set a plain initial value the widget owns
/// ([`initial_open`](SidebarLayout::initial_open),
/// [`initial_width`](SidebarLayout::initial_width)). Uncontrolled values persist
/// automatically across reactive rebuilds and Compact ↔ Regular resizes. The
/// uncontrolled default is `open` (shown); on a Compact viewport that means the
/// drawer starts open, so pass `.initial_open(false)` (or bind a `Signal`) to
/// start closed.
///
/// # Keyboard
///
/// The Compact toggle is a focusable button, so it activates with Enter/Space.
/// A focus-independent shortcut (e.g. ⌘/Ctrl-B toggling the docked sidebar)
/// belongs to the app: keys reach a layout only while focus is inside it, so a
/// shortcut that must work wherever focus is cannot live on the layout. Wire an
/// app-level `global_shortcut` to flip the bound `open` `Signal`.
///
/// # Example
///
/// ```ignore
/// let sidebar_open = Signal::new(width_class() != SizeClass::Compact);
/// let sidebar_width = Signal::new(260.0);
///
/// sidebar_layout(|| nav_list(&route), content_for(&route))
///     .sidebar_width(&sidebar_width)
///     .open(&sidebar_open)
///     .build()
/// ```
pub struct SidebarLayout {
    sidebar: Rc<dyn Fn() -> View>,
    main: View,
    width: WidthSlot,
    open: OpenSlot,
    key: Option<String>,
    min_width: f32,
    max_width: f32,
}

#[cfg(feature = "overlays")]
/// Assembles a [`SidebarLayout`] from a `sidebar` builder and the `main`
/// content.
///
/// `sidebar` is a builder rather than a plain `View` because the Compact drawer
/// rebuilds its contents each time it opens; `main` is built once for the form
/// factor in play.
pub fn sidebar_layout(
    sidebar: impl Fn() -> View + 'static,
    main: impl Into<View>,
) -> SidebarLayout {
    SidebarLayout {
        sidebar: Rc::new(sidebar),
        main: main.into(),
        width: WidthSlot::Uncontrolled(DEFAULT_SIDEBAR_WIDTH),
        open: OpenSlot::Uncontrolled(true),
        key: None,
        min_width: DEFAULT_MIN_SIDEBAR_WIDTH,
        max_width: DEFAULT_MAX_SIDEBAR_WIDTH,
    }
}

#[cfg(feature = "overlays")]
impl SidebarLayout {
    /// Sets an explicit persistence key for uncontrolled sidebar state
    /// (`initial_width`, `initial_open`, or the defaults).
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Binds the docked sidebar's pixel width to a caller `Signal` — drag the
    /// divider to change it, persist it across sessions. Default: 260.
    pub fn sidebar_width(mut self, width: &Signal<f32>) -> Self {
        self.width = WidthSlot::Controlled(width.clone());
        self
    }

    /// Sets the docked sidebar's initial pixel width as a value the widget owns
    /// (the uncontrolled counterpart to [`sidebar_width`](Self::sidebar_width)).
    ///
    /// Dragged width persists automatically across reactive rebuilds.
    pub fn initial_width(mut self, width: f32) -> Self {
        self.width = WidthSlot::Uncontrolled(width.max(0.0));
        self
    }

    /// Binds whether the sidebar is shown to a caller `Signal` (`true` = docked
    /// sidebar visible / Compact drawer open). Default: shown.
    pub fn open(mut self, open: &Signal<bool>) -> Self {
        self.open = OpenSlot::Controlled(open.clone());
        self
    }

    /// Sets the initial shown/hidden state as a value the widget owns (the
    /// uncontrolled counterpart to [`open`](Self::open)).
    ///
    /// Toggled state persists automatically across reactive rebuilds.
    pub fn initial_open(mut self, open: bool) -> Self {
        self.open = OpenSlot::Uncontrolled(open);
        self
    }

    /// Sets the docked sidebar's minimum drag width. Default: 200.
    pub fn min_width(mut self, min: f32) -> Self {
        self.min_width = min;
        self
    }

    /// Sets the docked sidebar's maximum drag width. Default: 400.
    pub fn max_width(mut self, max: f32) -> Self {
        self.max_width = max;
        self
    }

    /// Builds the layout as a [`View`]. Reads [`width_class()`], so the build
    /// re-runs when the viewport crosses a breakpoint, swapping docked split for
    /// drawer.
    pub fn build(self) -> View {
        // Resolve uncontrolled signals before branching on viewport width so
        // dragged widths and open state survive Compact ↔ Regular resizes.
        let width = self.width.resolve("sidebar-width", self.key.as_deref());
        let open = self.open.resolve("sidebar-open", self.key.as_deref());
        if width_class() == SizeClass::Compact {
            build_sidebar_compact(self.sidebar, self.main, open)
        } else {
            build_sidebar_docked(
                self.sidebar,
                self.main,
                width,
                open,
                self.min_width,
                self.max_width,
            )
        }
    }
}

#[cfg(feature = "overlays")]
/// Regular / Expanded: a drag-resizable split with a fixed-width sidebar, or
/// just the main content when hidden.
fn build_sidebar_docked(
    sidebar: Rc<dyn Fn() -> View>,
    main: View,
    width: Signal<f32>,
    open: Signal<bool>,
    min_width: f32,
    max_width: f32,
) -> View {
    if open.get() {
        let sidebar = sidebar();
        split_view(sidebar, main)
            .first_size(&width)
            .min_first(min_width)
            .max_first(max_width)
            .build()
    } else {
        fill(main)
    }
}

#[cfg(feature = "overlays")]
/// Compact: main content under a slim toggle bar, with the sidebar attached
/// as a leading drawer bound to `open`.
fn build_sidebar_compact(sidebar: Rc<dyn Fn() -> View>, main: View, open: Signal<bool>) -> View {
    let theme = ThemeContext::current_theme();
    let sp = theme.spacing();
    let colors = theme.colors();
    let safe = safe_area_insets();

    // A hamburger that flips `open`; the drawer follows the same Signal.
    let toggle = {
        let open = open.clone();
        icon_button(sidebar_icon_source(), "Show sidebar")
            .size(sp.lg)
            .build()
            .on_click(move || open.set(!open.get()))
    };

    // Slim top bar: surface-tinted, clearing the safe area, holding the
    // toggle at the leading edge.
    let bar = hstack([toggle]).build().with_style(move |s| {
        s.width_percent(100.0)
            .align(AlignItems::Center)
            .background(colors.surface)
            .padding_edges(
                Space::Px(sp.sm + safe.top),
                Space::Md,
                Space::Sm,
                Space::Px(sp.md + safe.left),
            )
    });

    // Main fills the height beneath the bar.
    let main = fill(main).with_style(|s| s.flex_grow(1.0).min_height(0.0));

    // Zero gap: the bar is chrome, and chrome sits flush against the
    // content it labels rather than floating a step above it.
    let body = vstack([bar, main])
        .gap(Space::None)
        .build()
        .with_style(|s| {
            s.width_percent(100.0)
                .height_percent(100.0)
                .background(colors.background)
        });

    // The drawer rebuilds the sidebar on each open; bind it to `open`.
    body.drawer(DrawerEdge::Leading, &open, move || (sidebar)())
}

#[cfg(feature = "overlays")]
impl From<SidebarLayout> for View {
    fn from(layout: SidebarLayout) -> Self {
        layout.build()
    }
}

/// Wraps a view in a container that fills its parent on both axes, so a bare
/// piece of content owns the whole region rather than sizing to itself.
fn fill(content: View) -> View {
    View::new()
        .style(
            Style::new()
                .flex_direction(FlexDirection::Column)
                .width_percent(100.0)
                .height_percent(100.0),
        )
        .children(vec![content])
}

/// The sidebar toggle glyph: the loaded `sidebar` icon texture, falling back to
/// the ☰ glyph when the icon set is not registered (e.g. headless tests without
/// icons).
#[cfg(feature = "overlays")]
fn sidebar_icon_source() -> IconSource {
    WidgetIcons::pick_or(|i| i.sidebar, '\u{2630}')
}

// =============================================================================
// ListDetail
// =============================================================================

/// A list (or tree) bound to a detail view by a single-selection `Signal`, laid
/// out **side-by-side when the viewport is wide and as a push/pop drill-down
/// when it is [`Compact`](SizeClass::Compact)** — the mail-app / file-browser
/// pattern, responsive with no per-app wiring.
///
/// - **Regular / Expanded:** a drag-resizable [`split_view`]
///   with the list in a fixed-width pane and the selected item's detail filling
///   the rest (a [`placeholder`](ListDetail::placeholder) shows when nothing is
///   selected).
/// - **Compact:** the list fills the screen; selecting an item slides the detail
///   in over it, and back slides the list back. Back is wired through the
///   central [back dispatcher](crate::dispatch_back): the detail registers a
///   [`BackHandlerRegistration`], so the platform back gesture / Escape / an
///   overlay-aware app back all return to the list, sequenced correctly against
///   any open overlays — no per-app wiring, and the OS back button is
///   meaningful.
///
/// The `selection` `Signal` is the single source of truth across both form
/// factors: the caller's list pane writes it on click (bind it to
/// [`list_view`](crate::list_view)'s selection or your own handler), and
/// clearing it (or a back request at Compact) returns to the list.
///
/// # Example
///
/// ```ignore
/// let selection = Signal::new(None::<u64>);
/// let list = list_view(&list_state, items.clone(), render_row).build();
///
/// list_detail(&selection, list, |id| message_detail(id))
///     .placeholder(empty_hint("Select a message"))
///     .build()
/// ```
pub struct ListDetail {
    selection: Signal<Option<u64>>,
    list: View,
    detail: Rc<dyn Fn(u64) -> View>,
    placeholder: Option<View>,
    width: WidthSlot,
    key: Option<String>,
    min_width: f32,
    max_width: f32,
}

/// Assembles a [`ListDetail`] from a `selection` `Signal`, the `list` pane, and
/// a `detail` builder that renders the selected item's id.
///
/// `selection` is caller-owned by nature — the list pane writes it, so there is
/// no uncontrolled form. `list` is built once; `detail` is called with the
/// selected id and may run again as the selection changes.
pub fn list_detail(
    selection: &Signal<Option<u64>>,
    list: impl Into<View>,
    detail: impl Fn(u64) -> View + 'static,
) -> ListDetail {
    ListDetail {
        selection: selection.clone(),
        list: list.into(),
        detail: Rc::new(detail),
        placeholder: None,
        width: WidthSlot::Uncontrolled(DEFAULT_SIDEBAR_WIDTH),
        key: None,
        min_width: DEFAULT_MIN_SIDEBAR_WIDTH,
        max_width: DEFAULT_MAX_SIDEBAR_WIDTH,
    }
}

impl ListDetail {
    /// Sets an explicit persistence key for uncontrolled list width
    /// (`initial_list_width` or the default `260px` width).
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the view shown in the detail pane when nothing is selected (wide
    /// layouts only — Compact simply shows the list). Defaults to an
    /// [`empty_state`] prompting a selection.
    pub fn placeholder(mut self, placeholder: impl Into<View>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// Binds the wide-layout list pane's pixel width to a caller `Signal` —
    /// drag-resizable and persistable, as in [`SidebarLayout`]. Default: 260.
    pub fn list_width(mut self, width: &Signal<f32>) -> Self {
        self.width = WidthSlot::Controlled(width.clone());
        self
    }

    /// Sets the wide-layout list pane's initial pixel width (the uncontrolled
    /// counterpart to [`list_width`](Self::list_width)).
    ///
    /// Dragged width persists automatically across reactive rebuilds.
    pub fn initial_list_width(mut self, width: f32) -> Self {
        self.width = WidthSlot::Uncontrolled(width.max(0.0));
        self
    }

    /// Sets the list pane's minimum drag width. Default: 200.
    pub fn min_width(mut self, min: f32) -> Self {
        self.min_width = min;
        self
    }

    /// Sets the list pane's maximum drag width. Default: 400.
    pub fn max_width(mut self, max: f32) -> Self {
        self.max_width = max;
        self
    }

    /// Builds the layout as a [`View`]. Reads [`width_class()`], so the build
    /// re-runs when the viewport crosses a breakpoint, swapping the side-by-side
    /// split for the push/pop drill-down.
    pub fn build(self) -> View {
        // Resolve uncontrolled width before branching so dragged widths
        // survive Compact ↔ Regular resizes.
        let Self {
            selection,
            list,
            detail,
            placeholder,
            width,
            key,
            min_width,
            max_width,
        } = self;
        let width = width.resolve("list-detail-width", key.as_deref());
        if width_class() == SizeClass::Compact {
            build_list_detail_compact(selection, list, detail)
        } else {
            build_list_detail_wide(
                selection,
                list,
                detail,
                placeholder,
                width,
                min_width,
                max_width,
            )
        }
    }
}

/// Regular / Expanded: list pane beside the selected item's detail.
fn build_list_detail_wide(
    selection: Signal<Option<u64>>,
    list: View,
    detail: Rc<dyn Fn(u64) -> View>,
    placeholder: Option<View>,
    width: Signal<f32>,
    min_width: f32,
    max_width: f32,
) -> View {
    let detail = match selection.get() {
        Some(id) => (detail)(id),
        None => placeholder.unwrap_or_else(|| empty_state("Nothing selected").build()),
    };
    split_view(fill(list), fill(detail))
        .first_size(&width)
        .min_first(min_width)
        .max_first(max_width)
        .build()
}

/// Compact: the list fills the screen; a selection slides its detail in over
/// it, and a back request slides back to the list.
fn build_list_detail_compact(
    selection: Signal<Option<u64>>,
    list: View,
    detail: Rc<dyn Fn(u64) -> View>,
) -> View {
    let child = match selection.get() {
        Some(id) => {
            // The detail owns a back-request scope: a platform back / Escape
            // clears the selection (returning to the list) and consumes the
            // request; with nothing selected it declines so an enclosing
            // scope can take it.
            let sel = selection.clone();
            let back = BackHandlerRegistration::new(move || {
                if sel.get().is_some() {
                    sel.set(None);
                    true
                } else {
                    false
                }
            });
            let bg = ThemeContext::current_theme().colors().background;
            fill((detail)(id))
                .key("ld-detail")
                .with_style(move |s| s.background(bg))
                .user_data(back)
        }
        None => fill(list).key("ld-list"),
    };

    // `animate_children` reconciles the single keyed child across the swap:
    // the outgoing pane slides out and the incoming one slides in, the
    // drill-down feel without a navigation stack.
    let motion = crate::theme::ThemeContext::current_theme()
        .motion_profile()
        .transition();
    View::new()
        .key("ld-compact")
        .style(Style::new().width_percent(100.0).height_percent(100.0))
        .animate_children(ChildAnimation::slide(Edge::Right, 48.0).spring(motion))
        .child(child)
}

impl From<ListDetail> for View {
    fn from(layout: ListDetail) -> Self {
        layout.build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_gives_its_content_a_bounded_height() {
        // page() fills the window, so its content area is height-bounded — a
        // fill-mode child (a list, a scroll view) stretches to it. Without the
        // inner's flex_grow the content column was content-sized and a fill list
        // collapsed to ~one row; this guards that.
        use lumina::{TextMeasurer, ViewTree};
        struct M;
        impl TextMeasurer for M {
            fn measure_text(
                &mut self,
                t: &str,
                fs: f32,
                lh: f32,
                _: Option<f32>,
                _: Option<u16>,
                _: Option<&str>,
            ) -> (f32, f32) {
                (t.len() as f32 * fs * 0.6, lh)
            }
        }
        let items: Vec<crate::ListItem<String>> = (0..50)
            .map(|i| crate::ListItem::new(i, format!("row {i}")))
            .collect();
        let list = crate::ListState::new();
        let view = page(
            crate::list_view(&list, items, |d, _| View::new().text(d.clone()))
                .key("list")
                .build(),
        )
        .build();
        let mut tree = ViewTree::new(view).unwrap();
        tree.compute_layout_with_text(400.0, 800.0, &mut M).unwrap();
        let height = tree
            .view_by_key("list")
            .map(|(_, r)| r.height)
            .expect("the list is in the tree");
        assert!(
            height > 600.0,
            "a fill list in page() should fill the bounded height, got {height}"
        );
    }

    /// Content taller than the window keeps its height and scrolls; the
    /// viewport reports the full extent for the scroll physics to run on.
    #[test]
    fn page_scrolls_content_taller_than_the_window() {
        use lumina::ViewTree;
        let body = View::new()
            .key("body")
            .style(Style::new().height(2000.0).flex_shrink(0.0));
        let view = page(body).build();
        let mut tree = ViewTree::new(view).unwrap();
        tree.compute_layout(400.0, 800.0).unwrap();
        let (_, body) = tree.view_by_key("body").expect("body is in the tree");
        assert_eq!(body.height, 2000.0, "the body is not compressed");
        let (_, extent) = tree
            .content_size_by_key(&page_viewport_key(&tree))
            .expect("the viewport reports a content size");
        assert!(
            extent >= 2000.0,
            "scroll extent covers the body, got {extent}"
        );
    }

    /// A fixed page keeps one viewport: the content column is compressed to
    /// the window (the engine's layout lint reports it in debug builds).
    #[test]
    fn fixed_page_keeps_one_viewport() {
        use lumina::ViewTree;
        let body = View::new()
            .key("body")
            .style(Style::new().height(2000.0).flex_shrink(0.0));
        let view = page(body).fixed().build();
        let mut tree = ViewTree::new(view).unwrap();
        tree.compute_layout(400.0, 800.0).unwrap();
        let inner = tree
            .get_bounds(tree.root().child_views()[0].id())
            .expect("inner bounds");
        assert_eq!(inner.height, 800.0, "the inner is held to the window");
    }

    #[test]
    fn scrolling_page_centers_symmetrically_across_overlay_and_classic_themes() {
        use crate::theme::{FrostedTheme, Theme, VistaTheme};
        use lumina::ViewTree;

        struct ThemeReset;
        impl Drop for ThemeReset {
            fn drop(&mut self) {
                ThemeContext::set_current(ThemeContext::system());
            }
        }
        let _guard = ThemeReset;

        let measure = |width: f32, max_width: f32, fixed: bool| -> lumina::Rect {
            let block = View::new()
                .key("centered-block")
                .style(Style::new().height(1200.0));
            let builder = page(block).max_width(max_width);
            let view = if fixed {
                builder.fixed().build()
            } else {
                builder.build()
            };
            let mut tree = ViewTree::new(view).expect("tree");
            tree.compute_layout(width, 400.0).expect("layout");
            tree.view_by_key("centered-block")
                .expect("block laid out")
                .1
        };

        // Overlay theme (Frosted, auto_hide: true): scrolling page matches
        // fixed page pixel-for-pixel both above and below max_width.
        ThemeContext::set_current(ThemeContext::new(FrostedTheme::new(), FrostedTheme::new()));
        for (w, cap) in [(800.0, 400.0), (390.0, 580.0)] {
            let scrolled = measure(w, cap, false);
            let fixed = measure(w, cap, true);
            assert!(
                (scrolled.x - fixed.x).abs() < 0.5 && (scrolled.width - fixed.width).abs() < 0.5,
                "overlay theme at w={w}, cap={cap}: scrolling {:?} must match fixed {:?}",
                scrolled,
                fixed
            );
            let right_margin = w - (scrolled.x + scrolled.width);
            assert!(
                (scrolled.x - right_margin).abs() < 0.5,
                "overlay theme at w={w}: left ({}) must equal right ({right_margin})",
                scrolled.x
            );
        }

        // Classic always-visible theme (Vista, auto_hide: false, 19px opaque track):
        // symmetric gutters keep content dead-center above and below max_width,
        // and below max_width the card clears the 19px track on the right.
        let vista = VistaTheme::new();
        let vista_sv = crate::widgets::ScrollbarConfig::from_theme(&vista);
        let vista_gutter = vista_sv.width + vista_sv.padding * 2.0;
        let vista_pad = vista.spacing().lg * vista.density().scale;
        ThemeContext::set_current(ThemeContext::new(vista.clone(), vista));

        let wide = measure(800.0, 400.0, false);
        let wide_right = 800.0 - (wide.x + wide.width);
        assert!(
            (wide.x - wide_right).abs() < 0.5,
            "classic theme wide: left ({}) must equal right ({wide_right})",
            wide.x
        );
        assert!(
            (wide.x - (200.0 + vista_pad)).abs() < 0.5,
            "classic theme wide: inner stays at (800 - 400)/2 + pad"
        );

        let narrow = measure(360.0, 580.0, false);
        let narrow_right = 360.0 - (narrow.x + narrow.width);
        assert!(
            (narrow.x - narrow_right).abs() < 0.5,
            "classic theme narrow: left ({}) must equal right ({narrow_right})",
            narrow.x
        );
        assert!(
            narrow_right >= vista_gutter + vista_pad - 0.5,
            "classic theme narrow: right margin ({narrow_right}) clears scrollbar gutter ({vista_gutter}) + page pad ({vista_pad})"
        );
    }

    /// The key of the page's scroll viewport in a laid-out tree.
    fn page_viewport_key(tree: &lumina::ViewTree) -> String {
        fn walk(view: &View, out: &mut Option<String>) {
            if let Some(key) = view.get_key()
                && key.ends_with("-scroll-viewport")
            {
                *out = Some(key.to_string());
                return;
            }
            for child in view.child_views() {
                walk(child, out);
            }
        }
        let mut found = None;
        walk(tree.root(), &mut found);
        found.expect("a page has one scroll viewport")
    }

    /// A form taller than its rows, as when it is a window's root, keeps each
    /// row at its content height: the second field follows the first, and a
    /// caption is laid out level with the field it names.
    #[test]
    fn a_tall_form_keeps_its_rows_at_content_height() {
        use lumina::ViewTree;
        let field = |key: &'static str| View::new().key(key).style(Style::new().height(30.0));
        let form = form()
            .field("Name", field("a"))
            .field("Email", field("b"))
            .build()
            .with_style(|s| s.height(600.0));
        let mut tree = ViewTree::new(form).unwrap();
        tree.compute_layout(800.0, 600.0).unwrap();

        let (_, a) = tree.view_by_key("a").expect("first field");
        let (_, b) = tree.view_by_key("b").expect("second field");
        assert!(
            b.y < a.y + a.height + 30.0,
            "the second row follows the first: a ends at {}, b starts at {}",
            a.y + a.height,
            b.y
        );
        let caption = tree.root().child_views()[0].id();
        let caption = tree.get_bounds(caption).expect("caption bounds");
        assert_eq!(
            (caption.y, caption.height),
            (a.y, a.height),
            "the caption shares its field's row"
        );
    }

    /// A bare form owns its width: even under a parent that does not stretch
    /// its children, the `Fr` field column resolves against the form's full
    /// width instead of collapsing to zero.
    #[test]
    fn bare_form_owns_its_width() {
        use crate::{Viewport, viewport};
        use lumina::ViewTree;
        viewport().set(Viewport {
            width: 1200.0,
            height: 800.0,
        });
        let field = View::new().key("field").style(Style::new().height(20.0));
        let form = form().field("Name", field).build();
        viewport().set(Viewport::FALLBACK);
        let root = View::new()
            .style(
                Style::new()
                    .column()
                    .align(AlignItems::Start)
                    .width(800.0)
                    .height(600.0),
            )
            .child(form);
        let mut tree = ViewTree::new(root).unwrap();
        tree.compute_layout(800.0, 600.0).unwrap();
        let (_, field) = tree.view_by_key("field").expect("field is in the tree");
        assert!(
            field.width > 500.0,
            "the fr column took the free space, got {}",
            field.width
        );
    }

    #[test]
    fn page_builds_and_converts() {
        let _: View = page(View::new()).build();
        let _: View = page(View::new()).into();
    }

    #[test]
    fn default_max_width_is_applied() {
        // The default is the readable-measure cap; the setter overrides it.
        assert_eq!(page(View::new()).max_width, DEFAULT_MAX_WIDTH);
        assert_eq!(page(View::new()).max_width(720.0).max_width, 720.0);
    }

    #[test]
    fn form_accumulates_rows_and_columns() {
        let f = form()
            .field("Name", View::new())
            .section("Contact")
            .field("Email", View::new())
            .columns_when_wide(2);
        assert_eq!(f.rows.len(), 3);
        assert_eq!(f.columns_when_wide, 2);
        assert!(matches!(f.rows[0], FormRow::Field { .. }));
        assert!(matches!(f.rows[1], FormRow::Section(_)));
    }

    #[test]
    fn form_columns_clamp_to_at_least_one() {
        assert_eq!(form().columns_when_wide(0).columns_when_wide, 1);
        assert_eq!(form().columns_when_wide(3).columns_when_wide, 3);
    }

    #[test]
    fn form_builds_in_both_layouts() {
        use crate::{Viewport, viewport};

        // Compact stacks; wide grids. Both must build without panicking; the
        // visual tests check the structural difference.
        viewport().set(Viewport {
            width: 480.0,
            height: 800.0,
        });
        let _: View = form().field("Name", View::new()).build();

        viewport().set(Viewport {
            width: 1200.0,
            height: 800.0,
        });
        let _: View = form()
            .field("Name", View::new())
            .section("More")
            .field("Email", View::new())
            .columns_when_wide(2)
            .into();
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn sidebar_defaults_are_the_documented_widths() {
        let s = sidebar_layout(View::new, View::new());
        assert_eq!(s.width.get(), DEFAULT_SIDEBAR_WIDTH);
        assert_eq!(s.min_width, DEFAULT_MIN_SIDEBAR_WIDTH);
        assert_eq!(s.max_width, DEFAULT_MAX_SIDEBAR_WIDTH);
        assert!(s.open.get(), "sidebar defaults to shown");
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn sidebar_setters_bind_and_clamp() {
        let width = Signal::new(320.0);
        let open = Signal::new(false);
        let s = sidebar_layout(View::new, View::new())
            .sidebar_width(&width)
            .open(&open)
            .min_width(120.0)
            .max_width(500.0);
        // Bound signals are shared, not copied.
        width.set(300.0);
        assert_eq!(s.width.get(), 300.0);
        assert!(!s.open.get());
        assert_eq!(s.min_width, 120.0);
        assert_eq!(s.max_width, 500.0);

        // The uncontrolled initial width floors a negative to zero.
        let s2 = sidebar_layout(View::new, View::new()).initial_width(-40.0);
        assert_eq!(s2.width.get(), 0.0);
    }

    #[test]
    fn list_detail_defaults_and_setters() {
        let selection = Signal::new(Some(2u64));
        let ld = list_detail(&selection, View::new(), |_| View::new());
        assert_eq!(ld.width.get(), DEFAULT_SIDEBAR_WIDTH);
        assert_eq!(ld.min_width, DEFAULT_MIN_SIDEBAR_WIDTH);
        assert_eq!(ld.max_width, DEFAULT_MAX_SIDEBAR_WIDTH);
        // Bound selection is shared, not copied.
        selection.set(None);
        assert_eq!(ld.selection.get(), None);

        let ld = list_detail(&selection, View::new(), |_| View::new()).initial_list_width(-10.0);
        assert_eq!(ld.width.get(), 0.0, "negative initial width floors to zero");
    }

    #[test]
    fn list_detail_builds_across_breakpoints() {
        use crate::{Viewport, viewport};

        let selection = Signal::new(None::<u64>);
        let detail_runs = std::rc::Rc::new(std::cell::Cell::new(0));
        let make = || {
            let detail_runs = detail_runs.clone();
            list_detail(&selection, View::new(), move |_| {
                detail_runs.set(detail_runs.get() + 1);
                View::new()
            })
        };

        // Wide, nothing selected: the split shows the placeholder, no detail built.
        viewport().set(Viewport {
            width: 1000.0,
            height: 800.0,
        });
        let _: View = make().build();
        assert_eq!(detail_runs.get(), 0, "no detail built with no selection");

        // Wide, selected: the detail is built for the split's second pane.
        selection.set(Some(1));
        let before = detail_runs.get();
        let _: View = make().build();
        assert_eq!(detail_runs.get(), before + 1);

        // Compact, selected: the detail drills in.
        viewport().set(Viewport {
            width: 420.0,
            height: 800.0,
        });
        let _: View = make().into();

        viewport().set(Viewport::FALLBACK);
    }

    #[test]
    fn list_detail_compact_back_clears_selection() {
        use crate::{Viewport, dispatch_back, viewport};
        use lumina::ViewTree;

        viewport().set(Viewport {
            width: 420.0,
            height: 800.0,
        });
        let selection = Signal::new(Some(3u64));
        let view = list_detail(&selection, View::new(), |id| {
            View::new().text(format!("detail {id}"))
        })
        .build();

        let mut tree = ViewTree::new(view).expect("tree");
        // A back request reaches the detail's registered handler: it clears the
        // selection (drilling back to the list) and consumes the request.
        assert!(
            dispatch_back(&mut tree),
            "back consumed by the detail scope"
        );
        assert_eq!(selection.get(), None, "selection cleared");
        // With nothing selected the handler declines, so back would propagate to
        // an enclosing scope rather than being silently swallowed.
        assert!(
            !dispatch_back(&mut tree),
            "no selection → handler declines the request"
        );

        viewport().set(Viewport::FALLBACK);
    }

    #[cfg(feature = "overlays")]
    #[test]
    fn sidebar_builds_across_breakpoints() {
        use crate::{Viewport, viewport};

        // The sidebar factory must be callable more than once (docked build,
        // then Compact drawer), so a shared counter proves it isn't a one-shot.
        let builds = std::rc::Rc::new(std::cell::Cell::new(0));

        let make = || {
            let builds = builds.clone();
            sidebar_layout(
                move || {
                    builds.set(builds.get() + 1);
                    View::new()
                },
                View::new(),
            )
        };

        // Docked (Regular): a split with a visible sidebar.
        viewport().set(Viewport {
            width: 1000.0,
            height: 800.0,
        });
        let _: View = make().build();

        // Docked but hidden: main only, no sidebar built.
        let before = builds.get();
        viewport().set(Viewport {
            width: 1000.0,
            height: 800.0,
        });
        let _: View = make().initial_open(false).build();
        assert_eq!(builds.get(), before, "hidden docked sidebar isn't built");

        // Compact: a drawer over the main content.
        viewport().set(Viewport {
            width: 420.0,
            height: 800.0,
        });
        let _: View = make().into();
    }
}
