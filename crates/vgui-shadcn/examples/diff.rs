#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn diff() -> impl gpui::IntoElement {
    apply_theme(true);

    let (editor, split) = DiffEditor::render(
        "name = \"vgui\"\nversion = \"0.1\"\nfeatures = [\"core\"]".to_string(),
        "name = \"vgui\"\nversion = \"0.2\"\nfeatures = [\"core\", \"web\"]".to_string(),
    );
    let mode = if split.get() { "Split" } else { "Unified" };
    let conflict = "<<<<<<< HEAD\nprimary = \"blue\"\n=======\nprimary = \"green\"\n>>>>>>> theme";

    view! {
        <div class="w-full max-w-2xl max-h-72 overflow-y-auto flex flex-col gap-3 p-1">
            <span>{format!("Mode: {mode}")}</span>
            {editor}
            <span>{"Resolved theme conflict example"}</span>
            {conflict_viewer(conflict)}
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {diff()}
        </div>
    }
}

fn run() {
    #[cfg(not(target_family = "wasm"))]
    let gpui_app = application();
    #[cfg(target_family = "wasm")]
    let gpui_app = single_threaded_web();

    let launch = |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(760.), px(500.)), cx);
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
