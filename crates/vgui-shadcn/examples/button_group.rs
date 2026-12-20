#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn button_group() -> impl gpui::IntoElement {
    apply_theme(true);
    let (selected, set_selected) = create_signal("None".to_string());
    let set_day = set_selected.clone();
    let set_week = set_selected.clone();
    let set_month = set_selected.clone();
    view! {
        <div class="flex flex-col items-center gap-4">
            <ButtonGroup>
                <Button variant={ButtonVariant::Outline} size={ButtonSize::Sm} on:click={move |cx: &mut App| set_day.set(cx, "Day".into())}>"Day"</Button>
                <Button variant={ButtonVariant::Outline} size={ButtonSize::Sm} on:click={move |cx: &mut App| set_week.set(cx, "Week".into())}>"Week"</Button>
                <Button variant={ButtonVariant::Outline} size={ButtonSize::Sm} on:click={move |cx: &mut App| set_month.set(cx, "Month".into())}>"Month"</Button>
            </ButtonGroup>
            <div>{format!("Range: {}", selected.get())}</div>
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {button_group()}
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
