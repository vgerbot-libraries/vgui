//! Composable input decorations and character counts.

use std::rc::Rc;

use gpui::{
    AnyElement, App, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window,
};
use vgui::{input_cb, next_auto_id, Css};

use super::input::{TextFieldProps, TextFieldStyles, TextInputHandler};

/// Content placed at either edge of an input group.
pub enum InputAddon {
    Text(String),
    Icon(AnyElement),
    Button(InputGroupButton),
}

impl InputAddon {
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text(text.into())
    }

    pub fn icon(element: impl IntoElement) -> Self {
        Self::Icon(element.into_any_element())
    }

    pub fn button(label: impl Into<SharedString>, on_click: impl Fn(&mut App) + 'static) -> Self {
        Self::Button(InputGroupButton {
            content: label.into().into_any_element(),
            accessibility_label: None,
            on_click: Rc::new(on_click),
        })
    }
}

/// A button rendered inside an input group.
pub struct InputGroupButton {
    pub content: AnyElement,
    pub accessibility_label: Option<SharedString>,
    pub on_click: Rc<dyn Fn(&mut App)>,
}

impl From<String> for InputAddon {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<&str> for InputAddon {
    fn from(value: &str) -> Self {
        Self::Text(value.to_string())
    }
}

impl From<InputGroupButton> for InputAddon {
    fn from(value: InputGroupButton) -> Self {
        Self::Button(value)
    }
}

impl InputGroupButton {
    pub fn new(content: impl IntoElement, on_click: impl Fn(&mut App) + 'static) -> Self {
        Self {
            content: content.into_any_element(),
            accessibility_label: None,
            on_click: Rc::new(on_click),
        }
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

/// Presentation slots for an [`InputGroup`].
#[derive(Clone)]
pub struct InputGroupStyles {
    pub root: Css,
    pub addon: Css,
    pub button: Css,
    pub count: Css,
}

fn empty_css() -> Css {
    Css::new(|_| {})
}

impl Default for InputGroupStyles {
    fn default() -> Self {
        Self {
            root: empty_css(),
            addon: empty_css(),
            button: empty_css(),
            count: empty_css(),
        }
    }
}

/// A controlled-composition input shell with leading and trailing addons.
pub struct InputGroup {
    control: AnyElement,
    leading: Vec<InputAddon>,
    trailing: Vec<InputAddon>,
    styles: InputGroupStyles,
}

impl InputGroup {
    pub fn new(control: impl IntoElement) -> Self {
        Self {
            control: control.into_any_element(),
            leading: Vec::new(),
            trailing: Vec::new(),
            styles: InputGroupStyles::default(),
        }
    }

    pub fn leading(mut self, addon: impl Into<InputAddon>) -> Self {
        self.leading.push(addon.into());
        self
    }

    pub fn trailing(mut self, addon: impl Into<InputAddon>) -> Self {
        self.trailing.push(addon.into());
        self
    }

    pub fn styles(mut self, styles: InputGroupStyles) -> Self {
        self.styles = styles;
        self
    }

    fn render_addon(addon: InputAddon, styles: &InputGroupStyles) -> AnyElement {
        match addon {
            InputAddon::Text(text) => styles
                .addon
                .clone()
                .apply(gpui::div().child(text))
                .into_any_element(),
            InputAddon::Icon(icon) => styles
                .addon
                .clone()
                .apply(gpui::div().child(icon))
                .into_any_element(),
            InputAddon::Button(button) => {
                let InputGroupButton {
                    content,
                    accessibility_label,
                    on_click,
                } = button;
                let mut element = gpui::div()
                    .id(("vgui-input-group-button", next_auto_id()))
                    .role(gpui::Role::Button)
                    .tab_index(0)
                    .child(content);
                if let Some(label) = accessibility_label {
                    element = element.aria_label(label);
                }
                element = styles.button.clone().apply(element);
                element = element.on_mouse_down(MouseButton::Left, |_, window, cx| {
                    // Keep focus in the text control when an addon is pressed.
                    window.prevent_default();
                    cx.stop_propagation();
                });
                element = element.on_click(move |_, _, cx| on_click(cx));
                element.into_any_element()
            }
        }
    }
}

impl IntoElement for InputGroup {
    type Element = AnyElement;

    fn into_element(self) -> Self::Element {
        let InputGroup {
            control,
            leading,
            trailing,
            styles,
        } = self;
        let mut root = gpui::div().flex().flex_row().items_center();
        for addon in leading {
            root = root.child(Self::render_addon(addon, &styles));
        }
        root = root.child(gpui::div().flex_1().min_w_0().child(control));
        for addon in trailing {
            root = root.child(Self::render_addon(addon, &styles));
        }
        styles.root.apply(root).into_any_element()
    }
}

/// Render an input group.
pub fn input_group(group: InputGroup) -> AnyElement {
    group.into_any_element()
}

/// Format the Unicode character count shown by [`input_with_count`].
pub fn character_count(value: &str, maxlength: usize) -> String {
    format!("{}/{}", value.chars().count(), maxlength)
}

/// Props for a controlled input with an enforced maximum and trailing count.
pub struct InputWithCountProps {
    pub value: String,
    pub placeholder: String,
    pub maxlength: usize,
    pub on_change: TextInputHandler,
    pub text_styles: TextFieldStyles,
    pub group_styles: InputGroupStyles,
}

/// Render a single-line input with a trailing `character/maximum` addon.
pub fn input_with_count(props: InputWithCountProps) -> AnyElement {
    let InputWithCountProps {
        value,
        placeholder,
        maxlength,
        on_change,
        text_styles,
        group_styles,
    } = props;
    let count = character_count(&value, maxlength);
    let TextFieldStyles { shell, input } = text_styles;
    let control = vgui::view! {
        <input
            type="text"
            value={value}
            placeholder={placeholder}
            maxlength={maxlength}
            class="flex-1 w-full"
            style={input}
            on:input={input_cb(move |v, cx| on_change(v.to_string(), cx))}
        />
    }
    .into_any_element();
    let control = shell.apply(gpui::div().flex().items_center().child(control));
    InputGroup::new(control)
        .trailing(InputAddon::Text(count))
        .styles(group_styles)
        .into_any_element()
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;

    #[test]
    fn counts_unicode_characters_instead_of_bytes() {
        assert_eq!(character_count("a😀é", 10), "3/10");
        assert_eq!(character_count("", 4), "0/4");
    }
}
