//! Headless modal dialog contract.
//!
//! The focus-trap modal behavior (deferred layer, focus save/restore, Tab
//! cycling, Escape and click-outside dismissal) is a framework primitive in
//! [`vgui::dialog`]. This module fixes the base-layer entry point as an
//! explicit props struct so behavior components share one contract; it adds
//! no presentation of its own. The style layer supplies the card chrome.

use gpui::{AnyElement, App};

/// The framework modal primitive, re-exported for callers that need the
/// bare three-argument form instead of [`DialogProps`].
pub use vgui::dialog as framework_dialog;

/// Props for the headless [`dialog`].
pub struct DialogProps {
    /// When false, the dialog renders nothing and has no layout impact.
    pub open: bool,
    /// Called on Escape, backdrop click-outside, or programmatic dismissal.
    pub on_close: Box<dyn Fn(&mut App) + 'static>,
    /// The dialog body. The style layer wraps this in card chrome.
    pub content: AnyElement,
}

/// Render a headless modal dialog. Focus management and dismissal are owned
/// by the framework; this wrapper only canonicalizes the props contract.
pub fn dialog(props: DialogProps) -> AnyElement {
    let DialogProps {
        open,
        on_close,
        content,
    } = props;
    vgui::dialog(open, on_close, content)
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui::{px, InteractiveElement, IntoElement, Modifiers, Styled};

    use super::*;
    use crate::test_support::run_headless;

    fn content() -> AnyElement {
        gpui::div()
            .id("dialog-body")
            .w(px(10.))
            .h(px(10.))
            .into_any_element()
    }

    #[test]
    fn closed_dialog_draws_without_layout_or_dismissal() {
        let closed = Rc::new(Cell::new(0u32));
        let observed = closed.clone();
        run_headless(
            move || {
                let closed = closed.clone();
                dialog(DialogProps {
                    open: false,
                    on_close: Box::new(move |_| closed.set(closed.get() + 1)),
                    content: content(),
                })
            },
            |win| {
                win.draw();
                win.key_down("escape", Modifiers::default());
                assert_eq!(observed.get(), 0, "a closed dialog never dismisses");
            },
        );
    }

    #[test]
    fn escape_requests_close() {
        let closed = Rc::new(Cell::new(0u32));
        let observed = closed.clone();
        run_headless(
            move || {
                let closed = closed.clone();
                dialog(DialogProps {
                    open: true,
                    on_close: Box::new(move |_| closed.set(closed.get() + 1)),
                    content: content(),
                })
            },
            |win| {
                win.draw();
                win.key_down("escape", Modifiers::default());
                assert_eq!(observed.get(), 1);
            },
        );
    }

    #[test]
    fn backdrop_click_outside_content_requests_close() {
        let closed = Rc::new(Cell::new(0u32));
        let observed = closed.clone();
        run_headless(
            move || {
                let closed = closed.clone();
                dialog(DialogProps {
                    open: true,
                    on_close: Box::new(move |_| closed.set(closed.get() + 1)),
                    content: content(),
                })
            },
            |win| {
                win.draw();
                win.cx().update(|_, _| {});
                win.draw();
                // The content is a 10px card centered in a full-screen
                // backdrop; a point well away from both the card and the
                // window resize edges lands outside the content.
                win.click(50., 50.);
                assert_eq!(observed.get(), 1);
            },
        );
    }
}
