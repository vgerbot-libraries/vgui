use vgui::prelude::*;
use vgui::{css, Css};
use vgui_base::components::overlay::{
    hover_tooltip as base_hover_tooltip, tooltip as base_tooltip, TooltipProps,
};

fn tooltip_style() -> Css {
    css! {
        background: var(--foreground);
        color: var(--background);
        border-radius: 6px;
        padding: 4px 8px;
        font-size: 12px;
    }
}

#[vgui_component]
pub fn tooltip(open: bool, anchor: NodeRef, text: String) -> impl gpui::IntoElement {
    base_tooltip(TooltipProps {
        open,
        anchor,
        style: tooltip_style(),
        text,
    })
}

/// Render a tooltip that opens while the trigger is hovered.
pub fn hover_tooltip(trigger: gpui::AnyElement, text: impl Into<String>) -> gpui::AnyElement {
    base_hover_tooltip(trigger, text.into(), tooltip_style())
}
