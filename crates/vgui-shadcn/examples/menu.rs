#![cfg_attr(target_family = "wasm", no_main)]

use std::rc::Rc;

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn menu() -> impl gpui::IntoElement {
    apply_theme(true);
    let (status, set_status) = create_signal("No action yet");
    let item = |label: &'static str, value: &'static str| -> MenuItemData {
        let set_status = set_status.clone();
        (
            label.to_string(),
            Rc::new(move |cx: &mut App| set_status.set(cx, value)),
        )
    };
    let dropdown = dropdown_menu(
        view! {
            <div class="flex items-center h-9 px-3 rounded border text-sm" style={css! { width: 140px; }}>
                {"Actions"}
            </div>
        }
        .into_any_element(),
        vec![item("Duplicate", "Duplicate selected"), item("Archive", "Archive selected")],
    );
    let context = context_menu(
        view! {
            <div class="flex items-center justify-center rounded border bg-muted text-sm text-muted-foreground" style={css! { width: 340px; height: 110px; }}>
                {"Right-click this area"}
            </div>
        }
        .into_any_element(),
        vec![item("Copy", "Copy from context menu"), item("Paste", "Paste from context menu")],
    );

    view! {
        <div class="flex flex-col gap-5" style={css! { width: 340px; max-width: 100%; height: 206px; }}>
            {dropdown}
            {context}
            <span class="text-sm text-muted-foreground">{status.get()}</span>
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {menu()}
        </div>
    }
}

fn run() {
    #[cfg(not(target_family = "wasm"))]
    let gpui_app = application();
    #[cfg(target_family = "wasm")]
    let gpui_app = single_threaded_web();

    let launch = |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(500.), px(360.)), cx);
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
