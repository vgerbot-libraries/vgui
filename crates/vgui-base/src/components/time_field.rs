//! Time-of-day segment state, input normalization and value assembly.

use std::rc::Rc;

use gpui::{App, IntoElement, ParentElement};
use vgui::{input_cb, Css, ReadSignal, WriteSignal};

/// Callback fired when every visible time segment contains a value.
pub type TimeChangeHandler = Rc<dyn Fn(u32, u32, u32, &mut App)>;
type EmitTime = Rc<dyn Fn(&mut App)>;
/// Factory for a reusable input or separator style.
pub type TimePartCss = Rc<dyn Fn() -> Css>;

/// Visual slots for a time field.
pub struct TimeFieldStyles {
    pub root: Css,
    pub seconds: Css,
    pub separator: TimePartCss,
    pub segment: TimePartCss,
}

/// Props for [`time_field`].
pub struct TimeFieldProps {
    pub with_seconds: bool,
    pub on_change: TimeChangeHandler,
    pub styles: TimeFieldStyles,
}

fn normalize_segment(raw: &str) -> String {
    raw.chars().filter(|c| c.is_ascii_digit()).take(2).collect()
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

/// Render an `HH:MM` or `HH:MM:SS` field.
pub fn time_field(props: TimeFieldProps) -> gpui::AnyElement {
    let TimeFieldProps {
        with_seconds,
        on_change,
        styles,
    } = props;
    let TimeFieldStyles {
        root: root_style,
        seconds: seconds_style,
        separator,
        segment,
    } = styles;

    let (hour, set_hour) = vgui::create_signal(String::new());
    let (minute, set_minute) = vgui::create_signal(String::new());
    let (second, set_second) = vgui::create_signal(String::new());

    let emit: EmitTime = {
        let hour = hour.clone();
        let minute = minute.clone();
        let second = second.clone();
        Rc::new(move |cx: &mut App| {
            if let Some((hour, minute, second)) =
                parse_time(&hour.get(), &minute.get(), &second.get(), with_seconds)
            {
                on_change(hour, minute, second, cx);
            }
        })
    };

    let hbox = segment_box("HH", hour, set_hour, emit.clone(), segment());
    let mbox = segment_box("MM", minute, set_minute, emit.clone(), segment());

    let mut root = root_style.apply(gpui::div());
    root = root
        .child(hbox)
        .child(separator().apply(gpui::div().child(":")))
        .child(mbox);

    if with_seconds {
        let sbox = segment_box("SS", second, set_second, emit, segment());
        let seconds = seconds_style.apply(
            gpui::div()
                .child(separator().apply(gpui::div().child(":")))
                .child(sbox),
        );
        root = root.child(seconds);
    }

    root.into_any_element()
}

fn segment_box(
    placeholder: &'static str,
    read: ReadSignal<String>,
    write: WriteSignal<String>,
    emit: EmitTime,
    style: Css,
) -> gpui::AnyElement {
    let value = read.get();
    vgui::view! {
        <input
            type="text"
            value={value}
            placeholder={placeholder}
            style={style}
            on:input={input_cb(move |raw, cx| {
                let digits = normalize_segment(raw);
                write.set(cx, digits);
                emit(cx);
            })}
        />
    }
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{normalize_segment, parse_time};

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
}
