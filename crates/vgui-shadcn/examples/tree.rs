#![cfg_attr(target_family = "wasm", no_main)]

use std::rc::Rc;

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn tree() -> impl gpui::IntoElement {
    apply_theme(true);

    let (selected, set_selected) = create_signal(0_u64);
    let nodes = vec![
        TreeNodeData::branch(
            1,
            "src",
            vec![
                TreeNodeData::branch(
                    2,
                    "components",
                    vec![
                        TreeNodeData::leaf(3, "button.rs"),
                        TreeNodeData::leaf(4, "card.rs"),
                    ],
                ),
                TreeNodeData::leaf(5, "lib.rs"),
            ],
        ),
        TreeNodeData::leaf(6, "Cargo.toml"),
    ];
    let selected_id = selected.get();
    let tree = vgui_shadcn::components::tree::tree(
        nodes,
        selected_id,
        Rc::new(move |id, cx| set_selected.set(cx, id)),
    );

    view! {
        <div class="w-72 flex flex-col gap-2">
            <span>{format!("Selected node id: {selected_id}")}</span>
            {tree}
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {tree()}
        </div>
    }
}

fn run() {
    #[cfg(not(target_family = "wasm"))]
    let gpui_app = application();
    #[cfg(target_family = "wasm")]
    let gpui_app = single_threaded_web();

    let launch = |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(520.), px(380.)), cx);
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
