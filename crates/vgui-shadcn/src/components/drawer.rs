use vgui::prelude::*;
use vgui::{css, Css};
pub use vgui_base::components::drawer::DrawerSide;
use vgui_base::components::drawer::{
    drawer as base_drawer, drawer_with_side as base_drawer_with_side, DrawerProps,
};

fn drawer_panel_style(side: DrawerSide) -> Css {
    if side.is_vertical_edge() {
        css! {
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
        }
    } else {
        css! {
            background: var(--sidebar);
            color: var(--sidebar-foreground);
            border-width: 1px;
            border-style: solid;
            border-color: var(--sidebar-border);
            border-radius: var(--radius);
            padding: 16px;
            width: 100%;
            height: 320px;
            display: flex;
            flex-direction: column;
            gap: 8px;
        }
    }
}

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
        panel_style: drawer_panel_style(DrawerSide::Right),
    })
}

/// Render a modal drawer pinned to `side`.
pub fn drawer_side(
    open: bool,
    on_close: Box<dyn Fn(&mut gpui::App) + 'static>,
    side: DrawerSide,
    children: Vec<gpui::AnyElement>,
) -> gpui::AnyElement {
    base_drawer_with_side(
        DrawerProps {
            open,
            on_close,
            children,
            panel_style: drawer_panel_style(side),
        },
        side,
    )
}

#[vgui_component]
pub fn drawer_header(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    view! {
        <div style={css! {
            display: flex;
            flex-direction: column;
            gap: 4px;
            padding-bottom: 8px;
        }}>
            {vgui::for_each(children, |child, _| child)}
        </div>
    }
}

#[vgui_component]
pub fn drawer_title(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    view! {
        <span style={css! {
            color: var(--foreground);
            font-size: 18px;
            font-weight: 600;
        }}>
            {vgui::for_each(children, |child, _| child)}
        </span>
    }
}

#[vgui_component]
pub fn drawer_description(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    view! {
        <span style={css! {
            color: var(--muted-foreground);
            font-size: 14px;
        }}>
            {vgui::for_each(children, |child, _| child)}
        </span>
    }
}

#[vgui_component]
pub fn drawer_body(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    view! {
        <div style={css! {
            display: flex;
            flex-direction: column;
            gap: 8px;
            flex: 1.0;
        }}>
            {vgui::for_each(children, |child, _| child)}
        </div>
    }
}

#[vgui_component]
pub fn drawer_footer(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    view! {
        <div style={css! {
            display: flex;
            flex-direction: row;
            align-items: center;
            justify-content: flex-end;
            gap: 8px;
            padding-top: 12px;
            border-top-width: 1px;
            border-color: var(--sidebar-border);
        }}>
            {vgui::for_each(children, |child, _| child)}
        </div>
    }
}
