//! Time-of-day segmented field.
//!
//! Three numeric boxes (hour, minute, optional second) joined by colons. Each
//! segment accepts up to two digits; when the active segments all parse, the
//! assembled `(hour, minute, second)` — clamped to its valid range — is
//! published through `on_change`.

use std::rc::Rc;

use gpui::App;
use vgui::css;
use vgui_base::components::time_field::{
    time_field as base_time_field, TimeFieldProps, TimeFieldStyles,
};

/// Controlled-ish `HH:MM` or `HH:MM:SS` field.
///
/// `on_change(hour, minute, second, cx)` fires when every visible segment
/// parses; `second` is `0` when `with_seconds` is false.
pub fn time_field(
    with_seconds: bool,
    on_change: Rc<dyn Fn(u32, u32, u32, &mut App)>,
) -> gpui::AnyElement {
    base_time_field(TimeFieldProps {
        with_seconds,
        on_change,
        value: None,
        use_12_hour: false,
        disabled: false,
        accessibility_label: None,
        styles: TimeFieldStyles {
            root: css! {
                display: flex;
                flex-direction: row;
                align-items: center;
                gap: 4px;
            },
            seconds: css! {
                display: flex;
                flex-direction: row;
                align-items: center;
                gap: 4px;
            },
            separator: Rc::new(|| css! { color: var(--muted-foreground); }),
            segment: Rc::new(|| {
                css! {
                    width: 36px;
                    height: 36px;
                    text-align: center;
                    background: var(--background);
                    color: var(--foreground);
                    border-width: 1px;
                    border-style: solid;
                    border-color: var(--input);
                    border-radius: var(--radius);
                }
            }),
        },
    })
}
