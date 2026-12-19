//! Shadcn input-group styling and count shorthand.

use vgui::prelude::*;
use vgui_base::components::input::TextFieldStyles;
use vgui_base::components::input_group::{
    input_with_count as base_input_with_count, InputAddon, InputGroup as BaseInputGroup,
    InputGroupStyles, InputWithCountProps,
};

pub use vgui_base::components::input_group::{
    character_count, InputGroupButton, InputWithCountProps as HeadlessInputWithCountProps,
};

pub(crate) fn text_field_styles() -> TextFieldStyles {
    TextFieldStyles {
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
    }
}

pub fn input_group_styles() -> InputGroupStyles {
    InputGroupStyles {
        root: css! {
            display: flex;
            flex-direction: row;
            align-items: center;
            gap: 6px;
            width: 100%;
            background: var(--background);
            color: var(--foreground);
            border-width: 1px;
            border-style: solid;
            border-color: var(--input);
            border-radius: var(--radius);
            padding: 3px 6px;
            min-height: 36px;
        },
        addon: css! {
            display: flex;
            flex-direction: row;
            align-items: center;
            justify-content: center;
            flex-shrink: 0;
            height: 28px;
            min-width: 28px;
            padding-inline: 8px;
            color: var(--muted-foreground);
            background: var(--muted);
            border-radius: var(--radius);
            font-size: 12px;
            white-space: nowrap;
        },
        button: css! {
            display: flex;
            flex-direction: row;
            align-items: center;
            justify-content: center;
            flex-shrink: 0;
            height: 28px;
            min-width: 28px;
            padding-inline: 8px;
            color: var(--muted-foreground);
            background: var(--muted);
            border-radius: var(--radius);
            font-size: 12px;
            cursor: pointer;
        },
        count: css! {
            color: var(--muted-foreground);
            font-size: 12px;
            white-space: nowrap;
        },
    }
}

/// Styled input group.
pub fn input_group(control: impl gpui::IntoElement) -> BaseInputGroup {
    BaseInputGroup::new(control).styles(input_group_styles())
}

/// Leading text addon shorthand.
pub fn leading_text(text: impl Into<String>) -> InputAddon {
    InputAddon::text(text)
}

/// Trailing text addon shorthand.
pub fn trailing_text(text: impl Into<String>) -> InputAddon {
    InputAddon::text(text)
}

/// Controlled input with a Unicode character counter.
pub fn input_with_count(
    value: String,
    maxlength: usize,
    on_change: Box<dyn Fn(String, &mut gpui::App) + 'static>,
) -> gpui::AnyElement {
    let mut text_styles = text_field_styles();
    text_styles.shell = css! {
        border-width: 0;
        padding: 0;
        height: 28px;
    };
    base_input_with_count(InputWithCountProps {
        value,
        placeholder: String::new(),
        maxlength,
        on_change,
        text_styles,
        group_styles: input_group_styles(),
    })
}
