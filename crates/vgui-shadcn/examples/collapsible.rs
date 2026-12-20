#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn collapsible() -> impl gpui::IntoElement {
    apply_theme(true);
    let (open, set_open) = create_signal(true);

    view! {
        <div class="flex flex-col gap-4" style={css! { width: 360px; min-height: 150px; }}>
            <Button
                variant={ButtonVariant::Outline}
                size={ButtonSize::Default}
                on:click={move |cx: &mut App| set_open.update(cx, |value| *value = !*value)}
            >
                {if open.get() { "Hide details" } else { "Show details" }}
            </Button>
            <Collapsible open={open.get()}>
                <CollapsibleContent open={open.get()}>
                    <div class="rounded border p-3 text-sm">
                        {"Only mounted while open. The trigger lives outside the controlled region."}
                    </div>
                </CollapsibleContent>
            </Collapsible>
            <span class="text-sm text-muted-foreground">
                {format!("open = {}", open.get())}
            </span>
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {collapsible()}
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
