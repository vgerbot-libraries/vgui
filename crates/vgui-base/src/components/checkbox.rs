//! Controlled three-state checkbox behavior and accessibility.

use std::rc::Rc;

use gpui::{
    accesskit::{Role, Toggled},
    AnyElement, App, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement,
};
use vgui::{click, next_auto_id, Css};

use crate::state_style::StateStyles;

/// The controlled visual and semantic state of a checkbox.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CheckboxState {
    #[default]
    Unchecked,
    Checked,
    Indeterminate,
}

impl CheckboxState {
    /// Requested value after activating a checkbox in this state.
    pub fn next_value(self) -> bool {
        !matches!(self, Self::Checked)
    }

    fn toggled(self) -> Toggled {
        match self {
            Self::Unchecked => Toggled::False,
            Self::Checked => Toggled::True,
            Self::Indeterminate => Toggled::Mixed,
        }
    }
}

/// Requests the next checked value; the caller owns the controlled state.
pub type CheckboxChangeHandler = Box<dyn Fn(bool, &mut App) + 'static>;

/// Presentation slots for [`checkbox`].
pub struct CheckboxStyles {
    /// The interactive row containing the indicator and labels.
    pub root: StateStyles,
    /// The empty indicator box rendered before the children.
    pub indicator: Css,
}

#[doc(hidden)]
pub type IndicatorRenderer = Rc<dyn Fn(CheckboxState) -> AnyElement>;

/// Props for [`checkbox`].
pub struct CheckboxProps {
    pub state: CheckboxState,
    pub disabled: bool,
    pub accessibility_label: Option<SharedString>,
    pub styles: CheckboxStyles,
    pub on_change: Option<CheckboxChangeHandler>,
    pub children: Vec<AnyElement>,
}

/// Render a controlled checkbox with tri-state ARIA semantics.
pub fn checkbox(props: CheckboxProps) -> AnyElement {
    checkbox_with_indicator(props, None)
}

/// Render a checkbox with optional styled content inside its indicator.
#[doc(hidden)]
pub fn checkbox_with_indicator(
    props: CheckboxProps,
    indicator_renderer: Option<IndicatorRenderer>,
) -> AnyElement {
    let CheckboxProps {
        state,
        disabled,
        accessibility_label,
        styles,
        on_change,
        children,
    } = props;
    let selected = state != CheckboxState::Unchecked;
    let root_styles = styles.root.resolve_for(selected, disabled);
    let mut indicator_element = gpui::div().id(("vgui-base-checkbox-indicator", next_auto_id()));
    if let Some(render) = indicator_renderer {
        indicator_element = indicator_element.child(render(state));
    }
    let indicator = styles.indicator.apply(indicator_element);

    let mut root = gpui::div()
        .id(("vgui-base-checkbox", next_auto_id()))
        .role(Role::CheckBox)
        .aria_toggled(state.toggled())
        .tab_index(0)
        .child(indicator)
        .children(children);
    if let Some(label) = accessibility_label {
        root = root.aria_label(label);
    }
    if disabled {
        root = root.tab_stop(false);
    }
    root = root_styles.apply(root);

    if disabled {
        root = root.on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        });
    } else if let Some(on_change) = on_change {
        let next = state.next_value();
        root = root.on_click(click(move |cx| on_change(next, cx)));
    }

    root.into_any_element()
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui::{px, Modifiers, Styled};

    use super::*;
    use crate::test_support::{key_up, run_headless};

    fn activate(state: CheckboxState, disabled: bool, keyboard: bool) -> Rc<RefCell<Vec<bool>>> {
        let changes = Rc::new(RefCell::new(Vec::new()));
        let observed = changes.clone();
        run_headless(
            move || {
                let changes = changes.clone();
                checkbox(CheckboxProps {
                    state,
                    disabled,
                    accessibility_label: Some("Test checkbox".into()),
                    styles: CheckboxStyles {
                        root: StateStyles::default(),
                        indicator: Css::new(|_| {}),
                    },
                    on_change: Some(Box::new(move |checked, _| {
                        changes.borrow_mut().push(checked);
                    })),
                    children: vec![gpui::div().w(px(120.)).h(px(32.)).into_any_element()],
                })
            },
            |win| {
                win.draw();
                if keyboard {
                    win.cx().update(|window, cx| window.focus_next(cx));
                    win.key_down("enter", Modifiers::default());
                    key_up(win, "enter", Modifiers::default());
                } else {
                    win.click(10., 10.);
                }
            },
        );
        observed
    }

    #[test]
    fn unchecked_requests_true_by_click_and_keyboard() {
        assert_eq!(
            *activate(CheckboxState::Unchecked, false, false).borrow(),
            [true]
        );
        assert_eq!(
            *activate(CheckboxState::Unchecked, false, true).borrow(),
            [true]
        );
    }

    #[test]
    fn indeterminate_requests_true() {
        assert_eq!(
            *activate(CheckboxState::Indeterminate, false, false).borrow(),
            [true]
        );
    }

    #[test]
    fn checked_requests_false() {
        assert_eq!(
            *activate(CheckboxState::Checked, false, false).borrow(),
            [false]
        );
    }

    #[test]
    fn disabled_blocks_click_and_keyboard_activation() {
        let changes = activate(CheckboxState::Unchecked, true, false);
        assert!(changes.borrow().is_empty());
        let changes = activate(CheckboxState::Checked, true, true);
        assert!(changes.borrow().is_empty());
    }
}
