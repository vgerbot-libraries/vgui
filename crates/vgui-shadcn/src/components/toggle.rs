use vgui::prelude::*;
use vgui_base::components::toggle::{toggle as base_toggle, ToggleProps};
use vgui_base::state_style::StateStyles;

/// Two-state toggle button. Renders pressed (`pressed=true`) in the accent
/// style and emits the new state on click. Mirrors shadcn `Toggle`.
#[vgui_component]
pub fn toggle(
    pressed: bool,
    on_toggle: Box<dyn Fn(bool, &mut gpui::App) + 'static>,
    children: Vec<gpui::AnyElement>,
) -> impl gpui::IntoElement {
    base_toggle(ToggleProps {
        disabled: false,
        pressed,
        styles: StateStyles {
            base: css! {
                display: flex;
                flex-direction: row;
                align-items: center;
                justify-content: center;
                gap: 8px;
                height: 36px;
                min-width: 36px;
                padding: 8px 12px;
                border-radius: var(--radius);
                border-width: 1px;
                border-style: solid;
                border-color: var(--border);
                background: var(--background);
                color: var(--foreground);
                cursor: pointer;
                text-align: center;
                font-size: 14px;
            },
            selected: Some(css! {
                background: var(--accent);
                color: var(--accent-foreground);
            }),
            hover: Some(css! { background: var(--accent); }),
            ..StateStyles::default()
        },
        on_toggle,
        children,
    })
}
