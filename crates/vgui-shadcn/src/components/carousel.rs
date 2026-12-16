//! Cycling content carousel.
//!
//! Holds a ring of slide elements with a reactive index owned by
//! `vgui-base`. Prev/next buttons and clickable dots move between slides
//! (wrapping). When `auto_advance_ms` is non-zero the carousel advances
//! automatically on that interval.

use gpui::{
    px, AnyElement, App, ClickEvent, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window,
};
use vgui::next_auto_id;
use vgui_base::components::carousel::CarouselState;

/// A horizontally cycling carousel over `slides`.
///
/// - `slides` — the content ring; a single slide is shown as-is.
/// - `auto_advance_ms` — autoplay period; `0` disables autoplay.
pub fn carousel(slides: Vec<AnyElement>, auto_advance_ms: u64) -> gpui::AnyElement {
    let count = slides.len();
    let state = CarouselState::new(count, auto_advance_ms);
    let current = state.current();

    let mut root = gpui::div()
        .id(("carousel", next_auto_id()))
        .relative()
        .w_full();

    if let Some(slide) = slides.into_iter().nth(current) {
        root = root.child(slide);
    }

    if count > 1 {
        // Prev / next arrow buttons.
        let prev = nav_arrow("\u{2039}", "carousel-prev", state.clone(), true);
        let next = nav_arrow("\u{203A}", "carousel-next", state.clone(), false);
        root = root.child(prev).child(next);

        // Clickable indicator dots.
        let mut dots = gpui::div()
            .absolute()
            .bottom_2()
            .left_0()
            .right_0()
            .flex()
            .flex_row()
            .justify_center()
            .gap_1();
        for i in 0..count {
            let dot_state = state.clone();
            let active = i == current;
            let mut dot = gpui::div()
                .id(("carousel-dot", next_auto_id()))
                .w(px(8.))
                .h(px(8.))
                .rounded_full()
                .cursor_pointer()
                .on_click(move |_: &ClickEvent, _w: &mut Window, cx: &mut App| {
                    dot_state.go_to(i, cx);
                });
            dot = if active {
                dot.bg(gpui::white())
            } else {
                dot.bg(gpui::hsla(0., 0., 1., 0.4))
            };
            dots = dots.child(dot);
        }
        root = root.child(dots);
    }

    root.into_any_element()
}

fn nav_arrow(
    glyph: &'static str,
    id: &'static str,
    state: CarouselState,
    backwards: bool,
) -> AnyElement {
    let arrow = gpui::div()
        .id((id, next_auto_id()))
        .absolute()
        .top_1_2()
        .w(px(28.))
        .h(px(28.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .text_color(gpui::white())
        .bg(gpui::hsla(0., 0., 0., 0.35))
        .rounded_full();
    let arrow = if backwards {
        arrow.left_2()
    } else {
        arrow.right_2()
    };
    arrow
        .on_click(move |_: &ClickEvent, _w: &mut Window, cx: &mut App| {
            state.navigate(backwards, cx);
        })
        .child(glyph)
        .into_any_element()
}
