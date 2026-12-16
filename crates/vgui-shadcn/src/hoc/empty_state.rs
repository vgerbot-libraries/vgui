use vgui::prelude::*;
use vgui_base::components::content::{
    empty_state as base_empty_state, EmptyStateProps, EmptyStateStyles,
};

#[vgui_component]
pub fn empty_state(title: String, description: String) -> impl gpui::IntoElement {
    base_empty_state(EmptyStateProps {
        title,
        description,
        styles: EmptyStateStyles {
            root: css! {
                display: flex;
                flex-direction: column;
                align-items: center;
                justify-content: center;
                gap: 8px;
                padding: 32px;
                color: var(--muted-foreground);
            },
            title: css! { font-size: 16px; font-weight: 600; color: var(--foreground); },
            description: css! { font-size: 13px; },
        },
    })
}
