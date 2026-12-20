#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use std::rc::Rc;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn time_field() -> impl gpui::IntoElement {
    apply_theme(true);
    let (time, set_time) = create_signal("Incomplete".to_string());

    view! {
        <div class="flex flex-col items-center gap-4">
            {vgui_shadcn::components::time_field::time_field(true, Rc::new(move |hour: u32, minute: u32, second: u32, cx: &mut App| {
                set_time.set(cx, format!("{hour:02}:{minute:02}:{second:02}"));
            }))}
            <div>{format!("Latest valid time: {}", time.get())}</div>
            <div>"Enter hour, minute, and second segments (24-hour ranges)."</div>
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {time_field()}
        </div>
    }
}

fn run() {
    #[cfg(not(target_family = "wasm"))]
    let gpui_app = application();
    #[cfg(target_family = "wasm")]
    let gpui_app = single_threaded_web();

    let launch = |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(500.), px(300.)), cx);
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
