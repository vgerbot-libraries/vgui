//! Interactive business and financial charts painted on `vgui` canvases.
//!
//! [`bar_chart`], [`line_chart`] and [`pie_chart`] retain their compact
//! signatures. Their fluent counterparts add categories, multiple series,
//! controlled hover/selection, legends and formatted tooltips.

use std::rc::Rc;

use gpui::{
    hsla, px, App, Hsla, InteractiveElement, IntoElement, MouseExitEvent, MouseMoveEvent,
    ParentElement, StatefulInteractiveElement, Styled, Window,
};
use vgui::{canvas_element, color, next_auto_id, Context2D, NodeRef};

pub use vgui_base::components::chart::{
    candle_band, candle_domain, clamped_tooltip_position, layout_sankey, legend_layout,
    pie_hit_test, radar_point, Candle, ChartSelection, ChartSeries, ChartState, LegendLayout,
    PieAngle, RadarData, RadarSeries, SankeyError, SankeyGraph, SankeyLayout, SankeyLink,
    SankeyLinkLayout, SankeyNodeLayout,
};

use vgui_base::components::chart::{pie_angles, SeriesScale};
const PAD_L: f32 = 38.0;
const PAD_R: f32 = 10.0;
const PAD_T: f32 = 12.0;
const PAD_B: f32 = 24.0;
const GRID: &str = "rgba(128,128,128,0.18)";
const AXIS: &str = "rgba(128,128,128,0.7)";

type FormatValue = Rc<dyn Fn(f64) -> String>;
type SelectHandler = Rc<dyn Fn(ChartSelection, &mut App)>;

fn default_format(value: f64) -> String {
    if value.is_finite() && value.fract().abs() < 0.001 {
        format!("{value:.0}")
    } else if value.is_finite() {
        format!("{value:.2}")
    } else {
        "—".to_owned()
    }
}

fn palette(index: usize) -> Hsla {
    const HUES: [f32; 8] = [0.58, 0.08, 0.33, 0.82, 0.11, 0.75, 0.48, 0.95];
    hsla(HUES[index % HUES.len()], 0.65, 0.52, 1.0)
}

fn series_name(series: &ChartSeries, index: usize) -> String {
    if series.name.trim().is_empty() {
        format!("Series {}", index + 1)
    } else {
        series.name.clone()
    }
}

fn category_name(categories: &[String], index: usize) -> String {
    categories
        .get(index)
        .cloned()
        .unwrap_or_else(|| (index + 1).to_string())
}

fn all_values(series: &[ChartSeries]) -> Vec<f64> {
    series
        .iter()
        .flat_map(|item| item.values.iter().copied())
        .collect()
}

fn category_count(series: &[ChartSeries], categories: &[String]) -> usize {
    series
        .iter()
        .map(|item| item.values.len())
        .max()
        .unwrap_or(0)
        .max(categories.len())
}

fn legend_for(series: &[ChartSeries], width: f32, visible: bool) -> LegendLayout {
    if !visible || series.is_empty() {
        return LegendLayout::default();
    }
    let widths: Vec<f32> = series
        .iter()
        .enumerate()
        .map(|(index, item)| 24.0 + series_name(item, index).len() as f32 * 7.0)
        .collect();
    legend_layout(&widths, width - PAD_L - PAD_R, 17.0)
}

fn plot_rect(width: f32, height: f32, legend: &LegendLayout) -> (f32, f32, f32, f32) {
    let bottom = PAD_B + legend.height;
    (
        PAD_L,
        PAD_T,
        (width - PAD_L - PAD_R).max(1.0),
        (height - PAD_T - bottom).max(1.0),
    )
}

fn draw_grid(
    ctx: &mut Context2D,
    rect: (f32, f32, f32, f32),
    scale: SeriesScale,
    format: &dyn Fn(f64) -> String,
) {
    let (left, top, width, height) = rect;
    ctx.set_font("10px sans-serif");
    for row in 0..=4 {
        let y = top + height * row as f32 / 4.0;
        ctx.set_stroke_style(color(GRID));
        ctx.set_line_width(1.0);
        ctx.begin_path();
        ctx.move_to(left, y);
        ctx.line_to(left + width, y);
        ctx.stroke();
        let value = scale.value_at(1.0 - row as f64 / 4.0);
        ctx.set_fill_style(color(AXIS));
        ctx.fill_text(&format(value), 2.0, y + 3.0);
    }
}

fn draw_categories(
    ctx: &mut Context2D,
    rect: (f32, f32, f32, f32),
    count: usize,
    categories: &[String],
) {
    if count == 0 {
        return;
    }
    let (left, top, width, height) = rect;
    ctx.set_fill_style(color(AXIS));
    ctx.set_font("10px sans-serif");
    let max_labels = (width / 48.0).floor().max(1.0) as usize;
    let stride = count.div_ceil(max_labels).max(1);
    for index in (0..count).step_by(stride) {
        let x = left + width * (index as f32 + 0.5) / count as f32;
        let label = category_name(categories, index);
        let short: String = label.chars().take(10).collect();
        ctx.fill_text(&short, x - 14.0, top + height + 15.0);
    }
}

fn draw_legend(
    ctx: &mut Context2D,
    width: f32,
    height: f32,
    legend: &LegendLayout,
    series: &[ChartSeries],
) {
    if legend.rows.is_empty() {
        return;
    }
    ctx.set_font("10px sans-serif");
    for (row, indices) in legend.rows.iter().enumerate() {
        let mut x = PAD_L;
        let y = height - legend.height + row as f32 * 17.0 + 10.0;
        for &index in indices {
            let Some(item) = series.get(index) else {
                continue;
            };
            let name = series_name(item, index);
            ctx.set_fill_style(palette(index));
            ctx.fill_rect(x, y - 7.0, 8.0, 8.0);
            ctx.set_fill_style(color(AXIS));
            ctx.fill_text(&name, x + 12.0, y);
            x += 24.0 + name.len() as f32 * 7.0 + 8.0;
        }
    }
}

fn empty_message(ctx: &mut Context2D, width: f32, height: f32, message: &str) {
    ctx.set_fill_style(color(AXIS));
    ctx.set_font("12px sans-serif");
    ctx.fill_text(message, width / 2.0 - 32.0, height / 2.0);
}

fn sized_canvas(
    width: f32,
    height: f32,
    paint: impl 'static + FnOnce(&mut Context2D),
) -> gpui::AnyElement {
    canvas_element(paint)
        .w(px(width))
        .h(px(height))
        .into_any_element()
}

fn bind_root(width: f32, height: f32, root_ref: &NodeRef) -> gpui::Stateful<gpui::Div> {
    let mut root = gpui::div()
        .id(("vgui-chart", next_auto_id()))
        .relative()
        .w(px(width.max(1.0)))
        .h(px(height.max(1.0)));
    if vgui::__bind_ref(root_ref) {
        root = root.track_scroll(&root_ref.scroll_handle());
    }
    root
}

fn local_point(event_position: gpui::Point<gpui::Pixels>, root_ref: &NodeRef) -> (f32, f32) {
    if !root_ref.is_bound() {
        return (-10_000.0, -10_000.0);
    }
    let bounds = root_ref.bounds();
    (
        f32::from(event_position.x - bounds.origin.x),
        f32::from(event_position.y - bounds.origin.y),
    )
}

fn tooltip_element(
    width: f32,
    height: f32,
    anchor: (f32, f32),
    title: String,
    rows: Vec<(String, String, Hsla)>,
) -> gpui::AnyElement {
    let tooltip_width = 168.0f32;
    let tooltip_height = 24.0 + rows.len() as f32 * 16.0;
    let (left, top) =
        clamped_tooltip_position(anchor, (width, height), (tooltip_width, tooltip_height));
    let mut body = gpui::div().flex().flex_col().gap_1().child(
        gpui::div()
            .text_xs()
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .child(title),
    );
    for (name, value, swatch) in rows {
        body = body.child(
            gpui::div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .text_xs()
                .child(gpui::div().w(px(7.0)).h(px(7.0)).bg(swatch))
                .child(gpui::div().flex_1().child(name))
                .child(value),
        );
    }
    body.absolute()
        .left(px(left))
        .top(px(top))
        .w(px(tooltip_width))
        .p_2()
        .rounded_md()
        .border_1()
        .border_color(vgui::__var_color("--border", Some(hsla(0., 0., 0.85, 1.))))
        .bg(vgui::__var_color("--popover", Some(hsla(0., 0., 1., 0.98))))
        .text_color(vgui::__var_color(
            "--popover-foreground",
            Some(hsla(0., 0., 0.15, 1.)),
        ))
        .shadow_md()
        .into_any_element()
}

/// Fluent vertical bar chart.
#[derive(Clone)]
pub struct BarChart {
    width: f32,
    height: f32,
    series: Vec<ChartSeries>,
    categories: Vec<String>,
    colors: Vec<Hsla>,
    legend: bool,
    state: Option<ChartState>,
    format: Option<FormatValue>,
    on_select: Option<SelectHandler>,
}

impl BarChart {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            series: Vec::new(),
            categories: Vec::new(),
            colors: Vec::new(),
            legend: true,
            state: None,
            format: None,
            on_select: None,
        }
    }

    pub fn series(mut self, series: ChartSeries) -> Self {
        self.series.push(series);
        self
    }

    pub fn add_series(mut self, name: impl Into<String>, values: Vec<f64>) -> Self {
        self.series.push(ChartSeries::new(name, values));
        self
    }

    pub fn categories(mut self, categories: Vec<String>) -> Self {
        self.categories = categories;
        self
    }

    pub fn category(mut self, category: impl Into<String>) -> Self {
        self.categories.push(category.into());
        self
    }

    pub fn colors(mut self, colors: Vec<Hsla>) -> Self {
        self.colors = colors;
        self
    }

    pub fn show_legend(mut self, visible: bool) -> Self {
        self.legend = visible;
        self
    }

    pub fn state(mut self, state: ChartState) -> Self {
        self.state = Some(state);
        self
    }

    pub fn format(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Some(Rc::new(format));
        self
    }

    pub fn on_select(mut self, handler: impl Fn(ChartSelection, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    fn color(&self, index: usize) -> Hsla {
        self.colors
            .get(index)
            .copied()
            .unwrap_or_else(|| palette(index))
    }

    fn geometry(&self) -> (LegendLayout, (f32, f32, f32, f32), usize) {
        let legend = legend_for(&self.series, self.width, self.legend);
        let rect = plot_rect(self.width, self.height, &legend);
        let count = category_count(&self.series, &self.categories);
        (legend, rect, count)
    }

    fn hit(
        &self,
        local: (f32, f32),
        rect: (f32, f32, f32, f32),
        count: usize,
    ) -> Option<ChartSelection> {
        if count == 0 {
            return None;
        }
        let (left, top, width, height) = rect;
        if local.0 < left || local.0 > left + width || local.1 < top || local.1 > top + height {
            return None;
        }
        let category = ((local.0 - left) / width * count as f32).floor() as usize;
        let category = category.min(count - 1);
        let series_count = self.series.len().max(1);
        let slot = width / count as f32;
        let group_width = slot * 0.72;
        let within = (local.0 - left) - slot * (category as f32 + 0.5) + group_width / 2.0;
        let series = ((within / group_width * series_count as f32).floor() as isize)
            .clamp(0, series_count as isize - 1) as usize;
        Some(ChartSelection::new(series, category))
    }

    fn tooltip(
        &self,
        selection: ChartSelection,
        rect: (f32, f32, f32, f32),
        scale: SeriesScale,
        count: usize,
        format: &dyn Fn(f64) -> String,
    ) -> gpui::AnyElement {
        let (left, top, width, height) = rect;
        let slot = width / count.max(1) as f32;
        let group_width = slot * 0.72;
        let bar_width = group_width / self.series.len().max(1) as f32;
        let x = left + slot * (selection.category as f32 + 0.5) - group_width / 2.0
            + bar_width * (selection.series as f32 + 0.5);
        let value = self
            .series
            .get(selection.series)
            .and_then(|series| series.values.get(selection.category))
            .copied()
            .unwrap_or(f64::NAN);
        let zero_y = top + height * (1.0 - scale.ratio(0.0) as f32);
        let value_y = top + height * (1.0 - scale.ratio(value) as f32);
        let anchor = (x, zero_y.min(value_y));
        let title = category_name(&self.categories, selection.category);
        let rows = self
            .series
            .iter()
            .enumerate()
            .filter_map(|(index, series)| {
                series.values.get(selection.category).map(|value| {
                    (
                        series_name(series, index),
                        format(*value),
                        self.color(index),
                    )
                })
            })
            .collect();
        tooltip_element(self.width, self.height, anchor, title, rows)
    }
}

impl IntoElement for BarChart {
    type Element = gpui::AnyElement;

    fn into_element(self) -> Self::Element {
        let fallback = ChartState::new();
        let state = self.state.clone().unwrap_or(fallback);
        let root_ref = NodeRef::new();
        let hover_state = state.clone();
        let exit_state = state.clone();
        let click_state = state.clone();
        let select_handler = self.on_select.clone();
        let interaction = self.clone();
        let click_interaction = self.clone();
        let (legend, rect, count) = self.geometry();
        let scale = SeriesScale::new(&all_values(&self.series));
        let format = self
            .format
            .clone()
            .unwrap_or_else(|| Rc::new(default_format));

        let hover_ref = root_ref.clone();
        let click_ref = root_ref.clone();
        let mut root = bind_root(self.width, self.height, &root_ref)
            .on_mouse_move(move |event: &MouseMoveEvent, _window, cx| {
                let local = local_point(event.position, &hover_ref);
                let next = interaction.hit(local, rect, count);
                if hover_state.hovered() != next {
                    hover_state.set_hovered(next, cx);
                }
            })
            .on_mouse_exit(move |_: &MouseExitEvent, _window, cx| {
                exit_state.set_hovered(None, cx);
            })
            .on_click(move |event: &gpui::ClickEvent, _window, cx| {
                let local = if let gpui::ClickEvent::Mouse(mouse) = event {
                    let bounds = click_ref.bounds();
                    (
                        f32::from(mouse.up.position.x - bounds.origin.x),
                        f32::from(mouse.up.position.y - bounds.origin.y),
                    )
                } else {
                    return;
                };
                if let Some(selection) = click_interaction.hit(local, rect, count) {
                    click_state.select(Some(selection), cx);
                    if let Some(handler) = &select_handler {
                        handler(selection, cx);
                    }
                }
            });

        let paint_series = self.series.clone();
        let colors: Vec<Hsla> = (0..self.series.len())
            .map(|index| self.color(index))
            .collect();
        let categories = self.categories.clone();
        let selected = state.selection();
        let hovered = state.hovered();
        let paint_format = format.clone();
        root = root.child(sized_canvas(self.width, self.height, move |ctx| {
            draw_grid(ctx, rect, scale, &*paint_format);
            if count == 0 {
                empty_message(ctx, self.width, self.height, "No data");
            }
            let (left, top, width, height) = rect;
            let slot = width / count.max(1) as f32;
            let series_count = paint_series.len().max(1);
            let group_width = (slot * 0.72).min(series_count as f32 * 28.0);
            let bar_width = (group_width / series_count as f32).max(1.0);
            let zero_y = top + height * (1.0 - scale.ratio(0.0) as f32);
            for (series_index, series) in paint_series.iter().enumerate() {
                ctx.set_fill_style(colors[series_index]);
                for category in 0..count {
                    let Some(&value) = series.values.get(category) else {
                        continue;
                    };
                    if !value.is_finite() {
                        continue;
                    }
                    let y = top + height * (1.0 - scale.ratio(value) as f32);
                    let x = left + slot * (category as f32 + 0.5) - group_width / 2.0
                        + bar_width * series_index as f32;
                    let bar_top = y.min(zero_y);
                    let bar_height = (y - zero_y).abs().max(if value == 0.0 { 0.0 } else { 1.0 });
                    ctx.set_global_alpha(
                        if selected.is_some_and(|selected| {
                            selected.category == category && selected.series != series_index
                        }) {
                            0.45
                        } else {
                            1.0
                        },
                    );
                    ctx.fill_rect(x, bar_top, bar_width.max(1.0), bar_height);
                }
            }
            ctx.set_global_alpha(1.0);
            if let Some(hovered) = hovered {
                if let Some(series) = paint_series.get(hovered.series) {
                    if let Some(&value) = series.values.get(hovered.category) {
                        if value.is_finite() {
                            let x = left + slot * (hovered.category as f32 + 0.5)
                                - group_width / 2.0
                                + bar_width * hovered.series as f32;
                            let y = top + height * (1.0 - scale.ratio(value) as f32);
                            ctx.set_stroke_style(colors[hovered.series]);
                            ctx.set_line_width(2.0);
                            ctx.stroke_rect(x - 1.0, y - 1.0, bar_width + 2.0, 4.0);
                        }
                    }
                }
            }
            draw_categories(ctx, rect, count, &categories);
            draw_legend(ctx, self.width, self.height, &legend, &paint_series);
        }));
        if let Some(selection) = hovered {
            root = root.child(self.tooltip(selection, rect, scale, count, &*format));
        }
        root.into_any_element()
    }
}

/// Vertical bar chart of `values`.
pub fn bar_chart(values: Vec<f64>, width: f32, height: f32) -> gpui::AnyElement {
    BarChart::new(width, height)
        .series(ChartSeries::from_values(values))
        .show_legend(false)
        .into_element()
}

/// Fluent multi-series line chart.
#[derive(Clone)]
pub struct LineChart {
    width: f32,
    height: f32,
    series: Vec<ChartSeries>,
    categories: Vec<String>,
    colors: Vec<Hsla>,
    legend: bool,
    state: Option<ChartState>,
    format: Option<FormatValue>,
    on_select: Option<SelectHandler>,
}

impl LineChart {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            series: Vec::new(),
            categories: Vec::new(),
            colors: Vec::new(),
            legend: true,
            state: None,
            format: None,
            on_select: None,
        }
    }

    pub fn series(mut self, series: ChartSeries) -> Self {
        self.series.push(series);
        self
    }

    pub fn add_series(mut self, name: impl Into<String>, values: Vec<f64>) -> Self {
        self.series.push(ChartSeries::new(name, values));
        self
    }

    pub fn categories(mut self, categories: Vec<String>) -> Self {
        self.categories = categories;
        self
    }

    pub fn category(mut self, category: impl Into<String>) -> Self {
        self.categories.push(category.into());
        self
    }

    pub fn colors(mut self, colors: Vec<Hsla>) -> Self {
        self.colors = colors;
        self
    }

    pub fn show_legend(mut self, visible: bool) -> Self {
        self.legend = visible;
        self
    }

    pub fn state(mut self, state: ChartState) -> Self {
        self.state = Some(state);
        self
    }

    pub fn format(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Some(Rc::new(format));
        self
    }

    pub fn on_select(mut self, handler: impl Fn(ChartSelection, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    fn color(&self, index: usize) -> Hsla {
        self.colors
            .get(index)
            .copied()
            .unwrap_or_else(|| palette(index))
    }

    fn geometry(&self) -> (LegendLayout, (f32, f32, f32, f32), usize) {
        let legend = legend_for(&self.series, self.width, self.legend);
        let rect = plot_rect(self.width, self.height, &legend);
        let count = category_count(&self.series, &self.categories);
        (legend, rect, count)
    }

    fn point(
        &self,
        series: usize,
        category: usize,
        rect: (f32, f32, f32, f32),
        scale: SeriesScale,
        count: usize,
    ) -> (f32, f32) {
        let (left, top, width, height) = rect;
        let x = left
            + if count <= 1 {
                width / 2.0
            } else {
                width * category as f32 / (count - 1) as f32
            };
        let value = self
            .series
            .get(series)
            .and_then(|item| item.values.get(category))
            .copied()
            .filter(|value| value.is_finite())
            .unwrap_or(0.0);
        (x, top + height * (1.0 - scale.ratio(value) as f32))
    }

    fn hit(
        &self,
        local: (f32, f32),
        rect: (f32, f32, f32, f32),
        scale: SeriesScale,
        count: usize,
    ) -> Option<ChartSelection> {
        if count == 0 {
            return None;
        }
        let (left, top, width, height) = rect;
        if local.0 < left - 12.0
            || local.0 > left + width + 12.0
            || local.1 < top
            || local.1 > top + height
        {
            return None;
        }
        let mut best = None;
        let mut best_distance = 28.0f32 * 28.0;
        for (series_index, series) in self.series.iter().enumerate() {
            for (category, &value) in series.values.iter().enumerate() {
                if category >= count || !value.is_finite() {
                    continue;
                }
                let point = self.point(series_index, category, rect, scale, count);
                let distance = (point.0 - local.0).powi(2) + (point.1 - local.1).powi(2);
                if distance < best_distance {
                    best_distance = distance;
                    best = Some(ChartSelection::new(series_index, category));
                }
            }
        }
        best
    }

    fn tooltip(
        &self,
        selection: ChartSelection,
        rect: (f32, f32, f32, f32),
        scale: SeriesScale,
        count: usize,
        format: &dyn Fn(f64) -> String,
    ) -> gpui::AnyElement {
        let anchor = self.point(selection.series, selection.category, rect, scale, count);
        let title = category_name(&self.categories, selection.category);
        let rows = self
            .series
            .iter()
            .enumerate()
            .filter_map(|(index, series)| {
                series
                    .values
                    .get(selection.category)
                    .filter(|value| value.is_finite())
                    .map(|value| {
                        (
                            series_name(series, index),
                            format(*value),
                            self.color(index),
                        )
                    })
            })
            .collect();
        tooltip_element(self.width, self.height, anchor, title, rows)
    }
}

impl IntoElement for LineChart {
    type Element = gpui::AnyElement;

    fn into_element(self) -> Self::Element {
        let fallback = ChartState::new();
        let state = self.state.clone().unwrap_or(fallback);
        let root_ref = NodeRef::new();
        let hover_state = state.clone();
        let exit_state = state.clone();
        let click_state = state.clone();
        let select_handler = self.on_select.clone();
        let interaction = self.clone();
        let click_interaction = self.clone();
        let (legend, rect, count) = self.geometry();
        let scale = SeriesScale::new(&all_values(&self.series));
        let format = self
            .format
            .clone()
            .unwrap_or_else(|| Rc::new(default_format));

        let hover_ref = root_ref.clone();
        let click_ref = root_ref.clone();
        let mut root = bind_root(self.width, self.height, &root_ref)
            .on_mouse_move(move |event: &MouseMoveEvent, _window, cx| {
                let local = local_point(event.position, &hover_ref);
                let next = interaction.hit(local, rect, scale, count);
                if hover_state.hovered() != next {
                    hover_state.set_hovered(next, cx);
                }
            })
            .on_mouse_exit(move |_: &MouseExitEvent, _window, cx| {
                exit_state.set_hovered(None, cx);
            })
            .on_click(move |event: &gpui::ClickEvent, _window, cx| {
                let gpui::ClickEvent::Mouse(mouse) = event else {
                    return;
                };
                let bounds = click_ref.bounds();
                let local = (
                    f32::from(mouse.up.position.x - bounds.origin.x),
                    f32::from(mouse.up.position.y - bounds.origin.y),
                );
                if let Some(selection) = click_interaction.hit(local, rect, scale, count) {
                    click_state.select(Some(selection), cx);
                    if let Some(handler) = &select_handler {
                        handler(selection, cx);
                    }
                }
            });

        let paint_series = self.series.clone();
        let colors: Vec<Hsla> = (0..self.series.len())
            .map(|index| self.color(index))
            .collect();
        let categories = self.categories.clone();
        let hovered = state.hovered();
        let self_for_paint = self.clone();
        let paint_format = format.clone();
        root = root.child(sized_canvas(self.width, self.height, move |ctx| {
            draw_grid(ctx, rect, scale, &*paint_format);
            if count == 0 || paint_series.iter().all(|series| series.values.is_empty()) {
                empty_message(ctx, self_for_paint.width, self_for_paint.height, "No data");
            }
            for (series_index, series) in paint_series.iter().enumerate() {
                ctx.set_stroke_style(colors[series_index]);
                ctx.set_line_width(1.8);
                let mut drawing = false;
                for (category, &value) in series.values.iter().enumerate() {
                    if category >= count || !value.is_finite() {
                        drawing = false;
                        continue;
                    }
                    let point = self_for_paint.point(series_index, category, rect, scale, count);
                    if !drawing {
                        ctx.begin_path();
                        ctx.move_to(point.0, point.1);
                        drawing = true;
                    } else {
                        ctx.line_to(point.0, point.1);
                    }
                }
                if drawing {
                    ctx.stroke();
                }
                if let Some(selection) =
                    hovered.filter(|selection| selection.series == series_index)
                {
                    if let Some(&value) = series.values.get(selection.category) {
                        if value.is_finite() {
                            let point = self_for_paint.point(
                                series_index,
                                selection.category,
                                rect,
                                scale,
                                count,
                            );
                            ctx.set_fill_style(colors[series_index]);
                            ctx.begin_path();
                            ctx.arc(point.0, point.1, 4.0, 0.0, std::f32::consts::TAU, false);
                            ctx.fill();
                        }
                    }
                }
            }
            draw_categories(ctx, rect, count, &categories);
            draw_legend(
                ctx,
                self_for_paint.width,
                self_for_paint.height,
                &legend,
                &paint_series,
            );
        }));
        if let Some(selection) = hovered {
            root = root.child(self.tooltip(selection, rect, scale, count, &*format));
        }
        root.into_any_element()
    }
}

/// Line chart connecting `values`, with finite values only.
pub fn line_chart(values: Vec<f64>, width: f32, height: f32) -> gpui::AnyElement {
    LineChart::new(width, height)
        .series(ChartSeries::from_values(values))
        .show_legend(false)
        .into_element()
}

/// One pie slice `(value, color)`.
#[derive(Clone, Copy)]
pub struct PieSlice {
    pub value: f64,
    pub color: Hsla,
}

impl PieSlice {
    pub fn new(value: f64, color: Hsla) -> Self {
        Self { value, color }
    }
}

/// Fluent pie/donut chart.
#[derive(Clone)]
pub struct PieChart {
    size: f32,
    slices: Vec<PieSlice>,
    categories: Vec<String>,
    legend: bool,
    state: Option<ChartState>,
    format: Option<FormatValue>,
    on_select: Option<SelectHandler>,
}

impl PieChart {
    pub fn new(size: f32) -> Self {
        Self {
            size,
            slices: Vec::new(),
            categories: Vec::new(),
            legend: true,
            state: None,
            format: None,
            on_select: None,
        }
    }

    pub fn slice(mut self, value: f64, color: Hsla) -> Self {
        self.slices.push(PieSlice::new(value, color));
        self
    }

    pub fn slices(mut self, slices: Vec<PieSlice>) -> Self {
        self.slices = slices;
        self
    }

    pub fn values(mut self, values: Vec<f64>) -> Self {
        self.slices = values
            .into_iter()
            .enumerate()
            .map(|(index, value)| PieSlice::new(value, palette(index)))
            .collect();
        self
    }

    pub fn categories(mut self, categories: Vec<String>) -> Self {
        self.categories = categories;
        self
    }

    pub fn category(mut self, category: impl Into<String>) -> Self {
        self.categories.push(category.into());
        self
    }

    pub fn show_legend(mut self, visible: bool) -> Self {
        self.legend = visible;
        self
    }

    pub fn state(mut self, state: ChartState) -> Self {
        self.state = Some(state);
        self
    }

    pub fn format(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Some(Rc::new(format));
        self
    }

    pub fn on_select(mut self, handler: impl Fn(ChartSelection, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    fn geometry(&self) -> (LegendLayout, (f32, f32), f32) {
        let series: Vec<ChartSeries> = self
            .slices
            .iter()
            .enumerate()
            .map(|(index, _)| ChartSeries::new(category_name(&self.categories, index), vec![]))
            .collect();
        let legend = if self.legend {
            let widths: Vec<f32> = series
                .iter()
                .map(|item| 24.0 + item.name.len() as f32 * 7.0)
                .collect();
            legend_layout(&widths, self.size, 17.0)
        } else {
            LegendLayout::default()
        };
        let height = (self.size - legend.height).max(1.0);
        let center = (self.size / 2.0, height / 2.0);
        let radius = (self.size.min(height) / 2.0 - 7.0).max(1.0);
        (legend, center, radius)
    }

    fn angles(&self) -> Vec<PieAngle> {
        pie_angles(self.slices.iter().map(|slice| &slice.value))
    }

    fn tooltip(
        &self,
        selection: ChartSelection,
        center: (f32, f32),
        radius: f32,
        angles: &[PieAngle],
        format: &dyn Fn(f64) -> String,
    ) -> gpui::AnyElement {
        let angle = angles.get(selection.category).copied().unwrap_or_default();
        let mid = angle.start + angle.sweep / 2.0;
        let anchor = (
            center.0 + mid.cos() * radius * 0.65,
            center.1 + mid.sin() * radius * 0.65,
        );
        let title = category_name(&self.categories, selection.category);
        let rows = self
            .slices
            .get(selection.category)
            .map(|slice| vec![("Value".to_owned(), format(slice.value), slice.color)])
            .unwrap_or_default();
        tooltip_element(self.size, self.size, anchor, title, rows)
    }
}

impl IntoElement for PieChart {
    type Element = gpui::AnyElement;

    fn into_element(self) -> Self::Element {
        let fallback = ChartState::new();
        let state = self.state.clone().unwrap_or(fallback);
        let root_ref = NodeRef::new();
        let hover_state = state.clone();
        let exit_state = state.clone();
        let click_state = state.clone();
        let select_handler = self.on_select.clone();
        let (legend, center, radius) = self.geometry();
        let angles = self.angles();
        let format = self
            .format
            .clone()
            .unwrap_or_else(|| Rc::new(default_format));

        let hover_ref = root_ref.clone();
        let hover_angles = angles.clone();
        let mut root = bind_root(self.size, self.size, &root_ref)
            .on_mouse_move(move |event: &MouseMoveEvent, _window, cx| {
                let local = local_point(event.position, &hover_ref);
                let next = pie_hit_test(local, center, radius, &hover_angles)
                    .map(|category| ChartSelection::new(0, category));
                if hover_state.hovered() != next {
                    hover_state.set_hovered(next, cx);
                }
            })
            .on_mouse_exit(move |_: &MouseExitEvent, _window, cx| {
                exit_state.set_hovered(None, cx);
            });
        let click_ref = root_ref.clone();
        let click_angles = angles.clone();
        root = root.on_click(move |event: &gpui::ClickEvent, _window, cx| {
            let gpui::ClickEvent::Mouse(mouse) = event else {
                return;
            };
            let bounds = click_ref.bounds();
            let local = (
                f32::from(mouse.up.position.x - bounds.origin.x),
                f32::from(mouse.up.position.y - bounds.origin.y),
            );
            if let Some(category) = pie_hit_test(local, center, radius, &click_angles) {
                let selection = ChartSelection::new(0, category);
                click_state.select(Some(selection), cx);
                if let Some(handler) = &select_handler {
                    handler(selection, cx);
                }
            }
        });

        let slices = self.slices.clone();
        let categories = self.categories.clone();
        let hovered = state.hovered();
        let selected = state.selection();
        let legend_series: Vec<ChartSeries> = slices
            .iter()
            .enumerate()
            .map(|(index, _)| ChartSeries::new(category_name(&categories, index), vec![]))
            .collect();
        let paint_angles = angles.clone();
        root = root.child(sized_canvas(self.size, self.size, move |ctx| {
            if slices.is_empty()
                || slices
                    .iter()
                    .all(|slice| !slice.value.is_finite() || slice.value <= 0.0)
            {
                empty_message(ctx, self.size, self.size, "No data");
            }
            for (index, (slice, angle)) in slices.iter().zip(&paint_angles).enumerate() {
                if angle.sweep <= 0.0 {
                    continue;
                }
                ctx.begin_path();
                ctx.move_to(center.0, center.1);
                let outer = if selected.is_some_and(|selected| selected.category == index) {
                    radius + 3.0
                } else {
                    radius
                };
                ctx.arc(center.0, center.1, outer, angle.start, angle.end(), false);
                ctx.close_path();
                ctx.set_fill_style(slice.color);
                ctx.set_global_alpha(
                    if hovered.is_some_and(|hovered| hovered.category != index) {
                        0.55
                    } else {
                        1.0
                    },
                );
                ctx.fill();
            }
            ctx.set_global_alpha(1.0);
            draw_legend(ctx, self.size, self.size, &legend, &legend_series);
        }));
        if let Some(selection) = hovered {
            root = root.child(self.tooltip(selection, center, radius, &angles, &*format));
        }
        root.into_any_element()
    }
}

/// Pie chart of proportional `slices`.
pub fn pie_chart(slices: Vec<PieSlice>, size: f32) -> gpui::AnyElement {
    PieChart::new(size)
        .slices(slices)
        .show_legend(false)
        .into_element()
}

/// Radar chart with polygonal grid, axes and one polygon per series.
pub struct RadarChart {
    data: RadarData,
    width: f32,
    height: f32,
}

impl RadarChart {
    pub fn new(data: RadarData, width: f32, height: f32) -> Self {
        Self {
            data,
            width,
            height,
        }
    }
}

impl IntoElement for RadarChart {
    type Element = gpui::AnyElement;

    fn into_element(self) -> Self::Element {
        let data = self.data;
        let width = self.width;
        let height = self.height;
        let center = (width / 2.0, height / 2.0);
        let radius = (width.min(height) / 2.0 - 34.0).max(4.0);
        let max = data.radial_max();
        let dimensions = data.labels.len().max(
            data.series
                .iter()
                .map(|series| series.values.len())
                .max()
                .unwrap_or(0),
        );
        sized_canvas(width, height, move |ctx| {
            if dimensions < 3 {
                empty_message(ctx, width, height, "At least 3 dimensions");
                return;
            }
            for level in 1..=4 {
                let ratio = level as f32 / 4.0;
                ctx.begin_path();
                for dimension in 0..dimensions {
                    let point =
                        radar_point(center, radius, dimension, dimensions, ratio as f64, 1.0);
                    if dimension == 0 {
                        ctx.move_to(point.0, point.1);
                    } else {
                        ctx.line_to(point.0, point.1);
                    }
                }
                ctx.close_path();
                ctx.set_stroke_style(color(GRID));
                ctx.set_line_width(1.0);
                ctx.stroke();
            }
            for dimension in 0..dimensions {
                let point = radar_point(center, radius, dimension, dimensions, 1.0, 1.0);
                ctx.begin_path();
                ctx.move_to(center.0, center.1);
                ctx.line_to(point.0, point.1);
                ctx.stroke();
                let label = data
                    .labels
                    .get(dimension)
                    .cloned()
                    .unwrap_or_else(|| (dimension + 1).to_string());
                ctx.set_fill_style(color(AXIS));
                ctx.set_font("10px sans-serif");
                let label_point =
                    radar_point(center, radius + 16.0, dimension, dimensions, 1.0, 1.0);
                ctx.fill_text(&label, label_point.0 - 12.0, label_point.1 + 3.0);
            }
            for (series_index, series) in data.series.iter().enumerate() {
                let color = palette(series_index);
                ctx.begin_path();
                for dimension in 0..dimensions {
                    let value = series.values.get(dimension).copied().unwrap_or(0.0);
                    let point = radar_point(center, radius, dimension, dimensions, value, max);
                    if dimension == 0 {
                        ctx.move_to(point.0, point.1);
                    } else {
                        ctx.line_to(point.0, point.1);
                    }
                }
                ctx.close_path();
                ctx.set_global_alpha(0.16);
                ctx.set_fill_style(color);
                ctx.fill();
                ctx.set_global_alpha(1.0);
                ctx.set_stroke_style(color);
                ctx.set_line_width(1.8);
                ctx.stroke();
            }
        })
    }
}

/// Render a radar chart.
pub fn radar_chart(data: RadarData, width: f32, height: f32) -> gpui::AnyElement {
    RadarChart::new(data, width, height).into_any_element()
}

/// Sankey diagram from an indexed acyclic flow graph.
pub struct SankeyChart {
    graph: SankeyGraph,
    labels: Vec<String>,
    width: f32,
    height: f32,
}

impl SankeyChart {
    pub fn new(graph: SankeyGraph, width: f32, height: f32) -> Self {
        Self {
            graph,
            labels: Vec::new(),
            width,
            height,
        }
    }

    pub fn labels(mut self, labels: Vec<String>) -> Self {
        self.labels = labels;
        self
    }
}

impl IntoElement for SankeyChart {
    type Element = gpui::AnyElement;

    fn into_element(self) -> Self::Element {
        let width = self.width;
        let height = self.height;
        let layout = layout_sankey(&self.graph, width, height);
        sized_canvas(width, height, move |ctx| match layout {
            Err(error) => empty_message(ctx, width, height, &error.to_string()),
            Ok(layout) => {
                for link in &layout.links {
                    let source = &layout.nodes[link.source];
                    let target = &layout.nodes[link.target];
                    let x0 = source.x1;
                    let x1 = target.x0;
                    let curve = ((x1 - x0) * 0.5).max(12.0);
                    let half = link.width / 2.0;
                    ctx.begin_path();
                    ctx.move_to(x0, link.y0 - half);
                    ctx.bezier_curve_to(
                        x0 + curve,
                        link.y0 - half,
                        x1 - curve,
                        link.y1 - half,
                        x1,
                        link.y1 - half,
                    );
                    ctx.line_to(x1, link.y1 + half);
                    ctx.bezier_curve_to(
                        x1 - curve,
                        link.y1 + half,
                        x0 + curve,
                        link.y0 + half,
                        x0,
                        link.y0 + half,
                    );
                    ctx.close_path();
                    ctx.set_global_alpha(0.28);
                    ctx.set_fill_style(palette(link.source));
                    ctx.fill();
                }
                ctx.set_global_alpha(1.0);
                for node in &layout.nodes {
                    ctx.set_fill_style(palette(node.index));
                    ctx.fill_rect(node.x0, node.y0, node.x1 - node.x0, node.height().max(1.0));
                    if let Some(label) = self.labels.get(node.index) {
                        ctx.set_fill_style(color(AXIS));
                        ctx.set_font("10px sans-serif");
                        let x = if node.layer + 1 == layout.layers {
                            node.x0 - 4.0 - label.len() as f32 * 6.0
                        } else {
                            node.x1 + 5.0
                        };
                        ctx.fill_text(label, x, (node.y0 + node.y1) / 2.0 + 3.0);
                    }
                }
            }
        })
    }
}

/// Render a Sankey graph with default node labels.
pub fn sankey_chart(graph: SankeyGraph, width: f32, height: f32) -> gpui::AnyElement {
    SankeyChart::new(graph, width, height).into_any_element()
}

/// Fluent OHLC candlestick chart.
#[derive(Clone)]
pub struct CandleChart {
    candles: Vec<super::chart::Candle>,
    categories: Vec<String>,
    width: f32,
    height: f32,
    state: Option<ChartState>,
    format: Option<FormatValue>,
}

impl CandleChart {
    pub fn new(candles: Vec<super::chart::Candle>, width: f32, height: f32) -> Self {
        Self {
            candles,
            categories: Vec::new(),
            width,
            height,
            state: None,
            format: None,
        }
    }

    pub fn categories(mut self, categories: Vec<String>) -> Self {
        self.categories = categories;
        self
    }

    pub fn state(mut self, state: ChartState) -> Self {
        self.state = Some(state);
        self
    }

    pub fn format(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Some(Rc::new(format));
        self
    }
}

impl IntoElement for CandleChart {
    type Element = gpui::AnyElement;

    fn into_element(self) -> Self::Element {
        let fallback = ChartState::new();
        let state = self.state.clone().unwrap_or(fallback);
        let root_ref = NodeRef::new();
        let move_state = state.clone();
        let exit_state = state.clone();
        let (min, max) = candle_domain(&self.candles);
        let scale = SeriesScale::new(&[min, max]);
        let rect = plot_rect(self.width, self.height, &LegendLayout::default());
        let count = self.candles.len();
        let format = self
            .format
            .clone()
            .unwrap_or_else(|| Rc::new(default_format));
        let interaction = self.clone();

        let mut root = bind_root(self.width, self.height, &root_ref)
            .on_mouse_move(move |event: &MouseMoveEvent, _window, cx| {
                let local = local_point(event.position, &root_ref);
                let (left, _, width, _) = rect;
                let next = if count > 0
                    && local.0 >= left
                    && local.0 <= left + width
                    && local.1 >= PAD_T
                    && local.1 <= PAD_T + rect.3
                {
                    let category = ((local.0 - left) / width * count as f32)
                        .floor()
                        .min(count as f32 - 1.0) as usize;
                    Some(ChartSelection::new(0, category))
                } else {
                    None
                };
                if move_state.hovered() != next {
                    move_state.set_hovered(next, cx);
                }
            })
            .on_mouse_exit(move |_: &MouseExitEvent, _window, cx| {
                exit_state.set_hovered(None, cx);
            });

        let candles = self.candles.clone();
        let categories = self.categories.clone();
        let hovered = state.hovered();
        let tooltip_format = format.clone();
        root = root.child(sized_canvas(self.width, self.height, move |ctx| {
            draw_grid(ctx, rect, scale, &*format);
            if candles.is_empty() {
                empty_message(ctx, self.width, self.height, "No data");
            }
            let (left, top, width, height) = rect;
            let to_y = |value: f64| top + height * (1.0 - scale.ratio(value) as f32);
            for (index, candle) in candles.iter().enumerate() {
                let (center, body_width) = candle_band(index, count, width);
                let x = left + center;
                let rising = candle.is_bullish();
                let color = if rising {
                    hsla(0.36, 0.65, 0.42, 1.0)
                } else {
                    hsla(0.0, 0.68, 0.52, 1.0)
                };
                ctx.set_stroke_style(color);
                ctx.set_fill_style(color);
                ctx.set_line_width(1.2);
                if candle.low.is_finite() && candle.high.is_finite() {
                    ctx.begin_path();
                    ctx.move_to(x, to_y(candle.high));
                    ctx.line_to(x, to_y(candle.low));
                    ctx.stroke();
                }
                if candle.open.is_finite() && candle.close.is_finite() {
                    let open_y = to_y(candle.open);
                    let close_y = to_y(candle.close);
                    let body_top = open_y.min(close_y);
                    let body_height = (close_y - open_y).abs().max(1.0);
                    if rising {
                        ctx.stroke_rect(x - body_width / 2.0, body_top, body_width, body_height);
                    } else {
                        ctx.fill_rect(x - body_width / 2.0, body_top, body_width, body_height);
                    }
                }
            }
            draw_categories(ctx, rect, count, &categories);
        }));
        if let Some(selection) = hovered {
            if let Some(candle) = self.candles.get(selection.category) {
                let (center, _) = candle_band(selection.category, count, rect.2);
                let anchor = (rect.0 + center, rect.1);
                let rows = [
                    ("Open", candle.open),
                    ("High", candle.high),
                    ("Low", candle.low),
                    ("Close", candle.close),
                ]
                .into_iter()
                .map(|(name, value)| (name.to_owned(), tooltip_format(value), palette(0)))
                .collect();
                root = root.child(tooltip_element(
                    self.width,
                    self.height,
                    anchor,
                    category_name(&self.categories, selection.category),
                    rows,
                ));
            }
        }
        let _ = interaction;
        root.into_any_element()
    }
}

/// Render OHLC candles and their hover tooltip.
pub fn candlestick_chart(
    candles: Vec<super::chart::Candle>,
    width: f32,
    height: f32,
) -> gpui::AnyElement {
    CandleChart::new(candles, width, height)
        .show_legend(false)
        .into_any_element()
}

// `CandleChart` has no legend; keep its constructor surface focused while
// allowing the shared chart builder naming convention in callers.
impl CandleChart {
    fn show_legend(self, _visible: bool) -> Self {
        self
    }
}
