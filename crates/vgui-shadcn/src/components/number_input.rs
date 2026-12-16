//! Numeric entry with increment/decrement steppers.
//!
//! A text field paired with ▲ / ▼ stepper buttons. Typing is free-form while
//! focused; the buffer is parsed on every change and `on_change` fires only for
//! in-range finite numbers. Steppers snap to the nearest whole `step` and clamp
//! to `min`/`max`.

use std::rc::Rc;

use gpui::{AnyElement, App};
use vgui::prelude::*;
use vgui_base::components::number_input::{
    number_input as base_number_input, NumberInputProps, NumberInputStyles,
};

/// Controlled numeric field with steppers.
///
/// - `value` — current numeric value (also the initial edit buffer).
/// - `step` — increment applied by the stepper buttons.
/// - `min`/`max` — optional inclusive bounds.
/// - `on_change` — called with the new value after a valid edit or step.
pub fn number_input(
    value: f64,
    step: f64,
    min: Option<f64>,
    max: Option<f64>,
    on_change: Rc<dyn Fn(f64, &mut App)>,
) -> AnyElement {
    base_number_input(NumberInputProps {
        value,
        step,
        min,
        max,
        on_change,
        styles: NumberInputStyles {
            root: css! {
                display: flex;
                flex-direction: row;
                align-items: stretch;
                background: var(--background);
                border-width: 1px;
                border-style: solid;
                border-color: var(--input);
                border-radius: var(--radius);
                height: 36px;
                width: 140px;
            },
            input: css! {
                border-width: 0;
                background: var(--background);
                color: var(--foreground);
                padding: 4px 8px;
                min-width: 0;
                min-height: 0;
            },
            stepper: css! {
                display: flex;
                flex-direction: column;
                border-left-width: 1px;
                border-style: solid;
                border-color: var(--border);
                width: 26px;
            },
            increment: css! {
                flex: 1;
                border-width: 0;
                border-bottom-width: 1px;
                border-style: solid;
                border-color: var(--border);
                background: var(--background);
                color: var(--muted-foreground);
                cursor: pointer;
                text-align: center;
                font-size: 9px;
                padding: 0px;
            },
            decrement: css! {
                flex: 1;
                border-width: 0;
                background: var(--background);
                color: var(--muted-foreground);
                cursor: pointer;
                text-align: center;
                font-size: 9px;
                padding: 0px;
            },
            increment_hover: css! { background: var(--accent); color: var(--foreground); },
            decrement_hover: css! { background: var(--accent); color: var(--foreground); },
        },
    })
}
