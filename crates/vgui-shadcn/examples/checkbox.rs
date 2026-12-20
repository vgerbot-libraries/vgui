#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn checkbox() -> impl gpui::IntoElement {
    apply_theme(true);
    let (accepted, set_accepted) = create_signal(false);
    let (mixed, set_mixed) = create_signal(true);
    let (mixed_checked, set_mixed_checked) = create_signal(false);

    view! {
        <div class="w-[320px] flex flex-col gap-4">
            <Checkbox
                checked={accepted.get()}
                indeterminate={false}
                disabled={false}
                accessibility_label={Some("Accept terms".to_string())}
                on_change={Box::new(move |checked: bool, cx: &mut App| set_accepted.set(cx, checked))}
            >
                {"Accept terms"}
            </Checkbox>
            <Checkbox
                checked={mixed_checked.get()}
                indeterminate={mixed.get()}
                disabled={false}
                accessibility_label={None::<String>}
                on_change={Box::new(move |checked: bool, cx: &mut App| {
                    set_mixed.set(cx, false);
                    set_mixed_checked.set(cx, checked);
                })}
            >
                {"Indeterminate preference"}
            </Checkbox>
            <Checkbox
                checked={false}
                indeterminate={false}
                disabled={true}
                accessibility_label={None::<String>}
                on_change={Box::new(|_checked: bool, _cx: &mut App| {})}
            >
                {"Disabled"}
            </Checkbox>
            <div>{format!("Accepted: {}; mixed: {}; mixed checked: {}", accepted.get(), mixed.get(), mixed_checked.get())}</div>
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {checkbox()}
        </div>
    }
}

fn run() {
    #[cfg(not(target_family = "wasm"))]
    let gpui_app = application();
    #[cfg(target_family = "wasm")]
    let gpui_app = single_threaded_web();

    let launch = |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(500.), px(320.)), cx);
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
