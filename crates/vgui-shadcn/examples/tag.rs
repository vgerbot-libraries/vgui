#![cfg_attr(target_family = "wasm", no_main)]

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
#[cfg(not(target_family = "wasm"))]
use gpui_platform::application;
#[cfg(target_family = "wasm")]
use gpui_platform::single_threaded_web;
use vgui::for_each;
use vgui::prelude::*;
use vgui_shadcn::prelude::*;
fn tag() -> impl gpui::IntoElement {
    apply_theme(true);

    let (tags, set_tags) = create_signal(vec!["Alpha", "Beta", "Gamma"]);
    let rows: Vec<gpui::AnyElement> = tags
        .get()
        .into_iter()
        .enumerate()
        .map(|(index, label)| {
            let set_tags = set_tags.clone();
            Tag {
                variant: if index == 0 {
                    TagVariant::Default
                } else if index == 1 {
                    TagVariant::Secondary
                } else {
                    TagVariant::Outline
                },
                label: label.to_string(),
                closable: true,
                on_close: Box::new(move |cx| {
                    set_tags.update(cx, |tags| {
                        tags.remove(index);
                    });
                }),
            }
            .into_any_element()
        })
        .chain(std::iter::once(
            Tag {
                variant: TagVariant::Destructive,
                label: "Locked".to_string(),
                closable: false,
                on_close: Box::new(|_| {}),
            }
            .into_any_element(),
        ))
        .map(|child| {
            gpui::div()
                .h(px(30.))
                .flex()
                .flex_row()
                .items_center()
                .child(child)
                .into_any_element()
        })
        .collect();

    view! {
        <div class="flex flex-col gap-1" style={css! { width: 320px; max-width: 100%; }}>
            <span>{format!("{} removable tag(s)", tags.get().len())}</span>
            <div class="flex flex-col gap-1">{for_each(rows, |row, _| row)}</div>
        </div>
    }
}

fn app() -> impl gpui::IntoElement {
    view! {
        <div class="w-full h-full bg-[#282a36] flex items-center justify-center p-4">
            {tag()}
        </div>
    }
}

fn run() {
    #[cfg(not(target_family = "wasm"))]
    let gpui_app = application();
    #[cfg(target_family = "wasm")]
    let gpui_app = single_threaded_web();

    let launch = |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(520.), px(360.)), cx);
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
