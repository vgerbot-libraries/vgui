#![cfg_attr(target_family = "wasm", no_main)]

use std::rc::Rc;

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn multi_select() -> impl IntoElement {
    apply_theme(true);
    let (selected, set_selected) = create_signal(vec!["rust".to_string()]);
    let items = vec![
        SelectItem::new("Rust", "rust".to_string()),
        SelectItem::new("TypeScript", "typescript".to_string()),
        SelectItem::new("Python", "python".to_string()),
        SelectItem::new("Go", "go".to_string()),
    ];
    let props = ShadcnMultiSelectProps::new(
        items,
        selected.get(),
        Rc::new(move |values, cx| set_selected.set(cx, values)),
    )
    .placeholder("Choose languages")
    .max_selected(2)
    .searchable(true);
    let summary = selected.get().join(", ");

    view! {
        <div class="w-[360px] flex flex-col gap-3">
            <div class="text-base font-semibold">{"Project languages"}</div>
            {vgui_shadcn::components::select::multi_select(props)}
            <div class="text-xs text-muted-foreground">{format!("Selected: {summary}")}</div>
        </div>
    }
}

fn app() -> impl IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">{multi_select()}</div>
    }
}

fn run() {
    #[cfg(not(target_family = "wasm"))]
    let gpui_app = application();
    #[cfg(target_family = "wasm")]
    let gpui_app = single_threaded_web();

    let launch = |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(520.), px(360.)), cx);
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
