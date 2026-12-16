//! Controlled option-list picker behavior and selection semantics.

use std::rc::Rc;

use gpui::{
    AnyElement, App, InteractiveElement, IntoElement, ParentElement, Role,
    StatefulInteractiveElement,
};
use vgui::{click, next_auto_id, Css};

use crate::state_style::StateStyles;

/// Receives the activated option's original index.
pub type PickerSelectHandler = Box<dyn Fn(usize, &mut App) + 'static>;

/// Creates a fresh set of option styles for one rendered row.
pub type PickerOptionStyles = Rc<dyn Fn() -> StateStyles>;

/// Style slots for [`picker`].
pub struct PickerStyles {
    pub list: Css,
    pub option: PickerOptionStyles,
}

impl Default for PickerStyles {
    fn default() -> Self {
        Self {
            list: Css::new(|_| {}),
            option: Rc::new(StateStyles::default),
        }
    }
}

/// Props for [`picker`].
pub struct PickerProps {
    pub options: Vec<String>,
    pub selected: usize,
    pub on_select: PickerSelectHandler,
    pub styles: PickerStyles,
}

/// Render a controlled listbox and report activation by option index.
pub fn picker(props: PickerProps) -> AnyElement {
    let PickerProps {
        options,
        selected,
        on_select,
        styles,
    } = props;
    let PickerStyles {
        list: list_style,
        option,
    } = styles;
    let on_select = Rc::new(on_select);

    let rows = options.into_iter().enumerate().map(|(index, label)| {
        let is_selected = index == selected;
        let styles = option().resolve_for(is_selected, false);
        let element = gpui::div()
            .id(("vgui-base-picker-option", next_auto_id()))
            .role(Role::ListBoxOption)
            .aria_selected(is_selected)
            .tab_index(0)
            .child(label);
        let element = styles.apply(element);
        let on_select = on_select.clone();
        element
            .on_click(click(move |cx| on_select(index, cx)))
            .into_any_element()
    });

    let list = gpui::div()
        .id(("vgui-base-picker", next_auto_id()))
        .role(Role::ListBox)
        .child(vgui::for_each(rows, |row, _| row));
    list_style.apply(list).into_any_element()
}
