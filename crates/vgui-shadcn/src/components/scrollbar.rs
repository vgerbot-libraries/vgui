//! shadcn-styled scrollbars for GPUI scroll handles and virtual lists.

use gpui::{AnyElement, Axis, ListState, ScrollHandle};
use vgui::css;
use vgui_base::components::scrollbar::{
    scrollbar as base_scrollbar, ScrollbarHandleState, ScrollbarMode, ScrollbarProps,
    ScrollbarStyles,
};

pub use vgui_base::components::scrollbar::{
    vertical_thumb, ScrollbarGeometry, ScrollbarHandle, MIN_THUMB_EXTENT,
};

fn styles() -> ScrollbarStyles {
    ScrollbarStyles {
        track: css! {
            padding: 2px;
            border-radius: 6px;
        },
        thumb: css! {
            border-radius: 999px;
            background: var(--border);
        },
        idle_track: css! {},
    }
}

/// Render a styled scrollbar for any supported handle.
pub fn scrollbar<H: ScrollbarHandle>(
    handle: H,
    axis: Axis,
    mode: ScrollbarMode,
    state: ScrollbarHandleState,
) -> AnyElement {
    base_scrollbar(ScrollbarProps {
        handle,
        axis,
        mode,
        state,
        styles: styles(),
        accessibility_label: Some("Scroll".into()),
    })
}

/// Always-visible vertical scrollbar for a GPUI scroll container.
pub fn vertical_scrollbar(handle: ScrollHandle, state: ScrollbarHandleState) -> AnyElement {
    scrollbar(handle, Axis::Vertical, ScrollbarMode::Always, state)
}

/// Always-visible horizontal scrollbar for a GPUI scroll container.
pub fn horizontal_scrollbar(handle: ScrollHandle, state: ScrollbarHandleState) -> AnyElement {
    scrollbar(handle, Axis::Horizontal, ScrollbarMode::Always, state)
}

/// Scrollbar adapter for a GPUI `ListState`.
pub fn list_scrollbar(
    state: ListState,
    axis: Axis,
    mode: ScrollbarMode,
    scroll_state: ScrollbarHandleState,
) -> AnyElement {
    scrollbar(state, axis, mode, scroll_state)
}
