//! Windowed variable-extent lists and wheel-driven scrolling.

use std::rc::Rc;

use gpui::{
    px, AnyElement, App, InteractiveElement, IntoElement, ParentElement, ScrollDelta,
    ScrollWheelEvent, Styled, Window,
};
use vgui::{create_signal, next_auto_id, Css, VirtualListState};

/// Factory for the visible item at an index.
pub type VirtualListMakeItem = Rc<dyn Fn(usize) -> AnyElement>;

/// Props for [`virtual_list`].
pub struct VirtualListProps {
    pub count: usize,
    pub item_extent: f32,
    pub viewport: f32,
    pub make_item: VirtualListMakeItem,
    pub horizontal: bool,
    /// Viewport chrome and the cross-axis size owned by the style layer.
    pub style: Css,
}

fn wheel_delta(delta: &ScrollDelta, horizontal: bool, item_extent: f32) -> f32 {
    match delta {
        ScrollDelta::Pixels(point) => {
            if horizontal {
                f32::from(point.x)
            } else {
                f32::from(point.y)
            }
        }
        ScrollDelta::Lines(point) => {
            let lines = if horizontal { point.x } else { point.y };
            lines * item_extent
        }
    }
}

fn next_scroll_offset(current: f32, delta: f32, total: f32, viewport: f32) -> f32 {
    let max_offset = (total - viewport).max(0.0);
    (current - delta).clamp(0.0, max_offset)
}

/// Render a windowed list in either orientation.
pub fn virtual_list(props: VirtualListProps) -> AnyElement {
    let VirtualListProps {
        count,
        item_extent,
        viewport,
        make_item,
        horizontal,
        style,
    } = props;

    let state = VirtualListState::new(count, item_extent).with_overscan(item_extent);
    let (scroll, set_scroll) = create_signal(0.0_f32);

    let offset = scroll.get();
    let total = state.total_height();
    let clamped = next_scroll_offset(offset, 0.0, total, viewport);
    let (first, last) = state.visible_range(clamped, viewport);
    let before = state.top_spacer(first);
    let after = state.bottom_spacer(last.saturating_sub(1));

    let read_scroll = scroll.clone();
    let set_scroll_on_wheel = set_scroll.clone();

    let mut viewport_el = gpui::div()
        .id(("virtual-list", next_auto_id()))
        .overflow_hidden()
        .on_scroll_wheel(
            move |ev: &ScrollWheelEvent, _w: &mut Window, cx: &mut App| {
                let delta = wheel_delta(&ev.delta, horizontal, item_extent);
                let current = read_scroll.get();
                set_scroll_on_wheel.set(cx, next_scroll_offset(current, delta, total, viewport));
            },
        );

    if horizontal {
        viewport_el = viewport_el.w(px(viewport));
        let mut track = gpui::div().flex().flex_row();
        if before > 0.0 {
            track = track.child(gpui::div().w(px(before)).h(px(1.)));
        }
        for index in first..last {
            track = track.child(make_item(index));
        }
        if after > 0.0 {
            track = track.child(gpui::div().w(px(after)).h(px(1.)));
        }
        viewport_el = viewport_el.child(track);
    } else {
        viewport_el = viewport_el.h(px(viewport));
        let mut track = gpui::div().flex().flex_col();
        if before > 0.0 {
            track = track.child(gpui::div().w(px(1.)).h(px(before)));
        }
        for index in first..last {
            track = track.child(make_item(index));
        }
        if after > 0.0 {
            track = track.child(gpui::div().w(px(1.)).h(px(after)));
        }
        viewport_el = viewport_el.child(track);
    }

    style.apply(viewport_el).into_any_element()
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::next_scroll_offset;

    #[test]
    fn wheel_moves_visible_window_and_clamps_to_content() {
        assert_eq!(next_scroll_offset(0.0, -640.0, 32_000.0, 192.0), 640.0);
        assert_eq!(next_scroll_offset(640.0, 640.0, 32_000.0, 192.0), 0.0);
        assert_eq!(
            next_scroll_offset(31_800.0, -640.0, 32_000.0, 192.0),
            31_808.0
        );
        assert_eq!(next_scroll_offset(0.0, 640.0, 32_000.0, 192.0), 0.0);
    }
}
