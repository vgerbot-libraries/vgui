#![cfg(not(target_family = "wasm"))]

use std::cell::Cell;
use std::rc::Rc;

use gpui::{px, IntoElement, Modifiers, ParentElement, Styled, TestAppContext};
use vgui_shadcn::prelude::*;

#[test]
fn divider_keyboard_nudges_and_commits_once_per_key() {
    apply_theme(false);
    let commits = Rc::new(Cell::new(0));
    let last = Rc::new(Cell::new(0.0));
    let mut app = TestAppContext::single();
    let (_view, cx) = app.add_window_view({
        let commits = commits.clone();
        let last = last.clone();
        move |window, cx| {
            vgui::VguiRoot::new(cx, window.window_handle(), move || {
                let commits = commits.clone();
                let last = last.clone();
                let mut options = ResizableOptions::default();
                options.min_first = 64.0;
                options.on_resize_end = Some(Rc::new(move |pane, _cx| {
                    commits.set(commits.get() + 1);
                    last.set(pane);
                }));
                let split = h_resizable_with_options(
                    gpui::div().w_full().h(px(80.)).into_any_element(),
                    gpui::div().w_full().h(px(80.)).into_any_element(),
                    120.,
                    400.,
                    options,
                );
                vgui::view! { <div>{split}</div> }
            })
        }
    });
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    let focus = cx.update(|window, cx| window.focused(cx));
    assert!(focus.is_none(), "divider starts unfocused");

    cx.update(|window, cx| window.focus_next(cx));
    cx.run_until_parked();
    assert!(cx.update(|window, cx| window.focused(cx)).is_some());

    cx.simulate_keystrokes("right");
    cx.run_until_parked();
    assert_eq!(last.get(), 128.0);
    assert_eq!(commits.get(), 1);

    cx.simulate_keystrokes("shift-right");
    cx.run_until_parked();
    assert_eq!(last.get(), 176.0);
    assert_eq!(commits.get(), 2);

    cx.simulate_keystrokes("home");
    cx.run_until_parked();
    assert_eq!(last.get(), 64.0);
    assert_eq!(commits.get(), 3);

    cx.simulate_keystrokes("end");
    cx.run_until_parked();
    assert_eq!(last.get(), 336.0, "total minus custom minimum");
    assert_eq!(commits.get(), 4);
}
