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
fn breadcrumb() -> impl gpui::IntoElement {
    apply_theme(true);
    let (selected, set_selected) = create_signal("Navigation");
    let home: BreadcrumbItem = (
        "Home".to_string(),
        Some(Box::new(move |cx: &mut App| set_selected.set(cx, "Home"))),
    );
    let items = vec![
        home,
        ("Components".to_string(), None),
        ("Navigation".to_string(), None),
    ];

    view! {
        <div class="flex flex-col gap-4" style={css! { width: 340px; max-width: 100%; height: 56px; }}>
            <Breadcrumb items={items} />
            <span class="text-sm text-muted-foreground">
                {format!("Selected section: {}", selected.get())}
            </span>
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {breadcrumb()}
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
