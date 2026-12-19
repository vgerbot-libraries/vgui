#![cfg(not(target_family = "wasm"))]

use std::cell::Cell;
use std::rc::Rc;

use gpui::{px, IntoElement, ParentElement, Styled};
use vgui::headless;

#[test]
fn escape_closes_only_top_nested_dialog() {
    let outer_closed = Rc::new(Cell::new(0));
    let inner_closed = Rc::new(Cell::new(0));
    let inner_open = Rc::new(Cell::new(true));

    headless::run_headless(
        {
            let outer_closed = outer_closed.clone();
            let inner_closed = inner_closed.clone();
            let inner_open = inner_open.clone();
            move || {
                let outer_closed = outer_closed.clone();
                let inner_closed = inner_closed.clone();
                let inner_open = inner_open.clone();
                let outer = vgui::dialog(
                    true,
                    move |_cx| outer_closed.set(outer_closed.get() + 1),
                    gpui::div().w(px(240.)).h(px(120.)).child("Outer"),
                );
                let inner = vgui::dialog(
                    inner_open.get(),
                    move |_cx| {
                        inner_open.set(false);
                        inner_closed.set(inner_closed.get() + 1);
                    },
                    gpui::div().w(px(180.)).h(px(90.)).child("Inner"),
                );
                gpui::div()
                    .size_full()
                    .child(outer)
                    .child(inner)
                    .into_any_element()
            }
        },
        |win| {
            win.draw();
            assert!(win.focused_handle().is_some());
            win.cx().simulate_keystrokes("tab");
            win.flush();
            assert!(win.focused_handle().is_some());

            win.cx().simulate_keystrokes("escape");
            win.draw();
            assert_eq!(inner_closed.get(), 1);
            assert_eq!(outer_closed.get(), 0);

            win.cx().simulate_keystrokes("escape");
            win.draw();
            assert_eq!(inner_closed.get(), 1);
            assert_eq!(outer_closed.get(), 1);
        },
    );
}
