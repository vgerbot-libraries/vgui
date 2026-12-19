#![cfg(not(target_family = "wasm"))]

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    px, InteractiveElement, IntoElement, Modifiers, ParentElement, StatefulInteractiveElement,
    Styled,
};
use vgui::headless;

#[test]
fn headless_driver_draws_focuses_types_and_uses_clipboard() {
    let keys = Rc::new(RefCell::new(String::new()));
    headless::run_headless(
        {
            let keys = keys.clone();
            move || {
                let keys = keys.clone();
                gpui::div()
                    .id("driver-surface")
                    .focusable()
                    .tab_index(0)
                    .w(px(300.0))
                    .h(px(120.0))
                    .on_key_down(move |event: &gpui::KeyDownEvent, _window, _cx| {
                        if let Some(text) = &event.keystroke.key_char {
                            keys.borrow_mut().push_str(text);
                        }
                    })
                    .into_any_element()
            }
        },
        |win| {
            win.draw();
            assert_eq!(win.clipboard_text(), None);
            win.set_clipboard_text("copied text");
            assert_eq!(win.clipboard_text().as_deref(), Some("copied text"));

            win.cx().update(|window, cx| window.focus_next(cx));
            win.flush();
            assert!(win.focused_handle().is_some());
            win.type_text("abc");
            win.flush();
            assert_eq!(keys.borrow().as_str(), "abc");
            win.key_up("a", Modifiers::default());
        },
    );
}
