use vgui::prelude::*;
use vgui_base::components::overlay::{tooltip as base_tooltip, TooltipProps};

#[vgui_component]
pub fn tooltip(open: bool, anchor: NodeRef, text: String) -> impl gpui::IntoElement {
    base_tooltip(TooltipProps {
        open,
        anchor,
        style: css! {
            background: var(--foreground);
            color: var(--background);
            border-radius: 6px;
            padding: 4px 8px;
            font-size: 12px;
        },
        text,
    })
}
