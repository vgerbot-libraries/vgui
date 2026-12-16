use std::f32::consts::PI;

use gpui::{hsla, IntoElement, Styled};
use vgui::prelude::*;
use vgui::{__var_color, canvas_element};
use vgui_base::components::progress::{
    progress as base_progress, progress_circle as base_progress_circle, progress_ratio,
    ProgressCircleProps, ProgressProps, ProgressStyles,
};

#[vgui_component]
pub fn progress(value: f64, max: f64) -> impl gpui::IntoElement {
    base_progress(ProgressProps {
        value,
        max,
        label: None,
        styles: ProgressStyles {
            track: css! {
                width: 100%;
                height: 8px;
                background: var(--muted);
                border-radius: 999px;
                overflow: hidden;
            },
            indicator: css! {
                height: 100%;
                background: var(--primary);
                border-radius: 999px;
            },
        },
    })
}

#[vgui_component]
pub fn progress_circle(value: f64, max: f64, size: f32) -> impl gpui::IntoElement {
    let ratio = progress_ratio(value, max);
    let stroke_width = (size * 0.08).clamp(2.0, 6.0);
    let center = size / 2.0;
    let radius = center - stroke_width / 2.0;
    let track = __var_color("--muted", Some(hsla(0.0, 0.0, 0.9, 1.0)));
    let primary = __var_color("--primary", Some(hsla(0.58, 0.7, 0.5, 1.0)));

    let canvas = canvas_element(move |ctx| {
        ctx.set_line_width(stroke_width);
        ctx.set_stroke_style(track);
        ctx.begin_path();
        ctx.arc(center, center, radius, 0.0, 2.0 * PI, false);
        ctx.stroke();

        if ratio > 0.0 {
            ctx.set_stroke_style(primary);
            ctx.begin_path();
            ctx.arc(
                center,
                center,
                radius,
                -PI / 2.0,
                -PI / 2.0 + ratio as f32 * 2.0 * PI,
                false,
            );
            ctx.stroke();
        }
    })
    .w(gpui::px(size))
    .h(gpui::px(size))
    .into_any_element();

    let style = vgui::Css::new(move |refinement| {
        refinement.size.width = Some(gpui::Length::from(gpui::px(size)));
        refinement.size.height = Some(gpui::Length::from(gpui::px(size)));
        refinement.display = Some(gpui::Display::Flex);
        refinement.align_items = Some(gpui::AlignItems::Center);
        refinement.justify_content = Some(gpui::JustifyContent::Center);
    });
    base_progress_circle(ProgressCircleProps {
        value,
        max,
        label: None,
        style,
        content: canvas,
    })
}
