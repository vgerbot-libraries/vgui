use vgui::prelude::*;
use vgui_base::components::surface::{skeleton as base_skeleton, SkeletonProps};

#[vgui_component]
pub fn skeleton(width: f32, height: f32) -> impl gpui::IntoElement {
    let mut style = css! {
        background: var(--muted);
        border-radius: var(--radius);
    };
    let base = style;
    style = vgui::Css::new(move |refinement| {
        *refinement = base.clone().refine(std::mem::take(refinement));
        refinement.size.width = Some(gpui::Length::from(gpui::px(width)));
        refinement.size.height = Some(gpui::Length::from(gpui::px(height)));
    });
    base_skeleton(SkeletonProps { style })
}
