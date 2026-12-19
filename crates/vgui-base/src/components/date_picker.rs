//! Positioned controlled date and date-range pickers.

use std::rc::Rc;

use super::calendar::{
    calendar, compare_dates, format_date, format_range, range_calendar, CalendarConstraints,
    CalendarProps, CalendarSelect, CalendarStyles, Date, DateRange, RangeCalendarProps,
};
use gpui::{
    px, AnyElement, App, ClickEvent, Focusable, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, ParentElement, Point, Role, StatefulInteractiveElement, Styled,
    Window,
};
use vgui::{
    create_signal, floating_at_with_options, next_auto_id, set_timeout, show, Css, FloatingOptions,
    NodeRef, Placement, ReadSignal, WriteSignal,
};

/// Date selection callback receiving `(year, month, day)`.
pub type DatePickerChange = Rc<dyn Fn(i32, u32, u32, &mut App)>;
/// Callback used by a clearable picker.
pub type DatePickerClear = Rc<dyn Fn(&mut App)>;
/// Range selection callback.
pub type DateRangeChange = Rc<dyn Fn(DateRange, &mut App)>;
/// First range endpoint callback.
pub type DateRangeStart = Rc<dyn Fn(Date, &mut App)>;
/// Formats a controlled date for the trigger.
pub type DateFormatter = Rc<dyn Fn(Date) -> String>;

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

/// Behavior and positioning options shared by date and range pickers.
#[derive(Clone)]
pub struct DatePickerOptions {
    pub placeholder: String,
    pub disabled: bool,
    pub clearable: bool,
    pub on_clear: Option<DatePickerClear>,
    pub constraints: CalendarConstraints,
    pub initial_month: Option<(i32, u32)>,
    pub first_day_of_week: u32,
    pub placement: Placement,
    pub floating: FloatingOptions,
    pub format: Option<DateFormatter>,
}

impl Default for DatePickerOptions {
    fn default() -> Self {
        Self {
            placeholder: "Pick a date".into(),
            disabled: false,
            clearable: false,
            on_clear: None,
            constraints: CalendarConstraints::default(),
            initial_month: None,
            first_day_of_week: 0,
            placement: Placement::BottomStart,
            floating: FloatingOptions::default(),
            format: None,
        }
    }
}

impl DatePickerOptions {
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }

    pub fn on_clear(mut self, on_clear: DatePickerClear) -> Self {
        self.on_clear = Some(on_clear);
        self
    }

    pub fn min(mut self, date: Date) -> Self {
        self.constraints.min = Some(date);
        self
    }

    pub fn max(mut self, date: Date) -> Self {
        self.constraints.max = Some(date);
        self
    }

    pub fn is_date_disabled(mut self, predicate: impl Fn(Date) -> bool + 'static) -> Self {
        self.constraints.is_date_disabled = Some(Rc::new(predicate));
        self
    }

    pub fn initial_month(mut self, year: i32, month: u32) -> Self {
        self.initial_month = Some((year, month));
        self
    }

    pub fn first_day_of_week(mut self, weekday: u32) -> Self {
        self.first_day_of_week = weekday.min(6);
        self
    }

    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    pub fn format(mut self, formatter: impl Fn(Date) -> String + 'static) -> Self {
        self.format = Some(Rc::new(formatter));
        self
    }
}

/// Props for [`date_picker`] and [`date_picker_with_options`].
pub struct DatePickerProps {
    pub value: Option<Date>,
    pub on_change: DatePickerChange,
    pub placeholder: String,
    pub styles: DatePickerStyles,
    pub calendar_styles: CalendarStyles,
    pub options: DatePickerOptions,
}

impl DatePickerProps {
    pub fn new(
        value: Option<Date>,
        on_change: DatePickerChange,
        styles: DatePickerStyles,
        calendar_styles: CalendarStyles,
    ) -> Self {
        Self {
            value,
            on_change,
            placeholder: "Pick a date".into(),
            styles,
            calendar_styles,
            options: DatePickerOptions::default(),
        }
    }
}

#[derive(Clone)]
struct PickerShell {
    open: ReadSignal<bool>,
    set_open: WriteSignal<bool>,
    trigger_ref: NodeRef,
    panel_ref: NodeRef,
}

impl PickerShell {
    fn new(open: ReadSignal<bool>, set_open: WriteSignal<bool>) -> Self {
        Self {
            open,
            set_open,
            trigger_ref: NodeRef::new(),
            panel_ref: NodeRef::new(),
        }
    }

    fn open(&self, window: &mut Window, cx: &mut App) {
        self.set_open.set(cx, true);
        if self.panel_ref.is_bound() {
            self.panel_ref.focus(window, cx);
        }
    }

    fn close(&self, restore_focus: bool, window: &mut Window, cx: &mut App) {
        if !self.open.get() {
            return;
        }
        self.set_open.set(cx, false);
        if restore_focus && self.trigger_ref.is_bound() {
            self.trigger_ref.focus(window, cx);
        }
    }

    fn toggle(&self, window: &mut Window, cx: &mut App) {
        if self.open.get() {
            self.close(true, window, cx);
        } else {
            self.open(window, cx);
        }
    }

    fn outside(&self, event: &MouseDownEvent, window: &mut Window, cx: &mut App) {
        if self.trigger_ref.is_bound() && self.trigger_ref.bounds().contains(&event.position) {
            return;
        }
        self.close(true, window, cx);
        cx.stop_propagation();
    }

    fn escape(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        if event.keystroke.key == "escape" && self.open.get() {
            self.close(true, window, cx);
            cx.stop_propagation();
        }
    }
}

fn trigger_element(
    shell: &PickerShell,
    label: String,
    disabled: bool,
    clearable: bool,
    on_clear: Option<DatePickerClear>,
    styles: &DatePickerStyles,
) -> AnyElement {
    let trigger_ref = shell.trigger_ref.clone();
    let mut trigger = gpui::div()
        .id(("date-picker-trigger", next_auto_id()))
        .role(Role::Button)
        .aria_expanded(shell.open.get())
        .aria_label(label.clone())
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .on_mouse_down(MouseButton::Left, {
            let shell = PickerShell::new(shell.open.clone(), shell.set_open.clone());
            move |_: &MouseDownEvent, window: &mut Window, cx: &mut App| {
                if !disabled {
                    shell.toggle(window, cx);
                }
                cx.stop_propagation();
            }
        })
        .on_key_down({
            let shell = PickerShell::new(shell.open.clone(), shell.set_open.clone());
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if disabled {
                    return;
                }
                shell.escape(event, window, cx);
                if event.keystroke.key == "enter" || event.keystroke.key == " " {
                    shell.toggle(window, cx);
                    cx.stop_propagation();
                }
            }
        })
        .child(gpui::div().child(label));

    if clearable {
        if let Some(on_clear) = on_clear {
            trigger = trigger.child(
                gpui::div()
                    .id(("date-picker-clear", next_auto_id()))
                    .role(Role::Button)
                    .aria_label("Clear date")
                    .on_mouse_down(MouseButton::Left, move |_, _window, cx| {
                        on_clear(cx);
                        cx.stop_propagation();
                    })
                    .child("×"),
            );
        }
    } else {
        trigger = trigger.child(styles.glyph.clone().apply(gpui::div().child("\u{1F4C5}")));
    }

    if vgui::__bind_ref(&trigger_ref) {
        trigger = trigger
            .track_focus(&trigger_ref.focus_handle())
            .focusable()
            .tab_stop(!disabled);
    }
    if disabled {
        trigger = trigger.opacity(0.5);
    }
    styles.trigger.clone().apply(trigger).into_any_element()
}

fn floating_panel(
    shell: &PickerShell,
    options: &DatePickerOptions,
    panel_style: Css,
    content: AnyElement,
) -> AnyElement {
    let panel_ref = shell.panel_ref.clone();
    let mut panel = gpui::div()
        .id(("date-picker-panel", next_auto_id()))
        .on_mouse_down_out({
            let shell = PickerShell::new(shell.open.clone(), shell.set_open.clone());
            move |event: &MouseDownEvent, window: &mut Window, cx: &mut App| {
                shell.outside(event, window, cx);
            }
        })
        .on_key_down({
            let shell = PickerShell::new(shell.open.clone(), shell.set_open.clone());
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                shell.escape(event, window, cx);
            }
        })
        .child(content);
    if vgui::__bind_ref(&panel_ref) {
        panel = panel.track_focus(&panel_ref.focus_handle()).focusable();
    }
    let mut floating_options = options.floating;
    floating_options.placement = options.placement;
    floating_at_with_options(&shell.trigger_ref, panel, floating_options)
        .unwrap_or_else(|| gpui::Empty.into_any_element())
}
/// Render a controlled date picker with placement, limits, formatting, clear
/// and disabled behavior supplied through [`DatePickerOptions`].
pub fn date_picker(props: DatePickerProps) -> AnyElement {
    let DatePickerProps {
        value,
        on_change,
        placeholder,
        styles,
        calendar_styles,
        options,
    } = props;
    let (open, set_open) = create_signal(false);
    let shell = PickerShell::new(open.clone(), set_open.clone());
    let label = value
        .map(|date| {
            options
                .format
                .as_ref()
                .map(|format| format(date))
                .unwrap_or_else(|| format_date(date.0, date.1, date.2))
        })
        .unwrap_or_else(|| placeholder.clone());
    let trigger = trigger_element(
        &shell,
        label,
        options.disabled,
        options.clearable && value.is_some(),
        options.on_clear.clone(),
        &styles,
    );

    let on_day: CalendarSelect = Rc::new(move |year, month, day, cx| {
        on_change(year, month, day, cx);
    });
    let calendar = calendar(CalendarProps {
        selected: value,
        on_select: on_day,
        styles: calendar_styles,
        constraints: options.constraints.clone(),
        initial_month: options.initial_month,
        first_day_of_week: options.first_day_of_week,
    });
    let calendar = gpui::div()
        .id(("date-calendar", next_auto_id()))
        .on_click({
            let shell = shell.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                if shell.open.get() {
                    shell.close(true, window, cx);
                }
            }
        })
        .child(calendar)
        .into_any_element();
    let popup = floating_panel(&shell, &options, styles.panel, calendar);

    gpui::div()
        .relative()
        .child(trigger)
        .child(show(open.get() && !options.disabled, popup, gpui::Empty))
        .into_any_element()
}

/// Render a date picker with extended behavior and positioning options.
pub fn date_picker_with_options(props: DatePickerProps) -> AnyElement {
    date_picker(props)
}

/// Props for [`range_date_picker`].
pub struct RangeDatePickerProps {
    pub value: Option<DateRange>,
    pub on_change: DateRangeChange,
    pub on_start: Option<DateRangeStart>,
    pub styles: DatePickerStyles,
    pub calendar_styles: CalendarStyles,
    pub options: DatePickerOptions,
}

impl RangeDatePickerProps {
    pub fn new(
        value: Option<DateRange>,
        on_change: DateRangeChange,
        styles: DatePickerStyles,
        calendar_styles: CalendarStyles,
    ) -> Self {
        Self {
            value,
            on_change,
            on_start: None,
            styles,
            calendar_styles,
            options: DatePickerOptions::default(),
        }
    }
}

/// Render a range picker. The first click starts a new range and clears the
/// previous end; the second commits normalized endpoints.
pub fn range_date_picker(props: RangeDatePickerProps) -> AnyElement {
    let RangeDatePickerProps {
        value,
        on_change,
        on_start,
        styles,
        calendar_styles,
        options,
    } = props;
    let (open, set_open) = create_signal(false);
    let (draft_start, set_draft_start) = create_signal::<Option<Date>>(None);
    let (range_committed, set_range_committed) = create_signal(false);
    let shell = PickerShell::new(open.clone(), set_open.clone());
    let label = value.map(format_range).unwrap_or_else(|| {
        if let Some(start) = draft_start.get() {
            format!("{} → …", format_date(start.0, start.1, start.2))
        } else {
            options.placeholder.clone()
        }
    });
    let trigger = trigger_element(
        &shell,
        label,
        options.disabled,
        options.clearable && value.is_some(),
        options.on_clear.clone(),
        &styles,
    );

    let calendar = range_calendar(RangeCalendarProps {
        value,
        range_start: draft_start.get(),
        on_change: Rc::new({
            let set_draft_start = set_draft_start.clone();
            let set_range_committed = set_range_committed.clone();
            move |range, cx| {
                set_draft_start.set(cx, None);
                set_range_committed.set(cx, true);
                on_change(range, cx);
            }
        }),
        on_start: Some(Rc::new({
            let set_draft_start = set_draft_start.clone();
            let set_range_committed = set_range_committed.clone();
            let on_start = on_start.clone();
            move |date, cx| {
                set_draft_start.set(cx, Some(date));
                set_range_committed.set(cx, false);
                if let Some(on_start) = &on_start {
                    on_start(date, cx);
                }
            }
        })),
        styles: calendar_styles,
        constraints: options.constraints.clone(),
        initial_month: options
            .initial_month
            .or_else(|| value.map(|range| (range.start.0, range.start.1))),
        first_day_of_week: options.first_day_of_week,
    });
    let calendar = gpui::div()
        .id(("range-calendar", next_auto_id()))
        .on_click({
            let shell = shell.clone();
            let range_committed = range_committed.clone();
            let set_range_committed = set_range_committed.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                if range_committed.get() {
                    set_range_committed.set(cx, false);
                    shell.close(true, window, cx);
                }
            }
        })
        .child(calendar)
        .into_any_element();
    let popup = floating_panel(&shell, &options, styles.panel, calendar);

    gpui::div()
        .relative()
        .child(trigger)
        .child(show(open.get() && !options.disabled, popup, gpui::Empty))
        .into_any_element()
}

/// Compare two dates for host validation and formatting integrations.
pub fn dates_in_order(start: Date, end: Date) -> bool {
    compare_dates(start, end) != std::cmp::Ordering::Greater
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_builder_friendly() {
        let options = DatePickerOptions::default()
            .placeholder("Choose")
            .disabled(true)
            .min((2026, 1, 1))
            .max((2026, 12, 31))
            .first_day_of_week(1)
            .placement(Placement::BottomEnd);
        assert_eq!(options.placeholder, "Choose");
        assert!(options.disabled);
        assert_eq!(options.first_day_of_week, 1);
        assert_eq!(options.placement, Placement::BottomEnd);
        assert!(dates_in_order((2026, 1, 1), (2026, 12, 31)));
    }
}
