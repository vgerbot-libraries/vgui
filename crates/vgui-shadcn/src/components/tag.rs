use vgui::prelude::*;
use vgui_base::components::tag::{tag as base_tag, TagProps};

use crate::icons;
use crate::style_util::css_of;

variants! {
    Tag {
        base => css! {
            display: flex;
            flex-direction: row;
            align-items: center;
            gap: 4px;
            border-radius: var(--radius);
            padding: 2px 8px;
            font-size: 12px;
            font-weight: 500;
        },
        variant {
            default => css! { background: var(--primary); color: var(--primary-foreground); },
            secondary => css! { background: var(--secondary); color: var(--secondary-foreground); },
            outline => css! {
                background: var(--background);
                color: var(--foreground);
                border-width: 1px;
                border-style: solid;
                border-color: var(--border);
            },
            destructive => css! { background: var(--destructive); color: var(--primary-foreground); },
        },
    }
}

#[vgui_component]
pub fn tag(
    variant: TagVariant,
    label: String,
    closable: bool,
    on_close: Box<dyn Fn(&mut gpui::App) + 'static>,
) -> impl gpui::IntoElement {
    let variants = TagVariants::default().variant(variant);
    base_tag(TagProps {
        label,
        closable,
        on_close,
        close_icon: icons::X.into_any_element(),
        root: css_of(variants),
        close: css! {
            border-width: 0px;
            cursor: pointer;
            padding: 0px;
            line-height: 1;
            text-align: center;
        },
    })
}
