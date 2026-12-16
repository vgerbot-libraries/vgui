use std::rc::Rc;

use vgui::prelude::*;
use vgui_base::components::radio::{
    radio_group_with_indicator, radio_with_indicator, RadioChangeHandler, RadioGroupOption,
    RadioGroupProps, RadioGroupStyles, RadioIndicatorRenderer, RadioProps, RadioStyles,
};
use vgui_base::state_style::StateStyles;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RadioOption {
    pub value: String,
    pub label: String,
    pub disabled: bool,
}

fn radio_styles() -> RadioStyles {
    RadioStyles {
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
            disabled: Some(css! {
                opacity: 0.5;
                cursor: not-allowed;
            }),
            ..StateStyles::default()
        },
        dot: css! {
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
            border-radius: 999px;
            background: var(--background);
        },
    }
}

fn indicator(checked: bool) -> gpui::AnyElement {
    if checked {
        css! {
            width: 8px;
            height: 8px;
            border-radius: 999px;
            background: var(--primary);
        }
        .apply(gpui::div())
        .into_any_element()
    } else {
        gpui::Empty.into_any_element()
    }
}

fn indicator_renderer() -> RadioIndicatorRenderer {
    Rc::new(indicator)
}

#[vgui_component]
pub fn radio(
    checked: bool,
    disabled: bool,
    accessibility_label: Option<String>,
    on_change: Box<dyn Fn(bool, &mut gpui::App) + 'static>,
    children: Vec<gpui::AnyElement>,
) -> impl gpui::IntoElement {
    radio_with_indicator(
        RadioProps {
            checked,
            disabled,
            accessibility_label: accessibility_label.map(gpui::SharedString::from),
            styles: radio_styles(),
            on_change: Some(on_change as RadioChangeHandler),
            children,
        },
        Some(indicator_renderer()),
    )
}

pub fn radio_group(
    value: Option<String>,
    options: Vec<RadioOption>,
    disabled: bool,
    orientation: gpui::accesskit::Orientation,
    on_change: Box<dyn Fn(String, &mut gpui::App) + 'static>,
) -> gpui::AnyElement {
    let vertical = orientation == gpui::accesskit::Orientation::Vertical;
    let group_options = options
        .into_iter()
        .map(|option| RadioGroupOption {
            value: option.value,
            label: option.label.into_any_element(),
            disabled: option.disabled,
        })
        .collect();

    radio_group_with_indicator(
        RadioGroupProps {
            value,
            options: group_options,
            disabled,
            orientation,
            accessibility_label: None,
            styles: RadioGroupStyles {
                root: if vertical {
                    css! {
                        display: flex;
                        flex-direction: column;
                        gap: 8px;
                    }
                } else {
                    css! {
                        display: flex;
                        flex-direction: row;
                        align-items: center;
                        gap: 16px;
                    }
                },
                option: Rc::new(radio_styles),
            },
            on_change,
        },
        Some(indicator_renderer()),
    )
}
