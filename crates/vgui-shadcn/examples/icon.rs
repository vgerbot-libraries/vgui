#![cfg_attr(target_family = "wasm", no_main)]

use gpui::ParentElement;
use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;
fn icon() -> impl gpui::IntoElement {
    apply_theme(true);

    let names = [
        "bell",
        "settings",
        "check",
        "folder",
        "book",
        "at_sign",
        "definitely_missing",
    ];
    let icons: Vec<gpui::AnyElement> = names
        .into_iter()
        .map(|name| {
            view! {
                <div class="flex flex-col items-center gap-2 w-24">
                    {vgui_shadcn::components::icon::icon(name).size_px(28.).into_any_element()}
                    <span class="text-xs">{name}</span>
                </div>
            }
            .into_any_element()
        })
        .collect();

    view! {
        <div class="flex flex-col items-center gap-5">
            <span>{format!("{} bundled icons", icon_count())}</span>
            {gpui::div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_start()
                .justify_center()
                .gap_4()
                .children(icons)}
            <span>{"The final unknown name renders an empty placeholder."}</span>
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {icon()}
        </div>
    }
}

fn run() {
    #[cfg(not(target_family = "wasm"))]
    let gpui_app = application();
    #[cfg(target_family = "wasm")]
    let gpui_app = single_threaded_web();

    let launch = |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(720.), px(360.)), cx);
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
