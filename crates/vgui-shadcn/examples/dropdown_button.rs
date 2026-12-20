#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use std::rc::Rc;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn dropdown_button() -> impl gpui::IntoElement {
    apply_theme(true);
    let (status, set_status) = create_signal("No action yet".to_string());
    let item = |label: &'static str| -> MenuItemData {
        let set_status = set_status.clone();
        let action = Rc::new(move |cx: &mut App| set_status.set(cx, format!("Action: {label}")))
            as Rc<dyn Fn(&mut App)>;
        (label.to_string(), action)
    };
    view! {
        <div class="flex flex-col items-center gap-4">
            {vgui_shadcn::components::dropdown_button::dropdown_button(
                "Actions".to_string(),
                vec![item("Duplicate"), item("Archive")],
                ButtonVariant::Default,
                ButtonSize::Default,
            )}
            <div>{status.get()}</div>
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {dropdown_button()}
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
