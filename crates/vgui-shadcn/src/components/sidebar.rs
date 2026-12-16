use vgui::prelude::*;
use vgui_base::components::navigation::{
    sidebar as base_sidebar, sidebar_item as base_sidebar_item, SidebarItemProps, SidebarProps,
};

#[vgui_component]
pub fn sidebar(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    base_sidebar(SidebarProps {
        children,
        style: css! {
            width: 240px;
            height: 100%;
            background: var(--sidebar);
            color: var(--sidebar-foreground);
            border-right-width: 1px;
            border-style: solid;
            border-color: var(--sidebar-border);
            display: flex;
            flex-direction: column;
            padding: 12px;
            gap: 4px;
            overflow: hidden;
        },
    })
}

#[vgui_component]
pub fn sidebar_item(
    label: String,
    icon: String,
    active: bool,
    on_click: Box<dyn Fn(&mut gpui::App) + 'static>,
) -> impl gpui::IntoElement {
    base_sidebar_item(SidebarItemProps {
        label,
        icon,
        active,
        active_style: css! {
            background: var(--sidebar-accent);
            color: var(--sidebar-accent-foreground);
            cursor: pointer;
            text-align: center;
        },
        inactive_style: css! {
            background: var(--sidebar);
            color: var(--sidebar-foreground);
            cursor: pointer;
            text-align: center;
        },
        hover_style: css! { background: var(--sidebar-accent); },
        inner_style: css! {
            display: flex;
            flex-direction: row;
            align-items: center;
            gap: 8px;
            padding: 8px 12px;
            border-radius: var(--radius);
            width: 100%;
        },
        on_click: Some(on_click),
    })
}
