use vgui::prelude::*;
use vgui_base::components::drawer::{drawer as base_drawer, DrawerProps};

#[vgui_component]
pub fn drawer(
    open: bool,
    on_close: Box<dyn Fn(&mut gpui::App) + 'static>,
    children: Vec<gpui::AnyElement>,
) -> impl gpui::IntoElement {
    base_drawer(DrawerProps {
        open,
        on_close,
        children,
        panel_style: css! {
            background: var(--sidebar);
            color: var(--sidebar-foreground);
            border-width: 1px;
            border-style: solid;
            border-color: var(--sidebar-border);
            border-radius: var(--radius);
            padding: 16px;
            width: 280px;
            height: 100%;
            display: flex;
            flex-direction: column;
            gap: 8px;
        },
    })
}
