use vgui::for_each;
use vgui::prelude::*;
use vgui_base::components::dialog::{dialog as base_dialog, DialogProps};

pub(crate) fn dialog_surface_css() -> vgui::Css {
    css! {
        background: var(--popover);
        color: var(--popover-foreground);
        border-width: 1px;
        border-style: solid;
        border-color: var(--border);
        border-radius: var(--radius);
        padding: 24px;
        display: flex;
        flex-direction: column;
        gap: 12px;
        min-width: 320px;
    }
}

#[vgui_component]
pub fn dialog_component(
    open: bool,
    on_close: Box<dyn Fn(&mut gpui::App) + 'static>,
    children: Vec<gpui::AnyElement>,
) -> impl gpui::IntoElement {
    let content = view! {
        <div style={dialog_surface_css()}>
            {for_each(children, |c, _| c)}
        </div>
    };
    base_dialog(DialogProps {
        open,
        on_close,
        content: content.into_any_element(),
    })
}

#[vgui_component]
pub fn dialog_title(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    view! {
        <span style={css! { font-size: 18px; font-weight: 600; color: var(--foreground); }}>
            {for_each(children, |c, _| c)}
        </span>
    }
}

#[vgui_component]
pub fn dialog_description(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    view! {
        <span style={css! { font-size: 14px; color: var(--muted-foreground); }}>
            {for_each(children, |c, _| c)}
        </span>
    }
}
