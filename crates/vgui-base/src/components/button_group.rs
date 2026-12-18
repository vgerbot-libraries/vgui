//! Semantic grouping for adjacent buttons.

use gpui::{
    accesskit::Role, AnyElement, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement,
};
use vgui::{next_auto_id, Css};

/// Props for [`button_group`].
pub struct ButtonGroupProps {
    pub style: Css,
    pub children: Vec<AnyElement>,
}

/// Render a button group with group semantics.
pub fn button_group(props: ButtonGroupProps) -> AnyElement {
    props
        .style
        .apply(
            gpui::div()
                .id(("button-group", next_auto_id()))
                .role(Role::Group)
                .children(props.children),
        )
        .into_any_element()
}
