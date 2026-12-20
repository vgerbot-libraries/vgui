#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn sidebar() -> impl gpui::IntoElement {
    apply_theme(true);
    let (active, set_active) = create_signal("Inbox");
    let inbox = SidebarItem {
        label: "Inbox".to_string(),
        icon: "◫".to_string(),
        active: active.get() == "Inbox",
        on_click: Box::new({
            let set_active = set_active.clone();
            move |cx: &mut App| set_active.set(cx, "Inbox")
        }),
    };
    let settings = SidebarItem {
        label: "Settings".to_string(),
        icon: "⚙".to_string(),
        active: active.get() == "Settings",
        on_click: Box::new(move |cx: &mut App| set_active.set(cx, "Settings")),
    };

    view! {
        <div class="flex flex-row rounded border overflow-hidden" style={css! { width: 380px; max-width: 100%; height: 210px; }}>
            <Sidebar>
                {inbox}
                {settings}
            </Sidebar>
            <div class="flex flex-col justify-center gap-2 p-4">
                <span class="text-base font-medium">{active.get()}</span>
                <span class="text-sm text-muted-foreground">{"Controlled sidebar selection"}</span>
            </div>
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {sidebar()}
        </div>
    }
}

fn run() {
    #[cfg(not(target_family = "wasm"))]
    let gpui_app = application();
    #[cfg(target_family = "wasm")]
    let gpui_app = single_threaded_web();

    let launch = |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(560.), px(340.)), cx);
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
