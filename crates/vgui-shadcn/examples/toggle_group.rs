#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn toggle_group() -> impl gpui::IntoElement {
    apply_theme(true);
    let (single, set_single) = create_signal(vec![true, false, false]);
    let (multi, set_multi) = create_signal(vec![false, true, false]);

    view! {
        <div class="flex flex-col items-center gap-5">
            <div class="flex flex-col items-center gap-2">
                {vgui_shadcn::components::toggle_group::toggle_group(
                    single.get(),
                    true,
                    false,
                    false,
                    Box::new(move |next: Vec<bool>, cx: &mut App| set_single.set(cx, next)),
                    vec!["Day".into_any_element(), "Week".into_any_element(), "Month".into_any_element()],
                )}
                <div>{format!("Single: {:?}", single.get())}</div>
            </div>
            <div class="flex flex-col items-center gap-2">
                {vgui_shadcn::components::toggle_group::toggle_group(
                    multi.get(),
                    false,
                    false,
                    false,
                    Box::new(move |next: Vec<bool>, cx: &mut App| set_multi.set(cx, next)),
                    vec!["Bold".into_any_element(), "Italic".into_any_element(), "Underline".into_any_element()],
                )}
                <div>{format!("Multiple: {:?}", multi.get())}</div>
            </div>
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {toggle_group()}
        </div>
    }
}

fn run() {
    #[cfg(not(target_family = "wasm"))]
    let gpui_app = application();
    #[cfg(target_family = "wasm")]
    let gpui_app = single_threaded_web();

    let launch = |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(500.), px(340.)), cx);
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
