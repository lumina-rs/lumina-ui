//! External-consumer integration tests for `lumina_ui::testing::TestHarness`.
//!
//! Compiles and passes both under `--no-default-features --features test-harness`
//! (pure CPU, no `app-runner` or `overlays`) and under default features + `test-harness`.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use lumina::{
    Color, ColorScheme, Key, Modifiers, MotionPreference, Resource, Role, Signal, Style,
    SystemPreferences, View,
};
use lumina_ui::prelude::*;
use lumina_ui::testing::{
    TestConfig, TestError, TestHarness, by_key, by_label, by_role, by_role_and_label, by_text,
};

#[test]
fn click_by_label_drives_real_pointer_dispatch_and_updates_ui() -> Result<(), TestError> {
    let count = Signal::new(0u32);
    let c = count.clone();

    let mut harness = TestHarness::new(400, 300, move || {
        let c_click = c.clone();
        vstack([
            label(format!("Count: {}", c.get())).build(),
            button("Increment")
                .build()
                .on_click(move || c_click.set(c_click.get() + 1)),
        ])
        .gap(Space::Md)
        .padding(Space::Md)
        .build()
    })?;

    assert!(harness.find(&by_text("Count: 0")).is_ok());
    let btn = harness.find(&by_role_and_label(Role::Button, "Increment"))?;
    assert_eq!(btn.role, Role::Button);
    assert!(btn.bounds.width > 0.0 && btn.bounds.height > 0.0);

    harness.click(&by_label("Increment"))?;
    harness.click(&by_role(Role::Button))?;
    harness.run_until_idle(Duration::from_secs(1))?;

    assert_eq!(count.get(), 2);
    assert!(harness.find(&by_text("Count: 2")).is_ok());
    Ok(())
}

#[test]
fn query_reports_not_found_and_ambiguous_errors_clearly() -> Result<(), TestError> {
    let harness = TestHarness::from_view(
        400,
        300,
        vstack([button("Duplicate").build(), button("Duplicate").build()])
            .gap(Space::Sm)
            .build(),
    )?;

    let missing = harness.find(&by_label("Does Not Exist"));
    assert!(matches!(missing, Err(TestError::NotFound { .. })));

    let ambiguous = harness.find(&by_label("Duplicate"));
    assert!(matches!(
        ambiguous,
        Err(TestError::Ambiguous { count: 2, .. })
    ));
    assert_eq!(harness.find_all(&by_label("Duplicate")).len(), 2);
    Ok(())
}

#[test]
fn click_detects_occluded_sibling_as_not_hittable() -> Result<(), TestError> {
    let clicked = Rc::new(Cell::new(false));
    let clicked_cb = Rc::clone(&clicked);

    let harness_view = zstack([
        button("Covered")
            .build()
            .key("covered-btn")
            .on_click(move || clicked_cb.set(true)),
        View::new().key("blocker").style(
            Style::new()
                .width(400.0)
                .height(300.0)
                .background(Color::rgb(20, 20, 20)),
        ),
    ])
    .build();

    let mut harness = TestHarness::from_view(400, 300, harness_view)?;
    let err = harness.click(&by_key("covered-btn"));
    assert!(
        matches!(err, Err(TestError::NotHittable { .. })),
        "expected NotHittable, got {err:?}"
    );
    assert!(!clicked.get());
    Ok(())
}

#[cfg(feature = "overlays")]
#[test]
fn click_detects_modal_backdrop_occlusion_and_hits_modal_button() -> Result<(), TestError> {
    let open = Signal::new(true);
    let bg_clicks = Rc::new(Cell::new(0u32));
    let confirm_clicks = Rc::new(Cell::new(0u32));

    let open_b = open.clone();
    let bg_cb = Rc::clone(&bg_clicks);
    let confirm_cb = Rc::clone(&confirm_clicks);

    let mut harness = TestHarness::new(600, 400, move || {
        let open_close = open_b.clone();
        let bg_cb = Rc::clone(&bg_cb);
        let confirm_cb = Rc::clone(&confirm_cb);

        let bg_btn = button("Background Action")
            .build()
            .on_click(move || bg_cb.set(bg_cb.get() + 1));

        let dialog = lumina_ui::overlay::Modal::new(&open_b)
            .content(move || {
                let open_close = open_close.clone();
                let confirm_cb = Rc::clone(&confirm_cb);
                vstack([button("Confirm Now").build().on_click(move || {
                    confirm_cb.set(confirm_cb.get() + 1);
                    open_close.set(false);
                })])
                .padding(Space::Md)
                .build()
            })
            .build();

        vstack([bg_btn, dialog]).padding(Space::Md).build()
    })?;

    harness.run_until_idle(Duration::from_secs(1))?;

    // Background button behind modal backdrop must fail hit-test occlusion check.
    let occluded = harness.click(&by_label("Background Action"));
    assert!(
        matches!(occluded, Err(TestError::NotHittable { .. })),
        "expected modal occlusion, got {occluded:?}"
    );
    assert_eq!(bg_clicks.get(), 0);

    // Button inside the modal overlay must be hittable and close the modal.
    harness.click(&by_label("Confirm Now"))?;
    harness.run_until_idle(Duration::from_secs(1))?;
    assert_eq!(confirm_clicks.get(), 1);
    assert!(!open.get());

    // After dismissal, the background button is clickable again.
    harness.click(&by_label("Background Action"))?;
    assert_eq!(bg_clicks.get(), 1);
    Ok(())
}

#[test]
fn tab_focus_order_and_keyboard_activation() -> Result<(), TestError> {
    let second_activated = Rc::new(Cell::new(false));
    let second_cb = Rc::clone(&second_activated);

    let mut harness = TestHarness::new(400, 300, move || {
        let second_cb = Rc::clone(&second_cb);
        vstack([
            button("First").build().key("btn-first"),
            button("Second")
                .build()
                .key("btn-second")
                .on_click(move || second_cb.set(true)),
        ])
        .gap(Space::Md)
        .padding(Space::Md)
        .build()
    })?;

    assert!(harness.focused().is_none());

    harness.press_tab()?;
    let focused_first = harness.focused();
    assert_eq!(
        focused_first.as_ref().and_then(|n| n.key.as_deref()),
        Some("btn-first")
    );

    harness.press_tab()?;
    let focused_second = harness.focused();
    assert_eq!(
        focused_second.as_ref().and_then(|n| n.key.as_deref()),
        Some("btn-second")
    );

    harness.press_key(Key::Enter, Modifiers::none())?;
    assert!(second_activated.get());

    harness.press_shift_tab()?;
    assert_eq!(
        harness.focused().as_ref().and_then(|n| n.key.as_deref()),
        Some("btn-first")
    );
    Ok(())
}

#[test]
fn text_input_typing_ime_commit_and_password_masking() -> Result<(), TestError> {
    use lumina::{ImeContentKind, ImeContentType};

    let name = TextFieldState::new("");
    let secret = TextFieldState::new("hunter2");

    let name_b = name.clone();
    let secret_b = secret.clone();
    let mut harness = TestHarness::new(400, 300, move || {
        vstack([
            text_input(&name_b)
                .placeholder("Name")
                .build()
                .key("name-field")
                .label("Name"),
            text_input(&secret_b)
                .content_type(ImeContentType::new(ImeContentKind::Password))
                .build()
                .key("secret-field")
                .label("Password"),
        ])
        .gap(Space::Md)
        .padding(Space::Md)
        .build()
    })?;

    harness.click(&by_key("name-field"))?;
    harness.type_text("Hi ")?;
    harness.ime_preedit("nihon", Some((0, 5)))?;
    harness.ime_commit("日本")?;
    harness.run_until_idle(Duration::from_secs(1))?;

    assert_eq!(name.get(), "Hi 日本");

    // Password field must publish masked bullets rather than plaintext.
    let pw = harness.find(&by_key("secret-field"))?;
    assert_ne!(pw.value.as_deref(), Some("hunter2"));
    assert_eq!(pw.value.as_deref(), Some("•••••••"));
    Ok(())
}

#[test]
fn reactive_component_and_async_resource_converge_under_run_until_idle() -> Result<(), TestError> {
    let item_id = Signal::new(1u32);
    let resource: Resource<String, String> = Resource::new(
        {
            let item_id = item_id.clone();
            move || item_id.get()
        },
        |id| async move { Ok(format!("Loaded item #{id}")) },
    );

    let item_b = item_id.clone();
    let res_b = resource.clone();
    let mut harness = TestHarness::new(400, 300, move || {
        let item_click = item_b.clone();
        let res_comp = res_b.clone();
        vstack([
            button("Next Item")
                .build()
                .on_click(move || item_click.set(item_click.get() + 1)),
            component("detail-pane", move || {
                let text = match res_comp.value() {
                    Some(v) => v,
                    None => "Loading...".to_owned(),
                };
                label(text).build()
            }),
        ])
        .gap(Space::Md)
        .padding(Space::Md)
        .build()
    })?;

    harness.run_until_idle(Duration::from_secs(1))?;
    assert!(harness.find(&by_text("Loaded item #1")).is_ok());

    harness.click(&by_label("Next Item"))?;
    harness.run_until_idle(Duration::from_secs(1))?;
    assert!(harness.find(&by_text("Loaded item #2")).is_ok());
    Ok(())
}

#[test]
fn resize_and_preferences_update_reactive_views_and_restore_on_drop() -> Result<(), TestError> {
    let initial_viewport = lumina_ui::viewport().get_untracked();
    let initial_prefs = lumina_ui::preferences();

    {
        let cfg = TestConfig::new(500, 300).preferences(SystemPreferences {
            color_scheme: ColorScheme::Light,
            motion: MotionPreference::Reduce,
            ..SystemPreferences::default()
        });
        let mut harness = TestHarness::with_config(cfg, || {
            let vp = lumina_ui::viewport().get();
            let scheme = lumina_ui::preferences().color_scheme;
            label(format!("{:.0}x{:.0} {scheme:?}", vp.width, vp.height)).build()
        })?;

        assert!(harness.find(&by_text("500x300 Light")).is_ok());

        harness.resize(900, 600)?;
        harness.set_preferences(SystemPreferences {
            color_scheme: ColorScheme::Dark,
            motion: MotionPreference::Reduce,
            ..SystemPreferences::default()
        })?;
        assert_eq!(harness.viewport_size(), (900, 600));
        assert!(harness.find(&by_text("900x600 Dark")).is_ok());
    }

    assert_eq!(lumina_ui::viewport().get_untracked(), initial_viewport);
    assert_eq!(lumina_ui::preferences(), initial_prefs);
    Ok(())
}

#[cfg(all(feature = "app-runner", not(target_arch = "wasm32")))]
#[test]
fn from_app_wires_shortcuts_intervals_and_main_thread_sender_on_cpu() -> Result<(), TestError> {
    use lumina::{Modifier, Shortcut};

    let saved = Signal::new(false);
    let ticks = Signal::new(0u32);
    let bg_value = Signal::new(String::from("pending"));

    let saved_s = saved.clone();
    let ticks_i = ticks.clone();
    let bg_build = bg_value.clone();
    let saved_build = saved.clone();
    let ticks_build = ticks.clone();
    let sender_slot: Rc<std::cell::RefCell<Option<lumina_ui::MainThreadSender>>> =
        Rc::new(std::cell::RefCell::new(None));
    let sender_capture = Rc::clone(&sender_slot);

    let builder = lumina_ui::app("CPU App Test")
        .size(480, 320)
        .global_shortcut(Shortcut::new(Modifier::Ctrl, Key::S), "Save", move || {
            saved_s.set(true)
        })
        .on_interval(Duration::from_millis(100), move || {
            ticks_i.set(ticks_i.get() + 1);
        })
        .build(move |cx| {
            *sender_capture.borrow_mut() = Some(cx.main_thread_sender());
            vstack([
                label(format!("saved={}", saved_build.get())).build(),
                label(format!("ticks={}", ticks_build.get())).build(),
                label(format!("bg={}", bg_build.get())).build(),
            ])
            .build()
        });

    let mut harness = TestHarness::from_app(builder)?;
    assert!(harness.find(&by_text("saved=false")).is_ok());
    assert!(harness.find(&by_text("ticks=0")).is_ok());

    harness.press_key(Key::S, Modifiers::ctrl())?;
    assert!(harness.find(&by_text("saved=true")).is_ok());

    harness.step(Duration::from_millis(250))?;
    assert_eq!(ticks.get(), 2);
    assert!(harness.find(&by_text("ticks=2")).is_ok());

    let tx = sender_slot
        .borrow()
        .as_ref()
        .expect("build captured MainThreadSender")
        .bind(&bg_value);
    tx.set("arrived".to_owned());
    harness.step(Duration::ZERO)?;
    assert!(harness.find(&by_text("bg=arrived")).is_ok());
    Ok(())
}
