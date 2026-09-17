//! An icon that opens a menu, driven the way a user drives it.
//!
//! A menu button carries two overlay registrations — a tooltip on the outer
//! view, a menu on the inner trigger — and one of them silently erases the
//! other if they share a view. Focus is taken through the engine's Tab
//! traversal and the keys are real key events, so what these assert is what a
//! keyboard does.

use lumina::a11y::{HasPopup, Role};
use lumina::api::shortcuts::Key;
use lumina::api::{KeyEvent, Modifiers};
use lumina::layout::InteractionContext;
use lumina::{Style, View, ViewTree};
use lumina_ui::overlay::OverlayRegistration;
use lumina_ui::{IconSource, MenuEntry, ToolbarItem, menu_button, menu_item, toolbar};

/// The icon a menu button shows. Its content does not matter here, only that
/// the button has one.
fn palette() -> IconSource {
    IconSource::Svg(lumina_ui::icons::PALETTE_SVG)
}

fn entries() -> Vec<MenuEntry> {
    vec![
        menu_item("Frosted").into(),
        menu_item("Obsidian").into(),
        menu_item("Ember").into(),
    ]
}

/// Lays a menu button out inside a root and Tabs to it.
#[track_caller]
fn focused(button: View) -> (ViewTree, InteractionContext) {
    let root = View::new()
        .style(Style::new().width(400.0).height(200.0).column())
        .child(button);
    let mut tree = ViewTree::new(root).expect("builds a tree");
    tree.compute_layout(400.0, 200.0).expect("layout");
    let mut ctx = InteractionContext::new();
    tree.handle_key_event(&mut ctx, KeyEvent::down(Key::Tab, Modifiers::default()));
    (tree, ctx)
}

fn press(tree: &mut ViewTree, ctx: &mut InteractionContext, key: Key) {
    tree.handle_key_event(ctx, KeyEvent::down(key, Modifiers::default()));
}

/// Whether the menu's dropdown registration reports itself open.
fn is_open(tree: &ViewTree) -> bool {
    tree.query_user_data::<OverlayRegistration>()
        .find_map(|(_, _, registration, _)| match registration {
            OverlayRegistration::Dropdown(dropdown) => Some(dropdown.visible.get_untracked()),
            _ => None,
        })
        .expect("the button registers a dropdown")
}

/// Both registrations survive on one button: the tooltip on the outer view,
/// the menu on the trigger inside it. Written on one view, each erases the
/// other's key and user data.
#[test]
fn a_tooltip_and_a_menu_both_live_on_one_button() {
    let view = menu_button(palette(), "Theme").entries(entries()).build();
    let mut tree = ViewTree::new(view).expect("builds a tree");
    tree.compute_layout(400.0, 200.0).expect("layout");

    let registrations: Vec<_> = tree
        .query_user_data::<OverlayRegistration>()
        .map(|(_, _, registration, _)| registration)
        .collect();
    let tooltips = registrations
        .iter()
        .filter(|r| matches!(r, OverlayRegistration::Tooltip(_)))
        .count();
    let dropdowns = registrations
        .iter()
        .filter(|r| matches!(r, OverlayRegistration::Dropdown(_)))
        .count();
    assert_eq!(tooltips, 1, "the outer view keeps its tooltip");
    assert_eq!(dropdowns, 1, "the trigger keeps its menu");
}

/// A screen reader hears a button that opens a menu, and hears it open.
#[test]
fn the_trigger_says_what_it_opens() {
    let view = menu_button(palette(), "Theme").entries(entries()).build();
    let mut tree = ViewTree::new(view).expect("builds a tree");
    tree.compute_layout(400.0, 200.0).expect("layout");

    let mut attrs = None;
    tree.for_each_view(|v| {
        if attrs.is_none() && v.a11y().role == Role::Button {
            attrs = Some(v.a11y().clone());
        }
    });
    let attrs = attrs.expect("the trigger is a button");
    assert_eq!(attrs.label.as_deref(), Some("Theme"));
    assert_eq!(attrs.has_popup, Some(HasPopup::Menu));
    assert_eq!(attrs.expanded, Some(false), "closed until it is opened");
}

#[test]
fn tab_reaches_a_menu_button() {
    let (_tree, ctx) = focused(menu_button(palette(), "Theme").entries(entries()).build());
    assert!(ctx.focused().is_some(), "a menu button takes focus");
}

/// The keys a menu trigger answers, the same three `select` answers.
#[test]
fn enter_space_and_down_open_the_menu() {
    // No `reset_build_ids` between the three: each build then takes the next
    // menu id, and so its own open state, rather than inheriting the one the
    // previous key left open.
    for key in [Key::Enter, Key::Space, Key::Down] {
        let (mut tree, mut ctx) =
            focused(menu_button(palette(), "Theme").entries(entries()).build());
        assert!(!is_open(&tree), "closed before {key:?}");
        press(&mut tree, &mut ctx, key);
        assert!(is_open(&tree), "{key:?} opens the menu");
    }
}

#[test]
fn escape_closes_the_menu() {
    let (mut tree, mut ctx) = focused(menu_button(palette(), "Theme").entries(entries()).build());
    press(&mut tree, &mut ctx, Key::Enter);
    assert!(is_open(&tree));
    press(&mut tree, &mut ctx, Key::Escape);
    assert!(!is_open(&tree), "Escape closes it");
}

/// Open state lives in a cache keyed by the menu's stable id, not in a signal
/// the build creates: a rebuild while the menu is open must not shut it.
#[test]
fn a_rebuild_while_open_leaves_the_menu_open() {
    let (mut tree, mut ctx) = focused(menu_button(palette(), "Theme").entries(entries()).build());
    press(&mut tree, &mut ctx, Key::Enter);
    assert!(is_open(&tree));

    // The next frame: ids are reset and the same tree is built again.
    lumina_ui::reset_build_ids();
    let rebuilt = menu_button(palette(), "Theme").entries(entries()).build();
    let mut tree = ViewTree::new(rebuilt).expect("builds a tree");
    tree.compute_layout(400.0, 200.0).expect("layout");
    assert!(is_open(&tree), "the menu is still open after a rebuild");
}

/// A bar's menu item is the same button, so a toolbar picker costs one icon's
/// width instead of a select's minimum.
#[test]
fn a_toolbar_menu_item_builds_the_same_button() {
    let bar = toolbar(vec![ToolbarItem::menu(palette(), "Theme", entries())]).build();
    let mut tree = ViewTree::new(bar).expect("builds a tree");
    tree.compute_layout(400.0, 200.0).expect("layout");

    let kinds: Vec<_> = tree
        .query_user_data::<OverlayRegistration>()
        .map(|(_, _, registration, _)| match registration {
            OverlayRegistration::Tooltip(_) => "tooltip",
            OverlayRegistration::Dropdown(_) => "menu",
            _ => "other",
        })
        .collect();
    assert!(kinds.contains(&"tooltip"), "the item keeps its tooltip");
    assert!(kinds.contains(&"menu"), "the item opens a menu");

    let mut trigger = None;
    tree.for_each_view(|v| {
        if trigger.is_none() && v.a11y().has_popup.is_some() {
            trigger = Some(v.a11y().clone());
        }
    });
    let trigger = trigger.expect("a trigger that says it opens a menu");
    assert_eq!(trigger.role, Role::Button);
    assert_eq!(trigger.label.as_deref(), Some("Theme"));
}
