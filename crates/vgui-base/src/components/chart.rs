//! Scaling and pie-proportion calculations for canvas charts.
//!
//! Colors, fonts, padding, bar widths and canvas painting remain in the style
//! layer.

use std::f32::consts::PI;

/// Start angle of the first pie slice, in radians.
pub const PIE_START_ANGLE: f32 = -PI / 2.0;

/// Zero-based vertical scale shared by bar and line charts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeriesScale {
    min: f64,
    max: f64,
}

impl SeriesScale {
    /// Build a scale that includes zero and all finite values.
    pub fn new(values: &[f64]) -> Self {
        let (min, max) = series_bounds(values);
        Self { min, max }
    }

    /// The normalized `(min, max)` bounds.
    pub fn bounds(&self) -> (f64, f64) {
        (self.min, self.max)
    }

    /// Normalize `value` into the scale's `[0, 1]` data range.
    pub fn ratio(&self, value: f64) -> f64 {
        (value - self.min) / (self.max - self.min)
    }

    /// Inverse of [`Self::ratio`]: interpolate a value at `ratio` in `[0, 1]`.
    pub fn value_at(&self, ratio: f64) -> f64 {
        self.min + ratio * (self.max - self.min)
    }
}

/// Calculate chart bounds that include zero. A zero-height range is expanded
/// to one unit so ratios never divide by zero.
pub fn series_bounds(values: &[f64]) -> (f64, f64) {
    let mut min = 0.0f64;
    let mut max = 0.0f64;
    for &value in values {
        if value.is_finite() {
            min = min.min(value);
            max = max.max(value);
        }
    }
    if (max - min).abs() < f64::EPSILON {
        max = min + 1.0;
    }
    (min, max)
}

fn pie_weight(value: f64) -> f64 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

/// Sum the non-negative finite pie weights.
pub fn pie_total<'a>(values: impl IntoIterator<Item = &'a f64>) -> f64 {
    values
        .into_iter()
        .fold(0.0, |total, &value| total + pie_weight(value))
}

/// A slice's fraction of the total. Empty and zero totals produce zero.
pub fn pie_fraction(value: f64, total: f64) -> f64 {
    let weight = pie_weight(value);
    if total > 0.0 && total.is_finite() {
        weight / total
    } else {
        0.0
    }
}

/// Start and sweep angles for one pie slice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PieAngle {
    pub start: f32,
    pub sweep: f32,
}

impl PieAngle {
    /// End angle in radians.
    pub fn end(&self) -> f32 {
        self.start + self.sweep
    }
}

/// Calculate one angle per input value, preserving slice order and indices.
///
/// Zero and negative weights receive a zero sweep at the current angle.
pub fn pie_angles<'a>(values: impl IntoIterator<Item = &'a f64> + Clone) -> Vec<PieAngle> {
    let total = pie_total(values.clone());
    let mut start = PIE_START_ANGLE;
    values
        .into_iter()
        .map(|value| {
            let fraction = pie_fraction(*value, total);
            let sweep = (fraction as f32) * 2.0 * PI;
            let angle = PieAngle { start, sweep };
            start += sweep;
            angle
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_series_gets_unit_scale() {
        assert_eq!(series_bounds(&[]), (0.0, 1.0));
        assert_eq!(SeriesScale::new(&[]).ratio(0.0), 0.0);
    }

    #[test]
    fn zero_range_is_expanded_to_avoid_division_by_zero() {
        let scale = SeriesScale::new(&[0.0, 0.0]);
        assert_eq!(scale.bounds(), (0.0, 1.0));
        assert_eq!(scale.ratio(0.0), 0.0);
        assert_eq!(scale.ratio(1.0), 1.0);
    }

    #[test]
    fn bounds_include_zero_for_positive_and_negative_values() {
        assert_eq!(series_bounds(&[2.0, 8.0]), (0.0, 8.0));
        assert_eq!(series_bounds(&[-4.0, -2.0]), (-4.0, 0.0));
        assert_eq!(series_bounds(&[-2.0, 4.0]), (-2.0, 4.0));
    }

    #[test]
    fn pie_percentages_ignore_negative_and_non_finite_weights() {
        let values = [2.0, 3.0, -5.0, f64::NAN];
        let total = pie_total(&values);
        assert_eq!(total, 5.0);
        assert_eq!(pie_fraction(values[0], total), 0.4);
        assert_eq!(pie_fraction(values[1], total), 0.6);
        assert_eq!(pie_fraction(values[2], total), 0.0);
    }

    #[test]
    fn empty_and_zero_total_pies_have_no_sweep() {
        assert!(pie_angles(&[]).is_empty());
        let angles = pie_angles(&[0.0, -1.0]);
        assert_eq!(angles.len(), 2);
        assert!(angles.iter().all(|angle| angle.sweep == 0.0));
        assert_eq!(angles[0].start, PIE_START_ANGLE);
        assert_eq!(angles[1].start, PIE_START_ANGLE);
    }

    #[test]
    fn pie_angles_are_proportional_and_advance_in_order() {
        let angles = pie_angles(&[1.0, 1.0, 2.0]);
        assert_eq!(angles[0].sweep, PI / 2.0);
        assert_eq!(angles[1].start, angles[0].end());
        assert_eq!(angles[1].sweep, PI / 2.0);
        assert_eq!(angles[2].start, angles[1].end());
        assert_eq!(angles[2].sweep, PI);
        assert!((angles[2].end() - (PIE_START_ANGLE + 2.0 * PI)).abs() < 1e-6);
    }
}
