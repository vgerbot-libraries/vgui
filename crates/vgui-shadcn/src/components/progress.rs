use vgui::prelude::*;
use vgui_base::components::progress::{progress as base_progress, ProgressProps, ProgressStyles};

#[vgui_component]
pub fn progress(value: f64, max: f64) -> impl gpui::IntoElement {
    base_progress(ProgressProps {
        value,
        max,
        label: None,
        styles: ProgressStyles {
            track: css! {
                width: 100%;
                height: 8px;
                background: var(--muted);
                border-radius: 999px;
                overflow: hidden;
            },
            indicator: css! {
                height: 100%;
                background: var(--primary);
                border-radius: 999px;
            },
        },
    })
}
