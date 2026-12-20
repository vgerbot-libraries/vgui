#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::components::hover_card::hover_card as hover_card_view;
use vgui_shadcn::prelude::*;

fn hover_card() -> impl gpui::IntoElement {
    apply_theme(true);
    let trigger = view! {
        <div class="px-4 py-2 border rounded cursor-pointer">
            {"Hover for details"}
        </div>
    }
    .into_any_element();
    let card = hover_card_view(
        trigger,
        vec![
            view! { <span class="text-base font-semibold">{"Rust crate"}</span> }
                .into_any_element(),
            view! { <span>{"A single-source component preview for native and WASM."}</span> }
                .into_any_element(),
        ],
    );

    view! {
        <div class="w-full h-full flex flex-col items-start gap-3 p-6">
            <span>{"Pointer interaction opens the rich card."}</span>
            {card}
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36]">
            {hover_card()}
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
