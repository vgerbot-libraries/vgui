//! Copy-to-clipboard control with transient copied feedback.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{AnyElement, App, SharedString};
use vgui::{on_cleanup, set_timeout, write_text, TimeoutHandle};

use super::button::{button, ButtonProps};
use crate::state_style::StateStyles;

/// Receives the copied value after it has been written to the clipboard.
pub type CopiedHandler = Box<dyn Fn(&str, &mut App) + 'static>;

/// Renders the button contents for the current copied state.
pub type ClipboardContentRenderer = Rc<dyn Fn(bool) -> AnyElement>;

/// Props for [`clipboard`].
pub struct ClipboardProps {
    pub value: String,
    pub accessibility_label: Option<SharedString>,
    pub styles: StateStyles,
    pub content: ClipboardContentRenderer,
    pub on_copied: Option<CopiedHandler>,
}

/// Render a button that copies a fixed value and shows feedback for two seconds.
pub fn clipboard(props: ClipboardProps) -> AnyElement {
    let ClipboardProps {
        value,
        accessibility_label,
        styles,
        content,
        on_copied,
    } = props;
    let (copied, set_copied) = vgui::create_signal(false);
    let timer = Rc::new(RefCell::new(None::<TimeoutHandle>));

    on_cleanup({
        let timer = timer.clone();
        move || {
            timer.borrow_mut().take();
        }
    });

    let on_click = {
        let timer = timer.clone();
        move |cx: &mut App| {
            write_text(value.clone(), cx);
            if let Some(on_copied) = on_copied.as_ref() {
                on_copied(&value, cx);
            }
            set_copied.set(cx, true);

            let set_copied = set_copied.clone();
            let next = set_timeout(
                move |cx| {
                    let _ = set_copied.set(cx, false);
                },
                Duration::from_secs(2),
            );
            *timer.borrow_mut() = Some(next);
        }
    };

    let is_copied = copied.get();
    let accessibility_label = Some(
        accessibility_label
            .unwrap_or_else(|| SharedString::from(if is_copied { "Copied" } else { "Copy" })),
    );

    button(ButtonProps {
        disabled: false,
        selected: is_copied,
        styles,
        accessibility_label,
        on_click: Some(Box::new(on_click)),
        children: vec![(content)(is_copied)],
    })
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui::IntoElement;

    use super::*;
    use crate::test_support::run_headless;

    #[test]
    fn click_writes_value_and_reports_it() {
        let seen = Rc::new(RefCell::new(Vec::<String>::new()));
        let observed = seen.clone();
        run_headless(
            move || {
                let seen = seen.clone();
                clipboard(ClipboardProps {
                    value: "copy-me".to_string(),
                    accessibility_label: None,
                    styles: StateStyles {
                        base: vgui::css! {
                            width: 100px;
                            height: 40px;
                            display: flex;
                        },
                        ..StateStyles::default()
                    },
                    content: Rc::new(|copied| {
                        if copied {
                            "copied".into_any_element()
                        } else {
                            "copy".into_any_element()
                        }
                    }),
                    on_copied: Some(Box::new(move |value, _| {
                        seen.borrow_mut().push(value.to_string());
                    })),
                })
            },
            |win| {
                win.draw();
                win.click(10., 10.);
                let clipboard = win
                    .cx()
                    .update(|_, cx| vgui::read_text(cx))
                    .expect("clipboard should contain text");
                assert_eq!(clipboard, "copy-me");
            },
        );
        assert_eq!(&*observed.borrow(), &["copy-me".to_string()]);
    }
}
