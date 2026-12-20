#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn popover() -> impl gpui::IntoElement {
    apply_theme(true);
    let (open, set_open) = create_signal(false);
    let anchor = NodeRef::new();
    let trigger = view! {
        <button
            ref={anchor.clone()}
            on:click={click(move |cx| {
                set_open.update(cx, |is_open| *is_open = !*is_open)
            })}
        >
            {"Toggle project settings"}
        </button>
    };
    let popover = Popover {
        open: open.get(),
        anchor,
        children: vec![view! { <div class="flex flex-col gap-2 w-56">
            <span class="font-semibold">{"Project settings"}</span>
            <span>{"The popover stays open until the trigger is toggled."}</span>
        </div> }
        .into_any_element()],
    };

    view! {
        <div class="w-full h-full flex flex-col items-start gap-3 p-6">
            <span>{if open.get() { "Popover open" } else { "Popover closed" }}</span>
            {trigger}
            {popover}
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36]">
            {popover()}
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
