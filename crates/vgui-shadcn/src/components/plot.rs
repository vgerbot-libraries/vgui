//! Cartesian scatter plots with axes, legends, nearest-sample crosshairs and
//! a clamped tooltip. Data auto-scales unless an explicit domain is supplied.

use gpui::{
    hsla, px, App, Hsla, InteractiveElement, IntoElement, MouseExitEvent, MouseMoveEvent,
    ParentElement, StatefulInteractiveElement, Styled, Window,
};
use vgui::{
    __var_color, canvas_element, create_signal, next_auto_id, NodeRef, ReadSignal, WriteSignal,
};
use vgui_base::components::chart::{clamped_tooltip_position, legend_layout};
use vgui_base::components::plot::{Plot as PlotData, PlotParts};

pub use vgui_base::components::plot::{NearestPoint, PlotScale, PlotSeries};

const MARGIN_L: f32 = 42.0;
const MARGIN_R: f32 = 12.0;
const MARGIN_B: f32 = 28.0;
const TICKS: usize = 5;

fn palette(i: usize) -> Hsla {
    const HUES: [f32; 6] = [0.58, 0.08, 0.33, 0.82, 0.11, 0.75];
    hsla(HUES[i % HUES.len()], 0.65, 0.5, 1.0)
}

/// A Cartesian scatter plot configuration.
pub struct Plot {
    width: f32,
    height: f32,
    data: PlotData,
    legend: bool,
    crosshair: bool,
    tooltip: bool,
}

impl Plot {
    /// Start an empty plot of the given canvas size.
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            data: PlotData::new(),
            legend: true,
            crosshair: true,
            tooltip: true,
        }
    }

    /// Add a scatter series. Its [`PlotSeries::label`] names the legend and
    /// tooltip row.
    pub fn series(mut self, series: PlotSeries) -> Self {
        self.data = self.data.series(series);
        self
    }

    /// Set the horizontal axis title.
    pub fn x_label(mut self, label: impl Into<String>) -> Self {
        self.data = self.data.x_label(label);
        self
    }

    /// Set the vertical axis title.
    pub fn y_label(mut self, label: impl Into<String>) -> Self {
        self.data = self.data.y_label(label);
        self
    }

    /// Pin the visible data window `((xmin, xmax), (ymin, ymax))`.
    pub fn domain(mut self, x: (f32, f32), y: (f32, f32)) -> Self {
        self.data = self.data.domain(x, y);
        self
    }

    /// Show or hide the legend.
    pub fn show_legend(mut self, visible: bool) -> Self {
        self.legend = visible;
        self
    }

    /// Show or hide the crosshair on the nearest sample.
    pub fn crosshair(mut self, visible: bool) -> Self {
        self.crosshair = visible;
        self
    }

    /// Show or hide the sample tooltip.
    pub fn tooltip(mut self, visible: bool) -> Self {
        self.tooltip = visible;
        self
    }
}

fn legend(
    width: f32,
    series: &[PlotSeries],
    visible: bool,
) -> vgui_base::components::chart::LegendLayout {
    if !visible || series.is_empty() {
        return Default::default();
    }
    let widths: Vec<f32> = series
        .iter()
        .map(|series| 24.0 + series.label.len() as f32 * 7.0)
        .collect();
    legend_layout(&widths, width - MARGIN_L - MARGIN_R, 17.0)
}

fn format_number(value: f32) -> String {
    if value.is_finite() && value.abs() >= 1000.0 {
        format!("{value:.0}")
    } else if value.is_finite() {
        format!("{value:.2}")
    } else {
        "—".to_owned()
    }
}

fn tooltip(
    width: f32,
    height: f32,
    anchor: (f32, f32),
    title: String,
    rows: Vec<(String, String, Hsla)>,
) -> gpui::AnyElement {
    let tooltip_width = 176.0f32;
    let tooltip_height = 25.0 + rows.len() as f32 * 16.0;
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
        .border_color(__var_color("--border", Some(hsla(0., 0., 0.85, 1.))))
        .bg(__var_color("--popover", Some(hsla(0., 0., 1., 0.98))))
        .text_color(__var_color(
            "--popover-foreground",
            Some(hsla(0., 0., 0.15, 1.)),
        ))
        .shadow_md()
        .into_any_element()
}

/// Render a [`Plot`] to an interactive canvas element.
pub fn plot(plot: Plot) -> gpui::AnyElement {
    let Plot {
        width,
        height,
        data,
        legend: show_legend,
        crosshair: show_crosshair,
        tooltip: show_tooltip,
    } = plot;

    let scale = data.scale();
    let PlotParts {
        series,
        x_label,
        y_label,
        domain: _,
    } = data.into_parts();
    let x_ticks = scale.x_ticks(TICKS);
    let y_ticks = scale.y_ticks(TICKS);
    let legend = legend(width, &series, show_legend);
    let margin_t = 12.0 + legend.height;
    let plot_w = (width - MARGIN_L - MARGIN_R).max(1.0);
    let plot_h = (height - margin_t - MARGIN_B).max(1.0);
    let root_ref = NodeRef::new();
    let (hovered, set_hovered): (
        ReadSignal<Option<NearestPoint>>,
        WriteSignal<Option<NearestPoint>>,
    ) = create_signal(None);
    let move_hover = set_hovered.clone();
    let exit_hover = set_hovered.clone();
    let event_series = series.clone();
    let event_ref = root_ref.clone();
    let hovered_for_move = hovered.clone();
    let mut root = gpui::div()
        .id(("vgui-plot", next_auto_id()))
        .relative()
        .w(px(width.max(1.0)))
        .h(px(height.max(1.0)))
        .on_mouse_move(move |event: &MouseMoveEvent, _window, cx| {
            if !event_ref.is_bound() {
                return;
            }
            let bounds = event_ref.bounds();
            let x = f32::from(event.position.x - bounds.origin.x) - MARGIN_L;
            let y = f32::from(event.position.y - bounds.origin.y) - margin_t;
            let next = if x >= 0.0 && x <= plot_w && y >= 0.0 && y <= plot_h {
                scale.nearest_point(&event_series, (x, y), (plot_w, plot_h), Some(24.0))
            } else {
                None
            };
            if hovered_for_move.get() != next {
                move_hover.set(cx, next);
            }
        })
        .on_mouse_exit(move |_: &MouseExitEvent, _window, cx| {
            exit_hover.set(cx, None);
        });
    if vgui::__bind_ref(&root_ref) {
        root = root.track_scroll(&root_ref.scroll_handle());
    }

    let axis = __var_color("--foreground", Some(hsla(0.0, 0.0, 0.2, 1.0)));
    let grid_c = __var_color("--border", Some(hsla(0.0, 0.0, 0.85, 1.0)));
    let tick_c = __var_color("--muted-foreground", Some(hsla(0.0, 0.0, 0.45, 1.0)));
    let paint_series = series.clone();
    let hover = hovered.get();
    root = root.child(
        canvas_element(move |ctx| {
            let to_x = |x: f32| MARGIN_L + scale.map_x(x, plot_w);
            let to_y = |y: f32| margin_t + scale.map_y(y, plot_h);

            ctx.set_stroke_style(grid_c);
            ctx.set_line_width(1.0);
            ctx.set_font("10px sans-serif");
            for (i, &v) in x_ticks.iter().enumerate() {
                let x = to_x(v);
                ctx.begin_path();
                ctx.move_to(x, margin_t);
                ctx.line_to(x, margin_t + plot_h);
                ctx.stroke();
                if i % 2 == 0 {
                    ctx.set_fill_style(tick_c);
                    ctx.fill_text(&format_number(v), x - 12.0, margin_t + plot_h + 14.0);
                }
            }
            for (i, &v) in y_ticks.iter().enumerate() {
                let y = to_y(v);
                ctx.begin_path();
                ctx.move_to(MARGIN_L, y);
                ctx.line_to(MARGIN_L + plot_w, y);
                ctx.stroke();
                if i % 2 == 0 {
                    ctx.set_fill_style(tick_c);
                    ctx.fill_text(&format_number(v), 4.0, y + 3.0);
                }
            }

            ctx.set_stroke_style(axis);
            ctx.set_line_width(1.2);
            ctx.stroke_rect(MARGIN_L, margin_t, plot_w, plot_h);

            ctx.set_fill_style(tick_c);
            if let Some(label) = &x_label {
                ctx.fill_text(label, MARGIN_L + plot_w / 2.0 - 20.0, height - 4.0);
            }
            if let Some(label) = &y_label {
                ctx.save();
                ctx.translate(10.0, margin_t + plot_h / 2.0 + 20.0);
                ctx.fill_text(label, 0.0, 0.0);
                ctx.restore();
            }

            for (si, series) in paint_series.iter().enumerate() {
                let color = palette(si);
                ctx.set_fill_style(color);
                for &(x, y) in &series.points {
                    if !x.is_finite() || !y.is_finite() {
                        continue;
                    }
                    let px = to_x(x);
                    let py = to_y(y);
                    ctx.begin_path();
                    ctx.arc(px, py, 3.0, 0.0, std::f32::consts::TAU, false);
                    ctx.fill();
                }
            }

            if show_crosshair {
                if let Some(nearest) = hover {
                    if let Some(series) = paint_series.get(nearest.series) {
                        let color = palette(nearest.series);
                        let x = to_x(nearest.x);
                        let y = to_y(nearest.y);
                        ctx.set_stroke_style(color);
                        ctx.set_line_width(1.0);
                        ctx.begin_path();
                        ctx.move_to(x, margin_t);
                        ctx.line_to(x, margin_t + plot_h);
                        ctx.stroke();
                        ctx.set_fill_style(color);
                        ctx.begin_path();
                        ctx.arc(x, y, 5.0, 0.0, std::f32::consts::TAU, false);
                        ctx.fill();
                        let _ = series;
                    }
                }
            }

            if !legend.rows.is_empty() {
                ctx.set_font("10px sans-serif");
                for (row, indices) in legend.rows.iter().enumerate() {
                    let mut x = MARGIN_L;
                    let y = 10.0 + row as f32 * 17.0;
                    for &index in indices {
                        let Some(series) = paint_series.get(index) else {
                            continue;
                        };
                        ctx.set_fill_style(palette(index));
                        ctx.fill_rect(x, y - 7.0, 8.0, 8.0);
                        ctx.set_fill_style(tick_c);
                        ctx.fill_text(&series.label, x + 12.0, y);
                        x += 24.0 + series.label.len() as f32 * 7.0 + 8.0;
                    }
                }
            }
        })
        .w(px(width))
        .h(px(height)),
    );

    if show_tooltip {
        if let Some(nearest) = hover {
            if let Some(series) = series.get(nearest.series) {
                let point = (
                    MARGIN_L + scale.map_x(nearest.x, plot_w),
                    margin_t + scale.map_y(nearest.y, plot_h),
                );
                let rows = vec![(
                    series.label.clone(),
                    format!(
                        "({}, {})",
                        format_number(nearest.x),
                        format_number(nearest.y)
                    ),
                    palette(nearest.series),
                )];
                root = root.child(tooltip(
                    width,
                    height,
                    point,
                    format!("Point {}", nearest.point + 1),
                    rows,
                ));
            }
        }
    }

    root.into_any_element()
}
