#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn nav_stack() -> impl gpui::IntoElement {
    apply_theme(true);
    let stack = NavStack::new("Root");
    let back = nav_back_button(stack.clone(), "Back");
    let reset_stack = stack.clone();
    let page_stack = stack.clone();
    let depth_stack = stack.clone();
    let pages = vgui_shadcn::components::nav_stack::nav_stack(
        stack.clone(),
        move |page: &&str, depth: usize| {
            let next_stack = page_stack.clone();
            let next = if *page == "Root" {
                "Details"
            } else {
                "Settings"
            };
            view! {
            <div class="flex flex-col gap-3">
                <span class="text-base font-medium">{format!("{page} page · depth {depth}")}</span>
                <Button
                    variant={ButtonVariant::Outline}
                    size={ButtonSize::Sm}
                    on:click={move |cx: &mut App| next_stack.push(cx, next)}
                >
                    {format!("Push {next}")}
                </Button>
            </div>
        }
        .into_any_element()
        },
    );

    view! {
        <div class="flex flex-col gap-4" style={css! { width: 360px; max-width: 100%; height: 150px; }}>
            <div class="flex flex-row items-center gap-3" style={css! { height: 36px; }}>
                <div class="flex items-center" style={css! { width: 72px; }}>{back}</div>
                <Button
                    variant={ButtonVariant::Ghost}
                    size={ButtonSize::Sm}
                    on:click={move |cx: &mut App| reset_stack.reset(cx, "Root")}
                >
                    {"Reset to root"}
                </Button>
                <span class="text-sm text-muted-foreground">
                    {format!("Depth: {}", depth_stack.depth())}
                </span>
            </div>
            {pages}
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {nav_stack()}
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
