//! Headless month calendar behavior.
//!
//! The calendar owns month navigation state, Gregorian date math, day-grid
//! construction and selection reporting. Colors, typography, dimensions,
//! radii and spacing are supplied through [`CalendarStyles`] and its
//! per-part factories.

use std::rc::Rc;

use gpui::{
    div, AnyElement, App, ClickEvent, InteractiveElement, IntoElement, ParentElement, Role,
    StatefulInteractiveElement, Styled, Window,
};
use vgui::{create_signal, next_auto_id, Css};

/// Selection callback receiving `(year, month, day)`.
pub type CalendarSelect = Rc<dyn Fn(i32, u32, u32, &mut App)>;
/// Factory for a recurring calendar-part style.
pub type CalendarStyle = Rc<dyn Fn() -> Css>;
/// Day-cell style factory; the argument reports controlled selection.
pub type CalendarDayStyle = Rc<dyn Fn(bool) -> Css>;

const WEEKDAYS: [&str; 7] = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];

fn empty_css() -> Css {
    Css::new(|_| {})
}

/// Presentation slots for [`calendar`].
pub struct CalendarStyles {
    pub root: Css,
    pub header: Css,
    pub weekday_row: Css,
    pub title: CalendarStyle,
    pub nav: CalendarStyle,
    pub weekday: CalendarStyle,
    pub day: CalendarDayStyle,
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
        }
    }
}

/// Props for [`calendar`].
pub struct CalendarProps {
    /// Currently selected `(year, month, day)`, used for controlled highlighting.
    pub selected: Option<(i32, u32, u32)>,
    pub on_select: CalendarSelect,
    pub styles: CalendarStyles,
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
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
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
    let k = y % 100;
    let j = y / 100;
    let h = (1 + 13 * (m + 1) / 5 + k + k / 4 + j / 4 + 5 * j) % 7;
    ((h + 6) % 7) as u32
}

/// Shift a year/month pair by `delta` months, wrapping at year boundaries.
pub fn shift_month(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let index = year * 12 + month as i32 - 1 + delta;
    (index.div_euclid(12), index.rem_euclid(12) as u32 + 1)
}

/// Format a date as `YYYY-MM-DD`.
pub fn format_date(year: i32, month: u32, day: u32) -> String {
    format!("{year:04}-{month:02}-{day:02}")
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

/// Render one controlled month calendar.
///
/// With no selection the first displayed month is January 2026. Month
/// navigation is local state, while selected-day highlighting always follows
/// the current [`CalendarProps::selected`] value.
pub fn calendar(props: CalendarProps) -> AnyElement {
    let CalendarProps {
        selected,
        on_select,
        styles,
    } = props;
    let CalendarStyles {
        root: root_style,
        header: header_style,
        weekday_row: weekday_row_style,
        title: title_style,
        nav: nav_style,
        weekday: weekday_style,
        day: day_style,
    } = styles;

    let (init_year, init_month) = selected.map(|(y, m, _)| (y, m)).unwrap_or((2026, 1));
    let (year, set_year) = create_signal(init_year);
    let (month, set_month) = create_signal(init_month);

    let y = year.get();
    let m = month.get();
    let first_weekday = weekday_of_first(y, m);
    let days = days_in_month(y, m);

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

    let title = div()
        .id(("cal-title", next_auto_id()))
        .role(Role::Heading)
        .child(format!("{} {}", month_name(m), y));
    let title = title_style().apply(title);

    let header = div()
        .id(("cal-header", next_auto_id()))
        .role(Role::Group)
        .child(nav_button(
            "cal-prev",
            "\u{25C0}",
            "Previous month",
            nav_style(),
            prev,
        ))
        .child(title)
        .child(nav_button(
            "cal-next",
            "\u{25B6}",
            "Next month",
            nav_style(),
            next,
        ));
    let header = header_style.apply(header);

    let mut weekday_row = div().id(("cal-weekdays", next_auto_id())).role(Role::Row);
    for weekday in WEEKDAYS {
        let cell = div()
            .id(("cal-weekday", next_auto_id()))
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

    for _ in 0..first_weekday {
        week = week.child(blank_cell(day_style(false)));
        column += 1;
    }

    for day in 1..=days {
        let is_selected = selected
            .map(|(selected_year, selected_month, selected_day)| {
                selected_year == y && selected_month == m && selected_day == day
            })
            .unwrap_or(false);
        let on_day = on_select.clone();
        let cell = div()
            .id(("cal-day", next_auto_id()))
            .role(Role::GridCell)
            .aria_selected(is_selected)
            .aria_label(format_date(y, m, day))
            .on_click(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                on_day(y, m, day, cx);
            })
            .child(format!("{day}"));
        let cell = day_style(is_selected).apply(cell);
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
            week = week.child(blank_cell(day_style(false)));
        }
        grid = grid.child(week);
    }

    let root = div()
        .id(("cal", next_auto_id()))
        .role(Role::Group)
        .child(header)
        .child(weekday_row)
        .child(grid);
    root_style.apply(root).into_any_element()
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
}
