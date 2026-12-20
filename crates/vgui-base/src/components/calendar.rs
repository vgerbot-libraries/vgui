//! Headless month and range calendars.
//!
//! Date values use `(year, month, day)` tuples. Month navigation and hover
//! preview are local state; selection and disabled-date policy are controlled
//! by the caller. Colors, typography, dimensions and spacing arrive through
//! [`CalendarStyles`] and its per-part factories.

use std::rc::Rc;

use gpui::{
    div, AnyElement, App, ClickEvent, InteractiveElement, IntoElement, MouseMoveEvent,
    ParentElement, Role, StatefulInteractiveElement, Styled, Window,
};
use vgui::{create_signal, next_auto_id, Css};

/// A Gregorian date `(year, month, day)`.
pub type Date = (i32, u32, u32);
/// Selection callback receiving `(year, month, day)`.
pub type CalendarSelect = Rc<dyn Fn(i32, u32, u32, &mut App)>;
/// Factory for a recurring calendar-part style.
pub type CalendarStyle = Rc<dyn Fn() -> Css>;
/// Day-cell style factory for controlled selection.
pub type CalendarDayStyle = Rc<dyn Fn(bool) -> Css>;
/// Day-cell style factory with range and disabled state.
pub type CalendarStateStyle = Rc<dyn Fn(CalendarDayState) -> Css>;
/// Called when a complete date range is selected.
pub type RangeChangeHandler = Rc<dyn Fn(DateRange, &mut App)>;
/// Called when the first endpoint of a range is selected.
pub type RangeStartHandler = Rc<dyn Fn(Date, &mut App)>;
/// Called when the visible month changes.
pub type CalendarNavigationHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
/// Called when a calendar day is activated.
pub type CalendarDayHandler = Rc<dyn Fn(Date, &mut Window, &mut App)>;

/// Visual state supplied to a day-cell style factory.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CalendarDayState {
    pub selected: bool,
    pub range_endpoint: bool,
    pub in_range: bool,
    pub disabled: bool,
}

const WEEKDAYS: [&str; 7] = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];

fn empty_css() -> Css {
    Css::new(|_| {})
}

/// Presentation slots for [`calendar`] and [`range_calendar`].
pub struct CalendarStyles {
    pub root: Css,
    pub header: Css,
    pub weekday_row: Css,
    pub title: CalendarStyle,
    pub nav: CalendarStyle,
    pub weekday: CalendarStyle,
    pub day: CalendarDayStyle,
    /// Optional range-aware styling. When absent, `day` receives the selected
    /// or range-endpoint flag.
    pub day_state: Option<CalendarStateStyle>,
}

impl Default for CalendarStyles {
    fn default() -> Self {
        Self {
            root: empty_css(),
            header: empty_css(),
            weekday_row: empty_css(),
            title: Rc::new(empty_css),
            nav: Rc::new(empty_css),
            weekday: Rc::new(empty_css),
            day: Rc::new(|_| empty_css()),
            day_state: None,
        }
    }
}

/// Common date limits and selection policy.
#[derive(Clone, Default)]
pub struct CalendarConstraints {
    pub min: Option<Date>,
    pub max: Option<Date>,
    pub is_date_disabled: Option<Rc<dyn Fn(Date) -> bool>>,
}

impl CalendarConstraints {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn min(mut self, date: Date) -> Self {
        self.min = Some(date);
        self
    }

    pub fn max(mut self, date: Date) -> Self {
        self.max = Some(date);
        self
    }

    pub fn disabled(mut self, predicate: impl Fn(Date) -> bool + 'static) -> Self {
        self.is_date_disabled = Some(Rc::new(predicate));
        self
    }

    /// Whether `date` is outside the inclusive limits or explicitly disabled.
    pub fn is_disabled(&self, date: Date) -> bool {
        if self
            .min
            .is_some_and(|min| compare_dates(date, min) == std::cmp::Ordering::Less)
            || self
                .max
                .is_some_and(|max| compare_dates(date, max) == std::cmp::Ordering::Greater)
        {
            return true;
        }
        self.is_date_disabled
            .as_ref()
            .is_some_and(|disabled| disabled(date))
    }
}

/// Props for [`calendar`].
pub struct CalendarProps {
    /// Currently selected date, used for controlled highlighting.
    pub selected: Option<Date>,
    pub on_select: CalendarSelect,
    pub styles: CalendarStyles,
    pub constraints: CalendarConstraints,
    /// Month shown when no selected date determines the initial month.
    pub initial_month: Option<(i32, u32)>,
    /// First weekday column: 0 = Sunday, 1 = Monday, …, 6 = Saturday.
    pub first_day_of_week: u32,
}

impl CalendarProps {
    pub fn new(selected: Option<Date>, on_select: CalendarSelect, styles: CalendarStyles) -> Self {
        Self {
            selected,
            on_select,
            styles,
            constraints: CalendarConstraints::default(),
            initial_month: None,
            first_day_of_week: 0,
        }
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
}

/// Inclusive selected date range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateRange {
    pub start: Date,
    pub end: Date,
}

impl DateRange {
    pub fn new(start: Date, end: Date) -> Self {
        let (start, end) = if compare_dates(start, end) == std::cmp::Ordering::Greater {
            (end, start)
        } else {
            (start, end)
        };
        Self { start, end }
    }

    pub fn contains(&self, date: Date) -> bool {
        compare_dates(date, self.start) != std::cmp::Ordering::Less
            && compare_dates(date, self.end) != std::cmp::Ordering::Greater
    }
}

/// Props for [`range_calendar`].
pub struct RangeCalendarProps {
    /// Complete committed range. `None` while only a start is selected.
    pub value: Option<DateRange>,
    /// First endpoint of a range currently being selected.
    pub range_start: Option<Date>,
    /// Called with `(start, end)` after the second valid endpoint.
    pub on_change: RangeChangeHandler,
    /// Called after the first endpoint is chosen or a new selection starts.
    pub on_start: Option<RangeStartHandler>,
    pub styles: CalendarStyles,
    pub constraints: CalendarConstraints,
    pub initial_month: Option<(i32, u32)>,
    pub first_day_of_week: u32,
}

impl RangeCalendarProps {
    pub fn new(
        value: Option<DateRange>,
        on_change: RangeChangeHandler,
        styles: CalendarStyles,
    ) -> Self {
        Self {
            value,
            range_start: None,
            on_change,
            on_start: None,
            styles,
            constraints: CalendarConstraints::default(),
            initial_month: None,
            first_day_of_week: 0,
        }
    }
}

/// Whether `year` is a leap year in the proleptic Gregorian calendar.
pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// Number of days in `month`; invalid month numbers retain the 30-day fallback.
pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 30,
    }
}

/// English month name used by the title.
pub fn month_name(month: u32) -> &'static str {
    match month {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "",
    }
}

/// Day-of-week (0 = Sunday) of the first day of `month` (Zeller's congruence).
pub fn weekday_of_first(year: i32, month: u32) -> u32 {
    let (y, m): (i32, i32) = if month < 3 {
        (year - 1, month as i32 + 12)
    } else {
        (year, month as i32)
    };
    let k = y.rem_euclid(100);
    let j = y.div_euclid(100);
    let h = (1 + 13 * (m + 1) / 5 + k + k / 4 + j / 4 + 5 * j) % 7;
    ((h + 6) % 7) as u32
}

/// Shift a year/month pair by `delta` months, wrapping at year boundaries.
pub fn shift_month(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let index = year * 12 + month as i32 - 1 + delta;
    (index.div_euclid(12), index.rem_euclid(12) as u32 + 1)
}

/// Compare two dates chronologically.
pub fn compare_dates(a: Date, b: Date) -> std::cmp::Ordering {
    (a.0, a.1, a.2).cmp(&(b.0, b.1, b.2))
}

/// Format a date as `YYYY-MM-DD`.
pub fn format_date(year: i32, month: u32, day: u32) -> String {
    format!("{year:04}-{month:02}-{day:02}")
}

/// Format a range as `start → end`.
pub fn format_range(range: DateRange) -> String {
    format!(
        "{} → {}",
        format_date(range.start.0, range.start.1, range.start.2),
        format_date(range.end.0, range.end.1, range.end.2)
    )
}

/// Rotate Sunday-first weekday labels to begin at `first_day` (0..=6).
pub fn weekday_labels(first_day_of_week: u32) -> Vec<&'static str> {
    let first = first_day_of_week.min(6) as usize;
    (0..7)
        .map(|offset| WEEKDAYS[(first + offset) % 7])
        .collect()
}

/// Blank cells before day 1 for a month grid using `first_day_of_week`.
pub fn leading_days(year: i32, month: u32, first_day_of_week: u32) -> u32 {
    let first = first_day_of_week.min(6);
    (weekday_of_first(year, month) + 7 - first) % 7
}

/// Number of week rows occupied by a month.
pub fn week_count(year: i32, month: u32, first_day_of_week: u32) -> u32 {
    let leading = leading_days(year, month, first_day_of_week);
    (leading + days_in_month(year, month)).div_ceil(7)
}

fn nav_button(
    id: &'static str,
    glyph: &'static str,
    label: &'static str,
    style: Css,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let button = div()
        .id((id, next_auto_id()))
        .role(Role::Button)
        .aria_label(label)
        .on_click(on_click)
        .child(glyph);
    style.apply(button).into_any_element()
}

fn week_row() -> gpui::Stateful<gpui::Div> {
    div()
        .id(("cal-week", next_auto_id()))
        .role(Role::Row)
        .flex()
        .flex_row()
}

fn blank_cell(style: Css) -> AnyElement {
    let cell = div()
        .id(("cal-blank", next_auto_id()))
        .role(Role::GridCell)
        .invisible();
    style.apply(cell).into_any_element()
}

struct CalendarFrame {
    year: i32,
    month: u32,
    first_day_of_week: u32,
    constraints: CalendarConstraints,
    styles: CalendarStyles,
    on_prev: CalendarNavigationHandler,
    on_next: CalendarNavigationHandler,
}

fn render_calendar_frame(
    frame: CalendarFrame,
    state_for_date: impl Fn(Date) -> CalendarDayState,
    on_day: CalendarDayHandler,
    on_hover_day: Option<CalendarDayHandler>,
) -> AnyElement {
    let CalendarFrame {
        year,
        month,
        first_day_of_week,
        constraints,
        styles,
        on_prev,
        on_next,
    } = frame;
    let CalendarStyles {
        root: root_style,
        header: header_style,
        weekday_row: weekday_row_style,
        title: title_style,
        nav: nav_style,
        weekday: weekday_style,
        day: day_style,
        day_state,
    } = styles;
    let blank_style = {
        let day_style = day_style.clone();
        let day_state = day_state.clone();
        Rc::new(move || {
            if let Some(style) = &day_state {
                style(CalendarDayState::default())
            } else {
                day_style(false)
            }
        })
    };

    let title = div()
        .id(("cal-title", next_auto_id()))
        .role(Role::Heading)
        .child(format!("{} {}", month_name(month), year));
    let title = title_style().apply(title);

    let header = div()
        .id(("cal-header", next_auto_id()))
        .role(Role::Group)
        .child(nav_button(
            "cal-prev",
            "\u{25C0}",
            "Previous month",
            nav_style(),
            move |event, window, cx| on_prev(event, window, cx),
        ))
        .child(title)
        .child(nav_button(
            "cal-next",
            "\u{25B6}",
            "Next month",
            nav_style(),
            move |event, window, cx| on_next(event, window, cx),
        ));
    let header = header_style.apply(header);

    let mut weekday_row = div()
        .id(("cal-weekdays", next_auto_id()))
        .role(Role::Row)
        .flex()
        .flex_row();
    for (index, weekday) in weekday_labels(first_day_of_week).into_iter().enumerate() {
        let cell = div()
            .id(("cal-weekday", index))
            .role(Role::ColumnHeader)
            .child(weekday);
        weekday_row = weekday_row.child(weekday_style().apply(cell));
    }
    let weekday_row = weekday_row_style.apply(weekday_row);

    let mut grid = div()
        .id(("cal-grid", next_auto_id()))
        .role(Role::Grid)
        .flex()
        .flex_col();
    let mut week = week_row();
    let mut column = 0u32;

    for _ in 0..leading_days(year, month, first_day_of_week) {
        week = week.child(blank_cell(blank_style()));
        column += 1;
    }

    for day in 1..=days_in_month(year, month) {
        let date = (year, month, day);
        let state = state_for_date(date);
        let disabled = state.disabled;
        let activate = on_day.clone();
        let hover = on_hover_day.clone();
        let date_key = (year as usize) * 372 + (month as usize) * 32 + day as usize;
        let mut cell = div()
            .id(("cal-day", date_key))
            .role(Role::GridCell)
            .aria_selected(state.selected || state.range_endpoint)
            .aria_label(format_date(year, month, day));
        if !disabled {
            cell = cell.cursor_pointer().on_click(
                move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                    activate(date, window, cx);
                },
            );
            if let Some(hover) = hover {
                cell = cell.on_mouse_move(
                    move |_: &MouseMoveEvent, window: &mut Window, cx: &mut App| {
                        hover(date, window, cx);
                    },
                );
            }
        }
        let cell = vgui::with_a11y_extensions(cell, vgui::A11yExtensions::new().disabled(disabled));
        let cell = if let Some(style) = &day_state {
            style(state)
        } else {
            day_style(state.selected || state.range_endpoint)
        }
        .apply(cell.child(format!("{day}")));
        week = week.child(cell);
        column += 1;

        if column == 7 {
            grid = grid.child(week);
            week = week_row();
            column = 0;
        }
    }

    if column > 0 {
        for _ in column..7 {
            week = week.child(blank_cell(blank_style()));
        }
        grid = grid.child(week);
    }

    let _ = constraints;
    let root = div()
        .id(("cal", next_auto_id()))
        .role(Role::Group)
        .child(header)
        .child(weekday_row)
        .child(grid);
    root_style.apply(root).into_any_element()
}

fn initial_month(selected: Option<Date>, initial: Option<(i32, u32)>) -> (i32, u32) {
    selected
        .map(|(year, month, _)| (year, month))
        .or(initial)
        .unwrap_or((2026, 1))
}

/// Render one controlled month calendar.
pub fn calendar(props: CalendarProps) -> AnyElement {
    let CalendarProps {
        selected,
        on_select,
        styles,
        constraints,
        initial_month: initial,
        first_day_of_week,
    } = props;

    let (init_year, init_month) = initial_month(selected, initial);
    let (year, set_year) = create_signal(init_year);
    let (month, set_month) = create_signal(init_month);
    let y = year.get();
    let m = month.get();

    let prev = {
        let year = year.clone();
        let month = month.clone();
        let set_year = set_year.clone();
        let set_month = set_month.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            let (yy, mm) = shift_month(year.get(), month.get(), -1);
            set_year.set(cx, yy);
            set_month.set(cx, mm);
        }
    };
    let next = {
        let year = year.clone();
        let month = month.clone();
        let set_year = set_year.clone();
        let set_month = set_month.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            let (yy, mm) = shift_month(year.get(), month.get(), 1);
            set_year.set(cx, yy);
            set_month.set(cx, mm);
        }
    };
    let day_constraints = constraints.clone();
    let frame_constraints = constraints.clone();
    let on_day = Rc::new(move |date: Date, _window: &mut Window, cx: &mut App| {
        if !constraints.is_disabled(date) {
            on_select(date.0, date.1, date.2, cx);
        }
    });
    let day_state = move |date: Date| CalendarDayState {
        selected: selected == Some(date),
        disabled: day_constraints.is_disabled(date),
        ..CalendarDayState::default()
    };

    render_calendar_frame(
        CalendarFrame {
            year: y,
            month: m,
            first_day_of_week,
            constraints: frame_constraints,
            styles,
            on_prev: Rc::new(prev),
            on_next: Rc::new(next),
        },
        day_state,
        on_day,
        None,
    )
}

/// Select a range endpoint. The first click clears the previous end; the second
/// is normalized so the earlier date is always `start`.
pub fn complete_range(start: Date, end: Date) -> DateRange {
    DateRange::new(start, end)
}

/// Render a two-click range calendar with hover preview.
pub fn range_calendar(props: RangeCalendarProps) -> AnyElement {
    let RangeCalendarProps {
        value,
        range_start,
        on_change,
        on_start,
        styles,
        constraints,
        initial_month: initial,
        first_day_of_week,
    } = props;

    let selected_start = range_start.or(value.map(|range| range.start));
    let (init_year, init_month) = initial_month(selected_start, initial);
    let (year, set_year) = create_signal(init_year);
    let (month, set_month) = create_signal(init_month);
    let (hovered, set_hovered) = create_signal::<Option<Date>>(None);
    let y = year.get();
    let m = month.get();
    let preview_end = hovered.get();

    let prev = {
        let year = year.clone();
        let month = month.clone();
        let set_year = set_year.clone();
        let set_month = set_month.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            let (yy, mm) = shift_month(year.get(), month.get(), -1);
            set_year.set(cx, yy);
            set_month.set(cx, mm);
        }
    };
    let next = {
        let year = year.clone();
        let month = month.clone();
        let set_year = set_year.clone();
        let set_month = set_month.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            let (yy, mm) = shift_month(year.get(), month.get(), 1);
            set_year.set(cx, yy);
            set_month.set(cx, mm);
        }
    };

    let on_day_constraints = constraints.clone();
    let on_day = Rc::new(move |date: Date, _window: &mut Window, cx: &mut App| {
        if on_day_constraints.is_disabled(date) {
            return;
        }
        if let Some(start) = selected_start {
            let range = complete_range(start, date);
            on_change(range, cx);
        } else {
            if let Some(on_start) = &on_start {
                on_start(date, cx);
            }
        }
    });
    let frame_constraints = constraints.clone();
    let hover_constraints = constraints.clone();
    let day_state = move |date: Date| {
        let mut state = CalendarDayState {
            disabled: hover_constraints.is_disabled(date),
            ..CalendarDayState::default()
        };
        if let Some(start) = selected_start {
            let end = value.map(|range| range.end).or(preview_end);
            state.range_endpoint = Some(date) == Some(start) || Some(date) == end;
            if let Some(end) = end {
                state.in_range = DateRange::new(start, end).contains(date);
            }
        } else if let Some(range) = value {
            state.range_endpoint = date == range.start || date == range.end;
            state.in_range = range.contains(date);
        }
        state.selected = value.is_some_and(|range| date == range.start || date == range.end);
        state
    };
    let hover_day_constraints = constraints;
    let hover_day = Rc::new(move |date: Date, _window: &mut Window, cx: &mut App| {
        if selected_start.is_some() && !hover_day_constraints.is_disabled(date) {
            set_hovered.set(cx, Some(date));
        }
    });

    render_calendar_frame(
        CalendarFrame {
            year: y,
            month: m,
            first_day_of_week,
            constraints: frame_constraints,
            styles,
            on_prev: Rc::new(prev),
            on_next: Rc::new(next),
        },
        day_state,
        on_day,
        Some(hover_day),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn february_respects_leap_years() {
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2023, 2), 28);
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(days_in_month(2000, 2), 29);
    }

    #[test]
    fn month_lengths_match_gregorian_calendar() {
        for month in [1u32, 3, 5, 7, 8, 10, 12] {
            assert_eq!(days_in_month(2025, month), 31);
        }
        for month in [4u32, 6, 9, 11] {
            assert_eq!(days_in_month(2025, month), 30);
        }
    }

    #[test]
    fn weekday_of_known_dates() {
        assert_eq!(weekday_of_first(2024, 3), 5);
        assert_eq!(weekday_of_first(2026, 1), 4);
        assert_eq!(weekday_of_first(2025, 1), 3);
    }

    #[test]
    fn month_navigation_wraps_at_year_boundaries() {
        assert_eq!(shift_month(2026, 1, -1), (2025, 12));
        assert_eq!(shift_month(2026, 12, 1), (2027, 1));
        assert_eq!(shift_month(2026, 6, -1), (2026, 5));
    }

    #[test]
    fn date_format_is_zero_padded() {
        assert_eq!(format_date(2026, 1, 9), "2026-01-09");
    }

    #[test]
    fn weekday_headers_and_leading_days_rotate_together() {
        assert_eq!(
            weekday_labels(1),
            ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
        );
        assert_eq!(leading_days(2026, 1, 0), 4);
        assert_eq!(leading_days(2026, 1, 1), 3);
        assert_eq!(leading_days(2026, 1, 6), 5);
        assert_eq!(week_count(2026, 1, 0), 5);
        assert_eq!(week_count(2026, 1, 1), 5);
    }

    #[test]
    fn constraints_are_inclusive_and_include_custom_disabled_days() {
        let constraints = CalendarConstraints::new()
            .min((2026, 1, 10))
            .max((2026, 1, 20))
            .disabled(|date| date.2 == 15);
        assert!(!constraints.is_disabled((2026, 1, 10)));
        assert!(!constraints.is_disabled((2026, 1, 20)));
        assert!(constraints.is_disabled((2026, 1, 9)));
        assert!(constraints.is_disabled((2026, 1, 21)));
        assert!(constraints.is_disabled((2026, 1, 15)));
    }

    #[test]
    fn range_completion_swaps_reversed_endpoints() {
        let range = complete_range((2026, 2, 10), (2026, 2, 3));
        assert_eq!(range.start, (2026, 2, 3));
        assert_eq!(range.end, (2026, 2, 10));
        assert!(range.contains((2026, 2, 3)));
        assert!(range.contains((2026, 2, 10)));
        assert!(!range.contains((2026, 2, 11)));
    }
}
