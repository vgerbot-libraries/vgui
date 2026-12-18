#![cfg_attr(target_family = "wasm", no_main)]

use std::rc::Rc;

use gpui::{px, size, AnyElement, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn panel(text: &'static str) -> AnyElement {
    view! {
        <div class="w-full h-full p-3 text-sm text-muted-foreground">
            {text}
        </div>
    }
    .into_any_element()
}

fn dock() -> impl gpui::IntoElement {
    apply_theme(false);
    let files = DockNode::leaf(vec![
        PanelView::new(
            "Files",
            Rc::new(|| panel("Project files\n  src/lib.rs\n  examples/dock.rs")),
        ),
        PanelView::new("Search", Rc::new(|| panel("Search results appear here."))),
    ]);
    let inspector = DockNode::leaf(vec![PanelView::new(
        "Inspector",
        Rc::new(|| panel("Panel properties and details.")),
    )]);
    let root = DockNode::split_horizontal(files, inspector, 0.65);

    view! {
        <div>{vgui_shadcn::components::dock::dock(dock_area(root, 420.0, 260.0))}</div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full flex items-center justify-center p-4">
            {dock()}
        </div>
    }
}

fn run() {
    #[cfg(not(target_family = "wasm"))]
    let gpui_app = application();
    #[cfg(target_family = "wasm")]
    let gpui_app = single_threaded_web();

    let launch = |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(560.), px(380.)), cx);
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
