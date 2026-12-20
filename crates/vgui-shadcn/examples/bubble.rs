#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn bubble() -> impl gpui::IntoElement {
    apply_theme(true);

    let messages = vec![
        ChatMessage::new(
            "Ada",
            "The display guide is ready.",
            "10:01",
            BubbleSide::Received,
        ),
        ChatMessage::new(
            "You",
            "I will review the examples.",
            "10:02",
            BubbleSide::Sent,
        ),
        ChatMessage::new(
            "Ada",
            "The transcript uses a bounded scroll area.",
            "10:03",
            BubbleSide::Received,
        ),
        ChatMessage::new(
            "You",
            "That keeps the preview compact.",
            "10:04",
            BubbleSide::Sent,
        ),
        ChatMessage::new(
            "Ada",
            "Each message has an author and timestamp.",
            "10:05",
            BubbleSide::Received,
        ),
        ChatMessage::new(
            "You",
            "Sent messages align to the right.",
            "10:06",
            BubbleSide::Sent,
        ),
        ChatMessage::new(
            "Ada",
            "Received messages align to the left.",
            "10:07",
            BubbleSide::Received,
        ),
        ChatMessage::new(
            "You",
            "Wheel over the transcript to read more.",
            "10:08",
            BubbleSide::Sent,
        ),
    ];

    view! {
        <div class="w-full max-w-md flex flex-col gap-2">
            <span>{"Transcript · scroll with the wheel"}</span>
            <div class="w-full h-56">
                {message_scroller(messages)}
            </div>
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {bubble()}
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
