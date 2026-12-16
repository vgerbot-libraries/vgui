//! Headless date-picker popover state.
//!
//! The picker owns open/close state, trigger toggling, outside dismissal and
//! selection-then-close behavior. The calendar is constructed on every render
//! and only its deferred panel mount is gated, keeping reactive hook-slot
//! order stable across opens and closes.

use std::rc::Rc;

use gpui::{
    deferred, AnyElement, App, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Role, StatefulInteractiveElement, Styled, Window,
};
use vgui::{create_signal, next_auto_id, show, Css};

pub use super::calendar::format_date;
use super::calendar::{calendar, CalendarProps, CalendarSelect, CalendarStyles};

/// Date selection callback receiving `(year, month, day)`.
pub type DatePickerChange = Rc<dyn Fn(i32, u32, u32, &mut App)>;

fn empty_css() -> Css {
    Css::new(|_| {})
}

/// Visual slots for the date-picker trigger, glyph and floating panel.
pub struct DatePickerStyles {
    pub trigger: Css,
    pub panel: Css,
    pub glyph: Css,
}

impl Default for DatePickerStyles {
    fn default() -> Self {
        Self {
            trigger: empty_css(),
            panel: empty_css(),
            glyph: empty_css(),
        }
    }
}

/// Props for [`date_picker`].
pub struct DatePickerProps {
    /// Controlled selected date.
    pub value: Option<(i32, u32, u32)>,
    pub on_change: DatePickerChange,
    /// Label shown while no date is selected.
    pub placeholder: String,
    pub styles: DatePickerStyles,
    pub calendar_styles: CalendarStyles,
}

/// Render a controlled date picker.
pub fn date_picker(props: DatePickerProps) -> AnyElement {
    let DatePickerProps {
        value,
        on_change,
        placeholder,
        styles,
        calendar_styles,
    } = props;
    let DatePickerStyles {
        trigger: trigger_style,
        panel: panel_style,
        glyph: glyph_style,
    } = styles;

    let (open_read, open_write) = create_signal(false);
    let is_open = open_read.get();

    let label = value
        .map(|(year, month, day)| format_date(year, month, day))
        .unwrap_or(placeholder);

    let toggle_write = open_write.clone();
    let toggle_read = open_read.clone();
    let mut root = gpui::div()
        .id(("date-picker", next_auto_id()))
        .relative()
        .on_mouse_down(
            MouseButton::Left,
            move |_: &MouseDownEvent, _window: &mut Window, cx: &mut App| {
                toggle_write.set(cx, !toggle_read.get());
                cx.stop_propagation();
            },
        );

    let glyph = glyph_style.apply(gpui::div().child("\u{1F4C5}"));
    let trigger = gpui::div()
        .id(("date-picker-trigger", next_auto_id()))
        .role(Role::Button)
        .aria_expanded(is_open)
        .aria_label(label.clone())
        .child(gpui::div().child(label))
        .child(glyph);
    let trigger = trigger_style.apply(trigger);
    root = root.child(trigger);

    // Build the calendar unconditionally so its signal slots always exist.
    // Selecting a day forwards the value then closes the popover.
    let on_day: CalendarSelect = {
        let dismiss = open_write.clone();
        Rc::new(move |year, month, day, cx| {
            on_change(year, month, day, cx);
            dismiss.set(cx, false);
        })
    };
    let calendar = calendar(CalendarProps {
        selected: value,
        on_select: on_day,
        styles: calendar_styles,
    });

    let dismiss_out = open_write.clone();
    let panel = gpui::div()
        .id(("date-picker-panel", next_auto_id()))
        .on_mouse_down_out(
            move |_: &MouseDownEvent, _window: &mut Window, cx: &mut App| {
                dismiss_out.set(cx, false);
                cx.stop_propagation();
            },
        )
        .child(calendar);
    let panel = panel_style.apply(panel);

    // Mount the deferred panel only while open, but always construct it.
    root = root.child(show(is_open, deferred(panel), gpui::Empty));

    root.into_any_element()
}
