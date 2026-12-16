use vgui::prelude::*;
use vgui_base::components::toolbar::{
    toolbar as base_toolbar, toolbar_separator as base_toolbar_separator, ToolbarProps,
    ToolbarSeparatorProps,
};

/// Horizontal action bar. Lays out controls with a uniform gap and optional
/// vertical separators between groups.
#[vgui_component]
pub fn toolbar(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    base_toolbar(ToolbarProps {
        children,
        style: css! {
            display: flex;
            flex-direction: row;
            align-items: center;
            gap: 4px;
            padding: 4px;
            border-radius: var(--radius);
            background: var(--background);
        },
    })
}

/// Vertical divider used to group controls inside a [`toolbar`].
#[vgui_component]
pub fn toolbar_separator() -> impl gpui::IntoElement {
    base_toolbar_separator(ToolbarSeparatorProps {
        style: css! {
            width: 1px;
            align-self: stretch;
            margin: 4px 4px;
            background: var(--border);
        },
    })
}
