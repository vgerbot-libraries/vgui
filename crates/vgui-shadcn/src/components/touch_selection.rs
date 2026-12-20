//! Mobile text-selection handles.
//!
//! [`TouchSelection`] renders two caret handles over a notional character
//! track (e.g. a text line). Dragging either handle updates the selected
//! `[start, end]` index range, clamped and kept ordered; the range is reported
//! through `on_change`. This models the platform touch-selection affordance
//! (two carets with knobs) without a platform text input.
//!
//! Pointer handling mirrors the range input / resizable split: the whole
//! track is one interactive surface; a press grabs the nearer caret and
//! subsequent moves resize the selection even when the cursor leaves it.

use std::rc::Rc;

use vgui::css;
use vgui_base::components::touch_selection::{
    touch_selection as base_touch_selection, TouchSelectionChangeHandler, TouchSelectionGeometry,
    TouchSelectionProps, TouchSelectionStyles,
};

pub use vgui_base::components::touch_selection::TouchSelection;

/// Render the selection handles. `on_change(start, end, cx)` fires as either
/// handle is dragged.
pub fn touch_selection(
    config: TouchSelection,
    on_change: TouchSelectionChangeHandler,
) -> gpui::AnyElement {
    base_touch_selection(TouchSelectionProps {
        config,
        geometry: TouchSelectionGeometry {
            char_width: 9.0,
            hit_extent: 18.0,
            caret_height: 32.0,
        },
        on_change,
        styles: TouchSelectionStyles {
            root: css! { height: 40px; },
            track: css! {
                top: 20px;
                height: 3px;
                background: var(--border);
                border-radius: 2px;
            },
            band: css! {
                top: 17px;
                height: 9px;
                background: var(--primary);
                opacity: 0.35;
                border-radius: 3px;
            },
            stem: Rc::new(|| {
                css! {
                    left: 8px;
                    top: 8px;
                    width: 2px;
                    height: 14px;
                    background: var(--primary);
                }
            }),
            knob: Rc::new(|| {
                css! {
                    left: 5px;
                    top: 20px;
                    width: 8px;
                    height: 8px;
                    background: var(--primary);
                    border-radius: 999px;
                }
            }),
        },
    })
}
