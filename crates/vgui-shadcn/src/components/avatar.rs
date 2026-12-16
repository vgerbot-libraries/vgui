use vgui::prelude::*;
use vgui_base::components::surface::{avatar as base_avatar, AvatarProps};

#[vgui_component]
pub fn avatar(initials: String, size: f32) -> impl gpui::IntoElement {
    let mut style = css! {
        border-radius: 999px;
        background: var(--muted);
        color: var(--muted-foreground);
        display: flex;
        align-items: center;
        justify-content: center;
        font-size: 12px;
        font-weight: 600;
    };
    style = vgui::Css::new(move |refinement| {
        *refinement = style.refine(std::mem::take(refinement));
        refinement.size.width = Some(gpui::Length::from(gpui::px(size)));
        refinement.size.height = Some(gpui::Length::from(gpui::px(size)));
    });
    base_avatar(AvatarProps { style, initials })
}
