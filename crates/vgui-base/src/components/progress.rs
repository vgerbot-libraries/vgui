//! Progress semantics and ratio normalization.

use gpui::{
    InteractiveElement, IntoElement, ParentElement, Role, SharedString, StatefulInteractiveElement,
    Styled,
};
use vgui::{next_auto_id, Css};

/// Visual slots: the outer track and the filled indicator.
pub struct ProgressStyles {
    pub track: Css,
    pub indicator: Css,
}

fn empty_css() -> Css {
    Css::new(|_| {})
}

impl Default for ProgressStyles {
    fn default() -> Self {
        Self {
            track: empty_css(),
            indicator: empty_css(),
        }
    }
}

/// Props for [`progress`].
pub struct ProgressProps {
    pub value: f64,
    pub max: f64,
    pub label: Option<SharedString>,
    pub styles: ProgressStyles,
}

/// Normalize `value / max` into `[0, 1]`; non-positive maxima yield zero.
pub fn progress_ratio(value: f64, max: f64) -> f64 {
    if max <= 0.0 {
        0.0
    } else {
        (value / max).clamp(0.0, 1.0)
    }
}

/// Render a controlled progress indicator.
pub fn progress(props: ProgressProps) -> gpui::AnyElement {
    let ProgressProps {
        value,
        max,
        label,
        styles,
    } = props;
    let ratio = progress_ratio(value, max);
    let indicator = styles
        .indicator
        .apply(gpui::div().w(gpui::relative(ratio as f32)));
    let mut track = styles.track.apply(
        gpui::div()
            .id(("base-progress", next_auto_id()))
            .role(Role::ProgressIndicator)
            .aria_min_numeric_value(0.0)
            .aria_max_numeric_value(max.max(0.0))
            .aria_numeric_value(value.clamp(0.0, max.max(0.0)))
            .aria_value(format!("{:.0}%", ratio * 100.0))
            .child(indicator),
    );
    if let Some(label) = label {
        track = track.aria_label(label);
    }
    track.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::progress_ratio;

    #[test]
    fn ratio_clamps_to_zero_and_one() {
        assert_eq!(progress_ratio(-4.0, 10.0), 0.0);
        assert_eq!(progress_ratio(40.0, 10.0), 1.0);
    }

    #[test]
    fn non_positive_max_has_zero_progress() {
        assert_eq!(progress_ratio(5.0, 0.0), 0.0);
        assert_eq!(progress_ratio(5.0, -1.0), 0.0);
    }

    #[test]
    fn midpoint_is_half() {
        assert_eq!(progress_ratio(5.0, 10.0), 0.5);
    }
}
