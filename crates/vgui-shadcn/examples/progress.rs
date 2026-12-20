#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn progress() -> impl gpui::IntoElement {
    apply_theme(true);
    let (value, set_value) = create_signal(35.0_f64);
    let circle = ProgressCircle {
        value: value.get(),
        max: 100.0,
        size: 72.0,
    };
    let advance = Button {
        variant: ButtonVariant::Default,
        size: ButtonSize::Default,
        on_click: Box::new(move |cx| {
            set_value.update(cx, |value| *value = (*value + 10.0).min(100.0))
        }),
        children: vec!["Advance".to_string().into_any_element()],
    }
    .into_any_element();

    view! {
        <div class="w-full h-full max-w-md flex flex-col items-start gap-5 p-6">
            <span>{format!("{}% complete", value.get() as u32)}</span>
            <Progress value={value.get()} max={100.0} />
            <div class="flex flex-row items-center gap-5">
                {circle}
                {advance}
            </div>
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36]">
            {progress()}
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
