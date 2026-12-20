#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{hsla, px, size, AnyElement, App, Bounds, IntoElement, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn slide(title: &'static str, detail: &'static str, hue: f32, height: f32) -> AnyElement {
    gpui::div()
        .w_full()
        .h(px(height))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .rounded_md()
        .bg(hsla(hue, 0.55, 0.42, 1.0))
        .text_color(gpui::white())
        .child(gpui::div().text_size(px(24.)).child(title))
        .child(gpui::div().text_size(px(13.)).child(detail))
        .into_any_element()
}

fn carousel() -> impl gpui::IntoElement {
    apply_theme(true);

    let manual = vgui_shadcn::components::carousel::carousel(
        vec![
            slide("One", "Use the arrows or dots", 0.58, 160.),
            slide("Two", "Selection wraps at both ends", 0.08, 160.),
            slide("Three", "Autoplay is disabled here", 0.33, 160.),
        ],
        0,
    );
    let automatic = vgui_shadcn::components::carousel::carousel(
        vec![
            slide("Autoplay A", "Advances every 2600 ms", 0.75, 56.),
            slide("Autoplay B", "The interval wraps", 0.50, 56.),
            slide("Autoplay C", "No external state is needed", 0.12, 56.),
        ],
        2600,
    );

    view! {
        <div class="flex flex-col gap-4" style={css! { width: 448px; max-width: 100%; }}>
            {manual}
            <span>{"Autoplay · 2600 ms"}</span>
            {automatic}
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {carousel()}
        </div>
    }
}

fn run() {
    #[cfg(not(target_family = "wasm"))]
    let gpui_app = application();
    #[cfg(target_family = "wasm")]
    let gpui_app = single_threaded_web();

    let launch = |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(600.), px(420.)), cx);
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
