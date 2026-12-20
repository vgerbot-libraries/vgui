#![cfg(not(target_family = "wasm"))]

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    point, px, IntoElement, Modifiers, ParentElement, ScrollDelta, ScrollWheelEvent, Styled,
    TouchPhase,
};
use vgui::headless::{assert_rendered_rows, run_headless};
use vgui_shadcn::prelude::*;

fn strings(value: impl Into<String>) -> Vec<String> {
    vec![value.into()]
}

#[test]
fn hundred_thousand_row_table_materializes_only_the_viewport() {
    apply_theme(false);
    run_headless(
        || {
            let rows = (0..100_000)
                .map(|index| strings(format!("Row {index}")))
                .collect();
            let data = DataTable::new(vec![TableColumn::new("Name", 240.0)], rows)
                .viewport_height(400.0)
                .row_height(30.0);
            let (table, _state) = table(data);
            table
        },
        |win| {
            win.draw();
            assert_rendered_rows(25);
        },
    );
}

#[test]
fn wheel_scrolls_virtual_list() {
    apply_theme(false);
    let highest = Rc::new(Cell::new(0usize));
    let mut app = gpui::TestAppContext::single();
    let highest_for_window = highest.clone();
    let (_view, cx) = app.add_window_view(move |window, cx| {
        vgui::VguiRoot::new(cx, window.window_handle(), move || {
            let highest = highest_for_window.clone();
            v_virtual_list(
                10_000,
                32.0,
                192.0,
                Rc::new(move |index| {
                    highest.set(highest.get().max(index));
                    gpui::div()
                        .h(px(32.0))
                        .child(format!("Row {index}"))
                        .into_any_element()
                }),
            )
        })
    });
    let _ = cx.update(|window, cx| window.draw(cx));
    cx.simulate_event(ScrollWheelEvent {
        position: point(px(100.0), px(300.0)),
        delta: ScrollDelta::Pixels(point(px(0.0), px(-320.0))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
    });
    cx.run_until_parked();
    let _ = cx.update(|window, cx| window.draw(cx));
    assert!(
        highest.get() < 10,
        "wheel outside the viewport rendered row {}",
        highest.get()
    );
    cx.simulate_event(ScrollWheelEvent {
        position: point(px(100.0), px(96.0)),
        delta: ScrollDelta::Pixels(point(px(0.0), px(-320.0))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
    });
    cx.run_until_parked();
    let _ = cx.update(|window, cx| window.draw(cx));
    assert!(
        highest.get() >= 10,
        "highest rendered row was {}",
        highest.get()
    );
}

#[test]
fn large_virtual_list_materializes_only_the_visible_window() {
    apply_theme(false);
    run_headless(
        || {
            v_virtual_list(
                10_000,
                32.0,
                192.0,
                Rc::new(|index| {
                    gpui::div()
                        .h(px(32.0))
                        .child(format!("Row {index}"))
                        .into_any_element()
                }),
            )
        },
        |win| {
            win.draw();
            assert_rendered_rows(13);
        },
    );
}
