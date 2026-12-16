//! Headless link with optional URL navigation and application activation.

use gpui::{
    accesskit::Role, AnyElement, App, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement,
};
use vgui::{click, next_auto_id};

use crate::state_style::StateStyles;

/// Activation callback invoked after optional URL navigation.
pub type LinkActivateHandler = Box<dyn Fn(&mut App) + 'static>;

/// Props for [`link`].
pub struct LinkProps {
    pub href: Option<String>,
    pub disabled: bool,
    pub accessibility_label: Option<SharedString>,
    pub styles: StateStyles,
    pub on_activate: Option<LinkActivateHandler>,
    pub children: Vec<AnyElement>,
}

/// Render a focusable link. A nonempty `href` is opened before
/// `on_activate`; disabled links neither navigate nor activate.
pub fn link(props: LinkProps) -> AnyElement {
    let LinkProps {
        href,
        disabled,
        accessibility_label,
        styles,
        on_activate,
        children,
    } = props;
    let resolved = styles.resolve_for(false, disabled);

    let mut element = gpui::div()
        .id(("vgui-base-link", next_auto_id()))
        .role(Role::Link)
        .tab_index(0)
        .children(children);
    if let Some(label) = accessibility_label {
        element = element.aria_label(label);
    }
    if disabled {
        element = element.tab_stop(false);
    }
    element = resolved.apply(element);

    if disabled {
        element = element.on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        });
    } else if on_activate.is_some() || href.as_ref().is_some_and(|href| !href.is_empty()) {
        element = element.on_click(click(move |cx| {
            if let Some(href) = href.as_ref().filter(|href| !href.is_empty()) {
                cx.open_url(href);
            }
            if let Some(on_activate) = on_activate.as_ref() {
                on_activate(cx);
            }
        }));
    }

    element.into_any_element()
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui::{IntoElement, Modifiers};

    use super::*;
    use crate::test_support::run_headless;

    fn props(disabled: bool, activated: Rc<Cell<u32>>) -> LinkProps {
        LinkProps {
            href: None,
            disabled,
            accessibility_label: None,
            styles: StateStyles {
                base: vgui::css! {
                    width: 120px;
                    height: 30px;
                },
                ..StateStyles::default()
            },
            on_activate: Some(Box::new(move |_| activated.set(activated.get() + 1))),
            children: vec![gpui::div().child("link").into_any_element()],
        }
    }

    #[test]
    fn click_activates_an_enabled_link() {
        let activated = Rc::new(Cell::new(0));
        let observed = activated.clone();
        run_headless(
            move || link(props(false, activated.clone())),
            |win| {
                win.draw();
                win.click(10., 10.);
                assert_eq!(observed.get(), 1);
            },
        );
    }

    #[test]
    fn disabled_link_does_not_activate() {
        let activated = Rc::new(Cell::new(0));
        let observed = activated.clone();
        run_headless(
            move || link(props(true, activated.clone())),
            |win| {
                win.draw();
                win.click(10., 10.);
                assert_eq!(observed.get(), 0);
            },
        );
    }

    #[test]
    fn focused_enter_key_activates() {
        let activated = Rc::new(Cell::new(0));
        let observed = activated.clone();
        run_headless(
            move || link(props(false, activated.clone())),
            |win| {
                win.draw();
                win.cx().update(|window, cx| window.focus_next(cx));
                win.key_down("enter", Modifiers::default());
                crate::test_support::key_up(win, "enter", Modifiers::default());
                assert_eq!(observed.get(), 1);
            },
        );
    }
}
