use vgui::prelude::*;
use vgui_base::components::surface::{kbd as base_kbd, KbdProps};

#[vgui_component]
pub fn kbd(children: Vec<gpui::AnyElement>) -> impl gpui::IntoElement {
    base_kbd(KbdProps {
        style: css! {
            background: var(--muted);
            color: var(--muted-foreground);
            border-width: 1px;
            border-style: solid;
            border-color: var(--border);
            border-radius: 4px;
            padding: 1px 6px;
            font-size: 12px;
            font-family: "monospace";
        },
        children,
    })
}
