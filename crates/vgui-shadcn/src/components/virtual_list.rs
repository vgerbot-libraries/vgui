//! Themed variable-height virtualised lists.

use std::rc::Rc;

use gpui::AnyElement;
use vgui::{css, VirtualListController};
use vgui_base::components::virtual_list::{
    virtual_list as base_virtual_list, virtual_list_with_controller, LoadMoreHandler,
    VirtualListMakeItem, VirtualListProps,
};

fn list_style(horizontal: bool) -> vgui::Css {
    if horizontal {
        css! {
            height: 120px;
            background: var(--card);
            border-width: 1px;
            border-style: solid;
            border-color: var(--border);
            border-radius: var(--radius);
        }
    } else {
        css! {
            width: 320px;
            background: var(--card);
            border-width: 1px;
            border-style: solid;
            border-color: var(--border);
            border-radius: var(--radius);
        }
    }
}

fn props(
    count: usize,
    extent: f32,
    viewport: f32,
    make_item: VirtualListMakeItem,
    horizontal: bool,
) -> VirtualListProps {
    VirtualListProps {
        count,
        item_extent: extent,
        viewport,
        make_item,
        horizontal,
        style: list_style(horizontal),
        overscan: None,
        load_more_threshold: None,
        has_more: false,
        loading: false,
        on_load_more: None,
    }
}

/// A vertically scrolling, measured virtual list.
pub fn v_virtual_list(
    count: usize,
    row_height: f32,
    viewport_height: f32,
    make_row: Rc<dyn Fn(usize) -> AnyElement>,
) -> AnyElement {
    base_virtual_list(props(count, row_height, viewport_height, make_row, false))
}

/// A horizontally scrolling, measured virtual list.
pub fn h_virtual_list(
    count: usize,
    item_width: f32,
    viewport_width: f32,
    make_item: Rc<dyn Fn(usize) -> AnyElement>,
) -> AnyElement {
    base_virtual_list(props(count, item_width, viewport_width, make_item, true))
}

/// Controlled vertical list for tables, messages and integration tests.
pub fn v_virtual_list_controlled(
    count: usize,
    row_height: f32,
    viewport_height: f32,
    make_row: Rc<dyn Fn(usize) -> AnyElement>,
    controller: VirtualListController,
) -> AnyElement {
    virtual_list_with_controller(
        props(count, row_height, viewport_height, make_row, false),
        controller,
    )
}

/// Full option entry point while retaining the simple wrappers above.
#[allow(clippy::too_many_arguments)]
pub fn virtual_list_with_load_more(
    count: usize,
    row_height: f32,
    viewport_height: f32,
    make_row: VirtualListMakeItem,
    controller: Option<VirtualListController>,
    has_more: bool,
    loading: bool,
    threshold: usize,
    on_load_more: Option<LoadMoreHandler>,
) -> AnyElement {
    let mut props = props(count, row_height, viewport_height, make_row, false);
    props.has_more = has_more;
    props.loading = loading;
    props.load_more_threshold = Some(threshold);
    props.on_load_more = on_load_more;
    match controller {
        Some(controller) => virtual_list_with_controller(props, controller),
        None => base_virtual_list(props),
    }
}
