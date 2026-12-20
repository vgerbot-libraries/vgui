#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;

// The view macro requires explicit `value` braces for component properties.
#[allow(clippy::redundant_field_names)]
fn accordion() -> impl gpui::IntoElement {
    apply_theme(true);
    let (open, set_open) = create_signal(vec![0usize]);
    let items = vec![
        AccordionItem {
            title: "Account".to_string().into_any_element(),
            content: "Manage your profile and signing-in preferences."
                .to_string()
                .into_any_element(),
            disabled: false,
        },
        AccordionItem {
            title: "Notifications".to_string().into_any_element(),
            content: "Choose when email and in-app notifications are sent."
                .to_string()
                .into_any_element(),
            disabled: false,
        },
        AccordionItem {
            title: "Advanced".to_string().into_any_element(),
            content: "This section is unavailable in the preview."
                .to_string()
                .into_any_element(),
            disabled: true,
        },
    ];

    view! {
        <div class="flex flex-col gap-4" style={css! { width: 380px; }}>
            <span class="text-sm text-muted-foreground">
                {format!("Open indices: {:?}", open.get())}
            </span>
            <Accordion
                items={items}
                open={open.get()}
                multiple={false}
                disabled={false}
                on_open_change={move |next: Vec<usize>, cx: &mut App| set_open.set(cx, next)}
            />
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {accordion()}
        </div>
    }
}

fn run() {
    #[cfg(not(target_family = "wasm"))]
    let gpui_app = application();
    #[cfg(target_family = "wasm")]
    let gpui_app = single_threaded_web();

    let launch = |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(500.), px(420.)), cx);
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
