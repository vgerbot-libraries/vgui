#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn link() -> impl gpui::IntoElement {
    apply_theme(true);
    let (activations, set_activations) = create_signal(0u32);
    let activate = Link {
        href: None::<String>,
        disabled: false,
        on_activate: Some(Box::new(move |cx: &mut App| {
            set_activations.update(cx, |count| *count += 1);
        })),
        children: vec!["Activate details".to_string().into_any_element()],
    }
    .into_any_element();
    let unavailable = Link {
        href: None::<String>,
        disabled: true,
        on_activate: Some(Box::new(|_cx: &mut App| {})),
        children: vec!["Unavailable".to_string().into_any_element()],
    }
    .into_any_element();

    view! {
        <div class="flex flex-col gap-5" style={css! { width: 340px; max-width: 100%; height: 60px; }}>
            <div class="flex flex-row gap-6">
                {activate}
                {unavailable}
            </div>
            <span class="text-sm text-muted-foreground">
                {format!("Activations: {}", activations.get())}
            </span>
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {link()}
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
