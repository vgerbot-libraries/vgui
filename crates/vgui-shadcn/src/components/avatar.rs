use vgui::prelude::*;
use vgui_base::components::surface::{avatar as base_avatar, AvatarProps};

fn avatar_element(initials: String, size: f32, src: Option<String>) -> gpui::AnyElement {
    let mut style = css! {
        border-radius: 999px;
        background: var(--muted);
        color: var(--muted-foreground);
        display: flex;
        align-items: center;
        justify-content: center;
        overflow: hidden;
        font-size: 12px;
        font-weight: 600;
    };
    let base = style;
    style = vgui::Css::new(move |refinement| {
        *refinement = base.clone().refine(std::mem::take(refinement));
        refinement.size.width = Some(gpui::Length::from(gpui::px(size)));
        refinement.size.height = Some(gpui::Length::from(gpui::px(size)));
    });
    let image_style = css! { width: 100%; height: 100%; };
    base_avatar(AvatarProps {
        style,
        image_style,
        image_src: src,
        initials,
    })
}

#[vgui_component]
pub fn avatar(initials: String, size: f32, src: Option<String>) -> impl gpui::IntoElement {
    avatar_element(initials, size, src)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AvatarData {
    pub initials: String,
    pub src: Option<String>,
}

#[vgui_component]
pub fn avatar_group(
    avatars: Vec<AvatarData>,
    size: f32,
    limit: usize,
    ellipsis: bool,
) -> impl gpui::IntoElement {
    let overflow = ellipsis && avatars.len() > limit;
    let mut shown: Vec<_> = avatars.into_iter().take(limit).collect();
    if overflow {
        shown.push(AvatarData {
            initials: "⋯".to_string(),
            src: None,
        });
    }
    let mut row = gpui::div().flex().flex_row().items_center();
    for (index, data) in shown.into_iter().enumerate() {
        let avatar = avatar_element(data.initials, size, data.src);
        if index == 0 {
            row = row.child(avatar);
        } else {
            row = row.child(gpui::div().ml(gpui::px(-0.3 * size)).child(avatar));
        }
    }
    row
}
