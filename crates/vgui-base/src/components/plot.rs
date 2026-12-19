//! Cartesian plot data, domain normalization and scale calculations.
//!
//! This module owns no canvas painting, colors, fonts or margins. Consumers
//! receive normalized domains and plot-relative coordinates and apply their
//! own presentation geometry.

/// A visible data window: `((xmin, xmax), (ymin, ymax))`.
pub type PlotDomain = ((f32, f32), (f32, f32));

const UNIT_DOMAIN: PlotDomain = ((0.0, 1.0), (0.0, 1.0));

/// One named scatter series.
#[derive(Clone)]
pub struct PlotSeries {
    /// Legend label.
    pub label: String,
    /// `(x, y)` samples in data coordinates.
    pub points: Vec<(f32, f32)>,
}

impl PlotSeries {
    /// Create a series from samples.
    pub fn new(label: impl Into<String>, points: Vec<(f32, f32)>) -> Self {
        Self {
            label: label.into(),
            points,
        }
    }
}

/// Plot data and axis configuration, independent of canvas dimensions.
#[derive(Clone, Default)]
pub struct Plot {
    series: Vec<PlotSeries>,
    x_label: Option<String>,
    y_label: Option<String>,
    domain: Option<PlotDomain>,
}

/// The owned data and labels of a [`Plot`].
pub struct PlotParts {
    pub series: Vec<PlotSeries>,
    pub x_label: Option<String>,
    pub y_label: Option<String>,
    pub domain: Option<PlotDomain>,
}

impl Plot {
    /// Start an empty plot.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a scatter series.
    pub fn series(mut self, series: PlotSeries) -> Self {
        self.series.push(series);
        self
    }

    /// Set the horizontal axis title.
    pub fn x_label(mut self, label: impl Into<String>) -> Self {
        self.x_label = Some(label.into());
        self
    }

    /// Set the vertical axis title.
    pub fn y_label(mut self, label: impl Into<String>) -> Self {
        self.y_label = Some(label.into());
        self
    }

    /// Pin the visible data window `((xmin, xmax), (ymin, ymax))`.
    pub fn domain(mut self, x: (f32, f32), y: (f32, f32)) -> Self {
        self.domain = Some((x, y));
        self
    }

    /// Return the explicit domain, if one was set.
    pub fn explicit_domain(&self) -> Option<PlotDomain> {
        self.domain
    }

    /// Resolve the explicit domain or the normalized bounds of all series.
    pub fn resolved_domain(&self) -> PlotDomain {
        match self.domain {
            Some(domain) => normalize_domain(domain),
            None => data_bounds(&self.series),
        }
    }

    /// Build a scale for the resolved data domain.
    pub fn scale(&self) -> PlotScale {
        PlotScale::new(self.resolved_domain())
    }

    /// Consume the plot into its owned data and labels.
    pub fn into_parts(self) -> PlotParts {
        PlotParts {
            series: self.series,
            x_label: self.x_label,
            y_label: self.y_label,
            domain: self.domain,
        }
    }
}

/// Normalize both axes of an explicit domain.
pub fn normalize_domain(domain: PlotDomain) -> PlotDomain {
    (normalize_axis(domain.0), normalize_axis(domain.1))
}

fn normalize_axis((min, max): (f32, f32)) -> (f32, f32) {
    if !min.is_finite() || !max.is_finite() {
        return (0.0, 1.0);
    }
    if (max - min).abs() < f32::EPSILON {
        let expanded = min + 1.0;
        if expanded.is_finite() && expanded != min {
            (min, expanded)
        } else {
            (0.0, 1.0)
        }
    } else {
        (min, max)
    }
}

/// Calculate normalized data bounds for all finite samples.
pub fn data_bounds(series: &[PlotSeries]) -> PlotDomain {
    let mut xmin = f32::INFINITY;
    let mut xmax = f32::NEG_INFINITY;
    let mut ymin = f32::INFINITY;
    let mut ymax = f32::NEG_INFINITY;

    for series in series {
        for &(x, y) in &series.points {
            if x.is_finite() {
                xmin = xmin.min(x);
                xmax = xmax.max(x);
            }
            if y.is_finite() {
                ymin = ymin.min(y);
                ymax = ymax.max(y);
            }
        }
    }

    let x = if xmin.is_finite() {
        normalize_axis((xmin, xmax))
    } else {
        UNIT_DOMAIN.0
    };
    let y = if ymin.is_finite() {
        normalize_axis((ymin, ymax))
    } else {
        UNIT_DOMAIN.1
    };
    (x, y)
}

/// A resolved Cartesian domain used to map samples into plot geometry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlotScale {
    domain: PlotDomain,
}

impl PlotScale {
    /// Create a scale, normalizing degenerate or non-finite axes.
    pub fn new(domain: PlotDomain) -> Self {
        Self {
            domain: normalize_domain(domain),
        }
    }

    /// Create a scale from normalized series bounds.
    pub fn from_series(series: &[PlotSeries]) -> Self {
        Self {
            domain: data_bounds(series),
        }
    }

    /// The resolved `((xmin, xmax), (ymin, ymax))` domain.
    pub fn domain(&self) -> PlotDomain {
        self.domain
    }

    /// Horizontal position as a fraction of the plot width.
    pub fn x_fraction(&self, x: f32) -> f32 {
        let (min, max) = self.domain.0;
        ((x as f64 - min as f64) / (max as f64 - min as f64)) as f32
    }

    /// Vertical position from the bottom as a fraction of the plot height.
    pub fn y_fraction(&self, y: f32) -> f32 {
        let (min, max) = self.domain.1;
        ((y as f64 - min as f64) / (max as f64 - min as f64)) as f32
    }

    /// Map `x` to an offset from the left edge of a `plot_width` area.
    pub fn map_x(&self, x: f32, plot_width: f32) -> f32 {
        self.x_fraction(x) * plot_width
    }

    /// Map `y` to an offset from the top edge of a `plot_height` area.
    pub fn map_y(&self, y: f32, plot_height: f32) -> f32 {
        (1.0 - self.y_fraction(y)) * plot_height
    }

    /// Generate `intervals + 1` evenly spaced horizontal tick values.
    pub fn x_ticks(&self, intervals: usize) -> Vec<f32> {
        ticks(self.domain.0, intervals)
    }

    /// Generate `intervals + 1` evenly spaced vertical tick values.
    pub fn y_ticks(&self, intervals: usize) -> Vec<f32> {
        ticks(self.domain.1, intervals)
    }
}

/// One point selected near a pointer position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NearestPoint {
    pub series: usize,
    pub point: usize,
    pub x: f32,
    pub y: f32,
    /// Squared distance in normalized plot coordinates.
    pub distance_squared: f32,
}

impl PlotScale {
    /// Find the sample nearest to a pointer in plot-local pixel coordinates.
    ///
    /// Both axes are normalized by the plot dimensions before comparing, so a
    /// wide plot does not make horizontal distance dominate by accident.
    pub fn nearest_point(
        &self,
        series: &[PlotSeries],
        local: (f32, f32),
        plot_size: (f32, f32),
        max_distance: Option<f32>,
    ) -> Option<NearestPoint> {
        let width = plot_size.0.max(1.0);
        let height = plot_size.1.max(1.0);
        let px = local.0 / width;
        let py = 1.0 - local.1 / height;
        let mut best: Option<NearestPoint> = None;
        for (series_index, series) in series.iter().enumerate() {
            for (point_index, &(x, y)) in series.points.iter().enumerate() {
                if !x.is_finite() || !y.is_finite() {
                    continue;
                }
                let dx = self.x_fraction(x) - px;
                let dy = self.y_fraction(y) - py;
                let distance_squared = dx * dx + dy * dy;
                if best
                    .as_ref()
                    .is_none_or(|best| distance_squared < best.distance_squared)
                {
                    best = Some(NearestPoint {
                        series: series_index,
                        point: point_index,
                        x,
                        y,
                        distance_squared,
                    });
                }
            }
        }
        let limit = max_distance.map(|pixels| (pixels / width).powi(2) * 2.0);
        best.filter(|best| limit.is_none_or(|limit| best.distance_squared <= limit))
    }

    /// Map a sample to plot-local pixel coordinates, with y growing downward.
    pub fn map_point(&self, x: f32, y: f32, plot_size: (f32, f32)) -> (f32, f32) {
        (self.map_x(x, plot_size.0), self.map_y(y, plot_size.1))
    }
}

/// Clamp a plot tooltip inside the canvas, in canvas-local coordinates.
pub fn plot_tooltip_position(
    pointer: (f32, f32),
    canvas_size: (f32, f32),
    tooltip_size: (f32, f32),
) -> (f32, f32) {
    crate::components::chart::clamped_tooltip_position(pointer, canvas_size, tooltip_size)
}

/// Generate `intervals + 1` linearly spaced values between `min` and `max`.
pub fn ticks((min, max): (f32, f32), intervals: usize) -> Vec<f32> {
    if intervals == 0 {
        return vec![min];
    }
    let min = min as f64;
    let max = max as f64;
    (0..=intervals)
        .map(|i| (min + (max - min) * (i as f64 / intervals as f64)) as f32)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series(points: Vec<(f32, f32)>) -> PlotSeries {
        PlotSeries::new("test", points)
    }

    #[test]
    fn empty_series_uses_unit_domains() {
        assert_eq!(data_bounds(&[]), UNIT_DOMAIN);
        assert_eq!(data_bounds(&[series(vec![]), series(vec![])]), UNIT_DOMAIN);
    }

    #[test]
    fn constant_series_expands_each_degenerate_axis() {
        let domain = data_bounds(&[series(vec![(2.0, 3.0), (2.0, 3.0)])]);
        assert_eq!(domain, ((2.0, 3.0), (3.0, 4.0)));
    }

    #[test]
    fn explicit_degenerate_and_non_finite_domains_are_safe() {
        assert_eq!(
            normalize_domain(((5.0, 5.0), (-2.0, -2.0))),
            ((5.0, 6.0), (-2.0, -1.0))
        );
        assert_eq!(
            normalize_domain(((f32::NAN, 1.0), (0.0, f32::INFINITY))),
            UNIT_DOMAIN
        );
    }

    #[test]
    fn scale_maps_data_to_top_down_canvas_offsets() {
        let scale = PlotScale::new(((0.0, 10.0), (0.0, 10.0)));
        assert_eq!(scale.map_x(5.0, 200.0), 100.0);
        assert_eq!(scale.map_y(0.0, 100.0), 100.0);
        assert_eq!(scale.map_y(10.0, 100.0), 0.0);
    }

    #[test]
    fn ticks_include_both_endpoints() {
        let ticks = ticks((0.0, 10.0), 5);
        assert_eq!(ticks.len(), 6);
        assert_eq!(ticks[0], 0.0);
        assert_eq!(ticks[5], 10.0);
        assert_eq!(ticks[2], 4.0);
    }

    #[test]
    fn nearest_point_ignores_non_finite_and_uses_pointer() {
        let scale = PlotScale::new(((0.0, 10.0), (0.0, 10.0)));
        let series = vec![
            PlotSeries::new("a", vec![(2.0, 2.0), (8.0, 8.0)]),
            PlotSeries::new("b", vec![(f32::NAN, 5.0), (7.0, 7.0)]),
        ];
        let hit = scale
            .nearest_point(&series, (78.0, 22.0), (100.0, 100.0), None)
            .unwrap();
        assert_eq!(hit.series, 0);
        assert_eq!(hit.point, 1);
        assert_eq!((hit.x, hit.y), (8.0, 8.0));
        assert!(scale
            .nearest_point(&series, (0.0, 100.0), (100.0, 100.0), Some(3.0))
            .is_none());
    }

    #[test]
    fn plot_builder_resolves_domain_without_cloning_series() {
        let plot = Plot::new()
            .series(series(vec![(0.0, 0.0)]))
            .x_label("x")
            .y_label("y");
        assert_eq!(plot.resolved_domain(), ((0.0, 1.0), (0.0, 1.0)));
        let parts = plot.into_parts();
        assert_eq!(parts.series.len(), 1);
        assert_eq!(parts.x_label.as_deref(), Some("x"));
        assert_eq!(parts.y_label.as_deref(), Some("y"));
    }
}
