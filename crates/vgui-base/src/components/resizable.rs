//! Pointer-driven split resizing.
//!
//! The behavior owns the first pane's size, the active-pointer anchor and the
//! delta clamping. The style layer supplies the divider's presentation; all
//! geometry here is required for hit testing and layout.

use gpui::{
    px, AnyElement, App, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Point, Styled, Window,
};
use vgui::{create_signal, next_auto_id, Css, ReadSignal, WriteSignal};

/// Minimum first-pane extent in pixels.
pub const MIN_PANE: f32 = 48.0;
/// Divider hit extent in pixels.
pub const HANDLE: f32 = 6.0;

/// Clamp a dragged first-pane size for the available total extent.
pub fn clamp_pane(pane: f32, total: f32) -> f32 {
    let max_pane = (total - MIN_PANE).max(MIN_PANE);
    pane.clamp(MIN_PANE, max_pane)
}

/// Apply one pointer delta to a pane size and clamp the result.
pub fn drag_pane(pane: f32, delta: f32, total: f32) -> f32 {
    clamp_pane(pane + delta, total)
}

/// Reactive pane size and drag anchor.
#[derive(Clone)]
pub struct ResizableState {
    total: f32,
    pane: ReadSignal<f32>,
    set_pane: WriteSignal<f32>,
    anchor: ReadSignal<Option<f32>>,
    set_anchor: WriteSignal<Option<f32>>,
}

impl ResizableState {
    /// Create state with the same initial lower-bound clamp as the widget.
    pub fn new(initial: f32, total: f32) -> Self {
        let (pane, set_pane) = create_signal(initial.max(MIN_PANE));
        let (anchor, set_anchor) = create_signal(Option::<f32>::None);
        Self {
            total,
            pane,
            set_pane,
            anchor,
            set_anchor,
        }
    }

    /// Current first-pane extent.
    pub fn pane(&self) -> f32 {
        self.pane.get()
    }

    /// Current pointer anchor on the active axis, or `None` while idle.
    pub fn anchor(&self) -> Option<f32> {
        self.anchor.get()
    }

    /// Start dragging from a divider pointer position.
    pub fn start(&self, position: f32, cx: &mut App) {
        self.set_anchor.set(cx, Some(position));
    }

    /// Start a root fallback drag only when the press lands on the divider
    /// and a divider handler has not already claimed it.
    pub fn start_if_near_handle(&self, position: f32, cx: &mut App) {
        if self.anchor.get().is_some() {
            return;
        }
        if (position - self.pane.get()).abs() <= HANDLE {
            self.set_anchor.set(cx, Some(position));
        }
    }

    /// Apply a move event at `position` to the active drag.
    pub fn drag_to(&self, position: f32, cx: &mut App) {
        let Some(last) = self.anchor.get() else {
            return;
        };
        let next = drag_pane(self.pane.get(), position - last, self.total);
        self.set_pane.set(cx, next);
        self.set_anchor.set(cx, Some(position));
    }

    /// Finish dragging.
    pub fn end(&self, cx: &mut App) {
        self.set_anchor.set(cx, None);
    }
}

/// Props for a horizontal or vertical split.
pub struct ResizableProps {
    pub first: AnyElement,
    pub second: AnyElement,
    pub initial: f32,
    pub total: f32,
    pub horizontal: bool,
    /// Presentation of the divider; its orientation cursor is structural.
    pub handle_style: Css,
}

/// Render a pointer-resizable two-pane split.
pub fn resizable(props: ResizableProps) -> AnyElement {
    let ResizableProps {
        first,
        second,
        initial,
        total,
        horizontal,
        handle_style,
    } = props;

    let state = ResizableState::new(initial, total);

    let root_down = state.clone();
    let root_move = state.clone();
    let root_up = state.clone();
    let handle_down = state.clone();

    let mut root = gpui::div()
        .id(("resizable-root", next_auto_id()))
        .relative()
        .w(px(total))
        .flex()
        .on_mouse_down(
            MouseButton::Left,
            move |ev: &MouseDownEvent, _w: &mut Window, cx: &mut App| {
                root_down.start_if_near_handle(axis(horizontal, ev.position), cx);
            },
        )
        .on_mouse_move(move |ev: &MouseMoveEvent, _w: &mut Window, cx: &mut App| {
            if ev.pressed_button != Some(MouseButton::Left) {
                return;
            }
            root_move.drag_to(axis(horizontal, ev.position), cx);
        })
        .on_mouse_up(
            MouseButton::Left,
            move |_ev: &MouseUpEvent, _w: &mut Window, cx: &mut App| {
                root_up.end(cx);
            },
        );
    root = if horizontal {
        root.flex_row().h_full()
    } else {
        root.flex_col().w_full().h(px(total))
    };

    let pane = state.pane();
    let mut first_box = gpui::div().overflow_hidden().flex_shrink_0();
    first_box = if horizontal {
        first_box.w(px(pane)).h_full()
    } else {
        first_box.h(px(pane)).w_full()
    };
    root = root.child(first_box.child(first));

    let mut handle = gpui::div()
        .id(("resizable-handle", next_auto_id()))
        .flex_shrink_0()
        .on_mouse_down(
            MouseButton::Left,
            move |ev: &MouseDownEvent, _w: &mut Window, cx: &mut App| {
                handle_down.start(axis(horizontal, ev.position), cx);
            },
        );
    handle = if horizontal {
        handle.w(px(HANDLE)).h_full().cursor_col_resize()
    } else {
        handle.h(px(HANDLE)).w_full().cursor_row_resize()
    };
    let handle = handle_style.apply(handle);
    root = root.child(handle);

    let mut second_box = gpui::div().flex_1().overflow_hidden().min_w(px(0.));
    second_box = if horizontal {
        second_box.h_full()
    } else {
        second_box.w_full()
    };
    root = root.child(second_box.child(second));

    root.into_any_element()
}

fn axis(horizontal: bool, position: Point<gpui::Pixels>) -> f32 {
    if horizontal {
        f32::from(position.x)
    } else {
        f32::from(position.y)
    }
}

#[cfg(test)]
mod tests {
    use super::{clamp_pane, drag_pane};

    #[test]
    fn drag_uses_delta_and_clamps_to_both_edges() {
        assert_eq!(drag_pane(100., 60., 400.), 160.);
        assert_eq!(drag_pane(100., -1000., 400.), 48.);
        assert_eq!(drag_pane(100., 1000., 400.), 352.);
    }

    #[test]
    fn tiny_total_keeps_minimum_pane_valid() {
        assert_eq!(clamp_pane(0., 20.), 48.);
        assert_eq!(clamp_pane(100., 20.), 48.);
    }
}
