use std::rc::Rc;

use vgui::prelude::*;
use vgui_base::components::stepper::{
    stepper as base_stepper, StepperButtonRenderer, StepperChangeHandler, StepperProps,
    StepperStyles,
};

use crate::components::{Button, ButtonSize, ButtonVariant};
use crate::icons;

#[vgui_component]
pub fn stepper(
    value: i32,
    min: i32,
    max: i32,
    on_change: StepperChangeHandler,
) -> impl gpui::IntoElement {
    let button: StepperButtonRenderer = Rc::new(|on_click, children| {
        Button {
            variant: ButtonVariant::Outline,
            size: ButtonSize::Icon,
            on_click,
            children: vec![children],
        }
        .into_any_element()
    });

    base_stepper(StepperProps {
        value,
        min,
        max,
        on_change,
        styles: StepperStyles {
            root: css! {
                display: flex;
                flex-direction: row;
                align-items: center;
                gap: 8px;
            },
            value: css! { min-width: 32px; text-align: center; color: var(--foreground); },
        },
        button,
        decrement_icon: icons::CHEVRON_LEFT.to_string().into_any_element(),
        increment_icon: icons::CHEVRON_RIGHT.to_string().into_any_element(),
    })
}
