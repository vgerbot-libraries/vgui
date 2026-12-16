use vgui::for_each;
use vgui::prelude::*;
use vgui_base::components::alert_dialog::{alert_dialog as base_alert_dialog, AlertDialogProps};

use crate::components::button::{Button, ButtonSize, ButtonVariant};
use crate::components::dialog::dialog_surface_css;

#[vgui_component]
pub fn alert_dialog(
    open: bool,
    on_close: Box<dyn Fn(&mut gpui::App) + 'static>,
    children: Vec<gpui::AnyElement>,
) -> impl gpui::IntoElement {
    let content = view! {
        <div style={dialog_surface_css()}>
            {for_each(children, |c, _| c)}
        </div>
    }
    .into_any_element();

    base_alert_dialog(AlertDialogProps {
        open,
        on_close,
        content,
    })
}

#[vgui_component]
pub fn alert_dialog_title(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    view! {
        <span style={css! {
            font-size: 18px;
            font-weight: 600;
            color: var(--foreground);
        }}>
            {for_each(children, |c, _| c)}
        </span>
    }
}

#[vgui_component]
pub fn alert_dialog_description(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    view! {
        <span style={css! { font-size: 14px; color: var(--muted-foreground); }}>
            {for_each(children, |c, _| c)}
        </span>
    }
}

#[vgui_component]
pub fn alert_dialog_action(
    on_click: Box<dyn Fn(&mut gpui::App) + 'static>,
    children: Vec<gpui::AnyElement>,
) -> impl gpui::IntoElement {
    Button {
        variant: ButtonVariant::Default,
        size: ButtonSize::Default,
        on_click,
        children,
    }
}

#[vgui_component]
pub fn alert_dialog_cancel(
    on_click: Box<dyn Fn(&mut gpui::App) + 'static>,
    children: Vec<gpui::AnyElement>,
) -> impl gpui::IntoElement {
    Button {
        variant: ButtonVariant::Outline,
        size: ButtonSize::Default,
        on_click,
        children,
    }
}
