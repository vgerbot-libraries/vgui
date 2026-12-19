//! Scrollbar geometry and adapters for GPUI scroll containers and lists.

use gpui::{
    point, px, AnyElement, App, Axis, Bounds, ElementId, InteractiveElement, IntoElement,
    ListState, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels,
    Point, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Window,
};
use vgui::{next_auto_id, Css};

/// Minimum thumb length, in logical pixels.
pub const MIN_THUMB_EXTENT: f32 = 32.0;

/// Interaction phase controlling scrollbar visibility.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollbarMode {
    /// Visible while scrolling or dragging.
    #[default]
    Scrolling,
    /// Visible while the pointer is over the track or thumb.
    Hover,
    /// Always visible while the content overflows.
    Always,
}

/// Linear geometry for one scrollbar axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollbarGeometry {
    /// Scrollable viewport length.
    pub viewport: f32,
    /// Total content length.
    pub content: f32,
    /// Distance from the content origin, always non-negative.
    pub offset: f32,
    /// Thumb start within the track.
    pub thumb_start: f32,
    /// Thumb length, including the minimum-size clamp.
    pub thumb_size: f32,
    /// Maximum legal content offset.
    pub max_offset: f32,
}

impl ScrollbarGeometry {
    /// Calculate thumb geometry for a vertical or horizontal track.
    ///
    /// `viewport <= 0`, non-finite values, and content that does not overflow
    /// produce a hidden/zero geometry. Offsets and sizes are clamped to the
    /// legal scroll range.
    pub fn new(viewport: f32, content: f32, offset: f32) -> Self {
        if !viewport.is_finite() || !content.is_finite() || viewport <= 0.0 {
            return Self::EMPTY;
        }
        let content = content.max(viewport);
        let max_offset = (content - viewport).max(0.0);
        let offset = if offset.is_finite() {
            offset.clamp(0.0, max_offset)
        } else {
            0.0
        };
        if max_offset <= 0.0 {
            return Self {
                viewport,
                content,
                offset: 0.0,
                thumb_start: 0.0,
                thumb_size: viewport,
                max_offset: 0.0,
            };
        }

        let raw_thumb = viewport * viewport / content;
        let thumb_size = raw_thumb.clamp(MIN_THUMB_EXTENT.min(viewport), viewport);
        let travel = (viewport - thumb_size).max(0.0);
        let thumb_start = if max_offset > 0.0 {
            offset / max_offset * travel
        } else {
            0.0
        };
        Self {
            viewport,
            content,
            offset,
            thumb_start,
            thumb_size,
            max_offset,
        }
    }

    const EMPTY: Self = Self {
        viewport: 0.0,
        content: 0.0,
        offset: 0.0,
        thumb_start: 0.0,
        thumb_size: 0.0,
        max_offset: 0.0,
    };

    /// Whether this axis has content to scroll.
    pub fn is_scrollable(&self) -> bool {
        self.max_offset > 0.0 && self.thumb_size > 0.0
    }

    /// Convert a pointer position on the track to a content offset.
    pub fn offset_at_pointer(&self, pointer: f32, grab_offset: f32) -> f32 {
        let travel = (self.viewport - self.thumb_size).max(0.0);
        if travel <= 0.0 || self.max_offset <= 0.0 {
            return 0.0;
        }
        let start = pointer - grab_offset;
        (start / travel * self.max_offset).clamp(0.0, self.max_offset)
    }

    /// Offset for a track press outside the thumb.
    ///
    /// The viewport-sized page overlap follows normal scrollbar paging: a
    /// press before the thumb moves one page up, after it one page down.
    pub fn offset_for_track_press(&self, pointer: f32) -> f32 {
        if pointer < self.thumb_start {
            (self.offset - self.viewport).max(0.0)
        } else {
            (self.offset + self.viewport).min(self.max_offset)
        }
    }
}

/// Read and write one scrollable GPUI component.
pub trait ScrollbarHandle: Clone + 'static {
    /// Viewport bounds in window coordinates.
    fn viewport_bounds(&self) -> Bounds<Pixels>;
    /// Scroll offset; GPUI uses negative values from the content origin.
    fn offset(&self) -> Point<Pixels>;
    /// Set the scroll offset in GPUI's sign convention.
    fn set_offset(&self, offset: Point<Pixels>);
    /// Full content size.
    fn content_size(&self) -> gpui::Size<Pixels>;
    /// Notify a list that thumb dragging has begun.
    fn start_drag(&self) {}
    /// Notify a list that thumb dragging has ended.
    fn end_drag(&self) {}
}

impl ScrollbarHandle for ScrollHandle {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.bounds()
    }

    fn offset(&self) -> Point<Pixels> {
        self.offset()
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        ScrollHandle::set_offset(self, offset);
    }
    fn content_size(&self) -> gpui::Size<Pixels> {
        let viewport = self.bounds().size;
        let max = self.max_offset();
        gpui::size(viewport.width + max.x, viewport.height + max.y)
    }
}

impl ScrollbarHandle for ListState {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        ListState::viewport_bounds(self)
    }

    fn offset(&self) -> Point<Pixels> {
        self.scroll_px_offset_for_scrollbar()
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        self.set_offset_from_scrollbar(offset);
    }

    fn content_size(&self) -> gpui::Size<Pixels> {
        let viewport = self.viewport_bounds().size;
        let max = self.max_offset_for_scrollbar();
        gpui::size(viewport.width, viewport.height + max.y)
    }

    fn start_drag(&self) {
        self.scrollbar_drag_started();
    }

    fn end_drag(&self) {
        self.scrollbar_drag_ended();
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum DragState {
    Thumb { grab: f32 },
}

/// Persistent interaction state for a scrollbar.
///
/// Create once per scrollbar in a render scope and reuse across frames.
#[derive(Clone)]
pub struct ScrollbarHandleState {
    id: gpui::ElementId,
    drag: vgui::ReadSignal<Option<(Axis, f32)>>,
    set_drag: vgui::WriteSignal<Option<(Axis, f32)>>,
    hovered: vgui::ReadSignal<bool>,
    set_hovered: vgui::WriteSignal<bool>,
    scrolled: vgui::ReadSignal<bool>,
    set_scrolled: vgui::WriteSignal<bool>,
}

impl ScrollbarHandleState {
    /// Must be created in a vgui render scope.
    pub fn new() -> Self {
        let (drag, set_drag) = vgui::create_signal(None);
        let (hovered, set_hovered) = vgui::create_signal(false);
        let (scrolled, set_scrolled) = vgui::create_signal(false);
        Self {
            id: ("vgui-scrollbar", next_auto_id()).into(),
            drag,
            set_drag,
            set_hovered,
            hovered,
            scrolled,
            set_scrolled,
        }
    }

    /// Whether a thumb is currently being dragged.
    pub fn is_dragging(&self) -> bool {
        self.drag.get().is_some()
    }

    /// Whether the pointer is over the scrollbar.
    pub fn is_hovered(&self) -> bool {
        self.hovered.get()
    }

    /// Note a scroll event for [`ScrollbarMode::Scrolling`].
    pub fn note_scroll(&self, cx: &mut App) {
        self.set_scrolled.set(cx, true);
    }

    fn clear_scrolled(&self, cx: &mut App) {
        self.set_scrolled.set(cx, false);
    }

    /// Whether the thumb/track should be shown for `mode`.
    pub fn visible(&self, mode: ScrollbarMode, scrollable: bool) -> bool {
        scrollable
            && match mode {
                ScrollbarMode::Always => true,
                ScrollbarMode::Hover => self.hovered.get() || self.is_dragging(),
                ScrollbarMode::Scrolling => {
                    self.scrolled.get() || self.hovered.get() || self.is_dragging()
                }
            }
    }
}

impl Default for ScrollbarHandleState {
    fn default() -> Self {
        Self::new()
    }
}

/// Presentation slots for one scrollbar orientation.
#[derive(Clone)]
pub struct ScrollbarStyles {
    /// Track element; its own size sets the overlay width/height.
    pub track: Css,
    /// Thumb element.
    pub thumb: Css,
    /// Optional idle track shown when the thumb is hidden.
    pub idle_track: Css,
}

impl Default for ScrollbarStyles {
    fn default() -> Self {
        Self {
            track: Css::new(|_| {}),
            thumb: Css::new(|_| {}),
            idle_track: Css::new(|_| {}),
        }
    }
}

/// Props for [`scrollbar`].
pub struct ScrollbarProps<H: ScrollbarHandle> {
    pub handle: H,
    pub axis: Axis,
    pub mode: ScrollbarMode,
    pub state: ScrollbarHandleState,
    pub styles: ScrollbarStyles,
    pub accessibility_label: Option<gpui::SharedString>,
}

/// Render an interactive vertical or horizontal scrollbar.
///
/// The scrollbar is absolutely positioned by the style layer. Its track uses
/// the measured viewport from `handle`; before the first layout it is hidden.
pub fn scrollbar<H: ScrollbarHandle>(props: ScrollbarProps<H>) -> AnyElement {
    let ScrollbarProps {
        handle,
        axis,
        mode,
        state,
        styles,
        accessibility_label,
    } = props;

    let bounds = handle.viewport_bounds();
    let content = handle.content_size();
    let offset = handle.offset();
    let (viewport, content_len, offset_len) = match axis {
        Axis::Vertical => (
            f32::from(bounds.size.height),
            f32::from(content.height),
            -f32::from(offset.y),
        ),
        Axis::Horizontal => (
            f32::from(bounds.size.width),
            f32::from(content.width),
            -f32::from(offset.x),
        ),
    };
    let geometry = ScrollbarGeometry::new(viewport, content_len, offset_len);
    let visible = state.visible(mode, geometry.is_scrollable());
    let is_vertical = axis == Axis::Vertical;

    let drag = state.drag.get();
    if drag.is_some() && drag.map(|(a, _)| a) != Some(axis) {
        return gpui::div().into_any_element();
    }

    let handle_for_down = handle.clone();
    let state_for_down = state.clone();
    let geometry_for_down = geometry;
    let on_down = move |event: &MouseDownEvent, _window: &mut Window, cx: &mut App| {
        if event.button != gpui::MouseButton::Left || !geometry_for_down.is_scrollable() {
            return;
        }
        let pointer = match axis {
            Axis::Vertical => f32::from(event.position.y - bounds.top()),
            Axis::Horizontal => f32::from(event.position.x - bounds.left()),
        };
        if pointer >= geometry_for_down.thumb_start
            && pointer <= geometry_for_down.thumb_start + geometry_for_down.thumb_size
        {
            let grab = pointer - geometry_for_down.thumb_start;
            state_for_down.set_drag.set(cx, Some((axis, grab)));
            handle_for_down.start_drag();
        } else {
            let target = geometry_for_down.offset_for_track_press(pointer);
            set_handle_offset(&handle_for_down, axis, target);
        }
        cx.stop_propagation();
    };

    let handle_for_move = handle.clone();
    let state_for_move = state.clone();
    let on_move = move |event: &MouseMoveEvent, _window: &mut Window, cx: &mut App| {
        let Some((drag_axis, grab)) = state_for_move.drag.get() else {
            return;
        };
        if drag_axis != axis {
            return;
        }
        let pointer = match axis {
            Axis::Vertical => f32::from(event.position.y - bounds.top()),
            Axis::Horizontal => f32::from(event.position.x - bounds.left()),
        };
        let target = geometry.offset_at_pointer(pointer, grab);
        set_handle_offset(&handle_for_move, axis, target);
        state_for_move.set_scrolled.set(cx, true);
        cx.stop_propagation();
    };

    let handle_for_up = handle.clone();
    let state_for_up = state.clone();
    let on_up = move |_event: &MouseUpEvent, _window: &mut Window, cx: &mut App| {
        if state_for_up.drag.get().is_some_and(|(a, _)| a == axis) {
            state_for_up.set_drag.set(cx, None);
            handle_for_up.end_drag();
            state_for_up.clear_scrolled(cx);
            cx.stop_propagation();
        }
    };

    let state_for_hover = state.clone();
    let mut track = gpui::div()
        .id((
            state.id.clone(),
            if is_vertical {
                "vertical"
            } else {
                "horizontal"
            },
        ))
        .absolute()
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, on_down)
        .on_mouse_move(on_move)
        .on_mouse_up(MouseButton::Left, on_up)
        .on_hover(move |hovered, _window, cx| {
            state_for_hover.set_hovered.set(cx, *hovered);
        });

    track = if is_vertical {
        track.top_0().right_0().h_full().w(px(12.0))
    } else {
        track.left_0().bottom_0().w_full().h(px(12.0))
    };

    if let Some(label) = accessibility_label {
        track = track
            .role(gpui::Role::ScrollBar)
            .aria_label(label)
            .aria_numeric_value(geometry.offset as f64)
            .aria_min_numeric_value(0.0)
            .aria_max_numeric_value(geometry.max_offset as f64);
    }

    let mut thumb = gpui::div().absolute();
    thumb = if is_vertical {
        thumb
            .top(px(geometry.thumb_start))
            .right_0()
            .w_full()
            .h(px(geometry.thumb_size))
    } else {
        thumb
            .left(px(geometry.thumb_start))
            .bottom_0()
            .h_full()
            .w(px(geometry.thumb_size))
    };

    let thumb = styles.thumb.apply(thumb);
    let track = if visible {
        styles.track.apply(track.child(thumb))
    } else {
        styles.idle_track.apply(track)
    };
    track.into_any_element()
}

fn set_handle_offset<H: ScrollbarHandle>(handle: &H, axis: Axis, content_offset: f32) {
    let current = handle.offset();
    let next = match axis {
        Axis::Vertical => point(current.x, px(-content_offset)),
        Axis::Horizontal => point(px(-content_offset), current.y),
    };
    handle.set_offset(next);
}

/// Convenience wrapper for a vertical [`ScrollHandle`] scrollbar.
pub fn vertical_thumb<H: ScrollbarHandle>(
    handle: H,
    state: ScrollbarHandleState,
    styles: ScrollbarStyles,
) -> AnyElement {
    scrollbar(ScrollbarProps {
        handle,
        axis: Axis::Vertical,
        mode: ScrollbarMode::Always,
        state,
        styles,
        accessibility_label: Some("Scroll".into()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumb_geometry_for_short_and_long_content() {
        let long = ScrollbarGeometry::new(200.0, 1000.0, 0.0);
        assert!((long.thumb_size - 40.0).abs() < 0.01);
        assert_eq!(long.thumb_start, 0.0);
        assert!((long.max_offset - 800.0).abs() < 0.01);
        let end = ScrollbarGeometry::new(200.0, 1000.0, 800.0);
        assert!((end.thumb_start - 160.0).abs() < 0.01);

        let min = ScrollbarGeometry::new(200.0, 10_000.0, 0.0);
        assert!((min.thumb_size - MIN_THUMB_EXTENT).abs() < 0.01);

        let short = ScrollbarGeometry::new(200.0, 40.0, 100.0);
        assert!(!short.is_scrollable());
        assert_eq!(short.offset, 0.0);
        assert_eq!(short.thumb_size, 200.0);
    }

    #[test]
    fn drag_and_track_jump_clamp_to_content() {
        let geometry = ScrollbarGeometry::new(200.0, 1000.0, 0.0);
        let max = geometry.max_offset;
        assert_eq!(geometry.offset_at_pointer(-100.0, 0.0), 0.0);
        assert_eq!(geometry.offset_at_pointer(10_000.0, 0.0), max);
        assert_eq!(geometry.offset_at_pointer(100.0, 20.0), 400.0);

        let previous = ScrollbarGeometry::new(200.0, 1000.0, 400.0);
        assert_eq!(previous.offset_for_track_press(0.0), 200.0);
        assert_eq!(previous.offset_for_track_press(199.0), 600.0);
        let at_end = ScrollbarGeometry::new(200.0, 1000.0, 800.0);
        assert_eq!(at_end.offset_for_track_press(199.0), 800.0);
    }

    #[test]
    fn invalid_viewport_is_hidden() {
        assert!(!ScrollbarGeometry::new(0.0, 1000.0, 0.0).is_scrollable());
        assert!(!ScrollbarGeometry::new(-20.0, 1000.0, 0.0).is_scrollable());
        assert!(!ScrollbarGeometry::new(f32::NAN, 1000.0, 0.0).is_scrollable());
    }
}
