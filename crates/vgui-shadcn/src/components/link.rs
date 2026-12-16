use vgui::prelude::*;
use vgui_base::components::link::{link as base_link, LinkActivateHandler, LinkProps};
use vgui_base::state_style::StateStyles;

#[vgui_component]
pub fn link(
    href: Option<String>,
    disabled: bool,
    on_activate: Option<LinkActivateHandler>,
    children: Vec<gpui::AnyElement>,
) -> impl gpui::IntoElement {
    base_link(LinkProps {
        href,
        disabled,
        accessibility_label: None,
        styles: StateStyles {
            base: css! {
                color: var(--primary);
                text-decoration: underline;
                cursor: pointer;
            },
            hover: Some(css! { opacity: 0.8; }),
            disabled: Some(css! {
                opacity: 0.5;
                cursor: not-allowed;
            }),
            ..StateStyles::default()
        },
        on_activate,
        children,
    })
}
