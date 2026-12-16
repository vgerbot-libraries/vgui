//! Drag-resizable split panels.
//!
//! Two panels share a draggable divider. Pointer anchoring, delta movement
//! and clamping live in `vgui-base`; this module preserves the shadcn divider
//! color and the public horizontal/vertical entry points.

use gpui::AnyElement;
use vgui::css;
use vgui_base::components::resizable::{resizable, ResizableProps};

/// Horizontal split: `left` starts at `initial_left` px, `right` fills the rest.
pub fn h_resizable(
    left: AnyElement,
    right: AnyElement,
    initial_left: f32,
    total_width: f32,
) -> AnyElement {
    split(left, right, initial_left, total_width, true)
}

/// Vertical split: `top` starts at `initial_top` px, `bottom` fills the rest.
pub fn v_resizable(
    top: AnyElement,
    bottom: AnyElement,
    initial_top: f32,
    total_height: f32,
) -> AnyElement {
    split(top, bottom, initial_top, total_height, false)
}

fn split(
    first: AnyElement,
    second: AnyElement,
    initial: f32,
    total: f32,
    horizontal: bool,
) -> AnyElement {
    resizable(ResizableProps {
        first,
        second,
        initial,
        total,
        horizontal,
        handle_style: css! {
            background: var(--border);
        },
    })
}
