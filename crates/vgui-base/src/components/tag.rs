//! Headless tag labeling and optional dismissal.
//!
//! The tag owns its label, close-button structure and click forwarding. All
//! variant colors, typography, geometry and the close glyph are supplied by
//! the style layer.

use gpui::{
    AnyElement, App, InteractiveElement, IntoElement, ParentElement, Role,
    StatefulInteractiveElement,
};
use vgui::{click, next_auto_id, Css};

/// Reports activation of the close button.
pub type TagCloseHandler = Box<dyn Fn(&mut App) + 'static>;

/// Props for the headless [`tag`].
pub struct TagProps {
    pub label: String,
    pub closable: bool,
    pub on_close: TagCloseHandler,
    pub close_icon: AnyElement,
    pub root: Css,
    pub close: Css,
}

/// Render a tag and, when `closable`, its interactive close control.
pub fn tag(props: TagProps) -> AnyElement {
    let TagProps {
        label,
        closable,
        on_close,
        close_icon,
        root,
        close,
    } = props;

    let close_control = if closable {
        let mut button = gpui::div()
            .id(("base-tag-close", next_auto_id()))
            .role(Role::Button)
            .tab_index(0)
            .child(close_icon);
        button = close.apply(button);
        button = button.on_click(click(move |cx| on_close(cx)));
        button.into_any_element()
    } else {
        gpui::div().into_any_element()
    };

    root.apply(
        gpui::div()
            .child(gpui::div().child(label))
            .child(close_control),
    )
    .into_any_element()
}
