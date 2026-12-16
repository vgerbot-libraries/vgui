use vgui::prelude::*;
use vgui_base::components::surface::{
    card as base_card, card_header as base_card_header, CardHeaderProps, CardProps,
};

#[vgui_component]
pub fn card(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    base_card(CardProps {
        style: css! {
            background: var(--card);
            color: var(--card-foreground);
            border-width: 1px;
            border-style: solid;
            border-color: var(--border);
            border-radius: var(--radius);
            padding: 16px;
            display: flex;
            flex-direction: column;
            gap: 8px;
        },
        children,
    })
}

#[vgui_component]
pub fn card_header(title: String, description: String) -> impl gpui::IntoElement {
    base_card_header(CardHeaderProps {
        style: css! { display: flex; flex-direction: column; gap: 4px; },
        title_style: css! { font-size: 16px; font-weight: 600; color: var(--card-foreground); },
        description_style: css! { font-size: 13px; color: var(--muted-foreground); },
        title,
        description,
    })
}
