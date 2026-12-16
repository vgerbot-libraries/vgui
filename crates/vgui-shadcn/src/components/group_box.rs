use vgui::prelude::*;
use vgui_base::components::group_box::{
    group_box as base_group_box, GroupBoxProps, GroupBoxStyles,
};

/// Titled, bordered container grouping related controls.
#[vgui_component]
pub fn group_box(title: String, children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    base_group_box(GroupBoxProps {
        title,
        children,
        styles: GroupBoxStyles {
            container: css! {
                display: flex;
                flex-direction: column;
                gap: 8px;
                border-width: 1px;
                border-style: solid;
                border-color: var(--border);
                border-radius: var(--radius);
                padding: 12px;
                margin: 0px;
            },
            title: css! {
                font-size: 12px;
                font-weight: 500;
                color: var(--muted-foreground);
            },
            content: css! {
                display: flex;
                flex-direction: column;
                gap: 8px;
            },
        },
    })
}
