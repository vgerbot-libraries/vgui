use vgui::prelude::*;
use vgui_base::components::toggle::{toggle as base_toggle, ToggleProps};
use vgui_base::state_style::StateStyles;

use crate::components::{ButtonSize, ButtonVariant, ButtonVariants};
use crate::icons;
use crate::style_util::css_of;

#[vgui_component]
pub fn mode_toggle(
    dark: bool,
    on_toggle: Box<dyn Fn(&mut gpui::App) + 'static>,
) -> impl gpui::IntoElement {
    let glyph = if dark { icons::SUN } else { icons::MOON };
    let variants = ButtonVariants::default()
        .variant(ButtonVariant::Ghost)
        .size(ButtonSize::Icon);
    base_toggle(ToggleProps {
        disabled: false,
        pressed: dark,
        styles: StateStyles {
            base: css_of(variants),
            hover: Some(css! { background: var(--accent); }),
            ..StateStyles::default()
        },
        on_toggle: Box::new(move |_, cx| on_toggle(cx)),
        children: vec![glyph.to_string().into_any_element()],
    })
}
