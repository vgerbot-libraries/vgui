use std::rc::Rc;

use vgui::prelude::*;
use vgui_base::components::pagination::{
    pagination as base_pagination, PageStyle, PaginationProps,
};

use crate::icons;

fn page_button_style(active: bool) -> vgui::Css {
    if active {
        css! {
            display: flex;
            align-items: center;
            justify-content: center;
            height: 32px;
            min-width: 32px;
            padding: 0px 6px;
            border-radius: var(--radius);
            border-width: 1px;
            border-style: solid;
            border-color: var(--primary);
            background: var(--primary);
            color: var(--primary-foreground);
            cursor: pointer;
            font-size: 14px;
            text-align: center;
        }
    } else {
        css! {
            display: flex;
            align-items: center;
            justify-content: center;
            height: 32px;
            min-width: 32px;
            padding: 0px 6px;
            border-radius: var(--radius);
            border-width: 1px;
            border-style: solid;
            border-color: var(--border);
            background: var(--background);
            color: var(--foreground);
            cursor: pointer;
            font-size: 14px;
            text-align: center;
        }
    }
}

#[vgui_component]
pub fn pagination(
    page: usize,
    page_count: usize,
    on_change: Box<dyn Fn(usize, &mut gpui::App) + 'static>,
) -> impl gpui::IntoElement {
    let page_style: PageStyle = Rc::new(page_button_style);
    base_pagination(PaginationProps {
        page,
        page_count,
        on_change,
        previous_icon: icons::CHEVRON_LEFT.into_any_element(),
        next_icon: icons::CHEVRON_RIGHT.into_any_element(),
        nav: css! {
            display: flex;
            flex-direction: row;
            align-items: center;
            gap: 4px;
        },
        pages: css! { gap: 0.25rem; },
        page_button: page_style,
        ellipsis: Rc::new(|| {
            css! {
                display: flex;
                align-items: center;
                justify-content: center;
                height: 32px;
                min-width: 32px;
                color: var(--muted-foreground);
            }
        }),
        arrow: Rc::new(|| page_button_style(false)),
        arrow_hover: Rc::new(|at_boundary| {
            if at_boundary {
                css! { opacity: 1; }
            } else {
                css! { background: var(--accent); }
            }
        }),
    })
}
