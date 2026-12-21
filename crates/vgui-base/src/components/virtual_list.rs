//! Windowed variable-extent lists, measured rows and keyboard scrolling.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    px, AnyElement, App, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, ScrollDelta,
    ScrollWheelEvent, Styled, Window,
};
use vgui::{create_store, next_auto_id, Css, VirtualListController};

/// Factory for the visible item at an index.
pub type VirtualListMakeItem = Rc<dyn Fn(usize) -> AnyElement>;
/// Called once when the visible window approaches the end of available data.
pub type LoadMoreHandler = Rc<dyn Fn(&mut App)>;

/// Props for [`virtual_list`].
pub struct VirtualListProps {
    pub count: usize,
    pub item_extent: f32,
    pub viewport: f32,
    pub make_item: VirtualListMakeItem,
    pub horizontal: bool,
    /// Viewport chrome and the cross-axis size owned by the style layer.
    pub style: Css,
    /// Extra materialised extent in pixels. Defaults to one estimated item.
    pub overscan: Option<f32>,
    /// Start loading when this many items remain after the visible window.
    pub load_more_threshold: Option<usize>,
    pub has_more: bool,
    pub loading: bool,
    pub on_load_more: Option<LoadMoreHandler>,
}

/// Persistent viewport and load-more latch for one virtual list.
#[derive(Clone)]
pub struct VirtualListRuntime {
    pub controller: VirtualListController,
    persistent: Rc<RuntimePersistent>,
}

struct RuntimePersistent {
    requested: Cell<bool>,
    last_count: Cell<usize>,
    was_loading: Cell<bool>,
}

impl VirtualListRuntime {
    /// Must be created in the same render scope as other vgui state hooks.
    pub fn new(count: usize, item_extent: f32) -> Self {
        let controller = VirtualListController::new(count, item_extent);
        let (persistent, _) = create_store(Rc::new(RuntimePersistent {
            requested: Cell::new(false),
            last_count: Cell::new(usize::MAX),
            was_loading: Cell::new(false),
        }));
        Self {
            controller,
            persistent: persistent.get(),
        }
    }
}

/// Whether a load-more request should be latched for the current end condition.
pub fn should_load_more(
    count: usize,
    last_exclusive: usize,
    threshold: usize,
    has_more: bool,
    loading: bool,
) -> bool {
    has_more
        && !loading
        && count > 0
        && last_exclusive > 0
        && last_exclusive <= count
        && count.saturating_sub(last_exclusive) <= threshold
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

/// Render a windowed list using a persistent runtime.
pub fn virtual_list_with_runtime(
    props: VirtualListProps,
    runtime: VirtualListRuntime,
) -> AnyElement {
    let VirtualListProps {
        count,
        item_extent,
        viewport,
        make_item,
        horizontal,
        style,
        overscan,
        load_more_threshold,
        has_more,
        loading,
        on_load_more,
    } = props;
    let persistent = runtime.persistent;
    let controller = runtime.controller;
    vgui::__with_root_cx(move |cx| {
        controller.resize(count, cx);
        let offset = controller.clamp(viewport, cx);
        let (first, last, before, after) = controller.with_state(|state| {
            let (mut first, mut last) = state.visible_range(offset, viewport);
            let extra = overscan.unwrap_or(item_extent).max(0.0);
            if extra > 0.0 {
                let extra_items = (extra / item_extent.max(1.0)).ceil() as usize;
                first = first.saturating_sub(extra_items);
                last = (last + extra_items).min(count);
            }
            (
                first,
                last,
                state.top_spacer(first),
                state.bottom_spacer(last.saturating_sub(1)),
            )
        });

        if persistent.last_count.get() != count
            || (persistent.was_loading.get() && !loading)
            || !has_more
        {
            persistent.requested.set(false);
        }
        persistent.last_count.set(count);
        persistent.was_loading.set(loading);
        if should_load_more(
            count,
            last,
            load_more_threshold.unwrap_or(5),
            has_more,
            loading,
        ) && !persistent.requested.get()
        {
            if let Some(on_load_more) = on_load_more {
                persistent.requested.set(true);
                cx.defer(move |cx| on_load_more(cx));
            }
        }

        let wheel_controller = controller.clone();
        let mut viewport_el = gpui::div()
            .id(("virtual-list", next_auto_id()))
            .overflow_hidden()
            .on_scroll_wheel(
                move |ev: &ScrollWheelEvent, _w: &mut Window, cx: &mut App| {
                    let delta = wheel_delta(&ev.delta, horizontal, item_extent);
                    let current = wheel_controller.scroll_offset();
                    let total = wheel_controller.with_state(|state| state.total_height());
                    wheel_controller
                        .set_scroll_offset(next_scroll_offset(current, delta, total, viewport), cx);
                    cx.stop_propagation();
                },
            )
            .on_key_down({
                let controller = controller.clone();
                move |event: &KeyDownEvent, _window: &mut Window, cx: &mut App| {
                    let page = (viewport - item_extent).max(item_extent);
                    let next = match event.keystroke.key.as_str() {
                        "pagedown" => controller.scroll_offset() + page,
                        "pageup" => controller.scroll_offset() - page,
                        "home" => 0.0,
                        "end" => f32::MAX,
                        "down" if !horizontal => controller.scroll_offset() + item_extent,
                        "up" if !horizontal => controller.scroll_offset() - item_extent,
                        "right" if horizontal => controller.scroll_offset() + item_extent,
                        "left" if horizontal => controller.scroll_offset() - item_extent,
                        _ => return,
                    };
                    let total = controller.with_state(|state| state.total_height());
                    let next = next.clamp(0.0, (total - viewport).max(0.0));
                    controller.set_scroll_offset(next, cx);
                    cx.stop_propagation();
                }
            });
        let mut track = if horizontal {
            gpui::div().flex().flex_row()
        } else {
            gpui::div().flex().flex_col()
        };
        if before > 0.0 {
            track = if horizontal {
                track.child(gpui::div().w(px(before)).h(px(1.)))
            } else {
                track.child(gpui::div().w(px(1.)).h(px(before)))
            };
        }
        for index in first..last {
            let extent = controller.with_state(|state| state.item_height(index));
            let item = make_item(index);
            let measure_controller = controller.clone();
            let mut wrapper =
                gpui::div()
                    .flex_shrink_0()
                    .on_children_prepainted(move |bounds, _window, cx| {
                        #[cfg(all(
                            not(target_family = "wasm"),
                            any(test, feature = "test-support")
                        ))]
                        vgui::headless::record_rendered_row(index);
                        let Some(bounds) = bounds.first() else {
                            return;
                        };
                        let measured = if horizontal {
                            f32::from(bounds.size.width)
                        } else {
                            f32::from(bounds.size.height)
                        };
                        if measured <= 0.0 {
                            return;
                        }
                        let changed = measure_controller.with_state(|state| {
                            state.len() > index
                                && (state.item_height(index) - measured).abs() >= 0.5
                        });
                        if changed {
                            let measure_controller = measure_controller.clone();
                            cx.defer(move |cx| {
                                measure_controller.apply_measurements(index, &[measured], cx);
                            });
                        }
                    });
            wrapper = if horizontal {
                wrapper.w(px(extent)).h_full()
            } else {
                wrapper.h(px(extent)).w_full()
            };
            track = track.child(wrapper.child(item));
        }
        if after > 0.0 {
            track = if horizontal {
                track.child(gpui::div().w(px(after)).h(px(1.)))
            } else {
                track.child(gpui::div().w(px(1.)).h(px(after)))
            };
        }
        viewport_el = if horizontal {
            viewport_el.w(px(viewport))
        } else {
            viewport_el.h(px(viewport))
        };
        viewport_el = viewport_el.child(track);
        style.apply(viewport_el).into_any_element()
    })
}
/// Render a windowed list in either orientation.
pub fn virtual_list(props: VirtualListProps) -> AnyElement {
    let runtime = VirtualListRuntime::new(props.count, props.item_extent);
    virtual_list_with_runtime(props, runtime)
}

/// Render using a caller-owned controller with a fresh viewport/latch state.
pub fn virtual_list_with_controller(
    props: VirtualListProps,
    controller: VirtualListController,
) -> AnyElement {
    let (persistent, _) = create_store(Rc::new(RuntimePersistent {
        requested: Cell::new(false),
        last_count: Cell::new(usize::MAX),
        was_loading: Cell::new(false),
    }));
    virtual_list_with_runtime(
        props,
        VirtualListRuntime {
            controller,
            persistent: persistent.get(),
        },
    )
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::{next_scroll_offset, should_load_more};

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

    #[test]
    fn load_more_requires_a_near_end_nonempty_window() {
        assert!(should_load_more(100, 85, 20, true, false));
        assert!(!should_load_more(100, 70, 20, true, false));
        assert!(should_load_more(100, 100, 20, true, false));
        assert!(!should_load_more(100, 0, 20, true, false));
        assert!(!should_load_more(0, 0, 20, true, false));
        assert!(!should_load_more(100, 85, 20, false, false));
        assert!(!should_load_more(100, 85, 20, true, true));
    }
}
