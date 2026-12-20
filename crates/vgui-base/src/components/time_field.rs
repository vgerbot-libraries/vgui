//! Time-of-day segment state, keyboard editing, normalization and value assembly.

use std::rc::Rc;

use gpui::{
    AnyElement, App, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, Window,
};
use vgui::{create_signal, next_auto_id, Css, NodeRef, ReadSignal, WriteSignal};

/// A complete time-of-day value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimeValue {
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl TimeValue {
    pub fn new(hour: u32, minute: u32, second: u32) -> Self {
        Self {
            hour,
            minute,
            second,
        }
    }

    /// Convert a 12-hour display hour and period to a 24-hour hour.
    pub fn from_12_hour(hour: u32, minute: u32, second: u32, pm: bool) -> Self {
        let hour = normalize_12_hour(hour);
        let hour = if pm {
            if hour == 12 {
                12
            } else {
                hour + 12
            }
        } else if hour == 12 {
            0
        } else {
            hour
        };
        Self::new(hour, minute, second).clamped()
    }

    /// Return `(display hour, is_pm)` for a 12-hour clock.
    pub fn hour_12(self) -> (u32, bool) {
        let hour = self.hour.min(23);
        let pm = hour >= 12;
        let display = hour % 12;
        (if display == 0 { 12 } else { display }, pm)
    }

    pub fn clamped(self) -> Self {
        Self {
            hour: self.hour.min(23),
            minute: self.minute.min(59),
            second: self.second.min(59),
        }
    }
}

/// Callback fired when every visible time segment contains a value.
pub type TimeChangeHandler = Rc<dyn Fn(u32, u32, u32, &mut App)>;
/// Factory for a reusable input or separator style.
pub type TimePartCss = Rc<dyn Fn() -> Css>;

/// Visual slots for a time field.
pub struct TimeFieldStyles {
    pub root: Css,
    pub seconds: Css,
    pub separator: TimePartCss,
    pub segment: TimePartCss,
}

impl Default for TimeFieldStyles {
    fn default() -> Self {
        Self {
            root: Css::new(|_| {}),
            seconds: Css::new(|_| {}),
            separator: Rc::new(|| Css::new(|_| {})),
            segment: Rc::new(|| Css::new(|_| {})),
        }
    }
}

/// Props for [`time_field`].
pub struct TimeFieldProps {
    pub with_seconds: bool,
    pub on_change: TimeChangeHandler,
    pub styles: TimeFieldStyles,
    pub value: Option<TimeValue>,
    pub use_12_hour: bool,
    pub disabled: bool,
    pub accessibility_label: Option<SharedString>,
}

impl TimeFieldProps {
    /// Construct the simple `HH:MM`/`HH:MM:SS` entry point.
    pub fn new(with_seconds: bool, on_change: TimeChangeHandler, styles: TimeFieldStyles) -> Self {
        Self {
            with_seconds,
            on_change,
            styles,
            value: None,
            use_12_hour: false,
            disabled: false,
            accessibility_label: None,
        }
    }

    pub fn value(mut self, value: Option<TimeValue>) -> Self {
        self.value = value;
        self
    }

    pub fn use_12_hour(mut self, use_12_hour: bool) -> Self {
        self.use_12_hour = use_12_hour;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Segment {
    Hour,
    Minute,
    Second,
    Period,
}

impl Segment {
    fn index(self) -> usize {
        match self {
            Self::Hour => 0,
            Self::Minute => 1,
            Self::Second => 2,
            Self::Period => 3,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Hour => "Hour",
            Self::Minute => "Minute",
            Self::Second => "Second",
            Self::Period => "AM/PM",
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            Self::Hour => "HH",
            Self::Minute => "MM",
            Self::Second => "SS",
            Self::Period => "AM",
        }
    }
}

fn normalize_segment(raw: &str) -> String {
    raw.chars().filter(|c| c.is_ascii_digit()).take(2).collect()
}

fn normalize_12_hour(hour: u32) -> u32 {
    match hour {
        0 => 12,
        1..=12 => hour,
        _ => 12,
    }
}

fn clamp_segment(value: u32, segment: Segment, use_12_hour: bool) -> u32 {
    match segment {
        Segment::Hour if use_12_hour => value.clamp(1, 12),
        Segment::Hour => value.min(23),
        Segment::Minute | Segment::Second => value.min(59),
        Segment::Period => u32::from(value != 0),
    }
}

fn parse_time(
    hour: &str,
    minute: &str,
    second: &str,
    with_seconds: bool,
) -> Option<(u32, u32, u32)> {
    let hour = hour.parse::<u32>().ok()?;
    let minute = minute.parse::<u32>().ok()?;
    let second = if with_seconds {
        second.parse::<u32>().ok()?
    } else {
        0
    };
    Some((hour.min(23), minute.min(59), second.min(59)))
}

/// Assemble a value from display segments, including the AM/PM period.
pub fn assemble_time(
    hour: &str,
    minute: &str,
    second: &str,
    period_pm: bool,
    with_seconds: bool,
    use_12_hour: bool,
) -> Option<TimeValue> {
    if use_12_hour {
        let hour = hour.parse::<u32>().ok()?;
        let minute = minute.parse::<u32>().ok()?;
        let second = if with_seconds {
            second.parse::<u32>().ok()?
        } else {
            0
        };
        Some(TimeValue::from_12_hour(hour, minute, second, period_pm))
    } else {
        parse_time(hour, minute, second, with_seconds).map(|(h, m, s)| TimeValue::new(h, m, s))
    }
}

fn display_parts(value: Option<TimeValue>, use_12_hour: bool) -> (String, String, String, bool) {
    match value {
        Some(value) if use_12_hour => {
            let (hour, pm) = value.hour_12();
            (
                format!("{hour:02}"),
                format!("{:02}", value.minute),
                format!("{:02}", value.second),
                pm,
            )
        }
        Some(value) => (
            format!("{:02}", value.hour),
            format!("{:02}", value.minute),
            format!("{:02}", value.second),
            false,
        ),
        None => (String::new(), String::new(), String::new(), false),
    }
}

#[derive(Clone)]
struct Navigation {
    with_seconds: bool,
    use_12_hour: bool,
    refs: [NodeRef; 4],
}

impl Navigation {
    fn next(&self, segment: Segment) -> Option<Segment> {
        match segment {
            Segment::Hour => Some(Segment::Minute),
            Segment::Minute if self.with_seconds => Some(Segment::Second),
            Segment::Minute if self.use_12_hour => Some(Segment::Period),
            Segment::Second if self.use_12_hour => Some(Segment::Period),
            _ => None,
        }
    }

    fn previous(&self, segment: Segment) -> Option<Segment> {
        match segment {
            Segment::Minute => Some(Segment::Hour),
            Segment::Second => Some(Segment::Minute),
            Segment::Period if self.with_seconds => Some(Segment::Second),
            Segment::Period => Some(Segment::Minute),
            Segment::Hour => None,
        }
    }

    fn focus(&self, segment: Segment, window: &mut Window, cx: &mut App) {
        let reference = &self.refs[segment.index()];
        if reference.is_bound() {
            reference.focus(window, cx);
        }
    }
}

/// Render an `HH:MM`, `HH:MM:SS`, or 12-hour segmented field.
pub fn time_field(props: TimeFieldProps) -> AnyElement {
    let TimeFieldProps {
        with_seconds,
        on_change,
        styles,
        value,
        use_12_hour,
        disabled,
        accessibility_label,
    } = props;
    let TimeFieldStyles {
        root: root_style,
        seconds: seconds_style,
        separator,
        segment,
    } = styles;

    let (initial_hour, initial_minute, initial_second, initial_pm) =
        display_parts(value, use_12_hour);
    let (hour, set_hour) = create_signal(initial_hour);
    let (minute, set_minute) = create_signal(initial_minute);
    let (second, set_second) = create_signal(initial_second);
    let (pm, set_pm) = create_signal(initial_pm);
    let (sync_value, set_sync_value) = create_signal(value);
    let refs = std::array::from_fn(|_| NodeRef::new());
    let navigation = Navigation {
        with_seconds,
        use_12_hour,
        refs: refs.clone(),
    };

    let any_focused = vgui::with_window(|window, _| {
        refs.iter()
            .any(|reference| reference.is_bound() && reference.is_focused(window))
    })
    .unwrap_or(false);
    if sync_value.get() != value && !any_focused {
        let (h, m, s, is_pm) = display_parts(value, use_12_hour);
        let set_hour_sync = set_hour.clone();
        let set_minute_sync = set_minute.clone();
        let set_second_sync = set_second.clone();
        let set_pm_sync = set_pm.clone();
        let updates = move |cx: &mut App| {
            set_hour_sync.set(cx, h);
            set_minute_sync.set(cx, m);
            set_second_sync.set(cx, s);
            set_pm_sync.set(cx, is_pm);
            set_sync_value.set(cx, value);
        };
        vgui::__with_root_cx(|cx| cx.defer(updates));
    }

    let emit = {
        let hour = hour.clone();
        let minute = minute.clone();
        let second = second.clone();
        let pm = pm.clone();
        Rc::new(move |cx: &mut App| {
            if let Some(value) = assemble_time(
                &hour.get(),
                &minute.get(),
                &second.get(),
                pm.get(),
                with_seconds,
                use_12_hour,
            ) {
                on_change(value.hour, value.minute, value.second, cx);
            }
        })
    };

    let mut root = gpui::div()
        .id(("time-field", next_auto_id()))
        .role(Role::Group)
        .aria_label(accessibility_label.unwrap_or_else(|| "Time".into()))
        .flex()
        .flex_row()
        .items_center();
    if disabled {
        root = root.opacity(0.5);
    }

    let set_hour_for_field = set_hour.clone();
    let set_minute_for_field = set_minute.clone();
    let set_second_for_field = set_second.clone();
    let set_pm_for_field = set_pm.clone();
    root = root.child(segment_box(
        Segment::Hour,
        hour,
        set_hour_for_field,
        emit.clone(),
        segment(),
        navigation.clone(),
        disabled,
        use_12_hour,
    ));
    root = root
        .child(separator().apply(gpui::div().child(":")))
        .child(segment_box(
            Segment::Minute,
            minute,
            set_minute_for_field,
            emit.clone(),
            segment(),
            navigation.clone(),
            disabled,
            use_12_hour,
        ));

    if with_seconds {
        let seconds = seconds_style.apply(
            gpui::div()
                .flex()
                .flex_row()
                .items_center()
                .child(separator().apply(gpui::div().child(":")))
                .child(segment_box(
                    Segment::Second,
                    second,
                    set_second_for_field,
                    emit.clone(),
                    segment(),
                    navigation.clone(),
                    disabled,
                    use_12_hour,
                )),
        );
        root = root.child(seconds);
    }

    if use_12_hour {
        root = root.child(period_box(
            pm,
            set_pm_for_field,
            emit,
            segment(),
            navigation,
            disabled,
        ));
    }

    root_style.apply(root).into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn segment_box(
    kind: Segment,
    read: ReadSignal<String>,
    write: WriteSignal<String>,
    emit: Rc<dyn Fn(&mut App)>,
    style: Css,
    navigation: Navigation,
    disabled: bool,
    use_12_hour: bool,
) -> AnyElement {
    let reference = navigation.refs[kind.index()].clone();
    let value = read.get();
    let display = if value.is_empty() {
        kind.placeholder().to_string()
    } else {
        value.clone()
    };
    let mut element = gpui::div()
        .id(("time-segment", kind.index()))
        .role(Role::SpinButton)
        .aria_label(kind.label())
        .aria_value(if value.is_empty() {
            kind.placeholder().to_string()
        } else {
            value.clone()
        })
        .flex()
        .items_center()
        .justify_center()
        .child(display)
        .on_mouse_down(MouseButton::Left, {
            let reference = reference.clone();
            move |_: &MouseDownEvent, window: &mut Window, cx: &mut App| {
                if !disabled && reference.is_bound() {
                    reference.focus(window, cx);
                }
                cx.stop_propagation();
            }
        })
        .on_key_down({
            let read = read.clone();
            let write = write.clone();
            let emit = emit.clone();
            let navigation = navigation.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if disabled {
                    return;
                }
                let key = event.keystroke.key.as_str();
                let mods = &event.keystroke.modifiers;
                if mods.control || mods.platform || mods.alt {
                    return;
                }
                match key {
                    "backspace" => {
                        let current = read.get();
                        if current.is_empty() {
                            if let Some(previous) = navigation.previous(kind) {
                                navigation.focus(previous, window, cx);
                            }
                        } else {
                            let next = current.chars().take(current.chars().count() - 1).collect();
                            write.set(cx, next);
                            emit(cx);
                        }
                        cx.stop_propagation();
                    }
                    "arrowup" | "up" | "arrowdown" | "down" => {
                        let current = read.get().parse::<u32>().unwrap_or(
                            if kind == Segment::Hour && use_12_hour {
                                12
                            } else {
                                0
                            },
                        );
                        let next = if key.contains("up") {
                            current.saturating_add(1)
                        } else {
                            current.saturating_sub(1)
                        };
                        write.set(cx, format!("{:02}", clamp_segment(next, kind, use_12_hour)));
                        emit(cx);
                        cx.stop_propagation();
                    }
                    "left" => {
                        if let Some(previous) = navigation.previous(kind) {
                            navigation.focus(previous, window, cx);
                            cx.stop_propagation();
                        }
                    }
                    "right" => {
                        if let Some(next) = navigation.next(kind) {
                            navigation.focus(next, window, cx);
                            cx.stop_propagation();
                        }
                    }
                    "tab" => {
                        let target = if mods.shift {
                            navigation.previous(kind)
                        } else {
                            navigation.next(kind)
                        };
                        if let Some(target) = target {
                            navigation.focus(target, window, cx);
                            cx.stop_propagation();
                        }
                    }
                    _ => {
                        let typed = event
                            .keystroke
                            .key_char
                            .as_deref()
                            .filter(|text| text.chars().all(|c| c.is_ascii_digit()))
                            .or_else(|| {
                                (key.len() == 1 && key.bytes().all(|b| b.is_ascii_digit()))
                                    .then_some(key)
                            });
                        if let Some(digit) = typed {
                            let mut next = read.get();
                            next.push_str(digit);
                            next = normalize_segment(&next);
                            let complete = next.len() == 2;
                            if complete {
                                if let Ok(number) = next.parse::<u32>() {
                                    next =
                                        format!("{:02}", clamp_segment(number, kind, use_12_hour));
                                }
                            }
                            write.set(cx, next);
                            emit(cx);
                            if complete {
                                if let Some(next) = navigation.next(kind) {
                                    navigation.focus(next, window, cx);
                                }
                            }
                            cx.stop_propagation();
                        }
                    }
                }
            }
        });
    if vgui::__bind_ref(&reference) {
        element = element
            .track_focus(&reference.focus_handle())
            .focusable()
            .tab_stop(!disabled);
    }
    if disabled {
        element = element.tab_stop(false).opacity(0.5);
    }
    style.apply(element).into_any_element()
}

fn period_box(
    read: ReadSignal<bool>,
    write: WriteSignal<bool>,
    emit: Rc<dyn Fn(&mut App)>,
    style: Css,
    navigation: Navigation,
    disabled: bool,
) -> AnyElement {
    let reference = navigation.refs[Segment::Period.index()].clone();
    let pm = read.get();
    let mut element = gpui::div()
        .id(("time-period", 3u32))
        .role(Role::ComboBox)
        .aria_label("AM/PM")
        .aria_value(if pm { "PM" } else { "AM" })
        .ml_1()
        .child(if pm { "PM" } else { "AM" })
        .on_mouse_down(MouseButton::Left, {
            let reference = reference.clone();
            move |_: &MouseDownEvent, window: &mut Window, cx: &mut App| {
                if !disabled && reference.is_bound() {
                    reference.focus(window, cx);
                }
                cx.stop_propagation();
            }
        })
        .on_key_down(
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if disabled {
                    return;
                }
                let key = event.keystroke.key.as_str();
                match key {
                    "arrowup" | "up" => write.set(cx, true),
                    "arrowdown" | "down" => write.set(cx, false),
                    " " | "enter" => write.set(cx, !read.get()),
                    "a" | "A" => write.set(cx, false),
                    "p" | "P" => write.set(cx, true),
                    "backspace" | "left" => {
                        if let Some(previous) = navigation.previous(Segment::Period) {
                            navigation.focus(previous, window, cx);
                        }
                    }
                    "tab" if event.keystroke.modifiers.shift => {
                        if let Some(previous) = navigation.previous(Segment::Period) {
                            navigation.focus(previous, window, cx);
                        }
                    }
                    _ => return,
                }
                emit(cx);
                cx.stop_propagation();
            },
        );
    if vgui::__bind_ref(&reference) {
        element = element
            .track_focus(&reference.focus_handle())
            .focusable()
            .tab_stop(!disabled);
    }
    if disabled {
        element = element.tab_stop(false).opacity(0.5);
    }
    style.apply(element).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{assemble_time, normalize_segment, parse_time, TimeValue};

    #[test]
    fn segments_are_digits_only_and_limited_to_two_characters() {
        assert_eq!(normalize_segment("1a2b345"), "12");
        assert_eq!(normalize_segment(""), "");
    }

    #[test]
    fn incomplete_values_do_not_emit() {
        assert_eq!(parse_time("", "30", "00", true), None);
        assert_eq!(parse_time("12", "", "00", true), None);
        assert_eq!(parse_time("12", "30", "", true), None);
        assert_eq!(parse_time("12", "", "", false), None);
    }

    #[test]
    fn complete_values_are_clamped_to_valid_ranges() {
        assert_eq!(parse_time("25", "61", "70", true), Some((23, 59, 59)));
        assert_eq!(parse_time("12", "30", "70", false), Some((12, 30, 0)));
    }

    #[test]
    fn twelve_hour_conversion_handles_midnight_and_noon() {
        assert_eq!(TimeValue::from_12_hour(12, 30, 0, false).hour, 0);
        assert_eq!(TimeValue::from_12_hour(12, 30, 0, true).hour, 12);
        assert_eq!(TimeValue::from_12_hour(1, 15, 0, true).hour, 13);
        assert_eq!(TimeValue::new(0, 0, 0).hour_12(), (12, false));
        assert_eq!(TimeValue::new(12, 0, 0).hour_12(), (12, true));
        assert_eq!(TimeValue::new(23, 0, 0).hour_12(), (11, true));
    }

    #[test]
    fn assembly_keeps_seconds_optional_and_clamps() {
        assert_eq!(
            assemble_time("11", "59", "99", true, true, true),
            Some(TimeValue::new(23, 59, 59))
        );
        assert_eq!(
            assemble_time("12", "05", "", true, false, true),
            Some(TimeValue::new(12, 5, 0))
        );
    }
}
