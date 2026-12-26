//! Headless `TestHarness` tests for `Breadcrumb`'s expandable ellipsis dropdown.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use lumina::{Key, Modifiers, Role, Signal};
use lumina_ui::prelude::*;
use lumina_ui::testing::{TestError, TestHarness, by_role, by_role_and_label};

const PATH: [&str; 5] = ["Home", "Documents", "Projects", "lumina-ui", "src"];

#[test]
fn clicking_ellipsis_opens_dropdown_and_navigates_to_collapsed_segment() -> Result<(), TestError> {
    let depth = Signal::new(PATH.len());
    let navigated: Rc<RefCell<Vec<usize>>> = Rc::new(RefCell::new(Vec::new()));

    let d = depth.clone();
    let nav_log = navigated.clone();
    let mut harness = TestHarness::new(500, 300, move || {
        let cur = d.get().clamp(1, PATH.len());
        let d_click = d.clone();
        let log = nav_log.clone();
        vstack([breadcrumb(&PATH[..cur])
            .truncate(3)
            .on_navigate(move |idx| {
                log.borrow_mut().push(idx);
                d_click.set(idx + 1);
            })
            .build()])
        .padding(Space::Md)
        .build()
    })?;

    // Ellipsis renders as a focusable Button announcing how many levels it reveals.
    let ellipsis = harness.find(&by_role_and_label(Role::Button, "Show 3 more levels"))?;
    assert!(ellipsis.bounds.width > 0.0 && ellipsis.bounds.height > 0.0);
    assert!(
        harness.find(&by_role(Role::Menu)).is_err(),
        "dropdown starts closed"
    );

    // Click the ellipsis button to open the collapsed-levels menu.
    harness.click(&by_role_and_label(Role::Button, "Show 3 more levels"))?;

    let docs = harness.find(&by_role_and_label(Role::MenuItem, "Documents"))?;
    let projects = harness.find(&by_role_and_label(Role::MenuItem, "Projects"))?;
    let lumina_ui = harness.find(&by_role_and_label(Role::MenuItem, "lumina-ui"))?;
    assert!(
        docs.bounds.y < projects.bounds.y && projects.bounds.y < lumina_ui.bounds.y,
        "collapsed middle segments appear in path order"
    );

    // Selecting a collapsed segment invokes on_navigate(original_index) and closes the menu.
    harness.click(&by_role_and_label(Role::MenuItem, "Projects"))?;
    harness.run_until_idle(Duration::from_secs(1))?;

    assert_eq!(*navigated.borrow(), vec![2]);
    assert_eq!(depth.get(), 3);
    assert!(
        harness.find(&by_role(Role::Menu)).is_err(),
        "dropdown closes after selecting a collapsed segment"
    );
    Ok(())
}

#[test]
fn keyboard_activation_opens_ellipsis_dropdown_with_enter_and_space() -> Result<(), TestError> {
    let navigated: Rc<RefCell<Vec<usize>>> = Rc::new(RefCell::new(Vec::new()));
    let nav_log = navigated.clone();

    let mut harness = TestHarness::new(500, 300, move || {
        let log = nav_log.clone();
        vstack([breadcrumb(&PATH)
            .truncate(3)
            .on_navigate(move |idx| log.borrow_mut().push(idx))
            .build()])
        .padding(Space::Md)
        .build()
    })?;

    // Tab to "Home", then Tab to the "…" button.
    harness.press_tab()?;
    harness.press_tab()?;
    assert!(
        harness
            .find(&by_role_and_label(Role::Button, "Show 3 more levels"))?
            .focused,
        "second Tab focuses the ellipsis button"
    );

    // Enter opens the dropdown.
    harness.press_key(Key::Enter, Modifiers::none())?;
    harness.find(&by_role_and_label(Role::MenuItem, "Documents"))?;
    harness.find(&by_role_and_label(Role::MenuItem, "Projects"))?;
    harness.find(&by_role_and_label(Role::MenuItem, "lumina-ui"))?;

    // Escape dismisses it.
    harness.press_key(Key::Escape, Modifiers::none())?;
    harness.run_until_idle(Duration::from_secs(1))?;
    assert!(harness.find(&by_role(Role::Menu)).is_err());

    // Space opens it again; Tab enters the trapped dropdown menu, then Down + Enter activates the first collapsed level.
    harness.press_key(Key::Space, Modifiers::none())?;
    harness.find(&by_role_and_label(Role::MenuItem, "Documents"))?;
    harness.press_tab()?;
    harness.press_key(Key::Down, Modifiers::none())?;
    harness.press_key(Key::Enter, Modifiers::none())?;
    harness.run_until_idle(Duration::from_secs(1))?;

    assert_eq!(*navigated.borrow(), vec![1]);
    assert!(harness.find(&by_role(Role::Menu)).is_err());
    Ok(())
}

#[test]
fn disabled_or_static_ellipsis_remains_non_interactive_label() -> Result<(), TestError> {
    // 1. Explicit `.expandable_ellipsis(false)` even with `.on_navigate(...)`.
    let mut opted_out = TestHarness::new(500, 300, move || {
        vstack([breadcrumb(&PATH)
            .truncate(3)
            .on_navigate(|_| {})
            .expandable_ellipsis(false)
            .build()])
        .padding(Space::Md)
        .build()
    })?;

    opted_out.find(&by_role_and_label(Role::Label, "3 more levels"))?;
    assert!(opted_out.find(&by_role(Role::Button)).is_err());
    opted_out.click(&by_role_and_label(Role::Label, "3 more levels"))?;
    assert!(opted_out.find(&by_role(Role::Menu)).is_err());

    // 2. No `.on_navigate(...)` callback at all.
    let mut static_trail = TestHarness::new(500, 300, move || {
        vstack([breadcrumb(&PATH).truncate(3).build()])
            .padding(Space::Md)
            .build()
    })?;

    static_trail.find(&by_role_and_label(Role::Label, "3 more levels"))?;
    assert!(static_trail.find(&by_role(Role::Button)).is_err());
    static_trail.click(&by_role_and_label(Role::Label, "3 more levels"))?;
    assert!(static_trail.find(&by_role(Role::Menu)).is_err());
    Ok(())
}
