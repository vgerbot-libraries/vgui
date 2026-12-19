use gpui::px;
use vgui::prelude::*;
use vgui::Css;
use vgui_base::components::navigation::{
    sidebar as base_sidebar, sidebar_item as base_sidebar_item,
    sidebar_item_with_options as base_sidebar_item_with_options, SidebarItemProps, SidebarProps,
};
pub use vgui_base::components::navigation::{SidebarItemOptions, SidebarOptions};

use super::drawer::{drawer_side, DrawerSide};

fn sidebar_style(width: f32) -> Css {
    Css::new(move |style| {
        *style = css! {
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
        }
        .refine(style.clone());
        style.size.width = Some(px(width).into());
    })
}

fn item_props(
    label: String,
    icon: String,
    active: bool,
    on_click: Box<dyn Fn(&mut gpui::App)>,
) -> SidebarItemProps {
    SidebarItemProps {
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
    }
}

#[vgui_component]
pub fn sidebar(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    base_sidebar(SidebarProps {
        children,
        style: sidebar_style(240.0),
    })
}

/// Render a controlled collapsible sidebar and its toggle button.
pub fn sidebar_collapsible(
    collapsed: bool,
    on_toggle: Box<dyn Fn(&mut gpui::App)>,
    children: Vec<gpui::AnyElement>,
) -> gpui::AnyElement {
    let options = SidebarOptions::default();
    let toggle = gpui::div()
        .id("sidebar-collapse-toggle")
        .cursor_pointer()
        .p_2()
        .child(if collapsed { "»" } else { "«" })
        .on_click(move |_event, _window, cx| on_toggle(cx));
    let mut content = vec![toggle.into_any_element()];
    content.extend(children);
    base_sidebar(SidebarProps {
        children: content,
        style: sidebar_style(options.active_width(collapsed)),
    })
}

/// Render a labeled group of sidebar items.
pub fn sidebar_group(
    label: impl Into<String>,
    children: Vec<gpui::AnyElement>,
) -> gpui::AnyElement {
    view! {
        <div class="flex flex-col gap-1 py-2">
            <div class="px-3 py-1 text-xs font-medium text-muted-foreground">{label.into()}</div>
            {vgui::for_each(children, |child, _| child)}
        </div>
    }
    .into_any_element()
}

/// Render a separator between sidebar groups.
pub fn sidebar_separator() -> gpui::AnyElement {
    gpui::div()
        .h(px(1.0))
        .w_full()
        .my_2()
        .bg(gpui::hsla(0.0, 0.0, 0.8, 0.5))
        .into_any_element()
}

/// Render a mobile navigation drawer pinned to the left edge.
pub fn sidebar_mobile(
    open: bool,
    on_close: Box<dyn Fn(&mut gpui::App)>,
    children: Vec<gpui::AnyElement>,
) -> gpui::AnyElement {
    drawer_side(open, on_close, DrawerSide::Left, children)
}

#[vgui_component]
pub fn sidebar_item(
    label: String,
    icon: String,
    active: bool,
    on_click: Box<dyn Fn(&mut gpui::App) + 'static>,
) -> impl gpui::IntoElement {
    base_sidebar_item(item_props(label, icon, active, on_click))
}

/// Render a sidebar item with disabled and badge metadata.
pub fn sidebar_item_with_options(
    label: String,
    icon: String,
    active: bool,
    options: SidebarItemOptions,
    on_click: Box<dyn Fn(&mut gpui::App) + 'static>,
) -> gpui::AnyElement {
    base_sidebar_item_with_options(item_props(label, icon, active, on_click), options)
}
