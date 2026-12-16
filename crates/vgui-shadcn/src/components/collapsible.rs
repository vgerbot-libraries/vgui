use vgui::prelude::*;
use vgui_base::components::navigation::{
    collapsible as base_collapsible, collapsible_content as base_collapsible_content,
    CollapsibleContentProps, CollapsibleProps,
};

#[vgui_component]
pub fn collapsible(open: bool, children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    base_collapsible(CollapsibleProps {
        open,
        children,
        style: css! { display: flex; flex-direction: column; gap: 4px; },
    })
}

#[vgui_component]
pub fn collapsible_content(open: bool, children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    base_collapsible_content(CollapsibleContentProps {
        open,
        children,
        style: css! { display: flex; flex-direction: column; },
    })
}
