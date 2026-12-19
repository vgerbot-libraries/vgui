//! Drag-resizable split panels.
//!
//! Two panels share a draggable divider. Pointer anchoring, delta movement
//! and clamping live in `vgui-base`; this module preserves the shadcn divider
//! color and the public horizontal/vertical entry points.

use std::rc::Rc;

use gpui::{AnyElement, App};
use vgui::css;
pub use vgui_base::components::resizable::{
    clamp_pane_min, drag_pane_min, nudge_pane, nudge_pane_min, ResizableState,
};
use vgui_base::components::resizable::{resizable, ResizableProps};

/// Optional divider constraints and commit callback.
#[derive(Clone)]
pub struct ResizableOptions {
    pub min_first: f32,
    pub on_resize_end: Option<Rc<dyn Fn(f32, &mut App)>>,
}

impl Default for ResizableOptions {
    fn default() -> Self {
        Self {
            min_first: 48.0,
            on_resize_end: None,
        }
    }
}

/// Horizontal split: `left` starts at `initial_left` px, `right` fills the rest.
pub fn h_resizable(
    left: AnyElement,
    right: AnyElement,
    initial_left: f32,
    total_width: f32,
) -> AnyElement {
    split(
        left,
        right,
        initial_left,
        total_width,
        true,
        ResizableOptions::default(),
    )
}

/// Horizontal split with custom minimum pane and resize-commit callback.
pub fn h_resizable_with_options(
    left: AnyElement,
    right: AnyElement,
    initial_left: f32,
    total_width: f32,
    options: ResizableOptions,
) -> AnyElement {
    split(left, right, initial_left, total_width, true, options)
}

/// Vertical split: `top` starts at `initial_top` px, `bottom` fills the rest.
pub fn v_resizable(
    top: AnyElement,
    bottom: AnyElement,
    initial_top: f32,
    total_height: f32,
) -> AnyElement {
    split(
        top,
        bottom,
        initial_top,
        total_height,
        false,
        ResizableOptions::default(),
    )
}

/// Vertical split with custom minimum pane and resize-commit callback.
pub fn v_resizable_with_options(
    top: AnyElement,
    bottom: AnyElement,
    initial_top: f32,
    total_height: f32,
    options: ResizableOptions,
) -> AnyElement {
    split(top, bottom, initial_top, total_height, false, options)
}

fn split(
    first: AnyElement,
    second: AnyElement,
    initial: f32,
    total: f32,
    horizontal: bool,
    options: ResizableOptions,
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
        min_first: options.min_first,
        on_resize_end: options.on_resize_end,
    })
}
