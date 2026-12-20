use std::rc::Rc;

use vgui::prelude::*;
use vgui_base::components::toggle::{toggle as base_toggle, ToggleProps};
use vgui_base::components::toggle_group::{
    next_toggle_states, toggle_group as base_toggle_group, ToggleGroupProps,
};
/// Called with the complete pressed state after a toggle-group change.
pub type ToggleGroupChangeHandler = Box<dyn Fn(Vec<bool>, &mut gpui::App)>;
use vgui_base::state_style::StateStyles;

fn toggle_styles() -> StateStyles {
    StateStyles {
        base: css! {
            display: flex;
            flex-direction: row;
            align-items: center;
            justify-content: center;
            gap: 8px;
            height: 36px;
            min-width: 36px;
            padding: 8px 12px;
            border-radius: var(--radius);
            border-width: 1px;
            border-style: solid;
            border-color: var(--border);
            background: var(--background);
            color: var(--foreground);
            cursor: pointer;
            text-align: center;
            font-size: 14px;
        },
        selected: Some(css! {
            background: var(--accent);
            color: var(--accent-foreground);
        }),
        hover: Some(css! { background: var(--accent); }),
        ..StateStyles::default()
    }
}

/// Controlled row or column of visually connected toggle buttons.
pub fn toggle_group(
    pressed: Vec<bool>,
    single: bool,
    disabled: bool,
    vertical: bool,
    on_change: ToggleGroupChangeHandler,
    children: Vec<gpui::AnyElement>,
) -> gpui::AnyElement {
    let pressed = Rc::new(pressed);
    let on_change = Rc::new(on_change);

    let toggles = children
        .into_iter()
        .enumerate()
        .map(|(index, child)| {
            let is_pressed = pressed[index];
            let current = pressed.clone();
            let change = on_change.clone();

            base_toggle(ToggleProps {
                pressed: is_pressed,
                disabled,
                styles: toggle_styles(),
                on_toggle: Box::new(move |_, cx| {
                    let next = next_toggle_states(&current, index, single);
                    change(next, cx);
                }),
                children: vec![child],
            })
        })
        .collect();

    let (orientation, style) = if vertical {
        (
            gpui::accesskit::Orientation::Vertical,
            css! {
                display: flex;
                flex-direction: column;
                gap: 8px;
            },
        )
    } else {
        (
            gpui::accesskit::Orientation::Horizontal,
            css! {
                display: flex;
                flex-direction: row;
                gap: 8px;
            },
        )
    };

    base_toggle_group(ToggleGroupProps {
        orientation,
        accessibility_label: None,
        style,
        children: toggles,
    })
}
