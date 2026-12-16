use std::rc::Rc;

use vgui::prelude::*;
use vgui_base::components::description_list::{
    description_list as base_description_list, DescriptionListProps, DescriptionListStyles,
};

pub use vgui_base::components::description_list::DescriptionItem;

fn description_list_styles() -> DescriptionListStyles {
    DescriptionListStyles {
        container: css! {
            display: flex;
            flex-direction: column;
            gap: 0px;
        },
        title: css! {
            font-size: 14px;
            font-weight: 600;
            margin-bottom: 8px;
        },
        row: Rc::new(|| {
            css! {
                display: flex;
                flex-direction: row;
                align-items: flex-start;
                gap: 16px;
                padding: 10px 0px;
                border-bottom-width: 1px;
                border-style: solid;
                border-color: var(--border);
            }
        }),
        term: Rc::new(|| {
            css! {
                width: 160px;
                flex-shrink: 0;
                font-size: 13px;
                font-weight: 500;
                color: var(--muted-foreground);
            }
        }),
        detail: Rc::new(|| {
            css! {
                flex: 1;
                font-size: 13px;
                color: var(--foreground);
            }
        }),
    }
}

/// Term/detail list for displaying structured key/value content, rendered as
/// a semantic description list with an optional title.
#[vgui_component]
pub fn description_list(
    title: Option<String>,
    items: Vec<DescriptionItem>,
) -> impl gpui::IntoElement {
    base_description_list(DescriptionListProps {
        title,
        items,
        styles: description_list_styles(),
    })
}
