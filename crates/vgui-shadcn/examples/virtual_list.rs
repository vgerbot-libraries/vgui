#![cfg_attr(target_family = "wasm", no_main)]

use std::rc::Rc;

use gpui::{px, size, App, Bounds, IntoElement, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn virtual_list() -> impl gpui::IntoElement {
    apply_theme(true);

    let vertical = v_virtual_list(
        1000,
        32.0,
        192.0,
        Rc::new(|index| {
            gpui::div()
                .h(px(32.))
                .px_3()
                .flex()
                .flex_row()
                .items_center()
                .child(format!("Row {index:04}"))
                .into_any_element()
        }),
    );
    let horizontal = h_virtual_list(
        1000,
        96.0,
        320.0,
        Rc::new(|index| {
            gpui::div()
                .w(px(96.))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .child(format!("Item {index}"))
                .into_any_element()
        }),
    );

    view! {
        <div class="flex flex-col gap-2" style={css! { width: 320px; max-width: 100%; }}>
            <span>{"Vertical · 1,000 rows · wheel to scroll"}</span>
            {vertical}
            <span>{"Horizontal · wheel horizontally over the list"}</span>
            {horizontal}
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {virtual_list()}
        </div>
    }
}

fn run() {
    #[cfg(not(target_family = "wasm"))]
    let gpui_app = application();
    #[cfg(target_family = "wasm")]
    let gpui_app = single_threaded_web();

    let launch = |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(520.), px(480.)), cx);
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
