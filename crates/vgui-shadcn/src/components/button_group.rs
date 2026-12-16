use vgui::prelude::*;
use vgui_base::components::button_group::{button_group as base_button_group, ButtonGroupProps};

/// Horizontally connected group of buttons (segmented control). Buttons are
/// laid edge-to-edge with shared rounding on the first/last items.
#[vgui_component]
pub fn button_group(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    base_button_group(ButtonGroupProps {
        style: css! {
            display: flex;
            flex-direction: row;
            align-items: center;
        },
        children,
    })
}
