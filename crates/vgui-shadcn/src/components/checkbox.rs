use std::rc::Rc;

use vgui::prelude::*;
use vgui_base::components::checkbox::{
    checkbox_with_indicator, CheckboxChangeHandler, CheckboxProps, CheckboxState, CheckboxStyles,
};
use vgui_base::state_style::StateStyles;

use crate::icons;

#[vgui_component]
pub fn checkbox(
    checked: bool,
    indeterminate: bool,
    disabled: bool,
    accessibility_label: Option<String>,
    on_change: Box<dyn Fn(bool, &mut gpui::App) + 'static>,
    children: Vec<gpui::AnyElement>,
) -> impl gpui::IntoElement {
    let state = if indeterminate {
        CheckboxState::Indeterminate
    } else if checked {
        CheckboxState::Checked
    } else {
        CheckboxState::Unchecked
    };
    let styles = CheckboxStyles {
        root: StateStyles {
            base: css! {
                display: flex;
                flex-direction: row;
                align-items: center;
                gap: 8px;
                min-height: 18px;
                color: var(--foreground);
                cursor: pointer;
                font-size: 14px;
            },
            selected: None,
            disabled: Some(css! {
                opacity: 0.5;
                cursor: not-allowed;
            }),
            ..StateStyles::default()
        },
        indicator: css! {
            display: flex;
            flex-direction: row;
            align-items: center;
            justify-content: center;
            width: 16px;
            height: 16px;
            flex-shrink: 0;
            border-width: 1px;
            border-style: solid;
            border-color: var(--input);
            border-radius: 4px;
            background: var(--background);
            color: var(--primary-foreground);
            font-size: 12px;
            line-height: 1;
        },
    };
    let indicator_renderer = Rc::new(move |state: CheckboxState| {
        let glyph = match state {
            CheckboxState::Unchecked => "",
            CheckboxState::Checked => icons::CHECK,
            CheckboxState::Indeterminate => "−",
        };
        let selected = state != CheckboxState::Unchecked;
        let mut inner = gpui::div()
            .size_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_center()
            .child(glyph);
        if selected {
            inner = css! {
                background: var(--primary);
                border-radius: 3px;
                color: var(--primary-foreground);
            }
            .apply(inner);
        }
        inner.into_any_element()
    });

    checkbox_with_indicator(
        CheckboxProps {
            state,
            disabled,
            accessibility_label: accessibility_label.map(gpui::SharedString::from),
            styles,
            on_change: Some(on_change as CheckboxChangeHandler),
            children,
        },
        Some(indicator_renderer),
    )
}
