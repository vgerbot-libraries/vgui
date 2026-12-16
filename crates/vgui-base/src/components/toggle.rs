//! Controlled two-state toggle behavior and accessibility.

use gpui::{
    accesskit::{Role, Toggled},
    AnyElement, App, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
};
use vgui::{click, next_auto_id};

use crate::state_style::StateStyles;
use crate::traits::Selectable;

/// Requests the next pressed value; the caller owns the controlled state.
pub type ToggleChangeHandler = Box<dyn Fn(bool, &mut App) + 'static>;

/// Props for [`toggle`].
pub struct ToggleProps {
    pub pressed: bool,
    pub styles: StateStyles,
    pub on_toggle: ToggleChangeHandler,
    pub children: Vec<AnyElement>,
}

impl Selectable for ToggleProps {
    fn selected(mut self, selected: bool) -> Self {
        self.pressed = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.pressed
    }
}

/// Render a controlled toggle button with `aria-pressed` semantics.
pub fn toggle(props: ToggleProps) -> AnyElement {
    let ToggleProps {
        pressed,
        styles,
        on_toggle,
        children,
    } = props;
    let resolved = styles.resolve_for(pressed, false);

    let element = gpui::div()
        .id(("vgui-base-toggle", next_auto_id()))
        .role(Role::Button)
        .aria_toggled(Toggled::from(pressed))
        .tab_index(0)
        .children(children);
    let element = resolved.apply(element);
    element
        .on_click(click(move |cx| on_toggle(!pressed, cx)))
        .into_any_element()
}
