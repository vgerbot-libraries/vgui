#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use std::rc::Rc;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn form_field() -> impl gpui::IntoElement {
    apply_theme(true);
    let (name, set_name) = create_signal(String::new());
    let (submissions, set_submissions) = create_signal(0_u32);
    let current_name = name.get();

    let form = vgui_shadcn::components::form_field::form(
        Rc::new(move |cx: &mut App| set_submissions.update(cx, |count: &mut u32| *count += 1)),
        move || {
            let value = name.get();
            let set_name = set_name.clone();
            let control = TextField {
                value: value.clone(),
                placeholder: "At least 3 characters".to_string(),
                on_input: Box::new(move |next: String, cx: &mut App| set_name.set(cx, next)),
                class: None::<String>,
            }
            .into_any_element();
            gpui::div()
                .w(px(300.))
                .flex()
                .flex_col()
                .gap_3()
                .child(vgui_shadcn::components::form_field::form_field(
                    "Project name",
                    control,
                    value,
                    Rc::new(move |value: &str| {
                        required("Name is required")(value)
                            .or_else(|| min_len(3, "Use at least 3 characters")(value))
                    }),
                ))
                .child(form_submit_button("Submit"))
        },
    );

    view! {
        <div class="flex flex-col items-center gap-4">
            {form}
            <div>{format!("Current value: {current_name}; valid submissions: {}", submissions.get())}</div>
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {form_field()}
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
