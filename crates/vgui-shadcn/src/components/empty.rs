use vgui::prelude::*;
use vgui_base::components::content::{empty_part, EmptyPartProps};

#[vgui_component]
pub fn empty(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    empty_part(EmptyPartProps {
        style: css! {
            display: flex;
            flex-direction: column;
            align-items: center;
            justify-content: center;
            gap: 24px;
            padding: 48px 24px;
            color: var(--muted-foreground);
        },
        children,
    })
}

#[vgui_component]
pub fn empty_header(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    empty_part(EmptyPartProps {
        style: css! {
            display: flex;
            flex-direction: column;
            align-items: center;
            gap: 4px;
            max-width: 480px;
        },
        children,
    })
}

#[vgui_component]
pub fn empty_media(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    empty_part(EmptyPartProps {
        style: css! {
            margin-bottom: 8px;
        },
        children,
    })
}

#[vgui_component]
pub fn empty_title(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    empty_part(EmptyPartProps {
        style: css! {
            font-size: 16px;
            font-weight: 600;
            color: var(--foreground);
        },
        children,
    })
}

#[vgui_component]
pub fn empty_description(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    empty_part(EmptyPartProps {
        style: css! {
            font-size: 13px;
            color: var(--muted-foreground);
            text-align: center;
            line-height: 1.5;
        },
        children,
    })
}

#[vgui_component]
pub fn empty_content(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    empty_part(EmptyPartProps {
        style: css! {
            margin-top: 16px;
        },
        children,
    })
}
