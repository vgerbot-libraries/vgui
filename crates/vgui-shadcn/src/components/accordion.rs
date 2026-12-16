use std::rc::Rc;

use vgui::prelude::*;
use vgui_base::components::accordion::{
    accordion as base_accordion, AccordionProps, AccordionStyles, OpenChangeHandler,
};
use vgui_base::state_style::StateStyles;

pub use vgui_base::components::accordion::AccordionItem;

use crate::icons;

#[vgui_component]
pub fn accordion(
    items: Vec<AccordionItem>,
    open: Vec<usize>,
    multiple: bool,
    disabled: bool,
    on_open_change: OpenChangeHandler,
) -> impl gpui::IntoElement {
    let items = items
        .into_iter()
        .map(|item| AccordionItem {
            title: view! {
                <div style={css! {
                    display: flex;
                    flex-direction: row;
                    align-items: center;
                    justify-content: space-between;
                    gap: 8px;
                    width: 100%;
                }}>
                    {item.title}
                    <span style={css! { font-size: 12px; color: var(--muted-foreground); }}>
                        {icons::CHEVRON_DOWN}
                    </span>
                </div>
            }
            .into_any_element(),
            content: item.content,
            disabled: item.disabled,
        })
        .collect();

    base_accordion(AccordionProps {
        items,
        open,
        multiple,
        disabled,
        heading_level: 3,
        styles: AccordionStyles {
            root: css! { width: 100%; },
            item: Rc::new(|| {
                css! {
                    border-bottom-width: 1px;
                    border-style: solid;
                    border-color: var(--border);
                }
            }),
            trigger: Rc::new(|| StateStyles {
                base: css! {
                    display: flex;
                    flex-direction: row;
                    align-items: center;
                    width: 100%;
                    padding: 16px 0px;
                    font-size: 14px;
                    font-weight: 500;
                    color: var(--foreground);
                    cursor: pointer;
                },
                hover: Some(css! { background: var(--accent); }),
                disabled: Some(css! {
                    opacity: 0.5;
                    cursor: not-allowed;
                }),
                ..StateStyles::default()
            }),
            panel: Rc::new(|| {
                css! {
                    font-size: 14px;
                    color: var(--muted-foreground);
                    padding-bottom: 16px;
                }
            }),
        },
        on_open_change,
    })
}
