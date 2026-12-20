#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn command_palette() -> impl gpui::IntoElement {
    apply_theme(true);
    let (runs, set_runs) = create_signal(0_u32);
    let make_command = |title: &'static str, keyword: &'static str| {
        let set_runs = set_runs.clone();
        CommandItem::new(title, move |cx: &mut App| {
            set_runs.update(cx, |count: &mut u32| *count += 1);
        })
        .keywords(&[keyword])
    };

    view! {
        <div class="flex flex-col items-center gap-3">
            <div>"Press Ctrl/Cmd+K, type a command, then use arrows and Enter."</div>
            <div>{format!("Commands run: {}", runs.get())}</div>
            {vgui_shadcn::components::command_palette::command_palette(vec![
                make_command("Create document", "new"),
                make_command("Open settings", "preferences"),
            ])}
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {command_palette()}
        </div>
    }
}

fn run() {
    #[cfg(not(target_family = "wasm"))]
    let gpui_app = application();
    #[cfg(target_family = "wasm")]
    let gpui_app = single_threaded_web();

    let launch = |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(500.), px(340.)), cx);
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
