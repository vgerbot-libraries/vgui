use vgui::prelude::*;
use vgui::{css, Css};
pub use vgui_base::components::overlay::PopoverOptions;
use vgui_base::components::overlay::{
    popover as base_popover, popover_trigger as base_popover_trigger, PopoverProps,
};

fn popover_style() -> Css {
    css! {
        background: var(--popover);
        color: var(--popover-foreground);
        border-width: 1px;
        border-style: solid;
        border-color: var(--border);
        border-radius: var(--radius);
        padding: 12px;
    }
}

#[vgui_component]
pub fn popover(
    open: bool,
    anchor: NodeRef,
    children: Vec<gpui::AnyElement>,
) -> impl gpui::IntoElement {
    popover_with_options(open, anchor, PopoverOptions::default(), children)
}

/// Render a controlled popover with placement and dismissal options.
pub fn popover_with_options(
    open: bool,
    anchor: NodeRef,
    options: PopoverOptions,
    children: Vec<gpui::AnyElement>,
) -> gpui::AnyElement {
    base_popover(PopoverProps {
        open,
        anchor,
        style: popover_style(),
        children,
        options,
    })
}

/// Render a trigger that toggles its own anchored popover.
pub fn popover_trigger(
    trigger: gpui::AnyElement,
    content: Vec<gpui::AnyElement>,
    options: PopoverOptions,
) -> gpui::AnyElement {
    base_popover_trigger(trigger, content, popover_style(), options)
}
