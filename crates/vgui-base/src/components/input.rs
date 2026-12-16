//! Headless text-field wiring around the framework text input.

use gpui::{
    AnyElement, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
};
use vgui::{input_cb, Css};

/// Receives the current input text after each edit.
pub type TextInputHandler = Box<dyn Fn(String, &mut gpui::App) + 'static>;

/// Visual slots for the field shell and its text input.
pub struct TextFieldStyles {
    pub shell: Css,
    pub input: Css,
}

fn empty_css() -> Css {
    Css::new(|_| {})
}

impl Default for TextFieldStyles {
    fn default() -> Self {
        Self {
            shell: empty_css(),
            input: empty_css(),
        }
    }
}

/// Props for [`text_field`].
pub struct TextFieldProps {
    pub value: String,
    pub placeholder: String,
    pub on_input: TextInputHandler,
    /// Caller-supplied utility classes for the shell.
    pub class: Option<String>,
    pub styles: TextFieldStyles,
}

/// Render a controlled single-line text field.
pub fn text_field(props: TextFieldProps) -> AnyElement {
    let TextFieldProps {
        value,
        placeholder,
        on_input,
        class,
        styles,
    } = props;
    let TextFieldStyles { shell, input } = styles;
    let class = class.unwrap_or_default();

    vgui::view! {
        <div class={class.clone()} style={shell}>
            <input
                type="text"
                value={value}
                placeholder={placeholder}
                class="flex-1 w-full"
                style={input}
                on:input={input_cb(move |v, cx| on_input(v.to_string(), cx))}
            />
        </div>
    }
    .into_any_element()
}
