#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn window_chrome() -> impl gpui::IntoElement {
    apply_theme(true);
    let title = title_bar(TitleBarOptions {
        title: "Document — vgui".to_string(),
        minimizable: false,
        maximizable: false,
        closable: false,
    });
    let status = status_bar(
        StatusBar::new()
            .left(status_item("Ready"))
            .item(status_item("Ln 1, Col 1"))
            .right(status_item("UTF-8")),
    );
    let content = view! {
        <div class="p-4 text-sm text-muted-foreground" style={css! { height: 110px; }}>
            {"Custom title bar, document content, and status regions."}
        </div>
    }
    .into_any_element();

    view! {
        <div style={css! { width: 380px; }}>
            {window_border(
                view! {
                    <div class="flex flex-col w-full">
                        {title}
                        {content}
                        {status}
                    </div>
                }
                .into_any_element(),
            )}
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {window_chrome()}
        </div>
    }
}

fn run() {
    #[cfg(not(target_family = "wasm"))]
    let gpui_app = application();
    #[cfg(target_family = "wasm")]
    let gpui_app = single_threaded_web();

    let launch = |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(500.), px(320.)), cx);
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
