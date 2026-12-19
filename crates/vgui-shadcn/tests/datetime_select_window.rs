//! Native interaction coverage for range-calendar endpoint selection and
//! segmented time-field keyboard editing.

#![cfg(not(target_family = "wasm"))]

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    point, px, App, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent,
    ParentElement, TestAppContext, VisualTestContext,
};
use vgui::{create_signal, css};
use vgui_base::components::calendar::{
    leading_days, CalendarStyles, DateRange, RangeCalendarProps,
};
use vgui_base::components::date_picker::{DatePickerStyles, RangeDatePickerProps};
use vgui_base::components::time_field::{TimeFieldProps, TimeFieldStyles, TimeValue};
const YEAR: i32 = 2026;
const MONTH: u32 = 1;
const DAY_WIDTH: f32 = 32.0;
const HEADER_HEIGHT: f32 = 24.0;
const WEEKDAY_HEIGHT: f32 = 20.0;

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn click(cx: &mut VisualTestContext, x: f32, y: f32) {
    cx.simulate_event(MouseDownEvent {
        position: point(px(x), px(y)),
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 1,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        position: point(px(x), px(y)),
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 1,
    });
}

fn calendar_styles() -> CalendarStyles {
    CalendarStyles {
        root: css! {
            display: flex;
            flex-direction: column;
            width: 224px;
        },
        header: css! {
            display: flex;
            flex-direction: row;
            height: 24px;
        },
        weekday_row: css! {
            display: flex;
            flex-direction: row;
            height: 20px;
        },
        title: Rc::new(|| css! { width: 176px; height: 24px; }),
        nav: Rc::new(|| css! { width: 24px; height: 24px; }),
        weekday: Rc::new(|| css! { width: 32px; height: 20px; }),
        day: Rc::new(|_| css! { width: 32px; height: 32px; }),
        day_state: None,
    }
}

fn picker_styles() -> DatePickerStyles {
    DatePickerStyles {
        trigger: css! {
            display: flex;
            flex-direction: row;
            width: 168px;
            height: 36px;
        },
        panel: css! {},
        glyph: css! {},
    }
}

fn day_position(day: u32, calendar_y: f32) -> (f32, f32) {
    let index = leading_days(YEAR, MONTH, 0) + day - 1;
    let column = index % 7;
    let week = index / 7;
    (
        column as f32 * DAY_WIDTH + DAY_WIDTH / 2.0,
        calendar_y + HEADER_HEIGHT + WEEKDAY_HEIGHT + week as f32 * DAY_WIDTH + DAY_WIDTH / 2.0,
    )
}

fn click_day(cx: &mut VisualTestContext, day: u32, calendar_y: f32) {
    let (x, y) = day_position(day, calendar_y);
    click(cx, x, y);
    draw(cx);
}

fn time_styles() -> TimeFieldStyles {
    TimeFieldStyles {
        root: css! { display: flex; flex-direction: row; },
        seconds: css! { display: flex; flex-direction: row; },
        separator: Rc::new(|| css! {}),
        segment: Rc::new(|| css! { width: 32px; height: 32px; }),
    }
}

type Times = Rc<RefCell<Vec<(u32, u32, u32)>>>;

fn recorded_times() -> (Times, Rc<dyn Fn(u32, u32, u32, &mut App)>) {
    let values = Rc::new(RefCell::new(Vec::new()));
    let callback = {
        let values = values.clone();
        Rc::new(move |hour, minute, second, _cx: &mut App| {
            values.borrow_mut().push((hour, minute, second));
        }) as Rc<dyn Fn(u32, u32, u32, &mut App)>
    };
    (values, callback)
}

#[test]
fn range_calendar_rejects_disabled_endpoints_and_swaps_reversed_range() {
    let starts = Rc::new(RefCell::new(Vec::new()));
    let ranges = Rc::new(RefCell::new(Vec::<DateRange>::new()));
    let mut app = TestAppContext::single();

    let (_view, mut cx) = app.add_window_view({
        let starts = starts.clone();
        let ranges = ranges.clone();
        move |window, cx| {
            vgui::VguiRoot::new(cx, window.window_handle(), {
                let starts = starts.clone();
                let ranges = ranges.clone();
                move || {
                    let (range_start, set_range_start) = create_signal(None);
                    let calendar =
                        vgui_base::components::calendar::range_calendar(RangeCalendarProps {
                            value: None,
                            range_start: range_start.get(),
                            on_change: Rc::new({
                                let ranges = ranges.clone();
                                let set_range_start = set_range_start.clone();
                                move |range, cx| {
                                    ranges.borrow_mut().push(range);
                                    set_range_start.set(cx, None);
                                }
                            }),
                            on_start: Some(Rc::new({
                                let starts = starts.clone();
                                move |date, cx| {
                                    starts.borrow_mut().push(date);
                                    set_range_start.set(cx, Some(date));
                                }
                            })),
                            styles: calendar_styles(),
                            constraints: vgui_base::components::calendar::CalendarConstraints::new(
                            )
                            .disabled(|date| date == (YEAR, MONTH, 10)),
                            initial_month: Some((YEAR, MONTH)),
                            first_day_of_week: 0,
                        });
                    gpui::div().child(calendar).into_any_element()
                }
            })
        }
    });
    draw(&mut cx);

    click_day(&mut cx, 10, 0.0);
    assert!(
        starts.borrow().is_empty(),
        "disabled first endpoint is ignored"
    );

    click_day(&mut cx, 20, 0.0);
    assert_eq!(*starts.borrow(), vec![(YEAR, MONTH, 20)]);

    click_day(&mut cx, 10, 0.0);
    assert!(
        ranges.borrow().is_empty(),
        "disabled date cannot complete the range"
    );

    click_day(&mut cx, 3, 0.0);
    assert_eq!(
        *ranges.borrow(),
        vec![DateRange {
            start: (YEAR, MONTH, 3),
            end: (YEAR, MONTH, 20),
        }],
        "clicking an earlier second endpoint normalizes the range"
    );
}

#[test]
fn range_date_picker_keeps_draft_open_after_disabled_day_and_commits_swapped_range() {
    let ranges = Rc::new(RefCell::new(Vec::<DateRange>::new()));
    let starts = Rc::new(RefCell::new(Vec::new()));
    let mut app = TestAppContext::single();

    let (_view, mut cx) = app.add_window_view({
        let ranges = ranges.clone();
        let starts = starts.clone();
        move |window, cx| {
            vgui::VguiRoot::new(cx, window.window_handle(), {
                let ranges = ranges.clone();
                let starts = starts.clone();
                move || {
                    let mut props = RangeDatePickerProps::new(
                        None,
                        Rc::new({
                            let ranges = ranges.clone();
                            move |range, _cx| ranges.borrow_mut().push(range)
                        }),
                        picker_styles(),
                        calendar_styles(),
                    );
                    let on_started = starts.clone();
                    props.on_start = Some(Rc::new(move |date, _cx| {
                        on_started.borrow_mut().push(date);
                    }));
                    props.options.initial_month = Some((YEAR, MONTH));
                    props.options.constraints.is_date_disabled =
                        Some(Rc::new(|date| date == (YEAR, MONTH, 10)));
                    gpui::div().child(vgui_base::components::date_picker::range_date_picker(props))
                }
            })
        }
    });
    draw(&mut cx);

    click(&mut cx, 20.0, 18.0);
    draw(&mut cx);
    const PICKER_CALENDAR_Y: f32 = 8.0;
    click_day(&mut cx, 10, PICKER_CALENDAR_Y);
    assert!(starts.borrow().is_empty());
    click_day(&mut cx, 20, PICKER_CALENDAR_Y);
    assert_eq!(*starts.borrow(), vec![(YEAR, MONTH, 20)]);

    click_day(&mut cx, 10, PICKER_CALENDAR_Y);
    assert!(ranges.borrow().is_empty());

    click_day(&mut cx, 3, PICKER_CALENDAR_Y);
    assert_eq!(
        *ranges.borrow(),
        vec![DateRange {
            start: (YEAR, MONTH, 3),
            end: (YEAR, MONTH, 20),
        }]
    );
}

#[test]
fn time_field_auto_advances_and_empty_backspace_returns_to_hour() {
    let (values, on_change) = recorded_times();
    let mut app = TestAppContext::single();

    let (_view, mut cx) = app.add_window_view(move |window, cx| {
        vgui::VguiRoot::new(cx, window.window_handle(), {
            let on_change = on_change.clone();
            move || {
                gpui::div().child(vgui_base::components::time_field::time_field(
                    TimeFieldProps::new(false, on_change.clone(), time_styles()),
                ))
            }
        })
    });
    draw(&mut cx);
    click(&mut cx, 16.0, 16.0);

    cx.simulate_keystrokes("0 1");
    cx.simulate_keystrokes("3");
    cx.simulate_keystrokes("backspace");
    cx.simulate_keystrokes("backspace");
    cx.simulate_keystrokes("arrowup");
    cx.simulate_keystrokes("right");
    cx.simulate_keystrokes("4 5");
    draw(&mut cx);

    assert_eq!(
        values.borrow().last().copied(),
        Some((2, 45, 0)),
        "second backspace on an empty minute segment must focus hour"
    );
}

#[test]
fn time_field_arrows_emit_clamped_hour_changes() {
    let (values, on_change) = recorded_times();
    let mut app = TestAppContext::single();

    let (_view, mut cx) = app.add_window_view(move |window, cx| {
        vgui::VguiRoot::new(cx, window.window_handle(), {
            let on_change = on_change.clone();
            move || {
                let mut props = TimeFieldProps::new(false, on_change.clone(), time_styles());
                props.value = Some(TimeValue::new(9, 30, 0));
                gpui::div().child(vgui_base::components::time_field::time_field(props))
            }
        })
    });
    draw(&mut cx);
    click(&mut cx, 16.0, 16.0);

    cx.simulate_keystrokes("arrowup");
    cx.simulate_keystrokes("arrowdown");
    draw(&mut cx);

    assert_eq!(
        &*values.borrow(),
        &[(10, 30, 0), (9, 30, 0)],
        "arrow keys edit the focused hour and preserve minutes"
    );
}

#[test]
fn time_field_twelve_hour_auto_advances_to_period_and_arrows_change_ampm() {
    let (values, on_change) = recorded_times();
    let mut app = TestAppContext::single();

    let (_view, mut cx) = app.add_window_view(move |window, cx| {
        vgui::VguiRoot::new(cx, window.window_handle(), {
            let on_change = on_change.clone();
            move || {
                let mut props = TimeFieldProps::new(false, on_change.clone(), time_styles());
                props.value = Some(TimeValue::new(11, 30, 0));
                props.use_12_hour = true;
                gpui::div().child(vgui_base::components::time_field::time_field(props))
            }
        })
    });
    draw(&mut cx);
    click(&mut cx, 16.0, 16.0);

    cx.simulate_keystrokes("arrowup");
    cx.simulate_keystrokes("right");
    cx.simulate_keystrokes("backspace backspace");
    cx.simulate_keystrokes("0 0");
    cx.simulate_keystrokes("p");
    cx.simulate_keystrokes("arrowdown");
    cx.simulate_keystrokes("arrowup");
    draw(&mut cx);

    assert_eq!(values.borrow().first().copied(), Some((0, 30, 0)));
    assert_eq!(values.borrow().last().copied(), Some((12, 0, 0)));
    assert!(
        values.borrow().contains(&(0, 0, 0)),
        "ArrowDown on PM switches to midnight"
    );
    assert!(
        values.borrow().contains(&(12, 0, 0)),
        "P and ArrowUp select noon"
    );
}
