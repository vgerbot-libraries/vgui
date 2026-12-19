use vgui::prelude::*;
use vgui::{css, Css};
pub use vgui_base::components::navigation::{
    next_enabled_tab, provide_tabs, tabs_content as base_tabs_content, use_tabs, TabsRegistry,
    TabsTriggerOptions,
};
use vgui_base::components::navigation::{
    tabs as base_tabs, tabs_list as base_tabs_list, tabs_trigger as base_tabs_trigger,
    tabs_trigger_with_options as base_tabs_trigger_with_options, TabsListProps, TabsProps,
    TabsTriggerProps,
};

fn active_tab_style() -> Css {
    css! {
        background: var(--background);
        color: var(--foreground);
        border-radius: 6px;
        padding: 6px 12px;
        border-width: 0px;
        cursor: pointer;
        font-size: 14px;
        text-align: center;
    }
}

fn inactive_tab_style() -> Css {
    css! {
        background: var(--muted);
        color: var(--muted-foreground);
        border-radius: 6px;
        padding: 6px 12px;
        border-width: 0px;
        cursor: pointer;
        font-size: 14px;
        text-align: center;
    }
}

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
        active_style: active_tab_style(),
        inactive_style: inactive_tab_style(),
        on_click: Some(on_click),
        children,
    })
}

/// Render a tab trigger with explicit panel value and optional disabled state.
pub fn tabs_trigger_with_options(
    active: bool,
    on_click: Box<dyn Fn(&mut gpui::App) + 'static>,
    options: TabsTriggerOptions,
    children: Vec<gpui::AnyElement>,
) -> gpui::AnyElement {
    base_tabs_trigger_with_options(
        TabsTriggerProps {
            active,
            active_style: active_tab_style(),
            inactive_style: inactive_tab_style(),
            on_click: Some(on_click),
            children,
        },
        options,
    )
}

/// Render a value-associated tab trigger.
pub fn tabs_trigger_with_value(
    active: bool,
    value: impl Into<String>,
    disabled: bool,
    on_click: Box<dyn Fn(&mut gpui::App) + 'static>,
    children: Vec<gpui::AnyElement>,
) -> gpui::AnyElement {
    tabs_trigger_with_options(
        active,
        on_click,
        TabsTriggerOptions {
            value: Some(value.into()),
            disabled,
        },
        children,
    )
}

/// Render one tab panel. Inactive panels remain mounted but hidden.
pub fn tabs_content(
    value: impl Into<String>,
    active: bool,
    children: Vec<gpui::AnyElement>,
) -> gpui::AnyElement {
    base_tabs_content(value, active, children)
}

/// Struct form of [`tabs_content`] for `view!` and literal construction.
pub struct TabsContent {
    pub value: String,
    pub active: bool,
    pub children: Vec<gpui::AnyElement>,
}

impl gpui::IntoElement for TabsContent {
    type Element = gpui::AnyElement;

    fn into_element(self) -> Self::Element {
        tabs_content(self.value, self.active, self.children)
    }
}
