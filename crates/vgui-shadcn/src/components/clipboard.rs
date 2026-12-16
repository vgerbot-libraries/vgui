use std::rc::Rc;

use vgui::prelude::*;
use vgui_base::components::clipboard::{
    clipboard as base_clipboard, ClipboardContentRenderer, ClipboardProps,
};
use vgui_base::state_style::StateStyles;

pub use vgui_base::components::clipboard::CopiedHandler;

use crate::components::button::{ButtonSize, ButtonVariant, ButtonVariants};
use crate::icons;
use crate::style_util::css_of;

/// Copy a fixed string, displaying a check glyph for two seconds after copying.
pub fn clipboard(
    value: impl Into<String>,
    label: Option<String>,
    on_copied: Option<CopiedHandler>,
) -> gpui::AnyElement {
    let has_label = label.is_some();
    let variants = ButtonVariants::default()
        .variant(ButtonVariant::Ghost)
        .size(if has_label {
            ButtonSize::Default
        } else {
            ButtonSize::Icon
        });
    let styles = StateStyles {
        base: css_of(variants),
        hover: Some(css! { background: var(--accent); }),
        ..StateStyles::default()
    };
    let content: ClipboardContentRenderer = Rc::new(move |copied| {
        let glyph = if copied { icons::CHECK } else { icons::COPY };
        let mut row = gpui::div()
            .flex()
            .flex_row()
            .items_center()
            .justify_center()
            .gap_2()
            .child(glyph.to_string());
        if let Some(label) = label.as_ref() {
            row = row.child(label.clone());
        }
        row.into_any_element()
    });

    base_clipboard(ClipboardProps {
        value: value.into(),
        accessibility_label: None,
        styles,
        content,
        on_copied,
    })
}
