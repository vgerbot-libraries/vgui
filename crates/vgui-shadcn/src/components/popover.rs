use vgui::prelude::*;
use vgui_base::components::overlay::{popover as base_popover, PopoverProps};

#[vgui_component]
pub fn popover(
    open: bool,
    anchor: NodeRef,
    children: Vec<gpui::AnyElement>,
) -> impl gpui::IntoElement {
    base_popover(PopoverProps {
        open,
        anchor,
        style: css! {
            background: var(--popover);
            color: var(--popover-foreground);
            border-width: 1px;
            border-style: solid;
            border-color: var(--border);
            border-radius: var(--radius);
            padding: 12px;
        },
        children,
    })
}
