#![cfg_attr(target_family = "wasm", no_main)]

use std::rc::Rc;

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn menu_bar() -> impl gpui::IntoElement {
    apply_theme(true);
    let (status, set_status) = create_signal("No command yet");
    let items = vec![
        (
            "New file".to_string(),
            Rc::new(move |cx: &mut App| set_status.set(cx, "New file selected"))
                as Rc<dyn Fn(&mut App)>,
        ),
        (
            "Save".to_string(),
            Rc::new(|_cx: &mut App| {}) as Rc<dyn Fn(&mut App)>,
        ),
    ];
    let bar = vgui_shadcn::components::menu_bar::menu_bar(vec![MenuEntry::new("File", items)]);

    view! {
        <div class="flex flex-col gap-4" style={css! { width: 380px; max-width: 100%; height: 68px; }}>
            {bar}
            <span class="text-sm text-muted-foreground">{status.get()}</span>
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {menu_bar()}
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
