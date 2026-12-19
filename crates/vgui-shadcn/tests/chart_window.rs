//! Native rendering and pointer behavior for business and Cartesian charts.

#![cfg(not(target_family = "wasm"))]

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    hsla, point, px, App, IntoElement, ParentElement, Styled, TestAppContext, VisualTestContext,
};
use vgui_shadcn::prelude::*;

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn click(cx: &mut VisualTestContext, x: f32, y: f32) {
    cx.simulate_mouse_down(
        point(px(x), px(y)),
        gpui::MouseButton::Left,
        gpui::Modifiers::none(),
    );
    cx.simulate_mouse_up(
        point(px(x), px(y)),
        gpui::MouseButton::Left,
        gpui::Modifiers::none(),
    );
}

fn mouse_move(cx: &mut VisualTestContext, x: f32, y: f32) {
    cx.simulate_mouse_move(point(px(x), px(y)), None, gpui::Modifiers::none());
}

#[test]
fn empty_and_non_finite_charts_draw_without_panicking() {
    apply_theme(false);
    let mut app = TestAppContext::single();
    let (_view, mut cx) = app.add_window_view(|window, cx| {
        vgui::VguiRoot::new(cx, window.window_handle(), || {
            let empty_line = line_chart(vec![], 220.0, 150.0);
            let nan_line = line_chart(vec![f64::NAN, f64::INFINITY, f64::NAN], 220.0, 150.0);
            let empty_bar = bar_chart(vec![], 220.0, 150.0);
            let empty_pie = pie_chart(vec![], 140.0);
            let candles = candlestick_chart(
                vec![Candle::new(f64::NAN, f64::NAN, f64::NAN, f64::NAN)],
                220.0,
                150.0,
            );
            let plot = plot(Plot::new(240.0, 170.0));
            gpui::div()
                .w(px(800.0))
                .flex()
                .flex_row()
                .flex_wrap()
                .child(empty_line)
                .child(nan_line)
                .child(empty_bar)
                .child(empty_pie)
                .child(candles)
                .child(plot)
                .into_any_element()
        })
    });
    draw(&mut cx);
    draw(&mut cx);
}

#[test]
fn pie_click_reports_slice_and_selection() {
    apply_theme(false);
    let selected = Rc::new(Cell::new(None::<ChartSelection>));
    let reported = selected.clone();
    let mut app = TestAppContext::single();
    let (_view, mut cx) = app.add_window_view(move |window, cx| {
        vgui::VguiRoot::new(cx, window.window_handle(), {
            let reported = reported.clone();
            move || {
                let reported = reported.clone();
                let state = ChartState::new();
                let chart = PieChart::new(140.0)
                    .state(state)
                    .show_legend(false)
                    .categories(vec!["first".into(), "second".into()])
                    .slice(1.0, hsla(0.58, 0.7, 0.5, 1.0))
                    .slice(1.0, hsla(0.08, 0.7, 0.55, 1.0))
                    .on_select(move |selection, _cx| reported.set(Some(selection)));
                gpui::div()
                    .w(px(180.0))
                    .h(px(180.0))
                    .child(chart)
                    .into_any_element()
            }
        })
    });
    draw(&mut cx);
    click(&mut cx, 70.0, 25.0);
    draw(&mut cx);
    assert_eq!(selected.get(), Some(ChartSelection::new(0, 0)));
    click(&mut cx, 70.0, 115.0);
    draw(&mut cx);
    assert_eq!(selected.get(), Some(ChartSelection::new(0, 1)));
}

#[test]
fn fluent_bar_and_plot_hover_draw_tooltips_and_legends() {
    apply_theme(false);
    let mut app = TestAppContext::single();
    let (_view, mut cx) = app.add_window_view(|window, cx| {
        vgui::VguiRoot::new(cx, window.window_handle(), || {
            let state = ChartState::new();
            let bar = BarChart::new(300.0, 190.0)
                .state(state)
                .categories(vec!["A".into(), "B".into()])
                .add_series("One", vec![2.0, 4.0])
                .add_series("Two", vec![3.0, 1.0]);
            let plot = plot(
                Plot::new(320.0, 210.0)
                    .series(PlotSeries::new("samples", vec![(0.0, 0.0), (5.0, 5.0)]))
                    .x_label("x")
                    .y_label("y"),
            );
            gpui::div()
                .flex()
                .flex_row()
                .child(bar)
                .child(plot)
                .into_any_element()
        })
    });
    draw(&mut cx);
    mouse_move(&mut cx, 115.0, 100.0);
    draw(&mut cx);
    mouse_move(&mut cx, 460.0, 80.0);
    draw(&mut cx);
    mouse_move(&mut cx, 10.0, 10.0);
    draw(&mut cx);
}

#[test]
fn radar_sankey_and_candles_draw() {
    apply_theme(false);
    let mut app = TestAppContext::single();
    let (_view, mut cx) = app.add_window_view(|window, cx| {
        vgui::VguiRoot::new(cx, window.window_handle(), || {
            let radar_data = RadarData::new(vec!["a".into(), "b".into(), "c".into()])
                .series(ChartSeries::new("one", vec![0.4, 0.8, 0.2]));
            let radar = radar_chart(radar_data, 220.0, 190.0);
            let sankey = sankey_chart(
                SankeyGraph::new(
                    3,
                    vec![SankeyLink::new(0, 2, 4.0), SankeyLink::new(1, 2, 2.0)],
                )
                .labels(vec!["a".into(), "b".into(), "c".into()]),
                260.0,
                180.0,
            );
            let candles = candlestick_chart(
                vec![
                    Candle::new(1.0, 4.0, 0.5, 3.0),
                    Candle::new(3.0, 3.5, 1.0, 1.5),
                ],
                240.0,
                180.0,
            );
            gpui::div()
                .flex()
                .flex_row()
                .child(radar)
                .child(sankey)
                .child(candles)
                .into_any_element()
        })
    });
    draw(&mut cx);
    draw(&mut cx);
}

#[test]
fn sankey_error_renders_instead_of_panicking() {
    apply_theme(false);
    let mut app = TestAppContext::single();
    let (_view, mut cx) = app.add_window_view(|window, cx| {
        vgui::VguiRoot::new(cx, window.window_handle(), || {
            sankey_chart(
                SankeyGraph::new(
                    2,
                    vec![SankeyLink::new(0, 1, 1.0), SankeyLink::new(1, 0, 1.0)],
                ),
                200.0,
                140.0,
            )
            .into_element()
        })
    });
    draw(&mut cx);
}

#[allow(dead_code)]
fn assert_app_handler(_: &mut App) {}
