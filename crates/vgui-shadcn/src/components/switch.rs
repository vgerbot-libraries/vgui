use vgui::prelude::*;
use vgui_base::components::switch::{switch as base_switch, SwitchProps, SwitchStyles};
use vgui_base::state_style::StateStyles;

#[vgui_component]
pub fn switch(
    checked: bool,
    on_change: Box<dyn Fn(bool, &mut gpui::App) + 'static>,
) -> impl gpui::IntoElement {
    let track = StateStyles {
        base: css! {
            width: 40px;
            height: 22px;
            border-radius: 999px;
            padding: 2px;
            display: flex;
            align-items: center;
            justify-content: flex-start;
            background: var(--input);
            cursor: pointer;
        },
        selected: Some(css! {
            background: var(--primary);
            justify-content: flex-end;
        }),
        ..StateStyles::default()
    };
    let thumb = StateStyles {
        base: css! {
            width: 18px;
            height: 18px;
            border-radius: 999px;
            background: var(--background);
        },
        ..StateStyles::default()
    };
    base_switch(SwitchProps {
        checked,
        disabled: false,
        styles: SwitchStyles { track, thumb },
        on_change: Some(on_change),
    })
}
