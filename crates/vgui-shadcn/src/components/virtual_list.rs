//! Variable-height virtualised lists.
//!
//! [`v_virtual_list`] renders only the rows intersecting a fixed-height
//! viewport, offset by spacers so the scroll track reflects the full content
//! height. Row heights come from [`vgui::VirtualListState`] (uniform estimates by
//! default, per-item measurements supported), so unlike gpui's fixed-row
//! `uniform_list` the rows may differ in height. Wheel events move a scroll
//! offset clamped to the content; the window is recomputed each render from
//! [`vgui::VirtualListState::visible_range`].

use std::rc::Rc;

use gpui::AnyElement;
use vgui::css;
use vgui_base::components::virtual_list::{virtual_list as base_virtual_list, VirtualListProps};

/// A vertically scrolling, variable-height virtual list.
///
/// - `count` rows, each assumed `row_height` px unless later measured.
/// - The viewport is `viewport_height` px tall and clips overflow.
/// - `make_row(index)` builds the element for one row; it is called only for
///   the visible window (plus overscan).
pub fn v_virtual_list(
    count: usize,
    row_height: f32,
    viewport_height: f32,
    make_row: Rc<dyn Fn(usize) -> AnyElement>,
) -> AnyElement {
    base_virtual_list(VirtualListProps {
        count,
        item_extent: row_height,
        viewport: viewport_height,
        make_item: make_row,
        horizontal: false,
        style: css! {
            width: 320px;
            background: var(--card);
            border-width: 1px;
            border-style: solid;
            border-color: var(--border);
            border-radius: var(--radius);
        },
    })
}

/// A horizontally scrolling, variable-width virtual list. Widths/windowing
/// use the same per-item measurement model rotated across the x axis.
pub fn h_virtual_list(
    count: usize,
    item_width: f32,
    viewport_width: f32,
    make_item: Rc<dyn Fn(usize) -> AnyElement>,
) -> AnyElement {
    base_virtual_list(VirtualListProps {
        count,
        item_extent: item_width,
        viewport: viewport_width,
        make_item,
        horizontal: true,
        style: css! {
            height: 120px;
            background: var(--card);
            border-width: 1px;
            border-style: solid;
            border-color: var(--border);
            border-radius: var(--radius);
        },
    })
}
