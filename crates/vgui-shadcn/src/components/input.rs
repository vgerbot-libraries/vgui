use vgui::prelude::*;
use vgui_base::components::input::{
    text_field as base_text_field, TextFieldProps, TextFieldStyles,
};

#[vgui_component]
pub fn text_field(
    value: String,
    placeholder: String,
    on_input: Box<dyn Fn(String, &mut gpui::App) + 'static>,
    class: Option<String>,
) -> impl gpui::IntoElement {
    base_text_field(TextFieldProps {
        value,
        placeholder,
        on_input,
        class,
        styles: TextFieldStyles {
            shell: css! {
                background: var(--background);
                color: var(--foreground);
                border-width: 1px;
                border-style: solid;
                border-color: var(--input);
                border-radius: var(--radius);
                padding: 4px 12px;
                height: 36px;
                display: flex;
                align-items: center;
            },
            input: css! {
                border-width: 0;
                background: var(--background);
                color: var(--foreground);
                padding: 0;
                min-height: 0;
            },
        },
    })
}
