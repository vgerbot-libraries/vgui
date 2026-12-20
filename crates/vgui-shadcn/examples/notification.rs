#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn notification() -> impl gpui::IntoElement {
    apply_theme(true);
    let (toasts, set_toasts) = create_store(Vec::<Toast>::new());

    let add_toast = |id: u64, toast: Toast| {
        let toasts = toasts.clone();
        let set_toasts = set_toasts.clone();
        move |cx: &mut App| {
            if !toasts.get_with(cx).iter().any(|entry| entry.id == id) {
                set_toasts.update(cx, |entries| entries.push(toast.clone()));
            }
        }
    };

    let viewport = ToastViewport {
        toasts: toasts.get(),
        on_dismiss: Box::new({
            let set_toasts = set_toasts.clone();
            move |id, cx| {
                set_toasts.update(cx, |entries| entries.retain(|toast| toast.id != id));
            }
        }),
    };

    let saved = Button {
        variant: ButtonVariant::Default,
        size: ButtonSize::Default,
        on_click: Box::new(add_toast(
            1,
            Toast::new(1, "Saved").description("Your changes are stored."),
        )),
        children: vec!["Add saved toast".to_string().into_any_element()],
    }
    .into_any_element();
    let failed = Button {
        variant: ButtonVariant::Destructive,
        size: ButtonSize::Default,
        on_click: Box::new(add_toast(
            2,
            Toast::new(2, "Failed")
                .description("Disk is full.")
                .destructive(),
        )),
        children: vec!["Add error toast".to_string().into_any_element()],
    }
    .into_any_element();

    view! {
        <div class="w-full h-full flex flex-col items-start gap-3 p-6">
            <span>{format!("{} notification(s)", toasts.get().len())}</span>
            <div class="flex flex-col gap-2">
                {saved}
                {failed}
            </div>
            {viewport}
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36]">
            {notification()}
        </div>
    }
}

fn run() {
    #[cfg(not(target_family = "wasm"))]
    let gpui_app = application();
    #[cfg(target_family = "wasm")]
    let gpui_app = single_threaded_web();

    let launch = |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(640.), px(360.)), cx);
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
