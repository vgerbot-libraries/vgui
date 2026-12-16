use vgui::prelude::*;
use vgui_base::components::navigation::{
    tabs as base_tabs, tabs_list as base_tabs_list, tabs_trigger as base_tabs_trigger,
    TabsListProps, TabsProps, TabsTriggerProps,
};

#[vgui_component]
pub fn tabs(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    base_tabs(TabsProps {
        children,
        style: css! {
            display: flex;
            flex-direction: column;
            gap: 8px;
            width: 100%;
        },
    })
}

#[vgui_component]
pub fn tabs_list(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    base_tabs_list(TabsListProps {
        children,
        style: css! {
            display: flex;
            flex-direction: row;
            background: var(--muted);
            border-radius: var(--radius);
            padding: 4px;
            gap: 4px;
        },
    })
}

#[vgui_component]
pub fn tabs_trigger(
    active: bool,
    on_click: Box<dyn Fn(&mut gpui::App) + 'static>,
    children: Vec<gpui::AnyElement>,
) -> impl gpui::IntoElement {
    base_tabs_trigger(TabsTriggerProps {
        active,
        active_style: css! {
            background: var(--background);
            color: var(--foreground);
            border-radius: 6px;
            padding: 6px 12px;
            border-width: 0px;
            cursor: pointer;
            font-size: 14px;
            text-align: center;
        },
        inactive_style: css! {
            background: var(--muted);
            color: var(--muted-foreground);
            border-radius: 6px;
            padding: 6px 12px;
            border-width: 0px;
            cursor: pointer;
            font-size: 14px;
            text-align: center;
        },
        on_click: Some(on_click),
        children,
    })
}
