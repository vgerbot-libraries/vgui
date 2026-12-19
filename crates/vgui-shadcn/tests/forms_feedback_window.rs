//! Native interaction coverage for nested forms, questionnaire completion,
//! managed toasts, keyed settings inputs and attachment identity forwarding.

#![cfg(not(target_family = "wasm"))]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    point, px, AnyElement, App, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent,
    ParentElement, Styled, TestAppContext, VisualTestContext,
};
use vgui_base::components::questionnaire::QuestionnaireController;
use vgui_base::components::setting::SettingsController;
use vgui_base::components::toast::{ToastItem, ToastManager};
use vgui_shadcn::prelude::*;

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.run_until_parked();
}

fn click(cx: &mut VisualTestContext, x: f32, y: f32) {
    cx.simulate_event(MouseDownEvent {
        position: point(px(x), px(y)),
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 1,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        position: point(px(x), px(y)),
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 1,
    });
}

fn text_control(value: &str) -> AnyElement {
    vgui::view! {
        <input value={value.to_string()} />
    }
    .into_any_element()
}

#[test]
fn nested_form_validation_and_submit_restore_the_outer_scope() {
    apply_theme(false);
    let outer_submits = Rc::new(Cell::new(0));
    let inner_submits = Rc::new(Cell::new(0));
    let outer = Rc::new(RefCell::new(None::<FormController>));
    let inner = Rc::new(RefCell::new(None::<FormController>));

    let mut app = TestAppContext::single();
    let (_view, mut cx) = app.add_window_view({
        let outer_submits = outer_submits.clone();
        let inner_submits = inner_submits.clone();
        let outer = outer.clone();
        let inner = inner.clone();
        move |window, cx| {
            vgui::VguiRoot::new(cx, window.window_handle(), {
                let inner = inner.clone();
                let inner_submits = inner_submits.clone();
                move || {
                    let outer_capture = outer.clone();
                    let inner = inner.clone();
                    let inner_submits = inner_submits.clone();
                    gpui::div().w(px(420.)).child(form_with_options(
                        Rc::new({
                            let count = outer_submits.clone();
                            move |_| count.set(count.get() + 1)
                        }),
                        None,
                        move || {
                            let inner_capture = inner.clone();
                            let inner_submits = inner_submits.clone();
                            let inner_form = form_with_options(
                                Rc::new(move |_| inner_submits.set(inner_submits.get() + 1)),
                                None,
                                move || {
                                    *inner_capture.borrow_mut() = use_form();
                                    gpui::div()
                                        .child(form_field(
                                            "Inner required",
                                            text_control("filled"),
                                            "filled".into(),
                                            required("inner required"),
                                        ))
                                        .child(form_submit_button("Inner submit"))
                                },
                            );
                            // This field is constructed after the nested form,
                            // so it must register with the restored outer scope.
                            let trailing_outer_field = form_field(
                                "Outer required",
                                text_control(""),
                                String::new(),
                                required("outer required"),
                            );
                            *outer_capture.borrow_mut() = use_form();
                            gpui::div()
                                .child(inner_form)
                                .child(trailing_outer_field)
                                .child(form_submit_button("Outer submit"))
                        },
                    ))
                }
            })
        }
    });

    draw(&mut cx);
    let outer = outer.borrow().clone().expect("outer controller");
    let inner = inner.borrow().clone().expect("inner controller");

    cx.update(|_, cx| {
        assert!(inner.validate(cx), "inner owns its valid field");
        assert!(!outer.validate(cx), "outer owns its invalid trailing field");

        inner.submit(cx);
        assert_eq!(inner_submits.get(), 1);
        assert_eq!(outer_submits.get(), 0);

        outer.submit(cx);
        assert_eq!(outer_submits.get(), 0, "invalid outer field blocks submit");
        outer.reset_errors(cx);
    });
}

#[test]
fn questionnaire_controller_finishes_once_and_preserves_back_answers() {
    apply_theme(false);
    let finishes = Rc::new(Cell::new(0));
    let answers = Rc::new(RefCell::new(Vec::<String>::new()));
    let controller_slot = Rc::new(RefCell::new(None::<QuestionnaireController>));

    let mut app = TestAppContext::single();
    let (_view, mut cx) = app.add_window_view({
        let finishes = finishes.clone();
        let answers = answers.clone();
        let controller_slot = controller_slot.clone();
        move |window, cx| {
            vgui::VguiRoot::new(cx, window.window_handle(), move || {
                let questions = vec![Question::new("First"), Question::new("Second")];
                let controller = QuestionnaireController::with_initial(
                    questions,
                    ["first".to_string(), "second".to_string()],
                    Rc::new({
                        let finishes = finishes.clone();
                        let answers = answers.clone();
                        move |values, _| {
                            finishes.set(finishes.get() + 1);
                            *answers.borrow_mut() = values.clone();
                        }
                    }),
                );
                *controller_slot.borrow_mut() = Some(controller.clone());
                let snapshot = controller.snapshot();
                gpui::div().child(format!(
                    "{}:{}",
                    snapshot.index(),
                    snapshot.current_answer()
                ))
            })
        }
    });
    draw(&mut cx);

    let controller = controller_slot
        .borrow()
        .clone()
        .expect("questionnaire controller");
    cx.update(|_, cx| {
        controller.next(cx);
        assert_eq!(controller.snapshot().index(), 1);
        controller.back(cx);
        assert_eq!(controller.snapshot().current_answer(), "first");
        controller.next(cx);
        controller.next(cx);
        controller.next(cx);
    });
    assert_eq!(finishes.get(), 1, "post-finish next must not finish again");
    assert_eq!(*answers.borrow(), vec!["first", "second"]);

    cx.update(|_, cx| controller.restart(cx));
    assert_eq!(controller.snapshot().index(), 0);
    assert!(!controller.snapshot().is_finished());
    assert_eq!(finishes.get(), 1, "restart does not replay completion");
}

#[test]
fn managed_toast_does_not_rearm_on_redraw_and_dismiss_cancels_its_timer() {
    apply_theme(false);
    let manager_slot = Rc::new(RefCell::new(None::<ToastManager>));
    let mut app = TestAppContext::single();
    let (_view, mut cx) = app.add_window_view({
        let manager_slot = manager_slot.clone();
        move |window, cx| {
            vgui::VguiRoot::new(cx, window.window_handle(), move || {
                let manager = ToastManager::new();
                *manager_slot.borrow_mut() = Some(manager.clone());
                managed_toast_viewport_styled(&manager)
            })
        }
    });
    draw(&mut cx);
    let manager = manager_slot.borrow().clone().expect("toast manager");

    let first = cx.update(|_, cx| {
        manager.push(
            ToastItem::new(0, "Saved").duration(Some(Duration::from_secs(2))),
            cx,
        )
    });
    draw(&mut cx);

    // Redraw halfway through the lifetime. Rearming from the latest render
    // would move dismissal beyond two seconds from the original push.
    cx.executor().advance_clock(Duration::from_millis(1500));
    draw(&mut cx);
    draw(&mut cx);
    cx.executor().advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    draw(&mut cx);
    assert!(manager.toasts().is_empty());

    let second = cx.update(|_, cx| {
        let id = manager.push(
            ToastItem::new(0, "Dismiss me").duration(Some(Duration::from_secs(5))),
            cx,
        );
        manager.dismiss(id, cx);
        manager.push_with_id(
            ToastItem::new(id, "Reused identity").duration(Some(Duration::from_secs(10))),
            cx,
        );
        id
    });
    draw(&mut cx);
    assert_eq!(manager.toasts().len(), 1);
    assert_eq!(manager.toasts()[0].id, second);

    // The dismissed toast's five-second timer must not remove the replacement
    // that deliberately reuses its stable id.
    cx.executor().advance_clock(Duration::from_secs(6));
    cx.run_until_parked();
    assert_eq!(manager.toasts().len(), 1);
    assert_eq!(manager.toasts()[0].title, "Reused identity");

    cx.update(|_, cx| {
        assert!(
            !manager.push_with_id(ToastItem::new(second, "Duplicate live id"), cx),
            "live ids cannot be duplicated"
        );
        manager.clear(cx);
    });
    draw(&mut cx);
    assert!(manager.toasts().is_empty());
}

#[test]
fn settings_text_and_number_rows_keep_their_values_independent() {
    apply_theme(false);
    let controller_slot = Rc::new(RefCell::new(None::<SettingsController>));
    let mut app = TestAppContext::single();
    let (_view, mut cx) = app.add_window_view({
        let controller_slot = controller_slot.clone();
        move |window, cx| {
            vgui::VguiRoot::new(cx, window.window_handle(), move || {
                let controller = SettingsController::new(Settings::new());
                *controller_slot.borrow_mut() = Some(controller.clone());
                let panel = SettingPanel::new("Network", Settings::new())
                    .row(SettingRow::text("host", "Host").default_value("localhost"))
                    .row(SettingRow::number("port", "Port").default_value(8080.0))
                    .row(SettingRow::text("nickname", "Nickname"))
                    .row(
                        SettingRow::number("retries", "Retries")
                            .default_value(3.0)
                            .numeric_range(Some(0.0), Some(10.0), 1.0),
                    );
                gpui::div()
                    .w(px(420.))
                    .child(settings_panel_with_controller(panel, controller))
            })
        }
    });
    draw(&mut cx);
    let controller = controller_slot
        .borrow()
        .clone()
        .expect("settings controller");

    // The four inputs follow their stable row order.
    cx.update(|window, cx| window.focus_next(cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("example.test");
    cx.run_until_parked();
    cx.update(|window, cx| window.focus_next(cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("9000");
    cx.run_until_parked();

    cx.update(|window, cx| window.focus_next(cx));
    cx.run_until_parked();
    cx.simulate_input("ada");
    cx.run_until_parked();

    cx.update(|window, cx| window.focus_next(cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("5");
    cx.run_until_parked();
    draw(&mut cx);

    let snapshot = controller.snapshot();
    assert_eq!(snapshot.string("host"), Some("example.test"));
    assert_eq!(snapshot.number("port"), Some(9000.0));
    assert_eq!(snapshot.string("nickname"), Some("ada"));
    assert_eq!(snapshot.number("retries"), Some(5.0));

    // Updating one key must not change another row's value.
    cx.update(|_, cx| controller.set_string("host", "example.org", cx));
    draw(&mut cx);
    let snapshot = controller.snapshot();
    assert_eq!(snapshot.string("host"), Some("example.org"));
    assert_eq!(snapshot.string("nickname"), Some("ada"));
    assert_eq!(snapshot.number("port"), Some(9000.0));
    assert_eq!(snapshot.number("retries"), Some(5.0));
}

#[test]
fn attachment_retry_and_remove_forward_stable_ids() {
    apply_theme(false);
    let events = Rc::new(RefCell::new(Vec::<(&'static str, String)>::new()));
    let mut app = TestAppContext::single();
    let (_view, mut cx) = app.add_window_view({
        let events = events.clone();
        move |window, cx| {
            vgui::VguiRoot::new(cx, window.window_handle(), move || {
                let attachments = vec![
                    (
                        Attachment::new("display-one.bin", 128).id("upload-1"),
                        AttachmentStatus::Error {
                            message: "failed".into(),
                        },
                    ),
                    (
                        Attachment::new("display-two.bin", 256).id("upload-2"),
                        AttachmentStatus::Error {
                            message: "failed".into(),
                        },
                    ),
                ];
                let retry_events = events.clone();
                let remove_events = events.clone();
                let list = attachment_list_with_actions(
                    attachments,
                    Some(Rc::new(move |id, _| {
                        remove_events.borrow_mut().push(("remove", id.into()));
                    })),
                    Some(Rc::new(move |id, _| {
                        retry_events.borrow_mut().push(("retry", id.into()));
                    })),
                    None,
                    None,
                );
                gpui::div().w(px(480.)).child(list)
            })
        }
    });
    draw(&mut cx);

    // Each 280px card places Retry immediately before its remove control.
    // Activate the first retry and the second card's remove button.
    click(&mut cx, 214., 36.);
    draw(&mut cx);
    click(&mut cx, 258., 91.);
    draw(&mut cx);

    let events = events.borrow();
    assert_eq!(
        events.as_slice(),
        &[
            ("retry", "upload-1".to_string()),
            ("remove", "upload-2".to_string())
        ]
    );
}
