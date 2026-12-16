use std::rc::Rc;

use vgui::prelude::*;
use vgui_base::components::breadcrumb::{breadcrumb as base_breadcrumb, BreadcrumbProps};

use crate::icons;

pub use vgui_base::components::breadcrumb::BreadcrumbItem;

#[vgui_component]
pub fn breadcrumb(items: Vec<BreadcrumbItem>) -> impl gpui::IntoElement {
    base_breadcrumb(BreadcrumbProps {
        items,
        separator: Rc::new(|| view! { <span>{icons::CHEVRON_RIGHT}</span> }.into_any_element()),
        nav: css! {
            display: flex;
            flex-direction: row;
            align-items: center;
            font-size: 14px;
            color: var(--muted-foreground);
        },
        list: css! { gap: 0.25rem; },
        entry: Rc::new(|| {
            css! {
                display: flex;
                flex-direction: row;
                align-items: center;
                gap: 4px;
            }
        }),
        current: Rc::new(|| css! { color: var(--foreground); font-weight: 500; }),
        link: Rc::new(|| {
            css! {
                border-width: 0px;
                color: var(--muted-foreground);
                cursor: pointer;
                padding: 0px;
                font-size: 14px;
                text-align: center;
            }
        }),
        link_hover: Rc::new(|| css! { color: var(--foreground); }),
    })
}
