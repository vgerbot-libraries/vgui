//! Month calendar grid for date selection.
//!
//! The behavior, date math and grid construction live in `vgui-base`; this
//! module supplies the shadcn colors, typography, dimensions and spacing.

use std::rc::Rc;

use gpui::AnyElement;

type OnSelect = Rc<dyn Fn(i32, u32, u32, &mut gpui::App)>;
use vgui::prelude::*;
use vgui_base::components::calendar::{calendar as base_calendar, CalendarProps, CalendarStyles};

/// Build the shadcn calendar presentation slots.
pub(crate) fn calendar_styles() -> CalendarStyles {
    CalendarStyles {
        root: css! {
            display: flex;
            flex-direction: column;
            background: var(--popover);
            color: var(--popover-foreground);
            border-width: 1px;
            border-style: solid;
            border-color: var(--border);
            border-radius: var(--radius);
            padding: 12px;
        },
        header: css! {
            display: flex;
            flex-direction: row;
            align-items: center;
            justify-content: space-between;
            margin-bottom: 8px;
        },
        weekday_row: css! {
            display: flex;
            flex-direction: row;
            margin-bottom: 4px;
        },
        title: Rc::new(|| {
            css! {
                font-size: 13px;
                font-weight: 600;
                color: var(--foreground);
            }
        }),
        nav: Rc::new(|| {
            css! {
                width: 24px;
                height: 24px;
                display: flex;
                align-items: center;
                justify-content: center;
                cursor: pointer;
                border-radius: 8px;
                color: var(--muted-foreground);
                font-size: 10px;
            }
        }),
        weekday: Rc::new(|| {
            css! {
                width: 32px;
                height: 20px;
                display: flex;
                align-items: center;
                justify-content: center;
                font-size: 10px;
                color: var(--muted-foreground);
            }
        }),
        day: Rc::new(|selected| {
            if selected {
                css! {
                    width: 32px;
                    height: 32px;
                    display: flex;
                    align-items: center;
                    justify-content: center;
                    border-radius: 8px;
                    cursor: pointer;
                    font-size: 12px;
                    background: var(--primary);
                    color: var(--primary-foreground);
                }
            } else {
                css! {
                    width: 32px;
                    height: 32px;
                    display: flex;
                    align-items: center;
                    justify-content: center;
                    border-radius: 8px;
                    cursor: pointer;
                    font-size: 12px;
                    background: var(--background);
                    color: var(--foreground);
                }
            }
        }),
        day_state: None,
    }
}

/// Render one month calendar.
///
/// - `selected` — currently selected `(year, month, day)`, if any.
/// - `on_select(year, month, day, cx)` — fired when a day cell is clicked.
pub fn calendar(selected: Option<(i32, u32, u32)>, on_select: OnSelect) -> AnyElement {
    base_calendar(CalendarProps {
        selected,
        on_select,
        styles: calendar_styles(),
        constraints: Default::default(),
        initial_month: None,
        first_day_of_week: 0,
    })
}
