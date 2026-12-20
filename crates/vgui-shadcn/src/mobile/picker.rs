use std::rc::Rc;

use vgui::prelude::*;
use vgui_base::components::picker::{
    picker as base_picker, PickerProps, PickerSelectHandler, PickerStyles,
};
use vgui_base::state_style::StateStyles;

/// Desktop/WASM adapter for the mobile picker: a vertical list of options.
#[vgui_component]
pub fn picker(
    options: Vec<String>,
    selected: usize,
    on_select: PickerSelectHandler,
) -> impl gpui::IntoElement {
    base_picker(PickerProps {
        options,
        selected,
        on_select,
        styles: PickerStyles {
            list: css! {
                display: flex;
                flex-direction: column;
                gap: 4px;
                background: var(--popover);
                border-width: 1px;
                border-style: solid;
                border-color: var(--border);
                border-radius: var(--radius);
                padding: 8px;
            },
            option: Rc::new(|| StateStyles {
                base: css! {
                    background: var(--background);
                    color: var(--foreground);
                    padding: 8px 12px;
                    border-radius: var(--radius);
                    text-align: center;
                },
                selected: Some(css! {
                    background: var(--accent);
                    color: var(--accent-foreground);
                }),
                ..StateStyles::default()
            }),
        },
    })
}
