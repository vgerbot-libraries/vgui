//! Touch-selection range state, handle grabbing and drag mathematics.

use std::rc::Rc;

use gpui::{
    px, App, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, StatefulInteractiveElement, Styled, Window,
};
use vgui::{create_signal, next_auto_id, Css, NodeRef};

/// Geometry mapping character indices to pointer coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TouchSelectionGeometry {
    /// Horizontal advance of one character in the styled track.
    pub char_width: f32,
    /// Pointer grab extent around a caret.
    pub hit_extent: f32,
    /// Height of the interactive caret hit area.
    pub caret_height: f32,
}

/// Stateful touch-selection range.
pub struct TouchSelection {
    len: usize,
    start: usize,
    end: usize,
}

impl TouchSelection {
    /// Selection over a string of `len` characters, initially selecting all.
    pub fn new(len: usize) -> Self {
        Self {
            len,
            start: 0,
            end: len,
        }
    }

    /// Set the initial selected range (clamped/ordered).
    pub fn range(mut self, start: usize, end: usize) -> Self {
        self.start = start.min(end).min(self.len);
        self.end = end.max(start).min(self.len);
        self
    }
}

fn index_at(x: f32, len: usize, char_width: f32) -> usize {
    ((x / char_width).round() as isize).clamp(0, len as isize) as usize
}

fn grabbed_handle(
    x: f32,
    start: usize,
    end: usize,
    geometry: TouchSelectionGeometry,
) -> Option<u8> {
    let sx = start as f32 * geometry.char_width;
    let ex = end as f32 * geometry.char_width;
    if (x - sx).abs() <= geometry.hit_extent {
        Some(0)
    } else if (x - ex).abs() <= geometry.hit_extent {
        Some(1)
    } else {
        None
    }
}

fn dragged_range(handle: u8, index: usize, start: usize, end: usize) -> (usize, usize) {
    if handle == 0 {
        (index.min(end), end)
    } else {
        (start, index.max(start))
    }
}

/// Callback reporting an ordered selection range.
pub type TouchSelectionChangeHandler = Rc<dyn Fn(usize, usize, &mut App)>;
/// Factory for a caret part that is rendered for both ends.
pub type TouchCaretCss = Rc<dyn Fn() -> Css>;

/// Visual slots for the track, band and caret parts.
pub struct TouchSelectionStyles {
    pub root: Css,
    pub track: Css,
    pub band: Css,
    pub stem: TouchCaretCss,
    pub knob: TouchCaretCss,
}

fn empty_css() -> Css {
    Css::new(|_| {})
}

impl Default for TouchSelectionStyles {
    fn default() -> Self {
        Self {
            root: empty_css(),
            track: empty_css(),
            band: empty_css(),
            stem: Rc::new(empty_css),
            knob: Rc::new(empty_css),
        }
    }
}

/// Props for [`touch_selection`].
pub struct TouchSelectionProps {
    pub config: TouchSelection,
    pub geometry: TouchSelectionGeometry,
    pub on_change: TouchSelectionChangeHandler,
    pub styles: TouchSelectionStyles,
}

/// Render two draggable selection handles over a character track.
pub fn touch_selection(props: TouchSelectionProps) -> gpui::AnyElement {
    let TouchSelectionProps {
        config,
        geometry,
        on_change,
        styles,
    } = props;
    let TouchSelection { len, start, end } = config;
    let TouchSelectionStyles {
        root: root_style,
        track: track_style,
        band: band_style,
        stem,
        knob,
    } = styles;

    let (start_sig, set_start) = create_signal(start);
    let (end_sig, set_end) = create_signal(end);
    // Which handle is being dragged, if any: 0 = start, 1 = end.
    let (drag, set_drag) = create_signal(Option::<u8>::None);

    let width = (len as f32) * geometry.char_width + geometry.hit_extent;
    let track_w = (len as f32) * geometry.char_width;

    let s0 = start_sig.get();
    let e0 = end_sig.get();
    let sel_x = s0 as f32 * geometry.char_width;
    let sel_w = (e0 as f32 - s0 as f32).max(0.0) * geometry.char_width;

    let down_start = start_sig.clone();
    let down_end = end_sig.clone();
    let move_drag = drag.clone();
    let move_start = start_sig.clone();
    let move_end = end_sig.clone();
    let up_set_drag = set_drag.clone();
    let root_ref = NodeRef::new();
    let down_ref = root_ref.clone();
    let move_ref = root_ref.clone();

    let root = gpui::div()
        .id(("touch-sel", next_auto_id()))
        .relative()
        .w(px(width))
        .on_mouse_down(
            MouseButton::Left,
            move |ev: &MouseDownEvent, _w: &mut Window, cx: &mut App| {
                if let Some(handle) = grabbed_handle(
                    f32::from(ev.position.x - down_ref.bounds().origin.x),
                    down_start.get(),
                    down_end.get(),
                    geometry,
                ) {
                    set_drag.set(cx, Some(handle));
                }
            },
        )
        .on_mouse_move(move |ev: &MouseMoveEvent, _w: &mut Window, cx: &mut App| {
            if ev.pressed_button != Some(MouseButton::Left) {
                return;
            }
            let Some(which) = move_drag.get() else {
                return;
            };
            let local_x = f32::from(ev.position.x - move_ref.bounds().origin.x);
            let index = index_at(local_x, len, geometry.char_width);
            let (next_start, next_end) =
                dragged_range(which, index, move_start.get(), move_end.get());
            if which == 0 {
                set_start.set(cx, next_start);
            } else {
                set_end.set(cx, next_end);
            }
            on_change(next_start, next_end, cx);
        })
        .on_mouse_up(
            MouseButton::Left,
            move |_ev: &MouseUpEvent, _w: &mut Window, cx: &mut App| {
                up_set_drag.set(cx, None);
            },
        );
    let root = root_style.apply(root);

    let track = track_style.apply(gpui::div().absolute().left(px(0.)).w(px(track_w)));
    let band = band_style.apply(gpui::div().absolute().left(px(sel_x)).w(px(sel_w)));

    let caret = |index: usize| {
        let x = index as f32 * geometry.char_width;
        let stem = stem().apply(gpui::div().absolute());
        let knob = knob().apply(gpui::div().absolute());
        // Visual only; pointer logic lives on the root.
        gpui::div()
            .absolute()
            .left(px(x - geometry.hit_extent / 2.0))
            .top(px(0.))
            .w(px(geometry.hit_extent))
            .h(px(geometry.caret_height))
            .child(stem)
            .child(knob)
    };

    let root = root
        .child(track)
        .child(band)
        .child(caret(s0))
        .child(caret(e0));
    vgui::view! {
        <div ref={root_ref}>{root}</div>
    }
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{dragged_range, index_at, TouchSelection};

    #[test]
    fn new_selection_covers_the_whole_track() {
        let selection = TouchSelection::new(20);
        assert_eq!((selection.start, selection.end), (0, 20));
    }

    #[test]
    fn range_clamps_to_the_character_count() {
        let selection = TouchSelection::new(10).range(4, 99);
        assert_eq!((selection.start, selection.end), (4, 10));

        let selection = TouchSelection::new(10).range(99, 100);
        assert_eq!((selection.start, selection.end), (10, 10));
    }

    #[test]
    fn dragged_handles_cannot_cross_each_other() {
        assert_eq!(dragged_range(0, 12, 2, 8), (8, 8));
        assert_eq!(dragged_range(0, 5, 2, 8), (5, 8));
        assert_eq!(dragged_range(1, 3, 2, 8), (2, 3));
        assert_eq!(dragged_range(1, 6, 2, 8), (2, 6));
    }

    #[test]
    fn pointer_indices_round_and_clamp_to_the_track() {
        assert_eq!(index_at(-20.0, 10, 9.0), 0);
        assert_eq!(index_at(44.0, 10, 9.0), 5);
        assert_eq!(index_at(200.0, 10, 9.0), 10);
    }
}
