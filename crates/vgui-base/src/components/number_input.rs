//! Numeric parsing, stepping and bounds for a controlled field with steppers.

use std::rc::Rc;

use gpui::{AnyElement, App, IntoElement, ParentElement};
use vgui::{create_signal, input_cb, Css};

use super::button::{button, ButtonProps, ButtonStyles};

/// Receives a valid committed numeric value.
pub type NumberChangeHandler = Rc<dyn Fn(f64, &mut App)>;

/// Visual slots for the numeric field and its two stepper buttons.
pub struct NumberInputStyles {
    pub root: Css,
    pub input: Css,
    pub stepper: Css,
    pub increment: Css,
    pub decrement: Css,
    pub increment_hover: Css,
    pub decrement_hover: Css,
}

fn empty_css() -> Css {
    Css::new(|_| {})
}

impl Default for NumberInputStyles {
    fn default() -> Self {
        Self {
            root: empty_css(),
            input: empty_css(),
            stepper: empty_css(),
            increment: empty_css(),
            decrement: empty_css(),
            increment_hover: empty_css(),
            decrement_hover: empty_css(),
        }
    }
}

/// Props for [`number_input`].
pub struct NumberInputProps {
    pub value: f64,
    pub step: f64,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub on_change: NumberChangeHandler,
    pub styles: NumberInputStyles,
}

/// Format an integral finite value without a decimal suffix.
pub fn format_number(v: f64) -> String {
    if v.fract().abs() < f64::EPSILON && v.is_finite() {
        format!("{:.0}", v)
    } else {
        format!("{v}")
    }
}

/// Clamp `v` to the optional inclusive bounds.
pub fn clamp_number(v: f64, min: Option<f64>, max: Option<f64>) -> f64 {
    let mut v = v;
    if let Some(lo) = min {
        v = v.max(lo);
    }
    if let Some(hi) = max {
        v = v.min(hi);
    }
    v
}

/// Parse a finite number only when it lies inside the inclusive bounds.
pub fn parse_in_range(raw: &str, min: Option<f64>, max: Option<f64>) -> Option<f64> {
    let n = raw.trim().parse::<f64>().ok()?;
    if !n.is_finite() {
        return None;
    }
    let in_range = min.map(|lo| n >= lo).unwrap_or(true) && max.map(|hi| n <= hi).unwrap_or(true);
    in_range.then_some(n)
}

/// Apply one stepper delta, snapping the current value to the step grid first.
pub fn stepped_value(current: f64, step: f64, direction: i32) -> f64 {
    ((current / step).round() + direction as f64) * step
}

/// Parse the editable buffer for a stepper activation.
pub fn current_or_zero(raw: &str) -> f64 {
    raw.trim().parse().unwrap_or(0.0)
}

/// Render a controlled numeric field with increment and decrement buttons.
pub fn number_input(props: NumberInputProps) -> AnyElement {
    let NumberInputProps {
        value,
        step,
        min,
        max,
        on_change,
        styles,
    } = props;
    let NumberInputStyles {
        root,
        input,
        stepper,
        increment,
        decrement,
        increment_hover,
        decrement_hover,
    } = styles;
    let (text, set_text) = create_signal(format_number(value));

    let commit = {
        let set_text = set_text.clone();
        let on_change = on_change.clone();
        move |next: f64, cx: &mut App| {
            let next = clamp_number(next, min, max);
            set_text.set(cx, format_number(next));
            on_change(next, cx);
        }
    };

    let step_up = {
        let text = text.clone();
        let commit = commit.clone();
        button(ButtonProps {
            disabled: false,
            accessibility_label: None,
            selected: false,
            styles: ButtonStyles {
                base: increment,
                hover: Some(increment_hover),
                ..ButtonStyles::default()
            },
            on_click: Some(Box::new(move |cx| {
                let current = current_or_zero(&text.get());
                commit(stepped_value(current, step, 1), cx);
            })),
            children: vec!["\u{25B2}".into_any_element()],
        })
    };
    let step_down = {
        let text = text.clone();
        let commit = commit.clone();
        button(ButtonProps {
            disabled: false,
            accessibility_label: None,
            selected: false,
            styles: ButtonStyles {
                base: decrement,
                hover: Some(decrement_hover),
                ..ButtonStyles::default()
            },
            on_click: Some(Box::new(move |cx| {
                let current = current_or_zero(&text.get());
                commit(stepped_value(current, step, -1), cx);
            })),
            children: vec![gpui::div().child("\u{25BC}").into_any_element()],
        })
    };

    vgui::view! {
        <div style={root}>
            <input
                type="text"
                value={text.get()}
                class="flex-1 w-full"
                style={input}
                on:input={input_cb({
                    let set_text = set_text.clone();
                    let on_change = on_change.clone();
                    move |v, cx| {
                        let raw = v.to_string();
                        // Keep the buffer so the user can type "-", ".", "1." etc.,
                        // but only publish finite, in-range numbers.
                        if let Some(n) = parse_in_range(&raw, min, max) {
                            on_change(n, cx);
                        }
                        set_text.set(cx, raw);
                    }
                })}
            />
            <div style={stepper}>{step_up}{step_down}</div>
        </div>
    }
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{clamp_number, current_or_zero, format_number, parse_in_range, stepped_value};

    #[test]
    fn formats_integral_values_without_decimals() {
        assert_eq!(format_number(12.0), "12");
        assert_eq!(format_number(-0.0), "-0");
        assert_eq!(format_number(1.25), "1.25");
    }

    #[test]
    fn clamps_to_each_inclusive_bound() {
        assert_eq!(clamp_number(-2.0, Some(0.0), Some(10.0)), 0.0);
        assert_eq!(clamp_number(12.0, Some(0.0), Some(10.0)), 10.0);
        assert_eq!(clamp_number(5.0, Some(0.0), None), 5.0);
        assert_eq!(clamp_number(5.0, None, Some(4.0)), 4.0);
    }

    #[test]
    fn parses_only_finite_in_range_values() {
        assert_eq!(parse_in_range(" 4.5 ", Some(0.0), Some(10.0)), Some(4.5));
        assert_eq!(parse_in_range("11", Some(0.0), Some(10.0)), None);
        assert_eq!(parse_in_range("-1", Some(0.0), None), None);
        assert_eq!(parse_in_range("1e999", None, None), None);
        assert_eq!(parse_in_range("not a number", None, None), None);
    }

    #[test]
    fn stepping_rounds_to_the_step_grid() {
        assert_eq!(stepped_value(10.0, 5.0, 1), 15.0);
        assert_eq!(stepped_value(12.0, 5.0, 1), 15.0);
        assert_eq!(stepped_value(12.0, 5.0, -1), 5.0);
        assert_eq!(current_or_zero("invalid"), 0.0);
    }
}
