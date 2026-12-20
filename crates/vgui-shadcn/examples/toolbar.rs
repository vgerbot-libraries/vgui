#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

fn toolbar() -> impl gpui::IntoElement {
    apply_theme(true);
    let (actions, set_actions) = create_signal(0u32);
    let bold_setter = set_actions.clone();
    let italic_setter = set_actions.clone();
    let link_setter = set_actions.clone();

    view! {
        <div class="flex flex-col gap-4" style={css! { width: 360px; max-width: 100%; height: 76px; }}>
            <Toolbar>
                <Button
                    variant={ButtonVariant::Outline}
                    size={ButtonSize::Sm}
                    on:click={move |cx: &mut App| bold_setter.update(cx, |count| *count += 1)}
                >
                    {"Bold"}
                </Button>
                <Button
                    variant={ButtonVariant::Outline}
                    size={ButtonSize::Sm}
                    on:click={move |cx: &mut App| italic_setter.update(cx, |count| *count += 1)}
                >
                    {"Italic"}
                </Button>
            {ToolbarSeparator {}.into_any_element()}
                <Button
                    variant={ButtonVariant::Ghost}
                    size={ButtonSize::Sm}
                    on:click={move |cx: &mut App| link_setter.update(cx, |count| *count += 1)}
                >
                    {"Link"}
                </Button>
            </Toolbar>
            <span class="text-sm text-muted-foreground">
                {format!("Toolbar actions: {}", actions.get())}
            </span>
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {toolbar()}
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
