use vgui::prelude::*;
use vgui_base::components::surface::{separator as base_separator, SeparatorProps};

#[vgui_component]
pub fn separator(vertical: bool) -> impl gpui::IntoElement {
    base_separator(SeparatorProps {
        vertical,
        vertical_style: css! {
            width: 1px;
            height: 100%;
            background: var(--border);
        },
        horizontal_style: css! {
            width: 100%;
            height: 1px;
            background: var(--border);
        },
    })
}
