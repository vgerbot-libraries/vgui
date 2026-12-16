use vgui::prelude::*;
use vgui_base::components::surface::{
    alert as base_alert, alert_description as base_alert_description,
    alert_title as base_alert_title, AlertProps, AlertTextProps,
};

use crate::style_util::css_of;

variants! {
    Alert {
        base => css! {
            display: flex;
            flex-direction: column;
            gap: 4px;
            border-width: 1px;
            border-style: solid;
            border-radius: var(--radius);
            padding: 12px 16px;
        },
        variant {
            default => css! {
                background: var(--card);
                color: var(--card-foreground);
                border-color: var(--border);
            },
            destructive => css! {
                background: var(--card);
                color: var(--destructive);
                border-color: var(--destructive);
            },
        },
    }
}

#[vgui_component]
pub fn alert(variant: AlertVariant, children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    let variants = AlertVariants::default().variant(variant);
    base_alert(AlertProps {
        style: css_of(variants),
        children,
    })
}

#[vgui_component]
pub fn alert_title(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    base_alert_title(AlertTextProps {
        style: css! { font-size: 14px; font-weight: 600; },
        children,
    })
}

#[vgui_component]
pub fn alert_description(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    base_alert_description(AlertTextProps {
        style: css! { font-size: 13px; color: var(--muted-foreground); },
        children,
    })
}
