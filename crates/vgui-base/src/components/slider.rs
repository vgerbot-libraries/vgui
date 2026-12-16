//! Range normalization around the framework's pointer and keyboard slider.

use gpui::{AnyElement, App, IntoElement, ParentElement};
use vgui::{range_input, Css, RangeProps};

/// Receives normalized values from the range control.
pub type SliderChangeHandler = Box<dyn Fn(f64, &mut App) + 'static>;

/// Visual slot for the slider's full-width shell.
pub struct SliderStyles {
    pub root: Css,
}

impl Default for SliderStyles {
    fn default() -> Self {
        Self {
            root: Css::new(|_| {}),
        }
    }
}

/// Props for [`slider`].
pub struct SliderProps {
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub on_change: SliderChangeHandler,
    pub styles: SliderStyles,
}

/// Order inclusive range bounds and clamp `value` into that range.
pub fn normalize_value(value: f64, min: f64, max: f64) -> f64 {
    let lower = min.min(max);
    let upper = min.max(max);
    value.max(lower).min(upper)
}

/// Render a controlled range input.
///
/// The framework range widget owns dragging, track snapping and keyboard
/// handling; this wrapper normalizes controlled values and change reports.
pub fn slider(props: SliderProps) -> AnyElement {
    let SliderProps {
        value,
        min,
        max,
        step,
        on_change,
        styles,
    } = props;
    let lower = min.min(max);
    let upper = min.max(max);
    let value = normalize_value(value, min, max);
    let input = range_input(RangeProps {
        value,
        min: lower,
        max: upper,
        step,
        disabled: false,
        on_change: Some(Box::new(move |value, cx| {
            on_change(normalize_value(value, lower, upper), cx);
        })),
        style: None,
        class: None,
        id: None,
        tabindex: None,
    });

    styles
        .root
        .apply(gpui::div().child(input))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::normalize_value;

    #[test]
    fn clamps_values_to_the_range() {
        assert_eq!(normalize_value(-1.0, 0.0, 10.0), 0.0);
        assert_eq!(normalize_value(11.0, 0.0, 10.0), 10.0);
        assert_eq!(normalize_value(4.0, 0.0, 10.0), 4.0);
    }

    #[test]
    fn reversed_bounds_are_ordered() {
        assert_eq!(normalize_value(4.0, 10.0, 0.0), 4.0);
        assert_eq!(normalize_value(-1.0, 10.0, 0.0), 0.0);
        assert_eq!(normalize_value(11.0, 10.0, 0.0), 10.0);
    }
}
