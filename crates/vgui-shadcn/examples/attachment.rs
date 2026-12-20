#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use std::rc::Rc;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn attachment() -> impl gpui::IntoElement {
    apply_theme(true);
    let (show_uploading, set_show_uploading) = create_signal(true);

    view! {
        <div class="w-[340px] flex flex-col gap-3">
            {if show_uploading.get() {
                attachment_view(
                    Attachment::new("release-notes.pdf", 1_250_000),
                    Some(0.65),
                    Rc::new(move |cx: &mut App| set_show_uploading.set(cx, false)),
                )
            } else {
                "Uploading attachment removed".to_string().into_any_element()
            }}
            {attachment_view(
                Attachment::new("avatar.png", 48_200),
                None,
                Rc::new(|_cx: &mut App| {}),
            )}
            {attachment_dropzone(vec!["Drop files here; file picking is supplied by the host.".to_string().into_any_element()])}
            <div>{format!("Uploading card present: {}", show_uploading.get())}</div>
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {attachment()}
        </div>
    }
}

fn run() {
    #[cfg(not(target_family = "wasm"))]
    let gpui_app = application();
    #[cfg(target_family = "wasm")]
    let gpui_app = single_threaded_web();

    let launch = |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(500.), px(360.)), cx);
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
