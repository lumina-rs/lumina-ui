//! Every widget says what it is.
//!
//! A screen reader announces a control by its role before anything else: it is
//! how a reader tells a list from a table, a switch from a checkbox, and a
//! surface that has taken over the screen from one that has not. Which role
//! each widget takes, and why, is argued in lumina
//! `docs/reference/ACCESSIBILITY_ROLES.md`.
//!
//! Roles are asserted on a laid-out tree — overlay roles through the real
//! resolver — because that is the shape the accessibility bridge walks.

use lumina::a11y::{AccessibilityAttrs, Live, Role};
use lumina::layout::TextMeasurer;
use lumina::{Signal, Style, View, ViewTree};
use lumina_ui::overlay::{
    DrawerEdge, Dropdown, Modal, OverlayLayer, Presentation, Presented, StandardResolver,
    ToastLayerExt,
};

/// The attributes of the first view with `role`, in a laid-out tree.
#[track_caller]
fn published(view: View, role: Role) -> AccessibilityAttrs {
    let mut tree = ViewTree::new(view).expect("widget builds a tree");
    tree.compute_layout(400.0, 300.0).expect("layout succeeds");
    find(&tree, role).unwrap_or_else(|| panic!("no view with role {role:?}"))
}

/// The attributes of the first view with `role` in an already-laid-out tree.
fn find(tree: &ViewTree, role: Role) -> Option<AccessibilityAttrs> {
    let mut found = None;
    tree.for_each_view(|v| {
        if found.is_none() && v.a11y().role == role {
            found = Some(v.a11y().clone());
        }
    });
    found
}

/// Deterministic measurer: only overlay *resolution* is under test here, and
/// it runs on the text-measuring layout path.
struct Measurer;
impl TextMeasurer for Measurer {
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

/// Lays a root out with overlays resolved, as the app runner does, and returns
/// what the one resolved layer publishes.
#[track_caller]
fn overlay(root: View) -> Vec<AccessibilityAttrs> {
    let mut tree = ViewTree::new(root).expect("builds a tree");
    tree.set_overlay_resolver(Some(Box::new(StandardResolver::new())));
    let mut m = Measurer;
    let mut measurer: &mut dyn TextMeasurer = &mut m;
    tree.compute_layout_with_text(600.0, 400.0, &mut measurer)
        .expect("layout succeeds");
    let layer: &OverlayLayer = tree.overlays().next().expect("one layer resolves");
    let mut attrs = Vec::new();
    layer.tree.for_each_view(|v| attrs.push(v.a11y().clone()));
    attrs
}

fn roles(attrs: &[AccessibilityAttrs]) -> Vec<Role> {
    attrs.iter().map(|a| a.role).collect()
}

/// A root wide enough to lay an overlay's trigger out in.
fn page(child: View) -> View {
    View::new()
        .style(Style::new().width(600.0).height(400.0))
        .child(child)
}

fn panel() -> View {
    View::new().style(Style::new().width(200.0).height(120.0))
}

// =============================================================================
// Overlays
// =============================================================================

/// A modal traps focus and takes the screen: that is what a dialog is, and a
/// reader who lands in one must be told so.
#[test]
fn a_modal_is_a_dialog() {
    let open = Signal::new(true);
    let published = overlay(page(Modal::new(&open).content(panel).build()));
    assert!(roles(&published).contains(&Role::Dialog));
}

/// Content that has already said what it is keeps it — a `dialog()` names
/// itself, and a second role over the top is a second way to get it wrong.
#[test]
fn a_modal_keeps_the_role_its_content_declares() {
    let open = Signal::new(true);
    let published = overlay(page(
        Modal::new(&open)
            .content(|| View::new().role(Role::Alert).label("Disk full"))
            .build(),
    ));
    let roles = roles(&published);
    assert!(roles.contains(&Role::Alert));
    assert!(!roles.contains(&Role::Dialog));
}

/// A dialog is named by its content, so labelling the content is all a caller
/// has to know.
#[test]
fn a_modal_is_named_by_its_content() {
    let open = Signal::new(true);
    let published = overlay(page(
        Modal::new(&open)
            .content(|| panel().label("Preferences"))
            .build(),
    ));
    let dialog = published
        .iter()
        .find(|a| a.role == Role::Dialog)
        .expect("the modal publishes a dialog");
    assert_eq!(dialog.label.as_deref(), Some("Preferences"));
}

/// A sheet, a drawer and a fullscreen cover take over interaction the same way
/// a modal does.
#[test]
fn every_presentation_is_a_dialog() {
    for presentation in [
        Presentation::sheet(),
        Presentation::drawer(DrawerEdge::Leading, 280.0),
        Presentation::fullscreen(),
    ] {
        let open = Signal::new(true);
        let published = overlay(page(
            Presented::new(&open)
                .presentation(presentation.clone())
                .content(panel)
                .build(),
        ));
        assert!(
            roles(&published).contains(&Role::Dialog),
            "{presentation:?} publishes no dialog"
        );
    }
}

/// A dropdown places its content; it is not a thing the reader reached. Its
/// content is the layer's own root — there is no wrapper node at all — so the
/// menu is what a reader lands on, with no container to step through first.
#[test]
fn a_dropdown_publishes_its_content_and_no_wrapper() {
    let open = Signal::new(true);
    let published = overlay(page(
        Dropdown::new(&open)
            .trigger(
                View::new()
                    .style(Style::new().width(80.0).height(30.0))
                    .role(Role::Button)
                    .label("Theme"),
            )
            .content(|| lumina_ui::menu(vec![lumina_ui::menu_item("Frosted").into()]).build())
            .build(),
    ));
    assert_eq!(
        published[0].role,
        Role::Menu,
        "the layer's root is the menu"
    );
    assert!(!roles(&published).contains(&Role::Dialog));
}

// =============================================================================
// Controls
// =============================================================================

/// A toggle's two states are on and off, not ticked and unticked. Both
/// vocabularies have a role for that, and it is audibly the right one.
#[test]
fn a_toggle_is_a_switch() {
    let on = Signal::new(true);
    let attrs = published(lumina_ui::toggle(&on, "Dark mode").build(), Role::Switch);
    assert_eq!(attrs.label.as_deref(), Some("Dark mode"));
    assert_eq!(attrs.checked, Some(true));
}

/// A select's trigger shows the current choice and opens the rest — a combo
/// box. `Menu` is the popup's role, not the trigger's.
#[test]
fn a_select_trigger_is_a_combo_box() {
    let chosen = Signal::new(Some(1usize));
    let open = Signal::new(false);
    let attrs = published(
        lumina_ui::widgets::select(&["Name", "Date"], &chosen, &open).build(),
        Role::ComboBox,
    );
    assert_eq!(
        attrs.value.as_deref(),
        Some("Date"),
        "the choice is the value"
    );
}

/// AccessKit announces a progress indicator with no numeric value as
/// indeterminate, which is what a spinner reports. It was published as an
/// image, which says nothing about waiting.
#[test]
fn a_spinner_is_indeterminate_progress() {
    let attrs = published(lumina_ui::widgets::spinner().build(), Role::ProgressBar);
    assert_eq!(attrs.label.as_deref(), Some("Loading"));
    assert_eq!(attrs.numeric_value, None, "no number means indeterminate");
}

/// A badge is a state that changes under the reader — an unread count, a build
/// going red — so it is announced when it does, and politely.
#[test]
fn a_badge_is_a_polite_status() {
    let attrs = published(lumina_ui::widgets::badge("3").build(), Role::Status);
    assert_eq!(attrs.label.as_deref(), Some("3"));
    assert_eq!(attrs.live, lumina::a11y::Live::Polite);
}

/// A strip of tabs is a tab list. `Navigation` is a landmark — a region of a
/// document, not a control.
#[test]
fn a_tab_strip_is_a_tab_list() {
    let active = Signal::new(0usize);
    let attrs = published(
        lumina_ui::tabs(&["First", "Second"], &active).build(),
        Role::TabList,
    );
    assert_eq!(attrs.label.as_deref(), Some("Tab navigation"));
}

/// Neither vocabulary has a two-axis control, so the pad stays a group and
/// says where its dot is. The name names; the value reports.
#[test]
fn an_xy_pad_reports_both_axes_in_its_value() {
    let x = Signal::new(0.25);
    let y = Signal::new(0.75);
    let attrs = published(
        lumina_ui::widgets::xy_pad(&x, &y).label("Balance").build(),
        Role::Group,
    );
    assert_eq!(attrs.label.as_deref(), Some("Balance"));
    assert_eq!(attrs.value.as_deref(), Some("x 0.25, y 0.75"));
}

/// The ellipsis stands for the levels that were dropped; "…" is not what a
/// reader needs to hear about them.
#[test]
fn a_breadcrumbs_ellipsis_says_how_many_levels_it_hides() {
    let trail = lumina_ui::widgets::breadcrumb(&["Home", "A", "B", "C", "Report"])
        .truncate(3)
        .build();
    let mut tree = ViewTree::new(trail).expect("builds a tree");
    tree.compute_layout(400.0, 60.0).expect("layout succeeds");

    let mut names = Vec::new();
    tree.for_each_view(|v| {
        if let Some(label) = v.a11y().label.as_deref() {
            names.push(label.to_owned());
        }
    });
    assert!(
        names.iter().any(|n| n == "3 more levels"),
        "the ellipsis is unnamed: {names:?}"
    );
    assert!(
        !names.iter().any(|n| n == "\u{2026}"),
        "the character reached a reader: {names:?}"
    );
}

// =============================================================================
// Lists, scrolling and tables
// =============================================================================

/// A virtual list builds only the rows on screen, so where a row stands must
/// be stated: counted from its siblings, row 4,000 would announce as the third
/// of three.
#[test]
fn a_virtual_lists_rows_say_where_they_stand_in_the_whole_list() {
    let items: std::rc::Rc<[lumina_ui::widgets::ListItem<String>]> = (0..900u64)
        .map(|i| lumina_ui::widgets::ListItem::new(i, format!("Row {i}")))
        .collect();
    let state = lumina_ui::widgets::VirtualListState::new();
    let scroll = state.scroll_signal().clone();
    let mut at = scroll.get_untracked();
    at.set_bounds(0.0, 0.0, 900.0 * 20.0, 100.0);
    at.scroll_to(4_000.0, false);
    scroll.set(at);

    let list =
        lumina_ui::widgets::virtual_list(&state, items, |_, item| View::new().text(&item.data))
            .extent(lumina_ui::widgets::RowExtent::Fixed(20.0))
            .viewport_height(100.0)
            .build();

    let mut tree = ViewTree::new(list).expect("builds a tree");
    tree.compute_layout(300.0, 100.0).expect("layout succeeds");

    let container = find(&tree, Role::List).expect("the rows are a list");
    assert_eq!(
        container.set_size,
        Some(900),
        "the list says how long it is"
    );

    // What a row *is* stays the caller's to say: a row may be one item or a
    // whole shelf of them, and the list cannot tell. Where it stands is the
    // list's to say, and it says it on every row it builds.
    let mut rows = Vec::new();
    tree.for_each_view(|v| {
        if v.a11y().position_in_set.is_some() {
            rows.push(v.a11y().clone());
        }
    });
    assert!(!rows.is_empty(), "the window holds rows");
    let first = rows.first().expect("a first row");
    // 4000px down is row 200, and the window opens `overscan` rows earlier.
    assert_eq!(first.position_in_set, Some(192));
    assert_eq!(first.set_size, Some(900), "and ARIA reads the total here");
}

/// A scroll container says its content scrolls, and its bar carries the
/// position: AT-SPI exposes no scroll offset of its own, so the bar's number
/// is the only place a Linux screen reader can read it.
#[test]
fn a_scroll_view_publishes_a_region_and_a_bar() {
    let content = View::new().style(Style::new().width(200.0).height(2000.0));
    let view = lumina_ui::widgets::scroll_view(content)
        .viewport_height(400.0)
        .content_height(2000.0)
        .build();

    let mut tree = ViewTree::new(view).expect("builds a tree");
    tree.compute_layout(300.0, 400.0).expect("layout succeeds");

    assert!(find(&tree, Role::ScrollView).is_some(), "the region");
    let bar = find(&tree, Role::ScrollBar).expect("the bar");
    assert_eq!(bar.label.as_deref(), Some("Vertical scrollbar"));
    assert_eq!(
        (bar.value_min, bar.value_max),
        (Some(0.0), Some(1600.0)),
        "the range is the distance there is to scroll"
    );
    assert!(
        bar.scroll_position.is_some(),
        "and the position comes from the content's live offset"
    );
}

/// The bar a reader reads the position from must be there when nobody is
/// scrolling — a scrollbar rests hidden, and a screen-reader user has no way
/// to make one appear. It is in the tree whenever there is something to
/// scroll; the fade alone decides whether it can be seen.
#[test]
fn a_resting_scroll_container_still_publishes_its_bar() {
    let content = View::new().style(Style::new().width(200.0).height(2000.0));
    let controller = lumina_ui::widgets::ScrollController::new(400.0, 2000.0);
    let view = lumina_ui::widgets::scroll_view(content)
        .controller(&controller)
        .viewport_height(400.0)
        .content_height(2000.0)
        .build();

    let mut tree = ViewTree::new(view).expect("builds a tree");
    tree.compute_layout(300.0, 400.0).expect("layout succeeds");

    // Nothing has scrolled, so the bar is invisible: opacity 0, untouched.
    assert_eq!(
        controller.scrollbar_signal().get_untracked().opacity,
        0.0,
        "the bar rests hidden"
    );
    let bar = find(&tree, Role::ScrollBar).expect("the hidden bar is still published");
    assert_eq!(bar.label.as_deref(), Some("Vertical scrollbar"));
    assert_eq!((bar.value_min, bar.value_max), (Some(0.0), Some(1600.0)));
}

/// A table is a table: rows, cells, and heading cells that say which way they
/// are sorted.
#[test]
fn a_table_publishes_its_structure_and_its_sort() {
    let columns = vec![
        lumina_ui::widgets::TableColumn::new("Name", 120.0).sortable(true),
        lumina_ui::widgets::TableColumn::new("Size", 80.0).sortable(true),
    ];
    let rows = vec![
        vec!["Alpha".to_string(), "1".to_string()],
        vec!["Beta".to_string(), "2".to_string()],
    ];
    let table = lumina_ui::widgets::table(&columns, &rows, |row: &Vec<String>, col, _| {
        View::new().text(&row[col])
    })
    .sort(0, lumina_ui::widgets::SortDirection::Descending)
    .viewport_height(200.0)
    .build();

    let mut tree = ViewTree::new(table).expect("builds a tree");
    tree.compute_layout(400.0, 200.0).expect("layout succeeds");

    assert!(find(&tree, Role::Table).is_some(), "the table");
    assert!(find(&tree, Role::Row).is_some(), "its rows");
    assert!(find(&tree, Role::Cell).is_some(), "their cells");

    let mut headers = Vec::new();
    tree.for_each_view(|v| {
        if v.a11y().role == Role::ColumnHeader {
            headers.push(v.a11y().clone());
        }
    });
    assert_eq!(headers.len(), 2, "one heading cell per column");
    assert_eq!(headers[0].label.as_deref(), Some("Name"));
    assert_eq!(
        headers[0].sort_direction,
        Some(lumina::a11y::SortDirection::Descending)
    );
    assert_eq!(
        headers[1].sort_direction, None,
        "a sortable column that is not sorted carries no direction"
    );
}

// =============================================================================
// Live announcements: ToastHost, alert, error_state, validation
// =============================================================================

/// Hosted toasts publish polite status for info/success/warning and assertive
/// alert for errors, resolved through the real toast overlay stack.
#[test]
fn toast_host_publishes_polite_status_and_assertive_error_live_regions() {
    let host = lumina_ui::ToastHost::new();
    host.info("Synced");
    host.success("Saved");
    host.warning("Slow connection");
    host.error("Upload failed");

    let published = overlay(page(View::new().text("Body")).toasts(&host));
    let by_label = |label: &str| {
        published
            .iter()
            .find(|a| a.label.as_deref() == Some(label) && a.live != Live::Off)
            .unwrap_or_else(|| panic!("missing live toast {label:?}"))
    };

    for msg in ["Synced", "Saved", "Slow connection"] {
        let attrs = by_label(msg);
        assert_eq!(attrs.role, Role::Status, "{msg}");
        assert_eq!(attrs.live, Live::Polite, "{msg}");
    }
    let err = by_label("Upload failed");
    assert_eq!(err.role, Role::Alert);
    assert_eq!(err.live, Live::Assertive);
}

/// Inline alert banners publish polite status for info/success and assertive
/// alert for warning/error with combined title + detail labels.
#[test]
fn alert_banners_publish_live_status_and_alert_regions() {
    let info = published(
        lumina_ui::widgets::alert("Synced")
            .variant(lumina_ui::widgets::AlertVariant::Info)
            .build(),
        Role::Status,
    );
    assert_eq!(info.live, Live::Polite);
    assert_eq!(info.label.as_deref(), Some("Synced"));

    let err = published(
        lumina_ui::widgets::alert("Export failed")
            .variant(lumina_ui::widgets::AlertVariant::Error)
            .detail("Disk full")
            .build(),
        Role::Alert,
    );
    assert_eq!(err.live, Live::Assertive);
    assert_eq!(err.label.as_deref(), Some("Export failed: Disk full"));
}

/// Error states announce assertively with headline and description, while empty
/// states stay silent groups.
#[test]
fn error_state_is_an_assertive_alert_and_empty_state_stays_silent() {
    let err = published(
        lumina_ui::widgets::error_state("Couldn't load")
            .description("Network unreachable.")
            .build(),
        Role::Alert,
    );
    assert_eq!(err.live, Live::Assertive);
    assert_eq!(
        err.label.as_deref(),
        Some("Couldn't load: Network unreachable.")
    );

    let empty = published(
        lumina_ui::widgets::empty_state("No messages").build(),
        Role::Group,
    );
    assert_eq!(empty.live, Live::Off);
}

/// Validation errors publish assertive alerts and attach the message as the
/// owning field's description; warnings publish polite status; clearing hides
/// the drawer so no stale live region remains published.
#[test]
fn validation_messages_publish_live_alerts_warnings_and_field_descriptions() {
    use lumina_ui::widgets::validation::{MaxLength, Required, ValidationResult};
    use lumina_ui::{NumberInputState, TextFieldState};

    // TextInput error -> assertive Alert + field description.
    let empty_field = TextFieldState::new("");
    let view = lumina_ui::widgets::text_input(&empty_field)
        .key("email")
        .validate(Required)
        .build();
    let mut tree = ViewTree::new(view).expect("tree");
    tree.compute_layout(400.0, 120.0).expect("layout");
    let alert = find(&tree, Role::Alert).expect("error drawer publishes Alert");
    assert_eq!(alert.live, Live::Assertive);
    assert_eq!(alert.label.as_deref(), Some("This field is required"));
    let field = find(&tree, Role::TextField).expect("field");
    assert_eq!(field.description.as_deref(), Some("This field is required"));

    // TextInput warning -> polite Status + field description.
    let near_limit = TextFieldState::new("123456789");
    let view = lumina_ui::widgets::text_input(&near_limit)
        .key("bio")
        .validate(MaxLength(10))
        .build();
    let mut tree = ViewTree::new(view).expect("tree");
    tree.compute_layout(400.0, 120.0).expect("layout");
    let status = find(&tree, Role::Status).expect("warning drawer publishes Status");
    assert_eq!(status.live, Live::Polite);
    assert_eq!(status.label.as_deref(), Some("9/10 characters"));
    let field = find(&tree, Role::TextField).expect("field");
    assert_eq!(field.description.as_deref(), Some("9/10 characters"));

    // Valid input -> collapsible hides the validation drawer from the a11y tree.
    let valid_field = TextFieldState::new("ok");
    let view = lumina_ui::widgets::text_input(&valid_field)
        .key("email")
        .validate(Required)
        .build();
    let mut tree = ViewTree::new(view).expect("tree");
    tree.compute_layout(400.0, 120.0).expect("layout");
    let drawer = tree
        .find_view_by_key("email::validation")
        .and_then(|id| tree.view_at(id))
        .expect("validation drawer");
    assert!(drawer.a11y().hidden, "valid drawer is excluded from a11y");
    let field = find(&tree, Role::TextField).expect("field");
    assert_eq!(field.description, None);

    // TextArea, Select, and NumberInput share the same validation drawer + description wiring.
    let ta_state = TextFieldState::new("");
    let ta = lumina_ui::widgets::text_area(&ta_state)
        .key("notes")
        .validate(Required)
        .build();
    let mut ta_tree = ViewTree::new(ta).expect("ta tree");
    ta_tree.compute_layout(400.0, 160.0).expect("layout");
    let ta_alert = find(&ta_tree, Role::Alert).expect("text_area Alert");
    assert_eq!(ta_alert.live, Live::Assertive);
    assert_eq!(
        find(&ta_tree, Role::TextField)
            .expect("ta field")
            .description
            .as_deref(),
        Some("This field is required")
    );

    let chosen = Signal::new(None::<usize>);
    let open = Signal::new(false);
    let sel = lumina_ui::widgets::select(&["One", "Two"], &chosen, &open)
        .validation(ValidationResult::Error("Choose an option".into()))
        .build();
    let mut sel_tree = ViewTree::new(sel).expect("select tree");
    sel_tree.compute_layout(400.0, 120.0).expect("layout");
    let sel_alert = find(&sel_tree, Role::Alert).expect("select Alert");
    assert_eq!(sel_alert.live, Live::Assertive);
    assert_eq!(sel_alert.label.as_deref(), Some("Choose an option"));
    assert_eq!(
        find(&sel_tree, Role::ComboBox)
            .expect("select trigger")
            .description
            .as_deref(),
        Some("Choose an option")
    );

    let num_state = NumberInputState::new(5.0);
    let num = lumina_ui::widgets::number_input(&num_state)
        .key("qty")
        .validation(ValidationResult::Error("Out of stock".into()))
        .build();
    let mut num_tree = ViewTree::new(num).expect("number tree");
    num_tree.compute_layout(400.0, 120.0).expect("layout");
    let num_alert = find(&num_tree, Role::Alert).expect("number_input Alert");
    assert_eq!(num_alert.live, Live::Assertive);
    assert_eq!(num_alert.label.as_deref(), Some("Out of stock"));
    assert_eq!(
        find(&num_tree, Role::TextField)
            .expect("number field")
            .description
            .as_deref(),
        Some("Out of stock")
    );
}

/// Real Tab-blur and typing through `ViewTree` drives `ValidationState` from
/// hidden -> assertive Alert -> cleared (hidden) with stable message keys.
#[test]
fn validation_live_region_transitions_through_real_keyboard_focus_and_typing() {
    use lumina::{InteractionContext, Key, KeyEvent, Modifiers};
    use lumina_ui::TextFieldState;
    use lumina_ui::widgets::validation::{FieldRule, ValidationState, ValidationTrigger};

    let field_state = TextFieldState::new("");
    let validation = ValidationState::new();
    let rules = vec![
        FieldRule::required("Name is required"),
        FieldRule::min_length(3, "At least 3 characters"),
    ];

    let build = || {
        let val = validation.result("name");
        let rules_blur = rules.clone();
        let rules_change = rules.clone();
        let val_blur = validation.clone();
        let val_change = validation.clone();
        let field_blur = field_state.clone();
        View::new()
            .style(Style::new().column().width(400.0).height(200.0))
            .children(vec![
                lumina_ui::widgets::text_input(&field_state)
                    .key("name")
                    .validation(val)
                    .on_blur(move || {
                        val_blur.on_blur(
                            "name",
                            ValidationTrigger::OnBlur,
                            &field_blur.get(),
                            &rules_blur,
                        );
                    })
                    .on_change(move |text| {
                        val_change.on_change(
                            "name",
                            ValidationTrigger::OnBlur,
                            text,
                            &rules_change,
                        );
                    })
                    .build(),
                lumina_ui::widgets::button("Next").key("next").build(),
            ])
    };

    let mut ctx = InteractionContext::new();
    let mut tree = ViewTree::new(build()).expect("tree");
    tree.compute_layout(400.0, 200.0).expect("layout");

    // Before blur: drawer is hidden from a11y.
    assert!(find(&tree, Role::Alert).is_none());

    // Tab onto field, then Tab off to Next -> blur triggers Required error.
    tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Tab, Modifiers::default()));
    assert_eq!(ctx.focused(), Some("name"));
    tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Tab, Modifiers::default()));
    assert_eq!(ctx.focused(), Some("next"));

    tree.set_root(build()).expect("rebuild after blur");
    tree.compute_layout(400.0, 200.0).expect("layout");
    let alert = find(&tree, Role::Alert).expect("blur reveals assertive Alert");
    assert_eq!(alert.live, Live::Assertive);
    assert_eq!(alert.label.as_deref(), Some("Name is required"));

    // Shift+Tab back onto field and type "a" -> transitions to MinLength error.
    tree.handle_key_event(
        &mut ctx,
        KeyEvent::down(
            Key::Tab,
            Modifiers {
                shift: true,
                ..Modifiers::default()
            },
        ),
    );
    assert_eq!(ctx.focused(), Some("name"));
    tree.handle_key_event(&mut ctx, KeyEvent::char('a', Modifiers::none()));
    tree.set_root(build()).expect("rebuild after typing a");
    tree.compute_layout(400.0, 200.0).expect("layout");
    let alert = find(&tree, Role::Alert).expect("short input updates Alert");
    assert_eq!(alert.live, Live::Assertive);
    assert_eq!(alert.label.as_deref(), Some("At least 3 characters"));

    // Type "da" -> field becomes "ada", error clears and drawer hides from a11y.
    tree.handle_key_event(&mut ctx, KeyEvent::char('d', Modifiers::none()));
    tree.handle_key_event(&mut ctx, KeyEvent::char('a', Modifiers::none()));
    tree.set_root(build()).expect("rebuild after typing da");
    tree.compute_layout(400.0, 200.0).expect("layout");
    let drawer = tree
        .find_view_by_key("name::validation")
        .and_then(|id| tree.view_at(id))
        .expect("drawer");
    assert!(drawer.a11y().hidden, "valid input hides validation drawer");
    assert!(find(&tree, Role::Alert).is_none());
}
