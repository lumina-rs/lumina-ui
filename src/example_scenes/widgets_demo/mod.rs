//! Scene for `examples/widgets_demo.rs` — the Lumina UI widget gallery.
//!
//! A [`NavigationStack`](crate::NavigationStack) over a gallery index and ten
//! section screens. The index is a responsive grid of section cards; opening
//! one drills into a [`page`](crate::page) of specimen cards, each pairing a
//! widget with the one line that says what it is for.
//!
//! The chrome is a nav bar (leading control, title, theme picker) shared by
//! every screen, a leading drawer that jumps between sections, and a
//! [`ToastHost`] layer at the root.

mod chrome;
mod controls;
mod data;
mod overlays;
mod structure;
mod typography;

use std::collections::HashSet;

use lumina::{Color, Signal, Style, View};

use super::themes::{THEME_COUNT, install_theme, next_theme_index, system_theme_index};
use crate::widgets::{
    CalendarState, CivilDate, ComboboxState, DatePickerState, ListState, NumberInputState,
    ScrollState, SelectionState, SortDirection, TextFieldState, TreeNode,
};
use crate::{
    DrawerEdge, Hsv, NavPath, NavTransition, NavigationStack, PresentExt, ToastHost, ToastLayerExt,
};

// =============================================================================
// Routes and the section catalog
// =============================================================================

/// A gallery destination.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Route {
    /// The index — every section as a card.
    Gallery,
    /// One section screen, by its index into [`SECTIONS`].
    Section(usize),
}

/// One gallery section: the screen title, the line the index card shows, and
/// the widget functions on display there.
pub struct Section {
    /// Screen and index-card title.
    pub title: &'static str,
    /// One-line description of what the section is for.
    pub blurb: &'static str,
    /// The widget functions the section puts on display.
    pub contents: &'static str,
}

/// The gallery's sections, in index order. [`Route::Section`] indexes this.
pub const SECTIONS: [Section; 10] = [
    Section {
        title: "Buttons & Actions",
        blurb: "Every variant of the thing users press, and the bars they live in.",
        contents: "Button · Icon Button · Toolbar · Status Bar",
    },
    Section {
        title: "Selection",
        blurb: "Binary and one-of-many state, bound straight to signals.",
        contents: "Toggle · Checkbox · Radio Group · Segmented Control · Slider",
    },
    Section {
        title: "Text & Numbers",
        blurb: "Typed input — single line, multi-line, and bounded numeric.",
        contents: "Text Input · Text Area · Number Input",
    },
    Section {
        title: "Pickers",
        blurb: "Choosing from a set, a calendar, or a continuum.",
        contents: "Select · Combobox · Date Picker · Calendar · Color Picker",
    },
    Section {
        title: "Navigation",
        blurb: "Moving between places: within a screen, and across a hierarchy.",
        contents: "Tabs · Breadcrumb · Menu Bar · Menu · Context Menu",
    },
    Section {
        title: "Feedback",
        blurb: "What just happened, what is happening, and what is not there yet.",
        contents: "Toast · Progress Bar · Spinner · Badge · Skeleton · Empty State",
    },
    Section {
        title: "Data",
        blurb: "Rows, hierarchies, and long lists that stay smooth at scale.",
        contents: "Table · Tree View · List View",
    },
    Section {
        title: "Surfaces",
        blurb: "The structures content sits in, from one panel to a whole page.",
        contents: "Panel · Split View · Divider · Disclosure · Form · Page",
    },
    Section {
        title: "Overlays",
        blurb: "Anything that layers over the page and takes focus with it.",
        contents: "Dialog · Popover · Tooltip · Sheet · Drawer",
    },
    Section {
        title: "Typography",
        blurb: "The theme's type ramp: every tier, and the presets written in it.",
        contents: "Display · Title · Heading · Body · Caption",
    },
];

/// The title shown for a route in the nav bar and announced by a screen reader.
pub fn route_title(route: &Route) -> String {
    match route {
        Route::Gallery => "Widget Gallery".to_string(),
        Route::Section(index) => SECTIONS
            .get(*index)
            .map(|s| s.title.to_string())
            .unwrap_or_default(),
    }
}

// =============================================================================
// State
// =============================================================================

/// Sample tree data for the Data section's tree view.
pub fn sample_tree() -> Vec<TreeNode<String>> {
    vec![
        TreeNode::new(0, "src".to_string()).children(vec![
            TreeNode::new(1, "widgets".to_string()).children(vec![
                TreeNode::leaf(2, "button.rs".to_string()),
                TreeNode::leaf(3, "tabs.rs".to_string()),
                TreeNode::leaf(4, "select.rs".to_string()),
                TreeNode::leaf(5, "toast.rs".to_string()),
                TreeNode::leaf(6, "tree_view.rs".to_string()),
                TreeNode::leaf(7, "color_picker.rs".to_string()),
            ]),
            TreeNode::new(8, "theme".to_string()).children(vec![
                TreeNode::leaf(9, "frosted.rs".to_string()),
                TreeNode::leaf(10, "obsidian.rs".to_string()),
            ]),
            TreeNode::leaf(11, "lib.rs".to_string()),
        ]),
        TreeNode::new(12, "examples".to_string())
            .children(vec![TreeNode::leaf(13, "widgets_demo.rs".to_string())]),
    ]
}

/// Every piece of state the gallery binds to.
///
/// All fields are shared handles (signals, field states, the nav path, the
/// toast host), so cloning the struct clones the handles, not the state —
/// which is how each screen builder gets an owned `'static` copy.
#[derive(Clone)]
pub struct WidgetsDemoState {
    /// The screen stack, rooted at [`Route::Gallery`].
    pub nav: NavPath<Route>,
    /// Selected theme, in the shape the nav bar's `select` holds it.
    pub theme_choice: Signal<Option<usize>>,
    /// Whether the nav bar's theme picker is open.
    pub theme_open: Signal<bool>,
    /// Whether the section drawer is open.
    pub menu_open: Signal<bool>,
    /// The root toast layer the Feedback section posts into.
    pub toasts: ToastHost,

    /// Last action taken in the Buttons section, echoed under the specimens.
    pub last_action: Signal<String>,

    /// Wi-Fi toggle.
    pub toggle_wifi: Signal<bool>,
    /// AirDrop toggle.
    pub toggle_airdrop: Signal<bool>,
    /// Notifications toggle.
    pub toggle_notifications: Signal<bool>,
    /// Checkbox: accept terms.
    pub check_agree: Signal<bool>,
    /// Checkbox: newsletter.
    pub check_newsletter: Signal<bool>,
    /// Checkbox: stay signed in.
    pub check_remember: Signal<bool>,
    /// Vertical radio group selection.
    pub radio_selection: Signal<usize>,
    /// Horizontal radio group selection.
    pub radio_horizontal: Signal<usize>,
    /// Slider value.
    pub volume: Signal<f32>,

    /// Single-line text field.
    pub name_field: TextFieldState,
    /// Search field with a leading icon.
    pub search_field: TextFieldState,
    /// Password field.
    pub password_field: TextFieldState,
    /// Whether the password field shows its text.
    pub password_shown: Signal<bool>,
    /// Multi-line text area.
    pub text_area_state: TextFieldState,
    /// Height the user dragged the text area to; `None` until they do.
    pub text_area_height: Signal<Option<f32>>,
    /// Number input over a wide range.
    pub number_value: NumberInputState,
    /// Number input over a small integer range.
    pub number_quantity: NumberInputState,
    /// Percentage number input supporting hover scroll-to-step (`ScrollToStep::Always`).
    pub number_percentage: NumberInputState,

    /// Size `select` selection.
    pub selected_size: Signal<Option<usize>>,
    /// Color `select` selection.
    pub selected_color: Signal<Option<usize>>,
    /// Size `select` open state.
    pub size_open: Signal<bool>,
    /// Color `select` open state.
    pub color_open: Signal<bool>,
    /// Color picker hue/saturation/value.
    pub picker_hsv: Signal<Hsv>,
    /// Color the picker last resolved to.
    pub picker_color: Signal<Color>,
    /// Editable date picker state.
    pub date_editable: DatePickerState,
    /// Button-only date picker state.
    pub date_trigger: DatePickerState,
    /// Disabled date picker state.
    pub date_disabled: DatePickerState,
    /// Inline range calendar state.
    pub calendar_range: CalendarState,
    /// Searchable language combobox state.
    pub combobox_lang: ComboboxState,
    /// Rich region combobox state (with custom entry).
    pub combobox_region: ComboboxState,
    /// Disabled combobox state.
    pub combobox_disabled: ComboboxState,
    /// Multi-select skills combobox state (single-line +N overflow).
    pub combobox_skills: crate::widgets::MultiComboboxState,
    /// Multi-select tags combobox state (wrapping chips + custom entry).
    pub combobox_tags: crate::widgets::MultiComboboxState,

    /// Active tab in the Navigation section's tab specimen.
    pub demo_tab: Signal<usize>,
    /// Depth the breadcrumb specimen is showing.
    pub crumb_depth: Signal<usize>,
    /// Toggle states for the Navigation section's menu specimens.
    pub menu_sidebar: Signal<bool>,
    /// Toggle state for `View → Toolbar` in the menu bar specimen.
    pub menu_toolbar: Signal<bool>,
    /// Toggle state for `View → Status Bar` in the menu bar specimen.
    pub menu_status_bar: Signal<bool>,
    /// Toggle state for `Format → Bold` in the menu specimens.
    pub menu_bold: Signal<bool>,
    /// Toggle state for `Format → Italic` in the menu specimens.
    pub menu_italic: Signal<bool>,
    /// Toggle state for `Format → Underline` in the menu specimens.
    pub menu_underline: Signal<bool>,
    /// Keyboard/hover selection state for the standalone menu specimen.
    pub standalone_menu_selected: Signal<Option<usize>>,

    /// Which of the four static toast cards have been dismissed.
    pub dismissed_toasts: Signal<[bool; 4]>,
    /// Progress bar value.
    pub progress_value: Signal<f32>,
    /// Selected filter chip in the Feedback section.
    pub chip_selection: Signal<usize>,
    /// Whether the Feedback section shows loaded content or its skeleton.
    pub content_loaded: Signal<bool>,

    /// Tree view expanded node ids.
    pub tree_expanded: Signal<HashSet<u64>>,
    /// Tree view selected node id.
    pub tree_selected: Signal<Option<u64>>,
    /// Table row selection.
    pub table_selection: Signal<SelectionState>,
    /// Table scroll offset.
    pub table_scroll: Signal<ScrollState>,
    /// Table sort column.
    pub table_sort_col: Signal<Option<usize>>,
    /// Table sort direction.
    pub table_sort_dir: Signal<Option<SortDirection>>,
    /// Table column widths.
    pub table_col_widths: Signal<Vec<f32>>,
    /// List view state: scroll and selection.
    pub list: ListState,

    /// Horizontal split ratio.
    pub split_ratio: Signal<f32>,
    /// Vertical split ratio, inside the horizontal split's second pane.
    pub split_v_ratio: Signal<f32>,
    /// Disclosure specimen: the group that starts open.
    pub disclosure_details: Signal<bool>,
    /// Disclosure specimen: the group that starts closed.
    pub disclosure_advanced: Signal<bool>,
    /// Form specimen: given name.
    pub form_first: TextFieldState,
    /// Form specimen: family name.
    pub form_last: TextFieldState,
    /// Form specimen: email.
    pub form_email: TextFieldState,

    /// Confirm dialog visibility.
    pub show_confirm: Signal<bool>,
    /// Destructive dialog visibility.
    pub show_danger: Signal<bool>,
    /// Alert dialog visibility.
    pub show_alert: Signal<bool>,
    /// Input dialog visibility.
    pub show_input: Signal<bool>,
    /// Input dialog's text state.
    pub dialog_input_state: TextFieldState,
    /// Popover visibility.
    pub show_popover: Signal<bool>,
    /// Bottom sheet visibility.
    pub show_sheet: Signal<bool>,
}

impl Default for WidgetsDemoState {
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetsDemoState {
    /// Creates the gallery's state, seeded so every screen has something to show.
    pub fn new() -> Self {
        let expanded: HashSet<u64> = [0, 1, 8, 12].into_iter().collect();
        let today = CivilDate::today_utc();
        let range_end = today.add_days(6).unwrap_or(today);

        Self {
            nav: NavPath::new(Route::Gallery),
            theme_choice: Signal::new(Some(system_theme_index())),
            theme_open: Signal::new(false),
            menu_open: Signal::new(false),
            toasts: ToastHost::new(),

            last_action: Signal::new(String::new()),

            toggle_wifi: Signal::new(true),
            toggle_airdrop: Signal::new(false),
            toggle_notifications: Signal::new(true),
            check_agree: Signal::new(false),
            check_newsletter: Signal::new(true),
            check_remember: Signal::new(true),
            radio_selection: Signal::new(0),
            radio_horizontal: Signal::new(1),
            volume: Signal::new(70.0),

            name_field: TextFieldState::new(""),
            search_field: TextFieldState::new(""),
            password_field: TextFieldState::new(""),
            password_shown: Signal::new(false),
            text_area_state: TextFieldState::new(
                "Multi-line editing with selection, word motion, and IME.\n\nType here.",
            ),
            text_area_height: Signal::new(None),
            number_value: NumberInputState::new(72.0),
            number_quantity: NumberInputState::new(1.0),
            number_percentage: NumberInputState::new(50.0),

            selected_size: Signal::new(Some(1)),
            selected_color: Signal::new(None),
            size_open: Signal::new(false),
            color_open: Signal::new(false),
            picker_hsv: Signal::new(Hsv::from_color(Color::srgb(0.0, 0.4, 1.0))),
            picker_color: Signal::new(Color::srgb(0.0, 0.4, 1.0)),
            date_editable: DatePickerState::new(Some(today)),
            date_trigger: DatePickerState::new(today.add_days(7)),
            date_disabled: DatePickerState::new(Some(today)),
            calendar_range: CalendarState::range(Some(today), Some(range_end)),
            combobox_lang: ComboboxState::new(Some(0)),
            combobox_region: ComboboxState::new(Some(3)),
            combobox_disabled: ComboboxState::new(Some(1)),
            combobox_skills: crate::widgets::MultiComboboxState::new([0, 1, 2]),
            combobox_tags: crate::widgets::MultiComboboxState::new([0, 3]),

            demo_tab: Signal::new(1),
            crumb_depth: Signal::new(5),
            menu_sidebar: Signal::new(true),
            menu_toolbar: Signal::new(true),
            menu_status_bar: Signal::new(false),
            menu_bold: Signal::new(true),
            menu_italic: Signal::new(false),
            menu_underline: Signal::new(false),
            standalone_menu_selected: Signal::new(Some(6)),

            dismissed_toasts: Signal::new([false; 4]),
            progress_value: Signal::new(0.65),
            chip_selection: Signal::new(0),
            content_loaded: Signal::new(false),

            tree_expanded: Signal::new(expanded),
            tree_selected: Signal::new(None),
            table_selection: Signal::new(SelectionState::new()),
            table_scroll: Signal::new(ScrollState::new()),
            table_sort_col: Signal::new(None),
            table_sort_dir: Signal::new(None),
            table_col_widths: Signal::new(vec![160.0, 120.0, 130.0, 100.0]),
            list: ListState::with_selected(2),

            split_ratio: Signal::new(0.32),
            split_v_ratio: Signal::new(0.6),
            disclosure_details: Signal::new(true),
            disclosure_advanced: Signal::new(false),
            form_first: TextFieldState::new(""),
            form_last: TextFieldState::new(""),
            form_email: TextFieldState::new(""),

            show_confirm: Signal::new(false),
            show_danger: Signal::new(false),
            show_alert: Signal::new(false),
            show_input: Signal::new(false),
            dialog_input_state: TextFieldState::new("untitled.rs"),
            show_popover: Signal::new(false),
            show_sheet: Signal::new(false),
        }
    }

    /// The theme index the picker currently holds.
    pub fn theme_index(&self) -> usize {
        self.theme_choice.get().unwrap_or(1).min(THEME_COUNT - 1)
    }

    /// Installs the ambient theme matching the picker's current choice.
    pub fn apply_theme(&self) {
        let idx = self
            .theme_choice
            .get_untracked()
            .unwrap_or(1)
            .min(THEME_COUNT - 1);
        install_theme(idx);
    }

    /// Selects and installs the theme at `index` in one atomic transaction.
    pub fn set_theme(&self, index: usize) {
        let clamped = index.min(THEME_COUNT - 1);
        lumina::batch(|| {
            install_theme(clamped);
            self.theme_choice.set(Some(clamped));
        });
    }

    /// Advances to the next theme, wrapping — what ⌘/Ctrl-D is bound to.
    pub fn cycle_theme(&self) {
        let current = self
            .theme_choice
            .get_untracked()
            .unwrap_or(1)
            .min(THEME_COUNT - 1);
        self.set_theme(next_theme_index(current));
    }
}

// =============================================================================
// Scene
// =============================================================================

/// Builds the gallery: the navigation stack, the section drawer wrapped around
/// it, and the toast layer over both.
pub fn scene(state: &WidgetsDemoState, theme_index: usize) -> View {
    let stack = NavigationStack::new(&state.nav)
        // Wider than the 20 px default so the back-swipe clears the OS gesture
        // zone on a touch screen.
        .back_swipe_edge_width(48.0)
        .destination({
            let state = state.clone();
            move |route, _scope| match route {
                Route::Gallery => chrome::gallery_screen(&state, theme_index),
                Route::Section(index) => chrome::section_screen(&state, *index, theme_index),
            }
        })
        // Drilling in or back out slides; moving sideways between two sections
        // (the pager, the drawer) cross-fades.
        .transition_for(|from, to| match (from, to) {
            (Route::Section(_), Route::Section(_)) => NavTransition::Fade,
            _ => NavTransition::SlidePush,
        })
        .screen_label(route_title)
        .build();

    // The drawer wraps the stack from outside, so the two leading-edge
    // gestures sort themselves out: back-swipe wherever a pop exists, drawer
    // at the navigation root.
    let shell = stack
        .drawer(DrawerEdge::Leading, &state.menu_open, {
            let state = state.clone();
            move || chrome::sections_drawer(&state)
        })
        .toasts(&state.toasts);

    // The Glass wallpaper belongs to each screen, not to the root: screens
    // are opaque so a navigation transition can slide one over the other.
    View::new()
        .style(Style::new().column().width_percent(100.0).flex_grow(1.0))
        .child(shell)
}

/// Builds the body of one section screen — the specimen cards, without chrome.
pub(crate) fn section_body(state: &WidgetsDemoState, index: usize) -> View {
    match index {
        0 => controls::buttons(state),
        1 => controls::selection(state),
        2 => controls::text_and_numbers(state),
        3 => controls::pickers(state),
        4 => structure::navigation(state),
        5 => data::feedback(state),
        6 => data::data(state),
        7 => structure::surfaces(state),
        8 => overlays::overlays(state),
        9 => typography::typography(state),
        _ => View::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumina::{TextMeasurer, ViewTree};

    /// Proportional-ish measurement so wrapped captions produce realistic
    /// heights without pulling a font stack into the test.
    struct Measurer;

    impl TextMeasurer for Measurer {
        fn measure_text(
            &mut self,
            text: &str,
            font_size: f32,
            line_height: f32,
            max_width: Option<f32>,
            _weight: Option<u16>,
            _family: Option<&str>,
        ) -> (f32, f32) {
            let width = text.chars().count() as f32 * font_size * 0.55;
            match max_width {
                Some(max) if max > 0.0 && width > max => (max, line_height * (width / max).ceil()),
                Some(max) if max <= 0.0 => (font_size * 0.55, line_height),
                _ => (width, line_height),
            }
        }
    }

    fn lay_out(view: View) -> ViewTree {
        let mut tree = ViewTree::new(crate::app_root(view, None)).expect("the scene builds a tree");
        tree.compute_layout_with_text(1024.0, 720.0, &mut Measurer)
            .expect("the scene lays out");
        tree
    }

    #[test]
    fn nav_bar_hairline_sits_flush_against_bar_and_body() {
        let state = WidgetsDemoState::new();
        for theme_index in 0..THEME_COUNT {
            let tree = lay_out(scene(&state, theme_index));
            let row_id = tree
                .find_view_by_key("gallery-nav-bar-row")
                .expect("nav bar row");
            let div_id = tree
                .find_view_by_key("gallery-nav-bar-divider")
                .expect("nav bar divider");
            let nav_id = tree.find_view_by_key("gallery-nav-bar").expect("nav bar");
            let row_b = tree.get_bounds(row_id).expect("nav bar row bounds");
            let div_b = tree.get_bounds(div_id).expect("nav bar divider bounds");
            let nav_b = tree.get_bounds(nav_id).expect("nav bar bounds");

            assert!(
                div_b.height >= 1.0,
                "theme {theme_index}: nav bar divider collapsed (h={})",
                div_b.height
            );
            assert!(
                (div_b.y - row_b.bottom()).abs() < 0.5,
                "theme {theme_index}: nav bar divider must sit flush against bar (gap={})",
                div_b.y - row_b.bottom()
            );
            assert!(
                (nav_b.bottom() - div_b.bottom()).abs() < 0.5,
                "theme {theme_index}: nav bar wrapper must end at its divider"
            );
        }
    }

    #[test]
    fn gallery_scroll_viewport_reaches_nav_bar_and_window_bottom() {
        fn collect_scroll_viewports(view: &View, out: &mut Vec<String>) {
            if let Some(key) = view.get_key()
                && key.ends_with("-scroll-viewport")
            {
                out.push(key.to_string());
            }
            for child in view.child_views() {
                collect_scroll_viewports(child, out);
            }
        }

        let state = WidgetsDemoState::new();
        let tree = lay_out(scene(&state, 1));
        let mut viewports = Vec::new();
        collect_scroll_viewports(tree.root(), &mut viewports);
        assert_eq!(
            viewports.len(),
            1,
            "gallery screen must not nest a second scroll view inside page(): {viewports:?}"
        );
        let vp_key = &viewports[0];
        let nav_b = tree
            .get_bounds(tree.find_view_by_key("gallery-nav-bar").expect("nav bar"))
            .expect("nav bar bounds");
        let (_, vp_b) = tree.view_by_key(vp_key).expect("scroll viewport bounds");
        assert!(
            (vp_b.y - nav_b.bottom()).abs() < 0.5,
            "scroll viewport top ({}) must sit flush under nav bar ({})",
            vp_b.y,
            nav_b.bottom()
        );
        assert!(
            (vp_b.bottom() - 720.0).abs() < 0.5,
            "scroll viewport bottom ({}) must reach window bottom (720.0)",
            vp_b.bottom()
        );
        let (_, content_h) = tree
            .content_size_by_key(vp_key)
            .expect("scroll viewport reports content size");
        assert!(
            content_h > vp_b.height,
            "gallery cards should overflow the viewport ({content_h} <= {})",
            vp_b.height
        );
    }

    #[test]
    fn every_section_builds_and_lays_out() {
        let state = WidgetsDemoState::new();
        for index in 0..SECTIONS.len() {
            state.nav.pop_to_root();
            state.nav.push(Route::Section(index));
            lay_out(scene(&state, 1));
        }
    }

    #[test]
    fn every_theme_builds_the_index() {
        let state = WidgetsDemoState::new();
        for theme_index in 0..THEME_COUNT {
            lay_out(scene(&state, theme_index));
        }
    }

    #[test]
    fn section_routes_cover_the_catalog() {
        // `section_body` matches on the index, so a section added to SECTIONS
        // without a body arm would silently render an empty screen.
        let state = WidgetsDemoState::new();
        for (index, meta) in SECTIONS.iter().enumerate() {
            assert!(
                !section_body(&state, index).child_views().is_empty(),
                "section {index} ({}) has no body",
                meta.title
            );
        }
    }

    #[test]
    fn theme_choice_round_trips_through_the_cycle() {
        let state = WidgetsDemoState::new();
        let start = state.theme_index();
        for _ in 0..THEME_COUNT {
            state.cycle_theme();
        }
        assert_eq!(
            state.theme_index(),
            start,
            "cycling wraps to where it began"
        );
    }
}
