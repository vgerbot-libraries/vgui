#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::components::dialog::{DialogComponent, DialogDescription, DialogTitle};
use vgui_shadcn::prelude::*;

fn dialog() -> impl gpui::IntoElement {
    apply_theme(true);
    let (open, set_open) = create_signal(false);

    let cancel = Button {
        variant: ButtonVariant::Outline,
        size: ButtonSize::Default,
        on_click: Box::new({
            let set_open = set_open.clone();
            move |cx| set_open.set(cx, false)
        }),
        children: vec!["Cancel".to_string().into_any_element()],
    }
    .into_any_element();
    let delete = Button {
        variant: ButtonVariant::Destructive,
        size: ButtonSize::Default,
        on_click: Box::new({
            let set_open = set_open.clone();
            move |cx| set_open.set(cx, false)
        }),
        children: vec!["Delete".to_string().into_any_element()],
    }
    .into_any_element();
    let footer = view! {
        <div class="flex flex-row justify-end gap-2 pt-2">
            {cancel}
            {delete}
        </div>
    }
    .into_any_element();
    let dialog = DialogComponent {
        open: open.get(),
        on_close: Box::new({
            let set_open = set_open.clone();
            move |cx| set_open.set(cx, false)
        }),
        children: vec![
            DialogTitle {
                children: vec!["Delete item?".to_string().into_any_element()],
            }
            .into_any_element(),
            DialogDescription {
                children: vec!["This action cannot be undone."
                    .to_string()
                    .into_any_element()],
            }
            .into_any_element(),
            footer,
        ],
    };
    let trigger = Button {
        variant: ButtonVariant::Default,
        size: ButtonSize::Default,
        on_click: Box::new(move |cx| set_open.set(cx, true)),
        children: vec!["Open dialog".to_string().into_any_element()],
    }
    .into_any_element();

    view! {
        <div class="w-full h-full flex flex-col items-start gap-3 p-6">
            <span>{if open.get() { "Dialog open" } else { "Dialog closed" }}</span>
            {trigger}
            {dialog}
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36]">
            {dialog()}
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
