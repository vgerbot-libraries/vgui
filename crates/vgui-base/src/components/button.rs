//! Headless button: interaction and accessibility without presentation.
//!
//! The control owns the button role, keyboard focus entry, disabled
//! activation blocking and click forwarding. All visuals — including cursor,
//! colors, sizes and radii — arrive through [`ButtonStyles`] slots; the
//! default control renders with zero presentation styles.

use gpui::{
    accesskit::Role, AnyElement, App, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement,
};
use vgui::{click, next_auto_id};

use crate::state_style::StateStyles;
use crate::traits::{Disableable, Selectable};

/// Semantic style slots for [`button`].
pub type ButtonStyles = StateStyles;

/// Click callback invoked only when the button is enabled.
pub type ButtonClickHandler = Box<dyn Fn(&mut App) + 'static>;

/// Props for the headless [`button`].
pub struct ButtonProps {
    /// When true, pointer and keyboard activation is blocked.
    pub disabled: bool,
    /// Application-controlled selected state (visuals come from the
    /// `styles.selected` slot).
    pub selected: bool,
    pub styles: ButtonStyles,
    pub accessibility_label: Option<SharedString>,
    pub on_click: Option<ButtonClickHandler>,
    pub children: Vec<AnyElement>,
}

impl Disableable for ButtonProps {
    fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    fn is_disabled(&self) -> bool {
        self.disabled
    }
}

impl Selectable for ButtonProps {
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.selected
    }
}

/// Render a headless button.
///
/// Structural behavior only: an auto id, the `Button` role, tab focus entry,
/// disabled activation blocking and click forwarding. Resting and
/// hover/active/focus styles are taken from [`ButtonProps::styles`].
pub fn button(props: ButtonProps) -> AnyElement {
    let ButtonProps {
        disabled,
        selected,
        styles,
        on_click,
        children,
        accessibility_label,
    } = props;

    let resolved = styles.resolve_for(selected, disabled);

    let mut element = gpui::div()
        .id(("vgui-base-button", next_auto_id()))
        .role(Role::Button)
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
        // Swallow the press so it cannot activate an ancestor control.
        element = element.on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        });
    } else if let Some(on_click) = on_click {
        element = element.on_click(click(move |cx| on_click(cx)));
    }

    element.into_any_element()
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui::{px, IntoElement, Modifiers, Styled};

    use super::*;
    use crate::test_support::run_headless;

    fn props(clicked: Rc<Cell<u32>>, disabled: bool) -> ButtonProps {
        ButtonProps {
            disabled,
            accessibility_label: None,
            selected: false,
            styles: ButtonStyles::default(),
            on_click: Some(Box::new(move |_| clicked.set(clicked.get() + 1))),
            children: vec![gpui::div().w(px(100.)).h(px(40.)).into_any_element()],
        }
    }

    #[test]
    fn click_fires_the_handler() {
        let clicked = Rc::new(Cell::new(0));
        let observed = clicked.clone();
        run_headless(
            move || button(props(clicked.clone(), false)),
            |win| {
                win.draw();
                assert_eq!(observed.get(), 0);
                win.click(10., 10.);
                assert_eq!(observed.get(), 1);
            },
        );
    }

    #[test]
    fn disabled_blocks_activation() {
        let clicked = Rc::new(Cell::new(0));
        let observed = clicked.clone();
        run_headless(
            move || button(props(clicked.clone(), true)),
            |win| {
                win.draw();
                win.click(10., 10.);
                assert_eq!(observed.get(), 0);
            },
        );
    }

    #[test]
    fn focused_enter_key_activates() {
        let clicked = Rc::new(Cell::new(0u32));
        let observed = clicked.clone();
        run_headless(
            move || button(props(clicked.clone(), false)),
            |win| {
                win.draw();
                win.cx().update(|window, cx| window.focus_next(cx));
                win.key_down("enter", Modifiers::default());
                crate::test_support::key_up(win, "enter", Modifiers::default());
                assert_eq!(observed.get(), 1);
            },
        );
    }

    #[test]
    fn draws_without_any_styles_or_handler() {
        run_headless(
            || {
                button(ButtonProps {
                    disabled: false,
                    selected: false,
                    accessibility_label: None,
                    styles: ButtonStyles::default(),
                    on_click: None,
                    children: Vec::new(),
                })
            },
            |win| win.draw(),
        );
    }
}
