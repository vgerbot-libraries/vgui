//! Titled semantic group container.

use gpui::{
    accesskit::Role, AnyElement, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement,
};
use vgui::{next_auto_id, Css};

/// Visual slots for a group box.
pub struct GroupBoxStyles {
    pub container: Css,
    pub title: Css,
    pub content: Css,
}

/// Props for [`group_box`].
pub struct GroupBoxProps {
    pub title: String,
    pub children: Vec<AnyElement>,
    pub styles: GroupBoxStyles,
}

/// Render a titled group and its children.
pub fn group_box(props: GroupBoxProps) -> AnyElement {
    let GroupBoxProps {
        title,
        children,
        styles,
    } = props;
    let GroupBoxStyles {
        container,
        title: title_style,
        content,
    } = styles;

    let title = title_style.apply(gpui::div().child(title));
    let content = content.apply(gpui::div().child(vgui::for_each(children, |child, _| child)));

    container
        .apply(
            gpui::div()
                .id(("group-box", next_auto_id()))
                .role(Role::Group)
                .child(title)
                .child(content),
        )
        .into_any_element()
}
