//! Calendar date-picker popover with shadcn trigger and panel styling.
//!
//! Open state, outside dismissal and selection-then-close behavior live in
//! `vgui-base`. The calendar is still constructed on every render and only
//! its deferred panel mount is gated, preserving reactive hook-slot order.

use std::rc::Rc;

use gpui::{AnyElement, App};
use vgui::prelude::*;
use vgui_base::components::date_picker::{
    date_picker as base_date_picker, DatePickerProps, DatePickerStyles,
};

use super::calendar::calendar_styles;

/// Controlled date picker.
///
/// - `value` — selected `(year, month, day)`, if any (shows a placeholder).
/// - `on_change(year, month, day, cx)` — fired when a day is chosen.
pub fn date_picker(
    value: Option<(i32, u32, u32)>,
    on_change: Rc<dyn Fn(i32, u32, u32, &mut App)>,
) -> AnyElement {
    let styles = DatePickerStyles {
        trigger: css! {
            display: flex;
            flex-direction: row;
            align-items: center;
            justify-content: space-between;
            width: 168px;
            height: 36px;
            padding-left: 12px;
            padding-right: 12px;
            font-size: 13px;
            cursor: pointer;
            background: var(--background);
            color: var(--foreground);
            border-width: 1px;
            border-style: solid;
            border-color: var(--input);
            border-radius: var(--radius);
        },
        panel: css! {
            position: absolute;
            top: 40px;
            left: 0px;
            cursor: pointer;
        },
        glyph: css! {
            font-size: 13px;
            color: var(--muted-foreground);
        },
    };

    base_date_picker(DatePickerProps {
        value,
        on_change,
        placeholder: "Pick a date".to_string(),
        styles,
        calendar_styles: calendar_styles(),
        options: Default::default(),
    })
}
