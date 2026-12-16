//! Bounded integer stepping and controlled decrement/increment callbacks.

use std::rc::Rc;

use gpui::{AnyElement, App, IntoElement, ParentElement};
use vgui::Css;

use crate::components::button::ButtonClickHandler;

/// Render one stepper button with its activation handler and content.
/// Called with the clamped value after a step.
pub type StepperChangeHandler = Box<dyn Fn(i32, &mut App) + 'static>;
/// Renders one decrement/increment button.
pub type StepperButtonRenderer = Rc<dyn Fn(ButtonClickHandler, AnyElement) -> AnyElement>;

/// Style slots for [`stepper`].
pub struct StepperStyles {
    pub root: Css,
    pub value: Css,
}

impl Default for StepperStyles {
    fn default() -> Self {
        Self {
            root: Css::new(|_| {}),
            value: Css::new(|_| {}),
        }
    }
}

/// Props for [`stepper`].
pub struct StepperProps {
    pub value: i32,
    pub min: i32,
    pub max: i32,
    pub on_change: StepperChangeHandler,
    pub styles: StepperStyles,
    pub button: StepperButtonRenderer,
    pub decrement_icon: AnyElement,
    pub increment_icon: AnyElement,
}

/// Return the value one step lower, clamped at `min`.
pub fn decrement(value: i32, min: i32) -> i32 {
    value.saturating_sub(1).max(min)
}

/// Return the value one step higher, clamped at `max`.
pub fn increment(value: i32, max: i32) -> i32 {
    value.saturating_add(1).min(max)
}

/// Render a controlled integer stepper.
pub fn stepper(props: StepperProps) -> AnyElement {
    let StepperProps {
        value,
        min,
        max,
        on_change,
        styles,
        button,
        decrement_icon,
        increment_icon,
    } = props;
    let on_change = Rc::new(on_change);

    let decrement_handler: ButtonClickHandler = {
        let on_change = on_change.clone();
        Box::new(move |cx| on_change(decrement(value, min), cx))
    };
    let decrement = button(decrement_handler, decrement_icon);

    let value_element = styles.value.apply(gpui::div().child(format!("{value}")));

    let increment_handler: ButtonClickHandler = {
        let on_change = on_change.clone();
        Box::new(move |cx| on_change(increment(value, max), cx))
    };
    let increment = button(increment_handler, increment_icon);

    styles
        .root
        .apply(
            gpui::div()
                .child(decrement)
                .child(value_element)
                .child(increment),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{decrement, increment};

    #[test]
    fn decrement_steps_and_clamps_at_min() {
        assert_eq!(decrement(5, 0), 4);
        assert_eq!(decrement(1, 0), 0);
        assert_eq!(decrement(0, 0), 0);
    }

    #[test]
    fn increment_steps_and_clamps_at_max() {
        assert_eq!(increment(5, 10), 6);
        assert_eq!(increment(9, 10), 10);
        assert_eq!(increment(10, 10), 10);
    }

    #[test]
    fn stepping_does_not_overflow_at_integer_limits() {
        assert_eq!(decrement(i32::MIN, i32::MIN), i32::MIN);
        assert_eq!(increment(i32::MAX, i32::MAX), i32::MAX);
    }
}
