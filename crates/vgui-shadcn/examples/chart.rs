#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{hsla, px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn chart() -> impl gpui::IntoElement {
    apply_theme(true);

    gpui::div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_center()
        .gap_4()
        .child(bar_chart(vec![3.0, 7.0, 4.0, 9.0, 6.0], 220., 150.))
        .child(line_chart(vec![2.0, 4.0, 3.0, 7.0, 6.0, 9.0], 220., 150.))
        .child(pie_chart(
            vec![
                PieSlice::new(2.0, hsla(0.58, 0.7, 0.5, 1.0)),
                PieSlice::new(3.0, hsla(0.08, 0.7, 0.55, 1.0)),
                PieSlice::new(5.0, hsla(0.33, 0.6, 0.45, 1.0)),
            ],
            150.,
        ))
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {chart()}
        </div>
    }
}

fn run() {
    #[cfg(not(target_family = "wasm"))]
    let gpui_app = application();
    #[cfg(target_family = "wasm")]
    let gpui_app = single_threaded_web();

    let launch = |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(760.), px(360.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| vgui::mount(window, cx, app),
        )
        .unwrap();
    };

    #[cfg(not(target_family = "wasm"))]
    gpui_app.run(launch);
    #[cfg(target_family = "wasm")]
    std::mem::forget(gpui_app.run_embedded(launch));
}

#[cfg(not(target_family = "wasm"))]
fn main() {
    run();
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    gpui_platform::web_init();
    vgui::intercept_keyboard_events();
    run();
}
