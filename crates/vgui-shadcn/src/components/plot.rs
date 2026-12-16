//! Scientific / math plots.
//!
//! Unlike the business [`chart`](crate::chart) widgets (bar/line/pie),
//! [`Plot`] draws a Cartesian coordinate system: labelled axes with tick
//! marks, a light grid, and one or more scatter series rendered in a fixed
//! palette. Data is auto-scaled to the plotting area (with an explicit
//! domain override), so arbitrary math/sample data lands in frame.

use gpui::{hsla, px, Hsla, IntoElement, Styled};
use vgui::{__var_color, canvas_element};
use vgui_base::components::plot::{Plot as PlotData, PlotParts};

pub use vgui_base::components::plot::PlotSeries;

const MARGIN_L: f32 = 40.0;
const MARGIN_R: f32 = 12.0;
const MARGIN_T: f32 = 14.0;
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
}

impl Plot {
    /// Start an empty plot of the given canvas size.
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            data: PlotData::new(),
        }
    }

    /// Add a scatter series.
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
}

/// Render a [`Plot`] to an animated-free canvas element.
pub fn plot(plot: Plot) -> gpui::AnyElement {
    let Plot {
        width,
        height,
        data,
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

    let plot_w = (width - MARGIN_L - MARGIN_R).max(1.0);
    let plot_h = (height - MARGIN_T - MARGIN_B).max(1.0);

    let axis = __var_color("--foreground", Some(hsla(0.0, 0.0, 0.2, 1.0)));
    let grid_c = __var_color("--border", Some(hsla(0.0, 0.0, 0.85, 1.0)));
    let tick_c = __var_color("--muted-foreground", Some(hsla(0.0, 0.0, 0.45, 1.0)));
    canvas_element(move |ctx| {
        let to_x = |x: f32| MARGIN_L + scale.map_x(x, plot_w);
        // Canvas y grows downward; flip data y.
        let to_y = |y: f32| MARGIN_T + scale.map_y(y, plot_h);

        // Grid + tick labels.
        ctx.set_stroke_style(grid_c);
        ctx.set_line_width(1.0);
        ctx.set_font("10px sans-serif");
        for (i, &v) in x_ticks.iter().enumerate() {
            let x = to_x(v);
            ctx.begin_path();
            ctx.move_to(x, MARGIN_T);
            ctx.line_to(x, MARGIN_T + plot_h);
            ctx.stroke();
            if i % 2 == 0 {
                ctx.set_fill_style(tick_c);
                ctx.fill_text(&format!("{:.1}", v), x - 8.0, MARGIN_T + plot_h + 14.0);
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
                ctx.fill_text(&format!("{:.1}", v), 4.0, y + 3.0);
            }
        }

        // Axis frame.
        ctx.set_stroke_style(axis);
        ctx.set_line_width(1.2);
        ctx.stroke_rect(MARGIN_L, MARGIN_T, plot_w, plot_h);

        // Axis titles.
        ctx.set_fill_style(tick_c);
        if let Some(label) = &x_label {
            ctx.fill_text(label, MARGIN_L + plot_w / 2.0 - 20.0, height - 4.0);
        }
        if let Some(label) = &y_label {
            ctx.save();
            ctx.translate(10.0, MARGIN_T + plot_h / 2.0 + 20.0);
            ctx.fill_text(label, 0.0, 0.0);
            ctx.restore();
        }

        // Series points as filled circles.
        for (si, s) in series.iter().enumerate() {
            let color = palette(si);
            ctx.set_fill_style(color);
            for &(x, y) in &s.points {
                let px = to_x(x);
                let py = to_y(y);
                ctx.begin_path();
                ctx.arc(px, py, 3.0, 0.0, std::f32::consts::TAU, false);
                ctx.fill();
            }
        }
    })
    .w(px(width))
    .h(px(height))
    .into_any_element()
}
