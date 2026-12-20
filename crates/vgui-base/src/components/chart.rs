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
#[derive(Clone, Copy, Debug, Default, PartialEq)]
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

use std::cell::Cell;
use std::rc::Rc;

use gpui::App;
use vgui::{create_signal, ReadSignal, WriteSignal};

/// One named chart series. Categories are supplied separately by a chart.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChartSeries {
    pub name: String,
    pub values: Vec<f64>,
}

impl ChartSeries {
    pub fn new(name: impl Into<String>, values: Vec<f64>) -> Self {
        Self {
            name: name.into(),
            values,
        }
    }

    pub fn from_values(values: Vec<f64>) -> Self {
        Self::new(String::new(), values)
    }
}

impl From<Vec<f64>> for ChartSeries {
    fn from(values: Vec<f64>) -> Self {
        Self::from_values(values)
    }
}

/// Identifies one category in one series. Pie charts use series zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ChartSelection {
    pub series: usize,
    pub category: usize,
}

impl ChartSelection {
    pub fn new(series: usize, category: usize) -> Self {
        Self { series, category }
    }

    pub fn index(&self) -> usize {
        self.category
    }
}

/// Reactive hover and selection state shared by a chart and its toolbar.
#[derive(Clone)]
pub struct ChartState {
    hovered: Option<ReadSignal<Option<ChartSelection>>>,
    set_hovered: Option<WriteSignal<Option<ChartSelection>>>,
    selected: Option<ReadSignal<Option<ChartSelection>>>,
    set_selected: Option<WriteSignal<Option<ChartSelection>>>,
    detached: Rc<Cell<(Option<ChartSelection>, Option<ChartSelection>)>>,
}

impl Default for ChartState {
    fn default() -> Self {
        Self::new()
    }
}

impl ChartState {
    /// Create state in the current Vgui render scope.
    pub fn new() -> Self {
        if vgui::__try_current() {
            let (hovered, set_hovered) = create_signal(None);
            let (selected, set_selected) = create_signal(None);
            Self {
                hovered: Some(hovered),
                set_hovered: Some(set_hovered),
                selected: Some(selected),
                set_selected: Some(set_selected),
                detached: Rc::new(Cell::new((None, None))),
            }
        } else {
            Self {
                hovered: None,
                set_hovered: None,
                selected: None,
                set_selected: None,
                detached: Rc::new(Cell::new((None, None))),
            }
        }
    }

    pub fn hovered(&self) -> Option<ChartSelection> {
        self.hovered
            .as_ref()
            .map_or_else(|| self.detached.get().0, ReadSignal::get)
    }

    pub fn selection(&self) -> Option<ChartSelection> {
        self.selected
            .as_ref()
            .map_or_else(|| self.detached.get().1, ReadSignal::get)
    }

    pub fn selected(&self) -> Option<ChartSelection> {
        self.selection()
    }

    pub fn set_hovered(&self, selection: Option<ChartSelection>, cx: &mut App) {
        if let Some(set) = &self.set_hovered {
            set.set(cx, selection);
        } else {
            let mut state = self.detached.get();
            state.0 = selection;
            self.detached.set(state);
        }
    }

    pub fn select(&self, selection: Option<ChartSelection>, cx: &mut App) {
        if let Some(set) = &self.set_selected {
            set.set(cx, selection);
        } else {
            let mut state = self.detached.get();
            state.1 = selection;
            self.detached.set(state);
        }
    }

    pub fn clear(&self, cx: &mut App) {
        self.select(None, cx);
    }
}

/// Clamp a tooltip box of `tooltip_size` inside a chart of `chart_size`.
///
/// The preferred position is just above and to the right of the pointer. The
/// returned tuple is the tooltip's top-left corner in chart-local pixels.
pub fn clamped_tooltip_position(
    pointer: (f32, f32),
    chart_size: (f32, f32),
    tooltip_size: (f32, f32),
) -> (f32, f32) {
    let margin = 6.0;
    let (cw, ch) = chart_size;
    let (tw, th) = tooltip_size;
    let preferred_x = pointer.0 + 12.0;
    let preferred_y = pointer.1 - th - 10.0;
    let max_x = (cw - tw - margin).max(margin);
    let max_y = (ch - th - margin).max(margin);
    (
        if preferred_x + tw > cw - margin {
            (pointer.0 - tw - 12.0).clamp(margin, max_x)
        } else {
            preferred_x.clamp(margin, max_x)
        },
        preferred_y.clamp(margin, max_y),
    )
}

/// Greedy wrapping layout for horizontal legend entries.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LegendLayout {
    /// Series indices grouped by row.
    pub rows: Vec<Vec<usize>>,
    /// Total vertical extent required by the legend.
    pub height: f32,
}

/// Lay out legend entries using a conservative estimate of label width.
///
/// The result lets the plot area shrink when a narrow chart needs more than
/// one legend row. `item_widths` includes the swatch, label and item gap.
pub fn legend_layout(item_widths: &[f32], available_width: f32, row_height: f32) -> LegendLayout {
    if item_widths.is_empty() || !available_width.is_finite() || available_width <= 0.0 {
        return LegendLayout::default();
    }
    let width = available_width.max(1.0);
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut row = Vec::new();
    let mut used = 0.0f32;
    for (index, &item_width) in item_widths.iter().enumerate() {
        let item_width = if item_width.is_finite() {
            item_width.max(16.0)
        } else {
            80.0
        };
        if !row.is_empty() && used + 8.0 + item_width > width {
            rows.push(std::mem::take(&mut row));
            used = 0.0;
        }
        if !row.is_empty() {
            used += 8.0;
        }
        used += item_width.min(width);
        row.push(index);
    }
    if !row.is_empty() {
        rows.push(row);
    }
    let height = rows.len() as f32 * row_height;
    LegendLayout { rows, height }
}

/// Test whether a chart-local point falls in a pie slice.
///
/// `center` and `radius` describe the outer pie. Zero-sweep slices never hit.
pub fn pie_hit_test(
    point: (f32, f32),
    center: (f32, f32),
    radius: f32,
    angles: &[PieAngle],
) -> Option<usize> {
    let dx = point.0 - center.0;
    let dy = point.1 - center.1;
    let distance = dx.hypot(dy);
    if !distance.is_finite() || distance < 0.0 || distance > radius {
        return None;
    }
    let mut angle = dy.atan2(dx);
    while angle < PIE_START_ANGLE {
        angle += 2.0 * PI;
    }
    while angle >= PIE_START_ANGLE + 2.0 * PI {
        angle -= 2.0 * PI;
    }
    angles.iter().position(|slice| {
        slice.sweep > 0.0 && angle >= slice.start && angle < slice.end().max(slice.start)
    })
}

/// Radar chart input. Every series should have one value per label.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RadarData {
    pub labels: Vec<String>,
    pub series: Vec<RadarSeries>,
    /// Optional fixed radial maximum. Non-positive or non-finite values are
    /// ignored in favor of the largest finite input value.
    pub max_value: Option<f64>,
}

/// One radar series.
pub type RadarSeries = ChartSeries;

impl RadarData {
    pub fn new(labels: Vec<String>) -> Self {
        Self {
            labels,
            ..Self::default()
        }
    }

    pub fn series(mut self, series: RadarSeries) -> Self {
        self.series.push(series);
        self
    }

    pub fn max_value(mut self, max: f64) -> Self {
        self.max_value = Some(max);
        self
    }

    pub fn radial_max(&self) -> f64 {
        let data_max = self
            .series
            .iter()
            .flat_map(|series| series.values.iter())
            .copied()
            .filter(|value| value.is_finite() && *value > 0.0)
            .fold(0.0f64, f64::max);
        match self.max_value {
            Some(max) if max.is_finite() && max > 0.0 => max.max(data_max),
            _ if data_max > 0.0 => data_max,
            _ => 1.0,
        }
    }
}

/// Map one radar dimension and value to chart-local coordinates.
///
/// Dimension zero starts at twelve o'clock and dimensions proceed clockwise.
pub fn radar_point(
    center: (f32, f32),
    radius: f32,
    index: usize,
    dimensions: usize,
    value: f64,
    max_value: f64,
) -> (f32, f32) {
    if dimensions == 0 || !radius.is_finite() || radius <= 0.0 {
        return center;
    }
    let ratio = if value.is_finite() && max_value.is_finite() && max_value > 0.0 {
        (value.max(0.0) / max_value) as f32
    } else {
        0.0
    };
    let angle = PIE_START_ANGLE + index as f32 * 2.0 * PI / dimensions as f32;
    (
        center.0 + angle.cos() * radius * ratio,
        center.1 + angle.sin() * radius * ratio,
    )
}

/// One directed Sankey flow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SankeyLink {
    pub source: usize,
    pub target: usize,
    pub value: f64,
}

impl SankeyLink {
    pub fn new(source: usize, target: usize, value: f64) -> Self {
        Self {
            source,
            target,
            value,
        }
    }
}

/// Sankey input indexed by node number.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SankeyGraph {
    pub nodes: usize,
    pub links: Vec<SankeyLink>,
    pub labels: Vec<String>,
}

impl SankeyGraph {
    pub fn new(nodes: usize, links: Vec<SankeyLink>) -> Self {
        Self {
            nodes,
            links,
            labels: Vec::new(),
        }
    }

    /// Attach one display label per node.
    pub fn labels(mut self, labels: Vec<String>) -> Self {
        self.labels = labels;
        self
    }

    pub fn node_count(&self) -> usize {
        self.nodes
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SankeyError {
    MissingNode(usize),
    CircularLink,
    InvalidValue,
}

impl SankeyError {
    /// Descriptive aliases for callers distinguishing bad flow values.
    #[allow(non_upper_case_globals)]
    pub const NegativeValue: Self = Self::InvalidValue;
    #[allow(non_upper_case_globals)]
    pub const NonFiniteValue: Self = Self::InvalidValue;
    #[allow(non_upper_case_globals)]
    pub const Cycle: Self = Self::CircularLink;
}

impl std::fmt::Display for SankeyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingNode(index) => write!(f, "Sankey link references missing node {index}"),
            Self::CircularLink => f.write_str("Sankey graph contains a cycle"),
            Self::InvalidValue => f.write_str("Sankey flow values must be finite and non-negative"),
        }
    }
}

impl std::error::Error for SankeyError {}

/// Computed rectangle and throughput for one Sankey node.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SankeyNodeLayout {
    pub index: usize,
    pub value: f64,
    pub depth: usize,
    pub layer: usize,
    pub x0: f32,
    pub x1: f32,
    pub y0: f32,
    pub y1: f32,
    pub source_links: Vec<usize>,
    pub target_links: Vec<usize>,
}

impl SankeyNodeLayout {
    pub fn height(&self) -> f32 {
        (self.y1 - self.y0).max(0.0)
    }
}

/// Computed endpoints of one Sankey ribbon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SankeyLinkLayout {
    pub index: usize,
    pub source: usize,
    pub target: usize,
    pub value: f64,
    pub y0: f32,
    pub y1: f32,
    pub width: f32,
    pub source_width: f32,
    pub target_width: f32,
}

/// Complete Sankey geometry in chart-local pixels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SankeyLayout {
    pub nodes: Vec<SankeyNodeLayout>,
    pub links: Vec<SankeyLinkLayout>,
    pub layers: usize,
    pub width: f32,
    pub height: f32,
}

impl SankeyLayout {
    pub fn layer_count(&self) -> usize {
        self.layers
    }
}

/// Layout an acyclic flow graph using longest-path layers and linear flow
/// heights. Node heights within a column preserve their value ratios exactly.
pub fn layout_sankey(
    graph: &SankeyGraph,
    width: f32,
    height: f32,
) -> Result<SankeyLayout, SankeyError> {
    layout_sankey_with_metrics(graph, width, height, 12.0, 10.0)
}

/// Sankey layout with explicit node width and minimum vertical node gap.
pub fn layout_sankey_with_metrics(
    graph: &SankeyGraph,
    width: f32,
    height: f32,
    node_width: f32,
    node_padding: f32,
) -> Result<SankeyLayout, SankeyError> {
    let n = graph.nodes;
    for link in &graph.links {
        if link.source >= n {
            return Err(SankeyError::MissingNode(link.source));
        }
        if link.target >= n {
            return Err(SankeyError::MissingNode(link.target));
        }
        if !link.value.is_finite() || link.value < 0.0 {
            return Err(SankeyError::InvalidValue);
        }
    }
    if n == 0 {
        return Ok(SankeyLayout {
            width: width.max(0.0),
            height: height.max(0.0),
            ..SankeyLayout::default()
        });
    }

    let mut indegree = vec![0usize; n];
    let mut outgoing = vec![Vec::<usize>::new(); n];
    let mut incoming = vec![Vec::<usize>::new(); n];
    let mut inflow = vec![0.0f64; n];
    let mut outflow = vec![0.0f64; n];
    for (index, link) in graph.links.iter().enumerate() {
        indegree[link.target] += 1;
        outgoing[link.source].push(index);
        incoming[link.target].push(index);
        inflow[link.target] += link.value;
        outflow[link.source] += link.value;
    }

    let mut depth = vec![0usize; n];
    let mut queue: std::collections::VecDeque<usize> =
        (0..n).filter(|&node| indegree[node] == 0).collect();
    let mut visited = 0usize;
    while let Some(node) = queue.pop_front() {
        visited += 1;
        for &link_index in &outgoing[node] {
            let target = graph.links[link_index].target;
            depth[target] = depth[target].max(depth[node] + 1);
            indegree[target] -= 1;
            if indegree[target] == 0 {
                queue.push_back(target);
            }
        }
    }
    if visited != n {
        return Err(SankeyError::CircularLink);
    }

    let layers = depth.iter().copied().max().unwrap_or(0) + 1;
    let width = width.max(1.0);
    let height = height.max(1.0);
    let node_width = node_width.clamp(2.0, width / layers.max(1) as f32);
    let columns: Vec<Vec<usize>> = (0..layers)
        .map(|layer| (0..n).filter(|&node| depth[node] == layer).collect())
        .collect();
    let padding = node_padding.max(0.0);
    let mut scale = f32::INFINITY;
    for column in &columns {
        let flow: f64 = column
            .iter()
            .map(|&node| inflow[node].max(outflow[node]))
            .sum();
        let gaps = padding * column.len().saturating_sub(1) as f32;
        let available = (height - gaps).max(1.0);
        if flow > 0.0 {
            scale = scale.min(available / flow as f32);
        }
    }
    if !scale.is_finite() || scale <= 0.0 {
        scale = 1.0;
    }

    let mut nodes: Vec<SankeyNodeLayout> = (0..n)
        .map(|index| SankeyNodeLayout {
            index,
            value: inflow[index].max(outflow[index]),
            depth: depth[index],
            layer: depth[index],
            source_links: outgoing[index].clone(),
            target_links: incoming[index].clone(),
            ..SankeyNodeLayout::default()
        })
        .collect();
    for (layer, column) in columns.iter().enumerate() {
        let flow: f64 = column.iter().map(|&node| nodes[node].value).sum();
        let gaps = padding * column.len().saturating_sub(1) as f32;
        let used = flow as f32 * scale + gaps;
        let mut y = ((height - used) / 2.0).max(0.0);
        let x0 = if layers == 1 {
            0.0
        } else {
            layer as f32 * (width - node_width) / (layers - 1) as f32
        };
        for &node in column {
            let node_height = (nodes[node].value as f32 * scale).max(if nodes[node].value > 0.0 {
                1.0
            } else {
                0.0
            });
            nodes[node].x0 = x0;
            nodes[node].x1 = x0 + node_width;
            nodes[node].y0 = y;
            nodes[node].y1 = y + node_height;
            y += node_height + padding;
        }
    }

    let mut source_offset = vec![0.0f32; n];
    let mut target_offset = vec![0.0f32; n];
    let mut links = Vec::with_capacity(graph.links.len());
    for (index, link) in graph.links.iter().enumerate() {
        let width = link.value as f32 * scale;
        let source_node = &nodes[link.source];
        let target_node = &nodes[link.target];
        let y0 = source_node.y0 + source_offset[link.source] + width / 2.0;
        let y1 = target_node.y0 + target_offset[link.target] + width / 2.0;
        source_offset[link.source] += width;
        target_offset[link.target] += width;
        links.push(SankeyLinkLayout {
            index,
            source: link.source,
            target: link.target,
            value: link.value,
            y0,
            y1,
            width,
            source_width: width,
            target_width: width,
        });
    }

    Ok(SankeyLayout {
        nodes,
        links,
        layers,
        width,
        height,
    })
}

/// One open/high/low/close candle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Candle {
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
}

impl Candle {
    pub fn new(open: f64, high: f64, low: f64, close: f64) -> Self {
        Self {
            open,
            high,
            low,
            close,
        }
    }

    pub fn is_bullish(&self) -> bool {
        self.close >= self.open
    }
}

/// Finite low/high domain of a candle series. Empty and all-NaN input uses the
/// unit domain; a constant domain expands by one.
pub fn candle_domain(candles: &[Candle]) -> (f64, f64) {
    let values: Vec<f64> = candles
        .iter()
        .flat_map(|candle| [candle.low, candle.high])
        .collect();
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for value in values.into_iter().filter(|value| value.is_finite()) {
        min = min.min(value);
        max = max.max(value);
    }
    if !min.is_finite() || !max.is_finite() {
        return (0.0, 1.0);
    }
    if (max - min).abs() < f64::EPSILON {
        max = min + 1.0;
    }
    (min, max)
}

/// Return `(center_x, body_width)` for a candle band in a plot of `width`.
pub fn candle_band(index: usize, count: usize, width: f32) -> (f32, f32) {
    if count == 0 || !width.is_finite() || width <= 0.0 {
        return (0.0, 0.0);
    }
    let slot = width / count as f32;
    let center = slot * (index as f32 + 0.5);
    (center, (slot * 0.62).clamp(1.0, 24.0))
}

#[cfg(test)]
mod extended_tests {
    use super::*;

    #[test]
    fn pie_hit_uses_angles_and_rejects_center_outside() {
        let angles = pie_angles([1.0f64, 1.0].iter());
        assert_eq!(
            pie_hit_test((0.0, -50.0), (0.0, 0.0), 60.0, &angles),
            Some(0)
        );
        assert_eq!(
            pie_hit_test((0.0, 50.0), (0.0, 0.0), 60.0, &angles),
            Some(1)
        );
        assert_eq!(pie_hit_test((80.0, 0.0), (0.0, 0.0), 60.0, &angles), None);
    }

    #[test]
    fn legend_wraps_when_width_shrinks() {
        let one_row = legend_layout(&[80.0; 3], 400.0, 18.0);
        let two_rows = legend_layout(&[80.0; 3], 120.0, 18.0);
        assert_eq!(one_row.rows.len(), 1);
        assert_eq!(two_rows.rows.len(), 3);
        assert_eq!(two_rows.height, 54.0);
    }

    #[test]
    fn radar_point_starts_at_top_and_preserves_scale() {
        let top = radar_point((10.0, 10.0), 20.0, 0, 4, 1.0, 1.0);
        assert!((top.0 - 10.0).abs() < 1e-5);
        assert!((top.1 + 10.0).abs() < 1e-5);
        let right = radar_point((10.0, 10.0), 20.0, 1, 4, 0.5, 1.0);
        assert!((right.0 - 20.0).abs() < 1e-5);
        assert!((right.1 - 10.0).abs() < 1e-5);
    }

    #[test]
    fn sankey_layers_and_flow_heights() {
        let graph = SankeyGraph::new(
            3,
            vec![SankeyLink::new(0, 2, 4.0), SankeyLink::new(1, 2, 2.0)],
        );
        let layout = layout_sankey_with_metrics(&graph, 300.0, 200.0, 10.0, 0.0).unwrap();
        assert_eq!(layout.nodes[0].layer, 0);
        assert_eq!(layout.nodes[1].layer, 0);
        assert_eq!(layout.nodes[2].layer, 1);
        assert!((layout.nodes[0].height() / layout.nodes[1].height() - 2.0).abs() < 1e-5);
        assert_eq!(layout.links.len(), 2);
    }

    #[test]
    fn sankey_rejects_cycles_and_bad_values() {
        let cycle = SankeyGraph::new(
            2,
            vec![SankeyLink::new(0, 1, 1.0), SankeyLink::new(1, 0, 1.0)],
        );
        assert_eq!(
            layout_sankey(&cycle, 100.0, 100.0),
            Err(SankeyError::CircularLink)
        );
        let negative = SankeyGraph::new(2, vec![SankeyLink::new(0, 1, -1.0)]);
        assert_eq!(
            layout_sankey(&negative, 100.0, 100.0),
            Err(SankeyError::InvalidValue)
        );
    }

    #[test]
    fn candle_domain_ignores_nan_and_bands_are_stable() {
        assert_eq!(candle_domain(&[]), (0.0, 1.0));
        assert_eq!(
            candle_domain(&[Candle::new(f64::NAN, f64::NAN, f64::NAN, f64::NAN)]),
            (0.0, 1.0)
        );
        let domain = candle_domain(&[Candle::new(2.0, 5.0, 1.0, 3.0)]);
        assert_eq!(domain, (1.0, 5.0));
        assert_eq!(candle_band(0, 4, 200.0), (25.0, 24.0));
    }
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
