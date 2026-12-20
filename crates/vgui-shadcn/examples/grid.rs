#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, AnyElement, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn panel(title: &str, body: &str) -> AnyElement {
    let title = title.to_string();
    let body = body.to_string();
    view! {
        <div class="w-full h-full p-3 flex flex-col gap-2">
            <div class="text-sm font-semibold">{title}</div>
            <div class="text-xs text-muted-foreground">{body}</div>
        </div>
    }
    .into_any_element()
}

fn grid() -> impl IntoElement {
    apply_theme(true);
    let mut layout = GridLayout::new(12);
    layout.areas = vec![
        GridArea::new("traffic", 0, 0).col_span(6).row_span(2),
        GridArea::new("errors", 6, 0).col_span(6),
        GridArea::new("deploys", 6, 1).col_span(3),
        GridArea::new("regions", 9, 1).col_span(3),
    ];
    let controller = GridController::new(layout);
    let items = vec![
        GridItem::new("traffic", panel("Traffic", "Requests and latency overview")),
        GridItem::new("errors", panel("Errors", "Stable error rate")),
        GridItem::new("deploys", panel("Deploys", "Three releases this week")),
        GridItem::new("regions", panel("Regions", "Healthy in every region")),
    ];
    let mut props = grid_layout_props(controller, items);
    props.row_height = 54.0;
    view! {
        <div class="w-[720px] p-4">
            <div class="text-base font-semibold mb-3">{"Dashboard grid"}</div>
            {grid_layout(props)}
        </div>
    }
}

fn app() -> impl IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">{grid()}</div>
    }
}

fn run() {
    #[cfg(not(target_family = "wasm"))]
    let gpui_app = application();
    #[cfg(target_family = "wasm")]
    let gpui_app = single_threaded_web();

    let launch = |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(820.), px(480.)), cx);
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
