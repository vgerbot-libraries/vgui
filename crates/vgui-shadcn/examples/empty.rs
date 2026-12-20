#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn empty() -> impl gpui::IntoElement {
    apply_theme(true);

    Empty {
        children: vec![
            EmptyHeader {
                children: vec![
                    EmptyMedia {
                        children: vec![icon("folder").size_px(36.).into_any_element()],
                    }
                    .into_any_element(),
                    EmptyTitle {
                        children: vec!["No projects yet".to_string().into_any_element()],
                    }
                    .into_any_element(),
                    EmptyDescription {
                        children: vec!["Create a project to start organizing your work."
                            .to_string()
                            .into_any_element()],
                    }
                    .into_any_element(),
                ],
            }
            .into_any_element(),
            EmptyContent {
                children: vec![Button {
                    variant: ButtonVariant::Default,
                    size: ButtonSize::Default,
                    on_click: Box::new(|_| {}),
                    children: vec!["New project".to_string().into_any_element()],
                }
                .into_any_element()],
            }
            .into_any_element(),
        ],
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {empty()}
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
