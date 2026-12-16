use vgui::prelude::*;
use vgui_base::components::content::{
    page_header as base_page_header, PageHeaderProps, PageHeaderStyles,
};

#[vgui_component]
pub fn page_header(
    title: String,
    description: String,
    children: Vec<gpui::AnyElement>,
) -> impl gpui::IntoElement {
    base_page_header(PageHeaderProps {
        title,
        description,
        children,
        styles: PageHeaderStyles {
            root: css! {
                display: flex;
                flex-direction: row;
                align-items: center;
                justify-content: space-between;
                gap: 12px;
                padding: 8px 0px;
            },
            text: css! { display: flex; flex-direction: column; gap: 4px; },
            title: css! { font-size: 22px; font-weight: 700; color: var(--foreground); },
            description: css! { font-size: 13px; color: var(--muted-foreground); },
            actions: css! { display: flex; flex-direction: row; gap: 8px; },
        },
    })
}
