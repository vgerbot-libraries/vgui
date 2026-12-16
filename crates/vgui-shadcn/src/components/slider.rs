use vgui::prelude::*;
use vgui_base::components::slider::{slider as base_slider, SliderProps, SliderStyles};

#[vgui_component]
pub fn slider(
    value: f64,
    min: f64,
    max: f64,
    step: f64,
    on_change: Box<dyn Fn(f64, &mut gpui::App) + 'static>,
) -> impl gpui::IntoElement {
    base_slider(SliderProps {
        value,
        min,
        max,
        step,
        on_change,
        styles: SliderStyles {
            root: css! { width: 100%; },
        },
    })
}
